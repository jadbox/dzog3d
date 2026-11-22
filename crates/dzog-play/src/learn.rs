//! Tabular Q-learning over the session relations and combat.
//!
//! The low-level controller (turn, move, apply/attack) is fixed; the learned
//! policy selects which relation to pursue. State is a small discrete tuple:
//! actor health, enemy alive, door open, completed relations. Actions come from
//! [`Interactable::spawn_all`] plus the enemy, so the policy sees exactly the
//! session's relation set rather than a second hand-written scene.

use std::collections::BTreeMap;

use rheo_dzog_render::room::Capsule;

use crate::play::{ActionKind, Interactable};

#[derive(Clone, Debug)]
struct SimObject {
    position: [f32; 3],
    radius: f32,
    action: ActionKind,
    done: bool,
}

/// One rendered frame of a learned episode.
#[derive(Clone, Debug)]
pub struct LearnedFrame {
    pub actor: [f32; 3],
    pub yaw: f32,
    pub objects: Vec<([f32; 3], ActionKind, bool)>, // position, kind, done
    pub enemy: Option<([f32; 3], i32)>,
    pub hp: i32,
    pub done: usize,
}

#[derive(Clone, Debug)]
pub struct LearnedEpisode {
    pub frames: Vec<LearnedFrame>,
    pub win: bool,
    pub hp: i32,
    pub steps: usize,
    pub reward: f64,
}

#[derive(Clone, Debug)]
pub struct LearnedPolicy {
    q: BTreeMap<u32, Vec<f64>>,
    actions: usize,
    pub train_win_rate: f32,
    pub train_episodes: usize,
    pub random_win_rate: f32,
    pub random_median_steps: f32,
}

impl LearnedPolicy {
    /// Greedy action among valid relations. Completed objects are masked so a
    /// finished relation can never absorb the remaining decision steps.
    pub fn best_action(&self, state: u32, valid: &[usize]) -> usize {
        let zero = vec![0.0; self.actions];
        let values = self.q.get(&state).unwrap_or(&zero);
        valid
            .iter()
            .copied()
            .max_by(|left, right| values[*left].total_cmp(&values[*right]))
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
struct Sim {
    actor: [f32; 2],
    yaw: f32,
    hp: i32,
    enemy: [f32; 2],
    enemy_hp: i32,
    enemy_damage: u32,
    attack_cooldown: u32,
    objects: Vec<SimObject>,
    min: [f32; 2],
    max: [f32; 2],
    floor: f32,
}

impl Sim {
    fn new(interactables: &[Interactable], room_min: [f32; 3], room_max: [f32; 3]) -> Self {
        let objects: Vec<SimObject> = interactables
            .iter()
            .map(|object| SimObject {
                position: object.position,
                radius: object.radius,
                action: object.action,
                done: false,
            })
            .collect();
        let center = [
            0.5 * (room_min[0] + room_max[0]),
            0.5 * (room_min[2] + room_max[2]),
        ];
        Self {
            actor: center,
            yaw: std::f32::consts::PI,
            hp: 3,
            // Spawn the enemy inside the forward view, not between the actor
            // and the follow camera where it would fill the frame edge.
            enemy: [center[0] - 2.5, center[1] - 1.5],
            enemy_hp: 3,
            enemy_damage: 0,
            attack_cooldown: 0,
            objects,
            min: [room_min[0] + 0.3, room_min[2] + 0.3],
            max: [room_max[0] - 0.3, room_max[2] - 0.3],
            floor: room_min[1],
        }
    }

    fn actions(&self) -> usize {
        self.objects.len() + 1
    }

    fn enemy_action(&self) -> usize {
        self.objects.len()
    }

    fn valid(&self) -> Vec<usize> {
        let mut valid: Vec<usize> = self
            .objects
            .iter()
            .enumerate()
            .filter(|(_, object)| !object.done)
            .map(|(index, _)| index)
            .collect();
        if self.enemy_hp > 0 {
            valid.push(self.enemy_action());
        }
        valid
    }

    fn state(&self) -> u32 {
        let door =
            self.objects
                .iter()
                .any(|object| object.action == ActionKind::Door && object.done) as u32;
        let done = self.objects.iter().filter(|object| object.done).count() as u32;
        let enemy = (self.enemy_hp > 0) as u32;
        (self.hp.max(0) as u32) | (enemy << 2) | (door << 3) | (done << 4)
    }

    fn target(&self, action: usize) -> [f32; 2] {
        if action == self.enemy_action() {
            self.enemy
        } else {
            [
                self.objects[action].position[0],
                self.objects[action].position[2],
            ]
        }
    }

    fn dist(&self, position: [f32; 2]) -> f32 {
        let dx = position[0] - self.actor[0];
        let dz = position[1] - self.actor[1];
        (dx * dx + dz * dz).sqrt()
    }

    fn step(&mut self, action: usize) -> (f64, bool) {
        let mut reward = -0.01;
        let target = self.target(action);
        let before = self.dist(target);
        let desired = (target[0] - self.actor[0]).atan2(target[1] - self.actor[1]);
        let mut error = desired - self.yaw;
        while error > std::f32::consts::PI {
            error -= std::f32::consts::TAU;
        }
        while error < -std::f32::consts::PI {
            error += std::f32::consts::TAU;
        }
        self.yaw += (error * 2.5).clamp(-1.0, 1.0) * (1.0 / 30.0);
        let forward = if error.abs() > 0.8 { 0.25 } else { 1.0 };
        let speed = 2.0 * forward / 30.0;
        let mut next = [
            self.actor[0] + self.yaw.sin() * speed,
            self.actor[1] + self.yaw.cos() * speed,
        ];
        // A closed door blocks crossing its z plane within the interaction span.
        if let Some(door) = self
            .objects
            .iter()
            .find(|object| object.action == ActionKind::Door && !object.done)
            && (next[0] - door.position[0]).abs() <= door.radius
            && self.actor[1] > door.position[2]
            && next[1] < door.position[2] + 0.35
        {
            next[1] = door.position[2] + 0.35;
        }
        self.actor = next;
        reward += 0.02 * (before - self.dist(target)) as f64;

        if self.attack_cooldown > 0 {
            self.attack_cooldown -= 1;
        }
        if self.enemy_damage > 0 {
            self.enemy_damage -= 1;
        } else if self.enemy_hp > 0 {
            let dx = self.actor[0] - self.enemy[0];
            let dz = self.actor[1] - self.enemy[1];
            if (dx * dx + dz * dz).sqrt() < 1.0 {
                self.hp -= 1;
                self.enemy_damage = 30;
                reward -= 1.0;
            }
        }
        if action == self.enemy_action() {
            if self.enemy_hp > 0 && self.dist(self.enemy) < 1.3 && self.attack_cooldown == 0 {
                self.enemy_hp -= 1;
                self.attack_cooldown = 12;
                reward += 0.5;
                if self.enemy_hp == 0 {
                    reward += 20.0;
                }
            }
        } else if !self.objects[action].done && self.dist(target) < self.objects[action].radius {
            self.objects[action].done = true;
            reward += 10.0;
        }
        let done =
            self.hp <= 0 || (self.enemy_hp <= 0 && self.objects.iter().all(|object| object.done));
        if self.hp <= 0 {
            reward -= 50.0;
        }
        (reward, done)
    }
}

fn run(policy: &LearnedPolicy, sim: &Sim) -> LearnedEpisode {
    let mut sim = sim.clone();
    let mut frames = Vec::new();
    let mut reward = 0.0;
    let mut state = sim.state();
    for step in 0..280usize {
        let action = policy.best_action(state, &sim.valid());
        let (step_reward, done) = sim.step(action);
        reward += step_reward;
        frames.push(LearnedFrame {
            actor: [sim.actor[0], sim.floor, sim.actor[1]],
            yaw: sim.yaw,
            objects: sim
                .objects
                .iter()
                .map(|object| (object.position, object.action, object.done))
                .collect(),
            enemy: (sim.enemy_hp > 0)
                .then(|| ([sim.enemy[0], sim.floor, sim.enemy[1]], sim.enemy_hp)),
            hp: sim.hp,
            done: sim.objects.iter().filter(|object| object.done).count(),
        });
        state = sim.state();
        if done {
            return LearnedEpisode {
                frames,
                win: sim.hp > 0 && sim.enemy_hp <= 0,
                hp: sim.hp,
                steps: step + 1,
                reward,
            };
        }
    }
    LearnedEpisode {
        frames,
        win: false,
        hp: sim.hp,
        steps: 280,
        reward,
    }
}

/// Train a tabular policy over the session relations and return a greedy
/// episode for rendering.
pub fn train_and_record(
    interactables: &[Interactable],
    room_min: [f32; 3],
    room_max: [f32; 3],
    episodes: usize,
    seed: u64,
) -> (LearnedPolicy, LearnedEpisode) {
    let base = Sim::new(interactables, room_min, room_max);
    let actions = base.actions();
    let mut q: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    let mut state = seed;
    let mut wins = 0usize;
    for episode in 0..episodes {
        let mut sim = base.clone();
        let mut current = sim.state();
        let epsilon = (0.35 * (1.0 - episode as f64 / episodes as f64) + 0.05).max(0.05);
        for _ in 0..280usize {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let explore = ((state >> 40) as f64) / ((1u64 << 24) as f64) < epsilon;
            let valid = sim.valid();
            let action = if explore {
                valid[((state >> 20) as usize) % valid.len()]
            } else {
                let zero = vec![0.0; actions];
                let values = q.get(&current).unwrap_or(&zero);
                valid
                    .iter()
                    .copied()
                    .max_by(|left, right| values[*left].total_cmp(&values[*right]))
                    .unwrap_or(0)
            };
            let (reward, done) = sim.step(action);
            let next = sim.state();
            let zero = vec![0.0; actions];
            let next_best = q
                .get(&next)
                .unwrap_or(&zero)
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max);
            let values = q.entry(current).or_insert_with(|| vec![0.0; actions]);
            values[action] += 0.2 * (reward + 0.95 * next_best - values[action]);
            current = next;
            if done {
                if sim.hp > 0 && sim.enemy_hp <= 0 {
                    wins += 1;
                }
                break;
            }
        }
    }
    // Negative control: uniform random valid actions over the same simulator.
    let mut rng = seed ^ 0x5d_e3_9a_71;
    let mut random_wins = 0usize;
    let mut random_steps = Vec::new();
    for _ in 0..200 {
        let mut sim = base.clone();
        for step in 0..280usize {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let valid = sim.valid();
            let action = valid[((rng >> 20) as usize) % valid.len()];
            let (_, done) = sim.step(action);
            if done {
                if sim.hp > 0 && sim.enemy_hp <= 0 {
                    random_wins += 1;
                    random_steps.push((step + 1) as f32);
                }
                break;
            }
        }
    }
    random_steps.sort_by(f32::total_cmp);
    let random_median_steps = if random_steps.is_empty() {
        f32::NAN
    } else {
        random_steps[random_steps.len() / 2]
    };
    let policy = LearnedPolicy {
        q,
        actions,
        train_win_rate: wins as f32 / episodes.max(1) as f32,
        train_episodes: episodes,
        random_win_rate: random_wins as f32 / 200.0,
        random_median_steps,
    };
    let episode = run(&policy, &base);
    (policy, episode)
}

/// Capsule for a learned-session object.
pub fn object_capsule(position: [f32; 3], action: ActionKind, done: bool) -> Option<Capsule> {
    let color = match action {
        ActionKind::Toggle => [0.20, 0.45, 1.0],
        ActionKind::Cycle => [0.25, 0.95, 0.45],
        ActionKind::Pickup => [0.95, 0.85, 0.20],
        ActionKind::Door => [0.85, 0.15, 0.15],
        ActionKind::Exit => [0.20, 0.90, 0.75],
    };
    if action == ActionKind::Pickup && done {
        return None;
    }
    if action == ActionKind::Door && done {
        return Some(Capsule::new(
            [position[0] + 1.4, position[1] + 0.4, position[2]],
            [position[0] + 1.4, position[1] + 1.1, position[2]],
            0.16,
            [0.15, 0.85, 0.35],
            0.6,
        ));
    }
    Some(Capsule::new(
        [position[0], position[1] + 0.4, position[2]],
        [position[0], position[1] + 1.1, position[2]],
        0.16,
        color,
        if action == ActionKind::Pickup {
            0.8
        } else {
            0.3
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> Vec<Interactable> {
        vec![
            Interactable {
                position: [0.0, 0.0, -1.5],
                radius: 1.5,
                action: ActionKind::Toggle,
                state: 0,
                span: 0.0,
            },
            Interactable {
                position: [2.2, 0.0, 0.0],
                radius: 1.4,
                action: ActionKind::Cycle,
                state: 0,
                span: 0.0,
            },
            Interactable {
                position: [-2.2, 0.0, 1.2],
                radius: 1.4,
                action: ActionKind::Toggle,
                state: 0,
                span: 0.0,
            },
            Interactable {
                position: [0.8, 0.0, -3.0],
                radius: 1.4,
                action: ActionKind::Pickup,
                state: 0,
                span: 0.0,
            },
            Interactable {
                position: [0.0, 0.0, -2.0],
                radius: 1.5,
                action: ActionKind::Door,
                state: 0,
                span: 1.2,
            },
        ]
    }

    #[test]
    fn greedy_policy_wins_deterministically() {
        let room_min = [-5.05, -0.05, -4.05];
        let room_max = [5.05, 4.05, 4.05];
        let (policy, episode) = train_and_record(&fixtures(), room_min, room_max, 2000, 7);
        assert!(
            episode.win,
            "hp {} steps {} reward {}",
            episode.hp, episode.steps, episode.reward
        );
        assert_eq!(episode.frames.last().unwrap().done, 5);
        assert!(episode.steps < 280, "steps {}", episode.steps);
        assert!(policy.train_win_rate > 0.7, "{}", policy.train_win_rate);
        assert!(policy.random_win_rate < 0.3, "{}", policy.random_win_rate);
        let (_, again) = train_and_record(&fixtures(), room_min, room_max, 2000, 7);
        assert_eq!(again.steps, episode.steps);
        assert_eq!(again.reward.to_bits(), episode.reward.to_bits());
    }
}

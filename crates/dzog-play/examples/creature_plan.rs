//! Emit a humanoid body plan as style data.
//!
//! The engine ships no named family; this tool is how a build becomes a
//! bundle `style` section. Usage: `creature_plan [guard|brute]`.

use dzog_play::body::{HumanoidBuild, humanoid_plan};

fn main() {
    let build = match std::env::args().nth(1).as_deref() {
        Some("guard") => HumanoidBuild::guard(),
        Some("brute") => HumanoidBuild::brute(),
        _ => HumanoidBuild::default(),
    };
    let plan = humanoid_plan(build);
    println!("{}", serde_json::to_string_pretty(&plan).unwrap());
}

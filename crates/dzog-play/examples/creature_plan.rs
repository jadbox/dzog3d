//! Emit a humanoid body plan as style data.
//!
//! The engine ships no named family; this tool is how a build becomes a
//! bundle `style` section. Usage: `creature_plan [guard|brute]`.

use dzog_play::body::{HumanoidBuild, humanoid_plan, orb_plan};

fn main() {
    let argument = std::env::args().nth(1);
    let plan = if argument.as_deref() == Some("orb") {
        orb_plan()
    } else {
        let build = match argument.as_deref() {
            Some("guard") => HumanoidBuild::guard(),
            Some("brute") => HumanoidBuild::brute(),
            Some("imp") => HumanoidBuild::imp(),
            _ => HumanoidBuild::default(),
        };
        humanoid_plan(build)
    };
    println!("{}", serde_json::to_string_pretty(&plan).unwrap());
}

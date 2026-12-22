//! Deterministic shader-size budget for `room.wgsl`.
//!
//! The driver JIT (tens of seconds cold, cached after) is not a usable
//! regression signal, but the module the driver receives is. This probe parses
//! the shader and reports the IR it must lower: functions, expressions and
//! statements, plus naga's own front-end time.
//!
//! ```text
//! cargo run -q -p rheo-dzog-render --profile fast --example shader_cost
//! cargo run -q -p rheo-dzog-render --profile fast --example shader_cost -- path/to/room.wgsl
//! ```
//!
//! `scripts/timing.sh` records this beside the warm frame p95, so a shader edit
//! that adds work shows up even when the GPU clock hides it.

use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1);
    let source = match &path {
        Some(path) => std::fs::read_to_string(path).expect("shader path"),
        None => rheo_dzog_render::room::room_shader_source(),
    };
    let started = Instant::now();
    let module = naga::front::wgsl::parse_str(&source).expect("room shader must parse");
    let parse_ms = started.elapsed().as_secs_f64() * 1000.0;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("room shader must validate");
    let validate_ms = started.elapsed().as_secs_f64() * 1000.0 - parse_ms;

    let functions = module.functions.iter().count();
    let mut expressions = 0usize;
    let mut statements = 0usize;
    for (_, function) in module.functions.iter() {
        expressions += function.expressions.iter().count();
        statements += count_statements(&function.body);
    }
    for entry in module.entry_points.iter() {
        expressions += entry.function.expressions.iter().count();
        statements += count_statements(&entry.function.body);
    }
    println!(
        "shader_cost: lines {} functions {functions} expressions {expressions} statements {statements} parse {parse_ms:.1} ms validate {validate_ms:.1} ms",
        source.lines().count()
    );
}

fn count_statements(block: &naga::Block) -> usize {
    block
        .iter()
        .map(|statement| {
            1 + match statement {
                naga::Statement::Block(block) => count_statements(block),
                naga::Statement::If { accept, reject, .. } => {
                    count_statements(accept) + count_statements(reject)
                }
                naga::Statement::Switch { cases, .. } => {
                    cases.iter().map(|case| count_statements(&case.body)).sum()
                }
                naga::Statement::Loop {
                    body, continuing, ..
                } => count_statements(body) + count_statements(continuing),
                _ => 0,
            }
        })
        .sum()
}

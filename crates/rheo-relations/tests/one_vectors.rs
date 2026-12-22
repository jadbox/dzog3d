//! One vector definition: `dot`/`cross` were duplicated in `rheo-relations` and
//! `dzog-tool/src/scene.rs`. The `dzog-tool` uses the `rheo-relations` functions;
//! the one-definition gate is red before (2 each) and green after (1 each).

const REL: &str = include_str!("../src/lib.rs");
const CLI: &str = include_str!("../../dzog-tool/src/scene.rs");

#[test]
fn one_vector_definition() {
    let dot = REL.matches("fn dot(").count() + CLI.matches("fn dot(").count();
    let cross = REL.matches("fn cross(").count() + CLI.matches("fn cross(").count();
    assert_eq!(dot, 1, "duplicate `dot` definitions: {dot}");
    assert_eq!(cross, 1, "duplicate `cross` definitions: {cross}");
}

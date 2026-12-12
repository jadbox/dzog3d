//! Write the fitted pavilion family as a HOLN bundle section.
//!
//! usage: cargo run --profile fast -p rheo-dzog-render --example pavilion_holon -- out/pavilion.holn

use std::path::PathBuf;

use rheo_dzog_render::pavilion::{PavilionParams, pavilion_family};

fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/pavilion.holn"));
    let projection = pavilion_family(&PavilionParams::fitted())?;
    let pack = projection.complex.pack();
    std::fs::write(&path, pack.to_bytes())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    println!(
        "pavilion.holn: {} panels, {} capsules, {} regions, {} planes, dims {:?}, {} bytes",
        projection.stats.panels,
        projection.stats.capsules,
        projection.stats.regions,
        pack.plane_count,
        pack.dims,
        pack.to_bytes().len()
    );
    Ok(())
}

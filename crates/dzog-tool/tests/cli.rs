use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_dzog-tool")
}

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("dzog-tool-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

fn run(args: &[&str]) -> (bool, String, String) {
    let output = Command::new(bin()).args(args).output().unwrap();
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn pack_seed_unpack_and_inspect() {
    let dir = temp_dir("seed");
    let manifest = dir.join("manifest.json");
    write(
        &manifest,
        br#"{"fidelity":"inspired","source":{"video":"sources/film-run.mp4"}}"#,
    );
    let relations = dir.join("relations.json");
    let family = dir.join("family.json");
    let constraints = dir.join("constraints.json");
    let provenance = dir.join("provenance.json");
    write(&relations, br#"{"support":["ground"]}"#);
    write(&family, br#"{"id":"pavilion"}"#);
    write(&constraints, br#"{"must_match":["ground/support"]}"#);
    write(&provenance, br#"{"channel":"observed"}"#);
    let bundle = dir.join("seed.rheob");
    let (ok, _, err) = run(&[
        "bundle",
        "pack",
        "--seed",
        "--manifest",
        manifest.to_str().unwrap(),
        "--out",
        bundle.to_str().unwrap(),
        "--section",
        &format!("relations=inferred={}", relations.display()),
        "--section",
        &format!("family=inferred={}", family.display()),
        "--section",
        &format!("constraints=design={}", constraints.display()),
        "--section",
        &format!("provenance=primary={}", provenance.display()),
    ]);
    assert!(ok, "{err}");
    let (ok, manifest_out, err) = run(&["bundle", "manifest", bundle.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(manifest_out.contains("ecrs/procedural/1"));
    let (ok, inspect_out, err) = run(&["bundle", "inspect", bundle.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(inspect_out.contains("relations"));
    assert!(inspect_out.contains("family"));
    let unpacked = dir.join("unpacked");
    let (ok, _, err) = run(&[
        "bundle",
        "unpack",
        bundle.to_str().unwrap(),
        unpacked.to_str().unwrap(),
    ]);
    assert!(ok, "{err}");
    assert!(unpacked.join("manifest.json").exists());
    assert!(unpacked.join("sections/relations.bin").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn seed_pack_rejects_replay_sections() {
    let dir = temp_dir("replay");
    let manifest = dir.join("manifest.json");
    write(&manifest, br#"{"fidelity":"inspired"}"#);
    let frames = dir.join("frames.bin");
    write(&frames, b"frames");
    let bundle = dir.join("bad.rheob");
    let (ok, _, err) = run(&[
        "bundle",
        "pack",
        "--seed",
        "--manifest",
        manifest.to_str().unwrap(),
        "--out",
        bundle.to_str().unwrap(),
        "--section",
        &format!("frames=record={}", frames.display()),
    ]);
    assert!(!ok);
    assert!(err.contains("replay") || err.contains("required"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn legacy_bundle_manifest_reads_when_present() {
    let path = "/mnt/storage/opencode/migration_fixtures/legacy_mario_truth.rheob";
    if !Path::new(path).exists() {
        return;
    }
    let (ok, out, err) = run(&["bundle", "manifest", path]);
    assert!(ok, "{err}");
    assert!(out.contains("\"projection\": \"plane\""));
}

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("rheo-cli-{}-{name}", std::process::id()));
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

#[test]
fn ingest_film_run_evidence_when_present() {
    let model = "/mnt/storage/opencode/ecrs_film/sparse/0";
    if !Path::new(model).exists() {
        return;
    }
    let dir = temp_dir("ingest");
    let out = dir.join("film_evidence.json");
    let (ok, stdout, stderr) = run(&[
        "ingest",
        "evidence",
        "--model",
        model,
        "--out",
        out.to_str().unwrap(),
        "--scale",
        "0.8369",
        "--camera-height",
        "1.6",
        "--source",
        "sources/film-run.mp4",
    ]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("64 cameras"));
    let evidence: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(evidence["schema"], "ecrs/evidence/1");
    assert_eq!(evidence["cameras"].as_array().unwrap().len(), 64);
    assert_eq!(evidence["points"].as_array().unwrap().len(), 19854);
    let observations: usize = evidence["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| point["observations"].as_array().map_or(0, Vec::len))
        .sum();
    assert_eq!(observations, 111415);
    assert_eq!(evidence["cameras"][0]["name"], "frame_0000.png");
    assert_eq!(evidence["cameras"][32]["name"], "frame_0032.png");
    let (ok, out, err) = run(&[
        "evaluate",
        "reprojection",
        "--evidence",
        out.to_str().unwrap(),
        "--split",
        "holdout",
    ]);
    assert!(ok, "{err}");
    assert!(out.contains("observations"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ingest_sfm_reuses_a_registered_workdir() {
    let work = "/mnt/storage/opencode/ecrs_film";
    if !Path::new(work).join("sparse/0").exists() {
        return;
    }
    let dir = temp_dir("sfm");
    let out = dir.join("sfm_evidence.json");
    let (ok, stdout, stderr) = run(&[
        "ingest",
        "sfm",
        "--work",
        work,
        "--images",
        &format!("{work}/frames"),
        "--out",
        out.to_str().unwrap(),
        "--scale",
        "0.8369",
        "--camera-height",
        "1.6",
        "--source",
        "sources/film-run.mp4",
    ]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("64 registered"));
    let evidence: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(evidence["cameras"].as_array().unwrap().len(), 64);
    assert_eq!(evidence["points"].as_array().unwrap().len(), 19854);
    let _ = std::fs::remove_dir_all(&dir);
}

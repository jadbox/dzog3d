#!/usr/bin/env python3
"""C4 observer-perfect gate for real video-seed worlds.

One deterministic gate over Q2 RTX + Wolf3D observed captures and synthetic
controls: per-view projection residuals/ranks, observer mask provenance and
coverage, whole-video biome parity, held-out audit coverage/contact-sign,
determinism, and different-game controls. Writes report.json + summary.md.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
TOOL = ROOT / "target/fast/dzog-tool"
TMP = Path(os.environ.get("OBSERVER_GATE_WORK", "/tmp/opencode/observer_perfect_gate"))
OUT = Path(os.environ.get("OBSERVER_GATE_DIR", "/mnt/storage/opencode/observer_gate"))

# Named observer thresholds: the gate records a measured failure, never hides
# it. Values are generic evidence-quality floors, not game/style branches.
MIN_CONFIDENCE = 0.5
MAX_HELD_OUT_RMS_PX = 1.0
MIN_OBSERVABILITY = 0.5
# Planar/2.5D captures have fewer observable 3D motion directions; keep a
# lower floor once the model explicitly declines Full3D.
MIN_PLANAR_OBSERVABILITY = 0.25
MIN_COVERAGE = 0.5
MAX_MASK_COVERAGE = 0.5
MIN_AUDIT_ENVELOPE = 0.99
MIN_AUDIT_CONTACT_SIGN = 0.95
MAX_AUDIT_PLANE_RMS_M = 0.5


def run(cmd: list[str], timeout: float = 300.0) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
        return p.returncode, p.stdout, p.stderr, time.perf_counter() - t0
    except subprocess.TimeoutExpired as error:
        return 124, "", f"TIMEOUT {error}", time.perf_counter() - t0


def json_cmd(args: list[str]) -> tuple[dict | list, bytes, float]:
    rc, out, err, elapsed = run([str(GEN), *args])
    if rc != 0:
        raise RuntimeError(f"{' '.join(args[:2])} failed: {(err or out)[-400:]}")
    try:
        parsed = json.loads(out)
    except json.JSONDecodeError as error:
        raise RuntimeError(f"{' '.join(args[:2])} invalid json: {error}")
    return parsed, out.encode(), elapsed


def unpack_bundle(bundle: Path, target: Path) -> None:
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    rc, out, err, _ = run([str(TOOL), "bundle", "unpack", str(bundle), str(target)], 180)
    if rc != 0:
        raise RuntimeError(f"bundle unpack failed: {(err or out)[-300:]}")


def parse_audit(text: str) -> dict:
    out: dict = {}
    m = re.search(
        r"coverage ([0-9.]+) raw \(([0-9]+) / ([0-9]+) cells\); envelope ([0-9.]+) \(([0-9]+) / ([0-9]+)\)",
        text,
    )
    if m:
        out["raw_coverage"] = float(m.group(1))
        out["envelope_coverage"] = float(m.group(4))
        out["cells"] = int(m.group(3))
    m = re.search(r"contact-sign agreement ([0-9.]+) \(([0-9]+) / ([0-9]+)\)", text)
    if m:
        out["contact_sign_agreement"] = float(m.group(1))
    m = re.search(r"plane rms ([0-9.]+) m", text)
    if m:
        out["plane_rms_m"] = float(m.group(1))
    m = re.search(r"holdout: (\d+) views, (\d+) samples, (\d+) cells", text)
    if m:
        out["holdout_views"] = int(m.group(1))
        out["holdout_samples"] = int(m.group(2))
        out["holdout_cells"] = int(m.group(3))
    return out


def digest_hex(value) -> str | None:
    if isinstance(value, list):
        return bytes(int(v) & 0xff for v in value).hex()
    return value


def biome_signature(seed: dict) -> dict:
    biome = seed.get("biome") or {}
    regions = biome.get("regions") or []
    contacts = biome.get("contacts") or []
    motors = biome.get("motors") or []
    return {
        "present": bool(biome),
        "regions": len(regions),
        "contacts": len(contacts),
        "motors": len(motors),
        "source_digest": digest_hex(biome.get("source_digest")),
        "observer_digest": digest_hex(biome.get("observer_digest")),
        "seed_source_digest": digest_hex(seed.get("source_digest")),
        "materials": [r.get("materials") for r in regions[:8]],
        "apertures": [r.get("aperture") for r in regions[:8]],
    }


def inspect_world(label: str, bundle: Path, work: Path) -> tuple[dict, bytes]:
    work.mkdir(parents=True, exist_ok=True)
    assess, assess_bytes, assess_s = json_cmd(["seed", "assess", str(bundle), "--json"])
    observe, observe_bytes, observe_s = json_cmd(["seed", "observe", str(bundle), "--json"])
    assess_again, assess_bytes_2, _ = json_cmd(["seed", "assess", str(bundle), "--json"])
    observe_again, observe_bytes_2, _ = json_cmd(["seed", "observe", str(bundle), "--json"])
    deterministic = assess_bytes == assess_bytes_2 and observe_bytes == observe_bytes_2

    unfolded = work / f"{label}_unfolded.lvl"
    rc, out, err, unfold_s = run(
        [str(GEN), "--unfold-scene", str(bundle), str(unfolded)], timeout=300
    )
    unfold_ok = rc == 0 and unfolded.exists()
    biome = {}
    biome_observer_match = False
    biome_region_match = False
    observer_contract = "none"
    seed_hash = ""
    if unfold_ok:
        packed = work / f"{label}_unpack"
        unpack_bundle(unfolded, packed)
        seed_path = packed / "sections" / "implicate.bin"
        if seed_path.exists():
            seed_hash = hashlib.sha256(seed_path.read_bytes()).hexdigest()[:12]
            rc_i, out_i, err_i, _ = run(
                [str(GEN), "seed", "inspect", str(seed_path), "--json"], timeout=120
            )
            if rc_i == 0:
                seed = json.loads(out_i)
                biome = biome_signature(seed)
                world_path = packed / "sections" / "observed__world.bin"
                rooms_path = packed / "sections" / "observed__rooms.bin"
                if world_path.exists() and biome.get("present"):
                    world_bytes = world_path.read_bytes()
                    try:
                        world = json.loads(world_bytes.decode())
                    except Exception:
                        world = {}
                    expected_obs = hashlib.sha256(world_bytes).hexdigest()
                    biome_observer_match = (
                        expected_obs == biome.get("observer_digest")
                        and biome.get("seed_source_digest") == biome.get("source_digest")
                    )
                    world_regions = len(world.get("regions") or [])
                    biome_region_match = biome.get("regions") == world_regions and world_regions > 0
                    observer_contract = "observed_world"
                elif rooms_path.exists() and biome.get("present"):
                    rooms_bytes = rooms_path.read_bytes()
                    expected_obs = hashlib.sha256(rooms_bytes).hexdigest()
                    biome_observer_match = (
                        expected_obs == biome.get("observer_digest")
                        and biome.get("seed_source_digest") == biome.get("source_digest")
                    )
                    room_count = int.from_bytes(rooms_bytes[8:12], "little")
                    biome_region_match = biome.get("regions") == room_count and room_count > 0
                    observer_contract = "observed_rooms"

    frames = observe.get("frames") or []
    mask_provenances = {
        (f.get("mask") or {}).get("provenance") for f in frames
    }
    intervals = observe.get("intervals") or []
    frames_coverage = [float(f.get("coverage") or 0.0) for f in frames]
    top_hyp = ((assess.get("projection_hypotheses") or [{}])[0]) if isinstance(assess, dict) else {}
    observability = observe.get("observability")
    audit = {}
    seed_path = work / f"{label}_unpack" / "sections" / "implicate.bin"
    if unfold_ok and seed_path.exists():
        rc_a, out_a, err_a, audit_s = run(
            [str(GEN), "seed", "audit", str(bundle), str(seed_path)], timeout=300
        )
        if rc_a == 0:
            audit = parse_audit(out_a)
            audit["seconds"] = round(audit_s, 2)
        else:
            audit["error"] = (err_a or out_a)[-300:]
    elif not unfold_ok:
        audit["error"] = (err or out)[-300:]
    else:
        audit["error"] = "unfolded seed missing"

    evidence = {
        "label": label,
        "bundle": str(bundle),
        "unfolded_bundle": str(unfolded) if unfold_ok else None,
        "seconds": {
            "assess": round(assess_s, 2),
            "observe": round(observe_s, 2),
            "unfold": round(unfold_s, 2),
        },
        "deterministic_assess_observe": deterministic,
        "assess": {
            "views": assess.get("views"),
            "points": assess.get("points"),
            "confidence": assess.get("confidence"),
            "refusal": assess.get("refusal"),
            "center_w": assess.get("center_w"),
            "plane_rank": assess.get("plane_rank"),
            "geometry_rank": assess.get("geometry_rank"),
            "motion_rank": assess.get("motion_rank"),
            "depth_spread_ratio": assess.get("depth_spread_ratio"),
            "baseline_ratio": assess.get("baseline_ratio"),
            "multi_view_tracks": assess.get("multi_view_tracks"),
            "full3d_observable": assess.get("full3d_observable"),
            "perspective_rms_px": assess.get("perspective_rms_px"),
            "affine_rms_px": assess.get("affine_rms_px"),
            "incidence_rms_m": assess.get("incidence_rms_m"),
            "whitened_rank": (assess.get("whitened_observability") or {}).get("rank"),
            "top_hypothesis": top_hyp.get("kind"),
            "heldout_rms_px": top_hyp.get("heldout_rms_px"),
            "train_rms_px": top_hyp.get("train_rms_px"),
        },
        "observer": {
            "frames": len(frames),
            "refusal": observe.get("refusal"),
            "provenance": observe.get("provenance"),
            "coverage": observe.get("coverage"),
            "mask_coverage": observe.get("mask_coverage"),
            "observability": observability,
            "route_closure": observe.get("route_closure"),
            "cycle_detected": observe.get("cycle_detected"),
            "cycle_closure": observe.get("cycle_closure"),
            "intervals": len(intervals),
            "all_intervals_continuous": bool(intervals) and all(i.get("continuous") for i in intervals),
            "min_frame_coverage": min(frames_coverage) if frames_coverage else 0.0,
            "mask_provenances": sorted(str(p) for p in mask_provenances),
            "attachments": len(observe.get("attachments") or []),
            "layers": len(observe.get("layers") or []),
        },
        "biome": biome,
        "biome_checks": {
            "observer_contract": observer_contract,
            "observer_digest_matches_rooms": biome_observer_match,
            "region_count_matches_rooms": biome_region_match,
            "seed_sha256_12": seed_hash,
        },
        "audit": audit,
    }
    return evidence, observe_bytes


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--q2", default="/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl")
    parser.add_argument("--wolf", default="/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl")
    parser.add_argument("--out", default=str(OUT))
    args = parser.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    TMP.mkdir(parents=True, exist_ok=True)

    worlds = []
    observe_hashes = {}
    for label, path in (("q2_rtx", Path(args.q2)), ("wolf3d", Path(args.wolf))):
        if not path.exists():
            print(f"missing {label} bundle: {path}", file=sys.stderr)
            return 2
        evidence, obs_bytes = inspect_world(label, path, TMP / label)
        worlds.append(evidence)
        observe_hashes[label] = hashlib.sha256(obs_bytes).hexdigest()[:12]

    controls, _, _ = json_cmd(["seed", "capture-controls", "--json"])
    by_label = {row.get("label"): row for row in controls if isinstance(row, dict)}
    box = (by_label.get("synthetic_3d_perspective_box", {}).get("model") or {})
    planar = (by_label.get("synthetic_2d_planar", {}).get("model") or {})
    shuffle = (by_label.get("control_frame_shuffle", {}).get("model") or {})
    static_clip = (by_label.get("control_static_clip", {}).get("model") or {})
    refusal = (by_label.get("control_refusal_insufficient", {}).get("model") or {})

    checks: list[dict] = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    for w in worlds:
        label = w["label"]
        a = w["assess"]
        o = w["observer"]
        b = w["biome"]
        bc = w["biome_checks"]
        au = w["audit"]
        check(
            f"{label}: assessment has no refusal and meets confidence/held-out RMS",
            a["refusal"] is None
            and a["confidence"] is not None and a["confidence"] >= MIN_CONFIDENCE
            and a["heldout_rms_px"] is not None and a["heldout_rms_px"] < MAX_HELD_OUT_RMS_PX
            and a["train_rms_px"] is not None and a["train_rms_px"] < MAX_HELD_OUT_RMS_PX,
            f"views={a['views']} points={a['points']} conf={a['confidence']} "
            f"{a['top_hypothesis']} heldout={a['heldout_rms_px']} px",
        )
        check(
            f"{label}: declared capture dimensionality matches measured observability",
            a["whitened_rank"] is not None and a["whitened_rank"] >= 6
            and (not a.get("full3d_observable")
                 or (a["geometry_rank"] == 3 and a["plane_rank"] >= 2 and a["motion_rank"] >= 1))
            and a.get("confidence") is not None and a["confidence"] >= MIN_CONFIDENCE,
            f"ranks {a['plane_rank']}/{a['geometry_rank']}/{a['motion_rank']} "
            f"full3d={a.get('full3d_observable')} tracks={a.get('multi_view_tracks')} "
            f"spread={a.get('depth_spread_ratio')} baseline={a.get('baseline_ratio')} "
            f"conf={a.get('confidence')} whitened={a['whitened_rank']}",
        )
        required_observability = (
            MIN_OBSERVABILITY if a.get("full3d_observable") else MIN_PLANAR_OBSERVABILITY
        )
        check(
            f"{label}: observer record coverage/observability/continuity/provenance",
            o["refusal"] is None
            and o["coverage"] >= MIN_COVERAGE
            and o["mask_coverage"] <= MAX_MASK_COVERAGE
            and o["observability"] >= required_observability
            and o["all_intervals_continuous"]
            and o["provenance"] == "inferred"
            and o["mask_provenances"] == ["inferred"],
            f"frames={o['frames']} cov={o['coverage']:.3f} mask={o['mask_coverage']:.3f} "
            f"obs={o['observability']:.3f} (min {required_observability}) intervals={o['intervals']} "
            f"mask_prov={o['mask_provenances']}",
        )
        check(
            f"{label}: biome record present, digests and region count match observed world",
            b.get("present") and b.get("regions", 0) > 0
            and bc["observer_digest_matches_rooms"] and bc["region_count_matches_rooms"],
            f"contract={bc.get('observer_contract')} regions={b.get('regions')} "
            f"contacts={b.get('contacts')} motors={b.get('motors')} "
            f"source={str(b.get('source_digest'))[:12]} observer={str(b.get('observer_digest'))[:12]}",
        )
        check(
            f"{label}: held-out audit coverage/contact-sign/plane residual",
            au.get("envelope_coverage", 0.0) >= MIN_AUDIT_ENVELOPE
            and au.get("contact_sign_agreement", 0.0) >= MIN_AUDIT_CONTACT_SIGN
            and au.get("plane_rms_m", 999.0) <= MAX_AUDIT_PLANE_RMS_M,
            f"envelope={au.get('envelope_coverage')} sign={au.get('contact_sign_agreement')} "
            f"plane_rms={au.get('plane_rms_m')} m",
        )
        check(
            f"{label}: assess/observe deterministic byte-identical repeat",
            w["deterministic_assess_observe"],
            f"observe_sha={observe_hashes[label]}",
        )

    q2, wolf = worlds
    check(
        "different-game control: Q2 RTX and Wolf biome/source invariants differ",
        q2["biome"].get("observer_digest") != wolf["biome"].get("observer_digest")
        and q2["biome"].get("regions") != wolf["biome"].get("regions")
        and q2["biome"].get("materials") != wolf["biome"].get("materials")
        and q2["biome"].get("source_digest") != wolf["biome"].get("source_digest"),
        f"Q2 regions/contacts={q2['biome'].get('regions')}/{q2['biome'].get('contacts')} "
        f"source={str(q2['biome'].get('source_digest'))[:12]} "
        f"Wolf={wolf['biome'].get('regions')}/{wolf['biome'].get('contacts')} "
        f"source={str(wolf['biome'].get('source_digest'))[:12]}",
    )
    check(
        "flat-depth Wolf baseline is not claimed Full3D while Q2 is",
        q2["assess"].get("full3d_observable") is True
        and wolf["assess"].get("full3d_observable") is False,
        f"q2={q2['assess'].get('full3d_observable')} wolf={wolf['assess'].get('full3d_observable')}",
    )
    check(
        "synthetic 3D box vs planar 2D control geometry/top hypothesis",
        box.get("geometry_rank") == 3 and planar.get("geometry_rank") == 2,
        f"box geom={box.get('geometry_rank')} planar={planar.get('geometry_rank')}",
    )
    check(
        "static-clip control has motion rank 0",
        static_clip.get("motion_rank") == 0 and box.get("motion_rank", 0) >= 2,
        f"static motion={static_clip.get('motion_rank')} box={box.get('motion_rank')}",
    )
    check(
        "frame-shuffle control preserves capture ranks/center/confidence",
        shuffle.get("geometry_rank") == box.get("geometry_rank")
        and abs(float(shuffle.get("center_w", 0)) - float(box.get("center_w", 0))) < 0.01
        and abs(float(shuffle.get("confidence", 0)) - float(box.get("confidence", 0))) < 0.01,
        f"shuffle geom={shuffle.get('geometry_rank')} center={shuffle.get('center_w')}",
    )
    check(
        "insufficient-evidence control refuses explicitly",
        bool(refusal.get("refusal")),
        str(refusal.get("refusal")),
    )

    report = {
        "schema": "observer-perfect-gate/1",
        "harness": "scripts/observer_perfect_gate.py",
        "thresholds": {
            "min_confidence": MIN_CONFIDENCE,
            "max_heldout_rms_px": MAX_HELD_OUT_RMS_PX,
            "min_observability": MIN_OBSERVABILITY,
            "min_planar_observability": MIN_PLANAR_OBSERVABILITY,
            "min_coverage": MIN_COVERAGE,
            "max_mask_coverage": MAX_MASK_COVERAGE,
            "min_audit_envelope": MIN_AUDIT_ENVELOPE,
            "min_audit_contact_sign": MIN_AUDIT_CONTACT_SIGN,
            "max_audit_plane_rms_m": MAX_AUDIT_PLANE_RMS_M,
        },
        "worlds": worlds,
        "controls": controls,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# Observer-perfect gate (C4)", "",
        f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**",
    ]
    for w in worlds:
        a, o, b, au = w["assess"], w["observer"], w["biome"], w["audit"]
        lines += [
            f"- **{w['label']}**: views {a['views']}, points {a['points']}, conf {a['confidence']:.3f}, "
            f"{a['top_hypothesis']} heldout {a['heldout_rms_px']:.4g} px, "
            f"coverage {o['coverage']:.3f}, mask {o['mask_coverage']:.3f}, observability {o['observability']:.3f}, "
            f"biome regions/contacts/motors {b.get('regions')}/{b.get('contacts')}/{b.get('motors')}, "
            f"audit envelope {au.get('envelope_coverage')} sign {au.get('contact_sign_agreement')} "
            f"plane {au.get('plane_rms_m')} m",
        ]
    lines += ["", "## Checks", ""]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    (out / "summary.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"report: {out / 'report.json'}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())

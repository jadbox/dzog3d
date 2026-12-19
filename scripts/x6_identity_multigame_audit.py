#!/usr/bin/env python3
"""Multi-game critical audit of the X6 visual-identity scorer.

Measures region-matched identity axes on every available canonical/probe game
(Q2 RTX, Wolf3D, Doom II, Raptor 2D) and the full cross-game matrix of
source-of-game-A vs render-of-game-B pairs. A flattering two-game score is
not evidence that the instrument identifies a game: same-game pairs must beat
every cross-game pair, and each axis must be checked for separability rather
than trusted from the composite alone.
"""
from __future__ import annotations

import io
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import source_fidelity_gate as sf  # noqa: E402
import x6_visual_identity_gate as gate  # noqa: E402

TOOL = ROOT / "target/fast/dzog-tool"
OUT = Path("/mnt/storage/opencode/truth_closure/x6_identity_multigame.json")
TMP = Path("/tmp/opencode/x6_identity_multigame")
SCHEMA = "rheo-x6-identity-multigame-audit/1"
MIN_CROSS_MARGIN = 0.05


def extract_obsv_frames(bundle: Path, dest: Path) -> None:
    dest.mkdir(parents=True, exist_ok=True)
    unpack = dest.parent / "obsv_unpack"
    if unpack.exists():
        shutil.rmtree(unpack)
    proc = subprocess.run(
        [str(TOOL), "bundle", "unpack", str(bundle), str(unpack)],
        capture_output=True, text=True, timeout=300,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"unpack failed: {(proc.stderr or proc.stdout)[-300:]}")
    raw = (unpack / "sections" / "evidence__appearance.bin").read_bytes()
    if len(raw) < 8 or raw[:4] != b"OBSV":
        raise RuntimeError("bundle has no OBSV evidence/appearance section")
    count = struct.unpack_from("<I", raw, 4)[0]
    off = 8
    for _ in range(count):
        nlen = struct.unpack_from("<I", raw, off + 28)[0]
        name = raw[off + 32:off + 32 + nlen].decode()
        off += 32 + nlen
        _w, _h, length = struct.unpack_from("<3I", raw, off)
        off += 12
        png = raw[off:off + length]
        off += length
        Image.open(io.BytesIO(png)).convert("RGB").save(dest / name)


def pairs_from_worlddata(label: str, inputs: dict) -> dict:
    data = sf.WorldData(label, inputs)
    data.load_frames()
    data.compute_metrics()
    res = sf.evaluate_world(data, no_sheets=True)
    rows = res["surface"]["material_evidence"]["regions"]
    pairs = []
    for row in rows:
        si = int(row["source_frame"]) % len(data.source_crops)
        ri = int(row["render_frame"]) % len(data.render_crops)
        pairs.append({
            "region": int(row["region"]),
            "src": data.source_crops[si],
            "ren": data.render_crops[ri],
        })
    return {
        "pairs": pairs,
        "src": data.source_crops,
        "ren": data.render_crops,
        "source_fidelity": res["score"]["overall"],
    }


def load_games() -> dict[str, dict]:
    games: dict[str, dict] = {}
    rep_path = Path("/mnt/storage/opencode/source_fidelity/source_fidelity.json")
    if rep_path.exists():
        rep = json.loads(rep_path.read_text())
        for label in ("q2_rtx", "wolf3d"):
            block = (rep.get("worlds") or {}).get(label)
            if not block:
                continue
            bundle = Path(block["bundle"])
            clip = Path(block["clip"])
            inputs = sf.collect_inputs(label, bundle, clip, TMP / "work")
            games[label] = pairs_from_worlddata(label, inputs)
    raptor = Path("/mnt/storage/opencode/world_build/raptor_2d_f6")
    if (raptor / "unfolded.lvl").exists() and (raptor / "clip_6s.mp4").exists():
        inputs = sf.collect_inputs(
            "raptor_2d", raptor / "unfolded.lvl", raptor / "clip_6s.mp4", TMP / "work"
        )
        games["raptor_2d"] = pairs_from_worlddata("raptor_2d", inputs)
    doom_base = Path("/mnt/storage/opencode/probes/doom2_x67e_base.lvl")
    doom_dir = Path("/mnt/storage/opencode/world_build/doom2_x67e")
    if doom_base.exists() and (doom_dir / "clip_6s.mp4").exists():
        tmp_root = TMP / "doom2"
        if tmp_root.exists():
            shutil.rmtree(tmp_root)
        (tmp_root / "work").mkdir(parents=True)
        extract_obsv_frames(doom_base, tmp_root / "work" / "level_frames")
        shutil.copy2(doom_base, tmp_root / "world.lvl")
        world, manifest, sha, section = sf.read_bundle(tmp_root / "world.lvl")
        report = json.loads((doom_dir / "observed_report.json").read_text())
        diag = json.loads((doom_dir / "diagnostics.json").read_text())
        trace = [
            json.loads(line)
            for line in (doom_dir / "play_trace.jsonl").read_text().splitlines()
            if line.strip()
        ]
        play_manifest = json.loads((doom_dir / "play_manifest.json").read_text())
        clip = doom_dir / "clip_6s.mp4"
        inputs = {
            "label": "doom2",
            "bundle": tmp_root / "world.lvl",
            "bundle_sha256": sha,
            "clip": clip,
            "clip_sha256": sf.sha256_file(clip),
            "world": world,
            "bundle_manifest": manifest,
            "section_world_sha256": section,
            "build_dir": doom_dir,
            "build_manifest": None,
            "build_candidates": [],
            "report_path": doom_dir / "observed_report.json",
            "report": report,
            "diagnostics_path": doom_dir / "diagnostics.json",
            "diagnostics": diag,
            "trace_path": doom_dir / "play_trace.jsonl",
            "trace": trace,
            "play_manifest_path": doom_dir / "play_manifest.json",
            "play_manifest": play_manifest,
            "cache": {"reused": False, "reasons": []},
        }
        games["doom2"] = pairs_from_worlddata("doom2", inputs)
    return games


def summarise(scored: dict) -> dict:
    return {
        k: round(float(scored[k]), 6)
        for k in (
            "visual_score",
            "palette_field",
            "motif_edge",
            "organic",
            "landmark_chroma",
            "regions",
        )
    }


def main() -> int:
    TMP.mkdir(parents=True, exist_ok=True)
    games = load_games()
    if len(games) < 2:
        print("multigame identity audit: fewer than two games available", file=sys.stderr)
        return 2
    names = list(games)
    matched = {name: gate.score_pairs(games[name]["pairs"]) for name in names}
    cross: dict[str, dict[str, dict]] = {}
    for target in names:
        cross[target] = {}
        target_pairs = games[target]["pairs"]
        for source in names:
            if source == target:
                continue
            source_pairs = games[source]["pairs"]
            pairs = [
                {
                    "region": 0,
                    "src": source_pairs[i % len(source_pairs)]["src"],
                    "ren": target_pairs[i % len(target_pairs)]["ren"],
                }
                for i in range(max(len(source_pairs), len(target_pairs)))
            ]
            cross[target][source] = gate.score_pairs(pairs)
    axes = ("visual_score", "palette_field", "motif_edge", "organic", "landmark_chroma")
    rows = {}
    checks = []
    for name in names:
        worst_source, worst = max(
            cross[name].items(), key=lambda kv: kv[1]["visual_score"]
        )
        margin = matched[name]["visual_score"] - worst["visual_score"]
        separate = {
            axis: round(
                matched[name][axis]
                - max(cross[name][s][axis] for s in cross[name]),
                6,
            )
            for axis in axes
        }
        rows[name] = {
            "regions": len(games[name]["pairs"]),
            "source_fidelity_overall": round(games[name]["source_fidelity"], 6),
            "matched": summarise(matched[name]),
            "worst_cross_game": worst_source,
            "worst_cross": summarise(worst),
            "visual_margin": round(margin, 6),
            "axis_margin_vs_worst_cross": separate,
        }
        checks.append({
            "label": f"{name}: matched visual score beats worst cross-game source by >= {MIN_CROSS_MARGIN:.2f}",
            "ok": margin >= MIN_CROSS_MARGIN,
            "detail": f"matched={matched[name]['visual_score']:.3f} "
            f"worst={worst_source}:{worst['visual_score']:.3f} margin={margin:.3f}",
        })
    # Critical axis audit: cross-game region-matched pairs must not reach the
    # matched mean on any identity axis; weak axes are recorded explicitly.
    weak_axes = []
    for axis in axes:
        cross_max = max(
            cross[t][s][axis] for t in names for s in cross[t]
        )
        matched_min = min(matched[n][axis] for n in names)
        if cross_max >= matched_min:
            weak_axes.append({
                "axis": axis,
                "matched_min": round(matched_min, 6),
                "cross_max": round(cross_max, 6),
                "cross_max_source": max(
                    ((t, s) for t in names for s in cross[t]),
                    key=lambda ts: cross[ts[0]][ts[1]][axis],
                ),
            })
    report = {
        "schema": SCHEMA,
        "pass": all(c["ok"] for c in checks),
        "games": names,
        "rows": rows,
        "cross_game": {
            target: {source: summarise(scored) for source, scored in block.items()}
            for target, block in cross.items()
        },
        "checks": checks,
        "critical_findings": {
            "weak_axes": weak_axes,
            "note": "Composite separation can pass while individual axes (organic, raw chroma, sometimes motif) score cross-game pairs near matched values; treat axis floors as sanity checks, not independent identity certificates.",
        },
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(report, indent=2) + "\n")
    print("multigame identity audit:")
    for name in names:
        r = rows[name]
        print(
            f"  {name:10s} matched={r['matched']['visual_score']:.3f} "
            f"worst_cross={r['worst_cross_game']}:{r['worst_cross']['visual_score']:.3f} "
            f"margin={r['visual_margin']:.3f} sf={r['source_fidelity_overall']:.3f}"
        )
    print(f"  weak axes: {[w['axis'] for w in weak_axes]}")
    print(f"  pass={report['pass']} -> {OUT}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())

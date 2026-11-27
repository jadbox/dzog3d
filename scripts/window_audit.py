#!/usr/bin/env python3
"""One-command window audit: reconstruction -> floor -> entities -> lift -> gates.

The mining workflow was a sequence of ad-hoc commands whose intermediate
numbers lived in different files. This runs the whole pipeline once and prints
the one table that decides a window:

    reconstruction   cameras/points/step   (is there a usable reconstruction?)
    floor            observed / unobserved (can the gauge be anchored?)
    entities         kind/motion/bbox/crop (what was seen?)
    lift             support/ride/parallax/trajectory/verdict (is it a body?)
    bodies           the count that matters

Usage:
    window_audit.py --video sources/quake_longplay_seg.mp4 --start 30 --duration 10
    window_audit.py --evidence evidence.json --frames frames --name q1long_w30
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rheo_measure as M  # noqa: E402


def run(command: list[str], quiet: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(command, capture_output=True, text=True) if quiet else subprocess.run(command)


def extract(video: Path, frames: Path, start: float, duration: float, fps: float, size: str) -> None:
    frames.mkdir(parents=True, exist_ok=True)
    if any(frames.glob("*.png")):
        return
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-ss", str(start), "-t", str(duration), "-i", str(video),
         "-vf", f"fps={fps},scale={size}", str(frames / "f_%04d.png")],
        check=True,
    )


def sfm(frames: Path, evidence: Path, work: Path, source: str) -> None:
    if evidence.exists():
        return
    result = subprocess.run(
        [str(M.RHEO), "ingest", "sfm", "--images", str(frames), "--work", str(work / "sfm"),
         "--out", str(evidence), "--source", source],
        capture_output=True, text=True,
    )
    if not evidence.exists():
        print(result.stderr.strip().splitlines()[-1] if result.stderr.strip() else "sfm failed")
        raise SystemExit(1)


def camera_stats(evidence: dict) -> str:
    import numpy as np
    centers = np.array([camera["center"] for camera in evidence["cameras"]], float)
    if len(centers) < 2:
        return f"{len(centers)} cameras"
    steps = np.linalg.norm(np.diff(centers, axis=0), axis=1)
    return (f"{len(centers)} cameras, {len(evidence['points'])} points, "
            f"step med {np.median(steps):.3f} p90 {np.percentile(steps, 90):.3f}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--video", type=Path)
    parser.add_argument("--start", type=float, default=0.0)
    parser.add_argument("--duration", type=float, default=10.0)
    parser.add_argument("--fps", type=float, default=6.0)
    parser.add_argument("--size", default="960:540")
    parser.add_argument("--evidence", type=Path)
    parser.add_argument("--frames", type=Path)
    parser.add_argument("--name")
    parser.add_argument("--out", type=Path, default=Path("/tmp/opencode/window_audit"))
    parser.add_argument("--vlm", action="store_true",
                        help="label each entity crop with the local Qwen3VL (inference)")
    parser.add_argument("--vlm-tokens", type=int, default=120)
    args = parser.parse_args()

    if args.evidence:
        evidence_path = args.evidence
        frames = args.frames or evidence_path.parent / "frames"
        name = args.name or evidence_path.parent.name
        work = evidence_path.parent
    elif args.video:
        name = args.name or f"{args.video.stem}_{args.start:g}_{args.start + args.duration:g}"
        work = args.out / name
        frames = work / "frames"
        evidence_path = work / "evidence.json"
        extract(args.video, frames, args.start, args.duration, args.fps, args.size)
    else:
        raise SystemExit("window_audit needs --video or --evidence")

    sfm(frames, evidence_path, work, name)
    evidence = json.loads(evidence_path.read_text())

    # Floor: the horizontal-constrained fit.
    floor_path = work / "floor.json"
    floor_result = run([str(M.RHEO), "evaluate", "floor", "--evidence", str(evidence_path),
                        "--out", str(floor_path)])
    floor = json.loads(floor_path.read_text()) if floor_path.exists() else {}
    floor_text = floor.get("verdict", "?")

    # Entities: the discovery (with per-sample boxes/foot points). The analysis
    # height follows the capture's aspect; a 960x270 ultrawide window is 320x90,
    # not 320x180 (the wrong aspect stretches the vertical ray).
    from PIL import Image
    first = sorted(frames.glob("*.png"))[0]
    image_width, image_height = Image.open(first).size
    analysis_width = 320
    analysis_height = max(1, round(analysis_width * image_height / image_width))
    entities_path = work / "entities.json"
    run([str(M.RHEO), "evaluate", "entities", "--frames", str(frames), "--out", str(entities_path),
         "--crops", str(work / "crops"), "--fps", str(args.fps),
         "--width", str(analysis_width), "--height", str(analysis_height)])
    entities = json.loads(entities_path.read_text()) if entities_path.exists() else {"entities": []}

    # Lift: build a seed carrying the entities, then read every actor's gate.
    bundle = work / "seed.rheob"
    lift = run([str(M.RHEO), "scene", "from-evidence", "--evidence", str(evidence_path),
                "--frames", str(frames), "--actors", str(entities_path), "--out", str(bundle)])
    actors = []
    if bundle.exists():
        try:
            scene = M.bundle_scene(bundle, work / "unpack")
            actors = scene.get("actors", [])
        except Exception as error:  # noqa: BLE001
            print(f"lift: {error}")
    if not actors and lift.returncode != 0:
        print(lift.stderr.strip().splitlines()[-1] if lift.stderr.strip() else "lift failed")

    print(f"window: {name}")
    print(f"  reconstruction: {camera_stats(evidence)}")
    floor_extra = ""
    if floor.get("floor_height") is not None:
        floor_extra = f", height {floor['floor_height']:.3f}, support {floor.get('support')}"
    print(f"  floor: {floor_text}{floor_extra}")
    # Optional semantic triage: the crop is a measurement, *what* it shows is a
    # VLM inference (labelled). The weapon/HUD/effect/creature distinction is the
    # one the geometry gates cannot make.
    vlm = None
    if args.vlm:
        sys.path.insert(0, str(HERE))
        import vlm_crops
        vlm = vlm_crops
    print(f"  entities: {len(entities.get('entities', []))}")
    for entity in entities.get("entities", []):
        label = ""
        if vlm is not None:
            crop = work / "crops" / f"e{entity['id']:02d}_{entity.get('kind','unknown')}_f{entity.get('best_frame',0):04d}.png"
            if crop.exists():
                answer = vlm.ask(crop, vlm.MODEL, vlm.MMPROJ, vlm.PROMPT, args.vlm_tokens)
                entity["vlm"] = answer
                label = " | vlm: " + " ".join(answer.split())[:90]
        print(f"    #{entity['id']:<2} {entity.get('kind','?'):<8} {entity.get('motion','?'):<14} "
              f"f{entity.get('first_frame')}-{entity.get('last_frame')} bbox {entity.get('best_bbox')}{label}")
    candidates = entities.get("candidates", [])
    if candidates:
        print(f"  candidates (unknown kind, lift-tested): {len(candidates)}")
        for entity in candidates:
            label = ""
            if vlm is not None:
                crop = work / "crops" / f"e{entity['id']:02d}_{entity.get('kind','unknown')}_f{entity.get('best_frame',0):04d}.png"
                if not crop.exists():
                    crop = work / "crops" / f"e{entity['id']}_{entity.get('kind','unknown')}_f{entity.get('best_frame',0):04d}.png"
                if crop.exists():
                    answer = vlm.ask(crop, vlm.MODEL, vlm.MMPROJ, vlm.PROMPT, args.vlm_tokens)
                    entity["vlm"] = answer
                    label = " | vlm: " + " ".join(answer.split())[:90]
            print(f"    #{entity['id']:<4} {entity.get('kind','?'):<8} {entity.get('motion','?'):<14} "
                  f"f{entity.get('first_frame')}-{entity.get('last_frame')} bbox {entity.get('best_bbox')}{label}")
    bodies = 0
    print("  lift:")
    for actor in actors:
        test = actor.get("world_test") or {}
        verdict = test.get("verdict", "?")
        bodies += verdict == "body"
        trajectory = test.get("trajectory_rms_px")
        trajectory_text = "None" if trajectory is None else f"{trajectory:.1f}px"
        print(f"    #{actor.get('id'):<2} {actor.get('kind','?'):<8} support={test.get('support','?'):<7} "
              f"ride={test.get('camera_ride', 0):.2f} parallax={test.get('parallax_px', 0):.1f}px "
              f"trajectory={trajectory_text:<8} -> {verdict}")
    print(f"  bodies: {bodies}")
    report = {
        "name": name,
        "reconstruction": camera_stats(evidence),
        "floor": floor,
        "entities": entities.get("entities", []),
        "candidates": entities.get("candidates", []),
        "actors": actors,
        "bodies": bodies,
    }
    (work / "audit.json").write_text(json.dumps(report, indent=1))


if __name__ == "__main__":
    main()

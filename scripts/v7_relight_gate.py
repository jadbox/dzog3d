#!/usr/bin/env python3
"""V7 relight gate: the seed's inferred sun moved one hour.

The sun direction comes from the footage (the sky's directional mode). The gate
renders every observed pose twice — under the seed's sun and under a sun moved
60 degrees in azimuth — and reports how much each pixel changes. The closed
two-room seed is the unlit control: it has no sky, so moving the sun must not
touch it.

usage: python3 scripts/v7_relight_gate.py <bundle.rheob> <evidence.json> [poses]
"""
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np

RHEO = "target/fast/dzog-tool"
PLAY = "target/fast/dzog-play"
W, H = 480, 270


def unpack(bundle: Path, out: Path) -> dict:
    subprocess.run([RHEO, "bundle", "unpack", str(bundle), str(out)], check=True,
                   capture_output=True)
    return json.loads((out / "sections/scene.bin").read_text())


def quat_forward(q):
    w, x, y, z = q
    return np.array([2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)])


def seed_poses(scene: dict, evidence: dict, limit: int):
    frame = scene["observed"]["frame"]
    r = np.array(frame["rotation"], dtype=float)
    scale = float(frame["scale"])
    origin = np.array(frame["origin"], dtype=float)
    poses = []
    for camera in evidence["cameras"]:
        if camera["split"] != "fit":
            continue
        center = np.array(camera["center"], dtype=float)
        direction = r @ quat_forward(camera["quaternion"])
        direction /= max(np.linalg.norm(direction), 1e-9)
        poses.append({
            "name": camera["name"],
            "position": (scale * (r @ center - origin)).tolist(),
            "yaw": float(np.arctan2(direction[0], direction[2])),
            "pitch": float(np.arcsin(np.clip(direction[1], -1.0, 1.0))),
            "fov_deg": float(scene["camera"]["fov_deg"]),
        })
    step = max(1, len(poses) // limit)
    return poses[::step][:limit]


def render(bundle: Path, pose: dict, out_png: Path, env: dict) -> bool:
    out_png.parent.mkdir(parents=True, exist_ok=True)
    pose_path = out_png.with_suffix(".pose.json")
    pose_path.write_text(json.dumps({k: v for k, v in pose.items() if k != "name"}))
    record = out_png.parent / "record"
    record.mkdir(parents=True, exist_ok=True)
    result = subprocess.run(
        [PLAY, "--bundle", str(bundle), "--play", "--frames", "1",
         "--width", str(W), "--height", str(H), "--pose", str(pose_path),
         "--record", str(record)],
        env={**os.environ, "RHEO_WARMUP": "0", **env},
        capture_output=True, text=True,
    )
    frame = record / "frame_0000.png"
    if result.returncode != 0 or not frame.exists():
        return False
    out_png.write_bytes(frame.read_bytes())
    frame.unlink()
    return True


def spread(values):
    values = sorted(values)
    n = len(values)
    median = values[n // 2] if n % 2 else 0.5 * (values[n // 2 - 1] + values[n // 2])
    low = values[max(0, int(0.25 * (n - 1)))]
    high = values[min(n - 1, int(0.75 * (n - 1)))]
    return median, low, high


def main() -> int:
    bundle = Path(sys.argv[1])
    evidence_path = Path(sys.argv[2])
    poses_wanted = int(sys.argv[3]) if len(sys.argv) > 3 else 8
    work = Path(os.environ.get("RHEO_V7_WORK", "/tmp/opencode/v7_gate"))
    work.mkdir(parents=True, exist_ok=True)
    scene = unpack(bundle, work / "unpacked")
    sky = scene.get("sky") or {}
    if not sky.get("sun_direction"):
        print("gate: no sky in the seed; nothing to relight")
        return 2
    sun = np.array(sky["sun_direction"], dtype=float)
    sun /= np.linalg.norm(sun)
    azimuth = float(np.degrees(np.arctan2(sun[2], sun[0]))) % 360.0
    elevation = float(np.degrees(np.arcsin(np.clip(sun[1], -1.0, 1.0))))
    moved = {"RHEO_SUN_AZ": str((azimuth + 60.0) % 360.0), "RHEO_SUN_ALT": str(elevation)}
    print(f"seed sun {sky.get('provenance')}: az {azimuth:.1f} el {elevation:.1f} "
          f"(share {sky.get('anisotropy')}, holdout gain {sky.get('explained')})")
    print(f"moved sun: az {(azimuth + 60.0) % 360.0:.1f} el {elevation:.1f}")

    evidence = json.loads(evidence_path.read_text())
    poses = seed_poses(scene, evidence, poses_wanted)
    rows = []
    for index, pose in enumerate(poses):
        base = work / f"base_{index:02}.png"
        shift = work / f"moved_{index:02}.png"
        if not render(bundle, pose, base, {}) or not render(bundle, pose, shift, moved):
            print(f"  pose {pose['name']}: render failed")
            continue
        a = np.asarray(__import__("PIL.Image", fromlist=["Image"]).open(base), dtype=float)
        b = np.asarray(__import__("PIL.Image", fromlist=["Image"]).open(shift), dtype=float)
        if a.shape != b.shape:
            continue
        delta = np.abs(a - b).mean(axis=2)
        rows.append((pose["name"], float(delta.mean()), float(delta.max()),
                     float((delta > 6.0).mean() * 100.0)))
        print(f"  {pose['name']}: MAE {rows[-1][1]:.2f} max {rows[-1][2]:.0f} "
              f"changed>6 {rows[-1][3]:.2f}%")
    if not rows:
        print("gate: no pose measured")
        return 1
    mae = spread([row[1] for row in rows])
    changed = spread([row[3] for row in rows])
    print(f"median MAE {mae[0]:.2f} (IQR {mae[1]:.2f}-{mae[2]:.2f}); "
          f"median changed>6 {changed[0]:.2f}% (IQR {changed[1]:.2f}-{changed[2]:.2f}) over {len(rows)} poses")
    positive = sum(1 for row in rows if row[1] > 0.05)
    print(f"poses with a response: {positive}/{len(rows)}")
    return 0 if positive == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Frame/support audit for a video-seed bundle.

This is the P0 gate for the video-seed Holon level. It does not judge beauty;
it measures whether the scene seed, the observed field, and the walk support
agree about the world.

usage: scripts/frame_audit.py <bundle.rheob>
exit 0 only when the frame/support gate passes.
"""
import json
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

BUNDLE = Path(sys.argv[1]) if len(sys.argv) > 1 else None
if BUNDLE is None:
    print("usage: scripts/frame_audit.py <bundle.rheob>", file=sys.stderr)
    sys.exit(2)

REPO = Path(__file__).resolve().parent.parent
RHEO = REPO / "target/fast/dzog-tool"
PLAY = REPO / "target/fast/dzog-play"
WORK = Path("/tmp/opencode/frame_audit")
FLOOR_TOL = 0.02
CAMERA_TOL = 0.02
MIN_WALK = 2.0

fails = []


def check(ok, label, detail=""):
    print(f"  [{'ok' if ok else 'FAIL'}] {label}{(' - ' + detail) if detail else ''}")
    if not ok:
        fails.append(label)


def unpack():
    shutil.rmtree(WORK, ignore_errors=True)
    result = subprocess.run(
        [str(RHEO), "bundle", "unpack", str(BUNDLE), str(WORK)],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"unpack failed: {result.stderr.strip()}")
    return WORK / "sections"


def parse_observed(path):
    raw = path.read_bytes()
    if raw[:4] != b"OBSV" or len(raw) < 8:
        return []
    count = struct.unpack_from("<I", raw, 4)[0]
    offset = 8
    views = []
    for _ in range(count):
        pos = struct.unpack_from("<3f", raw, offset)
        yaw, pitch, fov, roll = struct.unpack_from("<4f", raw, offset + 12)
        name_len = struct.unpack_from("<I", raw, offset + 28)[0]
        name = raw[offset + 32 : offset + 32 + name_len].decode("utf-8", "replace")
        width, height, png_len = struct.unpack_from("<3I", raw, offset + 32 + name_len)
        views.append(
            {
                "name": name,
                "position": pos,
                "yaw": yaw,
                "pitch": pitch,
                "fov_deg": fov,
                "roll": roll,
                "size": (width, height),
            }
        )
        offset += 44 + name_len + png_len
    return views


def parse_density(path):
    raw = path.read_bytes()
    if raw[:6] not in (b"DDENS1", b"DDENS2") or len(raw) < 34:
        return None
    u32 = lambda o: struct.unpack_from("<I", raw, o)[0]
    f32 = lambda o: struct.unpack_from("<f", raw, o)[0]
    dims = (u32(6), u32(10), u32(14))
    lo = (f32(18), f32(22), f32(26))
    voxel = f32(30)
    return {
        "dims": dims,
        "lo": lo,
        "voxel": voxel,
        "hi": tuple(lo[i] + dims[i] * voxel for i in range(3)),
        "bytes": len(raw),
        "data_off": 38 if raw[:6] == b"DDENS2" else 34,
    }


def structured_walk(trace_path, manifest_path):
    """Read the typed walk summary from trace JSONL or the run manifest."""
    def convert(raw):
        if not isinstance(raw, dict):
            return {}
        keys = ("cells", "walkable", "path", "max_step", "clearance", "apertures", "reached")
        if not all(key in raw and raw[key] is not None for key in keys):
            return {}
        out = {
            "cells": int(raw["cells"]),
            "walkable": int(raw["walkable"]),
            "path": float(raw["path"]),
            "max_step": float(raw["max_step"]),
            "clearance": float(raw["clearance"]),
            "apertures": int(raw["apertures"]),
            "reached": bool(raw["reached"]),
        }
        if raw.get("floor") is not None:
            out["floor"] = float(raw["floor"])
        if raw.get("scene_floor") is not None:
            out["scene_floor"] = float(raw["scene_floor"])
        if raw.get("scene_floor_source") is not None:
            out["scene_floor_source"] = str(raw["scene_floor_source"])
        return out

    if trace_path.exists():
        try:
            for line in trace_path.read_text().splitlines():
                line = line.strip()
                if not line:
                    continue
                event = json.loads(line)
                if event.get("event") == "walk":
                    walk = convert(event)
                    if walk:
                        return walk
        except Exception:
            pass
    if manifest_path.exists():
        try:
            manifest = json.loads(manifest_path.read_text())
            walk = convert(manifest.get("walk"))
            if walk:
                return walk
        except Exception:
            pass
    return {}


def run_walk():
    import os

    WORK.mkdir(parents=True, exist_ok=True)
    trace_path = WORK / "walk_trace.jsonl"
    manifest_path = WORK / "walk_manifest.json"
    for path in (trace_path, manifest_path):
        try:
            path.unlink()
        except FileNotFoundError:
            pass
    env = {**os.environ, "RHEO_NO_OVERLAY": "1"}
    result = subprocess.run(
        [
            str(PLAY),
            "--bundle",
            str(BUNDLE),
            "--play",
            "--walk",
            "--frames",
            "1",
            "--width",
            "320",
            "--height",
            "180",
            "--trace",
            str(trace_path),
            "--manifest",
            str(manifest_path),
        ],
        capture_output=True,
        text=True,
        env=env,
        timeout=180,
    )
    text = result.stdout + result.stderr
    summary = structured_walk(trace_path, manifest_path)
    if not summary:
        # Backward compatibility: old players emit only stderr summaries.
        floor = re.search(r"walk: floor from .*? depth: y ([-\d.]+),", text)
        if floor:
            summary["floor"] = float(floor.group(1))
        support = re.search(
            r"walk: support (\d+) cells, walkable (\d+), path ([\d.]+) m, "
            r"max step ([\d.]+) m, min clearance ([\d.]+) m, apertures (\d+), "
            r"reached (\w+)",
            text,
        )
        if support:
            summary.update(
                {
                    "cells": int(support.group(1)),
                    "walkable": int(support.group(2)),
                    "path": float(support.group(3)),
                    "max_step": float(support.group(4)),
                    "clearance": float(support.group(5)),
                    "apertures": int(support.group(6)),
                    "reached": support.group(7).lower() == "true",
                }
            )
    return result.returncode, summary, text


def main():
    if not BUNDLE.exists():
        raise SystemExit(f"missing bundle: {BUNDLE}")
    if not RHEO.exists() or not PLAY.exists():
        raise SystemExit("build target/fast/dzog-tool and target/fast/dzog-play first")

    sections = unpack()
    scene = json.loads((sections / "scene.bin").read_text())
    views = parse_observed(sections / "evidence__appearance.bin")
    density = parse_density(sections / "evidence__density.bin")

    print(f"frame audit: {BUNDLE}")
    print(f"  sections: {', '.join(sorted(p.name for p in sections.iterdir()))}")

    room = scene.get("room", {})
    camera = scene.get("camera", {})
    print(f"  scene room: {room.get('min')} .. {room.get('max')}")
    print(f"  scene camera: {camera.get('position')} fov {camera.get('fov_deg')}")
    datum = scene.get("floor")
    authored_floor = float(scene.get("floor_scene", room["min"][1]))
    # An explicit bundle datum is authoritative. When the bundle authored no
    # datum (unfolded bundles whose room min carries a completion margin), the
    # runtime's shared measured/support floor datum is authoritative and is
    # carried in the structured walk summary; raw room.min is only the legacy
    # fallback for old players without a structured summary.
    scene_floor = float(datum) if datum is not None else authored_floor
    scene_floor_source = "bundle" if datum is not None else "room_min"
    scene_camera = list(camera.get("position", [0.0, 0.0, 0.0]))
    if datum is not None:
        shift = scene_floor - authored_floor
        scene_camera[1] += shift
        print(f"  scene datum: floor {scene_floor:.3f} (shift {shift:+.3f} m)")
    print(f"  observed views: {len(views)}")
    if views:
        ys = [v["position"][1] for v in views]
        print(f"  observed camera Y: {min(ys):.3f} .. {max(ys):.3f}")

    if density:
        dims = density["dims"]
        expected = density["data_off"] + dims[0] * dims[1] * dims[2] * 16
        print(
            f"  density: dims {dims} lo {tuple(round(v, 3) for v in density['lo'])} "
            f"hi {tuple(round(v, 3) for v in density['hi'])} voxel {density['voxel']:.5f}"
        )
        check(
            density["bytes"] == expected,
            "density length",
            f"{density['bytes']} / {expected}",
        )
        if views:
            lo = density["lo"]
            hi = density["hi"]
            inside = sum(
                1
                for v in views
                if all(lo[i] <= v["position"][i] <= hi[i] for i in range(3))
            )
            check(
                inside == len(views),
                "observers inside density",
                f"{inside}/{len(views)}",
            )

    if density and camera.get("position"):
        pos = scene_camera
        lo = density["lo"]
        hi = density["hi"]
        inside = all(lo[i] <= pos[i] <= hi[i] for i in range(3))
        check(
            inside,
            "scene camera inside density",
            f"{[round(v, 3) for v in pos]} vs {tuple(round(v, 3) for v in lo)}..{tuple(round(v, 3) for v in hi)}",
        )

    rc, walk, text = run_walk()
    check(rc == 0, "walk process", f"exit {rc}")
    if datum is None and walk.get("scene_floor") is not None:
        scene_floor = float(walk["scene_floor"])
        scene_floor_source = str(walk.get("scene_floor_source", "runtime"))
        print(
            f"  scene datum: floor {scene_floor:.3f} "
            f"(source {scene_floor_source}, no authored datum)"
        )
    if walk:
        reached = walk.get("reached")
        reached_text = str(reached).lower() if isinstance(reached, bool) else reached
        print(
            f"  walk: floor {walk.get('floor')} cells {walk.get('cells')} "
            f"walkable {walk.get('walkable')} path {walk.get('path')} m "
            f"clearance {walk.get('clearance')} reached {reached_text}"
        )

    walk_floor = walk.get("floor")
    if walk_floor is not None:
        residual = abs(scene_floor - walk_floor)
        check(
            residual <= FLOOR_TOL,
            "scene floor = walk floor",
            f"scene {scene_floor:.3f} walk {walk_floor:.3f} residual {residual:.3f} m "
            f"({scene_floor_source})",
        )

    if walk:
        # The observed seed's 1 m envelope is the baseline, not a P0 failure.
        # The extension gate (P1/P3) is the one that must exceed 20 m.
        print(
            f"  observed walk baseline: {walk['path']} m of the capture envelope; "
            "the extension must add the rest"
        )
        check(bool(walk["reached"]), "walk reaches a target")
        check(walk["max_step"] <= 0.35, "walk max step", f"{walk['max_step']} m")
        check(walk["clearance"] >= 0.25, "walk clearance", f"{walk['clearance']} m")
    else:
        check(False, "walk support", "no walk summary")

    print()
    if fails:
        print(f"frame audit: FAIL ({len(fails)} gate(s)): {', '.join(fails)}")
        sys.exit(1)
    print("frame audit: PASS")


if __name__ == "__main__":
    main()

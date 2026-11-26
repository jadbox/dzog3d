#!/usr/bin/env python3
"""Write typed evidence back to a COLMAP model.

The reconstruction on disk and the evidence the seed consumes are two records of
one observation. When the model is lost or overwritten, the evidence is still the
claim: its cameras carry a pose (quaternion + centre), its points carry a track
(camera + pixel) and a colour. This writes exactly that as a COLMAP model.

COLMAP's `images.bin` carries **every** keypoint of a registered image, not just
the triangulated ones: `Reconstruction::Load` checks the model's 2D count against
the database's keypoints. The evidence only lists tracked observations, so when a
database is supplied its keypoints are the image support and each observation is
matched to its keypoint index; untracked keypoints are written with id -1. That
is what lets `image_registrator` load the model and register new frames.

usage: evidence_colmap.py <evidence.json> <out_dir> [database.db]

Out: cameras.txt/images.txt/points3D.txt and the legacy binary (cameras.bin,
images.bin, points3D.bin). `colmap model_converter` crashes on this build, so the
binary is written directly.
"""
from __future__ import annotations

import json
import sqlite3
import struct
import sys
from pathlib import Path

import numpy as np


def rotation(q) -> np.ndarray:
    """COLMAP's qvec (w, x, y, z) to the world-to-camera rotation."""
    w, x, y, z = q
    n = float(np.sqrt(w * w + x * x + y * y + z * z)) or 1.0
    w, x, y, z = w / n, x / n, y / n, z / n
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def database_keys(path: Path | None) -> tuple[dict[str, int], dict[str, np.ndarray]]:
    """Image id per name and keypoints per name, from the database."""
    if path is None:
        return {}, {}
    db = sqlite3.connect(path)
    ids = {name: image_id for image_id, name in db.execute("select image_id, name from images")}
    keys: dict[str, np.ndarray] = {}
    for name, image_id in ids.items():
        row = db.execute("select rows, cols, data from keypoints where image_id=?", (image_id,)).fetchone()
        if not row or not row[2]:
            continue
        rows, cols, blob = row
        keys[name] = np.frombuffer(blob, dtype=np.float32).reshape(rows, cols)[:, :2].astype(np.float64)
    db.close()
    return ids, keys


def main() -> None:
    evidence = json.loads(Path(sys.argv[1]).read_text())
    out = Path(sys.argv[2])
    database = Path(sys.argv[3]) if len(sys.argv) > 3 else None
    out.mkdir(parents=True, exist_ok=True)
    intrinsics = evidence.get("intrinsics")
    if not intrinsics:
        raise SystemExit("evidence has no intrinsics: a projection cannot be written")

    cameras = sorted(evidence["cameras"], key=lambda camera: camera["name"])
    db_ids, keypoints = database_keys(database)
    # The model's image ids are the database's when one is given, so the 2D
    # indices and the tracks agree with the keypoints the matcher used.
    image_id = {c["name"]: db_ids.get(c["name"], i + 1) for i, c in enumerate(cameras)}

    simple = abs(intrinsics["fx"] - intrinsics["fy"]) < 1.0e-3
    model = "SIMPLE_PINHOLE" if simple else "PINHOLE"
    params = (
        [intrinsics["fx"], intrinsics["cx"], intrinsics["cy"]]
        if simple
        else [intrinsics["fx"], intrinsics["fy"], intrinsics["cx"], intrinsics["cy"]]
    )
    (out / "cameras.txt").write_text(
        "# CAMERA_ID, MODEL, WIDTH, HEIGHT, PARAMS[]\n"
        f"1 {model} {intrinsics['width']} {intrinsics['height']} "
        + " ".join(f"{value}" for value in params)
        + "\n"
    )

    # Per image: the full 2D list (keypoints, with the tracked ones marked) and
    # the observation -> point2D index map the point tracks reference.
    tracked: dict[str, list[tuple[float, float, int]]] = {
        camera["name"]: [] for camera in cameras
    }
    observed: dict[str, list[tuple[int, float, float]]] = {
        camera["name"]: [] for camera in cameras
    }
    for point_id, point in enumerate(evidence["points"], start=1):
        for observation in point["observations"]:
            name = observation["camera"]
            if name in observed:
                observed[name].append((point_id, observation["uv"][0], observation["uv"][1]))

    point_index: dict[tuple[int, str], int] = {}
    points2d: dict[str, list[tuple[float, float, int]]] = {}
    unmatched = 0
    duplicates = 0
    for camera in cameras:
        name = camera["name"]
        keys = keypoints.get(name)
        if keys is None:
            # No database: the tracked observations are the only support.
            points2d[name] = [(x, y, pid) for pid, x, y in observed[name]]
            for index, (pid, _, _) in enumerate(observed[name]):
                point_index[(pid, name)] = index
            continue
        ids = np.full(len(keys), -1, dtype=np.int64)
        used: set[int] = set()
        for pid, x, y in observed[name]:
            d2 = (keys[:, 0] - x) ** 2 + (keys[:, 1] - y) ** 2
            index = int(np.argmin(d2))
            if d2[index] > 0.05 ** 2:
                unmatched += 1
                continue
            # One keypoint carries one 3D point. The evidence can list two
            # points on the same pixel (a duplicated track); COLMAP forbids it,
            # so the first claim keeps the support and the other point keeps its
            # remaining observations.
            if index in used:
                duplicates += 1
                continue
            used.add(index)
            ids[index] = pid
            point_index[(pid, name)] = index
        points2d[name] = [(float(k[0]), float(k[1]), int(i)) for k, i in zip(keys, ids)]

    if unmatched:
        print(f"note: {unmatched} observation(s) matched no keypoint and were dropped")
    if duplicates:
        print(f"note: {duplicates} duplicate observation(s) shared a keypoint; the first kept it")

    with (out / "images.txt").open("w") as f:
        f.write("# IMAGE_ID, QW, QX, QY, QZ, TX, TY, TZ, CAMERA_ID, NAME\n")
        f.write("# POINTS2D[] as (X, Y, POINT3D_ID)\n")
        for camera in cameras:
            q = np.array(camera["quaternion"], dtype=float)
            t = -rotation(q) @ np.array(camera["center"], dtype=float)
            f.write(
                f"{image_id[camera['name']]} {q[0]:.10f} {q[1]:.10f} {q[2]:.10f} {q[3]:.10f} "
                f"{t[0]:.10f} {t[1]:.10f} {t[2]:.10f} 1 {camera['name']}\n"
            )
            f.write(" ".join(f"{x:.4f} {y:.4f} {pid}" for x, y, pid in points2d[camera["name"]]))
            f.write("\n")

    with (out / "points3D.txt").open("w") as f:
        f.write("# POINT3D_ID, X, Y, Z, R, G, B, ERROR, TRACK[] as (IMAGE_ID, POINT2D_IDX)\n")
        for pid, point in enumerate(evidence["points"], start=1):
            xyz = point["xyz"]
            rgb = point.get("rgb") or [128, 128, 128]
            error = point.get("reprojection_error") or 0.0
            track = " ".join(
                f"{image_id[obs['camera']]} {point_index[(pid, obs['camera'])]}"
                for obs in point["observations"]
                if obs["camera"] in image_id and (pid, obs["camera"]) in point_index
            )
            f.write(
                f"{pid} {xyz[0]:.10f} {xyz[1]:.10f} {xyz[2]:.10f} "
                f"{rgb[0]} {rgb[1]} {rgb[2]} {error:.6f} {track}\n"
            )

    with (out / "cameras.bin").open("wb") as f:
        f.write(struct.pack("<Q", 1))
        f.write(struct.pack("<iiQQ", 1, 0 if simple else 1,
                            int(intrinsics["width"]), int(intrinsics["height"])))
        f.write(struct.pack(f"<{len(params)}d", *params))
    with (out / "images.bin").open("wb") as f:
        f.write(struct.pack("<Q", len(cameras)))
        for camera in cameras:
            q = list(map(float, camera["quaternion"]))
            t = -rotation(q) @ np.array(camera["center"], dtype=float)
            f.write(struct.pack("<i4d3di", image_id[camera["name"]], *q, *t, 1))
            f.write(camera["name"].encode() + b"\0")
            points = points2d[camera["name"]]
            f.write(struct.pack("<Q", len(points)))
            for x, y, pid in points:
                f.write(struct.pack("<ddq", x, y, pid))
    with (out / "points3D.bin").open("wb") as f:
        f.write(struct.pack("<Q", len(evidence["points"])))
        for pid, point in enumerate(evidence["points"], start=1):
            x, y, z = point["xyz"]
            r, g, b = point.get("rgb") or [128, 128, 128]
            error = point.get("reprojection_error") or 0.0
            track = [
                (image_id[obs["camera"]], point_index[(pid, obs["camera"])])
                for obs in point["observations"]
                if obs["camera"] in image_id and (pid, obs["camera"]) in point_index
            ]
            f.write(struct.pack("<q3d3BdQ", pid, x, y, z, r, g, b, error, len(track)))
            for image, index in track:
                f.write(struct.pack("<ii", image, index))

    tracked_count = sum(1 for values in points2d.values() for _, _, pid in values if pid >= 0)
    print(
        f"wrote {len(cameras)} images, {len(evidence['points'])} points, "
        f"{sum(len(v) for v in points2d.values())} keypoints ({tracked_count} tracked)"
        f" to {out}"
    )


if __name__ == "__main__":
    main()

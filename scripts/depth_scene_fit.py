#!/usr/bin/env python3
"""Fit the pavilion scene from DepthPro2 depth + observed poses.

The mesh carrier is a diagnostic; the visible base is scene sections. This
script backprojects the metric DP2 depth, fits the floor/wall/roof planes and
prints the vertical-column density that seeds posts.

usage: scripts/depth_scene_fit.py --scene <scene.bin> --evidence <evidence.json> \
       --depth <dp2_depth_dir> [--stride 8] [--out fit.json]
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M


def plane_fit(points):
    """SVD plane: centroid, normal, RMS residual."""
    centroid = points.mean(axis=0)
    centered = points - centroid
    _, _, vt = np.linalg.svd(centered, full_matrices=False)
    normal = vt[-1]
    if normal[1] < 0:
        normal = -normal
    residual = np.abs(centered @ normal)
    return centroid, normal, float(np.sqrt(np.mean(residual**2)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", required=True)
    ap.add_argument("--evidence", required=True)
    ap.add_argument("--depth", required=True)
    ap.add_argument("--stride", type=int, default=8)
    ap.add_argument("--depth-scale", type=float, default=1.0)
    ap.add_argument("--depth-max", type=float, default=8.0)
    ap.add_argument("--out", default=None)
    args = ap.parse_args()

    scene = json.loads(Path(args.scene).read_text())
    evidence = json.loads(Path(args.evidence).read_text())
    frame = M.Frame.of(scene)
    fit = M.cameras(evidence, frame, "fit")
    intr = evidence["intrinsics"]
    fx, fy, cx, cy = (float(intr[k]) for k in ("fx", "fy", "cx", "cy"))
    depth_dir = Path(args.depth)

    points = []
    per_view = {}
    for name, cam in fit.items():
        stem = Path(name).stem
        path = depth_dir / f"{stem}.npy"
        if not path.exists():
            continue
        depth = np.load(path).astype(np.float32)
        h, w = depth.shape
        # Camera->world rotation is the inverse of world->camera.
        c2w = cam.to_camera.T
        vv, uu = np.mgrid[0:h:args.stride, 0:w:args.stride]
        z = depth[vv, uu]
        valid = np.isfinite(z) & (z > 0.35) & (z < args.depth_max)
        if not np.any(valid):
            continue
        x = (uu[valid] - cx) / fx * z[valid]
        # Evidence cameras are Y-down; RoomCamera/room are Y-up. Flip the
        # image-y ray so the floor row backprojects below the camera.
        y = -(vv[valid] - cy) / fy * z[valid]
        rays = np.stack([x, y, z[valid]], axis=1)
        # DepthPro2 predicts metric depth. The scene frame scale applies to
        # SfM points, not to the DP2 map; --depth-scale is the explicit gauge.
        world = args.depth_scale * (rays @ c2w.T) + cam.position
        points.append(world)
        per_view[name] = int(valid.sum())

    if not points:
        raise SystemExit("no valid depth points")
    pts = np.concatenate(points, axis=0)
    print(f"points {len(pts)} from {len(per_view)} views")
    print("world extent", np.round(pts.min(0), 3), np.round(pts.max(0), 3))

    # Floor: lowest horizontal sheet.
    order = np.argsort(pts[:, 1])
    floor_pts = pts[order[: max(1000, len(pts) // 20)]]
    floor_c, floor_n, floor_r = plane_fit(floor_pts)
    print(f"floor: y {floor_c[1]:.3f} normal {np.round(floor_n, 3)} rms {floor_r:.3f}")

    # Filter to the scene's room: the far/background at 8 m produces 10 m of
    # apparent extent and corrupts every plane fit.
    room_min = np.array(scene["room"]["min"], float)
    room_max = np.array(scene["room"]["max"], float)
    sel = pts[
        (pts[:, 0] > room_min[0] - 0.3) & (pts[:, 0] < room_max[0] + 0.3)
        & (pts[:, 2] > -15.5) & (pts[:, 2] < room_max[2] + 0.3)
        & (pts[:, 1] > floor_c[1] - 0.2) & (pts[:, 1] < 3.3)
    ]
    print(f"room points {len(sel)}")
    # Wall: vertical plane on the building side.
    wall_mask = (sel[:, 0] > 0.3) & (sel[:, 1] > floor_c[1] + 0.3) & (sel[:, 1] < 2.7)
    wall_pts = sel[wall_mask]
    if len(wall_pts) > 100:
        # RANSAC-lite: split by x sign relative to median, fit the high-x side.
        hi = wall_pts[wall_pts[:, 0] > np.median(wall_pts[:, 0])]
        if len(hi) > 100:
            wc, wn, wr = plane_fit(hi)
            print(f"wall: point {np.round(wc, 3)} normal {np.round(wn, 3)} rms {wr:.3f}")

    # Roof/ceiling: highest horizontal sheet inside the room.
    roof_pts = sel[sel[:, 1] > 2.0]
    if len(roof_pts) < 100:
        roof_pts = sel[np.argsort(sel[:, 1])[-max(100, len(sel) // 20) :]]
    rc, rn, rr = plane_fit(roof_pts)
    print(f"roof: y {rc[1]:.3f} normal {np.round(rn, 3)} rms {rr:.3f}")

    # Vertical-column density: a 2-D x,z histogram above the floor.
    col_mask = (sel[:, 1] > floor_c[1] + 0.2) & (sel[:, 1] < floor_c[1] + 2.6)
    col = sel[col_mask]
    xz = col[:, [0, 2]]
    hist, xe, ze = np.histogram2d(
        xz[:, 0], xz[:, 1], bins=(24, 24),
        range=[[room_min[0], room_max[0]], [-15.5, room_max[2]]],
    )
    peaks = np.dstack(np.unravel_index(np.argsort(hist.ravel())[-12:], hist.shape))[0]
    print("column peaks (x,z,count):")
    for ix, iz in peaks[::-1]:
        print(
            f"  {0.5*(xe[ix]+xe[ix+1]):7.2f} {0.5*(ze[iz]+ze[iz+1]):7.2f} "
            f"{int(hist[ix,iz])}"
        )

    if args.out:
        out = {
            "views": per_view,
            "points": int(len(pts)),
            "floor": {"point": floor_c.tolist(), "normal": floor_n.tolist(), "rms": floor_r},
            "roof": {"point": rc.tolist(), "normal": rn.tolist(), "rms": rr},
            "column_peaks": [
                [float(0.5 * (xe[ix] + xe[ix + 1])), float(0.5 * (ze[iz] + ze[iz + 1])), int(hist[ix, iz])]
                for ix, iz in peaks[::-1]
            ],
        }
        Path(args.out).write_text(json.dumps(out, indent=1))
        print(f"wrote {args.out}")


if __name__ == "__main__":
    main()

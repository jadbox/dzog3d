#!/usr/bin/env python3
"""Page quality: is a panel's page the footage's radiance at the same points?

Three measurements, all at the same reconstructed world points:

1. page vs source — the panel's texel sampled with the baker's mapping, against
   the source frame, over the eight u/v orientations (a transpose/flip would
   show as a different peak);
2. cross-pose consistency — the source's own radiance at the same floor cells in
   two different poses. A multi-view page cannot exceed this: if the views
   disagree with each other, no single page can reproduce them;
3. the rendered page (optional, `--batch <dir>`) — the same points in the
   rendered frames, which isolates a renderer sampling error from a bake error.

usage: page_quality.py <bundle.rheob> <evidence.json> <frames-dir> [--batch dir]
                       [--panel 0]
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M


def slab(o, d, lo, hi):
    t0, t1 = 0.0, 1e9
    for i in range(3):
        if abs(d[i]) < 1e-8:
            if o[i] < lo[i] or o[i] > hi[i]:
                return None
            continue
        a = (lo[i] - o[i]) / d[i]
        b = (hi[i] - o[i]) / d[i]
        if a > b:
            a, b = b, a
        t0 = max(t0, a)
        t1 = min(t1, b)
        if t0 > t1:
            return None
    return t0


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("bundle", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("frames", type=Path)
    parser.add_argument("--batch", type=Path, default=None)
    parser.add_argument("--panel", type=int, default=0)
    parser.add_argument("--poses", type=int, default=8)
    args = parser.parse_args()

    work = Path("/tmp/opencode/page_quality")
    work.mkdir(parents=True, exist_ok=True)
    scene = M.bundle_scene(args.bundle, work / "scene")
    evidence = json.loads(args.evidence.read_text())
    frame = M.Frame.of(scene)
    cameras = M.cameras(evidence, frame, "fit")
    fov = float(scene["camera"]["fov_deg"])
    names = sorted(name for name in cameras if (args.frames / name).exists())
    panels = scene["panels"]
    panel = panels[args.panel]
    lo = np.array(panel["min"])
    hi = np.array(panel["max"])
    sample = panel.get("sample")
    if not sample:
        raise SystemExit(f"panel {args.panel} has no page")
    tu, tv = sample["width"], sample["height"]
    page = np.array(sample["rgba"], float).reshape(tv, tu, 4)[..., :3]
    extent = hi - lo
    normal_axis = int(np.argmin(extent))
    u_axis, v_axis = (normal_axis + 1) % 3, (normal_axis + 2) % 3

    def footprints(name):
        """World floor points and their source luma for one pose."""
        pose = M.pose_of(cameras[name], fov)
        cam = np.array(pose["position"])
        yaw, pitch = pose["yaw"], pose.get("pitch", 0.0)
        forward = np.array([math.sin(yaw) * math.cos(pitch), math.sin(pitch),
                            math.cos(yaw) * math.cos(pitch)])
        right = np.array([math.cos(yaw), 0.0, -math.sin(yaw)])
        up = np.cross(right, forward)
        source = np.asarray(Image.open(args.frames / name).convert("RGB"), float)
        height, width = source.shape[:2]
        tan_half = math.tan(math.radians(fov) / 2)
        aspect = width / height
        points = []
        for y in range(0, height, 3):
            v = -(1 - 2 * (y + 0.5) / height) * tan_half
            for x in range(0, width, 3):
                u = (2 * (x + 0.5) / width - 1) * tan_half * aspect
                ray = forward + right * u + up * v
                ray /= np.linalg.norm(ray)
                t = slab(cam, ray, lo, hi)
                if t is None or t < 1e-3:
                    continue
                best, hit = t, 0
                for j, other in enumerate(panels):
                    tt = slab(cam, ray, np.array(other["min"]), np.array(other["max"]))
                    if tt is not None and 1e-3 < tt < best:
                        best, hit = tt, j
                if hit != 0:
                    continue
                q = cam + ray * best
                points.append((q, float(source[y, x].mean())))
        return points

    footprints_by_pose = {name: footprints(name) for name in names[: args.poses]}

    # 1. page vs source at the same points, over the eight orientations
    def page_corr(swap, uflip, vflip):
        xs, ys = [], []
        for name, points in footprints_by_pose.items():
            for q, luma in points:
                fu = (q[u_axis] - lo[u_axis]) / (hi[u_axis] - lo[u_axis])
                fv = (q[v_axis] - lo[v_axis]) / (hi[v_axis] - lo[v_axis])
                if swap:
                    fu, fv = fv, fu
                if uflip:
                    fu = 1.0 - fu
                if vflip:
                    fv = 1.0 - fv
                j = int(np.clip(fu * tu, 0, tu - 1))
                i = int(np.clip(fv * tv, 0, tv - 1))
                xs.append(luma)
                ys.append(float(page[i, j].mean()))
        if len(xs) < 200:
            return float("nan"), len(xs)
        return float(np.corrcoef(xs, ys)[0, 1]), len(xs)

    print(f"panel {args.panel}: page {tu}x{tv}, page mean {page.mean(0).mean(0).round(1)}")
    print(f"poses {len(footprints_by_pose)}, points {sum(len(p) for p in footprints_by_pose.values())}")
    best = None
    for swap in (False, True):
        for uf in (False, True):
            for vf in (False, True):
                corr, n = page_corr(swap, uf, vf)
                if best is None or corr > best[0]:
                    best = (corr, swap, uf, vf)
                print(f"  page orientation swap={swap} uflip={uf} vflip={vf}: corr {corr:+.3f} (n {n})")
    print(f"best page orientation: corr {best[0]:+.3f} (swap={best[1]} uflip={best[2]} vflip={best[3]})")

    # 2. cross-pose consistency of the source itself at the same floor cells
    def cells(points, grid=0.5):
        out = {}
        for q, luma in points:
            key = (round(q[0] / grid), round(q[2] / grid))
            out.setdefault(key, []).append(luma)
        return {k: float(np.mean(v)) for k, v in out.items()}

    ordered = list(footprints_by_pose)
    for a, b in [(0, min(1, len(ordered) - 1)), (0, min(3, len(ordered) - 1))]:
        if a == b:
            continue
        A = cells(footprints_by_pose[ordered[a]])
        B = cells(footprints_by_pose[ordered[b]])
        keys = set(A) & set(B)
        if len(keys) < 40:
            print(f"cross-pose {ordered[a]} vs {ordered[b]}: {len(keys)} common cells (too few)")
            continue
        x = np.array([A[k] for k in keys])
        y = np.array([B[k] for k in keys])
        print(
            f"cross-pose {ordered[a]} vs {ordered[b]}: corr {np.corrcoef(x, y)[0, 1]:+.3f} "
            f"over {len(keys)} common floor cells"
        )

    # 3. render vs source (optional)
    if args.batch:
        corrs = []
        for index, name in enumerate(names[: args.poses]):
            png = args.batch / f"frame_{index:04d}.png"
            if not png.exists():
                continue
            points = footprints_by_pose[name]
            if not points:
                continue
            render = np.asarray(Image.open(png).convert("RGB"), float)
            source = np.asarray(Image.open(args.frames / name).convert("RGB"), float)
            if render.shape != source.shape:
                render = np.asarray(Image.open(png).convert("RGB").resize(
                    (source.shape[1], source.shape[0])), float)
            # Recompute the same pixels' render values by re-walking the pose.
            pose = M.pose_of(cameras[name], fov)
            cam = np.array(pose["position"])
            yaw, pitch = pose["yaw"], pose.get("pitch", 0.0)
            forward = np.array([math.sin(yaw) * math.cos(pitch), math.sin(pitch),
                                math.cos(yaw) * math.cos(pitch)])
            right = np.array([math.cos(yaw), 0.0, -math.sin(yaw)])
            up = np.cross(right, forward)
            height, width = source.shape[:2]
            tan_half = math.tan(math.radians(fov) / 2)
            aspect = width / height
            xs, ys = [], []
            for y in range(0, height, 3):
                v = -(1 - 2 * (y + 0.5) / height) * tan_half
                for x in range(0, width, 3):
                    u = (2 * (x + 0.5) / width - 1) * tan_half * aspect
                    ray = forward + right * u + up * v
                    ray /= np.linalg.norm(ray)
                    t = slab(cam, ray, lo, hi)
                    if t is None or t < 1e-3:
                        continue
                    best, hit = t, 0
                    for j, other in enumerate(panels):
                        tt = slab(cam, ray, np.array(other["min"]), np.array(other["max"]))
                        if tt is not None and 1e-3 < tt < best:
                            best, hit = tt, j
                    if hit == 0:
                        xs.append(source[y, x].mean())
                        ys.append(render[y, x].mean())
            if len(xs) > 200:
                corrs.append(float(np.corrcoef(xs, ys)[0, 1]))
        if corrs:
            print(f"render vs source (floor): median corr {np.median(corrs):+.3f} over {len(corrs)} poses")


if __name__ == "__main__":
    main()

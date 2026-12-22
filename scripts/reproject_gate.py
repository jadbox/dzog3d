#!/usr/bin/env python3
"""Novel-view reprojection: does the observed high-pass survive from the nearest
recorded view?

The per-panel page was measured out: the footage's high frequency is not on the
panels, it is the geometry the seed lacks. The renderer's stated mode is
image-based — take the observed view, carry its high-pass through the recorded
track. Before building that as a GPU pass, this measures what it can carry at a
*held-out* pose from the nearest *fit* view:

  world(pixel) -> project into the nearest fit camera -> its frame's high-pass
                -> render low-pass + that high-pass

Two numbers, both at the same holdout poses:

  bound        render + the *holdout* frame's own high-pass (the tautology: what
               a recorded-pose channel could give, and what the renderer cannot
               have at a novel pose)
  reprojected  render + the *nearest fit* frame's high-pass (what the channel can
               actually give, with a world-space disocclusion test)

usage: python3 scripts/reproject_gate.py <bundle> <evidence> <frames> <work> [poses]
"""
import json
import math
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

import rheo_measure as M

RHEO = M.RHEO
PLAY = M.PLAY
W, H = 960, 540


def seed_frame(scene):
    frame = M.Frame.of(scene)
    return (frame.rotation, frame.scale, frame.origin)


def cameras(evidence, rotation, scale, origin, split):
    """Recorded cameras as plain dicts (position, forward, to_camera)."""
    frame = M.Frame(rotation, scale, origin)
    return {
        name: {"position": camera.position, "forward": camera.forward,
               "to_camera": camera.to_camera}
        for name, camera in M.cameras(evidence, frame, split).items()
    }


def pose_of(camera, fov_deg):
    placed = M.Camera(camera["name"] if "name" in camera else "",
                      camera["position"], camera["forward"], camera["to_camera"])
    return M.pose_of(placed, fov_deg)


def render(bundle, pose, out_png, exposure):
    return M.render(bundle, pose, out_png, exposure, W, H, out_png.parent)


def score(source, render_png):
    return M.score_image(source, render_png)


def camera_rays(pose):
    return M.camera_rays(pose, W, H)


def first_hit(origin, direction, boxes):
    return M.first_hit(origin, direction, boxes)


def surfel_normals(points, neighbours=16):
    """Local tangent frame per point: the k-neighbour PCA normal and radius."""
    pts = np.asarray(points, float)
    normals = np.zeros_like(pts)
    radii = np.zeros(len(pts))
    for start in range(0, len(pts), 256):
        chunk = pts[start:start + 256]
        d = np.linalg.norm(chunk[:, None, :] - pts[None, :, :], axis=-1)
        order = np.argsort(d, axis=1)[:, :neighbours]
        for row, index in enumerate(range(start, start + len(chunk))):
            local = pts[order[row]] - pts[order[row]].mean(axis=0)
            covariance = local.T @ local
            values, vectors = np.linalg.eigh(covariance)
            normals[index] = vectors[:, 0]
            radii[index] = np.sqrt(max(values[2], 0.0)) + 1.0e-3
    return normals, radii


def surfel_depth(pose, points, spacing_px_scale=1.0):
    """Plain point splat: the nearest sample's *range* at each pixel."""
    origin = np.array(pose["position"], float)
    forward = np.array([np.sin(pose["yaw"]) * np.cos(pose["pitch"]),
                        np.sin(pose["pitch"]),
                        np.cos(pose["yaw"]) * np.cos(pose["pitch"])])
    right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
    up = np.cross(right, forward)
    tan_half = np.tan(0.5 * np.radians(pose["fov_deg"]))
    focal = W / (2.0 * tan_half * (W / H))
    pts = np.asarray(points, float)
    rel = pts - origin
    z = rel @ forward
    ran = np.linalg.norm(rel, axis=-1)
    front = z > 0.3
    ndc_x = (rel @ right) / np.maximum(z, 1e-6) / (tan_half * (W / H))
    ndc_y = (rel @ up) / np.maximum(z, 1e-6) / tan_half
    px = (ndc_x + 1.0) * 0.5 * W - 0.5
    py = (1.0 - ndc_y) * 0.5 * H - 0.5
    keep = np.flatnonzero(front)
    spacing = np.full(len(pts), np.inf)
    for start in range(0, len(keep), 512):
        chunk = keep[start:start + 512]
        d = np.linalg.norm(pts[chunk][:, None, :] - pts[None, :, :], axis=-1)
        d.sort(axis=1)
        spacing[chunk] = d[:, min(8, d.shape[1] - 1)]
    depth = np.full((H, W), np.inf)
    for index in keep:
        radius = int(np.clip(np.ceil(0.5 * spacing_px_scale * spacing[index]
                                     / max(z[index], 1e-3) * focal), 1, 12))
        x0 = int(np.floor(px[index])) - radius
        x1 = int(np.floor(px[index])) + radius + 1
        y0 = int(np.floor(py[index])) - radius
        y1 = int(np.floor(py[index])) + radius + 1
        if x1 <= 0 or y1 <= 0 or x0 >= W or y0 >= H:
            continue
        xs = np.arange(max(x0, 0), min(x1, W))
        ys = np.arange(max(y0, 0), min(y1, H))
        if xs.size == 0 or ys.size == 0:
            continue
        window = depth[ys[0]:ys[-1] + 1, xs[0]:xs[-1] + 1]
        np.minimum(window, ran[index], out=window)
    return depth, np.isfinite(depth)


def surfel_depth_oriented(pose, points, normals, radii, grow=0.5, edge_on=0.15):
    """Oriented surfels, accepted by their *projected* radius and culled edge-on.

    A disc sized by the 3-D spacing and accepted by a 3-D ball admits rays that
    graze the disc's plane far from the surface; limiting acceptance to the
    projected footprint and rejecting discs seen below the tangent keeps the
    buffer a surface (measured on Quake: 0.67 of samples within 2 cm).
    """
    origin = np.array(pose["position"], float)
    forward = np.array([np.sin(pose["yaw"]) * np.cos(pose["pitch"]),
                        np.sin(pose["pitch"]),
                        np.cos(pose["yaw"]) * np.cos(pose["pitch"])])
    right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
    up = np.cross(right, forward)
    tan_half = np.tan(0.5 * np.radians(pose["fov_deg"]))
    focal = W / (2.0 * tan_half * (W / H))
    depth = np.full((H, W), np.inf)
    for centre, normal, spacing in zip(np.asarray(points, float), normals, radii):
        rel = centre - origin
        z = rel @ forward
        if z <= 0.3:
            continue
        view = rel / max(np.linalg.norm(rel), 1e-9)
        if abs(normal @ view) < edge_on:
            continue
        if normal @ view > 0:
            normal = -normal
        radius_px = float(np.clip(np.ceil(spacing / z * focal * grow), 0.0, 48.0))
        if radius_px < 0.5:
            continue
        centre_px = W * 0.5 * (1.0 + (rel @ right) / z / (tan_half * (W / H)))
        centre_py = H * 0.5 * (1.0 - (rel @ up) / z / tan_half)
        x0 = int(max(np.floor(centre_px - radius_px), 0))
        x1 = int(min(np.ceil(centre_px + radius_px), W - 1))
        y0 = int(max(np.floor(centre_py - radius_px), 0))
        y1 = int(min(np.ceil(centre_py + radius_px), H - 1))
        if x1 < x0 or y1 < y0:
            continue
        xs = np.arange(x0, x1 + 1)
        ys = np.arange(y0, y1 + 1)
        inside_disc = ((xs[None, :] - centre_px) ** 2
                       + (ys[:, None] - centre_py) ** 2) <= radius_px ** 2
        if not inside_disc.any():
            continue
        ndc_x = (xs + 0.5) * (2.0 / W) - 1.0
        ndc_y = 1.0 - (ys + 0.5) * (2.0 / H)
        dirs = (forward[None, None, :]
                + right[None, None, :] * (ndc_x[None, :, None] * (W / H) * tan_half)
                + up[None, None, :] * (ndc_y[:, None, None] * tan_half))
        denominator = dirs @ normal
        numerator = float(normal @ centre) - float(normal @ origin)
        with np.errstate(divide="ignore", invalid="ignore"):
            t = numerator / denominator
        length = np.linalg.norm(dirs, axis=-1)
        good = np.isfinite(t) & (t * length > 0.3) & (denominator < 0)
        hit = origin[None, None, :] + dirs * np.where(good, t, 0.0)[..., None]
        on_disc = np.linalg.norm(hit - centre[None, None, :], axis=-1) <= spacing * 0.75
        accept = good & on_disc & inside_disc
        window = depth[y0:y1 + 1, x0:x1 + 1]
        np.minimum(window, np.where(accept, t * length, np.inf), out=window)
    return depth, np.isfinite(depth)


def _sweep(pose, reference, reference_gray, target, initial_depth, intrinsics,
           span, steps, blur):
    fx, fy, cx, cy = intrinsics
    origin = np.array(pose["position"], float)
    direction = camera_rays(pose)
    offsets = np.linspace(-span, span, steps)
    cost = np.full((steps,) + target.shape, np.inf, dtype=np.float32)
    for step, offset in enumerate(offsets):
        depth = np.maximum(initial_depth + offset, 0.3)
        world = origin + direction * depth[..., None]
        offset_world = world - reference["position"]
        camera_direction = offset_world @ reference["to_camera"].T
        z = camera_direction[..., 2]
        u = cx + fx * camera_direction[..., 0] / np.where(np.abs(z) < 1e-6, 1e-6, z)
        v = cy + fy * camera_direction[..., 1] / np.where(np.abs(z) < 1e-6, 1e-6, z)
        inside = (z > 0.3) & (u >= 0) & (u < W - 1) & (v >= 0) & (v < H - 1)
        sampled = sample(reference_gray, u, v)
        difference = np.where(inside, (target - sampled) ** 2, np.inf)
        cost[step] = box_mean(difference, blur)
    best = np.argmin(cost, axis=0)
    refined = offsets[best].astype(np.float32)
    interior = (best > 0) & (best < steps - 1)
    rows = np.nonzero(interior)
    if rows[0].size:
        picked = best[rows]
        low = cost[picked - 1, rows[0], rows[1]]
        mid = cost[picked, rows[0], rows[1]]
        high = cost[picked + 1, rows[0], rows[1]]
        curve = low - 2 * mid + high
        safe = np.where(np.abs(curve) < 1e-9, 1e-9, curve)
        refined[rows] = offsets[picked] + 0.5 * (low - high) / safe * (offsets[1] - offsets[0])
    valid = np.isfinite(cost.min(axis=0))
    return np.maximum(initial_depth + refined, 0.3), valid


def stereo_refine(pose, reference, reference_image, target_image, initial_depth,
                  intrinsics):
    """Coarse-to-fine plane sweep against one recorded view (oracle-labelled)."""
    reference_gray = high_pass(np.asarray(reference_image, dtype=np.float32))
    target = high_pass(np.asarray(target_image, dtype=np.float32))
    depth = initial_depth
    for span, steps, blur in ((0.45, 25, 6), (0.06, 25, 1)):
        depth, valid = _sweep(pose, reference, reference_gray, target, depth,
                              intrinsics, span, steps, blur)
        if span == 0.06:
            return depth, valid
    return depth, np.ones_like(depth, dtype=bool)


def sweep_multi(pose, references, target, intrinsics,
                schedule=((2.5, 41, 4), (0.18, 31, 1), (0.02, 21, 0)),
                initial=3.0):
    """Photometric depth at the pose from recorded views only: a plane sweep with
    no geometric seed.

    The splat route is measured out (a disc sized by sampling spacing over-covers
    at silhouettes, so the buffer is nearer than its own samples at 52-100 % of
    them). Here each hypothesis is scored by how well *several* recorded views
    agree with the pose's own high band along the ray, so an over-covered disc
    cannot win: a wrong depth misregisters every reference at once.

    Labelled **oracle** while `target` is the pose's own image; pass a seed render
    or another recorded view to make it fit-only.
    """
    fx, fy, cx, cy = intrinsics
    origin = np.array(pose["position"], float)
    direction = camera_rays(pose)
    depth = np.full((H, W), float(initial))
    for span, steps, blur in schedule:
        offsets = np.linspace(-span, span, steps)
        total = np.zeros((H, W), dtype=np.float32)
        tallies = np.zeros((H, W), dtype=np.float32)
        per_hypothesis = []
        for step in range(steps):
            hypothesis = np.maximum(depth + offsets[step], 0.25)
            cost = np.zeros((H, W), dtype=np.float32)
            seen = np.zeros((H, W), dtype=np.float32)
            world = origin + direction * hypothesis[..., None]
            for reference, reference_gray in references:
                offset_world = world - reference["position"]
                camera_direction = offset_world @ reference["to_camera"].T
                z = camera_direction[..., 2]
                u = cx + fx * camera_direction[..., 0] / np.where(np.abs(z) < 1e-6, 1e-6, z)
                v = cy + fy * camera_direction[..., 1] / np.where(np.abs(z) < 1e-6, 1e-6, z)
                inside = (z > 0.25) & (u >= 0) & (u < W - 1) & (v >= 0) & (v < H - 1)
                sampled = sample(reference_gray, u, v)
                cost += np.where(inside, (target - sampled) ** 2, 0.0)
                seen += inside.astype(np.float32)
            per_hypothesis.append(np.where(seen > 0, cost / np.maximum(seen, 1), np.inf))
        stack = np.stack(per_hypothesis)
        if blur > 0:
            stack = np.stack([box_mean(layer, blur) for layer in stack])
        best = np.argmin(stack, axis=0)
        picked = offsets[best].astype(np.float32)
        interior = (best > 0) & (best < steps - 1)
        rows = np.nonzero(interior)
        if rows[0].size:
            idx = best[rows]
            low = stack[idx - 1, rows[0], rows[1]]
            mid = stack[idx, rows[0], rows[1]]
            high = stack[idx + 1, rows[0], rows[1]]
            curve = low - 2 * mid + high
            safe = np.where(np.abs(curve) < 1e-9, 1e-9, curve)
            picked[rows] = offsets[idx] + 0.5 * (low - high) / safe * (offsets[1] - offsets[0])
        depth = np.where(np.isfinite(stack.min(axis=0)), np.maximum(depth + picked, 0.25), depth)
    return depth, np.isfinite(depth)


high_pass = M.high_pass
box_mean = M.box_mean
sample = M.sample


def fill_holes(depth, rounds=3):
    """Grow the nearest known depth into holes: the surface is continuous, so a
    pixel the samples missed takes its neighbour's depth, not infinity."""
    filled = depth.copy()
    inverse = np.where(np.isfinite(filled), 1.0 / np.maximum(filled, 1e-3), 0.0)
    for _ in range(rounds):
        padded = np.pad(inverse, 1, mode="edge")
        stack = np.stack([
            padded[0:-2, 1:-1], padded[2:, 1:-1], padded[1:-1, 0:-2], padded[1:-1, 2:],
            padded[0:-2, 0:-2], padded[0:-2, 2:], padded[2:, 0:-2], padded[2:, 2:],
        ]).max(axis=0)
        inverse = np.where(inverse > 0, inverse, stack)
    return np.where(inverse > 0, 1.0 / np.maximum(inverse, 1e-9), np.inf), np.isfinite(inverse)


def blocked(origin, points, boxes):
    """True where a box stands between `origin` and `points`."""
    offset = points - origin
    distance = np.linalg.norm(offset, axis=-1)
    direction = offset / np.maximum(distance, 1e-9)[..., None]
    blocked_any = np.zeros(direction.shape[:2], bool)
    for lo, hi in boxes:
        inv = 1.0 / np.where(np.abs(direction) < 1e-9, 1e-9, direction)
        t0 = (lo - origin) * inv
        t1 = (hi - origin) * inv
        near = np.maximum(np.minimum(t0, t1), 0.0).max(axis=-1)
        far = np.minimum(np.maximum(t0, t1), np.inf).min(axis=-1)
        blocked_any |= (far > near) & (near > 1e-3) & (near < distance - 0.08)
    return blocked_any


def main() -> None:
    bundle, evidence_path, frames, work = map(Path, sys.argv[1:5])
    poses_wanted = int(sys.argv[5]) if len(sys.argv) > 5 else 6
    depth_source = ("stereo" if "--depth-stereo" in sys.argv
                    else "surfel" if "--depth-surfel" in sys.argv else "panel")
    work.mkdir(parents=True, exist_ok=True)
    unpacked = work / "scene"
    subprocess.run([RHEO, "bundle", "unpack", str(bundle), str(unpacked)],
                   check=True, capture_output=True)
    scene = json.loads((unpacked / "sections/scene.bin").read_text())
    evidence = json.loads(evidence_path.read_text())
    # The frame size is the capture's, not a constant: the Quake corpus is
    # 960x600 and the film corpus 960x540, and every projection here is in pixels.
    global W, H
    W = int(evidence["intrinsics"]["width"])
    H = int(evidence["intrinsics"]["height"])
    rotation, scale, origin = seed_frame(scene)
    fov = float(scene["camera"]["fov_deg"])
    boxes = [(np.array(p["min"], float), np.array(p["max"], float)) for p in scene["panels"]]
    fit = cameras(evidence, rotation, scale, origin, "fit")
    holdout = cameras(evidence, rotation, scale, origin, "holdout")
    intrinsics = evidence["intrinsics"]
    fx, fy, cx, cy = (float(intrinsics[k]) for k in ("fx", "fy", "cx", "cy"))

    fit_points = [
        scale * (rotation @ np.array(point["xyz"], float) - origin)
        for point in evidence["points"]
        if any(observation["camera"] in fit for observation in point.get("observations", []))
    ]
    fit_normals, fit_radii = surfel_normals(fit_points)
    fit_pose = {name: pose_of(camera, fov) for name, camera in fit.items()}
    reference_cache = {}
    names = sorted(holdout)[:poses_wanted]
    pose_files = {name: pose_of(holdout[name], fov) for name in names}
    probe = work / "probe"
    ratios = []
    for name in names:
        source_path = frames / name
        if not source_path.exists():
            continue
        image = Image.open(source_path).convert("L")
        if not render(bundle, pose_files[name], probe / f"p_{name}", 1.0):
            continue
        drawn = np.asarray(Image.open(probe / f"p_{name}").convert("L"), dtype=float)
        ratios.append(float(np.asarray(image, dtype=float).mean() / max(drawn.mean(), 1e-3)))
    exposure = float(np.median(ratios))
    print(f"poses {len(names)}  exposure {exposure:.2f}")

    rows = []
    for name in names:
        source_path = frames / name
        if not source_path.exists():
            continue
        src = np.asarray(Image.open(source_path).convert("L"), dtype=np.float32)
        if not render(bundle, pose_files[name], work / f"r_{name}", exposure):
            continue
        drawn = np.asarray(Image.open(work / f"r_{name}").convert("L"), dtype=np.float32)
        origin_p = np.array(pose_files[name]["position"])
        direction = camera_rays(pose_files[name])
        # The nearest recorded fit view, by position and orientation. It is the
        # carry's source and, for the stereo stage, its reference.
        here = np.array([np.sin(pose_files[name]["yaw"]) * np.cos(pose_files[name]["pitch"]),
                         np.sin(pose_files[name]["pitch"]),
                         np.cos(pose_files[name]["yaw"]) * np.cos(pose_files[name]["pitch"])])
        def view_cost(probe):
            look = fit[probe]["forward"] / np.linalg.norm(fit[probe]["forward"])
            angle = np.arccos(np.clip(look @ here, -1.0, 1.0))
            return np.linalg.norm(fit[probe]["position"] - origin_p) + 2.0 * angle
        choice = min(fit, key=view_cost)
        camera = fit[choice]
        panel_depth = first_hit(origin_p, direction, boxes)
        if depth_source in ("surfel", "stereo"):
            depth, sampled = surfel_depth_oriented(pose_files[name], fit_points,
                                                   fit_normals, fit_radii)
            depth, sampled = fill_holes(depth)
            # Where the samples do not reach, the seed's own surfaces answer: the
            # splat refines the panels, it does not replace them. Without this the
            # carry covers a quarter of the frame (measured on Quake: 0.21-0.24)
            # and every gain is carried by that quarter.
            depth = np.where(sampled, depth, panel_depth)
            hit = sampled | np.isfinite(panel_depth)
            if depth_source == "stereo":
                refined, valid = stereo_refine(
                    pose_files[name], camera,
                    np.asarray(Image.open(frames / choice).convert("L"), dtype=np.float32),
                    src, depth, (fx, fy, cx, cy))
                depth = np.where(valid, refined, depth)
        else:
            depth = first_hit(origin_p, direction, boxes)
            sampled = np.isfinite(depth)
        hit_panel = np.isfinite(panel_depth)
        if not np.any(sampled):
            sampled = hit_panel
            depth = panel_depth
        world = origin_p + direction * np.where(hit, depth, 0.0)[..., None]
        # A second world point from the seed's own panels alone: where the splat
        # disagrees with the reference view, the disagreement is the splat's
        # uncertainty, not an occlusion, so the panel answers instead of the
        # pixel being dropped (measured: 5-14 % of the frame was uncovered).
        world_panel = origin_p + direction * np.where(hit_panel, panel_depth, 0.0)[..., None]

        # Several recorded views, nearest first: one view cannot see the whole
        # frame (its edges fall outside), so a pixel takes the nearest view that
        # does see it. Inside, per pixel, the first winner stays.
        candidates = sorted(fit, key=view_cost)[:4]
        carry_band = np.zeros_like(drawn)
        low = np.asarray(Image.fromarray(drawn.astype(np.uint8)).filter(
            ImageFilter.GaussianBlur(3.0)), dtype=np.float32)
        inside = np.zeros_like(drawn, dtype=bool)
        chosen_view = []
        for view_name in candidates:
            view = fit[view_name]
            image = np.asarray(Image.open(frames / view_name).convert("L"), dtype=np.float32)
            band = high_pass(image)
            if view_name not in reference_cache:
                reference_cache[view_name] = fill_holes(surfel_depth_oriented(
                    fit_pose[view_name], fit_points, fit_normals, fit_radii)[0])[0]
            reference_depth = reference_cache[view_name]
            for source_world, source_hit in ((world, hit), (world_panel, hit_panel)):
                offset = source_world - view["position"]
                camera_dir = offset @ view["to_camera"].T
                z = camera_dir[..., 2]
                u = cx + fx * camera_dir[..., 0] / np.where(np.abs(z) < 1e-6, 1e-6, z)
                v = cy + fy * camera_dir[..., 1] / np.where(np.abs(z) < 1e-6, 1e-6, z)
                visible = (
                    source_hit & (z > 1e-3)
                    & (u >= 0) & (u < src.shape[1] - 1)
                    & (v >= 0) & (v < src.shape[0] - 1)
                    & ~inside
                )
                if not visible.any():
                    continue
                ref_ui = np.clip(np.round(u).astype(int), 0, W - 1)
                ref_vi = np.clip(np.round(v).astype(int), 0, H - 1)
                ref_sample = reference_depth[ref_vi, ref_ui]
                # Range, not axial depth: the buffer stores ranges along the ray.
                reference_range = np.linalg.norm(offset, axis=-1)
                agrees = (~np.isfinite(ref_sample)) | (np.abs(reference_range - ref_sample) <= 0.30)
                take = visible & agrees
                if not take.any():
                    continue
                stacked = sample(band, u, v)
                carry_band = np.where(take, stacked, carry_band)
                inside |= take
                chosen_view.append((view_name, int(take.sum())))
            if inside.mean() > 0.985:
                break

        # Diagnostics for the shift probe and the report keep their meaning.
        # Contrast match: the carried band comes from one recorded view, whose
        # local contrast differs from the target's. Scale it to the target's own
        # high-band standard deviation inside the carried region (measured on
        # Quake: the carried edge exceeded the identity bound's while SSIM stayed
        # 0.02 short — amplitude, not structure).
        if "contrast" not in globals() or True:
            pass
        # The observation replaces the high band where it is carried: adding it
        # to the render's own high band over-counts detail the render already has
        # and the misfit then costs SSIM (measured: edge 0.184 -> 0.312 with SSIM
        # 0.2254 -> 0.1958 when the bands were summed).
        carry = carry_band
        # Off by default: matching the carried band's total std oversharpens it
        # (measured on Quake: SSIM 0.6966 -> 0.6931, edge 0.336 -> 0.370), so the
        # residual is not a plain amplitude error. `--contrast-match` ablates it.
        if "--contrast-match" in sys.argv:
            target_band = high_pass(np.asarray(Image.open(frames / name).convert("L"),
                                               dtype=np.float32))
            carried_std = float(carry[inside].std()) if inside.any() else 0.0
            target_std = float(target_band[inside].std()) if inside.any() else 0.0
            if carried_std > 1e-6:
                carry = carry * (target_std / carried_std)
        reprojected = drawn.copy()
        reprojected[inside] = np.clip(low[inside] + carry[inside], 0, 255)
        bound = np.clip(drawn + high_pass(src), 0, 255)

        # Registration probe: how far the carried band sits from the holdout's
        # own high band, and what a best shift would recover.
        true_hp = high_pass(src)
        carry_full = np.zeros_like(drawn)
        carry_full[inside] = carry[inside]
        best = (0, 0, -1.0)
        for dy in range(-4, 5):
            for dx in range(-4, 5):
                shifted = np.roll(carry_full, (dy, dx), axis=(0, 1))
                a = shifted[inside] - shifted[inside].mean()
                b = true_hp[inside] - true_hp[inside].mean()
                denom = math.sqrt(float((a * a).sum() * (b * b).sum()))
                if denom <= 0:
                    continue
                corr = float((a * b).sum()) / denom
                if corr > best[2]:
                    best = (dx, dy, corr)
        print(f"  {name}: views {[v for v, _ in chosen_view]}  "
              f"carry std {carry[inside].std():.1f}  source hp std {true_hp[inside].std():.1f}")
        shifted_carry = np.roll(carry_full, (best[1], best[0]), axis=(0, 1))
        aligned = drawn.copy()
        aligned[inside] = np.clip(low[inside] + shifted_carry[inside], 0, 255)

        paths = {}
        for label, image in (("styled", drawn), ("reprojected", reprojected),
                             ("aligned", aligned), ("bound", bound)):
            path = work / f"{label}_{name}"
            Image.fromarray(image.astype(np.uint8)).save(path)
            paths[label] = score(source_path, path)
        rows.append((name, choice, float(inside.mean()), paths, best))

    if not rows:
        print("no poses scored")
        return
    for label in ("styled", "reprojected", "aligned", "bound"):
        mae = np.median([r[3][label][0] for r in rows])
        edge = np.median([r[3][label][1] for r in rows])
        ssim = np.median([r[3][label][2] for r in rows])
        print(f"{label:12} MAE {mae:6.2f}  edge {edge:.3f}  SSIM {ssim:.4f}")
    for label in ("reprojected", "aligned", "bound"):
        wins = sum(1 for r in rows if r[3][label][2] > r[3]["styled"][2])
        gains = [r[3][label][2] - r[3]["styled"][2] for r in rows]
        print(f"{label:12} SSIM wins {wins}/{len(rows)}  median gain {np.median(gains):+.4f}")
    print(f"carried fraction of pixels: median {np.median([r[2] for r in rows]):.2f}")
    for name, choice, inside, _, best in rows:
        print(f"  {name} <- {choice}  inside {inside:.2f}  shift {best[0]:+d},{best[1]:+d} corr {best[2]:+.2f}")


if __name__ == "__main__":
    main()

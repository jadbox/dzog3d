#!/usr/bin/env python3
"""Bake each panel's observed page from the SfM track.

The renderer already draws a panel's `sample` (the footage's own pixels) instead
of a fitted colour when one is present: `Panel.sample` -> material texture ->
atlas tile -> shaded. This cooks that page.

For every panel the page is sampled by projecting its texel grid into each fit
camera through the recorded frame, keeping only texels the camera saw first
(no other panel in front) and weighting by foreshortening and inverse square.
Each camera's own median on the panel divides out its auto-exposure, so the page
carries the panel's *form* and not its magnitude: the fitted albedo sets the
level, the track sets the structure. That is why no de-lighting pass is needed
here — the ratio removes the mean, and the renderer's light law applies to the
albedo as before.

usage: python3 scripts/panel_pages.py <bundle> <evidence> <frames> <out> [texels]
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

RHEO = "target/fast/dzog-tool"


def quat_rotation(q) -> np.ndarray:
    w, x, y, z = q
    n = (w * w + x * x + y * y + z * z) ** 0.5
    w, x, y, z = w / n, x / n, y / n, z / n
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def slab_enter(origin, direction, lo, hi):
    """Ray/AABB entry parameter, inf when it misses or starts inside."""
    inv = np.where(np.abs(direction) < 1e-9, 1e9, 1.0 / np.where(direction == 0, 1e-9, direction))
    t0 = (lo - origin) * inv
    t1 = (hi - origin) * inv
    near = np.minimum(t0, t1)
    far = np.maximum(t0, t1)
    return np.maximum(near.max(axis=-1), 0.0), far.min(axis=-1)


def panel_basis(entry):
    """The renderer's own panel basis: the thin axis is the normal, and the page's
    u, v are the axes that follow it in order (`level.rs`). The page is stored as
    the footage framed it: column 0 is the panel's max-u end and row 0 its max-v
    end, so both page axes run opposite the panel's in-plane axes."""
    lo = np.array(entry["min"], float)
    hi = np.array(entry["max"], float)
    extent = hi - lo
    normal_axis = int(np.argmin(extent))
    u_axis, v_axis = (normal_axis + 1) % 3, (normal_axis + 2) % 3
    return lo, hi, normal_axis, u_axis, v_axis


def main() -> None:
    bundle, evidence_path, frames, out = map(Path, sys.argv[1:5])
    texels = int(sys.argv[5]) if len(sys.argv) > 5 else 64
    # A high-pass keeps the microstructure and gives the low frequency back to
    # the light. Radius 0 is a lightmap page: the full observed radiance, for
    # the observed-radiance face (Task 4.1).
    page_hp_radius = float(sys.argv[6]) if len(sys.argv) > 6 else 3.0
    high_pass = page_hp_radius > 0
    # Probe mode: a synthetic stripe page. If the render's own high-pass rises,
    # the sampling path is live; if not, the plumbing is the blocker, not the
    # page's content.
    pattern = len(sys.argv) > 7 and sys.argv[7] == "pattern"
    delight = "--delight" in sys.argv
    smooth_radius = int(sys.argv[sys.argv.index("--smooth") + 1]) if "--smooth" in sys.argv else 0
    flip = "--no-flip" not in sys.argv
    only = None
    if "--panels" in sys.argv:
        only = {int(v) for v in sys.argv[sys.argv.index("--panels") + 1].split(",")}
    transfer_source = None
    if "--transfer" in sys.argv:
        transfer_source = int(sys.argv[sys.argv.index("--transfer") + 1])
    transfer_mean = "--transfer-mean" in sys.argv
    # The face is a measurement of the surface, per panel: a reflectance panel
    # (A=0) is a detail whose light the renderer applies; every other page is
    # the observed radiance (A=1).
    reflectance = set()
    if "--reflectance" in sys.argv:
        reflectance = {int(v) for v in sys.argv[sys.argv.index("--reflectance") + 1].split(",") if v}
    # Dense support (--dense-points <f32 xyz evidence units>): the fused
    # field joins the occlusion support, and --skip-box-occlusion then
    # replaces the O(panels) slab loop (the bake's dominant cost at
    # hundreds of panels) with the per-camera support depth buffer.
    dense_points = None
    if "--dense-points" in sys.argv:
        raw = np.fromfile(sys.argv[sys.argv.index("--dense-points") + 1], dtype="<f4")
        dense_points = raw.reshape(-1, 3).astype(float)
    skip_box_occlusion = "--skip-box-occlusion" in sys.argv
    work = out.parent / (out.stem + "_pages")
    if work.exists():
        shutil.rmtree(work)
    subprocess.run([RHEO, "bundle", "unpack", str(bundle), str(work)],
                   check=True, capture_output=True)
    scene_path = work / "sections/scene.bin"
    scene = json.loads(scene_path.read_text())
    evidence = json.loads(evidence_path.read_text())

    frame = scene["observed"]["frame"]
    rotation = np.array(frame["rotation"], float)
    scale = float(frame["scale"])
    origin = np.array(frame["origin"], float)
    intrinsics = evidence["intrinsics"]
    fx, fy, cx, cy = (float(intrinsics[k]) for k in ("fx", "fy", "cx", "cy"))
    width_px = int(intrinsics["width"])
    height_px = int(intrinsics["height"])

    camera_world = {}
    for camera in evidence["cameras"]:
        if camera["split"] != "fit":
            continue
        center = np.array(camera["center"], float)
        camera_world[camera["name"]] = (
            scale * (rotation @ center - origin),
            # world -> camera: the quaternion is evidence -> camera, so the
            # frame rotation (evidence <- world) must precede it. Without the
            # frame factor the pose is transposed: measured, panel centres fall
            # in-frame 0/30 cameras instead of 25-28/30 and the pages bake the
            # wrong pixels.
            quat_rotation(camera["quaternion"]) @ rotation.T,
        )
    print(f"cameras {len(camera_world)} fit, panels {len(scene['panels'])}")

    boxes = [(np.array(p["min"], float), np.array(p["max"], float)) for p in scene["panels"]]
    # The reconstruction's own support is the occluder the panel boxes cannot be:
    # a foreground actor is not a box, and baking its pixels into the wall is the
    # measured cause of a salmon slab that sweeps as the camera moves.
    support = np.array([q["xyz"] for q in evidence.get("points", [])], float)
    if dense_points is not None and len(dense_points):
        support = np.vstack([support, dense_points]) if len(support) else dense_points
    if len(support):
        support = scale * (support @ rotation.T) - scale * origin
    else:
        support = np.zeros((0, 3))
    images = {}
    for name in camera_world:
        path = frames / name
        if not path.exists():
            continue
        images[name] = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32) / 255.0

    # The support's depth buffer is per *camera*, not per panel: a panel only
    # reads it. Computing it inside the panel loop made a 33-panel bake
    # quadratic in the panel count (33 x 30 reprojections of 25k points).
    step = 4
    bh = height_px // step + 1
    bw = width_px // step + 1
    support_buffers: dict[str, np.ndarray] = {}

    def support_buffer(name: str, position, world_to_camera) -> np.ndarray:
        cached = support_buffers.get(name)
        if cached is not None:
            return cached
        buffer_ = np.full((bh, bw), np.inf)
        if len(support):
            off_s = support - position
            dist_s = np.linalg.norm(off_s, axis=1)
            dir_s = off_s / np.maximum(dist_s, 1e-6)[:, None]
            cam_s = dir_s @ world_to_camera.T
            z_s = cam_s[:, 2]
            u_s = cx + fx * cam_s[:, 0] / np.where(np.abs(z_s) < 1e-6, 1e-6, z_s)
            v_s = cy + fy * cam_s[:, 1] / np.where(np.abs(z_s) < 1e-6, 1e-6, z_s)
            ok_s = ((z_s > 1e-3) & (u_s >= 0) & (u_s < width_px - 1)
                    & (v_s >= 0) & (v_s < height_px - 1))
            if ok_s.any():
                np.minimum.at(
                    buffer_,
                    (np.minimum((v_s[ok_s] / step).astype(int), bh - 1),
                     np.minimum((u_s[ok_s] / step).astype(int), bw - 1)),
                    dist_s[ok_s],
                )
        support_buffers[name] = buffer_
        return buffer_

    for index, entry in enumerate(scene["panels"]):
        if only is not None and index not in only:
            continue
        lo, hi, normal_axis, u_axis, v_axis = panel_basis(entry)
        extent_u = hi[u_axis] - lo[u_axis]
        extent_v = hi[v_axis] - lo[v_axis]
        long_side = max(extent_u, extent_v)
        if long_side < 1e-3:
            continue
        tu = max(2, int(round(texels * extent_u / long_side)))
        tv = max(2, int(round(texels * extent_v / long_side)))
        # `level.rs` gives corner (min u, min v) the texture uv (w, h), so page
        # column 0 is the panel's max-u end and row 0 its max-v end. `--no-flip`
        # writes the identity mapping instead, as the ablation.
        if flip:
            grid_u = hi[u_axis] - extent_u * (np.arange(tu) + 0.5) / tu
            grid_v = hi[v_axis] - extent_v * (np.arange(tv) + 0.5) / tv
        else:
            grid_u = lo[u_axis] + extent_u * (np.arange(tu) + 0.5) / tu
            grid_v = lo[v_axis] + extent_v * (np.arange(tv) + 0.5) / tv
        points = np.zeros((tv, tu, 3))
        points[:, :, normal_axis] = 0.5 * (lo[normal_axis] + hi[normal_axis])
        points[:, :, u_axis] = grid_u[None, :]
        points[:, :, v_axis] = grid_v[:, None]
        normal = np.zeros(3)
        normal[normal_axis] = 1.0
        albedo = np.array(entry.get("albedo", [0.5, 0.5, 0.5]), float)
        # The page is *reflectance*: divide the observed radiance by the seed's
        # own irradiance at the texel, using the same law the shader applies
        # (`intensity * ndotl / (0.6 + d^2)`). Without this the page carries the
        # fit view's shading as albedo, which is wrong at every other pose
        # (measured: V1 MAE 68.6 -> 78.3).
        irradiance = np.ones((tv, tu), dtype=np.float32)
        if delight and scene.get("lights"):
            centre = points.reshape(-1, 3)
            for light in scene["lights"]:
                lp = np.array(light["position"], float)
                intensity = float(light["intensity"])
                d = lp[None, :] - centre
                dist = np.maximum(np.linalg.norm(d, axis=1), 1e-3)
                ndotl = np.abs((d / dist[:, None]) @ normal)
                irradiance += (intensity * ndotl / (0.6 + dist * dist)).reshape(tv, tu)

        total = np.zeros((tv, tu, 3))
        weight = np.zeros((tv, tu))
        for name, (position, world_to_camera) in camera_world.items():
            image = images.get(name)
            if image is None:
                continue
            offset = points - position
            distance = np.linalg.norm(offset, axis=-1)
            safe = np.maximum(distance, 1e-6)
            direction = offset / safe[..., None]
            camera_direction = direction @ world_to_camera.T
            depth = camera_direction[..., 2]
            u = cx + fx * camera_direction[..., 0] / np.where(np.abs(depth) < 1e-6, 1e-6, depth)
            v = cy + fy * camera_direction[..., 1] / np.where(np.abs(depth) < 1e-6, 1e-6, depth)
            facing = np.abs(direction @ normal)
            visible = (
                (depth > 1e-3)
                & (u >= 0) & (u < width_px - 1)
                & (v >= 0) & (v < height_px - 1)
                & (facing > 0.05)
            )
            if visible.sum() < 16:
                continue
            # Nothing else may stand between the eye and the texel: the panel
            # boxes, and the reconstruction's own points (the actor, the weapon).
            if len(support):
                buffer_ = support_buffer(name, position, world_to_camera)
                occ_u = np.clip((u / step).astype(int), 0, bw - 1)
                occ_v = np.clip((v / step).astype(int), 0, bh - 1)
                nearest = buffer_[occ_v, occ_u]
                visible &= ~(nearest < safe - 0.08)
            if not skip_box_occlusion:
                for other, (olo, ohi) in enumerate(boxes):
                    if other == index:
                        continue
                    enter, exit_ = slab_enter(position, direction, olo, ohi)
                    blocks = (enter > 1e-3) & (enter < safe - 0.05) & (exit_ > enter)
                    visible &= ~blocks
            if visible.sum() < 16:
                continue
            ui = np.clip(np.round(u).astype(int), 0, width_px - 1)
            vi = np.clip(np.round(v).astype(int), 0, height_px - 1)
            sampled = image[vi, ui]
            if delight:
                sampled = sampled / np.maximum(irradiance, 1e-6)[..., None]
            median = np.median(sampled[visible], axis=0)
            median = np.maximum(median, 1e-3)
            # Form, not magnitude: the camera's own mean leaves the sample.
            relative = sampled / median[None, None, :]
            w = np.where(visible, facing / (safe * safe), 0.0)
            total += w[..., None] * relative
            weight += w

        page = np.where(weight[..., None] > 0, total / np.maximum(weight, 1e-9)[..., None], 1.0)
        # A texel the track never saw keeps the fitted colour (relative 1).
        page = np.where(weight[..., None] > 0, page, 1.0)
        # Form, not magnitude: the page keeps the observed microstructure and
        # gives the low frequency back to the field. A page that carries the
        # footage's shading as well double-counts the render's own light law
        # (measured: +11 MAE, edge 0.127 -> 0.083) — the bound that matters is
        # "render low-pass + source high-pass", so the page is high-passed.
        if high_pass:
            from PIL import ImageFilter
            kept = np.zeros_like(page)
            for channel in range(3):
                layer = Image.fromarray((np.clip(page[..., channel], 0, 4) / 4 * 255).astype(np.uint8))
                low = np.asarray(layer.filter(ImageFilter.GaussianBlur(page_hp_radius)), dtype=np.float32) / 255.0 * 4
                kept[..., channel] = page[..., channel] / np.maximum(low, 1e-3)
            page = np.clip(kept, 0.25, 4.0)
        # A high-pass sharpens the observed microstructure; on a *smooth* surface
        # it also sharpens the per-texel noise from multi-view sampling, which
        # flickers under motion (measured: the floor's page shimmer). A median
        # removes that noise and keeps the structure the high-pass kept. It is a
        # profile choice because a brick wants the high-pass and no median.
        if smooth_radius > 0:
            from PIL import ImageFilter
            for channel in range(3):
                layer = Image.fromarray((np.clip(page[..., channel], 0, 1) * 255).astype(np.uint8))
                page[..., channel] = np.asarray(
                    layer.filter(ImageFilter.MedianFilter(smooth_radius)), dtype=np.float32
                ) / 255.0
        if pattern:
            stripe = 0.5 + 0.5 * np.sign(np.sin(np.arange(tu) * (2 * np.pi / 8.0)))
            page = np.repeat(stripe[None, :, None], tv, axis=0)
            page = np.repeat(page, 3, axis=2)
        # The page's alpha names the face: 255 when the page is the full
        # observed radiance (it carries the light), 0 when it is a high-passed
        # reflectance detail (the light must be applied). One record, one face.
        face = 0.0 if (high_pass or index in reflectance) else 255.0
        rgba = np.concatenate(
            [np.clip(page * albedo[None, None, :], 0.0, 1.0) * 255.0,
             np.full((tv, tu, 1), face)],
            axis=-1,
        ).astype(np.uint8)
        entry["sample"] = {
            "width": tu,
            "height": tv,
            "rgba": rgba.reshape(-1).astype(int).tolist(),
        }
        entry["sample_provenance"] = "observed-page"
        seen = float((weight > 0).mean())
        if seen <= 0.0:
            # A panel the track never saw carries no page: the fitted albedo is
            # its honest face. A flat stand-in would be a page claim without an
            # observation, and it also hides the difference in the gate.
            entry.pop("sample", None)
            entry.pop("sample_provenance", None)
            print(f"  panel {index:2} {tu}x{tv}  unseen: no page")
            continue
        print(f"  panel {index:2} {tu}x{tv}  seen {seen:.2f}  albedo {np.round(albedo,3)}")

    if transfer_source is not None:
        source = scene["panels"][transfer_source]
        page = source.get("sample")
        if page is None:
            raise SystemExit(f"transfer source panel {transfer_source} has no observed page")
        if transfer_mean:
            # Form lives in the geometry; a mean colour page lets the lap
            # boards and shadow gaps carry the structure without double stripes.
            rgba = np.asarray(page["rgba"], dtype=np.float32).reshape(
                page["height"], page["width"], 4
            )
            mean = np.clip(rgba[..., :3].reshape(-1, 3).mean(axis=0), 0, 255)
            page = {
                "width": 1,
                "height": 1,
                "rgba": [int(round(v)) for v in mean] + [0],
            }
        for index, entry in enumerate(scene["panels"]):
            if only is not None and index not in only:
                continue
            if "sample" in entry:
                continue
            entry["sample"] = page
            entry["sample_provenance"] = "inferred-from-p-set"
            entry["provenance"] = "inferred"
            print(f"  panel {index:2} transfer <- {transfer_source}  (inferred-from-p-set)")

    scene_path.write_text(json.dumps(scene))
    manifest = work / "manifest.json"
    spec = []
    for section in json.loads(manifest.read_text())["sections"]:
        # Unpack sanitizes '/' -> '__' in filenames (seed_build fixed the
        # same bug there; keep both packers consistent).
        spec += ["--section",
                 f"{section['name']}={section['role']}={work / 'sections' / (section['name'].replace('/', '__') + '.bin')}"]
    args = [RHEO, "bundle", "pack", "--manifest", str(manifest)]
    if "--no-seed" not in sys.argv:
        args.append("--seed")
    args += spec + ["--out", str(out)]
    subprocess.run(args, check=True, capture_output=True)
    print(f"pages -> {out}")


if __name__ == "__main__":
    main()

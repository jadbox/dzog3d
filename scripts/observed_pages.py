#!/usr/bin/env python3
"""Bake a panel's observed mean colour from the bundle's OBSV pages.

The SfM-evidence pages only cover a narrow fit window. The bundle already
carries the 16 registered observed pages in render frame, so this baker
projects a panel's sample grid into those pages directly.

This first version writes a 1x1 reflectance page: the observed hue at the
panel's fitted albedo level. The explicit form (lap boards, joints) carries the
structure; a mean page avoids duplicating it. Unseen panels can inherit a seen
panel's page with --transfer.

usage: observed_pages.py <bundle.rheob> <out.rheob> [--panels i,j]
                          [--transfer SRC] [--no-seed]
"""
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

def srgb_to_linear(value):
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)

REPO = Path(__file__).resolve().parent.parent
RHEO = REPO / "target/fast/dzog-tool"
BUNDLE = Path(sys.argv[1])
OUT = Path(sys.argv[2])


def arg(flag, cast=int, default=None):
    if flag not in sys.argv:
        return default
    return cast(sys.argv[sys.argv.index(flag) + 1])


only = None
if "--panels" in sys.argv:
    only = {int(v) for v in sys.argv[sys.argv.index("--panels") + 1].split(",")}
texels = arg("--texels", int, 0)
texel_panels = None
if "--texel-panels" in sys.argv:
    texel_panels = {
        int(v) for v in sys.argv[sys.argv.index("--texel-panels") + 1].split(",")
    }
transfer_source = arg("--transfer", int)
transfer_large = arg("--transfer-large", float, 0.0)
delight = "--delight" in sys.argv
albedo_out = "--albedo" in sys.argv
material_mean = "--material-mean" in sys.argv
if albedo_out and not delight:
    raise SystemExit("--albedo needs --delight (observed radiance is not reflectance)")

work = Path("/tmp/opencode/observed_pages_work")
if work.exists():
    shutil.rmtree(work)
subprocess.run([str(RHEO), "bundle", "unpack", str(BUNDLE), str(work)], check=True)
scene_path = work / "sections/scene.bin"
scene = json.loads(scene_path.read_text())
raw = (work / "sections/evidence__appearance.bin").read_bytes()
assert raw[:4] == b"OBSV"
count = struct.unpack_from("<I", raw, 4)[0]
off = 8
views = []
for _ in range(count):
    pos = struct.unpack_from("<3f", raw, off)
    yaw, pitch, fov, roll = struct.unpack_from("<4f", raw, off + 12)
    nlen = struct.unpack_from("<I", raw, off + 28)[0]
    name = raw[off + 32 : off + 32 + nlen].decode("utf-8", "replace")
    w, h, plen = struct.unpack_from("<3I", raw, off + 32 + nlen)
    png = Image.open(__import__("io").BytesIO(raw[off + 44 + nlen : off + 44 + nlen + plen]))
    views.append({
        "pos": np.array(pos, float),
        "yaw": float(yaw),
        "pitch": float(pitch),
        "fov": float(fov),
        "image": srgb_to_linear(np.asarray(png.convert("RGB"), float) / 255.0),
        "w": int(w),
        "h": int(h),
        "name": name,
    })
    off += 44 + nlen + plen
print(f"views {len(views)} panels {len(scene['panels'])}")

if delight:
    poses = []
    for view in views:
        poses.append({
            "position": [
                float(view["pos"][0] + 0.20),
                float(view["pos"][1]),
                float(view["pos"][2] - 0.15),
            ],
            "yaw": view["yaw"] + 0.01,
            "pitch": view["pitch"],
            "roll": 0.0,
            "fov_deg": view["fov"],
        })
    pose_path = work / "offset_poses.json"
    pose_path.write_text(json.dumps(poses))
    render_dir = work / "delight_render"
    if render_dir.exists():
        shutil.rmtree(render_dir)
    env = dict(**__import__("os").environ)
    env["RHEO_NO_OVERLAY"] = "1"
    subprocess.run([
        str(REPO / "target/fast/dzog-play"),
        "--bundle", str(BUNDLE), "--play", "--poses", str(pose_path),
        "--frames", str(len(poses)), "--width", "960", "--height", "540",
        "--record", str(render_dir),
    ], check=True, capture_output=True, env=env)
    for index, view in enumerate(views):
        path = render_dir / f"frame_{index:04d}.png"
        view["render"] = np.asarray(Image.open(path).convert("RGB"), float) / 255.0
        view["render_pos"] = np.array(poses[index]["position"], float)
        view["render_yaw"] = poses[index]["yaw"]
        view["render_pitch"] = poses[index]["pitch"]
        view["render_fov"] = poses[index]["fov_deg"]
        view["render_w"] = 960
        view["render_h"] = 540
    print(f"delight renders {len(views)}")

def basis(entry):
    lo = np.array(entry["min"], float)
    hi = np.array(entry["max"], float)
    extent = hi - lo
    normal_axis = int(np.argmin(extent))
    axes = [axis for axis in range(3) if axis != normal_axis]
    return lo, hi, normal_axis, axes[0], axes[1]

def unit(v):
    n = np.linalg.norm(v)
    return v / max(n, 1e-9)

def panel_mean(entry):
    lo, hi, normal_axis, u_axis, v_axis = basis(entry)
    albedo = np.array(entry.get("albedo", [0.5, 0.5, 0.5]), float)
    normal = np.zeros(3)
    normal[normal_axis] = 1.0
    total = np.zeros(3)
    weight = 0.0
    for view in views:
        forward = np.array([
            np.sin(view["yaw"]) * np.cos(view["pitch"]),
            np.sin(view["pitch"]),
            np.cos(view["yaw"]) * np.cos(view["pitch"]),
        ])
        right = unit(np.cross([0.0, 1.0, 0.0], forward))
        up = np.cross(right, forward)
        fx = (view["h"] * 0.5) / max(np.tan(view["fov"] * 0.5), 1e-6)
        fy = fx
        for gu in (0.2, 0.5, 0.8):
            for gv in (0.2, 0.5, 0.8):
                p = np.zeros(3)
                p[normal_axis] = 0.5 * (lo[normal_axis] + hi[normal_axis])
                p[u_axis] = lo[u_axis] + (hi[u_axis] - lo[u_axis]) * gu
                p[v_axis] = lo[v_axis] + (hi[v_axis] - lo[v_axis]) * gv
                rel = p - view["pos"]
                z = float(np.dot(rel, forward))
                if z <= 0.05:
                    continue
                facing = abs(float(np.dot(normal, -unit(rel))))
                if facing <= 0.05:
                    continue
                u = view["w"] * 0.5 + fx * float(np.dot(rel, right)) / z
                v = view["h"] * 0.5 - fy * float(np.dot(rel, up)) / z
                if not (0 <= u < view["w"] - 1 and 0 <= v < view["h"] - 1):
                    continue
                px = view["image"][int(v), int(u)]
                if delight:
                    rforward = np.array([
                        np.sin(view["render_yaw"]) * np.cos(view["render_pitch"]),
                        np.sin(view["render_pitch"]),
                        np.cos(view["render_yaw"]) * np.cos(view["render_pitch"]),
                    ])
                    rright = unit(np.cross([0.0, 1.0, 0.0], rforward))
                    rup = np.cross(rright, rforward)
                    rfx = (view["render_h"] * 0.5) / max(np.tan(view["render_fov"] * 0.5), 1e-6)
                    rrel = p - view["render_pos"]
                    rz = float(np.dot(rrel, rforward))
                    if rz <= 0.05:
                        continue
                    ru = view["render_w"] * 0.5 + rfx * float(np.dot(rrel, rright)) / rz
                    rv = view["render_h"] * 0.5 - rfx * float(np.dot(rrel, rup)) / rz
                    if not (0 <= ru < view["render_w"] - 1 and 0 <= rv < view["render_h"] - 1):
                        continue
                    rendered = view["render"][int(rv), int(ru)]
                    px = np.clip(px * albedo / np.maximum(rendered, 0.005), 0.0, 1.0)
                total += px * facing
                weight += facing
    if weight <= 0:
        return None
    observed = total / weight
    # Radiance page: the film's own light, linearised. Alpha 255 tells the
    # shader not to apply the scene light a second time.
    if float(observed.mean()) <= 1e-4:
        return None
    return np.clip(observed, 0.0, 1.0)

def panel_area(entry):
    lo = np.array(entry["min"], float)
    hi = np.array(entry["max"], float)
    extent = np.sort(hi - lo)
    return float(extent[1] * extent[2])


def occluded_points(cam, points, boxes, self_index):
    """True where another panel box lies between the camera and the point."""
    d = points - cam
    hit = np.zeros(len(points), bool)
    with np.errstate(divide="ignore", invalid="ignore"):
        for index, (lo, hi) in enumerate(boxes):
            if index == self_index:
                continue
            t1 = (lo - cam) / d
            t2 = (hi - cam) / d
            tmin = np.minimum(t1, t2).max(axis=1)
            tmax = np.maximum(t1, t2).min(axis=1)
            hit |= (tmax >= np.maximum(tmin, 0.0)) & (tmin > 1e-4) & (tmin < 0.999)
    return hit


def fill_holes(page, weight):
    missing = weight <= 1e-9
    if not missing.any():
        return page
    if missing.all():
        return None
    known = ~missing
    filled = page.copy()
    for _ in range(64):
        if not missing.any():
            break
        acc = np.zeros_like(filled)
        count = np.zeros(missing.shape)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            shifted = np.roll(np.roll(filled, dy, 0), dx, 1)
            shifted_known = np.roll(np.roll(known, dy, 0), dx, 1)
            acc += shifted * shifted_known[..., None]
            count += shifted_known
        grow = missing & (count > 0)
        filled[grow] = acc[grow] / count[grow][..., None]
        known = known | grow
        missing = missing & ~grow
    return filled


def panel_page(entry, index, size):
    lo, hi, normal_axis, u_axis, v_axis = basis(entry)
    normal = np.zeros(3)
    normal[normal_axis] = 1.0
    albedo = np.array(entry.get("albedo", [0.5, 0.5, 0.5]), float)
    # Panel boxes for the occlusion relation. Expand by a hair so a wall's
    # own face does not self-shadow its neighbour.
    boxes = [
        (np.array(p["min"], float) - 0.004, np.array(p["max"], float) + 0.004)
        for p in scene["panels"]
    ]
    gu, gv = np.meshgrid(
        (np.arange(size) + 0.5) / size, (np.arange(size) + 0.5) / size, indexing="xy"
    )
    points = np.zeros((size * size, 3))
    points[:, normal_axis] = 0.5 * (lo[normal_axis] + hi[normal_axis])
    points[:, u_axis] = lo[u_axis] + (hi[u_axis] - lo[u_axis]) * gu.ravel()
    points[:, v_axis] = lo[v_axis] + (hi[v_axis] - lo[v_axis]) * gv.ravel()
    total = np.zeros((size * size, 3))
    weight = np.zeros(size * size)
    used = 0
    for view in views:
        forward = np.array([
            np.sin(view["yaw"]) * np.cos(view["pitch"]),
            np.sin(view["pitch"]),
            np.cos(view["yaw"]) * np.cos(view["pitch"]),
        ])
        right = unit(np.cross([0.0, 1.0, 0.0], forward))
        up = np.cross(right, forward)
        fx = (view["h"] * 0.5) / max(np.tan(view["fov"] * 0.5), 1e-6)
        fy = fx
        rel = points - view["pos"]
        z = rel @ forward
        facing = np.abs(-unit_rows(rel) @ normal)
        u = view["w"] * 0.5 + fx * (rel @ right) / np.maximum(z, 1e-6)
        v = view["h"] * 0.5 - fy * (rel @ up) / np.maximum(z, 1e-6)
        valid = (z > 0.05) & (facing > 0.05)
        valid &= (u >= 0) & (u < view["w"] - 1) & (v >= 0) & (v < view["h"] - 1)
        if not valid.any():
            continue
        visible = ~occluded_points(view["pos"], points, boxes, index)
        valid &= visible
        if not valid.any():
            continue
        idx = np.where(valid)[0]
        obs = view["image"][np.floor(v[idx]).astype(int), np.floor(u[idx]).astype(int)]
        if delight:
            rforward = np.array([
                np.sin(view["render_yaw"]) * np.cos(view["render_pitch"]),
                np.sin(view["render_pitch"]),
                np.cos(view["render_yaw"]) * np.cos(view["render_pitch"]),
            ])
            rright = unit(np.cross([0.0, 1.0, 0.0], rforward))
            rup = np.cross(rright, rforward)
            rfx = (view["render_h"] * 0.5) / max(np.tan(view["render_fov"] * 0.5), 1e-6)
            rrel = points[idx] - view["render_pos"]
            rz = rrel @ rforward
            ru = view["render_w"] * 0.5 + rfx * (rrel @ rright) / np.maximum(rz, 1e-6)
            rv = view["render_h"] * 0.5 - rfx * (rrel @ rup) / np.maximum(rz, 1e-6)
            inside = (
                (rz > 0.05)
                & (ru >= 0)
                & (ru < view["render_w"] - 1)
                & (rv >= 0)
                & (rv < view["render_h"] - 1)
            )
            idx = idx[inside]
            obs = obs[inside]
            ru = ru[inside]
            rv = rv[inside]
            if len(idx) == 0:
                continue
            rendered = view["render"][
                np.floor(rv).astype(int), np.floor(ru).astype(int)
            ]
            obs = np.clip(obs * albedo / np.maximum(rendered, 0.005), 0.0, 1.0)
        total[idx] += obs * facing[idx, None]
        weight[idx] += facing[idx]
        used += len(idx)
    if used == 0 or weight.sum() <= 0:
        return None
    page = total / np.maximum(weight, 1e-9)[:, None]
    page = page.reshape(size, size, 3)
    weight = weight.reshape(size, size)
    page = fill_holes(page, weight)
    if page is None:
        return None
    # A page is broad appearance, not a per-texel hallucination. Blur the
    # projection seams, then bound the stain to the fitted material's own
    # level: the film may vary the surface, not relight it.
    for _ in range(2):
        padded = np.pad(page, ((1, 1), (1, 1), (0, 0)), mode="edge")
        page = (
            padded[:-2, 1:-1]
            + padded[2:, 1:-1]
            + padded[1:-1, :-2]
            + padded[1:-1, 2:]
            + page * 4.0
        ) / 8.0
    if delight:
        bound = np.maximum(albedo * 0.65, 1e-4)
        top = np.maximum(albedo * 1.35, bound + 1e-4)
        return np.clip(page, bound, top)
    return np.clip(page, 0.0, 1.0)


def unit_rows(v):
    n = np.linalg.norm(v, axis=1)
    return v / np.maximum(n, 1e-9)[:, None]


def material_key(entry):
    albedo = tuple(round(float(v), 3) for v in entry.get("albedo", [0.0, 0.0, 0.0]))
    form = int(entry.get("form", 0))
    depth = round(float(entry.get("form_depth", 0.0)), 3)
    return (albedo, form, depth)

def hue_ok(sample, original, limit=0.25):
    sample = np.asarray(sample, float)
    original = np.asarray(original, float)
    sample = sample / max(float(sample.mean()), 1e-4)
    original = original / max(float(original.mean()), 1e-4)
    return float(np.linalg.norm(sample - original)) <= limit

keys = [material_key(entry) for entry in scene["panels"]]
groups = {}

for index, entry in enumerate(scene["panels"]):
    if only is not None and index not in only:
        continue
    if texels > 0:
        if texel_panels is not None and index not in texel_panels:
            continue
        page = panel_page(entry, index, texels)
        if page is None:
            print(f"  panel {index:2} page unseen")
            continue
        alpha = 0 if delight else 255
        rgba = np.concatenate(
            [
                np.round(page * 255.0).astype(np.uint8),
                np.full((texels, texels, 1), alpha, np.uint8),
            ],
            axis=2,
        )
        entry["sample"] = {
            "width": texels,
            "height": texels,
            "rgba": rgba.ravel().tolist(),
        }
        entry["sample_provenance"] = (
            "observed-delit-page" if delight else "observed-radiance-page"
        )
        print(f"  panel {index:2} page {texels}x{texels} rgb {np.round(page.mean((0, 1)), 3)}")
        continue
    page = panel_mean(entry)
    if page is None:
        print(f"  panel {index:2} unseen")
        continue
    if albedo_out:
        # Synthetic panels stay form + albedo: no page face, no double light.
        entry["albedo"] = [float(v) for v in page]
        entry["style_provenance"] = "observed-delit-albedo"
        entry.pop("sample", None)
        entry.pop("sample_provenance", None)
        groups.setdefault(keys[index], []).append(page)
        print(f"  panel {index:2} albedo    rgb {np.round(page, 3)}")
    else:
        rgba = [int(round(v * 255)) for v in page] + ([0] if delight else [255])
        entry["sample"] = {"width": 1, "height": 1, "rgba": rgba}
        entry["sample_provenance"] = "observed-delit" if delight else "observed-radiance"
        print(f"  panel {index:2} observed  rgb {np.round(page, 3)}")

if material_mean:
    table = {}
    for key, samples in groups.items():
        median = np.median(np.asarray(samples), axis=0)
        confident = hue_ok(median, key[0])
        target = median if confident else np.asarray(key[0], float)
        table[str(key)] = {
            "albedo": [round(float(v), 4) for v in target],
            "samples": len(samples),
            "observed": bool(confident),
        }
        for index, entry in enumerate(scene["panels"]):
            if keys[index] != key:
                continue
            entry["albedo"] = [float(v) for v in target]
            entry["style_provenance"] = (
                "material-p-set" if confident else "material-p-set-low-confidence"
            )
            entry["provenance"] = "inferred"
    OUT.with_suffix(".materials.json").write_text(json.dumps(table, indent=1))
    print(f"material p-sets -> {OUT.with_suffix('.materials.json')}")

if transfer_source is not None and not material_mean:
    source_entry = scene["panels"][transfer_source]
    source = source_entry.get("sample")
    source_albedo = source_entry.get("albedo")
    if albedo_out and source_albedo is None:
        raise SystemExit(f"transfer source {transfer_source} has no albedo")
    if not albedo_out and source is None:
        raise SystemExit(f"transfer source {transfer_source} has no page")
    source_key = material_key(source_entry)
    source_lo, source_hi, source_axis, _, _ = basis(source_entry)
    for index, entry in enumerate(scene["panels"]):
        if index == transfer_source:
            continue
        if material_key(entry) != source_key:
            continue
        if basis(entry)[2] != source_axis:
            continue
        if transfer_large > 0.0 and panel_area(entry) < transfer_large:
            continue
        if albedo_out:
            if "style_provenance" in entry and entry["style_provenance"] == "observed-delit-albedo":
                continue
            entry["albedo"] = list(source_albedo)
            entry["style_provenance"] = "inferred-from-p-set"
        else:
            target = entry.get("sample")
            if target is not None and (
                target.get("width", 1) > 1 and target.get("height", 1) > 1
            ):
                continue
            entry["sample"] = source
            entry["sample_provenance"] = "inferred-from-p-set"
        entry["provenance"] = "inferred"
        print(f"  panel {index:2} transfer <- {transfer_source}")

scene.setdefault("options", {})["textures"] = True
scene_path.write_text(json.dumps(scene, separators=(",", ":")))
manifest = work / "manifest.json"
spec = []
for section in json.loads((work / "manifest.json").read_text())["sections"]:
    spec += ["--section", f"{section['name']}={section['role']}={work / 'sections' / (section['name'].replace('/', '__') + '.bin')}"]
args = [str(RHEO), "bundle", "pack", "--manifest", str(manifest)]
if "--no-seed" not in sys.argv:
    args.append("--seed")
args += spec + ["--out", str(OUT)]
subprocess.run(args, check=True, capture_output=True)
print(f"observed pages -> {OUT}")

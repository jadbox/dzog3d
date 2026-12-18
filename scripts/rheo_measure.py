#!/usr/bin/env python3
"""One measurement library, one geometry convention.

Every gate in `scripts/` measures a seed against footage, so every gate needs the
same four things and had grown its own copy of each: the world<->evidence frame,
the camera ray basis and its inverse projection, range-depth against the panel
set, and the exposure calibration. The copies drifted — a mirrored basis, an axial
depth compared against a range, a uv flip — and each drift cost a session turn.

This module is the single source of truth. Conventions, stated once:

  world   = scale * (rotation @ evidence - origin)
  ray     forward + right * (ndc.x * aspect * tan) + up * (ndc.y * tan)
          right = world_up x forward,  up = right x forward   (the evidence basis,
          measured at 0.6 deg against the recorded uv; `forward x right` is 12.6 deg
          off, i.e. mirrored)
  project u = cx + fx * x/z,  v = cy + fy * y/z,  range = |world - eye|
          u, v are continuous pixel coordinates: pixel index p has its centre at
          p + 0.5, so `sample` rounds (u, v) back to the index
  depth   is a RANGE along the ray everywhere (never an axial depth: a 3 m point
          at 47 deg has axial depth 2.0 m)
  images  are sampled by (u, v) with no additional flip

Run `python3 scripts/rheo_measure.py --selftest` to check the identities.
"""
from __future__ import annotations

import json
import math
import os
import shlex
import subprocess
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

RHEO = "target/fast/dzog-tool"
PLAY = "target/fast/dzog-play"


# ---------------------------------------------------------------- the frame

@dataclass(frozen=True)
class Frame:
    """The seed's recorded frame: `world = scale * (rotation @ evidence - origin)`."""

    rotation: np.ndarray
    scale: float
    origin: np.ndarray

    @classmethod
    def of(cls, scene: dict) -> "Frame":
        recorded = scene["observed"]["frame"]
        return cls(np.array(recorded["rotation"], float), float(recorded["scale"]),
                   np.array(recorded["origin"], float))

    def to_world(self, evidence: np.ndarray) -> np.ndarray:
        return self.scale * (self.rotation @ np.asarray(evidence, float) - self.origin)

    def to_evidence(self, world: np.ndarray) -> np.ndarray:
        return self.rotation.T @ (np.asarray(world, float) / self.scale + self.origin)

    def direction(self, evidence: np.ndarray) -> np.ndarray:
        return self.rotation @ np.asarray(evidence, float)


def quat_forward(q) -> np.ndarray:
    """The camera's viewing direction in the evidence frame (unit)."""
    w, x, y, z = q
    return np.array([2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)])


def quat_rotation(q) -> np.ndarray:
    """World->camera rotation in the evidence frame: `dc = R @ d_evidence`."""
    w, x, y, z = q
    n = (w * w + x * x + y * y + z * z) ** 0.5
    w, x, y, z = w / n, x / n, y / n, z / n
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


@dataclass(frozen=True)
class Camera:
    name: str
    position: np.ndarray      # world
    forward: np.ndarray       # world, unit
    to_camera: np.ndarray     # world direction -> camera direction

    def basis(self):
        forward = self.forward / np.linalg.norm(self.forward)
        right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
        right /= np.linalg.norm(right)
        up = np.cross(right, forward)
        return forward, right, up


def cameras(evidence: dict, frame: Frame, split: str = "fit") -> dict[str, Camera]:
    out = {}
    for camera in evidence["cameras"]:
        if split != "all" and camera["split"] != split:
            continue
        centre = np.array(camera["center"], float)
        out[camera["name"]] = Camera(
            name=camera["name"],
            position=frame.to_world(centre),
            forward=frame.direction(quat_forward(camera["quaternion"])),
            to_camera=quat_rotation(camera["quaternion"]) @ frame.rotation.T,
        )
    return out


def pose_of(camera: Camera, fov_deg: float) -> dict:
    direction = camera.forward / np.linalg.norm(camera.forward)
    # The observer can roll: the renderer's camera face is yaw/pitch and the
    # image rotates by the roll about the principal point (exact for a pinhole).
    right = np.cross(np.array([0.0, 1.0, 0.0]), direction)
    right /= np.linalg.norm(right)
    up_render = np.cross(right, direction)
    up_evidence = camera.to_camera.T @ np.array([0.0, -1.0, 0.0])
    up_evidence /= np.linalg.norm(up_evidence)
    roll = float(np.arctan2(float(up_evidence @ right), float(up_evidence @ up_render)))
    return {
        "position": camera.position.tolist(),
        "yaw": float(np.arctan2(direction[0], direction[2])),
        "pitch": float(np.arcsin(np.clip(direction[1], -1.0, 1.0))),
        "roll": roll,
        "fov_deg": float(fov_deg),
    }


def intrinsics(evidence: dict) -> tuple[float, float, float, float, int, int]:
    k = evidence["intrinsics"]
    return (float(k["fx"]), float(k["fy"]), float(k["cx"]), float(k["cy"]),
            int(k["width"]), int(k["height"]))


# ---------------------------------------------------------------- rays/projection

def camera_rays(pose: dict, width: int, height: int) -> np.ndarray:
    """Unit ray per pixel, `[height, width, 3]`, in the world frame."""
    forward = np.array([np.sin(pose["yaw"]) * np.cos(pose["pitch"]),
                        np.sin(pose["pitch"]),
                        np.cos(pose["yaw"]) * np.cos(pose["pitch"])])
    right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
    right /= np.linalg.norm(right)
    up = np.cross(right, forward)
    tan_half = np.tan(0.5 * np.radians(pose["fov_deg"]))
    xs = (2.0 * (np.arange(width) + 0.5) / width - 1.0) * tan_half * (width / height)
    ys = (1.0 - 2.0 * (np.arange(height) + 0.5) / height) * tan_half
    gx, gy = np.meshgrid(xs, ys)
    direction = (forward[None, None, :] + gx[..., None] * right[None, None, :]
                 + gy[..., None] * up[None, None, :])
    return direction / np.linalg.norm(direction, axis=-1, keepdims=True)


def project(world: np.ndarray, camera: Camera, fov_deg: float,
            fx: float, fy: float, cx: float, cy: float):
    """Project world points into the camera: (u, v, range). `range`, not axial."""
    offset = np.asarray(world, float) - camera.position
    camera_direction = offset @ camera.to_camera.T
    z = camera_direction[..., 2]
    safe = np.where(np.abs(z) < 1e-6, 1e-6, z)
    u = cx + fx * camera_direction[..., 0] / safe
    v = cy + fy * camera_direction[..., 1] / safe
    return u, v, np.linalg.norm(offset, axis=-1)


def first_hit(origin: np.ndarray, direction: np.ndarray, boxes) -> np.ndarray:
    """Range to the nearest axis-aligned box along each ray (inf when none)."""
    origin = np.asarray(origin, float)
    best = np.full(direction.shape[:2], np.inf)
    for lo, hi in boxes:
        lo = np.asarray(lo, float)
        hi = np.asarray(hi, float)
        inv = 1.0 / np.where(np.abs(direction) < 1e-9, 1e-9, direction)
        t0 = (lo - origin) * inv
        t1 = (hi - origin) * inv
        near = np.maximum(np.minimum(t0, t1), 0.0).max(axis=-1)
        far = np.minimum(np.maximum(t0, t1), np.inf).min(axis=-1)
        hit = (far > near) & (near > 1e-3)
        best = np.where(hit & (near < best), near, best)
    return best


def ownership(panels, pose: dict, fov: float, width: int, height: int, stride: int = 4):
    """Nearest panel per (strided) pixel: `owner`, `xs`, `ys`."""
    forward = np.array([np.sin(pose["yaw"]) * np.cos(pose["pitch"]),
                        np.sin(pose["pitch"]),
                        np.cos(pose["yaw"]) * np.cos(pose["pitch"])])
    right = np.cross(np.array([0.0, 1.0, 0.0]), forward)
    right /= np.linalg.norm(right)
    up = np.cross(right, forward)
    tan = np.tan(np.radians(fov) * 0.5)
    aspect = width / height
    ys, xs = np.mgrid[0:height:stride, 0:width:stride]
    ndc_x = (xs + 0.5) * (2.0 / width) - 1.0
    ndc_y = 1.0 - (ys + 0.5) * (2.0 / height)
    dirs = (forward[None, None, :]
            + right[None, None, :] * (ndc_x[..., None] * aspect * tan)
            + up[None, None, :] * (ndc_y[..., None] * tan))
    eye = np.asarray(pose["position"], float)
    best = np.full(xs.shape, np.inf)
    owner = np.full(xs.shape, -1, dtype=int)
    # Prefilter: panels whose centres fall outside a generous cone
    # around the view direction cannot win pixels (exactness preserved
    # by 20 degrees of slack; measured cost is in the slab tests).
    panel_arr = np.array(panels, dtype=float) if len(panels) else np.zeros((0, 2, 3))
    if len(panel_arr):
        centres = 0.5 * (panel_arr[:, 0] + panel_arr[:, 1]) - eye
        dists = np.linalg.norm(centres, axis=1)
        cosang = (centres @ forward) / np.maximum(dists, 1e-9)
        radius = np.linalg.norm(panel_arr[:, 1] - panel_arr[:, 0], axis=1) * 0.5
        slack = np.sin(np.arctan2(radius, np.maximum(dists, 1e-9)))
        keep = cosang > np.cos(np.arctan(np.tan(np.radians(fov) * 0.5) * np.hypot(1.0, aspect)) + 0.35) - slack
        candidates = [i for i in range(len(panels)) if keep[i]]
    else:
        candidates = []
    for index in candidates:
        lo, hi = panels[index]
        lo = np.asarray(lo, float)
        hi = np.asarray(hi, float)
        with np.errstate(divide="ignore", invalid="ignore"):
            t0 = (lo - eye) / dirs
            t1 = (hi - eye) / dirs
        near = np.nanmax(np.minimum(t0, t1), axis=2)
        far = np.nanmin(np.maximum(t0, t1), axis=2)
        hit = (far >= np.maximum(near, 0.0)) & (near > 0.0)
        nearer = hit & (near < best)
        best = np.where(nearer, near, best)
        owner = np.where(nearer, index, owner)
    return owner, xs, ys


def panel_mask(owner, xs, ys, index: int, height: int, width: int) -> np.ndarray:
    mask = np.zeros((height, width), dtype=bool)
    mask[ys[owner == index], xs[owner == index]] = True
    return mask


# ---------------------------------------------------------------- images

def high_pass(gray: np.ndarray, radius: float = 3.0) -> np.ndarray:
    low = np.asarray(Image.fromarray(gray.astype(np.uint8)).filter(
        ImageFilter.GaussianBlur(radius)), dtype=np.float32)
    return gray.astype(np.float32) - low


def box_mean(field: np.ndarray, radius: int = 1) -> np.ndarray:
    pad = np.pad(field, radius, mode="edge")
    c = np.cumsum(np.cumsum(pad, axis=0), axis=1)
    c = np.pad(c, ((1, 0), (1, 0)))
    k = 2 * radius + 1
    total = c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]
    return total / (k * k)


def signed_gradients(gray: np.ndarray):
    g = gray.astype(np.float32) / 255.0
    gx = np.zeros_like(g)
    gy = np.zeros_like(g)
    gx[:, 1:-1] = g[:, 2:] - g[:, :-2]
    gy[1:-1, :] = g[2:, :] - g[:-2, :]
    return gx, gy


def gradient_magnitude(gray: np.ndarray) -> np.ndarray:
    gx, gy = signed_gradients(gray)
    return np.hypot(gx, gy)


def structure(gx, gy, mask):
    """Edge set at each field's own 70th percentile, doubled-angle orientation,
    gradient-weighted orientation histogram (the per-panel form instrument)."""
    g = np.hypot(gx, gy)
    inside = g[mask]
    if inside.size < 512:
        return None
    threshold = np.percentile(inside, 70.0)
    edges = (g >= threshold) & mask
    energy = gx * gx + gy * gy + 1.0e-12
    cos2 = (gx * gx - gy * gy) / energy
    sin2 = 2.0 * gx * gy / energy
    bins = 12
    theta = np.arctan2(sin2[edges], cos2[edges]) / 2.0
    weights = g[edges]
    hist, _ = np.histogram(((theta + np.pi / 2.0) / np.pi * bins) % bins, bins=bins,
                           range=(0, bins), weights=weights)
    hist = hist / max(hist.sum(), 1.0e-9)
    return {
        "edges": edges,
        "cos2": cos2,
        "sin2": sin2,
        "hist": hist,
        "energy": float(g[edges].mean()) if edges.any() else 0.0,
    }


def compare(source, rendered):
    """(orientation agreement on mutual edges, edge-coverage Jaccard, histogram
    similarity)."""
    both = source["edges"] & rendered["edges"]
    union = source["edges"] | rendered["edges"]
    coverage = float(both.sum()) / float(max(union.sum(), 1))
    if both.sum() >= 64:
        agreement = float(np.mean(source["cos2"][both] * rendered["cos2"][both]
                                   + source["sin2"][both] * rendered["sin2"][both]))
    else:
        agreement = float("nan")
    similarity = float(np.sum(np.sqrt(source["hist"] * rendered["hist"])))
    return agreement, coverage, similarity


def shuffle_tiles(gray: np.ndarray, tile: int = 20, seed: int = 12345) -> np.ndarray:
    h, w = gray.shape
    tiles = gray.reshape(h // tile, tile, w // tile, tile).transpose(0, 2, 1, 3)
    flat = tiles.reshape(-1, tile, tile)
    order = np.random.default_rng(seed).permutation(len(flat))
    out = flat[order].reshape(h // tile, w // tile, tile, tile).transpose(0, 2, 1, 3)
    return np.ascontiguousarray(out).reshape(h, w)


def sample(image: np.ndarray, u: np.ndarray, v: np.ndarray) -> np.ndarray:
    ui = np.clip(np.round(u).astype(int), 0, image.shape[1] - 1)
    vi = np.clip(np.round(v).astype(int), 0, image.shape[0] - 1)
    return image[vi, ui]


# ---------------------------------------------------------------- runs and scores

def bundle_scene(bundle: Path, out: Path) -> dict:
    if out.exists():
        import shutil
        shutil.rmtree(out)
    subprocess.run([RHEO, "bundle", "unpack", str(bundle), str(out)],
                   check=True, capture_output=True)
    return json.loads((out / "sections/scene.bin").read_text())


def render(bundle: Path, pose: dict, out_png: Path, exposure: float,
           width: int, height: int, work: Path) -> bool:
    out_png.parent.mkdir(parents=True, exist_ok=True)
    pose_path = out_png.with_suffix(".pose.json")
    # Normalise whatever the caller passes: a pose may carry numpy scalars from
    # the measurement code, and the player reads JSON.
    pose = {
        "position": np.asarray(pose["position"], float).tolist(),
        "yaw": float(pose["yaw"]),
        "pitch": float(pose["pitch"]),
        "fov_deg": float(pose.get("fov_deg", 0.0)),
    }
    if pose["fov_deg"] <= 0.0:
        raise ValueError("render: the pose carries no fov_deg")
    pose_path.write_text(json.dumps(pose))
    record = work / "record"
    record.mkdir(parents=True, exist_ok=True)
    result = subprocess.run(
        [PLAY, "--bundle", str(bundle), "--play", "--frames", "1",
         "--width", str(width), "--height", str(height), "--pose", str(pose_path),
         "--record", str(record), *shlex.split(os.environ.get("RHEO_EXTRA", ""))],
        env={**os.environ, "RHEO_WARMUP": "0", "RHEO_OPT_exposure": str(exposure)},
        capture_output=True, text=True,
    )
    frame = record / "frame_0000.png"
    if result.returncode != 0 or not frame.exists():
        return False
    out_png.write_bytes(frame.read_bytes())
    frame.unlink()
    return True


def render_batch(bundle: Path, poses: list[dict], out_pngs: list[Path],
                 width: int, height: int, work: Path) -> bool:
    """Render many poses in ONE player process (poses batch mode).

    Per-pose subprocesses (render()) pay bundle load + GI settle per
    camera — measured ~30s each on filmrun exposure passes, the seed
    build's dominant cost. The batch pays it once: warmup 0, recorded
    frames are poses 0..N-1 in order, each pose may carry its own
    `exposure`. Returns False if any frame is missing.
    """
    import json as _json
    import shutil as _shutil
    norm = []
    for pose in poses:
        p = {
            "position": np.asarray(pose["position"], float).tolist(),
            "yaw": float(pose["yaw"]),
            "pitch": float(pose["pitch"]),
            "fov_deg": float(pose.get("fov_deg", 0.0)),
        }
        if p["fov_deg"] <= 0.0:
            raise ValueError("render_batch: pose carries no fov_deg")
        if pose.get("exposure") is not None:
            p["exposure"] = float(pose["exposure"])
        if pose.get("roll") is not None:
            p["roll"] = float(pose["roll"])
        norm.append(p)
    poses_path = work / "poses_batch.json"
    work.mkdir(parents=True, exist_ok=True)
    poses_path.write_text(_json.dumps(norm))
    record = work / "record_batch"
    if record.exists():
        _shutil.rmtree(record)
    result = subprocess.run(
        [PLAY, "--bundle", str(bundle), "--play",
         "--frames", str(len(norm)), "--width", str(width), "--height", str(height),
         "--poses", str(poses_path), "--record", str(record),
         *shlex.split(os.environ.get("RHEO_EXTRA", ""))],
        env={**os.environ, "RHEO_WARMUP": "0"},
        capture_output=True, text=True,
    )
    if result.returncode != 0:
        return False
    for i, out_png in enumerate(out_pngs):
        frame = record / f"frame_{i:04d}.png"
        if not frame.exists():
            return False
        out_png.parent.mkdir(parents=True, exist_ok=True)
        out_png.write_bytes(frame.read_bytes())
    return True


def _gaussian(size: int = 11, sigma: float = 1.5) -> np.ndarray:
    x = np.arange(size) - size // 2
    kernel = np.exp(-(x * x) / (2.0 * sigma * sigma))
    return kernel / kernel.sum()


def _filter(img: np.ndarray, kernel: np.ndarray) -> np.ndarray:
    pad = len(kernel) // 2
    a = np.pad(img, ((0, 0), (pad, pad)), mode="reflect")
    a = np.apply_along_axis(lambda r: np.convolve(r, kernel, mode="valid"), 1, a)
    a = np.pad(a, ((pad, pad), (0, 0)), mode="reflect")
    return np.apply_along_axis(lambda r: np.convolve(r, kernel, mode="valid"), 0, a)


def _down(img: np.ndarray) -> np.ndarray:
    h, w = img.shape
    h -= h % 2
    w -= w % 2
    return 0.25 * (img[0:h:2, 0:w:2] + img[1:h:2, 0:w:2] + img[0:h:2, 1:w:2] + img[1:h:2, 1:w:2])


def ms_ssim(a: np.ndarray, b: np.ndarray) -> float:
    """Standard multi-scale SSIM: contrast-structure at five scales, weighted."""
    weights = (0.0448, 0.2856, 0.3001, 0.2363, 0.1333)
    kernel = _gaussian()
    c1, c2 = 0.01 ** 2, 0.03 ** 2
    product = 1.0
    for level, weight in enumerate(weights):
        mu_a, mu_b = _filter(a, kernel), _filter(b, kernel)
        saa = _filter(a * a, kernel) - mu_a * mu_a
        sbb = _filter(b * b, kernel) - mu_b * mu_b
        sab = _filter(a * b, kernel) - mu_a * mu_b
        cs = (2.0 * sab + c2) / (saa + sbb + c2)
        if level == len(weights) - 1:
            luminance = (2.0 * mu_a * mu_b + c1) / (mu_a * mu_a + mu_b * mu_b + c1)
            mean = float(np.clip(np.mean(luminance * cs), 0.0, 1.0))
        else:
            mean = float(np.clip(np.mean(cs), 0.0, 1.0))
            a, b = _down(a), _down(b)
        product *= mean ** weight
    return float(product)


def structure_score(source: Path, render_png: Path) -> float:
    """Multi-scale SSIM: a structural/perceptual score, not a sharpness count.

    Source footage and renders share the camera field of view, so a size
    mismatch is resampled onto the render grid, never cropped: cropping the
    top-left corner compares a different scene.
    """
    source_img = Image.open(source).convert("L")
    render_img = Image.open(render_png).convert("L")
    if source_img.size != render_img.size:
        source_img = source_img.resize(render_img.size, Image.BILINEAR)
    a = np.asarray(source_img, dtype=float) / 255.0
    b = np.asarray(render_img, dtype=float) / 255.0
    return ms_ssim(a, b)


def score_image(source: Path, render_png: Path) -> tuple[float, float, float, float]:
    """(RGB MAE, edge IoU, SSIM, MS-SSIM)."""
    text = subprocess.run(
        [RHEO, "evaluate", "image", "--source", str(source), "--render", str(render_png)],
        capture_output=True, text=True,
    ).stdout.replace(",", "").split()
    return (float(text[text.index("MAE") + 1]),
            float(text[text.index("IoU") + 1]),
            float(text[text.index("SSIM") + 1]),
            structure_score(source, render_png))


def mean_luma(path: Path) -> float:
    return float(np.asarray(Image.open(path).convert("L"), dtype=float).mean() / 255.0)


def bootstrap(values, draws: int = 2000, seed: int = 12345):
    """Mean and 95% interval of the mean, resampling the samples."""
    values = np.asarray([v for v in values if np.isfinite(v)], float)
    if values.size == 0:
        return float("nan"), float("nan"), float("nan")
    rng = np.random.default_rng(seed)
    means = np.array([values[rng.integers(0, values.size, values.size)].mean()
                      for _ in range(draws)])
    return float(values.mean()), float(np.percentile(means, 2.5)), float(np.percentile(means, 97.5))


# ---------------------------------------------------------------- self-test

def _selftest() -> None:
    """The identities this module is the source of truth for."""
    frame = Frame(np.eye(3), 1.0, np.zeros(3))
    camera = Camera("test", np.array([0.0, 1.5, 0.0]),
                    np.array([0.0, 0.0, 1.0]),
                    quat_rotation([1.0, 0.0, 0.0, 0.0]) @ frame.rotation.T)
    pose = pose_of(camera, 63.9)
    width, height = 96, 54
    rays = camera_rays(pose, width, height)
    assert np.allclose(np.linalg.norm(rays, axis=-1), 1.0, atol=1e-6), "rays are unit"
    # The nearest pixel ray to the axis is within one pixel's angle of forward
    # (an even image has no on-axis pixel centre).
    pixel_angle = math.radians(pose["fov_deg"]) / height
    deviation = math.acos(float(np.clip(rays[height // 2, width // 2] @ camera.forward, -1, 1)))
    assert deviation <= 2.0 * pixel_angle, f"centre ray {math.degrees(deviation):.3f} deg off forward"
    # Projection inverts the rays: a point on a ray at range r returns its pixel.
    fx, fy, cx, cy = 80.0, 80.0, width / 2.0, height / 2.0
    fov = 2.0 * math.degrees(math.atan((height / 2.0) / fy))
    pose = pose_of(camera, fov)
    rays = camera_rays(pose, width, height)
    for py, px in ((5, 7), (27, 48), (50, 90)):
        world = camera.position + rays[py, px] * 3.0
        u, v, rng = project(world, camera, fov, fx, fy, cx, cy)
        # Pixel index px covers [px, px+1): its centre is px+0.5, which is the
        # continuous coordinate `project` returns and `sample` rounds back.
        assert abs(u - (px + 0.5)) < 0.02 and abs(v - (py + 0.5)) < 0.02, \
            f"projection inverse at {px},{py}: {u},{v}"
        assert abs(rng - 3.0) < 1e-9, "out-of-range"
    boxes = [([-1.0, 0.0, 2.0], [1.0, 2.0, 4.0])]
    hit = first_hit(np.array([0.0, 1.0, 0.0]), camera_rays(pose_of(camera, fov), width, height), boxes)
    centre = hit[height // 2, width // 2]
    assert abs(centre - 2.0) < 0.05, f"first_hit returns the range to the face, got {centre}"
    print("rheo_measure selftest: rays unit + centre ray is forward, projection inverts rays, "
          "depth is a range -- ok")


if __name__ == "__main__":
    import sys
    if "--selftest" in sys.argv:
        _selftest()
    else:
        print(__doc__)

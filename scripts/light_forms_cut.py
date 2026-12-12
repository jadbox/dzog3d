#!/usr/bin/env python3
"""The public cut: the room's latent forms are filled by one light pulse.

No captions, no end card. One 30 s breath: the field's arrival contours, a
lamp flash, the pulse crossing the room, the steady render, the return. The
contours and the front are one scalar field: optical time from the lamp
through free space and glass, around opaque bodies. The glass volume is the
latent form the pulse slows inside.

Usage: `light_forms_cut.py` (encode 1031), `--frame <t> <png>` (one still),
`--air` (the optional in-air shell experiment).
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
STEADY = ROOT / "out/1024_light_flight_steady.png"
TOF = ROOT / "out/1024_light_flight_tof.bin"
GLASS = ROOT / "out/1024_light_flight_glass.bin"
DEPTH = ROOT / "out/1024_light_flight_depth.bin"
OUT = ROOT / "out/1031_light_tof.mp4"
OUT_AMBIENT = ROOT / "out/1046_implicate_ambient.mp4"
AMBIENT_MODE = "--ambient" in sys.argv
W, H = 1920, 1080
FPS = 24
SECONDS = 30


def load_field(path: Path, fill: float) -> np.ndarray:
    raw = np.fromfile(path, dtype="<f4").reshape(720, 1280)
    raw = np.nan_to_num(raw, nan=fill, posinf=fill, neginf=fill)
    image = Image.fromarray(raw.astype(np.float32), mode="F")
    return np.asarray(image.resize((W, H), Image.BILINEAR), dtype=np.float32)


def load_inputs():
    steady = Image.open(STEADY).convert("RGB").resize((W, H), Image.LANCZOS)
    base = np.asarray(steady).astype(np.float32)
    # No-hit pixels carry 1e6; fill them with the largest real arrival before
    # resizing so bilinear interpolation cannot invent a huge time at the rim.
    raw = np.fromfile(TOF, dtype="<f4").reshape(720, 1280)
    valid_raw = np.isfinite(raw) & (raw < 100.0)
    max_tof = float(raw[valid_raw].max())
    raw = np.where(valid_raw, raw, max_tof)
    image = Image.fromarray(raw.astype(np.float32), mode="F")
    tof = np.asarray(image.resize((W, H), Image.BILINEAR), dtype=np.float32)
    valid = Image.fromarray((valid_raw * 255).astype(np.uint8)).resize((W, H), Image.NEAREST)
    tof = np.where(np.asarray(valid) > 127, tof, max_tof)
    glass = np.clip(load_field(GLASS, 0.0), 0.0, None)
    depth = load_field(DEPTH, 0.0)
    # Camera rays for the air shell. The visible surface distance is the
    # view-space depth divided by the ray's forward component.
    camera = np.array([2.6, 2.6, 12.2], dtype=np.float32)
    source = np.array([-6.8, 2.88, 12.0], dtype=np.float32)
    forward = np.array([-2.0, 1.2, 16.5], dtype=np.float32) - camera
    forward /= np.linalg.norm(forward)
    yaw = np.arctan2(forward[0], forward[2])
    right = np.array([np.cos(yaw), 0.0, -np.sin(yaw)], dtype=np.float32)
    up = np.cross(forward, right)
    tan = np.tan(np.radians(70.0) * 0.5)
    aspect = W / H
    yy, xx = np.mgrid[0:H, 0:W]
    sx = (2.0 * (xx + 0.5) / W - 1.0) * aspect * tan
    sy = (1.0 - 2.0 * (yy + 0.5) / H) * tan
    rays = forward[None, None, :] + right[None, None, :] * sx[..., None] + up[None, None, :] * sy[..., None]
    rays /= np.linalg.norm(rays, axis=-1, keepdims=True)
    surface = depth / np.clip(np.sum(rays * forward[None, None, :], axis=-1), 1.0e-4, None)
    gx = np.zeros_like(depth)
    gy = np.zeros_like(depth)
    gx[:, :-1] = np.abs(np.diff(depth, axis=1))
    gy[:-1, :] = np.abs(np.diff(depth, axis=0))
    edge = np.clip((gx + gy) / 0.055, 0.0, 1.0)
    edge = np.asarray(
        Image.fromarray((edge * 255.0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2)),
        dtype=np.float32,
    ) / 255.0
    finite = np.isfinite(tof)
    # The latent phase: one band per metre of light path. The sphere's glass
    # slows the field, so its bands compress and lag before the pulse lights it.
    phase = tof / 1.25
    contour = np.exp(-((phase - np.round(phase)) / 0.12) ** 2)
    contour = np.where(finite, contour, 0.0)
    contour = np.asarray(
        Image.fromarray((contour * 255.0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.5)),
        dtype=np.float32,
    ) / 255.0
    peak_glass = max(float(glass.max()), 1.0e-3)
    glass_alpha = np.clip(glass / peak_glass, 0.0, 1.0) ** 1.15
    # Inside the glass the phase is the front plus the optical path already
    # behind it. The bands bend and lag there: the lens is visible before the
    # surface is lit.
    internal = tof + 0.42 * glass
    glass_phase = internal / 0.28
    glass_band = np.exp(-((glass_phase - np.round(glass_phase)) / 0.10) ** 2) * glass_alpha
    # The real left lamp bulb, projected from the light-flight camera. It is
    # not a persistent marker; only a brief flash at ignition.
    yy, xx = np.mgrid[0:H, 0:W]
    sx, sy = 182.0, 335.0
    r2 = (xx - sx) ** 2 + (yy - sy) ** 2
    core = np.exp(-r2 / (2.0 * 10.0 * 10.0))
    halo = np.exp(-r2 / (2.0 * 48.0 * 48.0))
    return (
        base, tof, max_tof, edge, contour, glass, glass_alpha, glass_band,
        core, halo, rays, surface, camera, source,
    )


def air_shell(wave, rays, surface, camera, source):
    origin = camera - source
    b = np.sum(rays * origin[None, None, :], axis=-1)
    c = float(origin @ origin) - wave * wave
    disc = b * b - c
    near = -b - np.sqrt(np.maximum(disc, 0.0))
    valid = (disc > 0.0) & (near > 0.05) & (near < surface - 0.02)
    p = camera[None, None, :] + rays * near[..., None] - source[None, None, :]
    radial = np.linalg.norm(p, axis=-1).clip(1.0e-3)
    cosine = np.abs(np.sum(rays * p, axis=-1)) / (wave * radial).clip(1.0e-3)
    # A thin shell is bright only at its silhouette: the ray crosses more of
    # the shell at grazing incidence and almost none head-on.
    glow = np.clip(1.0 / (cosine + 0.06) - 0.9, 0.0, 12.0) * 0.12
    return np.where(valid, glow, 0.0)


def frame_at(seconds, inputs):
    (
        base, tof, max_tof, edge, contour, glass, glass_alpha, glass_band,
        core, halo, rays, surface, camera, source,
    ) = inputs
    # 0-4 ghost, 4-18 pulse, 18-24 steady, 24-27 return, 27-30 ghost.
    if seconds < 4.0:
        reveal = 0.0
        shell_t = 0.0
    elif seconds < 18.0:
        reveal = (seconds - 4.0) / 14.0
        shell_t = reveal
    elif seconds < 24.0:
        reveal = 1.0
        shell_t = 1.0
    elif seconds < 27.0:
        # The return is the same wave running back to the lamp: the room
        # enfolds instead of merely fading.
        k = (seconds - 24.0) / 3.0
        reveal = 1.0 - k
        shell_t = reveal
    else:
        reveal = 0.0
        shell_t = 0.0

    if shell_t >= 0.0:
        wave = shell_t * (max_tof + 1.2)
        shell = np.exp(-((tof - wave) / 0.55) ** 2)
        # The air shell leads the surface response by a small optical lag, so
        # the wave is seen travelling into the dark rather than as a bubble
        # enclosing the already-lit room.
        air = air_shell(wave + 0.45, rays, surface, camera, source)
    else:
        shell = np.zeros_like(tof)
        air = np.zeros_like(tof)
    # A surface must not glow before the front reaches its own arrival time.
    arrival = np.clip((reveal * (max_tof + 1.2) - tof) / 0.40 + 0.5, 0.0, 1.0)
    arrival = arrival * arrival * (3.0 - 2.0 * arrival)
    # The surface answers when the front reaches it; the glass volume answers
    # after the optical path through its thickness. The centre therefore
    # lingers as latent blue after the rim has become the lit glass.
    glass_arrival = np.clip(
        (reveal * (max_tof + 1.2) - (tof + 0.42 * glass)) / 0.40 + 0.5, 0.0, 1.0
    )
    glass_arrival = glass_arrival * glass_arrival * (3.0 - 2.0 * glass_arrival)
    glass_latent = glass_band * np.clip(1.0 - 0.65 * glass_arrival, 0.0, 1.0)
    # The latent field: the room's depth edges keep the bodies legible; the
    # arrival contours carry the field's own structure. Both give way as the
    # front passes; only the field remains at the end.
    latent = 0.60 * edge + 0.34 * contour + 0.22 * glass_latent
    latent = latent * np.clip(1.0 - 0.90 * arrival, 0.0, 1.0)
    latent = latent + 0.40 * contour * shell
    ambient = 0.10 if AMBIENT_MODE else 0.0
    out = base * (ambient + (1.0 - ambient) * arrival[..., None])
    out += base * (0.10 * shell[..., None])
    glow = latent[..., None] * np.array([28.0, 68.0, 100.0])
    out += glow
    fringe = glass_latent[..., None] * np.array([20.0, 60.0, 95.0])
    out += fringe
    # The glass volume is a cool latent body before the light; the front
    # brightens it as it slows inside, then the steady glass takes over.
    glass_glow = glass_alpha * np.clip(1.0 - 0.70 * glass_arrival, 0.0, 1.0)
    glass_glow = glass_glow + 0.55 * glass_alpha * shell
    out[..., 0] += glass_glow * 28.0
    out[..., 1] += glass_glow * 78.0
    out[..., 2] += glass_glow * 118.0
    wave_glow = shell * 18.0
    out[..., 0] += wave_glow / 3.0
    out[..., 1] += wave_glow / 2.0
    out[..., 2] += wave_glow
    # The pulse in the air: the same radius, occluded by the visible surface.
    if "--air" in sys.argv:
        out[..., 0] += air * 6.0
        out[..., 1] += air * 16.0
        out[..., 2] += air * 28.0
    # The lamp flashes as the pulse is born, then the steady bulb remains part
    # of the lit room. There is no floating marker.
    flash = 1.8 * np.exp(-((seconds - 4.0) / 0.7) ** 2)
    out[..., 0] += core * flash * 230.0 + halo * flash * 50.0
    out[..., 1] += core * flash * 185.0 + halo * flash * 35.0
    out[..., 2] += core * flash * 120.0 + halo * flash * 18.0
    return np.clip(out, 0, 255).astype(np.uint8)


def main() -> None:
    inputs = load_inputs()
    if "--frame" in sys.argv:
        index = sys.argv.index("--frame")
        seconds = float(sys.argv[index + 1])
        path = Path(sys.argv[index + 2])
        Image.fromarray(frame_at(seconds, inputs)).save(path)
        print(f"wrote {path} at {seconds:.2f}s")
        return
    frames = FPS * SECONDS
    out_path = OUT_AMBIENT if AMBIENT_MODE else OUT
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-shortest", "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(out_path),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    assert proc.stdin is not None
    for index in range(frames):
        proc.stdin.write(frame_at(index / FPS, inputs).tobytes())
    proc.stdin.close()
    if proc.wait() != 0:
        raise SystemExit("ffmpeg failed")
    print(f"wrote {out_path} ({SECONDS}s, {FPS} fps, no text)")


if __name__ == "__main__":
    main()

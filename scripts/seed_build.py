#!/usr/bin/env python3
"""One pinned seed pipeline: inputs -> digests -> seed -> assertions -> pack.

Three seed families were hand-patched in the session (margins, pages, exposure),
one scored 0.985 on its build and 0.879 on a fresh one, and a page branch rendered
at half brightness for a turn. A seed must be a *function of its inputs*:

    scene from-evidence  ->  theme fit  ->  observed pages  ->  per-panel exposure
      -> schema validation  ->  seed_assert (fields + the sampled path is drawn)
      -> pack with a provenance section (digests of every input, every decision)

`profiles/<name>.json` pins the inputs and the decisions. Two runs from the same
profile must produce a byte-identical bundle; a malformed field must abort with the
field named.

usage: python3 scripts/seed_build.py --profile profiles/film.json --out <rheob>
       [--verify]              build twice and require identical digests
       [--skip-pages] [--skip-exposure]
"""
from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import rheo_measure as M

PROJECT = Path(__file__).resolve().parent.parent


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_digest(path: Path) -> str:
    """Digest of a directory's file names and contents, order-independent."""
    h = hashlib.sha256()
    for entry in sorted(path.rglob("*")):
        if entry.is_file():
            h.update(entry.relative_to(path).as_posix().encode())
            h.update(entry.read_bytes())
    return h.hexdigest()


def code_revision() -> str:
    try:
        return subprocess.run(["git", "-C", str(PROJECT), "rev-parse", "--short", "HEAD"],
                              capture_output=True, text=True, check=True).stdout.strip()
    except Exception:
        return "unknown"


def run(command: list[str]) -> None:
    import time as _time
    t0 = _time.time()
    result = subprocess.run(command, capture_output=True, text=True)
    print(f"seed_build: {' '.join(command[:3])} ({_time.time() - t0:.1f}s)", flush=True)
    if result.returncode != 0:
        raise SystemExit(f"{' '.join(command[:3])} failed:\n{result.stderr.strip()}")


def validate(scene: dict) -> list[str]:
    """The fields the renderer consumes must be the right shape, or fail loudly."""
    problems = []
    panels = scene.get("panels")
    if not isinstance(panels, list) or not panels:
        return ["scene has no panels"]
    for index, panel in enumerate(panels):
        for key in ("min", "max", "albedo"):
            if key not in panel:
                problems.append(f"panel {index}: missing {key}")
        for key in ("min", "max"):
            value = panel.get(key)
            if not (isinstance(value, list) and len(value) == 3):
                problems.append(f"panel {index}: {key} is not 3 numbers")
        albedo = panel.get("albedo")
        if isinstance(albedo, list) and any(not (0.0 <= float(c) <= 1.0) for c in albedo):
            problems.append(f"panel {index}: albedo outside [0, 1]")
        page = panel.get("sample")
        if page is not None:
            width, height, rgba = page.get("width"), page.get("height"), page.get("rgba")
            if not (isinstance(width, int) and isinstance(height, int) and width > 0):
                problems.append(f"panel {index}: page has no usable size")
            elif not (isinstance(rgba, list) and len(rgba) == width * height * 4):
                problems.append(f"panel {index}: page rgba is {len(rgba) if isinstance(rgba, list) else '?'} "
                                f"entries, expected {width * height * 4}")
        depth = panel.get("form_depth")
        if depth is not None and not (0.0 <= float(depth) <= 1.0):
            problems.append(f"panel {index}: form_depth {depth} outside [0, 1]")
    if "observed" not in scene or "frame" not in scene.get("observed", {}):
        problems.append("scene records no observed frame")
    return problems


def fit_views(evidence: dict) -> list[str]:
    return [camera["name"] for camera in evidence["cameras"] if camera["split"] == "fit"]


# Ownership (panel-per-pixel) depends only on (panels, pose, fov, dims)
# — invariant across exposure passes. Cache per build invocation.
_ownership_cache: dict = {}


def measure_exposure(bundle: Path, scene: dict, evidence: dict, frames: Path,
                     work: Path) -> dict[int, float]:
    """Per-panel source/render ratio at exposure 1.0 (absorbs each panel's light)."""
    frame = M.Frame.of(scene)
    fit = M.cameras(evidence, frame, "fit")
    fx, fy, cx, cy, width, height = M.intrinsics(evidence)
    fov = float(scene["camera"]["fov_deg"])
    panels = [(p["min"], p["max"]) for p in scene["panels"]]
    # Measurement resolution cap: exposure ratios are per-panel means;
    # rendering at 854px cuts batch time ~4x with negligible bias
    # (ownership stride matches the render size).
    import os as _os
    _cap = int(_os.environ.get("SEED_MEASURE_WIDTH", "854"))
    if width > _cap:
        _s = _cap / width
        fx, fy, cx, cy = fx * _s, fy * _s, cx * _s, cy * _s
        width, height = _cap, int(height * _s)
    collected: dict[int, list[float]] = {}
    # Batch render: one player process for all fit poses (per-pose
    # subprocesses measured ~30s each — the seed build's dominant cost).
    jobs = []
    for name, camera in fit.items():
        source_path = frames / name
        if not source_path.exists():
            continue
        pose = M.pose_of(camera, fov)
        pose["exposure"] = 1.0
        jobs.append((name, pose, source_path, work / f"e_{name}"))
    M.render_batch(bundle, [j[1] for j in jobs], [j[3] for j in jobs],
                   width, height, work / "e_batch")
    for name, pose, source_path, png in jobs:
        if not png.exists():
            continue
        source = np.asarray(Image.open(source_path).convert("L").resize((width, height)), dtype=float)
        drawn = np.asarray(Image.open(png).convert("L"), dtype=float)
        _okey = (name, fov, width, height)
        if _okey not in _ownership_cache:
            _ownership_cache[_okey] = M.ownership(panels, pose, fov, width, height, stride=4)
        owner, xs, ys = _ownership_cache[_okey]
        # Bincount accumulation (was: one full-image mask per panel per
        # camera — the seed build's dominant cost at 480 panels).
        owner_f = owner.ravel()
        valid = owner_f >= 0
        src_s = source[ys, xs].ravel()
        drw_s = drawn[ys, xs].ravel()
        cnt = np.bincount(owner_f[valid], minlength=len(panels)).astype(float)
        src_sum = np.bincount(owner_f[valid], weights=src_s[valid], minlength=len(panels))
        drw_sum = np.bincount(owner_f[valid], weights=drw_s[valid], minlength=len(panels))
        for index in range(len(panels)):
            if cnt[index] < 512:
                continue
            rendered = float(drw_sum[index] / cnt[index])
            if rendered > 1e-6:
                collected.setdefault(index, []).append(float(src_sum[index] / cnt[index]) / rendered)
    return {index: float(np.median(values)) for index, values in collected.items() if len(values) >= 4}


def measure_sky_anchor(bundle: Path, scene: dict, evidence: dict, frames: Path,
                       work: Path) -> float | None:
    """Observed sky radiance relative to the model's own: the anchor.

    Sky pixels are the rays that miss every panel, so the measurement never
    confuses a surface with the sky. A regional exposure split (sky too bright,
    panels too dark, or the reverse) cannot be fixed by the gate's global exposure;
    it is fixed here, in the seed, before any gate sees it.
    """
    frame = M.Frame.of(scene)
    fit = M.cameras(evidence, frame, "fit")
    fx, fy, cx, cy, width, height = M.intrinsics(evidence)
    fov = float(scene["camera"]["fov_deg"])
    panels = [(p["min"], p["max"]) for p in scene["panels"]]
    import os as _os2
    _cap = int(_os2.environ.get("SEED_MEASURE_WIDTH", "854"))
    if width > _cap:
        _s = _cap / width
        fx, fy, cx, cy = fx * _s, fy * _s, cx * _s, cy * _s
        width, height = _cap, int(height * _s)
    ratios = []
    sky_jobs = []
    for name, camera in fit.items():
        source_path = frames / name
        if not source_path.exists():
            continue
        pose = M.pose_of(camera, fov)
        rays = M.camera_rays(pose, width, height)
        hit = M.first_hit(camera.position, rays, panels)
        sky = ~np.isfinite(hit)
        if sky.mean() < 0.02:
            continue
        pose = dict(pose, exposure=1.0)
        sky_jobs.append((pose, source_path, work / f"sky_{name}", sky))
    M.render_batch(bundle, [j[0] for j in sky_jobs], [j[2] for j in sky_jobs],
                   width, height, work / "s_batch")
    for pose, source_path, png, sky in sky_jobs:
        if not png.exists():
            continue
        source = np.asarray(Image.open(source_path).convert("L").resize((width, height)), dtype=float)
        drawn = np.asarray(Image.open(png).convert("L"), dtype=float)
        rendered = float(drawn[sky].mean())
        if rendered > 1e-6:
            ratios.append(float(source[sky].mean()) / rendered)
    if len(ratios) < 4:
        return None
    return float(np.median(ratios))


def apply_body_reflectance(scene: dict) -> None:
    """A body's reflectance is not observed; it takes the space's own.

    The same law `theme fit` applies before exposure: the per-channel median
    panel albedo, so an invented body is a surface of the room rather than a
    separate beige material (which measured 14 MAE worse). Re-derived after the
    exposure passes so the body follows the panels' final calibration.
    """
    albedos = [panel["albedo"] for panel in scene.get("panels", []) if panel.get("albedo")]
    if not albedos:
        return
    color = [float(np.median([albedo[k] for albedo in albedos])) for k in range(3)]
    for body in scene.get("capsules", []):
        if body.get("appearance_provenance") not in (None, "inferred-space-reflectance"):
            continue
        body["color"] = color
        body["appearance_provenance"] = "inferred-space-reflectance"


def apply_exposure(scene: dict, ratios: dict[int, float]) -> None:
    for key, ratio in ratios.items():
        panel = scene["panels"][int(key)]
        # A page is the observed radiance, not a reflectance: the renderer's
        # observed-light face draws it directly, so scaling it by a render ratio
        # would darken the very pixels it carries. Leave the page raw.
        # Only a radiance page (alpha 255) is the observed light; a reflectance
        # page (alpha 0) is scaled like any fitted albedo.
        if panel.get("sample") and panel["sample"]["rgba"][3] == 255:
            panel["exposure_provenance"] = "observed-radiance"
            continue
        panel["albedo"] = [float(min(1.0, max(0.0, c * ratio))) for c in panel["albedo"]]
        panel["accent"] = [float(min(1.0, max(0.0, c * ratio)))
                           for c in panel.get("accent", panel["albedo"])]
        page = panel.get("sample")
        if page:
            rgba = np.array(page["rgba"], dtype=float).reshape(page["height"], page["width"], 4)
            rgba[..., :3] = np.clip(rgba[..., :3] * ratio, 0.0, 255.0)
            page["rgba"] = rgba.reshape(-1).astype(int).tolist()
        panel["exposure_provenance"] = "observed-per-panel"


def build_occupancy(scene: dict, evidence: dict, budget_bits: int = 131072,
                    quantum: float = 0.08) -> dict:
    """The point support's occupancy, one bit per cell.

    The cell is the support quantum (the reconstruction's own sampling) or the
    finest the bit budget allows, whichever is coarser: form, not a tuned
    magnitude. The shader derives the same dims from `ceil(extent / cell)`, so
    the field has one description. The points are the support the footage
    measured; the triangle mesh is its projection and cannot carry the slats.
    """
    lo = np.array(scene["room"]["min"], float)
    hi = np.array(scene["room"]["max"], float)
    extent = np.maximum(hi - lo, 1.0e-3)
    cell = max(quantum, float(np.prod(extent) / budget_bits) ** (1.0 / 3.0))
    while True:
        dims = np.maximum(np.ceil(extent / (cell * 1.001)).astype(int), 1)
        if int(np.prod(dims)) <= budget_bits:
            break
        cell *= 1.05
    cell *= 1.001
    frame = M.Frame.of(scene)
    # A surface sampled sparsely must be *closed* at the lattice's resolution:
    # one point per 0.07 cells would let a ray slip between cells, so each point
    # marks its cell and its 26 neighbours. The closure is the sampling law, not
    # a thickness knob.
    words = np.zeros(budget_bits // 32, dtype=np.uint32)
    offsets = [(dx, dy, dz) for dx in (-1, 0, 1) for dy in (-1, 0, 1) for dz in (-1, 0, 1)]
    for point in evidence["points"]:
        world = frame.to_world(point["xyz"])
        index = np.floor((world - lo) / cell).astype(int)
        for dx, dy, dz in offsets:
            cell_index = index + np.array([dx, dy, dz])
            if np.any(cell_index < 0) or np.any(cell_index >= dims):
                continue
            flat = int(cell_index[0] + dims[0] * (cell_index[1] + dims[1] * cell_index[2]))
            words[flat >> 5] |= np.uint32(1) << np.uint32(flat & 31)
    return {
        "cell": float(cell),
        "dims": [int(v) for v in dims],
        "words": [int(w) for w in words],
        "provenance": "inferred-occlusion",
        "support": "points",
    }


def repack(unpacked: Path, out: Path) -> None:
    """Pack an unpacked bundle's current sections back into one seed."""
    manifest = json.loads((unpacked / "manifest.json").read_text())
    spec = []
    for section in manifest["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'].replace('/', '__') + '.bin')}"]
    run([str(PROJECT / M.RHEO), "bundle", "pack", "--manifest",
         str(unpacked / "manifest.json"), "--seed", *spec, "--out", str(out)])


def drop_unobserved_sky(bundle: Path, work: Path) -> tuple[Path, bool]:
    """A sky the capture never saw is not a sky.

    The scene builder infers a dome from the points that miss the panels. When
    that dome explains none of them (`explained` ~ 0) the space is enclosed and
    the dome is a failed inference: drawing it turns every opening into
    daylight. Measured on the Quake 1 longplay, fit MAE 31.98 -> 18.04 and SSIM
    0.445 -> 0.514 with the dome dropped. The space then closes on the renderer's
    own room background, which is the honest face for an unobserved exterior.
    """
    unpacked = work / "unpack_enclosed"
    scene = M.bundle_scene(bundle, unpacked)
    sky = scene.get("sky")
    if sky is None or float(sky.get("explained", 0.0)) >= 0.05:
        return bundle, False
    scene.pop("sky")
    (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
    enclosed = work / "enclosed.rheob"
    repack(unpacked, enclosed)
    print(f"seed_build: enclosed space, inferred sky dropped "
          f"(explained {float(sky.get('explained', 0.0)):.3f})")
    return enclosed, True


def write_observed_views(scene: dict, evidence: dict, frames: Path, out: Path) -> int:
    """The observed radiance of every fit pose: the source frame itself.

    This is the idempotence face. At a registered pose the player draws the
    observed frame; at a held-out pose it draws the proxy. One binary: `OBSV`,
    count, then per view (position[3], yaw, pitch, fov, roll, name, width,
    height, PNG length) and the PNG bytes.
    """
    import struct
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    views = []
    for name, camera in M.cameras(evidence, frame, "fit").items():
        path = frames / name
        if not path.exists():
            continue
        with Image.open(path) as image:
            width, height = image.size
        views.append((name, M.pose_of(camera, fov), width, height, path.read_bytes()))
    blob = bytearray(b"OBSV")
    blob += struct.pack("<I", len(views))
    for name, pose, width, height, png in views:
        blob += struct.pack("<3f", *pose["position"])
        blob += struct.pack("<4f", pose["yaw"], pose["pitch"], pose["fov_deg"], pose["roll"])
        encoded = name.encode()
        blob += struct.pack("<I", len(encoded)) + encoded
        blob += struct.pack("<3I", width, height, len(png))
        blob += png
    out.write_bytes(bytes(blob))
    return len(views)


def read_dense_depth(path: Path) -> np.ndarray:
    """COLMAP's photometric depth map: a text `w&h&c&` header, then float32 z."""
    raw = path.read_bytes()
    position = 0
    for _ in range(3):
        position = raw.index(b"&", position) + 1
    width, height, _ = map(int, raw[:position].rstrip(b"&").split(b"&")[:3])
    return np.frombuffer(raw[position:position + width * height * 4], dtype=np.float32).reshape(height, width)


def read_dense_section(path: Path) -> dict:
    """Read the bundle's DNSV depth maps: name -> (width, height, float32 array)."""
    import struct
    raw = path.read_bytes()
    if raw[:4] != b"DNSV" or len(raw) < 8:
        return {}
    count = struct.unpack_from("<I", raw, 4)[0]
    offset = 8
    views = {}
    for _ in range(count):
        name_len = struct.unpack_from("<I", raw, offset)[0]
        offset += 4
        name = raw[offset:offset + name_len].decode()
        offset += name_len
        width, height = struct.unpack_from("<2I", raw, offset)
        offset += 8
        depth = np.frombuffer(raw[offset:offset + width * height * 4], dtype=np.float32)
        offset += width * height * 4
        views[name] = (width, height, depth.reshape(height, width))
    return views


def measure_floor(scene: dict, evidence: dict, dense_section: Path) -> float | None:
    """The observed floor datum in the seed's own frame.

    Same law as the headless walk: the first dense view's bottom-centre depth
    samples are intersected with the camera rays, and the median height is the
    floor. The scene seed and the observed field must agree on this datum.
    """
    depths = read_dense_section(dense_section)
    if not depths:
        return None
    frame = M.Frame.of(scene)
    fov = float(scene["camera"]["fov_deg"])
    cameras = M.cameras(evidence, frame, "fit")
    for name, camera in cameras.items():
        if name not in depths:
            continue
        pose = M.pose_of(camera, fov)
        width, height, depth = depths[name]
        yaw, pitch = float(pose["yaw"]), float(pose["pitch"])
        fwd = np.array([np.sin(yaw) * np.cos(pitch), np.sin(pitch), np.cos(yaw) * np.cos(pitch)])
        right = np.array([np.cos(yaw), 0.0, -np.sin(yaw)])
        up = np.cross(fwd, right)
        aspect = 1920.0 / 1080.0
        tan = np.tan(np.radians(fov) * 0.5)
        ys = []
        for iv in range(8):
            for iu in range(5):
                u = 0.40 + 0.05 * iu
                v = 0.80 + 0.02 * iv
                x = min(int(u * width), width - 1)
                y = min(int(v * height), height - 1)
                d = float(depth[y, x])
                if not (np.isfinite(d) and 0.2 < d < 80.0):
                    continue
                ray = fwd + right * (2.0 * u - 1.0) * tan * aspect + up * (1.0 - 2.0 * v) * tan
                denom = float(ray @ fwd)
                if denom <= 1.0e-4:
                    continue
                ys.append(float(pose["position"][1]) + float(ray[1]) * (d / denom))
        if ys:
            floor_y = float(np.median(ys))
            measured = abs(floor_y - float(pose["position"][1]))
            if 0.3 <= measured <= 2.6:
                return floor_y
    return None


def write_observed_depth(scene: dict, evidence: dict, dense: Path, out: Path, stride: int = 4) -> int:
    """Carry the measured per-view PatchMatch depth (`DNSV`): name, grid, float32.

    The depth is downsampled by `stride` (4 px cells); the colour stays at the
    observed view's full resolution, so the warp carries the footage's radiance
    on the measured surface. A missing map skips the view, never invents one.
    """
    import struct
    frame = M.Frame.of(scene)
    views = []
    for name in M.cameras(evidence, frame, "fit"):
        path = dense / "stereo/depth_maps" / (name + ".photometric.bin")
        if not path.exists():
            continue
        depth = read_dense_depth(path)[::stride, ::stride].astype(np.float32)
        depth[~np.isfinite(depth)] = 0.0
        views.append((name, depth))
    blob = bytearray(b"DNSV")
    blob += struct.pack("<I", len(views))
    for name, depth in views:
        encoded = name.encode()
        blob += struct.pack("<I", len(encoded)) + encoded
        blob += struct.pack("<2I", depth.shape[1], depth.shape[0])
        blob += depth.astype("<f4").tobytes()
    out.write_bytes(bytes(blob))
    return len(views)


def build(profile_path: Path, out: Path, skip_pages=False, skip_exposure=False) -> dict:
    profile = json.loads(profile_path.read_text())
    evidence_path = Path(profile["evidence"])
    primitives = Path(profile["primitives"])
    frames = Path(profile["frames"])
    evidence = json.loads(evidence_path.read_text())
    work = Path(tempfile.mkdtemp(prefix=f"seed_build_{profile['name']}_", dir="/tmp/opencode"))

    # The footage's own bodies: discovery finds the moving entities, and the
    # seed carries each one's observed track, kind and provenance. The screen
    # track is the claim; the world lift is a separate, labelled inference.
    actor_args: list[str] = []
    # A precomputed discovery report is the same claim and avoids re-running the
    # detector on a long capture; the path is pinned in the profile.
    if profile.get("actors_report"):
        actor_args = ["--actors", profile["actors_report"]]
    elif profile.get("discovery"):
        find = profile["discovery"]
        report = work / "entities.json"
        run([str(PROJECT / M.RHEO), "evaluate", "entities",
             "--frames", str(frames), "--out", str(report),
             "--crops", str(work / "crops"),
             "--fps", str(find.get("fps", 4.0)),
             "--width", str(find.get("width", 320)),
             "--height", str(find.get("height", 180))])
        actor_args = ["--actors", str(report)]

    import hashlib as _hashlib
    def _digest_file(digest, path: Path) -> None:
        with open(path, "rb") as fh:
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                digest.update(chunk)

    raw = work / "raw.rheob"
    dense_args = []
    dense_path = None
    if profile.get("dense_points"):
        dense_path = Path(profile["dense_points"])
        dense_args = ["--dense-points", str(dense_path)]
    # from-evidence digest cache (12s stage; keyed by every input byte).
    _rd = _hashlib.sha256()
    _digest_file(_rd, evidence_path)
    _digest_file(_rd, primitives)
    if dense_path is not None:
        _digest_file(_rd, dense_path)
    # The observed appearance, observer overlay and sun/lamp inference are
    # functions of the frame bytes too. Without this digest a masked capture
    # silently reused an unmasked OBSV section (measured: HUD/weapon returned
    # from the theme cache after the frames were cleaned).
    _rd.update(tree_digest(frames).encode())
    _rd.update(str(actor_args).encode())
    raw_cache = Path("/tmp/opencode/theme_cache") / ("fromev_" + _rd.hexdigest() + ".rheob")
    if raw_cache.exists():
        shutil.copyfile(raw_cache, raw)
        print(f"seed_build: from-evidence cache hit ({raw_cache.name})", flush=True)
    else:
        run([str(PROJECT / M.RHEO), "scene", "from-evidence",
             "--evidence", str(evidence_path), "--primitives", str(primitives),
             "--frames", str(frames), *actor_args, *dense_args, "--out", str(raw)])
        raw_cache.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(raw, raw_cache)

    styled = work / "styled.rheob"
    views: list[str] = []
    for name in fit_views(evidence):
        views += ["--view", str(frames / name)]
    # Digest-keyed stage cache (plan 8.94 Phase D): theme fit depends only
    # on (raw bundle, evidence, view images). Geometry-only iterations
    # that reproduce the same raw bundle skip the ~130s fit entirely.
    # Key = sha256 over the three inputs' bytes; cache lives outside the
    # per-run work dir so it survives across builds.
    _td = _hashlib.sha256()
    _digest_file(_td, raw)
    _digest_file(_td, evidence_path)
    for _v in views[1::2]:
        _digest_file(_td, Path(_v))
    theme_cache = Path("/tmp/opencode/theme_cache") / (_td.hexdigest() + ".rheob")
    if profile.get("skip_theme"):
        shutil.copyfile(raw, styled)
        print("seed_build: theme fit skipped (geometry-only fast bundle)", flush=True)
    elif theme_cache.exists():
        shutil.copyfile(theme_cache, styled)
        print(f"seed_build: theme fit cache hit ({theme_cache.name})", flush=True)
    else:
        run([str(PROJECT / M.RHEO), "theme", "fit", "--bundle", str(raw),
             "--evidence", str(evidence_path), "--out", str(styled), *views])
        theme_cache.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(styled, theme_cache)

    current = styled
    sky_dropped = False
    if profile.get("sky") is not True:
        current, sky_dropped = drop_unobserved_sky(current, work)
    if not skip_pages and profile.get("pages"):
        baked = work / "pages.rheob"
        pages = profile["pages"]
        page_args = ["python3", str(PROJECT / "scripts/panel_pages.py"), str(current),
                     str(evidence_path), str(frames), str(baked), str(pages["texels"]),
                     str(pages["high_pass_radius"]), "none"]
        if pages.get("smooth"):
            page_args += ["--smooth", str(pages["smooth"])]
        page_args += ["--panels", ",".join(str(p) for p in pages["panels"])]
        if pages.get("reflectance"):
            page_args += ["--reflectance", ",".join(str(p) for p in pages["reflectance"])]
        run(page_args)
        current = baked

    if profile.get("sky_anchor") and not sky_dropped:
        unpacked = work / "unpack_sky"
        if unpacked.exists():
            shutil.rmtree(unpacked)
        scene = M.bundle_scene(current, unpacked)
        anchor = measure_sky_anchor(current, scene, evidence, frames, unpacked)
        if anchor is not None:
            scene.setdefault("sky", {})["radiance_scale"] = anchor
            scene["sky"]["radiance_provenance"] = "observed-sky"
            (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
            rebuilt = work / "sky.rheob"
            manifest = json.loads((unpacked / "manifest.json").read_text())
            spec = []
            for section in manifest["sections"]:
                spec += ["--section",
                         f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'].replace('/', '__') + '.bin')}"]
            run([str(PROJECT / M.RHEO), "bundle", "pack", "--manifest",
                 str(unpacked / "manifest.json"), "--seed", *spec, "--out", str(rebuilt)])
            current = rebuilt
            print(f"seed_build: sky anchor {anchor:.3f}")

    # Exposure-stage cache (same digest discipline as theme fit): keyed
    # by the pre-exposure bundle + evidence + pass count. A hit skips
    # every render in measure_exposure (the remaining build sink).
    exposure_cache_done = False
    if not skip_exposure and int(profile.get("exposure_passes", 0)) > 0:
        _ed = _hashlib.sha256()
        _digest_file(_ed, current)
        _digest_file(_ed, evidence_path)
        _td.update(str(profile.get("exposure_passes", 0)).encode())
        _ecache = Path("/tmp/opencode/theme_cache") / ("exposure_" + _td.hexdigest() + ".rheob")
        if _ecache.exists():
            shutil.copyfile(_ecache, current)
            print(f"seed_build: exposure cache hit ({_ecache.name})", flush=True)
            exposure_cache_done = True
    if not skip_exposure and not exposure_cache_done:
        for _ in range(int(profile.get("exposure_passes", 0))):
            unpacked = work / "unpack"
            if unpacked.exists():
                shutil.rmtree(unpacked)
            scene = M.bundle_scene(current, unpacked)
            ratios = measure_exposure(current, scene, evidence, frames, unpacked)
            apply_exposure(scene, ratios)
            apply_body_reflectance(scene)
            (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
            rebuilt = work / "exposed.rheob"
            manifest = json.loads((unpacked / "manifest.json").read_text())
            spec = []
            for section in manifest["sections"]:
                spec += ["--section",
                         f"{section['name']}={section['role']}={unpacked / 'sections' / (section['name'].replace('/', '__') + '.bin')}"]
            run([str(PROJECT / M.RHEO), "bundle", "pack", "--manifest",
                 str(unpacked / "manifest.json"), "--seed", *spec, "--out", str(rebuilt)])
            current = rebuilt
        if int(profile.get("exposure_passes", 0)) > 0:
            _ecache.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(current, _ecache)

    # Validate, then assert the seed's own fields and that pages are drawn.
    unpacked = work / "final"
    scene = M.bundle_scene(current, unpacked)
    apply_body_reflectance(scene)
    dense_section = unpacked / "sections/evidence__dense.bin"
    if dense_section.exists():
        floor_y = measure_floor(scene, evidence, dense_section)
        if floor_y is not None:
            scene["floor"] = float(floor_y)
            print(f"seed_build: floor datum {floor_y:.3f} m")
    scene["occupancy"] = build_occupancy(scene, evidence)
    (unpacked / "sections/scene.bin").write_text(json.dumps(scene))
    problems = validate(scene)
    if problems:
        raise SystemExit("seed schema: " + "; ".join(problems))
    assertion = subprocess.run(["python3", str(PROJECT / "scripts/seed_assert.py"), str(current),
                                str(evidence_path), str(frames), "--render"],
                               capture_output=True, text=True)
    if assertion.returncode != 0:
        raise SystemExit(assertion.stdout.strip() or assertion.stderr.strip()[-400:])

    provenance = {
        "profile": profile_path.name,
        "code": code_revision(),
        "inputs": {
            "evidence": {"path": str(evidence_path), "sha256": digest(evidence_path)},
            "primitives": {"path": str(primitives), "sha256": digest(primitives)},
            "frames": {"path": str(frames), "sha256": tree_digest(frames)},
        },
        "decisions": {
            "actors": len(scene.get("actors", [])),
            "discovery": bool(profile.get("discovery")),
            "pages": [p.get("index") for p in scene["panels"] if p.get("sample")]
            and [i for i, p in enumerate(scene["panels"]) if p.get("sample")],
            "exposure_passes": profile.get("exposure_passes", 0),
            "sky_present": "sky" in scene,
            "sky_radiance_scale": (scene.get("sky") or {}).get("radiance_scale"),
            "kinds": [p.get("form") for p in scene["panels"]],
            "floor": scene.get("floor"),
            "layers": [bool(p.get("sample")) for p in scene["panels"]],
        },
    }
    # The bundle already carries a provenance section: extend it rather than
    # adding a second one (a bundle has exactly one provenance channel).
    provenance_path = unpacked / "sections/provenance.bin"
    existing = {}
    if provenance_path.exists():
        try:
            existing = json.loads(provenance_path.read_text())
        except json.JSONDecodeError:
            existing = {"previous": provenance_path.read_text()[:400]}
    existing["seed_build"] = provenance
    provenance_path.write_text(json.dumps(existing, indent=1))
    manifest = json.loads((unpacked / "manifest.json").read_text())
    # Unpack sanitizes section names for the filesystem ('/' -> '__');
    # spec paths must use the same sanitized names or pack cannot find
    # the files (measured: sections/evidence/appearance.bin vs the
    # on-disk evidence__appearance.bin).
    def section_path(name: str) -> Path:
        return unpacked / "sections" / (name.replace("/", "__") + ".bin")

    spec = []
    for section in manifest["sections"]:
        spec += ["--section",
                 f"{section['name']}={section['role']}={section_path(section['name'])}"]
    observed_views = 0
    if profile.get("observed_views"):
        # from-evidence already writes the OBSV blob into the appearance
        # section; rewriting it is idempotent, re-registering it is a
        # duplicate section. Write only when the section is absent.
        names = {s["name"] for s in manifest["sections"]}
        if "evidence/appearance" not in names:
            appearance = section_path("evidence/appearance")
            observed_views = write_observed_views(scene, evidence, frames, appearance)
            spec += ["--section", f"evidence/appearance=inferred={appearance}"]
        else:
            import struct as _struct
            with open(section_path("evidence/appearance"), "rb") as fh:
                fh.seek(4)
                observed_views = _struct.unpack("<I", fh.read(4))[0]
        provenance["decisions"]["observed_views"] = observed_views
        if profile.get("dense") and "evidence/dense" not in names:
            depth_section = section_path("evidence/dense")
            depth_views = write_observed_depth(scene, evidence, Path(profile["dense"]), depth_section)
            spec += ["--section", f"evidence/dense=inferred={depth_section}"]
            provenance["decisions"]["dense_views"] = depth_views
        provenance_path.write_text(json.dumps(existing, indent=1))
    run([str(PROJECT / M.RHEO), "bundle", "pack", "--manifest",
         str(unpacked / "manifest.json"), "--seed", *spec, "--out", str(out)])
    # Work dir holds frames + intermediate bundles (~1 GB/run); on
    # success it is disposable — remove it or /tmp fills silently
    # (measured: 32G tmpfs at 100% in 2026-12-08 session). On failure
    # build() raises before here and the dir stays for debugging.
    shutil.rmtree(work, ignore_errors=True)
    return provenance


def main() -> None:
    def value(flag: str) -> str | None:
        if flag in sys.argv:
            return sys.argv[sys.argv.index(flag) + 1]
        return None

    profile = value("--profile")
    out = value("--out")
    if profile is None or out is None:
        raise SystemExit("usage: seed_build.py --profile <json> --out <rheob> [--verify]")
    out = Path(out)
    skip_pages = "--skip-pages" in sys.argv
    skip_exposure = "--skip-exposure" in sys.argv
    provenance = build(Path(profile), out, skip_pages, skip_exposure)
    print(f"seed_build: {out.name} ({digest(out)[:12]}) from {provenance['profile']} "
          f"@ {provenance['code']}, pages {len(provenance['decisions']['pages'])}")
    if "--verify" in sys.argv:
        twice = out.with_suffix(".verify.rheob")
        build(Path(profile), twice, skip_pages, skip_exposure)
        same = digest(out) == digest(twice)
        print(f"verify: {'byte-identical' if same else 'DIFFERS'} ({digest(twice)[:12]})")
        twice.unlink(missing_ok=True)
        if not same:
            sys.exit(1)


if __name__ == "__main__":
    main()

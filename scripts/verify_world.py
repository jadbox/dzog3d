#!/usr/bin/env python3
"""Gate a world bundle: one command, printed verdict, non-zero on failure.

Checks, in the order a stranger would:
  1. sections present (appearance, dense, density; mesh when built);
  2. the observer is inside the density grid (a camera outside marches
     nothing — the bug that clipped the near field);
  3. an observed pose and a midpoint render, scored against source frames
     when a frames directory is given;
  4. provenance: how much of an observed view the measured depth vouches.

usage: verify_world.py <bundle.rheob> [--frames DIR] [--width 640] [--height 360]
"""
import json, os, struct, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

BUNDLE = sys.argv[1]
def arg(flag, default, cast=str):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
FRAMES = arg("--frames", None)
W = arg("--width", 640, int)
H = arg("--height", 360, int)
REPO = Path(__file__).resolve().parent.parent
PLAY = REPO / "target/fast/dzog-play"
UNPACK = Path("/tmp/opencode/verify_unpack")
# A stale unpack dir keeps sections from the previous bundle: always start clean.
import shutil
shutil.rmtree(UNPACK, ignore_errors=True)

fails = []
def check(ok, label, detail=""):
    print(f"  [{'ok' if ok else 'FAIL'}] {label}{(' — ' + detail) if detail else ''}")
    if not ok:
        fails.append(label)

print(f"verify {BUNDLE}")
subprocess.run([str(REPO / "target/fast/dzog-tool"), "bundle", "inspect", BUNDLE],
               capture_output=True, text=True)
subprocess.run([str(REPO / "target/fast/dzog-tool"), "bundle", "unpack", BUNDLE, str(UNPACK)],
               capture_output=True, text=True)
SEC = UNPACK / "sections"
names = sorted(p.name for p in SEC.iterdir())
print(f"  sections: {', '.join(names)}")

# 1. required sections
for need in ("evidence__appearance.bin", "evidence__dense.bin", "evidence__density.bin"):
    check(need in names, f"section {need}")
has_mesh = "evidence__mesh.bin" in names
print(f"  carrier: {'contact surface (evidence/mesh)' if has_mesh else 'density march only'}")

# 2. observer inside the grid
draw = (SEC / "evidence__density.bin").read_bytes()
dims = struct.unpack_from("<3I", draw, 6)
lo = np.array(struct.unpack_from("<3f", draw, 18))
vox = struct.unpack_from("<f", draw, 30)[0]
hi = lo + np.array(dims) * vox
app = (SEC / "evidence__appearance.bin").read_bytes()
n = struct.unpack_from("<I", app, 4)[0]; off = 8; poses = []
for _ in range(n):
    pos = struct.unpack_from("<3f", app, off)
    yaw, pitch, fov, roll = struct.unpack_from("<4f", app, off + 12)
    nl = struct.unpack_from("<I", app, off + 28)[0]; name = app[off + 32:off + 32 + nl].decode(); off += 32 + nl
    w, h, ln = struct.unpack_from("<3I", app, off); off += 12 + ln
    poses.append({"name": name, "position": list(pos), "yaw": yaw, "pitch": pitch, "fov_deg": fov})
cam = np.array([p["position"] for p in poses])
inside = ((cam >= lo) & (cam <= hi)).all(axis=1)
check(inside.all(), "every observer inside the density grid",
      f"{int(inside.sum())}/{len(inside)}; grid {lo.round(2)}..{hi.round(2)}")
print(f"  views {len(poses)}; grid dims {dims} vox {vox:.4f}")

# 3. render an observed pose and a midpoint
a, b = poses[0], poses[min(1, len(poses) - 1)]
mid = {"position": [(x + y) / 2 for x, y in zip(a["position"], b["position"])],
       "yaw": (a["yaw"] + b["yaw"]) / 2, "pitch": (a["pitch"] + b["pitch"]) / 2,
       "fov_deg": a["fov_deg"]}
cases = [("observed " + a["name"], a, [a["name"]]), ("midpoint 0-1", mid, [a["name"], b["name"]])]
env = dict(os.environ)
env.update({"RHEO_NO_OVERLAY": "1", "RHEO_FIELD_AT_OBSERVED": "1"})
for label, pose, srcs in cases:
    json.dump([pose], open("/tmp/opencode/verify_pose.json", "w"))
    out = "/tmp/opencode/verify_render"
    subprocess.run(["rm", "-rf", out]); Path(out).mkdir(parents=True)
    r = subprocess.run([str(PLAY), "--bundle", BUNDLE, "--play",
                        "--poses", "/tmp/opencode/verify_pose.json", "--frames", "1",
                        "--width", str(W), "--height", str(H), "--record", out],
                       env=env, capture_output=True, text=True)
    check(r.returncode == 0, f"render {label}")
    if r.returncode != 0 or not FRAMES:
        continue
    img = np.asarray(Image.open(f"{out}/frame_0000.png").convert("RGB"), float)
    best, bestn = 1e18, -1.0
    for s in srcs:
        p = Path(FRAMES) / s
        if not p.exists():
            continue
        ref = np.asarray(Image.open(p).convert("RGB").resize((W, H), Image.BILINEAR), float)
        m = float(np.abs(img - ref).mean())
        ncc = float(np.corrcoef(img.mean(2).ravel(), ref.mean(2).ravel())[0, 1])
        if m < best:
            best, bestn = m, ncc
    if best < 1e17:
        check(best < 20.0, f"{label} MAE", f"{best:.2f} (bar < 20), NCC {bestn:.3f}")

# 4. provenance at an observed pose
json.dump([a], open("/tmp/opencode/verify_pose.json", "w"))
out = "/tmp/opencode/verify_prov"
subprocess.run(["rm", "-rf", out]); Path(out).mkdir(parents=True)
env2 = dict(env); env2["RHEO_PROVENANCE_VIEW"] = "1"
r = subprocess.run([str(PLAY), "--bundle", BUNDLE, "--play",
                    "--poses", "/tmp/opencode/verify_pose.json", "--frames", "1",
                    "--width", str(W), "--height", str(H), "--record", out],
                   env=env2, capture_output=True, text=True)
if r.returncode == 0:
    img = np.asarray(Image.open(f"{out}/frame_0000.png").convert("RGB"), float)
    rr, gg, bb = img[:, :, 0], img[:, :, 1], img[:, :, 2]
    green = float(((gg > 1.5 * rr) & (gg > 1.1 * bb)).mean())
    check(green > 0.5, "observed-pose provenance (measured fraction)", f"{100*green:.1f}%")
    Image.open(f"{out}/frame_0000.png").save("/tmp/opencode/verify_prov.png")

print()
if fails:
    print(f"VERDICT: FAIL ({len(fails)}): " + "; ".join(fails))
    sys.exit(1)
print("VERDICT: PASS")

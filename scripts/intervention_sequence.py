#!/usr/bin/env python3
"""Intervention sequence: observed photo + the introduced light's delta.

Runs three passes of the same bundle and camera — the dense-face photo, the
renderer with the introduced light at zero, and the renderer with it at
strength — then writes photo + (lit - unlit) per frame. The subtraction
cancels the coarse mesh base and leaves only the introduced light, so the
frame keeps the footage's fidelity and gains a shadowed light.

usage: intervention_sequence.py <bundle> <pose.json> <frames> <outdir>
       [--light x0,y0,z0,x1,y1,z1] [--intensity I] [--w 640] [--h 360]
"""
N = 24
poses = json.load(open("/tmp/opencode/iv3_pose.json"))
cam = poses[0]
json.dump([cam] * N, open("/tmp/opencode/iv_seq_pose.json", "w"))

LIGHT = "0,0.12,-0.12,0,0.12,-0.95"   # travels away down the corridor
def run(mode, intensity):
    d = Path(f"/tmp/opencode/seq_{mode}")
    subprocess.run(["rm", "-rf", d]); d.mkdir(parents=True)
    env = dict(os.environ); env["RHEO_NO_OVERLAY"] = "1"
    if mode == "photo":
        pass
    else:
        env.update({"RHEO_NO_DENSITY": "1", "RHEO_NO_DENSE_APPEARANCE": "1",
                    "RHEO_NO_REPROJECT": "1", "RHEO_FIELD_AT_OBSERVED": "1",
                    "RHEO_INTERVENE": "1",
                    "RHEO_SPAWN_LIGHT": f"{LIGHT},{intensity}"})
    r = subprocess.run(["./target/fast/rheo-play", "--bundle", "out/984_pipeline_hfov96.rheob",
                        "--play", "--poses", "/tmp/opencode/iv_seq_pose.json", "--frames", str(N),
                        "--width", "640", "--height", "360", "--record", str(d)],
                       env=env, capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-300:]

run("photo", 0)
run("unlit", 0.0)
run("lit", 30.0)

photo = np.asarray(Image.open("/tmp/opencode/seq_photo/frame_0000.png").convert("RGB"), float)
out = Path("/tmp/opencode/seq_final"); subprocess.run(["rm", "-rf", out]); out.mkdir(parents=True)
for i in range(N):
    u = np.asarray(Image.open(f"/tmp/opencode/seq_unlit/frame_{i:04d}.png").convert("RGB"), float)
    l = np.asarray(Image.open(f"/tmp/opencode/seq_lit/frame_{i:04d}.png").convert("RGB"), float)
    d = np.clip(l - u, 0.0, 255.0)
    final = np.clip(photo + d, 0, 255).astype(np.uint8)
    Image.fromarray(final).save(out / f"frame_{i:04d}.png")
print("composed", N, "frames")

# strip
idxs = (0, 8, 16, 23)
sheet = Image.new("RGB", (640 * len(idxs), 360 + 24), (22, 22, 22))
dr = ImageDraw.Draw(sheet)
dr.text((8, 5), "intervention: an introduced light travels the assimilated corridor (photo base + light delta)", fill=(255, 220, 120))
for k, i in enumerate(idxs):
    sheet.paste(Image.open(out / f"frame_{i:04d}.png").convert("RGB"), (640 * k, 24))
sheet.save("out/992_intervention_travel.png")
print("wrote out/992")

mp4 = "out/993_intervention_travel.mp4"
subprocess.run(["ffmpeg", "-y", "-v", "error", "-framerate", "12",
                "-i", str(out / "frame_%04d.png"),
                "-c:v", "libsvtav1", "-preset", "6", "-pix_fmt", "yuv420p", mp4], check=True)
print("wrote", mp4)

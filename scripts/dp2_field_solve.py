#!/usr/bin/env python3
"""Iterative field solver (10.9 Phase B): energy-as-loss, anytime iterates.

Loop: evolve surfels (dp2_field_iterate rounds, in-process import is
not possible across scripts — shell it) -> TSDF mesh -> DMESH section
-> pack into bundle -> score through the RENDERER at holdout poses
(bundle_holdout_gate). Every round emits a valid bundle; the best
scoring round is kept (holdout selection, never fit poses).

This driver orchestrates the existing measured stages; it does not
reimplement them. Each stage logs wall time (5-minute rule: stages
are individually bounded by cached artifacts).

usage: dp2_field_solve.py <workdir> <base_bundle.rheob> [--rounds 3]
       [--scale M] [--out-prefix name]
"""
import json, shutil, subprocess, sys, time
from pathlib import Path

WORK = Path(sys.argv[1])
BASE = Path(sys.argv[2])
ROUNDS = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 3
SCALE = sys.argv[sys.argv.index("--scale") + 1] if "--scale" in sys.argv else "0.7360"
ROUND_OFFSET = int(sys.argv[sys.argv.index("--round-offset") + 1]) if "--round-offset" in sys.argv else 0
PREFIX = sys.argv[sys.argv.index("--out-prefix") + 1] if "--out-prefix" in sys.argv else "solve"
ROOT = Path(__file__).resolve().parent.parent
PY = str(Path.home() / ".venvs/depthpro/bin/python")

def stage(name, fn):
    t0 = time.time()
    print(f"[solve] {name} ...", flush=True)
    r = fn()
    print(f"[solve] {name} ({time.time()-t0:.1f}s) -> {r}", flush=True)
    return r

def run(cmd, cwd=ROOT):
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=290, cwd=cwd)
    if r.returncode != 0:
        raise SystemExit(f"{' '.join(map(str,cmd[:4]))} failed:\n{r.stderr[-600:]}")
    return r.stdout

def pack_mesh(tag):
    unpacked = Path(f"/tmp/opencode/{PREFIX}pack_{tag}")
    shutil.rmtree(unpacked, ignore_errors=True)
    run(["./target/fast/dzog-tool", "bundle", "unpack", str(BASE), str(unpacked)])
    shutil.copyfile(WORK / "mesh_section.bin", unpacked / "sections/evidence__mesh.bin")
    manifest = json.loads((unpacked / "manifest.json").read_text())
    spec = []
    for s in manifest["sections"]:
        if s["name"] == "evidence/mesh":
            continue
        spec += ["--section", f"{s['name']}={s['role']}={unpacked/'sections'/(s['name'].replace('/','__')+'.bin')}"]
    spec += ["--section", f"evidence/mesh=inferred={unpacked/'sections'/'evidence__mesh.bin'}"]
    out = WORK / f"{PREFIX}_{tag}.rheob"
    run(["./target/fast/dzog-tool", "bundle", "pack", "--manifest", str(unpacked / "manifest.json"),
         "--seed", *spec, "--out", str(out)])
    return out

def gate(bundle, fast=True):
    # Renderer-in-the-loop: score the current mesh section directly via
    # RHEO_MESH_OVERRIDE (no bundle pack per round). Tier is labelled in
    # the gate output; acceptance stays the full gate.
    args = ["python3", "scripts/bundle_holdout_gate.py", str(WORK)]
    if fast:
        args.append("--fast")
    args += [str(bundle), "--mesh-override", str(WORK / "mesh_section.bin")]
    out = run(args)
    for line in out.splitlines():
        if "holdout MAE" in line:
            # "[fast] 53.89" or "MAE 69.53": take the number after MAE/tier.
            import re
            m = re.search(r"holdout MAE(?: \[fast\])? ([0-9.]+)", line)
            if m:
                return float(m.group(1)), line.strip()
    return float("inf"), out[-200:]

best = (float("inf"), None)
for rnd in range(1, ROUNDS + 1):
    def do_round(rnd=rnd):
        run([PY, "scripts/dp2_field_iterate_fast.py", str(WORK), "--rounds", "1", "--round-offset", str(ROUND_OFFSET + rnd - 1), "--scale", SCALE, "--smooth", "0.25"])
        run([PY, "scripts/dp2_tsdf_probe.py", str(WORK), "--voxel", "0.12", "--scale", SCALE, "--from-field", "--from-state"])
        run([PY, "scripts/dp2_mesh_section.py", str(WORK), str(BASE), "--scale", SCALE, "--from-state", "--gain", "1.0", "--prox", "0.8"])
        return WORK / "mesh_section.bin"
    stage(f"round {rnd} evolve+mesh", do_round)
    mae, line = stage(f"round {rnd} renderer gate [fast]", lambda: gate(BASE, fast=True))
    print(f"[solve] round {rnd}: {line}", flush=True)
    if mae < best[0]:
        bundle = stage(f"round {rnd} pack best", lambda: pack_mesh(f"r{rnd}"))
        best = (mae, bundle)
        print(f"[solve] new best {mae:.2f}: {bundle}", flush=True)
print(f"[solve] BEST {best[0]:.2f} {best[1]}")

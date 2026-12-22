#!/usr/bin/env python3
"""Pack a replacement section into a base bundle.

usage: pack_section.py <section.bin> <section_name> <base.rheob> <out.rheob>
e.g. pack_section.py density_section.bin evidence/density base.rheob out.rheob
"""
import json, os, shutil, subprocess, sys
from pathlib import Path
section = Path(sys.argv[1]); name = sys.argv[2]; base = Path(sys.argv[3]); out = Path(sys.argv[4])
ROOT = Path(__file__).resolve().parent.parent
SCRATCH = Path(os.environ.get("RHEO_SCRATCH", "/mnt/storage/opencode/tmp"))
SCRATCH.mkdir(parents=True, exist_ok=True)
flat = name.replace('/', '__') + '.bin'
unpacked = Path(f"{SCRATCH}/pack_{out.stem}")
shutil.rmtree(unpacked, ignore_errors=True)
subprocess.run([str(ROOT/"target/fast/dzog-tool"), "bundle", "unpack", str(base), str(unpacked)], check=True)
shutil.copyfile(section, unpacked / "sections" / flat)
manifest = json.loads((unpacked / "manifest.json").read_text())
spec = []
for s in manifest["sections"]:
    if s["name"] == name:
        continue
    spec += ["--section", f"{s['name']}={s['role']}={unpacked/'sections'/(s['name'].replace('/','__')+'.bin')}"]
spec += ["--section", f"{name}=inferred={unpacked/'sections'/flat}"]
subprocess.run([str(ROOT/"target/fast/dzog-tool"), "bundle", "pack", "--manifest", str(unpacked/"manifest.json"),
                "--seed", *spec, "--out", str(out)], check=True)
print("packed", out)

#!/usr/bin/env python3
"""Recipe provenance: the champion bundle as a rebuildable artifact.

A packed bundle is a result; the recipe is the reason. Byte caches were kept
and the reason was not (ledger 9.42: the film-run champion's fuse recipe was
lost and the v2 rebuild measured worse). This tool writes the recipe beside
the bundle, with digests of every stage, and can replay it.

usage:
  recipe_provenance.py record <workdir> <packed.rheob> --base <base.rheob>
      --scale M --fuse-stride N --fuse-voxel M --density-voxel M
      --gain G [--color-narrow] [--erode M] [--pct P] [--fit-all]
      [--lo-ext x,y,z] [--hi-ext x,y,z] [--out recipe.json]
  recipe_provenance.py rebuild <recipe.json> [--check]
  recipe_provenance.py digest <file> [<file> ...]

The recipe records the exact command list, environment and input digests.
`rebuild --check` replays the chain and compares the packed bundle digest;
a mismatch is reported, never hidden.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PY = str(Path.home() / ".venvs/depthpro/bin/python")


def digest(path: Path) -> dict:
    if not path.exists():
        return {"path": str(path), "exists": False}
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return {
        "path": str(path),
        "exists": True,
        "bytes": path.stat().st_size,
        "sha256": h.hexdigest(),
    }


def arg(name, default=None):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def triples(name):
    raw = arg(name)
    if not raw:
        return None
    v = [float(t) for t in raw.split(",")]
    assert len(v) == 3, name
    return v


def record():
    work = Path(arg("record") or sys.argv[2]).resolve()
    packed = Path(sys.argv[3]).resolve()
    base = Path(arg("--base", str(packed))).resolve()
    scale = arg("--scale")
    fuse_stride = arg("--fuse-stride", "4")
    fuse_voxel = arg("--fuse-voxel", "0.04")
    density_voxel = arg("--density-voxel", "0.15")
    gain = arg("--gain", "-0.5")
    color_narrow = "--color-narrow" in sys.argv
    erode = arg("--erode")
    pct = arg("--pct", "1.0")
    fit_all = "--fit-all" in sys.argv
    lo_ext, hi_ext = triples("--lo-ext"), triples("--hi-ext")

    if not scale:
        scale_path = work / "scale.json"
        scale = json.loads(scale_path.read_text())["scale_m_per_unit"] if scale_path.exists() else None
    assert scale, "need --scale or <workdir>/scale.json"

    env = {}
    if fit_all:
        env["DZOG_FIT_ALL"] = "1"
    env["DENSITY_PCT"] = pct
    if lo_ext:
        env["DENSITY_LO_EXT"] = ",".join(str(v) for v in lo_ext)
    if hi_ext:
        env["DENSITY_HI_EXT"] = ",".join(str(v) for v in hi_ext)

    density_cmd = [PY, str(ROOT / "scripts/dp2_density_section.py"), str(work), str(base),
                   "--voxel", str(density_voxel), "--scale", str(scale), "--gain", str(gain)]
    if color_narrow:
        density_cmd.append("--color-narrow")
    if erode:
        density_cmd += ["--erode-path", str(erode)]
    commands = [
        {"stage": "depth", "cmd": [PY, str(ROOT / "scripts/dp2_depth_all.py"), str(work)]},
        {"stage": "fuse", "cmd": [PY, str(ROOT / "scripts/dp2_fuse_probe.py"), str(work),
                                  "--stride", str(fuse_stride), "--voxel", str(fuse_voxel)]},
        {"stage": "export", "cmd": [PY, str(ROOT / "scripts/dp2_export_field.py"), str(work), str(base),
                                    "--from-fused"]},
        {"stage": "solve", "cmd": [str(ROOT / "target/fast/dzog_solve"), str(work),
                                   "--rounds", "12", "--scale", str(scale)]},
        {"stage": "density", "cmd": density_cmd},
        {"stage": "pack", "cmd": [sys.executable, str(ROOT / "scripts/pack_section.py"),
                                  str(work / "density_section.bin"), "evidence/density",
                                  str(base), str(packed)]},
    ]

    recipe = {
        "version": 1,
        "created": "2026-12-09",
        "workdir": str(work),
        "base_bundle": str(base),
        "packed_bundle": str(packed),
        "scale_m_per_unit": float(scale),
        "fuse": {"stride": int(fuse_stride), "voxel": float(fuse_voxel)},
        "density": {
            "voxel_m": float(density_voxel),
            "gain": float(gain),
            "color_narrow": color_narrow,
            "erode": float(erode) if erode else None,
            "pct": float(pct),
            "lo_ext": lo_ext,
            "hi_ext": hi_ext,
        },
        "fit_all": fit_all,
        "env": env,
        "commands": commands,
        "digests": {
            "evidence": digest(work / "evidence.json"),
            "fused": digest(work / "fused_field.npz"),
            "field_state": digest(work / "field_state.npz"),
            "density_section": digest(work / "density_section.bin"),
            "packed": digest(packed),
        },
    }
    out = Path(arg("--out", str(work / "recipe.json")))
    out.write_text(json.dumps(recipe, indent=2) + "\n")
    print(f"recipe -> {out}")
    for name, d in recipe["digests"].items():
        if not d["exists"]:
            print(f"  {name:16s} missing")
        else:
            print(f"  {name:16s} {d['sha256'][:16]}  {d['bytes']} B")


def rebuild():
    recipe_path = Path(sys.argv[2]).resolve()
    check = "--check" in sys.argv
    recipe = json.loads(recipe_path.read_text())
    import os
    env = dict(os.environ, **recipe.get("env", {}))
    for stage in recipe["commands"]:
        print(f"[recipe] {stage['stage']} ...", flush=True)
        r = subprocess.run([str(c) for c in stage["cmd"]], env=env, cwd=ROOT,
                           capture_output=True, text=True, timeout=290)
        if r.returncode != 0:
            raise SystemExit(f"{stage['stage']} failed:\n{r.stderr[-800:]}")
    packed = Path(recipe["packed_bundle"])
    got = digest(packed)
    want = recipe["digests"]["packed"]
    print(f"rebuilt {packed}: {got.get('sha256', 'missing')[:16]}")
    if check:
        same = got.get("sha256") == want.get("sha256")
        print(f"digest match: {'YES' if same else 'NO'} (want {want.get('sha256','?')[:16]})")
        raise SystemExit(0 if same else 1)


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    if sys.argv[1] == "record":
        record()
    elif sys.argv[1] == "rebuild":
        rebuild()
    elif sys.argv[1] == "digest":
        for p in sys.argv[2:]:
            print(json.dumps(digest(Path(p)), indent=2))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()

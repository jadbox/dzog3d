#!/usr/bin/env python3
"""C2 wholeness-channel gate (channel ablations + frame-shuffle control).

Runs `dzog-gen seed wholeness` on the Q2 and Wolf sources: baseline is
deterministic; ablating each world channel changes the biome seed; ablating
observer-attached channels changes only wholeness digests (no world leak);
frame-order shuffle refuses (breaks the seed); different sources differ.
"""
from __future__ import annotations
import argparse, json, os, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path(os.environ.get("WHOLENESS_GATE_DIR", "/mnt/storage/opencode/wholeness_gate"))
WORLD_CHANNELS = ["geometry_contacts", "motion_parallax", "appearance_material", "temporal_recurrence"]
OBSERVER_CHANNELS = ["observer_separation", "persistent_events"]


def run(args: list[str], timeout: float = 180.0) -> tuple[int, str, str]:
    p = subprocess.run([str(GEN), "seed", "wholeness", *args], capture_output=True, text=True, timeout=timeout, cwd=ROOT)
    return p.returncode, p.stdout, p.stderr


def get(args: list[str]) -> dict:
    rc, out, err = run(args)
    if rc != 0:
        raise RuntimeError(f"wholeness {args}: {(err or out)[-400:]}")
    return json.loads(out)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--q2", default="/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl")
    ap.add_argument("--wolf", default="/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl")
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    bundles = [("q2", Path(args.q2)), ("wolf", Path(args.wolf))]
    checks = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})
        print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""), flush=True)

    reports = {}
    for label, path in bundles:
        if not path.exists():
            check(f"{label} bundle present", False, str(path))
            continue
        base = get([str(path), "--json"])
        base2 = get([str(path), "--json"])
        reports[label] = {"path": str(path), "base": base}
        check(f"{label} deterministic baseline", base == base2,
              f"combined {base['combined_digest'][:6]} biome {base['biome_digest'][:6]} channel {base['channel_digest'][:6]}")
        check(f"{label} baseline has frames, regions and observer separation",
              base["channels"]["persistent_events"]["frame_count"] > 0
              and len(base["seed_biome"]["regions"]) > 0
              and base["channels"]["observer_separation"]["attachments"] >= 0,
              f"frames={base['channels']['persistent_events']['frame_count']} regions={len(base['seed_biome']['regions'])} masks={base['channels']['observer_separation']['mask_coverage']}")
        world_results = {}
        for channel in WORLD_CHANNELS:
            ablated = get([str(path), "--json", "--ablate", channel])
            changed = ablated["biome_digest"] != base["biome_digest"] and ablated["combined_digest"] != base["combined_digest"]
            world_results[channel] = {
                "biome_digest": ablated["biome_digest"],
                "combined_digest": ablated["combined_digest"],
                "changed": changed,
            }
        check(f"{label} world-channel ablations change biome seed",
              all(v["changed"] for v in world_results.values()),
              ", ".join(f"{k}:{v['changed']}" for k, v in world_results.items()))
        observer_results = {}
        for channel in OBSERVER_CHANNELS:
            ablated = get([str(path), "--json", "--ablate", channel])
            no_leak = ablated["biome_digest"] == base["biome_digest"]
            changed = ablated["channel_digest"] != base["channel_digest"] and ablated["combined_digest"] != base["combined_digest"]
            observer_results[channel] = {
                "biome_same": no_leak,
                "channel_changed": changed,
                "channel_digest": ablated["channel_digest"],
                "combined_digest": ablated["combined_digest"],
            }
        check(f"{label} observer-attached ablations do not leak into world biome",
              all(v["biome_same"] and v["channel_changed"] for v in observer_results.values()),
              ", ".join(f"{k}:same={v['biome_same']}/changed={v['channel_changed']}" for k, v in observer_results.items()))
        rc, out, err = run([str(path), "--json", "--shuffle-frames"])
        broken = rc != 0 and "causal" in (err + out)
        check(f"{label} frame-shuffle breaks/refuses the seed", broken,
              f"rc={rc} message={(err or out).strip()[-100:]}")
        reports[label].update({
            "world_ablations": world_results,
            "observer_ablations": observer_results,
            "shuffle_rc": rc,
            "shuffle_refused": broken,
        })

    if "q2" in reports and "wolf" in reports:
        q2, wolf = reports["q2"]["base"], reports["wolf"]["base"]
        check("different sources produce different wholeness biomes",
              q2["combined_digest"] != wolf["combined_digest"]
              and q2["biome_digest"] != wolf["biome_digest"]
              and q2["channels"]["appearance_material"] != wolf["channels"]["appearance_material"],
              f"q2 {q2['combined_digest'][:8]} vs wolf {wolf['combined_digest'][:8]}")
    else:
        check("different sources produce different wholeness biomes", False, "missing bundle")

    report = {"schema": "c2-wholeness-gate/1", "checks": checks,
              "bundles": {k: {"path": v["path"],
                              "combined_digest": v["base"]["combined_digest"],
                              "biome_digest": v["base"]["biome_digest"],
                              "channel_digest": v["base"]["channel_digest"],
                              "channels": v["base"]["channels"],
                              "world_ablations": v.get("world_ablations", {}),
                              "observer_ablations": v.get("observer_ablations", {}),
                              "shuffle_refused": v.get("shuffle_refused")}
                          for k, v in reports.items()},
              "pass": all(c["ok"] for c in checks)}
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = ["# C2 wholeness-channel gate", ""]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    lines.append("")
    lines.append(f"RESULT: {'PASS' if report['pass'] else 'FAIL'}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    print(f"report: {OUT / 'report.json'}")
    print("PASS: wholeness channel gate" if report["pass"] else "FAIL: wholeness channel gate")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())

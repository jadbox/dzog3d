#!/usr/bin/env python3
"""C3/C5 biome seed + biome-unfold gate.

Production unfolds Q2 RTX and Wolf3D through the observer wholeness fusion,
verifies the seed carries a SeedBiome with source/observer digests, projects
the biome contact graph through the same inferred closure over held-out bays,
checks determinism, video-swap and static-clip controls, and exercises the
raw observer-record p-set fallback with an observed-rooms section removed.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from unfold_cache import unfold_scene
GEN = ROOT / "target/fast/dzog-gen"
TOOL = ROOT / "target/fast/dzog-tool"
TMP = Path(os.environ.get("BIOME_GATE_WORK", "/tmp/opencode/biome_unfold_gate"))
OUT = Path(os.environ.get("BIOME_GATE_DIR", "/mnt/storage/opencode/biome_unfold_gate"))


def run(cmd: list[str], timeout: float = 300.0) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
        return p.returncode, p.stdout, p.stderr, time.perf_counter() - t0
    except subprocess.TimeoutExpired as error:
        return 124, "", f"TIMEOUT {error}", time.perf_counter() - t0


def json_cmd(args: list[str], timeout: float = 300.0) -> tuple[object, bytes, float]:
    rc, out, err, elapsed = run([str(GEN), *args], timeout)
    if rc != 0:
        raise RuntimeError(f"{' '.join(args[:2])} failed: {(err or out)[-400:]}")
    return json.loads(out), out.encode(), elapsed


def parse_unfold_log(text: str) -> dict:
    out: dict = {}
    m = re.search(
        r"dzog-gen unfold: biome regions=(\d+) contacts=(\d+) motors=(\d+) source=([0-9a-f]+) observer=([0-9a-f]+) wholeness channels ([0-9a-f]+) biome ([0-9a-f]+) combined ([0-9a-f]+) \(observer (\d+) frames\)",
        text,
    )
    if m:
        out["biome_summary"] = {
            "regions": int(m.group(1)),
            "contacts": int(m.group(2)),
            "motors": int(m.group(3)),
            "source_digest": m.group(4),
            "observer_digest": m.group(5),
            "channel_digest": m.group(6),
            "biome_digest": m.group(7),
            "combined_digest": m.group(8),
            "observer_frames": int(m.group(9)),
        }
    m = re.search(
        r"dzog-gen unfold: observer p-set biome regions=(\d+) contacts=(\d+) motors=(\d+) source=([0-9a-f]+) observer=([0-9a-f]+) \((\d+) observer frames\)",
        text,
    )
    if m:
        out["p_set_biome"] = {
            "regions": int(m.group(1)),
            "contacts": int(m.group(2)),
            "motors": int(m.group(3)),
            "source_digest": m.group(4),
            "observer_digest": m.group(5),
            "observer_frames": int(m.group(6)),
        }
    m = re.search(r"dzog-gen unfold: (\d+) regions \((\d+) observed, (\d+) inferred\)", text)
    if m:
        out["regions"] = {
            "total": int(m.group(1)),
            "observed": int(m.group(2)),
            "inferred": int(m.group(3)),
        }
    return out


def unpack(bundle: Path, target: Path) -> None:
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    rc, out, err, _ = run([str(TOOL), "bundle", "unpack", str(bundle), str(target)], 180)
    if rc != 0:
        raise RuntimeError(f"unpack {bundle}: {(err or out)[-300:]}")


def seed_path(unpacked: Path) -> Path:
    return unpacked / "sections" / "implicate.bin"


def biome_sequence(path: Path, k_lo: int = -32, k_hi: int = 128, swap: bool = False) -> tuple[dict, bytes]:
    args = ["seed", "biome-unfold", str(path), "--from", str(k_lo), "--to", str(k_hi), "--json"]
    if swap:
        args.append("--swap-source")
    data, raw, _ = json_cmd(args, 120)
    assert isinstance(data, dict)
    return data, raw


def make_no_rooms_bundle(bundle: Path, target: Path) -> Path:
    work = target / "unpack"
    unpack(bundle, work)
    manifest = json.loads((work / "manifest.json").read_text())
    roles = {s["name"]: s.get("role", "inferred") for s in manifest.get("sections", [])}
    sections = json.loads((work / "sections.json").read_text()).get("sections", [])
    out = target / "no_rooms.lvl"
    cmd = [str(TOOL), "bundle", "pack", "--manifest", str(work / "manifest.json"), "--out", str(out)]
    for section in sections:
        if section["name"] in ("observed/rooms", "observed/world"):
            continue
        cmd += [
            "--section",
            f"{section['name']}={roles.get(section['name'], 'inferred')}={work / 'sections' / section['file']}",
        ]
    rc, stdout, stderr, _ = run(cmd, 180)
    if rc != 0:
        raise RuntimeError(f"repack no-rooms: {(stderr or stdout)[-300:]}")
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--q2", default="/mnt/storage/opencode/q2_rtx/gen_1280c/q2rtx_1280.lvl")
    parser.add_argument("--wolf", default="/mnt/storage/opencode/wolf_1280c/wolf3d_1280.lvl")
    args = parser.parse_args()
    TMP.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})
        print(f"  [{'ok' if ok else 'FAIL'}] {label}" + (f" — {detail}" if detail else ""), flush=True)

    worlds: dict[str, dict] = {}
    for label, bundle in (("q2_rtx", Path(args.q2)), ("wolf3d", Path(args.wolf))):
        if not bundle.exists():
            check(f"{label}: bundle present", False, str(bundle))
            continue
        unfolded = TMP / f"{label}_unfolded.lvl"
        rc, stdout, stderr, elapsed = unfold_scene(
            GEN, bundle, unfolded, env=os.environ, timeout=300, cwd=ROOT
        )
        (OUT / f"{label}_unfold.log").write_text(stdout + "\n" + stderr)
        parsed = parse_unfold_log(stdout + "\n" + stderr)
        unpacked = TMP / f"{label}_unpacked"
        digest = None
        reports: dict = {}
        if rc == 0 and unfolded.exists():
            unpack(unfolded, unpacked)
            sp = seed_path(unpacked)
            digest = hashlib.sha256(sp.read_bytes()).hexdigest()[:12] if sp.exists() else None
            if sp.exists():
                base, base_bytes = biome_sequence(sp)
                repeat, repeat_bytes = biome_sequence(sp)
                swap, _ = biome_sequence(sp, swap=True)
                reports = {
                    "base": base,
                    "swap": swap,
                    "deterministic": base_bytes == repeat_bytes,
                }
        worlds[label] = {
            "bundle": str(bundle),
            "unfolded": str(unfolded),
            "seconds": round(elapsed, 2),
            "exit": rc,
            "parsed": parsed,
            "seed_sha256_12": digest,
            "reports": reports,
        }
        bs = parsed.get("biome_summary") or {}
        base = reports.get("base") or {}
        check(
            f"{label}: production unfold emits observer-wholeness biome seed",
            rc == 0 and bool(bs) and bs.get("regions", 0) > 0 and bs.get("observer_frames", 0) > 0,
            f"rc={rc} {{regions:{bs.get('regions')}, contacts:{bs.get('contacts')}, motors:{bs.get('motors')}, "
            f"source:{bs.get('source_digest')}, observer:{bs.get('observer_digest')}, frames:{bs.get('observer_frames')}}} "
            f"({elapsed:.1f}s)",
        )
        check(
            f"{label}: seed carries biome regions/contacts and biome-unfold projects them",
            bool(base) and base.get("regions", 0) > 0
            and base.get("regions") == bs.get("regions")
            and base.get("k_lo") == -32 and base.get("k_hi") == 128,
            f"regions={base.get('regions')} distinct={base.get('distinct_regions')} "
            f"transitions={base.get('transitions')} contacts followed/breaks "
            f"{base.get('contact_followed')}/{base.get('contact_breaks')} period={base.get('period')} max_run={base.get('max_run')}",
        )
        check(
            f"{label}: biome-unfold deterministic on repeat",
            bool(reports.get("deterministic")),
            f"seed_sha={digest}",
        )
        base_report = reports.get("base") or {}
        base_seq = base_report.get("sequence") or []
        swap = reports.get("swap") or {}
        sequence_changed = swap.get("sequence") != base_seq
        layout_changed = bool(base_report.get("layout_digest")) and swap.get("layout_digest") != base_report.get("layout_digest")
        # A two-region single-edge contact graph forces the same alternation on
        # any swap; inferred layout jitter must still change. With >=3 regions
        # the projected chamber order itself must change.
        order_changed = sequence_changed or (base_report.get("regions") == 2 and layout_changed)
        check(
            f"{label}: video-swap changes inferred continuation, not observed biome invariants",
            bool(base_seq) and layout_changed and order_changed
            and swap.get("region_materials") == base_report.get("region_materials")
            and swap.get("region_contacts") == base_report.get("region_contacts"),
            f"seq_changed={sequence_changed} layout_changed={layout_changed} "
            f"layout {str(base_report.get('layout_digest'))[:12]}->{str(swap.get('layout_digest'))[:12]} "
            f"base {base_seq[:8]}... swap {swap.get('sequence', [])[:8]}...",
        )
        contacts_ok = bool(base) and base.get("contact_breaks") == 0 and base.get("contact_followed", 0) > 0
        if base.get("regions", 0) >= 3:
            order_ok = (
                contacts_ok
                and base.get("period") is None
                and base.get("distinct_regions", 0) == base.get("regions")
            )
            grammar_note = "aperiodic, all source regions visited over held-out bays"
        else:
            # A two-region observed contact graph is a single edge; alternating
            # is the exact contact walk, not a generic periodic grammar.
            order_ok = contacts_ok and base.get("distinct_regions") == base.get("regions")
            grammar_note = "two-region single-edge contact walk (exact graph order)"
        check(
            f"{label}: held-out continuation follows source contact order ({grammar_note})",
            order_ok and base.get("transitions", 0) > 0,
            f"regions={base.get('regions')} distinct={base.get('distinct_regions')} "
            f"followed={base.get('contact_followed')} breaks={base.get('contact_breaks')} "
            f"period={base.get('period')} max_run={base.get('max_run')}",
        )

    q2 = worlds.get("q2_rtx", {})
    wolf = worlds.get("wolf3d", {})
    q2_bs = (q2.get("parsed") or {}).get("biome_summary") or {}
    wolf_bs = (wolf.get("parsed") or {}).get("biome_summary") or {}
    q2_base = (q2.get("reports") or {}).get("base") or {}
    wolf_base = (wolf.get("reports") or {}).get("base") or {}
    check(
        "different sources produce different biome seed summaries and region invariants",
        bool(q2_bs) and bool(wolf_bs)
        and q2_bs.get("source_digest") != wolf_bs.get("source_digest")
        and q2_bs.get("observer_digest") != wolf_bs.get("observer_digest")
        and (q2_bs.get("regions"), q2_bs.get("contacts")) != (wolf_bs.get("regions"), wolf_bs.get("contacts"))
        and q2_base.get("region_materials") != wolf_base.get("region_materials")
        and q2_base.get("sequence") != wolf_base.get("sequence"),
        f"Q2 {q2_bs.get('regions')}/{q2_bs.get('contacts')} source {q2_bs.get('source_digest')} observer {q2_bs.get('observer_digest')} "
        f"vs Wolf {wolf_bs.get('regions')}/{wolf_bs.get('contacts')} source {wolf_bs.get('source_digest')} observer {wolf_bs.get('observer_digest')}",
    )

    # Static-clip control: capture control has motion rank 0 and the wholeness
    # static-clip Rust control keeps zero motion with a valid biome.
    try:
        controls, _, _ = json_cmd(["seed", "capture-controls", "--json"], 120)
        by_label = {row.get("label"): row for row in controls if isinstance(row, dict)}
        static_model = (by_label.get("control_static_clip") or {}).get("model") or {}
        box_model = (by_label.get("synthetic_3d_perspective_box") or {}).get("model") or {}
        static_ok = static_model.get("motion_rank") == 0 and box_model.get("motion_rank", 0) >= 2
        static_detail = f"static motion_rank={static_model.get('motion_rank')} box={box_model.get('motion_rank')}"
    except Exception as error:  # noqa: BLE001
        static_ok = False
        static_detail = str(error)
    test_rc, test_out, test_err, _ = run(
        [
            "cargo", "test", "-q", "--profile", "fast", "-p", "rheo-dzog", "--lib",
            "wholeness::tests::static_clip_control_has_zero_motion_but_valid_biome",
        ],
        180,
    )
    static_test_ok = test_rc == 0 and "1 passed" in (test_out + test_err)
    check(
        "static-clip control: zero motion ranks and valid static biome",
        static_ok and static_test_ok,
        f"{static_detail}; rust_static_biome_test={'pass' if static_test_ok else 'FAIL'}",
    )

    # Raw observer-record p-set fallback: remove observed/world and its
    # diagnostic observed/rooms projection from the Wolf bundle and unfold;
    # production must extract the biome from the observer record + observed
    # p-set atoms (no room/world heuristic input).
    try:
        fallback_dir = TMP / "observer_p_set_fallback"
        fallback_dir.mkdir(parents=True, exist_ok=True)
        no_rooms = make_no_rooms_bundle(Path(args.wolf), fallback_dir)
        out_bundle = fallback_dir / "no_rooms_unfolded.lvl"
        rc, stdout, stderr, elapsed = unfold_scene(
            GEN, no_rooms, out_bundle, env=os.environ, timeout=300, cwd=ROOT
        )
        (OUT / "observer_p_set_fallback.log").write_text(stdout + "\n" + stderr)
        parsed = parse_unfold_log(stdout + "\n" + stderr)
        unpacked = fallback_dir / "unpacked"
        fallback_seq = {}
        if rc == 0 and out_bundle.exists():
            unpack(out_bundle, unpacked)
            sp = seed_path(unpacked)
            if sp.exists():
                fallback_seq, _ = biome_sequence(sp, -16, 64)
        psb = parsed.get("p_set_biome") or {}
        fallback_ok = (
            rc == 0
            and bool(psb)
            and psb.get("regions", 0) > 0
            and psb.get("observer_frames", 0) > 0
            and fallback_seq.get("regions") == psb.get("regions")
            and fallback_seq.get("contact_breaks") == 0
        )
        check(
            "raw observer-record p-set extraction replaces observed-room fallback (no observed/world or observed/rooms section)",
            fallback_ok,
            f"rc={rc} regions={psb.get('regions')} contacts={psb.get('contacts')} "
            f"observer_frames={psb.get('observer_frames')} sequence_regions={fallback_seq.get('regions')} "
            f"breaks={fallback_seq.get('contact_breaks')} ({elapsed:.1f}s)",
        )
    except Exception as error:  # noqa: BLE001
        check(
            "raw observer-record p-set extraction replaces observed-room fallback (no observed/world or observed/rooms section)",
            False,
            str(error),
        )

    report = {
        "schema": "biome-unfold-gate/1",
        "harness": "scripts/biome_unfold_gate.py",
        "worlds": worlds,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# C3/C5 biome seed + biome-unfold gate", "",
        f"- checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**",
    ]
    for label, w in worlds.items():
        b = ((w.get("reports") or {}).get("base")) or {}
        bs = (w.get("parsed") or {}).get("biome_summary") or {}
        lines.append(
            f"- **{label}**: biome {bs.get('regions')} regions/{bs.get('contacts')} contacts/{bs.get('motors')} motors, "
            f"source {bs.get('source_digest')}, observer {bs.get('observer_digest')}; "
            f"held-out bays -32..128: distinct {b.get('distinct_regions')}, contacts followed/breaks "
            f"{b.get('contact_followed')}/{b.get('contact_breaks')}, period {b.get('period')}, max_run {b.get('max_run')}"
        )
    lines += ["", "## Checks", ""]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(f"report: {OUT / 'report.json'}")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""X5 spatial-place biome observer gate (Q2, Wolf3D, Raptor 2D; film fixtures
are recorded as absent rather than silently passed)."""
from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
OUT = Path("/mnt/storage/opencode/truth_closure/x5_biome_place.json")
TMP = Path("/tmp/opencode/x5_gate")
WORLDS = [
    ("q2_rtx", str(ROOT / "out" / "1391_q2_x67e_identity_6s.mp4")),
    ("wolf3d", str(ROOT / "out" / "1392_wolf_x67e_identity_6s.mp4")),
    ("raptor_2d_f6", "/mnt/storage/opencode/world_build/raptor_2d_f6/clip_6s.mp4"),
]
FILM_CANDIDATES = [
    "/mnt/storage/opencode/world_build/film_f6/clip_6s.mp4",
    "/mnt/storage/opencode/filmrun_sfm/clip_6s.mp4",
    "/mnt/storage/opencode/h5_sfm/clip_6s.mp4",
]


def main() -> int:
    TMP.mkdir(parents=True, exist_ok=True)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    checks: list[dict] = []

    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    started = time.perf_counter()
    cargo = subprocess.run(
        ["cargo", "test", "--profile", "fast", "-p", "rheo-dzog", "--lib", "observed_level::tests"],
        cwd=ROOT, capture_output=True, text=True, timeout=300,
    )
    test_sec = time.perf_counter() - started
    result_line = next((l for l in cargo.stdout.splitlines() if l.startswith("test result:")), "")
    passed_match = re.search(r"(\d+) passed", result_line)
    observed_passed = int(passed_match.group(1)) if passed_match else 0
    check(
        "observed_level spatial-place/palette/observer tests pass",
        cargo.returncode == 0
        and observed_passed >= 24
        and "spatial_places_are_pose_driven_not_palette_driven" in cargo.stdout
        and "dark_colored_rooms_stay_distinct_in_lifted_extraction" in cargo.stdout
        and "observer_masks_become_separate_attached_or_free_processes" in cargo.stdout,
        f"{result_line} ({test_sec:.2f}s)",
    )

    source = (ROOT / "crates/rheo-dzog/src/observed_level.rs").read_text()
    check(
        "palette histogram/k-means clustering path removed; structural place path present",
        "coarse_feature" not in source
        and "kmeans_room_clusters" not in source
        and "ROOM_CLUSTER_" not in source
        and "structural_place_groups" in source
        and "PLACE_STRUCTURE_TOLERANCE" in source,
        "structural_place_groups / pose spatial_place_assignment",
    )
    gen_source = (ROOT / "crates/dzog-play/src/bin/dzog_gen.rs").read_text()
    check(
        "single unified observer stream when pose/depth evidence exists",
        "unified observer pass" in gen_source
        and "observe_world_with_observer_config(\n            &frames,\n            &masks,\n            &views," in gen_source,
        "dzog-gen evidence-frame observer pass",
    )

    worlds = {}
    for name, clip in WORLDS:
        clip_path = Path(clip)
        if not clip_path.exists():
            check(f"{name}: clip exists", False, clip)
            continue
        outputs = []
        secs = []
        rooms = mats = 0
        for run in range(2):
            out_bin = TMP / f"{name}_{run}.bin"
            t0 = time.perf_counter()
            proc = subprocess.run(
                [str(GEN), "--observe-rooms", str(clip_path), str(out_bin)],
                cwd=ROOT, capture_output=True, text=True, timeout=300,
            )
            secs.append(time.perf_counter() - t0)
            m = re.search(r"observe-rooms: (\d+) room themes, (\d+) materials", proc.stdout)
            if proc.returncode != 0 or not m or not out_bin.exists():
                check(f"{name}: observe-rooms succeeds", False, (proc.stderr or proc.stdout)[-300:])
                break
            rooms, mats = int(m.group(1)), int(m.group(2))
            outputs.append(hashlib.sha256(out_bin.read_bytes()).hexdigest())
        if len(outputs) == 2:
            worlds[name] = {
                "rooms": rooms,
                "materials": mats,
                "seconds": [round(s, 3) for s in secs],
                "digest": outputs[0],
                "deterministic": outputs[0] == outputs[1],
            }
            check(
                f"{name}: spatial place richness (rooms >= 2, materials >= rooms) and deterministic",
                rooms >= 2 and mats >= rooms and outputs[0] == outputs[1],
                f"rooms={rooms} materials={mats} seconds={[round(s,3) for s in secs]} deterministic={outputs[0]==outputs[1]}",
            )

    film = next((p for p in FILM_CANDIDATES if Path(p).exists()), None)
    if film is not None:
        check("film fixture available for X5 film branch", True, film)
    else:
        # Missing capture is a named data requirement, not a silent pass and
        # not an engine failure: all available-fixture checks must still pass.
        pass
    material_dedup_ok = all(
        w["materials"] <= 6 * w["rooms"] for w in worlds.values()
    )
    check(
        "cross-place material p-sets are deduplicated within the measured budget",
        material_dedup_ok,
        f"materials/rooms={ {k: (v['materials'], v['rooms']) for k, v in worlds.items()} }",
    )

    passed = all(c["ok"] for c in checks)
    report = {
        "schema": "rheo-x5-biome-place-gate/1",
        "pass": passed,
        "checks": checks,
        "worlds": worlds,
        "film_fixture": film,
        "film_status": "present" if film else "data-requirement",
        "film_requirement": None if film else "no film clip under /mnt/storage/opencode",
        "timing_seconds": {"cargo_tests": round(test_sec, 3)},
    }
    OUT.write_text(json.dumps(report, indent=2) + "\n")
    print(f"X5 biome place gate: {sum(c['ok'] for c in checks)}/{len(checks)} checks, pass={passed}")
    for c in checks:
        print(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} -- {c['detail']}")
    print(f"report: {OUT}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())

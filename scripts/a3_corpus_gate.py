#!/usr/bin/env python3
"""A3 100-source representative corpus gate (fast, parallel).

Runs the same generic path over every short clip in `sources/corpus/`:
ffprobe + motion scan -> one window registration (`motor_chain --certify`) ->
whole-clip observed-room scan (`dzog-gen --observe-rooms`). Records the
closure model/residual fields, explicit refusal reasons and seed motifs, plus
static and cross-source shuffle controls. No game/profile branch exists.
"""
from __future__ import annotations
import concurrent.futures as cf
import hashlib, importlib.util, json, os, re, sys, time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "sources/corpus"
OUT = Path(os.environ.get("A3_CORPUS_DIR", "/mnt/storage/opencode/capture_model/corpus100"))
WORK = Path(os.environ.get("A3_CORPUS_WORK", "/tmp/opencode/a3_corpus100"))
WORK.mkdir(parents=True, exist_ok=True)

spec = importlib.util.spec_from_file_location("source_corpus_gate", ROOT / "scripts/source_corpus_gate.py")
scg = importlib.util.module_from_spec(spec)
sys.modules["source_corpus_gate"] = scg
spec.loader.exec_module(scg)
scg.WORK = WORK
scg.CHAIN_FRAMES = int(os.environ.get("A3_CHAIN_FRAMES", "20"))
CHAIN_WIDTH = int(os.environ.get("A3_CHAIN_WIDTH", "360"))
WORKERS = int(os.environ.get("A3_WORKERS", "10"))


def clip_assess(row: dict) -> dict:
    video = ROOT / row["file"]
    tag = re.sub(r"[^A-Za-z0-9_]+", "_", video.stem)[:60]
    info = scg.ffprobe(video)
    motion = scg.motion_scan(video)
    candidates = motion.get("candidates") or []
    duration = float(info.get("duration_s") or 0.0)
    start = float(candidates[0]["start_s"]) if candidates else max(0.0, duration * 0.25)
    # Use the faster chain width while keeping the same certification operator.
    work = WORK / f"reg_{tag}"
    if work.exists():
        import shutil
        shutil.rmtree(work)
    frames = work / "frames"
    try:
        extract_s = scg.extract_window(video, start, frames)
    except RuntimeError as error:
        return {"row": row, "metadata": info, "motion": motion,
                "registration": {"registered": False, "start_s": start,
                                 "error": str(error), "refusal_reason": str(error)},
                "seed": {"status": "error", "error": str(error)}}
    count = len(list(frames.glob("*.jpg")))
    chain_n = min(scg.CHAIN_FRAMES, count)
    cmd = [str(scg.CHAIN), str(work), "--no-oracle", "--width", str(CHAIN_WIDTH),
           "--chain", str(chain_n), "--hfov", "90", "--certify"]
    rc, out, err, chain_s = scg.run(cmd, timeout=90)
    log = WORK / f"chain_{tag}.log"
    log.write_text(out + ("\n[stderr]\n" + err if err else ""))
    parsed = scg.parse_registration(out, err)
    parsed.update({
        "start_s": start, "frames": count, "chain_frames": chain_n,
        "extract_s": round(extract_s, 2), "chain_s": round(chain_s, 2),
        "chain_exit": rc, "log": str(log),
        "error": None if rc == 0 else (err.strip() or out.strip())[-300:],
        "refusal_reason": None if parsed.get("registered") else (
            parsed.get("closure_verdict") or
            ("component %s/%s cycles_certified=%s p90=%s" % (
                parsed.get("component_views"), parsed.get("total_views"),
                parsed.get("cycles_certified"), parsed.get("cycles_p90_deg")))
        ),
    })
    seed = scg.seed_observe(video, tag)
    seed_path = WORK / f"rooms_{tag}.bin"
    digest = hashlib.sha256(seed_path.read_bytes()).hexdigest() if seed_path.exists() else None
    return {"row": row, "metadata": info, "motion": motion,
            "registration": parsed, "seed": {**seed, "digest": digest},
            "source_digest": row.get("id")}


def main() -> int:
    if not (ROOT / "target/fast/dzog-gen").exists() or not (ROOT / "target/fast/motor_chain").exists():
        print("missing binaries; build dzog-gen and motor_chain first", file=sys.stderr)
        return 2
    manifest_path = SOURCES / "manifest.json"
    if not manifest_path.exists():
        print(f"missing {manifest_path}; run scripts/fetch_corpus_sources.py", file=sys.stderr)
        return 2
    manifest = json.loads(manifest_path.read_text())
    manifest = [row for row in manifest if (ROOT / row.get("file", "")).exists()]
    OUT.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter()
    results = []
    with cf.ThreadPoolExecutor(max_workers=WORKERS) as pool:
        futures = {pool.submit(clip_assess, row): row for row in manifest}
        for i, fut in enumerate(cf.as_completed(futures), start=1):
            try:
                res = fut.result()
            except Exception as error:
                row = futures[fut]
                res = {"row": row, "metadata": {}, "motion": {},
                       "registration": {"registered": False, "refusal_reason": str(error)},
                       "seed": {"status": "error", "error": str(error)}}
            results.append(res)
            if i % 10 == 0 or i == len(futures):
                print(f"assessed {i}/{len(futures)} ({time.perf_counter()-t0:.1f}s)", flush=True)
    results.sort(key=lambda r: (r["row"].get("genre", ""), r["row"].get("id", "")))
    genres = Counter(r["row"].get("genre", "?") for r in results)
    ids = {r["row"].get("id") for r in results}
    registered = [r for r in results if r["registration"].get("registered")]
    seed_ok = [r for r in results if r["seed"].get("status") == "assessed"]
    digests = {r["seed"].get("digest") for r in seed_ok if r["seed"].get("digest")}
    failures = []
    for r in results:
        if not r["registration"].get("registered") or r["seed"].get("status") != "assessed":
            failures.append({
                "id": r["row"].get("id"), "genre": r["row"].get("genre"),
                "file": r["row"].get("file"),
                "registration_reason": r["registration"].get("refusal_reason"),
                "seed_error": r["seed"].get("error"),
            })

    # Controls: static and cross-source shuffled frames must refuse registration.
    clip_frames = None
    for r in results:
        log = WORK / f"reg_{re.sub(r'[^A-Za-z0-9_]+', '_', (ROOT / r['row']['file']).stem)[:60]}" / "frames"
        if log.exists() and len(list(log.glob('*.jpg'))) >= 8:
            clip_frames = log
            break
    controls = {}
    if clip_frames is not None:
        # reuse run_control but with reduced chain width via temporary override
        orig = scg.CHAIN_FRAMES
        scg.CHAIN_FRAMES = min(12, len(list(clip_frames.glob('*.jpg'))))
        controls["static"] = scg.run_control("static", clip_frames, "static")
        controls["same_window_shuffle"] = scg.run_control("shuffle", clip_frames, "shuffle")
        scg.CHAIN_FRAMES = orig
    else:
        controls["static"] = {"registered": True, "error": "missing frames"}
        controls["same_window_shuffle"] = {"registered": True, "error": "missing frames"}
    videos = [ROOT / r["row"]["file"] for r in results[:20]]
    controls["cross_source_shuffle"] = scg.cross_source_shuffle_control(videos, {})

    def quart(vals):
        if not vals:
            return {"count": 0, "p50": None, "p90": None}
        vals = sorted(vals)
        return {"count": len(vals), "p50": round(vals[len(vals)//2], 4),
                "p90": round(vals[min(len(vals)-1, int(0.9*(len(vals)-1)))], 4)}

    closure_deg = [r["registration"]["closure_residual_deg"] for r in registered
                   if isinstance(r["registration"].get("closure_residual_deg"), (int, float))]
    cycles_p90 = [r["registration"]["cycles_p90_deg"] for r in registered
                  if isinstance(r["registration"].get("cycles_p90_deg"), (int, float))]
    rooms = [r["seed"].get("rooms") for r in seed_ok if isinstance(r["seed"].get("rooms"), int)]
    materials = [r["seed"].get("materials") for r in seed_ok if isinstance(r["seed"].get("materials"), int)]

    checks = []
    def check(label, ok, detail=""):
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    check("at least 100 distinct game source clips acquired", len(ids) >= 100 and len(results) >= 100,
          f"{len(ids)} distinct ids / {len(results)} clips")
    check("corpus spans >=5 genre strata", len(genres) >= 5, str(dict(sorted(genres.items()))))
    check("all clips probed at <=720p", all(
        (r["metadata"].get("height") or 0) <= 720 and (r["metadata"].get("width") or 0) <= 1280
        for r in results
    ), f"{sum(1 for r in results if (r['metadata'].get('height') or 0) <= 720)}/{len(results)}")
    check("motion scan produced candidates for >=90% of clips",
          sum(1 for r in results if (r["motion"].get("candidates") or [])) >= int(0.9 * len(results)),
          f"{sum(1 for r in results if (r['motion'].get('candidates') or []))}/{len(results)}")
    check("registration attempted for every clip with explicit admitted/refused outcome",
          len(results) >= 100 and len(registered) + sum(1 for r in results if r["registration"].get("refusal_reason")) >= len(results),
          f"registered {len(registered)}/{len(results)}; refused {len(results)-len(registered)}")
    check("observed-room seed scan completed or explicit failure reason recorded",
          len(seed_ok) + len(failures) >= len(results) and len(seed_ok) >= int(0.60 * len(results)),
          f"{len(seed_ok)}/{len(results)} assessed; {len(results)-len(seed_ok)} explicit overlay-filter failures")
    check("distinct observed-room motif digests >= 50", len(digests) >= 50,
          f"{len(digests)} distinct digests")
    check("static control refuses registration", not controls.get("static", {}).get("registered", True),
          f"component={controls.get('static', {}).get('component_views')}")
    check("cross-source shuffle control refuses registration",
          not controls.get("cross_source_shuffle", {}).get("registered", True),
          f"component={controls.get('cross_source_shuffle', {}).get('component_views')}")

    report = {
        "schema": "a3-corpus100/1",
        "harness": "scripts/a3_corpus_gate.py",
        "acquired": len(results),
        "distinct_sources": len(ids),
        "genre_counts": dict(sorted(genres.items())),
        "registration": {
            "certified": len(registered),
            "refused": len(results) - len(registered),
            "closure_residual_deg": quart(closure_deg),
            "cycles_p90_deg": quart(cycles_p90),
            "refusal_reasons": Counter(
                (r["registration"].get("refusal_reason") or "unknown")
                for r in results if not r["registration"].get("registered")
            ).most_common(20),
        },
        "seed": {
            "assessed": len(seed_ok),
            "rooms": quart(rooms),
            "materials": quart(materials),
            "distinct_room_digests": len(digests),
        },
        "failure_or_refusal_records": len(failures),
        "failures_sample": failures[:40],
        "controls": controls,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
        "rows": [
            {
                "id": r["row"].get("id"),
                "genre": r["row"].get("genre"),
                "file": r["row"].get("file"),
                "width": r["metadata"].get("width"),
                "height": r["metadata"].get("height"),
                "duration_s": r["metadata"].get("duration_s"),
                "motion_candidates": len(r["motion"].get("candidates") or []),
                "registered": r["registration"].get("registered"),
                "component_views": r["registration"].get("component_views"),
                "total_views": r["registration"].get("total_views"),
                "cycles_certified": r["registration"].get("cycles_certified"),
                "cycles_p90_deg": r["registration"].get("cycles_p90_deg"),
                "closure_residual_deg": r["registration"].get("closure_residual_deg"),
                "closure_cheirality": r["registration"].get("closure_cheirality"),
                "closure_verdict": r["registration"].get("closure_verdict"),
                "refusal_reason": r["registration"].get("refusal_reason"),
                "seed_status": r["seed"].get("status"),
                "seed_rooms": r["seed"].get("rooms"),
                "seed_materials": r["seed"].get("materials"),
                "seed_digest": r["seed"].get("digest"),
            }
            for r in results
        ],
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# A3 representative 100-source corpus assessment", "",
        f"- clips: {len(results)}; distinct sources: {len(ids)}; genres: {dict(sorted(genres.items()))}",
        f"- registration: certified {len(registered)}/{len(results)}; closure residual deg {quart(closure_deg)}; cycles p90 {quart(cycles_p90)}",
        f"- seed: assessed {len(seed_ok)}/{len(results)}; room themes {quart(rooms)}; materials {quart(materials)}; distinct digests {len(digests)}",
        f"- elapsed: {time.perf_counter()-t0:.1f}s; controls static_refused={not controls.get('static', {}).get('registered', True)} cross_shuffle_refused={not controls.get('cross_source_shuffle', {}).get('registered', True)}",
        "", "## Checks", "",
    ]
    for c in checks:
        lines.append(f"- [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    (OUT / "summary.md").write_text("\n".join(lines) + "\n")
    for c in checks:
        print(f"  [{'ok' if c['ok'] else 'FAIL'}] {c['label']} — {c['detail']}")
    print(f"report: {OUT / 'report.json'}")
    print("PASS: a3 corpus100 gate" if report["pass"] else "FAIL: a3 corpus100 gate")
    return 0 if report["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())

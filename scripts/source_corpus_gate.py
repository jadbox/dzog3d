#!/usr/bin/env python3
"""A3 source-corpus assessment: cost, registration and seed observability.

Runs one generic harness over every gameplay source under `sources/` (no
game/profile branch): motion scan -> candidate windows -> native motor-chain
registration -> whole-video observed-room seed scan, plus static and shuffled
frame controls. Writes `report.json` + `summary.md` under
/mnt/storage/opencode/capture_model/source_corpus/.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "sources"
GEN = ROOT / "target/fast/dzog-gen"
CHAIN = ROOT / "target/fast/motor_chain"
OUT = Path(os.environ.get("SOURCE_CORPUS_DIR", "/mnt/storage/opencode/capture_model/source_corpus"))
WORK = Path(os.environ.get("SOURCE_CORPUS_WORK", "/tmp/opencode/source_corpus"))
WINDOW_S = 3.5
CHAIN_FRAMES = 20
MAX_CANDIDATES = 6
MAX_ATTEMPTS = 12
OFFSETS = [0.0, -2.5, -1.0, -1.5, -2.0, -0.5, 0.5]


def run(cmd: list[str], timeout: float = 300.0) -> tuple[int, str, str, float]:
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=ROOT)
        return proc.returncode, proc.stdout, proc.stderr, time.perf_counter() - t0
    except subprocess.TimeoutExpired as error:
        out = (error.stdout or "") if isinstance(error.stdout, str) else ""
        err = (error.stderr or "") if isinstance(error.stderr, str) else ""
        return 124, out, err + "\nTIMEOUT", time.perf_counter() - t0


def ffprobe(path: Path) -> dict:
    cmd = [
        "ffprobe", "-v", "error", "-select_streams", "v:0",
        "-show_entries", "stream=codec_name,width,height,r_frame_rate,nb_frames:format=duration,size",
        "-of", "json", str(path),
    ]
    rc, out, _, _ = run(cmd, 60)
    if rc != 0:
        return {"error": out.strip() or "ffprobe failed"}
    data = json.loads(out)
    stream = (data.get("streams") or [{}])[0]
    fmt = data.get("format", {})
    return {
        "codec": stream.get("codec_name"),
        "width": int(stream.get("width") or 0),
        "height": int(stream.get("height") or 0),
        "fps": stream.get("r_frame_rate"),
        "frames": int(stream.get("nb_frames") or 0),
        "duration_s": float(fmt.get("duration") or 0),
        "size_bytes": int(fmt.get("size") or path.stat().st_size),
    }


def motion_scan(path: Path, fps: float = 1.0, width: int = 160, height: int = 90) -> dict:
    cmd = [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-i", str(path),
        "-vf", f"fps={fps},scale={width}:{height}", "-f", "rawvideo", "-pix_fmt", "gray", "-",
    ]
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, timeout=300, cwd=ROOT)
    scan_s = time.perf_counter() - t0
    if proc.returncode != 0:
        return {"error": proc.stderr.decode(errors="replace")[-300:], "scan_s": scan_s}
    raw = np.frombuffer(proc.stdout, dtype=np.uint8)
    n = len(raw) // (width * height)
    frames = raw[: n * width * height].reshape(n, height, width).astype(np.float32)
    if n < 3:
        return {"error": "fewer than 3 decoded frames", "scan_s": scan_s}
    body = frames[:, : int(height * 0.75), :]
    luma = frames.mean(axis=(1, 2))
    diffs = np.abs(body[1:] - body[:-1]).mean(axis=(1, 2))
    win = int(round(WINDOW_S * fps))
    candidates = []
    for start in range(0, max(0, len(diffs) - win + 1)):
        d = diffs[start:start + win]
        l = float(luma[start:start + win + 1].mean())
        if l < 6.0 or l > 245.0:
            continue
        med = float(np.median(d))
        if med < 0.25:
            continue
        mx = float(np.max(d))
        sustained = med if mx <= med * 5.0 + 4.0 else med * 0.35
        candidates.append({
            "start_s": start / fps,
            "median_diff": round(med, 3),
            "max_diff": round(mx, 3),
            "luma": round(l, 2),
            "score": round(sustained, 3),
        })
    candidates.sort(key=lambda row: (-row["score"], row["start_s"]))
    chosen: list[dict] = []
    for row in candidates:
        if all(abs(row["start_s"] - other["start_s"]) >= 8.0 for other in chosen):
            chosen.append(row)
        if len(chosen) >= MAX_CANDIDATES:
            break
    return {
        "scan_fps": fps,
        "frames": n,
        "scan_s": round(scan_s, 2),
        "luma_mean": round(float(luma.mean()), 2),
        "diff_median": round(float(np.median(diffs)), 3),
        "diff_p90": round(float(np.percentile(diffs, 90)), 3),
        "candidates": chosen,
    }


def parse_registration(stdout: str, stderr: str) -> dict:
    text = stdout + "\n" + stderr
    out: dict = {
        "registered": False,
        "component_views": 0,
        "total_views": 0,
        "component_range": None,
        "cycles_median_deg": None,
        "cycles_p90_deg": None,
        "cycles_certified": False,
        "closure_residual_deg": None,
        "closure_support": None,
        "closure_cheirality": None,
        "closure_admitted": False,
        "closure_verdict": None,
    }
    m = re.search(r"largest supported component (\d+) of (\d+) views(?: \((\d+)\.\.(\d+)\))?", text)
    if m:
        out["component_views"] = int(m.group(1))
        out["total_views"] = int(m.group(2))
        if m.group(3) is not None:
            out["component_range"] = [int(m.group(3)), int(m.group(4))]
    cycles = list(re.finditer(
        r"(?:component )?cycle certification: (\d+) triangles, median ([0-9.]+) deg, p90 ([0-9.]+) deg -> (\w+)",
        text,
    ))
    if cycles:
        cyc = cycles[-1]
        out["cycles_median_deg"] = float(cyc.group(2))
        out["cycles_p90_deg"] = float(cyc.group(3))
        out["cycles_certified"] = cyc.group(4) == "CERTIFIED"
    elif "cycle certification: fewer than 3" in text:
        out["cycles_certified"] = False
    m = re.search(
        r"closure \(direct [^)]*\): ([0-9.]+) deg, support (\d+)/(\d+) cheirality ([0-9.]+) admitted (\w+) -> ([^\n]+)",
        text,
    )
    if m:
        out["closure_residual_deg"] = float(m.group(1))
        out["closure_support"] = [int(m.group(2)), int(m.group(3))]
        out["closure_cheirality"] = float(m.group(4))
        out["closure_admitted"] = m.group(5) == "true"
        out["closure_verdict"] = m.group(6).strip()
    out["registered"] = bool(
        out["component_views"] >= 16
        and out["cycles_certified"]
        and (out["cycles_p90_deg"] is not None and out["cycles_p90_deg"] <= 3.0)
        and (out["closure_cheirality"] is not None and out["closure_cheirality"] >= 0.60)
    )
    return out


def extract_window(video: Path, start: float, frames_dir: Path) -> float:
    if frames_dir.exists():
        shutil.rmtree(frames_dir)
    frames_dir.mkdir(parents=True, exist_ok=True)
    cmd = [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
        "-ss", f"{start:.3f}", "-t", f"{WINDOW_S:.3f}", "-i", str(video),
        "-vf", "fps=6,scale=480:270", "-q:v", "2", str(frames_dir / "%04d.jpg"),
    ]
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=120, cwd=ROOT)
    elapsed = time.perf_counter() - t0
    if proc.returncode != 0:
        raise RuntimeError(f"frame extract failed: {proc.stderr[-300:]}")
    return elapsed


def registration_attempt(video: Path, start: float, tag: str) -> dict:
    work = WORK / f"reg_{tag}"
    if work.exists():
        shutil.rmtree(work)
    frames = work / "frames"
    try:
        extract_s = extract_window(video, start, frames)
    except RuntimeError as error:
        return {"start_s": start, "error": str(error), "registered": False}
    count = len(list(frames.glob("*.jpg")))
    if count < 3:
        return {"start_s": start, "error": f"only {count} frames", "registered": False}
    chain_n = min(CHAIN_FRAMES, count)
    cmd = [
        str(CHAIN), str(work), "--no-oracle", "--width", "480",
        "--chain", str(chain_n), "--hfov", "90", "--certify",
    ]
    rc, out, err, chain_s = run(cmd, timeout=180)
    log = WORK / f"chain_{tag}.log"
    log.write_text(out + ("\n[stderr]\n" + err if err else ""))
    parsed = parse_registration(out, err)
    parsed.update({
        "start_s": start,
        "frames": count,
        "chain_frames": chain_n,
        "extract_s": round(extract_s, 2),
        "chain_s": round(chain_s, 2),
        "chain_exit": rc,
        "log": str(log),
        "error": None if rc == 0 else (err.strip() or out.strip())[-300:],
    })
    return parsed


def seed_observe(video: Path, tag: str) -> dict:
    out_path = WORK / f"rooms_{tag}.bin"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    t0 = time.perf_counter()
    rc, out, err, elapsed = run(
        [str(GEN), "--observe-rooms", str(video), str(out_path)], timeout=600
    )
    text = out + "\n" + err
    m = re.search(r"observe-rooms: (\d+) room themes, (\d+) materials", text)
    return {
        "status": "assessed" if rc == 0 and m else "error",
        "rooms": int(m.group(1)) if m else None,
        "materials": int(m.group(2)) if m else None,
        "seconds": round(elapsed, 2),
        "bytes": out_path.stat().st_size if out_path.exists() else 0,
        "exit": rc,
        "error": None if rc == 0 and m else text.strip()[-300:],
        "log_seconds": round(time.perf_counter() - t0, 2),
    }


def run_control(kind: str, frame_source: Path, tag: str) -> dict:
    work = WORK / f"control_{kind}"
    if work.exists():
        shutil.rmtree(work)
    frames = work / "frames"
    frames.mkdir(parents=True)
    srcs = sorted(frame_source.glob("*.jpg"))
    if not srcs:
        return {"kind": kind, "registered": False, "error": "no source frames"}
    order = list(range(len(srcs)))
    if kind == "shuffle":
        rng = np.random.default_rng(20261216)
        rng.shuffle(order)
        order = order[: min(CHAIN_FRAMES, len(order))]
    else:
        order = [0] * min(CHAIN_FRAMES, len(order))
    for i, idx in enumerate(order, start=1):
        shutil.copyfile(srcs[idx], frames / f"{i:04d}.jpg")
    rc, out, err, chain_s = run(
        [str(CHAIN), str(work), "--no-oracle", "--width", "480",
         "--chain", str(len(order)), "--hfov", "90", "--certify"], timeout=120
    )
    parsed = parse_registration(out, err)
    parsed.update({"kind": kind, "chain_s": round(chain_s, 2), "exit": rc,
                   "error": None if rc == 0 else (err or out)[-200:]})
    (WORK / f"control_{kind}.log").write_text(out + "\n" + err)
    return parsed


def cross_source_shuffle_control(videos: list[Path], motions: dict[str, dict]) -> dict:
    work = WORK / "control_cross_source_shuffle"
    if work.exists():
        shutil.rmtree(work)
    frames = work / "frames"
    frames.mkdir(parents=True)
    entries: list[Path] = []
    rng = np.random.default_rng(20261216)
    for video in videos:
        info = ffprobe(video)
        duration = float(info.get("duration_s") or 1.0)
        for fraction in (0.1, 0.3, 0.5, 0.7, 0.9):
            start = max(0.0, duration * fraction)
            out = WORK / f"_f_{video.stem}_{int(start)}.jpg"
            rc, _, _, _ = run([
                "ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-ss", f"{start:.3f}",
                "-i", str(video), "-frames:v", "1", "-vf", "scale=480:270", "-q:v", "2", str(out),
            ], timeout=60)
            if rc == 0 and out.exists():
                entries.append(out)
    if not entries:
        return {"kind": "cross_source_shuffle", "registered": False, "error": "no frames"}
    rng.shuffle(entries)
    for i, path in enumerate(entries[:CHAIN_FRAMES], start=1):
        shutil.copyfile(path, frames / f"{i:04d}.jpg")
    count = len(list(frames.glob("*.jpg")))
    rc, out, err, chain_s = run(
        [str(CHAIN), str(work), "--no-oracle", "--width", "480",
         "--chain", str(min(CHAIN_FRAMES, count)), "--hfov", "90", "--certify"], timeout=180
    )
    parsed = parse_registration(out, err)
    parsed.update({"kind": "cross_source_shuffle", "chain_s": round(chain_s, 2), "exit": rc,
                   "frames": count, "error": None if rc == 0 else (err or out)[-200:]})
    (WORK / "control_cross_source_shuffle.log").write_text(out + "\n" + err)
    return parsed


def main() -> int:
    WORK.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    manifest = []
    manifest_path = SOURCES / "manifest.json"
    if manifest_path.exists():
        manifest = json.loads(manifest_path.read_text())
    meta = {Path(row.get("file", "")).name: row for row in manifest if isinstance(row, dict)}
    videos = sorted(p for p in SOURCES.glob("*.mp4") if not p.name.endswith((".cut.mp4",)))
    if len(videos) < 1:
        print(f"no source videos under {SOURCES}", file=sys.stderr)
        return 2

    rows = []
    control_frames: Path | None = None
    for video in videos:
        tag = re.sub(r"[^A-Za-z0-9_]+", "_", video.stem)
        info = ffprobe(video)
        motion = motion_scan(video)
        candidates = motion.get("candidates") or []
        attempts = []
        selected = None
        seen_starts: list[float] = []
        duration = float(info.get("duration_s") or 0)
        for candidate in candidates[:MAX_CANDIDATES]:
            if selected or len(attempts) >= MAX_ATTEMPTS:
                break
            for offset in OFFSETS:
                if selected or len(attempts) >= MAX_ATTEMPTS:
                    break
                start = candidate["start_s"] + offset
                if start < 0.0 or (duration > 0 and start + WINDOW_S > duration + 0.05):
                    continue
                if any(abs(start - prior) < 1e-3 for prior in seen_starts):
                    continue
                seen_starts.append(start)
                attempt = registration_attempt(
                    video, start, f"{tag}_{int(round(start * 10))}"
                )
                attempts.append(attempt)
                if attempt.get("registered"):
                    selected = attempt
                    break
        chosen_attempt = selected or (attempts[0] if attempts else None)
        if control_frames is None and chosen_attempt:
            control_frames = WORK / f"reg_{tag}_{int(round(chosen_attempt['start_s'] * 10))}" / "frames"
        seed = seed_observe(video, tag)
        row = {
            "file": str(video),
            "name": video.name,
            "title": meta.get(video.name, {}).get("title"),
            "source_id": meta.get(video.name, {}).get("id"),
            "url": meta.get(video.name, {}).get("url"),
            "metadata": info,
            "motion": motion,
            "candidates": len(motion.get("candidates") or []),
            "registration": {
                "attempts": attempts,
                "selected": selected,
                "registered": bool(selected),
                "reason": "certified >=16-view component with cheirality >=0.60" if selected else "no component passed views/cycles/cheirality gate among tested windows",
            },
            "seed": seed,
        }
        rows.append(row)
        chosen = selected or (attempts[0] if attempts else {})
        print(
            f"{video.name}: {info.get('width')}x{info.get('height')} {info.get('duration_s', 0):.0f}s | "
            f"motion candidates {row['candidates']} | registration {row['registration']['registered']} "
            f"({chosen.get('component_views', 0)}/{chosen.get('total_views', 0)}, p90 {chosen.get('cycles_p90_deg')}) | "
            f"seed {seed['status']} rooms={seed['rooms']} materials={seed['materials']} ({seed['seconds']}s)",
            flush=True,
        )

    controls = {}
    if control_frames is not None and control_frames.exists():
        controls["static"] = run_control("static", control_frames, "static")
        controls["same_window_shuffle"] = run_control("shuffle", control_frames, "shuffle")
    else:
        controls["static"] = {"kind": "static", "registered": True, "error": "missing frame control"}
        controls["same_window_shuffle"] = {"kind": "shuffle", "registered": True, "error": "missing frame control"}
    controls["cross_source_shuffle"] = cross_source_shuffle_control(videos, {})

    checks: list[dict] = []
    def check(label: str, ok: bool, detail: str = "") -> None:
        checks.append({"label": label, "ok": bool(ok), "detail": detail})

    check("at least four gameplay sources acquired", len(videos) >= 4, f"{len(videos)} mp4")
    check(
        "all sources probed at <=720p",
        all((r["metadata"].get("height") or 0) <= 720 and (r["metadata"].get("width") or 0) <= 1280 for r in rows),
        ", ".join(f"{r['name']} {r['metadata'].get('width')}x{r['metadata'].get('height')}" for r in rows),
    )
    check(
        "motion scan produced sustained-motion candidates for each source",
        all(r["candidates"] >= 1 for r in rows),
        ", ".join(f"{r['name']}={r['candidates']}" for r in rows),
    )
    check(
        "registration attempted with explicit admitted/refused outcome for each source",
        all(len(r["registration"]["attempts"]) >= 1 for r in rows),
        f"registered {sum(r['registration']['registered'] for r in rows)}/{len(rows)}",
    )
    check(
        "seed observed-room scan completed for each source",
        all(r["seed"]["status"] == "assessed" for r in rows),
        ", ".join(f"{r['name']}:{r['seed']['status']}" for r in rows),
    )
    check(
        "static control refuses registration",
        not controls.get("static", {}).get("registered", True),
        f"component={controls.get('static', {}).get('component_views')}",
    )
    check(
        "cross-source frame-shuffle control refuses registration",
        not controls.get("cross_source_shuffle", {}).get("registered", True),
        f"component={controls.get('cross_source_shuffle', {}).get('component_views')}",
    )
    room_sigs = set()
    for r in rows:
        seed_path = WORK / f"rooms_{re.sub(r'[^A-Za-z0-9_]+', '_', Path(r['file']).stem)}.bin"
        if seed_path.exists():
            room_sigs.add(hashlib.sha256(seed_path.read_bytes()).hexdigest())
    check(
        "different sources produce distinct observed-room motif records",
        len(room_sigs) >= 2,
        f"{len(room_sigs)} distinct room-section digests",
    )

    report = {
        "schema": "a3-source-corpus/1",
        "harness": "scripts/source_corpus_gate.py",
        "sources": rows,
        "controls": controls,
        "checks": checks,
        "pass": all(c["ok"] for c in checks),
    }
    (OUT / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    lines = [
        "# A3 source corpus assessment", "",
        f"- sources: {len(rows)}; checks: {sum(c['ok'] for c in checks)}/{len(checks)}; pass: **{report['pass']}**",
        f"- registration certified: {sum(r['registration']['registered'] for r in rows)}/{len(rows)}",
        f"- controls refused: static={not controls.get('static', {}).get('registered', True)}, "
        f"cross-source-shuffle={not controls.get('cross_source_shuffle', {}).get('registered', True)}; "
        f"same-window-shuffle accepted={controls.get('same_window_shuffle', {}).get('registered')}",
        "",
        "| source | res | dur | scan | motion candidates | reg (component, p90, closure) | seed rooms/mats (s) |",
        "|---|---:|---:|---:|---:|---|---|",
    ]
    for row in rows:
        attempts = row["registration"]["attempts"]
        chosen = row["registration"]["selected"] or (attempts[0] if attempts else {})
        closure = chosen.get("closure_verdict") or chosen.get("error") or ""
        lines.append(
            f"| `{row['name']}` | {row['metadata'].get('width')}x{row['metadata'].get('height')} | "
            f"{row['metadata'].get('duration_s', 0):.0f}s | {row['motion'].get('scan_s', 0):.1f}s | "
            f"{row['candidates']} | {row['registration']['registered']} "
            f"({chosen.get('component_views', 0)}/{chosen.get('total_views', 0)}, "
            f"p90 {chosen.get('cycles_p90_deg')}, {closure[:40]}) | "
            f"{row['seed']['rooms']}/{row['seed']['materials']} ({row['seed']['seconds']}s) |"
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

#!/usr/bin/env python3
"""Acquire a reproducible genre-balanced short-clip corpus for A3.

Uses yt-dlp search + 8 s low-resolution sections only; stores clips and a
manifest under `sources/corpus/` (git-ignored). No game/profile logic is
applied at assessment time; genre labels are acquisition strata only.
"""
from __future__ import annotations
import concurrent.futures as cf
import json, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "sources/corpus"
MANIFEST = OUT / "manifest.json"
TARGET = int(sys.argv[1]) if len(sys.argv) > 1 else 100
TRIM_S = 8.0

QUERIES = {
    "2d_platformer": ["2d platformer gameplay no commentary", "2d action platformer longplay no commentary"],
    "top_down": ["top down shooter gameplay no commentary", "top down action rpg gameplay no commentary"],
    "isometric": ["isometric game gameplay no commentary", "isometric action rpg gameplay no commentary"],
    "2_5d": ["2.5d game gameplay no commentary", "2.5d action platformer gameplay no commentary"],
    "raycaster": ["raycaster fps gameplay no commentary", "retro fps gameplay no commentary"],
    "3d": ["3d fps gameplay no commentary", "3d action adventure gameplay no commentary"],
}


def search(query: str, limit: int) -> list[dict]:
    try:
        proc = subprocess.run(
            ["yt-dlp", "--flat-playlist", "--no-warnings", "--print",
             "%(id)s\t%(duration)s\t%(title)s", f"ytsearch{limit}:{query}"],
            capture_output=True, text=True, timeout=90, cwd=ROOT,
        )
    except subprocess.TimeoutExpired:
        return []
    rows = []
    for line in proc.stdout.splitlines():
        parts = line.split("\t", 2)
        if len(parts) != 3:
            continue
        try:
            duration = float(parts[1])
        except ValueError:
            continue
        if duration < 25 or duration > 7200:
            continue
        rows.append({"id": parts[0], "duration": duration, "title": parts[2], "query": query})
    return rows


def ffprobe(path: Path) -> dict:
    try:
        proc = subprocess.run(
            ["ffprobe", "-v", "error", "-select_streams", "v:0",
             "-show_entries", "stream=width,height,codec_name,r_frame_rate:format=duration,size",
             "-of", "json", str(path)],
            capture_output=True, text=True, timeout=20, cwd=ROOT,
        )
        data = json.loads(proc.stdout)
        stream = (data.get("streams") or [{}])[0]
        fmt = data.get("format", {})
        return {
            "width": int(stream.get("width") or 0),
            "height": int(stream.get("height") or 0),
            "codec": stream.get("codec_name"),
            "fps": stream.get("r_frame_rate"),
            "duration_s": float(fmt.get("duration") or 0),
            "size_bytes": int(fmt.get("size") or 0),
        }
    except Exception:
        return {}


def fetch_one(row: dict, target_file: Path, genre: str) -> dict | None:
    target_file.parent.mkdir(parents=True, exist_ok=True)
    if target_file.exists() and target_file.stat().st_size > 2048:
        meta = ffprobe(target_file)
        return {**row, "genre": genre, "file": str(target_file.relative_to(ROOT)), "metadata": meta}
    duration = float(row["duration"])
    start = max(4, min(duration * 0.25, max(4.0, duration - TRIM_S - 4)))
    start = round(start, 2)
    end = start + TRIM_S
    url = f"https://www.youtube.com/watch?v={row['id']}"
    template = str(target_file.with_suffix("")) + ".%(ext)s"
    cmd = [
        "yt-dlp", "--no-playlist", "--no-warnings", "--no-progress",
        "-f", "worst[height>=240]/worst",
        "--download-sections", f"*{start:.1f}-{end:.1f}",
        "--retries", "2", "--socket-timeout", "15",
        "-o", template, url,
    ]
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=75, cwd=ROOT)
    except subprocess.TimeoutExpired:
        return None
    if proc.returncode != 0:
        return None
    candidates = sorted(target_file.parent.glob(target_file.with_suffix("").name + ".*"))
    candidates = [p for p in candidates if p.suffix in (".mp4", ".mkv", ".webm", ".mov")]
    if not candidates:
        return None
    if candidates[0] != target_file:
        try:
            candidates[0].replace(target_file)
        except OSError:
            return None
    meta = ffprobe(target_file)
    if not meta.get("width") or not meta.get("height") or meta.get("duration_s", 0) < 2.0:
        target_file.unlink(missing_ok=True)
        return None
    return {**row, "genre": genre, "file": str(target_file.relative_to(ROOT)),
            "trim_start_s": start, "url": url, "metadata": meta}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    existing = []
    if MANIFEST.exists():
        try:
            existing = json.loads(MANIFEST.read_text())
        except json.JSONDecodeError:
            existing = []
    have_ids = {row.get("id") for row in existing if isinstance(row, dict)}
    have_files = {row.get("file") for row in existing if isinstance(row, dict)}
    per_genre_target = max(1, (TARGET + len(QUERIES) - 1) // len(QUERIES))
    plans = []
    seen = set(have_ids)
    for genre, queries in QUERIES.items():
        candidates: list[dict] = []
        for query in queries:
            for row in search(query, 30):
                if row["id"] in seen:
                    continue
                seen.add(row["id"])
                candidates.append(row)
        # preserve search order but cap per genre
        for idx, row in enumerate(candidates[:per_genre_target]):
            plans.append((genre, idx, row))
    pending = [p for p in plans if not any(r.get("id") == p[2]["id"] and r.get("metadata") for r in existing)]
    print(f"existing={len(existing)} planned_new={len(pending)} target={TARGET}", flush=True)
    results = []
    with cf.ThreadPoolExecutor(max_workers=10) as pool:
        futures = {}
        for genre, idx, row in pending:
            target = OUT / genre / f"{idx:02d}_{row['id']}.mp4"
            futures[pool.submit(fetch_one, row, target, genre)] = (genre, row)
        for fut in cf.as_completed(futures):
            genre, row = futures[fut]
            try:
                res = fut.result()
            except Exception as error:
                print(f"fail {row['id']}: {error}", flush=True)
                res = None
            if res:
                results.append(res)
                print(f"ok {genre} {row['id']} {res['metadata'].get('width')}x{res['metadata'].get('height')}", flush=True)
    merged = existing + results
    # cap deterministically to TARGET across genres
    merged.sort(key=lambda r: (r.get("genre", ""), r.get("id", "")))
    if len(merged) > TARGET:
        keep = merged[:TARGET]
        keep_ids = {r["id"] for r in keep}
        for r in merged[TARGET:]:
            if r["id"] not in keep_ids:
                p = ROOT / r.get("file", "")
                if p.exists():
                    p.unlink()
        merged = keep
    MANIFEST.write_text(json.dumps(merged, indent=2) + "\n")
    print(f"wrote {len(merged)} clips -> {MANIFEST}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())

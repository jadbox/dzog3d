#!/usr/bin/env python3
"""Storage capacity and prune-candidate report (dry-run only).

Reports /mnt/storage/opencode usage against the 10 GB budget, the repo target
size, ephemeral /tmp/opencode size, top-level storage entries, and top-level
entries older than --older-than-days as prune candidates. Never deletes files.
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def dir_size_bytes(path: Path) -> int:
    if not path.exists():
        return 0
    proc = subprocess.run(
        ["du", "-sb", "--", str(path)], capture_output=True, text=True
    )
    if proc.returncode == 0 and proc.stdout.strip():
        try:
            return int(proc.stdout.split()[0])
        except ValueError:
            pass
    total = 0
    for base, _dirs, files in os.walk(path):
        for name in files:
            try:
                total += (Path(base) / name).lstat().st_size
            except OSError:
                pass
    return total


def human(n: int) -> str:
    value = float(n)
    for unit in ("B", "KiB", "MiB", "GiB", "TiB"):
        if value < 1024.0 or unit == "TiB":
            return f"{value:.2f} {unit}"
        value /= 1024.0
    return f"{value:.2f} TiB"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--root", default="/mnt/storage/opencode", help="persistent artifact root"
    )
    parser.add_argument("--limit-gb", type=float, default=10.0)
    parser.add_argument("--older-than-days", type=float, default=7.0)
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    root = Path(args.root)
    limit_bytes = int(args.limit_gb * 1024**3)
    target = ROOT / "target"
    tmp_root = Path("/tmp/opencode")
    now = time.time()

    entries = []
    if root.exists():
        for child in sorted(root.iterdir()):
            if not child.exists():
                continue
            size = dir_size_bytes(child)
            try:
                mtime = child.stat().st_mtime
            except OSError:
                mtime = now
            age_days = max(0.0, (now - mtime) / 86400.0)
            entries.append(
                {
                    "name": child.name,
                    "path": str(child),
                    "bytes": size,
                    "age_days": round(age_days, 1),
                    "old_candidate": age_days >= args.older_than_days,
                }
            )
    entries.sort(key=lambda e: e["bytes"], reverse=True)
    root_bytes = dir_size_bytes(root) if root.exists() else 0
    target_bytes = dir_size_bytes(target)
    tmp_bytes = dir_size_bytes(tmp_root)
    report = {
        "schema": "rheo-storage-status/1",
        "root": str(root),
        "root_bytes": root_bytes,
        "limit_bytes": limit_bytes,
        "over_limit": root_bytes > limit_bytes,
        "target_bytes": target_bytes,
        "tmp_opencode_bytes": tmp_bytes,
        "entries": entries,
    }
    if args.json:
        print(json.dumps(report, indent=2))
        return 0

    status = "OVER LIMIT" if report["over_limit"] else "OK"
    print(
        f"storage {root}: {human(root_bytes)} / {human(limit_bytes)} ({status})"
    )
    print(f"repo target/: {human(target_bytes)}")
    print(f"/tmp/opencode (ephemeral): {human(tmp_bytes)}")
    print(f"top entries under {root}:")
    for entry in entries[:15]:
        print(
            f"  {human(entry['bytes']):>10}  {entry['age_days']:5.1f}d  {entry['name']}"
        )
    old = [e for e in entries if e["old_candidate"]]
    if old:
        print(
            f"prune candidates (top-level older than {args.older_than_days:g}d, dry-run): "
            + ", ".join(f"{e['name']} ({human(e['bytes'])})" for e in old)
        )
    else:
        print(
            f"prune candidates: none at top level older than {args.older_than_days:g}d"
        )
    return 1 if report["over_limit"] else 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Manifest-driven world rebuild: video → observed world → seed → unfold → sheets.

One command rebuilds the structured observed report, seed artifact, unfolded
bundle, diagnostics (closure/route) and source-vs-chamber contact sheets under
`/mnt/storage/opencode/world_build/<name>` (keep the tree < 10 GB). A
`build_manifest.json` records every step command, exit code, timing, artifact
SHA-256 and digest chain; reruns are deterministic and overwrite in place.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
PLAY = ROOT / "target/fast/dzog-play"


def sha256_file(path: Path) -> str | None:
    if not path.exists() or not path.is_file():
        return None
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sha256_json(value) -> str | None:
    if value is None:
        return None
    data = json.dumps(value, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(data).hexdigest()


def run_step(name: str, cmd: list[str], timeout: float = 1800.0, env: dict | None = None) -> dict:
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            cwd=ROOT,
            timeout=timeout,
            env={**os.environ, **(env or {})},
        )
        rc, out, err = proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired as error:
        rc, out, err = 124, "", f"TIMEOUT {error}"
    step = {
        "name": name,
        "command": cmd,
        "rc": rc,
        "seconds": round(time.perf_counter() - t0, 3),
        "stdout_tail": out[-1200:],
        "stderr_tail": err[-2000:],
    }
    print(f"[{name}] rc={rc} in {step['seconds']:.2f}s", flush=True)
    if rc != 0:
        tail = (err or out).strip().splitlines()[-8:]
        print("\n".join(tail), file=sys.stderr, flush=True)
    return step


def load_json(path: Path) -> dict:
    return json.loads(path.read_text()) if path.exists() else {}


def reconcile_observed_source_digest(report: dict | None, unfolded_meta: dict | None) -> bool:
    """Inherit missing observed-report source digests from the unfolded seed."""
    if not report or not unfolded_meta:
        return False
    source_digest = (unfolded_meta.get("seed") or {}).get("source_digest")
    biome_source = (unfolded_meta.get("biome") or {}).get("source_digest") or source_digest
    changed = False
    for key, digest in (("seed", source_digest), ("biome", biome_source)):
        if not digest:
            continue
        obj = report.get(key)
        if not isinstance(obj, dict):
            obj = {}
            report[key] = obj
        if not obj.get("source_digest"):
            obj["source_digest"] = digest
            changed = True
    return changed


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--name", required=True)
    parser.add_argument("--video", default="", help="source video (required for a full rebuild)")
    parser.add_argument("--bundle", default="", help="existing bundle for report/seed/sheet rebuild only")
    parser.add_argument("--work", default="", help="work dir (default <out>/work)")
    parser.add_argument(
        "--out-dir",
        default="",
        help="artifact dir (default /mnt/storage/opencode/world_build/<name>)",
    )
    parser.add_argument("--width", type=int, default=1280)
    parser.add_argument("--height", type=int, default=720)
    parser.add_argument("--start", type=float, default=2.0)
    parser.add_argument("--duration", type=float, default=16.0)
    parser.add_argument("--fps", type=float, default=6.0)
    parser.add_argument("--hfov", type=float, default=90.0)
    parser.add_argument("--dense", action="store_true")
    parser.add_argument("--scan-width", type=int, default=320)
    parser.add_argument("--clip", action="store_true", help="also render a 6 s walk clip with manifest/trace")
    parser.add_argument("--clip-frames", type=int, default=144)
    parser.add_argument("--clip-fps", type=float, default=24.0)
    parser.add_argument("--clip-width", type=int, default=1280)
    parser.add_argument("--clip-height", type=int, default=720)
    parser.add_argument("--clip-ssaa", type=int, default=2)
    parser.add_argument("--allow-tmp", action="store_true", help="allow artifact dir under /tmp for tests")
    args = parser.parse_args()

    out_dir = Path(args.out_dir) if args.out_dir else Path("/mnt/storage/opencode/world_build") / args.name
    work = Path(args.work) if args.work else out_dir / "work"
    out_dir.mkdir(parents=True, exist_ok=True)
    work.mkdir(parents=True, exist_ok=True)
    if str(out_dir).startswith("/tmp/") and not args.allow_tmp:
        print(
            "rebuild_world: refusing to store heavy artifacts under /tmp (use /mnt/storage/opencode or pass --allow-tmp)",
            file=sys.stderr,
        )
        return 2

    steps: list[dict] = []
    bundle = Path(args.bundle) if args.bundle else out_dir / "world.lvl"
    observed_world: Path | None = out_dir / "observed_world.json"
    observed_report = out_dir / "observed_report.json"
    seed_path = out_dir / "seed.seed"
    unfolded = out_dir / "unfolded.lvl"
    diagnostics = out_dir / "diagnostics.json"
    unfolded_report = out_dir / "unfolded_report.json"
    contact_dir = out_dir / "contact_sheets"
    clip_path = out_dir / "clip_6s.mp4"
    play_manifest = out_dir / "play_manifest.json"
    play_trace = out_dir / "play_trace.jsonl"
    manifest_path = out_dir / "build_manifest.json"

    failed = False
    if args.video:
        observe_cmd = [
            str(GEN),
            "observe",
            args.video,
            str(bundle),
            "--work",
            str(work),
            "--width",
            str(args.width),
            "--start",
            str(args.start),
            "--duration",
            str(args.duration),
            "--fps",
            str(args.fps),
            "--hfov",
            str(args.hfov),
        ]
        if args.dense:
            observe_cmd.append("--dense")
        step = run_step("observe", observe_cmd)
        steps.append(step)
        failed = failed or step["rc"] != 0
        step = run_step(
            "observe_world",
            [
                str(GEN),
                "--observe-world",
                args.video,
                str(observed_world),
                "--work",
                str(work),
                "--width",
                str(min(args.scan_width, 320)),
            ],
            600,
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    elif args.bundle:
        bundle = Path(args.bundle)
        if not bundle.exists():
            print(f"rebuild_world: missing bundle {bundle}", file=sys.stderr)
            return 2
        observed_world = observed_world if observed_world and observed_world.exists() else None
        steps.append(
            {
                "name": "observe",
                "command": [],
                "rc": 0,
                "seconds": 0.0,
                "skipped": "existing bundle",
            }
        )
    else:
        print("rebuild_world: pass --video (full rebuild) or --bundle (downstream rebuild)", file=sys.stderr)
        return 2

    if observed_world is not None and not observed_world.exists():
        observed_world = None

    if not failed:
        step = run_step(
            "world_report",
            [
                str(GEN),
                "world",
                "report",
                str(bundle),
                "--json",
                "--out",
                str(observed_report),
            ],
            300,
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed:
        step = run_step(
            "seed_build",
            [str(GEN), "seed", "build", str(bundle), str(seed_path)],
            600,
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed:
        step = run_step(
            "unfold",
            [
                str(GEN),
                "--unfold-scene",
                str(bundle),
                str(unfolded),
                "--diagnostics",
                str(diagnostics),
            ],
            900,
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed:
        step = run_step(
            "unfolded_report",
            [
                str(GEN),
                "world",
                "report",
                str(unfolded),
                "--json",
                "--out",
                str(unfolded_report),
            ],
            300,
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed:
        frames_dir = work / "level_frames"
        if not frames_dir.exists():
            # Try sidecar work dir beside the bundle.
            sidecar = bundle.parent / "work" / "level_frames"
            if sidecar.exists():
                frames_dir = sidecar
        step = run_step(
            "contact_sheets",
            [
                sys.executable,
                str(ROOT / "scripts" / "world_contact_sheets.py"),
                "--name",
                args.name,
                "--report",
                str(observed_report),
                "--diagnostics",
                str(diagnostics),
                "--frames-dir",
                str(frames_dir) if frames_dir.exists() else "",
                "--out-dir",
                str(contact_dir),
            ],
            300,
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed and args.clip:
        step = run_step(
            "clip",
            [
                str(PLAY),
                "--bundle",
                str(unfolded),
                "--play",
                "--walk",
                "--frames",
                str(args.clip_frames),
                "--width",
                str(args.clip_width),
                "--height",
                str(args.clip_height),
                "--ssaa",
                str(args.clip_ssaa),
                "--fps",
                str(args.clip_fps),
                "--record-video",
                str(clip_path),
                "--manifest",
                str(play_manifest),
                "--trace",
                str(play_trace),
            ],
            1800,
            env={"RHEO_HOLON_START": "1"},
        )
        steps.append(step)
        failed = failed or step["rc"] != 0

    report = load_json(observed_report)
    unfolded_meta = load_json(unfolded_report)
    # Downstream rebuilds from a preserved base bundle can report a seedless
    # observed section while the unfolded seed carries the source digest. The
    # source-fidelity gate binds the observed report to the manifest source
    # digest, so inherit that digest from the unfolded report before hashing.
    if reconcile_observed_source_digest(report, unfolded_meta):
        observed_report.write_text(json.dumps(report, indent=2) + "\n")
    diag = load_json(diagnostics)
    play = load_json(play_manifest)
    world_obs = report.get("observed_world") or unfolded_meta.get("observed_world") or {}
    closure = (diag.get("projection") or {}).get("closure") or {}
    route = diag.get("route") or {}
    artifacts = {
        "bundle": bundle,
        "observed_world": observed_world,
        "observed_report": observed_report,
        "unfolded_report": unfolded_report,
        "seed": seed_path,
        "unfolded": unfolded,
        "diagnostics": diagnostics,
        "contact_source": contact_dir / args.name / "source_regions.png",
        "contact_closed": contact_dir / args.name / "closed_chambers.png",
        "contact_summary": contact_dir / args.name / "summary.json",
        "clip": clip_path if args.clip else None,
        "play_manifest": play_manifest if args.clip else None,
        "play_trace": play_trace if args.clip else None,
    }
    play_reports = play.get("reports")
    play_config = play.get("config")
    manifest = {
        "schema": "rheo-world-build-manifest/2",
        "name": args.name,
        "config": {
            "video": args.video or None,
            "bundle": str(bundle),
            "work": str(work),
            "out_dir": str(out_dir),
            "width": args.width,
            "height": args.height,
            "start": args.start,
            "duration": args.duration,
            "fps": args.fps,
            "hfov": args.hfov,
            "dense": args.dense,
            "clip": args.clip,
        },
        "reports": {
            "schema": "rheo-report-chain/1",
            "observed_report": {"path": str(observed_report), "schema": report.get("schema")} if report else None,
            "diagnostics": {"path": str(diagnostics), "schema": diag.get("schema")} if diag else None,
            "play_manifest": {
                "path": str(play_manifest),
                "schema": play.get("schema"),
                "reports": play_reports,
            } if play else None,
            "summary": {
                "world": play.get("world") or {
                    "schema": "rheo-world-summary/1",
                    "world_schema": world_obs.get("schema"),
                    "digest": world_obs.get("world_digest"),
                },
                "seed": play.get("seed") or {
                    "schema": "rheo-seed-summary/1",
                    "source_digest": (unfolded_meta.get("seed") or report.get("seed") or {}).get("source_digest"),
                    "observer_digest": (unfolded_meta.get("biome") or report.get("biome") or {}).get("observer_digest"),
                },
                "closure": play.get("closure") or closure,
                "route": play.get("route") or route,
                "fidelity": play.get("fidelity"),
                "config": play_config,
                "process": play.get("processes"),
                "walk": play.get("walk"),
            },
        },
        "steps": steps,
        "digests": {
            "source": (unfolded_meta.get("seed") or report.get("seed") or {}).get("source_digest"),
            "observer": (unfolded_meta.get("biome") or report.get("biome") or {}).get("observer_digest"),
            "world": world_obs.get("world_digest"),
            "closure": closure.get("digest"),
            "route": route.get("digest"),
            "config": sha256_json(play_config),
            "render": (play.get("bundle_sha256") or (play.get("source") or {}).get("bundle_sha256")),
        },
        "artifacts": {
            key: {
                "path": str(path),
                "sha256": sha256_file(Path(path)) if path else None,
                "bytes": Path(path).stat().st_size if path and Path(path).exists() else 0,
            }
            for key, path in artifacts.items()
            if path is not None
        },
        "route_stops": len(route.get("stops") or []),
        "closure_chambers": len(closure.get("chambers") or []),
        "render_manifest": play or None,
        "pass": not failed,
    }
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"manifest: {manifest_path}")
    print(
        f"digests: source={(manifest['digests']['source'] or '')[:12]} "
        f"observer={(manifest['digests']['observer'] or '')[:12]} "
        f"world={(manifest['digests']['world'] or '')[:12]} "
        f"closure={(manifest['digests']['closure'] or '')[:12]} "
        f"route={(manifest['digests']['route'] or '')[:12]}"
    )
    return 0 if not failed else 1


if __name__ == "__main__":
    raise SystemExit(main())

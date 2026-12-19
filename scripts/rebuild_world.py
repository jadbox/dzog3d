#!/usr/bin/env python3
"""Manifest-driven world rebuild: video → observed world → seed → unfold → sheets.

One command rebuilds the structured observed report, seed artifact, unfolded
bundle, diagnostics (closure/route) and source-vs-chamber contact sheets under
`/mnt/storage/opencode/world_build/<name>` (keep the tree < 10 GB). A
`build_manifest.json` records every step command, exit code, timing, artifact
SHA-256 and digest chain; reruns are deterministic and overwrite in place.
Downstream stages skip when content-addressed fingerprints and outputs match
the sidecar `.stage_cache.json`; `--preview` renders a fast still preview.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GEN = ROOT / "target/fast/dzog-gen"
PLAY = ROOT / "target/fast/dzog-play"
STAGE_CACHE_SCHEMA = "rheo-world-stage-cache/1"
STAGE_CACHE_VERSION = 1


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


def sha256_tree(path: Path, suffixes: set[str] | None = None) -> str | None:
    """Content hash of every file under a directory (sorted relative paths)."""
    if not path.exists() or not path.is_dir():
        return None
    digest = hashlib.sha256()
    digest.update(b"tree/1\0")
    files = sorted(
        p
        for p in path.rglob("*")
        if p.is_file() and (suffixes is None or p.suffix.lower() in suffixes)
    )
    for file_path in files:
        file_sha = sha256_file(file_path)
        if file_sha is None:
            return None
        rel = file_path.relative_to(path).as_posix()
        digest.update(rel.encode("utf-8"))
        digest.update(b"\0")
        digest.update(file_sha.encode("ascii"))
        digest.update(b"\n")
    return digest.hexdigest()


def merged_env(extra: dict | None = None) -> dict[str, str]:
    env = dict(os.environ)
    for key, value in (extra or {}).items():
        env[key] = str(value)
    return env


def semantic_env(extra: dict | None = None) -> dict[str, str]:
    """RHEO_/DZOG_ environment switches that can change stage behavior."""
    env = merged_env(extra)
    return {key: env[key] for key in sorted(env) if key.startswith(("RHEO_", "DZOG_"))}


def shader_override_input(extra_env: dict | None = None) -> dict | None:
    """Hash the WGSL override tree when RHEO_SHADER_DIR is active."""
    env = merged_env(extra_env)
    value = env.get("RHEO_SHADER_DIR")
    if not value:
        return None
    path = Path(value)
    if not path.is_absolute():
        path = ROOT / path
    return {"dir": value, "sha256": sha256_tree(path, {".wgsl"})}


def tool_input(path_str: str | None) -> dict | None:
    if not path_str:
        return None
    path = Path(path_str)
    return {"path": str(path), "sha256": sha256_file(path)}


def output_digest(path: Path, kind: str) -> str | None:
    if kind == "tree":
        return sha256_tree(path)
    return sha256_file(path)


def outputs_match(entry: dict, outputs: dict[str, tuple[Path, str]]) -> bool:
    stored = entry.get("outputs")
    if not isinstance(stored, dict):
        return False
    for role, (path, kind) in outputs.items():
        record = stored.get(role)
        if not isinstance(record, dict):
            return False
        if record.get("path") != str(path) or record.get("kind", "file") != kind:
            return False
        digest = output_digest(path, kind)
        if digest is None or digest != record.get("sha256"):
            return False
    return True


class StageCache:
    """Sidecar content-addressed stage cache under out_dir."""

    def __init__(self, path: Path, enabled: bool = True):
        self.path = path
        self.enabled = enabled
        self.data = self._load()

    def _load(self) -> dict:
        empty = {"schema": STAGE_CACHE_SCHEMA, "version": STAGE_CACHE_VERSION, "stages": {}}
        if not self.path.exists():
            return empty
        try:
            loaded = json.loads(self.path.read_text())
        except Exception:
            return empty
        if (
            not isinstance(loaded, dict)
            or loaded.get("schema") != STAGE_CACHE_SCHEMA
            or loaded.get("version") != STAGE_CACHE_VERSION
            or not isinstance(loaded.get("stages"), dict)
        ):
            return empty
        return loaded

    def save(self) -> None:
        if not self.enabled:
            return
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            tmp = self.path.with_suffix(self.path.suffix + ".tmp")
            tmp.write_text(json.dumps(self.data, indent=2, sort_keys=True) + "\n")
            os.replace(tmp, self.path)
        except Exception as error:
            print(f"rebuild_world: stage cache write failed: {error}", file=sys.stderr)

    def fingerprint(
        self,
        stage: str,
        cmd: list[str],
        inputs: dict | None,
        env: dict | None = None,
    ) -> str | None:
        if inputs is None:
            return None
        return sha256_json(
            {
                "schema": STAGE_CACHE_SCHEMA,
                "version": STAGE_CACHE_VERSION,
                "stage": stage,
                "command": [str(arg) for arg in cmd],
                "env": semantic_env(env),
                "inputs": inputs,
            }
        )

    def reuse_key(self, payload: dict | None) -> str | None:
        if payload is None:
            return None
        return sha256_json(
            {"schema": STAGE_CACHE_SCHEMA, "version": STAGE_CACHE_VERSION, **payload}
        )

    def check(
        self,
        stage: str,
        fingerprint: str | None,
        outputs: dict[str, tuple[Path, str]],
    ) -> tuple[bool, str]:
        if not self.enabled or fingerprint is None:
            return False, ""
        entry = (self.data.get("stages") or {}).get(stage)
        if not isinstance(entry, dict) or entry.get("fingerprint") != fingerprint:
            return False, ""
        if not outputs_match(entry, outputs):
            return False, ""
        return True, "inputs unchanged (cache hit)"

    def check_reuse(
        self,
        stage: str,
        reuse_key: str | None,
        outputs: dict[str, tuple[Path, str]],
        reason: str,
    ) -> tuple[bool, str]:
        if not self.enabled or reuse_key is None:
            return False, ""
        entry = (self.data.get("stages") or {}).get(stage)
        if not isinstance(entry, dict) or entry.get("reuse_key") != reuse_key:
            return False, ""
        if not outputs_match(entry, outputs):
            return False, ""
        return True, reason

    def record(
        self,
        stage: str,
        fingerprint: str | None,
        cmd: list[str],
        inputs: dict | None,
        outputs: dict[str, tuple[Path, str]],
        env: dict | None = None,
        reuse_key: str | None = None,
    ) -> bool:
        if not self.enabled or fingerprint is None or inputs is None:
            return False
        records = {}
        for role, (path, kind) in outputs.items():
            digest = output_digest(path, kind)
            if digest is None:
                return False
            item = {"path": str(path), "kind": kind, "sha256": digest}
            if kind != "tree":
                item["bytes"] = path.stat().st_size
            records[role] = item
        stages = self.data.setdefault("stages", {})
        stages[stage] = {
            "fingerprint": fingerprint,
            "reuse_key": reuse_key,
            "command": [str(arg) for arg in cmd],
            "env": semantic_env(env),
            "inputs": inputs,
            "outputs": records,
        }
        self.save()
        return True

    def update_output(self, stage: str, role: str, path: Path) -> None:
        if not self.enabled:
            return
        entry = (self.data.get("stages") or {}).get(stage)
        if not isinstance(entry, dict):
            return
        outputs = entry.get("outputs")
        if not isinstance(outputs, dict):
            return
        record = outputs.get(role)
        if not isinstance(record, dict):
            return
        digest = sha256_file(path)
        if digest is None or record.get("sha256") == digest:
            return
        record["sha256"] = digest
        record["bytes"] = path.stat().st_size
        self.save()


def skipped_step(name: str, cmd: list[str], reason: str) -> dict:
    step = {
        "name": name,
        "command": [str(arg) for arg in cmd],
        "rc": 0,
        "seconds": 0.0,
        "skipped": reason,
    }
    print(f"[{name}] skipped ({reason})", flush=True)
    return step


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
    parser = argparse.ArgumentParser(
        description=__doc__.splitlines()[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=(
            "Stage cache: world_report, seed_build, unfold, unfolded_report,\n"
            "contact_sheets and clip are skipped when their command, semantic\n"
            "environment (RHEO_*/DZOG_*), binary/script hashes and input content\n"
            "hashes match .stage_cache.json in --out-dir and every recorded output\n"
            "still matches its hash. --no-cache ignores and does not update it.\n"
            "\n"
            "Fast renderer iteration:\n"
            "  --reuse-unfolded   reuse cached seed/unfold when observed bundle, seed\n"
            "                     and config hashes match even if the generator binary\n"
            "                     changed; observed world/seed changes force unfold.\n"
            "  --from-unfolded F  play/report an existing unfolded bundle directly;\n"
            "                     skips observe/world_report/seed_build/unfold.\n"
            "  --preview          render --preview-frames stills at --preview-size WxH\n"
            "                     with --preview-ssaa S into --preview-dir (default\n"
            "                     /tmp/opencode/world_preview/<name>) and a contact\n"
            "                     sheet; clip runs only when --clip is also passed.\n"
            "  --preview-frames N --preview-size WxH --preview-ssaa S --preview-fps F\n"
            "  --preview-warmup K --preview-dir DIR --preview-no-sheet\n"
        ),
    )
    parser.add_argument("--name", required=True)
    parser.add_argument("--video", default="", help="source video (required for a full rebuild)")
    parser.add_argument("--bundle", default="", help="existing bundle for report/seed/sheet rebuild only")
    parser.add_argument(
        "--from-unfolded",
        default="",
        help="existing unfolded bundle; skip observe/world_report/seed_build/unfold",
    )
    parser.add_argument(
        "--reuse-unfolded",
        action="store_true",
        help="reuse cached seed/unfold when observed bundle/seed/config are unchanged",
    )
    parser.add_argument("--no-cache", action="store_true", help="disable stage cache (force rerun)")
    parser.add_argument("--work", default="", help="work dir (default <out>/work)")
    parser.add_argument(
        "--params",
        default="",
        help="optional RunConfig params JSON (appearance/render tuning) passed to dzog-gen/play",
    )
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
    parser.add_argument(
        "--preview",
        action="store_true",
        help="render a fast preview (stills + contact sheet) instead of the clip",
    )
    parser.add_argument("--preview-frames", type=int, default=6)
    parser.add_argument("--preview-size", default="640x360", help="preview WxH (default 640x360)")
    parser.add_argument("--preview-ssaa", type=int, default=1)
    parser.add_argument("--preview-fps", type=float, default=24.0)
    parser.add_argument("--preview-warmup", type=int, default=8)
    parser.add_argument(
        "--preview-dir",
        default="",
        help="preview output dir (default /tmp/opencode/world_preview/<name>)",
    )
    parser.add_argument("--preview-no-sheet", action="store_true", help="skip preview contact sheet")
    parser.add_argument("--allow-tmp", action="store_true", help="allow artifact dir under /tmp for tests")
    args = parser.parse_args()

    if args.from_unfolded and (args.video or args.bundle):
        print(
            "rebuild_world: pass only one of --video, --bundle or --from-unfolded",
            file=sys.stderr,
        )
        return 2
    if not args.from_unfolded and not args.video and not args.bundle:
        print(
            "rebuild_world: pass --video (full rebuild), --bundle (downstream rebuild), or --from-unfolded",
            file=sys.stderr,
        )
        return 2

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
    manifest_path = out_dir / "build_manifest.json"
    prior_manifest = load_json(manifest_path)
    if args.from_unfolded:
        unfolded = Path(args.from_unfolded)
        if not unfolded.exists():
            print(f"rebuild_world: missing unfolded bundle {unfolded}", file=sys.stderr)
            return 2
        prior_artifacts = prior_manifest.get("artifacts") or {}
        prior_unfolded_sha = (prior_artifacts.get("unfolded") or {}).get("sha256")
        prior_bundle_path = (prior_artifacts.get("bundle") or {}).get("path")
        if (
            prior_unfolded_sha
            and prior_unfolded_sha == sha256_file(unfolded)
            and prior_bundle_path
            and Path(prior_bundle_path).exists()
        ):
            bundle = Path(prior_bundle_path)
        else:
            bundle = unfolded
    else:
        bundle = Path(args.bundle) if args.bundle else out_dir / "world.lvl"
        unfolded = out_dir / "unfolded.lvl"
    observed_world: Path | None = out_dir / "observed_world.json"
    observed_report = out_dir / "observed_report.json"
    seed_path = out_dir / "seed.seed"
    diagnostics = out_dir / "diagnostics.json"
    unfolded_report = out_dir / "unfolded_report.json"
    contact_dir = out_dir / "contact_sheets"
    clip_path = out_dir / "clip_6s.mp4"
    play_manifest = out_dir / "play_manifest.json"
    play_trace = out_dir / "play_trace.jsonl"
    stage_cache = StageCache(out_dir / ".stage_cache.json", enabled=not args.no_cache)

    def cached_run(
        name: str,
        cmd: list[str],
        timeout: float,
        env: dict | None,
        inputs: dict | None,
        outputs: dict[str, tuple[Path, str]],
        reuse_payload: dict | None = None,
        reuse_reason: str = "",
    ) -> dict:
        fingerprint = stage_cache.fingerprint(name, cmd, inputs, env)
        hit, reason = stage_cache.check(name, fingerprint, outputs)
        if hit:
            return skipped_step(name, cmd, reason)
        if fingerprint is not None and args.reuse_unfolded and reuse_payload is not None:
            key = stage_cache.reuse_key(reuse_payload)
            hit, reason = stage_cache.check_reuse(name, key, outputs, reuse_reason)
            if hit:
                return skipped_step(name, cmd, reason)
        step = run_step(name, cmd, timeout, env)
        if step["rc"] == 0:
            key = stage_cache.reuse_key(reuse_payload) if reuse_payload is not None else None
            stage_cache.record(name, fingerprint, cmd, inputs, outputs, env, key)
        return step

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
        observe_world_cmd = [
            str(GEN),
            "--observe-world",
            args.video,
            str(observed_world),
            "--work",
            str(work),
            "--width",
            str(min(args.scan_width, 320)),
        ]
        if args.params:
            observe_world_cmd += ["--params", str(Path(args.params).resolve())]
        step = run_step("observe_world", observe_world_cmd, 600)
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
        observed_world = observed_world if observed_world and observed_world.exists() else None
        steps.append(
            {
                "name": "observe",
                "command": [],
                "rc": 0,
                "seconds": 0.0,
                "skipped": "from-unfolded",
            }
        )

    if observed_world is not None and not observed_world.exists():
        observed_world = None

    gen_sha = sha256_file(GEN)
    bundle_sha = sha256_file(bundle)

    if not failed:
        if args.from_unfolded:
            if bundle != unfolded:
                cmd = [
                    str(GEN),
                    "world",
                    "report",
                    str(bundle),
                    "--json",
                    "--out",
                    str(observed_report),
                ]
                inputs = (
                    {"bundle": bundle_sha, "generator_bin": gen_sha}
                    if bundle_sha and gen_sha
                    else None
                )
                step = cached_run(
                    "world_report",
                    cmd,
                    300,
                    None,
                    inputs,
                    {"observed_report": (observed_report, "file")},
                )
            else:
                step = skipped_step("world_report", [], "from-unfolded: no observed base bundle")
            steps.append(step)
            failed = failed or step["rc"] != 0
            step = skipped_step("seed_build", [], "from-unfolded")
            steps.append(step)
            step = skipped_step("unfold", [], "from-unfolded: existing unfolded bundle")
            steps.append(step)
        else:
            cmd = [
                str(GEN),
                "world",
                "report",
                str(bundle),
                "--json",
                "--out",
                str(observed_report),
            ]
            inputs = (
                {"bundle": bundle_sha, "generator_bin": gen_sha}
                if bundle_sha and gen_sha
                else None
            )
            step = cached_run(
                "world_report",
                cmd,
                300,
                None,
                inputs,
                {"observed_report": (observed_report, "file")},
            )
            steps.append(step)
            failed = failed or step["rc"] != 0
    if not failed and not args.from_unfolded:
        cmd = [str(GEN), "seed", "build", str(bundle), str(seed_path)]
        inputs = (
            {"bundle": bundle_sha, "generator_bin": gen_sha}
            if bundle_sha and gen_sha
            else None
        )
        reuse_payload = (
            {
                "stage": "seed_build",
                "arguments": [str(arg) for arg in cmd[1:]],
                "env": semantic_env(None),
                "inputs": {"bundle": bundle_sha},
            }
            if bundle_sha
            else None
        )
        step = cached_run(
            "seed_build",
            cmd,
            600,
            None,
            inputs,
            {"seed": (seed_path, "file")},
            reuse_payload=reuse_payload,
            reuse_reason="reuse-unfolded: observed bundle/config unchanged",
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed and not args.from_unfolded:
        cmd = [
            str(GEN),
            "--unfold-scene",
            str(bundle),
            str(unfolded),
            "--diagnostics",
            str(diagnostics),
        ]
        seed_sha = sha256_file(seed_path)
        inputs = (
            {"bundle": bundle_sha, "seed": seed_sha, "generator_bin": gen_sha}
            if bundle_sha and seed_sha and gen_sha
            else None
        )
        reuse_payload = (
            {
                "stage": "unfold",
                "arguments": [str(arg) for arg in cmd[1:]],
                "env": semantic_env(None),
                "inputs": {"bundle": bundle_sha, "seed": seed_sha},
            }
            if bundle_sha and seed_sha
            else None
        )
        step = cached_run(
            "unfold",
            cmd,
            900,
            None,
            inputs,
            {
                "unfolded": (unfolded, "file"),
                "diagnostics": (diagnostics, "file"),
            },
            reuse_payload=reuse_payload,
            reuse_reason="reuse-unfolded: observed bundle/seed/config unchanged",
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed:
        cmd = [
            str(GEN),
            "world",
            "report",
            str(unfolded),
            "--json",
            "--out",
            str(unfolded_report),
        ]
        unfolded_sha = sha256_file(unfolded)
        inputs = (
            {"unfolded": unfolded_sha, "generator_bin": gen_sha}
            if unfolded_sha and gen_sha
            else None
        )
        step = cached_run(
            "unfolded_report",
            cmd,
            300,
            None,
            inputs,
            {"unfolded_report": (unfolded_report, "file")},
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
        if args.from_unfolded and not (
            observed_report.exists() and diagnostics.exists()
        ):
            step = skipped_step(
                "contact_sheets",
                [],
                "from-unfolded: missing observed_report/diagnostics",
            )
        else:
            cmd = [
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
            ]
            report_sha = sha256_file(observed_report)
            diag_sha = sha256_file(diagnostics)
            script_sha = sha256_file(ROOT / "scripts" / "world_contact_sheets.py")
            inputs = None
            if report_sha and diag_sha and script_sha:
                frames_input: dict = {"present": False}
                if frames_dir.exists() and frames_dir.is_dir():
                    frames_tree = sha256_tree(frames_dir)
                    frames_input = {
                        "present": frames_tree is not None,
                        "sha256": frames_tree,
                    }
                inputs = {
                    "observed_report": report_sha,
                    "diagnostics": diag_sha,
                    "frames": frames_input,
                    "script": script_sha,
                }
            step = cached_run(
                "contact_sheets",
                cmd,
                300,
                None,
                inputs,
                {
                    "contact_source": (contact_dir / args.name / "source_regions.png", "file"),
                    "contact_closed": (contact_dir / args.name / "closed_chambers.png", "file"),
                    "contact_summary": (contact_dir / args.name / "summary.json", "file"),
                },
            )
        steps.append(step)
        failed = failed or step["rc"] != 0
    if not failed and args.clip:
        cmd = [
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
        ]
        if args.params:
            cmd += ["--params", str(Path(args.params).resolve())]
        # Source-seed coherence: recorded/showcase clips start at the observed
        # start and hand off by distance into the one world. The inferred-start
        # legacy switch is a diagnostic opt-in, never the default clip.
        clip_env: dict[str, str] = {}
        unfolded_sha = sha256_file(unfolded)
        play_sha = sha256_file(PLAY)
        ffmpeg_input = tool_input(shutil.which("ffmpeg"))
        inputs = None
        if (
            unfolded_sha
            and play_sha
            and ffmpeg_input
            and ffmpeg_input.get("sha256")
        ):
            inputs = {
                "unfolded": unfolded_sha,
                "player_bin": play_sha,
                "ffmpeg": ffmpeg_input,
            }
            shader_input = shader_override_input(clip_env)
            if shader_input is not None:
                inputs["shader_dir"] = shader_input
        step = cached_run(
            "clip",
            cmd,
            1800,
            clip_env,
            inputs,
            {
                "clip": (clip_path, "file"),
                "play_manifest": (play_manifest, "file"),
                "play_trace": (play_trace, "file"),
            },
        )
        steps.append(step)
        failed = failed or step["rc"] != 0
    preview_dir: Path | None = None
    if not failed and args.preview:
        preview_dir = (
            Path(args.preview_dir)
            if args.preview_dir
            else Path("/tmp/opencode/world_preview") / args.name
        )
        cmd = [
            sys.executable,
            str(ROOT / "scripts" / "preview_world.py"),
            "--bundle",
            str(unfolded),
            "--out-dir",
            str(preview_dir),
            "--name",
            args.name,
            "--frames",
            str(args.clip_frames),
            "--samples",
            str(args.preview_frames),
            "--size",
            str(args.preview_size),
            "--ssaa",
            str(args.preview_ssaa),
            "--fps",
            str(args.preview_fps),
            "--warmup",
            str(args.preview_warmup),
            "--play",
            str(PLAY),
        ]
        if args.params:
            cmd += ["--params", str(Path(args.params).resolve())]
        if args.preview_no_sheet:
            cmd.append("--no-contact-sheet")
        step = run_step("preview", cmd, 900, env={})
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
        stage_cache.update_output("world_report", "observed_report", observed_report)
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
    if preview_dir is not None:
        artifacts["preview"] = preview_dir / "preview.json"
        preview_sheet = preview_dir / "contact_sheet.png"
        if not args.preview_no_sheet and preview_sheet.exists():
            artifacts["preview_sheet"] = preview_sheet
    manifest_config = {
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
    }
    if args.from_unfolded:
        manifest_config["from_unfolded"] = str(args.from_unfolded)
    if args.reuse_unfolded:
        manifest_config["reuse_unfolded"] = True
    if args.preview and preview_dir is not None:
        manifest_config["preview"] = {
            "dir": str(preview_dir),
            "frames": args.preview_frames,
            "size": args.preview_size,
            "ssaa": args.preview_ssaa,
            "fps": args.preview_fps,
            "warmup": args.preview_warmup,
        }
    play_reports = play.get("reports")
    play_config = play.get("config")
    manifest = {
        "schema": "rheo-world-build-manifest/2",
        "name": args.name,
        "config": manifest_config,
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
                "observed_share": play.get("observed_share"),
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

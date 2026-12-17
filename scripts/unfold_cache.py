#!/usr/bin/env python3
"""Shared deterministic cache for `dzog-gen --unfold-scene` gate probes.

The unfold is deterministic for a fixed generator binary, bundle, semantic
environment and option set. Gates previously re-ran the same 70 s Q2 unfold
four times per QA sweep. This cache keys on SHA-256 of the generator binary,
the input bundle and semantic env/options, stores the unfolded bundle and
diagnostics JSON, and replays the log. Any code or input change misses the
cache; deterministic-repeat checks can pass `use_cache=False` to stay fresh.
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

CACHE_VERSION = "unfold-cache/1"
DEFAULT_CACHE = Path(os.environ.get("UNFOLD_CACHE_DIR", "/mnt/storage/opencode/unfold_cache"))
# Diagnostics-only switches do not change the unfold bytes.
NON_SEMANTIC_ENV = {"RHEO_OBSERVED_DEBUG"}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def semantic_env(env: dict[str, str] | None) -> dict[str, str]:
    source = os.environ if env is None else env
    return {
        key: value
        for key, value in sorted(source.items())
        if (key.startswith("RHEO_") or key.startswith("DZOG_"))
        and key not in NON_SEMANTIC_ENV
    }


def cache_key(
    gen: Path,
    bundle: Path,
    env: dict[str, str] | None,
    extra: list[str] | None = None,
    seed: Path | None = None,
    observed_only: bool = False,
) -> str:
    payload = {
        "version": CACHE_VERSION,
        "gen_sha256": sha256_file(gen),
        "bundle_sha256": sha256_file(bundle),
        "env": semantic_env(env),
        "extra": list(extra or []),
        "seed_sha256": sha256_file(seed) if seed is not None else None,
        "observed_only": bool(observed_only),
    }
    return hashlib.sha256(json.dumps(payload, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def unfold_scene(
    gen: Path,
    bundle: Path,
    out: Path,
    diagnostics: Path | None = None,
    env: dict[str, str] | None = None,
    timeout: float = 300.0,
    cwd: Path | None = None,
    use_cache: bool = True,
    cache_root: Path = DEFAULT_CACHE,
    seed: Path | None = None,
    observed_only: bool = False,
    extra: list[str] | None = None,
) -> tuple[int, str, str, float]:
    """Run or replay one unfold. Returns (rc, stdout, stderr, seconds)."""
    gen = Path(gen)
    bundle = Path(bundle)
    out = Path(out)
    if diagnostics is not None:
        diagnostics = Path(diagnostics)
        diagnostics.parent.mkdir(parents=True, exist_ok=True)
    out.parent.mkdir(parents=True, exist_ok=True)
    run_env = os.environ.copy() if env is None else dict(env)
    key = cache_key(gen, bundle, run_env, extra, Path(seed) if seed is not None else None, observed_only)
    entry = Path(cache_root) / key
    if use_cache and (entry / "unfolded.lvl").exists() and (entry / "log.txt").exists():
        shutil.copy2(entry / "unfolded.lvl", out)
        if diagnostics is not None and (entry / "diagnostics.json").exists():
            shutil.copy2(entry / "diagnostics.json", diagnostics)
        return 0, (entry / "log.txt").read_text(), "", 0.0

    with tempfile.TemporaryDirectory(prefix="unfold-", dir=str(Path(cache_root).parent if Path(cache_root).parent.exists() else None)) as scratch:
        scratch_dir = Path(scratch)
        temp_diag = scratch_dir / "diagnostics.json"
        cmd = [str(gen), "--unfold-scene", str(bundle), str(out)]
        if seed is not None:
            cmd += ["--seed", str(seed)]
        if observed_only:
            cmd.append("--observed-only")
        if extra:
            cmd += list(extra)
        if diagnostics is not None or use_cache:
            cmd += ["--diagnostics", str(temp_diag)]
        started = time.perf_counter()
        proc = subprocess.run(
            cmd, capture_output=True, text=True, timeout=timeout, cwd=cwd,
            env=run_env,
        )
        elapsed = time.perf_counter() - started
        log = proc.stdout + "\n" + proc.stderr
        if proc.returncode == 0 and out.exists() and use_cache:
            entry.mkdir(parents=True, exist_ok=True)
            shutil.copy2(out, entry / "unfolded.lvl")
            if temp_diag.exists():
                shutil.copy2(temp_diag, entry / "diagnostics.json")
            (entry / "log.txt").write_text(log)
            (entry / "meta.json").write_text(json.dumps({
                "schema": CACHE_VERSION,
                "gen_sha256": sha256_file(gen),
                "bundle_sha256": sha256_file(bundle),
                "seed_sha256": sha256_file(Path(seed)) if seed is not None else None,
                "observed_only": bool(observed_only),
                "env": semantic_env(run_env),
            }, indent=2) + "\n")
        if diagnostics is not None and temp_diag.exists():
            shutil.copy2(temp_diag, diagnostics)
        return proc.returncode, proc.stdout, proc.stderr, elapsed

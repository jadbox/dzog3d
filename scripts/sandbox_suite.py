#!/usr/bin/env python3
"""Concise synthetic progress dashboard: run all controlled sandboxes and core
tests, verify controls pass, and seal one suite digest."""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXAMPLES = [
    ("synthetic_world", "rheo-holomovement", "synthetic_world_sandbox"),
    ("synthetic_raster", "rheo-holomovement", "synthetic_raster_sandbox"),
    ("synthetic_partial", "rheo-holomovement", "synthetic_partial_raster_sandbox"),
    ("synthetic_multi_entity", "rheo-holomovement", "synthetic_multi_entity_sandbox"),
    ("synthetic_multi_entity_partial", "rheo-holomovement", "synthetic_multi_entity_partial_sandbox"),
    ("splat_projection", "rheo-holomovement", "support_splat_projection_sandbox"),
    ("splat_infinite", "rheo-holomovement", "support_splat_infinite_sandbox"),
    ("splat_biome", "rheo-holomovement", "support_splat_biome_sandbox"),
    ("contact_field_unfold", "rheo-holomovement", "contact_field_unfold_sandbox"),
    ("contact_field_production", "rheo-dzog", "contact_field_coherence_sandbox"),
]


def canonical_digest(payload: dict) -> str:
    body = {k: v for k, v in payload.items() if k not in ("digest", "created")}
    return hashlib.sha256(
        json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
    ).hexdigest()


def main() -> int:
    results = {}
    all_pass = True
    for label, package, example in EXAMPLES:
        proc = subprocess.run(
            ["cargo", "run", "--profile", "fast", "--quiet",
             "-p", package, "--example", example],
            cwd=ROOT, capture_output=True, text=True, timeout=300,
        )
        if proc.returncode != 0:
            results[label] = {"pass": False, "error": proc.stderr[-500:]}
            all_pass = False
            continue
        payload = json.loads(proc.stdout)
        results[label] = {
            "pass": bool(payload.get("pass")),
            "schema": payload.get("schema"),
            "digest": canonical_digest(payload),
        }
        all_pass &= bool(payload.get("pass"))
    core = subprocess.run(
        ["cargo", "test", "--profile", "fast", "-q", "-p", "rheo-holomovement"],
        cwd=ROOT, capture_output=True, text=True, timeout=300,
    )
    core_ok = core.returncode == 0
    all_pass &= core_ok
    report = {
        "schema": "rheo-sandbox-suite/1",
        "created": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "core_tests_pass": core_ok,
        "sandboxes": results,
        "pass": all_pass,
    }
    report["digest"] = canonical_digest(report)
    print(json.dumps(report, indent=2))
    return 0 if all_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())

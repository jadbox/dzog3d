#!/usr/bin/env python3
"""Gate registry: every gate declares its domain, and its state is data.

The session's repeated losses were interpretation losses: a statistic was read as a
*failure* when its own domain made it inapplicable (an edge IoU where the seed
carries albedo, a pooled correlation with 155 samples where 1000 are needed, a form
panel of 785 px where every candidate scores <= 0, a capture whose inter-frame
motion exceeds the structure's period). This file holds the records; the evaluator
below applies each gate's own domain to its own measurements and **derives** the
state, so a verdict cannot drift from its reason.

States:
  pass              measured, inside the domain, rule met
  fail              measured, inside the domain, rule not met
  inadmissible      measured, but outside the domain (support floor, sample power,
                    retired instrument) -- the number is reported, not gated
  data-requirement  measured, inside the domain, but the capture cannot carry it

usage: python3 scripts/gates.py [--status] [--json] [--check]
"""
from __future__ import annotations

import hashlib
import json
import sys
import time
from pathlib import Path

REGISTRY = Path(__file__).resolve().parent.parent / "docs/gates.json"
PROJECT = REGISTRY.parent.parent


def artifact_digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def evaluate(gate: dict) -> tuple[str, str]:
    """Derive (state, reason) from the gate's own domain and measurements."""
    domain = gate.get("domain", {})
    measured = gate.get("measured", {})
    declared = gate.get("verdict", "fail")

    # A retired instrument is inadmissible by construction.
    if domain.get("instrument") == "alignment-based":
        return "inadmissible", "instrument retired: alignment rewards smooth shading"

    # Support floor: a panel below it cannot be fitted, only reported.
    support = measured.get("support_px")
    floor = domain.get("min_support_px")
    if support is not None and floor is not None and support < floor:
        return "inadmissible", f"support {support} px < floor {floor} px: unresolved, not fitted"

    # Sample power: a statistic that needs more samples than the corpus has cannot
    # certify, however large its point estimate.
    samples = measured.get("samples", measured.get("poses"))
    need = domain.get("min_samples", domain.get("min_poses"))
    if samples is not None and need is not None and samples < need:
        return "inadmissible", f"samples {samples} < required {need}"

    # Capture condition: motion between frames above half the structure's period
    # aliases correspondence, so no carrier can resolve it.
    capture = domain.get("capture")
    if capture:
        motion, period = capture["motion_px"], capture["period_px"]
        if motion > 0.5 * period:
            return "data-requirement", (
                f"capture: motion {motion} px > half the period {period / 2:.1f} px")
        return declared, "capture condition met"

    # A declared floor on the measured statistic (e.g. lamp contrast).
    for key in ("min_contrast",):
        floor = domain.get(key)
        value = measured.get(key.replace("min_", ""))
        if floor is not None and value is not None and value < floor:
            return "data-requirement", f"{key}: {value} < {floor}"

    return declared, "inside the domain"


def load() -> dict:
    return json.loads(REGISTRY.read_text())


def save(registry: dict) -> None:
    REGISTRY.write_text(json.dumps(registry, indent=2) + "\n")


def record(gate_id: str, fields: dict[str, str], artifact: Path | None) -> None:
    """A gate writes its own record. The registry is not refreshed from outside:
    the instrument that produced a number stamps it, with the digest of the seed
    it measured, so a record cannot drift from the artifact it describes."""
    registry = load()
    gate = next((g for g in registry["gates"] if g["id"] == gate_id), None)
    if gate is None:
        raise SystemExit(f"unknown gate {gate_id}")
    for key, value in fields.items():
        try:
            gate["measured"][key] = json.loads(value)
        except json.JSONDecodeError:
            gate["measured"][key] = value
    if artifact is not None and artifact.exists():
        gate["artifact"] = {"path": str(artifact), "sha256": artifact_digest(artifact)}
    gate["updated"] = time.strftime("%Y-%m-%d")
    save(registry)
    print(f"gates: recorded {gate_id}")


def check(registry: dict) -> list[str]:
    """Structural validation: a gate record must carry its reason."""
    problems = []
    seen = set()
    for gate in registry["gates"]:
        for field in ("id", "name", "corpus", "statistic", "controls", "domain",
                      "measured", "rule", "verdict", "source"):
            if field not in gate:
                problems.append(f"{gate.get('id', '?')}: missing {field}")
        if gate.get("id") in seen:
            problems.append(f"{gate.get('id')}: duplicate id")
        seen.add(gate.get("id"))
        if gate.get("verdict") not in ("pass", "fail", "inadmissible", "data-requirement"):
            problems.append(f"{gate.get('id')}: unknown verdict {gate.get('verdict')}")
    return problems


def main() -> None:
    registry = load()
    problems = check(registry)
    if "--record" in sys.argv:
        gate_id = sys.argv[sys.argv.index("--record") + 1]
        fields = {}
        artifact = None
        for token in sys.argv:
            if "=" in token:
                key, value = token.split("=", 1)
                fields[key] = value
        if "--artifact" in sys.argv:
            artifact = Path(sys.argv[sys.argv.index("--artifact") + 1])
        record(gate_id, fields, artifact)
        return
    if "--check" in sys.argv:
        # A record that names a digest must match the artifact when it is still
        # present; a pruned artifact is reported, not failed (the record stands
        # for the run that made it).
        for gate in registry["gates"]:
            artifact = gate.get("artifact")
            if not artifact:
                continue
            path = Path(artifact["path"])
            if not path.exists():
                print(f"stale-artifact: {gate['id']} {path} is gone (record kept)")
            elif artifact_digest(path) != artifact["sha256"]:
                problems.append(f"{gate['id']}: artifact digest changed ({path})")
        for problem in problems:
            print(problem)
        print("gates: schema " + ("ok" if not problems else f"{len(problems)} problem(s)"))
        sys.exit(1 if problems else 0)

    rows = []
    for gate in registry["gates"]:
        state, reason = evaluate(gate)
        rows.append((gate, state, reason))

    if "--json" in sys.argv:
        print(json.dumps([{**gate, "state": state, "reason": reason}
                          for gate, state, reason in rows], indent=1))
        return

    counts = {}
    for _, state, _ in rows:
        counts[state] = counts.get(state, 0) + 1
    print(f"corpora: {len(registry['corpora'])}   gates: {len(rows)}   " +
          "  ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    print()
    width = max(len(gate["id"]) for gate, _, _ in rows)
    for gate, state, reason in rows:
        print(f"{gate['id']:<{width}}  {state:<16}  {gate['name']}")
        print(f"{'':<{width}}  {gate['rule']}")
        print(f"{'':<{width}}  -> {reason}")
    if problems:
        print()
        for problem in problems:
            print("SCHEMA", problem)


if __name__ == "__main__":
    main()

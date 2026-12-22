#!/usr/bin/env python3
"""P1 gate with live nulls and a digest check.

P1 asks whether the seed's surfaces are the first surface along the rays the
camera actually observed. A number alone certifies nothing: every run takes a
*null* that must fail. Three, all built here from the same evidence:

  shuffled-xyz    the point set permuted, the observations kept — the rays no
                  longer reach the points they were observed with
  identity-pose   every camera's rotation set to identity — the rays are wrong
                  while the point cloud and the poses' centres stay
  wrong-session   the observer poses carried by another session's rigid motion
                  (a half turn about the vertical through the cloud, plus a
                  translation), the geometry untouched

A control is only a control if it differs from the evidence, so each is hashed
and compared with the true file; an identical digest aborts the run (measured:
the v4 "wrongpose" file was byte-identical to the true evidence).

usage: python3 scripts/p1_gate.py <bundle> <evidence> <work> [--split holdout]
              [--primitives <json>]
"""
import hashlib
import json
import math
import subprocess
import sys
from pathlib import Path

RHEO = "target/fast/dzog-tool"
SHUFFLE_SEED = 2654435769


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()[:12]


def rotate(q, axis_angle):
    """Quaternion product q * r (r = half turn about the vertical)."""
    w, x, y, z = q
    rw, rx, ry, rz = axis_angle
    return [
        w * rw - x * rx - y * ry - z * rz,
        w * rx + x * rw + y * rz - z * ry,
        w * ry - x * rz + y * rw + z * rx,
        w * rz + x * ry - y * rx + z * rw,
    ]


def controls(evidence: dict, work: Path) -> dict[str, Path]:
    rng = __import__("random").Random(SHUFFLE_SEED)
    out = {}

    shuffled = json.loads(json.dumps(evidence))
    xyz = [point["xyz"] for point in shuffled["points"]]
    order = list(range(len(xyz)))
    rng.shuffle(order)
    if any(i == o for i, o in enumerate(order)):
        order = order[1:] + order[:1]
    for index, point in enumerate(shuffled["points"]):
        point["xyz"] = xyz[order[index]]
    path = work / "control_shuffled.json"
    path.write_text(json.dumps(shuffled))
    out["shuffled-xyz"] = path

    identity = json.loads(json.dumps(evidence))
    for camera in identity["cameras"]:
        camera["quaternion"] = [1.0, 0.0, 0.0, 0.0]
    path = work / "control_identity.json"
    path.write_text(json.dumps(identity))
    out["identity-pose"] = path

    # A half turn about the vertical through the cloud's centroid, then a shift.
    points = evidence["points"]
    centre = [
        sum(point["xyz"][i] for point in points) / max(len(points), 1) for i in range(3)
    ]
    half_turn = [0.0, 0.0, math.sin(math.pi / 2), 0.0]
    wrong = json.loads(json.dumps(evidence))
    shift = [0.0, 0.0, 1.5]
    for camera in wrong["cameras"]:
        c = camera["center"]
        d = [c[0] - centre[0], c[1] - centre[1], c[2] - centre[2]]
        camera["center"] = [-d[0] + centre[0] + shift[0], d[1] + centre[1], -d[2] + centre[2] + shift[2]]
        camera["quaternion"] = rotate(camera["quaternion"], half_turn)
    path = work / "control_wrong_session.json"
    path.write_text(json.dumps(wrong))
    out["wrong-session"] = path
    return out


def gate(bundle: Path, evidence: Path, split: str, primitives: Path | None) -> tuple[float, float]:
    command = [RHEO, "theme", "relations", "--bundle", str(bundle),
               "--evidence", str(evidence), "--split", split]
    if primitives:
        command += ["--primitives", str(primitives)]
    text = subprocess.run(command, capture_output=True, text=True)
    if text.returncode != 0:
        raise SystemExit(text.stderr.strip() or "gate failed")
    line = [l for l in text.stdout.splitlines() if "-> visibility" in l]
    if not line:
        raise SystemExit("gate printed no summary")
    import re
    match = re.search(r"visibility\s+\d+/\d+\s+=\s+([\d.]+).*?surface\s+\d+/\d+\s+=\s+([\d.]+)", line[-1])
    if not match:
        raise SystemExit(f"gate summary unparsed: {line[-1]}")
    visibility, surface = float(match.group(1)), float(match.group(2))
    return visibility, surface


def main() -> None:
    bundle, evidence_path, work = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    split = "holdout"
    primitives = None
    rest = sys.argv[4:]
    while rest:
        if rest[0] == "--split":
            split = rest[1]; rest = rest[2:]
        elif rest[0] == "--primitives":
            primitives = Path(rest[1]); rest = rest[2:]
        else:
            raise SystemExit(f"unknown option {rest[0]}")
    work.mkdir(parents=True, exist_ok=True)
    evidence = json.loads(evidence_path.read_text())
    true_digest = digest(evidence_path)
    runs = {"true": evidence_path}
    runs.update(controls(evidence, work))
    results = {}
    print(f"evidence {evidence_path.name} digest {true_digest}")
    for name, path in runs.items():
        control_digest = digest(path)
        if name != "true" and control_digest == true_digest:
            raise SystemExit(f"control {name} is byte-identical to the evidence: void")
        visibility, surface = gate(bundle, path, split, primitives)
        results[name] = (visibility, surface)
        print(f"  {name:14} digest {control_digest}  visibility {visibility:.3f}  surface {surface:.3f}")
    true = results["true"][0]
    pass_ = (true >= 0.50
             and true - results["shuffled-xyz"][0] >= 0.20
             and results["identity-pose"][0] <= 0.05
             and results["wrong-session"][0] <= 0.50)
    print(f"P1 {'PASS' if pass_ else 'FAIL'}  true {true:.3f}  "
          f"separation shuffled {true - results['shuffled-xyz'][0]:+.3f}  "
          f"identity {results['identity-pose'][0]:.3f}  "
          f"wrong-session {results['wrong-session'][0]:.3f}")


if __name__ == "__main__":
    main()

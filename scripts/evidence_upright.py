#!/usr/bin/env python3
"""Put an evidence frame upright: gravity becomes +Y.

A reconstruction's frame is arbitrary -- COLMAP has no up. The seed builder
describes a room from its floor, so it needs gravity on +Y, and without it the
observer-height gauge divides by a near-zero height and the room explodes
(measured: a 10-unit room became 490 units). The up is the dominant plane's
normal, oriented toward the observers, or the observers' own up when no plane
is given. One rotation for the points, the centres and the camera quaternions,
so the projection is unchanged.

usage: evidence_upright.py <evidence.json> <out.json>
       [--primitives <planes.json>] [--up x,y,z]
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

import numpy as np


def qmul(a, b):
    aw, ax, ay, az = a
    bw, bx, by, bz = b
    return np.array([
        aw * bw - ax * bx - ay * by - az * bz,
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
    ])


def qconj(q):
    return np.array([q[0], -q[1], -q[2], -q[3]])


def rotate(q, v):
    return qmul(qmul(q, np.array([0.0, *v])), qconj(q))[1:]


def main() -> None:
    source, out = Path(sys.argv[1]), Path(sys.argv[2])
    evidence = json.loads(source.read_text())
    up = None
    if "--up" in sys.argv:
        up = np.array([float(v) for v in sys.argv[sys.argv.index("--up") + 1].split(",")])
    elif "--primitives" in sys.argv:
        planes = json.loads(Path(sys.argv[sys.argv.index("--primitives") + 1]).read_text())
        planes = planes.get("planes", planes) if isinstance(planes, dict) else planes
        up = np.array(planes[0]["normal"], dtype=float)
    if up is None:
        # The observers' own up: a camera that does not roll carries gravity.
        ups = [rotate(np.array(camera["quaternion"], dtype=float), [0.0, 1.0, 0.0])
               for camera in evidence["cameras"]]
        up = np.mean(ups, axis=0)
    up = up / max(np.linalg.norm(up), 1.0e-9)
    centers = np.array([camera["center"] for camera in evidence["cameras"]], dtype=float)
    if float(np.mean(centers @ up)) < 0.0:
        up = -up  # gravity points away from the observers

    target = np.array([0.0, 1.0, 0.0])
    axis = np.cross(up, target)
    sine = float(np.linalg.norm(axis))
    cosine = float(np.clip(up @ target, -1.0, 1.0))
    if sine < 1.0e-9:
        q_up = np.array([1.0, 0.0, 0.0, 0.0]) if cosine > 0 else np.array([0.0, 1.0, 0.0, 0.0])
    else:
        angle = math.atan2(sine, cosine)
        axis = axis / sine
        q_up = np.array([math.cos(angle / 2.0), *(math.sin(angle / 2.0) * axis)])

    for point in evidence["points"]:
        point["xyz"] = rotate(q_up, point["xyz"]).tolist()
    for camera in evidence["cameras"]:
        camera["center"] = rotate(q_up, camera["center"]).tolist()
        camera["quaternion"] = qmul(np.array(camera["quaternion"], dtype=float),
                                    qconj(q_up)).tolist()
    evidence["window"] = f"{evidence.get('window', '')}; uprighted (up -> +Y)"
    out.write_text(json.dumps(evidence))
    print(f"upright: up {np.round(up, 3).tolist()} -> +Y, {len(evidence['cameras'])} cameras")


if __name__ == "__main__":
    main()

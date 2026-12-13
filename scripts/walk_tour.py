#!/usr/bin/env python3
"""Turn a walk plan into a smooth camera tour.

The walk planner emits one pose per support cell: efficient for the gate, but a
public tour wants constant speed and a real turn at the far end. This is a
presentation resampler, not a second walk: every frame lies on the planned
polyline, and the turn happens at the plan's own turnaround.

usage: scripts/walk_tour.py --poses walk.json --out tour.json [--start-pose p.json]
"""
import argparse
import json
import math
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--poses", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--start-pose")
ap.add_argument("--fps", type=float, default=24.0)
ap.add_argument("--speed", type=float, default=2.0, help="metres per second")
ap.add_argument("--lead", type=float, default=0.5, help="seconds from source pose to walk")
ap.add_argument("--hold", type=float, default=0.6, help="seconds held on the source page")
ap.add_argument("--turn", type=float, default=1.0, help="seconds to turn at the far end")
ap.add_argument("--court-orbit", type=float, default=0.0, help="seconds to look around the courtyard")
ap.add_argument("--tail", type=float, default=1.0, help="seconds held at the end")
ap.add_argument("--end-turn", type=float, default=1.2, help="seconds to face the pavilion at the end")
ap.add_argument("--trim-return", type=float, default=0.0, help="metres trimmed from the return near the start")
ap.add_argument("--fov", type=float, default=64.168556)
args = ap.parse_args()

poses = json.loads(Path(args.poses).read_text())
if not isinstance(poses, list) or len(poses) < 3:
    raise SystemExit("need a list of at least three poses")

def wrap(angle):
    while angle > math.pi:
        angle -= 2.0 * math.pi
    while angle < -math.pi:
        angle += 2.0 * math.pi
    return angle

def blend_yaw(a, b, t):
    return a + wrap(b - a) * t

def smooth(t):
    return t * t * (3.0 - 2.0 * t)

# The plan turns around at the point farthest from its start. A yaw jump is
# not the signal: a narrow gate or a post can turn the heading sharply while
# the walk is still outbound. The spatial extreme is the one turnaround.
origin = poses[0]["position"]
turn_at = max(
    range(len(poses)),
    key=lambda i: (poses[i]["position"][0] - origin[0]) ** 2
    + (poses[i]["position"][2] - origin[2]) ** 2,
)
if turn_at == 0:
    turn_at = len(poses) - 1

outbound = poses[: turn_at + 1]
inbound = poses[turn_at:]
one_way = len(inbound) <= 2
out_yaw = outbound[0]["yaw"]
back_yaw = inbound[0]["yaw"]
goal = outbound[-1]["position"]

frames = []
fov = args.fov

def push(position, yaw, pitch=0.0):
    frames.append({
        "position": [float(v) for v in position],
        "yaw": float(yaw),
        "pitch": float(pitch),
        "roll": 0.0,
        "fov_deg": float(fov),
    })

# A page is shown for a beat, then the walk begins. The registered pose is the
# identity frame; moving one millimetre off it is already the inferred page.
start = None
if args.start_pose:
    start = json.loads(Path(args.start_pose).read_text())
    for _ in range(max(1, round(args.hold * args.fps))):
        push(start["position"], start["yaw"], start.get("pitch", 0.0))

first = outbound[0]
lead = max(1, round(args.lead * args.fps))
for k in range(lead):
    t = smooth((k + 1) / lead)
    p = [start["position"][i] + (first["position"][i] - start["position"][i]) * t
         for i in range(3)] if start else first["position"]
    yaw = blend_yaw(start["yaw"], out_yaw, t) if start else out_yaw
    push(p, yaw, (start.get("pitch", 0.0) * (1.0 - t)) if start else 0.0)

def resample(leg, yaw):
    # One frame per fixed distance; the planner's cells are 0.5 m.
    step = args.speed / args.fps
    for i in range(len(leg) - 1):
        a = leg[i]["position"]
        b = leg[i + 1]["position"]
        dx, dz = b[0] - a[0], b[2] - a[2]
        length = math.hypot(dx, dz)
        n = max(1, round(length / step))
        for k in range(n):
            t = k / n
            push([a[0] + dx * t, a[1] + (b[1] - a[1]) * t, a[2] + dz * t], yaw)
    push(leg[-1]["position"], yaw)

def trim_end(leg, metres):
    """Drop the last `metres` of a leg, keeping the cut point exact."""
    if metres <= 0.0 or len(leg) < 2:
        return leg
    lengths = []
    total = 0.0
    for i in range(len(leg) - 1):
        a, b = leg[i]["position"], leg[i + 1]["position"]
        d = math.hypot(b[0] - a[0], b[2] - a[2])
        lengths.append(d)
        total += d
    keep = max(0.0, total - metres)
    out = [leg[0]]
    acc = 0.0
    for i, d in enumerate(lengths):
        if acc + d >= keep:
            t = 0.0 if d <= 1.0e-9 else (keep - acc) / d
            a, b = leg[i]["position"], leg[i + 1]["position"]
            out.append({
                **leg[i],
                "position": [a[j] + (b[j] - a[j]) * t for j in range(3)],
            })
            break
        out.append(leg[i + 1])
        acc += d
    return out

inbound = trim_end(inbound, args.trim_return)
resample(outbound, out_yaw)
if args.court_orbit > 0.0:
    # One and a half turns: a full look around the court, then face the return.
    orbit_frames = max(1, round(args.court_orbit * args.fps))
    for k in range(orbit_frames):
        t = smooth((k + 1) / orbit_frames)
        push(goal, out_yaw + 3.0 * math.pi * t)
else:
    turn_frames = max(1, round(args.turn * args.fps))
    for k in range(turn_frames):
        t = smooth((k + 1) / turn_frames)
        push(goal, blend_yaw(out_yaw, back_yaw, t))
resample(inbound, back_yaw)
# Close on the pavilion, not on the empty approach: the last page of the tour
# is the same distinction the first page held.
end_yaw = out_yaw if args.trim_return > 0.0 else back_yaw
if start is not None and args.trim_return <= 0.0:
    # A one-way reveal must not turn into the closed far hedge. Turn back down
    # the generated courts, toward the pavilion it came from.
    end_yaw = out_yaw + math.pi if one_way else start["yaw"]
    end_turn_frames = max(1, round(args.end_turn * args.fps))
    for k in range(end_turn_frames):
        t = smooth((k + 1) / end_turn_frames)
        push(inbound[-1]["position"], blend_yaw(back_yaw, end_yaw, t))
for _ in range(max(1, round(args.tail * args.fps))):
    push(inbound[-1]["position"], end_yaw)

Path(args.out).write_text(json.dumps(frames, separators=(",", ":")))
print(
    f"tour: {len(frames)} frames, {len(frames) / args.fps:.1f} s, "
    f"out {out_yaw:.2f} back {back_yaw:.2f}, turn at index {turn_at}, "
    f"start {'observed' if start else 'walk'}"
)

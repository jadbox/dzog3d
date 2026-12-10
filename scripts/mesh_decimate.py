#!/usr/bin/env python3
"""DMESH3 -> DMESH3 by greedy shortest-edge collapse.

Stride-1 fused surface is 4.67M tris; the renderer cap is 1.4M. Plain
resampling (stride 2) wastes triangles on flat areas. Edge collapse
concentrates the budget where the surface curves: shortest edges first,
attributes averaged at the collapsed vertex.

usage: mesh_decimate.py <in.bin> <out.bin> [--target 1350000]
DMESH3 in/out (see mesh_v3.py).
"""
import struct, sys, time
from pathlib import Path
import numpy as np

SRC, OUT = sys.argv[1], sys.argv[2]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
TARGET = int(arg("--target", 1_350_000))

raw = Path(SRC).read_bytes()
assert raw[:6] == b"DMESH3", raw[:6]
vc, tc = struct.unpack_from("<2I", raw, 6)
verts = np.frombuffer(raw, dtype="<f4", count=vc * 9, offset=14).reshape(vc, 9).astype(np.float64)
tris = np.frombuffer(raw, dtype="<u4", offset=14 + vc * 36).reshape(tc, 3).copy()
print(f"in: {vc} verts {tc} tris -> target {TARGET}", flush=True)

t0 = time.time()
# unique edges sorted by length
e = np.concatenate([tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]])
e.sort(axis=1)
key = e[:, 0].astype(np.int64) * vc + e[:, 1]
uniq_key, first_idx = np.unique(key, return_index=True)
ea = (uniq_key // vc).astype(np.int64)
eb = (uniq_key % vc).astype(np.int64)
el = np.linalg.norm(verts[ea] - verts[eb], axis=1)
order = np.argsort(el, kind="stable")
ea, eb = ea[order], eb[order]
print(f"{len(ea)} unique edges sorted in {time.time()-t0:.0f}s", flush=True)

parent = np.arange(vc, dtype=np.int64)
alive = np.ones(vc, dtype=bool)
acc = verts.copy()          # attribute sums at root
cnt = np.ones(vc, dtype=np.float64)

def find(x):
    while parent[x] != x:
        parent[x] = parent[parent[x]]
        x = parent[x]
    return int(x)

need_collapses = max(0, (tc - TARGET) // 2)
done = 0
t0 = time.time()
for a0, b0 in zip(ea.tolist(), eb.tolist()):
    if done >= need_collapses:
        break
    ra, rb = find(a0), find(b0)
    if ra == rb or not alive[ra] or not alive[rb]:
        continue
    # collapse rb into ra (average attributes)
    acc[ra] += acc[rb]
    cnt[ra] += cnt[rb]
    parent[rb] = ra
    alive[rb] = False
    done += 1
    if done % 400_000 == 0:
        print(f"  {done} collapses {time.time()-t0:.0f}s", flush=True)
print(f"collapsed {done} edges in {time.time()-t0:.0f}s", flush=True)

roots = np.array([find(i) for i in range(vc)], dtype=np.int64)
avg = acc / cnt[:, None]
new_pos = avg[:, :3]
nt = roots[tris]
keep = (nt[:, 0] != nt[:, 1]) & (nt[:, 1] != nt[:, 2]) & (nt[:, 0] != nt[:, 2])
nt = nt[keep]
used, inverse = np.unique(nt.ravel(), return_inverse=True)
out_v = avg[used]
# renormalize normals
n = out_v[:, 6:9]
ln = np.linalg.norm(n, axis=1, keepdims=True)
out_v[:, 6:9] = np.where(ln > 1e-9, n / np.maximum(ln, 1e-9), np.array([0.0, 1.0, 0.0]))
out_t = inverse.reshape(-1, 3)
print(f"out: {len(out_v)} verts {len(out_t)} tris", flush=True)
with open(OUT, "wb") as f:
    f.write(b"DMESH3")
    f.write(struct.pack("<2I", len(out_v), len(out_t)))
    f.write(out_v.astype("<f4").tobytes())
    f.write(out_t.astype("<u4").tobytes())
print(f"wrote {OUT} {Path(OUT).stat().st_size/1e6:.1f} MB")

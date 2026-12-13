#!/usr/bin/env python3
"""One-support hybrid: observed DDENS2 + inferred forms in one density grid.

The observed reconstruction is a DDENS2 grid (rgb linear + mu occupancy). The
inferred extension is a scene record in its own frame. This tool transforms the
inferred forms into the observed frame, clears the observed carrier past the
photoreal registered path, stamps the inferred forms as occupied cells, and
bakes their radiance from the lit inferred reference views. The result is one
DDENS2 section, so the density march crosses the seam without a second carrier.

Measured on the film-run fit: the camera crosses film field -> inferred loggia
with continuous motion and no empty gap; the seam still shows cell melting and
blocky texture. This is a diagnostic, not a public artifact.

usage: hybrid_density.py [observed.bin] [inferred_scene.json] [refs_dir] [out.bin]
"""
import sys
import json, struct, math
import numpy as np
from pathlib import Path
from PIL import Image

args = sys.argv[1:]
OBS = Path(args[0]) if len(args) > 0 else Path('/tmp/opencode/981_unpack/sections/evidence__density.bin')
INF = Path(args[1]) if len(args) > 1 else Path('/tmp/opencode/shore_scene.json')
REFS = Path(args[2]) if len(args) > 2 else Path('/tmp/opencode/lit_refs')
OUT = Path(args[3]) if len(args) > 3 else Path('/tmp/opencode/density_radiance.bin')
raw = OBS.read_bytes()
assert raw[:6] == b'DDENS2'
dims = struct.unpack_from('<3I', raw, 6)
lo = struct.unpack_from('<3f', raw, 18)
vox = struct.unpack_from('<f', raw, 30)[0]
gain = struct.unpack_from('<f', raw, 34)[0]
nx, ny, nz = dims
old = np.frombuffer(raw[38:], dtype='<f4').reshape(nz, ny, nx, 4).transpose(2, 1, 0, 3).copy()
print('old', old.shape, 'lo', lo, 'vox', vox, 'gain', gain, 'hi', [lo[k]+dims[k]*vox for k in range(3)])

# The inferred 1052 scene frame -> observed 981 frame. The gate is at 22.4 m.
def pt(p):
    return np.array([-p[2] - 20.4, p[1] + 1.33, p[0]], float)

inf = json.load(open(INF))
forms = []
for p in inf.get('panels', []):
    if p['max'][2] > -22.4:
        continue
    a, b = pt(p['min']), pt(p['max'])
    mn = np.minimum(a, b); mx = np.maximum(a, b)
    forms.append(('box', mn, mx, np.array(p['albedo'][:3], float)))
for c in inf.get('capsules', []):
    if c.get('b', c.get('a'))[2] > -22.4:
        continue
    forms.append(('cap', pt(c['a']), pt(c['b']), np.array(c['color'][:3], float), float(c.get('radius', 0.05))))
for s in inf.get('spheres', []):
    if s['center'][2] > -22.4:
        continue
    forms.append(('sph', pt(s['center']), None, np.array(s['albedo'][:3], float), float(s['radius'])))
print('forms', len(forms))

# New bounds: cover the transformed extension and keep the observed grid.
ext = np.array([f[1] if f[0]!='sph' else f[1] for f in forms] + [f[2] for f in forms if f[2] is not None])
# simpler explicit max
xmax = lo[0] + dims[0] * vox
ymax = max([f[2][1] if f[0] != 'sph' else f[1][1] + f[4] for f in forms]) + 0.3
xmin = lo[0]; ymin = lo[1]; zmin = lo[2]
nx2 = nx
ny2 = int(math.ceil((ymax - ymin) / vox))
nz2 = nz
new = np.zeros((nx2, ny2, nz2, 4), np.float32)
new[:nx, :ny, :nz] = old
clear_i = int(math.ceil((1.98 - lo[0]) / vox))
# Inpaint the observed carrier's own holes in the seam band before clearing.
# The film field is sparse at a novel pose; a hole is the field's continuity,
# not an absence. Grow the nearest occupied surface into empty cells for up to
# three cells, inside the pavilion's floor/ceiling band.
band = np.zeros(nx2, bool)
band[int(math.ceil((1.2 - lo[0]) / vox)):clear_i] = True
y0 = int(math.ceil((0.0 - lo[1]) / vox))
y1 = int(math.ceil((3.7 - lo[1]) / vox))
band3 = band[:, None, None] & (np.arange(ny2)[None, :, None] >= y0) & (
    np.arange(ny2)[None, :, None] < y1
)
for _ in range(3):
    occ = new[..., 3] > 0
    filled = np.zeros(new.shape[:3], bool)
    acc = np.zeros(new.shape[:3] + (4,), np.float32)
    cnt = np.zeros(new.shape[:3], np.float32)
    for axis in range(3):
        for shift in (-1, 1):
            src = np.roll(new, shift, axis=axis)
            src_occ = np.roll(occ, shift, axis=axis)
            take = src_occ & band3
            acc[take] += src[take]
            cnt[take] += 1.0
            filled |= take
    fill = filled & ~occ & (cnt > 0)
    new[fill] = acc[fill] / cnt[fill][..., None]
    if not fill.any():
        break
# Clear the observed carrier at the inferred gate plane; the inferred extension
# owns x>=1.98 in the one support.
new[clear_i:, :, :, :] = 0.0
print('new', new.shape, 'xmax', round(xmax,2), 'ymax', round(ymax,2))

# stamp one support
rad = 1.45
hits = 0
marked = []
def mark(idx, rgb):
    global hits
    marked.append(idx)
    new[idx[0], idx[1], idx[2], :3] = np.maximum(new[idx[0], idx[1], idx[2], :3], rgb * rad)
    new[idx[0], idx[1], idx[2], 3] = max(new[idx[0], idx[1], idx[2], 3], 1.0 / vox)
    hits += 1

for form in forms:
    kind = form[0]
    if kind == 'box':
        _, mn, mx, rgb = form
        i0 = np.floor((mn - np.array(lo)) / vox - 0.6).astype(int)
        i1 = np.ceil((mx - np.array(lo)) / vox + 0.6).astype(int)
        i0 = np.maximum(i0, 0); i1 = np.minimum(i1, [nx2, ny2, nz2])
        if np.any(i1 <= i0):
            continue
        xs = np.arange(i0[0], i1[0]); ys = np.arange(i0[1], i1[1]); zs = np.arange(i0[2], i1[2])
        X, Y, Z = np.meshgrid(xs, ys, zs, indexing='ij')
        cx = lo[0] + (X + 0.5) * vox; cy = lo[1] + (Y + 0.5) * vox; cz = lo[2] + (Z + 0.5) * vox
        inside = (cx >= mn[0]-vox*0.65) & (cx <= mx[0]+vox*0.65) & (cy >= mn[1]-vox*0.65) & (cy <= mx[1]+vox*0.65) & (cz >= mn[2]-vox*0.65) & (cz <= mx[2]+vox*0.65)
        sel = np.where(inside)
        for a,b,c in zip(X[sel], Y[sel], Z[sel]):
            mark((int(a),int(b),int(c)), rgb)
    elif kind == 'cap':
        _, a, b, rgb, r = form
        mn = np.minimum(a,b) - r - vox; mx = np.maximum(a,b) + r + vox
        i0 = np.maximum(np.floor((mn - np.array(lo))/vox).astype(int), 0)
        i1 = np.minimum(np.ceil((mx - np.array(lo))/vox).astype(int), [nx2,ny2,nz2])
        if np.any(i1 <= i0): continue
        xs=np.arange(i0[0],i1[0]); ys=np.arange(i0[1],i1[1]); zs=np.arange(i0[2],i1[2])
        X,Y,Z=np.meshgrid(xs,ys,zs,indexing='ij')
        P=np.stack([lo[0]+(X+0.5)*vox, lo[1]+(Y+0.5)*vox, lo[2]+(Z+0.5)*vox],axis=-1)
        AB=b-a; L2=float(AB@AB)
        if L2<1e-9:
            D=np.linalg.norm(P-a,axis=-1)
        else:
            t=np.clip(((P-a)@AB)/L2,0,1); Q=a+t[...,None]*AB; D=np.linalg.norm(P-Q,axis=-1)
        sel=np.where(D <= r+vox*0.75)
        for i,j,k in zip(X[sel],Y[sel],Z[sel]):
            mark((int(i),int(j),int(k)),rgb)
    else:
        _, c, _, rgb, r = form
        mn=c-r-vox; mx=c+r+vox
        i0=np.maximum(np.floor((mn-np.array(lo))/vox).astype(int),0)
        i1=np.minimum(np.ceil((mx-np.array(lo))/vox).astype(int),[nx2,ny2,nz2])
        if np.any(i1<=i0): continue
        xs=np.arange(i0[0],i1[0]); ys=np.arange(i0[1],i1[1]); zs=np.arange(i0[2],i1[2])
        X,Y,Z=np.meshgrid(xs,ys,zs,indexing='ij')
        cx=lo[0]+(X+0.5)*vox; cy=lo[1]+(Y+0.5)*vox; cz=lo[2]+(Z+0.5)*vox
        D=np.sqrt((cx-c[0])**2+(cy-c[1])**2+(cz-c[2])**2)
        sel=np.where(D<=r+vox*0.75)
        for i,j,k in zip(X[sel],Y[sel],Z[sel]):
            mark((int(i),int(j),int(k)),rgb)
print('stamped cells',hits)

# Bake the inferred cells from the lit inferred loggia: eight 1080p reference
# views along the 1052 extension. The cell is a 3D point; average the two
# nearest views that see it, linearize, and use that radiance in the one
# support. Averaging two views removes the single-view melting edge.
refs=[]
for idx, z0 in enumerate([-22.4,-24.0,-26.0,-28.0,-30.0,-32.0,-34.0,-36.0]):
    im=np.asarray(Image.open(REFS / f'frame_{idx:04d}.png').convert('RGB'),float)/255.0
    lin=np.where(im<=0.04045, im/12.92, ((im+0.055)/1.055)**2.4)
    refs.append((np.array([0.0,0.39,z0]),lin))
fov=64.0; W=1920; H=1080
fx=(H*0.5)/math.tan(math.radians(fov)*0.5); fy=fx
baked=0
for (i,j,k) in marked:
    if new[i,j,k,3] <= 0: continue
    cx=lo[0]+(i+0.5)*vox; cy=lo[1]+(j+0.5)*vox; cz=lo[2]+(k+0.5)*vox
    # inverse 981 -> 1052: x'=z, y'=y-1.33, z'=-x-20.4
    p=np.array([cz, cy-1.33, -cx-20.4])
    samples=[]
    for pos,img in refs:
        rel=p-pos
        z=-rel[2]
        if z<=0.05: continue
        u=W*0.5 - fx*rel[0]/z
        v=H*0.5 + fy*rel[1]/z
        if not (0<=u<W-1 and 0<=v<H-1): continue
        samples.append((z, img[int(v),int(u)]))
    if samples:
        samples.sort(key=lambda item: item[0])
        new[i,j,k,:3]=np.mean([c for _,c in samples[:2]],axis=0)
        baked+=1
print('baked cells',baked,'of',len(marked))

# Smooth the inferred radiance across the seam. A per-view bake changes tone
# cell to cell; a local mean of occupied neighbours is the seam's continuity.
xs = lo[0] + (np.arange(nx2) + 0.5) * vox
seam_x = xs < 3.2
for _ in range(2):
    occ = new[..., 3] > 0
    acc = np.zeros(new.shape[:3] + (3,), np.float32)
    cnt = np.zeros(new.shape[:3], np.float32)
    for axis in range(3):
        for shift in (-1, 1):
            src = np.roll(new[..., :3], shift, axis=axis)
            src_occ = np.roll(occ, shift, axis=axis)
            take = occ & src_occ
            acc[take] += src[take]
            cnt[take] += 1.0
    m = (cnt > 0) & occ & seam_x[:, None, None]
    new[m, :3] = (new[m, :3] + acc[m] / cnt[m][:, None]) * 0.5

# Dilate rgb one cell into the empty shell so the trilinear crossing keeps colour.
occ = new[...,3] > 0
for axis in range(3):
    for shift in (-1,1):
        src = np.roll(new, shift, axis=axis)
        src_occ = np.roll(occ, shift, axis=axis)
        take = occ & ~src_occ
        # copy colour where the neighbour has colour but this cell is empty is the opposite;
        # we want empty cells next to occupied to inherit the occupied colour.
        take = ~occ & src_occ
        new[take, :3] = src[take, :3]

out = bytearray()
out += b'DDENS2'
out += struct.pack('<3I', nx2, ny2, nz2)
out += struct.pack('<3f', *lo)
out += struct.pack('<f', vox)
out += struct.pack('<f', gain)
data = new.transpose(2,1,0,3).reshape(-1).astype('<f4').tobytes()
out += data
OUT.write_bytes(out)
print('wrote', len(out), 'bytes')

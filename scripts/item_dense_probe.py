"""Probe: lift the Q1 ammo box through the measured dense depth.

The ammo box's 4-frame template track is unprojected at the median dense depth
in a 7x7 window. Measured: z 9.5 -> 7.3 as the camera approaches, the 3-D points
agree to 0.12 units (a static item), and the constant-point reprojection is
6.16 px (13.6/5.9/6.4/3.1). The depth is coherent; the residual is the 4-frame
template jitter (526->566->599->571). A denser/cleaner item track is the path
to the 2 px gate.
"""
import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'
ev=json.loads((D/'evidence.json').read_text()); sc=M.bundle_scene(Path('/tmp/opencode/q1_long_fixed.rheob'),Path('/tmp/opencode/item_u'))
frame=M.Frame.of(sc); K=json.loads((Path('/tmp/opencode/q1_dense_ev.json')).read_text())['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); DW,DH=int(K['width']),int(K['height'])
cams=M.cameras(ev,frame,'all'); track=json.loads(Path('/tmp/opencode/ammo_track.json').read_text())
def read_depth(name):
    raw=(DEN/(name+'.photometric.bin')).read_bytes(); pos=0
    for _ in range(3): pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3])
    return np.frombuffer(raw[pos:pos+w*h*4],np.float32).reshape(h,w)
rows=[]
for s in track:
    name=s['frame']; c=cams.get(name)
    if c is None: continue
    dep=read_depth(name); u,v=s['cx'],s['cy']; wi,wj=int(u),int(v)
    win=dep[max(0,wj-3):wj+4, max(0,wi-3):wi+4]; vals=win[np.isfinite(win)&(win>0.05)]
    if len(vals)<6: print(name,'no dense'); continue
    z=float(np.median(vals)); q=next(x for x in ev['cameras'] if x['name']==name)['quaternion']; R=M.quat_rotation(q)
    C=np.array(next(x for x in ev['cameras'] if x['name']==name)['center'],float)
    p_ev=C+z*(R.T@np.array([(u-cx)/fx,(v-cy)/fy,1.0])); P=(frame.scale*(p_ev@frame.rotation.T-frame.origin)).reshape(3)
    rows.append((name,P,np.array([u,v]),z))
print('valid',len(rows))
for n,P,pix,z in rows: print(' ',n,'z %.2f'%z,np.round(P,2))
if len(rows)>=3:
    X=np.mean([r[1] for r in rows],0); errs=[]
    for n,P,pix,z in rows:
        c=cams[n]; u,v,_=M.project(X[None,:],c,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
        errs.append(float(np.hypot(u[0]-pix[0],v[0]-pix[1])))
    print('constant-point reprojection median %.2f px'%np.median(errs),[round(e,1) for e in errs])
    print('3-D spread %.2f units'%float(np.max(np.linalg.norm(np.array([r[1] for r in rows])-X,axis=1))))

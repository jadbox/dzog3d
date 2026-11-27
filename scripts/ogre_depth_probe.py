"""Probe: does the measured PatchMatch depth lift the Q1 Ogre's support?

Reads the dense depth at the Ogre's foot pixel (raw and a robust band) and
fits the 3-D foot track. Measured: the points scatter over ~1.9 units
(f_0009 2.9 vs f_0011 1.1) and the constant-point reprojection is 26.2 px,
worse than the local-support plane's 9.3 px. A 2-D sprite has no measured
surface at its own pixels; the MVS stereo sees the moving sprite/background,
not the platform. The local support plane stands.
"""
import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'
audit=json.loads((D/'audit.json').read_text()); ev=json.loads((D/'evidence.json').read_text())
sc=M.bundle_scene(Path('/tmp/opencode/q1w30_local2.rheob'), Path('/tmp/opencode/ogre_depth_u'))
frame=M.Frame.of(sc); K=json.loads((Path('/tmp/opencode/q1_dense_ev.json')).read_text())['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); DW,DH=int(K['width']),int(K['height'])
cams=M.cameras(ev,frame,'all'); names=sorted(p.name for p in (D/'frames').glob('*.png'))
act=audit['actors'][0]
def read_depth(name):
    raw=(DEN/(name+'.photometric.bin')).read_bytes(); pos=0
    for _ in range(3): pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3])
    return np.frombuffer(raw[pos:pos+w*h*4],np.float32).reshape(h,w)
rows=[]
for s in act['track']:
    f=s['frame']; name=names[f]
    if name not in cams: continue
    x0,y0,x1,y1=s['bbox']; u=(0.5*(x0+x1))*DW/320; v=y1*DH/180
    dep=read_depth(name); wi,wj=int(np.clip(u,0,DW-1)),int(np.clip(v,0,DH-1))
    win=dep[min(DH-1,wj+1):min(DH,wj+9), max(0,wi-15):min(DW,wi+16)]
    vals=win[np.isfinite(win)&(win>0.05)]
    z=float(np.median(vals)) if len(vals)>=16 else 0.0
    if not (np.isfinite(z) and z>0.05):
        print(name,'invalid depth'); continue
    c=cams[name]; q=next(x for x in ev['cameras'] if x['name']==name)['quaternion']
    R=M.quat_rotation(q)
    ray=np.array([(u-cx)/fx,(v-cy)/fy,1.0])
    p_ev=np.array(next(x for x in ev['cameras'] if x['name']==name)['center'],float)+z*(R.T@ray)
    P=(frame.scale*(p_ev@frame.rotation.T-frame.origin)).reshape(3)
    rows.append((f,name,P,np.array([u,v])))
print('valid depth samples',len(rows),'of',len(act['track']))
for f,name,P,pix in rows: print('  %s depth-point %s'%(name, np.round(P,2)))
# round-trip check on the first sample
f,name,P,pix=rows[0]; cam=cams[name]
u,v,_=M.project(P[None,:],cam,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
print('round-trip first: pixel %s -> projected %s'%(np.round(pix,1), np.round([u[0],v[0]],1)))
if len(rows)>=3:
    P=np.array([r[2] for r in rows]); pix=np.array([r[3] for r in rows])
    C=P.mean(0)
    errs=[]
    for j,(f,name,_,p) in enumerate(rows):
        cam=cams[name]; u,v,_=M.project(C[None,:],cam,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
        errs.append(float(np.hypot(u[0]-p[0],v[0]-p[1])))
    print('constant-point reprojection median %.1f px  (near-body was 9.3 px)'%np.median(errs))
    print('  per frame',[round(e,1) for e in errs])
    # line/constant velocity leave-one-out
    ts=np.array([r[0] for r in rows],float); ts=(ts-ts.mean())/max(np.ptp(ts),1)
    A=np.stack([np.ones_like(ts),ts],1); sol,*_=np.linalg.lstsq(A,P,rcond=None)
    loo=[]
    for j in range(len(rows)):
        keep=[i for i in range(len(rows)) if i!=j]
        s2,*_=np.linalg.lstsq(A[keep],P[keep],rcond=None)
        X=np.array([s2[0,c]+s2[1,c]*ts[j] for c in range(3)])
        cam=cams[rows[j][1]]; u,v,_=M.project(X[None,:],cam,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
        loo.append(float(np.hypot(u[0]-rows[j][3][0],v[0]-rows[j][3][1])))
    print('line leave-one-out median %.1f px'%np.median(loo), [round(e,1) for e in loo])

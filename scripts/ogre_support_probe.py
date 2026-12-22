"""Probe: fit the Ogre's support from the measured depth in a ring around it.

The ring is a band just below the feet, outside the sprite bbox; the support
depth is its 25th percentile. Measured on the Q1 w30 window: the ring reads
z 4.7-6.8 (the lower floor/background, not the narrow raised plinth), so the
foot reprojection is 45.6 px (constant) and the centroid 26.5 px, worse than
the local-support plane's 9.3 px. The plinth is not observed by the dense stereo
around the sprite; the local plane stands.
"""
import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'
audit=json.loads((D/'audit.json').read_text()); ev=json.loads((D/'evidence.json').read_text())
sc=M.bundle_scene(Path('/tmp/opencode/q1w30_local2.rheob'), Path('/tmp/opencode/ogre_sup_u'))
frame=M.Frame.of(sc); K=json.loads((Path('/tmp/opencode/q1_dense_ev.json')).read_text())['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); DW,DH=int(K['width']),int(K['height'])
cams=M.cameras(ev,frame,'all'); names=sorted(p.name for p in (D/'frames').glob('*.png'))
act=audit['actors'][0]
def read_depth(name):
    raw=(DEN/(name+'.photometric.bin')).read_bytes(); pos=0
    for _ in range(3): pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3])
    return np.frombuffer(raw[pos:pos+w*h*4],np.float32).reshape(h,w)
# physical up in the seed world (the lift's own rule)
down=np.zeros(3)
for c in ev['cameras']:
    down+=M.quat_rotation(c['quaternion']).T@np.array([0,1,0.0])
down/=np.linalg.norm(down); up_w=frame.rotation@(-down); up_w/=np.linalg.norm(up_w)
tan_v=K['height']/(2*K['fy'])
samples=[]
for s in act['track']:
    f=s['frame']; name=names[f]
    if name not in cams: continue
    x0,y0,x1,y1=[v*3 for v in s['bbox']]; u=0.5*(x0+x1); v=y1
    dep=read_depth(name)
    # ring: a band below the feet, outside the sprite bbox; exclude the bbox
    yy0,yy1=int(y1)+2,int(y1)+14; xx0,xx1=int(x0)-8,int(x1)+8
    band=dep[max(0,yy0):min(DH,yy1), max(0,xx0):min(DW,xx1)]
    vals=band[np.isfinite(band)&(band>0.05)]
    if len(vals)<8: continue
    z=float(np.percentile(vals,25))
    q=next(x for x in ev['cameras'] if x['name']==name)['quaternion']; R=M.quat_rotation(q)
    C=np.array(next(x for x in ev['cameras'] if x['name']==name)['center'],float)
    ray=np.array([(u-cx)/fx,(v-cy)/fy,1.0])
    p_ev=C+z*(R.T@ray); P=(frame.scale*(p_ev@frame.rotation.T-frame.origin)).reshape(3)
    c=cams[name]; Dst=float(np.linalg.norm(P-c.position))
    H=2*Dst*tan_v*(y1-y0)/DH
    centroid=P+0.5*H*up_w
    pix=np.array([s['x']*960/320, s['y']*540/180])
    samples.append((f,name,P,centroid,pix,z))
print('samples',len(samples))
for f,name,P,ce,pix,z in samples: print('  %s z %.2f foot %s'%(name,z,np.round(P,2)))
def loo(points):
    P=np.array([s[points] for s in samples]); ts=np.array([s[0] for s in samples],float); ts=(ts-ts.mean())/max(np.ptp(ts),1)
    A=np.stack([np.ones_like(ts),ts],1); A=np.stack([np.ones_like(ts),ts],1)
    errs=[]
    for j in range(len(samples)):
        keep=[i for i in range(len(samples)) if i!=j]
        sol,*_=np.linalg.lstsq(A[keep],P[keep],rcond=None)
        X=np.array([sol[0,c]+sol[1,c]*ts[j] for c in range(3)])
        cam=cams[samples[j][1]]; u,v,_=M.project(X[None,:],cam,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
        errs.append(float(np.hypot(u[0]-samples[j][4][0],v[0]-samples[j][4][1])))
    return np.median(errs), errs
for label,idx in (('foot',2),('centroid',3)):
    m,e=loo(idx); print('%s line LOO median %.1f px'%(label,m),[round(x,1) for x in e])
# constant point
for label,idx in (('foot',2),('centroid',3)):
    P=np.array([s[idx] for s in samples]); C=P.mean(0); errs=[]
    for j,s in enumerate(samples):
        cam=cams[s[1]]; u,v,_=M.project(C[None,:],cam,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
        errs.append(float(np.hypot(u[0]-s[4][0],v[0]-s[4][1])))
    print('%s constant median %.1f px'%(label,np.median(errs)))
print('reference near-body (local plane, centroid) 9.3 px; body gate 2 px')

"""Probe: fit the ledge under the ammo box's base from the SfM points.

The same law the actor lift uses: a horizontal slab from the points within 0.25
of the base rays. Measured: 1,048 points, heights -2.30..-1.59, the peak slab
at 1.602 (239 inliers), and 0 base hits within 0.2-15. The plane is the wall at
the camera height, not a ledge: the 0.85 px item track is the wall's stability
behind the sprite. MVS reconstructs the world, not a 2-D billboard.
"""
import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'
ev=json.loads((D/'evidence.json').read_text()); sc=M.bundle_scene(Path('/tmp/opencode/q1_long_fixed.rheob'),Path('/tmp/opencode/item_sup_u'))
frame=M.Frame.of(sc); K=json.loads((Path('/tmp/opencode/q1_dense_ev.json')).read_text())['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); W,H=960,540
cams=M.cameras(ev,frame,'all'); names=sorted(p.name for p in (D/'frames').glob('*.png'))
pts=frame.scale*(np.array([q['xyz'] for q in ev['points']],float)@frame.rotation.T-frame.origin)
down=np.zeros(3)
for c in ev['cameras']: down+=M.quat_rotation(c['quaternion']).T@np.array([0,1,0.0])
down/=np.linalg.norm(down); up=frame.rotation@(-down); up/=np.linalg.norm(up)
# refined box centres; base = centre + half the template height
track=[('f_0036.png',506,276),('f_0037.png',565,277),('f_0038.png',598,278)]
def ray(name,u,v):
    c=cams[name]
    d=c.to_camera.T@np.array([(u-cx)/fx,(v-cy)/fy,1.0]); d/=np.linalg.norm(d)
    return c.position,d
base=[(n,u,v+22) for n,u,v in track]
rays=[ray(n,u,v) for n,u,v in base]
near=np.zeros(len(pts),bool)
for (C,d) in rays:
    V=pts-C; t=V@d; perp=np.linalg.norm(V-t[:,None]*d,axis=1)
    near|=(t>0.3)&(t<15)&(perp<0.25)
h=(pts[near]@up)
print('near points',int(near.sum()),'height range %.2f..%.2f'%(h.min(),h.max()) if len(h) else 'none')
if len(h)>=32:
    lo,hi=h.min(),h.max(); width=max((hi-lo)/48,1e-4)
    counts,edges=np.histogram(h,bins=48,range=(lo,hi))
    peak=int(np.argmax(counts)); centre=lo+(peak+0.5)*width
    inl=h[np.abs(h-centre)<=width]
    plane=float(np.median(inl)) if len(inl)>=24 else None
    print('peak bin %d  centre %.3f  inliers %d  plane %s'%(peak,centre,len(inl),plane))
    if plane is not None:
        hits=[]
        for C,d in rays:
            den=float(up@d)
            if abs(den)<1e-6: continue
            t=(plane-float(up@C))/den
            if 0.2<t<15: hits.append(C+t*d)
        print('base hits',len(hits),'of',len(rays))
        if len(hits)>=3:
            X=np.mean(hits,0)
            errs=[]
            for (n,u,v),C,d in zip(base,rays):
                c=cams[n]; uu,vv,_=M.project(X[None,:],c,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
                errs.append(float(np.hypot(uu[0]-u,vv[0]-v)))
            print('support-plane base reprojection median %.2f px'%np.median(errs),[round(e,1) for e in errs])
            print('spread %.3f units'%float(np.max(np.linalg.norm(np.array(hits)-X,axis=1))))

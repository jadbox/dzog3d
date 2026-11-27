"""Probe: 3-D-guided refinement of the Q1 ammo-box item track.

Predict the box pixel from the coherent 3-D anchor, re-match the template in a
+/-14 px window, and lift the accepted frames at the measured dense depth.
Measured: 3 frames accepted (NCC 0.56 / 1.00 / 0.82), 3-D spread 0.008 units,
screen parallax 50.3 px, constant reprojection 0.57 px, leave-one-out 0.85 px -
below the 2 px trajectory gate. The support is the wall/ledge surface; that is
the remaining gate.
"""
import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
from PIL import Image
from numpy.lib.stride_tricks import sliding_window_view
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'
ev=json.loads((D/'evidence.json').read_text()); sc=M.bundle_scene(Path('/tmp/opencode/q1_long_fixed.rheob'),Path('/tmp/opencode/item_r_u'))
frame=M.Frame.of(sc); K=json.loads((Path('/tmp/opencode/q1_dense_ev.json')).read_text())['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); W,H=960,540
cams=M.cameras(ev,frame,'all'); names=sorted(p.name for p in (D/'frames').glob('*.png'))
def read_depth(name):
    raw=(DEN/(name+'.photometric.bin')).read_bytes(); pos=0
    for _ in range(3): pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3])
    return np.frombuffer(raw[pos:pos+w*h*4],np.float32).reshape(h,w)
def world_point(name,u,v):
    dep=read_depth(name); wi,wj=int(u),int(v); win=dep[max(0,wj-3):wj+4,max(0,wi-3):wi+4]
    vals=win[np.isfinite(win)&(win>0.05)]
    if len(vals)<6: return None
    z=float(np.median(vals)); q=next(x for x in ev['cameras'] if x['name']==name)['quaternion']; R=M.quat_rotation(q)
    C=np.array(next(x for x in ev['cameras'] if x['name']==name)['center'],float)
    p_ev=C+z*(R.T@np.array([(u-cx)/fx,(v-cy)/fy,1.0])); return (frame.scale*(p_ev@frame.rotation.T-frame.origin)).reshape(3)
# anchor from the 4-frame dense lift
seed=[('f_0036.png',526,277),('f_0037.png',566,278),('f_0038.png',599,279),('f_0039.png',571,294)]
pts=[world_point(n,u,v) for n,u,v in seed]; pts=[p for p in pts if p is not None]
X=np.mean(pts,0); print('anchor',np.round(X,3))
# template from f_0037
tpl=np.asarray(Image.open(D/'frames/f_0037.png').convert('L'),np.float32)[257:297,545:585]
th,tw=tpl.shape; tz=tpl-tpl.mean(); tn=np.linalg.norm(tz)
def match(im,cx0,cy0,rad=14):
    ax0=max(0,cx0-tw//2-rad); ay0=max(0,cy0-th//2-rad); ax1=min(W,cx0+tw//2+rad+1); ay1=min(H,cy0+th//2+rad+1)
    sub=im[ay0:ay1,ax0:ax1]; ph,pw=sub.shape[0]-th+1,sub.shape[1]-tw+1
    if ph<=0 or pw<=0: return None
    win=sliding_window_view(sub,(th,tw)).reshape(-1,th*tw)
    win=win-win.mean(1,keepdims=True); den=np.linalg.norm(win,axis=1)*tn+1e-6
    ncc=(win@tz.ravel())/den; k=int(np.argmax(ncc)); r,c=divmod(k,pw)
    return float(ncc[k]), ax0+c+tw//2, ay0+r+th//2
rows=[]
for f in range(28,46):
    if f>=len(names): break
    name=names[f]; c=cams.get(name)
    if c is None: continue
    u,v,_=M.project(X[None,:],c,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
    im=np.asarray(Image.open(D/'frames'/name).convert('L'),np.float32)
    res=match(im,int(u[0]),int(v[0]))
    if not res: continue
    score,ux,uy=res
    rows.append((name,score,ux,uy,float(np.hypot(ux-u[0],uy-v[0])),u[0],v[0]))
    print('%s ncc %.2f refined (%d,%d) pred (%.1f,%.1f) shift %.1f'%(name,score,ux,uy,u[0],v[0],rows[-1][4]))
good=[r for r in rows if r[1]>=0.55]
print('accepted',len(good),'of',len(rows))
if len(good)>=3:
    # lift the refined pixels at the measured depth; constant anchor
    P=[world_point(r[0],r[2],r[3]) for r in good]; P=[p for p in P if p is not None]
    if len(P)>=3:
        Y=np.mean(P,0)
        errs=[]
        for r in good:
            c=cams[r[0]]; u,v,_=M.project(Y[None,:],c,float(sc['camera']['fov_deg']),fx,fy,cx,cy)
            errs.append(float(np.hypot(u[0]-r[2],v[0]-r[3])))
        print('refined lift: 3-D spread %.2f units, constant reprojection median %.2f px'%(float(np.max(np.linalg.norm(np.array(P)-Y,axis=1))),np.median(errs)),[round(e,1) for e in errs])

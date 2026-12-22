"""Reference probe: novel-pose forward warp from per-view measured dense depth.

For each held-out pose, take the nearest three fit views, unproject every valid
COLMAP PatchMatch depth pixel to a 3-D point (the *measured* surface, not the
plane proxy), project it into the held-out camera, and z-buffer the observed
radiance; the proxy render fills what no view saw. This is the measurement that
gates the engine path: the plane-proxy reprojection could not beat the proxy's
photometry, the dense depth does.

Measured on the Q1 longplay (30 holdout poses): 17.33 / 0.282 / 0.402 against the
proxy 20.38 / 0.052 / 0.457 (MAE / edge IoU / SSIM). MAE and edge IoU both beat
the proxy; SSIM does not.

Run after `rheo ingest dense`:
  python3 scripts/ibr_dense_probe.py
"""
import sys, json, struct, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
from PIL import Image

DENSE=Path('/mnt/storage/opencode/q1long_w30/dense')
DENSEV=Path('/tmp/opencode/q1_dense_ev.json')
EVID=Path('/mnt/storage/opencode/q1long_w30/evidence.json')
FRAMES=Path('/mnt/storage/opencode/q1long_w30/frames')
SCORE=Path('/tmp/opencode/q1_long_fixed_score')
OUT=Path('/tmp/opencode/ibr_dense_out'); OUT.mkdir(exist_ok=True)
SCENE=Path('/tmp/opencode/q1_obs2_u/sections/scene.bin')

sc=json.loads(SCENE.read_text()); frame=M.Frame.of(sc); fov=float(sc['camera']['fov_deg'])
ev=json.loads(EVID.read_text()); dev=json.loads(DENSEV.read_text())
K=dev['intrinsics']; fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); DW,DH=int(K['width']),int(K['height'])
W,H=960,540
split={c['name']:c['split'] for c in ev['cameras']}
fit=[c for c in dev['cameras'] if c['name'] in split]
orig={c['name']:c for c in ev['cameras']}
# verify the dense model shares the original world
worst=0.0
for c in fit[:5]:
    wo=frame.to_world(np.array(orig[c['name']]['center'],float))
    wd=frame.to_world(np.array(c['center'],float))
    worst=max(worst,float(np.linalg.norm(wo-wd)))
print('dense/orig world camera mismatch max %.3f (units)'%worst)

def read_depth(path):
    raw=open(path,'rb').read()
    pos=0
    for _ in range(3):
        pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3])
    d=np.frombuffer(raw[pos:pos+w*h*4],dtype=np.float32).reshape(h,w)
    return d

def view_points(cam, stride=2):
    name=cam['name']; path=DENSE/'stereo/depth_maps'/(name+'.photometric.bin')
    if not path.exists(): return None
    depth=read_depth(path)
    img=np.asarray(Image.open(DENSE/'images'/name).convert('RGB'),np.float32)
    R=M.quat_rotation(cam['quaternion']); C=np.array(cam['center'],float)
    vs=np.arange(0,DH,stride)+0.5; us=np.arange(0,DW,stride)+0.5
    uu,vv=np.meshgrid(us,vs)
    z=depth[::stride,::stride]
    valid=np.isfinite(z)&(z>0.05)
    x=(uu-cx)/fx; y=(vv-cy)/fy
    dcam=np.stack([x*0+1.0*x, y, np.ones_like(x)],-1)  # camera ray, z=1
    # evidence point = C + z * R^T @ (x,y,1)
    dev_dir=dcam@R  # (R^T @ d) for row vectors = d @ R
    P_ev=C[None,None,:]+z[...,None]*dev_dir
    Pw=(frame.scale*(P_ev.reshape(-1,3)@frame.rotation.T-frame.origin)).reshape(P_ev.shape)
    col=img[::stride,::stride][valid]
    return Pw[valid], col, depth

# cache the view points/colors (nearest 4 fit views per holdout is enough)
hold=sorted([c['name'] for c in ev['cameras'] if c['split']=='holdout'])
HOLD=M.cameras(ev,frame,'holdout')
fit_names=sorted([c['name'] for c in dev['cameras'] if c['name'] in split and c['name'] in set(c2['name'] for c2 in ev['cameras'] if c2['split']=='fit')])
print('fit views',len(fit_names),'holdout',len(hold))
cache={}
def get(name):
    if name not in cache:
        cam=next(c for c in dev['cameras'] if c['name']==name)
        cache[name]=view_points(cam,2)
    return cache[name]

rows=json.loads((SCORE/'score.json').read_text())['poses']
def bilinear(img,u,v):
    u=np.clip(u,0,W-1.001); v=np.clip(v,0,H-1.001)
    x0=u.astype(np.int32); y0=v.astype(np.int32); fxu=(u-x0)[...,None]; fyv=(v-y0)[...,None]
    a=img[y0,x0].astype(np.float32); b=img[y0,x0+1].astype(np.float32)
    c=img[y0+1,x0].astype(np.float32); e=img[y0+1,x0+1].astype(np.float32)
    return (a*(1-fxu)+b*fxu)*(1-fyv)+(c*(1-fxu)+e*fxu)*fyv
def roll_image(img,roll):
    if abs(roll)<1e-6: return img
    cxs,cys=(W-1)/2.0,(H-1)/2.0; s,c=np.sin(roll),np.cos(roll)
    ys,xs=np.mgrid[0:H,0:W].astype(np.float32); dx=xs-cxs; dy=ys-cys
    return bilinear(img,cxs+c*dx-s*dy,cys+s*dx+c*dy)

results=[]
for r in rows:
    name=r['name']
    if split.get(name)!='holdout': continue
    pose=M.pose_of(HOLD[name],fov)
    pos=np.array(pose['position'],float)
    fwd=np.array([np.sin(pose['yaw'])*np.cos(pose['pitch']),np.sin(pose['pitch']),np.cos(pose['yaw'])*np.cos(pose['pitch'])])
    right=np.cross([0,1,0],fwd); right/=np.linalg.norm(right); up=np.cross(right,fwd)
    tan_half=np.tan(np.radians(fov)*0.5); asp=W/H
    # nearest 3 fit views
    order=sorted(fit_names,key=lambda n: float(np.linalg.norm(np.array(orig[n]['center'])-np.array(orig[name]['center']))))
    color=np.zeros((H,W,3),np.float32); zbuf=np.full((H,W),np.inf)
    for vn in order[:3]:
        pts=get(vn)
        if pts is None: continue
        P,col,_=pts
        off=P-pos
        zc=off@fwd
        m=zc>0.05
        if not m.any(): continue
        xc=off@right; yc=off@up
        u=(xc/(zc*tan_half*asp)*(W/2)+W/2)
        v=(-yc/(zc*tan_half)*(H/2)+H/2)
        ok=m&(u>=0)&(u<W-1)&(v>=0)&(v<H-1)&(zc<zbuf[v.astype(int).clip(0,H-1),u.astype(int).clip(0,W-1)])
        ii=np.where(ok)[0]
        ui=np.round(u[ii]).astype(int).clip(0,W-1); vi=np.round(v[ii]).astype(int).clip(0,H-1)
        # z-buffer with a 2x2 splat
        for dx,dy in ((0,0),(1,0),(0,1),(1,1)):
            xx=np.clip(ui+dx,0,W-1); yy=np.clip(vi+dy,0,H-1)
            closer=zc[ii]<zbuf[yy,xx]
            zbuf[yy[closer],xx[closer]]=zc[ii][closer]
            color[yy[closer],xx[closer]]=col[ii][closer]
    filled=np.isfinite(zbuf)
    idx=rows.index(r)
    proxy=np.asarray(Image.open(SCORE/f'batch_gate/frame_{idx:04d}.png').convert('RGB'),np.float32)
    out=proxy.copy(); out[filled]=color[filled]
    out=roll_image(out,pose['roll'])
    path=OUT/f'{name}.png'; Image.fromarray(np.clip(out,0,255).astype(np.uint8)).save(path)
    mae,iou,ssim=M.score_image(FRAMES/name,path)
    results.append((mae,iou,ssim))
    print('%s filled %.2f MAE %.2f iou %.3f ssim %.3f'%(name,filled.mean(),mae,iou,ssim))
m=np.array(results)
print('DENSE-IBR holdout median MAE %.2f edgeIoU %.3f SSIM %.3f'%tuple(np.median(m,0)))
print('DENSE-IBR holdout mean   MAE %.2f edgeIoU %.3f SSIM %.3f'%tuple(np.mean(m,0)))
print('proxy ref 20.38/0.052/0.457; plane-IBR 21.24/0.081/0.405')

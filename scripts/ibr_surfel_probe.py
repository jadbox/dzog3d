import sys, json, struct, numpy as np
from pathlib import Path
sys.path.insert(0,'/home/jdunlap/github/jadbox/implicate_order/dzog3d/scripts'); import rheo_measure as M
from PIL import Image
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'
EVID=D/'evidence.json'; DENSEV=Path('/tmp/opencode/q1_dense_ev.json'); FRAMES=D/'frames'
SCORE=Path('/tmp/opencode/q1_long_fixed_score'); OUT=Path('/tmp/opencode/ibr_surfel_out'); OUT.mkdir(exist_ok=True)
sc=json.loads(Path('/tmp/opencode/q1_obs3_u/sections/scene.bin').read_text()); frame=M.Frame.of(sc); fov=float(sc['camera']['fov_deg'])
ev=json.loads(EVID.read_text()); dev=json.loads(DENSEV.read_text()); K=dev['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); DW,DH=int(K['width']),int(K['height']); W,H=960,540
split={c['name']:c['split'] for c in ev['cameras']}
def read_depth(name):
    raw=(DEN/(name+'.photometric.bin')).read_bytes(); pos=0
    for _ in range(3): pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3]); return np.frombuffer(raw[pos:pos+w*h*4],np.float32).reshape(h,w)
fit_names=sorted(n for n in split if split[n]=='fit'); hold=sorted(n for n in split if split[n]=='holdout')
# fuse the fit views into one surfel cloud
stride=2; cell=0.035
P=[]; C=[]
for name in fit_names:
    depth=read_depth(name); img=np.asarray(Image.open(D/'dense/images'/name).convert('RGB'),np.float32)
    cam=next(c for c in dev['cameras'] if c['name']==name); R=M.quat_rotation(cam['quaternion']); Cc=np.array(cam['center'],float)
    vs=np.arange(0,DH,stride)+0.5; us=np.arange(0,DW,stride)+0.5; uu,vv=np.meshgrid(us,vs)
    z=depth[::stride,::stride]; valid=np.isfinite(z)&(z>0.05)
    x=(uu-cx)/fx; y=(vv-cy)/fy; dev_dir=np.stack([x,y,np.ones_like(x)],-1)@R
    Pev=Cc[None,None,:]+z[...,None]*dev_dir
    Pw=(frame.scale*(Pev.reshape(-1,3)@frame.rotation.T-frame.origin)).reshape(Pev.shape)
    P.append(Pw[valid]); C.append(img[::stride,::stride][valid])
P=np.concatenate(P); C=np.concatenate(C)
print('raw points',len(P))
ix=np.floor(P/cell).astype(np.int64)
key=((ix[:,0]+1024)<<42)|((ix[:,1]+1024)<<21)|(ix[:,2]+1024)
uniq,inv,counts=np.unique(key,return_inverse=True,return_counts=True)
print('fused surfels',len(uniq),'max per voxel',counts.max())
n=len(uniq); meanP=np.stack([np.bincount(inv,weights=P[:,a]) for a in range(3)],1)/counts[:,None]
meanC=np.stack([np.bincount(inv,weights=C[:,a]) for a in range(3)],1)/counts[:,None]
print('fused',meanP.shape,meanC.shape)
HOLD=M.cameras(ev,frame,'holdout')
rows=json.loads((SCORE/'score.json').read_text())['poses']
def bilinear(img,u,v):
    u=np.clip(u,0,W-1.001); v=np.clip(v,0,H-1.001); x0=u.astype(np.int32); y0=v.astype(np.int32)
    fxu=(u-x0)[...,None]; fyv=(v-y0)[...,None]
    a=img[y0,x0]; b=img[y0,x0+1]; c=img[y0+1,x0]; e=img[y0+1,x0+1]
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
    pose=M.pose_of(HOLD[name],fov); pos=np.array(pose['position'],float)
    fwd=np.array([np.sin(pose['yaw'])*np.cos(pose['pitch']),np.sin(pose['pitch']),np.cos(pose['yaw'])*np.cos(pose['pitch'])])
    right=np.cross([0,1,0],fwd); right/=np.linalg.norm(right); up=np.cross(right,fwd)
    tan_half=np.tan(np.radians(fov)*0.5); asp=W/H
    off=meanP-pos; zc=off@fwd; m=zc>0.05
    xc=off@right; yc=off@up
    u=xc/(zc*tan_half*asp)*(W/2)+W/2; v=-yc/(zc*tan_half)*(H/2)+H/2
    ok=m&(u>=0)&(u<W-1)&(v>=0)&(v<H-1)
    color=np.zeros((H,W,3),np.float32); zbuf=np.full((H,W),np.inf)
    ii=np.where(ok)[0]; ui=np.round(u[ii]).astype(int).clip(0,W-1); vi=np.round(v[ii]).astype(int).clip(0,H-1)
    for dx in range(-1,3):
        for dy in range(-1,3):
            xx=np.clip(ui+dx,0,W-1); yy=np.clip(vi+dy,0,H-1)
            closer=zc[ii]<zbuf[yy,xx]
            zbuf[yy[closer],xx[closer]]=zc[ii][closer]; color[yy[closer],xx[closer]]=meanC[ii][closer]
    filled=np.isfinite(zbuf); idx=rows.index(r)
    proxy=np.asarray(Image.open(SCORE/f'batch_gate/frame_{idx:04d}.png').convert('RGB'),np.float32)
    out=proxy.copy(); out[filled]=color[filled]; out=roll_image(out,pose['roll'])
    path=OUT/name; Image.fromarray(np.clip(out,0,255).astype(np.uint8)).save(path)
    mae,iou,ssim=M.score_image(FRAMES/name,path); results.append((mae,iou,ssim))
    print('%s filled %.2f MAE %.2f iou %.3f ssim %.3f'%(name,filled.mean(),mae,iou,ssim))
m=np.array(results)
print('SURFEL holdout median MAE %.2f edgeIoU %.3f SSIM %.3f'%tuple(np.median(m,0)))
print('SURFEL holdout mean   MAE %.2f edgeIoU %.3f SSIM %.3f'%tuple(np.mean(m,0)))
print('refs: 3-view 19.22/0.275/0.382; 12-view 18.52/0.282/0.266')

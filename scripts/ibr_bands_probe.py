import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); import rheo_measure as M
from PIL import Image, ImageFilter
D=Path('/mnt/storage/opencode/q1long_w30'); DEN=D/'dense/stereo/depth_maps'; NMAP=D/'dense/stereo/normal_maps'
FRAMES=D/'frames'; SCORE=Path('/tmp/opencode/q1_long_fixed_score'); OUT=Path('/tmp/opencode/ibr_bands_out'); OUT.mkdir(exist_ok=True)
sc=json.loads(Path('/tmp/opencode/q1_obs3_u/sections/scene.bin').read_text()); frame=M.Frame.of(sc); fov=float(sc['camera']['fov_deg'])
ev=json.loads((D/'evidence.json').read_text()); dev=json.loads(Path('/tmp/opencode/q1_dense_ev.json').read_text()); K=dev['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); DW,DH=int(K['width']),int(K['height']); W,H=960,540
split={c['name']:c['split'] for c in ev['cameras']}
def read_map(path):
    raw=path.read_bytes(); pos=0
    for _ in range(3): pos=raw.index(b'&',pos)+1
    w,h,c=map(int,raw[:pos].rstrip(b'&').split(b'&')[:3]); d=np.frombuffer(raw[pos:pos+w*h*c*4],np.float32).reshape(h,w,c)
    return d[:,:,0] if c==1 else d
fit=sorted(n for n in split if split[n]=='fit')
stride=2; cell=0.035
P=[];C=[];N=[]
for name in fit:
    depth=read_map(DEN/(name+'.photometric.bin')); normal=read_map(NMAP/(name+'.photometric.bin'))
    img=np.asarray(Image.open(D/'dense/images'/name).convert('RGB'),np.float32)
    cam=next(c for c in dev['cameras'] if c['name']==name); R=M.quat_rotation(cam['quaternion']); Cc=np.array(cam['center'],float)
    Rcw=frame.rotation@R.T
    vs=np.arange(0,DH,stride)+0.5; us=np.arange(0,DW,stride)+0.5; uu,vv=np.meshgrid(us,vs)
    z=depth[::stride,::stride]; valid=np.isfinite(z)&(z>0.05)
    dev_dir=np.stack([(uu-cx)/fx,(vv-cy)/fy,np.ones_like(uu)],-1)@R
    Pev=Cc[None,None,:]+z[...,None]*dev_dir
    Pw=(frame.scale*(Pev.reshape(-1,3)@frame.rotation.T-frame.origin)).reshape(Pev.shape)
    nv=(normal[::stride,::stride].reshape(-1,3)@Rcw.T).reshape(normal[::stride,::stride].shape)
    P.append(Pw[valid]); C.append(img[::stride,::stride][valid]); N.append(nv[valid])
P=np.concatenate(P); C=np.concatenate(C); N=np.concatenate(N)
ix=np.floor(P/cell).astype(np.int64); key=((ix[:,0]+1024)<<42)|((ix[:,1]+1024)<<21)|(ix[:,2]+1024)
uniq,inv,counts=np.unique(key,return_inverse=True,return_counts=True)
meanP=np.stack([np.bincount(inv,weights=P[:,a]) for a in range(3)],1)/counts[:,None]
meanC=np.stack([np.bincount(inv,weights=C[:,a]) for a in range(3)],1)/counts[:,None]
meanN=np.stack([np.bincount(inv,weights=N[:,a]) for a in range(3)],1)/counts[:,None]
meanN/=np.maximum(np.linalg.norm(meanN,axis=1),1e-6)[:,None]
var=np.stack([np.bincount(inv,weights=N[:,a]**2) for a in range(3)],1)/counts[:,None]-meanN**2
coh=np.sqrt(np.maximum(var,0).sum(1))
print('raw',len(P),'surfels',len(uniq))
HOLD=M.cameras(ev,frame,'holdout'); FIT=M.cameras(ev,frame,'fit')
rows=json.loads((SCORE/'score.json').read_text())['poses']
_images={}; _blur={}
def image_of(name):
    if name not in _images:
        raw=Image.open(D/'dense/images'/name).convert('RGB')
        _images[name]=np.asarray(raw,np.float32)
        _blur[name]=np.asarray(raw.filter(ImageFilter.GaussianBlur(3)),np.float32)
    return _images[name]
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
    off=meanP-pos; zc=off@fwd; dist=np.linalg.norm(off,axis=1)
    ok=(zc>0.05)&(dist>0.3)
    u=off@right/(zc*tan_half*asp)*(W/2)+W/2; v=-off@up/(zc*tan_half)*(H/2)+H/2
    ok&=(u>=0)&(u<W-1)&(v>=0)&(v<H-1)
    # Geometry is the fused support; light is the nearest observed view's
    # radiance on it (one field, two faces: surface + flux).
    nearest=min(fit, key=lambda n: float(np.linalg.norm(FIT[n].position-pos)))
    nu,nv,_=M.project(meanP,FIT[nearest],fov,fx,fy,cx,cy)
    inside=(nu>=0)&(nu<W-1)&(nv>=0)&(nv<H-1)
    sampled=bilinear(image_of(nearest),np.clip(nu,0,W-1.001),np.clip(nv,0,H-1.001))
    low=bilinear(_blur[nearest],np.clip(nu,0,W-1.001),np.clip(nv,0,H-1.001))
    # Two bands: the fused support is the low-frequency surface; the observed
    # view's high-pass is its texture. One field, two faces.
    detail=sampled-low
    surfel_color=np.where(inside[:,None],np.clip(meanC+detail,0,255),meanC)
    ax=np.abs(meanN); pick=ax.argmin(1)
    base=np.zeros_like(meanN); base[np.arange(len(meanN)),pick]=1.0
    t1=np.cross(meanN,base); t1/=np.maximum(np.linalg.norm(t1,axis=1),1e-6)[:,None]
    t2=np.cross(meanN,t1)
    f=(W/2)/tan_half; rr=cell*0.7
    sx=(f/np.maximum(zc,1e-6))*rr
    a1=sx*(t1@right); a2=sx*(-(t1@up)); b1=sx*(t2@right); b2=sx*(-(t2@up))
    det=a1*b2-a2*b1; good=ok&(np.abs(det)>1e-4)&(coh<0.55); inv=np.where(good,1.0/np.where(np.abs(det)>1e-4,det,1.0),0.0)
    color=np.zeros((H,W,3),np.float32); zbuf=np.full((H,W),np.inf)
    for dy in range(-6,7):
        for dx in range(-6,7):
            ex=inv*(b2*dx-b1*dy); ey=inv*(-a2*dx+a1*dy)
            ii=np.where(good&(ex*ex+ey*ey<=1.0))[0]
            if len(ii)==0: continue
            px=np.clip(np.round(u[ii]).astype(int)+dx,0,W-1); py=np.clip(np.round(v[ii]).astype(int)+dy,0,H-1)
            closer=zc[ii]<zbuf[py,px]
            zbuf[py[closer],px[closer]]=zc[ii][closer]; color[py[closer],px[closer]]=surfel_color[ii][closer]
    filled=np.isfinite(zbuf); ridx=rows.index(r)
    proxy=np.asarray(Image.open(SCORE/f'batch_gate/frame_{ridx:04d}.png').convert('RGB'),np.float32)
    out=proxy.copy(); out[filled]=color[filled]; out=roll_image(out,pose['roll'])
    path=OUT/name; Image.fromarray(np.clip(out,0,255).astype(np.uint8)).save(path)
    mae,iou,ssim=M.score_image(FRAMES/name,path); results.append((mae,iou,ssim))
    print('%s filled %.2f MAE %.2f iou %.3f ssim %.3f'%(name,filled.mean(),mae,iou,ssim))
m=np.array(results)
print('TWO-BAND median MAE %.2f edgeIoU %.3f SSIM %.3f'%tuple(np.median(m,0)))
print('TWO-BAND mean   MAE %.2f edgeIoU %.3f SSIM %.3f'%tuple(np.mean(m,0)))
print('refs: 3-view 19.22/0.275/0.382; surf 18.14/0.229/0.378 (mean 18.05/0.236/0.396)')

import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0,'scripts'); import rheo_measure as M
from PIL import Image
D=Path('/mnt/storage/opencode/q1long_w30'); EV=D/'evidence.json'
B=Path('/tmp/opencode/q1_long_fixed.rheob'); FRAMES=D/'frames'
ev=json.loads(EV.read_text()); sc=M.bundle_scene(B, Path('/tmp/opencode/bb_u'))
frame=M.Frame.of(sc); fov=float(sc['camera']['fov_deg']); K=ev['intrinsics']
fx,fy,cx,cy=(float(K[k]) for k in ('fx','fy','cx','cy')); W,H=960,540
cams=M.cameras(ev,frame,'all'); names=sorted(p.name for p in FRAMES.glob('*.png'))
audit=json.loads((D/'audit.json').read_text()); act=audit['actors'][0]
height_plane=act['world_test']['local_support']['height']
down=np.zeros(3)
for c in ev['cameras']: down+=M.quat_rotation(c['quaternion']).T@np.array([0,1,0.0])
down/=np.linalg.norm(down); up=frame.rotation@(-down); up/=np.linalg.norm(up)
tan_v=K['height']/(2*K['fy'])
s=next(t for t in act['track'] if t['frame']==8)   # f_0009
src_name=names[s['frame']]; x0,y0,x1,y1=[v*3 for v in s['bbox']]; foot_u=0.5*(x0+x1); foot_v=y1
src=Image.open(FRAMES/src_name).convert('RGB')
crop=src.crop((int(x0),int(y0),int(x1),int(y1)))
mask=np.array(act['mask'],float).reshape(48,48)
alpha=Image.fromarray((np.clip(mask,0,1)*255).astype(np.uint8)).resize(crop.size,Image.BILINEAR)
crop.putalpha(alpha)
# the support foot: the f_0009 ray meets the plinth plane
c=cams[src_name]; d=c.to_camera.T@np.array([(foot_u-cx)/fx,(foot_v-cy)/fy,1.0]); d/=np.linalg.norm(d)
den=float(up@d); t=(height_plane-float(up@c.position))/den
foot=c.position+t*d
Dst=float(np.linalg.norm(foot-c.position)); Hw=2*Dst*tan_v*(s['bbox'][3]-s['bbox'][1])/180.0
top=foot+Hw*up
# novel view: the next registered frame
nov_name=names[s['frame']+3]; pose=M.pose_of(cams[nov_name],fov)
out=Path('/tmp/opencode/bb_level.png'); M.render(B,pose,out,1.0,W,H,Path('/tmp/opencode/bb_w'))
level=Image.open(out).convert('RGBA')
nov=cams[nov_name]
def proj(P):
    u,v,r=M.project(np.array(P,float)[None,:],nov,fov,fx,fy,cx,cy); return float(u[0]),float(v[0])
fu,fv=proj(foot); tu,tv=proj(top)
bw=abs(tu-fu) or 1.0
# width from the observed bbox aspect (body_width/height)
aspect=(x1-x0)/max(y1-y0,1.0)
bh=abs(fv-tv) or 1.0; bw=bh*aspect
rect=(int(fu-bw/2),int(tv),int(fu+bw/2),int(fv))
cw,ch=max(1,rect[2]-rect[0]),max(1,rect[3]-rect[1])
crop=crop.resize((cw,ch),Image.BILINEAR)
level.alpha_composite(crop,(rect[0],rect[1]))
level.convert('RGB').save('/tmp/opencode/bb_ogre.png')
print('source',src_name,'novel',nov_name,'foot',np.round(foot,3),'H %.2f'%Hw,'rect',rect)
# 3-panel sheet
src_p=Image.open(FRAMES/src_name).convert('RGB')
nov_src=Image.open(FRAMES/nov_name).convert('RGB')
sheet=Image.new('RGB',(W*3+40,H+40),(28,28,28))
from PIL import ImageDraw
d=ImageDraw.Draw(sheet)
for i,(im,lab) in enumerate([(src_p,f'source {src_name} (crop)'),(nov_src,f'target {nov_name} (source)'),(level,f'level + inferred-support billboard')]):
    sheet.paste(im,(10+i*(W+10),34)); d.text((10+i*(W+10),10),lab,fill=(255,255,0))
sheet.save('/tmp/opencode/bb_sheet.png'); print('sheet',sheet.size)

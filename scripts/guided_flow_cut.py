#!/usr/bin/env python3
"""Guided-flow experiment: the arrival gradient as a moving surface texture.

This is the negative control for the hologram. The 3D arrival field is
projected to screen space, and a phase-shifted LIC texture moves along the
gradient. It reads as moiré rather than guidance: a screen-space texture is
not the same as a physical medium being in-formed.

Requires `out/1035_flow_base.png` at t=10:
  python3 scripts/light_forms_cut.py --frame 10 out/1035_flow_base.png
Then:
  python3 scripts/guided_flow_cut.py
"""
import subprocess
import numpy as np
from PIL import Image, ImageFilter

W,H=960,540; OW,OH=1920,1080
tof=np.fromfile('out/1024_light_flight_tof.bin',dtype='<f4').reshape(720,1280)
tof=np.asarray(Image.fromarray(tof,mode='F').resize((W,H),Image.BILINEAR),dtype=np.float32)
tof=np.where(np.isfinite(tof)&(tof<100),tof,13.39)
depth=np.fromfile('out/1024_light_flight_depth.bin',dtype='<f4').reshape(720,1280)
depth=np.asarray(Image.fromarray(depth,mode='F').resize((W,H),Image.BILINEAR),dtype=np.float32)
gx,gy=np.gradient(tof); mag=np.hypot(gx,gy)+1e-6; gx/=mag; gy/=mag
valid=np.isfinite(depth)&(depth>0.1)&(depth<50)
def box(a):
    s=np.zeros_like(a)
    for dy in (-1,0,1):
        for dx in (-1,0,1):
            s+=np.roll(np.roll(a,dy,0),dx,1)
    return s/9
gx=box(gx); gy=box(gy); n=np.hypot(gx,gy)+1e-6; gx/=n; gy/=n
rng=np.random.default_rng(11)
noise=rng.random((H//2,W//2)).astype(np.float32)
noise=np.asarray(Image.fromarray((noise*255).astype(np.uint8)).resize((W,H),Image.BICUBIC),dtype=np.float32)/255.0
yy,xx=np.mgrid[0:H,0:W].astype(np.float32)
A=np.zeros((H,W),dtype=np.float32); B=np.zeros((H,W),dtype=np.float32); ws=np.zeros((H,W),dtype=np.float32)
for s in range(-30,31,2):
    sx=np.clip(xx+gx*s,0,W-2); sy=np.clip(yy+gy*s,0,H-2)
    x0=sx.astype(np.int32); y0=sy.astype(np.int32)
    fx=sx-x0; fy=sy-y0
    sample=(noise[y0,x0]*(1-fx)*(1-fy)+noise[y0,x0+1]*fx*(1-fy)+noise[y0+1,x0]*(1-fx)*fy+noise[y0+1,x0+1]*fx*fy)
    w=1.0/(1.0+abs(s)*0.035)
    A+=sample*w*np.cos(s*0.33); B+=sample*w*np.sin(s*0.33); ws+=w
A/=ws; B/=ws
mask=np.asarray(Image.fromarray(((valid)&(mag>0.012)).astype(np.uint8)*255).resize((OW,OH),Image.LANCZOS),dtype=np.float32)/255.0
base=np.asarray(Image.open('out/1035_flow_base.png').convert('RGB')).astype(np.float32)
lum=base.mean(axis=2); fade=np.clip(1.0-(lum/90.0),0,1)
cmd=["ffmpeg","-y","-v","error","-f","rawvideo","-pix_fmt","rgb24","-s",f"{OW}x{OH}","-r","24","-i","-",
     "-f","lavfi","-i","anullsrc=channel_layout=stereo:sample_rate=44100","-shortest",
     "-c:v","libsvtav1","-preset","8","-crf","32","-pix_fmt","yuv420p","-c:a","aac","-b:a","128k",
     "out/1037_guided_flow.mp4"]
proc=subprocess.Popen(cmd,stdin=subprocess.PIPE); assert proc.stdin is not None
for i in range(8*24):
    t=i/24
    lic=0.5+0.9*(A*np.cos(1.7*t)+B*np.sin(1.7*t))
    lic=np.clip(lic,0,1)
    lic=np.asarray(Image.fromarray((lic*255).astype(np.uint8)).resize((OW,OH),Image.LANCZOS),dtype=np.float32)/255.0
    a=lic*mask*fade
    out=base.copy()
    out[...,0]+=a*38; out[...,1]+=a*96; out[...,2]+=a*145
    out=np.clip(out,0,255).astype(np.uint8)
    proc.stdin.write(out.tobytes())
proc.stdin.close()
raise SystemExit(proc.wait())

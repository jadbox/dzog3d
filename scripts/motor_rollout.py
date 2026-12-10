#!/usr/bin/env python3
"""Process falsifier: does a world's temporal signal predict its future?

A fixed-camera capture gives one honest test of the process layer: the
residual against the temporal median is "what moved". Split the clip in
time, fit nothing on the test half, and ask three predictors to forecast
the held-out residuals:

  no-change    residual = 0            (the world is static — the control)
  persistence  residual = previous     (motion continues)
  periodic     residual = one period   (motion recurs)

If no-change wins, "excitation as a mode" is wrong and the motor sheet must
say so. If persistence or periodic wins, the temporal signal carries
forecastable structure and the mode vocabulary is earned.

usage: motor_rollout.py <video> [--fps 5] [--seconds 20] [--train 0.8]
"""
import subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

SRC = sys.argv[1]
def arg(flag, default, cast=float):
    return cast(sys.argv[sys.argv.index(flag) + 1]) if flag in sys.argv else default
FPS = arg("--fps", 5.0)
SECONDS = arg("--seconds", 20.0)
TRAIN = arg("--train", 0.8)
SCRATCH = Path("/tmp/opencode/motor_rollout")
SCRATCH.mkdir(parents=True, exist_ok=True)
for old in SCRATCH.glob("*.png"):
    old.unlink()

subprocess.run(["ffmpeg", "-y", "-v", "error", "-ss", "3", "-t", str(SECONDS),
                "-i", SRC, "-vf", f"fps={FPS},scale=480:-2", str(SCRATCH / "%04d.png")],
               check=True)
files = sorted(SCRATCH.glob("*.png"))
stack = np.stack([np.asarray(Image.open(f).convert("RGB"), dtype=np.float32) for f in files], 0)
T, H, W, _ = stack.shape
cut = int(T * TRAIN)
print(f"{T} frames {W}x{H}; train 0..{cut-1}, test {cut}..{T-1}", flush=True)

plate = np.median(stack[:cut], 0)
resid = stack - plate[None]                      # (T,H,W,3)
luma = resid.mean(-1)                            # signed motion energy
train = luma[:cut]
test = luma[cut:]

# Entity mask: |residual| above a train-derived threshold (a per-pixel
# change, not a global flicker).
thr = np.percentile(np.abs(train), 99.0)
print(f"entity threshold {thr:.1f} grey (p99 of train |residual|)", flush=True)

def score(pred, actual):
    mae = float(np.abs(pred - actual).mean())
    pm = np.abs(pred) > thr
    am = np.abs(actual) > thr
    tp = float((pm & am).sum()); fp = float((pm & ~am).sum()); fn = float((~pm & am).sum())
    prec = tp / max(tp + fp, 1.0); rec = tp / max(tp + fn, 1.0)
    f1 = 2 * prec * rec / max(prec + rec, 1e-9)
    return mae, f1, float(am.mean())

# Predictor 1: no change.
no_change = np.zeros_like(test)

# Predictor 2: persistence (previous frame's residual).
persist = np.empty_like(test)
persist[0] = train[-1]
persist[1:] = test[:-1]

# Predictor 3: periodic — the best autocorrelation lag of the train signal.
sig = train.reshape(cut, -1).mean(1)
sig = sig - sig.mean()
ac = np.correlate(sig, sig, mode="full")[len(sig) - 1:]
ac /= max(ac[0], 1e-9)
lo, hi = max(2, int(FPS * 0.2)), min(len(ac) - 1, int(FPS * 2.0))
lag = lo + int(np.argmax(ac[lo:hi + 1]))
print(f"periodic lag {lag} frames ({lag / FPS:.2f}s), autocorr {ac[lag]:.3f}", flush=True)
periodic = np.empty_like(test)
for i in range(len(test)):
    src = cut + i - lag
    periodic[i] = luma[src] if src >= 0 else 0.0

print(f"{'predictor':12s} {'MAE':>7s} {'F1':>6s}")
results = {}
for name, pred in (("no-change", no_change), ("persistence", persist), ("periodic", periodic)):
    mae, f1, frac = score(pred, test)
    results[name] = (mae, f1)
    print(f"{name:12s} {mae:7.2f} {f1:6.3f}", flush=True)
print(f"held-out entity fraction {100*results['no-change'][2] if False else 100*float((np.abs(test)>thr).mean()):.1f}%", flush=True)

best = min(results, key=lambda k: results[k][0])
print(f"\nbest by MAE: {best}")
print("VERDICT:", "process layer earns its modes" if best != "no-change"
      else "NO-CHANGE WINS — excitation is not predictive on this capture")

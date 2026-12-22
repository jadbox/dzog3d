#!/usr/bin/env python3
"""VLM baseline: the same question, the same crop scale, source vs engine.

Usage:
  python3 scripts/vlm_baseline.py --source IMG --source-box x0,y0,x1,y1 --render IMG --render-box x0,y0,x1,y1 --prompt 'Describe ...'

Both crops are upscaled to one size with nearest neighbour, so the instrument
sees the same number of pixels of each. Prints both answers, labelled.
"""
import argparse
import subprocess
from pathlib import Path

from PIL import Image

MODEL = '/mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf'
MMPROJ = '/mnt/storage/models/llama.cpp/mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf'


def crop(path, box, side):
    x0, y0, x1, y1 = box
    im = Image.open(path).convert('RGB').crop((x0, y0, x1, y1))
    w, h = im.size
    scale = side / max(w, h)
    return im.resize((max(1, int(w * scale)), max(1, int(h * scale))), Image.NEAREST)


def ask(image, prompt):
    out = subprocess.run(
        ['llama-mtmd-cli', '-m', MODEL, '--mmproj', MMPROJ, '--image', str(image),
         '-p', prompt, '-n', '80', '--temp', '0', '-ngl', '0', '--no-warmup'],
        capture_output=True, text=True, timeout=600,
    )
    lines = [l for l in out.stdout.splitlines() if l.strip()]
    return lines[-1] if lines else '(no answer)'


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--source', required=True)
    p.add_argument('--source-box', required=True)
    p.add_argument('--render', required=True)
    p.add_argument('--render-box', required=True)
    p.add_argument('--prompt', required=True)
    p.add_argument('--side', type=int, default=320)
    args = p.parse_args()
    box = lambda s: tuple(int(v) for v in s.split(','))
    src = crop(args.source, box(args.source_box), args.side)
    ren = crop(args.render, box(args.render_box), args.side)
    src_path = Path('/tmp/opencode/baseline_source.png')
    ren_path = Path('/tmp/opencode/baseline_render.png')
    src.save(src_path)
    ren.save(ren_path)
    print('source:', ask(src_path, args.prompt))
    print('render:', ask(ren_path, args.prompt))


if __name__ == '__main__':
    main()

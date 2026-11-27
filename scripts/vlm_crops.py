#!/usr/bin/env python3
"""Label discovery crops with a local vision-language model (Qwen3VL via llama.cpp).

The generator's crops are measurements; *what* a crop shows is a semantic
question. This asks the local VLM once per crop and stores its answer as
`vlm-inference` provenance — a triage instrument, never an observed upgrade.

Usage:
    vlm_crops.py --crops /tmp/opencode/q1long_w30_crops
    vlm_crops.py --image one.png --image two.png
"""
from __future__ import annotations

import argparse
import json
import subprocess
from pathlib import Path

MODEL = Path("/mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf")
MMPROJ = Path("/mnt/storage/models/llama.cpp/mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf")
PROMPT = (
    "Look at this video-game screenshot crop. Answer in one short JSON object with keys: "
    '"content" (one of creature, item, weapon, wall, floor, effect, ui, other), '
    '"subject" (what it is), "position" (left/centre/right and top/middle/bottom), '
    '"standing_on" (what the subject stands on, or null). No prose.'
)


def ask(image: Path, model: Path, mmproj: Path, prompt: str, tokens: int) -> str:
    command = [
        "llama-mtmd-cli", "-m", str(model), "--mmproj", str(mmproj),
        "-ngl", "99", "--ctx-size", "2048", "--temp", "0", "-n", str(tokens),
        "-p", prompt, "--image", str(image),
    ]
    result = subprocess.run(command, capture_output=True, text=True)
    text = result.stdout.strip()
    if not text:
        text = result.stderr.strip().splitlines()[-1] if result.stderr.strip() else ""
    return text


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--crops", type=Path)
    parser.add_argument("--image", type=Path, action="append", default=[])
    parser.add_argument("--out", type=Path)
    parser.add_argument("--tokens", type=int, default=160)
    parser.add_argument("--model", type=Path, default=MODEL)
    parser.add_argument("--mmproj", type=Path, default=MMPROJ)
    args = parser.parse_args()

    images = list(args.image)
    if args.crops:
        images.extend(sorted(args.crops.glob("*.png")))
    if not images:
        raise SystemExit("vlm_crops needs --crops or --image")
    if not args.model.exists() or not args.mmproj.exists():
        raise SystemExit(f"model not found: {args.model} / {args.mmproj}")

    answers = []
    for image in images:
        answer = ask(image, args.model, args.mmproj, PROMPT, args.tokens)
        answers.append({"image": str(image), "provenance": "vlm-inference", "answer": answer})
        print(f"== {image.name}")
        print(answer)
    if args.out:
        args.out.write_text(json.dumps(answers, indent=1))


if __name__ == "__main__":
    main()

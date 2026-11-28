#!/usr/bin/env python3
"""Ask a VLM the same question about two images, and score the agreement.

A vision model's answer about a render means nothing on its own: the same model asked
the same question about the *source frame* is the baseline. If the two answers share
their nouns -- room, wall, floor, colours, objects -- the render is legible as the thing
the source is. If they do not, the difference names what is missing.

  vlm_compare.py --source FRAME.png --render RENDER.png --prompt "..." [--model ...]

Prints both answers, the shared content words, and the Jaccard agreement. Advisory: a
shared adjective is not a measurement, but a missing subject is a real finding.
"""
import argparse
import re
import subprocess

STOP = set("""a an the is are was were be been being of in on at to for with and or but if
this that these those it its it's as by from into over under again further then once
here there when where why how all any both each few more most other some such no nor
not only own same so than too very can will just don should now i you he she we they
what which who whom does do did doing have has had having about above below up down out
off while during before after between both also into through against yourself itself
image render picture photo frame""".split())


def ask(model, mmproj, image, prompt, tokens):
    command = [
        "llama-mtmd-cli", "-m", model, "--mmproj", mmproj,
        "--image", image, "-p", prompt, "-n", str(tokens),
        "--temp", "0", "-ngl", "0", "--no-warmup",
    ]
    out = subprocess.run(command, capture_output=True, text=True).stdout
    # drop the chatter and the echoed chat template
    answers = []
    for line in out.splitlines():
        if re.match(r"^\s*[0-9]+\.[0-9]+\.[0-9]+", line):
            continue
        if line.startswith("<|"):
            continue
        answers.append(line)
    text = "\n".join(answers)
    marker = "<|im_start|>assistant"
    if marker in text:
        text = text.rsplit(marker, 1)[1]
    text = text.split("<|im_end|>")[0]
    return text.strip()


def content(text):
    words = re.findall(r"[a-z']+", text.lower())
    return {word for word in words if word not in STOP and len(word) > 2}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", required=True)
    parser.add_argument("--render", required=True)
    parser.add_argument("--prompt", required=True)
    parser.add_argument("--tokens", type=int, default=160)
    parser.add_argument(
        "--model",
        default="/mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf",
    )
    parser.add_argument(
        "--mmproj",
        default="/mnt/storage/models/llama.cpp/mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf",
    )
    args = parser.parse_args()

    baseline = ask(args.model, args.mmproj, args.source, args.prompt, args.tokens)
    render = ask(args.model, args.mmproj, args.render, args.prompt, args.tokens)
    a, b = content(baseline), content(render)
    shared = sorted(a & b)
    union = a | b
    print("== baseline (source frame)\n" + baseline)
    print("\n== render\n" + render)
    print("\nshared:", ", ".join(shared) if shared else "(none)")
    print("source-only:", ", ".join(sorted(a - b)) or "(none)")
    print("render-only:", ", ".join(sorted(b - a)) or "(none)")
    print("agreement (Jaccard): %.3f" % (len(a & b) / max(len(union), 1)))


if __name__ == "__main__":
    main()

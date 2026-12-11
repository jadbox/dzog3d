#!/usr/bin/env python3
"""Pure-visual public cut: form/field, glass/opaque, light in flight. No text."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "out/1028_implicate_visual.mp4"
TMP = Path("/tmp/opencode/implicate_visual")
PARTS = [
    ROOT / "out/1026_field_window_loop.mp4",
    ROOT / "out/1027_matter_light_loop.mp4",
    ROOT / "out/1024_light_flight_clean.mp4",
]


def main() -> None:
    TMP.mkdir(parents=True, exist_ok=True)
    listing = TMP / "list.txt"
    listing.write_text("".join(f"file '{p}'\n" for p in PARTS))
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "concat", "-safe", "0", "-i", str(listing),
        "-c", "copy", str(OUT),
    ]
    try:
        subprocess.run(cmd, check=True)
    except subprocess.CalledProcessError:
        cmd = [
            "ffmpeg", "-y", "-v", "error",
            "-f", "concat", "-safe", "0", "-i", str(listing),
            "-c:v", "libsvtav1", "-preset", "8", "-crf", "32", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-b:a", "128k", str(OUT),
        ]
        subprocess.run(cmd, check=True)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()

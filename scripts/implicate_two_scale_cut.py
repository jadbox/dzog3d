#!/usr/bin/env python3
"""Two-scale public cut: the room's whole light field, the two-slit form,
and the return.

`1046_implicate_ambient.mp4` is the room cut with a 10% ambient whole-room
base: the room is present before the pulse, the wave unfolds it, and the
return leaves the whole. `1044_twoslit_toggle.mp4` is the two-slit chamber
with one-slit and which-path states. The cut joins them: room (whole),
chamber (form/measurement), room (return).
"""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROOM = ROOT / "out/1046_implicate_ambient.mp4"
CHAMBER = ROOT / "out/1044_twoslit_toggle.mp4"
OUT = ROOT / "out/1045_implicate_two_scale.mp4"


def main() -> None:
    filter_complex = (
        "[0:v]trim=0:10,setpts=PTS-STARTPTS[v0];"
        "[1:v]scale=1920:1080,trim=0:18,setpts=PTS-STARTPTS[v1];"
        "[0:v]trim=20:28,setpts=PTS-STARTPTS[v2];"
        "[v0][v1][v2]concat=n=3:v=1:a=0[v]"
    )
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-i", str(ROOM), "-i", str(CHAMBER),
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-filter_complex", filter_complex,
        "-map", "[v]", "-map", "2:a", "-shortest",
        "-c:v", "libsvtav1", "-preset", "8", "-crf", "32",
        "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", str(OUT),
    ]
    subprocess.run(cmd, check=True)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()

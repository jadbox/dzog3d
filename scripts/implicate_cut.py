#!/usr/bin/env python3
"""Assemble the P1.4 public cut: field window -> matter/light -> pilot -> end."""
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "out/1025_implicate.mp4"
TMP = Path("/tmp/opencode/implicate_cut")
FIELD = ROOT / "out/1022_field_window.mp4"
LIGHT = ROOT / "out/1024_light_flight.mp4"
MATTER = ROOT / "out/1021_matter_light.png"
SANS = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
SANSB = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
W, H = 1920, 1080
FPS = 24


def end_card() -> Path:
    img = Image.new("RGB", (W, H), (4, 7, 10))
    d = ImageDraw.Draw(img)
    f_kick = ImageFont.truetype(SANSB, 20)
    f_big = ImageFont.truetype(SANSB, 54)
    f_sub = ImageFont.truetype(SANS, 26)
    d.text((84, 84), "THE UNDIVIDED FIELD", font=f_kick, fill=(120, 190, 220, 255))
    d.text((80, 132), "The whole is inferred, not shown.", font=f_big, fill=(238, 246, 255, 255))
    d.text((84, 214), "One field. One clock. Many faces.", font=f_sub, fill=(165, 185, 205, 255))
    d.text((84, H - 120), "observed never upgrades · inference is labelled", font=ImageFont.truetype(SANS, 22), fill=(110, 135, 155, 255))
    d.text((W - 300, H - 54), "dzog", font=f_kick, fill=(90, 105, 125, 255))
    path = TMP / "end.png"
    img.save(path)
    return path


def segment(image: Path, seconds: float, out: Path) -> None:
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-loop", "1", "-i", str(image),
        "-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=44100",
        "-t", str(seconds), "-r", str(FPS),
        "-vf", "fade=t=in:st=0:d=0.4,fade=t=out:st={:.1f}:d=0.4".format(seconds - 0.4),
        "-c:v", "libsvtav1", "-preset", "8", "-crf", "32", "-pix_fmt", "yuv420p",
        "-c:a", "aac", "-b:a", "128k", str(out),
    ]
    subprocess.run(cmd, check=True)


def main() -> None:
    TMP.mkdir(parents=True, exist_ok=True)
    end = end_card()
    matter_seg = TMP / "matter.mp4"
    end_seg = TMP / "end.mp4"
    segment(MATTER, 8.0, matter_seg)
    segment(end, 5.0, end_seg)
    listing = TMP / "list.txt"
    listing.write_text("".join(f"file '{p}'\n" for p in [FIELD, LIGHT, matter_seg, end_seg]))
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        "-f", "concat", "-safe", "0", "-i", str(listing),
        "-c", "copy", str(OUT),
    ]
    try:
        subprocess.run(cmd, check=True)
    except subprocess.CalledProcessError:
        # Different AV1 extradata: re-encode the join rather than hide a failure.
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

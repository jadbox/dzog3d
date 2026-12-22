#!/usr/bin/env bash
# Download no-commentary gameplay sources for the real-capture corpus.
# Output is intentionally git-ignored under sources/.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p sources
fetch() {
  local name="$1" id="$2" trim_start="${3:-0}"
  if [ -s "sources/${name}.mp4" ]; then
    echo "have sources/${name}.mp4"
    return
  fi
  yt-dlp --no-playlist --no-warnings --no-progress \
    -f "bv*[height<=720]+ba/b[height<=720]" \
    --merge-output-format mp4 \
    -o "sources/${name}.%(ext)s" \
    "https://www.youtube.com/watch?v=${id}"
  if [ "${trim_start}" != "0" ]; then
    ffmpeg -y -loglevel error -ss "${trim_start}" -i "sources/${name}.mp4" \
      -c copy -avoid_negative_ts make_zero "sources/${name}.cut.mp4"
    mv "sources/${name}.cut.mp4" "sources/${name}.mp4"
  fi
}
fetch quake2_rtx_no_commentary zd_V9iE2Zmk 128
fetch wolf3d_no_commentary 2d9wVg797KI 17
fetch doom2_no_commentary LQRouOB0VYM 6
fetch doom3_no_commentary 9ayh1BRtrW4

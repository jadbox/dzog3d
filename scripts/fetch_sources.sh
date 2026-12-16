#!/usr/bin/env bash
# Download no-commentary gameplay sources for the real-capture corpus.
# Output is intentionally git-ignored under sources/.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p sources
fetch() {
  local name="$1" id="$2"
  if [ -s "sources/${name}.mp4" ]; then
    echo "have sources/${name}.mp4"
    return
  fi
  yt-dlp --no-playlist --no-warnings --no-progress \
    -f "bv*[height<=720]+ba/b[height<=720]" \
    --merge-output-format mp4 \
    -o "sources/${name}.%(ext)s" \
    "https://www.youtube.com/watch?v=${id}"
}
fetch quake2_rtx_no_commentary zd_V9iE2Zmk
fetch wolf3d_no_commentary 2d9wVg797KI
fetch doom2_no_commentary LQRouOB0VYM
fetch doom3_no_commentary 9ayh1BRtrW4

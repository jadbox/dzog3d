#!/usr/bin/env bash
# Launch the interactive demo3d window. Run from a terminal inside the desktop
# session; a launcher may have neither a display environment nor cargo on PATH.
set -euo pipefail
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
cd "$here"

headless=0
for arg in "$@"; do
  if [[ "$arg" == "--showcase-video" || "$arg" == "--phase2-check" || "$arg" == "--fixture" || "$arg" == "--bench" ]]; then
    headless=1
  fi
done
if [[ "$headless" -eq 0 && -z "${WAYLAND_DISPLAY:-}" && -z "${DISPLAY:-}" ]]; then
  echo "demo3d: no graphical session (WAYLAND_DISPLAY and DISPLAY are unset)." >&2
  echo "demo3d: run this from a terminal inside your desktop session." >&2
  exit 2
fi

state="${XDG_STATE_HOME:-$HOME/.local/state}/dzog3d"
mkdir -p "$state"
bin="$here/target/fast/demo3d"

if command -v cargo >/dev/null 2>&1; then
  # Incremental: usually under a second. Build errors stay on the terminal.
  cargo build -q -p dzog-play --profile fast --bin demo3d
elif [[ ! -x "$bin" ]]; then
  echo "demo3d: cargo is not on PATH and $bin is missing." >&2
  exit 2
fi

# Mirror stderr to a log so a launcher without a terminal still leaves a trace.
exec "$bin" "$@" 2> >(tee "$state/demo3d.log" >&2)

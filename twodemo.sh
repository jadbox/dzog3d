#!/usr/bin/env bash
# Two-slit chamber with a volumetric guided-dust medium.
set -euo pipefail
cd "$(dirname "$0")"
python3 scripts/twoslit_dust_demo.py "$@"

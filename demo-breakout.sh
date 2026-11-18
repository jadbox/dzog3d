#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
exec cargo run -p dzog-play --profile fast --bin rheo-breakout -- "$@"

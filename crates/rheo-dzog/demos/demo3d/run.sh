#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
exec cargo run -p rheo-dzog-render --profile fast --example demo3d -- "$@"

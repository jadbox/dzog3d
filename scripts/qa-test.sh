#!/usr/bin/env zsh
# Test loop with the driver shader cache warmed first: the render suite's first
# RoomRenderer otherwise pays the cold JIT in one test (~66 s measured). The
# fixture is the cheapest engine binary that compiles every pipeline.
set -eu
cd "$(dirname "$0")/.."

cargo build -q --profile fast -p dzog-play --bin demo3d
target/fast/demo3d --fixture > /dev/null 2>&1

cargo test --profile fast "$@"

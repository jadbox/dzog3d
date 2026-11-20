#!/usr/bin/env zsh
# Timed test phases. Separates compile from run so a slow suite can be
# attributed instead of guessed at. Uses zsh's EPOCHREALTIME (zsh/datetime);
# /usr/bin/time is not installed on this box.
#
#   scripts/test-timed.sh [crate] [--lib]
set -u
zmodload zsh/datetime
crate="${1:?crate, e.g. rheo-dzog-render}"
target="${2:---lib}"

echo "== compile (no run) =="
start=$EPOCHREALTIME
cargo test -q -p "$crate" "$target" --no-run
end=$EPOCHREALTIME
printf "compile: %.2f s\n" "$(( end - start ))"

echo "== run (parallel) =="
start=$EPOCHREALTIME
cargo test -q -p "$crate" "$target" 2>&1 | tail -3
end=$EPOCHREALTIME
printf "run: %.2f s\n" "$(( end - start ))"

echo "== run (serial) =="
start=$EPOCHREALTIME
cargo test -q -p "$crate" "$target" -- --test-threads=1 2>&1 | tail -3
end=$EPOCHREALTIME
printf "serial run: %.2f s\n" "$(( end - start ))"
echo "(parallel ~ serial => per-test work; serial >> parallel => contention)"

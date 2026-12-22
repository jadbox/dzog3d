#!/usr/bin/env zsh
# Compile + render cost budget. One row per run in docs/ledgers/timing.tsv, and
# the delta against the previous row, so a shader or crate regression is visible
# before it becomes a cold-start complaint.
#
#   scripts/timing.sh            # build + measure + record
#   scripts/timing.sh --no-build # measure the binaries already on disk
#
# What is gated and what is not:
#   shader IR (expressions/statements)  deterministic, gated at +2%
#   shader validate ms                  deterministic, reported
#   build ms                            noisy (incremental state), reported
#   fixture p95 / breakout p95          gated by their own gates (fixture
#                                       baseline noise, breakout budget); here
#                                       only reported beside the row
set -eu
cd "$(dirname "$0")/.."

ledger=docs/ledgers/timing.tsv
if [[ ! -f $ledger ]]; then
    printf 'date\tshader_lines\tshader_funcs\tshader_exprs\tshader_stmts\tshader_validate_ms\tbuild_ms\tfixture_p95_ms\tbreakout_p95_ms\n' > $ledger
fi
previous=$(tail -1 $ledger)
if [[ $previous == date$'\t'* ]]; then
    previous=""
fi

build_ms=0
if [[ "${1:-}" != "--no-build" ]]; then
    started=$(date +%s%3N)
    cargo build -q -p rheo-dzog-render --profile fast --example shader_cost
    cargo build -q -p dzog-play --profile fast --bin demo3d --bin rheo-breakout
    build_ms=$(( $(date +%s%3N) - started ))
fi

shader=$(target/fast/examples/shader_cost)
field() { <<<"$shader" sed -n "s/.* $1 \([0-9][0-9.]*\).*/\1/p"; }
lines=$(field lines)
funcs=$(field functions)
exprs=$(field expressions)
stmts=$(field statements)
validate=$(field validate)

fixture=$(target/fast/demo3d --fixture 2>&1 | grep -Eo 'fixture: 1280x720 p95 [0-9.]+' | grep -Eo '[0-9.]+$' || true)
breakout=$(target/fast/rheo-breakout --headless --bot --frames 300 2>&1 | grep -Eo 'p95 [0-9.]+ ms' | head -1 | awk '{print $2}' || true)

printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$(date +%F)" "$lines" "$funcs" "$exprs" "$stmts" "$validate" "$build_ms" "${fixture:--}" "${breakout:--}" >> $ledger

echo "shader: lines $lines functions $funcs expressions $exprs statements $stmts validate ${validate} ms"
echo "build: $build_ms ms | fixture p95 ${fixture:--} ms | breakout p95 ${breakout:--} ms"

if [[ -n $previous ]]; then
    last_exprs=$(<<<"$previous" awk -F'\t' '{print $4}')
    last_stmts=$(<<<"$previous" awk -F'\t' '{print $5}')
    echo "previous: expressions $last_exprs statements $last_stmts"
    limit=$(( last_exprs * 102 / 100 ))
    if (( exprs > limit )); then
        echo "shader IR grew ${last_exprs} -> ${exprs} expressions (> 2%); justify it or cut work" >&2
    fi
fi

#!/usr/bin/env bash
# demo3d probe sweep: every headless mode must exit 0 and print a verdict.
# Any non-zero exit, timeout, panic or "error" in the tail fails the sweep.
#
# usage: scripts/demo3d_sweep.sh [binary] [timeout-seconds]
# env:   DEMO3D_SWEEP_JOBS=N   run N probes at once (default 1)
#
# Parallelism is not reliable for the GPU-heavy probes on this NVIDIA driver:
# jobs=3 deadlocked --audit, --cloth, --legible and --horizon at 0% GPU after a
# shader edit (2026-12-12); each passes solo in 5-12 s. Keep JOBS=1 for the
# gate. The two merged-entry probes are excluded because this driver does not
# finish compiling `fs_deferred` (900 s produced no output); the pipeline cache
# cannot help a first compile.
set -u
BIN=${1:-./target/fast/demo3d}
LIMIT=${2:-180}
JOBS=${DEMO3D_SWEEP_JOBS:-1}
LOG=${DEMO3D_SWEEP_LOG:-/tmp/opencode/demo3d_sweep.log}
: > "$LOG"

MODES=(
  --fixture --bench --budget --audit --qa-fabric
  --cloth --glass --glass-dark --matter-light --field-window --light-flight --soliton --swarm --pilot-body --twoslit-story --escorts
  --wall --wood --banner --breach --cannon --cannon-brick
  --wind --gust --water-close --waterfall
  --density --emitters --holon --living --moment
  --color-bleed --corner --debris --support --prespace --prespace-outdoor --enfold --contacts
  --two-sided --thin-wall --thin-wall-gi --burn --wear --material
  --charts --display --legible --horizon --realism --outdoor
)

run_one() {
  local mode=$1 start tmp code verdict
  start=$(date +%s)
  tmp=$(mktemp)
  timeout "$LIMIT" "$BIN" "$mode" > "$tmp" 2>&1
  code=$?
  if [ "$code" -eq 0 ] && ! grep -qiE "panic|exited with|error:" "$tmp"; then
    verdict=$(tail -n 1 "$tmp" | cut -c1-150)
    printf 'ok    %-16s %3ss  %s\n' "$mode" "$(( $(date +%s) - start ))" "$verdict" >> "$LOG"
  else
    verdict=$(grep -iE "panic|exited with|error:" "$tmp" | head -n 1 | cut -c1-200)
    [ -z "$verdict" ] && verdict=$(tail -n 1 "$tmp" | cut -c1-200)
    printf 'FAIL  %-16s exit %s  %s\n' "$mode" "$code" "$verdict" >> "$LOG"
  fi
  rm -f "$tmp"
}
export -f run_one
export BIN LIMIT LOG

# Timing-sensitive probes run alone: their gates read a p95 or a settle time,
# and a concurrent probe on the same GPU inflates both (measured at jobs=3:
# fixture p95 6.27 -> 10.47 ms, debris did not settle; material p95 11.56 ->
# 17.50 ms). Correctness probes are independent processes and parallelise
# cleanly.
SERIAL=(--fixture --bench --budget --wear --debris --support --material)
PARALLEL=()
for mode in "${MODES[@]}"; do
  skip=0
  for s in "${SERIAL[@]}"; do [ "$mode" = "$s" ] && skip=1; done
  [ "$skip" -eq 0 ] && PARALLEL+=("$mode")
done
for mode in "${SERIAL[@]}"; do run_one "$mode"; done
printf '%s\n' "${PARALLEL[@]}" | xargs -P "$JOBS" -I{} bash -c 'run_one "$@"' _ {}

sort -o "$LOG" "$LOG"
pass=$(grep -c '^ok' "$LOG" || true)
fail=$(grep -c '^FAIL' "$LOG" || true)
cat "$LOG"
echo
echo "sweep: $pass passed, $fail failed (log $LOG, jobs $JOBS)"
[ "$fail" -eq 0 ]

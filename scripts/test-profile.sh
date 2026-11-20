#!/usr/bin/env zsh
# Per-module test timing. The lib suite is ~280 s; this finds where it goes.
# Uses zsh's EPOCHREALTIME, not /usr/bin/time (not installed on this box).
# Usage: scripts/test-profile.sh [crate]
set -u
zmodload zsh/datetime   # EPOCHREALTIME
crate="${1:-rheo-dzog-render}"
out=/tmp/opencode
mkdir -p "$out"

cargo test -q -p "$crate" --lib -- --list 2>/dev/null | grep ': test$' > "$out/test_names.txt"
echo "tests: $(grep -c . "$out/test_names.txt")"

python3 - "$out/test_names.txt" "$out/test_modules.txt" <<'PY'
import sys
names = [l.strip().rsplit(": ", 1)[0] for l in open(sys.argv[1]) if l.strip()]
mods = sorted({n.rsplit("::", 1)[0] + "::" if "::" in n else n for n in names})
open(sys.argv[2], "w").write("\n".join(mods) + "\n")
print(f"modules: {len(mods)}")
PY

: > "$out/test_times.txt"
while IFS= read -r module; do
    start=$EPOCHREALTIME
    cargo test -q -p "$crate" --lib -- "$module" > /dev/null 2>&1
    end=$EPOCHREALTIME
    printf "%.2f\t%s\n" "$(( end - start ))" "$module" >> "$out/test_times.txt"
done < "$out/test_modules.txt"

echo "== slowest modules (wall seconds, module) =="
sort -rn "$out/test_times.txt" | head -12
echo "== total =="
awk -F'\t' '{s+=$1} END {printf "%.1f s across %d modules\n", s, NR}' "$out/test_times.txt"

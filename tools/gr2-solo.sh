#!/usr/bin/env bash
# Fixed-tick solo pace matrix. Paths are relative to the repository root.
set -euo pipefail

if [ "$#" -ne 2 ]; then
    printf 'Usage: bash tools/gr2-solo.sh ASSESSMENT_BINARY FRESH_OUTPUT_DIRECTORY\n' >&2
    exit 2
fi

repository=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repository"
binary=$1
output=$2
if [ ! -x "$binary" ]; then
    printf 'Assessment binary is not executable: %s\n' "$binary" >&2
    exit 1
fi
if [ -e "$output" ]; then
    printf 'Assessment output already exists: %s\n' "$output" >&2
    exit 1
fi
mkdir -p -- "$output"
# Keep the tested executable even if the worktree is rebuilt during the batch.
snapshot="$output/$(basename -- "$binary")"
cp -- "$binary" "$snapshot"
git rev-parse HEAD > "$output/source-head.txt"
git diff HEAD -- src crates assets/cars assets/tracks > "$output/source.patch"
# Include new source files before they are committed, without capturing .env.
while IFS= read -r -d '' source; do
    diff_status=0
    git diff --no-index -- /dev/null "$source" >> "$output/source.patch" || diff_status=$?
    if [ "$diff_status" -gt 1 ]; then
        exit "$diff_status"
    fi
done < <(git ls-files --others --exclude-standard -z -- src crates assets/cars assets/tracks)

common=(--ai-module gr2 --car assets/cars/RR/ReverseRally.car --skill 100 --consistency 10
    --seed 0 --laps 11 --ticks 60000 --fuel-use 0 --tyre-wear 0 --damage 0
    --require-complete)
# Termas only admits narrower racing lines for some cars. Exercise every
# bundled course with both Arrow and Vireo, including Termas.
for car in 3 6; do
    "$snapshot" "${common[@]}" --car-index "$car" \
        --track-root assets/tracks/RR --output "$output/rr-$car"
done

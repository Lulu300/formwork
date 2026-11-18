#!/usr/bin/env bash
# Runs the release CLI on the real files in samples/ (SPEC §15). Local only: samples/ is
# private and never in CI.
#
# With a throwaway FORMWORK_HOME and output folder:
# - `profile new` from each template (samples/*.docx, samples/*.dotx);
# - MD → DOCX → MD of samples/demo/demo.md with each of those profiles;
# - DOCX → MD of each samples/*.docx in plain mode (no Formwork metadata).
#
# Prints only counts, exit codes and warning IDs, never names or content from the files.
# Exits with 1 when a command fails (exit code 1); warnings (exit code 2) are reported only.
#
# Usage: scripts/samples-check.sh [samples folder, default: samples/ at the repo root]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
samples=${1:-$root/samples}
if [[ ! -d $samples ]]; then
    echo "error: no samples folder at $samples" >&2
    exit 1
fi

work=$(mktemp -d -t formwork-XXXX)
trap 'rm -rf "$work"' EXIT
export FORMWORK_HOME="$work/home"

echo "Building the release CLI..."
cargo build --quiet --release -p formwork --manifest-path "$root/Cargo.toml"
formwork="$root/target/release/formwork"

errors=0
# Runs the CLI and prints `<label>: exit <code>, warnings: <ID ×count>…`.
# Only the warning IDs of stderr are kept; stdout and messages are dropped.
run() {
    local label=$1
    shift
    local status=0
    "$formwork" "$@" >/dev/null 2>"$work/stderr" || status=$?
    local ids
    ids=$(sed -n 's/^\([A-Z][A-Z]*-[0-9][0-9]*\): .*/\1/p' "$work/stderr" | sort | uniq -c |
        awk '{printf " %s×%s", $2, $1}')
    echo "$label: exit $status, warnings:${ids:- none}"
    if [[ $status -eq 1 ]]; then errors=$((errors + 1)); fi
    return 0
}

# Number of lines of a file, 0 when it is missing.
lines() { if [[ -f $1 ]]; then wc -l <"$1" | tr -d ' '; else echo 0; fi; }

shopt -s nullglob
templates=("$samples"/*.docx "$samples"/*.dotx)
echo "Templates: ${#templates[@]}"
index=0
for template in ${templates[@]+"${templates[@]}"}; do
    index=$((index + 1))
    run "template $index: profile new" profile new --from "$template" --id "sample-$index"
done

demo="$samples/demo/demo.md"
if [[ -f $demo ]]; then
    for ((index = 1; index <= ${#templates[@]}; index++)); do
        out="$work/demo-$index"
        mkdir -p "$out"
        run "demo with profile $index: MD → DOCX" convert "$demo" -o "$out/demo.docx" --profile "sample-$index"
        run "demo with profile $index: DOCX → MD" convert "$out/demo.docx" -o "$out/back.md"
        changed=$(diff "$demo" "$out/back.md" | grep -c '^[<>]' || true)
        echo "demo with profile $index: $(lines "$demo") lines in, $(lines "$out/back.md") lines back, $changed lines differ"
    done
else
    echo "No demo/demo.md"
fi

index=0
for docx in "$samples"/*.docx; do
    index=$((index + 1))
    out="$work/plain-$index"
    mkdir -p "$out"
    run "docx $index: DOCX → MD (plain)" convert "$docx" -o "$out/back.md" --profile default
    images=$(find "$out" -type f ! -name back.md | wc -l | tr -d ' ')
    echo "docx $index: $(lines "$out/back.md") lines, $images images"
done

echo "Commands failed: $errors"
[[ $errors -eq 0 ]]

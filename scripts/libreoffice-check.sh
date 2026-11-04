#!/usr/bin/env bash
# Checks that Formwork documents open in LibreOffice (SPEC §15, DOCX validity).
#
# Converts every fixture in tests/fixtures/ to DOCX with the built-in default profile
# (release CLI, throwaway FORMWORK_HOME), writes the two synthetic test templates, then
# opens each DOCX with `soffice --headless --convert-to pdf`. A file fails on a conversion
# error, a non-zero soffice exit, a missing or empty PDF, or a timeout. Every failure is
# named; the script exits with 1 when there is at least one.
#
# Usage: scripts/libreoffice-check.sh
# Environment: SOFFICE (path of soffice, else found on PATH or in the macOS app bundle),
# LIBREOFFICE_TIMEOUT (seconds per document, default 120).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
limit=${LIBREOFFICE_TIMEOUT:-120}

soffice=${SOFFICE:-}
if [[ -z $soffice ]]; then
    for candidate in soffice libreoffice /Applications/LibreOffice.app/Contents/MacOS/soffice; do
        if command -v "$candidate" >/dev/null; then
            soffice=$(command -v "$candidate")
            break
        fi
    done
fi
if [[ -z $soffice ]]; then
    echo "error: LibreOffice not found; install it or set SOFFICE to the soffice binary" >&2
    exit 1
fi

# Runs a command with a time limit; exit 124 means it timed out.
with_timeout() {
    if command -v timeout >/dev/null; then
        timeout --kill-after=10 "$limit" "$@"
    else
        # macOS without coreutils: SIGALRM ends the command after the limit.
        local status=0
        perl -e 'alarm shift; exec @ARGV or die "exec: $!"' "$limit" "$@" || status=$?
        if [[ $status -eq 142 ]]; then return 124; fi
        return "$status"
    fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export FORMWORK_HOME="$work/home"
mkdir -p "$work/docx" "$work/pdf"

echo "Building the release CLI and the templates example..."
cargo build --quiet --release -p formwork --manifest-path "$root/Cargo.toml"
formwork="$root/target/release/formwork"
cargo run --quiet -p formwork-ops --example templates --manifest-path "$root/Cargo.toml" -- "$work/docx"

failures=0
fail() {
    echo "FAIL $1: $2" >&2
    failures=$((failures + 1))
}

for input in "$root"/tests/fixtures/*/*/input.md; do
    name=$(basename "$(dirname "$input")")
    status=0
    # Fixtures have no front matter; the default profile requires a title.
    "$formwork" convert "$input" -o "$work/docx/$name.docx" --set "title=$name" >/dev/null 2>&1 || status=$?
    # Exit 2 is a conversion with warnings, which fixtures are written to trigger.
    if [[ $status -ne 0 && $status -ne 2 ]]; then
        fail "$name" "formwork convert exited with $status"
    fi
done

count=0
opened=0
for docx in "$work"/docx/*.docx; do
    name=$(basename "$docx" .docx)
    count=$((count + 1))
    status=0
    # A private LibreOffice profile: no clash with a running instance or another run.
    with_timeout "$soffice" "-env:UserInstallation=file://$work/lo-profile" --headless \
        --convert-to pdf --outdir "$work/pdf" "$docx" >/dev/null 2>&1 || status=$?
    if [[ $status -eq 124 ]]; then
        fail "$name" "soffice timed out after $limit s"
    elif [[ $status -ne 0 ]]; then
        fail "$name" "soffice exited with $status"
    elif [[ ! -s "$work/pdf/$name.pdf" ]]; then
        fail "$name" "no PDF or an empty PDF"
    else
        opened=$((opened + 1))
    fi
done

echo "LibreOffice opened $opened of $count documents; $failures failures."
[[ $failures -eq 0 ]]

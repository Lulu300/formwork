#!/usr/bin/env bash
# Renders the preview images shipped with the built-in profile (SPEC §6.1, V3 D11).
#
# Renders the built-in `default` through `formwork profile preview`, in a temporary
# Formwork folder, and writes its record and images to profiles/default/previews/en/.
# The record names the engine and the hash of the profile it was rendered from. Run it
# whenever profiles/default/ changes: a test fails until the previews match the profile.
# When the page count changes, update DEFAULT_PREVIEW_IMAGES in crates/core/src/family.rs.
#
# Usage: scripts/default-previews.sh [word|libreoffice]
# Default engine: Word when it is installed (macOS), else LibreOffice.
# On macOS, Word may only write to `word-export` in the user's Formwork folder (PDF-01):
# the temporary folder links its own `word-export` there.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
lang=en
out="$root/profiles/default/previews/$lang"
word_app="/Applications/Microsoft Word.app"

engine=${1:-}
if [ -z "$engine" ]; then
    if [ "$(uname)" = Darwin ] && [ -d "$word_app" ]; then
        engine=word
    elif command -v soffice >/dev/null || command -v libreoffice >/dev/null \
        || [ -d /Applications/LibreOffice.app ]; then
        engine=libreoffice
    else
        echo "default-previews: neither Word nor LibreOffice is installed" >&2
        exit 1
    fi
fi

home=$(mktemp -d "${TMPDIR:-/tmp}/formwork-XXXXXX")
# Removes the link to the granted Word folder, never what it points to.
trap 'rm -rf "$home"' EXIT
if [ "$engine" = word ] && [ "$(uname)" = Darwin ]; then
    granted="$HOME/Library/Application Support/Formwork/word-export"
    mkdir -p "$granted"
    ln -s "$granted" "$home/word-export"
fi

# Exit code 2 means warnings, printed by the command: the images are still made.
status=0
FORMWORK_HOME="$home" cargo run --quiet -p formwork --manifest-path "$root/Cargo.toml" -- \
    profile preview default --lang "$lang" --pdf-engine "$engine" >/dev/null || status=$?
if [ "$status" -ne 0 ] && [ "$status" -ne 2 ]; then
    exit "$status"
fi

# The uninstalled built-in keeps its render in cache/previews/default/<lang>/<hash>/.
rendered=("$home/cache/previews/default/$lang"/*/)
if [ "${#rendered[@]}" -ne 1 ] || [ ! -f "${rendered[0]}previews.yaml" ]; then
    echo "default-previews: no rendered previews in $home/cache/previews" >&2
    exit 1
fi
rm -rf "$out"
mkdir -p "$out"
cp "${rendered[0]}previews.yaml" "${rendered[0]}"*.png "$out/"
echo "Wrote $(ls "$out" | wc -l | tr -d ' ') files to $out ($engine):"
cat "$out/previews.yaml"

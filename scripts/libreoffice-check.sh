#!/usr/bin/env bash
# Checks that Formwork documents open in LibreOffice (SPEC §15, DOCX validity).
#
# Converts every fixture and writes the synthetic test templates
# (scripts/convert-fixtures.sh), or reads the shared corpus of FORMWORK_CORPUS, then opens
# each DOCX with `soffice --headless --convert-to pdf`, with a LibreOffice profile and PDF
# folder of its own. A file fails on a conversion error, a non-zero soffice exit, a missing
# or empty PDF, or a timeout. Every failure is named; the script exits with 1 when there
# is at least one.
#
# Usage: scripts/libreoffice-check.sh
# Environment: SOFFICE (path of soffice, else found on PATH or in the macOS app bundle),
# LIBREOFFICE_TIMEOUT (seconds per document, default 120), FORMWORK_CORPUS (a corpus
# sealed by `scripts/convert-fixtures.sh --corpus`, read instead of converting).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=/dev/null
source "$root/scripts/convert-fixtures.sh"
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
trap 'finish_check $? "LibreOffice check" "$work"' EXIT
mkdir -p "$work/pdf"

failures=0
fail() {
    echo "FAIL $1: $2" >&2
    failures=$((failures + 1))
}

docx_folder=${FORMWORK_CORPUS:-}
if [[ -n $docx_folder ]]; then
    open_corpus
else
    docx_folder=$work/docx
    # A failed conversion is named by the script; the documents it wrote are still opened.
    if ! "$root/scripts/convert-fixtures.sh" "$docx_folder"; then
        failures=$((failures + 1))
    fi
fi

count=0
opened=0
for docx in "$docx_folder"/*.docx; do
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

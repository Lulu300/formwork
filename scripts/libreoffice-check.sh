#!/usr/bin/env bash
# Checks that Formwork documents open in LibreOffice (SPEC §15, DOCX validity).
#
# Converts every fixture and writes the synthetic test templates
# (scripts/convert-fixtures.sh), or reads the shared corpus of FORMWORK_CORPUS, then opens
# each DOCX with `soffice --headless --convert-to pdf`. Several workers share the documents,
# each with a LibreOffice profile of its own. A file fails on a conversion error, a non-zero
# soffice exit, a missing or empty PDF, a timeout, or a worker that stopped before its
# result. Every failure is named; the script exits with 1 when there is at least one.
#
# Usage: scripts/libreoffice-check.sh
# Environment: SOFFICE (path of soffice, else found on PATH or in the macOS app bundle),
# LIBREOFFICE_TIMEOUT (seconds per document, default 120), LIBREOFFICE_JOBS (number of
# workers, default half of the processors, at most 8: other CI jobs share the host),
# FORMWORK_CORPUS (a corpus sealed by `scripts/convert-fixtures.sh --corpus`, read instead
# of converting).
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

jobs=${LIBREOFFICE_JOBS:-}
if [[ -z $jobs ]]; then
    jobs=$(($(getconf _NPROCESSORS_ONLN) / 2))
    jobs=$((jobs < 1 ? 1 : jobs > 8 ? 8 : jobs))
elif [[ ! $jobs =~ ^[1-9][0-9]*$ ]]; then
    echo "error: LIBREOFFICE_JOBS is not a number of workers: $jobs" >&2
    exit 1
fi

# The time limit of a conversion, as the start of its command.
if command -v timeout >/dev/null; then
    limited=(timeout --kill-after=10 "$limit")
else
    # macOS without coreutils: SIGALRM ends the command after the limit.
    limited=(perl -e 'alarm shift; exec @ARGV or die "exec: $!"' "$limit")
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/formwork-XXXXXX")
workers=()

# Stops the workers that still run, each with its LibreOffice.
stop_workers() {
    if [[ ${#workers[@]} -gt 0 ]]; then
        kill "${workers[@]}" 2>/dev/null || true
        wait
    fi
}
trap 'status=$?; stop_workers; finish_check "$status" "LibreOffice check" "$work"' EXIT
# An interrupted check fails: without these, the exit trap can read the status 0.
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir -p "$work/pdf" "$work/claimed" "$work/results"

failures=0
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

# Opens documents until none is left. A worker takes a document by making its folder in
# `claimed`, which only one can do, and leaves `opened` or `failed` in `results`.
open_documents() {
    local profile=$work/lo-profile-$1 docx name status problem conversion=
    trap '[[ -z $conversion ]] || { kill "$conversion" 2>/dev/null; wait "$conversion"; }; exit 143' HUP INT TERM
    for docx in "$docx_folder"/*.docx; do
        name=$(basename "$docx" .docx)
        mkdir "$work/claimed/$name" 2>/dev/null || continue
        status=0
        # In the background, so that the trap above can stop it.
        "${limited[@]}" "$soffice" "-env:UserInstallation=file://$profile" --headless \
            --convert-to pdf --outdir "$work/pdf" "$docx" >/dev/null 2>&1 &
        conversion=$!
        wait "$conversion" || status=$?
        conversion=
        problem=
        # 124 is the timeout of coreutils, 142 the SIGALRM of perl.
        if [[ $status -eq 124 || $status -eq 142 ]]; then
            problem="soffice timed out after $limit s"
        elif [[ $status -ne 0 ]]; then
            problem="soffice exited with $status"
        elif [[ ! -s "$work/pdf/$name.pdf" ]]; then
            problem="no PDF or an empty PDF"
        fi
        if [[ -z $problem ]]; then
            echo opened >"$work/results/$name"
        else
            fail_output "$name" "$problem" || echo failed >"$work/results/$name"
            # A LibreOffice that failed can leave its profile locked for the next document.
            rm -rf "$profile"
        fi
    done
}

for ((worker = 1; worker <= jobs; worker++)); do
    open_documents "$worker" &
    workers+=("$!")
done
wait
workers=()

count=0
opened=0
for docx in "$docx_folder"/*.docx; do
    name=$(basename "$docx" .docx)
    count=$((count + 1))
    case $(cat "$work/results/$name" 2>/dev/null) in
        opened) opened=$((opened + 1)) ;;
        # Its worker named it.
        failed) failures=$((failures + 1)) ;;
        *) fail_output "$name" "no result: its worker stopped" || failures=$((failures + 1)) ;;
    esac
done

echo "LibreOffice opened $opened of $count documents with $jobs workers; $failures failures."
[[ $failures -eq 0 ]]

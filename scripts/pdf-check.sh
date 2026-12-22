#!/usr/bin/env bash
# Checks the LibreOffice PDF engine (SPEC §11 and §15, PITFALLS PDF-03).
#
# Converts a few fixtures (scripts/convert-fixtures.sh), exports them to PDF through
# formwork-pdf, and checks that each PDF is valid, has text, and that each entry of its
# table of contents has the right page number (crates/pdf/examples/pdf_check.rs).
# Exits with 1 when a document fails; each failure is named. With a shared corpus, the
# documents are copied into the work folder first, as each PDF is written next to its DOCX.
#
# Usage: scripts/pdf-check.sh
# Environment: SOFFICE (path of soffice, else found on PATH or in the default install folder).
#   FORMWORK_CARGO_PROFILE (default `release`; CI sets `dev` to reuse the debug build its
#   tests already made). FORMWORK_CORPUS (a corpus sealed by
#   `scripts/convert-fixtures.sh --corpus`, read instead of converting).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=/dev/null
source "$root/scripts/convert-fixtures.sh"
work=$(mktemp -d "${TMPDIR:-/tmp}/formwork-XXXXXX")
trap 'finish_check $? "PDF check" "$work"' EXIT

# FTR-15 and FTR-01 have table of contents entries; the others cover code, tables, images
# and French typography.
toc=(FTR-15-toc-marker FTR-01-headings)
plain=(FTR-05-fenced-code FTR-09-table FTR-11-image TXT-06-french-nbsp)

if [[ -n ${FORMWORK_CORPUS:-} ]]; then
    open_corpus
    for name in "${toc[@]}" "${plain[@]}"; do
        cp "$FORMWORK_CORPUS/$name.docx" "$work/"
    done
else
    "$root/scripts/convert-fixtures.sh" "$work" "${toc[@]}" "${plain[@]}"
fi

# `--toc` applies to the file after it.
args=()
for name in "${toc[@]}"; do args+=(--toc "$work/$name.docx"); done
for name in "${plain[@]}"; do args+=("$work/$name.docx"); done
# Without `-p`: see write_generated in convert-fixtures.sh.
cargo run --quiet --profile "${FORMWORK_CARGO_PROFILE:-release}" --example pdf_check --manifest-path "$root/Cargo.toml" -- "${args[@]}"

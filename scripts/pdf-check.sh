#!/usr/bin/env bash
# Checks the LibreOffice PDF engine (SPEC §11 and §15, PITFALLS PDF-03).
#
# Converts the fixtures (scripts/convert-fixtures.sh), exports a few of them to PDF through
# formwork-pdf, and checks that each PDF is valid, has text, and that each entry of its
# table of contents has the right page number (crates/pdf/examples/pdf_check.rs).
# Exits with 1 when a document fails; each failure is named.
#
# Usage: scripts/pdf-check.sh
# Environment: SOFFICE (path of soffice, else found on PATH or in the default install folder).
#   FORMWORK_CARGO_PROFILE (default `release`; CI sets `dev` to reuse the debug build its
#   tests already made).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/formwork-XXXXXX")
trap 'rm -rf "$work"' EXIT

"$root/scripts/convert-fixtures.sh" "$work"

# FTR-15 and FTR-01 have table of contents entries; the others cover code, tables, images
# and French typography.
cargo run --quiet --profile "${FORMWORK_CARGO_PROFILE:-release}" -p formwork-pdf --example pdf_check --manifest-path "$root/Cargo.toml" -- \
    --toc "$work/FTR-15-toc-marker.docx" \
    --toc "$work/FTR-01-headings.docx" \
    "$work/FTR-05-fenced-code.docx" \
    "$work/FTR-09-table.docx" \
    "$work/FTR-11-image.docx" \
    "$work/TXT-06-french-nbsp.docx"

#!/usr/bin/env bash
# Validates Formwork documents against the ECMA-376 Transitional schemas (SPEC §15, DOCX
# validity).
#
# Converts the documents of the LibreOffice check (scripts/convert-fixtures.sh). In each
# DOCX, the parts word/document.xml, styles.xml, numbering.xml, footnotes.xml and every
# header and footer are stripped of the markup that mc:Ignorable marks
# (schema-check/strip-ignorable.xsl), then validated against wml.xsd with xmllint. Each
# schema error is printed with its document, part and line; the script exits with 1 when
# there is one.
#
# Every document is accounted for (WP-164a): an archive that is not a ZIP or lacks
# word/document.xml, a part that cannot be stripped and an empty corpus fail and are named
# before any schema is read. The manifest (`manifest <document> <validated parts>`, sorted)
# is printed, the comparison baseline of docs/work/CORPUS-CHECKS.md.
#
# The schemas are the XML Schema files of ECMA-376 Part 4, 5th edition (2016). They are
# downloaded once from a pinned Ecma URL, checked against a SHA-256 and kept in
# target/ecma-376/, rather than committed: the repository then holds no third-party files.
# schema-check/ holds the entry schema and the XML namespace attributes the ECMA files
# import without a location.
#
# Usage: scripts/schema-check.sh
# Environment: FORMWORK_DOCX_FOLDER (validate the DOCX files of this folder instead of
# converting the fixtures; for tests).
# Requires curl, unzip, xmllint and xsltproc.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=/dev/null
source "$root/scripts/convert-fixtures.sh"
url=https://ecma-international.org/wp-content/uploads/ECMA-376-4_5th_edition_december_2016.zip
sha256=bd25da1109f73762356596918bf5ff8b74a1331642dba5f1c1d1dfc6bed34ecd
schemas="$root/target/ecma-376"

for tool in curl unzip xmllint xsltproc; do
    if ! command -v "$tool" >/dev/null; then
        echo "error: $tool not found; install it to run the schema check" >&2
        exit 1
    fi
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

status=0
docx_folder=${FORMWORK_DOCX_FOLDER:-}
if [[ -z $docx_folder ]]; then
    docx_folder=$work/docx
    "$root/scripts/convert-fixtures.sh" "$docx_folder" || status=1
fi

# An unreadable archive is named here, before the schemas are fetched.
if ! verify_archives "$docx_folder"; then
    echo "Schema check: the corpus is incomplete; no schema was checked." >&2
    exit 1
fi

if [[ ! -f "$schemas/wml.xsd" ]]; then
    echo "Downloading the ECMA-376 Transitional schemas..."
    curl -fsSL --retry 3 -o "$work/ecma-376-4.zip" "$url"
    if command -v sha256sum >/dev/null; then
        actual=$(sha256sum "$work/ecma-376-4.zip" | cut -d ' ' -f 1)
    else
        actual=$(shasum -a 256 "$work/ecma-376-4.zip" | cut -d ' ' -f 1)
    fi
    if [[ $actual != "$sha256" ]]; then
        echo "error: $url has SHA-256 $actual, expected $sha256" >&2
        exit 1
    fi
    unzip -q "$work/ecma-376-4.zip" OfficeOpenXML-XMLSchema-Transitional.zip -d "$work"
    unzip -q "$work/OfficeOpenXML-XMLSchema-Transitional.zip" -d "$work/xsd"
    rm -rf "$schemas"
    mkdir -p "$(dirname "$schemas")"
    mv "$work/xsd" "$schemas"
fi

# The XML namespace attributes and the entry schema: see schema-check/*.xsd.
cp "$root/scripts/schema-check/xml.xsd" "$root/scripts/schema-check/wordprocessingml.xsd" "$schemas/"

count=0
: >"$work/manifest.txt"
for docx in "$docx_folder"/*.docx; do
    name=$(basename "$docx" .docx)
    count=$((count + 1))
    mkdir -p "$work/parts/$name"
    parts=$(unzip -Z1 "$docx" | grep -E '^word/(document|styles|numbering|footnotes|header[0-9]*|footer[0-9]*)\.xml$' || true)
    validated=0
    for part in $parts; do
        unzip -p "$docx" "$part" >"$work/raw.xml"
        if xsltproc -o "$work/parts/$name/${part#word/}" "$root/scripts/schema-check/strip-ignorable.xsl" "$work/raw.xml"; then
            validated=$((validated + 1))
        else
            fail_output "$name" "cannot strip the markup of $part" || status=1
        fi
    done
    echo "manifest $name $validated" >>"$work/manifest.txt"
done
LC_ALL=C sort "$work/manifest.txt"

# One xmllint run for every part: the schemas are read once.
if ! xmllint --noout --schema "$schemas/wordprocessingml.xsd" "$work"/parts/*/*.xml 2>"$work/errors.txt"; then
    status=1
fi
# Errors name `<document>/<part>:<line>`; the per-file summary lines are left out.
errors=$(grep -v -E ' (validates|fails to validate)$' "$work/errors.txt" | sed "s|$work/parts/||g" || true)
if [[ -n $errors ]]; then
    echo "$errors" >&2
fi
failed=$(grep -c ' fails to validate$' "$work/errors.txt" || true)
echo "Schema check: $failed of $(find "$work/parts" -name '*.xml' | wc -l | tr -d ' ') parts in $count documents fail."
exit "$status"

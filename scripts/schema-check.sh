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
# The schemas are the XML Schema files of ECMA-376 Part 4, 5th edition (2016). They are
# downloaded once from a pinned Ecma URL, checked against a SHA-256 and kept in
# target/ecma-376/, rather than committed: the repository then holds no third-party files.
# schema-check/ holds the entry schema and the XML namespace attributes the ECMA files
# import without a location.
#
# Usage: scripts/schema-check.sh
# Requires curl, unzip, xmllint and xsltproc.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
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

status=0
"$root/scripts/convert-fixtures.sh" "$work/docx" || status=1

count=0
for docx in "$work"/docx/*.docx; do
    name=$(basename "$docx" .docx)
    count=$((count + 1))
    mkdir -p "$work/parts/$name"
    parts=$(unzip -Z1 "$docx" | grep -E '^word/(document|styles|numbering|footnotes|header[0-9]*|footer[0-9]*)\.xml$' || true)
    for part in $parts; do
        unzip -p "$docx" "$part" >"$work/raw.xml"
        xsltproc -o "$work/parts/$name/${part#word/}" "$root/scripts/schema-check/strip-ignorable.xsl" "$work/raw.xml"
    done
done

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

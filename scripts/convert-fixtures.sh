#!/usr/bin/env bash
# Writes the documents the DOCX validity checks open (SPEC §15): every fixture in
# tests/fixtures/, converted with the built-in default profile (CLI of the cargo profile
# below, release by default, throwaway
# FORMWORK_HOME), plus the synthetic test templates and the documents made from them, the
# documents with page numbers in the footer (crates/docx/examples/page_numbers.rs), the
# template with every Word content control and a document made from it
# (crates/docx/examples/controls.rs), the synthetic template of the marking cases, plain
# and marked, and a document made from it (crates/docx/examples/marks.rs), and the
# torture corpus (tests/fixtures/torture/) converted with both of its profiles by its test
# (crates/cli/tests/all/torture.rs), which leaves out the known LibreOffice and schema failures,
# and the captions fixture converted with a profile that sets every 4.7 layout rule
# (`LAY-19-captions-rules.docx`).
#
# Every output is accounted for (WP-164a): a name written twice, a conversion that leaves no
# output, a torture filter that selects no test, a torture document missing without a known
# LibreOffice, schema or conversion failure in its `.expect`, an archive that is not a ZIP
# with word/document.xml, and an empty corpus each fail and are named. The selections are
# printed: the fixtures converted, the torture documents, and the torture exports that the
# known failures leave out.
#
# Usage: scripts/convert-fixtures.sh <folder>
# Sourced with no side effect (scripts/schema-check.sh, the tests) for the functions below.
# Environment: FORMWORK_CARGO_PROFILE (default `release`; CI sets `dev` to reuse the debug
# build its tests already made).
# Writes `<name>.docx` files into <folder>. A conversion that fails is named on stderr
# (`FAIL <name>: …`), and the script then exits with 1.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# Prints a failure on stderr, as `FAIL <name>: <what>`. Callers count it with `|| failures=…`.
fail_output() {
    echo "FAIL $1: $2" >&2
    return 1
}

# Claims the output name `<name>.docx` in <folder>: fails when another producer wrote it.
claim_output() {
    local folder=$1 name=$2
    if [[ -e $folder/$name.docx ]]; then
        fail_output "$name" "duplicate output name, written by two producers"
    fi
}

# Moves every file of <stage> into <folder>, failing on each name already taken.
merge_stage() {
    local stage=$1 folder=$2 file name status=0
    for file in "$stage"/*; do
        [[ -e $file ]] || continue
        name=$(basename "$file")
        if [[ -e $folder/$name ]]; then
            fail_output "${name%.docx}" "duplicate output name, written by two producers" || status=1
        else
            mv "$file" "$folder/$name"
        fi
    done
    return "$status"
}

# Fails unless the cargo test log <log> shows at least one test that passed, so that a
# filter that selects nothing is not a success. Prints the selection line of the torture test.
require_tests_ran() {
    local log=$1
    if ! grep -Eq 'test result: ok\. [1-9][0-9]* passed' "$log"; then
        fail_output "torture corpus" "the test filter ran no test"
        return 1
    fi
    grep -E '^torture corpus: [0-9]+ documents' "$log" || {
        fail_output "torture corpus" "the test printed no selection line"
        return 1
    }
}

# The torture documents of <corpus>, as the torture test selects them: `<name>.md` without a
# dot in the name, but the README.
torture_names() {
    local file name
    for file in "$1"/*.md; do
        [[ -e $file ]] || continue
        name=$(basename "$file" .md)
        [[ $name == *.* || $name == README ]] || echo "$name"
    done
}

# Checks the torture exports in <folder> against the documents of <corpus>: every document
# and profile is exported as `torture-<name>-<profile>.docx`, unless its `.expect` lists a
# known conversion, LibreOffice or schema failure, or a `convert-error` (an intentional
# exclusion, printed here).
check_torture_exports() {
    local folder=$1 corpus=$2 name profile expect docx status=0
    local documents=0 exported=0 excluded=0
    for name in $(torture_names "$corpus"); do
        documents=$((documents + 1))
        expect=$corpus/$name.expect
        for profile in default torture; do
            docx=$folder/torture-$name-$profile.docx
            if [[ -f $docx ]]; then
                exported=$((exported + 1))
            elif [[ -f $expect ]] && grep -Eq "^(known: (convert|libreoffice|schema)(@$profile)? |convert-error(@$profile)?:)" "$expect"; then
                excluded=$((excluded + 1))
                echo "Excluded by an expected failure: torture-$name-$profile"
            else
                fail_output "torture-$name-$profile" "no output and no expected failure in $name.expect" || status=1
            fi
        done
    done
    if [[ $documents -eq 0 ]]; then
        fail_output "torture corpus" "no document in $corpus" || status=1
    fi
    echo "Torture selection: $documents documents x 2 profiles: $exported exported, $excluded excluded by expected failures."
    return "$status"
}

# Fails for each DOCX of <folder> that is not a readable ZIP with word/document.xml, and for a
# folder with no DOCX at all.
verify_archives() {
    local folder=$1 docx name listing count=0 status=0
    for docx in "$folder"/*.docx; do
        [[ -e $docx ]] || continue
        name=$(basename "$docx" .docx)
        count=$((count + 1))
        if ! listing=$(unzip -Z1 "$docx" 2>/dev/null) || ! unzip -tq "$docx" >/dev/null 2>&1; then
            fail_output "$name" "not a readable ZIP archive" || status=1
        elif ! grep -qx 'word/document.xml' <<<"$listing"; then
            fail_output "$name" "the archive has no word/document.xml" || status=1
        fi
    done
    if [[ $count -eq 0 ]]; then
        fail_output "corpus" "no document in $folder" || status=1
    fi
    return "$status"
}

# Whether <status> is an accepted `formwork convert` exit: 2 is a conversion with warnings,
# which fixtures are written to trigger.
convert_ok() {
    [[ $1 -eq 0 || $1 -eq 2 ]]
}

main() {
    local folder=${1:?usage: scripts/convert-fixtures.sh <folder>}
    mkdir -p "$folder"
    FORMWORK_HOME=$(mktemp -d -t formwork-XXXX)
    export FORMWORK_HOME
    stage=$(mktemp -d -t formwork-stage-XXXX)
    trap 'rm -rf "$FORMWORK_HOME" "$stage"' EXIT

    local profile=${FORMWORK_CARGO_PROFILE:-release}
    # The `dev` profile builds into target/debug.
    local formwork
    formwork="$root/target/$([[ $profile == dev ]] && echo debug || echo "$profile")/formwork"
    echo "Building the $profile CLI and the templates example..."
    cargo build --quiet --profile "$profile" -p formwork --manifest-path "$root/Cargo.toml"

    # Each producer writes into its own stage, so that a name written twice is caught.
    local failures=0 producer
    for producer in "formwork-ops --example templates" "formwork-docx --example page_numbers" \
        "formwork-docx --example controls" "formwork-docx --example marks"; do
        mkdir -p "$stage/examples"
        # shellcheck disable=SC2086 # the producer is a package and an example argument
        cargo run --quiet -p $producer --manifest-path "$root/Cargo.toml" -- "$stage/examples"
        merge_stage "$stage/examples" "$folder" || failures=$((failures + 1))
    done

    echo "Converting the torture corpus..."
    mkdir -p "$stage/torture"
    local log=$stage/torture.log
    if ! FORMWORK_TORTURE_DOCX="$stage/torture" cargo test --quiet -p formwork --test all torture:: \
        --manifest-path "$root/Cargo.toml" -- --nocapture >"$log" 2>&1; then
        echo "FAIL torture corpus: see the test output below" >&2
        cat "$log" >&2
        failures=$((failures + 1))
    else
        require_tests_ran "$log" || failures=$((failures + 1))
    fi
    check_torture_exports "$stage/torture" "$root/tests/fixtures/torture" || failures=$((failures + 1))
    merge_stage "$stage/torture" "$folder" || failures=$((failures + 1))

    local input name status converted=0
    for input in "$root"/tests/fixtures/*/*/input.md; do
        [[ -e $input ]] || break
        name=$(basename "$(dirname "$input")")
        converted=$((converted + 1))
        claim_output "$folder" "$name" || { failures=$((failures + 1)); continue; }
        status=0
        # Fixtures have no front matter; the default profile requires a title.
        "$formwork" convert "$input" -o "$folder/$name.docx" --set "title=$name" >/dev/null 2>&1 || status=$?
        if ! convert_ok "$status"; then
            fail_output "$name" "formwork convert exited with $status" || failures=$((failures + 1))
        elif [[ ! -s $folder/$name.docx ]]; then
            fail_output "$name" "formwork convert wrote no output" || failures=$((failures + 1))
        fi
    done
    echo "Fixture selection: $converted documents converted with the default profile."
    if [[ $converted -eq 0 ]]; then
        fail_output "fixtures" "no tests/fixtures/*/*/input.md" || failures=$((failures + 1))
    fi

    # The 4.7 layout rules, all at once: cell padding and borders, picture width, alignment and
    # captions, body text, heading numbering.
    "$formwork" profile template export default -o "$FORMWORK_HOME/default.docx" >/dev/null
    "$formwork" profile new --from "$FORMWORK_HOME/default.docx" --id rules47 --lang en >/dev/null
    cat >"$FORMWORK_HOME/rules47.yaml" <<'YAML'
layout:
  tables: {cell_padding: {horizontal: 0.3cm, vertical: 0.1cm}, borders: grid}
  images: {max_width: 60, align: center, captions: true}
  body: {first_line_indent: 1cm, justify: true, line_spacing: 1.15}
  headings: {numbering: false}
YAML
    "$formwork" profile save rules47 --mapping "$FORMWORK_HOME/rules47.yaml" >/dev/null
    status=0
    claim_output "$folder" "LAY-19-captions-rules" || failures=$((failures + 1))
    "$formwork" convert "$root/tests/fixtures/lay/LAY-19-captions/input.md" --profile rules47 \
        -o "$folder/LAY-19-captions-rules.docx" --set "title=LAY-19-captions-rules" >/dev/null 2>&1 || status=$?
    if ! convert_ok "$status"; then
        fail_output "LAY-19-captions-rules" "formwork convert exited with $status" || failures=$((failures + 1))
    elif [[ ! -s $folder/LAY-19-captions-rules.docx ]]; then
        fail_output "LAY-19-captions-rules" "formwork convert wrote no output" || failures=$((failures + 1))
    fi

    verify_archives "$folder" || failures=$((failures + 1))
    echo "Corpus: $(find "$folder" -maxdepth 1 -name '*.docx' | wc -l | tr -d ' ') documents, $failures failures."
    [[ $failures -eq 0 ]]
}

# Run only when executed, not when sourced.
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    main "$@"
fi

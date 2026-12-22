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
# Every output is accounted for: a name written twice, a conversion that leaves no
# output, a torture filter that selects no test, a torture document missing without a known
# LibreOffice, schema or conversion failure in its `.expect`, an archive that is not a ZIP
# with word/document.xml, and an empty corpus each fail and are named. The selections are
# printed: the fixtures converted, the torture documents, and the torture exports that the
# known failures leave out.
#
# Usage: scripts/convert-fixtures.sh <folder> [<fixture>...]
#        scripts/convert-fixtures.sh --corpus <folder>
# Sourced with no side effect (the three checks, the tests) for the functions below.
# Environment: FORMWORK_CARGO_PROFILE (default `release`; CI sets `dev` to reuse the debug
# build its tests already made).
# Writes `<name>.docx` files into <folder>. With fixture names, it converts only those
# fixtures, and an unknown name fails (pdf-check.sh). A conversion that fails is named on stderr
# (`FAIL <name>: …`), and the script then exits with 1.
#
# With --corpus, <folder> must be new or empty and becomes a shared corpus: once
# every document is written, a seal lists the source revision, the cargo profile and the
# digest of each file, and the folder is made read-only. The LibreOffice, schema and PDF
# checks read it instead of converting when FORMWORK_CORPUS names it, and reject it when the
# seal is missing (a partial generation), was made at another revision or profile, or a
# file was changed, removed or added. Without FORMWORK_CORPUS each check converts its own
# copy: the standalone mode, kept as the rollback. Remove the folder with `chmod -R u+w`
# first.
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

# The seal of a shared corpus, written last in its folder.
corpus_seal="formwork-corpus.seal"

# The SHA-256 command, printing `<digest>  <name>` for each file named, or for stdin.
if command -v sha256sum >/dev/null; then
    sha256_command=(sha256sum)
else
    sha256_command=(shasum -a 256)
fi

# The SHA-256 digests of the files named (schema-check.sh).
sha256_digest() {
    "${sha256_command[@]}" "$@"
}

# The source revision a corpus is made from: the commit, plus a digest of the changes to
# tracked files when there are any. Untracked files are not part of it.
corpus_revision() {
    local revision changes
    revision=$(git -C "$root" rev-parse HEAD)
    changes=$(git -C "$root" diff --binary HEAD)
    if [[ -n $changes ]]; then
        revision+="+changes-$("${sha256_command[@]}" <<<"$changes" | cut -d ' ' -f 1)"
    fi
    echo "$revision"
}

# Every file of <folder> and its subfolders but the seal: the documents and what the
# producers write beside them. One `<path><TAB><digest>` per line, sorted.
corpus_digests() (
    cd "$1"
    find . -type f ! -name "$corpus_seal" ! -name "$corpus_seal.partial" -print0 \
        | xargs -0 -r "${sha256_command[@]}" | awk '{ print substr($0, 69) "\t" $1 }' | LC_ALL=C sort
)

# The number of documents (`*.docx` at the top) a seal lists.
sealed_documents() {
    grep -cE $'^file [^/\t]+\\.docx\t' "$1/$corpus_seal" || true
}

# Seals <folder> as a corpus made at <revision>: the seal holds the revision, the cargo
# profile and a `file <path><TAB><digest>` line per file. It is written last, under
# another name first, so a folder without it is a partial generation. The folder is then
# read-only.
seal_corpus() {
    local folder=$1 revision=$2
    {
        echo "revision $revision"
        echo "profile ${FORMWORK_CARGO_PROFILE:-release}"
        corpus_digests "$folder" | sed 's/^/file /'
    } >"$folder/$corpus_seal.partial"
    mv "$folder/$corpus_seal.partial" "$folder/$corpus_seal"
    chmod -R a-w "$folder"
}

# Checks the corpus <folder> against its seal: present, made at the current revision and
# cargo profile, with every file unchanged, none missing and none added. Each difference
# is named; the check reads the files, as root can write a read-only folder.
verify_corpus() {
    local folder=$1 seal=$1/$corpus_seal status=0 expected actual path sealed found
    if [[ ! -f $seal ]]; then
        fail_output "corpus" "$folder has no seal: a partial generation, or not a corpus"
        return 1
    fi
    expected=$(corpus_revision)
    actual=$(sed -n 's/^revision //p' "$seal")
    if [[ $actual != "$expected" ]]; then
        fail_output "corpus" "made at revision ${actual:-none}, not at the checked-out $expected" || status=1
    fi
    actual=$(sed -n 's/^profile //p' "$seal")
    if [[ $actual != "${FORMWORK_CARGO_PROFILE:-release}" ]]; then
        fail_output "corpus" "made with the cargo profile ${actual:-none}, not ${FORMWORK_CARGO_PROFILE:-release}" || status=1
    fi
    if [[ $(sealed_documents "$folder") -eq 0 ]]; then
        fail_output "corpus" "the seal lists no document" || status=1
    fi
    while IFS=$'\t' read -r path sealed found; do
        if [[ $sealed == - ]]; then
            fail_output "${path%.docx}" "not in the sealed corpus" || status=1
        elif [[ $found == - ]]; then
            fail_output "${path%.docx}" "missing from the sealed corpus" || status=1
        elif [[ $sealed != "$found" ]]; then
            fail_output "${path%.docx}" "changed since the corpus was sealed" || status=1
        fi
    done < <(LC_ALL=C join -t $'\t' -a 1 -a 2 -e - -o 0,1.2,2.2 \
        <(sed -n 's/^file //p' "$seal" | LC_ALL=C sort) <(corpus_digests "$folder"))
    # A link or another special file has no digest.
    while IFS= read -r path; do
        fail_output "${path#./}" "not in the sealed corpus" || status=1
    done < <(cd "$folder" && find . -mindepth 1 ! -type f ! -type d)
    return "$status"
}

# Checks the shared corpus of FORMWORK_CORPUS before a check reads it, and has
# finish_check check it again at the end. Exits when the corpus is rejected.
open_corpus() {
    if ! verify_corpus "$FORMWORK_CORPUS"; then
        echo "The shared corpus $FORMWORK_CORPUS is rejected; nothing was checked." >&2
        exit 1
    fi
    corpus_opened=1
    echo "Shared corpus: $(sealed_documents "$FORMWORK_CORPUS") sealed documents in $FORMWORK_CORPUS."
}

# The exit trap of a check (`trap 'finish_check $? <label> <work>' EXIT`): checks the
# shared corpus again, as no check may change it, prints the time taken and the size of the
# work folder <work>, which only grows, then removes it and exits with <status>, or 1 when
# the corpus changed.
finish_check() {
    local status=$1 label=$2 work=$3
    if [[ -n ${corpus_opened:-} ]] && ! verify_corpus "$FORMWORK_CORPUS"; then
        echo "$label: the shared corpus changed during the check." >&2
        status=1
    fi
    echo "$label: $SECONDS s, $(du -sk "$work" | cut -f 1) KiB in its work folder."
    rm -rf "$work"
    exit "$status"
}

# Writes the shared corpus into <folder>, new or empty, then seals it. A generation that
# fails or runs while the checkout changes leaves no seal.
prepare_corpus() {
    local folder=${1:?usage: scripts/convert-fixtures.sh --corpus <folder>} revision
    if [[ -e $folder && -n $(ls -A "$folder") ]]; then
        fail_output "corpus" "$folder is not empty"
        return 1
    fi
    revision=$(corpus_revision)
    if ! "$root/scripts/convert-fixtures.sh" "$folder"; then
        echo "Shared corpus: the generation failed; the corpus is not sealed." >&2
        return 1
    fi
    if [[ $(corpus_revision) != "$revision" ]]; then
        fail_output "corpus" "the checkout changed during the generation; the corpus is not sealed"
        return 1
    fi
    seal_corpus "$folder" "$revision"
    echo "Shared corpus: $(sealed_documents "$folder") documents sealed at $revision; $SECONDS s, $(du -sk "$folder" | cut -f 1) KiB."
}

# Writes the documents that the examples and the torture test produce into <folder>, and
# counts what fails in the `failures` of main. Call it alone: after `||`, bash would ignore
# an example that fails.
write_generated() {
    local folder=$1 log=$stage/torture.log example
    # Without `-p`, cargo builds the examples with the features of the workspace, as
    # `cargo test` does: each package alone would compile its dependencies again.
    for example in templates page_numbers controls marks; do
        mkdir -p "$stage/examples"
        cargo run --quiet --example "$example" --manifest-path "$root/Cargo.toml" -- "$stage/examples"
        # Each producer writes into its own stage, so that a name written twice is caught.
        merge_stage "$stage/examples" "$folder" || failures=$((failures + 1))
    done

    echo "Converting the torture corpus..."
    mkdir -p "$stage/torture"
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
}

# Converts <input> to `<folder>/<name>.docx` with the CLI <formwork>, and the options after
# them. Fails when the name is taken or no document comes out.
convert_document() {
    local formwork=$1 input=$2 folder=$3 name=$4 status=0
    shift 4
    claim_output "$folder" "$name" || return 1
    # Fixtures have no front matter; the default profile requires a title.
    "$formwork" convert "$input" -o "$folder/$name.docx" --set "title=$name" "$@" >/dev/null 2>&1 || status=$?
    if ! convert_ok "$status"; then
        fail_output "$name" "formwork convert exited with $status"
    elif [[ ! -s $folder/$name.docx ]]; then
        fail_output "$name" "formwork convert wrote no output"
    fi
}

# Converts a fixture with the 4.7 layout rules, all at once: cell padding and borders,
# picture width, alignment and captions, body text, heading numbering. Counts a failure and
# must be called as write_generated.
convert_with_rules() {
    local formwork=$1 folder=$2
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
    convert_document "$formwork" "$root/tests/fixtures/lay/LAY-19-captions/input.md" "$folder" \
        LAY-19-captions-rules --profile rules47 || failures=$((failures + 1))
}

main() {
    local folder=${1:?usage: scripts/convert-fixtures.sh <folder> [<fixture>...]}
    local names=("${@:2}") inputs=() failures=0 converted=0 input name
    mkdir -p "$folder"
    FORMWORK_HOME=$(mktemp -d -t formwork-XXXX)
    export FORMWORK_HOME
    stage=$(mktemp -d -t formwork-stage-XXXX)
    trap 'rm -rf "$FORMWORK_HOME" "$stage"' EXIT

    if [[ ${#names[@]} -eq 0 ]]; then
        write_generated "$folder"
        inputs=("$root"/tests/fixtures/*/*/input.md)
    else
        for name in "${names[@]}"; do inputs+=("$root"/tests/fixtures/*/"$name"/input.md); done
    fi

    # The CLI alone, with its own features, as it ships. After the torture test, which leaves
    # a CLI with the features of the tests at the same path. The `linux` job of ci.yml has no
    # other build of the CLI alone.
    local profile=${FORMWORK_CARGO_PROFILE:-release} formwork
    echo "Building the $profile CLI..."
    cargo build --quiet --profile "$profile" -p formwork --manifest-path "$root/Cargo.toml"
    # The `dev` profile builds into target/debug.
    formwork="${CARGO_TARGET_DIR:-$root/target}/$([[ $profile == dev ]] && echo debug || echo "$profile")/formwork"

    for input in "${inputs[@]}"; do
        name=$(basename "$(dirname "$input")")
        # A pattern without a match stays as it is.
        if [[ ! -e $input ]]; then
            fail_output "$name" "no fixture at ${input#"$root/"}" || failures=$((failures + 1))
            continue
        fi
        converted=$((converted + 1))
        convert_document "$formwork" "$input" "$folder" "$name" || failures=$((failures + 1))
    done
    echo "Fixture selection: $converted documents converted with the default profile."

    if [[ ${#names[@]} -eq 0 ]]; then
        convert_with_rules "$formwork" "$folder"
    fi
    verify_archives "$folder" || failures=$((failures + 1))
    echo "Corpus: $(find "$folder" -maxdepth 1 -name '*.docx' | wc -l | tr -d ' ') documents, $failures failures."
    [[ $failures -eq 0 ]]
}

# Run only when executed, not when sourced.
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    if [[ ${1:-} == --corpus ]]; then
        prepare_corpus "${@:2}"
    else
        main "$@"
    fi
fi

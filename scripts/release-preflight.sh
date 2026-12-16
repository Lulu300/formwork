#!/usr/bin/env bash
# Checks a release folder offline before anything is published (docs/RELEASE.md, "Check the
# update files"). The folder must hold exactly the files the package rules name for this
# version (`release_names` in package-paths.sh): the five packages and their .sha256 files,
# the macOS app archive, the four .sig files and latest.json, 16 files. Each .sha256 must
# match its package. Each .sig must verify against `plugins.updater.pubkey` of
# app/src-tauri/tauri.conf.json, with a trusted comment that names this version. latest.json
# must name this version and its CHANGELOG entry, and map each of the six platforms to the
# URL and the signature of its file, and nothing else.
#
# With <evidence>, it also checks the record of the tests and installs of the release
# source: each required run and each package install passed, on that same commit, and each
# install names the SHA-256 of the package in the folder. The commit that is published (the
# tag v<version> when it exists, else HEAD) must be the release source or add to it only
# the dated CHANGELOG.md. Without <evidence> it checks the folder only: the release is then
# not ready to publish. It never installs, uploads or calls the network.
#
# Usage: scripts/release-preflight.sh <version> <folder> [<evidence>]
#   <folder>    the files scripts/publish-github-release.sh uploads, and nothing else
#   <evidence>  the JSON record of the release source (docs/RELEASE.md, "Release evidence")
# Needs: jq and OpenSSL 3 or later (set OPENSSL to its path when `openssl` is another one);
# git with <evidence>. Exits 1 when a check fails, after listing every failure.
set -euo pipefail

usage() { sed -n '/^# Usage:/,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//' >&2; exit 2; }
fail() { echo "release-preflight: $*" >&2; exit 1; }
problems=0
problem() { echo "release-preflight: $*" >&2; problems=$((problems + 1)); }

[ $# -eq 2 ] || [ $# -eq 3 ] || usage
version=$1
folder=$2
evidence=${3:-}
root=$(cd "$(dirname "$0")/.." && pwd -P)
download="https://github.com/Lulu300/formwork/releases/download/v$version"
openssl=${OPENSSL:-openssl}

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like 4.6.0, got '$version'"
[ -d "$folder" ] || fail "'$folder' is not a folder"
command -v jq > /dev/null || fail "jq is not installed"
# LibreSSL, the openssl of macOS, cannot verify Ed25519 signatures.
[[ $("$openssl" version 2> /dev/null || true) =~ ^OpenSSL\ ([3-9]|[1-9][0-9])\. ]] ||
    fail "'$openssl' is not OpenSSL 3 or later: set OPENSSL to one"

# shellcheck source=scripts/package-paths.sh
source "$root/scripts/package-paths.sh"
release_names "$version"
work=$(mktemp -d -t formwork-preflight-XXXX)
trap 'rm -rf "$work"' EXIT

sha256() { "$openssl" dgst -sha256 -r "$1" | cut -d' ' -f1; }
# Decodes base64 text (standard input) to the file $1.
decode() { tr -d '\n' | "$openssl" base64 -d -A > "$1" 2> /dev/null || true; }
# The bytes of file $1 in hexadecimal, two digits each.
hex() { od -An -v -tx1 "$1" | tr -d ' \n'; }
verify() { "$openssl" pkeyutl -verify -pubin -inkey "$work/key.der" -keyform DER -rawin \
    -in "$1" -sigfile "$2" > /dev/null 2>&1; }
# Whether the list $1, one name per line, holds the name $2.
listed() { [[ $'\n'$1 == *$'\n'"$2"$'\n'* ]]; }
# Runs `jq -r` with the arguments given, the last one the file it reads, and reports each
# line it prints as a problem.
jq_problems() {
    local file=${*: -1} line
    jq -r "$@" > "$work/problems" 2> /dev/null || echo "${file##*/} cannot be read" >> "$work/problems"
    while IFS= read -r line; do problem "$line"; done < "$work/problems"
}

# 1. Exactly the files of the package rules: nothing missing, nothing else.
expected=$(
    for file in "${release_packages[@]}"; do printf '%s\n%s.sha256\n' "$file" "$file"; done
    for file in "${update_files[@]}"; do printf '%s\n%s.sig\n' "$file" "$file"; done
    echo latest.json
)
expected=$(sort -u <<< "$expected")$'\n'
present=""
count=0
while IFS= read -r -d '' path; do
    name=${path##*/}
    if ! listed "$expected" "$name"; then
        problem "unexpected file '$name' in $folder"
    elif [ -L "$path" ] || [ ! -f "$path" ]; then
        problem "'$name' is not a regular file"
    else
        present+="$name"$'\n'
        count=$((count + 1))
    fi
done < <(find "$folder" -mindepth 1 -maxdepth 1 -print0)
# Whether every file named is present as a regular file.
has() {
    local name
    for name; do listed "$present" "$name" || return 1; done
}
while IFS= read -r name; do
    has "$name" || [ -e "$folder/$name" ] || [ -L "$folder/$name" ] || problem "$name is missing from $folder"
done <<< "${expected%$'\n'}"

# 2. Each package matches its .sha256 file, written as `shasum -a 256` writes it. The
# digests, in the order of `release_packages`, serve the evidence.
sums=()
for file in "${release_packages[@]}"; do
    sum=""
    if has "$file"; then sum=$(sha256 "$folder/$file"); fi
    sums+=("$sum")
    has "$file" "$file.sha256" || continue
    line=$(cat "$folder/$file.sha256")
    [[ $line =~ ^([0-9a-fA-F]{64})\ [\ *](.+)$ && ${BASH_REMATCH[2]} == "$file" ]] ||
        { problem "$file.sha256 is not one '<sha-256>  $file' line"; continue; }
    [ "$(tr 'A-F' 'a-f' <<< "${BASH_REMATCH[1]}")" = "$sum" ] ||
        problem "$file does not match $file.sha256"
done

# 3. Each update file has a minisign signature ("ED": Ed25519 over the BLAKE2b-512 of the
# file) by the app's update key, whose trusted comment ends in `version:<version>`. Tauri
# writes the key and each .sig as base64 of the minisign text: two lines for the key, four
# for a signature. The key is "Ed", a key ID of 8 bytes and the public key of 32 bytes.
jq -r '.plugins.updater.pubkey // empty' "$root/app/src-tauri/tauri.conf.json" | decode "$work/key.txt"
sed -n 2p "$work/key.txt" | decode "$work/key.bin"
key=$(hex "$work/key.bin")
[[ ${#key} == 84 && ${key:0:4} == 4564 ]] ||
    fail "plugins.updater.pubkey of app/src-tauri/tauri.conf.json is not a minisign public key"
# The DER prefix of an Ed25519 public key, then the key.
{ printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; tail -c 32 "$work/key.bin"; } > "$work/key.der"
for file in "${update_files[@]}"; do
    has "$file" "$file.sig" || continue
    decode "$work/sig.txt" < "$folder/$file.sig"
    lines=()
    while IFS= read -r line || [ -n "$line" ]; do lines+=("$line"); done < "$work/sig.txt"
    # "ED", the key ID and the signature of 64 bytes, then the signature of the comment.
    printf '%s' "${lines[1]:-}" | decode "$work/sig.bin"
    printf '%s' "${lines[3]:-}" | decode "$work/global.bin"
    signed=$(hex "$work/sig.bin")
    comment=${lines[2]:-}
    if [[ ${#signed} != 148 || ${signed:0:4} != 4544 || $comment != "trusted comment: "* ]] ||
        [ "$(wc -c < "$work/global.bin")" -ne 64 ]; then
        problem "$file.sig is not a prehashed minisign signature"
        continue
    fi
    comment=${comment#trusted comment: }
    [ "${signed:4:16}" = "${key:4:16}" ] ||
        { problem "$file.sig is signed by another key than the app's update key"; continue; }
    tail -c 64 "$work/sig.bin" > "$work/signature"
    "$openssl" dgst -blake2b512 -binary "$folder/$file" > "$work/hash"
    verify "$work/hash" "$work/signature" ||
        { problem "$file.sig does not verify: the file changed or another key signed it"; continue; }
    { cat "$work/signature"; printf '%s' "$comment"; } > "$work/comment"
    verify "$work/comment" "$work/global.bin" ||
        { problem "the trusted comment of $file.sig does not verify"; continue; }
    named=${comment##*version:}
    prefix=${comment%version:*}
    [[ $comment == *version:* && $named == "$version" && ( -z $prefix || $prefix == *[[:space:]] ) ]] ||
        problem "$file.sig is not bound to $version (trusted comment: $comment)"
done

# 4. latest.json: this version, its CHANGELOG entry, and the six platforms routed to their
# files, as write-latest-json.sh writes them.
if has latest.json; then
    latest="$folder/latest.json"
    notes=$(awk -v v="$version" -f "$root/scripts/changelog-entry.awk" "$root/CHANGELOG.md")
    platforms=$(cut -d' ' -f1 <<< "$update_platforms" | sort | jq -Rcn '[inputs]')
    if ! jq -e 'type == "object" and (.platforms | type) == "object"' "$latest" > /dev/null 2>&1; then
        problem "latest.json is not a JSON object with platforms"
    else
        # shellcheck disable=SC2016 # The program is jq's.
        jq_problems --arg version "$version" --arg notes "$notes" --argjson platforms "$platforms" '
            (select(.version != $version) | "latest.json names version \(.version), not \($version)"),
            (select($notes == "" or .notes != $notes) |
                "the notes of latest.json are not the CHANGELOG entry of \($version)"),
            (select(((.pub_date | strings | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]{8}Z$")) // false) | not) |
                "latest.json has no pub_date"),
            (select(.platforms | keys != $platforms) |
                "latest.json lists the platforms \(.platforms | keys), not \($platforms)")' "$latest"
        while read -r platform file; do
            has "$file.sig" || continue
            # shellcheck disable=SC2016 # The program is jq's.
            jq_problems --arg platform "$platform" --arg url "$download/$file" --rawfile signature "$folder/$file.sig" '
                ((.platforms[$platform] | objects) // {}) |
                (select(.url != $url) | "latest.json routes \($platform) to \(.url | tojson), not \($url)"),
                (select(.signature != ($signature | rtrimstr("\n"))) |
                    "the \($platform) signature of latest.json is not that of its file")' "$latest"
        done <<< "$update_platforms"
    fi
fi

[ "$problems" -eq 0 ] || fail "$problems problems in $folder: do not publish it"
echo "Release folder OK: $count files of Formwork $version, checksums, signatures and latest.json."
if [ -z "$evidence" ]; then
    echo "No evidence given: the folder alone was checked. Do not publish yet."
    exit 0
fi

# 5. The evidence: every required run and install passed, on the release source.
[ -f "$evidence" ] || fail "'$evidence' is not a file"
release=$(jq -r 'objects | .source' "$evidence" 2> /dev/null) || fail "'$evidence' is not JSON"
[[ $release =~ ^[0-9a-f]{40}$ ]] || fail "the evidence names no full commit as its source"
git -C "$root" cat-file -e "$release^{commit}" 2> /dev/null || fail "the release source $release is not in this checkout"
# The CI runs of RELEASE.md §2 on the three systems, the three package runs of §4 and the
# Word check of §3 on macOS and Windows.
runs='["ci-linux", "ci-macos", "ci-windows", "package-macos", "package-windows", "package-linux",
    "word-macos", "word-windows"]'
# A clean install of each package (§5), with the SHA-256 of the file installed: an uploaded
# or packaged file proves no install.
installs=$(for i in "${!release_packages[@]}"; do
    printf '{"%s": "%s"}\n' "${release_packages[$i]}" "${sums[$i]}"
done | jq -sc add)
# shellcheck disable=SC2016 # The program is jq's.
jq_problems --arg version "$version" --arg source "$release" --argjson runs "$runs" --argjson installs "$installs" '
    # Each record passed on the release source, with a reference to its report.
    def record($group; $name):
        ((.[$group] | objects | .[$name] | objects) // {}) as $record |
        if $record.status != "pass" then "\($group) \($name | tojson) is \($record.status // "absent"), not pass"
        elif $record.source != $source then "\($group) \($name | tojson) ran on another commit than the release source"
        elif ($record.report | type == "string" and length > 0) | not then "\($group) \($name | tojson) names no report"
        else empty end;
    (select(.version != $version) | "the evidence is for version \(.version), not \($version)"),
    (. as $evidence | $runs[] | . as $run | $evidence | record("tests"; $run)),
    (. as $evidence | $installs | to_entries[] | . as $install | $evidence |
        (record("installs"; $install.key) //
         (select(.installs[$install.key].sha256 != $install.value) |
            "the install of \($install.key) was of another file than the one in the folder")))
' "$evidence"

# The release source has this version, and the published commit adds only the date of the
# CHANGELOG entry (RELEASE.md §6).
cargo_version=$(git -C "$root" show "$release:Cargo.toml" | awk '/^\[/ { on = ($0 == "[workspace.package]") }
    on && /^version *=/ { gsub(/[" ]/, ""); sub(/^version=/, ""); print; exit }')
[ "$cargo_version" = "$version" ] || problem "the release source has version $cargo_version, not $version"
published=$(git -C "$root" rev-parse -q --verify "refs/tags/v$version^{commit}" || git -C "$root" rev-parse HEAD)
if ! git -C "$root" merge-base --is-ancestor "$release" "$published"; then
    problem "the published commit $published does not descend from the release source"
else
    changed=$(git -C "$root" diff --name-only "$release" "$published" | grep -vx CHANGELOG.md || true)
    [ -z "$changed" ] ||
        problem "the published commit changes more than CHANGELOG.md since the release source: $(xargs <<< "$changed")"
fi

[ "$problems" -eq 0 ] || fail "$problems problems in the evidence: do not publish"
echo "Evidence OK: the tests and installs of $release passed. Ready to publish."

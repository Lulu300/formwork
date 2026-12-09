#!/usr/bin/env bash
# Publishes a Formwork release on GitHub Releases, from a tag that Forgejo has already
# mirrored. Run by the coordinator on the Mac after the release is tagged and pushed.
#
# Usage: scripts/publish-github-release.sh <version> <folder>
#   <version>  the release version, e.g. 4.6.0 (tag v4.6.0)
#   <folder>   holds only the files to upload: the packages (.pkg, .exe, .deb, .AppImage,
#              .tar.gz), their .sha256 files, and the update files: the macOS .app.tar.gz,
#              the .sig files and latest.json (scripts/write-latest-json.sh)
set -euo pipefail

fail() { echo "publish-github-release: $*" >&2; exit 1; }

usage() {
    sed -n '/^# Usage:/,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//'
}

case "${1:-}" in
    -h | --help) usage; exit 0 ;;
esac
[ $# -eq 2 ] || { usage >&2; exit 2; }

version=$1
folder=$2
tag="v$version"
repo="Lulu300/formwork"
root=$(cd "$(dirname "$0")/.." && pwd -P)

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like 4.6.0, got '$version'"
command -v gh > /dev/null || fail "gh is not installed"
[ -d "$folder" ] || fail "'$folder' is not a folder"

# The folder holds release files only: no sub-folder, no stray file.
files=()
while IFS= read -r -d '' f; do
    name=$(basename "$f")
    [ -f "$f" ] || fail "'$name' is not a regular file"
    case "$name" in
        *.pkg | *.exe | *.deb | *.AppImage | *.tar.gz | *.sha256 | latest.json | *.sig) files+=("$f") ;;
        *) fail "unexpected file '$name' in $folder" ;;
    esac
done < <(find "$folder" -mindepth 1 -maxdepth 1 -print0 | sort -z)
[ ${#files[@]} -gt 0 ] || fail "$folder is empty"
# The app installs what latest.json names: it must name this release.
if [ -f "$folder/latest.json" ]; then
    command -v jq > /dev/null || fail "jq is not installed"
    [ "$(jq -r .version "$folder/latest.json")" = "$version" ] ||
        fail "latest.json is not for $version"
fi

# Notes: the CHANGELOG entry of this version, then the SHA-256 of each file.
notes=$(mktemp -t formwork-notes-XXXX)
trap 'rm -f "$notes"' EXIT
awk -v v="$version" -f "$root/scripts/changelog-entry.awk" "$root/CHANGELOG.md" > "$notes"
[ -s "$notes" ] || fail "no CHANGELOG entry for $version"
{
    printf '\n### SHA-256\n\n```\n'
    for f in "${files[@]}"; do
        case "$f" in
            *.sha256 | *.sig) ;;
            *) printf '%s  %s\n' "$(shasum -a 256 "$f" | cut -d' ' -f1)" "$(basename "$f")" ;;
        esac
    done
    printf '```\n'
} >> "$notes"

if gh release view "$tag" --repo "$repo" > /dev/null 2>&1; then
    fail "release $tag already exists"
fi

# Waits for the mirror to bring the tag, at most 5 minutes.
for _ in $(seq 1 30); do
    if gh api "repos/$repo/git/ref/tags/$tag" > /dev/null 2>&1; then
        gh release create "$tag" "${files[@]}" --repo "$repo" --verify-tag \
            --title "Formwork $version" --notes-file "$notes"
        echo "Published Formwork $version."
        exit 0
    fi
    sleep 10
done
fail "tag $tag did not reach GitHub within 5 minutes"

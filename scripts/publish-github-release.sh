#!/usr/bin/env bash
# Publishes a Formwork release on GitHub Releases, from a tag that Forgejo has already
# mirrored. Run by the coordinator on the Mac after the release is tagged and pushed.
# Nothing reaches gh before scripts/release-preflight.sh has passed on the folder and the
# evidence; --dry-run stops there and calls gh not at all, as a rehearsal.
#
# Usage: scripts/publish-github-release.sh [--dry-run] <version> <folder> <evidence>
#   <version>   the release version, e.g. 4.6.0 (tag v4.6.0)
#   <folder>    holds only the files to upload: the packages (.pkg, .exe, .deb, .AppImage,
#               .tar.gz), their .sha256 files, and the update files: the macOS .app.tar.gz,
#               the .sig files and latest.json (scripts/write-latest-json.sh)
#   <evidence>  the record of the tests and installs of the release source, outside the
#               folder (docs/RELEASE.md, "Release evidence")
#   --dry-run   runs every check and prints the release it would create, without gh
set -euo pipefail

fail() { echo "publish-github-release: $*" >&2; exit 1; }

usage() {
    sed -n '/^# Usage:/,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//'
}

dry_run=false
case "${1:-}" in
    -h | --help) usage; exit 0 ;;
    --dry-run) dry_run=true; shift ;;
esac
[ $# -eq 3 ] || { usage >&2; exit 2; }

version=$1
folder=$2
evidence=$3
tag="v$version"
repo="Lulu300/formwork"
root=$(cd "$(dirname "$0")/.." && pwd -P)

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like 4.6.0, got '$version'"
"$root/scripts/release-preflight.sh" "$version" "$folder" "$evidence" ||
    fail "the release preflight failed: nothing was published"

# The preflight let through exactly the release files.
files=()
while IFS= read -r -d '' f; do
    files+=("$f")
done < <(find "$folder" -mindepth 1 -maxdepth 1 -print0 | sort -z)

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

if $dry_run; then
    echo "Rehearsal: would create the release Formwork $version from $tag in $repo with ${#files[@]} files:"
    printf '  %s\n' "${files[@]##*/}"
    echo "Notes:"
    cat "$notes"
    exit 0
fi

command -v gh > /dev/null || fail "gh is not installed"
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

#!/usr/bin/env bash
# Writes latest.json, the file the app's updater reads from the latest GitHub release
# (https://github.com/Lulu300/formwork/releases/latest/download/latest.json): the version,
# the CHANGELOG entry as notes, the date, and for each platform the download URL of its
# update file and the signature from its .sig file. macOS (both architectures) gets the
# universal app archive, Windows the setup file. Linux gets one entry per format, which the
# updater picks by the format of the running app: `linux-x86_64-deb` the .deb and
# `linux-x86_64-appimage` the AppImage; `linux-x86_64`, the entry a 4.7.0 app needs to
# read the file at all, names the .deb.
#
# Usage: scripts/write-latest-json.sh <version> <folder>
#   <folder>  the release folder of scripts/publish-github-release.sh, with the update files
#             of the three package jobs and their .sig files; latest.json is written there.
set -euo pipefail

fail() { echo "write-latest-json: $*" >&2; exit 1; }

[ $# -eq 2 ] || { sed -n '/^# Usage:/,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//' >&2; exit 2; }
version=$1
folder=$2
root=$(cd "$(dirname "$0")/.." && pwd -P)
download="https://github.com/Lulu300/formwork/releases/download/v$version"

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like 4.6.0, got '$version'"
command -v jq > /dev/null || fail "jq is not installed"

mac="Formwork-$version-macos-universal.app.tar.gz"
windows="Formwork-$version-windows-x64-setup.exe"
deb="formwork_${version}_amd64.deb"
appimage="Formwork-$version-linux-x86_64.AppImage"
for file in "$mac" "$windows" "$deb" "$appimage"; do
    [ -f "$folder/$file" ] || fail "$file is missing from $folder"
    [ -s "$folder/$file.sig" ] || fail "$file.sig is missing from $folder"
done

notes=$(awk -v v="$version" -f "$root/scripts/changelog-entry.awk" "$root/CHANGELOG.md")
[ -n "$notes" ] || fail "no CHANGELOG entry for $version"

# Each platform: its download URL and the signature, the whole .sig file.
platform() {
    jq -n --arg url "$download/$1" --rawfile signature "$folder/$1.sig" \
        '{signature: ($signature | rtrimstr("\n")), url: $url}'
}
jq -n --arg version "$version" --arg notes "$notes" \
    --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --argjson mac "$(platform "$mac")" --argjson windows "$(platform "$windows")" \
    --argjson deb "$(platform "$deb")" --argjson appimage "$(platform "$appimage")" \
    '{version: $version, notes: $notes, pub_date: $date, platforms: {
        "darwin-aarch64": $mac, "darwin-x86_64": $mac, "windows-x86_64": $windows,
        "linux-x86_64": $deb, "linux-x86_64-deb": $deb, "linux-x86_64-appimage": $appimage}}' \
    > "$folder/latest.json"
echo "Wrote $folder/latest.json for Formwork $version."

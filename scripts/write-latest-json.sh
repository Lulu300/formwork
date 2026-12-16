#!/usr/bin/env bash
# Writes latest.json, the file the app's updater reads from the latest GitHub release
# (https://github.com/Lulu300/formwork/releases/latest/download/latest.json): the version,
# the CHANGELOG entry as notes, the date, and for each platform the download URL of its
# update file and the signature from its .sig file. The platforms and their files are those
# of `release_names` (package-paths.sh): macOS (both architectures) gets the universal app
# archive, Windows the setup file. Linux gets one entry per format, which the updater picks
# by the format of the running app: `linux-x86_64-deb` the .deb and `linux-x86_64-appimage`
# the AppImage; `linux-x86_64`, the entry a 4.7.0 app needs to read the file at all, names
# the .deb. It checks no signature: scripts/release-preflight.sh does.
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
command -v node > /dev/null || fail "node is not installed"

# shellcheck source=scripts/package-paths.sh
source "$root/scripts/package-paths.sh"
release_names "$version"
for file in "${update_files[@]}"; do
    [ -f "$folder/$file" ] || fail "$file is missing from $folder"
    [ -s "$folder/$file.sig" ] || fail "$file.sig is missing from $folder"
done

notes=$(awk -v v="$version" -f "$root/scripts/changelog-entry.awk" "$root/CHANGELOG.md")
[ -n "$notes" ] || fail "no CHANGELOG entry for $version"

# Each platform: the download URL of its file and the signature, the whole .sig file.
# shellcheck disable=SC2016 # The program is Node's.
node -e '
const { readFileSync, writeFileSync } = require("node:fs");
const [version, notes, download, folder, routes] = process.argv.slice(1);
const platforms = {};
for (const [platform, file] of routes.split("\n").map(line => line.split(" "))) {
  const signature = readFileSync(`${folder}/${file}.sig`, "utf8").replace(/\n$/, "");
  platforms[platform] = { signature, url: `${download}/${file}` };
}
const date = new Date().toISOString().replace(/\.\d+Z$/, "Z");
const latest = { version, notes, pub_date: date, platforms };
writeFileSync(`${folder}/latest.json`, JSON.stringify(latest, null, 2) + "\n");
' "$version" "$notes" "$download" "$folder" "$update_platforms"
echo "Wrote $folder/latest.json for Formwork $version."

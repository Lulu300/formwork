#!/usr/bin/env bash
# Signs a file the app's updater downloads (docs/RELEASE.md, "Update signing key"): writes
# <file>.sig next to it, bound to <version>, so the app installs it only for that version.
# The private key and its password come from TAURI_SIGNING_PRIVATE_KEY and
# TAURI_SIGNING_PRIVATE_KEY_PASSWORD (Forgejo Actions secrets in CI); neither is printed.
# Without the key it warns and writes nothing, except for a `dist` build (FORMWORK_DIST),
# which is a release and fails. Run by the package scripts.
#
# Usage: scripts/sign-update.sh <file> <version>
# Needs: the app's npm packages (`npm ci` in app/), which bring the Tauri CLI.
set -euo pipefail

[ $# -eq 2 ] || { sed -n '/^# Usage:/p' "$0" | sed 's/^# //' >&2; exit 2; }
file=$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")
version=$2
root=$(cd "$(dirname "$0")/.." && pwd -P)

if [[ -z ${TAURI_SIGNING_PRIVATE_KEY:-} ]]; then
    [[ -z ${FORMWORK_DIST:-} ]] ||
        { echo "error: a dist build signs its update file: set TAURI_SIGNING_PRIVATE_KEY" >&2; exit 1; }
    echo "warning: TAURI_SIGNING_PRIVATE_KEY is not set: $(basename "$file") gets no update signature" >&2
    exit 0
fi
rm -f "$file.sig"
# The CLI prints the signature, which is public, and never the key.
(cd "$root/app" && npx tauri signer sign --app-version "$version" "$file" >/dev/null)
[[ -s $file.sig ]] || { echo "error: $(basename "$file").sig was not written" >&2; exit 1; }
echo "signed:  $(basename "$file").sig"

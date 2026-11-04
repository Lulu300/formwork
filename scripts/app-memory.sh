#!/usr/bin/env bash
# Measures the desktop app's idle memory on macOS (SPEC §15: under 100 MB).
#
# Launches the built app, waits 10 s, then sums the resident memory (RSS) of the app
# process and of its WebKit helper processes (WebContent, Networking, GPU). WebKit runs
# the helpers as XPC services whose parent is launchd, so they are found as the helper
# processes that appeared after the launch: close other apps that start web views during
# the measurement. Quits the app at the end, and exits with 1 above the target.
#
# Usage: scripts/app-memory.sh [Formwork.app]
# Default: the release bundle, else the debug bundle, built with `npm run tauri build`.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
target_mb=100
idle_seconds=10

if [[ $(uname) != Darwin ]]; then
    echo "error: this script measures the macOS app" >&2
    exit 1
fi

app=${1:-}
if [[ -z $app ]]; then
    for candidate in "$root"/target/{release,debug}/bundle/macos/Formwork.app; do
        if [[ -d $candidate ]]; then
            app=$candidate
            break
        fi
    done
fi
if [[ -z $app || ! -d $app ]]; then
    echo "error: no Formwork.app; build it with: cd app && npm run tauri build -- --bundles app" >&2
    exit 1
fi
executable="$app/Contents/MacOS/$(defaults read "$app/Contents/Info.plist" CFBundleExecutable)"

# PIDs of the running WebKit helper processes, one per line.
webkit_helpers() {
    ps -axo pid=,comm= | awk '/com\.apple\.WebKit\./ {print $1}' | sort
}

before=$(webkit_helpers)
"$executable" >/dev/null 2>&1 &
app_pid=$!
trap 'kill "$app_pid" 2>/dev/null || true' EXIT
sleep "$idle_seconds"
if ! kill -0 "$app_pid" 2>/dev/null; then
    echo "error: the app exited during the idle wait" >&2
    exit 1
fi
helpers=$(comm -13 <(echo "$before") <(webkit_helpers))

total_kib=0
report() {
    local pid=$1 rss
    rss=$(ps -o rss= -p "$pid" | tr -d ' ')
    [[ -z $rss ]] && return 0
    total_kib=$((total_kib + rss))
    printf '%8.1f MB  %s\n' "$(echo "$rss * 1024 / 1000000" | bc -l)" "$(basename "$(ps -o comm= -p "$pid")")"
}
echo "Resident memory after $idle_seconds s idle:"
report "$app_pid"
for pid in $helpers; do report "$pid"; done
total_mb=$(echo "$total_kib * 1024 / 1000000" | bc -l)
printf '%8.1f MB  total (target: under %s MB)\n' "$total_mb" "$target_mb"
[[ $(echo "$total_mb < $target_mb" | bc) -eq 1 ]]

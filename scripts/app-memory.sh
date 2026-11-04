#!/usr/bin/env bash
# Measures the desktop app's idle memory on macOS (SPEC §15: under 100 MB).
#
# Launches the built app, waits 10 s, then sums the memory of the app process and of its
# WebKit helper processes (WebContent, Networking, GPU), in two measures:
# - resident memory (RSS), which also counts the system libraries every process shares;
# - physical footprint (`footprint`), the memory charged to the process, as Activity
#   Monitor shows it.
# WebKit runs the helpers as XPC services whose parent is launchd, so they are found as
# the helper processes that appeared after the launch: do not open other apps that start
# web views during the measurement. Quits the app at the end. The result is a report:
# the script fails only when it cannot measure.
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

# Bytes as MB (10^6 bytes), one decimal.
mb() { echo "scale=1; $1 / 1000000" | bc; }

rss_total=0
footprint_total=0
# Prints the RSS and the physical footprint of one process and adds them to the totals.
measure() {
    local pid=$1 rss bytes
    rss=$(ps -o rss= -p "$pid" | tr -d ' ')
    [[ -z $rss ]] && return 0
    rss=$((rss * 1024))
    bytes=$(footprint --noCategories -f bytes -p "$pid" | awk '/phys_footprint:/ {print $2}')
    rss_total=$((rss_total + rss))
    footprint_total=$((footprint_total + bytes))
    printf '%10s %10s  %s\n' "$(mb "$rss")" "$(mb "$bytes")" "$(basename "$(ps -o comm= -p "$pid")")"
}
echo "Memory after $idle_seconds s idle, in MB:"
printf '%10s %10s  %s\n' RSS footprint process
measure "$app_pid"
for pid in $helpers; do measure "$pid"; done
printf '%10s %10s  total (target: under %s MB)\n' "$(mb "$rss_total")" "$(mb "$footprint_total")" "$target_mb"

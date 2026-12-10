#!/usr/bin/env bash
# Measures the desktop app's memory on macOS (SPEC §15: under 100 MB idle).
#
# Launches the built app in the background (`open -g -n`: a new instance, which never takes
# the screen and never reuses a Formwork already running), waits 10 s, then sums the memory
# of the app process and of its WebKit helper processes (WebContent, Networking, GPU), in
# two measures:
# - resident memory (RSS), which also counts the system libraries every process shares;
# - physical footprint (`footprint`), the memory charged to the process, as Activity
#   Monitor shows it.
# The app process is the one running this bundle's executable, found by its path, so
# another installed Formwork is never measured. WebKit runs the helpers as XPC services
# whose parent is launchd; they are the helper processes that share the app's launchd
# domain (`launchctl print pid/<pid>`), which is unique to each app instance.
# `FORMWORK_HOME`, when set, is passed to the app; an empty or missing folder is a first
# start, with no "updated" window. Quits the app at the end. The result is
# a report: the script fails only when it cannot measure.
#
# Usage: scripts/app-memory.sh [--browse | --tour STEPS] [Formwork.app]
#   --browse  after the idle measure, waits for Return while you visit every screen once
#             (Convert: home, a pinned folder, a file's work screen and its profile picker;
#             Profiles: the list, a preview window, the editor; Settings: each section),
#             then measures again.
#   --tour    the same with no one at the keyboard: the app walks its own navigation
#             through STEPS (`convert`, `profiles`, `settings`, comma-separated; `app/src/lib/tour.ts`),
#             in the background, then shows the home page; measures again after it.
# Default bundle: the release bundle, else the debug bundle, built with `npm run tauri build`.
#
# Sourced (`scripts/app-screenshots.sh`), it only defines its helpers: `find_app`,
# `app_processes` and `launch_app`, which launch the bundle in the background the same way.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
target_mb=100
idle_seconds=10

# Sets `app` and `executable`: the bundle `$1`, else the release one, else the debug one.
find_app() {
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
    app=$(cd "$app" && pwd -P)
    executable="$app/Contents/MacOS/$(defaults read "$app/Contents/Info.plist" CFBundleExecutable)"
}

# The launchd domain of a process, e.g. `application.<bundle id>.<numbers>.<UUID>`.
launchd_domain() {
    launchctl print "pid/$1" 2>/dev/null | awk '$1 == "name" && $3 ~ /^application\./ {print $3; exit}'
}

# PIDs of the WebKit helper processes of the app, one per line.
webkit_helpers() {
    local domain pid
    domain=$(launchd_domain "$app_pid")
    for pid in $(ps -axo pid=,comm= | awk '/com\.apple\.WebKit\./ {print $1}'); do
        [[ -n $domain && $(launchd_domain "$pid") == "$domain" ]] && echo "$pid"
    done
    return 0
}

# PIDs of the processes running this bundle's executable, one per line.
app_processes() {
    ps -axo pid=,comm= | awk -v exe="$executable" '{pid = $1; sub(/^ *[0-9]+ /, "")} $0 == exe {print pid}'
}

# Launches the bundle in the background, never over the screen, with `FORMWORK_HOME`,
# `FORMWORK_WINDOW` (a tour's window size) and the tour `$1` when set; sets `app_pid`. The
# app quits when the script exits.
launch_app() {
    if [[ -n $(app_processes) ]]; then
        echo "error: this bundle is already running; quit it first: $app" >&2
        exit 1
    fi
    local launch=(open -g -n "$app")
    [[ -n ${FORMWORK_HOME:-} ]] && launch+=(--env "FORMWORK_HOME=$FORMWORK_HOME")
    [[ -n ${FORMWORK_WINDOW:-} ]] && launch+=(--env "FORMWORK_WINDOW=$FORMWORK_WINDOW")
    [[ -n ${1:-} ]] && launch+=(--env "FORMWORK_TOUR=$1")
    "${launch[@]}"
    app_pid=
    for _ in $(seq 100); do
        app_pid=$(app_processes | head -n 1)
        [[ -n $app_pid ]] && break
        sleep 0.1
    done
    if [[ -z $app_pid ]]; then
        # A slow start may still bring the app up: quit it rather than leave it running.
        sleep 5
        for pid in $(app_processes); do kill "$pid" 2>/dev/null || true; done
        echo "error: the app did not start within 10 s: $app" >&2
        exit 1
    fi
    trap 'kill "$app_pid" 2>/dev/null || true' EXIT
}

# Bytes as MB (10^6 bytes), one decimal.
mb() { echo "scale=1; $1 / 1000000" | bc; }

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

# Prints the memory of the app and of its helpers.
report() {
    local helpers
    helpers=$(webkit_helpers)
    if [[ -z $helpers ]]; then
        echo "error: no WebKit helper process found for the app" >&2
        exit 1
    fi
    rss_total=0
    footprint_total=0
    echo "Memory $1, in MB (app PID $app_pid, $executable):"
    printf '%10s %10s  %s\n' RSS footprint process
    measure "$app_pid"
    for pid in $helpers; do measure "$pid"; done
    printf '%10s %10s  total (target: under %s MB idle)\n' "$(mb "$rss_total")" "$(mb "$footprint_total")" "$target_mb"
}

# Measures the app idle, then after browsing or a tour, as the options ask.
main() {
    if [[ $(uname) != Darwin ]]; then
        echo "error: this script measures the macOS app" >&2
        exit 1
    fi
    local browse=false tour=
    if [[ ${1:-} == --browse ]]; then
        browse=true
        shift
    elif [[ ${1:-} == --tour ]]; then
        tour=${2:?--tour needs its steps, e.g. convert,profiles,settings}
        shift 2
    fi
    find_app "${1:-}"
    launch_app "$tour"
    sleep "$idle_seconds"
    if ! kill -0 "$app_pid" 2>/dev/null; then
        echo "error: the app exited during the idle wait" >&2
        exit 1
    fi
    report "after $idle_seconds s idle"
    if $browse; then
        echo
        read -r -p "Visit every screen once, then press Return to measure again. "
        sleep "$idle_seconds"
        report "after browsing, then $idle_seconds s idle"
    elif [[ -n $tour ]]; then
        # The tour starts 15 s after the launch and takes under 50 s.
        sleep $((65 + idle_seconds))
        echo
        report "after the tour $tour, then $idle_seconds s idle"
    fi
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    main "$@"
fi

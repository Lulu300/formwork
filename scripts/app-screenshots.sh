#!/usr/bin/env bash
# Takes screenshots of the desktop app on macOS, for visual checks.
#
# For each screen, launches the built app in the background with `app-memory.sh`'s
# helpers (`open -g -n`: it never takes the screen, the keyboard or the pointer), lets its
# tour (`FORMWORK_TOUR=show:<screen>`, `app/src/lib/tour.ts`) go to that screen, captures
# the app's window alone (`screencapture -l`, which works behind other windows), resizes
# the picture with `sips -Z 1000`, and quits the app. Nothing sends clicks or keys.
#
# The app runs on a temporary Formwork folder (`FORMWORK_HOME`), removed at the end: two
# synthetic profiles made with the bundle's CLI (a Word profile in French and English with
# a theme, its previews made by LibreOffice, never Word; a theme-only profile), two
# Markdown files in a pinned folder and their history. `--home` uses a folder of yours
# instead, as it is.
#
# Usage: scripts/app-screenshots.sh [-o FOLDER] [--size WxH] [--ui fr|en] [--home FOLDER]
#                                   [--wait SECONDS] [SCREEN...] [-- Formwork.app]
#   -o       where the pictures go, as `<screen>.png` (default: a new formwork-screenshots-*
#            folder in the temporary folder, printed at the end)
#   --size   the window size in logical pixels (default 900x600, the smallest window)
#   --ui     the interface language (default fr)
#   --wait   the seconds between the launch and the capture (default 9)
#   SCREEN   the screens of `tour.ts` (default: all of them): home folder picker work
#            work-theme profiles preview words editor-<section>[-theme] editor-layout
#            editor-layout-body editor-layout-end layout-bake template-texts copy-template
#            copy-check update update-progress updated settings-<section>, the sections as the app names them
# Default bundle: as `app-memory.sh`. It needs the CLI inside (`Contents/MacOS/formwork`)
# for the theme pictures, as the packaged app has.
set -euo pipefail

# shellcheck source=scripts/app-memory.sh
source "$(dirname "${BASH_SOURCE[0]}")/app-memory.sh"

settings_sections=(appearance home conversion advanced cli fields)
all_screens=(home folder picker work work-theme profiles preview words)
# A theme-only profile has no Layout section.
for section in general fields typography appearance; do all_screens+=("editor-$section" "editor-$section-theme"); done
all_screens+=(editor-layout editor-layout-body editor-layout-end layout-bake template-texts copy-template copy-check update update-progress updated)
for section in "${settings_sections[@]}"; do all_screens+=("settings-$section"); done

out=
size=900x600
ui=fr
home=
wait_seconds=9
screens=()
bundle=
while [[ $# -gt 0 ]]; do
    case $1 in
        -o) out=$2; shift 2 ;;
        --size) size=$2; shift 2 ;;
        --ui) ui=$2; shift 2 ;;
        --home) home=$2; shift 2 ;;
        --wait) wait_seconds=$2; shift 2 ;;
        --) bundle=${2:-}; shift $# ;;
        -*) echo "error: unknown option $1" >&2; exit 1 ;;
        *) screens+=("$1"); shift ;;
    esac
done
[[ ${#screens[@]} -eq 0 ]] && screens=("${all_screens[@]}")

if [[ $(uname) != Darwin ]]; then
    echo "error: this script captures the macOS app" >&2
    exit 1
fi
find_app "$bundle"
cli="$app/Contents/MacOS/formwork"
[[ -x $cli ]] || cli="$root/target/release/formwork"
[[ -x $cli ]] || { echo "error: no formwork CLI in the bundle nor in target/release" >&2; exit 1; }

work=$(mktemp -d -t formwork-screenshots-home-XXXX)
trap 'rm -rf "$work"' EXIT
[[ -z $out ]] && out=$(mktemp -d -t formwork-screenshots-XXXX)
mkdir -p "$out"

# Runs the CLI quietly: its warnings (exit code 2) are expected on the synthetic files;
# an error shows and stops the script.
cli_run() {
    local status=0
    "$cli" "$@" >/dev/null 2>"$work/cli.log" || status=$?
    if [[ $status -ne 0 && $status -ne 2 ]]; then
        cat "$work/cli.log" >&2
        return 1
    fi
}

# A synthetic Formwork folder: the profiles, the documents of a pinned folder and their
# history, and the settings (interface language, LibreOffice for the previews).
make_home() {
    local docs="$work/Documents" now
    export FORMWORK_HOME="$work/home"
    mkdir -p "$FORMWORK_HOME" "$docs"
    printf '{"language":"%s","pdf_engine":"libreoffice"}\n' "$ui" >"$FORMWORK_HOME/settings.json"
    cli_run profile template export default -o "$work/modele.docx"
    cli_run profile new --from "$work/modele.docx" --id acme-rapport --name "Rapport d’activité" \
        --organization Acme --kind Rapport --lang fr
    cli_run profile variant add acme-rapport --lang en
    cli_run profile theme set acme-rapport report
    cli_run profile new --theme paper --id orbis-notes --name "Notes de réunion" \
        --organization Orbis --kind Notes --lang fr,en
    for lang in fr en; do
        cli_run profile preview acme-rapport --lang "$lang" --pdf-engine libreoffice
    done
    printf -- '---\ntitle: Bilan du trimestre\nauthor: Équipe projet\nlang: fr\n---\n\n# Contexte\n\nLe trimestre se termine.\n' \
        >"$docs/bilan.md"
    printf -- '# Weekly notes\n\nThe team met on Monday to plan the release.\n' >"$docs/notes.md"
    cli_run convert "$docs/bilan.md" --profile acme-rapport --to docx,pdf --pdf-engine libreoffice
    cli_run convert "$docs/notes.md" --theme paper --to pdf
    now=$(($(date +%s) * 1000))
    {
        printf '['
        entry "$docs/bilan.md" "$now" acme-rapport fr '"docx","pdf"' "$docs/bilan.docx" \
            '"pdf":"'"$docs/bilan.pdf"'","pdf_engine":"libreoffice"'
        printf ','
        entry "$docs/notes.md" "$((now - 3600000))" "" und '"pdf"' "$docs/notes.pdf" \
            '"pdf":"'"$docs/notes.pdf"'","pdf_engine":"theme","theme":"paper"'
        printf ']\n'
    } >"$FORMWORK_HOME/history.json"
    printf '[{"path":"%s","profile":{"id":"acme-rapport","lang":null},"output":{"kind":"beside"}}]\n' "$docs" \
        >"$FORMWORK_HOME/pinned.json"
}

# One history entry: input, time, profile, language, formats, output, then the PDF keys;
# the file state is the input's now, so it shows as up to date.
entry() {
    local size modified
    size=$(stat -f %z "$1")
    modified=$(python3 -c 'import os, sys; print(os.stat(sys.argv[1]).st_mtime_ns)' "$1")
    printf '{"input":"%s","time":%s,"profile":"%s","lang":"%s","formats":[%s],"output":"%s","review":null,%s,"state":{"size":%s,"modified":%s}}' \
        "$1" "$2" "$3" "$4" "$5" "$6" "$7" "$size" "$modified"
}

# The window number of the app's main window, from the window server: its largest window
# on screen (behind others counts), not the hidden ones WebKit keeps.
window_id() {
    osascript -l JavaScript -e '
        ObjC.import("CoreGraphics");
        function run(argv) {
            const options = $.kCGWindowListOptionOnScreenOnly;
            const windows = ObjC.castRefToObject($.CGWindowListCopyWindowInfo(options, $.kCGNullWindowID));
            let found = "";
            let largest = 0;
            for (let i = 0; i < windows.count; i++) {
                const window = windows.objectAtIndex(i);
                const bounds = window.objectForKey("kCGWindowBounds");
                const area = ObjC.unwrap(bounds.objectForKey("Width")) * ObjC.unwrap(bounds.objectForKey("Height"));
                const mine = ObjC.unwrap(window.objectForKey("kCGWindowOwnerPID")) === Number(argv[0]);
                if (mine && ObjC.unwrap(window.objectForKey("kCGWindowLayer")) === 0 && area > largest) {
                    largest = area;
                    found = ObjC.unwrap(window.objectForKey("kCGWindowNumber"));
                }
            }
            return found;
        }' "$1"
}

if [[ -n $home ]]; then
    export FORMWORK_HOME=$home
else
    echo "Making a synthetic Formwork folder (LibreOffice renders the previews)…"
    make_home
fi
export FORMWORK_WINDOW=$size

for screen in "${screens[@]}"; do
    launch_app "show:$screen"
    # `launch_app` quits the app on exit; the temporary folder goes too.
    trap 'kill "$app_pid" 2>/dev/null || true; rm -rf "$work"' EXIT
    sleep "$wait_seconds"
    id=$(window_id "$app_pid")
    if [[ -z $id ]]; then
        echo "error: no window for $screen" >&2
    else
        screencapture -x -o -l "$id" "$out/$screen.png"
        sips -Z 1000 "$out/$screen.png" >/dev/null
        echo "$out/$screen.png"
    fi
    kill "$app_pid" 2>/dev/null || true
    while kill -0 "$app_pid" 2>/dev/null; do sleep 0.2; done
done

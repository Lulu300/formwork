# shellcheck shell=bash
# The packaging rules the package and release scripts share: the names of the release
# files (docs/RELEASE.md, "Files of a release"), and the build machine's folders kept out of
# the release binaries (FIX-24): the home folder, the checkout, and Cargo's and rustup's
# folders, which hold the sources of the dependencies and of the standard library. Panic
# locations and `file!()` show a short prefix instead, then the path inside, e.g.
# /cargo/registry/src/index.crates.io-…/serde-1.0.228/src/lib.rs.
#
# Sourced by package-macos.sh and package-linux.sh, once `root` (the physical path of the
# checkout) and `fail` are set, and by write-latest-json.sh and release-preflight.sh for
# the release file names. Sourcing it runs nothing.

# Sets the names of the files of release $1, as the package scripts write them:
# `release_packages`, the five downloads, each with a .sha256 file; `update_files`, the four
# files the app's updater installs, each with a .sig file; and `update_platforms`, each
# platform of latest.json followed by the file it installs (one pair per line).
# shellcheck disable=SC2034 # The callers read the names.
release_names() {
    local mac_update="Formwork-$1-macos-universal.app.tar.gz"
    local windows="Formwork-$1-windows-x64-setup.exe"
    local deb="formwork_$1_amd64.deb"
    local appimage="Formwork-$1-linux-x86_64.AppImage"
    release_packages=("Formwork-$1-macos-universal.pkg" "$windows" "$deb" "$appimage"
        "formwork-$1-linux-x64.tar.gz")
    update_files=("$mac_update" "$windows" "$deb" "$appimage")
    # Linux has one entry per format, which the updater picks by the format of the running
    # app; `linux-x86_64`, the entry a 4.7.0 app needs to read the file at all, names the .deb.
    update_platforms="darwin-aarch64 $mac_update
darwin-x86_64 $mac_update
windows-x86_64 $windows
linux-x86_64 $deb
linux-x86_64-deb $deb
linux-x86_64-appimage $appimage"
}

# Sets the physical build folders, as rustc sees them.
build_folders() {
    : "${root:?the caller must set root to the physical checkout path}"
    home=$(cd "$HOME" && pwd -P)
    cargo_home=$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)
    rustup_home=$(cd "${RUSTUP_HOME:-$HOME/.rustup}" && pwd -P)
}

# Makes Cargo remap the build folders when it compiles for each Rust target given.
remap_build_paths() {
    build_folders
    # rustc applies the last prefix that matches: the home folder, which holds the others,
    # comes first.
    local remaps=("$home=~" "$root=/formwork" "$cargo_home=/cargo" "$rustup_home=/rustup")
    local remap target rustflags=""
    for remap in "${remaps[@]}"; do
        # Cargo splits these flags at spaces.
        [[ $remap != *[[:space:]]* ]] || fail "the build folder '${remap%=*}' holds a space"
        rustflags+=" --remap-path-prefix=$remap"
    done
    # Per target, so that Cargo adds them to the rustflags of .cargo/config.toml.
    for target in "$@"; do
        export "CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<"$target")_RUSTFLAGS=$rustflags"
    done
}

# Fails when a binary names a build folder or any user's home folder. Each folder is
# searched with a trailing `/`: /root, the home folder of the Linux CI container, also
# starts other words.
check_build_paths() {
    local found
    build_folders
    [[ -f $1 ]] || fail "$1 is missing"
    # The printable runs of the binary, as `strings` lists them.
    found=$(LC_ALL=C tr -c '[:print:]' '\n' <"$1" | grep -F \
        -e "$home/" -e "$root/" -e "$cargo_home/" -e "$rustup_home/" \
        -e /Users/ -e /home/ -e "C:\\Users\\" || true)
    echo "$(basename "$1"): $(grep -c . <<<"$found" || true) build-machine paths"
    [[ -z $found ]] || fail "$1 names build-machine folders:"$'\n'"$(head -n 5 <<<"$found")"
}

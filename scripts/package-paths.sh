# shellcheck shell=bash
# Keeps the build machine's folders out of the release binaries (FIX-24): the home folder,
# the checkout, and Cargo's and rustup's folders, which hold the sources of the dependencies
# and of the standard library. Panic locations and `file!()` show a short prefix instead,
# then the path inside, e.g. /cargo/registry/src/index.crates.io-…/serde-1.0.228/src/lib.rs.
#
# Sourced by package-macos.sh and package-linux.sh, once `root` (the physical path of the
# checkout) and `fail` are set.

# Physical paths, as rustc sees them.
: "${root:?the caller must set root to the physical checkout path}"
home=$(cd "$HOME" && pwd -P)
cargo_home=$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)
rustup_home=$(cd "${RUSTUP_HOME:-$HOME/.rustup}" && pwd -P)

# Makes Cargo remap the build folders when it compiles for each Rust target given.
remap_build_paths() {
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
    [[ -f $1 ]] || fail "$1 is missing"
    # The printable runs of the binary, as `strings` lists them.
    found=$(LC_ALL=C tr -c '[:print:]' '\n' <"$1" | grep -F \
        -e "$home/" -e "$root/" -e "$cargo_home/" -e "$rustup_home/" \
        -e /Users/ -e /home/ -e "C:\\Users\\" || true)
    echo "$(basename "$1"): $(grep -c . <<<"$found" || true) build-machine paths"
    [[ -z $found ]] || fail "$1 names build-machine folders:"$'\n'"$(head -n 5 <<<"$found")"
}

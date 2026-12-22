#!/usr/bin/env bash
# Builds the Linux installers, all unsigned, x86_64: a .deb and an AppImage, each with the
# app and the CLI at /usr/bin/formwork, beside the app, which runs it to draw diagrams
# (V4-D9), and a .tar.gz with the CLI alone. All three ship THIRD_PARTY_NOTICES.txt, the
# licences of the third-party code inside: in /usr/share/doc/formwork/, and beside the CLI.
# The binaries name no folder of the build machine (package-paths.sh). The script then
# checks what it wrote. The .deb and the AppImage are also signed for the app's updater
# (sign-update.sh): each install updates from its own format (write-latest-json.sh).
# One app build makes both: the bundler marks the app binary of each with its format,
# which the updater reads. Build on the oldest release to support (CI uses Ubuntu 22.04):
# the binaries need its glibc or newer.
#
# Usage: scripts/package-linux.sh
# Builds the `release` profile; FORMWORK_DIST=1 builds `dist` (full LTO), for a final release.
# Needs: Rust, Node and npm, the Tauri build dependencies (WebKitGTK 4.1, GTK 3, librsvg,
# patchelf, file), curl, dpkg-deb and tar. Installs nothing but the app's npm packages. The
# AppImage tools (AppRun, linuxdeploy, its AppImage plugin) are downloaded from fixed
# release URLs and checked against the SHA-256 below, so the bundler downloads none. No
# FUSE needed: the AppImages run with APPIMAGE_EXTRACT_AND_RUN.
# Writes: target/package/formwork_<version>_amd64.deb, Formwork-<version>-linux-x86_64.AppImage,
# formwork-<version>-linux-x64.tar.gz and their .sha256 files, and the .sig files of the
# .deb and the AppImage.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"

fail() {
    echo "error: $*" >&2
    exit 1
}

[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || fail "this script builds the x86_64 Linux packages"
for tool in cargo npm curl dpkg-deb tar sha256sum; do
    command -v "$tool" >/dev/null || fail "$tool not found in PATH"
done

# The workspace version, e.g. `path+file:///…/crates/cli#formwork@1.0.0` → 1.0.0.
version=$(cargo pkgid -p formwork | sed 's/.*@//')
out="$root/target/package"
deb="$out/formwork_${version}_amd64.deb"
appimage="$out/Formwork-$version-linux-x86_64.AppImage"
archive_name="formwork-$version-linux-x64"
archive="$out/$archive_name.tar.gz"
notices="$root/THIRD_PARTY_NOTICES.txt"
installed_notices=usr/share/doc/formwork/THIRD_PARTY_NOTICES.txt
[[ -f $notices ]] || fail "$notices is missing; write it with: node scripts/notices.mjs"
profile=release
[[ -z ${FORMWORK_DIST:-} ]] || profile=dist
work=$(mktemp -d -t formwork-XXXX)
trap 'rm -rf "$work"' EXIT
source "$root/scripts/package-paths.sh"
# The host target: neither build names another.
remap_build_paths x86_64-unknown-linux-gnu

# Fails unless the CLI at $1 answers as the diagram helper of this version, where the app
# looks for it: its header only, for a request with no diagram.
check_diagram_helper() {
    local header
    header=$(printf '{"protocol":1,"version":"%s","diagrams":[]}' "$version" | "$1" render-diagrams | head -n 1)
    [[ $header == "{\"protocol\":1,\"version\":\"$version\"}" ]] ||
        fail "the diagram helper $1 answers '$header'"
}

# Fails unless the bundler marked the app binary $1 with the format $2 (DEB or APP, for
# AppImage), by which the updater picks the file of that format.
check_bundle_type() {
    grep -q "__TAURI_BUNDLE_TYPE_VAR_$2" "$1" || fail "$1 is not marked as $2 for the updater"
}

# The AppImage tools the bundler (tauri-bundler 2.10.4, in @tauri-apps/cli 2.12.4) would
# download unpinned. To update them, see docs/release/package.md, AppImage tools.
apprun_sha=f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f
linuxdeploy_sha=36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62
appimage_plugin_sha=992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3

# Downloads $1 to $2, makes it executable and fails unless its SHA-256 is $3.
fetch_tool() {
    local actual
    curl --proto '=https' --tlsv1.2 -sSfL -o "$2" "$1" || fail "download of $1 failed"
    actual=$(sha256sum "$2" | cut -d' ' -f1)
    [[ $actual == "$3" ]] || fail "checksum of $1 is $actual, expected $3; see docs/release/package.md, AppImage tools"
    chmod +x "$2"
}

echo "==> Fetching the AppImage tools"
# The bundler looks for its tools in $XDG_CACHE_HOME/tauri by these names and downloads
# only those missing. The folder is new, so it never uses a copy left by an older build.
export XDG_CACHE_HOME="$work/cache"
tools="$XDG_CACHE_HOME/tauri"
mkdir -p "$tools"
fetch_tool https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64 \
    "$tools/AppRun-x86_64" "$apprun_sha"
fetch_tool https://github.com/tauri-apps/binary-releases/releases/download/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage \
    "$tools/linuxdeploy-07333c6-x86_64.AppImage" "$linuxdeploy_sha"
fetch_tool https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-appimage-x86_64.AppImage \
    "$tools/linuxdeploy-plugin-appimage.AppImage" "$appimage_plugin_sha"

echo "==> Building the CLI $version"
# `--locked` fails on an outdated Cargo.lock, which the whole workspace shares. The deb
# bundle takes this binary from the profile's folder (`deb_files` below).
cargo build --profile "$profile" --locked -p formwork

echo "==> Building the app $version"
# The same files in both packages: the notices and this profile's CLI.
files=$(printf '{"/%s":"../../THIRD_PARTY_NOTICES.txt","/usr/bin/formwork":"../../target/%s/formwork"}' \
    "$installed_notices" "$profile")
config="{\"bundle\":{\"linux\":{\"deb\":{\"files\":$files},\"appimage\":{\"files\":$files}}}}"
# linuxdeploy is an AppImage itself, and CI containers have no FUSE.
export APPIMAGE_EXTRACT_AND_RUN=1
(cd app && npm ci && npm run tauri build -- --bundles deb,appimage --config "$config" -- --profile "$profile")

# The one .$2 file the bundler wrote in target/<profile>/bundle/$1.
built() {
    local found=("$root/target/$profile/bundle/$1"/*."$2")
    [[ ${#found[@]} -eq 1 && -f ${found[0]} ]] || fail "expected one .$2 in target/$profile/bundle/$1"
    echo "${found[0]}"
}
built_deb=$(built deb deb)
built_appimage=$(built appimage AppImage)
rm -rf "$out"
mkdir -p "$out"
cp "$built_deb" "$deb"
cp "$built_appimage" "$appimage"

echo "==> Building the archive"
stage="$work/$archive_name"
mkdir -p "$stage"
install -m 755 "$root/target/$profile/formwork" "$stage/formwork"
install -m 644 "$root"/LICENSE-* "$notices" "$stage/"
cat >"$stage/README.txt" <<EOF
Formwork $version: the command-line tool, for Linux x86_64.

Copy "formwork" to a folder on your PATH, for example:

    sudo install -m 755 formwork /usr/local/bin/formwork
    formwork --version

For the desktop app too, install the .deb package instead.
EOF
tar -C "$work" -czf "$archive" "$archive_name"

echo "==> Checking the .deb"
# Prints one field of the control file.
field() { dpkg-deb --field "$deb" "$1"; }
[[ $(field Package) == formwork ]] || fail "the package name is $(field Package), not formwork"
[[ $(field Version) == "$version" ]] || fail "the package version is $(field Version), not $version"
[[ $(field Architecture) == amd64 ]] || fail "the architecture is $(field Architecture), not amd64"
maintainer=$(field Maintainer)
[[ -n $maintainer && $maintainer != github ]] || fail "the maintainer is '$maintainer'; set bundle.publisher in tauri.conf.json"
dpkg-deb --info "$deb"

# Only the two binaries, the desktop entry, the icons, the notices and the folders above them.
# Paths without the leading ./ and trailing /, whichever way dpkg-deb prints them.
contents=$(dpkg-deb --contents "$deb" | awk '{print $NF}' | sed 's|^\./||; s|/$||' | grep -vx '\.' || true)
unexpected=$(grep -vxE \
    'usr|usr/bin|usr/share|usr/share/applications|usr/bin/(formwork|formwork-app)|usr/share/applications/[^/]*\.desktop|usr/share/icons(/.*)?|usr/share/doc|usr/share/doc/formwork|usr/share/doc/formwork/THIRD_PARTY_NOTICES\.txt' \
    <<<"$contents" || true)
[[ -z $unexpected ]] || fail "unexpected files in the .deb:"$'\n'"$unexpected"
for path in usr/bin/formwork usr/bin/formwork-app "$installed_notices"; do
    grep -qx "$path" <<<"$contents" || fail "$path is missing from the .deb"
done
grep -qE '^usr/share/applications/[^/]*\.desktop$' <<<"$contents" || fail "the desktop entry is missing from the .deb"

extracted="$work/deb"
dpkg-deb --extract "$deb" "$extracted"
grep -q '^Exec=formwork-app' "$extracted"/usr/share/applications/*.desktop ||
    fail "the desktop entry does not start formwork-app"
cmp -s "$notices" "$extracted/$installed_notices" ||
    fail "the .deb's $installed_notices differs from THIRD_PARTY_NOTICES.txt"
cli_version=$("$extracted/usr/bin/formwork" --version)
[[ $cli_version == "formwork $version" ]] || fail "the .deb's formwork --version prints '$cli_version'"
# Only the CLI links the diagram renderer (V4-D9), whose strings name merman.
grep -q merman "$extracted/usr/bin/formwork" || fail "the CLI does not contain the diagram renderer"
! grep -q merman "$extracted/usr/bin/formwork-app" || fail "the app binary contains the diagram renderer"
check_build_paths "$extracted/usr/bin/formwork"
check_build_paths "$extracted/usr/bin/formwork-app"
check_diagram_helper "$extracted/usr/bin/formwork"
check_bundle_type "$extracted/usr/bin/formwork-app" DEB

echo "==> Checking the AppImage"
chmod 755 "$appimage"
# The AppImage runs the CLI when given arguments (command_line.rs).
cli_version=$("$appimage" --version)
[[ $cli_version == "formwork $version" ]] || fail "the AppImage's --version prints '$cli_version'"
(cd "$work" && "$appimage" --appimage-extract >/dev/null)
squashfs="$work/squashfs-root"
for path in usr/bin/formwork usr/bin/formwork-app "$installed_notices"; do
    [[ -f $squashfs/$path ]] || fail "$path is missing from the AppImage"
done
cmp -s "$notices" "$squashfs/$installed_notices" ||
    fail "the AppImage's $installed_notices differs from THIRD_PARTY_NOTICES.txt"
# linuxdeploy gives the CLI a library search path, so it differs from the .deb's: check it
# the same way.
check_build_paths "$squashfs/usr/bin/formwork"
check_build_paths "$squashfs/usr/bin/formwork-app"
check_diagram_helper "$squashfs/usr/bin/formwork"
check_bundle_type "$squashfs/usr/bin/formwork-app" APP

echo "==> Checking the archive"
listing=$(tar -tzf "$archive" | sort | xargs)
expected="$archive_name/ $archive_name/LICENSE-APACHE $archive_name/LICENSE-MIT $archive_name/README.txt $archive_name/THIRD_PARTY_NOTICES.txt $archive_name/formwork"
[[ $listing == "$expected" ]] || fail "the archive holds '$listing', not '$expected'"
tar -xzf "$archive" -C "$work"
cli_version=$("$work/$archive_name/formwork" --version)
[[ $cli_version == "formwork $version" ]] || fail "the archive's formwork --version prints '$cli_version'"

for file in "$deb" "$appimage" "$archive"; do
    (cd "$out" && sha256sum "$(basename "$file")" >"$(basename "$file").sha256")
done
scripts/sign-update.sh "$deb" "$version"
scripts/sign-update.sh "$appimage" "$version"
echo "==> Done"
for file in "$deb" "$appimage" "$archive"; do
    echo "package: $file ($(du -h "$file" | cut -f1))"
    echo "sha256:  $(cut -d' ' -f1 "$file.sha256")"
done

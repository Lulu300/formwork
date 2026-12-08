#!/usr/bin/env bash
# Builds the Linux installers, both unsigned, x86_64: a .deb with the app and the CLI at
# /usr/bin/formwork, beside the app, which runs it to draw diagrams (V4-D9), and a .tar.gz
# with the CLI alone. Both ship THIRD_PARTY_NOTICES.txt, the licences of the third-party
# code inside: in /usr/share/doc/formwork/, and beside the CLI. The binaries name no folder
# of the build machine (package-paths.sh). The script then checks what it wrote. The .deb
# is also signed for the app's updater (sign-update.sh): on Linux the app only links to the
# release page, but the update file lists each platform with its signature.
# Build on the oldest release to support (CI uses Ubuntu 22.04): the binaries need its glibc
# or newer.
#
# Usage: scripts/package-linux.sh
# Builds the `release` profile; FORMWORK_DIST=1 builds `dist` (full LTO), for a final release.
# Needs: Rust, Node and npm, the Tauri build dependencies (WebKitGTK 4.1, GTK 3, librsvg,
# patchelf), dpkg-deb and tar. Installs nothing but the app's npm packages.
# Writes: target/package/formwork_<version>_amd64.deb, formwork-<version>-linux-x64.tar.gz
# and their .sha256 files, and the .deb's .sig file.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"

fail() {
    echo "error: $*" >&2
    exit 1
}

[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || fail "this script builds the x86_64 Linux packages"
for tool in cargo npm dpkg-deb tar sha256sum; do
    command -v "$tool" >/dev/null || fail "$tool not found in PATH"
done

# The workspace version, e.g. `path+file:///…/crates/cli#formwork@1.0.0` → 1.0.0.
version=$(cargo pkgid -p formwork | sed 's/.*@//')
out="$root/target/package"
deb="$out/formwork_${version}_amd64.deb"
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

echo "==> Building the CLI $version"
# `--locked` fails on an outdated Cargo.lock, which the whole workspace shares. The deb
# bundle takes this binary from the profile's folder (`deb_files` below).
cargo build --profile "$profile" --locked -p formwork

echo "==> Building the app $version"
# The notices go into the .deb beside the files tauri.conf.json names.
deb_files=$(printf '{"bundle":{"linux":{"deb":{"files":{"/%s":"../../THIRD_PARTY_NOTICES.txt","/usr/bin/formwork":"../../target/%s/formwork"}}}}}' \
    "$installed_notices" "$profile")
(cd app && npm ci && npm run tauri build -- --bundles deb --config "$deb_files" -- --profile "$profile")

built=("$root/target/$profile"/bundle/deb/*.deb)
[[ ${#built[@]} -eq 1 && -f ${built[0]} ]] || fail "expected one .deb in target/$profile/bundle/deb"
rm -rf "$out"
mkdir -p "$out"
cp "${built[0]}" "$deb"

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
# The CLI beside the app, where the app looks for it, answers as the diagram helper of
# this version: its header only, for a request with no diagram.
header=$(printf '{"protocol":1,"version":"%s","diagrams":[]}' "$version" |
    "$extracted/usr/bin/formwork" render-diagrams | head -n 1)
[[ $header == "{\"protocol\":1,\"version\":\"$version\"}" ]] ||
    fail "the app's diagram helper answers '$header'"

echo "==> Checking the archive"
listing=$(tar -tzf "$archive" | sort | xargs)
expected="$archive_name/ $archive_name/LICENSE-APACHE $archive_name/LICENSE-MIT $archive_name/README.txt $archive_name/THIRD_PARTY_NOTICES.txt $archive_name/formwork"
[[ $listing == "$expected" ]] || fail "the archive holds '$listing', not '$expected'"
tar -xzf "$archive" -C "$work"
cli_version=$("$work/$archive_name/formwork" --version)
[[ $cli_version == "formwork $version" ]] || fail "the archive's formwork --version prints '$cli_version'"

for file in "$deb" "$archive"; do
    (cd "$out" && sha256sum "$(basename "$file")" >"$(basename "$file").sha256")
done
scripts/sign-update.sh "$deb" "$version"
echo "==> Done"
for file in "$deb" "$archive"; do
    echo "package: $file ($(du -h "$file" | cut -f1))"
    echo "sha256:  $(cut -d' ' -f1 "$file.sha256")"
done

#!/usr/bin/env bash
# Builds the macOS installer: one unsigned package, universal (Apple Silicon and Intel),
# for macOS 11 or later, that installs /Applications/Formwork.app with the `formwork` CLI
# inside it, at Contents/MacOS/formwork, where the app finds it to draw diagrams (V4-D9).
# A postinstall script links /usr/local/bin/formwork to that CLI: one copy of each
# program. Both are signed ad hoc with the hardened runtime, since Apple Silicon refuses
# to run unsigned code. The app's resources hold THIRD_PARTY_NOTICES.txt, the licences of
# the third-party code inside. The binaries name no folder of the build machine
# (package-paths.sh). The script then checks the package it wrote. The same Formwork.app,
# CLI inside, also goes into the archive the app's updater installs, signed for the updater
# (sign-update.sh).
#
# Usage: scripts/package-macos.sh
# Builds the `release` profile; FORMWORK_DIST=1 builds `dist` (full LTO), for a final release.
# Needs: the Xcode command line tools, rustup with the aarch64-apple-darwin and
# x86_64-apple-darwin targets, Node and npm. Installs nothing but the app's npm packages.
# Writes: target/package/Formwork-<version>-macos-universal.pkg and its .sha256 file, and
# Formwork-<version>-macos-universal.app.tar.gz (the update) with its .sig file.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
cd "$root"

identifier=io.github.lulu300.formwork
targets=(aarch64-apple-darwin x86_64-apple-darwin)
# Where the CLI is installed, and the link on PATH to it.
installed_cli=/Applications/Formwork.app/Contents/MacOS/formwork
# Where the third-party notices are installed.
installed_notices=/Applications/Formwork.app/Contents/Resources/THIRD_PARTY_NOTICES.txt
cli_link=/usr/local/bin/formwork
export MACOSX_DEPLOYMENT_TARGET=11.0
profile=release
[[ -z ${FORMWORK_DIST:-} ]] || profile=dist

fail() {
    echo "error: $*" >&2
    exit 1
}

[[ $(uname) == Darwin ]] || fail "this script builds the macOS package"
for tool in rustup cargo npm lipo codesign pkgbuild pkgutil lsbom mkbom plutil; do
    command -v "$tool" >/dev/null || fail "$tool not found in PATH"
done
installed=$(rustup target list --installed)
for target in "${targets[@]}"; do
    grep -qx "$target" <<<"$installed" ||
        fail "the Rust target $target is missing; add it with: rustup target add $target"
done

# The workspace version, e.g. `path+file:///…/crates/cli#formwork@1.0.0` → 1.0.0.
version=$(cargo pkgid -p formwork | sed 's/.*@//')
out="$root/target/package"
pkg="$out/Formwork-$version-macos-universal.pkg"
update="$out/Formwork-$version-macos-universal.app.tar.gz"
app="$root/target/universal-apple-darwin/$profile/bundle/macos/Formwork.app"
notices="$root/THIRD_PARTY_NOTICES.txt"
[[ -f $notices ]] || fail "$notices is missing; write it with: node scripts/notices.mjs"
work=$(mktemp -d -t formwork-XXXX)
trap 'rm -rf "$work"' EXIT

source "$root/scripts/package-paths.sh"
remap_build_paths "${targets[@]}"

echo "==> Building the app $version"
# `tauri build --target universal-apple-darwin` runs one `cargo build` for each architecture,
# one after the other, and each ends in a long link that uses one core (full LTO, one
# codegen unit). The same call with both `--target` flags builds them at once, Cargo's job
# server sharing the cores. It is the call Tauri makes (`--bins` and the `custom-protocol`
# feature, in the app's folder) with the same environment, so that Tauri's universal build
# below finds both binaries fresh and builds nothing. Any other set of packages or features
# is another build, which Tauri would repeat.
# The notices go into Contents/Resources, inside the bundle's seal. The front end is built
# here, once: if `tauri build` rebuilt it, the new files would make Cargo compile the app
# again, so Tauri's own build step is turned off.
config='{"build":{"beforeBuildCommand":""},"bundle":{"resources":{"../../THIRD_PARTY_NOTICES.txt":"THIRD_PARTY_NOTICES.txt"}}}'
# The updater's settings, as `tauri build` hands them to the plugin's build script.
updater=$(node -p 'JSON.stringify(require("./app/src-tauri/tauri.conf.json").plugins.updater)')
(cd app && npm ci && npm run build)
target_flags=()
for target in "${targets[@]}"; do
    target_flags+=(--target "$target")
done
# `--locked` fails on an outdated Cargo.lock, which the whole workspace shares.
(cd app/src-tauri && TAURI_CONFIG=$config TAURI_UPDATER_PLUGIN_CONFIG=$updater \
    cargo build --profile "$profile" --locked --bins --features tauri/custom-protocol "${target_flags[@]}")

echo "==> Building the CLI $version"
cargo build --profile "$profile" --locked -p formwork "${target_flags[@]}"

echo "==> Bundling the app $version"
(cd app && npm run tauri build -- --target universal-apple-darwin --bundles app --config "$config" \
    -- --profile "$profile") 2>&1 | tee "$work/tauri.log"
# A mismatch between the two builds would make Tauri compile the app again, slowly and
# silently: say so.
! grep -q 'Compiling formwork-app' "$work/tauri.log" ||
    echo "warning: tauri build compiled the app again; the build above differs from its call" >&2

echo "==> Staging the payload"
stage="$work/root"
mkdir -p "$stage/Applications"
ditto "$app" "$stage/Applications/Formwork.app"
cli="$stage$installed_cli"
slices=()
for target in "${targets[@]}"; do
    slices+=("$root/target/$target/$profile/formwork")
done
lipo -create -output "$cli" "${slices[@]}"
# The CLI first, then the bundle again, whose seal now covers the CLI as nested code.
# Both keep the hardened runtime Tauri gives the app; the app has no entitlements.
codesign --force --options runtime --identifier "$identifier.cli" --sign - "$cli"
codesign --force --options runtime --sign - "$stage/Applications/Formwork.app"
# The payload records each mode, and Installer writes the files as root: everyone must
# read them, whatever the umask of the build (the CI runner uses 077).
chmod -R u=rwX,go=rX "$stage"

echo "==> Building the package"
# The link on PATH is made after the install, never carried in the payload: Installer
# would not reliably replace the regular file that 3.0.x installed there with a link.
scripts="$work/scripts"
mkdir -p "$scripts"
# `$3` is the target volume (`/` for the running system): the link goes on that volume.
link_command="mkdir -p \"\$3$(dirname "$cli_link")\" && ln -sfn $installed_cli \"\$3$cli_link\""
printf '#!/bin/sh\n# Links the formwork command to the CLI inside the app.\n%s\n' "$link_command" \
    >"$scripts/postinstall"
chmod 755 "$scripts/postinstall"
# Installer must write the app to /Applications, never "relocate" it to another copy
# of the bundle it finds elsewhere on the disk.
component="$work/component.plist"
pkgbuild --quiet --analyze --root "$stage" "$component"
i=0
while plutil -extract "$i" xml1 -o - "$component" >/dev/null 2>&1; do
    plutil -replace "$i.BundleIsRelocatable" -bool false "$component"
    i=$((i + 1))
done
rm -rf "$out"
mkdir -p "$out"
pkgbuild --quiet --root "$stage" --component-plist "$component" --scripts "$scripts" \
    --identifier "$identifier" --version "$version" --install-location / "$work/component.pkg"

# macOS tags the files a downloaded app's processes write with the `com.apple.provenance`
# attribute, which no process may remove. pkgbuild packs it as AppleDouble `._<name>`
# files next to the staged items (and prints "write: Permission denied"), which
# Installer would write to disk: drop them from the payload and its bill of materials.
flat="$work/flat"
pkgutil --expand "$work/component.pkg" "$flat"
tar -cf - --format odc --exclude '._*' @"$flat/Payload" | gzip -9 >"$work/Payload"
mv "$work/Payload" "$flat/Payload"
lsbom "$flat/Bom" | grep -v '/\._' >"$work/bom.txt"
mkbom -i "$work/bom.txt" "$flat/Bom"
sed -i '' "s/numberOfFiles=\"[0-9]*\"/numberOfFiles=\"$(wc -l <"$work/bom.txt" | xargs)\"/" \
    "$flat/PackageInfo"
pkgutil --flatten "$flat" "$pkg"

echo "==> Checking the package"
# Only the app bundle and the folder above it.
payload_files=$(pkgutil --payload-files "$pkg")
unexpected=$(grep -vxE '\.|\./Applications|\./Applications/Formwork\.app(/.*)?' <<<"$payload_files" ||
    true)
[[ -z $unexpected ]] || fail "unexpected files in the payload:"$'\n'"$unexpected"
for path in ./Applications/Formwork.app ".$installed_cli" ".$installed_notices"; do
    grep -qx "$path" <<<"$payload_files" || fail "$path is missing from the payload"
done
# Installed files belong to root, so other users need read access (and search on folders).
unreadable=$(lsbom -p Mf "$flat/Bom" | grep -vE '^(d|-)r..r..r' || true)
[[ -z $unreadable ]] || fail "payload entries other users cannot read:"$'\n'"$unreadable"

expanded="$work/expanded"
pkgutil --expand-full "$pkg" "$expanded"
payload_app="$expanded/Payload/Applications/Formwork.app"
payload_cli="$expanded/Payload$installed_cli"
postinstall="$expanded/Scripts/postinstall"
plist="$payload_app/Contents/Info.plist"
app_binary="$payload_app/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$plist")"

cmp -s "$notices" "$expanded/Payload$installed_notices" ||
    fail "$installed_notices differs from THIRD_PARTY_NOTICES.txt"

# One copy of the CLI: the bundle's, which the postinstall script links /usr/local/bin to.
[[ -x $postinstall ]] || fail "the package has no postinstall script"
grep -qxF "$link_command" "$postinstall" || fail "the postinstall script does not link $cli_link"
[[ -f $payload_cli && ! -L $payload_cli ]] || fail "$installed_cli is missing from the app bundle"
# Only the CLI links the diagram renderer (V4-D9), whose strings name merman.
grep -q merman "$payload_cli" || fail "the CLI does not contain the diagram renderer"
! grep -q merman "$app_binary" || fail "the app binary contains the diagram renderer"
check_build_paths "$payload_cli"
check_build_paths "$app_binary"

# Prints the value of a key of the app's Info.plist.
info() { plutil -extract "$1" raw "$plist"; }
[[ $(info CFBundleShortVersionString) == "$version" ]] ||
    fail "the app version is $(info CFBundleShortVersionString), not $version"
[[ $(info LSMinimumSystemVersion) == "$MACOSX_DEPLOYMENT_TARGET" ]] ||
    fail "the app minimum system version is $(info LSMinimumSystemVersion), not $MACOSX_DEPLOYMENT_TARGET"

for binary in "$payload_cli" "$app_binary"; do
    archs=$(lipo -archs "$binary")
    [[ $(tr ' ' '\n' <<<"$archs" | sort | xargs) == "arm64 x86_64" ]] ||
        fail "$(basename "$binary") has the architectures '$archs', not 'x86_64 arm64'"
done
codesign --verify --strict "$payload_cli"
codesign --verify --deep --strict "$payload_app"
# The signature details, read whole first: `grep -q` would cut the pipe short.
signature() { codesign -dv "$1" 2>&1; }
for code in "$payload_cli" "$payload_app"; do
    grep -q '^CodeDirectory .*flags=.*runtime' <<<"$(signature "$code")" ||
        fail "$(basename "$code") is not signed with the hardened runtime"
done
grep -qx "Identifier=$identifier.cli" <<<"$(signature "$payload_cli")" ||
    fail "the CLI is not signed as $identifier.cli"

# Rosetta may be missing: this runs the native slice only.
cli_version=$("$payload_cli" --version)
[[ $cli_version == "formwork $version" ]] || fail "formwork --version prints '$cli_version'"
# The CLI beside the app's executable, where the app looks for it, answers as the
# diagram helper of this version: its header only, for a request with no diagram.
header=$(printf '{"protocol":1,"version":"%s","diagrams":[]}' "$version" |
    "$(dirname "$app_binary")/formwork" render-diagrams | head -n 1)
[[ $header == "{\"protocol\":1,\"version\":\"$version\"}" ]] ||
    fail "the app's diagram helper answers '$header'"

(cd "$out" && shasum -a 256 "$(basename "$pkg")" >"$(basename "$pkg").sha256")

echo "==> Building the update"
# The updater replaces the whole bundle with the archive's Formwork.app, its first folder.
# No AppleDouble files or extended attributes: only the bundle as the package installs it.
COPYFILE_DISABLE=1 tar -czf "$update" --no-mac-metadata -C "$stage/Applications" Formwork.app
unexpected=$(tar -tzf "$update" | grep -vE '^Formwork\.app(/.*)?$' || true)
[[ -z $unexpected ]] || fail "unexpected files in the update:"$'\n'"$unexpected"
unpacked="$work/update"
mkdir "$unpacked"
tar -xzf "$update" -C "$unpacked"
codesign --verify --deep --strict "$unpacked/Formwork.app"
cmp -s "$cli" "$unpacked/Formwork.app/Contents/MacOS/formwork" || fail "the update's CLI differs from the package's"
scripts/sign-update.sh "$update" "$version"

echo "==> Done"
echo "package: $pkg ($(du -h "$pkg" | cut -f1 | xargs))"
echo "update:  $update ($(du -h "$update" | cut -f1 | xargs))"
echo "sha256:  $(cut -d' ' -f1 "$pkg.sha256")"

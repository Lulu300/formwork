#!/usr/bin/env bash
# Builds the macOS installer: one unsigned package, universal (Apple Silicon and Intel),
# for macOS 11 or later, that installs /Applications/Formwork.app and the `formwork` CLI
# at /usr/local/bin/formwork. Both are signed ad hoc, since Apple Silicon refuses to run
# unsigned code. The script then checks the package it wrote.
#
# Usage: scripts/package-macos.sh
# Needs: the Xcode command line tools, rustup with the aarch64-apple-darwin and
# x86_64-apple-darwin targets, Node and npm. Installs nothing but the app's npm packages.
# Writes: target/package/Formwork-<version>-macos-universal.pkg and its .sha256 file.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

identifier=io.github.lulu300.formwork
targets=(aarch64-apple-darwin x86_64-apple-darwin)
export MACOSX_DEPLOYMENT_TARGET=11.0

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
app="$root/target/universal-apple-darwin/release/bundle/macos/Formwork.app"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

echo "==> Building the CLI $version"
# `--locked` fails on an outdated Cargo.lock, which the whole workspace shares.
for target in "${targets[@]}"; do
    cargo build --release --locked -p formwork --target "$target"
done

echo "==> Building the app $version"
(cd app && npm ci && npm run tauri build -- --target universal-apple-darwin --bundles app)

echo "==> Staging the payload"
stage="$work/root"
mkdir -p "$stage/Applications" "$stage/usr/local/bin"
ditto "$app" "$stage/Applications/Formwork.app"
cli="$stage/usr/local/bin/formwork"
slices=()
for target in "${targets[@]}"; do
    slices+=("$root/target/$target/release/formwork")
done
lipo -create -output "$cli" "${slices[@]}"
codesign --force --sign - "$cli"
# The payload records each mode, and Installer writes the files as root: everyone must
# read them, whatever the umask of the build (the CI runner uses 077).
chmod -R u=rwX,go=rX "$stage"

echo "==> Building the package"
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
pkgbuild --quiet --root "$stage" --component-plist "$component" --identifier "$identifier" \
    --version "$version" --install-location / "$work/component.pkg"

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
# Only the two installed paths, the folders above them and the app bundle's contents.
unexpected=$(pkgutil --payload-files "$pkg" | grep -vxE \
    '\.|\./Applications|\./Applications/Formwork\.app(/.*)?|\./usr|\./usr/local|\./usr/local/bin|\./usr/local/bin/formwork' ||
    true)
[[ -z $unexpected ]] || fail "unexpected files in the payload:"$'\n'"$unexpected"
for path in ./Applications/Formwork.app ./usr/local/bin/formwork; do
    pkgutil --payload-files "$pkg" | grep -qx "$path" || fail "$path is missing from the payload"
done
# Installed files belong to root, so other users need read access (and search on folders).
unreadable=$(lsbom -p Mf "$flat/Bom" | grep -vE '^(d|-)r..r..r' || true)
[[ -z $unreadable ]] || fail "payload entries other users cannot read:"$'\n'"$unreadable"

expanded="$work/expanded"
pkgutil --expand-full "$pkg" "$expanded"
payload_app="$expanded/Payload/Applications/Formwork.app"
payload_cli="$expanded/Payload/usr/local/bin/formwork"
plist="$payload_app/Contents/Info.plist"
app_binary="$payload_app/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$plist")"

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

# Rosetta may be missing: this runs the native slice only.
cli_version=$("$payload_cli" --version)
[[ $cli_version == "formwork $version" ]] || fail "formwork --version prints '$cli_version'"

(cd "$out" && shasum -a 256 "$(basename "$pkg")" >"$(basename "$pkg").sha256")
echo "==> Done"
echo "package: $pkg ($(du -h "$pkg" | cut -f1 | xargs))"
echo "sha256:  $(cut -d' ' -f1 "$pkg.sha256")"

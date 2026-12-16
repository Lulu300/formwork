#!/usr/bin/env bash
# Checks a release folder offline before anything is published (docs/RELEASE.md, "Check the
# update files"). The folder must hold exactly the files the package rules name for this
# version (`release_names` in package-paths.sh): the five packages and their .sha256 files,
# the macOS app archive, the four .sig files and latest.json, 16 files. Each .sha256 must
# match its package. Each .sig must verify against `plugins.updater.pubkey` of
# app/src-tauri/tauri.conf.json, with a trusted comment that names this version. latest.json
# must name this version and its CHANGELOG entry, and map each of the six platforms to the
# URL and the signature of its file, and nothing else.
#
# With <evidence>, it also checks the record of the tests and installs of the release
# source: each required run and each package install passed, on that same commit, and each
# install names the SHA-256 of the package in the folder. The commit that is published (the
# tag v<version> when it exists, else HEAD) must be the release source or add to it only
# the dated CHANGELOG.md. Without <evidence> it checks the folder only: the release is then
# not ready to publish. It never installs, uploads or calls the network.
#
# Usage: scripts/release-preflight.sh <version> <folder> [<evidence>]
#   <folder>    the files scripts/publish-github-release.sh uploads, and nothing else
#   <evidence>  the JSON record of the release source (docs/RELEASE.md, "Release evidence")
# Needs: Node, which reads the JSON files and checks the signatures, and git with
# <evidence>. Exits 1 when a check fails, after listing every failure.
set -euo pipefail

usage() { sed -n '/^# Usage:/,/^set /p' "$0" | sed '$d; s/^# \{0,1\}//' >&2; exit 2; }
fail() { echo "release-preflight: $*" >&2; exit 1; }
problems=0
problem() { echo "release-preflight: $*" >&2; problems=$((problems + 1)); }

[ $# -eq 2 ] || [ $# -eq 3 ] || usage
version=$1
folder=$2
evidence=${3:-}
root=$(cd "$(dirname "$0")/.." && pwd -P)
download="https://github.com/Lulu300/formwork/releases/download/v$version"

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version must look like 4.6.0, got '$version'"
[ -d "$folder" ] || fail "'$folder' is not a folder"
command -v node > /dev/null || fail "node is not installed"

# shellcheck source=scripts/package-paths.sh
source "$root/scripts/package-paths.sh"
release_names "$version"
work=$(mktemp -d -t formwork-preflight-XXXX)
trap 'rm -rf "$work"' EXIT

# The checks that read JSON or verify signatures. Its arguments: the mode, the version, the
# folder, then for `folder` tauri.conf.json, the CHANGELOG entry, the download URL and
# `update_platforms`, for `evidence` the evidence file; then the packages. It prints one
# problem per line; `evidence` first prints the release source, or an empty line.
read -r -d '' checks << 'JS' || true
const { createHash, createPublicKey, verify } = require("node:crypto");
const { lstatSync, readFileSync } = require("node:fs");
const { join } = require("node:path");

const [mode, version, folder, ...rest] = process.argv.slice(1);
const problem = text => console.log(text);
const isObject = value => value !== null && typeof value === "object" && !Array.isArray(value);
const json = path => {
  try { return JSON.parse(readFileSync(path, "utf8")); } catch { return undefined; }
};
const file = name => join(folder, name);
// The shell already reported the files that are missing or not regular.
const present = name => {
  try { return lstatSync(file(name)).isFile(); } catch { return false; }
};
const sha256 = name => createHash("sha256").update(readFileSync(file(name))).digest("hex");
// The lines of a minisign file that Tauri wrote as base64.
const minisign = text => Buffer.from(String(text ?? ""), "base64").toString().split("\n");
const bytes = line => Buffer.from(line ?? "", "base64");

function checkFolder([conf, notes, download, routeLines, ...packages]) {
  // Each package matches its .sha256 file, written as `shasum -a 256` writes it.
  for (const name of packages) {
    if (!present(name) || !present(name + ".sha256")) continue;
    const line = /^([0-9a-fA-F]{64}) [ *](.+)\n?$/.exec(readFileSync(file(name + ".sha256"), "utf8"));
    if (!line || line[2] !== name) problem(`${name}.sha256 is not one '<sha-256>  ${name}' line`);
    else if (line[1].toLowerCase() !== sha256(name)) problem(`${name} does not match ${name}.sha256`);
  }

  // Each update file has a minisign signature ("ED": Ed25519 over the BLAKE2b-512 of the
  // file) by the app's update key, whose trusted comment ends in `version:<version>`. The key
  // is "Ed", a key ID of 8 bytes and the public key of 32 bytes; a signature "ED", the key
  // ID and 64 bytes, then the trusted comment and its own signature.
  const routes = routeLines.split("\n").map(line => line.split(" "));
  const keyBytes = bytes(minisign(json(conf)?.plugins?.updater?.pubkey)[1]);
  if (keyBytes.length !== 42 || keyBytes.toString("latin1", 0, 2) !== "Ed") {
    problem("plugins.updater.pubkey of app/src-tauri/tauri.conf.json is not a minisign public key");
  } else {
    const key = createPublicKey({
      key: { kty: "OKP", crv: "Ed25519", x: keyBytes.subarray(10).toString("base64url") }, format: "jwk",
    });
    for (const name of new Set(routes.map(([, name]) => name))) {
      if (!present(name) || !present(name + ".sig")) continue;
      const [, signedLine, commentLine = "", globalLine] = minisign(readFileSync(file(name + ".sig"), "utf8"));
      const signed = bytes(signedLine);
      const global = bytes(globalLine);
      if (signed.length !== 74 || signed.toString("latin1", 0, 2) !== "ED" || global.length !== 64 ||
          !commentLine.startsWith("trusted comment: ")) {
        problem(`${name}.sig is not a prehashed minisign signature`);
        continue;
      }
      const comment = commentLine.slice("trusted comment: ".length);
      const signature = signed.subarray(10);
      if (!signed.subarray(2, 10).equals(keyBytes.subarray(2, 10))) {
        problem(`${name}.sig is signed by another key than the app's update key`);
      } else if (!verify(null, createHash("blake2b512").update(readFileSync(file(name))).digest(), key, signature)) {
        problem(`${name}.sig does not verify: the file changed or another key signed it`);
      } else if (!verify(null, Buffer.concat([signature, Buffer.from(comment)]), key, global)) {
        problem(`the trusted comment of ${name}.sig does not verify`);
      } else if (/(?:^|\s)version:(\S*)$/.exec(comment)?.[1] !== version) {
        problem(`${name}.sig is not bound to ${version} (trusted comment: ${comment})`);
      }
    }
  }

  // latest.json: this version, its CHANGELOG entry, and the six platforms routed to their
  // files, as write-latest-json.sh writes them.
  if (!present("latest.json")) return;
  const latest = json(file("latest.json"));
  if (!isObject(latest) || !isObject(latest.platforms)) {
    problem("latest.json is not a JSON object with platforms");
    return;
  }
  if (latest.version !== version) problem(`latest.json names version ${latest.version}, not ${version}`);
  if (!notes || latest.notes !== notes) problem(`the notes of latest.json are not the CHANGELOG entry of ${version}`);
  if (!/^\d{4}-\d{2}-\d{2}T[\d:]{8}Z$/.test(String(latest.pub_date))) problem("latest.json has no pub_date");
  const listed = JSON.stringify(Object.keys(latest.platforms).sort());
  const expected = JSON.stringify(routes.map(([platform]) => platform).sort());
  if (listed !== expected) problem(`latest.json lists the platforms ${listed}, not ${expected}`);
  for (const [platform, name] of routes) {
    const entry = isObject(latest.platforms[platform]) ? latest.platforms[platform] : {};
    const url = `${download}/${name}`;
    if (entry.url !== url) problem(`latest.json routes ${platform} to ${JSON.stringify(entry.url)}, not ${url}`);
    if (present(name + ".sig") && entry.signature !== readFileSync(file(name + ".sig"), "utf8").replace(/\n$/, "")) {
      problem(`the ${platform} signature of latest.json is not that of its file`);
    }
  }
}

function checkEvidence([path, ...packages]) {
  const evidence = json(path);
  if (!isObject(evidence)) {
    console.log("");
    problem(`${path} is not a JSON object`);
    return;
  }
  const release = /^[0-9a-f]{40}$/.test(evidence.source) ? evidence.source : "";
  console.log(release);
  if (!release) problem("the evidence names no full commit as its source");
  if (evidence.version !== version) problem(`the evidence is for version ${evidence.version}, not ${version}`);
  // Each record passed on the release source, with a reference to its report.
  const record = (group, name) => {
    const entry = isObject(evidence[group]) && isObject(evidence[group][name]) ? evidence[group][name] : {};
    const label = `${group} ${JSON.stringify(name)}`;
    if (entry.status !== "pass") problem(`${label} is ${entry.status ?? "absent"}, not pass`);
    else if (entry.source !== release) problem(`${label} ran on another commit than the release source`);
    else if (typeof entry.report !== "string" || !entry.report) problem(`${label} names no report`);
    else return entry;
  };
  // The CI runs of RELEASE.md §2 on the three systems, the three package runs of §4 and the
  // Word check of §3 on macOS and Windows.
  for (const run of ["ci-linux", "ci-macos", "ci-windows", "package-macos", "package-windows", "package-linux",
    "word-macos", "word-windows"]) record("tests", run);
  // A clean install of each package (§5), with the SHA-256 of the file installed: an uploaded
  // or packaged file proves no install.
  for (const name of packages) {
    const install = record("installs", name);
    if (install && install.sha256 !== sha256(name)) {
      problem(`the install of ${name} was of another file than the one in the folder`);
    }
  }
}

(mode === "folder" ? checkFolder : checkEvidence)(rest);
JS
# Runs the checks above with the arguments given, their output in $work/checks.
run_checks() { node -e "$checks" "$@" > "$work/checks" || echo "the checks stopped with an error" >> "$work/checks"; }
# Whether the list $1, one name per line, holds the name $2.
listed() { [[ $'\n'$1 == *$'\n'"$2"$'\n'* ]]; }

# 1. Exactly the files of the package rules: nothing missing, nothing else.
expected=$(
    for file in "${release_packages[@]}"; do printf '%s\n%s.sha256\n' "$file" "$file"; done
    for file in "${update_files[@]}"; do printf '%s\n%s.sig\n' "$file" "$file"; done
    echo latest.json
)
expected=$(sort -u <<< "$expected")$'\n'
present=""
count=0
while IFS= read -r -d '' path; do
    name=${path##*/}
    if ! listed "$expected" "$name"; then
        problem "unexpected file '$name' in $folder"
    elif [ -L "$path" ] || [ ! -f "$path" ]; then
        problem "'$name' is not a regular file"
    else
        present+="$name"$'\n'
        count=$((count + 1))
    fi
done < <(find "$folder" -mindepth 1 -maxdepth 1 -print0)
while IFS= read -r name; do
    listed "$present" "$name" || [ -e "$folder/$name" ] || [ -L "$folder/$name" ] ||
        problem "$name is missing from $folder"
done <<< "${expected%$'\n'}"

# 2. The checksums, the signatures and latest.json.
notes=$(awk -v v="$version" -f "$root/scripts/changelog-entry.awk" "$root/CHANGELOG.md")
run_checks folder "$version" "$folder" "$root/app/src-tauri/tauri.conf.json" "$notes" "$download" \
    "$update_platforms" "${release_packages[@]}"
while IFS= read -r line; do problem "$line"; done < "$work/checks"

[ "$problems" -eq 0 ] || fail "$problems problems in $folder: do not publish it"
echo "Release folder OK: $count files of Formwork $version, checksums, signatures and latest.json."
if [ -z "$evidence" ]; then
    echo "No evidence given: the folder alone was checked. Do not publish yet."
    exit 0
fi

# 3. The evidence: every required run and install passed, on the release source.
[ -f "$evidence" ] || fail "'$evidence' is not a file"
run_checks evidence "$version" "$folder" "$evidence" "${release_packages[@]}"
{
    IFS= read -r release || true
    while IFS= read -r line; do problem "$line"; done
} < "$work/checks"
[ -n "$release" ] || fail "$problems problems in the evidence: do not publish"
git -C "$root" cat-file -e "$release^{commit}" 2> /dev/null || fail "the release source $release is not in this checkout"

# The release source has this version, and the published commit adds only the date of the
# CHANGELOG entry (RELEASE.md §6).
cargo_version=$(git -C "$root" show "$release:Cargo.toml" | awk '/^\[/ { on = ($0 == "[workspace.package]") }
    on && /^version *=/ { gsub(/[" ]/, ""); sub(/^version=/, ""); print; exit }')
[ "$cargo_version" = "$version" ] || problem "the release source has version $cargo_version, not $version"
published=$(git -C "$root" rev-parse -q --verify "refs/tags/v$version^{commit}" || git -C "$root" rev-parse HEAD)
if ! git -C "$root" merge-base --is-ancestor "$release" "$published"; then
    problem "the published commit $published does not descend from the release source"
else
    changed=$(git -C "$root" diff --name-only "$release" "$published" | grep -vx CHANGELOG.md || true)
    [ -z "$changed" ] ||
        problem "the published commit changes more than CHANGELOG.md since the release source: $(xargs <<< "$changed")"
fi

[ "$problems" -eq 0 ] || fail "$problems problems in the evidence: do not publish"
echo "Evidence OK: the tests and installs of $release passed. Ready to publish."

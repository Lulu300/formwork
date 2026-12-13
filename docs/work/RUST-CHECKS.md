# Rust checks

Run from the repository root with the pinned Rust 1.100.1 toolchain. Cargo warns about missing public documentation. Clippy warns about `dbg!`, `todo!`, `unimplemented!`, allowances without a `reason` and unsafe blocks without a `SAFETY` comment. Strict Clippy treats these warnings as errors. Keep `unwrap_used` advisory.

## Release baseline

The WP-158 macOS probe at `b2799bf9` also applies to `04165910`, which changed only the brief and status. Count each primary file and line once per lint.

```sh
cargo clippy --locked --workspace --all-targets --message-format=short -- \
  -W missing_docs -W clippy::dbg_macro -W clippy::todo -W clippy::unimplemented \
  -W clippy::allow_attributes_without_reason -W clippy::undocumented_unsafe_blocks
```

| Lint | Locations | Findings |
| --- | ---: | --- |
| `missing_docs` | 8 | Seven DOCX fields on six lines, the desktop entry point and the app build script |
| `allow_attributes_without_reason` | 6 | CLI and PDF tests, math, Mermaid and two desktop attributes |
| `undocumented_unsafe_blocks` | 5 | WebKit and Objective-C calls in the macOS webview |
| `dbg_macro`, `todo`, `unimplemented` | 0 each | No occurrences |

The PDF workspace also has two allowances active only outside macOS and outside test builds. Both now explain why fixed folders are specific to Word on macOS and tests. The Mac sweep cannot validate Windows COM, window callbacks or WebView2. The coordinator must run Windows lint on the merged Rust changes, record any platform findings and obtain a clean result before wave 3.

## Check manifest parity

Cargo rejects local overrides of inherited lints. Six members inherit the workspace policy. The seven members listed in `banned` mirror it and keep `unsafe_code = "forbid"` for every target, including tests and examples. Run this comparison with Python 3.11 or later after changing lint settings.

```sh
python3 -c '
import json, subprocess, tomllib
from pathlib import Path

def read(path):
    return tomllib.loads(Path(path).read_text(encoding="utf-8"))

meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]))
policy = read("Cargo.toml")["workspace"]["lints"]
strict = policy | {"rust": policy["rust"] | {"unsafe_code": "forbid"}}
banned = {"fonts", "html-fonts", "html-writer", "math", "mermaid", "typst-engine", "typst-writer"}
members = {p["id"]: Path(p["manifest_path"]) for p in meta["packages"]}
for member in meta["workspace_members"]:
    path = members[member]
    actual = read(path).get("lints")
    expected = strict if path.parent.name in banned else {"workspace": True}
    if actual != expected:
        raise SystemExit(f"Lint drift in {path}")
print(f"Verified {len(members)} manifests")
'
```

The check verified all 13 manifests. To reproduce a failure without editing a manifest, insert these two lines immediately after the `actual` assignment in the command above. It must exit 1 naming `crates/math/Cargo.toml`. Rerun the original command to verify parity again.

```python
    if path.parent.name == "math":
        actual["clippy"].pop("todo")
```

## Exercise each rule

This disposable package takes its policy from the root manifest. On macOS each case exited 101 with exactly its intended lint under `-D warnings`. Check the diagnostic for each failure. The final clean source must pass.

```sh
(
  set -eu
  fixture=$(mktemp -d -t formwork-lints-XXXX)
  trap 'python3 -c "import shutil,sys; shutil.rmtree(sys.argv[1])" "$fixture"' EXIT
  mkdir "$fixture/src"
  {
    printf '%s\n' '[package]' 'name = "formwork-lint-probe"' 'edition = "2024"' \
      'version = "0.1.0"' '[lints]' 'workspace = true' '[workspace]'
    awk '/^\[/{copy_section = /^\[workspace\.lints\./} copy_section' Cargo.toml
  } > "$fixture/Cargo.toml"
  source_file="$fixture/src/lib.rs"
  printf '%s\n' '//! Probe.' > "$source_file"
  cargo generate-lockfile --offline --manifest-path "$fixture/Cargo.toml"
  check_fixture() {
    cargo clippy --offline --locked --manifest-path "$fixture/Cargo.toml" \
      --target-dir "$PWD/target" -- -D warnings
  }
  expect_failure() {
    printf '%s\n' '//! Probe.' "$@" > "$source_file"
    if check_fixture; then echo "Unexpected pass"; exit 1; fi
  }
  expect_failure 'pub fn undocumented() {}'
  expect_failure '/// Probe.' 'pub fn probe() { dbg!(1); }'
  expect_failure '/// Probe.' 'pub fn probe() { todo!() }'
  expect_failure '/// Probe.' 'pub fn probe() { unimplemented!() }'
  expect_failure '/// Probe.' '#[allow(unused_variables)]' 'pub fn probe() { let unused = 0; }'
  expect_failure '/// Probe.' 'pub fn probe() { let _ = unsafe { std::ptr::read(&1) }; }'
  printf '%s\n' '//! Probe.' '/// Probe.' 'pub fn probe() {}' > "$source_file"
  check_fixture
)
```

## Verify the build

Prepare the front end before checking the native app. Run the default members, CLI and app separately because a workspace build can unify dependency features. On macOS all three strict Clippy runs passed. The metadata comparison against the base preserved 12 integration test targets, including the isolated `store` and `libreoffice` binaries.

```sh
node --test scripts/fw/*.test.mjs
(cd app && npm ci && npm run check && npm test && npm run build)
cargo fmt --all -- --check
cargo metadata --locked --no-deps --format-version 1
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked -p formwork
cargo test --locked
cargo clippy --locked -p formwork-app --all-targets -- -D warnings
cargo test --locked -p formwork-app
```

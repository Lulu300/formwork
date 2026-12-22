# CI runs and machines

## CI runs

- [Checks](checks.md#ci) lists the workflows, what each one covers and what a change runs. Tags and pushes to other branches start no automatic jobs. A new push to a pull request cancels its run. Pushes to `main` or a release branch queue instead.
- The push of a merge runs no suite when its pull request passed on the same tree: the checks of that commit are then those of the pull request. Dispatch the workflows when a release needs runs of the commit itself.
- For a branch without a pull request, dispatch `ci.yml` with `jobs=linux`. Use `jobs=tests` on Windows and macOS where needed. Reserve `linux.yml` for packaging.
- One heavy job at a time on the home server, which hosts the Linux runner and the Windows VM. Forgejo reads `concurrency` at the workflow level only (a job-level block is ignored), so the manual runs of `ci.yml`, `linux.yml` and `windows.yml` and the nightly run of `ci.yml` share the workflow-level group `formwork-home-server`, with `cancel-in-progress: false`: they queue behind each other, across files. Push and pull-request runs use a group per branch, and start Windows after their Linux jobs. One overlap is left: a push or pull-request run can still run beside a manual run or the run of another branch. `macos.yml` is manual only and in no shared group, so the Mac jobs never wait behind the home server.

## CI machines

### Linux image

The Linux jobs run in `${REGISTRY_HOST}/lulu300/formwork-ci:<rust version>-<n>-<ubuntu version>`, where `REGISTRY_HOST` is the repository Actions variable that holds the registry host (`vars.REGISTRY_HOST` in the workflows), built from `ci/Dockerfile` (the pinned Rust with rustfmt and clippy, Rust 1.95 for the `msrv` job, Node, the Tauri build dependencies, LibreOffice, Poppler, the XML tools and the ECMA-376 schemas, ShellCheck, actionlint, cargo-deny, cargo-about and cargo-shear). `ci-image.yml` builds and pushes two tags from it: `-22.04` for the installers of `linux.yml` and the `app` job of `ci.yml` (22.04 is the oldest release the installers support) and `-24.04` for the jobs of `ci.yml`, whose LibreOffice 24.2 is the one the checks were written against (LibreOffice 7.3 of 22.04 cannot load the `marks-output.docx` fixture). When the Rust of `rust-toolchain.toml` or `ci/Dockerfile` changes, dispatch `ci-image.yml` with the next build number, then name the new tags in `container:` of `ci.yml` (both) and `linux.yml` (`-22.04`), and in each `prefix-key` of `ci.yml`. Everything the image downloads outside apt and rustup is pinned in `ci/Dockerfile` with its SHA-256 (Node: `SHASUMS256.txt` of the release).

### Rust cache (Linux)

The `linux` and `app` jobs of `ci.yml` restore the crates registry and the compiled dependencies with `Swatinem/rust-cache`, pinned to a commit. Our own crates and test binaries are never in it. The key holds the image tag, the job, the toolchains, the `CARGO_*` variables, `Cargo.lock` and the crates' manifests.

- **Who writes.** Only a successful full run on `main` whose key has no entry yet: in practice the nightly run, since a merge skips the suites. To fill it sooner, start `ci.yml` on `main` with `jobs=linux`. What a pull request writes stays in its own scope.
- **Changed dependencies.** The job starts from the last cache of the same image and toolchain, and Cargo rebuilds what changed. The action first drops what was compiled over a week ago, so an old cache saves only the downloads. A new image or toolchain starts from nothing. A missing entry or a failed download means a normal build.
- **Changed `[profile]` or feature in the root `Cargo.toml`.** Results stay right, but the key does not change, so every run rebuilds those crates. Add a suffix to `prefix-key` in both jobs and in its test. Do the same when a damaged entry makes a build fail (`E0786`).
- **Size.** About 2.8 GB for both jobs. The runner has no size limit: it deletes an entry after 7 days without use, or 30 days after its creation. Daily dependency changes would take about 22 GB.

### sccache (Mac and Windows)

The macOS and Windows jobs set `RUSTC_WRAPPER=sccache` when `sccache` is on the runner's `PATH`, with a size cap (10 GB on the Mac, 20 GB on the Windows VM), the default cache folder (so other projects share it) and print `sccache --show-stats` at the end. Without sccache they build as before. Install it once on each machine (sccache 0.21.0, done on 2026-12-06):

```sh
# macOS: Homebrew; the job also looks in /opt/homebrew/bin, which is not on the runner's PATH
brew install sccache
```

```powershell
# Windows VM, elevated: the official binary, checked against its .sha256, into C:\tools\cargo\bin
# (on the machine PATH that the runner account sees)
$v = '0.21.0'; $n = "sccache-v$v-x86_64-pc-windows-msvc"
$u = "https://github.com/mozilla/sccache/releases/download/v$v/$n.zip"
Invoke-WebRequest $u -OutFile s.zip; Invoke-WebRequest "$u.sha256" -OutFile s.sha256
if ((Get-FileHash s.zip).Hash -ne (Get-Content s.sha256 -Raw).Trim().Split(' ')[0]) { throw 'checksum' }
Expand-Archive s.zip .; Copy-Item "$n\sccache.exe" C:\tools\cargo\bin\
```

To empty a cache: `sccache --stop-server`, then delete the folder printed as "Cache location" by `sccache --show-stats`.

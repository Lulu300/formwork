# CI runs and machines

## CI runs

- [Checks](checks.md#ci) lists the workflows, what each one covers and what a change runs. Tags and pushes to other branches start no automatic jobs. A new push to a pull request cancels its run. Pushes to `main` or a release branch queue instead.
- The push of a merge runs no suite when its pull request passed on the same tree: the checks of that commit are then those of the pull request. Dispatch the workflows when a release needs runs of the commit itself.
- For a branch without a pull request, dispatch `ci.yml` with `jobs=linux`. Use `jobs=tests` on Windows and macOS where needed. Reserve `linux.yml` for packaging.
- One heavy job at a time on the home server, which hosts the Linux runner and the Windows VM. Forgejo reads `concurrency` at the workflow level only, so the manual runs of `ci.yml`, `linux.yml` and `windows.yml` and the nightly run share the group `formwork-home-server` and queue behind each other. Push and pull-request runs use a group per branch and start Windows after their Linux jobs: one can still run beside a manual run or the run of another branch. `macos.yml` is in no shared group, so it never waits for the home server.

## CI machines

### Linux image

The Linux jobs run in `${REGISTRY_HOST}/lulu300/formwork-ci:<rust version>-<n>-<ubuntu version>`, where `REGISTRY_HOST` is a repository Actions variable. `ci/Dockerfile` builds it and lists its tools. `ci-image.yml` builds and pushes two tags from it: `-22.04` for the installers of `linux.yml` and the `app` job of `ci.yml` (22.04 is the oldest release the installers support) and `-24.04` for the jobs of `ci.yml`, whose LibreOffice 24.2 is the one the checks were written against (LibreOffice 7.3 of 22.04 cannot load the `marks-output.docx` fixture). When the Rust of `rust-toolchain.toml` or `ci/Dockerfile` changes, dispatch `ci-image.yml` with the next build number, then name the new tags in `container:` of `ci.yml` (both) and `linux.yml` (`-22.04`), and in each `prefix-key` of `ci.yml`. Everything the image downloads outside apt and rustup is pinned in `ci/Dockerfile` with its SHA-256 (Node: `SHASUMS256.txt` of the release).

### Rust cache (Linux)

The `linux` and `app` jobs of `ci.yml` restore the crates registry and the compiled dependencies with `Swatinem/rust-cache`, pinned to a commit. Our own crates and test binaries are never in it. The key holds the image tag, the job, the toolchains, the `CARGO_*` variables, `Cargo.lock` and the crates' manifests.

- **Who writes.** Only a successful full run on `main` whose key has no entry yet: in practice the nightly run, since a merge skips the suites. To fill it sooner, start `ci.yml` on `main` with `jobs=linux`. What a pull request writes stays in its own scope.
- **Changed dependencies.** The job starts from the last cache of the same image and toolchain, and Cargo rebuilds what changed. The action first drops what was compiled over a week ago, so an old cache saves only the downloads. A new image or toolchain starts from nothing. A missing entry or a failed download means a normal build.
- **Changed `[profile]` or feature in the root `Cargo.toml`.** Results stay right, but the key does not change, so every run rebuilds those crates. Add a suffix to `prefix-key` in both jobs and in its test. Do the same when a damaged entry makes a build fail (`E0786`).
- **Size.** About 2.8 GB for both jobs. The runner has no size limit: it deletes an entry after 7 days without use, or 30 days after its creation. Daily dependency changes would take about 22 GB.

### Kept dependencies (Windows)

The `windows` job builds in `formwork-target`, beside the runner's work folder. [Its script](../scripts/windows-target.ps1) keeps the compiled dependencies there: the job takes 9 minutes, or 13 when it builds from nothing.

- **Never our own crates.** At the end of a run, `cargo clean --workspace` removes them. Nothing is kept if one of their files is left.
- **One job at a time.** The `owner` file names the checkout of the job that uses the folder. A second job builds in its own checkout.
- **Failed or cancelled run.** The next run deletes what it left and builds from nothing.
- **Size.** 5.5 GB. A run that ends with more than 10 GB, after dependency or Rust updates, deletes it. You can delete the folder when no Windows job runs.

`lint` and `package` runs do not use it. `Swatinem/rust-cache` does not fit: the checkout path changes with each run, and Tauri's build scripts write absolute paths into their output.

### sccache (Mac and Windows)

The macOS and Windows jobs set `RUSTC_WRAPPER=sccache` when it is on the runner's `PATH`. The cache is in the default folder, shared with other projects, and holds 10 GB on the Mac and 20 GB on the Windows VM. Without sccache the jobs build as before. Install it once on each machine (0.21.0, done on 2026-12-06):

- **Mac.** `brew install sccache`. The job also looks in `/opt/homebrew/bin`, which is not on the runner's `PATH`.
- **Windows VM.** Take `sccache-v<version>-x86_64-pc-windows-msvc.zip` from the [releases](https://github.com/mozilla/sccache/releases), check it against its `.sha256` file and copy `sccache.exe` into `C:\tools\cargo\bin`, from an elevated terminal.

To empty a cache: `sccache --stop-server`, then delete the folder printed as "Cache location" by `sccache --show-stats`.

# WP-82b: leaner CI runs

Goal: CI runs only when it is useful, starts from a ready image, reuses compiled crates, and builds fully optimized installers only for a release.

User decisions (2026-12-05):
- a shared sccache with a size cap on the Mac runner (10 GB, the user's own laptop) and the Windows VM (20 GB);
- no cache on the Linux runner for now, because it needs a host volume the user has not set up;
- a ready CI image for Linux;
- no more vCPUs for the Windows VM; instead, the heavy Linux and Windows jobs must not run at the same time by default, since both run on the same host;
- the fully optimized release profile only for the final release run;
- fewer useless runs.

Read:
- AGENTS.md;
- the three workflow files;
- `docs/RELEASE.md`;
- the three `scripts/package-*` scripts;
- `Cargo.toml` `[profile.release]` and `.cargo/config.toml`.

Owns:
- `.forgejo/workflows/`;
- a new `ci/` folder for the image's Dockerfile;
- the package scripts, only where they choose the profile;
- the `[profile.*]` sections of `Cargo.toml` and `.cargo/config.toml`;
- the CI parts of `docs/RELEASE.md`;
- the Disk hygiene section of AGENTS.md, only for the cache exception.

## Facts from the coordinator (2026-12-05)

- Forgejo 17.0.2 (Gitea 1.22 API).
- The Linux runner runs Docker jobs on a home server that also hosts the Windows VM (4 vCPU) and other services.
- 281 of the 431 commits on `main` since October touch only `docs/` or `*.md` files, and each started a full Linux run of 14 to 20 minutes.
- Tags (`v4.0.x`) start one more run on a commit that was already tested.
- Each `wp/*` push runs the full Linux job, then the merge commit runs it again.
- Every Linux job installs rustup, Rust and, for some jobs, LibreOffice through apt.
- `[profile.release]` uses `lto = true` and `codegen-units = 1`. The installer builds take 21 min on the Mac, about 26 min on Linux and about 60 min on Windows.

## Deliver

1. **Triggers.**
   - Push runs skip changes to `docs/**` and `*.md` only (`paths-ignore`).
   - Tags start no run.
   - Superseded runs of the same branch are cancelled, if Forgejo 17 supports `concurrency`. Check whether it does and report.
   - Choose and apply the cheapest rule for `wp/*` branches that still runs each needed check at one sensible moment. A verifier must still get a green run, and nothing reaches a release untested. Explain the rule in `docs/RELEASE.md` and in at most 5 lines of your report. The coordinator judges it at verification. The user delegated this choice on 2026-12-05.
2. **Linux CI image.**
   - Write `ci/Dockerfile`: Ubuntu 22.04 (the oldest Ubuntu the `.deb` supports), the pinned Rust with rustfmt and clippy, Node, and the apt packages the jobs install today, LibreOffice included.
   - Build it and push it to the Forgejo container registry as `<forgejo-host>/lulu300/formwork-ci:<rust version>-<n>-<ubuntu version>` (22.04 for `linux.yml`, 24.04 for `ci.yml`; fix round 2), with a small workflow run by hand (`ci-image.yml`) on the Linux runner.
   - The jobs use that image and drop their install steps.
   - If the runner cannot build images, stop and report what it lacks.
3. **sccache on the Mac and Windows runners.**
   - The workflows set `RUSTC_WRAPPER=sccache` only when `sccache` is on the PATH, with `SCCACHE_CACHE_SIZE` set to 10G on macOS and 20G on Windows. Use the default cache folder, so other projects can share it.
   - A job prints `sccache --show-stats` at the end.
   - Write the install commands for both machines in `docs/RELEASE.md` (CI machines section). The coordinator runs them. The user approved installing sccache on both.
4. **One heavy job at a time on the home server.** By default, the Windows jobs do not run while the heavy Linux jobs run, and the other way round. Choose the simplest way that works on Forgejo 17, for example a shared `concurrency` group or `needs:` inside one workflow, and say what you chose.
5. **The release profile only for a release.**
   - Add a `dist` profile that inherits `release` and keeps `lto = true` and `codegen-units = 1`.
   - Make `release` fast: `lto = "thin"`, more codegen units, `strip` and `panic` kept.
   - The package scripts build `dist` only when they are asked for a final release, through a dispatch input `release: true` on the three workflows. Otherwise they build `release`.
   - `docs/RELEASE.md` step 4 says to set that input.
6. **Linker on Windows.** Try `rust-lld` for the MSVC target in one Windows `lint` and `tests` run. Keep it only if it is faster and every test passes. Report the times.
7. **AGENTS.md.** Add to Disk hygiene one line: the CI caches (sccache) are the one exception to "never an extra `CARGO_TARGET_DIR`", and their size is capped.

## Acceptance

- "Done means" passes.
- `ci.yml` (push) and `linux.yml` (dispatch) are green on the branch, using the new image.
- The report gives the job times before and after.
- Ask the coordinator for the Windows and macOS dispatches. The coordinator installs sccache and runs those dispatches.
- Hard rules:
  - never read `samples/`;
  - never touch the installed app or the real Formwork folder;
  - never start Word;
  - never log into a machine;
  - `docker` only through the `ci-image.yml` workflow;
  - never write a real organization name.
- Branch `wp/82b-lean-ci` from `main`, after WP-82a is merged, in `../md2docx-wp82b`. Report in at most 15 lines. Clean up per Disk hygiene.

## Fix round 1 (coordinator, 2026-12-06)

Runs 3212–3214 on `0e1f085` found two problems.

1. **Node.** The image has Node 20.18.1. The app needs Node ≥ 22.12 (vitest 5, vite 8, rolldown), so `npm ci` fails in `linux.yml` `app`. Set `NODE_VERSION=24.22.3` (LTS) in `ci/Dockerfile`, and verify the download against the release's `SHASUMS256.txt`. Bump the image tag to `1.100.1-2` in every workflow and doc that names it. The coordinator builds and pushes the image.
2. **The shared group does nothing.** Forgejo 17 ignores job-level `concurrency`: run 3213 `linux` and run 3214 `package` ran at the same time. Forgejo supports `concurrency` only at the workflow level. There, a shared `group` with `cancel-in-progress: false` queues every run, across files of the same repository. Apply:
   - **Manual runs** (`workflow_dispatch`) of `ci.yml`, `linux.yml` and `windows.yml` use the workflow-level group `formwork-home-server`, with `cancel-in-progress: false`. They queue behind each other.
   - **Push and pull-request runs** keep their per-ref group, with `cancel-in-progress: true`.
   - **Job level.** Remove the job-level `concurrency` blocks. They are dead config.
   - **macOS.** Move the macOS jobs (`macos`, `package`) from `ci.yml` to a new `macos.yml`, manual only, with no shared group. The Mac jobs then never wait behind the home server. `ci.yml` keeps the Linux jobs. Its inputs become `all|lint|linux`, or whatever stays meaningful.
   - **Docs.** Update `docs/RELEASE.md` and any doc or brief that names the dispatch inputs. Document the one overlap left: a push run of `ci.yml` can still run beside a manual Windows run.

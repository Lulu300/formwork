# Release §4: build the package

Set the dispatch input `release: true` on the three package runs: `macos.yml` with `jobs: package`, `windows.yml` with `jobs: package`, `linux.yml`. The installers are then built with the `dist` profile (full LTO, one codegen unit: slower to build, smaller and faster binaries). Without the input they use the quicker `release` profile (thin LTO), which is right for every test run. Locally, `FORMWORK_DIST=1 scripts/package-<os>` does the same.

Every package script also:

- **Signs the update files** through `scripts/sign-update.sh` (on Windows, in the script itself): the macOS app archive, the Windows setup file, the `.deb` and the AppImage each get a `.sig` file, bound to the version. The key comes from `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, which the `package` jobs take from the Forgejo secrets ([signing key](signing-key.md)). Without them a local build warns and writes no `.sig`; a `dist` build fails.
- **Keeps the build machine's paths out.** It passes `--remap-path-prefix` to rustc for the home folder, the checkout, `$CARGO_HOME` and `$RUSTUP_HOME`, so that panic messages show `~`, `/formwork`, `/cargo` or `/rustup` (macOS and Linux: `scripts/package-paths.sh`). It then fails if the CLI or the app still holds a path under these folders, `/Users/`, `/home/` or `C:\Users\`. These folders must not hold a space, since Cargo splits its flags there. Local `cargo build` runs keep the full paths.
- **Prints** each package's path and SHA-256, and writes a `.sha256` file next to it, in `target/package/`.

Start each `package` job by hand (workflow dispatch).

## macOS

`scripts/package-macos.sh`

- **Needs** the Xcode command line tools, Node and the two Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`).
- **Builds** the CLI for both architectures with one `cargo build` that takes both `--target` flags (the two long full-LTO links run at the same time), then the universal app with `tauri build`. It joins the two CLIs into a universal binary, puts it inside the app at `Contents/MacOS/formwork`, where the app finds it, adds a postinstall script that links `/usr/local/bin/formwork` to it, and signs both ad hoc with the hardened runtime.
- **Checks** one copy of the CLI, the postinstall script, the hardened runtime, the renderer in the CLI only, no build-machine path, and the CLI's diagram helper answering this version.
- **Writes** the `.pkg` and `.app.tar.gz` with its `.sig`. The archive is the update: the same `Formwork.app`, CLI inside, which the script unpacks again to check its signature and its CLI.
- **Job.** `package` of `macos.yml`, with the Mac runner running, keeps the files as the `formwork-macos-package` artifact. The runner stops a job after 90 minutes. On the 18-core Mac, 4.15.0 took 30 minutes under a load of about 25 for a `dist` package (CLI 14, app 11, upload 3), and 12 for a `release` one.

## Windows

`scripts/package-windows.ps1`, in PowerShell 7

- **Needs** Node, the Visual Studio C++ build tools and the `x86_64-pc-windows-msvc` Rust target. 7-Zip is optional: with it the script lists the files of the setup file.
- **Builds** the CLI and the app with the C runtime linked statically, then the NSIS setup file (Tauri downloads NSIS on its first build).
- **Checks** the version in the file properties, the DLLs both programs load, `formwork --version`, the renderer in the CLI only, no build-machine path, and the CLI's diagram helper.
- **Job.** `package` of `windows.yml` runs the script, installs the setup file silently in the runner account, and checks `formwork --version` with the user `PATH` of a new process, the app, the diagram helper of `bin\formwork.exe` beside it and one conversion. It then uninstalls it and checks that the files and the `PATH` entry are gone. It keeps the files as the `formwork-windows-package` artifact.

## Linux

`scripts/package-linux.sh`, on Ubuntu 22.04, the oldest supported release (the binaries need its glibc or newer; Debian 12 is covered)

- **Needs** Rust, Node, the Tauri build dependencies (`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev patchelf file build-essential pkg-config`), `dpkg-deb` and `curl`. No FUSE is needed: the script sets `APPIMAGE_EXTRACT_AND_RUN=1`.
- **Builds** the `.deb` and the AppImage from one app build. The bundler marks the app binary of each with its format, which the updater reads to pick its file in `latest.json`, and the script checks both marks.
- **Checks** the three files, no build-machine path, and `--version` through the AppImage.
- **Job.** `package` of `linux.yml` runs the script in an Ubuntu 22.04 container, installs the `.deb` there, checks the diagram helper of `/usr/bin/formwork`, converts a fixture, removes the package, and converts the fixture through the AppImage. It keeps the files as the `formwork-linux-package` artifact.
- **TLS.** The update check uses the system's OpenSSL. The `.deb` has no `Depends` line for it, because OpenSSL 3 is in every base install of the supported releases and its package name differs (`libssl3`, `libssl3t64` on Ubuntu 24.04). The job runs `ldd /usr/bin/formwork-app | grep -q libssl` after the install.

### AppImage tools

The script downloads them from fixed release URLs, checks each against its SHA-256 (variables at the top of the script) and puts them in a new `$XDG_CACHE_HOME/tauri`, where the bundler looks first, so it downloads nothing. A wrong checksum stops the build. The pins:

- AppRun (`tauri-apps/binary-releases`, tag `apprun-old`);
- linuxdeploy (the same repository, tag `linuxdeploy-07333c6`, the commit the bundler of `@tauri-apps/cli` 2.12.4 names);
- the `linuxdeploy-plugin-appimage` release `1-alpha-20250213-1`. Its GTK plugin is inside the bundler, so `package-lock.json` pins it.

After raising `@tauri-apps/cli`, read `src/bundle/linux/appimage/linuxdeploy.rs` of its `tauri-bundler` on docs.rs or crates.io. If the AppRun or linuxdeploy tag or the file names changed:

1. Change the URLs and cache names in the script.
2. Download each file once and put its `sha256sum` in the script.
3. Run the `package` job of `linux.yml`. Its log must show no `Downloading` line of the bundler.

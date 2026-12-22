# Release §5: evidence

Before publication, write down what the steps above proved, for the release commit (the "release source", `release: <version>`), in a JSON file kept **outside** the release folder. Record only what was seen to pass: a package job, an uploaded artifact or a file in the folder proves no install.

```json
{
  "version": "4.14.0",
  "source": "<full SHA of the release commit>",
  "tests": {
    "ci-linux": {"status": "pass", "source": "<same SHA>", "report": "ci.yml run <n>: the five Linux jobs, app included"},
    "ci-macos": {"status": "pass", "source": "<same SHA>", "report": "macos.yml run <n>, jobs=tests"},
    "ci-windows": {"status": "pass", "source": "<same SHA>", "report": "windows.yml run <n>"},
    "package-macos": {"status": "pass", "source": "<same SHA>", "report": "macos.yml run <n>, jobs=package, release=true"},
    "package-windows": {"status": "pass", "source": "<same SHA>", "report": "windows.yml run <n>, jobs=package, release=true"},
    "package-linux": {"status": "pass", "source": "<same SHA>", "report": "linux.yml run <n>, release=true"},
    "word-macos": {"status": "pass", "source": "<same SHA>", "report": "step 3 in Word on the Mac: <check report>"},
    "word-windows": {"status": "pass", "source": "<same SHA>", "report": "step 3 in Word on the Windows VM: <check report>"}
  },
  "installs": {
    "Formwork-4.14.0-macos-universal.pkg": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 macOS: upgrade over the previous release on the user's account"},
    "Formwork-4.14.0-windows-x64-setup.exe": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Windows: clean account, update path and upgrades"},
    "formwork_4.14.0_amd64.deb": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Linux: apt install, remove and upgrades"},
    "Formwork-4.14.0-linux-x86_64.AppImage": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Linux: AppImage without libfuse2 and as formwork"},
    "formwork-4.14.0-linux-x64.tar.gz": {"status": "pass", "source": "<same SHA>", "sha256": "<SHA-256 of the file installed>", "report": "step 5 Linux: the CLI on its own"}
  }
}
```

Every key above is required. `installs` has one record for each of the five packages, by file name, with the SHA-256 of the very file installed in [step 5](../RELEASE.md) (`shasum -a 256 <file>`). `scripts/release-preflight.sh <version> <folder> <evidence>` then also requires every record above with `status` `pass`, the release source as `source` and a non-empty `report`, each install's `sha256` equal to the package in the folder, the release source's `Cargo.toml` at this version, and the published commit (the tag `v<version>` when it exists, else `HEAD`) equal to the release source or adding to it only `CHANGELOG.md` ([step 6](publish.md)). A failed, pending or missing record, or an install of another build, stops the release.

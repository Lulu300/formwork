# FIX-46: dependency checks after the updater (Sonnet)

Goal: the `dependencies` CI job is green again before 4.6.0 is built for release, and the installers ship complete third-party notices. It has failed on `main` since WP-115 (`ci.yml` run 1037), for two reasons. First, `cargo deny` rejects ISC and CDLA-Permissive-2.0, which came in with the updater's TLS stack (ring, rustls-webpki, untrusted, webpki-root-certs). Second, it reports six RUSTSEC advisories for `zip`.

Read:
- AGENTS.md;
- `deny.toml`, `THIRD_PARTY.md`, `scripts/notices.mjs`, the `dependencies` job of `.forgejo/workflows/ci.yml`;
- `app/src-tauri/Cargo.toml` and `app/src-tauri/src/updates.rs` (WP-115);
- the `tauri-plugin-updater` and `reqwest` features in `~/.cargo/registry` (their own `Cargo.toml`; no web research).

Owns: `app/src-tauri/Cargo.toml` (the updater's features), `Cargo.lock`, `deny.toml`, `THIRD_PARTY.md`, `THIRD_PARTY_NOTICES.txt`, and the `zip` dependency where it is declared. Also the GUIDE or spec lines about the update check's TLS, if any, and a CHANGELOG line under `[4.6.0]` if users notice the change.

## Deliver

1. **TLS for the update check: the system's.** Coordinator decision: the update check uses the operating system's TLS and certificate store (`native-tls` in reqwest and the updater plugin, without the rustls default) if the plugin allows it. Colleagues often work behind company proxies that inspect TLS with a company certificate. The system store trusts that certificate, and the built-in Mozilla roots do not. This choice also drops ring, rustls and webpki-root-certs. On Linux, check what the `.deb` then depends on (OpenSSL) and say it in RELEASE.md if a dependency line is needed. If the plugin cannot drop rustls, stop and report, and change no licence.
2. **Licences.** After step 1, `cargo deny check licenses` passes with the allow list unchanged. Add a licence only if one must stay, with a review line in `THIRD_PARTY.md`. Regenerate `THIRD_PARTY_NOTICES.txt` (`node scripts/notices.mjs`).
3. **`zip` advisories.** For each one: which `zip` version and which crate pulls it in, whether a fixed version exists, and whether Formwork reads untrusted zips through it (DOCX input does). Upgrade to the fixed version when there is one. Otherwise add an `ignore` with a precise reason, the way the existing ones are written, but only if the code path never reads user files. If a fix is needed and none exists, stop and report.
4. **Proof.**
   - `cargo deny --workspace check advisories licenses` and `node scripts/notices.mjs --check` pass locally.
   - Dispatch `ci.yml` (`jobs: linux`) on your branch and give the run number.
   - A debug build of the app checks the real GitHub endpoint once. The repository is private, so the answer is HTTP 404. Show it fails as "no update found or HTTP error", never as a TLS error.
   - Measure app idle memory before and after (`scripts/app-memory.sh`, 3 runs, with the load average): it should not grow.

## Acceptance

- "Done means" passes, with `cargo test -p formwork-app`, `cd app && npm run check` and vitest.
- Never print tokens; never write the Forgejo host; never touch the installed app, `/usr/local/bin/formwork` or the Formwork folder. Never start Word on the Mac.
- Branch `fix/46-deps` from `main` after WP-116's merge, in `../md2docx-fix46`. Report in at most 12 lines. Clean up per Disk hygiene.

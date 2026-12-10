# CHECK-129: The `.deb` update through `pkexec`, run once by the user (Sonnet)

Goal: prepare on `vm-agents` everything the user needs to run, once, the `.deb` update dev.1 → dev.2 with the real administrator prompt, then clean up after the user has run it.

Read:
- AGENTS.md, including Disk hygiene;
- `docs/RELEASE.md` §5 Linux (the update path) and "Check the update files";
- `docs/work/WP-125.md` and `scripts/package-linux.sh`, `scripts/write-latest-json.sh`, `scripts/sign-update.sh`;
- the `fleet` skill: `vm-agents` (Debian 13, GNOME, `agent` account with Docker and no sudo; never `--privileged`).

Owns: files on `vm-agents` under `~/formwork-check129/` only; the report; a fix to RELEASE.md §5 Linux on branch `check/129-deb-update` (worktree `../md2docx-check129`) only if its steps turn out wrong.

User decision (2026-12-10), word for word: "Parfait, peux-tu lancer les taches 1,2,4 et 5". Task 2 was: "The `.deb` update through `pkexec` was never run by a person: a user with an administrator account on a GNOME desktop runs dev.1 → dev.2 once (RELEASE.md §5 Linux)."

Facts: on `vm-agents`, the user's account `admsrv` is in the `sudo` group, so polkit asks for its password; `/usr/bin/pkexec` exists. The user reaches the VM's desktop over RDP (Windows App, bookmark "vm-agents"), in the `agent` session.

## Deliver

1. Build, as WP-125 did (in an `ubuntu:22.04` container named `formwork-…`, from `main`), two debug `.deb` files `4.9.0-dev.1` and `4.9.0-dev.2` with `FORMWORK_UPDATE_ENDPOINT` set to a local `latest.json`, a throwaway signing key made for this check, and `latest.json` for dev.2 (`linux-x86_64-deb` and `linux-x86_64`). Put the files, the key's public half and a tiny serve script (`python3 -m http.server` on `127.0.0.1`) in `~/formwork-check129/`.
2. Write in the report, **in French**, the user's steps, short and numbered: open the RDP session; start the server; install dev.1 (`pkexec apt install ./…dev.1….deb` or the GNOME software installer, whichever works for the `agent` session with `admsrv`'s password); open Formwork, Settings › Updates, "Check", "Install and restart"; what the password prompt looks like; what to check after (the app reopens as dev.2, the "updated" window); how to report a failure (a screenshot, the output of `journalctl --user -n 50`).
3. Stop there and report. The coordinator relays the steps to the user. When the coordinator writes back with the user's result, remove the test install (the user runs `pkexec apt remove formwork` if it needs a password: write that step too), `~/formwork-check129/`, the container and its images, and record the result in your second report.

## Acceptance

- The dev.1 `.deb` installs cleanly in a fresh `ubuntu:22.04` container (`apt install` there, as root) and its `latest.json` validates with `write-latest-json.sh` checks.
- Never print the throwaway key's private half or any password. Never touch other projects' Docker resources (no `docker builder prune`, no `system prune`).
- Do not wait more than 4 minutes for a build step's CI; a local build on the VM may take longer.
- Report at most 15 lines plus the French steps, to the file the coordinator names.

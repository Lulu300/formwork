# FIX-59: LibreOffice PDFs on macOS use the Mac's fonts (Sonnet)

Goal: a PDF made with the LibreOffice engine on macOS uses the fonts installed on the Mac (system, `/Library/Fonts`, `~/Library/Fonts`), as Word's PDF does, instead of falling back to Liberation, Linux Libertine or DejaVu.

Read:
- AGENTS.md (Done means, Disk hygiene, Private files);
- `docs/work/V4.10.md` point 4 (the measurement and the fix);
- SPEC §11 (`docs/spec/pdf.md`), PITFALLS PDF-04, PDF-05;
- `crates/pdf/src/libreoffice.rs`, `skeleton.rs`, `workspace.rs` (the private profile and its skeleton).

Owns: `crates/pdf/src/libreoffice.rs`, `crates/pdf/src/skeleton.rs` if the cache needs it, the `crates/pdf` tests, a SPEC §11 sentence, a new pitfall row **PDF-12** in `docs/pitfalls/PDF.md`, its message in `core::message` if a warning is needed, a CHANGELOG `[Unreleased]` line.

## User decisions

- 2026-12-11, approving the phase: "Dis-moi, il y a pas mal de choses qui ont été mises dans le dans des choses à faire pour la prochaine phase. Est-ce que tu peux me préparer tout pour qu'on puisse démarrer ça dès maintenant, s'il te plaît?"
- 2026-12-11, on Word and LibreOffice: "le but c'est que le plus possible notre template soit compatible LibreOffice et Word. Et donc ça veut dire qu'il faut qu'on fasse tous les efforts possibles sur notre template et qu'on fasse tous les efforts possibles sur Framwork, parce que ça dire que framework pourra traiter le plus de profils possible sur les 2 logiciels."

## Deliver

1. On macOS only, `libreoffice.rs` writes a fontconfig file next to the private profile and sets `FONTCONFIG_FILE` for `soffice`. The file lists `/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts` and the fonts folder inside the LibreOffice app that runs (`Contents/Resources/fonts`), with a `cachedir` of its own in the profile. Other OSes are unchanged.
2. Measure the first run, while fontconfig builds its cache, against later runs. Check that the skeleton (the profile copied for each run) keeps that cache, so that only the first run pays. Give the figures with the load average.
3. A user's `FONTCONFIG_FILE`, if set, is respected: say in the SPEC which wins and why.

## Acceptance

- "Done means" passes.
- A unit test checks the config the code writes (folders, cache folder, valid XML), on every OS.
- A check on the Mac with a synthetic DOCX using Arial and a font installed only in `~/Library/Fonts` (the static Inter fonts are there): `pdffonts` (or the `crates/pdf` font reader) lists Arial and Inter, not Liberation or Linux Libertine. Quote the output before and after.
- Never touch `samples/` content in the repo; never start Word.
- Branch `fix/59-libreoffice-mac-fonts` from `main`, worktree `../md2docx-fix59`. Report in at most 15 lines. Keep the worktree for the verifier; clean up anything else (fontconfig caches outside the worktree included).

Out of scope: fonts on Linux and Windows; ONLYOFFICE (WP-136).

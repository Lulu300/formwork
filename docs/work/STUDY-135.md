# STUDY-135: TOC page numbers with ONLYOFFICE: running app or two-pass export (Opus)

Goal: a measured comparison of the two ways to get page numbers in the TOC of an ONLYOFFICE PDF, with a recommendation, so the user can choose before WP-138 is written.

Read:
- AGENTS.md (Disk hygiene, Private files, Context budget);
- `docs/work/V4.10.md` point 8, "Table of contents" (what `x2t` does, the debugging port finding) and the Notes on the test installs in `docs/work/STATUS.md`;
- SPEC §11 (`docs/spec/pdf.md`), PITFALLS PDF-03, FLD-01;
- the `fleet` skill (Mac, Windows VM, vm-agents).

Owns: `docs/work/STUDY-135-report.md` only. Prototype scripts live in your scratchpad, not in the repo.

## User decisions

- 2026-12-11, approving the phase: "Dis-moi, il y a pas mal de choses qui ont été mises dans le dans des choses à faire pour la prochaine phase. Est-ce que tu peux me préparer tout pour qu'on puisse démarrer ça dès maintenant, s'il te plaît?"
- 2026-12-11, leaning: "est-ce qu'il ne faut pas se dire que OnlyOffice, par défaut, si on veut faire un PDF [...] il faut absolument avoir OnlyOffice de lancer? Est-ce que ce n'est pas plus propre au final?"

## Study

1. **A. Running app, debugging port.** Prove the whole chain on at least the Mac and vm-agents, the VM if time allows: open a Formwork output in a running ONLYOFFICE (how Formwork would open it, and start the app with `--remote-debugging-port` if it is not running), run `Asc.editor.asc_UpdateTableOfContents(false)`, read back that the TOC now holds page numbers, then get the PDF (`asc_DownloadAs`, or save a copy and run `x2t`). Note what breaks it: the app already running without the port, several windows, a dialog, version changes (functions are internal and unversioned), Euro-Office.
2. **B. Two-pass export.** Export with `x2t`, read each heading's page from the PDF text, write those numbers into the `PAGEREF` results, export again. Check accuracy on a long synthetic document (headings with the same text, a TOC longer than a page, numbers that change the TOC's length).
3. For each: time per document on each machine (with the load average), robustness, what the user must do (start the app or not), code size and risk in Formwork, behaviour without a display (CI, SSH).
4. Recommendation in one paragraph, and the open questions WP-138 would need answered.

## Acceptance

- The report fits on two pages and gives figures for both ways on at least two machines, or says exactly why one could not run.
- Synthetic documents only; never `samples/` content in the report.
- Do not touch the user's ONLYOFFICE settings or documents on the Mac; quit any app you started. Clean up per Disk hygiene on the three machines; list what you removed.
- Do not wait more than 4 minutes for a machine. Report location: the file above, plus a 10-line summary to the file the coordinator names.

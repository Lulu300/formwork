# FIX-38: DOCX size caps and LibreOffice 7.3 (Opus)

Goal: a crafted `.docx` can no longer fill the memory, and the synthetic marked document opens in LibreOffice 7.3, or Formwork says plainly why it cannot.

Read:
- AGENTS.md, including Disk hygiene and Private files;
- `docs/pitfalls/PRF.md`: PRF-07; `docs/pitfalls/TPL.md`: TPL-27, TPL-28, TPL-29; `docs/pitfalls/PDF.md` (headings only, to place a new ID);
- `docs/spec/pdf.md`, the LibreOffice part;
- `crates/docx/src/package.rs` (`Package::open`, `read_part`), `template_lang` in `crates/core/src/family.rs`, and how `family.rs` caps bundle entries (`MAX_ENTRY_BYTES`, `read_limited`);
- `crates/docx/examples/marks.rs` and `crates/docx/tests/all/common/marks.rs`.

Owns:
- `crates/docx/src/package.rs` and its tests;
- `template_lang` in `crates/core/src/family.rs`, and a shared limited-read helper if you move one into `crates/core` (FIX-41 changes other functions of `family.rs` at the same time: touch only these);
- the code that writes the controls of a marked template (`crates/docx/src/template/`), only for item 2;
- `docs/pitfalls/PDF.md` or `TPL.md` (one new ID), `docs/spec/pdf.md`, for item 2;
- the crate test binaries (`crates/docx/tests/all/`, `crates/core` tests).

## Deliver

1. **Cap every zip read of a `.docx`.**
   - `read_part` reads each entry whole with no cap. Cap each entry and the total of all entries, and fail with a clear `Error::Docx` that names the part and the limit.
   - Check the declared size first, then read with `take(limit + 1)`, as `read_limited` does: a small entry that unpacks to a huge one must stop at the cap.
   - Pick limits a real template never reaches (pictures included). Give them as named constants with a doc comment saying why.
   - Reuse the bundle's approach. If the same helper fits both crates, put it in one place and call it from both (principle 3).
   - `template_lang` reads `word/styles.xml` with no cap: cap it too. A styles part past the cap gives `und`, as a missing one does.
   - Search for any other unbounded `read_to_end` or `read_to_string` on a zip entry in `crates/docx` and `crates/core`, and cap it the same way. List what you found in the report.
2. **LibreOffice 7.3 and `marks-output.docx`.**
   - LibreOffice 7.3.7 (Ubuntu 22.04, the oldest system the installers support) says "source file could not be loaded" for `marks-output.docx` (`cargo run -p formwork-docx --example marks -- <folder>`). 24.2 opens it.
   - Get LibreOffice 7.3 in a local container: `docker run --platform linux/amd64` of `<forgejo-host>/lulu300/formwork-ci:1.100.1-2-22.04` if you can pull it, else `ubuntu:22.04` with `apt-get install libreoffice-writer-nogui` (Jammy ships 7.3). Name every container, image and volume `formwork-…`, and remove them when done.
   - Find what 7.3 rejects: remove parts, then elements, one at a time, and test each copy with `soffice --headless --convert-to pdf`.
   - Then, in this order of preference:
     - write a form that 7.3 accepts, if Word and LibreOffice 24+ still read it the same way. Check it in Word on the Windows VM (`ssh -o BatchMode=yes vm-windows`, Word through COM; see the Notes in `STATUS.md` for session 0). Synthetic files only;
     - else add a pitfall ID for it, with the minimum LibreOffice version, and a clear warning or error when the LibreOffice PDF engine is older than that. Document the minimum in `docs/spec/pdf.md`.
   - Report the element at fault and the fix, in two lines.

## Tests

In the existing test binaries:
- an entry whose declared size is past the cap fails with the message;
- an entry that declares a small size but unpacks past the cap fails while reading (a deflated run of zeros is enough; keep it small and fast, for example by testing the helper with a low limit);
- the total cap;
- `template_lang` with an oversized styles part gives `und`;
- item 2: a test that pins the fixed form, or the version check of the new pitfall.

## Acceptance

- "Done means" passes, and `scripts/libreoffice-check.sh` passes on the Mac.
- `marks-output.docx` opens in LibreOffice 7.3, or the new pitfall and its message exist.
- No real organization name; never read `samples/`.
- Branch `fix/38-robustness` from `main`, in `../md2docx-fix38`.
- Report in at most 15 lines, with the changelog lines, the caps chosen, and what you cleaned up (Docker included).

## Out of scope

- The profile bundle caps (already done, PRF-07).
- Any change to WP-00 public contracts. A new public constant or error text is fine.

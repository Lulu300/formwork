use std::collections::BTreeSet;
use std::path::PathBuf;

use super::*;
use crate::Error;

/// The page of `docs/pitfalls/` that the ID leads to: the last one of its category named after an
/// ID up to it. `TPL-07` is in `TPL.md`, `TPL-28` in `TPL-24.md`.
fn pitfall_page(id: &str) -> String {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/pitfalls");
    let page = std::fs::read_dir(folder)
        .expect("docs/pitfalls")
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_stem().unwrap().to_str().unwrap();
            name.starts_with(&id[..3]) && name <= id
        })
        .max_by_key(|path| path.file_stem().unwrap().to_owned())
        .unwrap_or_else(|| panic!("no page for {id}"));
    std::fs::read_to_string(page).unwrap()
}

/// The `{name}` placeholders of a text.
fn placeholders(text: &str) -> BTreeSet<&str> {
    let pattern = Regex::new(r"\{(\w+)\}").unwrap();
    pattern
        .captures_iter(text)
        .map(|c| c.get(1).unwrap().as_str())
        .collect()
}

#[test]
fn every_key_is_unique_and_has_an_english_and_a_french_text() {
    let mut keys = BTreeSet::new();
    for message in CATALOG {
        assert!(keys.insert(message.key), "duplicate key {}", message.key);
        assert!(!message.en.trim().is_empty(), "{}: no English", message.key);
        assert!(!message.fr.trim().is_empty(), "{}: no French", message.key);
    }
}

#[test]
fn every_argument_a_text_uses_is_supplied() {
    // The function of each message takes exactly its declared arguments.
    for message in CATALOG {
        let declared: BTreeSet<&str> = message.args.iter().copied().collect();
        assert_eq!(placeholders(message.en), declared, "{} (en)", message.key);
        assert_eq!(placeholders(message.fr), declared, "{} (fr)", message.key);
    }
}

#[test]
fn warning_keys_start_with_a_known_pitfall_id() {
    let id = Regex::new(r"^[A-Z]{3}-\d{2}$").unwrap();
    for message in CATALOG {
        let (prefix, name) = message.key.split_once('.').expect("key has a dot");
        assert!(!name.is_empty(), "{}", message.key);
        if ["error", "unsupported", "usage", "pdf"].contains(&prefix) {
            continue;
        }
        assert!(id.is_match(prefix), "{}: not a pitfall ID", message.key);
        assert!(
            pitfall_page(prefix).contains(&format!("| {prefix} |")),
            "{prefix} is not in docs/pitfalls/"
        );
    }
}

#[test]
fn render_fills_each_argument_once_in_the_language() {
    let text = img_01_not_found("{src}.png");
    assert_eq!(
        text.render(Language::En),
        "Image `{src}.png` not found; its alt text is kept"
    );
    assert_eq!(
        text.render(Language::Fr),
        "Image `{src}.png` introuvable ; son texte de remplacement est gardé"
    );
    assert_eq!(text.id(), "IMG-01");
    assert_eq!(text.key(), "IMG-01.not-found");
    assert_eq!(error_profile("x").id(), "error");
}

/// The English texts as V1 wrote them with `format!`, for sample values. Every catalog
/// message is listed, so a changed or new text must be checked here.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal table of expected results"
)]
fn english_texts_are_unchanged() {
    let io = std::io::Error::other("gone");
    let cases: Vec<(Text, &str)> = vec![
        // Errors.
        (Error::Io(io).text(), "gone"),
        (
            Error::FrontMatter("bad".into()).text(),
            "invalid front matter: bad",
        ),
        (Error::Profile("bad".into()).text(), "invalid profile: bad"),
        (
            Error::ProfileNotFound("corp".into()).text(),
            "profile not found: corp",
        ),
        (
            Error::MissingFields(vec!["title".into(), "author".into()]).text(),
            "missing required fields: title, author",
        ),
        (
            Error::Version("v1".into()).text(),
            r#"invalid version "v1""#,
        ),
        (Error::Docx("bad".into()).text(), "invalid DOCX: bad"),
        (
            Error::OutputExists(PathBuf::from("/w/a.docx")).text(),
            "/w/a.docx already exists",
        ),
        (
            Error::ProfileExists("corp".into()).text(),
            "profile corp is already installed",
        ),
        (error_open("denied"), "denied"),
        (
            error_io_not_found("gone"),
            "a file or folder was not found: gone",
        ),
        (
            error_io_permission_denied("denied"),
            "access to a file or folder was denied: denied",
        ),
        (error_io_disk_full("full"), "the disk is full: full"),
        (
            error_io_in_use("busy"),
            "a file is in use by another app; close it, then try again: busy",
        ),
        (
            error_helper("it stopped"),
            "the Formwork command line installed with the app did not answer: it stopped",
        ),
        (
            error_with_detail("invalid DOCX", "bad zip"),
            "invalid DOCX. Technical detail: bad zip",
        ),
        (
            unsupported_extension("/w/a.txt"),
            "unsupported input: /w/a.txt: expected a .md or .docx file",
        ),
        (
            starter_not_markdown("/w/a.docx"),
            "cannot write a starter to /w/a.docx: the starter is a Markdown file, give a .md path",
        ),
        (
            unsupported_form("/w/a.docx"),
            "unsupported input: /w/a.docx: the metadata form needs a Markdown file",
        ),
        (
            unsupported_legacy(),
            "unsupported input: legacy .doc or encrypted document; save as an unencrypted .docx",
        ),
        (
            unsupported_theme_engine(),
            "a PDF from a theme is made from Markdown, not exported from a Word document: convert the Markdown with the theme",
        ),
        (
            unsupported_newer_format(4, 3),
            "this profile needs a later Formwork: its profile.yaml has format_version 4, and this Formwork reads up to 3",
        ),
        (
            Error::Pdf(pdf_not_found("Word")).text(),
            "PDF engine Word not found on this computer; choose another engine or auto",
        ),
        (
            pdf_no_engine("brew install --cask libreoffice"),
            "no PDF engine found: Formwork looks for Microsoft Word, LibreOffice and ONLYOFFICE; install LibreOffice from https://www.libreoffice.org/download/ or with “brew install --cask libreoffice”, or set SOFFICE to its soffice program",
        ),
        (
            pdf_automation(),
            "Formwork is not allowed to control Microsoft Word; allow the app that runs it (Terminal, Formwork…) in System Settings › Privacy & Security › Automation",
        ),
        (
            pdf_word_timeout(120, "/u/Formwork/word-export"),
            "Word did not finish the PDF within 120 s and was stopped; it may be waiting for access to /u/Formwork/word-export: grant it in Word, then try again",
        ),
        (
            pdf_timeout("LibreOffice", 120),
            "LibreOffice did not finish the PDF within 120 s and was stopped",
        ),
        (
            pdf_failed("LibreOffice", "bad file"),
            "LibreOffice could not export the PDF: bad file",
        ),
        (
            pdf_no_message("Word"),
            "Word could not export the PDF and stopped without a message",
        ),
        (
            pdf_no_output("Word"),
            "Word could not export the PDF: it wrote no PDF file",
        ),
        (
            pdf_not_opened("LibreOffice"),
            "LibreOffice could not open the document to export the PDF",
        ),
        (
            pdf_word_not_opened("/u/Formwork/word-export"),
            "Word could not open the document to export the PDF; if Word asked for access to /u/Formwork/word-export, grant it, then try again",
        ),
        (
            pdf_word_refused(
                "/u/Formwork/word-export",
                "Error: Message incompréhensible. (-1708)",
            ),
            "Word was not allowed to use /u/Formwork/word-export to export the PDF; try again and grant Word access to that folder when it asks: Error: Message incompréhensible. (-1708)",
        ),
        (
            pdf_unreadable("Word"),
            "Word wrote a PDF that cannot be read",
        ),
        (
            pdf_page_not_drawn("Word"),
            "Word wrote a PDF with a page that cannot be drawn",
        ),
        (
            pdf_libreoffice_profile(),
            "LibreOffice could not export the PDF: its new private profile has no Basic library",
        ),
        (
            pdf_no_font_list("Euro-Office", "/u/fonts/AllFonts.js"),
            "Euro-Office has no font list yet (/u/fonts/AllFonts.js), which its converter needs: open Euro-Office once so that it lists the fonts of this computer, then try again",
        ),
        (
            usage_already_markdown("/w/a.md"),
            "/w/a.md is already Markdown; it converts to a Word document",
        ),
        (
            usage_already_docx("/w/a.docx"),
            "/w/a.docx is already a Word document; it converts to Markdown",
        ),
        (
            usage_output_is_input("/w/a.md"),
            "/w/a.md is the input file; choose another output",
        ),
        (
            usage_output_extension("/w/a.pdf", "docx"),
            "/w/a.pdf must end in .docx to hold the file it names",
        ),
        (
            usage_single_value("version"),
            "the key `version` accepts only one value. Remove the extra values (TPL-41)",
        ),
        (
            usage_built_in_profile("default"),
            "default is the built-in profile and cannot be removed; install a profile with this id to replace it",
        ),
        (
            usage_body_start_toc(),
            "the Word template has no table of contents, but the profile starts the body after it: replace the template, or change where the body starts in the profile",
        ),
        (
            usage_body_start_marker("formwork:body", "{{body}}"),
            "the Word template has no body marker (a content control tagged formwork:body or a {{body}} paragraph), but the profile starts the body there: replace the template, or change where the body starts in the profile",
        ),
        (
            usage_body_start_heading(),
            "the Word template has no Heading 1 paragraph, but the profile starts the body at the first one: replace the template, or change where the body starts in the profile",
        ),
        (
            usage_lang_body_start_toc("EN"),
            "the Word template of language EN has no table of contents, but the profile starts the body after it: replace the template, or change where the body starts in the profile",
        ),
        (
            usage_lang_body_start_marker("EN", "formwork:body", "{{body}}"),
            "the Word template of language EN has no body marker (a content control tagged formwork:body or a {{body}} paragraph), but the profile starts the body there: replace the template, or change where the body starts in the profile",
        ),
        (
            usage_lang_body_start_heading("EN"),
            "the Word template of language EN has no Heading 1 paragraph, but the profile starts the body at the first one: replace the template, or change where the body starts in the profile",
        ),
        (
            usage_not_prepared_for_check(),
            "the document was not parsed for the check: prepare it with prepare_markdown_for_check",
        ),
        (
            usage_variant_exists("corp", "de"),
            "profile corp already has a de variant",
        ),
        (
            usage_last_variant("corp", "fr"),
            "fr is the only variant of profile corp; a profile keeps at least one",
        ),
        (
            usage_invalid_lang("??"),
            "?? is not a language code such as fr or en-GB",
        ),
        (
            usage_import_installed("corp, default"),
            "already installed: corp, default; use --force to replace, --keep-both to import under a new id, or --skip-existing to skip",
        ),
        (usage_nothing_to_export(), "no installed profile to export"),
        (
            usage_not_openable("/etc/passwd"),
            "/etc/passwd is not a file of a conversion or of a pinned folder",
        ),
        (
            usage_config_unreadable("/h/config.json", "bad JSON"),
            "cannot read the Formwork settings /h/config.json: bad JSON",
        ),
        (
            usage_profiles_dir_unreachable("/nas/profiles", "not found"),
            "the profile folder /nas/profiles cannot be reached; reconnect it, or choose another folder: not found",
        ),
        (
            usage_profiles_dir_unusable("/ro/profiles", "Read-only file system (os error 30)"),
            "cannot use /ro/profiles as the profile folder; choose another folder: Read-only file system (os error 30)",
        ),
        // Warnings.
        (
            brk_02_inline_marker(),
            "Page break marker must be on its own line; it stays a comment here",
        ),
        (brk_03_section_dropped(), "a section break was dropped"),
        (
            brk_03_template_section(),
            "the template content replaced by the body holds a section break; that section ends with it",
        ),
        (
            cod_11_unknown_theme("dark", "InspiredGitHub"),
            "Unknown code theme `dark`; InspiredGitHub is used",
        ),
        (
            fld_02_own_toc(),
            "Document starts with its own table of contents; the template may add one",
        ),
        (
            fmt_03_blank_lines(),
            "blank lines before the front matter were ignored",
        ),
        (
            fmt_05_history_key("note"),
            "unknown key `note` in a history entry was dropped",
        ),
        (
            fmt_05_formwork_key("colour"),
            "unknown key `colour` under `formwork` was dropped",
        ),
        (
            fmt_06_other_variant_key("reference"),
            "The empty value of `reference` is ignored: a field of another variant of this profile reads that key, so it stays in the front matter",
        ),
        (
            fmt_07_no_months(r#"Some("xx")"#),
            r#"no month names for language Some("xx"); English used"#,
        ),
        (
            fmt_07_bad_date(
                r#""2026-13-01""#,
                r#""dd/MM/yyyy""#,
                "2026-12-31, 31/12/2026",
            ),
            r#"date "2026-13-01" cannot be read or shown as "dd/MM/yyyy"; kept as written. Write it as one of: 2026-12-31, 31/12/2026"#,
        ),
        (
            fmt_07_time(r#""dd/MM/yyyy HH:mm""#),
            r#"the Word date format "dd/MM/yyyy HH:mm" shows a time, which Formwork does not support: its time letters are written as text"#,
        ),
        (
            fmt_07_ambiguous_date(r#""03/12/2026""#, "2026-12-31, 31 December 2026"),
            r#"date "03/12/2026" is ambiguous: its day and month could be swapped; kept as written. Write it as one of: 2026-12-31, 31 December 2026"#,
        ),
        (
            fmt_08_toml(),
            "TOML front matter (+++) is not supported; kept as body",
        ),
        (
            fmt_09_rewritten(),
            "the front matter layout cannot be updated in place; it was rewritten whole",
        ),
        (
            usage_source_held("doc.md"),
            "doc.md cannot be written: another program holds it (ENC-06); close it there and try again",
        ),
        (
            usage_save_set_aside("doc.md", ".formwork-1.tmp", " (I/O error)"),
            "doc.md holds Formwork's new version, but the version it replaced could not be checked and put back (I/O error) (ENC-06): it is in .formwork-1.tmp and may hold a save by another program; keep the one you want",
        ),
        (
            usage_two_saves("doc.md", ".formwork-1.tmp", ""),
            "doc.md may have changed while Formwork replaced it (ENC-06): doc.md and .formwork-1.tmp may hold two different versions; compare them and keep the one you want",
        ),
        (
            usage_only_copy("doc.md", ".formwork-1.tmp", ""),
            "doc.md was removed while Formwork replaced it (ENC-06); a version of it is in .formwork-1.tmp: rename that file to doc.md to get it back",
        ),
        (
            usage_replaced_gone("doc.md"),
            "another program removed a temporary file of Formwork while doc.md was replaced (ENC-06), so a save made at that moment may be lost; check doc.md",
        ),
        (
            enc_06_replaced_left("doc.md", ".formwork-1.tmp"),
            "doc.md was replaced, but the version before could not be removed and is still in .formwork-1.tmp; delete that file if you do not need it",
        ),
        (
            usage_source_read_only("doc.md"),
            "doc.md cannot be written: it is read-only or you may not change it (ENC-06); allow writing and try again",
        ),
        (
            enc_06_attributes_lost("doc.md", "a, b"),
            "doc.md was replaced, but these extended attributes could not be kept: a, b",
        ),
        (
            enc_06_flush_weakened("doc.md"),
            "doc.md was written, but its file system could not confirm a full flush to disk; a plain flush was used",
        ),
        (
            enc_06_source_changed("doc.md"),
            "doc.md changed or disappeared during the conversion; it is left as it is, without the new values",
        ),
        (
            enc_06_edit_refused("doc.md"),
            "doc.md changed since it was read, as another program saved it; nothing was written, read it again and repeat the edit",
        ),
        (
            enc_06_source_refused("doc.md", "access denied"),
            "doc.md cannot be written, as another program holds it or it is read-only (access denied); it is left as it is, without the new values",
        ),
        (
            enc_06_source_overwritten("doc.md"),
            "doc.md was saved by another program while Formwork replaced it, and that save was overwritten; save it again from that program",
        ),
        (
            ftn_01_nested(),
            "A footnote inside a footnote is written in parentheses",
        ),
        (
            ftn_01_cut("c"),
            "Footnotes inside footnotes nest too deep or repeat too often: the reference to `c` and the later ones past the limit are cut",
        ),
        (
            ftn_01_self_reference("a"),
            "Footnote `a` references itself; the repeated reference is cut",
        ),
        (
            ftn_02_unreferenced("b"),
            "Footnote `b` is never referenced and is dropped",
        ),
        (
            ftn_02_duplicate("d"),
            "Footnote `d` is defined again further down; this definition is dropped",
        ),
        (
            hdg_01_level(7),
            "Heading 7 was written as a level 6 heading",
        ),
        (
            hdg_04_stripped("1.2", "Scope"),
            "The manual number `1.2` is removed from the heading `Scope`; the template numbers headings itself",
        ),
        (
            hdg_08_numbered("heading 4", "heading 3", 4),
            "heading 4 takes the look of heading 3 and level 4 of its numbering",
        ),
        (
            hdg_08_unnumbered("heading 4", "heading 3", 4),
            "heading 4 takes the look of heading 3 without number: level 4 of its list is missing or unnumbered",
        ),
        (
            htm_01_attribute("td", "class"),
            "HTML attribute `class` of <td> is not supported; it is dropped",
        ),
        (htm_01_block(), "An HTML block is written as plain text"),
        (
            htm_01_html(),
            "HTML is not supported; its text content is kept",
        ),
        (
            htm_01_tag("<span>"),
            "HTML tag `<span>` is not supported; its text content is kept",
        ),
        (
            htm_01_too_deep(64),
            "Formatting nested more than 64 levels deep is flattened; its text is kept",
        ),
        (
            htm_01_unclosed("b"),
            "HTML tag <b> has no matching end tag; its text content is kept",
        ),
        (
            htm_02_comment("a --> b"),
            "comment text contains `-->`, written as `-- >`: a --> b",
        ),
        (
            img_01_not_found("a.png"),
            "Image `a.png` not found; its alt text is kept",
        ),
        (
            img_01_unreadable("a.png", "denied"),
            "Image `a.png` cannot be read; its alt text is kept: denied",
        ),
        (
            img_02_crop(2),
            "The crop of pictures in the document is lost, as Markdown has none: they come back whole, and the next conversion gives them their native size, capped to the text width; pictures concerned: 2",
        ),
        (
            img_02_size(2),
            "The size pictures have in the document is dropped, as Markdown has none: the next conversion gives them their native size, capped to the text width; pictures concerned: 2",
        ),
        (
            img_04_bad_data_uri(),
            "An image `data:` URI cannot be decoded; its alt text is kept",
        ),
        (
            img_04_format("a.ico", "Ico"),
            "Image `a.ico` is not embedded: Ico images are not supported; its alt text is kept",
        ),
        (
            img_04_unknown_format("a.bin"),
            "Image `a.bin` is not embedded: unknown image format; its alt text is kept",
        ),
        (
            img_04_invalid_svg("a.svg", "bad tag"),
            "Image `a.svg` is not embedded because its SVG is invalid; its alt text is kept: bad tag",
        ),
        (
            img_04_svg_size("a.svg"),
            "Image `a.svg` is not embedded: SVG has no drawable size; its alt text is kept",
        ),
        (
            img_04_undecodable("a.png", "truncated"),
            "Image `a.png` is not embedded because it cannot be decoded; its alt text is kept: truncated",
        ),
        (
            img_08_remote_alt("https://x/a.png"),
            "Remote image `https://x/a.png` is not fetched; its alt text is kept",
        ),
        (
            img_09_drawing(),
            "a chart, diagram or shape without a fallback image was dropped",
        ),
        (
            img_10_case("img/A.png", "img/a.png"),
            "Image `img/A.png` was found as `img/a.png` with a different case; fix the path for Linux",
        ),
        (
            inl_04_round_trip("**a**b"),
            "formatting may change when this Markdown is read back: **a**b",
        ),
        (
            inl_09_code(),
            "Formatting inside <code> is dropped; its text is kept",
        ),
        (
            inl_09_dropped("kbd"),
            "A line break, an image, a footnote or a comment inside <kbd> is dropped; its text is kept",
        ),
        (
            inl_09_kbd(),
            "Formatting inside <kbd> is dropped; its text is kept",
        ),
        (inl_11_colors(), "text colors were dropped"),
        (inl_11_highlighting(), "highlighting were dropped"),
        (inl_11_fonts(), "fonts were dropped"),
        (inl_11_font_sizes(), "font sizes were dropped"),
        (
            lnk_01_no_heading("#nowhere"),
            "Link `#nowhere` matches no heading; the link is kept but leads nowhere",
        ),
        (
            lnk_01_bookmark("_Ref1"),
            "a link to the bookmark `_Ref1` is not a heading link; kept as text",
        ),
        (
            lnk_08_relative("b.md"),
            "Link `b.md` points to another Markdown file; it is kept as a relative link",
        ),
        (
            lnk_10_script_link("javascript"),
            "A `javascript:` link could run code; its text is kept without the link",
        ),
        (
            lst_03_flattened(64),
            "Lists nested more than 64 levels deep are flattened; their text is kept",
        ),
        (
            lst_03_too_deep(),
            "Lists nested deeper than 9 levels are shown at level 9",
        ),
        (
            lst_04_read_apart(),
            "tables and headings that Word kept outside their list item come back after the list",
        ),
        (
            lst_07_typed(),
            "a list typed by hand was converted to a real list",
        ),
        (
            mth_02_refused(r"\foo{x}"),
            r"Formula `\foo{x}` cannot become a Word equation; its LaTeX is kept as code",
        ),
        (
            mth_03_as_text(3, "E=mc2"),
            "Word equations that cannot be read as LaTeX are kept as text: 3, the first one `E=mc2`",
        ),
        (
            mth_05_unchecked("x²", "x^{2}"),
            "Word equation `x²` was read as `x^{2}`, which gives a different equation: check the formula",
        ),
        (
            mth_04_field("subject", "x^2"),
            "Field `subject` shows the formula `x^2` as LaTeX text: a field cannot hold a Word equation",
        ),
        (
            mth_04_title("E = mc^2"),
            "The title taken from the first heading shows the formula `E = mc^2` as LaTeX text: a field cannot hold a Word equation",
        ),
        (mer_01_alt("flowchart"), "Mermaid diagram (flowchart)"),
        (
            mer_01_cropped("flowchart LR"),
            "Mermaid diagram `flowchart LR` was cropped in Word: the crop is lost, its whole source comes back",
        ),
        (
            mer_01_changed("flowchart LR"),
            "Mermaid diagram `flowchart LR` was changed or removed in Word: its source is dropped, and a changed picture comes back as an image",
        ),
        (
            mer_01_resized("flowchart LR"),
            "Mermaid diagram `flowchart LR` was resized in Word: the size is lost, its whole source comes back",
        ),
        (
            mer_01_placed("pie"),
            "Mermaid diagram `pie` shares its paragraph with other content, or sits in a heading or a table cell, in Word: it comes back as an image and its source is dropped",
        ),
        (
            mer_02_syntax(1, "flowchart TD", "parse error"),
            "Mermaid diagram 1 (`flowchart TD`) has a syntax error and is kept as code: parse error",
        ),
        (
            mer_02_unknown_type(1, "notadiagram", "no type"),
            "Mermaid diagram 1 (`notadiagram`) has no known diagram type and is kept as code: no type",
        ),
        (
            mer_02_budget(1, "flowchart TD", "maxEdges"),
            "Mermaid diagram 1 (`flowchart TD`) is too large to draw and is kept as code: maxEdges",
        ),
        (
            mer_02_deadline(1, "flowchart TD", "deadline_exceeded"),
            "Mermaid diagram 1 (`flowchart TD`) took too long to draw and is kept as code: deadline_exceeded",
        ),
        (
            mer_02_helper(1, "pie", "not found"),
            "Mermaid diagram 1 (`pie`) is kept as code, as the diagram helper of Formwork could not run: not found",
        ),
        (
            mer_02_version(1, "pie", "Formwork 0.1"),
            "Mermaid diagram 1 (`pie`) is kept as code, as the diagram helper is another version of Formwork: Formwork 0.1",
        ),
        (
            mer_02_other(1, "pie", "crashed"),
            "Mermaid diagram 1 (`pie`) cannot be drawn and is kept as code: crashed",
        ),
        (
            mer_02_small_text(3, "flowchart LR", 5),
            "Mermaid diagram 3 (`flowchart LR`) is scaled down to fit the page: its text is about 5 pt",
        ),
        (
            mer_03_font_not_found("Acme Sans"),
            "The template font Acme Sans is not installed: the text of the Mermaid diagrams is drawn as outlines of Liberation Sans",
        ),
        (
            mer_03_font_unusable("Acme Sans"),
            "The template font Acme Sans is installed, but it has no upright regular face that is the first face of its file: the text of the Mermaid diagrams is drawn as outlines of Liberation Sans",
        ),
        (
            mer_03_no_font(),
            "The template names no body font: the text of the Mermaid diagrams is drawn as outlines of Liberation Sans",
        ),
        (
            mer_03_note(1, "pie", "text outlined"),
            "Mermaid diagram 1 (`pie`) is not drawn as asked: text outlined",
        ),
        (
            prf_01_misnamed(
                "/p/copy.formwork-profile",
                r#""corp""#,
                "corp.formwork-profile",
            ),
            r#"skipped profile file /p/copy.formwork-profile: its id is "corp", so the file must be named corp.formwork-profile"#,
        ),
        (
            prf_01_unreadable("/p/a.formwork-profile", "invalid profile: x"),
            "skipped profile file /p/a.formwork-profile: invalid profile: x",
        ),
        (
            prf_02_missing_key(r#""{title}-V{version}""#, "version"),
            r#"output name pattern "{title}-V{version}" needs `version`, which has no value; the output is named after the input"#,
        ),
        (
            prf_02_empty_value(r#""{title}-V{version}""#, "title"),
            r#"output name pattern "{title}-V{version}": `title` has no letter or digit once cleaned; the output is named after the input"#,
        ),
        (
            prf_02_empty_name(r#""{title}""#),
            r#"output name pattern "{title}" gives an empty file name once cleaned; the output is named after the input"#,
        ),
        (
            prf_02_malformed_pattern(r#""{title""#),
            r#"output name pattern "{title" has a `{` without its `}` or an empty `{}` key; the text is used as it is"#,
        ),
        (
            prf_03_missing_lang("corp", "de", "fr"),
            "profile corp has no de variant; its fr variant is used",
        ),
        (
            prf_04_default_removed("corp", "fr", "en"),
            "the fr variant was the default of profile corp; en is the default now",
        ),
        (
            prf_05_previews("corp", "fr", "image 2 is not a PNG file"),
            "profile corp: the preview images of its fr variant cannot be read (image 2 is not a PNG file) and are left out; render them again",
        ),
        (
            prf_06_newer_format("/p/acme.formwork-profile"),
            "skipped profile /p/acme.formwork-profile: it needs a later Formwork",
        ),
        (
            pdf_10_engine_unused("word"),
            "the PDF engine word has no effect: this conversion makes no PDF",
        ),
        (
            pdf_10_options_unused("math, layout"),
            "these options have no effect on a Word document, which converts as it is: math, layout",
        ),
        (
            pdf_14_variable_font("Inter"),
            "the font Inter is installed only as a variable font, whose bold ONLYOFFICE prints as regular; install its static fonts, or choose another PDF engine",
        ),
        (
            pdf_15_toc_not_updated(),
            "ONLYOFFICE could not work out the page numbers of the table of contents: they stay as the document stores them, empty in a document Formwork wrote; choose Word or LibreOffice for page numbers",
        ),
        (
            pdf_15_fields_not_updated(),
            "ONLYOFFICE does not update page references outside the table of contents, nor tables of figures: they show the numbers the document stores; choose Word or LibreOffice to update them",
        ),
        (
            pdf_17_toc_pages_moved(),
            "the page numbers of the table of contents still moved pages after three ONLYOFFICE passes: some entries may be one page off; choose Word or LibreOffice for exact page numbers",
        ),
        (
            pdf_16_app_running(),
            "a font installed since ONLYOFFICE last started is missing from its font list, and the app is running, so Formwork left it alone: the PDF may show another font in its place; quit the app and convert again",
        ),
        (
            pdf_16_stale_list(),
            "a font installed since ONLYOFFICE last started is missing from its font list, so its PDFs show another font in its place; Formwork starts the app hidden to refresh the list before a PDF, or open the app once",
        ),
        (
            pdf_16_not_refreshed(),
            "a font installed since ONLYOFFICE last started is missing from its font list, and starting the app did not add it in time: the PDF may show another font in its place; open the app once, then convert again",
        ),
        (
            pdf_16_no_hidden_start(),
            "a font installed since ONLYOFFICE last started is missing from its font list, and Formwork cannot start the app without a window here: the PDF may show another font in its place; install xvfb (the Xvfb command), or open the app once, then convert again",
        ),
        (
            prf_08_theme_pdf("acme", "es", "word"),
            "profile acme has no Word template for es: the PDF is made from its theme, not with word",
        ),
        (
            smp_01_comment(),
            "HTML comments are left out of the PDF made from the theme",
        ),
        (
            smp_02_remote_image("https://example.com/a.png"),
            "Remote image `https://example.com/a.png` is not fetched: its alt text and a link to it stand in its place",
        ),
        (
            smp_03_font("Inter", "Liberation Sans"),
            "Font Inter is not available: Liberation Sans is used instead",
        ),
        (
            smp_04_unknown_key("acme", "sidebar"),
            "profile acme: the theme setting `sidebar` is unknown to this Formwork; it is kept but has no effect",
        ),
        (
            smp_05_profile_ignored("acme", "paper"),
            "the document names profile acme, but the conversion uses the built-in theme paper",
        ),
        (
            smp_08_script("Han, ✅, U+10FFFD"),
            "Some characters have no font on this computer (Han, ✅, U+10FFFD): they show as empty boxes in the PDF made from the theme",
        ),
        (
            smp_09_typst("unknown variable"),
            "Typst, making the PDF from the theme: unknown variable",
        ),
        (
            mth_02_refused_theme(r"\foo{x}"),
            r"Formula `\foo{x}` cannot be typeset in the theme output; its LaTeX is kept as code",
        ),
        (
            img_04_svg_link("logo.svg"),
            "Image `logo.svg` links to a picture that cannot be read; the theme output shows the SVG without it",
        ),
        (
            smp_07_page_fonts("no formwork CLI"),
            "The fonts of the web page could not be embedded, so it names them and shows the reader's own: no formwork CLI",
        ),
        (
            smp_11_unsafe_link("javascript"),
            "A `javascript:` link is left out of the web page, as it could run code; its text is kept",
        ),
        (
            smp_15_token("{nosuch}"),
            "A theme text (header, footer, notice, cover note or closing text) names `{nosuch}`, which is no field or front matter key of the document: it shows nothing there",
        ),
        (
            smp_14_not_text("to"),
            "The front matter key `to` holds a mapping or nested lists, which the theme cannot show: it is left out of the theme outputs",
        ),
        (
            smp_13_sidenotes(),
            "Some margin notes of the PDF made from the theme did not fit beside their text: they are printed after it",
        ),
        (
            smp_18_unknown_notice(),
            "The profile's custom Typst raised a notice Formwork does not know: it is left out",
        ),
        (
            smp_16_missing("acme", "theme/logo.svg"),
            "profile acme: the theme names theme/logo.svg, which the profile does not hold: that setting has no effect",
        ),
        (
            smp_16_logo("theme/logo.gif", "not SVG, PNG or JPEG"),
            "The theme logo theme/logo.gif cannot be shown (not SVG, PNG or JPEG): it is left out",
        ),
        (
            smp_12_light_only("report", "html.color_scheme: dark"),
            "The theme report has light colours only: `html.color_scheme: dark` is ignored in the web page",
        ),
        (
            smp_19_english_words("pl", "Contents, Page, of"),
            "pl: no built-in theme words; English used for Contents, Page, of: set them in the profile's theme words",
        ),
        (
            smp_20_not_inline("cover_note"),
            "The theme text `cover_note` holds a picture, raw HTML or a block (heading, list, table), which it cannot show: that part shows as plain text",
        ),
        (
            usage_unknown_theme("glossy", "paper, article"),
            "glossy is not a built-in theme; the themes are paper, article",
        ),
        (
            usage_no_word_template("acme", "es"),
            "profile acme has no Word template for es: its theme makes a PDF or a web page instead; add a Word template to that language to make a Word document",
        ),
        (
            usage_text_unknown("footer1:7"),
            "the template has no fixed text footer1:7; list them with profile template texts",
        ),
        (
            usage_text_edit("footer1:0", "the text must keep {PAGE} in this order"),
            "text footer1:0: the text must keep {PAGE} in this order",
        ),
        (
            usage_text_target("document:2", "x.yz", "version"),
            "text document:2: the new text holds x.yz, which field version fills; it would add a place to that field",
        ),
        (
            usage_copy_same("fr"),
            "the fr template cannot be copied onto itself; name another language",
        ),
        (
            usage_copy_no_template("acme", "es"),
            "profile acme has no Word template for es: a template copy goes from a language with a Word template to another one; give es its first template with profile variant add --copy or profile template replace",
        ),
        (
            usage_no_pending("acme", "en"),
            "the en template of profile acme has no replace waiting to be accepted or undone",
        ),
        (
            usage_no_theme("orbis"),
            "profile orbis has no theme: it makes Word documents and their PDF; add a theme to the profile, or convert with a built-in theme instead of a profile",
        ),
        (
            usage_theme_file_outside("theme/logo.svg", "/acme/look"),
            "the theme file theme/logo.svg leads out of /acme/look: a theme reads its files only from the folder of its YAML file",
        ),
        (
            usage_theme_texts_lang("acme", "de"),
            "the theme texts file de.yaml has no language to go to: profile acme has no de language; add it first, or remove the file",
        ),
        (
            usage_theme_files_too_large(64),
            "the theme files would take more than 64 MB in the profile: use smaller files",
        ),
        (
            usage_theme_not_utf8("theme/custom.typ"),
            "the theme file theme/custom.typ is not UTF-8 text: save it as UTF-8",
        ),
        (
            usage_theme_logo("/acme/logo.gif"),
            "/acme/logo.gif is not an SVG, PNG or JPEG picture: a theme logo must be one",
        ),
        (
            usage_theme_and_profile(),
            "a built-in theme and a profile cannot be given together: the theme converts without a profile",
        ),
        (
            usage_theme_from_docx("/w/a.docx"),
            "/w/a.docx is a Word document: a web page or a PDF from a theme is made from Markdown; convert it to Markdown first",
        ),
        (
            usage_theme_no_docx("paper"),
            "the built-in theme paper makes a PDF or a web page; convert with a profile to make a Word document",
        ),
        (
            usage_theme_needs_templates("acme", "es"),
            "profile acme keeps its theme while it has languages without a Word template; remove them or give them a Word template first: es",
        ),
        (
            usage_align_unknown_style("Code Char", "fr", "heading 3, Quote"),
            "cannot align the language of Code Char: the styles to align with fr are those of the template in another proofing language, except code styles and styles that are not proofed: heading 3, Quote",
        ),
        (
            prf_09_theme_engine("acme", "fr"),
            "profile acme: options.pdf_engine of its fr variant asks for the theme, which a profile option cannot do; it is ignored and goes at the next save; set `theme: { pdf: default }` on the variant instead",
        ),
        (
            prf_09_onlyoffice_engine("acme", "fr"),
            "profile acme: options.pdf_engine of its fr variant is onlyoffice, which a profile option cannot be since Formwork 4.9 cannot read it; it is ignored and goes at the next save; choose ONLYOFFICE for the conversion (`--pdf-engine onlyoffice`, MCP `pdf_engine` or the app's Settings)",
        ),
        (
            prf_10_near_limit("acme", 52, 64),
            "profile acme: its theme files and kept originals take 52 MB of the 64 MB a profile keeps; past that, Formwork 4.0 leaves files out",
        ),
        (
            prf_11_original_missing("acme", "fr"),
            "profile acme: the original template of its fr variant is missing or belongs to another language; the variant has none",
        ),
        (
            prf_11_template_unmarked("acme", "fr"),
            "profile acme: the template of its fr variant was replaced without its marks (by Formwork 4.0); it becomes the variant's original",
        ),
        (
            fmt_12_theme_engine("typst"),
            "`pdf_engine: typst` under `formwork` is ignored: a document asks for the PDF of its theme with `pdf: theme`",
        ),
        (
            fmt_12_onlyoffice_engine(),
            "`pdf_engine: onlyoffice` under `formwork` is ignored: Formwork 4.9 cannot read it in a document; choose ONLYOFFICE for the conversion (`--pdf-engine onlyoffice`, MCP `pdf_engine` or the app's Settings)",
        ),
        (
            prf_07_unsafe_entry("acme", "../logo.svg"),
            "profile acme: the file ../logo.svg in its package has an unsafe path and is left out",
        ),
        (
            prf_07_too_many("acme", 3, 256),
            "profile acme: 3 theme files are left out: a profile keeps at most 256",
        ),
        (
            prf_07_too_large("acme", "theme/huge.bin", 64),
            "profile acme: the file theme/huge.bin in its package is left out, as the files this Formwork does not know would take more than 64 MB",
        ),
        (
            prf_07_package_too_large("team.formwork-profiles: a.formwork-profile", 100),
            "skipped profile team.formwork-profiles: a.formwork-profile: its package is larger than 100 MB",
        ),
        (
            prf_13_template_damaged("acme", "fr", "templates/fr.docx"),
            "profile acme: the Word template templates/fr.docx of its fr variant is damaged in the package; replace it (profile template replace) or import the profile again",
        ),
        (
            prf_12_field_unplaced("acme", "fr", "title"),
            "profile acme: the field title of its fr variant has no place in the Word template and is disabled",
        ),
        (
            quo_01_nested(),
            "nested quotes were flattened into one quote",
        ),
        (
            quo_02_in_list(),
            "a quote inside a list item is not restored",
        ),
        (
            quo_04_custom_title(),
            "Custom alert titles are not GitHub syntax; the title becomes bold text",
        ),
        (
            quo_04_unknown_type("DANGER"),
            "Unknown alert type `DANGER` becomes a NOTE",
        ),
        (
            quo_05_read_apart(),
            "blocks that Word kept outside their alert or quote come back after it",
        ),
        (
            tbl_01_footnote(),
            "A footnote in a table kept as HTML is dropped: an HTML table cannot hold footnotes",
        ),
        (
            tbl_01_html(),
            "a table with nested tables or lists in its cells was kept as HTML; those cells keep their text only",
        ),
        (
            tbl_04_no_header(),
            "a table without a header row uses its first row as header",
        ),
        (
            tbl_06_widths(2),
            "Column widths set in the document are dropped, as Markdown has none: the next conversion works them out again; tables concerned: 2",
        ),
        (
            tbl_08_extra_cells(3),
            "A row has more cells than the header; the table gets 3 columns",
        ),
        (
            tbl_09_span(),
            "A cell span overlaps another cell, passes the last row or is larger than a table can hold; it is shortened",
        ),
        (
            tbl_09_skipped(),
            "A table row skips more columns than any table has; its cells now start at the first column",
        ),
        (
            tbl_09_unmerged(),
            "The merged cells of a table cover far more cells than it holds; they are split, and the cells next to them may move to other columns",
        ),
        (
            tbl_09_columns(63),
            "A table is far too large for its content: only its first 63 columns are kept, the most Word allows, and the text of the others is dropped",
        ),
        (
            tpl_01_not_found("placeholder:[Title]", "title"),
            "placeholder:[Title] not found in the template; field title not filled",
        ),
        (
            tpl_01_required_empty("title", "placeholder:[Title]"),
            "required field title has no value; placeholder:[Title] keeps its template text",
        ),
        (
            tpl_06_not_found("choice:Status", "status"),
            "choice:Status not found in the template; field status not filled",
        ),
        (
            tpl_06_required_empty("status", "choice:Status"),
            "required field status has no value; choice:Status keeps its template text",
        ),
        (
            tpl_06_not_an_option(r#""Late""#, "choice:Status"),
            r#""Late" is not an option of choice:Status; boxes left as they are"#,
        ),
        (
            tpl_07_no_header(r#""Version""#),
            r#"version table header "Version" not found; history not written"#,
        ),
        (
            tpl_08_no_sample_row(),
            "the version table has no sample row; history rows copy the header row",
        ),
        (
            tpl_09_bookmark_order("_FormworkBody"),
            "the _FormworkBody bookmark ends before it starts; body.start used instead",
        ),
        (
            tpl_09_replace_all(),
            "no body marker and no table of contents; body.start replace-all proposed",
        ),
        (
            tpl_10_toc_layout(),
            "the template TOC has an unusual layout; its entries are kept as they are",
        ),
        (
            tpl_14_other_languages("heading 2, Quote", "fr-FR"),
            "styles of the template proof their text in another language than fr-FR: heading 2, Quote; the variant option align_proofing proofs them in the document's language",
        ),
        (
            tpl_14_no_region("eo"),
            "Word cannot proof in the language eo without a region, and Formwork knows none for it; the template's proofing language is kept",
        ),
        (
            tpl_15_no_styles(),
            "The template has no styles part; one made of the Formwork defaults is added",
        ),
        (
            tpl_19_binding_dropped("subtitle"),
            "content control subtitle is bound to data that could not be updated; the binding is removed so Word shows the new value",
        ),
        (
            tpl_15_style("Quote"),
            "The template has no `Quote` style; the Formwork default is added",
        ),
        (
            tpl_15_numbered_list(),
            "The template has no numbered list numbering; the Formwork default is added",
        ),
        (
            tpl_15_bulleted_list(),
            "The template has no bulleted list numbering; the Formwork default is added",
        ),
        (
            tpl_16_restyle("heading 1, Normal"),
            "sample paragraphs restyle heading 1, Normal in generated documents (styles_from_samples)",
        ),
        (
            tpl_16_unknown_numbering("99"),
            "sample numbering 99 is not defined and is left out",
        ),
        (
            tpl_16_restyle_and_numbering("heading 1", "99"),
            "sample paragraphs restyle heading 1 in generated documents (styles_from_samples); sample numbering 99 is not defined and is left out",
        ),
        (
            tpl_20_no_place("status"),
            "field status: the new Word template has no place for it; the field is disabled and keeps its settings",
        ),
        (
            tpl_20_lost("client", "cc:Client"),
            "field client: the new template has no cc:Client; the field is disabled and keeps its target",
        ),
        (
            tpl_20_no_target("client", "cc:Client"),
            "field client: the template has no cc:Client, so the field writes nowhere; give it another place",
        ),
        (
            tpl_23_conversion("no styles"),
            "the test document does not convert with this template: no styles",
        ),
        (
            tpl_23_read_back(4, r#""Body""#, r#""""#),
            r#"the test document does not come back the same from the Word file: line 4 reads "" instead of "Body""#,
        ),
        (
            tpl_24_not_proposed("items"),
            "content control `items` holds other controls or is a repeating section; no field is proposed for it",
        ),
        (
            tpl_24_not_filled("items"),
            "the content control of field `items` holds other controls or is a repeating section; it is left as it is, since text there would break the document",
        ),
        (
            tpl_25_not_in_list(r#""Banana""#, "status"),
            r#""Banana" is not an item of the drop-down list of field `status`; it is written anyway"#,
        ),
        (
            tpl_26_date_language("issued", "fr-FR", "en"),
            "the date control of field `issued` is set to the language fr-FR, not to the variant's en: dates picked in Word follow fr-FR",
        ),
        (
            tpl_28_inside_control("text:Client name", "client"),
            "the place text:Client name of field `client` is inside a content control of another tool or field; it is not marked",
        ),
        (
            tpl_28_repeating("text:NOM", "name"),
            "the place text:NOM of field `name` is inside a repeating section; it is not marked",
        ),
        (
            tpl_28_split("text:CODE1", "code"),
            "the place text:CODE1 of field `code` spans a field code, a link or a checkbox; it is not marked",
        ),
        (
            tpl_31_look("document:0"),
            "text document:0: the runs the new text replaces looked different (bold, italic, another font); it takes the look of the first one",
        ),
        (
            tpl_33_fallback("header1:2"),
            "text header1:2: the copy of its text box that older readers show holds another text, so it keeps its old text",
        ),
        (
            tpl_34_accepted("document:3"),
            "text document:3: its tracked changes are accepted",
        ),
        (
            tpl_36_untranslated(7, "en", "fr"),
            "7 fixed texts of the en template are the same as in fr, so they read as untranslated; edit them as template texts",
        ),
        (
            tpl_37_unusable_section(),
            "the version table's rows are in a repeating section without items, with items that are not one table row each, or beside other rows; the section is left as it is",
        ),
        (
            tpl_37_date_differs(2, r#""03/12/2026""#, r#""2026-12-04""#),
            r#"row 2 of the version table shows the date "03/12/2026", but its date picker holds "2026-12-04"; the date shown is kept"#,
        ),
        (
            tpl_37_date_from_picker(2, r#""jeudi""#, r#""2026-12-03""#),
            r#"row 2 of the version table shows "jeudi", which does not read as a date; the date its date picker holds, "2026-12-03", is used"#,
        ),
        (
            tpl_38_synced("Version", r#""1.2""#, r#""1.3""#),
            r#"the copies of the bound field Version disagree: "1.3" where it was edited, "1.2" elsewhere; "1.3" is used in every copy and in its data store"#,
        ),
        (
            tpl_38_conflict("Version", r#""1.3", "1.4""#, r#""1.3""#),
            r#"the bound field Version was edited to different values: "1.3", "1.4"; Formwork cannot tell which is right and uses the first, "1.3", in every copy and in its data store"#,
        ),
        (
            fld_04_not_worked_out(r#"IF "{ MERGEFIELD Level }" = "A" "B" """#),
            r#"Formwork cannot work out the field `IF "{ MERGEFIELD Level }" = "A" "B" ""`: it stays as it is, and LibreOffice or ONLYOFFICE may show another result than Word"#,
        ),
        (
            tpl_39_repaired("customXml/item1.xml"),
            "the SharePoint properties part customXml/item1.xml had lost its p:properties root, as an ONLYOFFICE save leaves it, so LibreOffice could not open the file; it is wrapped back in p:properties",
        ),
        (
            tpl_39_broken("customXml/item1.xml"),
            "the template's SharePoint properties part customXml/item1.xml has lost its p:properties root, as an ONLYOFFICE save leaves it: LibreOffice cannot open such a file and Word's PDF export stalls on it. Formwork repairs it in every document it makes from the template",
        ),
        (
            tpl_40_custom("Client"),
            "the property Client is linked, but it is a custom property, which Word cannot bind to content controls (only DOCPROPERTY fields show it); its places are filled without the link",
        ),
        (
            tpl_40_no_field("Company"),
            "the property Company is linked, but no enabled field targets prop:Company; there is nothing to link",
        ),
        (
            tpl_40_no_control("Title", "title"),
            "the property Title is linked, but the value of `title` shows in no content control (a text: place cannot be bound; marking the template makes its places content controls); it is filled without the link",
        ),
        (
            tpl_40_control("Title", "Date"),
            "the content control Date cannot be linked to the property Title: it is bound to other data or holds no plain text (a date picker, a checkbox, other controls); it is filled without the link",
        ),
        (
            tpl_41_first_item("scope", r#""Paris""#),
            r#"field `scope` has several values, but its drop-down list holds one item: it gets the first, "Paris""#,
        ),
        (
            tpl_41_not_an_option(r#""Lyon""#, "scope"),
            r#""Lyon" is not one of the options of field `scope`; it is written anyway"#,
        ),
        (
            tpl_41_no_box(r#""Lyon""#, "choice:Scope"),
            r#""Lyon" is not an option of choice:Scope; no box is checked for it, the boxes of the other values are"#,
        ),
        (
            tpl_30_undeclared_prefix("Client (ns3)"),
            "content controls of the template are bound to data by a path with a prefix their binding does not declare: Client (ns3); LibreOffice before 24.2 cannot open the documents made from it. Formwork leaves the bindings as they are: declare the prefix, or remove the binding, in the tool that made it",
        ),
        (
            tpl_28_field_boxes("choice:Accessibilité", "access"),
            "the checkbox group choice:Accessibilité of field `access` is made of AUTOTEXTLIST fields, which LibreOffice shows with other spacing inside a mark; it is not marked and is still found by its label",
        ),
        (
            tpl_22_matched("title", "text:TITRE", "text:TITLE"),
            "field title: the new template has no text:TITRE; the field now writes at the same place, text:TITLE",
        ),
        (
            tpl_21_no_toc("en"),
            "the new template of the en variant has no table of contents, but the profile starts the body after it: previews and conversions fail until you choose another template or change where the body starts",
        ),
        (
            tpl_21_no_marker("en", "formwork:body", "{{body}}"),
            "the new template of the en variant has no body marker (a content control tagged formwork:body or a {{body}} paragraph), but the profile starts the body there: previews and conversions fail until you choose another template or change where the body starts",
        ),
        (
            tpl_21_no_heading("en"),
            "the new template of the en variant has no Heading 1 paragraph, but the profile starts the body at the first one: previews and conversions fail until you choose another template or change where the body starts",
        ),
        (
            txt_05_not_reused(),
            "the Markdown source of the unchanged blocks could not be kept next to the edited ones; the whole body is canonical Markdown",
        ),
        (
            txt_09_symbol(),
            "a symbol character without a Unicode equivalent was dropped",
        ),
        (
            txt_12_replaced("U+0007, U+FFFE"),
            "Characters a Word document cannot hold are replaced by U+FFFD: U+0007, U+FFFE",
        ),
        (
            wrd_03_text_box(),
            "text box content was moved into the text as paragraphs",
        ),
        (wrd_06_hidden(), "hidden text was dropped"),
        (
            wrd_08_object(),
            "an embedded object without a fallback image was dropped",
        ),
        (
            wrd_09_no_marker("formwork:body", "{{body}}"),
            "the document has no body marker: a content control tagged formwork:body or a {{body}} paragraph; its whole body is read",
        ),
        (
            wrd_09_no_toc(),
            "the document has no table of contents for body.start after-toc; its whole body is read",
        ),
        (
            wrd_09_no_heading(),
            "the document has no Heading 1 paragraph for body.start first-heading; its whole body is read",
        ),
        (
            wrd_09_no_body(),
            "the document has no body; its whole body is read",
        ),
        (
            wrd_09_profile_missing("corp", "default"),
            "profile corp is not installed; read with the default profile",
        ),
        (
            wrd_09_text_fields("ref, signed"),
            "the data Formwork stores in the document is missing, so the fields placed in the template text are not read: ref, signed",
        ),
        (
            wrd_09_bad_date("date", r#""soon""#, "dd/MM/yyyy"),
            r#"field date is left out: "soon" is not a date in the format dd/MM/yyyy"#,
        ),
        (
            wrd_09_no_option("access", "choice:Access"),
            "field access is left out: no option of choice:Access is checked, so its default applies",
        ),
        (
            wrd_09_several_options("access", "choice:Access"),
            "field access is left out: several options of choice:Access are checked",
        ),
        (
            wrd_09_several_values("release", "version"),
            "field release is left out: version holds one value, but the document shows several",
        ),
        (
            wrd_09_conflict("client", "client", r#""A""#, r#""B""#),
            r#"field client shows different values at several places: client takes the first, "A", and not "B""#,
        ),
        (
            wrd_09_split("tags", "tags", r#""Paris, France""#, "2"),
            r#"field tags: "Paris, France" was read as 2 values for tags; if one value holds ", ", write it as one value of tags in the Markdown front matter"#,
        ),
        (
            wrd_09_history_row(2),
            "the version table is not read: row 2 under its header has merged cells or does not fit its columns; history is left out",
        ),
        (
            wrd_09_history_date(2, r#""soon""#, "MM/yyyy"),
            r#"the version table is not read: row 2 under its header has "soon", which is not a date in the format MM/yyyy; history is left out"#,
        ),
        (
            wrd_11_changed("version", "version", r#""1.2""#, r#""1.3""#),
            r#"field version was changed in Word: version goes from "1.2" to "1.3""#,
        ),
        (
            wrd_11_emptied("status", "status", r#""Draft""#),
            r#"field status was emptied in Word: status ("Draft") is removed"#,
        ),
        (
            wrd_11_not_found("title", "cc:title"),
            "field title is not read back: cc:title was not found",
        ),
        (
            wrd_11_text_not_found("version", "text:x.yz"),
            "field version is not read back: the text around text:x.yz was not found",
        ),
        (
            lay_06_shared_line("Acme 3"),
            "the template's page number shares its line with other content (Acme 3); the page_numbers settings are not applied, so that line stays as it is",
        ),
        (
            lay_06_text_box("Page 3"),
            "the template's page number (Page 3) is in a text box, which Formwork never edits; the page_numbers settings are not applied",
        ),
        (
            lay_07_no_section(),
            "the template has no section properties, so Formwork cannot tell which footer the body pages show; the page_numbers settings are not applied",
        ),
        (
            lay_12_nested("2"),
            "a level 2 heading inside a quote, an alert or a list gets no page break after it (layout.headings.page_break_after): a break there would split its container",
        ),
        (
            lay_19_label("ja"),
            "captions have no label in `ja`; they use `Figure`",
        ),
        (
            lay_19_moved("Figure 1: Sales"),
            "the caption `Figure 1: Sales` is no longer right after its picture: it is read as a paragraph",
        ),
        (
            lay_19_shape("Figure : Report 2024"),
            "the caption `Figure : Report 2024` no longer reads as label, number and title: its whole text is the picture's title",
        ),
        (
            lay_08_custom_replaced("Pg. 3 – Acme", "Page 3 of 12"),
            "the template's page number `Pg. 3 – Acme` is replaced by `Page 3 of 12`, as page_numbers.format asks; its other text is dropped",
        ),
        (
            wrd_11_ambiguous("date", "text:JJ/MM/AAAA"),
            "field date is not read back: the text around text:JJ/MM/AAAA fits several places",
        ),
        (
            wrd_11_no_option("access", "choice:Access"),
            "field access is not read back: no option of choice:Access is checked",
        ),
        (
            wrd_11_several_options("access", "choice:Access"),
            "field access is not read back: several options of choice:Access are checked",
        ),
        (
            wrd_11_bad_date("date", r#""soon""#, "dd/MM/yyyy"),
            r#"field date is not read back: "soon" is not a date in the format dd/MM/yyyy; the embedded value is kept"#,
        ),
        (
            wrd_11_several_values("release", "version"),
            "field release is not read back: version holds one value, but Word shows several; the embedded value is kept",
        ),
        (
            wrd_11_conflict("title", "title", r#""A""#, r#""B""#),
            r#"field title was edited differently in Word at several places: title takes the first, "A", and not "B""#,
        ),
        (
            wrd_11_split("tags", "tags", r#""Paris, France""#, "2"),
            r#"field tags: "Paris, France" was read as 2 values for tags; if one value holds ", ", write it as one value of tags in the Markdown front matter"#,
        ),
        (
            wrd_11_toc_removed(),
            "the table of contents was deleted in Word: toc is removed",
        ),
        (
            wrd_11_untraceable("title", "text:TITRE"),
            "field title: text:TITRE cannot be found again in the generated document, so a change made to it in Word will not be read back",
        ),
        (
            wrd_11_history_added(r#""1.3""#),
            r#"rows were added to the version table in Word, and history gets them: "1.3""#,
        ),
        (
            wrd_11_history_edited(r#""1.1", "1.2""#),
            r#"rows of the version table were edited in Word, and history follows them: "1.1", "1.2""#,
        ),
        (
            wrd_11_history_removed(r#""1.0""#),
            r#"rows were removed from the version table in Word, and so are their history entries: "1.0""#,
        ),
        (
            wrd_11_version_follows(r#""1.2""#, r#""1.3""#),
            r#"version "1.2" is lower than the highest history version "1.3": version goes from "1.2" to "1.3""#,
        ),
        (
            wrd_11_version_ahead(r#""1.4""#, r#""1.3""#),
            r#"version "1.4" is higher than the highest history version "1.3": it is kept, and history has no entry for it"#,
        ),
        (
            wrd_11_set("version", "version", r#""1.3""#),
            r#"field version was filled in Word: version is set to "1.3""#,
        ),
        (
            fmt_10_version_differs(r#""1.1""#, r#""1.2""#, r#""1.2""#),
            r#"version "1.1" and the highest history version "1.2" differ; the document shows the higher one, "1.2""#,
        ),
        (
            wrd_11_history_dropped(r#""1.1""#, "author"),
            r#"history entry "1.1", removed from the version table in Word, also had author, which the table does not show; they are dropped with it"#,
        ),
        (
            wrd_11_history_not_found(),
            "the version table is not read back: it was not found; history keeps its embedded entries",
        ),
        (
            wrd_11_history_row(2),
            "the version table is not read back: row 2 under its header has merged cells or does not fit its columns; history keeps its embedded entries",
        ),
        (
            wrd_11_history_date(2, r#""soon""#, "MM/yyyy"),
            r#"the version table is not read back: row 2 under its header has "soon", which is not a date in the format MM/yyyy; history keeps its embedded entries"#,
        ),
    ];

    let checked: BTreeSet<&str> = cases.iter().map(|(text, _)| text.key()).collect();
    let all: BTreeSet<&str> = CATALOG.iter().map(|m| m.key).collect();
    assert_eq!(checked, all, "every catalog message has a case");
    for (text, english) in &cases {
        assert_eq!(text.render(Language::En), *english, "{}", text.key());
    }
}

/// The French texts of the messages added for the PDF engines and the common I/O errors
/// (3.0.1) and for a template that lacks the body start (4.0.2), so that no engine text
/// stays in English in the French app.
#[test]
fn engine_and_io_texts_are_in_french() {
    let cases: Vec<(Text, &str)> = vec![
        (
            error_io_not_found("gone"),
            "Fichier ou dossier introuvable : gone",
        ),
        (
            error_io_permission_denied("denied"),
            "Accès refusé à un fichier ou à un dossier : denied",
        ),
        (error_io_disk_full("full"), "Le disque est plein : full"),
        (
            error_io_in_use("busy"),
            "Un fichier est utilisé par une autre application ; fermez-le, puis réessayez : busy",
        ),
        (
            error_helper("it stopped"),
            "La ligne de commande Formwork installée avec l’application n’a pas répondu : it stopped",
        ),
        (
            error_with_detail("Fichier DOCX non valide", "bad zip"),
            "Fichier DOCX non valide. Détail technique : bad zip",
        ),
        (
            pdf_no_message("Word"),
            "Word n’a pas pu exporter le PDF et s’est arrêté sans message",
        ),
        (
            pdf_no_output("Word"),
            "Word n’a pas pu exporter le PDF : il n’a écrit aucun fichier PDF",
        ),
        (
            pdf_not_opened("LibreOffice"),
            "LibreOffice n’a pas pu ouvrir le document pour exporter le PDF",
        ),
        (
            pdf_word_not_opened("/u/Formwork/word-export"),
            "Word n’a pas pu ouvrir le document pour exporter le PDF ; si Word a demandé l’accès à /u/Formwork/word-export, accordez-le, puis réessayez",
        ),
        (
            pdf_word_refused("/u/Formwork/word-export", "(-1708)"),
            "Word n’a pas eu le droit d’utiliser /u/Formwork/word-export pour exporter le PDF ; réessayez et accordez à Word l’accès à ce dossier quand il le demande : (-1708)",
        ),
        (pdf_unreadable("Word"), "Word a écrit un PDF illisible"),
        (
            pdf_page_not_drawn("Word"),
            "Word a écrit un PDF dont une page ne peut pas être dessinée",
        ),
        (
            pdf_libreoffice_profile(),
            "LibreOffice n’a pas pu exporter le PDF : son nouveau profil privé n’a pas de bibliothèque Basic",
        ),
        (
            usage_body_start_toc(),
            "Le modèle Word n’a pas de table des matières, mais le profil fait commencer le corps après elle : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
        ),
        (
            usage_lang_body_start_toc("EN"),
            "Le modèle Word de la langue EN n’a pas de table des matières, mais le profil fait commencer le corps après elle : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
        ),
        (
            tpl_21_no_toc("en"),
            "Le nouveau modèle de la variante en n’a pas de table des matières, mais le profil fait commencer le corps après elle : les aperçus et les conversions échouent tant que vous ne choisissez pas un autre modèle ou ne changez pas l’endroit où commence le corps",
        ),
        (
            wrd_11_conflict("title", "title", r#""A""#, r#""B""#),
            r#"Le champ title a été modifié différemment dans Word à plusieurs endroits : title prend le premier, "A", et non "B""#,
        ),
        (
            wrd_11_split("tags", "tags", r#""Paris, France""#, "2"),
            r#"Champ tags : "Paris, France" a été lu comme 2 valeurs pour tags ; si une valeur contient « , », écrivez-la comme une seule valeur de tags dans l’en-tête du Markdown"#,
        ),
        (
            wrd_11_toc_removed(),
            "La table des matières a été supprimée dans Word : toc est retiré",
        ),
    ];
    for (text, french) in &cases {
        assert_eq!(text.render(Language::Fr), *french, "{}", text.key());
    }
}

#[test]
fn render_apart_keeps_a_final_detail_out_of_the_sentence() {
    let text = pdf_failed("Word", "Error: Can’t get object. (-1728)");
    assert_eq!(
        text.render_apart(Language::Fr),
        (
            "Word n’a pas pu exporter le PDF".to_string(),
            Some("Error: Can’t get object. (-1728)".to_string())
        )
    );
    assert_eq!(
        text.render_apart(Language::En).0,
        "Word could not export the PDF"
    );
    // `error` counts too; a text that is only the detail stays whole.
    let io = error_io("Interrupted");
    assert_eq!(
        io.render_apart(Language::Fr),
        (
            "Lecture ou écriture impossible".to_string(),
            Some("Interrupted".to_string())
        )
    );
    assert_eq!(
        io.render_apart(Language::En),
        ("Interrupted".to_string(), None)
    );
    // The profile folder messages end with their detail too.
    let unreachable = usage_profiles_dir_unreachable("/nas", "gone");
    assert_eq!(
        unreachable.render_apart(Language::Fr),
        (
            "Le dossier des profils /nas est inaccessible ; reconnectez-le ou choisissez un autre dossier".to_string(),
            Some("gone".to_string())
        )
    );
    let unusable = usage_profiles_dir_unusable("/ro", "Read-only file system (os error 30)");
    assert_eq!(
        unusable.render_apart(Language::Fr).0,
        "Impossible d’utiliser /ro comme dossier des profils ; choisissez un autre dossier"
    );
    // Image warnings keep the library error apart too.
    let svg = img_04_invalid_svg("a.svg", "bad tag");
    assert_eq!(
        svg.render_apart(Language::Fr),
        (
            "L’image `a.svg` n’est pas intégrée, car son SVG n’est pas valide ; son texte de remplacement est gardé".to_string(),
            Some("bad tag".to_string())
        )
    );
    for text in [
        img_01_unreadable("a.png", "denied"),
        img_04_undecodable("a.png", "truncated"),
    ] {
        for language in [Language::En, Language::Fr] {
            assert!(
                text.render_apart(language).1.is_some(),
                "{} {language:?}",
                text.key()
            );
        }
    }
    // No detail at all: the whole message.
    let none = pdf_no_message("Word");
    assert_eq!(
        none.render_apart(Language::Fr),
        (none.render(Language::Fr), None)
    );
}

#[test]
fn every_engine_and_io_detail_ends_its_message_in_both_languages() {
    for message in CATALOG {
        let engine_or_io = message.key.starts_with("pdf.") || message.key.starts_with("error.io");
        if !engine_or_io || !message.args.contains(&"detail") {
            continue;
        }
        let text = Text::new(
            message.key,
            message
                .args
                .iter()
                .map(|&a| (a, a.to_uppercase()))
                .collect(),
        );
        for language in [Language::En, Language::Fr] {
            let (sentence, detail) = text.render_apart(language);
            assert_eq!(
                detail.as_deref(),
                Some("DETAIL"),
                "{} {language:?}",
                message.key
            );
            assert!(!sentence.contains("DETAIL"), "{} {language:?}", message.key);
        }
    }
}

#[test]
fn io_errors_are_said_by_their_kind() {
    use std::io::{Error as IoError, ErrorKind};

    let key = |kind: ErrorKind| io(&IoError::new(kind, "os text")).key();
    assert_eq!(key(ErrorKind::NotFound), "error.io-not-found");
    assert_eq!(
        key(ErrorKind::PermissionDenied),
        "error.io-permission-denied"
    );
    assert_eq!(key(ErrorKind::StorageFull), "error.io-disk-full");
    assert_eq!(key(ErrorKind::QuotaExceeded), "error.io-disk-full");
    assert_eq!(key(ErrorKind::ResourceBusy), "error.io-in-use");
    assert_eq!(key(ErrorKind::ExecutableFileBusy), "error.io-in-use");
    assert_eq!(key(ErrorKind::Interrupted), "error.io");
    // An `Error::Io` says its kind the same way, in the CLI and MCP too.
    let missing = Error::Io(IoError::new(ErrorKind::NotFound, "missing.md"));
    assert_eq!(missing.text().key(), "error.io-not-found");
    assert_eq!(
        missing.to_string(),
        "a file or folder was not found: missing.md"
    );
    // The OS text stays, as the detail.
    let text = io(&IoError::new(ErrorKind::NotFound, "missing.md: not found"));
    assert_eq!(
        text.render_apart(Language::En).1.as_deref(),
        Some("missing.md: not found")
    );
    // Windows: a file another program holds open (32) or locked (33).
    let held = io(&IoError::from_raw_os_error(32)).key();
    assert_eq!(held == "error.io-in-use", cfg!(windows), "{held}");
}

/// A text read back from its JSON is the text written: its key and its arguments.
#[test]
fn a_text_reads_back_from_its_json() {
    let text = error_output_exists("/work/a.docx");
    let json = serde_json::to_value(&text).unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "key": "error.output-exists", "args": { "path": "/work/a.docx" } })
    );
    let read: Text = serde_json::from_value(json).unwrap();
    assert_eq!(read, text);
    assert_eq!(read.render(Language::Fr), "/work/a.docx existe déjà");
    let none: Text = serde_json::from_str(r#"{"key": "pdf.automation", "args": {}}"#).unwrap();
    assert_eq!(none, pdf_automation());
}

/// A key the catalog lacks, or an argument its message does not take, is refused: a text
/// is only ever one of the catalog.
#[test]
fn a_text_of_an_unknown_key_or_argument_is_refused() {
    let unknown = serde_json::from_str::<Text>(r#"{"key": "error.nope", "args": {}}"#);
    assert!(unknown.unwrap_err().to_string().contains("error.nope"));
    let argument = serde_json::from_str::<Text>(r#"{"key": "error.docx", "args": {"path": "a"}}"#);
    assert!(argument.unwrap_err().to_string().contains("path"));
}

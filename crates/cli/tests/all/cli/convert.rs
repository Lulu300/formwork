//! `formwork convert` between Markdown and Word: names, values, switches and errors.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use formwork_docx::parse_markdown;

use crate::cli::{SPEC, formwork};
use crate::common::{self, Home, reviewed_docx, template};

#[test]
fn convert_writes_the_named_output_and_reports_it() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let run = formwork(&home, &["convert", "spec.md", "--json"]);
    assert_ne!(run.code, 1, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["profile"], "corp");
    assert!(json["warnings"].is_array());
    let output = json["value"]["output"].as_str().unwrap();
    assert_eq!(Path::new(output), Path::new("./Spec-V1.09.docx"));
    assert!(home.work().join(output).is_file());

    let again = formwork(&home, &["convert", "spec.md"]);
    assert_eq!(again.code, 1);
    assert!(
        again.stderr.contains("Spec-V1.09.docx already exists"),
        "{}",
        again.stderr
    );
    assert!(again.stderr.contains("--force"), "{}", again.stderr);

    let forced = formwork(&home, &["convert", "spec.md", "--force"]);
    assert_ne!(forced.code, 1, "{}", forced.stderr);
    assert!(forced.stdout.trim_end().ends_with("Spec-V1.09.docx"));
}

#[test]
fn convert_takes_the_format_from_the_extension_of_the_output() {
    let home = Home::new();
    home.write("word.docx", template());
    let run = formwork(&home, &["convert", "word.docx", "-o", "out.html"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("convert it to Markdown first"),
        "{}",
        run.stderr
    );
    home.write("doc.md", "Body\n");
    let run = formwork(
        &home,
        &["convert", "doc.md", "--to", "docx", "-o", "out.pdf"],
    );
    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("must end in .docx"), "{}", run.stderr);
    assert!(!home.work().join("out.pdf").exists());
    assert!(!home.work().join("out.html").exists());
}

#[test]
fn convert_never_writes_over_its_input() {
    let home = Home::new();
    let input = home.write("same.md", SPEC);
    // The input under another name, whose extension is the output's.
    fs::hard_link(&input, home.work().join("same.docx")).unwrap();
    let run = formwork(&home, &["convert", "same.md", "-o", "same.docx", "--force"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("same.docx is the input file"),
        "{}",
        run.stderr
    );
    assert_eq!(fs::read_to_string(input).unwrap(), SPEC);
}

#[test]
fn convert_sets_values_and_writes_them_back() {
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let run = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "title=New title",
            "--write-back",
            "-o",
            "out.docx",
        ],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert!(home.work().join("out.docx").is_file());
    let text = fs::read_to_string(&input).unwrap();
    assert!(text.starts_with("---\ntitle: New title\n"), "{text}");
    assert!(text.ends_with("---\n\nBody\n"), "{text}");

    let bad = formwork(&home, &["convert", "spec.md", "--set", "no-equals"]);
    assert_eq!(bad.code, 1);
    assert!(bad.stderr.contains("KEY=VALUE"), "{}", bad.stderr);

    // TPL-41: a field with one value given twice is refused before anything is written.
    let twice = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "title=A",
            "--set",
            "title=B",
            "--write-back",
            "-o",
            "twice.docx",
        ],
    );
    assert_eq!(twice.code, 1);
    assert!(twice.stderr.contains("`title`"), "{}", twice.stderr);
    assert!(!home.work().join("twice.docx").exists());
    assert_eq!(fs::read_to_string(&input).unwrap(), text);

    // A field with several values takes one per `--set`.
    let mut corp = common::corp_profile();
    corp.fields["access"].multiple = true;
    home.store().save(&common::package(corp)).unwrap();
    let both = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "access=Internal",
            "--set",
            "access=Public",
            "-o",
            "both.docx",
        ],
    );
    assert_ne!(both.code, 1, "{}", both.stderr);
    let xml = document_xml(&home.work().join("both.docx"));
    assert!(
        xml.contains("Internal</w:t><w:br/><w:t") && xml.contains(">Public<"),
        "{xml}"
    );
}

/// A Markdown file that cannot be written, read-only or held by another program, is left
/// as it is: the output stays, `input_updated` is `false`, ENC-06 warns and the exit code
/// is 2.
#[test]
fn enc_06_a_source_that_cannot_be_written_keeps_the_outputs() {
    let home = Home::new();
    let input = home.write("spec.md", SPEC);
    let refused = |output: &str| {
        let run = formwork(
            &home,
            &[
                "convert",
                "spec.md",
                "--set",
                "title=New",
                "--write-back",
                "--json",
                "-o",
                output,
            ],
        );
        assert_eq!(run.code, 2, "{}", run.stderr);
        let json = run.json();
        assert_eq!(json["value"]["input_updated"], false, "{json}");
        let warning = &json["warnings"][0];
        assert_eq!(warning["id"], "ENC-06", "{json}");
        assert!(
            warning["message"]
                .as_str()
                .unwrap()
                .contains("cannot be written"),
            "{json}"
        );
        assert!(home.work().join(output).is_file());
        assert_eq!(fs::read_to_string(&input).unwrap(), SPEC);
    };

    let mut permissions = fs::metadata(&input).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&input, permissions.clone()).unwrap();
    // Running as root, permissions do not stop a write.
    if fs::OpenOptions::new().write(true).open(&input).is_err() {
        refused("read-only.docx");
    }
    #[allow(
        clippy::permissions_set_readonly_false,
        reason = "only the test's private temporary input becomes writable again"
    )]
    permissions.set_readonly(false);
    fs::set_permissions(&input, permissions).unwrap();

    // A program that shares reads only, as Windows lets one do.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&input)
            .unwrap();
        refused("held.docx");
    }
}

/// `--set version=…` equal to the version the cover shows, the highest `history` one, is
/// written back all the same (FMT-10).
#[test]
fn fmt_10_a_version_set_to_the_shown_one_is_written_back() {
    let home = Home::new();
    let source = "---\ntitle: Spec\nversion: \"1.00\"\nprofile: corp\nhistory:\n  - { version: \"1.00\", date: 2026-11-02 }\n  - { version: \"1.01\", date: 2026-11-04 }\n---\n\nBody\n";
    let input = home.write("wb.md", source);
    let run = formwork(
        &home,
        &["convert", "wb.md", "--set", "version=1.01", "--write-back"],
    );
    assert_ne!(run.code, 1, "{}", run.stderr);
    assert!(!run.stderr.contains("FMT-10"), "{}", run.stderr);
    let text = fs::read_to_string(input).unwrap();
    assert_eq!(
        text,
        source.replace("version: \"1.00\"\nprofile", "version: \"1.01\"\nprofile")
    );
}

#[test]
fn missing_required_fields_exit_with_1() {
    let home = Home::new();
    home.write("doc.md", "---\nprofile: corp\n---\nBody\n");
    let run = formwork(&home, &["convert", "doc.md", "--json"]);
    assert_eq!(run.code, 1);
    assert_eq!(run.json()["error"], "missing required fields: title");

    let allowed = formwork(&home, &["convert", "doc.md", "--allow-missing"]);
    assert_eq!(allowed.code, 2, "{}", allowed.stderr);
    assert!(
        allowed
            .stderr
            .contains("TPL-01: required field title has no value"),
        "{}",
        allowed.stderr
    );
}

#[test]
fn convert_arguments_are_checked() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    home.write("doc.docx", template());
    for args in [
        &["convert", "spec.md", "--to", "html"][..],
        &["convert", "spec.md", "--pdf-engine", "typst"],
        &["convert", "spec.md", "--to", "md"],
        // The PDF refusals name LibreOffice: were one let through, it would not reach Word.
        &[
            "convert",
            "spec.md",
            "--to",
            "pdf,md",
            "--pdf-engine",
            "libreoffice",
        ],
        &[
            "convert",
            "doc.docx",
            "--to",
            "docx,pdf",
            "--pdf-engine",
            "libreoffice",
        ],
        &[
            "convert",
            "spec.md",
            "--to",
            "docx,pdf",
            "-o",
            "x.pdf",
            "--pdf-engine",
            "libreoffice",
        ],
        &[
            "convert",
            "spec.md",
            "--to",
            "pdf",
            "-o",
            "x.docx",
            "--pdf-engine",
            "libreoffice",
        ],
    ] {
        let run = formwork(&home, args);
        assert_eq!(run.code, 1, "{args:?}: {}", run.stderr);
        assert!(!run.stderr.is_empty());
    }
    let run = formwork(&home, &["convert", "spec.md", "--to", "md", "--json"]);
    assert!(
        run.json()["error"]
            .as_str()
            .unwrap()
            .contains("already Markdown"),
        "{}",
        run.stdout
    );
}

#[test]
fn on_existing_keeps_both_replaces_or_fails() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    assert_eq!(formwork(&home, &["convert", "spec.md"]).code, 0);
    let run = formwork(&home, &["convert", "spec.md", "--on-existing", "keep-both"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        Path::new(run.stdout.trim_end()),
        Path::new("./Spec-V1.09_2.docx")
    );
    let run = formwork(&home, &["convert", "spec.md", "--on-existing", "replace"]);
    assert_eq!(
        Path::new(run.stdout.trim_end()),
        Path::new("./Spec-V1.09.docx")
    );
    let run = formwork(&home, &["convert", "spec.md", "--on-existing", "fail"]);
    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("--on-existing keep-both"),
        "{}",
        run.stderr
    );
    let both = ["convert", "spec.md", "--force", "--on-existing", "fail"];
    assert_eq!(formwork(&home, &both).code, 1);
}

#[test]
fn a_request_that_cannot_run_exits_with_1() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let run = formwork(&home, &["convert", "spec.md", "--to", "md", "--json"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.json()["error"],
        "spec.md is already Markdown; it converts to a Word document"
    );
}

#[test]
fn docx_to_markdown_prints_and_reports_the_review_file() {
    let home = Home::new();
    home.write("report.docx", reviewed_docx());
    let review = home.work().join("report.review.md");

    let run = formwork(&home, &["convert", "report.docx"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout.lines().count(), 2, "{}", run.stdout);
    assert!(run.stdout.contains("report.review.md"), "{}", run.stdout);
    assert!(review.is_file());

    let json = formwork(&home, &["convert", "report.docx", "--force", "--json"]);
    assert_eq!(json.json()["value"]["review"], "report.review.md");
}

#[test]
fn set_values_come_back_after_docx_to_markdown() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let there = formwork(
        &home,
        &[
            "convert",
            "spec.md",
            "--set",
            "title=Given",
            "-o",
            "out.docx",
        ],
    );
    assert_ne!(there.code, 1, "{}", there.stderr);
    let back = formwork(&home, &["convert", "out.docx"]);
    assert_ne!(back.code, 1, "{}", back.stderr);
    let text = fs::read_to_string(home.work().join("out.md")).unwrap();
    assert!(text.starts_with("---\ntitle: Given\n"), "{text}");
}

#[test]
fn a_basic_conversion_with_the_built_in_default_exits_with_0() {
    let home = Home::new();
    fs::remove_file(home.root().join("profiles/default.formwork-profile")).unwrap();
    // No front matter: the first heading is the title (HDG-05); empty optional fields
    // are cleared silently.
    home.write("notes.md", "# Notes\n\nBody\n");
    let run = formwork(&home, &["convert", "notes.md"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stderr, "");
    let back = formwork(&home, &["convert", "notes.docx", "-o", "back.md"]);
    assert_eq!(back.code, 0, "{}", back.stderr);
    // The title goes back to the heading it came from.
    let text = fs::read_to_string(home.work().join("back.md")).unwrap();
    assert_eq!(text, "# Notes\n\nBody\n");
}

#[test]
fn convert_takes_the_variant_language() {
    let home = Home::new();
    home.write("spec.md", SPEC);
    let run = formwork(&home, &["convert", "spec.md", "--lang", "de", "--json"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    let json = run.json();
    assert_eq!(json["value"]["lang"], "en");
    assert_eq!(json["warnings"][0]["id"], "PRF-03");
}

/// `formwork convert demo.md` then `formwork convert demo.docx -o back.md` keeps the document.
#[test]
fn fixtures_round_trip_through_the_binary() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ftr");
    for name in ["FTR-06-lists", "FTR-09-table", "FTR-11-image"] {
        let home = Home::new();
        let source = fs::read_to_string(fixtures.join(name).join("input.md")).unwrap();
        home.write("demo.md", &source);
        let images = fixtures.join(name).join("images");
        if images.is_dir() {
            for entry in fs::read_dir(images).unwrap() {
                let path = entry.unwrap().path();
                home.write(
                    &format!("images/{}", path.file_name().unwrap().to_string_lossy()),
                    fs::read(&path).unwrap(),
                );
            }
        }

        let there = formwork(&home, &["convert", "demo.md"]);
        assert_ne!(there.code, 1, "{name}: {}", there.stderr);
        let back = formwork(&home, &["convert", "demo.docx", "-o", "back.md"]);
        assert_ne!(back.code, 1, "{name}: {}", back.stderr);
        let back = fs::read_to_string(home.work().join("back.md")).unwrap();
        assert_eq!(
            parse_markdown(&back).value,
            parse_markdown(&source).value,
            "{name}: {back}"
        );
    }
}

/// The text of `word/document.xml` in a DOCX file.
fn document_xml(docx: &Path) -> String {
    let mut archive = zip::ZipArchive::new(fs::File::open(docx).unwrap()).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    xml
}

#[test]
fn typography_off_skips_every_rule_for_one_conversion() {
    let home = Home::new();
    let quoted =
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\"Body\" isn't here...\n";
    home.write("quoted.md", quoted);
    // `corp` is an English variant: the English defaults apply.
    let on = formwork(&home, &["convert", "quoted.md", "-o", "on.docx"]);
    assert_ne!(on.code, 1, "{}", on.stderr);
    assert!(document_xml(&home.work().join("on.docx")).contains("“Body” isn’t here…"));
    let off = formwork(
        &home,
        &[
            "convert",
            "quoted.md",
            "-o",
            "off.docx",
            "--typography",
            "off",
        ],
    );
    assert_ne!(off.code, 1, "{}", off.stderr);
    let xml = document_xml(&home.work().join("off.docx"));
    assert!(xml.contains("&quot;Body&quot; isn&apos;t here..."), "{xml}");
}

/// `--math` and `--mermaid` win over the front matter for one conversion; the DOCX records
/// them, so converting it back shows the `formwork:` keys (MTH-01, MER-01).
#[test]
fn mth_01_mer_01_math_and_mermaid_switch_for_one_conversion() {
    let home = Home::new();
    let source = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\nformwork:\n  math: false\n---\n\n\
                  Area $a^2$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
    let input = home.write("doc.md", source);
    let args = ["convert", "doc.md", "-o", "out.docx", "--math", "on"];
    let run = formwork(&home, &[&args[..], &["--mermaid", "off"]].concat());
    // The code block warns TPL-15 only: no MER warning.
    assert_eq!(run.code, 2, "{}", run.stderr);
    assert!(!run.stderr.contains("MER-"), "{}", run.stderr);
    let xml = document_xml(&home.work().join("out.docx"));
    assert!(xml.contains("<m:oMath"), "{xml}");
    assert!(!xml.contains("<pic:pic"), "{xml}");
    assert_eq!(fs::read_to_string(&input).unwrap(), source);

    let back = formwork(&home, &["convert", "out.docx", "-o", "back.md"]);
    assert_ne!(back.code, 1, "{}", back.stderr);
    let markdown = fs::read_to_string(home.work().join("back.md")).unwrap();
    let head = "formwork:\n  math: true\n  mermaid: false\n";
    assert!(markdown.contains(head), "{markdown}");
    assert!(markdown.contains("Area $a^2$."), "{markdown}");
    assert!(
        markdown.contains("```mermaid\ngraph TD\n  A-->B\n```"),
        "{markdown}"
    );

    let wrong = formwork(&home, &["convert", "doc.md", "--math", "maybe"]);
    assert_eq!(wrong.code, 1, "{}", wrong.stderr);
    assert!(wrong.stderr.contains("--math"), "{}", wrong.stderr);
}

/// With a profile that turns math and Mermaid off, the request turns them on, and so does
/// the front matter when the request leaves them unset (MTH-01, MER-01).
#[test]
fn mth_01_mer_01_the_request_and_the_front_matter_win_over_the_profile() {
    let home = Home::new();
    let mut corp = common::corp_profile();
    corp.options.math = Some(false);
    corp.options.mermaid = Some(false);
    home.store().save(&common::package(corp)).unwrap();
    let head = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n";
    let body = "---\n\nArea $a^2$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
    let convert = |name: &str, source: String, args: &[&str]| {
        home.write(name, source);
        let output = name.replace(".md", ".docx");
        let run = formwork(&home, &[&["convert", name, "-o", &output], args].concat());
        assert_ne!(run.code, 1, "{}", run.stderr);
        document_xml(&home.work().join(output))
    };

    let profile = convert("profile.md", format!("{head}{body}"), &[]);
    assert!(!profile.contains("<m:oMath") && !profile.contains("<pic:pic"));
    let on = ["--math", "on", "--mermaid", "on"];
    let request = convert("request.md", format!("{head}{body}"), &on);
    assert!(request.contains("<m:oMath") && request.contains("<pic:pic"));
    let document = format!("{head}formwork:\n  math: true\n  mermaid: true\n{body}");
    let document = convert("document.md", document, &[]);
    assert!(document.contains("<m:oMath") && document.contains("<pic:pic"));
}

/// TXT-12: control characters in front matter values and link targets become U+FFFD in
/// every part (properties, bound fields, headers, relationships), so each one stays
/// well-formed, with one warning that lists each character once.
#[test]
fn txt_12_control_characters_of_fields_and_links_keep_every_part_well_formed() {
    let home = Home::new();
    home.write(
        "ctl.md",
        "---\ntitle: \"A\\x01B\\x0bC\"\nauthor: \"S\\x02\"\n---\n\n# Head\n\n\
         [Body](https://example.com/a&#1;b).\n",
    );
    // Exit 2: written, with warnings.
    let run = formwork(&home, &["convert", "ctl.md", "--to", "docx"]);
    assert_eq!(run.code, 2, "{}", run.stderr);
    let listed: Vec<_> = run
        .stderr
        .lines()
        .filter(|l| l.starts_with("TXT-12"))
        .collect();
    assert_eq!(listed.len(), 1, "{}", run.stderr);
    assert!(
        listed[0].ends_with("U+0001, U+0002, U+000B"),
        "{}",
        listed[0]
    );
    let xml_char = |c: char| (c >= ' ' || matches!(c, '\t' | '\n' | '\r')) && c != '\u{FFFE}';
    for (name, data) in docx_parts(&home.work().join("ctl.docx")) {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = String::from_utf8(data).expect("UTF-8 part");
            assert!(
                text.chars().all(xml_char),
                "{name} holds a character XML forbids"
            );
        }
    }
    let back = formwork(&home, &["convert", "ctl.docx", "-o", "back.md"]);
    assert_ne!(back.code, 1, "{}", back.stderr);
}

/// The parts of a DOCX file, by name.
fn docx_parts(docx: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(fs::File::open(docx).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut data = Vec::new();
            std::io::Read::read_to_end(&mut file, &mut data).unwrap();
            (file.name().unwrap().into_owned(), data)
        })
        .collect()
}

#[test]
fn layout_off_gives_the_output_of_a_profile_with_the_layout_disabled() {
    let home = Home::new();
    home.write(
        "table.md",
        "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\
         | Key | Value |\n|---|---|\n| a | a longer value |\n",
    );
    let convert = |output: &str, extra: &[&str]| {
        let args = [&["convert", "table.md", "-o", output], extra].concat();
        let run = formwork(&home, &args);
        assert_ne!(run.code, 1, "{}", run.stderr);
        docx_parts(&home.work().join(output))
    };
    let on = convert("on.docx", &[]);
    let off = convert("off.docx", &["--layout", "off"]);
    // Tables fit their content by default; off spans the page as in 3.0.
    assert_ne!(on["word/document.xml"], off["word/document.xml"]);
    home.write("off.yaml", "layout:\n  enabled: false\n");
    let saved = formwork(&home, &["profile", "save", "corp", "--mapping", "off.yaml"]);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let disabled = convert("disabled.docx", &[]);
    // Every part byte for byte, but the conversion time in the document properties and the
    // profile hash in the embedded record, which counts the layout.
    let hash = regex::Regex::new(r"hash&quot;:&quot;[0-9a-f]+").unwrap();
    let content = |parts: BTreeMap<String, Vec<u8>>| {
        let mut parts = parts;
        assert!(parts.remove("docProps/core.xml").is_some());
        let record = parts.get_mut("customXml/item1.xml").unwrap();
        let text = String::from_utf8(record.clone()).unwrap();
        assert!(hash.is_match(&text), "{text}");
        *record = hash.replace(&text, "hash").into_owned().into_bytes();
        parts
    };
    let disabled = content(disabled);
    assert_eq!(content(off), disabled);
    assert_eq!(
        content(convert("again.docx", &["--layout", "off"])),
        disabled
    );
}

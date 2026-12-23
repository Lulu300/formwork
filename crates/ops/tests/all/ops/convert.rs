//! Conversions: the profile and variant they pick, the files they write and what they refuse.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use formwork_core::FamilyPackage;
use formwork_core::profile::ProfileStore;
use formwork_ops::{
    ConvertRequest, DocumentChoice, Error, Format, OnExisting, Part, PdfEngine, convert,
    document_choice, document_profile, import_profiles, output_paths,
};

use crate::common::{self, CORP, Home, pixel_png, plain_docx, reviewed_docx, template};
use crate::ops::{SPEC_FR, already_exists, converted, ids, install_bilingual, request, usage};
use crate::pdf::install_themed_profile;

#[test]
fn markdown_output_is_named_from_the_output_name_pattern() {
    let home = Home::new();
    let input = home.write(
        "spec.md",
        "---\ntitle: \"Spec: billing\"\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let out = converted(&home, &request(&input));
    // The name is cleaned: spaces become `_`, the colon goes.
    assert_eq!(out.value.output, home.work().join("Spec_billing-V1.2.docx"));
    assert!(out.value.output.is_file());
    assert_eq!(out.value.profile, CORP);
    assert!(out.value.images.is_empty());
}

#[test]
fn a_pattern_key_without_value_names_the_output_after_the_input() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let out = converted(&home, &request(&input));
    assert_eq!(out.value.output, home.work().join("spec.docx"));
    assert!(ids(&out).contains(&"PRF-02"), "{:?}", out.warnings);
}

#[test]
fn explicit_values_fill_the_output_name() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let mut request = request(&input);
    request.values.insert("version".into(), "2.0".into());
    let out = converted(&home, &request);
    assert_eq!(out.value.output, home.work().join("Spec-V2.0.docx"));
}

#[test]
fn markdown_profile_is_explicit_then_front_matter_then_default() {
    let home = Home::new();
    let input = home.write(
        "a.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let plain = home.write("b.md", "Body\n");

    let mut explicit = request(&input);
    explicit.profile = Some("default".into());
    explicit.output = Some(home.work().join("explicit.docx"));
    assert_eq!(converted(&home, &explicit).value.profile, "default");
    assert_eq!(converted(&home, &request(&input)).value.profile, CORP);
    assert_eq!(converted(&home, &request(&plain)).value.profile, "default");

    let mut unknown = request(&input);
    unknown.profile = Some("nope".into());
    assert!(matches!(
        convert(&home.store(), &unknown),
        Err(Error::ProfileNotFound(id)) if id == "nope"
    ));
}

#[test]
fn docx_profile_is_explicit_then_embedded_then_default() {
    let home = Home::new();
    let input = home.write(
        "doc.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let docx = converted(&home, &request(&input)).value.output;

    let mut back = request(&docx);
    back.output = Some(home.work().join("embedded.md"));
    assert_eq!(converted(&home, &back).value.profile, CORP);

    back.output = Some(home.work().join("explicit.md"));
    back.profile = Some("default".into());
    assert_eq!(converted(&home, &back).value.profile, "default");

    // A plain Word file has no embedded profile.
    let plain = home.write("plain.docx", template());
    assert_eq!(converted(&home, &request(&plain)).value.profile, "default");
}

#[test]
fn a_docx_whose_profile_is_not_installed_is_read_with_default() {
    let home = Home::new();
    let input = home.write(
        "doc.md",
        "---\ntitle: T\nversion: \"1.0\"\nprofile: corp\n---\nBody\n",
    );
    let docx = converted(&home, &request(&input)).value.output;
    fs::remove_file(home.root().join("profiles/corp.formwork-profile")).unwrap();

    let out = converted(&home, &request(&docx));
    assert_eq!(out.value.profile, "default");
    assert_eq!(out.value.output, home.work().join("T-V1.0.md"));
    assert!(ids(&out).contains(&"WRD-09"), "{:?}", out.warnings);
}

#[test]
fn existing_outputs_are_refused_unless_forced() {
    let home = Home::new();
    let input = home.write("doc.md", "Body\n");
    let output = home.work().join("doc.docx");
    fs::write(&output, b"keep me").unwrap();

    already_exists(convert(&home.store(), &request(&input)), &output);
    assert_eq!(fs::read(&output).unwrap(), b"keep me");

    let mut forced = request(&input);
    forced.force = true;
    converted(&home, &forced);
    assert_ne!(fs::read(&output).unwrap(), b"keep me");

    let back = home.work().join("doc.md");
    already_exists(convert(&home.store(), &request(&output)), &back);
}

#[test]
fn docx_to_markdown_writes_images_and_never_replaces_a_different_one() {
    let home = Home::new();
    home.write("pixel.png", pixel_png());
    let input = home.write("doc.md", "![Pixel](pixel.png)\n");
    let docx = converted(&home, &request(&input)).value.output;

    // Into another folder: the image is written at its original relative path.
    let mut back = request(&docx);
    back.output = Some(home.work().join("other/back.md"));
    let out = converted(&home, &back);
    let image = home.work().join("other/pixel.png");
    assert_eq!(out.value.images, std::slice::from_ref(&image));
    assert_eq!(fs::read(&image).unwrap(), pixel_png());
    assert!(
        fs::read_to_string(home.work().join("other/back.md"))
            .unwrap()
            .contains("![Pixel](pixel.png)")
    );

    // Same content already there: reused, not rewritten.
    back.output = Some(home.work().join("other/again.md"));
    assert!(converted(&home, &back).value.images.is_empty());

    // A different file at that path is never replaced (SPEC §9).
    fs::write(&image, b"edited on disk").unwrap();
    back.output = Some(home.work().join("other/third.md"));
    back.force = true;
    assert!(converted(&home, &back).value.images.is_empty());
    assert_eq!(fs::read(&image).unwrap(), b"edited on disk");
}

#[test]
fn comments_and_tracked_changes_give_a_review_file_next_to_the_markdown() {
    let home = Home::new();
    let plain = home.write("plain.docx", plain_docx());
    let out = converted(&home, &request(&plain));
    assert_eq!(out.value.review, None);
    assert!(!home.work().join("plain.review.md").exists());

    let input = home.write("report.docx", reviewed_docx());
    let mut to = request(&input);
    to.output = Some(home.work().join("out/notes.md"));
    let out = converted(&home, &to);
    let review = home.work().join("out/notes.review.md");
    assert_eq!(out.value.review, Some(review.clone()));
    assert!(!ids(&out).contains(&"WRD-01"));
    let text = fs::read_to_string(&review).unwrap();
    assert!(text.starts_with("---\nsource: report.docx\nextracted: 20"));
    assert!(text.contains("| 1 | insert | Marie Martin | 2026-10-20 | \"added\" |"));
    // The Markdown body is the accepted text.
    assert!(
        fs::read_to_string(home.work().join("out/notes.md"))
            .unwrap()
            .contains("Plain added")
    );
}

#[test]
fn an_existing_review_file_is_replaced_only_with_force_and_nothing_is_written_before() {
    let home = Home::new();
    let input = home.write("report.docx", reviewed_docx());
    let review = home.write("report.review.md", "keep me");

    already_exists(convert(&home.store(), &request(&input)), &review);
    assert_eq!(fs::read(&review).unwrap(), b"keep me");
    assert!(!home.work().join("report.md").exists());

    let mut forced = request(&input);
    forced.force = true;
    converted(&home, &forced);
    assert_ne!(fs::read(&review).unwrap(), b"keep me");
}

#[test]
fn an_older_review_file_is_left_alone_when_the_docx_has_no_review() {
    let home = Home::new();
    let input = home.write("report.docx", plain_docx());
    let review = home.write("report.review.md", "old");
    let out = converted(&home, &request(&input));
    assert_eq!(out.value.review, None);
    assert_eq!(fs::read(&review).unwrap(), b"old");
}

#[test]
fn the_input_is_never_an_output_even_with_force() {
    let home = Home::new();
    let original = "---\ntitle: T\n---\nBody\n";
    let markdown = home.write("same.md", original);
    let docx = home.write("same.docx", template());
    // Under its own name, another spelling of it, or a hard link with any extension.
    fs::hard_link(&markdown, home.work().join("link.docx")).unwrap();
    for (input, name, other) in [
        (&markdown, "same.md", Format::Docx),
        (&markdown, "./same.md", Format::Docx),
        (&markdown, "link.docx", Format::Docx),
        (&docx, "same.docx", Format::Md),
    ] {
        for to in [vec![], vec![other], vec![Format::Pdf]] {
            for on_existing in [OnExisting::Replace, OnExisting::KeepBoth] {
                let mut same = request(input);
                same.output = Some(home.work().join(name));
                same.on_existing = on_existing;
                same.to.clone_from(&to);
                usage(convert(&home.store(), &same), "is the input file");
            }
        }
    }
    assert_eq!(fs::read_to_string(&markdown).unwrap(), original);
    assert_eq!(fs::read(&docx).unwrap(), template());
}

#[test]
fn missing_required_fields_fail_and_write_nothing() {
    let home = Home::new();
    let input = home.write("doc.md", "---\nprofile: corp\n---\nBody\n");
    let mut strict = request(&input);
    strict.allow_missing = false;
    strict.write_back = true;
    strict.values.insert("client".into(), "ACME".into());
    assert!(matches!(
        convert(&home.store(), &strict),
        Err(Error::MissingFields(keys)) if keys == ["title"]
    ));
    assert_eq!(fs::read_dir(home.work()).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "---\nprofile: corp\n---\nBody\n"
    );
}

#[test]
fn unsupported_inputs_and_directions_fail() {
    let home = Home::new();
    for name in ["notes.txt", "legacy.doc", "no-extension"] {
        let input = home.write(name, "x");
        assert!(
            matches!(
                convert(&home.store(), &request(&input)),
                Err(Error::Unsupported(_))
            ),
            "{name}"
        );
    }
    let input = home.write("doc.md", "Body\n");
    let mut same = request(&input);
    same.to = vec![Format::Md];
    usage(convert(&home.store(), &same), "doc.md is already Markdown");
    usage(output_paths(&home.store(), &same), "already Markdown");
    let docx = home.write("doc.docx", template());
    let mut same = request(&docx);
    same.to = vec![Format::Docx];
    usage(convert(&home.store(), &same), "is already a Word document");
}

#[test]
fn a_package_exported_by_2_0_0_imports_and_converts() {
    let home = Home::new();
    let old = home.write("corp.formwork-profile", common::corp_format_1());
    let store = ProfileStore::new(home.root().join("fresh"));
    import_profiles(&store, &old, &BTreeMap::new()).unwrap();
    let imported = store.load(CORP).unwrap().family;
    assert_eq!(imported.id, CORP);
    assert_eq!(imported.variants.keys().collect::<Vec<_>>(), ["und"]);
    // Imported profiles are stored in format 2.
    let stored = fs::read(home.root().join("fresh/corp.formwork-profile")).unwrap();
    assert_eq!(FamilyPackage::from_bytes(&stored).unwrap().family, imported);

    let input = home.write("spec.md", SPEC_FR);
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(out.value.output, home.work().join("Spec-V1.0.docx"));
    assert_eq!(
        (out.value.profile.as_str(), out.value.lang.as_str()),
        (CORP, "und")
    );
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn a_format_1_file_in_the_store_converts_and_is_never_rewritten() {
    let home = Home::new();
    let format_1 = common::corp_format_1();
    let path = home.root().join("profiles/corp.formwork-profile");
    fs::write(&path, &format_1).unwrap();
    let input = home.write("spec.md", SPEC_FR);
    let docx = converted(&home, &request(&input)).value.output;
    let back = converted(&home, &request(&docx));
    assert_eq!(back.value.profile, CORP);
    assert_eq!(fs::read(&path).unwrap(), format_1);
}

#[test]
fn wrd_09_a_docx_made_with_a_format_1_profile_reads_back_with_it() {
    let home = Home::new();
    fs::write(
        home.root().join("profiles/corp.formwork-profile"),
        common::corp_format_1(),
    )
    .unwrap();
    let input = home.write("spec.md", SPEC_FR);
    let docx = converted(&home, &request(&input)).value.output;
    // A file made by 2.0.0 records the profile without a variant language.
    let old = common::rewrite_parts(fs::read(&docx).unwrap(), |name, data| {
        Some(if name.starts_with("customXml/item") {
            data.replace(",&quot;lang&quot;:&quot;und&quot;", "")
        } else {
            data
        })
    });
    let reference = formwork_docx::read_metadata(&old)
        .unwrap()
        .unwrap()
        .profile
        .unwrap();
    assert_eq!((reference.id.as_str(), reference.lang), (CORP, None));
    let old_path = home.write("old.docx", old);
    let back = converted(&home, &request(&old_path));
    assert_eq!(back.value.profile, CORP);
    assert!(
        back.warnings.iter().all(|w| w.id != "WRD-09"),
        "{:?}",
        back.warnings
    );
}

#[test]
fn the_variant_is_the_asked_language_then_the_document_one_then_the_default() {
    let home = Home::new();
    install_bilingual(&home);
    let lang_of = |request: &ConvertRequest| converted(&home, request).value.lang;

    // 4. Nothing asked: the default variant.
    let plain = home.write("plain.md", "---\nprofile: duo\n---\nBody\n");
    assert_eq!(lang_of(&request(&plain)), "fr");
    // 2. The front matter `lang`, by primary subtag.
    let english = home.write("english.md", "---\nprofile: duo\nlang: en-GB\n---\nBody\n");
    let mut asked = request(&english);
    asked.output = Some(home.work().join("english.docx"));
    assert_eq!(lang_of(&asked), "en");
    // 1. The caller's language wins over the front matter.
    let mut explicit = request(&english);
    explicit.lang = Some("fr".into());
    explicit.output = Some(home.work().join("explicit.docx"));
    assert_eq!(lang_of(&explicit), "fr");

    // 3. A DOCX: the variant it records, even against its front matter `lang`.
    assert_eq!(lang_of(&request(&home.work().join("explicit.docx"))), "fr");
    let mut back = request(&home.work().join("english.docx"));
    back.output = Some(home.work().join("english-back.md"));
    assert_eq!(lang_of(&back), "en");
    back.lang = Some("fr".into());
    back.output = Some(home.work().join("again.md"));
    assert_eq!(lang_of(&back), "fr");
}

#[test]
fn prf_03_a_language_the_profile_lacks_gives_the_default_variant_and_a_warning() {
    let home = Home::new();
    install_bilingual(&home);
    let german = home.write("german.md", "---\nprofile: duo\nlang: de-DE\n---\nBody\n");
    let out = converted(&home, &request(&german));
    assert_eq!(out.value.lang, "fr");
    assert_eq!(ids(&out), ["PRF-03"]);
    assert!(
        out.warnings[0].message.contains("de-DE"),
        "{:?}",
        out.warnings
    );

    let mut explicit = request(&german);
    explicit.lang = Some("it".into());
    explicit.force = true;
    let out = converted(&home, &explicit);
    assert_eq!((out.value.lang.as_str(), ids(&out)), ("fr", vec!["PRF-03"]));

    // A profile with one variant has no choice: the document's language does not warn,
    // an explicit one does.
    let single = home.write(
        "single.md",
        "---\nprofile: corp\nlang: de\ntitle: T\n---\nBody\n",
    );
    let out = converted(&home, &request(&single));
    assert!(!ids(&out).contains(&"PRF-03"), "{:?}", ids(&out));
    let mut explicit = request(&single);
    explicit.lang = Some("de".into());
    explicit.force = true;
    assert!(ids(&converted(&home, &explicit)).contains(&"PRF-03"));
}

#[test]
fn wrd_09_a_plain_docx_converts_with_the_built_in_default() {
    let home = Home::new();
    let input = home.write("plain.docx", plain_docx());
    // An empty store: the built-in default, whose body start is a marker.
    let store = ProfileStore::new(home.root().join("empty"));
    let out = convert(&store, &request(&input)).unwrap();
    assert_eq!(out.value.profile, "default");
    assert_eq!(out.value.lang, "en");
    let markdown = fs::read_to_string(&out.value.output).unwrap();
    assert_eq!(markdown, "Plain text.\n");
    let wrd_09: Vec<_> = out.warnings.iter().filter(|w| w.id == "WRD-09").collect();
    assert_eq!(wrd_09.len(), 1, "{:?}", out.warnings);
    assert!(
        !wrd_09[0].message.contains("template"),
        "{}",
        wrd_09[0].message
    );
}

#[test]
fn output_paths_are_the_paths_convert_writes() {
    let home = Home::new();
    let input = home.write("spec.md", "---\ntitle: Spec\nprofile: corp\n---\nBody\n");
    let mut there = request(&input);
    there.values.insert("version".into(), "2.0".into());
    let planned = output_paths(&home.store(), &there).unwrap();
    assert_eq!(planned, [home.work().join("Spec-V2.0.docx")]);
    assert!(!planned[0].exists());
    assert_eq!(converted(&home, &there).value.output, planned[0]);

    let back = request(&planned[0]);
    let planned = output_paths(&home.store(), &back).unwrap();
    assert_eq!(planned, [home.work().join("Spec-V2.0.md")]);
    assert_eq!(converted(&home, &back).value.output, planned[0]);
}

#[test]
fn output_paths_list_the_document_then_the_pdf_for_every_format_choice() {
    let home = Home::new();
    let markdown = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let word = home.write("report.docx", plain_docx());
    let (docx, md, pdf) = (Format::Docx, Format::Md, Format::Pdf);
    // The input, the formats asked for, the output named, and the files expected.
    type Case<'a> = (&'a Path, Vec<Format>, Option<&'a str>, &'a [&'a str]);
    let cases: [Case; 16] = [
        (&markdown, vec![], None, &["Spec-V1.2.docx"]),
        (&markdown, vec![docx], None, &["Spec-V1.2.docx"]),
        (&markdown, vec![pdf], None, &["Spec-V1.2.pdf"]),
        (
            &markdown,
            vec![pdf, docx],
            None,
            &["Spec-V1.2.docx", "Spec-V1.2.pdf"],
        ),
        (&markdown, vec![], Some("out/a.docx"), &["out/a.docx"]),
        (&markdown, vec![docx], Some("out/a.docx"), &["out/a.docx"]),
        (&markdown, vec![pdf], Some("out/a.pdf"), &["out/a.pdf"]),
        (
            &markdown,
            vec![docx, pdf],
            Some("out/a.docx"),
            &["out/a.docx", "out/a.pdf"],
        ),
        (&word, vec![], None, &["report.md"]),
        (&word, vec![md], None, &["report.md"]),
        (&word, vec![pdf], None, &["report.pdf"]),
        (&word, vec![pdf, md], None, &["report.md", "report.pdf"]),
        (&word, vec![], Some("out/b.md"), &["out/b.md"]),
        (&word, vec![md], Some("out/b.md"), &["out/b.md"]),
        (&word, vec![pdf], Some("out/b.pdf"), &["out/b.pdf"]),
        (
            &word,
            vec![md, pdf],
            Some("out/b.md"),
            &["out/b.md", "out/b.pdf"],
        ),
    ];
    for (input, to, output, expected) in cases {
        let mut asked = request(input);
        asked.to = to.clone();
        asked.output = output.map(|name| home.work().join(name));
        let expected: Vec<_> = expected.iter().map(|name| home.work().join(name)).collect();
        assert_eq!(
            output_paths(&home.store(), &asked).unwrap(),
            expected,
            "{input:?} {to:?} {output:?}"
        );
    }
}

#[test]
fn output_dir_moves_the_default_outputs_and_keeps_their_names_and_warnings() {
    let home = Home::new();
    let store = home.store();
    let folder = home.root().join("chosen");
    let markdown = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\nBody\n",
    );
    let mut asked = request(&markdown);
    asked.to = vec![Format::Docx, Format::Pdf];
    asked.output_dir = Some(folder.clone());
    assert_eq!(
        output_paths(&store, &asked).unwrap(),
        [folder.join("Spec-V1.2.docx"), folder.join("Spec-V1.2.pdf")]
    );

    // A pattern key without a value names the file after the input, and says so (PRF-02).
    let unversioned = home.write("draft.md", "---\ntitle: Draft\nprofile: corp\n---\nBody\n");
    let mut asked = request(&unversioned);
    asked.output_dir = Some(folder.clone());
    let out = converted(&home, &asked);
    assert_eq!(out.value.output, folder.join("draft.docx"));
    assert!(ids(&out).contains(&"PRF-02"), "{:?}", ids(&out));

    let word = home.write("report.docx", plain_docx());
    let mut asked = request(&word);
    asked.output_dir = Some(folder.clone());
    assert_eq!(
        converted(&home, &asked).value.output,
        folder.join("report.md")
    );

    // `output` wins.
    asked.output = Some(home.work().join("named.md"));
    assert_eq!(
        output_paths(&store, &asked).unwrap(),
        [home.work().join("named.md")]
    );
    assert_eq!(
        converted(&home, &asked).value.output,
        home.work().join("named.md")
    );
}

#[test]
fn document_profile_is_the_profile_the_document_names() {
    let home = Home::new();
    let named = home.write("named.md", "---\nprofile: corp\n---\nBody\n");
    assert_eq!(document_profile(&named).unwrap().as_deref(), Some(CORP));
    let unnamed = home.write("unnamed.md", "---\ntitle: Notes\n---\nBody\n");
    assert_eq!(document_profile(&unnamed).unwrap(), None);
    // Not installed: still the name the document gives, without falling back.
    let elsewhere = home.write("elsewhere.md", "---\nprofile: gone\n---\nBody\n");
    assert_eq!(
        document_profile(&elsewhere).unwrap().as_deref(),
        Some("gone")
    );

    let mut to_word = request(&named);
    to_word.values.insert("title".into(), "Named".into());
    let docx = converted(&home, &to_word).value.output;
    assert_eq!(document_profile(&docx).unwrap().as_deref(), Some(CORP));
    let plain = home.write("plain.docx", plain_docx());
    assert_eq!(document_profile(&plain).unwrap(), None);

    let text = home.write("notes.txt", "text");
    assert!(matches!(
        document_profile(&text),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn document_choice_tells_the_theme_and_the_pdf_source_the_front_matter_asks_for() {
    let home = Home::new();
    let themed = home.write(
        "themed.md",
        "---\nprofile: corp\nformwork:\n  theme: report\n  pdf: theme\n---\nBody\n",
    );
    let choice = document_choice(&themed).unwrap();
    assert_eq!(choice.profile.as_deref(), Some(CORP));
    assert_eq!(choice.theme.as_deref(), Some("report"));
    assert_eq!(choice.pdf, Some(Part::Theme));
    let word = home.write("word.md", "---\nformwork:\n  pdf: word\n---\nBody\n");
    assert_eq!(document_choice(&word).unwrap().pdf, Some(Part::Word));
    let office = home.write(
        "office.md",
        "---\nformwork:\n  pdf_engine: libreoffice\n---\nBody\n",
    );
    let office = document_choice(&office).unwrap();
    assert_eq!(office.pdf, Some(Part::Word));
    assert_eq!(office.pdf_engine, Some(PdfEngine::Libreoffice));
    let plain = home.write("plain.md", "Body\n");
    assert_eq!(document_choice(&plain).unwrap(), DocumentChoice::default());
}

/// Without `to`, the extension of `output` chooses the format, in any case of letters.
#[test]
fn the_extension_of_the_output_chooses_the_format() {
    let home = Home::new();
    let markdown = home.write("doc.md", "Body\n");
    let docx = home.write("word.docx", template());
    let cases: [(&Path, &str, &[u8]); 7] = [
        (&markdown, "a.DOCX", b"PK"),
        (&markdown, "b.pdf", b"%PDF"),
        (&markdown, "c.html", b"<!DOCTYPE"),
        (&markdown, "d.Htm", b"<!DOCTYPE"),
        (&docx, "e.md", b""),
        (&docx, "f.Markdown", b""),
        // No Word here: the theme refusal below tells the PDF was chosen.
        (&docx, "g.pdf", b""),
    ];
    for (input, name, start) in cases {
        let mut asked = request(input);
        asked.output = Some(home.work().join(name));
        // The built-in profile has no theme: the PDF and the web page use a built-in one.
        if input == markdown && !name.ends_with("DOCX") {
            asked.theme = Some("paper".parse().unwrap());
            asked.pdf_engine = Some(PdfEngine::Theme);
        }
        assert_eq!(
            output_paths(&home.store(), &asked).unwrap(),
            [home.work().join(name)]
        );
        if name.ends_with("pdf") {
            continue;
        }
        let out = converted(&home, &asked);
        assert_eq!(out.value.output, home.work().join(name));
        let written = fs::read(&out.value.output).unwrap();
        assert!(
            written
                .to_ascii_uppercase()
                .starts_with(&start.to_ascii_uppercase()),
            "{name}"
        );
    }
}

/// An output never holds another format than its extension says; a refusal writes nothing.
#[test]
fn an_output_whose_extension_names_another_format_is_refused() {
    use Format::{Docx, Html, Md, Pdf};
    let home = Home::new();
    let markdown = home.write("doc.md", "Body\n");
    let docx = home.write("word.docx", template());
    let cases: [(&Path, &[Format], &str, &str); 16] = [
        // Without `to`, as the same `to` does.
        (&markdown, &[], "x.md", "already Markdown"),
        (&docx, &[], "x.docx", "already a Word document"),
        (&docx, &[], "x.html", "convert it to Markdown first"),
        (&markdown, &[], "x.docm", "end in .docx"),
        (&docx, &[], "x.docm", "end in .md"),
        // With `to`.
        (&markdown, &[Docx], "x.pdf", "end in .docx"),
        (&markdown, &[Docx], "x.md", "end in .docx"),
        (&markdown, &[Docx], "x.DOCM", "end in .docx"),
        (&markdown, &[Docx, Pdf], "x.pdf", "end in .docx"),
        (&docx, &[Md], "x.pdf", "end in .md"),
        (&docx, &[Md], "x.htm", "end in .md"),
        (&markdown, &[Pdf], "x.docx", "end in .pdf"),
        (&markdown, &[Html], "x.pdf", "end in .html"),
        // A PDF or a web page needs its own extension.
        (&markdown, &[Pdf], "x.txt", "end in .pdf"),
        (&markdown, &[Html], "x", "end in .html"),
        (&docx, &[Pdf], "x", "end in .pdf"),
    ];
    for (input, to, name, needle) in cases {
        let mut asked = request(input);
        asked.to = to.to_vec();
        // A web page needs a theme, which the built-in profile does not have.
        if to == [Html] {
            asked.theme = Some("paper".parse().unwrap());
        }
        asked.output = Some(home.work().join("out").join(name));
        usage(convert(&home.store(), &asked), needle);
        usage(output_paths(&home.store(), &asked), needle);
    }
    assert!(!home.work().join("out").exists());

    // Nor does a document written with a PDF or a web page.
    install_themed_profile(&home, "themed", false);
    for (input, to, accepted) in [
        (&markdown, [Docx, Pdf], "end in .docx"),
        (&markdown, [Docx, Html], "end in .docx"),
        (&docx, [Md, Pdf], "end in .md"),
    ] {
        for name in ["notes.txt", "notes"] {
            let mut asked = request(input);
            asked.to = to.to_vec();
            // A Word document and a web page need a profile with both parts.
            if to.contains(&Html) {
                asked.profile = Some("themed".into());
            }
            asked.output = Some(home.work().join("out").join(name));
            usage(convert(&home.store(), &asked), accepted);
            usage(output_paths(&home.store(), &asked), accepted);
        }
    }
    assert!(!home.work().join("out").exists());

    // For a document alone, another extension or none stays accepted.
    for (input, name) in [
        (&markdown, "notes.txt"),
        (&markdown, "notes"),
        (&docx, "read.me"),
    ] {
        let mut asked = request(input);
        asked.output = Some(home.work().join(name));
        assert_eq!(
            converted(&home, &asked).value.output,
            home.work().join(name)
        );
    }
}

/// `formwork: theme` and a language without a Word template: the extension still chooses,
/// and a DOCX asked that way fails as `to` does (PRF-08).
#[test]
fn a_docx_output_needs_a_word_template() {
    let home = Home::new();
    let input = home.write("doc.md", "---\nformwork:\n  theme: paper\n---\nBody\n");
    let mut asked = request(&input);
    asked.output = Some(home.work().join("x.docx"));
    usage(convert(&home.store(), &asked), "paper");
    assert!(!asked.output.unwrap().exists());
}

/// The review file is an output too: a link to the input under its name stops the
/// conversion before anything is written.
#[test]
fn a_review_file_that_is_the_input_is_never_written() {
    let home = Home::new();
    let input = home.write("report.docx", reviewed_docx());
    let review = home.work().join("report.review.md");
    let refused = || {
        for on_existing in [OnExisting::Replace, OnExisting::Fail] {
            let mut asked = request(&input);
            asked.on_existing = on_existing;
            usage(convert(&home.store(), &asked), "is the input file");
        }
        assert_eq!(fs::read(&input).unwrap(), reviewed_docx());
        let mut left: Vec<_> = fs::read_dir(home.work())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["report.docx", "report.review.md"]);
    };
    fs::hard_link(&input, &review).unwrap();
    refused();
    #[cfg(unix)]
    {
        fs::remove_file(&review).unwrap();
        std::os::unix::fs::symlink(&input, &review).unwrap();
        refused();
    }

    // Without comments or changes no review file is written: the link is left alone.
    let plain = home.write("plain.docx", plain_docx());
    fs::hard_link(&plain, home.work().join("plain.review.md")).unwrap();
    let mut asked = request(&plain);
    asked.on_existing = OnExisting::Replace;
    assert_eq!(converted(&home, &asked).value.review, None);
    assert_eq!(fs::read(&plain).unwrap(), plain_docx());
}

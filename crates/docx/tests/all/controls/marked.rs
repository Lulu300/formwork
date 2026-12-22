//! Marked copies of a template inspected again (TPL-27).

use super::*;

/// A plain template: a title, a date and a version in text, and a checkbox group.
fn plain_body() -> String {
    [
        p(&r("TITRE")),
        p(&format!("{}{}", r("Date : "), r("JJ/MM/AAAA"))),
        p(&format!("{}{}", r("Version : "), r("x.yz"))),
        p(&r("Accessibilité : [X] Libre [ ] Groupe")),
        p(&r("{{body}}")),
    ]
    .concat()
}

/// The template of [`plain_body`] marked as Formwork marks it (STUDY-74 §1.3): each
/// placeholder in a hidden control tagged `formwork:<key>`, the date as a date picker,
/// the boxes and their texts in one container.
fn marked_body() -> String {
    let hidden = r#"<w15:appearance w15:val="hidden"/>"#;
    let mark = |key: &str, alias: &str, kind: &str, text: &str| {
        sdt_run(
            Some(&format!("formwork:{key}")),
            Some(alias),
            &format!("{hidden}{kind}"),
            text,
        )
    };
    [
        p(&mark("title", "Titre", "<w:text/>", "TITRE")),
        p(&format!(
            "{}{}",
            r("Date : "),
            mark("date", "Date", &date("dd/MM/yyyy", "fr-FR"), "JJ/MM/AAAA")
        )),
        p(&format!(
            "{}{}",
            r("Version : "),
            mark("version", "Version", "<w:text/>", "x.yz")
        )),
        p(&format!(
            "{}{}",
            r("Accessibilité : "),
            mark("accessibilite", "Accessibilité", "", "[X] Libre [ ] Groupe")
        )),
        p(&r("{{body}}")),
    ]
    .concat()
}

/// The fields of a template as (key, target) pairs.
fn mapping(template: &[u8]) -> Vec<(String, String)> {
    inspect(template)
        .unwrap()
        .value
        .fields
        .into_iter()
        .map(|(key, field)| (key, field.target.unwrap().to_string()))
        .collect()
}

#[test]
fn tpl_27_a_marked_copy_gives_each_field_once() {
    let plain = docx(&plain_body(), "", "");
    let pairs = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(k, t)| (k.to_string(), t.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        mapping(&plain),
        pairs(&[
            ("title", "text:TITRE"),
            ("date", "text:JJ/MM/AAAA"),
            ("version", "text:x.yz"),
            ("accessibilite", "choice:Accessibilité"),
        ])
    );
    let marked = docx(&marked_body(), "", "");
    assert_eq!(
        mapping(&marked),
        pairs(&[
            ("title", "cc:formwork:title"),
            ("date", "cc:formwork:date"),
            ("version", "cc:formwork:version"),
            ("accessibilite", "choice:Accessibilité"),
        ])
    );
    let profile = inspect(&marked).unwrap().value;
    assert_eq!(profile.fields["date"].format.as_deref(), Some("dd/MM/yyyy"));
    assert_eq!(profile.fields["accessibilite"].options, ["Libre", "Groupe"]);
    // No placeholder place inside a mark either.
    let places = template_places(&marked).unwrap();
    assert!(
        places
            .iter()
            .all(|place| place.kind != PlaceKind::Placeholder),
        "{places:?}"
    );
}

#[test]
fn tpl_27_a_word_saved_marked_copy_inspects_the_same() {
    let marked = marked_body();
    // Word adds rsids, an empty `w:sdtEndPr`, and more ignorable namespaces.
    let saved = marked
        .replace(
            "<w:p>",
            r#"<w:p w:rsidR="00A1B2C3" w:rsidRDefault="00A1B2C3">"#,
        )
        .replace("</w:sdtPr>", "</w:sdtPr><w:sdtEndPr/>");
    let word = edit_parts(&docx(&saved, "", ""), |_, xml| {
        xml.replace(
            r#"mc:Ignorable="w14 w15""#,
            r#"xmlns:w16se="http://schemas.microsoft.com/office/word/2015/wordml/symex" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" mc:Ignorable="w14 w15 w16se wp14""#,
        )
    });
    let original = docx(&marked, "", "");
    assert_eq!(inspect(&word).unwrap(), inspect(&original).unwrap());
    assert_eq!(
        template_places(&word).unwrap(),
        template_places(&original).unwrap()
    );
}

#[test]
fn tpl_27_the_order_of_sdt_properties_does_not_count() {
    let hidden = r#"<w15:appearance w15:val="hidden"/>"#;
    // Word writes the appearance after `w:id`, LibreOffice first.
    let word = format!(
        r#"<w:sdt><w:sdtPr><w:alias w:val="Titre"/><w:tag w:val="formwork:title"/><w:id w:val="1"/>{hidden}<w:text/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        r("TITRE")
    );
    let libreoffice = format!(
        r#"<w:sdt><w:sdtPr>{hidden}<w:alias w:val="Titre"/><w:tag w:val="formwork:title"/><w:id w:val="1"/><w:text/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        r("TITRE")
    );
    let inspected = |control: &str| {
        let body = format!("{}{}", p(control), p(&r("{{body}}")));
        inspect(&docx(&body, "", "")).unwrap().value
    };
    let (a, b) = (inspected(&word), inspected(&libreoffice));
    assert_eq!(a, b);
    // `key_of("Titre")` is `title`, a key the app names itself: no label.
    assert_eq!(a.fields["title"].label, None);
}

#[test]
fn tpl_27_titles_that_only_name_a_reserved_key_give_no_label() {
    // A French template with Word's English document property controls, titled only.
    let control = |alias: &str, text: &str| p(&sdt_run(None, Some(alias), "<w:text/>", text));
    let body = [
        control("Title", "TITLE"),
        control("Author", "AUTHOR"),
        control("Auteur principal", "NAME"),
        control("Référence", "REF"),
        p(&r("{{body}}")),
    ]
    .concat();
    let profile = inspect(&docx(&body, "", "")).unwrap().value;
    let label = |key: &str| profile.fields[key].label.as_deref();
    // The app names `title` and `author` in the user's language.
    assert_eq!(label("title"), None);
    assert_eq!(label("author"), None);
    // A title that says more than the key is kept, with its accents.
    assert_eq!(label("auteur-principal"), Some("Auteur principal"));
    assert_eq!(label("reference"), Some("Référence"));
}

#[test]
fn tpl_27_a_libreoffice_save_keeps_the_body_marker() {
    // LibreOffice moves the block-level body marker into a paragraph, as plain text.
    let inline = r#"<w:p><w:sdt><w:sdtPr><w:tag w:val="formwork:body"/><w:id w:val="7009"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Body goes here</w:t></w:r></w:sdtContent></w:sdt></w:p>"#;
    let body = format!("{}{inline}", p(&r("Cover")));
    let template = docx(&body, "", "");
    let profile = inspect(&template).unwrap().value;
    assert_eq!(profile.body.start, BodyStart::Marker);
    let (output, warnings) = convert(profile, template, "# Part\n\nGenerated text.\n");
    assert_eq!(warnings, []);
    let document = part(&output, "word/document.xml");
    assert!(document.contains("Generated text.") && !document.contains("Body goes here"));
    // The block-level marker as Word writes it works as before.
    let block = docx(&format!("{}{BODY_MARKER}", p(&r("Cover"))), "", "");
    assert_eq!(inspect(&block).unwrap().value.body.start, BodyStart::Marker);
}

#[test]
fn tpl_27_checkbox_groups_are_found_by_their_mark_first() {
    // Boxes tagged one by one, as LibreOffice keeps them, under a translated label.
    let boxes = |label: &str| {
        p(&format!(
            "{}{}{}{}{}",
            r(label),
            checkbox("formwork:access", true),
            r(" Open "),
            checkbox("formwork:access", false),
            r(" Restricted")
        ))
    };
    let other = p(&format!(
        "{}{}{}",
        r("Access: "),
        checkbox("formwork:other", false),
        r(" Yes")
    ));
    let template = docx(
        &format!("{}{other}{}", boxes("Niveau : "), p(&r("{{body}}"))),
        "",
        "",
    );
    let profile = inspect(&template).unwrap().value;
    let access = &profile.fields["access"];
    assert_eq!(access.target, Some(Target::Choice("Niveau".into())));
    assert_eq!(access.options, ["Open", "Restricted"]);
    // A field still targets the old label: the mark finds its group, and the group
    // labelled `Access`, marked for another field, is never taken.
    let mut stale = profile.clone();
    stale.fields.get_mut("access").unwrap().target = Some(Target::Choice("Access".into()));
    let markdown = "---\naccess: Restricted\nother: Yes\n---\n\nText.\n";
    let (output, warnings) = convert(stale.clone(), template, markdown);
    assert_eq!(warnings, []);
    let document = part(&output, "word/document.xml");
    let states: Vec<&str> = document
        .match_indices("<w14:checked w14:val=\"")
        .map(|(at, found)| &document[at + found.len()..at + found.len() + 1])
        .collect();
    assert_eq!(states, ["0", "1", "1"]);
    let (markdown, warnings) = back(&output, &stale);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(markdown.contains("access: Restricted\n"), "{markdown}");
}

#[test]
fn tpl_27_header_and_footer_controls_keep_their_parts() {
    // The header and the footer alone, without the body controls.
    let template = docx(&p(&r("{{body}}")), &controls_header(), &controls_footer());
    let profile = inspect(&template).unwrap().value;
    let keys: Vec<&str> = profile.fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["doc-ref", "classification"]);
}

/// Controls that share a paragraph or a table row are filled in one pass over the part:
/// each keeps its own value, and the document reads back as written.
#[test]
fn tpl_24_controls_sharing_a_paragraph_or_a_row_each_get_their_value() {
    let text = |tag: &str, shown: &str| sdt_run(Some(tag), Some(tag), "<w:text/>", shown);
    let cell = |content: &str| format!("<w:tc>{}</w:tc>", p(content));
    let row = format!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>"#,
        cell(&text("left", "Left")),
        cell(&text("right", "Right"))
    );
    let body = [
        p(&format!(
            "{}{}{}",
            text("first", "First"),
            r(" and "),
            text("second", "Second")
        )),
        row,
        BODY_MARKER.to_owned(),
    ]
    .concat();
    let template = docx(&body, &p(&r("Header")), &p(&r("Footer")));
    let profile = inspect(&template).unwrap().value;
    let markdown = "---\nfirst: One\nsecond: Two\nleft: Three\nright: Four\n---\n\nText.\n";
    let (output, warnings) = convert(profile.clone(), template, markdown);
    assert!(warnings.is_empty(), "{warnings:?}");
    let document = part(&output, "word/document.xml");
    for shown in [">One<", ">Two<", ">Three<", ">Four<"] {
        assert!(document.contains(shown), "{shown} not in the output");
    }
    let (back, warnings) = back(&output, &profile);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back, markdown);
}

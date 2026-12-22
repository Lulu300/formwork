//! Fields with several values, and the defaults of a list (TPL-41, WRD-09).

use super::*;

/// The controls template with fields of several values: `owner` (a plain text control)
/// and `project` (a text place) one per line, `summary` (a rich text control) and `code`
/// (a text place) separated by commas, and `access` (two checkboxes).
fn several_values() -> (Profile, String) {
    let mut profile = inspect(&controls_template()).unwrap().value;
    for (key, join) in [
        ("owner", None),
        ("project", None),
        ("summary", Some(Join::Comma)),
        ("code", Some(Join::Comma)),
        ("access", None),
    ] {
        let field = profile.fields.get_mut(key).unwrap();
        (field.multiple, field.join) = (true, join);
    }
    let markdown = MARKDOWN
        .replace("owner: Jane Roe\n", "owner:\n  - Jane Roe\n  - John Roe\n")
        .replace("project: Orbis\n", "project: [Orbis, Atlas]\n")
        .replace("summary: Short summary\n", "summary: [Short, Long]\n")
        .replace("code: C-7\n", "code: [C-7, C-8]\n")
        .replace("access: Restricted\n", "access: [Open, Restricted]\n");
    (profile, markdown)
}

#[test]
fn tpl_41_several_values_fill_and_read_back_as_a_list() {
    let (profile, markdown) = several_values();
    let (output, warnings) = convert(profile.clone(), controls_template(), &markdown);
    assert_eq!(ids(&warnings), ["TPL-26"], "{warnings:?}");
    let document = part(&output, "word/document.xml");
    let br = r#"</w:t><w:br/><w:t xml:space="preserve">"#;
    for shown in [
        format!(">Jane Roe{br}John Roe<"),
        format!("Project: Orbis{br}Atlas<"),
        ">Short, Long<".to_owned(),
        "Code: C-7, C-8<".to_owned(),
    ] {
        assert!(document.contains(&shown), "{shown} not in {document}");
    }
    // The plain text control takes several lines; both boxes are checked.
    assert!(
        document.contains(r#"<w:text w:multiLine="1"/>"#),
        "{document}"
    );
    assert_eq!(document.matches(r#"<w14:checked w14:val="1"/>"#).count(), 2);

    // An unedited document reads back as written.
    let (back_markdown, warnings) = back(&output, &profile);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(
        back_markdown.contains("project: [Orbis, Atlas]\n"),
        "{back_markdown}"
    );

    // Values edited in Word come back as lists, split as each field joins them.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml
            .replace("John Roe<", "Joe Roe<")
            .replace(&format!("Orbis{br}Atlas<"), &format!("Orbis{br}Titan<"))
            .replace(">Short, Long<", ">Short, Longer<")
            .replace("C-7, C-8<", "C-7, C-9<")
            .replacen(
                r#"<w14:checked w14:val="1"/>"#,
                r#"<w14:checked w14:val="0"/>"#,
                1,
            ),
        _ => xml,
    });
    let (back_markdown, _) = back(&edited, &profile);
    for lines in [
        "owner:\n  - Jane Roe\n  - Joe Roe\n",
        "project:\n  - Orbis\n  - Titan\n",
        "summary:\n  - Short\n  - Longer\n",
        "code:\n  - C-7\n  - C-9\n",
        "access:\n  - Restricted\n",
    ] {
        assert!(
            back_markdown.contains(lines),
            "{lines} not in {back_markdown}"
        );
    }
}

#[test]
fn tpl_41_each_date_of_a_list_edited_in_word_comes_back_iso() {
    let (mut profile, markdown) = several_values();
    for key in ["project", "code"] {
        profile.fields.get_mut(key).unwrap().format = Some("dd/MM/yyyy".into());
    }
    let dates = "[2026-01-02, 2026-03-04]";
    let markdown = markdown
        .replace("[Orbis, Atlas]", dates)
        .replace("[C-7, C-8]", dates);
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let br = r#"<w:br/><w:t xml:space="preserve">"#;
    // The second date of each list, typed again in Word.
    let typed = |second: &str| {
        edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml
                .replace(&format!("{br}04/03/2026<"), &format!("{br}{second}<"))
                .replace(", 04/03/2026<", &format!(", {second}<")),
            _ => xml,
        })
    };
    let (back_markdown, _) = back(&typed("06/05/2026"), &profile);
    for key in ["project", "code"] {
        let lines = format!("{key}:\n  - 2026-01-02\n  - 2026-05-06\n");
        assert!(
            back_markdown.contains(&lines),
            "{lines} not in {back_markdown}"
        );
    }

    // A value that is no date keeps the embedded dates, with a warning.
    let (back_markdown, warnings) = back(&typed("someday"), &profile);
    let bad = warnings
        .iter()
        .filter(|w| w.text.key() == "WRD-11.bad-date");
    assert_eq!(bad.count(), 2, "{warnings:?}");
    let kept = format!("code: {dates}\n");
    assert!(back_markdown.contains(&kept), "{back_markdown}");

    // Punctuation alone is an invalid date edit, not a cleared field.
    for edit in [",", ", ,"] {
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace("02/01/2026, 04/03/2026<", &format!("{edit}<")),
            _ => xml,
        });
        let (markdown, warnings) = back(&edited, &profile);
        assert!(
            warnings.iter().any(|w| w.text.key() == "WRD-11.bad-date"),
            "{warnings:?}"
        );
        assert!(markdown.contains(&kept), "{markdown}");
    }
}

#[test]
fn tpl_41_word_edits_respect_a_single_value_source() {
    let (mut profile, markdown) = several_values();
    for key in ["project", "code"] {
        profile.fields.get_mut(key).unwrap().source = Some("version".into());
    }
    let markdown = markdown.replace("title:", "version: \"1,5\"\ntitle:");
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let edit = |from: &str, to: &str| {
        edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace(from, to),
            _ => xml,
        })
    };
    // A recorded separator still applies without the original profile setting: an extra
    // value is not read back, with a warning, and the key keeps its value.
    profile.fields.get_mut("code").unwrap().multiple = false;
    for edited in [
        edit("Code: 1,5<", "Code: 1,5, 2,0<"),
        edit("Project: 1,5<", "Project: 1,5</w:t><w:br/><w:t>2,0<"),
    ] {
        let (markdown, warnings) = back(&edited, &profile);
        assert!(markdown.contains("version: \"1,5\"\n"), "{markdown}");
        let refused = warnings
            .iter()
            .find(|w| w.text.arg("key") == Some("version"))
            .unwrap_or_else(|| panic!("no warning for version in {warnings:?}"));
        assert_eq!(refused.id, "WRD-11");
    }
    let (markdown, _) = back(&edit("Code: 1,5<", "Code: 2,0<"), &profile);
    assert!(markdown.contains("version: \"2,0\"\n"), "{markdown}");

    // The full separator may already occur in a scalar.
    profile.fields.get_mut("code").unwrap().multiple = true;
    let markdown = markdown.replace("2,0", "2,0, draft");
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml.replace("Code: 2,0, draft<", "Code: 2,0, final<"),
        _ => xml,
    });
    let (markdown, _) = back(&edited, &profile);
    assert!(markdown.contains("version: \"2,0, final\"\n"), "{markdown}");
}

#[test]
fn tpl_41_a_value_holding_a_comma_or_a_reserved_key_keeps_its_values() {
    let (mut profile, markdown) = several_values();
    profile.fields.get_mut("project").unwrap().source = Some("subtitle".into());
    let markdown = markdown
        .replace("[C-7, C-8]", r#"["Rate 1,5", Budget]"#)
        .replace("title:", "subtitle: \"Alpha\\nBravo\"\ntitle:");
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml
            .replace("Budget<", "Costs, 2,5<")
            .replace("Bravo<", "Charlie<"),
        _ => xml,
    });
    let (back_markdown, warnings) = back(&edited, &profile);
    // A value typed new with ", " inside is split, and the warning says what was read.
    let split: Vec<&Warning> = warnings
        .iter()
        .filter(|w| w.text.key() == "WRD-11.split")
        .collect();
    assert_eq!(split.len(), 1, "{warnings:?}");
    assert_eq!(
        split[0].message,
        r#"field code: "Rate 1,5, Costs, 2,5" was read as 3 values for code; if one value holds ", ", write it as one value of code in the Markdown front matter"#
    );
    for lines in [
        "code:\n  - Rate 1,5\n  - Costs\n  - 2,5\n",
        "subtitle: \"Alpha\\nCharlie\"\n",
    ] {
        assert!(
            back_markdown.contains(lines),
            "{lines} not in {back_markdown}"
        );
    }

    // The recorded values alone keep theirs whole, without the profile's setting.
    profile.fields.get_mut("code").unwrap().multiple = false;
    let (back_markdown, _) = back(&edited, &profile);
    assert!(back_markdown.contains("  - Rate 1,5\n"), "{back_markdown}");
}

#[test]
fn tpl_41_a_comma_joined_value_holding_a_comma_survives_edits_of_its_neighbours() {
    let (profile, markdown) = several_values();
    let markdown = markdown.replace("[C-7, C-8]", r#"["Paris, France", Lyon]"#);
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    // Unedited: the value stays whole.
    let (unchanged, warnings) = back(&output, &profile);
    assert!(!ids(&warnings).contains(&"WRD-11"), "{warnings:?}");
    assert!(
        unchanged.contains("code:\n  - Paris, France\n  - Lyon\n")
            || unchanged.contains("code: [\"Paris, France\", Lyon]\n"),
        "{unchanged}"
    );
    // A neighbour edited in Word: the recorded value is still one value.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml.replace("Paris, France, Lyon<", "Paris, France, Nice<"),
        _ => xml,
    });
    let (back_markdown, warnings) = back(&edited, &profile);
    assert!(
        back_markdown.contains("  - Paris, France\n  - Nice\n"),
        "{back_markdown}"
    );
    // Two values read for two stored: nothing new to doubt.
    assert!(warnings.iter().all(|w| w.text.key() != "WRD-11.split"));
    // An old file without the profile's setting reads as before.
    let mut single = profile;
    single.fields.get_mut("code").unwrap().multiple = false;
    let (back_markdown, _) = back(&edited, &single);
    assert!(back_markdown.contains("Paris, France"), "{back_markdown}");
}

/// What a field typed again in Word gives: its text there, the values read with Formwork's
/// data in the file, and in plain mode; `None` when a list warns that it was split.
type Typed<'a> = (&'a str, Option<&'a [&'a str]>, Option<&'a [&'a str]>);

#[test]
fn tpl_41_a_known_value_holding_a_comma_comes_back_whole() {
    const PARIS: &str = "Paris, France";
    const OSLO: &str = "Oslo, Norway";
    const NICE: &str = "Nice, Côte d'Azur";
    const ROME: &str = "Rome, Italy";
    let (mut profile, markdown) = several_values();
    profile.fields.insert("places".into(), Field::default());
    profile.fields["places"].target = Some(Target::Property("Keywords".into()));
    for key in ["summary", "places"] {
        let field = &mut profile.fields[key];
        (field.multiple, field.join) = (true, Some(Join::Comma));
        field.options = ["Paris", "Lyon", PARIS].map(str::to_owned).to_vec();
        field.default = Some(ROME.into());
        let aliases = profile.option_aliases.entry(key.into()).or_default();
        aliases.insert(NICE.into(), "Lyon".into());
    }
    let list = r#"["Oslo, Norway", Lyon]"#;
    let markdown = markdown
        .replace("[Short, Long]", list)
        .replace("title:", &format!("places: {list}\ntitle:"));
    let (output, _) = convert(profile.clone(), controls_template(), &markdown);
    let cases: [Typed; 9] = [
        // Untouched: only plain mode has to split it, and says so.
        ("Oslo, Norway, Lyon", Some(&[OSLO, "Lyon"]), None),
        // A neighbour edited, added, removed or moved.
        ("Oslo, Norway, Bergen", Some(&[OSLO, "Bergen"]), None),
        (
            "Paris, France, Oslo, Norway, Lyon",
            Some(&[PARIS, OSLO, "Lyon"]),
            None,
        ),
        ("Lyon, Oslo, Norway", Some(&["Lyon", OSLO]), None),
        ("Oslo, Norway", Some(&[OSLO]), None),
        // An option, an alias as Word types its apostrophe, and the default.
        (
            "Paris, Paris, France, Nice, Côte d’Azur, Rome, Italy",
            Some(&["Paris", PARIS, "Nice, Côte d’Azur", ROME]),
            Some(&["Paris", PARIS, "Nice, Côte d’Azur", ROME]),
        ),
        ("Paris, France, Bergen", Some(&[PARIS, "Bergen"]), None),
        // Values typed new: one or two, Formwork cannot tell.
        ("Bern, Switzerland", None, None),
        ("Lyon, Oslo, Norway, Bern, Switzerland", None, None),
    ];
    for (typed, recorded, plain_mode) in cases {
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" | "docProps/core.xml" => {
                assert!(xml.contains(">Oslo, Norway, Lyon<"), "{name}: {xml}");
                xml.replace(">Oslo, Norway, Lyon<", &format!(">{typed}<"))
            }
            _ => xml,
        });
        for (docx, expected) in [(edited.clone(), recorded), (plain(&edited), plain_mode)] {
            let (markdown, warnings) = back(&docx, &profile);
            let front_matter = parse(&markdown).unwrap().value.0;
            for key in ["summary", "places"] {
                let split = warnings
                    .iter()
                    .any(|w| w.text.key().ends_with(".split") && w.text.arg("field") == Some(key));
                let read = front_matter.items(key);
                assert_eq!(split, expected.is_none(), "{key}: {typed}: {warnings:?}");
                if let Some(expected) = expected {
                    assert_eq!(read, expected, "{key}: {typed}");
                }
            }
        }
    }
}

/// Plain mode reads a default as the document shows it, typeset (TYP-04) or as written
/// when typography was off, so an untouched one is not written, whatever holds it.
#[test]
fn wrd_09_an_untouched_default_changed_by_typography_is_not_written() {
    let mut profile = inspect(&controls_template()).unwrap().value;
    let property = Some(Target::Property("Keywords".into()));
    profile.fields.insert("places".into(), Field::default());
    profile.fields["places"].target = property;
    for key in ["summary", "author", "places"] {
        let field = &mut profile.fields[key];
        (field.multiple, field.join) = (key != "author", Some(Join::Comma));
        field.default = Some("Wait..., here\nSay \"yes\"".into());
    }
    for (key, default) in [
        ("author", "Ann O'Neil, Max Bell"),
        ("owner", "Say \"yes\": it's 1234,5 on 2026-01-02..."),
        ("due", "2026-01-02"),
        ("access", "Restricted"),
        ("status", "Final"),
    ] {
        profile.fields[key].default = Some(default.into());
    }
    for lang in ["fr", "en"] {
        for typography in [true, false] {
            let mut made_with = profile.clone();
            made_with.typography.enabled = typography;
            let family = FamilyPackage::single(made_with, lang.into(), controls_template());
            let package = family.resolve(None).unwrap().value;
            let markdown = "---\ntitle: Plan\n---\n\nText.\n";
            let base = Path::new(".");
            let output = markdown_to_docx(markdown, base, &package, &[], false, None, &Sketch);
            let docx = output.unwrap().value;
            let shown = part(&docx, "docProps/core.xml");
            assert_eq!(shown.contains("Wait…, here, Say"), typography, "{shown}");
            let (markdown, _) = back(&plain(&docx), &profile);
            assert_eq!(
                markdown, "# Plan\n\nText.\n",
                "{lang}, typography {typography}"
            );
            // An edit is still read.
            let edited = edit_parts(&plain(&docx), |name, xml| match name {
                "docProps/core.xml" => xml.replace(", here", ", there"),
                _ => xml,
            });
            let (markdown, _) = back(&edited, &profile);
            assert!(markdown.contains("places:"), "{markdown}");
            assert!(!markdown.contains("summary:"), "{markdown}");
        }
    }
}

/// A default may name its option in another case, by an alias (TPL-22) or by its position
/// (TPL-06): untouched, it is not written in plain mode; another option picked is.
#[test]
fn wrd_09_an_untouched_default_naming_its_option_another_way_is_not_written() {
    let aliases = [
        ("access", "Limitée", "Restricted"),
        ("access", "Limitée à tous", "Open"),
        ("status", "Brouillon", "Draft"),
        ("status", "Brouillon final", "Final"),
    ];
    let read = |key: &str, default: &str, options: Option<&[&str]>, picked: Option<&str>| {
        let mut profile = inspect(&controls_template()).unwrap().value;
        for (key, alias, option) in aliases {
            let entry = profile.option_aliases.entry(key.into()).or_default();
            entry.insert(alias.into(), option.into());
        }
        let field = &mut profile.fields[key];
        field.default = Some(default.into());
        field.multiple = default.contains('\n');
        if let Some(options) = options {
            field.options = options.iter().map(|&o| o.to_owned()).collect();
        }
        let markdown = "---\ntitle: Plan\n---\n\nText.\n";
        let (mut docx, _) = convert(profile.clone(), controls_template(), markdown);
        if let Some(picked) = picked {
            // The document as another default would make it: what Word shows once picked.
            let mut other = profile.clone();
            other.fields[key].default = Some(picked.into());
            docx = convert(other, controls_template(), markdown).0;
        }
        let (markdown, _) = back(&plain(&docx), &profile);
        let front_matter = parse(&markdown).unwrap().value.0;
        front_matter.items(key).join("|")
    };
    for (key, default) in [
        ("access", "restricted"),
        ("access", "Limitée"),
        ("access", "Limitée\nLimitée à tous"),
        ("status", "Brouillon"),
        ("status", "final"),
    ] {
        assert_eq!(read(key, default, None, None), "", "{key}: {default}");
    }
    // The profile words an option otherwise than the box at its position.
    let worded: Option<&[&str]> = Some(&["Libre", "Restreint"]);
    assert_eq!(read("access", "Restreint", worded, None), "");
    assert_eq!(read("access", "Restreint", worded, Some("Libre")), "Open");
    // The option of the default picked again from the list, as the list writes it.
    assert_eq!(read("status", "final", None, Some("Final")), "");
    // Another option picked, one whose alias starts as the alias of the default too.
    for (key, default, picked, value) in [
        ("access", "restricted", "Open", "Open"),
        ("access", "Limitée", "Limitée à tous", "Open"),
        ("access", "Limitée\nLimitée à tous", "Limitée", "Restricted"),
        ("status", "final", "Archived", "Archived"),
        ("status", "Brouillon", "Brouillon final", "Final"),
    ] {
        let read = read(key, default, None, Some(picked));
        assert_eq!(read, value, "{key}: {default}, then {picked}");
    }
}

/// An edit that names the default in another case or by an alias is read in plain mode,
/// unless it is the item of a closed drop-down list that the default stands for.
#[test]
fn wrd_09_an_edit_close_to_the_default_is_written() {
    // The list also offers `FINAL`, and the field sits in two places.
    let archived = r#"w:displayText="Archived" w:value="Archived""#;
    let template = edit_parts(&controls_template(), |name, xml| {
        let label = xml.find("Status: ").filter(|_| name == "word/document.xml");
        let Some(label) = label else {
            return xml;
        };
        let start = xml[..label].rfind("<w:p>").unwrap();
        let end = label + xml[label..].find("</w:p>").unwrap() + "</w:p>".len();
        let paragraph = xml[start..end].replace(archived, &archived.replace("Archived", "FINAL"));
        [&xml[..start], &paragraph, &paragraph, &xml[end..]].concat()
    });
    // What plain mode writes for `key` once its first and second place show `picked`.
    let read = |key: &str, options: &[&str], default: &str, multiple, picked: [&str; 2]| {
        let mut profile = inspect(&controls_template()).unwrap().value;
        profile.fields.insert("places".into(), Field::default());
        profile.fields["places"].target = Some(Target::Property("Keywords".into()));
        let field = &mut profile.fields[key];
        field.options = options.iter().map(|&o| o.to_owned()).collect();
        (field.default, field.multiple) = (Some(default.into()), multiple);
        let aliases = [
            ("Brouillon", "Draft"),
            ("Publique", "Public"),
            ("Recherche", "Research"),
        ];
        let aliases = aliases.map(|(alias, option)| (alias.to_owned(), option.to_owned()));
        profile
            .option_aliases
            .insert(key.into(), aliases.into_iter().collect());
        let markdown = "---\ntitle: Plan\n---\n\nText.\n";
        let (docx, _) = convert(profile.clone(), template.clone(), markdown);
        let shown = format!(">{default}<");
        let edited = edit_parts(&plain(&docx), |name, xml| match name {
            "word/document.xml" | "docProps/core.xml" => (xml.replacen(&shown, ">\u{1}<", 1))
                .replacen(&shown, &format!(">{}<", picked[1]), 1)
                .replacen('\u{1}', picked[0], 1),
            _ => xml,
        });
        let (markdown, _) = back(&edited, &profile);
        parse(&markdown).unwrap().value.0.items(key).join("|")
    };
    let list = ["Draft", "Final", "FINAL"];
    for (default, picked, written) in [
        ("Final", ["Final", "Final"], ""),
        ("Final", ["FINAL", "FINAL"], "FINAL"),
        ("Final", ["FINAL", "Final"], "FINAL"),
        ("Final", ["Final", "FINAL"], "FINAL"),
        // `final` could be either item.
        ("final", ["final", "final"], ""),
        ("final", ["Final", "Final"], "Final"),
        // One item, in the case of the list: written in one place, not in both.
        ("draft", ["Draft", "Draft"], ""),
        ("draft", ["Draft", "draft"], "Draft"),
        ("draft", ["draft", "Draft"], "Draft"),
    ] {
        let value = read("status", &list, default, false, picked);
        assert_eq!(value, written, "{default}, then {picked:?}");
    }
    // Free text, `options` or not: a combo box, a text control and a property.
    for (key, option, default, edit) in [
        ("audience", "Public", "Public", "PUBLIC"),
        ("audience", "Public", "public", "Public"),
        ("audience", "Public", "Public", "Publique"),
        ("owner", "Jane Roe", "Jane Roe", "JANE ROE"),
        ("places", "Research", "Research", "RESEARCH"),
        ("places", "Research", "research", "Research"),
        ("places", "Research", "Recherche", "Research"),
    ] {
        for multiple in [false, true] {
            let read = |shown| read(key, &["Other", option], default, multiple, [shown; 2]);
            assert_eq!(read(default), "", "{key}: {default}");
            assert_eq!(read(edit), edit, "{key}: {default}, then {edit}");
        }
    }
}

/// Two boxes that differ only by case are two options, by their text or by the `options`
/// of the profile: the exact one is checked, else the first in another case.
#[test]
fn tpl_06_boxes_that_differ_only_by_case_are_two_options() {
    let template = |labels: [&str; 2]| {
        edit_parts(&controls_template(), |name, xml| match name {
            "word/document.xml" => xml
                .replace("> Open <", &format!("> {} <", labels[0]))
                .replace("> Restricted<", &format!("> {}<", labels[1])),
            _ => xml,
        })
    };
    let named = ["Open", "OPEN"];
    // The boxes, the options of the profile, the value written, and the box checked.
    for (labels, options, value, checked) in [
        (named, named, "Open", "Open"),
        (named, named, "OPEN", "OPEN"),
        (named, named, "open", "Open"),
        (["Libre", "Ouvert"], named, "Open", "Libre"),
        (["Libre", "Ouvert"], named, "OPEN", "Ouvert"),
    ] {
        let mut profile = inspect(&template(labels)).unwrap().value;
        let field = &mut profile.fields["access"];
        // `inspect` takes the box the template checks as the default.
        (field.options, field.default) = (options.map(str::to_owned).to_vec(), None);
        let markdown = format!("---\ntitle: Plan\naccess: {value}\n---\n\nText.\n");
        let (docx, warnings) = convert(profile.clone(), template(labels), &markdown);
        assert!(!ids(&warnings).contains(&"TPL-06"), "{warnings:?}");
        let read = |docx: &[u8], profile: &Profile| {
            let front_matter = parse(&back(docx, profile).0).unwrap().value.0;
            front_matter.items("access").join("|")
        };
        // Plain mode reads the box checked, and writes nothing when the default checks it.
        assert_eq!(read(&plain(&docx), &profile), checked, "{value}");
        for default in options {
            profile.fields["access"].default = Some(default.into());
            let same = (default == options[0]) == (checked == labels[0]);
            let written = if same { "" } else { checked };
            let value = read(&plain(&docx), &profile);
            assert_eq!(value, written, "{checked} checked, default {default}");
        }
        // The box read with Formwork's data is checked again by the next conversion.
        profile.fields["access"].default = None;
        let markdown = format!("---\ntitle: Plan\naccess: {checked}\n---\n\nText.\n");
        let (again, _) = convert(profile.clone(), template(labels), &markdown);
        assert_eq!(read(&plain(&again), &profile), checked);
    }
}

/// What the split warning advises works for a list field without `multiple` too.
#[test]
fn fmt_06_an_author_written_as_one_value_stays_whole() {
    let profile = inspect(&controls_template()).unwrap().value;
    let author = |list: &str, from: &str, to: &str| {
        let markdown = MARKDOWN.replace("author: Ann Lee", &format!("author: {list}"));
        let (output, _) = convert(profile.clone(), controls_template(), &markdown);
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace(from, to),
            _ => xml,
        });
        let (markdown, warnings) = back(&edited, &profile);
        let split = warnings.iter().any(|w| w.text.key() == "WRD-11.split");
        (parse(&markdown).unwrap().value.0.author, split)
    };
    let (authors, split) = author("[Ann Lee]", ">Ann Lee<", ">Doe, Jane<");
    assert_eq!((authors.join("|").as_str(), split), ("Doe|Jane", true));
    let (authors, split) = author(r#"["Doe, Jane", Ann Lee]"#, "Ann Lee<", "Max Bell<");
    assert_eq!(
        (authors.join("|").as_str(), split),
        ("Doe, Jane|Max Bell", false)
    );
}

/// The French variant typesets the fields (TYP-04): a value is known as Word shows it too.
#[test]
fn tpl_41_a_known_value_stays_whole_after_typography() {
    const NBSP: char = '\u{a0}';
    const NNBSP: char = '\u{202f}';
    // Each value as written and as shown. The last two hold one pair of quotes together.
    let values = [
        ("Wait..., here", "Wait…, here".to_owned()),
        ("Yes! Now, then", format!("Yes{NNBSP}! Now, then")),
        ("A — B, C", format!("A{NNBSP}; B, C")),
        ("Note: a, b", format!("Note{NBSP}: a, b")),
        ("On 2026-01-02, noon", "On 2 janvier 2026, noon".to_owned()),
        ("Say \"yes, no", format!("Say «{NNBSP}yes, no")),
        ("then\" go, now", format!("then{NNBSP}» go, now")),
    ];
    let written: Vec<String> = values.iter().map(|v| v.0.to_owned()).collect();
    let mut shown: Vec<&str> = values.iter().map(|v| v.1.as_str()).collect();
    shown.push("Bergen");
    let (mut profile, markdown) = several_values();
    let list = format!("summary: {:?}\n", [&written[..], &["Lyon".into()]].concat());
    let markdown = markdown.replace("summary: [Short, Long]\n", &list);
    for lang in ["fr", "en"] {
        let markdown = markdown.replace("title:", &format!("lang: {lang}\ntitle:"));
        let (output, _) = convert(profile.clone(), controls_template(), &markdown);
        let edited = edit_parts(&output, |name, xml| match name {
            "word/document.xml" => xml.replace(", Lyon<", ", Bergen<"),
            _ => xml,
        });
        let read = |docx: &[u8], profile: &Profile| {
            let (markdown, warnings) = back(docx, profile);
            let items = parse(&markdown).unwrap().value.0.items("summary");
            let split = warnings.iter().any(|w| w.text.key().ends_with(".split"));
            (items, split)
        };
        let expected: Vec<String> = shown.iter().map(|v| (*v).to_owned()).collect();
        profile.fields["summary"].options = Vec::new();
        assert_eq!(read(&edited, &profile), (expected.clone(), false));
        // Without Formwork's data, the options are known as shown, each typeset alone: the
        // two values that share quotes are cut. The rules are then those of the document
        // language, as nothing says which variant made the file.
        if lang != "fr" {
            continue;
        }
        profile.fields["summary"].options.clone_from(&written);
        let (items, split) = read(&plain(&edited), &profile);
        assert_eq!(items[..5], expected[..5]);
        assert!(split, "{items:?}");
    }
}

#[test]
fn tpl_41_a_checkbox_group_checks_and_reads_back_each_value() {
    let (profile, markdown) = several_values();
    let markdown = markdown.replace("access: [Open, Restricted]\n", "access: [Open, Banana]\n");
    let (output, warnings) = convert(profile.clone(), controls_template(), &markdown);
    // A value no box matches warns; the boxes of the others are checked.
    assert_eq!(ids(&warnings), ["TPL-26", "TPL-41"], "{warnings:?}");
    assert!(warnings.iter().any(|w| w.text.key() == "TPL-41.no-box"));
    let document = part(&output, "word/document.xml");
    assert_eq!(document.matches(r#"<w14:checked w14:val="1"/>"#).count(), 1);
    // Both boxes checked in Word come back as a list of both options.
    let edited = edit_parts(&output, |name, xml| match name {
        "word/document.xml" => xml.replace(
            r#"<w14:checked w14:val="0"/>"#,
            r#"<w14:checked w14:val="1"/>"#,
        ),
        _ => xml,
    });
    let (back_markdown, _) = back(&edited, &profile);
    let both = "access:\n  - Open\n  - Restricted\n";
    assert!(back_markdown.contains(both), "{back_markdown}");
}

#[test]
fn tpl_41_a_drop_down_list_gets_the_first_value() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile.fields.get_mut("classification").unwrap().multiple = true;
    let markdown = MARKDOWN.replace(
        "classification: Restricted\n",
        "classification: [Restricted, Open]\n",
    );
    let (output, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-26", "TPL-41"], "{warnings:?}");
    let first = warnings.iter().find(|w| w.id == "TPL-41").unwrap();
    assert_eq!(first.text.key(), "TPL-41.first-item");
    let footer = part(&output, "word/footer1.xml");
    assert!(
        footer.contains(">Restricted<") && !footer.contains(">Open<"),
        "{footer}"
    );
}

#[test]
fn tpl_41_a_value_outside_the_options_of_a_text_place_warns() {
    let template = controls_template();
    let mut profile = inspect(&template).unwrap().value;
    profile.fields.get_mut("project").unwrap().options = vec!["Atlas".into(), "Orbis".into()];
    let (output, warnings) = convert(profile.clone(), template.clone(), MARKDOWN);
    assert_eq!(ids(&warnings), ["TPL-26"], "{warnings:?}");
    let markdown = MARKDOWN.replace("project: Orbis", "project: Titan");
    let (outside, warnings) = convert(profile, template, &markdown);
    assert_eq!(ids(&warnings), ["TPL-26", "TPL-41"], "{warnings:?}");
    assert!(part(&output, "word/document.xml").contains("Project: Orbis"));
    assert!(part(&outside, "word/document.xml").contains("Project: Titan"));
}

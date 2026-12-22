//! `formwork profile`: list, show, save, set, remove, and the language variants.

use std::fs;

use serde_json::Value;

use crate::cli::formwork;
use crate::common::{self, CORP, Home, template};

#[test]
fn installed_profiles_are_replaced_only_with_force() {
    let home = Home::new();
    home.write("model.docx", template());
    let new = |extra: &[&str]| {
        let args = [
            &["profile", "new", "--from", "model.docx", "--id", "corp"],
            extra,
        ]
        .concat();
        formwork(&home, &args)
    };
    let refused = new(&[]);
    assert_eq!(refused.code, 1);
    assert!(
        refused.stderr.contains("profile corp is already installed")
            && refused.stderr.contains("--force"),
        "{}",
        refused.stderr
    );
    assert_eq!(new(&["--force"]).code, 0);

    formwork(
        &home,
        &["profile", "export", "corp", "-o", "corp.formwork-profile"],
    );
    let import = |extra: &[&str]| {
        let args = [&["profile", "import", "corp.formwork-profile"], extra].concat();
        formwork(&home, &args)
    };
    assert_eq!(import(&[]).code, 1);
    assert_eq!(import(&["--force"]).code, 0);
}

#[test]
fn profile_commands_manage_the_store() {
    let home = Home::new();
    let list = formwork(&home, &["profile", "list"]);
    assert_eq!(
        (list.code, list.stdout.as_str()),
        (
            0,
            "corp\tCorporate\t-\t-\ten\tword\ndefault\tDefault\t-\t-\ten\tword\n"
        )
    );

    let show = formwork(&home, &["profile", "show", "corp"]);
    assert_eq!(show.code, 0);
    assert!(show.stdout.starts_with("id: corp\n"), "{}", show.stdout);
    assert!(
        show.stdout.contains("\nvariants:\n  en:\n"),
        "{}",
        show.stdout
    );
    assert_eq!(formwork(&home, &["profile", "show", "nope"]).code, 1);

    home.write("Company Report.docx", template());
    let new = formwork(
        &home,
        &["profile", "new", "--from", "Company Report.docx", "--json"],
    );
    assert_ne!(new.code, 1, "{}", new.stderr);
    assert_eq!(new.json()["value"]["id"], "company-report");
    assert_eq!(new.json()["value"]["name"], "Company Report");

    let export = formwork(&home, &["profile", "export", "company-report"]);
    assert_eq!(export.code, 0, "{}", export.stderr);
    assert_eq!(export.stdout, "company-report.formwork-profile\n");
    let again = formwork(&home, &["profile", "export", "company-report"]);
    assert_eq!(again.code, 1);
    let forced = formwork(
        &home,
        &[
            "profile",
            "export",
            "company-report",
            "--force",
            "-o",
            "x.formwork-profile",
        ],
    );
    assert_eq!(forced.code, 0, "{}", forced.stderr);

    let other = Home::new();
    fs::copy(
        home.work().join("x.formwork-profile"),
        other.work().join("x.formwork-profile"),
    )
    .unwrap();
    let import = formwork(&other, &["profile", "import", "x.formwork-profile"]);
    assert_eq!(
        (import.code, import.stdout.as_str()),
        (0, "company-report\n")
    );
    let ids = formwork(&other, &["profile", "list", "--json"]).json()["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["company-report", "corp", "default"]);
}

#[test]
fn profile_list_filters_by_organization_kind_and_language() {
    let home = Home::new();
    home.write("Note.docx", template());
    let new = formwork(
        &home,
        &[
            "profile",
            "new",
            "--from",
            "Note.docx",
            "--organization",
            "ACME",
            "--kind",
            "Memo",
            "--lang",
            "fr-FR",
        ],
    );
    assert_eq!(
        (new.code, new.stdout.as_str()),
        (0, "note\n"),
        "{}",
        new.stderr
    );
    let list = |filter: &[&str]| -> String {
        let run = formwork(&home, &[&["profile", "list"], filter].concat());
        assert_eq!(run.code, 0, "{}", run.stderr);
        run.stdout.clone()
    };
    assert_eq!(
        list(&["--organization", "acme"]),
        "note\tNote\tACME\tMemo\tfr\tword\n"
    );
    assert_eq!(
        list(&["--kind", "Memo", "--lang", "fr"]),
        "note\tNote\tACME\tMemo\tfr\tword\n"
    );
    assert_eq!(list(&["--lang", "de"]), "");
    assert_eq!(list(&["--lang", "en-US"]).lines().count(), 2);

    let json = formwork(
        &home,
        &["profile", "list", "--organization", "ACME", "--json"],
    )
    .json();
    let note = &json["value"][0];
    assert_eq!(note["kind"], "Memo");
    assert_eq!(note["default_lang"], "fr");
    assert_eq!(note["variants"]["fr"]["template"], "templates/fr.docx");
}

#[test]
fn profile_remove_deletes_a_profile_and_brings_back_the_built_in_default() {
    let home = Home::new();
    let removed = formwork(&home, &["profile", "remove", "corp"]);
    assert_eq!((removed.code, removed.stdout.as_str()), (0, "corp\n"));
    assert_eq!(formwork(&home, &["profile", "show", "corp"]).code, 1);
    let unknown = formwork(&home, &["profile", "remove", "corp"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("corp"), "{}", unknown.stderr);

    // The installed `default` goes; replacing it without `--name` keeps the name.
    assert_eq!(formwork(&home, &["profile", "remove", "default"]).code, 0);
    assert_eq!(formwork(&home, &["profile", "show", "default"]).code, 0);
    let again = formwork(&home, &["profile", "remove", "default"]);
    assert_eq!(again.code, 1);
    assert!(again.stderr.contains("built-in"), "{}", again.stderr);

    home.write("Company Report.docx", template());
    let new = formwork(
        &home,
        &[
            "profile",
            "new",
            "--from",
            "Company Report.docx",
            "--id",
            "default",
            "--json",
        ],
    );
    assert_ne!(new.code, 1, "{}", new.stderr);
    assert_eq!(new.json()["value"]["name"], "Default");
}

#[test]
fn profile_variant_adds_removes_and_sets_the_default() {
    let home = Home::new();
    let add = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "fr"],
    );
    assert_eq!(
        (add.code, add.stdout.as_str()),
        (0, "corp\tCorporate\t-\t-\ten,fr\tword\n"),
        "{}",
        add.stderr
    );
    home.write("de.docx", template());
    let args = [
        "profile",
        "variant",
        "add",
        "corp",
        "--lang",
        "de",
        "--copy",
        "fr",
        "--template",
        "de.docx",
    ];
    assert_eq!(formwork(&home, &args).code, 0);
    let again = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "fr"],
    );
    assert_eq!(again.code, 1);
    assert!(
        again.stderr.contains("already has a fr variant"),
        "{}",
        again.stderr
    );

    let default = formwork(
        &home,
        &[
            "profile", "variant", "default", "corp", "--lang", "fr", "--json",
        ],
    );
    assert_eq!(default.json()["value"]["default_lang"], "fr");
    let removed = formwork(
        &home,
        &["profile", "variant", "remove", "corp", "--lang", "fr"],
    );
    assert_eq!(removed.code, 2, "a removed default variant warns");
    assert!(removed.stderr.starts_with("PRF-04: "), "{}", removed.stderr);
    assert_eq!(removed.stdout, "corp\tCorporate\t-\t-\ten,de\tword\n");
    formwork(
        &home,
        &["profile", "variant", "remove", "corp", "--lang", "de"],
    );
    let last = formwork(
        &home,
        &["profile", "variant", "remove", "corp", "--lang", "en"],
    );
    assert_eq!(last.code, 1);
    assert!(last.stderr.contains("only variant"), "{}", last.stderr);
}

#[test]
fn profile_places_and_suggestions_show_the_template() {
    let home = Home::new();
    let places = formwork(&home, &["profile", "places", "corp"]);
    assert_eq!(places.code, 0, "{}", places.stderr);
    assert!(
        places
            .stdout
            .lines()
            .any(|line| line == "text:TITRE\tplaceholder\tcover\t-\ttitle"),
        "{}",
        places.stdout
    );
    assert!(
        places
            .stdout
            .contains("text:Access: ACCESS\ttext\tcover\t-\t-\n")
    );
    let json = formwork(
        &home,
        &["profile", "places", "corp", "--lang", "en", "--json"],
    );
    assert_eq!(json.json()["value"][0]["used_by"][0], "title");
    assert_eq!(
        formwork(&home, &["profile", "places", "corp", "--lang", "de"]).code,
        1
    );

    let shown = formwork(
        &home,
        &["profile", "show", "corp", "--suggestions", "--json"],
    );
    assert_eq!(shown.json()["value"]["id"], "corp");
    assert_eq!(
        shown.json()["value"]["suggestions"]["en"],
        serde_json::json!({})
    );
    let plain = formwork(&home, &["profile", "show", "corp"]);
    assert!(!plain.stdout.contains("suggestions"), "{}", plain.stdout);
}

#[test]
fn profile_save_writes_an_edited_mapping_over_the_profile() {
    let home = Home::new();
    let shown = formwork(&home, &["profile", "show", "corp"]).stdout.clone();
    home.write(
        "corp.yaml",
        shown.replace("name: Corporate", "name: Edited corporate"),
    );
    let saved = formwork(
        &home,
        &["profile", "save", "corp", "--mapping", "corp.yaml"],
    );
    assert_eq!(
        (saved.code, saved.stdout.as_str()),
        (0, "corp\n"),
        "{}",
        saved.stderr
    );
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(json["value"]["name"], "Edited corporate");
    assert_eq!(json["value"]["variants"]["en"]["template"], "template.docx");
    let fields = json["value"]["variants"]["en"]["fields"].clone();

    // The settings of one variant, format 1 keys: the family keys change nothing (D2).
    home.write(
        "variant.yaml",
        "id: zzz\nname: One\ntemplate: x.docx\nbody:\n  start: marker\n",
    );
    let args = [
        "profile",
        "save",
        "corp",
        "--mapping",
        "variant.yaml",
        "--lang",
        "en",
    ];
    assert_eq!(formwork(&home, &args).code, 0);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(json["value"]["name"], "Edited corporate");
    // The fields the settings leave out stay as installed.
    assert_eq!(json["value"]["variants"]["en"]["fields"], fields);
    assert_eq!(json["value"]["variants"]["en"]["template"], "template.docx");
    // A small change: the typography alone, without `body`.
    home.write("variant.yaml", "typography:\n  ellipsis: false\n");
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let english = &json["value"]["variants"]["en"];
    assert_eq!(english["typography"]["ellipsis"], false);
    assert_eq!(english["fields"], fields);
    // The settings alone, as MCP `save_profile` takes them.
    home.write(
        "variant.yaml",
        "body: {start: marker}\nfields:\n  title: {target: \"cc:title\"}\n",
    );
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(
        json["value"]["variants"]["en"]["fields"]["title"]["target"],
        "cc:title"
    );
    let missing = formwork(
        &home,
        &["profile", "save", "nope", "--mapping", "variant.yaml"],
    );
    assert_eq!(missing.code, 1);
}

#[test]
fn profile_save_takes_a_layout_part_and_profile_show_prints_it() {
    let home = Home::new();
    let before = formwork(&home, &["profile", "show", "corp"]);
    assert!(!before.stdout.contains("layout"), "{}", before.stdout);
    let show = || formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let fields = show()["value"]["variants"]["en"]["fields"].clone();

    home.write(
        "layout.yaml",
        "layout:\n  tables: {width: page}\n  \
         headings: {page_break_before: [2, 1], page_break_after: [3]}\n  toc_levels: 2\n",
    );
    let args = ["profile", "save", "corp", "--mapping", "layout.yaml"];
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let shown = formwork(&home, &["profile", "show", "corp"]);
    assert!(
        shown.stdout.contains(
            "    layout:\n      tables:\n        width: page\n      headings:\n        \
             page_break_before:\n        - 1\n        - 2\n        page_break_after:\n        \
             - 3\n      toc_levels: 2\n"
        ),
        "{}",
        shown.stdout
    );
    // The layout alone keeps the rest of the variant.
    assert_eq!(show()["value"]["variants"]["en"]["fields"], fields);
    // The part is saved whole.
    home.write("layout.yaml", "layout:\n  widow_control: true\n");
    assert_eq!(formwork(&home, &args).code, 0);
    let only = serde_json::json!({ "widow_control": true });
    assert_eq!(show()["value"]["variants"]["en"]["layout"], only);
    // An invalid rule names its key, and nothing is saved.
    home.write("layout.yaml", "layout:\n  toc_levels: 12\n");
    let invalid = formwork(&home, &args);
    assert_eq!(invalid.code, 1);
    assert!(
        invalid
            .stderr
            .contains("toc_levels: 12 is not between 1 and 9"),
        "{}",
        invalid.stderr
    );
    assert_eq!(show()["value"]["variants"]["en"]["layout"], only);
}

/// A template whose `heading 1` starts a page, with a cover title in that style.
fn breaking_template() -> Vec<u8> {
    const STYLE: &str = r#"<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:pageBreakBefore/></w:pPr></w:style>"#;
    const COVER: &str = r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Acme annual report</w:t></w:r></w:p>"#;
    common::rewrite_parts(common::docx_of(&["{{body}}"]), |name, data| {
        Some(match name {
            "word/styles.xml" => data.replace("</w:styles>", &format!("{STYLE}</w:styles>")),
            "word/document.xml" => data.replace("<w:body>", &format!("<w:body>{COVER}")),
            _ => data,
        })
    })
}

#[test]
fn inspect_and_profile_show_print_the_layout_report() {
    let home = Home::new();
    home.write("breaking.docx", breaking_template());
    let run = formwork(&home, &["inspect", "breaking.docx"]);
    assert_ne!(run.code, 1, "{}", run.stderr);
    for line in [
        "\n\n# Layout: what the template already does (unset: it does not say)\n",
        "\n#   tables.width: content, a hint only\n",
        "\n#   headings.page_break_before: level 1 on (style \"heading 1\"); other levels unset\n",
        "\n#   toc_levels: no TOC in the template\n",
        "\n#   outside the body, a level 1 heading rule also reaches \"Acme annual report\" \
         (style \"heading 1\")\n",
    ] {
        assert!(run.stdout.contains(line), "{line}\n{}", run.stdout);
    }
    // The report is comments: the output is still the proposed profile.
    let proposal: Value = serde_saphyr::from_str(&run.stdout).unwrap();
    assert_eq!(proposal["body"]["start"], "marker");
    assert!(proposal.get("layout_report").is_none());
    let json = formwork(&home, &["inspect", "breaking.docx", "--json"]).json();
    let report = &json["value"]["layout_report"];
    assert_eq!(report["page_break_before"][0]["state"], "on");
    assert_eq!(report["outside_body"][0]["text"], "Acme annual report");
    assert_eq!(json["value"]["body"]["start"], "marker");

    let args = ["profile", "new", "--from", "breaking.docx", "--id", "acme"];
    let created = formwork(&home, &args);
    assert_ne!(created.code, 1, "{}", created.stderr);
    let plain = formwork(&home, &["profile", "show", "acme"]);
    assert!(!plain.stdout.contains("# Layout"), "{}", plain.stdout);
    let shown = formwork(&home, &["profile", "show", "acme", "--layout-report"]);
    assert_eq!(shown.code, 0, "{}", shown.stderr);
    for line in [
        "\n# Layout: what the template of the und variant already does",
        "\n#   headings.page_break_before: level 1 on (style \"heading 1\"); other levels unset\n",
        "\n#   headings.keep_with_next: unset\n",
    ] {
        assert!(shown.stdout.contains(line), "{line}\n{}", shown.stdout);
    }
    // It can still be saved back.
    home.write("acme.yaml", &shown.stdout);
    let saved = formwork(
        &home,
        &["profile", "save", "acme", "--mapping", "acme.yaml"],
    );
    assert_eq!(saved.code, 0, "{}", saved.stderr);
    let args = ["profile", "show", "acme", "--layout-report", "--json"];
    let json = formwork(&home, &args).json();
    let report = &json["value"]["layout_report"]["und"];
    assert_eq!(report["page_break_before"][0]["state"], "on");
    assert_eq!(report["outside_body"][0]["level"], 1);
}

#[test]
fn a_variant_without_a_layout_report_still_shows_the_profile() {
    let home = Home::new();
    // `de` keeps the marker template; `en` asks for a TOC its template lacks.
    let added = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "de"],
    );
    assert_eq!(added.code, 0, "{}", added.stderr);
    home.write("toc.yaml", "body:\n  start: after-toc\n");
    let args = [
        "profile",
        "save",
        "corp",
        "--mapping",
        "toc.yaml",
        "--lang",
        "en",
    ];
    let saved = formwork(&home, &args);
    assert_eq!(saved.code, 0, "{}", saved.stderr);

    let shown = formwork(&home, &["profile", "show", "corp", "--layout-report"]);
    assert_eq!(shown.code, 0, "{}", shown.stderr);
    assert!(
        shown.stdout.contains(
            "\n# Layout of the en variant: the Word template has no table of contents, but the profile starts the body after it"
        ),
        "{}",
        shown.stdout
    );
    // The reports follow the variant order, as the YAML above them.
    let position = |text: &str| shown.stdout.find(text).unwrap();
    assert_eq!(
        position("\n  en:\n") < position("\n  de:\n"),
        position("en variant") < position("de variant"),
        "{}",
        shown.stdout
    );
    let json = formwork(
        &home,
        &["profile", "show", "corp", "--layout-report", "--json"],
    )
    .json();
    assert_eq!(json["value"]["layout_report"]["en"], Value::Null);
    assert!(json["value"]["layout_report"]["de"].is_object());
    let error = json["value"]["layout_errors"]["en"].as_str().unwrap();
    assert!(error.contains("table of contents"), "{error}");
    assert!(json["value"]["layout_errors"].get("de").is_none());
}

/// `profile show --suggestions --layout-report` loads the profile once and shows what the
/// store-level calls give for it.
#[test]
fn profile_show_reports_what_the_store_level_calls_give() {
    let home = Home::new();
    let store = home.store();
    let added = formwork(
        &home,
        &["profile", "variant", "add", "corp", "--lang", "fr"],
    );
    assert_eq!(added.code, 0, "{}", added.stderr);
    let args = [
        "profile",
        "show",
        "corp",
        "--suggestions",
        "--layout-report",
        "--json",
    ];
    let shown = formwork(&home, &args).json();
    let suggestions = formwork_ops::profile_suggestions(&store, CORP).unwrap();
    assert_eq!(
        shown["value"]["suggestions"],
        serde_json::to_value(suggestions).unwrap()
    );
    for lang in ["en", "fr"] {
        let report = formwork_ops::template_layout(&store, CORP, Some(lang)).unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(shown["value"]["layout_report"][lang], report, "{lang}");
    }
}

#[test]
fn profile_set_changes_the_four_values_and_keeps_the_rest() {
    let home = Home::new();
    let before = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let set = formwork(
        &home,
        &[
            "profile",
            "set",
            "corp",
            "--name",
            "Corporate 2",
            "--organization",
            "ACME",
            "--kind",
            "Report",
            "--output-name",
            "{title}-V{version}",
        ],
    );
    assert_eq!(
        (set.code, set.stdout.as_str()),
        (0, "corp\tCorporate 2\tACME\tReport\ten\tword\n"),
        "{}",
        set.stderr
    );
    let after = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(after["value"]["output_name"], "{title}-V{version}");
    // Nothing but the four values and the save date changed.
    let strip = |mut json: Value| {
        for key in ["name", "organization", "kind", "output_name", "modified"] {
            json["value"].as_object_mut().unwrap().remove(key);
        }
        json
    };
    assert_eq!(strip(before), strip(after));

    // An empty value clears an optional one; an empty name is the id.
    let cleared = formwork(
        &home,
        &[
            "profile",
            "set",
            "corp",
            "--name",
            "",
            "--organization",
            "",
            "--output-name",
            "",
        ],
    );
    assert_eq!(
        (cleared.code, cleared.stdout.as_str()),
        (0, "corp\tcorp\t-\tReport\ten\tword\n"),
        "{}",
        cleared.stderr
    );
    let shown = formwork(&home, &["profile", "show", "corp"]).stdout.clone();
    assert!(!shown.contains("output_name"), "{shown}");

    // PRF-02: a pattern that cannot name a file is refused, nothing is saved.
    for pattern in ["{title", "{}-V"] {
        let bad = formwork(&home, &["profile", "set", "corp", "--output-name", pattern]);
        assert_eq!(bad.code, 1, "{pattern}");
        assert!(bad.stderr.contains("PRF-02"), "{}", bad.stderr);
    }
    let none = formwork(&home, &["profile", "set", "corp"]);
    assert_eq!(none.code, 1, "a change is required");
    let unknown = formwork(&home, &["profile", "set", "nope", "--kind", "x"]);
    assert_eq!(unknown.code, 1);
}

#[test]
fn prf_02_a_malformed_output_name_warns_on_save_and_is_refused_by_set() {
    let home = Home::new();
    let shown = formwork(&home, &["profile", "show", "corp"]).stdout.clone();
    let edited: Vec<String> = shown
        .lines()
        .filter(|line| !line.starts_with("output_name:"))
        .map(str::to_owned)
        .collect();
    home.write(
        "corp.yaml",
        format!("{}\noutput_name: \"{{title\"\n", edited.join("\n")),
    );
    let saved = formwork(
        &home,
        &["profile", "save", "corp", "--mapping", "corp.yaml"],
    );
    assert_eq!(saved.code, 2, "{}", saved.stderr);
    assert!(saved.stderr.starts_with("PRF-02: "), "{}", saved.stderr);
    let json = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(json["value"]["output_name"], "{title");
    // Saving again is not refused; `profile set` refuses a new malformed pattern.
    assert_eq!(
        formwork(
            &home,
            &["profile", "save", "corp", "--mapping", "corp.yaml"]
        )
        .code,
        2
    );
    let set = formwork(&home, &["profile", "set", "corp", "--output-name", "{}"]);
    assert_eq!(set.code, 1);
    assert!(set.stderr.contains("PRF-02"), "{}", set.stderr);
}

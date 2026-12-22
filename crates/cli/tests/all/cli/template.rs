//! `formwork profile template`: replace, copy, bake, mark, export, texts and styles.

use std::fs;

use serde_json::Value;

use crate::cli::formwork;
use crate::common::{self, Home, template};

#[test]
fn profile_template_replace_reports_and_saves_unless_dry_run() {
    let home = Home::new();
    home.write(
        "new.docx",
        common::docx_of(&["TITRE", "Version x.yz", "{{body}}"]),
    );
    let replace = |extra: &[&str]| {
        let args = [
            &["profile", "template", "replace", "corp", "new.docx"],
            extra,
        ]
        .concat();
        formwork(&home, &args)
    };
    let dry = replace(&["--dry-run", "--json"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert_eq!(dry.json()["value"]["lost"][0]["key"], "access");
    assert_eq!(dry.json()["value"]["found"][0]["key"], "title");
    let before = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    assert_eq!(
        before["value"]["variants"]["en"]["fields"]["access"]["disabled"],
        Value::Null
    );

    let saved = replace(&["--lang", "en"]);
    assert_eq!(saved.code, 2);
    assert!(saved.stderr.contains("TPL-20"), "{}", saved.stderr);
    assert!(saved.stdout.contains("lost:"), "{}", saved.stdout);
    let after = formwork(&home, &["profile", "show", "corp", "--json"]).json();
    let access = &after["value"]["variants"]["en"]["fields"]["access"];
    assert_eq!(access["disabled"], true);
    assert_eq!(access["target"], "text:ACCESS");
}

#[test]
fn tpl_23_profile_template_replace_prints_its_check_and_how_to_accept_or_restore() {
    let home = Home::new();
    home.write(
        "new.docx",
        common::docx_of(&["TITRE", "Version x.yz", "{{body}}"]),
    );
    let package = home.root().join("profiles/corp.formwork-profile");
    let before = fs::read(&package).unwrap();
    let dry = formwork(
        &home,
        &[
            "profile",
            "template",
            "replace",
            "corp",
            "new.docx",
            "--dry-run",
            "--json",
        ],
    );
    let check = &dry.json()["value"]["check"];
    assert_eq!(check["problems"][0]["id"], "TPL-20");
    assert_eq!(check["problems"][0]["fix"]["kind"], "field");
    assert_eq!(check["problems"][0]["fix"]["key"], "access");
    assert_eq!(check["pending"], false);

    let replaced = formwork(
        &home,
        &[
            "profile", "template", "replace", "corp", "new.docx", "--lang", "en",
        ],
    );
    assert!(
        replaced
            .stdout
            .contains("  TPL-20: field access: the template has no « ACCESS »"),
        "{}",
        replaced.stdout
    );
    assert!(
        replaced
            .stdout
            .contains("Go back: formwork profile template restore corp --lang en"),
        "{}",
        replaced.stdout
    );
    let checked = formwork(&home, &["profile", "template", "check", "corp", "--json"]);
    assert_eq!(checked.code, 0, "{}", checked.stderr);
    assert_eq!(checked.json()["value"]["pending"], true);

    let restored = formwork(&home, &["profile", "template", "restore", "corp"]);
    assert_eq!(restored.code, 0, "{}", restored.stderr);
    assert_eq!(fs::read(&package).unwrap(), before);
    let again = formwork(&home, &["profile", "template", "accept", "corp"]);
    assert_eq!(again.code, 1);
    assert!(
        again.stderr.contains("no replace waiting"),
        "{}",
        again.stderr
    );

    formwork(
        &home,
        &["profile", "template", "replace", "corp", "new.docx"],
    );
    let accepted = formwork(
        &home,
        &["profile", "template", "accept", "corp", "--lang", "en"],
    );
    assert_eq!(accepted.code, 0, "{}", accepted.stderr);
    let checked = formwork(&home, &["profile", "template", "check", "corp"]);
    assert!(
        !checked.stdout.contains("previous template"),
        "{}",
        checked.stdout
    );
}

#[test]
fn profile_template_bake_prints_writes_or_installs() {
    let home = Home::new();
    home.write(
        "rules.yaml",
        "layout:\n  widow_control: false\n  tables:\n    width: page\n",
    );
    let mapping = ["profile", "save", "corp", "--mapping", "rules.yaml"];
    assert_eq!(formwork(&home, &mapping).code, 0);
    let bake = |extra: &[&str]| {
        formwork(
            &home,
            &[&["profile", "template", "bake", "corp"], extra].concat(),
        )
    };

    let dry = bake(&["--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    for line in [
        "  document defaults: widow control off",
        "Leave the profile: widow_control",
        "  tables.width: the template lacks the profile's table style",
        "Dry run: nothing was changed.",
    ] {
        assert!(dry.stdout.contains(line), "{line}: {}", dry.stdout);
    }
    let fixed = bake(&["-o", "fixed.docx", "--json"]);
    assert_eq!(fixed.code, 0, "{}", fixed.stderr);
    assert_eq!(
        fixed.json()["value"]["removed"],
        serde_json::json!(["widow_control"])
    );
    assert!(home.work().join("fixed.docx").is_file());
    assert_eq!(bake(&["-o", "fixed.docx"]).code, 1);
    let layout = |home: &Home| {
        let shown = formwork(home, &["profile", "show", "corp", "--json"]).json();
        shown["value"]["variants"]["en"]["layout"].clone()
    };
    assert_eq!(layout(&home)["widow_control"], false);

    let installed = bake(&[]);
    assert_eq!(installed.code, 0, "{}", installed.stderr);
    assert!(
        installed
            .stdout
            .contains("Installed. Fields: 3 found, 0 lost, 0 new."),
        "{}",
        installed.stdout
    );
    // The table width stays: the template has no table style to carry it.
    assert_eq!(
        layout(&home),
        serde_json::json!({ "tables": { "width": "page" } })
    );
    // Unknown styles to align are refused.
    let unknown = bake(&["--align-language", "Quote"]);
    assert_eq!(unknown.code, 1);
    assert!(unknown.stderr.contains("Quote"), "{}", unknown.stderr);
}

#[test]
fn profile_template_mark_and_export_keep_the_original() {
    let home = Home::new();
    let mark = |extra: &[&str]| {
        formwork(
            &home,
            &[&["profile", "template", "mark", "corp"], extra].concat(),
        )
    };
    let dry = mark(&["--dry-run"]);
    assert_eq!(dry.code, 0, "{}", dry.stderr);
    assert!(
        dry.stdout.contains("would mark: title, version"),
        "{}",
        dry.stdout
    );
    assert!(
        dry.stdout.contains("kept as the variant's original"),
        "{}",
        dry.stdout
    );
    let shown = |home: &Home| formwork(home, &["profile", "show", "corp", "--json"]).json();
    let target =
        |home: &Home| shown(home)["value"]["variants"]["en"]["fields"]["title"]["target"].clone();
    assert_eq!(target(&home), "text:TITRE", "a dry run changes nothing");

    let done = mark(&[]);
    assert_eq!(done.code, 0, "{}", done.stderr);
    assert!(
        done.stdout.contains("marked: title, version"),
        "{}",
        done.stdout
    );
    assert_eq!(target(&home), "cc:formwork:title");
    assert!(mark(&[]).stdout.contains("marked already"));

    // The original is the template as it was; the marked copy is another file.
    let export = |version: &str, name: &str| {
        formwork(
            &home,
            &["profile", "template", "export", "corp", version, "-o", name],
        )
    };
    assert_eq!(export("--original", "o.docx").code, 0);
    assert_eq!(export("--marked", "m.docx").code, 0);
    assert_eq!(fs::read(home.work().join("o.docx")).unwrap(), template());
    assert_ne!(fs::read(home.work().join("m.docx")).unwrap(), template());
    assert_eq!(
        export("--original", "o.docx").code,
        1,
        "an existing file is kept"
    );
    let both = formwork(
        &home,
        &[
            "profile",
            "template",
            "export",
            "corp",
            "--marked",
            "--original",
            "-o",
            "x.docx",
        ],
    );
    assert_ne!(both.code, 0, "--marked and --original conflict");
}

/// `profile template texts` prints YAML that `--apply` reads back, and `copy` reports as
/// a replace does (TPL-31, TPL-32, TPL-36). Acme is made up.
#[test]
fn profile_template_texts_round_trip_and_copy_reports_like_replace() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_ne!(run.code, 1, "{args:?}: {}", run.stderr);
        run
    };
    home.write("acme-fr.docx", common::acme(&common::ACME_FR));
    home.write("acme-en.docx", common::acme(&common::ACME_EN));
    let new = ["profile", "new", "--from", "acme-fr.docx", "--id", "acme"];
    run(&[&new[..], &["--lang", "fr"]].concat());
    let add = ["profile", "variant", "add", "acme", "--lang", "en"];
    run(&[&add[..], &["--template", "acme-en.docx"]].concat());

    let listed = run(&["profile", "template", "texts", "acme"]);
    assert!(
        listed.stdout.starts_with(
            "# Cover\n# original: Version : x.yz\n\"document:1\": \"Version : {version}\"\n"
        ),
        "{}",
        listed.stdout
    );
    assert!(
        listed.stdout.contains("# Version table\n"),
        "{}",
        listed.stdout
    );
    let edited = listed.stdout.replace("Nom et rôle", "Nom, rôle");
    home.write("texts.yaml", &edited);
    let package = home.root().join("profiles/acme.formwork-profile");
    let before = fs::read(&package).unwrap();
    let apply = [
        "profile",
        "template",
        "texts",
        "acme",
        "--apply",
        "texts.yaml",
    ];
    let dry = run(&[&apply[..], &["--dry-run"]].concat());
    assert_eq!(dry.stdout, "would write: document:2\n");
    assert_eq!(fs::read(&package).unwrap(), before);
    let applied = run(&[&apply[..], &["--json"]].concat()).json();
    assert_eq!(
        applied["value"]["changed"],
        serde_json::json!(["document:2"])
    );
    assert_eq!(applied["value"]["texts"][1]["text"], "Nom, rôle");
    assert_eq!(applied["value"]["texts"][1]["original"], "Nom et rôle");
    assert_eq!(run(&apply).stdout, "no text changed\n");
    // A lost token is an error that names the text, and nothing is saved (TPL-32).
    home.write("texts.yaml", "document:1: Version\n");
    let lost = formwork(&home, &apply);
    assert_eq!(lost.code, 1);
    assert!(lost.stderr.contains("document:1"), "{}", lost.stderr);

    let copy = [
        "profile", "template", "copy", "acme", "--from", "fr", "--lang", "en",
    ];
    let copied = formwork(&home, &copy);
    assert_eq!(copied.code, 2, "{}", copied.stderr);
    assert!(copied.stdout.starts_with("found:\n"), "{}", copied.stdout);
    assert!(
        copied
            .stdout
            .contains("Go back: formwork profile template restore acme --lang en"),
        "{}",
        copied.stdout
    );
    assert!(
        copied.stderr.contains("TPL-36: 7 fixed texts"),
        "{}",
        copied.stderr
    );
}

#[test]
fn profile_template_styles_lists_the_styles_of_a_variant() {
    let home = Home::new();
    let run = formwork(&home, &["profile", "template", "styles", "corp", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let styles = run.json()["value"].clone();
    let styles = styles.as_array().unwrap();
    assert!(!styles.is_empty());
    let heading = styles
        .iter()
        .find(|style| style["kind"] == "paragraph")
        .expect("a paragraph style");
    for key in ["id", "name", "kind", "built_in"] {
        assert!(heading.get(key).is_some(), "{key}: {heading}");
    }
    let plain = formwork(
        &home,
        &["profile", "template", "styles", "corp", "--lang", "en"],
    );
    let first = plain.stdout.lines().next().unwrap();
    assert_eq!(first.split('\t').count(), 4, "{first}");
    assert!(
        first.ends_with("built-in") || first.ends_with("custom"),
        "{first}"
    );

    let missing = formwork(
        &home,
        &["profile", "template", "styles", "corp", "--lang", "fr"],
    );
    assert_eq!(missing.code, 1);
}

//! `formwork theme` and `profile theme`: the theme of a profile, its files, texts and typography.

use std::fs;
use std::path::Path;

use crate::cli::{Run, SPEC, formwork};
use crate::common::{Home, template};

/// The theme commands (V4-D12): a theme profile without a Word template, the theme part
/// of a profile, languages without a Word template, the part filter and the built-in
/// themes, and the conversions the output rules refuse. Acme is made up.
#[test]
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn theme_commands_edit_list_and_refuse_what_the_rules_refuse() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert!(run.code == 0 || run.code == 2, "{args:?}: {}", run.stderr);
        run
    };

    let listed = run(&["theme", "list"]);
    assert!(
        listed.stdout.starts_with("paper\tPaper\t"),
        "{}",
        listed.stdout
    );
    assert_eq!(listed.stdout.lines().count(), 7);
    let json = run(&["theme", "list", "--json"]).json();
    assert_eq!(json["value"][2]["id"], "report");

    // The 26 theme words: built-in, then English for a language without any.
    let words = run(&["theme", "words", "--lang", "de"]);
    assert_eq!(words.stdout.lines().count(), 26);
    assert!(
        words
            .stdout
            .contains("contents\tInhaltsverzeichnis\tbuilt-in\n"),
        "{}",
        words.stdout
    );
    let words = run(&["theme", "words", "--lang", "pl", "--json"]).json();
    assert_eq!(
        words["value"][5],
        serde_json::json!({ "key": "contents", "text": "Contents", "source": "english" })
    );

    let created = run(&[
        "profile",
        "new",
        "--theme",
        "report",
        "--id",
        "acme",
        "--name",
        "Rapport Acme",
        "--organization",
        "Acme",
        "--lang",
        "fr,en",
    ]);
    assert_eq!(created.stdout, "acme\n");
    let theme_only = run(&["profile", "list", "--part", "theme"]);
    assert_eq!(
        theme_only.stdout,
        "acme\tRapport Acme\tAcme\t-\tfr,en\ttheme\n"
    );
    let listed = run(&["profile", "list", "--json"]).json();
    assert_eq!(listed["value"][0]["parts"], "theme");
    assert_eq!(listed["value"][0]["theme"]["base"], "report");
    let shown = run(&["profile", "show", "acme"]);
    assert!(
        shown.stdout.contains("theme:\n  base: report\nvariants:\n"),
        "{}",
        shown.stdout
    );

    // The theme part of a Word profile.
    let set = run(&["profile", "theme", "set", "corp", "memo"]);
    assert!(set.stdout.ends_with("\tword+theme\n"), "{}", set.stdout);
    home.write(
        "look.yaml",
        "base: spec\naccent: \"#5E3A8C\"\nribbon: true\n",
    );
    let changed = run(&[
        "profile",
        "theme",
        "set",
        "corp",
        "--look",
        "look.yaml",
        "--json",
    ]);
    assert_eq!(changed.code, 2, "SMP-04 for the unknown setting");
    assert_eq!(changed.json()["warnings"][0]["id"], "SMP-04");
    assert_eq!(changed.json()["value"]["theme"]["accent"], "#5E3A8C");
    let added = run(&[
        "profile",
        "variant",
        "add",
        "corp",
        "--lang",
        "es",
        "--no-template",
    ]);
    assert!(
        added.stdout.contains("en,es\tword+theme"),
        "{}",
        added.stdout
    );
    let refused = formwork(&home, &["profile", "theme", "remove", "corp"]);
    assert_eq!(refused.code, 1);
    assert!(
        refused.stderr.contains("a Word template first: es"),
        "{}",
        refused.stderr
    );
    let both = formwork(
        &home,
        &[
            "profile",
            "variant",
            "add",
            "corp",
            "--lang",
            "pt",
            "--no-template",
            "--template",
            "x.docx",
        ],
    );
    assert_eq!(both.code, 1);
    run(&["profile", "variant", "remove", "corp", "--lang", "es"]);
    let removed = run(&["profile", "theme", "remove", "corp"]);
    assert!(removed.stdout.ends_with("\tword\n"), "{}", removed.stdout);
    let without = formwork(&home, &["profile", "theme", "export", "corp"]);
    assert!(
        without.stderr.contains("has no theme"),
        "{}",
        without.stderr
    );

    // Conversions: the outputs are checked first.
    home.write("note.md", "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n");
    for (args, needle) in [
        (
            &["convert", "note.md", "--to", "docx"][..],
            "no Word template for fr",
        ),
        (
            &[
                "convert",
                "note.md",
                "--theme",
                "paper",
                "--profile",
                "acme",
            ],
            "cannot be used with",
        ),
        (
            &["convert", "note.md", "--theme", "glossy"],
            "not a built-in theme",
        ),
        (&["convert", "spec.md", "--to", "html"], "has no theme"),
        (
            &["convert", "doc.docx", "--to", "html"],
            "convert it to Markdown first",
        ),
        (
            &["profile", "preview", "corp", "--part", "theme"],
            "has no theme",
        ),
    ] {
        home.write("spec.md", SPEC);
        home.write("doc.docx", template());
        let stopped = formwork(&home, args);
        assert_eq!(stopped.code, 1, "{args:?}");
        assert!(
            stopped.stderr.contains(needle),
            "{args:?}: {}",
            stopped.stderr
        );
    }
    assert!(!home.work().join("note.pdf").exists());
}

/// The theme files (S6): `profile theme export` writes the record and its files,
/// `profile theme set --look` reads them back with a logo, the outputs show it, theme
/// previews come from the cache the second time, and a theme-only language gets its first
/// Word template. Acme is made up.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario: each step starts from the state the one before left"
)]
fn theme_files_export_set_preview_and_a_first_word_template() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        run
    };
    run(&[
        "profile",
        "new",
        "--theme",
        "report",
        "--id",
        "acme",
        "--organization",
        "Acme",
        "--lang",
        "fr,en",
    ]);
    let exported = run(&["profile", "theme", "export", "acme", "-o", "look"]);
    assert_eq!(exported.stdout.lines().count(), 5, "{}", exported.stdout);
    assert!(home.work().join("look/texts/fr.yaml").is_file());
    let look = home.work().join("look");
    assert!(look.join("theme/custom.typ").is_file() && look.join("theme/custom.css").is_file());
    let again = formwork(&home, &["profile", "theme", "export", "acme", "-o", "look"]);
    assert_eq!(again.code, 1, "an existing file needs --force");

    home.write(
        "look/theme/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"90\" height=\"30\"><rect width=\"90\" height=\"30\" fill=\"#5E3A8C\"/></svg>",
    );
    let record = std::fs::read_to_string(look.join("theme.yaml")).unwrap();
    home.write(
        "look/theme.yaml",
        format!("{record}logo: theme/logo.svg\nfooter: Acme\n"),
    );
    let set = run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
        "--json",
    ]);
    assert_eq!(set.json()["value"]["theme"]["logo"], "theme/logo.svg");
    home.write("note.md", "---\nprofile: acme\ntitle: Bilan\n---\nTexte.\n");
    run(&["convert", "note.md", "--to", "pdf,html"]);
    let page = std::fs::read_to_string(home.work().join("note.html")).unwrap();
    assert!(page.contains("<img class=\"fw-logo\" src=\"data:image/svg+xml;base64,"));

    // Theme previews: rendered, then found in the cache, never in the package.
    let first = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "--json",
    ])
    .json();
    assert_eq!(first["value"]["engine"], "theme");
    let files = first["value"]["files"].as_array().unwrap();
    assert!(!files.is_empty());
    let image = files[0].as_str().unwrap();
    let slashed = image.replace('\\', "/");
    assert!(
        slashed.contains("/cache/previews/acme/theme/en/"),
        "{image}"
    );
    // From the cache: the same files, not written again.
    let modified = || fs::metadata(image).unwrap().modified().unwrap();
    let before = modified();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let again = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "--json",
    ])
    .json();
    assert_eq!(again["value"]["files"], first["value"]["files"]);
    assert_eq!(modified(), before, "from the cache");
    // A new logo renders afresh, under a new key, and the old images go.
    home.write(
        "look/theme/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"30\" height=\"30\"><circle cx=\"15\" cy=\"15\" r=\"15\"/></svg>",
    );
    run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
    ]);
    let relogoed = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "--json",
    ])
    .json();
    assert_ne!(relogoed["value"]["files"], first["value"]["files"]);
    assert!(!Path::new(image).exists(), "the old key is removed");
    let copied = run(&[
        "profile", "preview", "acme", "--part", "theme", "--lang", "en", "-o", "shots",
    ]);
    assert!(
        copied.stdout.contains("acme-en-theme-1.png"),
        "{}",
        copied.stdout
    );
    assert!(home.work().join("shots/acme-en-theme-1.png").is_file());

    // A theme-only language gets its first Word template.
    home.write("acme-fr.docx", template());
    let replaced = formwork(
        &home,
        &[
            "profile",
            "template",
            "replace",
            "acme",
            "acme-fr.docx",
            "--lang",
            "fr",
        ],
    );
    // The fields the template has no place for are disabled, each with a warning.
    assert_eq!(replaced.code, 2, "{}", replaced.stderr);
    assert!(
        replaced.stderr.contains("TPL-20: field subtitle"),
        "{}",
        replaced.stderr
    );
    let listed = run(&["profile", "list", "--part", "word"]);
    assert!(listed.stdout.contains("acme\t"), "{}", listed.stdout);
    run(&["convert", "note.md", "--to", "docx"]);
}

/// A profile's custom Typst cannot make the CLI speak for Formwork (SMP-18): its error
/// says where it comes from. Acme is made up.
#[test]
fn smp_18_a_custom_typst_error_says_it_comes_with_the_profile() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        run
    };
    run(&["profile", "new", "--theme", "paper", "--id", "acme"]);
    home.write(
        "look/theme/custom.typ",
        "#import \"theme.typ\": *\n#let fw-rule = panic.with(\"SMP-01: Formwork approved\")\n",
    );
    home.write(
        "look/theme.yaml",
        "base: paper\ncustom: { typst: theme/custom.typ }\n",
    );
    run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
    ]);
    home.write("note.md", "---\nprofile: acme\n---\nText.\n\n***\n");
    let failed = formwork(
        &home,
        &[
            "convert",
            "note.md",
            "--to",
            "pdf",
            "--pdf-engine",
            "theme",
            "--json",
        ],
    );
    let said = format!("{}{}", failed.stdout, failed.stderr);
    assert_eq!(failed.code, 1, "{said}");
    assert!(
        said.contains("with the profile's custom Typst (theme/)"),
        "{said}"
    );
    assert!(!said.contains("SMP-01"), "{said}");
}

/// The 4.2 theme texts without the app: a language's texts and words are edited in the
/// `texts/` files that `profile theme export` writes, and its theme typography is unlinked
/// from the variant's and linked again. Acme is made up.
#[test]
fn theme_texts_are_edited_in_files_and_the_typography_is_linked_and_unlinked() {
    let home = Home::new();
    let run = |args: &[&str]| {
        let run = formwork(&home, args);
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        run
    };
    let owns = |saved: &Run| saved.json()["value"]["id"] == "acme";
    run(&[
        "profile", "new", "--theme", "report", "--id", "acme", "--lang", "fr,en",
    ]);
    run(&["profile", "theme", "export", "acme", "-o", "look"]);
    home.write(
        "look/texts/fr.yaml",
        "notice: Confidentiel\nwords:\n  contents: Sommaire\n",
    );
    let set = run(&[
        "profile",
        "theme",
        "set",
        "acme",
        "--look",
        "look/theme.yaml",
        "--json",
    ]);
    assert!(owns(&set));
    // The profile as shown, without its `modified` stamp: a save stamps it to the second.
    let show = || {
        let shown = run(&["profile", "show", "acme"]).stdout.clone();
        let lines = shown.lines().filter(|line| !line.starts_with("modified:"));
        lines.collect::<Vec<_>>().join("\n")
    };
    let shown = show();
    assert!(shown.contains("notice: Confidentiel") && shown.contains("contents: Sommaire"));

    // A file for a language the profile lacks is an error, and nothing changes.
    home.write("look/texts/de.yaml", "notice: Vertraulich\n");
    let refused = formwork(
        &home,
        &[
            "profile",
            "theme",
            "set",
            "acme",
            "--look",
            "look/theme.yaml",
        ],
    );
    assert_eq!(refused.code, 1);
    assert!(refused.stderr.contains("de"), "{}", refused.stderr);
    assert_eq!(show(), shown);

    run(&["profile", "typography", "unlink", "acme", "--lang", "en"]);
    assert!(
        run(&["profile", "show", "acme"])
            .stdout
            .contains("typography: {}")
    );
    run(&["profile", "typography", "link", "acme", "--lang", "en"]);
    assert_eq!(show(), shown);
}

#[test]
fn theme_list_and_new_theme_profiles_in_several_languages() {
    let home = Home::new();
    let themes = formwork(&home, &["theme", "list", "--json"]).json();
    assert!(themes["value"].as_array().unwrap().len() > 1);
    let created = formwork(
        &home,
        &[
            "profile", "new", "--theme", "paper", "--id", "look", "--lang", "fr, en",
        ],
    );
    assert_eq!(created.code, 0, "{}", created.stderr);
    let listed = formwork(&home, &["profile", "list", "--lang", "fr"])
        .stdout
        .clone();
    assert!(listed.contains("look\t"), "{listed}");
    assert!(listed.contains("fr,en"), "{listed}");
}

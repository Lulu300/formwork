//! The torture corpus (WP-69): every document of `tests/fixtures/torture/` goes end to end
//! through the `formwork` binary, with the built-in `default` profile and `torture`, a
//! synthetic French profile with a template of its own. Layout and sidecar format:
//! `tests/fixtures/torture/README.md`.
//!
//! For each document and profile: MD → DOCX gives only the expected warnings, DOCX → MD
//! gives the Markdown back byte for byte (or the expected normalisation), and `formwork
//! check` agrees with the conversion. Then the theme PDF and the web page of a built-in
//! theme convert with only their expected warnings, and the page passes the HTML safety
//! checks. A known failure is skipped only while it still fails.
//!
//! With `FORMWORK_TORTURE_DOCX=<folder>`, the DOCX files are also copied there as
//! `torture-<document>-<profile>.docx`, for the LibreOffice and schema checks
//! (`scripts/convert-fixtures.sh`). With `FORMWORK_TORTURE_KEEP=1`, the work folder, with
//! every output and the installed profiles, is kept and named.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use serde_json::Value;

/// The profiles every document converts with.
const PROFILES: [&str; 2] = ["default", "torture"];

/// Warnings that depend on the fonts of the computer, not on the document: the body font
/// of a diagram (MER-03) and the scripts the shipped fonts do not cover (SMP-08).
const FONT_DEPENDENT: [&str; 2] = ["MER-03", "SMP-08"];

/// The steps of a document a known failure can name.
const STEPS: [&str; 7] = [
    "convert",
    "back",
    "check",
    "pdf",
    "html",
    "libreoffice",
    "schema",
];

#[test]
fn the_torture_corpus_converts_end_to_end() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/torture");
    let work = tempfile::Builder::new()
        .prefix("formwork-torture-")
        .tempdir()
        .expect("temp dir");
    let home = work.path().join("home");
    let docs = work.path().join("docs");
    fs::create_dir_all(&docs).expect("docs folder");
    let mut names = Vec::new();
    for entry in fs::read_dir(&corpus).expect("corpus folder") {
        let path = entry.expect("corpus entry").path();
        let file = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        fs::copy(&path, docs.join(&file)).expect("copy the corpus");
        if let Some(name) = file.strip_suffix(".md")
            && !name.contains('.')
            && name != "README"
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    assert!(!names.is_empty(), "the corpus is missing");
    install_torture_profile(&home, work.path());
    let export = std::env::var_os("FORMWORK_TORTURE_DOCX").map(PathBuf::from);

    let reports = Mutex::new(Vec::new());
    let next = Mutex::new(names.iter());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let Some(name) = next.lock().unwrap().next() else {
                        break;
                    };
                    let report = Document::new(&home, &docs, name).run(export.as_deref());
                    reports.lock().unwrap().push(report);
                }
            });
        }
    });

    let mut reports = reports.into_inner().unwrap();
    reports.sort_by(|a, b| a.name.cmp(&b.name));
    let known: usize = reports.iter().map(|r| r.known.len()).sum();
    if std::env::var_os("FORMWORK_TORTURE_KEEP").is_some() {
        eprintln!("torture corpus: outputs kept in {}", work.keep().display());
    }
    let failures: Vec<String> = reports
        .iter()
        .flat_map(|r| r.failures.iter().map(move |f| format!("{}: {f}", r.name)))
        .collect();
    eprintln!(
        "torture corpus: {} documents, {} known failures still failing, {} failures",
        reports.len(),
        known,
        failures.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// What one document gave: the failures, and the known failures that still fail.
struct Report {
    name: String,
    failures: Vec<String>,
    known: Vec<String>,
}

/// One document of the corpus, with its sidecar.
struct Document<'a> {
    home: &'a Path,
    dir: &'a Path,
    name: &'a str,
    expect: Expect,
    failures: Vec<String>,
    known: Vec<String>,
    used: BTreeSet<usize>,
}

impl<'a> Document<'a> {
    fn new(home: &'a Path, dir: &'a Path, name: &'a str) -> Self {
        let sidecar = dir.join(format!("{name}.expect"));
        let expect = match fs::read_to_string(&sidecar) {
            Ok(text) => Expect::parse(&text).unwrap_or_else(|e| panic!("{name}.expect: {e}")),
            Err(_) => Expect::default(),
        };
        Self {
            home,
            dir,
            name,
            expect,
            failures: Vec::new(),
            known: Vec::new(),
            used: BTreeSet::new(),
        }
    }

    fn run(mut self, export: Option<&Path>) -> Report {
        let source = fs::read(self.dir.join(format!("{}.md", self.name))).expect("source");
        let markdown = format!("{}.md", self.name);
        let mut default_warnings = BTreeSet::new();
        for profile in PROFILES {
            let warnings = self.there_and_back(profile, &source, &markdown, export);
            if profile == "default" {
                default_warnings = warnings;
            }
        }

        let run = formwork(self.home, self.dir, &["check", &markdown, "--json"]);
        let outcome = self.ran("check", "default", &run).and_then(|ran| {
            let expected = match self.expect.value("check", "default") {
                Some(_) => self.expect.ids("check", "default"),
                None => default_warnings,
            };
            match ran {
                true => compare_ids(&run.warnings(), &expected, &run),
                false => Ok(()),
            }
        });
        self.step("check", "default", outcome);

        let theme = self
            .expect
            .value("theme", "default")
            .unwrap_or("paper")
            .to_owned();
        for format in ["pdf", "html"] {
            self.theme_output(format, &theme, &source, &markdown);
        }

        for (index, known) in self.expect.known.iter().enumerate() {
            let exported = matches!(known.step.as_str(), "libreoffice" | "schema");
            if !exported && !self.used.contains(&index) {
                self.failures.push(format!(
                    "known failure `{} {}` passes now: remove it from {}.expect",
                    known.step, known.id, self.name
                ));
            }
        }
        Report {
            name: self.name.to_owned(),
            failures: self.failures,
            known: self.known,
        }
    }

    /// Converts the document to a DOCX with `profile` and back, and copies the DOCX to
    /// `export` unless a known failure leaves it out. Returns the ids the first warned.
    fn there_and_back(
        &mut self,
        profile: &str,
        source: &[u8],
        markdown: &str,
        export: Option<&Path>,
    ) -> BTreeSet<String> {
        let equations = regex::Regex::new("<m:oMath[ >]").expect("regex");
        let docx = format!("{}.{profile}.docx", self.name);
        let run = formwork(
            self.home,
            self.dir,
            &[
                "convert",
                markdown,
                "--profile",
                profile,
                "-o",
                &docx,
                "--json",
            ],
        );
        let warnings = run.warnings();
        let outcome = self.ran("convert", profile, &run).and_then(|ran| {
            if !ran {
                return Ok(());
            }
            compare_ids(&warnings, &self.expect.ids("warnings", profile), &run)?;
            let mut count = 0;
            for part in ["word/document.xml", "word/footnotes.xml"] {
                let xml = docx_part(&self.dir.join(&docx), part).unwrap_or_default();
                count += equations.find_iter(&xml).count();
            }
            self.count_equations("equations", profile, count)?;
            let mut shown = String::new();
            for part in ["word/document.xml", "word/footnotes.xml"] {
                shown.push_str(&xml_text(
                    &docx_part(&self.dir.join(&docx), part).unwrap_or_default(),
                ));
            }
            self.words_shown(source, &shown)
        });
        self.step("convert", profile, outcome);
        let docx_path = self.dir.join(&docx);
        if !docx_path.is_file() {
            return warnings;
        }
        if let Some(folder) = export
            && !self.is_known("libreoffice", profile)
            && !self.is_known("schema", profile)
        {
            let name = format!("torture-{}-{profile}.docx", self.name);
            fs::copy(&docx_path, folder.join(name)).expect("export the DOCX");
        }
        // In a folder of its own, with copies of the images: the reader finds the
        // original files there (IMG-04), and the images it writes back at their source
        // paths do not reach the documents the other steps convert.
        let back_dir = self
            .dir
            .join("back")
            .join(format!("{}.{profile}", self.name));
        copy_images(self.dir, &back_dir);
        let back = back_dir.join(format!("{}.md", self.name));
        let back_arg = back.to_str().expect("UTF-8 path");
        let run = formwork(
            self.home,
            self.dir,
            &["convert", &docx, "-o", back_arg, "--json"],
        );
        let outcome = self.ran("back", profile, &run).and_then(|ran| {
            if !ran {
                return Ok(());
            }
            let markdown = fs::read(&back).map_err(|e| e.to_string())?;
            let expected = match self.expect.value("back", profile) {
                Some(file) => fs::read(self.dir.join(file)).map_err(|e| format!("{file}: {e}"))?,
                None => source.to_vec(),
            };
            if markdown != expected {
                return Err(format!(
                    "DOCX → MD differs\n{}",
                    first_difference(&expected, &markdown)
                ));
            }
            let expected = self.expect.ids("back-warnings", profile);
            compare_ids(&run.warnings(), &expected, &run)
        });
        self.step("back", profile, outcome);
        warnings
    }

    /// Converts the document to `format`, PDF or HTML, with the built-in `theme`.
    fn theme_output(&mut self, format: &str, theme: &str, source: &[u8], markdown: &str) {
        let output = format!("{}.{theme}.{format}", self.name);
        let run = formwork(
            self.home,
            self.dir,
            &[
                "convert", markdown, "--theme", theme, "--to", format, "-o", &output, "--json",
            ],
        );
        let outcome = self.ran(format, "default", &run).and_then(|ran| {
            if !ran {
                return Ok(());
            }
            let bytes = fs::read(self.dir.join(&output)).map_err(|e| e.to_string())?;
            if format == "pdf" && !bytes.starts_with(b"%PDF") {
                return Err("not a PDF".into());
            }
            if format == "html" {
                let html = String::from_utf8_lossy(&bytes);
                html_is_safe(&html)?;
                self.count_equations("html-equations", "default", html.matches("<math").count())?;
                self.words_shown(source, &xml_text(&html))?;
            }
            let expected = self.expect.ids(&format!("{format}-warnings"), "default");
            compare_ids(&run.warnings(), &expected, &run)
        });
        self.step(format, "default", outcome);
    }

    /// Whether `run`, the `step` with `profile`, ran: exit 0, or 2 with warnings. A run
    /// that exits with 1 is right only when the sidecar's `<step>-error` names a part of
    /// its error; it then gives `false`, as a run that should have failed and did not
    /// gives an error.
    fn ran(&self, step: &str, profile: &str, run: &Run) -> Result<bool, String> {
        let expected = self.expect.value(&format!("{step}-error"), profile);
        match (run.code, expected) {
            (Some(0 | 2), None) => Ok(true),
            (Some(1), Some(error)) if run.stdout.contains(error) => Ok(false),
            (Some(0 | 2), Some(error)) => Err(format!("ran, but should fail with `{error}`")),
            (code, _) => Err(format!(
                "`formwork {}` exited with {code:?}\n{}{}",
                run.args, run.stdout, run.stderr
            )),
        }
    }

    /// Every word of the text and code spans of `source` shows in `shown`, but those the
    /// sidecar's `dropped` lists: no text is lost silently.
    fn words_shown(&self, source: &[u8], shown: &str) -> Result<(), String> {
        let dropped = self.expect.ids("dropped", "default");
        let missing: Vec<String> = words(&String::from_utf8_lossy(source))
            .into_iter()
            .filter(|word| !shown.contains(word.as_str()) && !dropped.contains(word))
            .collect();
        match missing.is_empty() {
            true => Ok(()),
            false => Err(format!("words of the source not shown: {missing:?}")),
        }
    }

    /// `count` equations are those the sidecar's `key` gives for `profile`, when it gives
    /// them: `equations` in the DOCX, its TOC copies of heading equations included,
    /// `html-equations` in the web page, else `equations`.
    fn count_equations(&self, key: &str, profile: &str, count: usize) -> Result<(), String> {
        let expected = self
            .expect
            .value(key, profile)
            .or_else(|| self.expect.value("equations", profile));
        match expected {
            Some(expected) if expected != count.to_string() => {
                Err(format!("{count} equations, expected {expected}"))
            }
            _ => Ok(()),
        }
    }

    /// Records the outcome of `step` with `profile`: a failure, unless a known failure
    /// names it.
    fn step(&mut self, step: &str, profile: &str, outcome: Result<(), String>) {
        let Err(error) = outcome else {
            return;
        };
        match self.known_index(step, profile) {
            Some(index) => {
                self.used.insert(index);
                self.known.push(format!("{step}@{profile}: {error}"));
            }
            None => self.failures.push(format!("{step}@{profile}: {error}")),
        }
    }

    fn known_index(&self, step: &str, profile: &str) -> Option<usize> {
        self.expect.known.iter().position(|known| {
            known.step == step && known.profile.as_deref().is_none_or(|p| p == profile)
        })
    }

    fn is_known(&self, step: &str, profile: &str) -> bool {
        self.known_index(step, profile).is_some()
    }
}

/// The sidecar `<document>.expect`: `key: value` lines, `key@profile` for one profile
/// only, `#` comments.
#[derive(Default)]
struct Expect {
    values: BTreeMap<String, String>,
    known: Vec<Known>,
}

/// A known failure: `known: <step>[@profile] <ID> <what happens>`.
struct Known {
    step: String,
    profile: Option<String>,
    id: String,
}

impl Expect {
    fn parse(text: &str) -> Result<Self, String> {
        let mut expect = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once(':')
                .ok_or_else(|| format!("not a `key: value` line: {line}"))?;
            let value = value.trim().to_owned();
            if key == "known" {
                let mut words = value.split_whitespace();
                let (step, id) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
                let (step, profile) = match step.split_once('@') {
                    Some((step, profile)) => (step, Some(profile.to_owned())),
                    None => (step, None),
                };
                if !STEPS.contains(&step) || !is_id(id) || words.next().is_none() {
                    return Err(format!("`known: <step> <ID> <what happens>`: {line}"));
                }
                expect.known.push(Known {
                    step: step.to_owned(),
                    profile,
                    id: id.to_owned(),
                });
            } else if expect.values.insert(key.to_owned(), value).is_some() {
                return Err(format!("`{key}` given twice"));
            }
        }
        Ok(expect)
    }

    /// The value of `key` for `profile`: `key@profile`, else `key`.
    fn value(&self, key: &str, profile: &str) -> Option<&str> {
        self.values
            .get(&format!("{key}@{profile}"))
            .or_else(|| self.values.get(key))
            .map(String::as_str)
    }

    /// The warning IDs `key` lists for `profile`; none when it is not given.
    fn ids(&self, key: &str, profile: &str) -> BTreeSet<String> {
        self.value(key, profile)
            .unwrap_or("")
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    }
}

/// `ABC-01`.
fn is_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 6
        && bytes[..3].iter().all(u8::is_ascii_uppercase)
        && bytes[3] == b'-'
        && bytes[4..].iter().all(u8::is_ascii_digit)
}

/// One run of the binary.
struct Run {
    args: String,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Run {
    /// The warning IDs of the JSON result, the font-dependent ones and a missed diagram
    /// deadline left out: a busy machine may draw too slowly, which is not what this checks.
    fn warnings(&self) -> BTreeSet<String> {
        self.json_warnings()
            .iter()
            .filter(|w| w["key"] != "MER-02.deadline")
            .filter_map(|w| w["id"].as_str())
            .filter(|id| !FONT_DEPENDENT.contains(id))
            .map(str::to_owned)
            .collect()
    }

    fn json_warnings(&self) -> Vec<Value> {
        serde_json::from_str::<Value>(&self.stdout)
            .ok()
            .and_then(|json| json["warnings"].as_array().cloned())
            .unwrap_or_default()
    }

    /// The warnings as `ID: message` lines.
    fn messages(&self) -> String {
        self.json_warnings()
            .iter()
            .map(|w| format!("  {}: {}", w["id"], w["message"]))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Creates `to` and copies the corpus images of `from` into it.
fn copy_images(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("image folder");
    for entry in fs::read_dir(from).expect("corpus folder") {
        let path = entry.expect("corpus entry").path();
        let image = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("png" | "jpg" | "gif" | "tiff" | "svg")
        );
        if image {
            fs::copy(&path, to.join(path.file_name().expect("name"))).expect("copy an image");
        }
    }
}

/// Runs `formwork` in `dir` with `home` as `FORMWORK_HOME`.
fn formwork(home: &Path, dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_formwork"))
        .args(args)
        .current_dir(dir)
        .env("FORMWORK_HOME", home)
        .output()
        .expect("run formwork");
    Run {
        args: args.join(" "),
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The warnings of `run` are those `expected` lists.
fn compare_ids(
    actual: &BTreeSet<String>,
    expected: &BTreeSet<String>,
    run: &Run,
) -> Result<(), String> {
    if actual == expected {
        return Ok(());
    }
    let missing: Vec<_> = expected.difference(actual).collect();
    let unexpected: Vec<_> = actual.difference(expected).collect();
    Err(format!(
        "warnings differ: unexpected {unexpected:?}, missing {missing:?}\n{}",
        run.messages()
    ))
}

/// The first line where `actual` leaves `expected`, both shown with escapes.
fn first_difference(expected: &[u8], actual: &[u8]) -> String {
    let expected = String::from_utf8_lossy(expected);
    let actual = String::from_utf8_lossy(actual);
    let mut expected_lines = expected.split_inclusive('\n');
    let mut actual_lines = actual.split_inclusive('\n');
    let mut line = 1;
    loop {
        match (expected_lines.next(), actual_lines.next()) {
            (Some(a), Some(b)) if a == b => line += 1,
            (None, None) => return "same lines, other bytes".into(),
            (a, b) => {
                return format!("line {line}\n  expected: {a:?}\n  actual:   {b:?}");
            }
        }
    }
}

/// The safety rules of the web page (SPEC §12): no script or other active element, no
/// event handler, no address that runs code, nothing loaded from outside the page, and the
/// page's own policy with one style element. Hostile text in the Markdown shows as
/// escaped text, so only tags, attributes and the style element are looked at.
fn html_is_safe(html: &str) -> Result<(), String> {
    let tag = regex::Regex::new(
        r#"<([a-zA-Z][a-zA-Z0-9:-]*)((?:\s+[^\s=>/]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?)*)\s*/?>"#,
    )
    .expect("regex");
    let attribute =
        regex::Regex::new(r#"([^\s=>/]+)(?:\s*=\s*("[^"]*"|'[^']*'|[^\s>]+))?"#).expect("regex");
    let active = [
        "script", "iframe", "frame", "object", "embed", "applet", "link", "base", "form",
    ];
    for found in tag.captures_iter(html) {
        let name = found[1].to_lowercase();
        if active.contains(&name.as_str()) {
            return Err(format!("the page holds a `{name}` element"));
        }
        for pair in attribute.captures_iter(&found[2]) {
            let key = pair[1].to_lowercase();
            let value = pair.get(2).map_or("", |v| v.as_str());
            let value = value.trim_matches(['"', '\'']).trim().to_lowercase();
            let runs_code = ["javascript:", "vbscript:", "data:text"]
                .iter()
                .any(|scheme| value.starts_with(scheme));
            let remote = value.starts_with("http:")
                || value.starts_with("https:")
                || value.starts_with("//");
            let bad = key.starts_with("on")
                || (matches!(
                    key.as_str(),
                    "href" | "src" | "action" | "formaction" | "xlink:href"
                ) && runs_code)
                || (matches!(key.as_str(), "src" | "srcset" | "poster") && remote)
                || (name == "meta" && key == "http-equiv" && value == "refresh");
            if bad {
                return Err(format!("the page holds `<{name} {key}={value}>`"));
            }
        }
    }
    if !html.contains("Content-Security-Policy\" content=\"default-src 'none'") {
        return Err("no Content-Security-Policy".into());
    }
    let lower = html.to_lowercase();
    let styles: Vec<&str> = lower.split("<style>").skip(1).collect();
    let [style] = styles.as_slice() else {
        return Err(format!("{} style elements, not one", styles.len()));
    };
    let style = style.split("</style>").next().unwrap_or_default();
    let url = regex::Regex::new(r#"url\(\s*["']?\s*"#).expect("regex");
    let remote = url
        .find_iter(style)
        .any(|found| !style[found.end()..].starts_with("data:"));
    if style.contains("@import") || remote {
        return Err("the style element loads a resource".into());
    }
    Ok(())
}

/// The words of the text and code spans of a Markdown document: runs of three letters or
/// digits or more that hold a letter. Empty when its front matter cannot be read.
fn words(markdown: &str) -> BTreeSet<String> {
    // As `formwork` reads a file (ENC-02).
    let markdown = formwork_core::front_matter::lone_cr_as_lf(markdown.to_owned());
    let Ok(parsed) = formwork_core::front_matter::parse(&markdown) else {
        return BTreeSet::new();
    };
    let model = format!("{:?}", formwork_docx::parse_markdown(parsed.value.1).value);
    let spans = regex::Regex::new(r#"(?:Text|Code)\("((?:[^"\\]|\\.)*)"\)"#).expect("regex");
    // Debug escapes (`\u{301}`, `\n`) split words, as the characters they stand for do.
    let escape = regex::Regex::new(r"\\(u\{[0-9a-f]+\}|.)").expect("regex");
    let mut words = BTreeSet::new();
    for span in spans.captures_iter(&model) {
        let text = escape.replace_all(&span[1], " ");
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if word.chars().count() >= 3 && word.chars().any(char::is_alphabetic) {
                words.insert(word.to_owned());
            }
        }
    }
    words
}

/// The text of an XML or HTML document: its style element and tags left out, a line per
/// paragraph, entities decoded.
fn xml_text(xml: &str) -> String {
    let style = regex::Regex::new(r"(?s)<style>.*?</style>").expect("regex");
    let xml = style.replace_all(xml, "");
    let xml = xml.replace("</w:p>", "\n").replace("<w:tab/>", " ");
    let text = regex::Regex::new("<[^>]*>")
        .expect("regex")
        .replace_all(&xml, "");
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The text of the part `name` of the DOCX at `path`.
fn docx_part(path: &Path, name: &str) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zip.by_name(name)
        .map_err(|e| e.to_string())?
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    Ok(text)
}

/// Installs `torture`: a French profile on [`torture_template`], with text, property and
/// date fields in every format, a version table and a TOC (SPEC §6.1, §10).
fn install_torture_profile(home: &Path, work: &Path) {
    let template = work.join("orbis.docx");
    fs::write(&template, torture_template()).expect("write the template");
    let mapping = work.join("mapping.yaml");
    fs::write(&mapping, MAPPING).expect("write the mapping");
    let created = formwork(
        home,
        work,
        &[
            "profile",
            "new",
            "--from",
            "orbis.docx",
            "--id",
            "torture",
            "--name",
            "Torture",
            "--organization",
            "Orbis",
            "--lang",
            "fr",
        ],
    );
    assert!(
        matches!(created.code, Some(0 | 2)),
        "profile new: {}",
        created.stderr
    );
    let saved = formwork(
        home,
        work,
        &["profile", "save", "torture", "--mapping", "mapping.yaml"],
    );
    assert!(
        matches!(saved.code, Some(0 | 2)),
        "profile save: {}",
        saved.stderr
    );
}

/// The settings of the `torture` profile's variant.
const MAPPING: &str = r#"body:
  start: after-toc
fields:
  title:
    target: text:TITRE
    required: true
  subtitle:
    target: prop:subject
  author:
    target: text:AUTEURS
  version:
    target: text:x.yz
    format: x.yz
  date:
    target: text:JJ/MM/AAAA
    format: dd/MM/yyyy
  review:
    target: text:MM/AA
    format: MM/yy
  issued:
    target: text:XX juin 2026
    format: d MMMM yyyy
  day:
    target: text:JOURSEMAINE
    format: EEEE d MMM yy
  client:
    target: prop:Client
  status:
    disabled: true
version_table:
  header: [Version, Date, Auteur, Modifications]
  columns: [version, date, author, changes]
  date_format: dd/MM/yy
  order: newest-first
"#;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_R: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn paragraph(style: &str, content: &str) -> String {
    format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{content}</w:p>"#)
}

fn cell(content: &str) -> String {
    format!(r#"<w:tc><w:tcPr><w:tcW w:w="2200" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
}

fn table(rows: &[[&str; 4]]) -> String {
    let rows: String = rows
        .iter()
        .map(|row| {
            let cells: String = row
                .iter()
                .map(|text| cell(&paragraph("Normal", &run(text))))
                .collect();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect();
    let grid = r#"<w:gridCol w:w="2200"/>"#.repeat(4);
    format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl>"#
    )
}

/// Formwork's own definitions of the styles that are not headings, TOC levels or lists, so
/// that the template lacks none of them (TPL-15 has fixtures of its own).
fn role_styles() -> String {
    let profile = formwork_core::family::built_in_default()
        .and_then(|family| family.resolve(None))
        .expect("built-in profile")
        .value
        .profile;
    formwork_docx::default_styles(&profile)
        .into_iter()
        .filter(|style| {
            !["Heading", "TOC", "ListBullet", "ListNumber"]
                .iter()
                .any(|id| style.contains(&format!("w:styleId=\"{id}")))
        })
        .collect()
}

/// A complex field showing `result`.
fn field(code: &str, result: &str) -> String {
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve">{code}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        run(result)
    )
}

/// A French Orbis template: a cover with text placeholders (one split across runs, one in
/// a label, a date with month names), a client property field, a version table under a
/// signatures table, a TOC control and sample content, a header with the title, and
/// headings 1 to 3 numbered from one list. Made up.
#[expect(
    clippy::too_many_lines,
    reason = "mostly the literal content of the fixture"
)]
fn torture_template() -> Vec<u8> {
    let cover = [
        paragraph("Title", &run("TITRE")),
        paragraph(
            "Normal",
            &format!("{}{}{}", run("Version : "), run("x."), run("yz")),
        ),
        paragraph("Normal", &run("Diffusion : JJ/MM/AAAA")),
        paragraph("Normal", &run("Revue : MM/AA")),
        paragraph("Normal", &run("Émis le XX juin 2026")),
        paragraph("Normal", &run("Jour : JOURSEMAINE")),
        paragraph("Normal", &run("Auteurs : AUTEURS")),
        paragraph(
            "Normal",
            &format!(
                "{}{}",
                run("Client : "),
                field(r#" DOCPROPERTY  Client  \* MERGEFORMAT "#, "Nom du client")
            ),
        ),
        table(&[
            ["Rôle", "Nom", "Visa", "Date"],
            ["Version", "Date", "Auteur", "Modifications"],
            ["1.00", "01/01/26", "Prénom NOM", "Création"],
        ]),
    ]
    .concat();
    let toc = format!(
        r#"<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>{}<w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}</w:p><w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr>{}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#,
        paragraph("TOCHeading", &run("Sommaire")),
        run("Entrée exemple 1"),
        run("Entrée exemple 2"),
    );
    let sample = [
        paragraph("Heading1", &run("Titre exemple")),
        paragraph("Normal", &run("Texte exemple à remplacer.")),
    ]
    .concat();
    let document = format!(
        r#"{DECLARATION}<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>{cover}{toc}{sample}<w:sectPr><w:headerReference w:type="default" r:id="rId4"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1417" w:right="1417" w:bottom="1417" w:left="1417" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );
    let header = format!(
        r#"{DECLARATION}<w:hdr xmlns:w="{W}" xmlns:r="{R}">{}</w:hdr>"#,
        paragraph("Header", &run("Orbis — TITRE — version x.yz"))
    );
    let heading = |level: usize| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:numPr><w:ilvl w:val="{}"/><w:numId w:val="1"/></w:numPr><w:spacing w:before="240" w:after="120"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:sz w:val="{}"/></w:rPr></w:style>"#,
            level - 1,
            level - 1,
            34 - 4 * level
        )
    };
    let styles = format!(
        r#"{DECLARATION}<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Serif" w:hAnsi="Liberation Serif" w:cs="Liberation Serif"/><w:sz w:val="22"/><w:lang w:val="fr-FR"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:sz w:val="48"/></w:rPr></w:style>{}{}{}<w:style w:type="paragraph" w:styleId="TOCHeading"><w:name w:val="TOC Heading"/><w:basedOn w:val="Normal"/><w:rPr><w:b/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="TOC1"><w:name w:val="toc 1"/><w:basedOn w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Header"><w:name w:val="header"/><w:basedOn w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/><w:basedOn w:val="Normal"/><w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style><w:style w:type="paragraph" w:styleId="ListNumber"><w:name w:val="List Number"/><w:basedOn w:val="Normal"/><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr></w:style>{}</w:styles>"#,
        heading(1),
        heading(2),
        heading(3),
        role_styles()
    );
    let level = |ilvl: usize, format: &str, text: &str| {
        format!(
            r#"<w:lvl w:ilvl="{ilvl}"><w:start w:val="1"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="360"/></w:pPr></w:lvl>"#,
            720 + 360 * ilvl
        )
    };
    let headings: String = (0..3)
        .map(|ilvl| {
            let text: String = (1..=ilvl + 1).map(|n| format!("%{n}.")).collect();
            level(ilvl, "decimal", &text)
        })
        .collect();
    let bullets: String = (0..9).map(|ilvl| level(ilvl, "bullet", "•")).collect();
    let numbers: String = (0..9)
        .map(|ilvl| level(ilvl, "decimal", &format!("%{}.", ilvl + 1)))
        .collect();
    let numbering = format!(
        r#"{DECLARATION}<w:numbering xmlns:w="{W}"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="multilevel"/>{headings}</w:abstractNum><w:abstractNum w:abstractNumId="1"><w:multiLevelType w:val="hybridMultilevel"/>{bullets}</w:abstractNum><w:abstractNum w:abstractNumId="2"><w:multiLevelType w:val="hybridMultilevel"/>{numbers}</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num><w:num w:numId="3"><w:abstractNumId w:val="2"/></w:num></w:numbering>"#
    );
    let custom = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="Client"><vt:lpwstr>Nom du client</vt:lpwstr></property></Properties>"#;
    let core = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>Modèle Orbis</dc:title><dc:subject></dc:subject><dc:creator>Prénom NOM</dc:creator></cp:coreProperties>"#;
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/custom.xml" ContentType="application/vnd.openxmlformats-officedocument.custom-properties+xml"/></Types>"#;
    let package_rels = format!(
        r#"{DECLARATION}<Relationships xmlns="{PACKAGE_R}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="rId3" Type="{R}/custom-properties" Target="docProps/custom.xml"/></Relationships>"#
    );
    let document_rels = format!(
        r#"{DECLARATION}<Relationships xmlns="{PACKAGE_R}"><Relationship Id="rId1" Type="{R}/styles" Target="styles.xml"/><Relationship Id="rId2" Type="{R}/numbering" Target="numbering.xml"/><Relationship Id="rId4" Type="{R}/header" Target="header1.xml"/></Relationships>"#
    );
    let parts = [
        ("[Content_Types].xml", content_types.to_owned()),
        ("_rels/.rels", package_rels),
        ("word/_rels/document.xml.rels", document_rels),
        ("word/document.xml", document),
        ("word/styles.xml", styles),
        ("word/numbering.xml", numbering),
        ("word/header1.xml", header),
        ("docProps/core.xml", core.to_owned()),
        ("docProps/custom.xml", custom.to_owned()),
    ];
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("zip entry");
        zip.write_all(content.as_bytes()).expect("zip write");
    }
    zip.finish().expect("zip finish").into_inner()
}

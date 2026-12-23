//! Checks the speed target of SPEC §15: a 100-page document converts in under 2 s.
//!
//! Generates a synthetic document of about 100 pages (headings, paragraphs, lists,
//! tables, code blocks and one image), converts it MD → DOCX → MD with the built-in
//! default profile, and prints both times and the peak memory. Exits with 1 when a
//! direction takes longer than the limit. Run it in release mode:
//! `cargo run --release -p formwork-ops --example perf [-- <folder>]`. With a folder,
//! the generated files are kept there, e.g. to count the pages of `perf.docx`.
//!
//! With `--full`, four more scenarios run after the default check and are only timed:
//! a rich document converted to DOCX, Theme PDF and web page in one run (diagrams need
//! the release `formwork` CLI beside this example), the listing of 20 profile packages
//! with previews, the lint of the 100-page document, and nesting stress cases (deep `<u>`, a footnote DAG, 500 amounts).
//! They fail only on a panic or an error, never on a time.

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use std::{fs, iter};

use formwork_core::family::built_in_default;
use formwork_core::profile::PdfEngine;
use formwork_core::theme::Theme;
use formwork_ops::{Cancel, ConvertRequest, Format, ProfileStore, check_file, convert};

/// SPEC §15: the longest a 100-page conversion may take, in each direction.
const LIMIT: Duration = Duration::from_secs(2);

/// Sections in the generated document. Each one holds about 700 words, a table and a
/// code block: just under two A4 pages with the default template. 53 sections give
/// 102 pages in LibreOffice.
const SECTIONS: usize = 53;

fn main() -> ExitCode {
    let temp = tempfile::tempdir().expect("temp dir");
    let full = env::args_os().any(|arg| arg == "--full");
    let dir = env::args_os()
        .skip(1)
        .find(|arg| arg != "--full")
        .map_or_else(|| temp.path().into(), PathBuf::from);
    fs::create_dir_all(&dir).expect("create the output folder");
    // An empty store: conversions use the built-in default profile.
    let store = ProfileStore::new(temp.path().join("profiles"));
    let markdown = dir.join("perf.md");
    fs::write(&markdown, document()).expect("write the Markdown");
    fs::copy(fixture_image(), dir.join("pixel.png")).expect("copy the image");

    let docx = dir.join("perf.docx");
    let back = dir.join("back.md");
    let to_docx = timed(&store, &markdown, &docx);
    let to_markdown = timed(&store, &docx, &back);

    println!(
        "Document: {SECTIONS} sections, {} bytes of Markdown",
        fs::metadata(&markdown).expect("Markdown size").len()
    );
    println!("MD → DOCX: {:.3} s", to_docx.as_secs_f64());
    println!("DOCX → MD: {:.3} s", to_markdown.as_secs_f64());
    match peak_memory_mib() {
        Some(mib) => println!("Peak memory: {mib:.1} MiB"),
        None => println!("Peak memory: not measured on this OS"),
    }
    if full {
        full_scenarios(&store, temp.path(), &dir);
    }
    if to_docx > LIMIT || to_markdown > LIMIT {
        eprintln!("FAIL: a conversion took longer than {} s", LIMIT.as_secs());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Converts `input` to `output` and returns how long it took.
fn timed(store: &ProfileStore, input: &Path, output: &Path) -> Duration {
    let request = ConvertRequest {
        input: input.into(),
        output: Some(output.into()),
        // Lets a kept folder be reused.
        force: true,
        ..ConvertRequest::default()
    };
    let start = Instant::now();
    convert(store, &request).expect("conversion");
    start.elapsed()
}

/// Runs the `--full` scenarios and prints one timing line each. `work` holds the profile
/// folders, `dir` the generated documents.
fn full_scenarios(store: &ProfileStore, work: &Path, dir: &Path) {
    println!("\nFull scenarios:");
    rich_document(work, dir);
    check_document(store, dir);
    profile_listing(work);
    nesting_stress(store, dir);
}

/// Converts the rich document to DOCX, Theme PDF and web page in one run.
fn rich_document(work: &Path, dir: &Path) {
    // The built-in profile with a theme part, so that one run makes all three outputs.
    let store = ProfileStore::new(work.join("rich-profiles"));
    let mut package = built_in_default().expect("built-in profile");
    package.family.id = "rich".into();
    package.family.theme = Some(Theme::default());
    store.install(&package).expect("install the profile");
    let input = dir.join("rich.md");
    fs::write(&input, rich_markdown()).expect("write the rich Markdown");
    fs::copy(fixture_image(), dir.join("pixel.png")).expect("copy the image");
    fs::write(dir.join("shapes.svg"), SVG).expect("write the SVG");
    let request = ConvertRequest {
        input,
        output: Some(dir.join("rich.docx")),
        to: vec![Format::Docx, Format::Pdf, Format::Html],
        profile: Some("rich".into()),
        pdf_engine: Some(PdfEngine::Theme),
        force: true,
        diagram_cli: diagram_cli(),
        ..ConvertRequest::default()
    };
    let start = Instant::now();
    let converted = convert(&store, &request).expect("rich conversion");
    println!(
        "  rich document, DOCX + Theme PDF + HTML: {:.3} s ({} warnings{})",
        start.elapsed().as_secs_f64(),
        converted.warnings.len(),
        if request.diagram_cli.is_some() {
            ""
        } else {
            ", no CLI: diagrams stay code"
        }
    );
}

/// Lints the 100-page document, with the conversion's own warnings, as `formwork check` does.
fn check_document(store: &ProfileStore, dir: &Path) {
    let start = Instant::now();
    let warnings =
        check_file(store, &dir.join("perf.md"), None, &Cancel::default()).expect("check");
    println!(
        "  check, 100 pages: {:.3} s ({} warnings)",
        start.elapsed().as_secs_f64(),
        warnings.len()
    );
}

/// The release CLI beside this example (`target/release/formwork`), which draws diagrams.
fn diagram_cli() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let cli = exe.parent()?.parent()?.join("formwork");
    cli.is_file().then_some(cli)
}

/// A 20-page Markdown document: images, diagrams, code, formulas, nested lists, alerts and
/// footnotes.
fn rich_markdown() -> String {
    let mut markdown = String::from(
        "---\ntitle: Rich document\nauthor: Formwork\nversion: 1.00\n---\n\n\
         ![A pixel](pixel.png)\n\n![Shapes](shapes.svg)\n\n",
    );
    for n in 1..=20 {
        let _ = write!(markdown, "# Part {n}\n\n");
        for _ in 0..4 {
            let _ = writeln!(
                markdown,
                "The **system** reads the *input*, checks each `field`[^{n}] and writes a \
                 [linked](https://example.com) report. Energy is $E = mc^2 + \\frac{{a}}{{b}}$ \
                 and the sum is $\\sum_{{i=1}}^{{{n}}} x_i$.\n"
            );
        }
        let _ = write!(
            markdown,
            "$$\\int_0^{{{n}}} x^2 \\, dx = \\frac{{{n}^3}}{{3}}$$\n\n\
             - Level one\n  - Level two\n    - Level three with `code`\n\n\
             > [!NOTE]\n> A note in part {n}.\n\n\
             [^{n}]: Footnote of part {n}.\n\n"
        );
        if n <= 15 {
            let _ = write!(
                markdown,
                "```rust\nfn part_{n}() -> u32 {{\n    let value = {n} * 2;\n    value + 1\n}}\n```\n\n"
            );
        }
        if n <= 5 {
            let _ = write!(
                markdown,
                "```mermaid\nflowchart LR\n  A{n}[Start] --> B[Step] --> C[End]\n```\n\n"
            );
        }
    }
    markdown
}

/// A small SVG drawing for the rich document.
const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"120\" height=\"60\">\
    <rect width=\"120\" height=\"60\" fill=\"#5E3A8C\"/><circle cx=\"60\" cy=\"30\" r=\"20\" \
    fill=\"#fff\"/></svg>";

/// Lists a store of 20 profile packages, each with a template and 3 preview images.
fn profile_listing(work: &Path) {
    let store = ProfileStore::new(work.join("listing"));
    let base = built_in_default().expect("built-in profile");
    let (lang, previews) = base.previews.iter().next().expect("built-in previews");
    let mut previews = previews.clone();
    previews.images.resize(3, previews.images[0].clone());
    previews.record.pages = 3;
    for n in 1..=20 {
        let mut package = base.clone();
        package.family.id = format!("synthetic-{n}");
        package.family.name = format!("Synthetic profile {n}");
        package.previews = [(lang.clone(), previews.clone())].into();
        store.install(&package).expect("install a profile");
    }
    let mut times: Vec<Duration> = (0..5)
        .map(|_| {
            let start = Instant::now();
            let listed = store.list().expect("list");
            // The 20 packages and the built-in `default`.
            assert_eq!(listed.value.len(), 21);
            start.elapsed()
        })
        .collect();
    times.sort();
    println!(
        "  profile listing, 20 packages: median {:.1} ms, fastest {:.1} ms",
        times[2].as_secs_f64() * 1000.0,
        times[0].as_secs_f64() * 1000.0
    );
}

/// Converts documents built to stress nesting; each must end in bounded time, with
/// warnings rather than a panic.
fn nesting_stress(store: &ProfileStore, dir: &Path) {
    let deep_underline = format!("{}text{}", "<u>".repeat(500), "</u>".repeat(500));
    let mut dag = String::new();
    for n in 1..=25 {
        let _ = writeln!(dag, "Reference[^{n}].\n");
    }
    for n in 1..=25 {
        let _ = writeln!(
            dag,
            "[^{n}]: Note {n} cites [^{}] and [^{}].\n",
            n % 25 + 1,
            (n + 1) % 25 + 1
        );
    }
    let amounts = (1..=500)
        .map(|n| format!("Budget : {n} M$"))
        .collect::<Vec<_>>()
        .join(", ");
    let cases = [
        ("500 nested <u>", deep_underline),
        ("25-step footnote DAG", dag),
        ("500 amounts", amounts),
    ];
    for (name, body) in cases {
        let input = dir.join("stress.md");
        fs::write(
            &input,
            format!("---\ntitle: Stress\nlang: fr\n---\n\n{body}\n"),
        )
        .expect("write the stress document");
        let request = ConvertRequest {
            input,
            output: Some(dir.join("stress.docx")),
            force: true,
            ..ConvertRequest::default()
        };
        let start = Instant::now();
        let converted = convert(store, &request).expect("stress conversion");
        println!(
            "  {name}: {:.1} ms ({} warnings)",
            start.elapsed().as_secs_f64() * 1000.0,
            converted.warnings.len()
        );
    }
}

/// The synthetic Markdown document: front matter, then [`SECTIONS`] sections.
fn document() -> String {
    let mut markdown = String::from(
        "---\ntitle: Performance check\nauthor: Formwork\nversion: 1.00\n---\n\n\
         ![A one-pixel image](pixel.png)\n\n",
    );
    for section in 1..=SECTIONS {
        write_section(&mut markdown, section);
    }
    markdown
}

/// Appends one section: a heading, prose, two lists, a table, a code block and a
/// sub-heading.
fn write_section(markdown: &mut String, section: usize) {
    let paragraph = || {
        let sentence = "The **system** reads the *input* file, checks each `field`, and writes a \
                        [linked](https://example.com) report for the team. ";
        iter::repeat_n(sentence, 6)
            .collect::<String>()
            .trim_end()
            .to_owned()
    };
    let _ = writeln!(markdown, "# Section {section}\n");
    for _ in 0..3 {
        let _ = writeln!(markdown, "{}\n", paragraph());
    }
    for item in 1..=6 {
        let _ = writeln!(
            markdown,
            "- Point {item} of section {section}, with a short explanation."
        );
        if item == 3 {
            let _ = writeln!(markdown, "  - A nested detail under point {item}.");
        }
    }
    markdown.push('\n');
    for step in 1..=5 {
        let _ = writeln!(
            markdown,
            "{step}. Step {step}: run the check and record the result."
        );
    }
    markdown.push_str("\n| Name | Owner | Status | Notes |\n|---|---|---|---|\n");
    for row in 1..=8 {
        let _ = writeln!(
            markdown,
            "| Item {section}.{row} | Team {row} | Open | Review before the release |"
        );
    }
    markdown.push_str("\n```rust\n");
    for line in 1..=15 {
        let _ = writeln!(
            markdown,
            "let value_{line} = compute({section}, {line}); // step {line}"
        );
    }
    markdown.push_str("```\n\n");
    let _ = writeln!(markdown, "## Details {section}\n");
    for _ in 0..2 {
        let _ = writeln!(markdown, "{}\n", paragraph());
    }
}

/// The 1×1 PNG of the `IMG-02` fixture.
fn fixture_image() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/img/IMG-02-native-size/pixel.png")
}

/// Peak resident memory of this process, from `getrusage`.
#[cfg(unix)]
fn peak_memory_mib() -> Option<f64> {
    // `struct rusage` on 64-bit Unix: two `timeval`s (16 bytes each), then 14 longs,
    // `ru_maxrss` first. Declared here to avoid a `libc` dependency for one call.
    unsafe extern "C" {
        fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32;
    }
    const RUSAGE_SELF: i32 = 0;
    let mut usage = [0i64; 18];
    // SAFETY: the buffer has the size of `struct rusage` on 64-bit macOS and Linux.
    if unsafe { getrusage(RUSAGE_SELF, &mut usage) } != 0 {
        return None;
    }
    let max_rss = usage[4] as f64;
    // macOS reports bytes, Linux kibibytes.
    let bytes = if cfg!(target_os = "macos") {
        max_rss
    } else {
        max_rss * 1024.0
    };
    Some(bytes / (1024.0 * 1024.0))
}

/// Peak memory is measured on Unix only.
#[cfg(not(unix))]
fn peak_memory_mib() -> Option<f64> {
    None
}

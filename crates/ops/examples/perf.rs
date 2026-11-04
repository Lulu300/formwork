//! Checks the speed target of SPEC §15: a 100-page document converts in under 2 s.
//!
//! Generates a synthetic document of about 100 pages (headings, paragraphs, lists,
//! tables, code blocks and one image), converts it MD → DOCX → MD with the built-in
//! default profile, and prints both times and the peak memory. Exits with 1 when a
//! direction takes longer than the limit. Run it in release mode:
//! `cargo run --release -p formwork-ops --example perf [-- <folder>]`. With a folder,
//! the generated files are kept there, e.g. to count the pages of `perf.docx`.

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use std::{fs, iter};

use formwork_ops::{ConvertRequest, ProfileStore, convert};

/// SPEC §15: the longest a 100-page conversion may take, in each direction.
const LIMIT: Duration = Duration::from_secs(2);

/// Sections in the generated document. Each one holds about 700 words, a table and a
/// code block: just under two A4 pages with the default template. 53 sections give
/// 102 pages in LibreOffice.
const SECTIONS: usize = 53;

fn main() -> ExitCode {
    let temp = tempfile::tempdir().expect("temp dir");
    let dir = env::args_os()
        .nth(1)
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

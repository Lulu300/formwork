//! Tests of the theme PDF helper protocol, on scripts that stand for the CLI.

use super::*;

/// Makes a one-page "PDF" holding the main source, and fails on an empty one.
struct Echo;

impl TypstCompiler for Echo {
    fn compile(&self, job: &TypstJob, _render: Render) -> Result<Rendered, String> {
        if job.main.is_empty() {
            return Err("empty".to_owned());
        }
        Ok(Rendered {
            files: vec![job.main.clone().into_bytes()],
            pages: 1,
            missing_fonts: job.fonts.iter().map(|f| f.family.clone()).collect(),
            ..Rendered::default()
        })
    }
}

fn job(main: &str) -> TypstJob {
    TypstJob {
        main: main.to_owned(),
        files: vec![("images/1.png".to_owned(), vec![0, 1, 2, 255])],
        fonts: vec![FontRequest {
            family: "Acme Sans".to_owned(),
            fallback: "Inter".to_owned(),
        }],
        date: Some((2026, 11, 30)),
        lang: "en".to_owned(),
    }
}

/// The lines `serve` writes for `input`, as JSON.
fn served(input: impl Read) -> Vec<serde_json::Value> {
    let mut output = Vec::new();
    serve(&Echo, input, &mut output).unwrap();
    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The request of `job` for a PDF, its files written into `folder`.
fn pdf_request(job: &TypstJob, folder: &Path) -> Vec<u8> {
    request(&[(job, Render::Pdf)], folder).unwrap()
}

#[test]
fn the_helper_sends_its_header_then_the_result() {
    let folder = tempfile::tempdir().unwrap();
    let lines = served(&pdf_request(&job("= Acme"), folder.path())[..]);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["version"], VERSION);
    assert_eq!(lines[1]["rendered"]["files"], 1);
    assert_eq!(fs::read(made_file(folder.path(), 0, 0)).unwrap(), b"= Acme");
    let lines = served(&pdf_request(&job(""), folder.path())[..]);
    assert_eq!(lines[1]["failed"], "empty");
}

#[test]
fn the_files_travel_as_they_are_beside_a_small_request() {
    let folder = tempfile::tempdir().unwrap();
    let mut sent = job("= Acme");
    let picture: Vec<u8> = (0..=255).cycle().take(MEGABYTE as usize).collect();
    sent.files
        .push(("images/2.png".to_owned(), picture.clone()));
    let request = pdf_request(&sent, folder.path());
    assert!(request.len() < 1024, "{} bytes", request.len());
    assert_eq!(fs::read(job_file(folder.path(), 0, 1)).unwrap(), picture);
    let (read, _) = read_request(&request).unwrap();
    assert_eq!(read[0].0, sent);
}

#[test]
fn the_helper_says_why_it_reads_no_request() {
    let folder = tempfile::tempdir().unwrap();
    let mut other =
        serde_json::from_slice::<serde_json::Value>(&pdf_request(&job("x"), folder.path()))
            .unwrap();
    other["protocol"] = (PROTOCOL + 1).into();
    let too_large = io::repeat(b' ').take(MAX_REQUEST_BYTES + 1);
    // A file that is not the size the request says.
    let truncated = pdf_request(&job("x"), folder.path());
    fs::write(job_file(folder.path(), 0, 0), [0]).unwrap();
    for lines in [
        served(&serde_json::to_vec(&other).unwrap()[..]),
        served(&b"not json"[..]),
        served(too_large),
        served(&truncated[..]),
    ] {
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0]["error"].is_string(), "{lines:?}");
    }
}

#[test]
fn smp_07_a_missing_helper_fails_with_its_path() {
    let error = CliCompiler::new("/no/such/formwork")
        .run(&job("x"), Render::Pdf)
        .unwrap_err();
    assert!(
        matches!(&error, HelperError::Failed(reason) if reason.contains("/no/such/formwork")),
        "{error:?}"
    );
    let error = render_pdf(None, &job("x"), &Cancel::default()).unwrap_err();
    assert_eq!(error.text().key(), "pdf.failed");
}

/// The result of a stand-in for the CLI, a shell script running `body`.
#[cfg(unix)]
fn run_with(body: &str, limit: Duration) -> Result<Rendered, HelperError> {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("formwork");
    std::fs::write(&path, format!("#!/bin/sh\ncat > /dev/null\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let compiler = CliCompiler {
        time_limit: limit,
        ..CliCompiler::new(path)
    };
    compiler.run(&job("x"), Render::Pdf)
}

#[cfg(unix)]
fn header(version: &str) -> String {
    format!("echo '{{\"protocol\":{PROTOCOL},\"version\":\"{version}\"}}'")
}

#[cfg(unix)]
#[test]
fn smp_07_a_helper_of_another_version_is_refused() {
    let body = format!(
        "{}\necho '{{\"rendered\":{{\"files\":0,\"pages\":0,\"missing_fonts\":[]}}}}'",
        header("0.0.1")
    );
    let error = run_with(&body, TIME_LIMIT).unwrap_err();
    assert!(
        matches!(&error, HelperError::Failed(reason) if reason.contains("Formwork 0.0.1")),
        "{error:?}"
    );
}

#[cfg(unix)]
#[test]
fn smp_07_a_crashed_helper_fails_and_a_slow_one_is_stopped() {
    let crashed = run_with(&format!("{}\nexit 3", header(VERSION)), TIME_LIMIT);
    assert_eq!(
        crashed.unwrap_err(),
        HelperError::Failed("the theme helper stopped early".to_owned())
    );
    let started = Instant::now();
    let limit = Duration::from_millis(200);
    let slow = run_with(&format!("{}\nexec sleep 30", header(VERSION)), limit);
    assert_eq!(slow.unwrap_err(), HelperError::TimedOut(limit));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_wire_keeps_the_jobs() {
    let folder = tempfile::tempdir().unwrap();
    let (first, second) = (job("= Orbis"), job("= Terra"));
    let png = Render::Png {
        ppi: 72.0,
        pages: 2,
    };
    let sent = request(&[(&first, png), (&second, Render::Pdf)], folder.path()).unwrap();
    let (read, read_folder) = read_request(&sent).unwrap();
    assert_eq!(read, [(first, png), (second, Render::Pdf)]);
    assert_eq!(read_folder, folder.path());
}

#[test]
fn a_batch_gets_one_result_per_job_and_a_failed_job_spares_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let (first, broken, last) = (job("= One"), job(""), job("= Three"));
    let sent = request(
        &[
            (&first, Render::Pdf),
            (&broken, Render::Pdf),
            (&last, Render::Pdf),
        ],
        folder.path(),
    )
    .unwrap();
    let lines = served(&sent[..]);
    assert_eq!(lines.len(), 4, "a header and three results");
    assert_eq!(lines[3]["rendered"]["files"], 1);
    assert_eq!(lines[2]["failed"], "empty");
    assert_eq!(
        fs::read(made_file(folder.path(), 2, 0)).unwrap(),
        b"= Three"
    );
}

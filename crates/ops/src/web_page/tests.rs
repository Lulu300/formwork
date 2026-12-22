//! Tests of the web page helper protocol.

use formwork_html_writer::{EmbeddedFonts, FaceRequest};

use super::*;

/// Embeds one rule per face; fails when a face shows no character; ships no family
/// called "Glossy".
struct Rules;

impl FontEmbedder for Rules {
    fn embed(&self, faces: &[FaceRequest]) -> Result<EmbeddedFonts, String> {
        if faces.iter().any(|face| face.chars.is_empty()) {
            return Err("nothing to show".to_owned());
        }
        Ok(EmbeddedFonts {
            css: faces
                .iter()
                .map(|face| format!("@font-face {{ font-family: \"{}\"; }}\n", face.family))
                .collect(),
            missing: faces
                .iter()
                .filter(|face| face.family == "Glossy")
                .map(|face| face.family.clone())
                .collect(),
        })
    }
}

fn job(family: &str, chars: &str) -> PageJob {
    PageJob {
        lang: "en".to_owned(),
        title: "Orbis".to_owned(),
        color_scheme: "light dark".to_owned(),
        css: "body {}".to_owned(),
        body: "<p>Orbis</p>".to_owned(),
        faces: vec![FaceRequest {
            family: family.to_owned(),
            fallback: "Inter".to_owned(),
            weight: 400,
            italic: false,
            chars: chars.to_owned(),
        }],
    }
}

/// The lines `serve` writes for `input`, as JSON.
fn served(input: impl Read) -> Vec<serde_json::Value> {
    let mut output = Vec::new();
    serve(&Rules, input, &mut output).unwrap();
    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn the_helper_embeds_the_fonts_of_the_faces() {
    let lines = served(&request(&job("Glossy", "Orbis").faces)[..]);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["version"], VERSION);
    assert_eq!(
        lines[1]["fonts"]["css"],
        "@font-face { font-family: \"Glossy\"; }\n"
    );
    assert_eq!(lines[1]["fonts"]["missing"][0], "Glossy");
    let lines = served(&request(&job("Inter", "").faces)[..]);
    assert_eq!(lines[1]["failed"], "nothing to show");
}

/// The request carries the faces only: a page with large inline pictures sends no
/// more than one without, and the page the client writes embeds the same fonts.
#[test]
fn the_request_carries_the_faces_only() {
    let small = job("Glossy", "Orbis");
    let picture = format!(
        "<img src=\"data:image/png;base64,{}\">",
        "A".repeat(1 << 20)
    );
    let large = PageJob {
        body: format!("<p>Orbis</p>{picture}"),
        ..small.clone()
    };
    assert_eq!(request(&large.faces), request(&small.faces));
    assert!(request(&large.faces).len() < 1024);
    let lines = served(&request(&large.faces)[..]);
    let page = large.page(lines[1]["fonts"]["css"].as_str().unwrap());
    assert!(page.contains("@font-face { font-family: \"Glossy\"; }\nbody {}"));
    assert!(page.contains(&picture));
}

#[test]
fn the_helper_says_why_it_reads_no_request() {
    let mut other =
        serde_json::from_slice::<serde_json::Value>(&request(&job("Inter", "a").faces)).unwrap();
    other["protocol"] = (PROTOCOL + 1).into();
    for lines in [
        served(&serde_json::to_vec(&other).unwrap()[..]),
        served(&b"not json"[..]),
    ] {
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0]["error"].is_string(), "{lines:?}");
    }
}

#[test]
fn smp_07_without_a_helper_the_page_names_its_fonts() {
    let made = render_page(
        Some(Path::new("/no/such/formwork")),
        &job("Inter", "a"),
        &Cancel::default(),
    );
    assert_eq!(made.warnings[0].text.key(), "SMP-07.page-fonts");
    assert!(made.warnings[0].message.contains("/no/such/formwork"));
    assert!(made.value.contains("<p>Orbis</p>") && !made.value.contains("@font-face"));
    let none = render_page(None, &job("Inter", "a"), &Cancel::default());
    assert_eq!(none.warnings[0].text.key(), "SMP-07.page-fonts");
    // A page without faces needs no helper.
    let system = PageJob {
        faces: Vec::new(),
        ..job("Inter", "a")
    };
    assert!(
        render_page(None, &system, &Cancel::default())
            .warnings
            .is_empty()
    );
}

#[cfg(unix)]
#[test]
fn smp_07_a_slow_helper_is_stopped() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("formwork");
    let header = format!("echo '{{\"protocol\":{PROTOCOL},\"version\":\"{VERSION}\"}}'");
    std::fs::write(
        &path,
        format!("#!/bin/sh\ncat > /dev/null\n{header}\nexec sleep 30\n"),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let started = Instant::now();
    let limit = Duration::from_millis(200);
    let error = run(&path, &job("Inter", "a").faces, limit, &Cancel::default()).unwrap_err();
    assert!(error.contains("took longer"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(10));
}

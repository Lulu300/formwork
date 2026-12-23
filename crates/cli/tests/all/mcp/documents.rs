//! The tools on documents: convert, check, describe, start and version a file.

use rmcp::model::CallToolRequestParams;
use serde_json::{Value, json};

use crate::common::{self, Home, plain_docx, reviewed_docx, template};
use crate::mcp::{SPEC, connect, error, ok, path};

#[tokio::test]
async fn on_existing_and_a_partial_result_are_no_tool_errors() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);
    let args = |on_existing: &str| json!({ "path": path(&input), "on_existing": on_existing });
    ok(&client, "convert_markdown", args("fail")).await;
    let kept = ok(&client, "convert_markdown", args("keep_both")).await;
    assert_eq!(kept["output"], path(&home.work().join("Spec-V1.09_2.docx")));
    let replaced = ok(&client, "convert_markdown", args("replace")).await;
    assert_eq!(
        replaced["output"],
        path(&home.work().join("Spec-V1.09.docx"))
    );
    let message = error(&client, "convert_markdown", args("fail")).await;
    assert!(message.contains("on_existing"), "{message}");
    // `force` is `replace`; giving both is refused, as in the CLI.
    for tool in ["convert_markdown", "convert_docx"] {
        let both = json!({ "path": path(&input), "force": true, "on_existing": "keep_both" });
        let message = error(&client, tool, both).await;
        assert!(message.contains("not both"), "{tool}: {message}");
    }
    let forced = json!({ "path": path(&input), "force": true });
    ok(&client, "convert_markdown", forced).await;

    // The PDF fails, the Markdown is written: the agent gets both, not a tool error. The
    // DOCX's front matter asks for the theme PDF, which a DOCX never gives.
    ok(
        &client,
        "save_profile",
        json!({ "id": "default", "theme": "paper" }),
    )
    .await;
    let themed = home.write("themed.md", "---\nformwork:\n  pdf: theme\n---\nBody\n");
    let docx = home.work().join("themed.docx");
    // The DOCX and the theme PDF, which the server's own executable compiles.
    let both = ok(
        &client,
        "convert_markdown",
        json!({ "path": path(&themed), "formats": ["docx", "pdf"] }),
    )
    .await;
    assert_eq!(both["pdf_engine"], "theme");
    assert!(docx.is_file());
    assert!(home.work().join("themed.pdf").is_file());
    let back = home.work().join("back.md");
    let partial = ok(
        &client,
        "convert_docx",
        json!({ "path": path(&docx), "formats": ["md", "pdf"], "output": path(&back) }),
    )
    .await;
    assert_eq!(partial["output"], path(&back));
    assert_eq!(partial["pdf_error"]["key"], "usage.theme-from-docx");
    assert!(partial["pdf_error"]["detail"].is_string());
    assert!(back.is_file());
}

#[tokio::test]
async fn the_extension_of_output_chooses_the_format() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("doc.docx", template());
    let output = home.work().join("out.docx");
    let args = json!({ "path": path(&input), "output": path(&output) });
    let message = error(&client, "convert_docx", args).await;
    assert!(message.contains("already a Word document"), "{message}");
    let markdown = home.write("doc.md", "Body\n");
    let output = home.work().join("out.pdf");
    let args = json!({ "path": path(&markdown), "output": path(&output), "formats": ["docx"] });
    let message = error(&client, "convert_markdown", args).await;
    assert!(message.contains("must end in .docx"), "{message}");
    assert!(!output.exists() && !home.work().join("out.docx").exists());
}

#[tokio::test]
async fn document_info_reads_a_summary() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write(
        "spec.md",
        "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\nlang: fr-FR\nclient: ACME\n---\nBody\n",
    );
    let info = ok(&client, "document_info", json!({ "path": path(&input) })).await;
    assert_eq!(info["title"], "Spec");
    assert_eq!(info["profile"], "corp");
    assert_eq!(
        info["lang"],
        json!({ "lang": "fr-FR", "source": "front_matter" })
    );
    assert_eq!(info["fields"]["client"], "ACME");
    let message = error(&client, "document_info", json!({ "path": "spec.md" })).await;
    assert!(message.contains("absolute"), "{message}");
}

#[tokio::test]
async fn convert_docx_returns_the_review_file() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("report.docx", reviewed_docx());

    let md = ok(&client, "convert_docx", json!({ "path": path(&input) })).await;
    let review = home.work().join("report.review.md");
    assert_eq!(md["review"], path(&review));
    assert!(review.is_file());
}

#[tokio::test]
async fn converts_markdown_then_docx() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);

    let docx = ok(&client, "convert_markdown", json!({ "path": path(&input) })).await;
    assert_eq!(docx["profile"], "corp");
    assert!(docx["warnings"].is_array());
    let output = home.work().join("Spec-V1.09.docx");
    assert_eq!(docx["output"], path(&output));
    assert!(output.is_file());

    let back = home.work().join("back.md");
    // The engine has no effect without a PDF (PDF-10).
    let md = ok(
        &client,
        "convert_docx",
        json!({ "path": path(&output), "output": path(&back), "pdf_engine": "onlyoffice" }),
    )
    .await;
    assert_eq!(md["warnings"][0]["id"], "PDF-10");
    assert_eq!(md["output"], path(&back));
    assert_eq!(md["images"], json!([]));
    assert_eq!(md["review"], Value::Null);
    assert!(std::fs::read_to_string(&back).unwrap().contains("Body"));
}

#[tokio::test]
async fn the_convert_tools_take_the_variant_language() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);
    let docx = ok(&client, "convert_markdown", json!({ "path": path(&input) })).await;
    assert_eq!(docx["lang"], "en");

    // `corp` has only an `en` variant: an explicit `de` falls back to it, with PRF-03.
    let out = home.work().join("german.docx");
    let german = json!({ "path": path(&input), "lang": "de", "output": path(&out) });
    let docx = ok(&client, "convert_markdown", german).await;
    assert_eq!(docx["lang"], "en");
    let ids: Vec<_> = docx["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["PRF-03"]);
    let back = home.work().join("german.md");
    let md = ok(
        &client,
        "convert_docx",
        json!({ "path": path(&out), "lang": "de-DE", "output": path(&back) }),
    )
    .await;
    assert_eq!(md["lang"], "en");
    assert_eq!(md["warnings"][0]["id"], "PRF-03");
}

#[tokio::test]
async fn convert_markdown_takes_values_and_reports_missing_fields() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("notitle.md", "---\nprofile: corp\n---\n\nBody\n");

    let message = error(&client, "convert_markdown", json!({ "path": path(&input) })).await;
    assert!(message.contains("title"), "{message}");

    let out = home.work().join("out.docx");
    ok(
        &client,
        "convert_markdown",
        json!({ "path": path(&input), "values": { "title": "Given" }, "output": path(&out) }),
    )
    .await;
    assert!(out.is_file());
    let message = error(
        &client,
        "convert_markdown",
        json!({ "path": path(&input), "values": { "title": "Given" }, "output": path(&out) }),
    )
    .await;
    assert!(
        message.contains("already exists") && message.contains("set force"),
        "{message}"
    );
    let forced = ok(
        &client,
        "convert_markdown",
        json!({ "path": path(&input), "values": { "title": "Given" }, "output": path(&out), "force": true }),
    )
    .await;
    // Without `write_back`, the Markdown is left as it is.
    assert_eq!(forced["input_updated"], false, "{forced}");
    let unchanged = std::fs::read_to_string(&input).unwrap();
    assert_eq!(unchanged, "---\nprofile: corp\n---\n\nBody\n");

    // The values are embedded: they come back without a write-back.
    let back = home.work().join("back.md");
    ok(
        &client,
        "convert_docx",
        json!({ "path": path(&out), "output": path(&back) }),
    )
    .await;
    // The front matter keeps its layout: the new key goes at the end (FMT-09).
    let text = std::fs::read_to_string(&back).unwrap();
    assert_eq!(text, "---\nprofile: corp\ntitle: Given\n---\n\nBody\n");
}

/// `write_back` writes the values into the front matter as `--write-back` does, only when
/// the file can still be written (ENC-06); the reply says so in `input_updated`.
#[tokio::test]
async fn enc_06_convert_markdown_writes_values_back() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);
    let convert = |output: &str| {
        json!({
            "path": path(&input),
            "values": { "title": "New title" },
            "write_back": true,
            "output": path(&home.work().join(output)),
        })
    };
    let written = ok(&client, "convert_markdown", convert("out.docx")).await;
    assert_eq!(written["input_updated"], true, "{written}");
    let text = std::fs::read_to_string(&input).unwrap();
    assert_eq!(text, SPEC.replace("title: Spec", "title: New title"));

    // A file that cannot be written keeps its text and the output stays.
    let mut permissions = std::fs::metadata(&input).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&input, permissions.clone()).unwrap();
    let source = SPEC.replace("title: Spec", "title: New title");
    // Running as root, permissions do not stop a write.
    if std::fs::OpenOptions::new()
        .write(true)
        .open(&input)
        .is_err()
    {
        let mut refused = convert("read-only.docx");
        refused["values"]["title"] = json!("Other");
        let refused = ok(&client, "convert_markdown", refused).await;
        assert_eq!(refused["input_updated"], false, "{refused}");
        assert_eq!(refused["warnings"][0]["id"], "ENC-06", "{refused}");
        assert!(home.work().join("read-only.docx").is_file());
        assert_eq!(std::fs::read_to_string(&input).unwrap(), source);
    }
    #[allow(
        clippy::permissions_set_readonly_false,
        reason = "only the test's private temporary input becomes writable again"
    )]
    permissions.set_readonly(false);
    std::fs::set_permissions(&input, permissions).unwrap();
}

/// A field with several values takes a list in `values`, as the CLI repeats `--set`, or
/// one string with one value per line; a list for a field with one value is refused before
/// anything is written (TPL-41).
#[tokio::test]
async fn tpl_41_convert_markdown_takes_a_list_for_a_multiple_field() {
    let home = Home::new();
    let mut corp = common::corp_profile();
    corp.fields["access"].multiple = true;
    home.store().save(&common::package(corp)).unwrap();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);
    let convert = |values: Value, output: &str| {
        json!({
            "path": path(&input),
            "values": values,
            "output": path(&home.work().join(output)),
        })
    };
    for (values, output) in [
        (json!({ "access": ["Internal", "Public"] }), "list.docx"),
        (json!({ "access": "Internal\nPublic" }), "lines.docx"),
    ] {
        ok(&client, "convert_markdown", convert(values, output)).await;
        let xml = document_xml(&home, output);
        let both = xml.contains("Internal</w:t><w:br/><w:t") && xml.contains(">Public<");
        assert!(both, "{output}: {xml}");
    }

    let message = error(
        &client,
        "convert_markdown",
        convert(json!({ "title": ["A", "B"] }), "twice.docx"),
    )
    .await;
    assert!(message.contains("`title`"), "{message}");
    assert!(!home.work().join("twice.docx").exists());
}

#[tokio::test]
async fn each_convert_tool_takes_its_own_input_type() {
    let home = Home::new();
    let client = connect(&home).await;
    let markdown = home.write("spec.md", SPEC);
    let docx = home.write("plain.docx", template());

    let message = error(&client, "convert_markdown", json!({ "path": path(&docx) })).await;
    assert!(
        message.contains("plain.docx is already a Word document"),
        "{message}"
    );
    let message = error(&client, "convert_docx", json!({ "path": path(&markdown) })).await;
    assert!(message.contains("spec.md is already Markdown"), "{message}");
    assert!(!home.work().join("plain.md").exists());
    assert!(!home.work().join("Spec-V1.09.docx").exists());
}

#[tokio::test]
async fn checks_a_file_or_a_string() {
    let home = Home::new();
    let client = connect(&home).await;
    let bad = "# Title\n\n## 1.2 Scope\n\n<div>raw</div>\n";
    let file = home.write("bad.md", bad);

    let from_file = ok(&client, "check_markdown", json!({ "path": path(&file) })).await;
    let from_text = ok(&client, "check_markdown", json!({ "markdown": bad })).await;
    assert_eq!(from_file, from_text);
    let warnings = from_text["warnings"].as_array().unwrap();
    assert!(!warnings.is_empty());
    assert!(warnings[0]["id"].is_string() && warnings[0]["message"].is_string());

    let none = error(&client, "check_markdown", json!({})).await;
    assert!(none.contains("exactly one"), "{none}");
    let both = error(
        &client,
        "check_markdown",
        json!({ "path": path(&file), "markdown": bad }),
    )
    .await;
    assert!(both.contains("exactly one"), "{both}");
}

/// A conversion and a check that run in a helper process answer what `formwork_ops` answers
/// in this one: the values, the warnings in their order, and the error.
#[tokio::test]
async fn a_helper_answers_as_the_engine_in_process() {
    let home = Home::new();
    let client = connect(&home).await;
    let text = "---\nprofile: corp\nlang: xx\nauthor: Ann\n---\n# 1. Été\n\n![A](gone.png)\n\n<div>raw</div>\n\n$\\nosuch{x}$\n\n```mermaid\nnosuch\n```\n";
    let input = home.write("spec.md", text);
    let cli = Some(std::path::PathBuf::from(env!("CARGO_BIN_EXE_formwork")));

    let reply = ok(&client, "check_markdown", json!({ "path": path(&input) })).await;
    let warnings = formwork_ops::check_file(
        &home.store(),
        &input,
        cli.as_deref(),
        &formwork_ops::Cancel::default(),
    )
    .expect("check");
    assert!(warnings.len() > 3, "{warnings:?}");
    assert_eq!(reply, json!({ "warnings": warnings }));

    let args = json!({ "path": path(&input), "on_existing": "replace" });
    let reply = ok(&client, "convert_markdown", args).await;
    let mut request = formwork_ops::ConvertRequest {
        input: input.clone(),
        on_existing: formwork_ops::OnExisting::Replace,
        diagram_cli: cli,
        ..Default::default()
    };
    let converted = formwork_ops::convert(&home.store(), &request).expect("convert");
    let mut expected = json!(converted.value);
    expected["warnings"] = json!(converted.warnings);
    assert_eq!(reply, expected);

    let reply = error(&client, "convert_markdown", json!({ "path": path(&input) })).await;
    request.on_existing = formwork_ops::OnExisting::Fail;
    let refused = formwork_ops::convert(&home.store(), &request).expect_err("existing file");
    let hint = "(set force to overwrite, or on_existing to keep_both)";
    assert_eq!(reply, format!("{refused} {hint}"));
}

/// The deepest documents the engine accepts do not overflow the stack of a helper, also on
/// Windows, where the main thread has 1 MiB: 64 quotes in each other (QUO-01), and elements
/// just under the 512 levels of a DOCX.
#[tokio::test]
async fn a_helper_reads_the_deepest_documents() {
    let home = Home::new();
    let client = connect(&home).await;
    let quotes = home.write("quotes.md", format!("{}inside\n", "> ".repeat(64)));
    for tool in ["check_markdown", "convert_markdown"] {
        ok(&client, tool, json!({ "path": path(&quotes) })).await;
    }

    let nested = |open: &str, close: &str, depth: usize, word: &str| {
        let inner = format!("<w:p><w:r><w:t>{word}</w:t></w:r></w:p>");
        format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
    };
    let body = [
        nested("<w:customXml>", "</w:customXml>", 500, "alpha"),
        nested(
            "<w:sdt><w:sdtContent>",
            "</w:sdtContent></w:sdt>",
            250,
            "beta",
        ),
        nested(
            "<w:tbl><w:tr><w:tc>",
            "</w:tc></w:tr></w:tbl>",
            166,
            "gamma",
        ),
    ];
    let deep = home.write("deep.docx", common::minimal_docx(&body.concat()));
    let back = home.work().join("deep.md");
    let args = json!({ "path": path(&deep), "output": path(&back) });
    ok(&client, "convert_docx", args).await;
    let markdown = std::fs::read_to_string(back).expect("the Markdown");
    for word in ["alpha", "beta", "gamma"] {
        assert!(markdown.contains(word), "{word}: {markdown}");
    }
}

#[tokio::test]
async fn bumps_the_version() {
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);

    let minor = ok(
        &client,
        "bump_version",
        json!({ "path": path(&input), "changes": "Fix" }),
    )
    .await;
    assert_eq!(minor["version"], "1.10");
    assert_eq!(minor["warnings"], json!([]));
    let major = ok(
        &client,
        "bump_version",
        json!({ "path": path(&input), "changes": "Rewrite", "major": true, "author": "Bob" }),
    )
    .await;
    assert_eq!(major["version"], "2.00");
    let text = std::fs::read_to_string(&input).unwrap();
    assert!(text.contains("Rewrite") && text.contains("Bob"), "{text}");
}

#[tokio::test]
async fn document_starter_returns_the_markdown_and_writes_it_when_asked() {
    let home = Home::new();
    let client = connect(&home).await;
    let only = ok(&client, "document_starter", json!({ "profile": "corp" })).await;
    let markdown = only["markdown"].as_str().expect("markdown");
    assert!(
        markdown.contains("profile: corp\n# Title (required)\n"),
        "{markdown}"
    );
    assert_eq!(only.get("path"), None);
    assert_eq!(only["warnings"], json!([]));

    let file = home.work().join("new.md");
    let written = ok(
        &client,
        "document_starter",
        json!({ "profile": "corp", "lang": "en", "path": path(&file) }),
    )
    .await;
    assert_eq!(written["path"], path(&file));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), markdown);
    let refused = error(
        &client,
        "document_starter",
        json!({ "profile": "corp", "path": path(&file) }),
    )
    .await;
    assert!(refused.contains("(set force to overwrite)"), "{refused}");
    let forced = json!({ "profile": "corp", "path": path(&file), "force": true });
    ok(&client, "document_starter", forced).await;
    let relative = error(
        &client,
        "document_starter",
        json!({ "profile": "corp", "path": "a.md" }),
    )
    .await;
    assert!(relative.contains("absolute"), "{relative}");
    let docx = json!({ "profile": "corp", "path": path(&home.work().join("a.docx")) });
    let docx = error(&client, "document_starter", docx).await;
    assert!(docx.contains("give a .md path"), "{docx}");
}

#[tokio::test]
async fn convert_markdown_writes_the_pdf_that_formats_asks_for() {
    if !common::libreoffice_available() {
        return;
    }
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("spec.md", SPEC);
    let docx = home.work().join("Spec-V1.09.docx");
    let pdf = home.work().join("Spec-V1.09.pdf");

    let both = ok(
        &client,
        "convert_markdown",
        json!({ "path": path(&input), "formats": ["docx", "pdf"], "pdf_engine": "libreoffice" }),
    )
    .await;
    assert_eq!(both["output"], path(&docx));
    assert_eq!(both["pdf"], path(&pdf));
    assert_eq!(both["pdf_engine"], "libreoffice");
    assert!(docx.is_file() && pdf.is_file());

    let message = error(
        &client,
        "convert_markdown",
        json!({ "path": path(&input), "formats": ["pdf"], "pdf_engine": "libreoffice" }),
    )
    .await;
    assert!(
        message.contains("already exists") && message.contains("force"),
        "{message}"
    );

    let only = ok(
        &client,
        "convert_markdown",
        json!({ "path": path(&input), "formats": ["pdf"], "pdf_engine": "libreoffice", "force": true }),
    )
    .await;
    assert_eq!(only["output"], path(&pdf));
    assert_eq!(only["pdf"], path(&pdf));
}

#[tokio::test]
async fn convert_docx_writes_the_pdf_that_formats_asks_for() {
    if !common::libreoffice_available() {
        return;
    }
    let home = Home::new();
    let client = connect(&home).await;
    let input = home.write("report.docx", plain_docx());

    let both = ok(
        &client,
        "convert_docx",
        json!({ "path": path(&input), "formats": ["md", "pdf"], "pdf_engine": "libreoffice" }),
    )
    .await;
    assert_eq!(both["output"], path(&home.work().join("report.md")));
    assert_eq!(both["pdf"], path(&home.work().join("report.pdf")));
    assert_eq!(both["pdf_engine"], "libreoffice");
}

#[tokio::test]
async fn formats_and_engines_are_checked() {
    let home = Home::new();
    let client = connect(&home).await;
    let markdown = home.write("doc.md", "---\nformwork:\n  pdf: theme\n---\nBody\n");
    let docx = home.write("plain.docx", plain_docx());

    // A format of the other tool, or an engine that does not exist, is refused.
    for (tool, input, extra) in [
        ("convert_markdown", &markdown, json!({ "formats": ["md"] })),
        (
            "convert_markdown",
            &markdown,
            json!({ "pdf_engine": "typst" }),
        ),
        ("convert_docx", &docx, json!({ "formats": ["docx"] })),
    ] {
        let Value::Object(mut arguments) = extra else {
            unreachable!()
        };
        arguments.insert("path".into(), path(input).into());
        let result = client
            .call_tool(CallToolRequestParams::new(tool.to_string()).with_arguments(arguments))
            .await;
        // The arguments fail to parse: a protocol error or a tool error, never a success.
        if let Ok(reply) = result {
            assert_eq!(reply.is_error, Some(true), "{tool}");
        }
    }

    // An engine the profile cannot use stops the request: nothing is left behind.
    let message = error(
        &client,
        "convert_markdown",
        json!({ "path": path(&markdown), "formats": ["pdf"] }),
    )
    .await;
    assert!(message.contains("has no theme"), "{message}");
    assert!(!home.work().join("doc.docx").exists());
    assert!(!home.work().join("doc.pdf").exists());

    // An empty `formats` still means the default format.
    let default = ok(
        &client,
        "convert_docx",
        json!({ "path": path(&docx), "formats": [] }),
    )
    .await;
    assert_eq!(default["output"], path(&home.work().join("plain.md")));
    assert!(default.get("pdf").is_none());
}

#[tokio::test]
async fn convert_markdown_can_skip_the_typography() {
    let home = Home::new();
    let client = connect(&home).await;
    let quoted = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\"Body\"\n";
    let input = home.write("quoted.md", quoted);
    let read = |name: &str| document_xml(&home, name);
    let on = json!({ "path": path(&input), "output": path(&home.work().join("on.docx")) });
    ok(&client, "convert_markdown", on).await;
    assert!(read("on.docx").contains("“Body”"));
    let off = json!({
        "path": path(&input),
        "output": path(&home.work().join("off.docx")),
        "typography": false,
    });
    ok(&client, "convert_markdown", off).await;
    assert!(read("off.docx").contains("&quot;Body&quot;"));
}

/// The text of `word/document.xml` in the DOCX `name` of the work folder.
fn document_xml(home: &Home, name: &str) -> String {
    let file = std::fs::File::open(home.work().join(name)).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut xml = String::new();
    std::io::Read::read_to_string(&mut archive.by_name("word/document.xml").unwrap(), &mut xml)
        .unwrap();
    xml
}

/// `math` and `mermaid` win over the profile for one conversion; the DOCX records them, so
/// `convert_docx` gives the body back as written, with the `formwork:` keys (MTH-01,
/// MER-01).
#[tokio::test]
async fn mth_01_mer_01_convert_markdown_switches_math_and_mermaid() {
    let home = Home::new();
    let client = connect(&home).await;
    let source = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\
                  From $x$ to $y$.\n\n```mermaid\ngraph TD\n  A-->B\n```\n";
    let input = home.write("doc.md", source);
    let off = json!({
        "path": path(&input),
        "output": path(&home.work().join("off.docx")),
        "math": false,
        "mermaid": false,
    });
    let converted = ok(&client, "convert_markdown", off).await;
    // The code block warns TPL-15 only: no MER warning.
    let ids: Vec<_> = converted["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| &w["id"])
        .collect();
    assert_eq!(ids, ["TPL-15"], "{converted}");
    let xml = document_xml(&home, "off.docx");
    assert!(
        !xml.contains("<m:oMath") && !xml.contains("<pic:pic"),
        "{xml}"
    );
    assert_eq!(std::fs::read_to_string(&input).unwrap(), source);

    let back = home.work().join("back.md");
    let docx = path(&home.work().join("off.docx"));
    ok(
        &client,
        "convert_docx",
        json!({ "path": docx, "output": path(&back) }),
    )
    .await;
    let markdown = std::fs::read_to_string(back).unwrap();
    let head = "formwork:\n  math: false\n  mermaid: false\n";
    assert!(markdown.contains(head), "{markdown}");
    assert!(markdown.contains("From $x$ to $y$."), "{markdown}");
    assert!(
        markdown.contains("```mermaid\ngraph TD\n  A-->B\n```"),
        "{markdown}"
    );
}

#[tokio::test]
async fn convert_markdown_can_skip_the_layout() {
    let home = Home::new();
    let client = connect(&home).await;
    let table = "---\ntitle: Spec\nversion: \"1.0\"\nprofile: corp\n---\n\n\
                 | Key | Value |\n|---|---|\n| a | b |\n";
    let input = home.write("table.md", table);
    let on = json!({ "path": path(&input), "output": path(&home.work().join("on.docx")) });
    ok(&client, "convert_markdown", on).await;
    // Tables fit their content by default, and span the page without the rules.
    let content = r#"<w:tblW w:w="0" w:type="auto"/>"#;
    let page = r#"<w:tblW w:w="5000" w:type="pct"/>"#;
    let xml = document_xml(&home, "on.docx");
    assert!(xml.contains(content) && !xml.contains(page), "{xml}");
    let off = json!({
        "path": path(&input),
        "output": path(&home.work().join("off.docx")),
        "layout": false,
    });
    ok(&client, "convert_markdown", off).await;
    let xml = document_xml(&home, "off.docx");
    assert!(xml.contains(page) && !xml.contains(content), "{xml}");
}

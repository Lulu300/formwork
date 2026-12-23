//! Tools on documents: convert, check, describe, start and version a file.

use std::collections::BTreeMap;

use formwork_ops::{
    BumpRequest, Cancel, ConvertRequest, Error, Format, OnExisting, Output, PdfEngine,
    profile_store,
};
use rmcp::handler::server::common::Extension;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::mcp::Formwork;
use crate::mcp::profiles::PartName;
use crate::mcp::results::{
    CallToolResult, Parameters, absolute, message, message_without_on_existing, plain, reply, tool,
    tool_router,
};

/// Arguments of `convert_markdown`.
#[derive(Deserialize, JsonSchema)]
struct ConvertMarkdownArgs {
    /// Absolute path of the Markdown file.
    path: String,
    /// Profile id. Default: the `profile` front matter key, else `default`. Not with
    /// `theme`.
    profile: Option<String>,
    /// A built-in theme to convert with instead of a profile (`paper`, `article`,
    /// `report`, `memo`, `spec`, `docs`, `handout`): it makes a PDF and a web page, with the
    /// field values of the front matter. Default: the `formwork: theme` front matter option
    /// when no `profile` is given. Not with `profile`.
    theme: Option<String>,
    /// Language of the profile variant, e.g. `fr` or `fr-FR`. Default: the `lang` front
    /// matter key, else the profile's default language.
    lang: Option<String>,
    /// Field values that win over the front matter, by profile field key. A field with
    /// several values (`multiple`) takes a list, or one string with one value per line; a
    /// list of more than one value for any other field is refused (TPL-41).
    values: Option<BTreeMap<String, FieldValue>>,
    /// Absolute path of the first file to write: the DOCX, else the PDF, else the web page.
    /// The other files take its name. Without `formats`, its extension (`.docx`, `.pdf`,
    /// `.html` or `.htm`) chooses the format. The extension must match the file it names; a
    /// DOCX written alone may have none or an unknown one, never `.docm`. Default: next to the
    /// Markdown, named by the profile.
    output: Option<String>,
    /// Convert even when required fields are empty.
    allow_missing: Option<bool>,
    /// Overwrite existing output files; the same as `on_existing: replace`.
    force: Option<bool>,
    /// What to do when an output file exists. Default: `fail`.
    on_existing: Option<ExistingName>,
    /// Files to write, any of `docx`, `pdf` and `html` (a web page, from a theme). Default:
    /// the format `output` names by its extension, else `["docx"]`,
    /// or `["pdf"]` for a language without a Word template. One PDF at most.
    formats: Option<Vec<MarkdownFormat>>,
    /// PDF engine of a PDF made from the Word template; it makes the PDF from the Word
    /// template even when the document or the language asks for the theme, as
    /// `pdf: word` does. Default: the document's choice (`formwork: pdf: theme`, else its
    /// `formwork: pdf_engine`), else the language's theme default, else the profile's,
    /// else `auto`.
    pdf_engine: Option<EngineName>,
    /// The part that makes the PDF: `word` (the Word template, exported with `pdf_engine`)
    /// or `theme` (not with `pdf_engine`). Default: the `formwork: pdf` front matter option,
    /// else the language's theme default, else `word`; a language without a Word template
    /// always makes it from the theme.
    pdf: Option<PartName>,
    /// Apply the typography rules of the profile variant (default `true`); `false` skips
    /// them all for this conversion.
    typography: Option<bool>,
    /// Apply the layout rules of the profile variant (default `true`); `false` skips them
    /// all for this conversion, the table width included: tables then span the page.
    layout: Option<bool>,
    /// Read `$…$`, `$$…$$` and math fences as formulas (`true`) or keep `$` as text
    /// (`false`) for this conversion. Default: the `formwork: math` front matter option,
    /// else the profile's, else `true`. The DOCX records it, so `convert_docx` gives it
    /// back as a `formwork: math` key.
    math: Option<bool>,
    /// Draw Mermaid fences as pictures (`true`) or keep them as code blocks (`false`) for
    /// this conversion. Default: the `formwork: mermaid` front matter option, else the
    /// profile's, else `true`. Recorded in the DOCX like `math`.
    mermaid: Option<bool>,
    /// Write `values` into the Markdown front matter after converting (default `false`),
    /// only if the file still holds what the conversion read (ENC-06). The reply's
    /// `input_updated` says whether it was written.
    write_back: Option<bool>,
}

/// The value of a field in `values`: one string, or a list for a field with several
/// values (`multiple`).
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum FieldValue {
    One(String),
    Several(Vec<String>),
}

/// A file `convert_markdown` writes.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum MarkdownFormat {
    Docx,
    Pdf,
    Html,
}

impl From<MarkdownFormat> for Format {
    fn from(format: MarkdownFormat) -> Format {
        match format {
            MarkdownFormat::Docx => Format::Docx,
            MarkdownFormat::Pdf => Format::Pdf,
            MarkdownFormat::Html => Format::Html,
        }
    }
}

/// A file `convert_docx` writes; `html` is refused: a web page is made from Markdown.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum DocxFormat {
    Md,
    Pdf,
    Html,
}

impl From<DocxFormat> for Format {
    fn from(format: DocxFormat) -> Format {
        match format {
            DocxFormat::Md => Format::Md,
            DocxFormat::Pdf => Format::Pdf,
            DocxFormat::Html => Format::Html,
        }
    }
}

/// A PDF engine: `auto` takes the first one found among Word, LibreOffice and ONLYOFFICE.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum EngineName {
    Auto,
    Word,
    Libreoffice,
    Onlyoffice,
}

impl From<EngineName> for PdfEngine {
    fn from(engine: EngineName) -> PdfEngine {
        match engine {
            EngineName::Auto => PdfEngine::Auto,
            EngineName::Word => PdfEngine::Word,
            EngineName::Libreoffice => PdfEngine::Libreoffice,
            EngineName::Onlyoffice => PdfEngine::Onlyoffice,
        }
    }
}

/// What to do when an output file exists: `fail`, `replace`, or `keep_both`, which adds
/// the first free `_2`, `_3`… to every output of the conversion.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ExistingName {
    Fail,
    Replace,
    KeepBoth,
}

impl From<ExistingName> for OnExisting {
    fn from(name: ExistingName) -> OnExisting {
        match name {
            ExistingName::Fail => OnExisting::Fail,
            ExistingName::Replace => OnExisting::Replace,
            ExistingName::KeepBoth => OnExisting::KeepBoth,
        }
    }
}

/// Arguments of `convert_docx`.
#[derive(Deserialize, JsonSchema)]
struct ConvertDocxArgs {
    /// Absolute path of the DOCX file.
    path: String,
    /// Profile id. Default: the profile embedded in the DOCX, else `default`.
    profile: Option<String>,
    /// Language of the profile variant, e.g. `fr`. Default: the variant recorded in the
    /// DOCX, else the profile's default language.
    lang: Option<String>,
    /// Absolute path of the Markdown to write, or of the PDF when `formats` is `["pdf"]`. A PDF next
    /// to the Markdown takes its name. Without `formats`, an extension `.pdf` asks for the
    /// PDF. The extension must match the file it names (`.md`, `.markdown` or `.pdf`); a
    /// Markdown written alone may have none or an unknown one. Default: next to the DOCX.
    output: Option<String>,
    /// Overwrite existing output files; the same as `on_existing: replace`.
    force: Option<bool>,
    /// What to do when an output file exists. Default: `fail`.
    on_existing: Option<ExistingName>,
    /// Files to write: `["md"]` (default, unless `output` ends in `.pdf`), `["pdf"]`
    /// or `["md", "pdf"]`. `html` is an
    /// error: convert to Markdown first.
    formats: Option<Vec<DocxFormat>>,
    /// PDF engine. Default: the `formwork: pdf_engine` option embedded in the DOCX, else the
    /// profile's, else `auto`. A DOCX whose front matter asks for the theme PDF fails it:
    /// convert to Markdown first.
    pdf_engine: Option<EngineName>,
}

/// Arguments of `document_info`.
#[derive(Deserialize, JsonSchema)]
struct DocumentInfoArgs {
    /// Absolute path of the Markdown or DOCX file.
    path: String,
}

/// Arguments of `check_markdown`: exactly one of the two fields.
#[derive(Deserialize, JsonSchema)]
struct CheckMarkdownArgs {
    /// Absolute path of the Markdown file.
    path: Option<String>,
    /// Markdown text, front matter included. Its local images are not checked.
    markdown: Option<String>,
}

/// Arguments of `document_starter`.
#[derive(Deserialize, JsonSchema)]
struct DocumentStarterArgs {
    /// Profile id, e.g. one of `list_profiles`.
    profile: String,
    /// Language of the profile variant, e.g. `fr`. Default: the profile's default language.
    lang: Option<String>,
    /// Absolute path of a `.md` file to also write the starter to.
    path: Option<String>,
    /// Overwrite the file at `path` when it exists.
    force: Option<bool>,
}

/// Arguments of `bump_version`.
#[derive(Deserialize, JsonSchema)]
struct BumpVersionArgs {
    /// Absolute path of the Markdown file.
    path: String,
    /// Description of the change, for the history entry.
    changes: String,
    /// Increment the major part: 1.04 gives 2.00.
    major: Option<bool>,
    /// Author of the change. Default: the first front matter author.
    author: Option<String>,
}

#[tool_router(router = documents_tools, vis = "pub(super)")]
impl Formwork {
    #[tool(
        description = "Convert a Markdown (.md) file to DOCX, PDF, a web page (html) or several (formats) with a profile, or with a built-in theme instead (theme). A DOCX needs a Word template in the profile language, a web page needs a theme; pdf picks the part that makes the PDF (word or theme). Returns output (the DOCX, else the PDF, else the web page), pdf and pdf_engine (word, libreoffice, onlyoffice or theme) when a PDF is written, html when a web page is written, and the warnings. When the DOCX is written but its PDF export fails, the result has pdf_error (key, message, detail) instead of pdf, and pdf_engine names the engine it was asked of (word, libreoffice, onlyoffice, auto or theme): the DOCX exists. A theme PDF is compiled by the server itself, with no Word or LibreOffice. The web page is one self-contained, offline .html file with no script; it is written before the PDF, so a PDF that fails beside it gives pdf_error with output naming the web page. With write_back, values are written into the front matter after converting, only if the file did not change meanwhile; input_updated says whether it was (ENC-06 warns when not)."
    )]
    fn convert_markdown(
        &self,
        Parameters(args): Parameters<ConvertMarkdownArgs>,
        Extension(cancel): Extension<Cancel>,
    ) -> Result<CallToolResult, String> {
        let mut request = ConvertRequest {
            input: absolute(&args.path)?,
            output: args.output.as_deref().map(absolute).transpose()?,
            to: formats(args.formats),
            profile: args.profile,
            theme: args
                .theme
                .as_deref()
                .map(str::parse)
                .transpose()
                .map_err(message)?,
            lang: args.lang,
            pdf_engine: pdf_choice(args.pdf, args.pdf_engine)?,
            allow_missing: args.allow_missing.unwrap_or(false),
            on_existing: on_existing(args.force, args.on_existing)?,
            write_back: args.write_back.unwrap_or(false),
            skip_typography: args.typography == Some(false),
            skip_layout: args.layout == Some(false),
            math: args.math,
            mermaid: args.mermaid,
            ..ConvertRequest::default()
        };
        let pairs = args
            .values
            .unwrap_or_default()
            .into_iter()
            .flat_map(|(key, value)| {
                let values = match value {
                    FieldValue::One(value) => vec![value],
                    FieldValue::Several(values) => values,
                };
                values.into_iter().map(move |value| (key.clone(), value))
            });
        crate::convert::set_values(&profile_store(), &mut request, pairs.collect())
            .map_err(message)?;
        convert(Format::Md, cancel, request)
    }

    #[tool(
        description = "Convert a DOCX file to Markdown, PDF or both (formats). Returns output (the Markdown, or the PDF when only a PDF is asked for), the image paths, the review file path when the DOCX has comments or tracked changes, pdf and pdf_engine when a PDF is written, and the warnings. When the Markdown is written but the PDF export fails, the result has pdf_error (key, message, detail) instead of pdf, and pdf_engine names the engine it was asked of."
    )]
    fn convert_docx(
        &self,
        Parameters(args): Parameters<ConvertDocxArgs>,
        Extension(cancel): Extension<Cancel>,
    ) -> Result<CallToolResult, String> {
        convert(
            Format::Docx,
            cancel,
            ConvertRequest {
                input: absolute(&args.path)?,
                output: args.output.as_deref().map(absolute).transpose()?,
                to: formats(args.formats),
                profile: args.profile,
                lang: args.lang,
                pdf_engine: args.pdf_engine.map(PdfEngine::from),
                on_existing: on_existing(args.force, args.on_existing)?,
                ..ConvertRequest::default()
            },
        )
    }

    #[tool(
        description = "Read what a Markdown or DOCX file says about itself, without converting it: title, author, date, version, profile, lang (the language and its source: front_matter, variant, proofing, or guess from the text; a Formwork DOCX gives it with its region, such as fr-FR, so compare its primary subtag, fr, with the variant keys) and fields (every front matter key with a text)."
    )]
    fn document_info(
        &self,
        Parameters(args): Parameters<DocumentInfoArgs>,
    ) -> Result<CallToolResult, String> {
        let summary = formwork_ops::document_summary(&absolute(&args.path)?).map_err(message)?;
        Ok(reply(None, plain(summary)))
    }

    #[tool(
        description = "Lint Markdown against the known conversion pitfalls without writing anything. Give a path or a markdown string. Formulas are read as the conversion reads them: off when the front matter `formwork: math` or, when it does not say, the variant of the document's profile sets `math: false`. Mermaid diagrams are drawn as the conversion draws them, following `mermaid: false` the same way, and each one that would stay code is reported (MER-02). A markdown string has no folder: its local images are not checked (remote ones still give IMG-08); give the path to check them. Returns the warnings."
    )]
    fn check_markdown(
        &self,
        Parameters(args): Parameters<CheckMarkdownArgs>,
        Extension(cancel): Extension<Cancel>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let helper = crate::diagrams::helper();
        let warnings = match (args.path, args.markdown) {
            (Some(path), None) => {
                formwork_ops::check_file(&store, &absolute(&path)?, helper.as_deref(), &cancel)
            }
            (None, Some(markdown)) => {
                formwork_ops::check_markdown(&store, &markdown, helper.as_deref(), &cancel)
            }
            _ => return Err("give exactly one of `path` and `markdown`".into()),
        }
        .map_err(message)?;
        Ok(reply(
            None,
            Output {
                value: (),
                warnings,
            },
        ))
    }

    #[tool(
        description = "Start a document for a profile: returns markdown, a Markdown file ready to fill for the profile variant (lang, else the default one). Its front matter names the profile and language and lists every field of the variant with a sample value that converts without a warning, each under a comment giving the field's name, whether it is required, and the accepted date forms, the options or free text; a variant with a version table gets a history list with two sample entries and a comment on each key. Replace the sample values and the body, keep the keys. With path (absolute, .md), also writes the file and returns path; an existing file is replaced only with force."
    )]
    fn document_starter(
        &self,
        Parameters(args): Parameters<DocumentStarterArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let lang = args.lang.as_deref();
        let Output { value, warnings } =
            formwork_ops::document_starter(&store, &args.profile, lang).map_err(message)?;
        let mut result = serde_json::json!({ "markdown": value });
        if let Some(path) = args.path {
            let force = args.force.unwrap_or(false);
            let written = formwork_ops::write_starter(&absolute(&path)?, &value, force)
                .map_err(message_without_on_existing)?;
            result["path"] = serde_json::json!(written);
        }
        Ok(reply(
            None,
            Output {
                value: result,
                warnings,
            },
        ))
    }

    #[tool(
        description = "Increment the version of a Markdown file, add a history entry and update its date. Returns the new version."
    )]
    fn bump_version(
        &self,
        Parameters(args): Parameters<BumpVersionArgs>,
    ) -> Result<CallToolResult, String> {
        let request = BumpRequest {
            changes: args.changes,
            major: args.major.unwrap_or(false),
            author: args.author,
        };
        let version =
            formwork_ops::bump_version(&profile_store(), &absolute(&args.path)?, &request)
                .map_err(message)?;
        Ok(reply(Some("version"), version))
    }
}

/// What to do with existing outputs: `force` is `replace`; giving both is an error, as
/// in the CLI.
fn on_existing(
    force: Option<bool>,
    on_existing: Option<ExistingName>,
) -> Result<OnExisting, String> {
    match (force.unwrap_or(false), on_existing) {
        (true, Some(_)) => Err("give `force` or `on_existing`, not both".into()),
        (true, None) => Ok(OnExisting::Replace),
        (false, name) => Ok(name.map(OnExisting::from).unwrap_or_default()),
    }
}

/// The formats asked for; none when the argument is missing, so that the conversion
/// picks its default.
fn formats<F: Into<Format>>(formats: Option<Vec<F>>) -> Vec<Format> {
    formats
        .unwrap_or_default()
        .into_iter()
        .map(Into::into)
        .collect()
}

/// The PDF engine of `convert_markdown`: `pdf: theme` asks for the theme, `pdf: word`
/// for the Word template with `pdf_engine`, else `auto`.
fn pdf_choice(
    pdf: Option<PartName>,
    engine: Option<EngineName>,
) -> Result<Option<PdfEngine>, String> {
    let engine = engine.map(PdfEngine::from);
    match (pdf, engine) {
        (Some(PartName::Theme), Some(_)) => {
            Err("give `pdf_engine` or `pdf: theme`, not both".into())
        }
        (Some(PartName::Theme), None) => Ok(Some(PdfEngine::Theme)),
        (Some(PartName::Word), engine) => Ok(Some(engine.unwrap_or(PdfEngine::Auto))),
        (None, engine) => Ok(engine),
    }
}

/// Runs a conversion of a file of the tool's `format` (the other convert tool takes the
/// other one), its diagrams drawn by this executable, until the call's `cancel` stops it.
/// The reply of a DOCX conversion leaves out `input_updated`: only Markdown is written back.
fn convert(
    format: Format,
    cancel: Cancel,
    request: ConvertRequest,
) -> Result<CallToolResult, String> {
    let text = match formwork_ops::format_of(&request.input).map_err(message)? {
        found if found == format => None,
        Format::Md => Some(formwork_ops::message::usage_already_markdown(
            request.input.display(),
        )),
        _ => Some(formwork_ops::message::usage_already_docx(
            request.input.display(),
        )),
    };
    if let Some(text) = text {
        return Err(message(Error::Usage(text)));
    }
    let request = ConvertRequest {
        diagram_cli: crate::diagrams::helper(),
        cancel,
        ..request
    };
    let mut converted = formwork_ops::convert(&profile_store(), &request).map_err(message)?;
    formwork_ops::warn_unused_pdf_engine(&request, &mut converted);
    let Output { value, warnings } = converted;
    let mut value = serde_json::to_value(value).expect("results serialize to JSON");
    if let (Format::Docx, Value::Object(fields)) = (format, &mut value) {
        fields.remove("input_updated");
    }
    Ok(reply(None, Output { value, warnings }))
}

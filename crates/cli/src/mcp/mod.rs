//! MCP server (`formwork mcp`): lets AI agents convert documents and manage profiles
//! over stdio (SPEC §13).
//!
//! Each tool maps its arguments to one `formwork-ops` call and its result to JSON. Tools
//! read and write only the absolute paths they are given.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use formwork_ops::{
    BumpRequest, ConvertRequest, Error, FamilyInfo, Format, ImportChoice, Mapping, OnExisting,
    Output, PdfEngine, Profile, ProfileFilter, ProfileStore, profile_store,
};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, Implementation, ListResourcesResult, PaginatedRequestParams,
    ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
    ResourceContents, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// URI of the authoring guide resource.
const GUIDE_URI: &str = "formwork://guide";

/// The authoring guide, served as `formwork://guide`.
const GUIDE: &str = include_str!("guide.md");

/// Sent to the client at initialization.
const INSTRUCTIONS: &str = "Formwork converts Markdown to Word documents that follow company \
templates, and back. Read the resource formwork://guide before writing Markdown for it: it \
lists the supported syntax, the front matter keys and what to avoid. All paths must be absolute.";

/// Runs the MCP server on stdin and stdout until the client disconnects.
pub fn serve() -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let service = Formwork
            .serve(rmcp::transport::stdio())
            .await
            .map_err(std::io::Error::other)?;
        service
            .waiting()
            .await
            .map(drop)
            .map_err(std::io::Error::other)
    })
}

/// The server: one tool per operation.
#[derive(Clone)]
pub(crate) struct Formwork;

/// Arguments of `convert_markdown`.
#[derive(Deserialize, JsonSchema)]
struct ConvertMarkdownArgs {
    /// Absolute path of the Markdown file.
    path: String,
    /// Profile id. Default: the `profile` front matter key, else `default`.
    profile: Option<String>,
    /// Language of the profile variant, e.g. `fr` or `fr-FR`. Default: the `lang` front
    /// matter key, else the profile's default language.
    lang: Option<String>,
    /// Field values that win over the front matter, by profile field key.
    values: Option<BTreeMap<String, String>>,
    /// Absolute path of the DOCX to write, or of the PDF when `formats` is `["pdf"]`. A PDF next to
    /// the DOCX takes its name. With a PDF the extension must match (`.docx` or `.pdf`).
    /// Default: next to the Markdown, named by the profile.
    output: Option<String>,
    /// Convert even when required fields are empty.
    allow_missing: Option<bool>,
    /// Overwrite existing output files; the same as `on_existing: replace`.
    force: Option<bool>,
    /// What to do when an output file exists. Default: `fail`.
    on_existing: Option<ExistingName>,
    /// Files to write: `["docx"]` (default), `["pdf"]` or `["docx", "pdf"]`.
    formats: Option<Vec<MarkdownFormat>>,
    /// PDF engine. Default: the `formwork: pdf_engine` front matter option, else the
    /// profile's, else `auto`.
    pdf_engine: Option<EngineName>,
    /// Apply the typography rules of the profile variant (default `true`); `false` skips
    /// them all for this conversion.
    typography: Option<bool>,
    /// Apply the layout rules of the profile variant (default `true`); `false` skips them
    /// all for this conversion, the table width included: tables then span the page.
    layout: Option<bool>,
}

/// A file `convert_markdown` writes.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum MarkdownFormat {
    Docx,
    Pdf,
}

/// A file `convert_docx` writes.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum DocxFormat {
    Md,
    Pdf,
}

/// A PDF engine: `auto` takes the first one found.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum EngineName {
    Auto,
    Word,
    Libreoffice,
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

impl From<MarkdownFormat> for Format {
    fn from(format: MarkdownFormat) -> Format {
        match format {
            MarkdownFormat::Docx => Format::Docx,
            MarkdownFormat::Pdf => Format::Pdf,
        }
    }
}

impl From<DocxFormat> for Format {
    fn from(format: DocxFormat) -> Format {
        match format {
            DocxFormat::Md => Format::Md,
            DocxFormat::Pdf => Format::Pdf,
        }
    }
}

impl From<EngineName> for PdfEngine {
    fn from(engine: EngineName) -> PdfEngine {
        match engine {
            EngineName::Auto => PdfEngine::Auto,
            EngineName::Word => PdfEngine::Word,
            EngineName::Libreoffice => PdfEngine::Libreoffice,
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
    /// to the Markdown takes its name. With a PDF the extension must match (`.md` or `.pdf`).
    /// Default: next to the DOCX.
    output: Option<String>,
    /// Overwrite existing output files; the same as `on_existing: replace`.
    force: Option<bool>,
    /// What to do when an output file exists. Default: `fail`.
    on_existing: Option<ExistingName>,
    /// Files to write: `["md"]` (default), `["pdf"]` or `["md", "pdf"]`.
    formats: Option<Vec<DocxFormat>>,
    /// PDF engine. Default: the `formwork: pdf_engine` option embedded in the DOCX, else the
    /// profile's, else `auto`.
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
    /// Markdown text, front matter included.
    markdown: Option<String>,
}

/// Arguments of `list_profiles`: each one narrows the list.
#[derive(Deserialize, JsonSchema)]
struct ListProfilesArgs {
    /// Only the profiles of this organization (case does not matter).
    organization: Option<String>,
    /// Only the profiles of this kind of document (case does not matter).
    kind: Option<String>,
    /// Only the profiles with a variant in this language, e.g. `fr`.
    lang: Option<String>,
}

/// Arguments of `get_profile`.
#[derive(Deserialize, JsonSchema)]
struct GetProfileArgs {
    /// Profile id.
    id: String,
}

/// Arguments of `inspect_template`.
#[derive(Deserialize, JsonSchema)]
struct InspectTemplateArgs {
    /// Absolute path of the Word template (.docx or .dotx).
    path: String,
}

/// Arguments of `save_profile`.
#[derive(Deserialize, JsonSchema)]
struct SaveProfileArgs {
    /// Absolute path of the Word template (.docx or .dotx) of a new profile. Without it,
    /// `mapping` is saved over the installed profile `id`, which keeps its templates.
    template: Option<String>,
    /// Profile id. With `template`, an installed profile with this id is replaced only with
    /// `force`.
    id: String,
    /// Display name of a new profile (default: the id), or of a whole profile given as
    /// `mapping` (default: the mapping's, else the installed one). The settings of one
    /// variant take none.
    name: Option<String>,
    /// The settings of one variant as JSON, without `id`, `name` or `template`: `body`,
    /// `fields`, `version_table`, `styles`, `options`, `typography`, `layout`, and
    /// `output_name` for a new profile; start from `inspect_template` or a variant of
    /// `get_profile`. With `template`, the default is the inspect proposal and it becomes
    /// the profile's only variant. Without `template`, the settings change only the variant
    /// `lang` (profile keys in them are ignored) and may hold only the parts that change,
    /// e.g. `typography` or `layout` alone; or `mapping` is a whole profile as `get_profile` returns
    /// it, with `variants`: each variant must be installed, and a variant left out stays as
    /// it is (`remove_variant` removes one).
    mapping: Option<Value>,
    /// Organization of a new profile.
    organization: Option<String>,
    /// Kind of document of a new profile, e.g. `Report`.
    kind: Option<String>,
    /// With `template`, the language of the template, e.g. `fr` (default: the template's
    /// proofing language). Without, the variant that receives the settings of one variant
    /// (default: the default variant).
    lang: Option<String>,
    /// Replace an installed profile with the same id by a new one.
    force: Option<bool>,
}

/// Arguments of `add_variant`.
#[derive(Deserialize, JsonSchema)]
struct AddVariantArgs {
    /// Profile id.
    id: String,
    /// Language of the new variant, e.g. `de`.
    lang: String,
    /// Language of the variant to copy. Default: the default variant.
    copy_from: Option<String>,
    /// Absolute path of the Word template of the new variant. Default: a copy of the
    /// copied variant's template.
    template: Option<String>,
}

/// Arguments of `remove_variant`.
#[derive(Deserialize, JsonSchema)]
struct RemoveVariantArgs {
    /// Profile id.
    id: String,
    /// Language of the variant to remove.
    lang: String,
}

/// Arguments of `template_places`: an installed profile, or a template file.
#[derive(Deserialize, JsonSchema)]
struct TemplatePlacesArgs {
    /// Profile id.
    id: Option<String>,
    /// Language of the variant of `id`. Default: the default variant.
    lang: Option<String>,
    /// Absolute path of a Word template, instead of `id`.
    path: Option<String>,
}

/// Arguments of `replace_template`.
#[derive(Deserialize, JsonSchema)]
struct ReplaceTemplateArgs {
    /// Profile id.
    id: String,
    /// Absolute path of the new Word template (.docx or .dotx).
    template: String,
    /// Language of the variant. Default: the default variant.
    lang: Option<String>,
    /// Report without saving.
    dry_run: Option<bool>,
}

/// Arguments of `export_profiles`.
#[derive(Deserialize, JsonSchema)]
struct ExportProfilesArgs {
    /// Ids of the profiles to export. Default: every installed profile.
    ids: Option<Vec<String>>,
    /// Absolute path of the file to write: a `.formwork-profile` package for one profile,
    /// a `.formwork-profiles` bundle for several (or when it ends so).
    output: String,
    /// Overwrite an existing file.
    force: Option<bool>,
}

/// Arguments of `import_profiles`.
#[derive(Deserialize, JsonSchema)]
struct ImportProfilesArgs {
    /// Absolute path of a `.formwork-profiles` bundle or a `.formwork-profile` package.
    path: String,
    /// What to do with each profile whose id is installed, by id: `replace`, `keep_both`
    /// (imported as `<id>-2`, named `<name> (2)`) or `skip`. A conflicting profile without
    /// a choice is not imported.
    choices: Option<BTreeMap<String, Choice>>,
    /// Only list the profiles of the file, each `new` or `installed` with both dates.
    dry_run: Option<bool>,
}

/// What `import_profiles` does with a profile whose id is installed.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Replace,
    KeepBoth,
    Skip,
}

impl From<Choice> for ImportChoice {
    fn from(choice: Choice) -> ImportChoice {
        match choice {
            Choice::Replace => ImportChoice::Replace,
            Choice::KeepBoth => ImportChoice::KeepBoth,
            Choice::Skip => ImportChoice::Skip,
        }
    }
}

/// Arguments of `remove_profile`.
#[derive(Deserialize, JsonSchema)]
struct RemoveProfileArgs {
    /// Id of the installed profile to delete.
    id: String,
}

/// Arguments of `render_profile_preview`.
#[derive(Deserialize, JsonSchema)]
struct RenderProfilePreviewArgs {
    /// Profile id.
    id: String,
    /// Language of the variant, e.g. `fr`. Default: the profile's default language.
    lang: Option<String>,
    /// PDF engine. Default: the profile's `pdf_engine` option, else `auto`.
    pdf_engine: Option<EngineName>,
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

#[tool_router]
impl Formwork {
    #[tool(
        description = "Convert a Markdown (.md) file to DOCX, PDF or both (formats) with a profile. Returns output (the DOCX, or the PDF when only a PDF is asked for), pdf and pdf_engine (the engine that exported it) when a PDF is written, and the warnings. When the DOCX is written but its PDF export fails, the result has pdf_error (key, message, detail) instead of pdf: the DOCX exists."
    )]
    fn convert_markdown(
        &self,
        Parameters(args): Parameters<ConvertMarkdownArgs>,
    ) -> Result<CallToolResult, String> {
        convert(ConvertRequest {
            input: absolute(&args.path)?,
            output: args.output.as_deref().map(absolute).transpose()?,
            to: formats(args.formats, Format::Docx),
            profile: args.profile,
            lang: args.lang,
            pdf_engine: args.pdf_engine.map(PdfEngine::from),
            values: args.values.unwrap_or_default().into_iter().collect(),
            allow_missing: args.allow_missing.unwrap_or(false),
            on_existing: on_existing(args.force, args.on_existing)?,
            skip_typography: args.typography == Some(false),
            skip_layout: args.layout == Some(false),
            ..ConvertRequest::default()
        })
    }

    #[tool(
        description = "Convert a DOCX file to Markdown, PDF or both (formats). Returns output (the Markdown, or the PDF when only a PDF is asked for), the image paths, the review file path when the DOCX has comments or tracked changes, pdf and pdf_engine when a PDF is written, and the warnings. When the Markdown is written but the PDF export fails, the result has pdf_error (key, message, detail) instead of pdf."
    )]
    fn convert_docx(
        &self,
        Parameters(args): Parameters<ConvertDocxArgs>,
    ) -> Result<CallToolResult, String> {
        convert(ConvertRequest {
            input: absolute(&args.path)?,
            output: args.output.as_deref().map(absolute).transpose()?,
            to: formats(args.formats, Format::Md),
            profile: args.profile,
            lang: args.lang,
            pdf_engine: args.pdf_engine.map(PdfEngine::from),
            on_existing: on_existing(args.force, args.on_existing)?,
            ..ConvertRequest::default()
        })
    }

    #[tool(
        description = "Read what a Markdown or DOCX file says about itself, without converting it: title, author, date, version, profile, lang (the language and its source: front_matter, variant, proofing, or guess from the text) and fields (every front matter key with a text)."
    )]
    fn document_info(
        &self,
        Parameters(args): Parameters<DocumentInfoArgs>,
    ) -> Result<CallToolResult, String> {
        let summary = formwork_ops::document_summary(&absolute(&args.path)?).map_err(message)?;
        Ok(reply(None, plain(summary)))
    }

    #[tool(
        description = "Lint Markdown against the known conversion pitfalls without writing anything. Give a path or a markdown string. Formulas are read as the conversion reads them: off when the front matter `formwork: math` or, when it does not say, the variant of the document's profile sets `math: false`. Mermaid diagrams are drawn as the conversion draws them, following `mermaid: false` the same way, and each one that would stay code is reported (MER-02). Returns the warnings."
    )]
    fn check_markdown(
        &self,
        Parameters(args): Parameters<CheckMarkdownArgs>,
    ) -> Result<CallToolResult, String> {
        let helper = crate::diagrams::helper();
        let warnings = match (args.path, args.markdown) {
            (Some(path), None) => {
                formwork_ops::check_file(&profile_store(), &absolute(&path)?, helper.as_deref())
            }
            (None, Some(markdown)) => {
                formwork_ops::check_markdown(&profile_store(), &markdown, helper.as_deref())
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
        description = "List the installed profiles, optionally of one organization, kind or language. Each profile has its id, name, organization, kind, output_name, default_lang and its variants by language, each with its template, fields, body, version table, styles and options. Also returns dir, the profile folder in use."
    )]
    fn list_profiles(
        &self,
        Parameters(args): Parameters<ListProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let filter = ProfileFilter {
            organization: args.organization,
            kind: args.kind,
            lang: args.lang,
        };
        let Output { value, warnings } =
            formwork_ops::list_profiles(&store, &filter).map_err(message)?;
        let dir = store.dir().map_err(message)?;
        let value = serde_json::json!({ "profiles": value, "dir": dir });
        Ok(reply(None, Output { value, warnings }))
    }

    #[tool(
        description = "Show one profile: id, name, organization, kind, output_name, default_lang, modified, and each language variant with its template, fields (label, target, required, disabled, format, options, default), body, version table, styles, options, typography and layout. Also returns, for each variant by language, suggestions (the fields its template suggests that no field uses yet) and layout_report (what its template already does for each layout rule: state on, off, unset or mixed, and its sources; table_width and split_rows come from the template's sample tables, a hint only, since Formwork writes its own tables, so setting them always applies). A variant whose template cannot be prepared has layout_report null and its error in layout_errors."
    )]
    fn get_profile(
        &self,
        Parameters(args): Parameters<GetProfileArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let package = store.load(&args.id).map_err(message)?;
        let suggestions = formwork_ops::profile_suggestions(&store, &args.id).map_err(message)?;
        let layouts = crate::layout_reports(&store, &package.family);
        let mut value = serde_json::json!({
            "profile": package.family,
            "suggestions": suggestions,
        });
        if let (Value::Object(fields), Value::Object(reports)) = (
            &mut value,
            serde_json::to_value(layouts).expect("reports serialize to JSON"),
        ) {
            fields.extend(reports);
        }
        Ok(reply(None, plain(value)))
    }

    #[tool(
        description = "Add a language variant to an installed profile: a copy of another variant (copy_from, else the default one) with its fields and settings, and its template or the given one. With a template, the fields follow it: a field whose text it lacks takes the place at the same position (TPL-22 warning naming both targets), else it becomes disabled (TPL-20). Returns the saved profile."
    )]
    fn add_variant(
        &self,
        Parameters(args): Parameters<AddVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let template = args.template.as_deref().map(absolute).transpose()?;
        let saved = formwork_ops::add_variant(
            &profile_store(),
            &args.id,
            &args.lang,
            args.copy_from.as_deref(),
            template.as_deref(),
        )
        .map_err(message)?;
        let saved = Output {
            value: saved.value.family,
            warnings: saved.warnings,
        };
        Ok(reply(Some("profile"), saved))
    }

    #[tool(
        description = "Remove a language variant from an installed profile; the last one cannot be removed. When the default variant goes, the first remaining one becomes the default, with a PRF-04 warning. Returns the saved profile."
    )]
    fn remove_variant(
        &self,
        Parameters(args): Parameters<RemoveVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let saved = formwork_ops::remove_variant(&profile_store(), &args.id, &args.lang)
            .map_err(message)?;
        Ok(reply(Some("profile"), saved))
    }

    #[tool(
        description = "List the places of a template that a field can target: content controls, displayed properties, checkbox groups, placeholders and short fixed texts of the cover, headers and footers. Each has its target (cc:, prop:, choice:, text:…#n), kind, part, occurrence, label and whether inspect proposes it. Give an installed profile id (and lang), each place then lists used_by, the fields using it; or the path of a template."
    )]
    fn template_places(
        &self,
        Parameters(args): Parameters<TemplatePlacesArgs>,
    ) -> Result<CallToolResult, String> {
        let places = match (args.id, args.path) {
            (Some(id), None) => {
                let places =
                    formwork_ops::profile_places(&profile_store(), &id, args.lang.as_deref());
                serde_json::to_value(places.map_err(message)?)
            }
            (None, Some(path)) => {
                let places = formwork_ops::template_places(&absolute(&path)?);
                serde_json::to_value(places.map_err(message)?)
            }
            _ => return Err("give exactly one of `id` and `path`".into()),
        };
        Ok(reply(
            Some("places"),
            plain(places.expect("places serialize to JSON")),
        ))
    }

    #[tool(
        description = "Give a variant of an installed profile a new Word template and report the fields found (a moved text:…#n gets its new occurrence), matched (a target the new template lacks, found at the same position, as in a translated template; moved_from is the old target, TPL-22), lost (they become disabled and keep their target, TPL-20) and new (suggested by the new template). With dry_run, only reports."
    )]
    fn replace_template(
        &self,
        Parameters(args): Parameters<ReplaceTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let replaced = formwork_ops::replace_template(
            &profile_store(),
            &args.id,
            args.lang.as_deref(),
            &absolute(&args.template)?,
            args.dry_run.unwrap_or(false),
        )
        .map_err(message)?;
        Ok(reply(None, replaced))
    }

    #[tool(
        description = "Write installed profiles to a file: one profile as a .formwork-profile package, several (or all, without ids) as a .formwork-profiles bundle. Returns the ids written."
    )]
    fn export_profiles(
        &self,
        Parameters(args): Parameters<ExportProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        let exported = formwork_ops::export_profiles(
            &profile_store(),
            args.ids.as_deref(),
            &absolute(&args.output)?,
            args.force.unwrap_or(false),
        )
        .map_err(message_without_on_existing)?;
        Ok(reply(Some("ids"), exported))
    }

    #[tool(
        description = "Install the profiles of a .formwork-profiles bundle or a .formwork-profile package. A profile whose id is installed follows its choice (replace, keep_both, skip); without one it is not imported. Returns each profile with installed_as and its outcome (added, replaced, kept_both, skipped, conflict). With dry_run, lists the profiles of the file with their status (new or installed) and both modification dates."
    )]
    fn import_profiles(
        &self,
        Parameters(args): Parameters<ImportProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let file = absolute(&args.path)?;
        if args.dry_run.unwrap_or(false) {
            let entries = formwork_ops::read_bundle(&store, &file).map_err(message)?;
            return Ok(reply(Some("profiles"), plain(entries)));
        }
        let choices = args
            .choices
            .unwrap_or_default()
            .into_iter()
            .map(|(id, choice)| (id, choice.into()))
            .collect();
        let imported = formwork_ops::import_profiles(&store, &file, &choices).map_err(message)?;
        Ok(reply(Some("profiles"), imported))
    }

    #[tool(
        description = "Detect the fields, version table and body start of a Word template. Returns the proposed profile, and layout_report: what the template already does for each layout rule with that profile, as get_profile reports it (table_width and split_rows are hints from the template's sample tables: Formwork writes its own tables, so setting them always applies)."
    )]
    fn inspect_template(
        &self,
        Parameters(args): Parameters<InspectTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let path = absolute(&args.path)?;
        let Output { value, warnings } = formwork_ops::inspect_template(&path).map_err(message)?;
        let layout_report = formwork_ops::template_file_layout(&path, &value).map_err(message)?;
        let value = serde_json::json!({ "profile": value, "layout_report": layout_report });
        Ok(reply(None, Output { value, warnings }))
    }

    #[tool(
        description = "Install a profile from a Word template and a mapping, as a profile with one language variant; without a mapping, the inspect proposal is saved, and an installed profile with the same id is replaced only with force. Without a template, save an edited mapping over an installed profile, which keeps its templates: the settings of one variant (lang, else the default one), which may hold only the parts that change, such as typography or layout (the layout rules: tables, headings, widow_control, toc_levels, enabled), or a whole profile with variants. Returns the saved profile."
    )]
    fn save_profile(
        &self,
        Parameters(args): Parameters<SaveProfileArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let Some(template) = args.template else {
            let mapping = args
                .mapping
                .ok_or("give `mapping` to save over an installed profile")?;
            let mapping = edited_mapping(&store, mapping, &args.id, args.name)?;
            let saved = formwork_ops::save_mapping(&store, &args.id, mapping, args.lang.as_deref())
                .map_err(message)?;
            return Ok(reply(Some("profile"), saved));
        };
        let template = absolute(&template)?;
        let force = args.force.unwrap_or(false);
        let name = formwork_ops::profile_name(&args.id, args.name, &args.id);
        let info = FamilyInfo {
            organization: args.organization,
            kind: args.kind,
            lang: args.lang,
        };
        let saved = match args.mapping {
            None => formwork_ops::new_profile(&store, &template, &args.id, &name, &info, force)
                .map_err(message)?,
            Some(mapping) => formwork_ops::save_profile(
                &store,
                &template,
                mapped_profile(mapping, args.id, name)?,
                &info,
                force,
            )
            .map_err(message)?,
        };
        Ok(reply(Some("profile"), saved))
    }

    #[tool(
        description = "Delete an installed profile. Removing default brings back the built-in one; the built-in profile itself cannot be removed."
    )]
    fn remove_profile(
        &self,
        Parameters(args): Parameters<RemoveProfileArgs>,
    ) -> Result<CallToolResult, String> {
        formwork_ops::remove_profile(&profile_store(), &args.id).map_err(message)?;
        Ok(reply(Some("removed"), plain(args.id)))
    }

    #[tool(
        description = "Render the preview images of a profile variant: a sample document made from the variant, exported to PDF through Word or LibreOffice, whose first pages become PNG images stored in the profile. Takes several seconds; Word may open. Returns lang (the variant), pages (of the sample), engine, date, files (absolute paths of the PNG images, first pages in order) and the warnings."
    )]
    fn render_profile_preview(
        &self,
        Parameters(args): Parameters<RenderProfilePreviewArgs>,
    ) -> Result<CallToolResult, String> {
        let engine = args.pdf_engine.map(PdfEngine::from);
        let rendered = formwork_ops::render_preview(
            &profile_store(),
            &formwork_ops::formwork_home(),
            &args.id,
            args.lang.as_deref(),
            engine,
        )
        .map_err(message)?;
        Ok(reply(None, rendered))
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

#[tool_handler]
impl ServerHandler for Formwork {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new("formwork", env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS)
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let guide = Resource::new(GUIDE_URI, "guide")
            .with_title("Writing Markdown for Formwork")
            .with_description("Supported syntax, markers, front matter keys and what to avoid")
            .with_mime_type("text/markdown");
        Ok(ListResourcesResult::with_all_items(vec![guide]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if request.uri != GUIDE_URI {
            return Err(ErrorData::resource_not_found(
                format!("unknown resource {}", request.uri),
                None,
            ));
        }
        let contents = ResourceContents::text(GUIDE, GUIDE_URI).with_mime_type("text/markdown");
        Ok(ReadResourceResult::new(vec![contents]).into())
    }
}

/// A path argument, which must be absolute: the server's working folder is not the agent's.
fn absolute(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Err(format!(
            "{}: the path is relative; give an absolute path",
            path.display()
        ))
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

/// The formats asked for; `default` when the argument is missing or empty.
fn formats<F: Into<Format>>(formats: Option<Vec<F>>, default: Format) -> Vec<Format> {
    match formats.unwrap_or_default() {
        asked if asked.is_empty() => vec![default],
        asked => asked.into_iter().map(Into::into).collect(),
    }
}

/// Runs a conversion, its diagrams drawn by this executable. The reply leaves out
/// `input_updated`: the MCP has no write-back.
fn convert(request: ConvertRequest) -> Result<CallToolResult, String> {
    let request = ConvertRequest {
        diagram_cli: crate::diagrams::helper(),
        ..request
    };
    let Output { value, warnings } =
        formwork_ops::convert(&profile_store(), &request).map_err(message)?;
    let mut value = serde_json::to_value(value).expect("results serialize to JSON");
    if let Value::Object(fields) = &mut value {
        fields.remove("input_updated");
    }
    Ok(reply(None, Output { value, warnings }))
}

/// The tool error text for an ops error. A file or profile that exists gets a hint.
fn message(error: Error) -> String {
    hinted(error, true)
}

/// [`message`] for a tool that writes a file but has no `on_existing`: its hint names
/// only `force`.
fn message_without_on_existing(error: Error) -> String {
    hinted(error, false)
}

/// The tool error text for an ops error, with a hint for a file or profile that exists;
/// the hint names `on_existing` only when the tool has it.
fn hinted(error: Error, on_existing: bool) -> String {
    let mut message = error.to_string();
    match error {
        Error::OutputExists(_) if on_existing => {
            message.push_str(" (set force to overwrite, or on_existing to keep_both)");
        }
        Error::OutputExists(_) => message.push_str(" (set force to overwrite)"),
        Error::ProfileExists(_) => message.push_str(" (set force to replace it)"),
        _ => {}
    }
    message
}

/// A result without warnings.
fn plain<T>(value: T) -> Output<T> {
    Output {
        value,
        warnings: Vec::new(),
    }
}

/// The tool result, as JSON text and structured content: the warnings and the value, which
/// is the object's fields, or the `key` field when a key is given.
fn reply<T: Serialize>(key: Option<&str>, output: Output<T>) -> CallToolResult {
    let value = serde_json::to_value(output.value).expect("results serialize to JSON");
    let mut result = match (key, value) {
        (Some(key), value) => serde_json::Map::from_iter([(key.to_string(), value)]),
        (None, Value::Object(fields)) => fields,
        (None, _) => serde_json::Map::new(),
    };
    result.insert(
        "warnings".into(),
        serde_json::to_value(output.warnings).expect("warnings serialize to JSON"),
    );
    CallToolResult::structured(Value::Object(result))
}

/// Reads a `mapping` argument as a profile. `id` and `name` come from their own arguments and
/// `template` is set when the profile is installed, so the mapping may leave all three out.
fn mapped_profile(mapping: Value, id: String, name: String) -> Result<Profile, String> {
    let Value::Object(mut profile) = mapping else {
        return Err("`mapping` must be a JSON object".into());
    };
    profile.insert("id".into(), id.into());
    profile.insert("name".into(), name.into());
    profile.entry("template").or_insert_with(|| "".into());
    serde_json::from_value(Value::Object(profile)).map_err(|e| format!("invalid mapping: {e}"))
}

/// Reads a `mapping` argument to save over the installed profile `id`, by the rule of CLI
/// `profile save` ([`Mapping::from_yaml`], since JSON is YAML). A whole profile, with
/// `variants`, gets the id `id` and the name `name`, else its own, else the installed
/// profile's. The settings of one variant change only that variant, so they take no `name`.
fn edited_mapping(
    store: &ProfileStore,
    mapping: Value,
    id: &str,
    name: Option<String>,
) -> Result<Mapping, String> {
    let Value::Object(mut fields) = mapping else {
        return Err("`mapping` must be a JSON object".into());
    };
    if fields.contains_key("variants") {
        let name = match (name, fields.get("name").and_then(Value::as_str)) {
            (Some(name), _) => name,
            (None, Some(name)) => name.to_owned(),
            (None, None) => store.load(id).map_err(message)?.family.name,
        };
        fields.insert("id".into(), id.into());
        fields.insert("name".into(), name.into());
    } else if name.is_some() {
        return Err(
            "`name` needs a whole profile with `variants` as `mapping`: the settings of one variant change only that variant"
                .into(),
        );
    }
    Mapping::from_yaml(&Value::Object(fields).to_string())
        .map_err(|e| format!("invalid mapping: {}", message(e)))
}

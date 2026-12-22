//! MCP server (`formwork mcp`): lets AI agents convert documents and manage profiles
//! over stdio (SPEC §13).
//!
//! Each tool maps its arguments to one `formwork-ops` call and its result to JSON. Tools
//! read and write only the absolute paths they are given.
//!
//! The protocol runs on one async thread; each tool call runs on a small blocking pool
//! ([`Formwork::call_tool`]), so `ping`, the resources and `notifications/cancelled` are
//! answered while a conversion or a PDF export runs. The engine caches are released and
//! the heap trimmed once no tool has run for [`IDLE_GRACE`]. Tokio's `time` and `sync`,
//! which the pool and the countdown use, come with `rmcp`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use formwork_ops::{
    BumpRequest, Cancel, ConvertRequest, Error, FamilyInfo, Format, ImportChoice, Mapping,
    OnExisting, Output, Part, PdfEngine, Profile, ProfileFilter, ProfileStore, ThemeEdit,
    ThemeLook, profile_store,
};
use rmcp::handler::server::common::Extension;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, ListResourcesResult,
    PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult,
    Resource, ResourceContents, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::runtime::Handle;
use tokio::sync::Semaphore;

/// URI of the authoring guide resource.
const GUIDE_URI: &str = "formwork://guide";

/// The authoring guide, served as `formwork://guide`.
const GUIDE: &str = include_str!("guide.md");

/// Sent to the client at initialization.
const INSTRUCTIONS: &str = "Formwork converts Markdown to Word documents that follow company \
templates, and back. Read the resource formwork://guide before writing Markdown for it: it \
lists the supported syntax, the front matter keys and what to avoid. All paths must be absolute.";

/// Tool calls that run at once; a further call waits for one to end, holding no thread.
const MAX_TOOL_JOBS: usize = 2;

/// The tool calls that hold a blocking thread ([`MAX_TOOL_JOBS`]).
static TOOL_JOBS: Semaphore = Semaphore::const_new(MAX_TOOL_JOBS);

/// Blocking threads: one per tool call, and two for Tokio's stdin and stdout, which read and
/// write through the same pool, so that a full pool never stops the server from reading a
/// `ping` or a cancel.
const MAX_BLOCKING_THREADS: usize = MAX_TOOL_JOBS + 2;

/// How long an idle blocking thread lives, with the heap arenas it used.
const BLOCKING_KEEP_ALIVE: Duration = Duration::from_secs(5);

/// How long the server waits with no tool call running before it releases the engine
/// caches (`syntect`, the system fonts) and trims the heap: calls in a row keep the caches.
const IDLE_GRACE: Duration = Duration::from_secs(20);

/// Runs the MCP server on stdin and stdout until the client disconnects. A tool call still
/// running then, even a cancelled one, ends before the process exits.
pub(crate) fn serve() -> std::io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(MAX_BLOCKING_THREADS)
        .thread_keep_alive(BLOCKING_KEEP_ALIVE)
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let handle = Handle::current();
        formwork_ops::memory::on_idle(move || count_down(&handle, IDLE_GRACE, release_memory));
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

/// Counts the times the server became idle, so that only the countdown of the last time
/// releases anything ([`count_down`]).
static IDLE_SPELLS: AtomicU64 = AtomicU64::new(0);

/// Starts on `runtime` the countdown of a new idle spell, which the last tool call that
/// ended has just begun: after `grace`, `release` runs on the blocking pool unless a tool
/// call ran in the meantime or still runs. Its end then starts a countdown of its own.
fn count_down(runtime: &Handle, grace: Duration, release: fn()) {
    let spell = IDLE_SPELLS.fetch_add(1, Ordering::AcqRel) + 1;
    runtime.spawn(async move {
        tokio::time::sleep(grace).await;
        let still_idle = IDLE_SPELLS.load(Ordering::Acquire) == spell;
        if still_idle && !formwork_ops::memory::has_active_jobs() {
            // Nothing waits for it: a call that starts meanwhile builds what it needs again.
            drop(tokio::task::spawn_blocking(release));
        }
    });
}

/// Drops the engine caches and asks the system allocator to give the freed pages back to
/// the OS. A conversion still running keeps its own copy of the tables until it ends.
fn release_memory() {
    formwork_ops::release_caches();
    formwork_ops::memory::trim_heap();
}

/// The server: one tool per operation.
#[derive(Clone)]
pub(crate) struct Formwork;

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
    /// The other files take its name. With a PDF or a web page the extension must match
    /// (`.docx`, `.pdf` or `.html`). Default: next to the Markdown, named by the profile.
    output: Option<String>,
    /// Convert even when required fields are empty.
    allow_missing: Option<bool>,
    /// Overwrite existing output files; the same as `on_existing: replace`.
    force: Option<bool>,
    /// What to do when an output file exists. Default: `fail`.
    on_existing: Option<ExistingName>,
    /// Files to write, any of `docx`, `pdf` and `html` (a web page, from a theme). Default:
    /// `["docx"]`, or `["pdf"]` for a language without a Word template. One PDF at most.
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

/// A file `convert_docx` writes; `html` is refused: a web page is made from Markdown.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum DocxFormat {
    Md,
    Pdf,
    Html,
}

/// A PDF engine: `auto` takes the first one found among Word, LibreOffice and ONLYOFFICE.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum EngineName {
    Auto,
    Word,
    Libreoffice,
    Onlyoffice,
}

/// A part of a profile: its Word templates, or its theme.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum PartName {
    Word,
    Theme,
}

impl From<PartName> for Part {
    fn from(part: PartName) -> Part {
        match part {
            PartName::Word => Part::Word,
            PartName::Theme => Part::Theme,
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

impl From<MarkdownFormat> for Format {
    fn from(format: MarkdownFormat) -> Format {
        match format {
            MarkdownFormat::Docx => Format::Docx,
            MarkdownFormat::Pdf => Format::Pdf,
            MarkdownFormat::Html => Format::Html,
        }
    }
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
    /// Files to write: `["md"]` (default), `["pdf"]` or `["md", "pdf"]`. `html` is an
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

/// Arguments of `list_profiles`: each one narrows the list.
#[derive(Deserialize, JsonSchema)]
struct ListProfilesArgs {
    /// Only the profiles of this organization (case does not matter).
    organization: Option<String>,
    /// Only the profiles of this kind of document (case does not matter).
    kind: Option<String>,
    /// Only the profiles with a variant in this language, e.g. `fr`.
    lang: Option<String>,
    /// Only the profiles that hold this part: `word` (Word templates) or `theme`.
    part: Option<PartName>,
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
    /// The theme part: a built-in theme id (`paper`, `report`…) to start from, a whole
    /// theme record as `get_profile` returns it (`base`, `accent`, `fonts`, `logo`, `cover`,
    /// `toc`, `numbering`, `header`, `footer`, `notice`, `cover_note`, `closing`, `page`,
    /// `html`, `custom`), or the absolute path of a `.yaml` theme file as `formwork profile
    /// theme export` writes it, whose files (`theme/logo.svg`…) and `texts/<lang>.yaml`
    /// files (each language's texts and words) are read from beside it; it adds or changes the theme of
    /// profile `id`; `null` removes it, which a language without a Word
    /// template refuses. Without `template` and `mapping` and with no installed `id`, it
    /// creates a profile with this theme and no Word template, in `lang` (default `en`; several languages, comma separated, as `fr,en`, make one variant each),
    /// named `name`, with `organization` and `kind`.
    #[serde(default, deserialize_with = "present")]
    #[schemars(with = "Option<Value>")]
    theme: Option<Value>,
}

/// Reads an argument that is present, `null` included, as `Some`: a missing one stays
/// `None`.
fn present<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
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
    /// Add the language without a Word template: the profile's theme alone serves it
    /// (not with `template`). The profile needs a theme.
    no_template: Option<bool>,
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

/// Arguments of `edit_template_texts`.
#[derive(Deserialize, JsonSchema)]
struct EditTemplateTextsArgs {
    /// Profile id.
    id: String,
    /// The new texts by id, as template_texts lists them: each keeps its `{…}` tokens in
    /// the same order. Texts that do not differ are left as they are.
    texts: BTreeMap<String, String>,
    /// Language of the variant. Default: the default variant.
    lang: Option<String>,
    /// Check the texts without saving.
    dry_run: Option<bool>,
}

/// Arguments of `copy_template`.
#[derive(Deserialize, JsonSchema)]
struct CopyTemplateArgs {
    /// Profile id.
    id: String,
    /// Language whose Word template is copied.
    from: String,
    /// Language of the variant that takes it. Default: the default variant.
    lang: Option<String>,
    /// Report without saving.
    dry_run: Option<bool>,
}

/// Arguments of `check_template`, `accept_template`, `restore_template` and
/// `template_texts`.
#[derive(Deserialize, JsonSchema)]
struct TemplateVariantArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the default variant.
    lang: Option<String>,
}

/// Arguments of `bake_template`.
#[derive(Deserialize, JsonSchema)]
struct BakeTemplateArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the default variant.
    lang: Option<String>,
    /// Report the changes without making them.
    dry_run: Option<bool>,
    /// Absolute path of a file to write the fixed template to, installing nothing.
    output: Option<String>,
    /// Overwrite an existing `output` file.
    force: Option<bool>,
    /// Styles whose proofing language differs from the variant's, to align with it, by
    /// name; a dry run lists them under `languages`.
    align_language: Option<Vec<String>>,
}

/// Arguments of `mark_template`.
#[derive(Deserialize, JsonSchema)]
struct MarkTemplateArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the default variant.
    lang: Option<String>,
    /// Report without saving.
    dry_run: Option<bool>,
}

/// Arguments of `export_template`.
#[derive(Deserialize, JsonSchema)]
struct ExportTemplateArgs {
    /// Profile id.
    id: String,
    /// Language of the variant. Default: the default variant.
    lang: Option<String>,
    /// `marked`: the copy the profile works with, as it is (default); `original`: the file
    /// as the user gave it.
    version: Option<String>,
    /// Absolute path of the file to write.
    output: String,
    /// Overwrite an existing file.
    force: Option<bool>,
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
    /// Write nothing: return the profiles of the file, each `new` or `installed` with both
    /// dates, and the outcome each would have with `choices`.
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

/// Arguments of `remove_all_profiles`.
#[derive(Deserialize, JsonSchema)]
struct RemoveAllProfilesArgs {
    /// Must be `true`: it confirms that every installed profile is deleted.
    confirm: bool,
}

/// Arguments of `set_profile`: each given value replaces the profile's.
#[derive(Deserialize, JsonSchema)]
struct SetProfileArgs {
    /// Id of the installed profile.
    id: String,
    /// Display name. Empty: the id.
    name: Option<String>,
    /// Organization the profile belongs to. Empty: none.
    organization: Option<String>,
    /// Kind of document, e.g. `Report`. Empty: none.
    kind: Option<String>,
    /// Output file name pattern, e.g. `{title}-V{version}`. Empty: none.
    output_name: Option<String>,
}

/// Arguments of `set_default_language`.
#[derive(Deserialize, JsonSchema)]
struct SetDefaultLanguageArgs {
    /// Profile id.
    id: String,
    /// Language of the variant that becomes the default, e.g. `fr`.
    lang: String,
}

/// Arguments of `profile_folder`.
#[derive(Deserialize, JsonSchema)]
struct ProfileFolderArgs {
    /// Absolute path of the folder to use from now on, as it is; it is created when
    /// missing. The profiles of the current folder stay where they are.
    set: Option<String>,
    /// Go back to the default folder (not with `set`).
    reset: Option<bool>,
    /// With `set` or `reset`: copy the profiles of the current folder into the new one.
    copy: Option<bool>,
    /// With `set` or `reset`: copy them, check each copy, then delete the originals (not
    /// with `copy`).
    r#move: Option<bool>,
    /// With `copy` or `move`, for every id both folders hold that `choices` does not name:
    /// `replace` (the current profile wins) or `keep` (the new folder's stays). Without a
    /// choice, such ids change nothing and are returned in `conflicts`.
    on_conflict: Option<ConflictChoice>,
    /// With `copy` or `move`, the choice for each id both folders hold, by id: `replace` or
    /// `keep`, as `choices` of `import_profiles`.
    choices: Option<BTreeMap<String, ConflictChoice>>,
}

/// What `profile_folder` does with a profile id that both folders hold.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ConflictChoice {
    Replace,
    Keep,
}

impl From<ConflictChoice> for formwork_ops::OnConflict {
    fn from(choice: ConflictChoice) -> formwork_ops::OnConflict {
        match choice {
            ConflictChoice::Replace => formwork_ops::OnConflict::Replace,
            ConflictChoice::Keep => formwork_ops::OnConflict::Keep,
        }
    }
}

/// Arguments of `export_theme`.
#[derive(Deserialize, JsonSchema)]
struct ExportThemeArgs {
    /// Profile id.
    id: String,
    /// Absolute path of the folder to write the theme files to.
    output: String,
    /// Overwrite existing files.
    force: Option<bool>,
}

/// Arguments of `list_themes`: none.
#[derive(Deserialize, JsonSchema)]
struct ListThemesArgs {}

/// Arguments of `theme_words`.
#[derive(Deserialize, JsonSchema)]
struct ThemeWordsArgs {
    /// The document's language, a primary subtag such as `fr`. Default: the profile's
    /// default language, else `en`.
    lang: Option<String>,
    /// Take the words this installed profile sets for that language.
    profile: Option<String>,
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
    /// The part to preview: `word` (default), the pages of the Word template, or `theme`,
    /// the pages of the theme, rendered at once and kept in the cache (not with
    /// `pdf_engine`).
    part: Option<PartName>,
    /// Absolute path of a folder to also write the images to, as `<id>-<lang>-<n>.png`
    /// (`<id>-<lang>-theme-<n>.png` for the theme); `files` then lists these copies.
    output: Option<String>,
    /// Overwrite existing images in `output`.
    force: Option<bool>,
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
        description = "List the installed profiles, optionally of one organization, kind, language or part (word or theme). Each profile has its id, name, organization, kind, output_name, default_lang, parts (word, theme or word+theme), its theme when it has one, and its variants by language, each with its template (none for a language the theme alone serves), fields, body, version table, styles, options and theme override. Also returns dir, the profile folder in use."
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
            part: args.part.map(Part::from),
        };
        let Output { value, warnings } =
            formwork_ops::list_profiles(&store, &filter).map_err(message)?;
        let dir = store.dir().map_err(message)?;
        let profiles = formwork_ops::profile_summaries(value);
        let value = serde_json::json!({ "profiles": profiles, "dir": dir });
        Ok(reply(None, Output { value, warnings }))
    }

    #[tool(
        description = "Show one profile: id, name, organization, kind, output_name, default_lang, modified, parts (word, theme or word+theme), its theme record when it has one (base, accent, fonts, logo, cover, toc, numbering, header, footer, notice, cover_note, closing, page, html, custom), and each language variant with its template (none when the theme alone serves it), its theme override (header, footer, notice, cover_note, closing, words, typography, pdf), fields (label, target, required, disabled, format, options, default), body, version table, styles, options, typography, layout, page_numbers and align_proofing (true when every style in another proofing language takes the document's, TPL-14; absent when off). Also returns theme_words by language (each of the 26 theme words as key: {text, source}, the source being profile, built-in or english) and typography_linked by language (true while the theme outputs of that language follow the variant's typography, false when its theme override has a typography of its own), and, for each variant by language, suggestions (the fields its template suggests that no field uses yet) and layout_report (what its template already does for each layout rule: state on, off, unset or mixed, and its sources; table_width and split_rows come from the profile's table style, a hint only, since Formwork writes its own tables, so setting them always applies; page_numbers is the page number its body pages show: part, format number, of_total, page_of_total or custom, position, text and alone, false when it shares its line and Formwork never changes it). A variant whose template cannot be prepared has layout_report null and its error in layout_errors."
    )]
    fn get_profile(
        &self,
        Parameters(args): Parameters<GetProfileArgs>,
    ) -> Result<CallToolResult, String> {
        let package = profile_store().load(&args.id).map_err(message)?;
        let suggestions = formwork_ops::package_suggestions(&package).map_err(message)?;
        let layouts = crate::layout_report::layout_reports(&package);
        let profile = formwork_ops::profile_summaries(vec![package.family.clone()]);
        let mut value = serde_json::json!({
            "profile": profile[0],
            "suggestions": suggestions,
        });
        if let (Value::Object(fields), Value::Object(reports)) = (
            &mut value,
            serde_json::to_value(layouts).expect("reports serialize to JSON"),
        ) {
            fields.extend(reports);
            fields.insert("theme_words".to_owned(), theme_words(&package.family));
            fields.insert(
                "typography_linked".to_owned(),
                typography_linked(&package.family),
            );
        }
        Ok(reply(None, plain(value)))
    }

    #[tool(
        description = "Add a language variant to an installed profile: a copy of another variant (copy_from, else the default one) with its fields and settings but not its theme texts and words, and its template or the given one; with no_template, a language the profile's theme alone serves. With a template, the fields of a copied Word variant follow it: a field whose text it lacks takes the place at the same position (TPL-22 warning naming both targets), else it becomes disabled (TPL-20). With a template, it also warns as inspect_template does: TPL-14 when styles of the template proof in another language than the variant's (the variant option align_proofing, set with save_profile, aligns them) and TPL-30 for a content control bound with an XPath prefix its binding does not declare. Returns the saved profile."
    )]
    fn add_variant(
        &self,
        Parameters(args): Parameters<AddVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let copy_from = args.copy_from.as_deref();
        let saved = match (args.no_template.unwrap_or(false), args.template) {
            (true, Some(_)) => return Err("give `template` or `no_template`, not both".into()),
            (true, None) => {
                formwork_ops::add_theme_variant(&store, &args.id, &args.lang, copy_from)
            }
            (false, template) => {
                let template = template.as_deref().map(absolute).transpose()?;
                formwork_ops::add_variant(
                    &store,
                    &args.id,
                    &args.lang,
                    copy_from,
                    template.as_deref(),
                )
                .map(|added| Output {
                    value: added.value.family,
                    warnings: added.warnings,
                })
            }
        }
        .map_err(message)?;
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
        description = "Give a variant of an installed profile a new Word template and report the fields found (a moved text:…#n gets its new occurrence), matched (a target the new template lacks, found at the same position, as in a translated template; moved_from is the old target, TPL-22), lost (they become disabled and keep their target, TPL-20) and new (suggested by the new template). `check` is the check of the new template (as check_template, TPL-14 and TPL-30 included). The previous template is kept until accept_template or restore_template (`check.pending`). With dry_run, only reports and checks."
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
        description = "Give a variant of an installed profile the Word template of another language of the profile (`from`), as replace_template does with that language's marked template (TPL-36): fields marked in the source are found by their tags, the others matched at the same position (TPL-22) or lost (TPL-20); the variant keeps its other settings and its marks take its labels, date formats and lists. Returns what replace_template returns + warnings, among them TPL-36 with how many fixed texts are still the same as in the source (edit them with edit_template_texts). Pending until accept_template or restore_template. With dry_run, only reports and checks."
    )]
    fn copy_template(
        &self,
        Parameters(args): Parameters<CopyTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let copied = formwork_ops::copy_template(
            &profile_store(),
            &args.id,
            &args.from,
            args.lang.as_deref(),
            args.dry_run.unwrap_or(false),
        )
        .map_err(message)?;
        Ok(reply(None, copied))
    }

    #[tool(
        description = "List the fixed texts of a variant's Word template: the cover, the table of contents title, the version table header, the headers and the footers, never the body. Returns `texts`, each with `id` (document:3, header1:0), `part` (cover, toc, version_table, header, footer), `text`, `original` (the same paragraph in the file the user gave) `style`, and `renames` when editing the text also renames a place of the profile (`version_table.header`, or `choice:<field key>`, TPL-35). In `text`, each field, mark, Word field, content control, checkbox or picture is a `{…}` token, such as {title} or {PAGE}."
    )]
    fn template_texts(
        &self,
        Parameters(args): Parameters<TemplateVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let texts = formwork_ops::template_texts(&profile_store(), &args.id, args.lang.as_deref())
            .map_err(message)?;
        Ok(reply(Some("texts"), plain(texts)))
    }

    #[tool(
        description = "Write new fixed texts into a variant's Word template, by the ids template_texts gives (TPL-31 to TPL-35). Each text keeps its `{…}` tokens in the same order; only the words between them change, in the look of the text they replace. An unknown id, a lost token or a text that would add a place to a field is a tool error naming the id, and nothing is saved. A changed version table header cell or checkbox label renames the place in the profile. Returns `changed` (the ids written), `texts` (all of them after the edit) and `profile` (the family) + warnings. With dry_run, only checks."
    )]
    fn edit_template_texts(
        &self,
        Parameters(args): Parameters<EditTemplateTextsArgs>,
    ) -> Result<CallToolResult, String> {
        let edits: Vec<formwork_ops::TextEdit> = args
            .texts
            .into_iter()
            .map(|(id, text)| formwork_ops::TextEdit { id, text })
            .collect();
        let edited = formwork_ops::edit_template_texts(
            &profile_store(),
            &args.id,
            args.lang.as_deref(),
            &edits,
            args.dry_run.unwrap_or(false),
        )
        .map_err(message)?;
        Ok(reply(None, edited))
    }

    #[tool(
        description = "Mark the fields of a variant of an installed profile in its Word template (TPL-28): each place a field fills gets an invisible content control tagged formwork:<key>, so the field is found by its tag in any language or version of the template. The variant keeps the template as it is as its original (`original_stored`) and never changes the user's file. Existing profiles are marked only by this tool, never by themselves. Returns `marked` (the field keys), `changed`, `original_stored` and `previews` (`kept`, `stale` or `none`: marks are invisible, so current previews stay current) + warnings (TPL-28 for places that cannot be marked). With dry_run, only reports."
    )]
    fn mark_template(
        &self,
        Parameters(args): Parameters<MarkTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let marked = formwork_ops::mark_template(
            &profile_store(),
            &args.id,
            args.lang.as_deref(),
            args.dry_run.unwrap_or(false),
        )
        .map_err(message)?;
        Ok(reply(None, marked))
    }

    #[tool(
        description = "Write the Word template of a variant of an installed profile to a file: version `marked` (default) is the copy the profile works with, with its marks; `original` is the file as the user gave it, which the profile keeps. A variant that lost its original (PRF-11) gives its template with the marks taken off, with a warning. An existing file is overwritten only with force."
    )]
    fn export_template(
        &self,
        Parameters(args): Parameters<ExportTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let version = match args.version.as_deref() {
            None | Some("marked") => formwork_ops::TemplateVersion::Marked,
            Some("original") => formwork_ops::TemplateVersion::Original,
            Some(other) => return Err(format!("version is `marked` or `original`, not {other}")),
        };
        let written = formwork_ops::export_template_as(
            &profile_store(),
            &args.id,
            args.lang.as_deref(),
            version,
            &absolute(&args.output)?,
            args.force.unwrap_or(false),
        )
        .map_err(message_without_on_existing)?;
        Ok(reply(None, written))
    }

    #[tool(
        description = "Check the Word template of a variant of an installed profile without Word or LibreOffice (TPL-23): the body start (TPL-21), the place of each field (TPL-20), a test conversion of a sample document with every field and the version table, read back and compared, the styles that proof in another language than the variant's (TPL-14; the variant option align_proofing, set with save_profile, aligns them) and the content controls bound with an XPath prefix their binding does not declare, which LibreOffice before 24.2 cannot open (TPL-30; Formwork leaves the binding as it is). Returns `problems` (warnings, each with `fix`: `field` with its key, or `body_start`, when one exists), `matched` (fields of a pending replace matched at the same position, TPL-22), `preview` (a preview can be rendered) and `pending` (the previous template is kept)."
    )]
    fn check_template(
        &self,
        Parameters(args): Parameters<TemplateVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let check = formwork_ops::check_template(&profile_store(), &args.id, args.lang.as_deref())
            .map_err(message)?;
        Ok(reply(None, plain(check)))
    }

    #[tool(
        description = "Keep the new template of a variant after replace_template: its previous template, fields and settings are deleted. Fails when no replace is pending."
    )]
    fn accept_template(
        &self,
        Parameters(args): Parameters<TemplateVariantArgs>,
    ) -> Result<CallToolResult, String> {
        formwork_ops::accept_template(&profile_store(), &args.id, args.lang.as_deref())
            .map_err(message)?;
        Ok(reply(None, plain(())))
    }

    #[tool(
        description = "Undo the pending replace_template of a variant: its previous template, fields and settings come back exactly. Returns the saved profile. Fails when no replace is pending."
    )]
    fn restore_template(
        &self,
        Parameters(args): Parameters<TemplateVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let restored =
            formwork_ops::restore_template(&profile_store(), &args.id, args.lang.as_deref())
                .map_err(message)?;
        Ok(reply(Some("profile"), restored))
    }

    #[tool(
        description = "Write the layout rules of a variant that its Word template can carry into the template (heading page breaks, keep with next, widow control, TOC depth, page numbers; the table width, split rows, cell padding and borders into its table style), through the replace_template path: the rules the template now follows leave the profile (`removed`); the others stay (`kept`, with a reason, LAY-09). Lists the styles whose proofing language differs from the variant's (`languages`); those named in align_language take it. With dry_run, only reports; with output, writes the fixed template there and installs nothing."
    )]
    fn bake_template(
        &self,
        Parameters(args): Parameters<BakeTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let request = formwork_ops::BakeRequest {
            lang: args.lang,
            dry_run: args.dry_run.unwrap_or(false),
            output: args.output.as_deref().map(absolute).transpose()?,
            force: args.force.unwrap_or(false),
            align_language: args.align_language.unwrap_or_default(),
            layout: None,
            page_numbers: None,
        };
        let baked = formwork_ops::bake_template(&profile_store(), &args.id, &request)
            .map_err(message_without_on_existing)?;
        Ok(reply(None, baked))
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
        description = "Install the profiles of a .formwork-profiles bundle or a .formwork-profile package. A profile whose id is installed follows its choice (replace, keep_both, skip); without one it is not imported. Returns each profile with installed_as and its outcome (added, replaced, kept_both, skipped, conflict). With dry_run, writes nothing: profiles lists the profiles of the file with their status (new or installed) and both modification dates, and planned gives what the import would do with the same choices (id, installed_as, outcome, custom_theme), as CLI profile import --dry-run."
    )]
    fn import_profiles(
        &self,
        Parameters(args): Parameters<ImportProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let file = absolute(&args.path)?;
        let choices = args
            .choices
            .unwrap_or_default()
            .into_iter()
            .map(|(id, choice)| (id, choice.into()))
            .collect();
        if args.dry_run.unwrap_or(false) {
            let entries = formwork_ops::read_bundle(&store, &file).map_err(message)?;
            let planned = formwork_ops::plan_import(&store, &file, &choices).map_err(message)?;
            let value = serde_json::json!({ "profiles": entries.value, "planned": planned.value });
            let warnings = [entries.warnings, planned.warnings].concat();
            return Ok(reply(None, Output { value, warnings }));
        }
        let imported = formwork_ops::import_profiles(&store, &file, &choices).map_err(message)?;
        Ok(reply(Some("profiles"), imported))
    }

    #[tool(
        description = "Detect the fields, version table and body start of a Word template, with one optional prop: field per standard document property no field targets yet (Title, Subject, Author, Keywords, Description, Category, Status, Company, Manager, Abstract, PublishDate, CompanyAddress, CompanyPhone, CompanyFax, CompanyEmail), the template's values as defaults. Warns TPL-14 when styles of the template proof in another language than its own (the variant option align_proofing aligns them) and TPL-30 for a content control bound with an XPath prefix its binding does not declare. Returns the proposed profile, and layout_report: what the template already does for each layout rule with that profile, as get_profile reports it (table_width and split_rows are hints from the profile's table style: Formwork writes its own tables, so setting them always applies)."
    )]
    fn inspect_template(
        &self,
        Parameters(args): Parameters<InspectTemplateArgs>,
    ) -> Result<CallToolResult, String> {
        let path = absolute(&args.path)?;
        let Output { value, warnings } =
            formwork_ops::inspect_template_file(&path).map_err(message)?;
        let value =
            serde_json::json!({ "profile": value.profile, "layout_report": value.layout_report });
        Ok(reply(None, Output { value, warnings }))
    }

    #[tool(
        description = "Install a profile from a Word template and a mapping, as a profile with one language variant; without a mapping, the inspect proposal is saved, and an installed profile with the same id is replaced only with force. Without a template, save an edited mapping over an installed profile, which keeps its templates: the settings of one variant (lang, else the default one), which may hold only the parts that change, such as typography, layout (the layout rules: tables, headings, widow_control, toc_levels, enabled), page_numbers (enabled, format, position), align_proofing (true: the styles in another proofing language take the document's, TPL-14), linked_properties (standard document properties such as Title or Company bound to the content controls of the fields that read the same key as their prop: field, so Word keeps them in sync; TPL-40 when a link cannot be made) or theme (the language's override: header, footer, notice, cover_note and closing, which replace the family's; words, an object of the theme words it changes; typography, its own rules for the theme outputs, null to follow the variant's again; and pdf; the override replaces the installed one but for its unknown keys, so to change one key, read the override with get_profile and send it back whole), or a whole profile with variants. A profile made from a template gets one optional prop: field per standard document property no field targets yet, the template's values as defaults. With a template, it warns as inspect_template does (TPL-14: styles in another proofing language, which align_proofing aligns; TPL-30). theme adds, changes or (null) removes the theme part; with no template, mapping or installed id, it creates a profile with that theme and no Word template. Returns the saved profile."
    )]
    fn save_profile(
        &self,
        Parameters(args): Parameters<SaveProfileArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let theme = args.theme.map(theme_edit).transpose()?;
        let Some(template) = args.template else {
            let saved = match (args.mapping, theme) {
                (None, None) => {
                    return Err(
                        "give `mapping` or `theme` to save over an installed profile".into(),
                    );
                }
                (None, Some(theme))
                    if matches!(store.load_family(&args.id), Err(Error::ProfileNotFound(_))) =>
                {
                    let info = FamilyInfo {
                        organization: args.organization,
                        kind: args.kind,
                        lang: args.lang,
                    };
                    let name = formwork_ops::profile_name(&args.id, args.name, &args.id);
                    let Some(look) = theme.into_theme(None) else {
                        return Err(message(Error::ProfileNotFound(args.id)));
                    };
                    let langs = info
                        .lang
                        .as_deref()
                        .map(formwork_ops::split_langs)
                        .unwrap_or_default();
                    let created = formwork_ops::new_theme_profile(
                        &store, &args.id, &name, look, &info, &langs, false,
                    );
                    created.map_err(message)?
                }
                (mapping, theme) => {
                    let mapping = mapping
                        .map(|mapping| edited_mapping(&store, mapping, &args.id, args.name))
                        .transpose()?;
                    let lang = args.lang.as_deref();
                    formwork_ops::edit_profile(&store, &args.id, mapping, lang, theme)
                        .map_err(message)?
                }
            };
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
                mapped_profile(mapping, args.id.clone(), name)?,
                &info,
                force,
            )
            .map_err(message)?,
        };
        // A new Word profile takes any theme: this second save cannot fail on it.
        let saved = match theme {
            Some(theme) => {
                let themed = formwork_ops::edit_profile(&store, &args.id, None, None, Some(theme))
                    .map_err(message)?;
                Output {
                    value: themed.value,
                    warnings: [saved.warnings, themed.warnings].concat(),
                }
            }
            None => saved,
        };
        Ok(reply(Some("profile"), saved))
    }

    #[tool(
        description = "Delete every installed profile in one call, as `formwork profile remove --all --yes`; the built-in default stays. Needs confirm: true, otherwise nothing is deleted. Returns the ids removed."
    )]
    fn remove_all_profiles(
        &self,
        Parameters(args): Parameters<RemoveAllProfilesArgs>,
    ) -> Result<CallToolResult, String> {
        if !args.confirm {
            return Err("nothing was deleted: give `confirm: true` to delete every profile".into());
        }
        let store = profile_store();
        let removed = formwork_ops::remove_all_profiles(&store).map_err(message)?;
        formwork_ops::prune_stale_previews(&store, &formwork_ops::formwork_home())
            .map_err(message)?;
        Ok(reply(Some("removed"), plain(removed)))
    }

    #[tool(
        description = "Set the name, organization, kind or output_name (the output file name pattern) of an installed profile, as `formwork profile set`; the rest of the profile stays as it is. A value that is given replaces the profile's; an empty organization, kind or output_name clears it, an empty name becomes the id. An output_name with a { without its } or an empty {} is refused (PRF-02). Returns the saved profile."
    )]
    fn set_profile(
        &self,
        Parameters(args): Parameters<SetProfileArgs>,
    ) -> Result<CallToolResult, String> {
        if [
            &args.name,
            &args.organization,
            &args.kind,
            &args.output_name,
        ]
        .iter()
        .all(|value| value.is_none())
        {
            return Err(
                "give at least one of `name`, `organization`, `kind` and `output_name`".into(),
            );
        }
        let edit = formwork_ops::ProfileInfoEdit {
            name: args.name,
            organization: args.organization,
            kind: args.kind,
            output_name: args.output_name,
        };
        let saved =
            formwork_ops::set_profile_info(&profile_store(), &args.id, &edit).map_err(message)?;
        Ok(reply(Some("profile"), saved))
    }

    #[tool(
        description = "Make a language variant the default of an installed profile, the one used when no language is asked for, as `formwork profile variant default`. An unknown language is an error. Returns the saved profile."
    )]
    fn set_default_language(
        &self,
        Parameters(args): Parameters<SetDefaultLanguageArgs>,
    ) -> Result<CallToolResult, String> {
        let saved = formwork_ops::set_default_lang(&profile_store(), &args.id, &args.lang)
            .map_err(message)?;
        Ok(reply(Some("profile"), saved))
    }

    #[tool(
        description = "Read, change or reset the profile folder, as `formwork profile dir`. Without arguments, returns dir, the folder in use. With set (an absolute path), uses that folder from now on, as it is; it is created when missing, and the profiles of the current folder stay where they are. With reset: true, goes back to the default folder. With copy (or move, which deletes the originals once each copy is checked), the profiles of the current folder go to the new one first; an id both folders hold changes nothing and is returned in conflicts unless choices gives each id replace (the current profile wins) or keep (the new folder's stays), as import_profiles does, or on_conflict does for every id left. Returns dir, copied and conflicts."
    )]
    fn profile_folder(
        &self,
        Parameters(args): Parameters<ProfileFolderArgs>,
    ) -> Result<CallToolResult, String> {
        let mut warnings = Vec::new();
        let reset = args.reset.unwrap_or(false);
        let folder = args.set.as_deref().map(absolute).transpose()?;
        if folder.is_some() && reset {
            return Err("give `set` or `reset`, not both".into());
        }
        let mode = match (args.copy.unwrap_or(false), args.r#move.unwrap_or(false)) {
            (true, true) => return Err("give `copy` or `move`, not both".into()),
            (true, false) => formwork_ops::FolderMode::Copy,
            (false, true) => formwork_ops::FolderMode::Move,
            (false, false) => formwork_ops::FolderMode::UseAsIs,
        };
        let choosing = args.on_conflict.is_some() || args.choices.is_some();
        if (mode != formwork_ops::FolderMode::UseAsIs || choosing) && folder.is_none() && !reset {
            return Err("`copy`, `move`, `choices` and `on_conflict` need `set` or `reset`".into());
        }
        if choosing && mode == formwork_ops::FolderMode::UseAsIs {
            return Err("`choices` and `on_conflict` need `copy` or `move`".into());
        }
        let default = args
            .on_conflict
            .map_or(formwork_ops::OnConflict::Ask, Into::into);
        let choices = args
            .choices
            .unwrap_or_default()
            .into_iter()
            .map(|(id, choice)| (id, choice.into()))
            .collect();
        let mut copied = Vec::new();
        let mut conflicts = Vec::new();
        if folder.is_some() || reset {
            let store = profile_store();
            let changed = formwork_ops::change_profiles_dir(
                &formwork_ops::formwork_home(),
                &store,
                folder.as_deref(),
                mode,
                &choices,
                default,
            )
            .map_err(message)?;
            match changed.value {
                formwork_ops::FolderChange::Changed { copied: ids, .. } => copied = ids,
                formwork_ops::FolderChange::Conflicts { ids } => conflicts = ids,
            }
            warnings = changed.warnings;
        }
        let dir = profile_store().dir().map_err(message)?;
        let value = serde_json::json!({ "dir": dir, "copied": copied, "conflicts": conflicts });
        Ok(reply(None, Output { value, warnings }))
    }

    #[tool(
        description = "List the paragraph, character and table styles of a variant's Word template, as the profile's styles mapping can name them (TPL-15): id (w:styleId), name (the name Word shows), kind (paragraph, character or table) and built_in (false for a style the template's author made). A language without a Word template is an error (PRF-08)."
    )]
    fn template_styles(
        &self,
        Parameters(args): Parameters<TemplateVariantArgs>,
    ) -> Result<CallToolResult, String> {
        let styles =
            formwork_ops::template_styles(&profile_store(), &args.id, args.lang.as_deref())
                .map_err(message)?;
        Ok(reply(Some("styles"), plain(styles)))
    }

    #[tool(
        description = "Write the theme of an installed profile to a folder, to edit it, as `formwork profile theme export`: theme.yaml, the profile's theme/ files, commented starters theme/custom.typ and theme/custom.css when it has none, and texts/<lang>.yaml for each language (texts and words). save_profile with theme set to the path of theme.yaml reads it back. A profile without a theme is an error; an existing file is overwritten only with force. Returns the files written."
    )]
    fn export_theme(
        &self,
        Parameters(args): Parameters<ExportThemeArgs>,
    ) -> Result<CallToolResult, String> {
        let files = formwork_ops::export_theme(
            &profile_store(),
            &args.id,
            &absolute(&args.output)?,
            args.force.unwrap_or(false),
        )
        .map_err(message_without_on_existing)?;
        Ok(reply(Some("files"), plain(files)))
    }

    #[tool(
        description = "List the built-in themes a profile's theme starts from, as `formwork theme list`: id, name and what each is for."
    )]
    fn list_themes(
        &self,
        Parameters(_): Parameters<ListThemesArgs>,
    ) -> Result<CallToolResult, String> {
        Ok(reply(Some("themes"), plain(formwork_ops::list_themes())))
    }

    #[tool(
        description = "List the 26 words a theme writes on its own (Contents, Version, Table of figures…), each with its text and source (built-in, profile or english, for a language without built-in words), as `formwork theme words`. lang is the document's language; profile takes the words that installed profile sets for it."
    )]
    fn theme_words(
        &self,
        Parameters(args): Parameters<ThemeWordsArgs>,
    ) -> Result<CallToolResult, String> {
        let family = args
            .profile
            .map(|id| profile_store().load(&id).map(|package| package.family))
            .transpose()
            .map_err(message)?;
        let words = formwork_ops::theme_words(family.as_ref(), args.lang.as_deref());
        Ok(reply(Some("words"), plain(words)))
    }

    #[tool(
        description = "Delete an installed profile. Removing default brings back the built-in one; the built-in profile itself cannot be removed."
    )]
    fn remove_profile(
        &self,
        Parameters(args): Parameters<RemoveProfileArgs>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        formwork_ops::remove_profile(&store, &args.id).map_err(message)?;
        formwork_ops::prune_stale_previews(&store, &formwork_ops::formwork_home())
            .map_err(message)?;
        Ok(reply(Some("removed"), plain(args.id)))
    }

    #[tool(
        description = "Render the preview images of a profile variant: a sample document made from the variant, exported to PDF through Word or LibreOffice, whose first pages become PNG images stored in the profile. Takes several seconds; Word may open. Returns lang (the variant), pages (of the sample), engine, date, files (absolute paths of the PNG images, first pages in order) and the warnings. With part theme, the theme's pages instead, rendered at once without Word or LibreOffice and kept in the cache, not in the profile (engine theme). With output (an absolute folder), also writes the images there as <id>-<lang>-<n>.png (<id>-<lang>-theme-<n>.png for the theme), nothing being rendered when one exists, unless force; files then lists these copies."
    )]
    fn render_profile_preview(
        &self,
        Parameters(args): Parameters<RenderProfilePreviewArgs>,
        Extension(cancel): Extension<Cancel>,
    ) -> Result<CallToolResult, String> {
        let store = profile_store();
        let folder = args.output.as_deref().map(absolute).transpose()?;
        let force = args.force.unwrap_or(false);
        if folder.is_none() && force {
            return Err("`force` needs `output`".into());
        }
        if let Some(PartName::Theme) = args.part {
            if args.pdf_engine.is_some() {
                return Err("give `pdf_engine` or `part: theme`, not both".into());
            }
            let helper = crate::diagrams::helper();
            let mut rendered = formwork_ops::render_theme_pages(
                &store,
                &formwork_ops::formwork_home(),
                &args.id,
                args.lang.as_deref(),
                helper.as_deref(),
                formwork_ops::PREVIEW_PAGES,
                &cancel,
            )
            .map_err(message)?;
            if let Some(folder) = folder {
                rendered.value.files =
                    formwork_ops::export_theme_previews(&rendered.value, &args.id, &folder, force)
                        .map_err(message_without_on_existing)?;
            }
            return Ok(reply(None, rendered));
        }
        // Nothing is rendered when the images cannot be written (SPEC §12).
        if let Some(folder) = &folder {
            formwork_ops::check_preview_outputs(
                &store,
                &args.id,
                args.lang.as_deref(),
                folder,
                force,
            )
            .map_err(message_without_on_existing)?;
        }
        let engine = args.pdf_engine.map(PdfEngine::from);
        let mut rendered = formwork_ops::render_preview(
            &store,
            &formwork_ops::formwork_home(),
            &args.id,
            args.lang.as_deref(),
            engine,
        )
        .map_err(message)?;
        if let Some(folder) = folder {
            rendered.value.files =
                formwork_ops::export_previews(&rendered.value, &args.id, &folder, force)
                    .map_err(message_without_on_existing)?;
        }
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

    /// Runs the tool on the blocking pool, at most [`MAX_TOOL_JOBS`] at once, as an active
    /// job of [`formwork_ops::memory`], so that the protocol thread stays free. The tool
    /// reads the call's [`Cancel`] through `Extension<Cancel>`. A `notifications/cancelled`
    /// cancels it and ends the call at once, with an error that MCP lets the server drop;
    /// the work under way still ends on its own thread, so that what it writes follows the
    /// conversion's own cancellation rules: a PDF export stops its engine at once (§11).
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        mut context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let cancel = Cancel::default();
        context.extensions.insert(cancel.clone());
        let cancelled = context.ct.clone();
        let server = self.clone();
        let runtime = Handle::current();
        let job = async move {
            let permit = TOOL_JOBS.acquire().await.expect("never closed");
            let work = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let _job = formwork_ops::memory::track_job(false);
                let call = ToolCallContext::new(&server, request, context);
                // The tools are plain functions: the router's future ends at its first poll.
                runtime.block_on(Self::tool_router().call(call))
            });
            match work.await {
                Ok(response) => response,
                Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
                // Only a runtime that shuts down drops a blocking task before it runs.
                Err(error) => Err(ErrorData::internal_error(error.to_string(), None)),
            }
        };
        match cancelled.run_until_cancelled(job).await {
            Some(response) => response,
            None => {
                cancel.cancel();
                Err(ErrorData::internal_error(
                    "the tool call was cancelled",
                    None,
                ))
            }
        }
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

/// The 26 theme words of each language of `family` with their text and source, by language.
fn theme_words(family: &formwork_ops::ProfileFamily) -> Value {
    family
        .variants
        .keys()
        .map(|lang| {
            let words = formwork_ops::theme_words(Some(family), Some(lang))
                .into_iter()
                .map(|row| {
                    let shown = serde_json::json!({ "text": row.text, "source": row.source });
                    (row.key.to_owned(), shown)
                })
                .collect();
            (lang.clone(), Value::Object(words))
        })
        .collect()
}

/// Whether the theme outputs of each language follow the variant's typography, by language.
fn typography_linked(family: &formwork_ops::ProfileFamily) -> Value {
    family
        .variants
        .iter()
        .map(|(lang, variant)| {
            let linked = variant
                .theme
                .as_ref()
                .is_none_or(|own| own.typography.is_none());
            (lang.clone(), Value::Bool(linked))
        })
        .collect()
}

/// Reads the `theme` argument of `save_profile`: a string is a built-in theme id, or the
/// absolute path of a theme YAML file whose files are read from beside it (a string with a
/// path separator or a `.yaml` / `.yml` ending); an object is a theme record, and `null`
/// removes the theme part.
fn theme_edit(value: Value) -> Result<ThemeEdit, String> {
    let set = |look: ThemeLook| ThemeEdit::Set {
        base: None,
        look: Some(Box::new(look)),
    };
    match value {
        Value::Null => Ok(ThemeEdit::Remove),
        Value::String(text) if is_file_path(&text) => read_theme_file(&text).map(set),
        Value::String(id) => Ok(ThemeEdit::Set {
            base: Some(id.parse().map_err(message)?),
            look: None,
        }),
        Value::Object(_) => formwork_ops::theme_from_yaml(&value.to_string())
            .map(|theme| set(theme.into()))
            .map_err(|e| format!("invalid theme: {}", message(e))),
        _ => Err(
            "`theme` must be a built-in theme id, the path of a theme YAML file, a theme record or null"
                .into(),
        ),
    }
}

/// Whether a `theme` string names a file rather than a built-in theme.
fn is_file_path(text: &str) -> bool {
    text.contains(['/', '\\']) || text.ends_with(".yaml") || text.ends_with(".yml")
}

/// The theme record of the theme YAML file at `path`, absolute and ending in `.yaml` or
/// `.yml`, with the files it names. A file that is no theme record is an error that says
/// where, without the file's text: a tool result goes to the model.
fn read_theme_file(path: &str) -> Result<ThemeLook, String> {
    let file = absolute(path)?;
    if !(path.ends_with(".yaml") || path.ends_with(".yml")) {
        return Err(format!("{path}: a theme file ends in .yaml or .yml"));
    }
    formwork_ops::read_theme(&file).map_err(|error| match error {
        Error::Profile(text) => {
            let place = text
                .split_once("line ")
                .and_then(|(_, rest)| rest.split(':').next())
                .map(|place| format!(" (line {place})"))
                .unwrap_or_default();
            format!("{path} is not a theme record{place}")
        }
        other => message(other),
    })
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
            (None, None) => store.load_family(id).map_err(message)?.name,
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

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::AtomicUsize;
    use std::time::Instant;

    static RELEASES: AtomicUsize = AtomicUsize::new(0);

    fn count_release() {
        RELEASES.fetch_add(1, Ordering::SeqCst);
    }

    /// Two idle spells in a row release once, after the grace of the last one: the first
    /// countdown, outdated, does nothing.
    #[test]
    fn only_the_last_idle_spell_releases() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let handle = Handle::current();
            let grace = Duration::from_millis(30);
            count_down(&handle, grace, count_release);
            count_down(&handle, grace, count_release);
            let deadline = Instant::now() + Duration::from_secs(30);
            while RELEASES.load(Ordering::SeqCst) == 0 {
                assert!(Instant::now() < deadline, "no release");
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        assert_eq!(RELEASES.load(Ordering::SeqCst), 1);
    }
}

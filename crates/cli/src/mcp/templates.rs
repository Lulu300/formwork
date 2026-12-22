//! Tools on the Word template of a profile variant, or on a template file.

use std::collections::BTreeMap;

use formwork_ops::{Output, profile_store};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::Formwork;
use crate::mcp::results::{absolute, message, message_without_on_existing, plain, reply};

/// Arguments of `inspect_template`.
#[derive(Deserialize, JsonSchema)]
struct InspectTemplateArgs {
    /// Absolute path of the Word template (.docx or .dotx).
    path: String,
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

#[tool_router(router = templates_tools, vis = "pub(super)")]
impl Formwork {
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
}

//! Tools on the installed profiles and their language variants.

use formwork_ops::{
    Cancel, Error, FamilyInfo, Mapping, Output, Part, PdfEngine, Profile, ProfileFilter,
    ProfileStore, profile_store,
};
use rmcp::handler::server::common::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::mcp::Formwork;
use crate::mcp::documents::EngineName;
use crate::mcp::results::{absolute, message, message_without_on_existing, plain, reply};
use crate::mcp::themes::theme_edit;

/// A part of a profile: its Word templates, or its theme.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(super) enum PartName {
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

#[tool_router(router = profiles_tools, vis = "pub(super)")]
impl Formwork {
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

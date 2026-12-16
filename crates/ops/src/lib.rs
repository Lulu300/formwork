//! File-level operations shared by the CLI, the MCP server and the desktop app:
//! pick a profile and its variant, read the input, name and write the outputs (SPEC §2,
//! §12).
//!
//! The engine crates work on bytes and strings. This crate is the only one that
//! touches files, so the three front ends behave the same way.
//!
//! Public library API: `formwork-core`, `formwork-docx`, `formwork-ops` and `formwork-pdf`
//! are the crates a library calls. Changes to them are listed under "Library API" in
//! `CHANGELOG.md`.

mod bundles;
mod convert;
pub mod diagram;
mod document;
mod files;
mod helper;
pub use helper::Cancel;
mod marking;
pub mod memory;
mod naming;
mod previews;
mod profiles;
mod starter;
mod summary;
mod template_check;
mod templates;
pub mod theme_pdf;
mod themes;
mod typography;
mod variants;
pub mod web_page;

/// The hidden CLI helper that runs the app's conversions and preview renders, so that the
/// long-lived app process never loads the conversion engines (V4.13 point 6): the CLI
/// serves it and the app calls it. One JSON request on stdin; on stdout a header line
/// (the protocol, the Formwork version, and why the helper read no job if so), then one
/// answer line: the result with its warnings, or the error as kind, subject and catalog
/// text. The CLI (`crates/cli/src/main.rs`) documents the request and the answer.
pub mod app_job {
    /// The hidden CLI subcommand.
    pub const HELPER_COMMAND: &str = "app-job";

    /// The version of the helper's protocol.
    pub const PROTOCOL: u32 = 1;
}

use serde::{Deserialize, Serialize};

pub use bundles::{
    BUNDLE_EXTENSION, BundleEntry, BundleStatus, ImportChoice, ImportOutcome, ImportedProfile,
    export_profiles, import_profiles, plan_import, read_bundle,
};
pub use convert::{
    ConvertRequest, Converted, DocumentChoice, OnExisting, PdfError, convert, document_choice,
    document_profile, export_pdf, output_paths, warn_unused_pdf_engine,
};
pub use document::{
    BumpRequest, DocumentEdit, Form, FormField, bump_version, check_file, check_markdown,
    edit_document, form,
};
pub use files::format_of;
pub use formwork_core::family::{Mapping, theme_from_yaml};
pub use formwork_core::family::{PREVIEW_PAGES, PreviewRecord, Previews};
pub use formwork_core::front_matter::{HistoryEntry, format_date};
pub use formwork_core::home::{HOME_VARIABLE, formwork_home};
pub use formwork_core::layout::{
    LayoutReport, OutsideBody, RuleReport, RuleSource, TableWidth, TemplateState,
};
pub use formwork_core::message::{self, Language};
pub use formwork_core::profile::{DEFAULT_PROFILE_ID, PdfEngine, ProfileStore};
pub use formwork_core::slug::slug;
pub use formwork_core::template_text::{TemplateText, TextEdit, TextPart};
pub use formwork_core::theme::{BUILT_IN_THEMES, BuiltInTheme, Part, Parts, Theme, ThemeId};
pub use formwork_core::typography::Typography;
pub use formwork_core::warning::Location;
pub use formwork_core::{
    Error, FamilyPackage, Output, Profile, ProfileFamily, ProfilePackage, Warning,
};
pub use formwork_docx::theme::words::WordRow;
pub use formwork_docx::{
    BakeChange, BakeReport, KeptReason, KeptRule, LayoutKey, LinkBlock, Place, PlaceKind,
    PlacePart, PropertyLink, StyleLanguage, StyleProperty, release_caches,
};
pub use marking::{
    MarkReport, PreviewsAfterMark, TemplateVersion, export_template_as, mark_template,
};
pub use naming::output_name_preview;
pub use previews::{
    CurrentPreview, PREVIEW_WIDTH, Preview, check_preview_outputs, current_previews,
    export_previews, export_theme_previews, preview_files, prune_stale_previews, render_preview,
    render_theme_page, render_theme_page_cached, render_theme_pages, render_theme_preview,
};
pub use profiles::{
    FamilyInfo, FolderChange, FolderMode, OnConflict, ProfileFilter, ProfileInfoEdit,
    change_profiles_dir, edit_profile, export_profile, export_template, inspect_template,
    list_profiles, new_profile, profile_name, read_mapping, remove_all_profiles, remove_profile,
    save_blank_profile, save_mapping, save_profile, set_profile_info, set_profiles_dir,
    template_language,
};
pub use starter::{document_starter, new_document, write_starter};
pub use summary::{
    DetectedLanguage, DocumentSummary, LanguageSource, detect_language, document_summary,
};
pub use template_check::{
    CheckFix, CheckProblem, TemplateCheck, accept_template, check_template, pending_templates,
    repair_template, restore_template,
};
pub use templates::{
    BakeOutcome, BakeRequest, EditedTexts, InspectedTemplate, LinkQuery, ProfilePlace, Replaced,
    ReplacedField, StyleKind, TemplateReport, TemplateStyle, bake_template, copy_template,
    edit_template_texts, inspect_template_file, package_suggestions, places_used_by, profile_links,
    profile_places, profile_suggestions, replace_template, suggested_fields, template_file_layout,
    template_layout, template_links, template_places, template_styles, template_texts,
    variant_layout,
};
pub use themes::{
    ListedTheme, ProfileSummary, THEME_RECORD, ThemeEdit, ThemeLook, ThemeSlot, add_theme_variant,
    export_theme, list_themes, new_theme_profile, profile_summaries, read_theme, remove_theme,
    set_theme, set_theme_file, set_typography_link, split_langs, theme_words,
};
pub use typography::{typeset_sample, typography_defaults};
pub use variants::{AddedVariant, add_variant, remove_variant, set_default_lang};

/// A document format Formwork converts to or from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Word document (`.docx`).
    Docx,
    /// Markdown (`.md`).
    Md,
    /// PDF, exported from a Word document, or made from a theme (SPEC §11). Only an
    /// output format.
    Pdf,
    /// Web page (`.html`), made from a theme (V4-D12). Only an output format, from
    /// Markdown.
    Html,
}

/// The user's profile store: the profile folder of the Formwork folder
/// ([`formwork_home`]), `profiles/` unless its `config.json` names another one, for
/// example `~/Library/Application Support/Formwork/profiles` on macOS. The folder is
/// looked up at each use, so [`set_profiles_dir`] takes effect at once.
pub fn profile_store() -> ProfileStore {
    ProfileStore::in_home(formwork_home())
}

/// Gives the PDF engines the font watch of the Formwork folder's `config.json` (PDF-16).
/// The CLI and the MCP server call it once at start; the app has its own settings screen.
pub fn apply_font_watch() {
    let (enabled, folders) = formwork_core::home::font_watch(&formwork_home());
    formwork_pdf::set_font_watch(enabled, folders);
}

/// Picks the profile of a Markdown document: the caller's choice, else the front matter
/// `profile`, else [`DEFAULT_PROFILE_ID`].
fn chosen_profile<'a>(explicit: Option<&'a str>, front_matter: Option<&'a str>) -> &'a str {
    explicit.or(front_matter).unwrap_or(DEFAULT_PROFILE_ID)
}

/// Picks the variant to convert with: the caller's language `explicit`, else the
/// document's (front matter `lang`, or the variant recorded in a DOCX), else the family's
/// default. `pick` loads the variant for the language asked, with the number of variants of
/// its family. A family with one variant has no choice to make, so the document's language
/// is not one and its PRF-03 fallback is not reported; with several, a language the family
/// lacks gives the default variant and a PRF-03 warning.
fn choose_variant<T>(
    explicit: Option<&str>,
    document: Option<&str>,
    pick: impl FnOnce(Option<&str>) -> Result<(Output<T>, usize), Error>,
) -> Result<Output<T>, Error> {
    let (mut chosen, variants) = pick(explicit.or(document))?;
    if explicit.is_none() && variants <= 1 {
        chosen.warnings.clear();
    }
    Ok(chosen)
}

/// The variant of `package` to convert with, as [`choose_variant`] picks it.
fn chosen_variant(
    package: &FamilyPackage,
    explicit: Option<&str>,
    document: Option<&str>,
) -> Result<Output<ProfilePackage>, Error> {
    choose_variant(explicit, document, |lang| {
        Ok((package.resolve(lang)?, package.family.variants.len()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `choose_variant` asks `pick` for, and the warnings it keeps (PRF-03), for a
    /// family of `variants` that always warns.
    fn choose(
        explicit: Option<&str>,
        document: Option<&str>,
        variants: usize,
    ) -> (Option<String>, usize) {
        let mut asked = None;
        let chosen = choose_variant(explicit, document, |lang| {
            asked = lang.map(str::to_owned);
            Ok((
                Output {
                    value: (),
                    warnings: vec![Warning::new(formwork_core::message::prf_03_missing_lang(
                        "p", "a", "b",
                    ))],
                },
                variants,
            ))
        })
        .unwrap();
        (asked, chosen.warnings.len())
    }

    #[test]
    fn the_variant_is_the_callers_language_else_the_documents() {
        assert_eq!(choose(Some("fr"), Some("en"), 2), (Some("fr".into()), 1));
        assert_eq!(choose(None, Some("en"), 2), (Some("en".into()), 1));
        assert_eq!(choose(None, None, 2), (None, 1));
    }

    #[test]
    fn a_family_of_one_variant_keeps_a_fallback_only_for_the_callers_language() {
        assert_eq!(choose(None, Some("en"), 1).1, 0);
        assert_eq!(choose(Some("fr"), Some("en"), 1).1, 1);
    }
}

//! Tools on themes, and the `theme` argument of `save_profile`.

use formwork_ops::{Error, ThemeEdit, ThemeLook, profile_store};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::mcp::Formwork;
use crate::mcp::results::{absolute, message, message_without_on_existing, plain, reply};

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

#[tool_router(router = themes_tools, vis = "pub(super)")]
impl Formwork {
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
}

/// Reads the `theme` argument of `save_profile`: a string is a built-in theme id, or the
/// absolute path of a theme YAML file whose files are read from beside it (a string with a
/// path separator or a `.yaml` / `.yml` ending); an object is a theme record, and `null`
/// removes the theme part.
pub(super) fn theme_edit(value: Value) -> Result<ThemeEdit, String> {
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

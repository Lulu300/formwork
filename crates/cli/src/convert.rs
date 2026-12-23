//! `formwork convert`: its arguments and the conversion request they make. The MCP server shares
//! the rule for a field value given several times (TPL-41).

use std::path::PathBuf;

use clap::{Args, ValueEnum};
use formwork_ops::{
    ConvertRequest, Error, Format, OnExisting, PdfEngine, ProfileStore, ThemeId, message,
};
use indexmap::IndexMap;

use crate::diagrams;

#[derive(Args)]
pub(crate) struct ConvertArgs {
    /// Input file: .md gives DOCX, PDF or a web page, .docx gives Markdown or PDF.
    file: PathBuf,
    /// Output file. It names the document when one is asked for, else the PDF, else the web
    /// page; the other outputs take its name. Without --to, its extension (.docx, .md,
    /// .markdown, .pdf, .html or .htm) chooses the format. The extension must match the
    /// file it names; only a DOCX or Markdown written alone may have none or an unknown one,
    /// and a DOCX never .docm.
    /// Default: next to the input, named by the profile.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Output formats, comma separated: docx, md, pdf, html (a web page, from a theme).
    /// Default: the format --output names by its extension; else md for a Word file, and
    /// for Markdown docx, or pdf for a language without a Word template.
    #[arg(long, value_enum, value_delimiter = ',')]
    to: Vec<To>,
    /// PDF engine; theme makes the PDF from the theme. Default: the document's choice
    /// (`formwork: pdf: theme`, else its `pdf_engine`), else the language's theme default,
    /// else the profile's, else auto.
    #[arg(long, value_enum)]
    pdf_engine: Option<Engine>,
    /// Profile id. Default: the document's profile, else `default`.
    #[arg(long, conflicts_with = "theme")]
    profile: Option<String>,
    /// Convert with this built-in theme instead of a profile, with the field values of the
    /// front matter: paper, article, report, memo, spec, docs or handout.
    #[arg(long, value_parser = theme_id)]
    theme: Option<ThemeId>,
    /// Language of the profile variant, e.g. fr or fr-FR. Default: the document's
    /// language, else the profile's default language.
    #[arg(long)]
    lang: Option<String>,
    /// Field value that wins over the front matter. Repeat it for a field with several
    /// values, once per value.
    #[arg(long = "set", value_name = "KEY=VALUE", value_parser = key_value)]
    values: Vec<(String, String)>,
    /// Convert even when required fields are empty.
    #[arg(long)]
    allow_missing: bool,
    /// Overwrite existing output files; the same as --on-existing replace.
    #[arg(long, conflicts_with = "on_existing")]
    force: bool,
    /// What to do when an output file exists: fail (default), replace, or keep-both,
    /// which adds the first free _2, _3… to every output.
    #[arg(long, value_enum)]
    on_existing: Option<Existing>,
    /// Write the --set values into the Markdown front matter.
    #[arg(long)]
    write_back: bool,
    /// Typography rules of the profile variant: off skips them all for this conversion.
    #[arg(long, value_enum, default_value = "on")]
    typography: Switch,
    /// Layout rules of the profile variant: off skips them all for this conversion, table
    /// width included, so tables span the page as in Formwork 3.
    #[arg(long, value_enum, default_value = "on")]
    layout: Switch,
    /// Formulas for this conversion: on reads `$…$` and math blocks as equations, off
    /// keeps `$` as text. Default: the document's `formwork: math`, else the profile's,
    /// else on. The DOCX records it, so converting it back shows that `formwork:` key.
    #[arg(long, value_enum)]
    math: Option<Switch>,
    /// Mermaid diagrams for this conversion: on draws ```mermaid fences as pictures, off
    /// keeps them as code blocks. Default: the document's `formwork: mermaid`, else the
    /// profile's, else on. The DOCX records it like --math.
    #[arg(long, value_enum)]
    mermaid: Option<Switch>,
}

impl ConvertArgs {
    /// The ops request. A `--set` key given more than once must name a field with several
    /// values (TPL-41).
    pub(crate) fn request(self, store: &ProfileStore) -> Result<ConvertRequest, Error> {
        let mut request = ConvertRequest {
            input: self.file,
            output: self.output,
            output_dir: None,
            to: self
                .to
                .into_iter()
                .map(|to| match to {
                    To::Docx => Format::Docx,
                    To::Md => Format::Md,
                    To::Pdf => Format::Pdf,
                    To::Html => Format::Html,
                })
                .collect(),
            profile: self.profile,
            theme: self.theme,
            lang: self.lang,
            pdf_engine: self.pdf_engine.map(PdfEngine::from),
            values: IndexMap::new(),
            allow_missing: self.allow_missing,
            on_existing: match self.on_existing {
                None | Some(Existing::Fail) => OnExisting::Fail,
                Some(Existing::Replace) => OnExisting::Replace,
                Some(Existing::KeepBoth) => OnExisting::KeepBoth,
            },
            force: self.force,
            write_back: self.write_back,
            skip_typography: self.typography == Switch::Off,
            skip_layout: self.layout == Switch::Off,
            math: self.math.map(|math| math == Switch::On),
            mermaid: self.mermaid.map(|mermaid| mermaid == Switch::On),
            diagram_cli: diagrams::helper(),
            cancel: Default::default(),
        };
        set_values(store, &mut request, self.values)?;
        Ok(request)
    }
}

/// `--on-existing` values.
#[derive(Clone, Copy, ValueEnum)]
enum Existing {
    Fail,
    Replace,
    KeepBoth,
}

/// `--to` values.
#[derive(Clone, Copy, ValueEnum)]
enum To {
    Docx,
    Md,
    Pdf,
    Html,
}

/// `--typography`, `--layout`, `--math` and `--mermaid` values.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Switch {
    On,
    Off,
}

/// `--pdf-engine` values.
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Engine {
    Auto,
    Word,
    Libreoffice,
    Onlyoffice,
    Theme,
}

impl From<Engine> for PdfEngine {
    fn from(engine: Engine) -> PdfEngine {
        match engine {
            Engine::Auto => PdfEngine::Auto,
            Engine::Word => PdfEngine::Word,
            Engine::Libreoffice => PdfEngine::Libreoffice,
            Engine::Onlyoffice => PdfEngine::Onlyoffice,
            Engine::Theme => PdfEngine::Theme,
        }
    }
}

/// Parses a built-in theme id.
pub(crate) fn theme_id(id: &str) -> Result<ThemeId, String> {
    id.parse().map_err(|e: Error| e.to_string())
}

/// The keys of the fields that take several values when `request` converts, as the form
/// lists them (never on a key holding one value, such as `date`). Looked up only when a
/// key of `pairs` is given more than once; a built-in theme and a Word file have none.
fn several_values(
    store: &ProfileStore,
    request: &ConvertRequest,
    pairs: &[(String, String)],
) -> Result<Vec<String>, Error> {
    let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
    let repeated = (1..keys.len()).any(|i| keys[..i].contains(&keys[i]));
    if !repeated
        || request.theme.is_some()
        || formwork_ops::format_of(&request.input)? != Format::Md
        || formwork_ops::document_choice(&request.input)?
            .theme
            .is_some()
    {
        return Ok(Vec::new());
    }
    let form = formwork_ops::form(
        store,
        &request.input,
        request.profile.as_deref(),
        request.lang.as_deref(),
    )?;
    Ok(form
        .fields
        .into_iter()
        .filter(|field| field.multiple)
        .map(|field| field.key)
        .collect())
}

/// Sets the explicit values of `request` from `pairs`, as [`explicit_values`] gathers
/// them: a key given more than once must name a field with several values (TPL-41).
pub(crate) fn set_values(
    store: &ProfileStore,
    request: &mut ConvertRequest,
    pairs: Vec<(String, String)>,
) -> Result<(), Error> {
    let several = several_values(store, request, &pairs)?;
    request.values = explicit_values(pairs, &several)?;
    Ok(())
}

/// The `--set` values by key, in order. A key of `several` given more than once holds one
/// value per line, as a field with several values takes them; any other key given more
/// than once is refused, as a key holding one value refuses several (TPL-41).
fn explicit_values(
    pairs: Vec<(String, String)>,
    several: &[String],
) -> Result<IndexMap<String, String>, Error> {
    let mut values: IndexMap<String, String> = IndexMap::new();
    for (key, value) in pairs {
        match values.get_mut(&key) {
            Some(lines) if several.contains(&key) => {
                lines.push('\n');
                lines.push_str(&value);
            }
            Some(_) => return Err(Error::Usage(message::usage_single_value(&key))),
            None => {
                values.insert(key, value);
            }
        }
    }
    Ok(values)
}

/// Parses `--set key=value`.
fn key_value(arg: &str) -> Result<(String, String), String> {
    arg.split_once('=')
        .filter(|(key, _)| !key.trim().is_empty())
        .map(|(key, value)| (key.trim().to_string(), value.to_string()))
        .ok_or_else(|| format!("expected KEY=VALUE, got {arg:?}"))
}

#[cfg(test)]
mod tests;

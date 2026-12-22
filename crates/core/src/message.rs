//! The message catalog: the text of every warning and error, in English and French
//! (SPEC §14, "French engine messages").
//!
//! The catalog is a plain Rust table rather than a Fluent bundle: the messages need named
//! arguments only (no plurals, no gender), and the table adds no dependency. The
//! `catalog!` macro turns each entry into a function that takes exactly the arguments of
//! the message, so a call that forgets one does not compile.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::sync::LazyLock;

use regex::Regex;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// A language engine messages are written in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// English: the language of the CLI, the MCP server and `Display`.
    #[default]
    En,
    /// French.
    Fr,
}

/// One entry of the catalog.
#[derive(Debug)]
pub struct Message {
    /// Stable key, e.g. `IMG-01.not-found`. A warning key starts with its pitfall ID.
    pub key: &'static str,
    /// The names of the `{name}` placeholders, in the order the function takes them.
    pub args: &'static [&'static str],
    /// English text.
    pub en: &'static str,
    /// French text.
    pub fr: &'static str,
}

impl Message {
    /// The text of the message in `language`, with its placeholders.
    pub fn text(&self, language: Language) -> &'static str {
        match language {
            Language::En => self.en,
            Language::Fr => self.fr,
        }
    }
}

/// A catalog message with its argument values: what a front end needs to show a warning
/// or an error in any language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Text {
    key: &'static str,
    args: BTreeMap<&'static str, String>,
}

impl Text {
    fn new(key: &'static str, args: Vec<(&'static str, String)>) -> Self {
        Self {
            key,
            args: args.into_iter().collect(),
        }
    }

    /// The catalog key of the message.
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// The value of the argument `name`, e.g. the formula of an MTH-02 warning.
    pub fn arg(&self, name: &str) -> Option<&str> {
        self.args.get(name).map(String::as_str)
    }

    /// The pitfall ID a warning key starts with, e.g. `IMG-01` for `IMG-01.not-found`.
    pub fn id(&self) -> &'static str {
        self.key.split_once('.').map_or(self.key, |(id, _)| id)
    }

    /// The message in `language`, with each `{name}` replaced by its value.
    pub fn render(&self, language: Language) -> String {
        self.fill(self.template(language))
    }

    /// The message in `language` and, apart from it, its technical detail: the text a
    /// library, the OS or an engine gave (YAML, zip, I/O, engine output), kept as it is.
    /// Front ends show the detail under its own label, never inside a sentence in the UI
    /// language (SPEC §11, "Messages").
    ///
    /// The detail is the `detail` or `error` argument when it ends the text after a
    /// colon, as in `invalid DOCX: {detail}`. Otherwise, or when the text holds nothing
    /// else, the whole message comes with no detail.
    pub fn render_apart(&self, language: Language) -> (String, Option<String>) {
        let template = self.template(language);
        for name in ["detail", "error"] {
            let Some(value) = self.args.get(name) else {
                continue;
            };
            let sentence = template
                .strip_suffix(&format!("{{{name}}}"))
                .and_then(|rest| rest.trim_end().strip_suffix(':'))
                .map(str::trim_end)
                .filter(|sentence| !sentence.is_empty());
            if let Some(sentence) = sentence {
                return (self.fill(sentence), Some(value.clone()));
            }
        }
        (self.render(language), None)
    }

    /// The catalog text of the message in `language`, with its placeholders.
    fn template(&self, language: Language) -> &'static str {
        CATALOG
            .iter()
            .find(|m| m.key == self.key)
            .expect("a Text is only built from a catalog entry")
            .text(language)
    }

    /// `template` with each `{name}` replaced by its value.
    fn fill(&self, template: &str) -> String {
        static PLACEHOLDER: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\{(\w+)\}").expect("valid regex"));
        PLACEHOLDER
            .replace_all(template, |caps: &regex::Captures| {
                self.args.get(&caps[1]).cloned().unwrap_or_default()
            })
            .into_owned()
    }
}

/// Reads a text back from its JSON (`key` and `args`), e.g. the answer of a CLI helper:
/// the key must be one of the [`CATALOG`] and each argument one its message takes.
impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            key: String,
            #[serde(default)]
            args: BTreeMap<String, String>,
        }
        let wire = Wire::deserialize(deserializer)?;
        let message = CATALOG
            .iter()
            .find(|message| message.key == wire.key)
            .ok_or_else(|| D::Error::custom(format!("unknown message key {:?}", wire.key)))?;
        let args = wire
            .args
            .into_iter()
            .map(
                |(name, value)| match message.args.iter().find(|arg| **arg == name) {
                    Some(arg) => Ok((*arg, value)),
                    None => Err(D::Error::custom(format!(
                        "unknown argument {name:?} of the message {:?}",
                        message.key
                    ))),
                },
            )
            .collect::<Result<_, _>>()?;
        Ok(Self {
            key: message.key,
            args,
        })
    }
}

/// The catalog message of an I/O error. The common kinds (not found, permission denied,
/// disk full, file in use) are said in words, with the OS text as their detail; any other
/// kind is `error.io`.
pub fn io(error: &std::io::Error) -> Text {
    use std::io::ErrorKind;

    // Windows gives no kind for a file another program holds open or locked.
    let held_on_windows = cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33));
    match error.kind() {
        ErrorKind::NotFound => error_io_not_found(error),
        ErrorKind::PermissionDenied => error_io_permission_denied(error),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => error_io_disk_full(error),
        ErrorKind::ResourceBusy | ErrorKind::ExecutableFileBusy => error_io_in_use(error),
        _ if held_on_windows => error_io_in_use(error),
        _ => error_io(error),
    }
}

/// Declares the catalog: one function per message, and [`CATALOG`] listing them all.
macro_rules! catalog {
    ($( $name:ident ( $($arg:ident),* ) $key:literal { en: $en:literal, fr: $fr:literal $(,)? } )*) => {
        $(
            #[doc = concat!("`", $key, "`: ", $en)]
            pub fn $name($($arg: impl Display),*) -> Text {
                Text::new($key, vec![$((stringify!($arg), $arg.to_string())),*])
            }
        )*

        /// Every message of the catalog.
        pub const CATALOG: &[Message] = &[
            $(Message { key: $key, args: &[$(stringify!($arg)),*], en: $en, fr: $fr }),*
        ];
    };
}

catalog! {
    // ---- Errors: one message per `Error` variant ----
    error_io(error) "error.io" {
        en: "{error}",
        fr: "Lecture ou écriture impossible : {error}",
    }
    error_front_matter(detail) "error.front-matter" {
        en: "invalid front matter: {detail}",
        fr: "En-tête YAML non valide : {detail}",
    }
    error_profile(detail) "error.profile" {
        en: "invalid profile: {detail}",
        fr: "Profil non valide : {detail}",
    }
    error_profile_not_found(id) "error.profile-not-found" {
        en: "profile not found: {id}",
        fr: "Profil introuvable : {id}",
    }
    error_missing_fields(fields) "error.missing-fields" {
        en: "missing required fields: {fields}",
        fr: "Champs obligatoires sans valeur : {fields}",
    }
    error_version(version) "error.version" {
        en: "invalid version {version}",
        fr: "Version non valide : {version}",
    }
    error_docx(detail) "error.docx" {
        en: "invalid DOCX: {detail}",
        fr: "Fichier DOCX non valide : {detail}",
    }
    error_output_exists(path) "error.output-exists" {
        en: "{path} already exists",
        fr: "{path} existe déjà",
    }
    error_profile_exists(id) "error.profile-exists" {
        en: "profile {id} is already installed",
        fr: "Le profil {id} est déjà installé",
    }
    error_open(error) "error.open" {
        en: "{error}",
        fr: "Ouverture impossible : {error}",
    }

    // ---- Common I/O errors (`message::io`): the OS text is the detail ----
    error_io_not_found(detail) "error.io-not-found" {
        en: "a file or folder was not found: {detail}",
        fr: "Fichier ou dossier introuvable : {detail}",
    }
    error_io_permission_denied(detail) "error.io-permission-denied" {
        en: "access to a file or folder was denied: {detail}",
        fr: "Accès refusé à un fichier ou à un dossier : {detail}",
    }
    error_io_disk_full(detail) "error.io-disk-full" {
        en: "the disk is full: {detail}",
        fr: "Le disque est plein : {detail}",
    }
    error_io_in_use(detail) "error.io-in-use" {
        en: "a file is in use by another app; close it, then try again: {detail}",
        fr: "Un fichier est utilisé par une autre application ; fermez-le, puis réessayez : {detail}",
    }
    // The app's conversions and preview renders run in the CLI installed with it: one that
    // is missing, crashed or gave no usable answer.
    error_helper(detail) "error.helper" {
        en: "the Formwork command line installed with the app did not answer: {detail}",
        fr: "La ligne de commande Formwork installée avec l’application n’a pas répondu : {detail}",
    }
    // A message with its technical detail apart, for a front end that shows it on one line.
    error_with_detail(message, detail) "error.with-detail" {
        en: "{message}. Technical detail: {detail}",
        fr: "{message}. Détail technique : {detail}",
    }

    // ---- `Error::Unsupported`: input files Formwork does not read ----
    unsupported_extension(path) "unsupported.extension" {
        en: "unsupported input: {path}: expected a .md or .docx file",
        fr: "Fichier non pris en charge : {path} ; choisissez un fichier .md ou .docx",
    }
    starter_not_markdown(path) "unsupported.starter" {
        en: "cannot write a starter to {path}: the starter is a Markdown file, give a .md path",
        fr: "Impossible d’écrire le nouveau document dans {path} : c’est un fichier Markdown, donnez un chemin .md",
    }
    unsupported_form(path) "unsupported.form" {
        en: "unsupported input: {path}: the metadata form needs a Markdown file",
        fr: "Fichier non pris en charge : {path} ; les champs du document demandent un fichier Markdown",
    }
    unsupported_legacy() "unsupported.legacy" {
        en: "unsupported input: legacy .doc or encrypted document; save as an unencrypted .docx",
        fr: "Fichier non pris en charge : ancien fichier .doc ou document chiffré ; enregistrez-le en .docx non chiffré",
    }
    unsupported_theme_engine() "unsupported.theme-engine" {
        en: "a PDF from a theme is made from Markdown, not exported from a Word document: convert the Markdown with the theme",
        fr: "Un PDF d’après un thème se fait depuis du Markdown, pas en exportant un document Word : convertissez le Markdown avec le thème",
    }
    unsupported_newer_format(version, max) "unsupported.newer-format" {
        en: "this profile needs a later Formwork: its profile.yaml has format_version {version}, and this Formwork reads up to {max}",
        fr: "Ce profil demande une version plus récente de Formwork : son profile.yaml a le format_version {version}, et cette version lit jusqu’au {max}",
    }

    // ---- `Error::Pdf`: PDF engines (SPEC §11) ----
    pdf_not_found(engine) "pdf.not-found" {
        en: "PDF engine {engine} not found on this computer; choose another engine or auto",
        fr: "Moteur PDF {engine} introuvable sur cet ordinateur ; choisissez un autre moteur ou auto",
    }
    pdf_no_engine(command) "pdf.no-engine" {
        en: "no PDF engine found: Formwork looks for Microsoft Word, LibreOffice and ONLYOFFICE; install LibreOffice from https://www.libreoffice.org/download/ or with “{command}”, or set SOFFICE to its soffice program",
        fr: "Aucun moteur PDF trouvé : Formwork cherche Microsoft Word, LibreOffice et ONLYOFFICE ; installez LibreOffice depuis https://www.libreoffice.org/download/ ou avec « {command} », ou indiquez son programme soffice dans SOFFICE",
    }
    pdf_automation() "pdf.automation" {
        en: "Formwork is not allowed to control Microsoft Word; allow the app that runs it (Terminal, Formwork…) in System Settings › Privacy & Security › Automation",
        fr: "Formwork n’a pas le droit de piloter Microsoft Word ; autorisez l’application qui le lance (Terminal, Formwork…) dans Réglages Système › Confidentialité et sécurité › Automatisation",
    }
    pdf_word_timeout(seconds, folder) "pdf.word-timeout" {
        en: "Word did not finish the PDF within {seconds} s and was stopped; it may be waiting for access to {folder}: grant it in Word, then try again",
        fr: "Word n’a pas terminé le PDF en {seconds} s et a été arrêté ; il attend peut-être l’accès à {folder} : accordez-le dans Word, puis réessayez",
    }
    pdf_timeout(engine, seconds) "pdf.timeout" {
        en: "{engine} did not finish the PDF within {seconds} s and was stopped",
        fr: "{engine} n’a pas terminé le PDF en {seconds} s et a été arrêté",
    }
    pdf_failed(engine, detail) "pdf.failed" {
        en: "{engine} could not export the PDF: {detail}",
        fr: "{engine} n’a pas pu exporter le PDF : {detail}",
    }
    pdf_no_message(engine) "pdf.no-message" {
        en: "{engine} could not export the PDF and stopped without a message",
        fr: "{engine} n’a pas pu exporter le PDF et s’est arrêté sans message",
    }
    pdf_no_output(engine) "pdf.no-output" {
        en: "{engine} could not export the PDF: it wrote no PDF file",
        fr: "{engine} n’a pas pu exporter le PDF : il n’a écrit aucun fichier PDF",
    }
    pdf_not_opened(engine) "pdf.not-opened" {
        en: "{engine} could not open the document to export the PDF",
        fr: "{engine} n’a pas pu ouvrir le document pour exporter le PDF",
    }
    pdf_word_not_opened(folder) "pdf.word-not-opened" {
        en: "Word could not open the document to export the PDF; if Word asked for access to {folder}, grant it, then try again",
        fr: "Word n’a pas pu ouvrir le document pour exporter le PDF ; si Word a demandé l’accès à {folder}, accordez-le, puis réessayez",
    }
    pdf_word_refused(folder, detail) "pdf.word-refused" {
        en: "Word was not allowed to use {folder} to export the PDF; try again and grant Word access to that folder when it asks: {detail}",
        fr: "Word n’a pas eu le droit d’utiliser {folder} pour exporter le PDF ; réessayez et accordez à Word l’accès à ce dossier quand il le demande : {detail}",
    }
    pdf_unreadable(engine) "pdf.unreadable" {
        en: "{engine} wrote a PDF that cannot be read",
        fr: "{engine} a écrit un PDF illisible",
    }
    pdf_page_not_drawn(engine) "pdf.page-not-drawn" {
        en: "{engine} wrote a PDF with a page that cannot be drawn",
        fr: "{engine} a écrit un PDF dont une page ne peut pas être dessinée",
    }
    pdf_libreoffice_profile() "pdf.libreoffice-profile" {
        en: "LibreOffice could not export the PDF: its new private profile has no Basic library",
        fr: "LibreOffice n’a pas pu exporter le PDF : son nouveau profil privé n’a pas de bibliothèque Basic",
    }
    pdf_no_font_list(suite, path) "pdf.no-font-list" {
        en: "{suite} has no font list yet ({path}), which its converter needs: open {suite} once so that it lists the fonts of this computer, then try again",
        fr: "{suite} n’a pas encore de liste des polices ({path}), dont son convertisseur a besoin : ouvrez {suite} une fois pour qu’il liste les polices de cet ordinateur, puis réessayez",
    }

    // ---- `Error::Usage`: requests that cannot run as asked ----
    usage_already_markdown(path) "usage.already-markdown" {
        en: "{path} is already Markdown; it converts to a Word document",
        fr: "{path} est déjà en Markdown ; il se convertit en document Word",
    }
    usage_already_docx(path) "usage.already-docx" {
        en: "{path} is already a Word document; it converts to Markdown",
        fr: "{path} est déjà un document Word ; il se convertit en Markdown",
    }
    usage_output_is_input(path) "usage.output-is-input" {
        en: "{path} is the input file; choose another output",
        fr: "{path} est le fichier d’entrée ; choisissez une autre sortie",
    }
    usage_output_extension(path, extension) "usage.output-extension" {
        en: "{path} must end in .{extension} to hold the file it names",
        fr: "{path} doit se terminer par .{extension} pour contenir le fichier qu’il désigne",
    }
    usage_single_value(key) "usage.single-value" {
        en: "the key `{key}` accepts only one value. Remove the extra values (TPL-41)",
        fr: "La clé `{key}` n’accepte qu’une seule valeur. Supprimez les valeurs en trop (TPL-41)",
    }
    usage_built_in_profile(id) "usage.built-in-profile" {
        en: "{id} is the built-in profile and cannot be removed; install a profile with this id to replace it",
        fr: "{id} est le profil intégré et ne peut pas être supprimé ; installez un profil avec cet identifiant pour le remplacer",
    }
    usage_variant_exists(id, lang) "usage.variant-exists" {
        en: "profile {id} already has a {lang} variant",
        fr: "Le profil {id} a déjà une variante {lang}",
    }
    usage_last_variant(id, lang) "usage.last-variant" {
        en: "{lang} is the only variant of profile {id}; a profile keeps at least one",
        fr: "{lang} est la seule variante du profil {id} ; un profil en garde au moins une",
    }
    usage_invalid_lang(lang) "usage.invalid-lang" {
        en: "{lang} is not a language code such as fr or en-GB",
        fr: "{lang} n’est pas un code de langue comme fr ou en-GB",
    }
    usage_import_installed(ids) "usage.import-installed" {
        en: "already installed: {ids}; use --force to replace, --keep-both to import under a new id, or --skip-existing to skip",
        fr: "Déjà installé : {ids} ; utilisez --force pour remplacer, --keep-both pour importer sous un nouvel identifiant, ou --skip-existing pour ignorer",
    }
    usage_nothing_to_export() "usage.nothing-to-export" {
        en: "no installed profile to export",
        fr: "Aucun profil installé à exporter",
    }
    usage_not_openable(path) "usage.not-openable" {
        en: "{path} is not a file of a conversion or of a pinned folder",
        fr: "{path} ne fait partie ni d’une conversion ni d’un dossier épinglé",
    }
    usage_source_held(path) "usage.source-held" {
        en: "{path} cannot be written: another program holds it (ENC-06); close it there and try again",
        fr: "{path} ne peut pas être écrit : un autre programme le tient (ENC-06) ; fermez-le dans ce programme puis réessayez",
    }
    usage_source_read_only(path) "usage.source-read-only" {
        en: "{path} cannot be written: it is read-only or you may not change it (ENC-06); allow writing and try again",
        fr: "{path} ne peut pas être écrit : il est en lecture seule ou vous n’avez pas le droit de le modifier (ENC-06) ; autorisez l’écriture puis réessayez",
    }
    usage_save_set_aside(path, kept, reason) "usage.save-set-aside" {
        en: "{path} holds Formwork's new version, but the version it replaced could not be checked and put back{reason} (ENC-06): it is in {kept} and may hold a save by another program; keep the one you want",
        fr: "{path} contient la nouvelle version de Formwork, mais la version remplacée n’a pas pu être vérifiée et remise en place{reason} (ENC-06) : elle est dans {kept} et contient peut-être un enregistrement d’un autre programme ; gardez celle que vous voulez",
    }
    usage_two_saves(path, kept, reason) "usage.two-saves" {
        en: "{path} may have changed while Formwork replaced it{reason} (ENC-06): {path} and {kept} may hold two different versions; compare them and keep the one you want",
        fr: "{path} a peut-être changé pendant que Formwork le remplaçait{reason} (ENC-06) : {path} et {kept} contiennent peut-être deux versions différentes ; comparez-les et gardez celle que vous voulez",
    }
    usage_only_copy(path, kept, reason) "usage.only-copy" {
        en: "{path} was removed while Formwork replaced it{reason} (ENC-06); a version of it is in {kept}: rename that file to {path} to get it back",
        fr: "{path} a été supprimé pendant que Formwork le remplaçait{reason} (ENC-06) ; une version en est conservée dans {kept} : renommez ce fichier en {path} pour la retrouver",
    }
    usage_replaced_gone(path) "usage.replaced-gone" {
        en: "another program removed a temporary file of Formwork while {path} was replaced (ENC-06), so a save made at that moment may be lost; check {path}",
        fr: "Un autre programme a supprimé un fichier temporaire de Formwork pendant le remplacement de {path} (ENC-06) : un enregistrement fait à ce moment est peut-être perdu ; vérifiez {path}",
    }
    usage_config_unreadable(path, error) "usage.config-unreadable" {
        en: "cannot read the Formwork settings {path}: {error}",
        fr: "Impossible de lire les réglages de Formwork {path} : {error}",
    }
    usage_profiles_dir_unreachable(path, error) "usage.profiles-dir-unreachable" {
        en: "the profile folder {path} cannot be reached; reconnect it, or choose another folder: {error}",
        fr: "Le dossier des profils {path} est inaccessible ; reconnectez-le ou choisissez un autre dossier : {error}",
    }
    usage_profiles_dir_unusable(path, error) "usage.profiles-dir-unusable" {
        en: "cannot use {path} as the profile folder; choose another folder: {error}",
        fr: "Impossible d’utiliser {path} comme dossier des profils ; choisissez un autre dossier : {error}",
    }
    usage_unknown_theme(id, ids) "usage.unknown-theme" {
        en: "{id} is not a built-in theme; the themes are {ids}",
        fr: "{id} n’est pas un thème intégré ; les thèmes sont {ids}",
    }
    usage_no_word_template(id, lang) "usage.no-word-template" {
        en: "profile {id} has no Word template for {lang}: its theme makes a PDF or a web page instead; add a Word template to that language to make a Word document",
        fr: "Le profil {id} n’a pas de modèle Word pour {lang} : son thème fait un PDF ou une page web à la place ; ajoutez un modèle Word à cette langue pour faire un document Word",
    }
    usage_text_unknown(id) "usage.text-unknown" {
        en: "the template has no fixed text {id}; list them with profile template texts",
        fr: "Le modèle n’a pas de texte fixe {id} ; listez-les avec profile template texts",
    }
    usage_text_edit(id, detail) "usage.text-edit" {
        en: "text {id}: {detail}",
        fr: "Texte {id} : {detail}",
    }
    usage_text_target(id, text, key) "usage.text-target" {
        en: "text {id}: the new text holds {text}, which field {key} fills; it would add a place to that field",
        fr: "Texte {id} : le nouveau texte contient {text}, que le champ {key} remplit ; il ajouterait un emplacement à ce champ",
    }
    usage_copy_same(lang) "usage.copy-same" {
        en: "the {lang} template cannot be copied onto itself; name another language",
        fr: "Le modèle {lang} ne peut pas être copié sur lui-même ; choisissez une autre langue",
    }
    usage_copy_no_template(id, lang) "usage.copy-no-template" {
        en: "profile {id} has no Word template for {lang}: a template copy goes from a language with a Word template to another one; give {lang} its first template with profile variant add --copy or profile template replace",
        fr: "Le profil {id} n’a pas de modèle Word pour {lang} : une copie de modèle va d’une langue qui a un modèle Word à une autre qui en a un ; donnez son premier modèle à {lang} avec profile variant add --copy ou profile template replace",
    }
    usage_no_pending(id, lang) "usage.no-pending" {
        en: "the {lang} template of profile {id} has no replace waiting to be accepted or undone",
        fr: "Le modèle {lang} du profil {id} n’a pas de remplacement en attente d’être gardé ou annulé",
    }
    usage_no_theme(id) "usage.no-theme" {
        en: "profile {id} has no theme: it makes Word documents and their PDF; add a theme to the profile, or convert with a built-in theme instead of a profile",
        fr: "Le profil {id} n’a pas de thème : il fait des documents Word et leur PDF ; ajoutez un thème au profil, ou convertissez avec un thème intégré au lieu d’un profil",
    }
    usage_theme_and_profile() "usage.theme-and-profile" {
        en: "a built-in theme and a profile cannot be given together: the theme converts without a profile",
        fr: "Un thème intégré et un profil ne peuvent pas être donnés ensemble : le thème convertit sans profil",
    }
    usage_theme_from_docx(path) "usage.theme-from-docx" {
        en: "{path} is a Word document: a web page or a PDF from a theme is made from Markdown; convert it to Markdown first",
        fr: "{path} est un document Word : une page web ou un PDF d’après un thème se fait depuis du Markdown ; convertissez-le d’abord en Markdown",
    }
    usage_theme_no_docx(theme) "usage.theme-no-docx" {
        en: "the built-in theme {theme} makes a PDF or a web page; convert with a profile to make a Word document",
        fr: "Le thème intégré {theme} fait un PDF ou une page web ; convertissez avec un profil pour faire un document Word",
    }
    usage_theme_needs_templates(id, langs) "usage.theme-needs-templates" {
        en: "profile {id} keeps its theme while it has languages without a Word template; remove them or give them a Word template first: {langs}",
        fr: "Le profil {id} garde son thème tant qu’il a des langues sans modèle Word ; retirez-les ou donnez-leur d’abord un modèle Word : {langs}",
    }
    usage_theme_file_outside(file, folder) "usage.theme-file-outside" {
        en: "the theme file {file} leads out of {folder}: a theme reads its files only from the folder of its YAML file",
        fr: "Le fichier de thème {file} sort de {folder} : un thème ne lit ses fichiers que dans le dossier de son fichier YAML",
    }
    usage_theme_texts_lang(id, lang) "usage.theme-texts-lang" {
        en: "the theme texts file {lang}.yaml has no language to go to: profile {id} has no {lang} language; add it first, or remove the file",
        fr: "Le fichier de textes {lang}.yaml n’a pas de langue où aller : le profil {id} n’a pas de langue {lang} ; ajoutez-la d’abord, ou retirez le fichier",
    }
    usage_theme_files_too_large(limit) "usage.theme-files-too-large" {
        en: "the theme files would take more than {limit} MB in the profile: use smaller files",
        fr: "Les fichiers du thème dépasseraient {limit} Mo dans le profil : utilisez des fichiers plus petits",
    }
    usage_theme_not_utf8(file) "usage.theme-not-utf8" {
        en: "the theme file {file} is not UTF-8 text: save it as UTF-8",
        fr: "Le fichier de thème {file} n’est pas un texte UTF-8 : enregistrez-le en UTF-8",
    }
    usage_theme_logo(path) "usage.theme-logo" {
        en: "{path} is not an SVG, PNG or JPEG picture: a theme logo must be one",
        fr: "{path} n’est pas une image SVG, PNG ou JPEG : un logo de thème doit en être une",
    }
    usage_align_unknown_style(styles, lang, listed) "usage.align-unknown-style" {
        en: "cannot align the language of {styles}: the styles to align with {lang} are those of the template in another proofing language, except code styles and styles that are not proofed: {listed}",
        fr: "Impossible d’aligner la langue de {styles} : les styles à aligner sur {lang} sont ceux du modèle vérifiés dans une autre langue, sauf les styles de code et ceux qui ne sont pas vérifiés : {listed}",
    }
    // The template lacks where the profile's `body.start` puts the body (TPL-21).
    usage_body_start_toc() "usage.body-start-toc" {
        en: "the Word template has no table of contents, but the profile starts the body after it: replace the template, or change where the body starts in the profile",
        fr: "Le modèle Word n’a pas de table des matières, mais le profil fait commencer le corps après elle : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
    }
    usage_body_start_marker(tag, text) "usage.body-start-marker" {
        en: "the Word template has no body marker (a content control tagged {tag} or a {text} paragraph), but the profile starts the body there: replace the template, or change where the body starts in the profile",
        fr: "Le modèle Word n’a pas de marqueur de corps (un contrôle de contenu marqué {tag} ou un paragraphe {text}), mais le profil fait commencer le corps à cet endroit : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
    }
    usage_body_start_heading() "usage.body-start-heading" {
        en: "the Word template has no Heading 1 paragraph, but the profile starts the body at the first one: replace the template, or change where the body starts in the profile",
        fr: "Le modèle Word n’a pas de paragraphe Titre 1, mais le profil fait commencer le corps au premier : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
    }
    // The same, when the conversion knows the language of the variant.
    usage_lang_body_start_toc(lang) "usage.lang-body-start-toc" {
        en: "the Word template of language {lang} has no table of contents, but the profile starts the body after it: replace the template, or change where the body starts in the profile",
        fr: "Le modèle Word de la langue {lang} n’a pas de table des matières, mais le profil fait commencer le corps après elle : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
    }
    usage_lang_body_start_marker(lang, tag, text) "usage.lang-body-start-marker" {
        en: "the Word template of language {lang} has no body marker (a content control tagged {tag} or a {text} paragraph), but the profile starts the body there: replace the template, or change where the body starts in the profile",
        fr: "Le modèle Word de la langue {lang} n’a pas de marqueur de corps (un contrôle de contenu marqué {tag} ou un paragraphe {text}), mais le profil fait commencer le corps à cet endroit : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
    }
    usage_lang_body_start_heading(lang) "usage.lang-body-start-heading" {
        en: "the Word template of language {lang} has no Heading 1 paragraph, but the profile starts the body at the first one: replace the template, or change where the body starts in the profile",
        fr: "Le modèle Word de la langue {lang} n’a pas de paragraphe Titre 1, mais le profil fait commencer le corps au premier : remplacez le modèle, ou changez l’endroit où commence le corps dans le profil",
    }
    usage_not_prepared_for_check() "usage.not-prepared-for-check" {
        en: "the document was not parsed for the check: prepare it with prepare_markdown_for_check",
        fr: "Le document n’a pas été analysé pour la vérification : préparez-le avec prepare_markdown_for_check",
    }

    // ---- Warnings: the key starts with the pitfall ID (docs/pitfalls/) ----
    brk_02_inline_marker() "BRK-02.inline-marker" {
        en: "Page break marker must be on its own line; it stays a comment here",
        fr: "Le marqueur de saut de page doit être seul sur sa ligne ; il reste ici un commentaire",
    }
    brk_03_section_dropped() "BRK-03.section-dropped" {
        en: "a section break was dropped",
        fr: "Un saut de section a été supprimé",
    }
    brk_03_template_section() "BRK-03.template-section" {
        en: "the template content replaced by the body holds a section break; that section ends with it",
        fr: "Le contenu du modèle remplacé par le corps contient un saut de section ; cette section s’arrête là",
    }
    cod_11_unknown_theme(name, default) "COD-11.unknown-theme" {
        en: "Unknown code theme `{name}`; {default} is used",
        fr: "Thème de code `{name}` inconnu ; {default} est utilisé",
    }
    enc_06_source_changed(path) "ENC-06.source-changed" {
        en: "{path} changed or disappeared during the conversion; it is left as it is, without the new values",
        fr: "{path} a changé ou disparu pendant la conversion ; il est laissé tel quel, sans les nouvelles valeurs",
    }
    enc_06_edit_refused(path) "ENC-06.edit-refused" {
        en: "{path} changed since it was read, as another program saved it; nothing was written, read it again and repeat the edit",
        fr: "{path} a changé depuis sa lecture, car un autre programme l’a enregistré ; rien n’a été écrit, relisez-le puis refaites la modification",
    }
    enc_06_source_refused(path, reason) "ENC-06.source-refused" {
        en: "{path} cannot be written, as another program holds it or it is read-only ({reason}); it is left as it is, without the new values",
        fr: "{path} ne peut pas être écrit, car un autre programme le tient ou il est en lecture seule ({reason}) ; il est laissé tel quel, sans les nouvelles valeurs",
    }
    enc_06_source_overwritten(path) "ENC-06.source-overwritten" {
        en: "{path} was saved by another program while Formwork replaced it, and that save was overwritten; save it again from that program",
        fr: "{path} a été enregistré par un autre programme pendant que Formwork le remplaçait, et cet enregistrement a été écrasé ; enregistrez-le de nouveau depuis ce programme",
    }
    enc_06_replaced_left(path, kept) "ENC-06.replaced-left" {
        en: "{path} was replaced, but the version before could not be removed and is still in {kept}; delete that file if you do not need it",
        fr: "{path} a été remplacé, mais la version précédente n’a pas pu être supprimée et se trouve encore dans {kept} ; supprimez ce fichier si vous n’en avez pas besoin",
    }
    enc_06_attributes_lost(path, names) "ENC-06.attributes-lost" {
        en: "{path} was replaced, but these extended attributes could not be kept: {names}",
        fr: "{path} a été remplacé, mais ces attributs étendus n’ont pas pu être conservés : {names}",
    }
    enc_06_flush_weakened(path) "ENC-06.flush-weakened" {
        en: "{path} was written, but its file system could not confirm a full flush to disk; a plain flush was used",
        fr: "{path} a été écrit, mais son système de fichiers n’a pas pu confirmer un vidage complet sur le disque ; un vidage simple a été utilisé",
    }
    fld_02_own_toc() "FLD-02.own-toc" {
        en: "Document starts with its own table of contents; the template may add one",
        fr: "Le document commence par sa propre table des matières ; le modèle peut en ajouter une",
    }
    fld_04_not_worked_out(code) "FLD-04.not-worked-out" {
        en: "Formwork cannot work out the field `{code}`: it stays as it is, and LibreOffice or ONLYOFFICE may show another result than Word",
        fr: "Formwork ne peut pas calculer le champ `{code}` : il reste tel quel, et LibreOffice ou ONLYOFFICE peuvent afficher un autre résultat que Word",
    }
    fmt_03_blank_lines() "FMT-03.blank-lines" {
        en: "blank lines before the front matter were ignored",
        fr: "Les lignes vides avant l’en-tête YAML ont été ignorées",
    }
    fmt_05_history_key(key) "FMT-05.history-key" {
        en: "unknown key `{key}` in a history entry was dropped",
        fr: "La clé inconnue `{key}` d’une entrée de l’historique a été supprimée",
    }
    fmt_05_formwork_key(key) "FMT-05.formwork-key" {
        en: "unknown key `{key}` under `formwork` was dropped",
        fr: "La clé inconnue `{key}` sous `formwork` a été supprimée",
    }
    fmt_06_other_variant_key(key) "FMT-06.other-variant-key" {
        en: "The empty value of `{key}` is ignored: a field of another variant of this profile reads that key, so it stays in the front matter",
        fr: "La valeur vide de `{key}` est ignorée : un champ d’une autre variante de ce profil lit cette clé, elle reste donc dans l’en-tête",
    }
    fmt_12_theme_engine(value) "FMT-12.theme-engine" {
        en: "`pdf_engine: {value}` under `formwork` is ignored: a document asks for the PDF of its theme with `pdf: theme`",
        fr: "`pdf_engine: {value}` sous `formwork` est ignoré : un document demande le PDF de son thème avec `pdf: theme`",
    }
    fmt_12_onlyoffice_engine() "FMT-12.onlyoffice-engine" {
        en: "`pdf_engine: onlyoffice` under `formwork` is ignored: Formwork 4.9 cannot read it in a document; choose ONLYOFFICE for the conversion (`--pdf-engine onlyoffice`, MCP `pdf_engine` or the app's Settings)",
        fr: "`pdf_engine: onlyoffice` sous `formwork` est ignoré : Formwork 4.9 ne sait pas le lire dans un document ; choisissez ONLYOFFICE pour la conversion (`--pdf-engine onlyoffice`, `pdf_engine` du MCP ou les Réglages de l’app)",
    }
    fmt_07_no_months(lang) "FMT-07.no-months" {
        en: "no month names for language {lang}; English used",
        fr: "Pas de noms de mois pour la langue {lang} ; l’anglais est utilisé",
    }
    fmt_07_bad_date(date, format, forms) "FMT-07.bad-date" {
        en: "date {date} cannot be read or shown as {format}; kept as written. Write it as one of: {forms}",
        fr: "La date {date} ne peut pas être lue ni affichée au format {format} ; elle est gardée telle quelle. Écrivez-la sous l’une de ces formes : {forms}",
    }
    fmt_07_time(format) "FMT-07.time" {
        en: "the Word date format {format} shows a time, which Formwork does not support: its time letters are written as text",
        fr: "Le format de date Word {format} affiche une heure, ce que Formwork ne gère pas : ses lettres d’heure sont écrites comme du texte",
    }
    fmt_07_ambiguous_date(date, forms) "FMT-07.ambiguous-date" {
        en: "date {date} is ambiguous: its day and month could be swapped; kept as written. Write it as one of: {forms}",
        fr: "La date {date} est ambiguë : son jour et son mois peuvent être inversés ; elle est gardée telle quelle. Écrivez-la sous l’une de ces formes : {forms}",
    }
    fmt_08_toml() "FMT-08.toml" {
        en: "TOML front matter (+++) is not supported; kept as body",
        fr: "L’en-tête TOML (+++) n’est pas pris en charge ; il reste dans le corps du texte",
    }
    fmt_10_version_differs(version, highest, shown) "FMT-10.version-differs" {
        en: "version {version} and the highest history version {highest} differ; the document shows the higher one, {shown}",
        fr: "La version {version} et la plus haute version de l’historique, {highest}, diffèrent ; le document affiche la plus haute, {shown}",
    }
    fmt_09_rewritten() "FMT-09.rewritten" {
        en: "the front matter layout cannot be updated in place; it was rewritten whole",
        fr: "La mise en page de l’en-tête YAML ne peut pas être modifiée sur place ; il a été réécrit en entier",
    }
    ftn_01_nested() "FTN-01.nested" {
        en: "A footnote inside a footnote is written in parentheses",
        fr: "Une note dans une note est écrite entre parenthèses",
    }
    ftn_01_cut(name) "FTN-01.cut" {
        en: "Footnotes inside footnotes nest too deep or repeat too often: the reference to `{name}` and the later ones past the limit are cut",
        fr: "Les notes dans des notes sont trop imbriquées ou trop répétées : l’appel de la note `{name}` et les suivants au-delà de la limite sont supprimés",
    }
    ftn_01_self_reference(name) "FTN-01.self-reference" {
        en: "Footnote `{name}` references itself; the repeated reference is cut",
        fr: "La note `{name}` renvoie à elle-même ; l’appel répété est supprimé",
    }
    ftn_02_unreferenced(name) "FTN-02.unreferenced" {
        en: "Footnote `{name}` is never referenced and is dropped",
        fr: "La note `{name}` n’est jamais appelée ; elle est supprimée",
    }
    ftn_02_duplicate(name) "FTN-02.duplicate" {
        en: "Footnote `{name}` is defined again further down; this definition is dropped",
        fr: "La note `{name}` est définie à nouveau plus bas ; cette définition est supprimée",
    }
    hdg_01_level(level) "HDG-01.level" {
        en: "Heading {level} was written as a level 6 heading",
        fr: "Le titre de niveau {level} a été écrit en titre de niveau 6",
    }
    hdg_04_stripped(number, heading) "HDG-04.stripped" {
        en: "The manual number `{number}` is removed from the heading `{heading}`; the template numbers headings itself",
        fr: "Le numéro saisi à la main `{number}` est retiré du titre `{heading}` ; le modèle numérote lui-même les titres",
    }
    hdg_08_numbered(name, model, level) "HDG-08.numbered" {
        en: "{name} takes the look of {model} and level {level} of its numbering",
        fr: "{name} prend l’apparence de {model} et le niveau {level} de sa numérotation",
    }
    hdg_08_unnumbered(name, model, level) "HDG-08.unnumbered" {
        en: "{name} takes the look of {model} without number: level {level} of its list is missing or unnumbered",
        fr: "{name} prend l’apparence de {model} sans numéro : le niveau {level} de sa liste manque ou n’est pas numéroté",
    }
    htm_01_attribute(tag, attribute) "HTM-01.attribute" {
        en: "HTML attribute `{attribute}` of <{tag}> is not supported; it is dropped",
        fr: "L’attribut HTML `{attribute}` de <{tag}> n’est pas pris en charge ; il est supprimé",
    }
    htm_01_block() "HTM-01.block" {
        en: "An HTML block is written as plain text",
        fr: "Un bloc HTML est écrit en texte simple",
    }
    htm_01_html() "HTM-01.html" {
        en: "HTML is not supported; its text content is kept",
        fr: "Le HTML n’est pas pris en charge ; son texte est gardé",
    }
    htm_01_tag(tag) "HTM-01.tag" {
        en: "HTML tag `{tag}` is not supported; its text content is kept",
        fr: "La balise HTML `{tag}` n’est pas prise en charge ; son texte est gardé",
    }
    htm_01_too_deep(depth) "HTM-01.too-deep" {
        en: "Formatting nested more than {depth} levels deep is flattened; its text is kept",
        fr: "La mise en forme imbriquée sur plus de {depth} niveaux est aplatie ; son texte est gardé",
    }
    htm_01_unclosed(name) "HTM-01.unclosed" {
        en: "HTML tag <{name}> has no matching end tag; its text content is kept",
        fr: "La balise HTML <{name}> n’a pas de balise de fin ; son texte est gardé",
    }
    htm_02_comment(text) "HTM-02.comment" {
        en: "comment text contains `-->`, written as `-- >`: {text}",
        fr: "Le texte du commentaire contient `-->`, remplacé par `-- >` : {text}",
    }
    img_01_not_found(src) "IMG-01.not-found" {
        en: "Image `{src}` not found; its alt text is kept",
        fr: "Image `{src}` introuvable ; son texte de remplacement est gardé",
    }
    img_01_unreadable(src, error) "IMG-01.unreadable" {
        en: "Image `{src}` cannot be read; its alt text is kept: {error}",
        fr: "L’image `{src}` ne peut pas être lue ; son texte de remplacement est gardé : {error}",
    }
    img_02_crop(count) "IMG-02.crop" {
        en: "The crop of pictures in the document is lost, as Markdown has none: they come back whole, and the next conversion gives them their native size, capped to the text width; pictures concerned: {count}",
        fr: "Le rognage des images dans le document est perdu, car le Markdown n’en a pas : elles reviennent entières, et la prochaine conversion leur donnera leur taille native, limitée à la largeur du texte ; images concernées : {count}",
    }
    img_02_size(count) "IMG-02.size" {
        en: "The size pictures have in the document is dropped, as Markdown has none: the next conversion gives them their native size, capped to the text width; pictures concerned: {count}",
        fr: "La taille des images dans le document est perdue, car le Markdown n’en a pas : la prochaine conversion leur donnera leur taille native, limitée à la largeur du texte ; images concernées : {count}",
    }
    img_04_bad_data_uri() "IMG-04.bad-data-uri" {
        en: "An image `data:` URI cannot be decoded; its alt text is kept",
        fr: "Une image en URI `data:` ne peut pas être décodée ; son texte de remplacement est gardé",
    }
    img_04_format(src, format) "IMG-04.format" {
        en: "Image `{src}` is not embedded: {format} images are not supported; its alt text is kept",
        fr: "L’image `{src}` n’est pas intégrée : le format {format} n’est pas pris en charge ; son texte de remplacement est gardé",
    }
    img_04_unknown_format(src) "IMG-04.unknown-format" {
        en: "Image `{src}` is not embedded: unknown image format; its alt text is kept",
        fr: "L’image `{src}` n’est pas intégrée : format d’image inconnu ; son texte de remplacement est gardé",
    }
    img_04_invalid_svg(src, error) "IMG-04.invalid-svg" {
        en: "Image `{src}` is not embedded because its SVG is invalid; its alt text is kept: {error}",
        fr: "L’image `{src}` n’est pas intégrée, car son SVG n’est pas valide ; son texte de remplacement est gardé : {error}",
    }
    img_04_svg_link(src) "IMG-04.svg-link" {
        en: "Image `{src}` links to a picture that cannot be read; the theme output shows the SVG without it",
        fr: "L’image `{src}` renvoie à une image illisible ; la sortie par thème montre le SVG sans elle",
    }
    img_04_svg_size(src) "IMG-04.svg-size" {
        en: "Image `{src}` is not embedded: SVG has no drawable size; its alt text is kept",
        fr: "L’image `{src}` n’est pas intégrée : le SVG n’a pas de taille affichable ; son texte de remplacement est gardé",
    }
    img_04_undecodable(src, error) "IMG-04.undecodable" {
        en: "Image `{src}` is not embedded because it cannot be decoded; its alt text is kept: {error}",
        fr: "L’image `{src}` n’est pas intégrée, car elle ne peut pas être décodée ; son texte de remplacement est gardé : {error}",
    }
    img_08_remote_alt(src) "IMG-08.remote-alt" {
        en: "Remote image `{src}` is not fetched; its alt text is kept",
        fr: "L’image distante `{src}` n’est pas téléchargée ; son texte de remplacement est gardé",
    }
    img_09_drawing() "IMG-09.drawing" {
        en: "a chart, diagram or shape without a fallback image was dropped",
        fr: "Un graphique, un diagramme ou une forme sans image de secours a été supprimé",
    }
    img_10_case(src, found) "IMG-10.case" {
        en: "Image `{src}` was found as `{found}` with a different case; fix the path for Linux",
        fr: "L’image `{src}` a été trouvée sous `{found}`, avec une casse différente ; corrigez le chemin pour Linux",
    }
    inl_04_round_trip(markdown) "INL-04.round-trip" {
        en: "formatting may change when this Markdown is read back: {markdown}",
        fr: "La mise en forme peut changer à la relecture de ce Markdown : {markdown}",
    }
    inl_09_code() "INL-09.code" {
        en: "Formatting inside <code> is dropped; its text is kept",
        fr: "La mise en forme dans <code> est supprimée ; son texte est gardé",
    }
    inl_09_dropped(tag) "INL-09.dropped" {
        en: "A line break, an image, a footnote or a comment inside <{tag}> is dropped; its text is kept",
        fr: "Un saut de ligne, une image, une note ou un commentaire dans <{tag}> est supprimé ; son texte est gardé",
    }
    inl_09_kbd() "INL-09.kbd" {
        en: "Formatting inside <kbd> is dropped; its text is kept",
        fr: "La mise en forme dans <kbd> est supprimée ; son texte est gardé",
    }
    inl_11_colors() "INL-11.colors" {
        en: "text colors were dropped",
        fr: "Les couleurs du texte ont été supprimées",
    }
    inl_11_highlighting() "INL-11.highlighting" {
        en: "highlighting were dropped",
        fr: "Le surlignage a été supprimé",
    }
    inl_11_fonts() "INL-11.fonts" {
        en: "fonts were dropped",
        fr: "Les polices ont été supprimées",
    }
    inl_11_font_sizes() "INL-11.font-sizes" {
        en: "font sizes were dropped",
        fr: "Les tailles de police ont été supprimées",
    }
    lay_06_shared_line(text) "LAY-06.shared-line" {
        en: "the template's page number shares its line with other content ({text}); the page_numbers settings are not applied, so that line stays as it is",
        fr: "Le numéro de page du modèle partage sa ligne avec d’autres contenus ({text}) ; les réglages page_numbers ne sont pas appliqués, pour que cette ligne reste telle quelle",
    }
    lay_06_text_box(text) "LAY-06.text-box" {
        en: "the template's page number ({text}) is in a text box, which Formwork never edits; the page_numbers settings are not applied",
        fr: "Le numéro de page du modèle ({text}) est dans une zone de texte, que Formwork ne modifie jamais ; les réglages page_numbers ne sont pas appliqués",
    }
    lay_07_no_section() "LAY-07.no-section" {
        en: "the template has no section properties, so Formwork cannot tell which footer the body pages show; the page_numbers settings are not applied",
        fr: "Le modèle n’a pas de propriétés de section : Formwork ne peut pas savoir quel pied de page les pages du corps affichent ; les réglages page_numbers ne sont pas appliqués",
    }
    lay_08_custom_replaced(old, new) "LAY-08.custom-replaced" {
        en: "the template's page number `{old}` is replaced by `{new}`, as page_numbers.format asks; its other text is dropped",
        fr: "Le numéro de page du modèle `{old}` est remplacé par `{new}`, comme le demande page_numbers.format ; son autre texte est supprimé",
    }
    lay_12_nested(level) "LAY-12.nested" {
        en: "a level {level} heading inside a quote, an alert or a list gets no page break after it (layout.headings.page_break_after): a break there would split its container",
        fr: "Un titre de niveau {level} dans une citation, une alerte ou une liste n’est pas suivi d’un saut de page (layout.headings.page_break_after) : le saut couperait son conteneur",
    }
    lay_19_label(lang) "LAY-19.label" {
        en: "captions have no label in `{lang}`; they use `Figure`",
        fr: "Les légendes n’ont pas d’étiquette en `{lang}` ; elles utilisent `Figure`",
    }
    lay_19_moved(text) "LAY-19.moved" {
        en: "the caption `{text}` is no longer right after its picture: it is read as a paragraph",
        fr: "La légende `{text}` ne suit plus son image : elle est lue comme un paragraphe",
    }
    lay_19_shape(text) "LAY-19.shape" {
        en: "the caption `{text}` no longer reads as label, number and title: its whole text is the picture's title",
        fr: "La légende `{text}` ne se lit plus comme étiquette, numéro et titre : tout son texte devient le titre de l’image",
    }
    lnk_01_no_heading(url) "LNK-01.no-heading" {
        en: "Link `{url}` matches no heading; the link is kept but leads nowhere",
        fr: "Le lien `{url}` ne correspond à aucun titre ; il est gardé mais ne mène nulle part",
    }
    lnk_01_bookmark(anchor) "LNK-01.bookmark" {
        en: "a link to the bookmark `{anchor}` is not a heading link; kept as text",
        fr: "Un lien vers le signet `{anchor}` ne mène pas à un titre ; il est gardé en texte",
    }
    lnk_08_relative(url) "LNK-08.relative" {
        en: "Link `{url}` points to another Markdown file; it is kept as a relative link",
        fr: "Le lien `{url}` mène à un autre fichier Markdown ; il est gardé en lien relatif",
    }
    lnk_10_script_link(scheme) "LNK-10.script-link" {
        en: "A `{scheme}:` link could run code; its text is kept without the link",
        fr: "Un lien `{scheme}:` pourrait exécuter du code ; son texte est gardé sans le lien",
    }
    lst_03_flattened(depth) "LST-03.flattened" {
        en: "Lists nested more than {depth} levels deep are flattened; their text is kept",
        fr: "Les listes imbriquées sur plus de {depth} niveaux sont aplaties ; leur texte est gardé",
    }
    lst_03_too_deep() "LST-03.too-deep" {
        en: "Lists nested deeper than 9 levels are shown at level 9",
        fr: "Les listes imbriquées sur plus de 9 niveaux sont affichées au niveau 9",
    }
    lst_04_read_apart() "LST-04.read-apart" {
        en: "tables and headings that Word kept outside their list item come back after the list",
        fr: "Des tableaux et des titres que Word a gardés hors de leur élément de liste reviennent après la liste",
    }
    lst_07_typed() "LST-07.typed" {
        en: "a list typed by hand was converted to a real list",
        fr: "Une liste saisie à la main a été convertie en vraie liste",
    }
    mth_02_refused(formula) "MTH-02.refused" {
        en: "Formula `{formula}` cannot become a Word equation; its LaTeX is kept as code",
        fr: "La formule `{formula}` ne peut pas devenir une équation Word ; son LaTeX est gardé en code",
    }
    mth_02_refused_theme(formula) "MTH-02.refused-theme" {
        en: "Formula `{formula}` cannot be typeset in the theme output; its LaTeX is kept as code",
        fr: "La formule `{formula}` ne peut pas être composée dans la sortie par thème ; son LaTeX est gardé en code",
    }
    mth_03_as_text(count, first) "MTH-03.as-text" {
        en: "Word equations that cannot be read as LaTeX are kept as text: {count}, the first one `{first}`",
        fr: "Équations Word illisibles en LaTeX gardées en texte : {count}, la première `{first}`",
    }
    mth_04_field(key, formula) "MTH-04.field" {
        en: "Field `{key}` shows the formula `{formula}` as LaTeX text: a field cannot hold a Word equation",
        fr: "Le champ `{key}` affiche la formule `{formula}` en texte LaTeX : un champ ne peut pas contenir d’équation Word",
    }
    mth_04_title(formula) "MTH-04.title" {
        en: "The title taken from the first heading shows the formula `{formula}` as LaTeX text: a field cannot hold a Word equation",
        fr: "Le titre repris du premier titre affiche la formule `{formula}` en texte LaTeX : un champ ne peut pas contenir d’équation Word",
    }
    mth_05_unchecked(equation, latex) "MTH-05.unchecked" {
        en: "Word equation `{equation}` was read as `{latex}`, which gives a different equation: check the formula",
        fr: "L’équation Word `{equation}` a été lue `{latex}`, qui donne une autre équation : vérifiez la formule",
    }
    mer_01_alt(kind) "MER-01.alt" {
        en: "Mermaid diagram ({kind})",
        fr: "Diagramme Mermaid ({kind})",
    }
    mer_01_cropped(diagram) "MER-01.cropped" {
        en: "Mermaid diagram `{diagram}` was cropped in Word: the crop is lost, its whole source comes back",
        fr: "Le diagramme Mermaid `{diagram}` a été rogné dans Word : le rognage est perdu, toute sa source revient",
    }
    mer_01_changed(diagram) "MER-01.changed" {
        en: "Mermaid diagram `{diagram}` was changed or removed in Word: its source is dropped, and a changed picture comes back as an image",
        fr: "Le diagramme Mermaid `{diagram}` a été modifié ou supprimé dans Word : sa source est abandonnée, et une image modifiée revient comme image",
    }
    mer_01_resized(diagram) "MER-01.resized" {
        en: "Mermaid diagram `{diagram}` was resized in Word: the size is lost, its whole source comes back",
        fr: "Le diagramme Mermaid `{diagram}` a été redimensionné dans Word : cette taille est perdue, toute sa source revient",
    }
    mer_01_placed(diagram) "MER-01.placed" {
        en: "Mermaid diagram `{diagram}` shares its paragraph with other content, or sits in a heading or a table cell, in Word: it comes back as an image and its source is dropped",
        fr: "Le diagramme Mermaid `{diagram}` partage son paragraphe avec un autre contenu, ou se trouve dans un titre ou une cellule de tableau, dans Word : il revient comme image et sa source est abandonnée",
    }
    mer_02_syntax(number, diagram, detail) "MER-02.syntax" {
        en: "Mermaid diagram {number} (`{diagram}`) has a syntax error and is kept as code: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) a une erreur de syntaxe et est gardé en code : {detail}",
    }
    mer_02_unknown_type(number, diagram, detail) "MER-02.unknown-type" {
        en: "Mermaid diagram {number} (`{diagram}`) has no known diagram type and is kept as code: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) n’a pas de type de diagramme connu et est gardé en code : {detail}",
    }
    mer_02_budget(number, diagram, detail) "MER-02.budget" {
        en: "Mermaid diagram {number} (`{diagram}`) is too large to draw and is kept as code: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) est trop grand pour être dessiné et est gardé en code : {detail}",
    }
    mer_02_deadline(number, diagram, detail) "MER-02.deadline" {
        en: "Mermaid diagram {number} (`{diagram}`) took too long to draw and is kept as code: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) a pris trop de temps à dessiner et est gardé en code : {detail}",
    }
    mer_02_helper(number, diagram, detail) "MER-02.helper" {
        en: "Mermaid diagram {number} (`{diagram}`) is kept as code, as the diagram helper of Formwork could not run: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) est gardé en code, car l’outil de dessin des diagrammes de Formwork n’a pas pu s’exécuter : {detail}",
    }
    mer_02_version(number, diagram, detail) "MER-02.version" {
        en: "Mermaid diagram {number} (`{diagram}`) is kept as code, as the diagram helper is another version of Formwork: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) est gardé en code, car l’outil de dessin des diagrammes est une autre version de Formwork : {detail}",
    }
    mer_02_other(number, diagram, detail) "MER-02.other" {
        en: "Mermaid diagram {number} (`{diagram}`) cannot be drawn and is kept as code: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) ne peut pas être dessiné et est gardé en code : {detail}",
    }
    mer_02_small_text(number, diagram, size) "MER-02.small-text" {
        en: "Mermaid diagram {number} (`{diagram}`) is scaled down to fit the page: its text is about {size} pt",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) est réduit pour tenir dans la page : son texte fait environ {size} pt",
    }
    mer_03_font_not_found(family) "MER-03.font-not-found" {
        en: "The template font {family} is not installed: the text of the Mermaid diagrams is drawn as outlines of Liberation Sans",
        fr: "La police {family} du modèle n’est pas installée : le texte des diagrammes Mermaid est dessiné en contours de Liberation Sans",
    }
    mer_03_font_unusable(family) "MER-03.font-unusable" {
        en: "The template font {family} is installed, but it has no upright regular face that is the first face of its file: the text of the Mermaid diagrams is drawn as outlines of Liberation Sans",
        fr: "La police {family} du modèle est installée, mais aucun style droit et normal n’est le premier de son fichier : le texte des diagrammes Mermaid est dessiné en contours de Liberation Sans",
    }
    mer_03_no_font() "MER-03.no-font" {
        en: "The template names no body font: the text of the Mermaid diagrams is drawn as outlines of Liberation Sans",
        fr: "Le modèle ne nomme pas de police pour le corps du texte : le texte des diagrammes Mermaid est dessiné en contours de Liberation Sans",
    }
    mer_03_note(number, diagram, detail) "MER-03.note" {
        en: "Mermaid diagram {number} (`{diagram}`) is not drawn as asked: {detail}",
        fr: "Le diagramme Mermaid {number} (`{diagram}`) n’est pas dessiné comme demandé : {detail}",
    }
    pdf_10_engine_unused(engine) "PDF-10.engine-unused" {
        en: "the PDF engine {engine} has no effect: this conversion makes no PDF",
        fr: "Le moteur PDF {engine} n’a aucun effet : cette conversion ne fait pas de PDF",
    }
    pdf_10_options_unused(options) "PDF-10.options-unused" {
        en: "these options have no effect on a Word document, which converts as it is: {options}",
        fr: "Ces options n’ont aucun effet sur un document Word, converti tel quel : {options}",
    }
    pdf_14_variable_font(family) "PDF-14.variable-font" {
        en: "the font {family} is installed only as a variable font, whose bold ONLYOFFICE prints as regular; install its static fonts, or choose another PDF engine",
        fr: "La police {family} n’est installée qu’en police variable, dont ONLYOFFICE imprime le gras comme du normal ; installez ses polices statiques, ou choisissez un autre moteur PDF",
    }
    pdf_15_toc_not_updated() "PDF-15.toc-not-updated" {
        en: "ONLYOFFICE could not work out the page numbers of the table of contents: they stay as the document stores them, empty in a document Formwork wrote; choose Word or LibreOffice for page numbers",
        fr: "ONLYOFFICE n’a pas pu établir les numéros de page de la table des matières : ils restent ceux que le document contient, vides dans un document écrit par Formwork ; choisissez Word ou LibreOffice pour avoir les numéros",
    }
    pdf_15_fields_not_updated() "PDF-15.fields-not-updated" {
        en: "ONLYOFFICE does not update page references outside the table of contents, nor tables of figures: they show the numbers the document stores; choose Word or LibreOffice to update them",
        fr: "ONLYOFFICE ne met pas à jour les renvois de page hors de la table des matières, ni les tables des illustrations : ils montrent les numéros que le document contient ; choisissez Word ou LibreOffice pour les mettre à jour",
    }
    pdf_17_toc_pages_moved() "PDF-17.toc-pages-moved" {
        en: "the page numbers of the table of contents still moved pages after three ONLYOFFICE passes: some entries may be one page off; choose Word or LibreOffice for exact page numbers",
        fr: "Les numéros de page de la table des matières déplacent encore des pages après trois passes d’ONLYOFFICE : certaines entrées peuvent être décalées d’une page ; choisissez Word ou LibreOffice pour des numéros exacts",
    }
    pdf_16_stale_list() "PDF-16.stale-list" {
        en: "a font installed since ONLYOFFICE last started is missing from its font list, so its PDFs show another font in its place; Formwork starts the app hidden to refresh the list before a PDF, or open the app once",
        fr: "Une police installée depuis le dernier démarrage d’ONLYOFFICE manque dans sa liste de polices, donc ses PDF affichent une autre police à sa place ; Formwork démarre l’app en arrière-plan pour actualiser la liste avant un PDF, ou ouvrez l’app une fois",
    }
    pdf_16_app_running() "PDF-16.app-running" {
        en: "a font installed since ONLYOFFICE last started is missing from its font list, and the app is running, so Formwork left it alone: the PDF may show another font in its place; quit the app and convert again",
        fr: "Une police installée depuis le dernier démarrage d’ONLYOFFICE manque dans sa liste de polices, et l’app est ouverte, donc Formwork n’y a pas touché : le PDF peut afficher une autre police à sa place ; quittez l’app et convertissez de nouveau",
    }
    pdf_16_not_refreshed() "PDF-16.not-refreshed" {
        en: "a font installed since ONLYOFFICE last started is missing from its font list, and starting the app did not add it in time: the PDF may show another font in its place; open the app once, then convert again",
        fr: "Une police installée depuis le dernier démarrage d’ONLYOFFICE manque dans sa liste de polices, et le démarrage de l’app ne l’y a pas ajoutée à temps : le PDF peut afficher une autre police à sa place ; ouvrez l’app une fois, puis convertissez de nouveau",
    }
    pdf_16_no_hidden_start() "PDF-16.no-hidden-start" {
        en: "a font installed since ONLYOFFICE last started is missing from its font list, and Formwork cannot start the app without a window here: the PDF may show another font in its place; install xvfb (the Xvfb command), or open the app once, then convert again",
        fr: "Une police installée depuis le dernier démarrage d’ONLYOFFICE manque dans sa liste de polices, et Formwork ne peut pas démarrer l’app sans fenêtre ici : le PDF peut afficher une autre police à sa place ; installez xvfb (la commande Xvfb), ou ouvrez l’app une fois, puis convertissez de nouveau",
    }
    prf_01_misnamed(path, id, file) "PRF-01.misnamed" {
        en: "skipped profile file {path}: its id is {id}, so the file must be named {file}",
        fr: "Fichier de profil {path} ignoré : son identifiant est {id}, le fichier doit donc s’appeler {file}",
    }
    prf_01_unreadable(path, error) "PRF-01.unreadable" {
        en: "skipped profile file {path}: {error}",
        fr: "Fichier de profil {path} ignoré : {error}",
    }
    prf_02_missing_key(pattern, key) "PRF-02.missing-key" {
        en: "output name pattern {pattern} needs `{key}`, which has no value; the output is named after the input",
        fr: "Le nom de sortie {pattern} demande `{key}`, qui n’a pas de valeur ; la sortie prend le nom du fichier d’entrée",
    }
    prf_02_empty_value(pattern, key) "PRF-02.empty-value" {
        en: "output name pattern {pattern}: `{key}` has no letter or digit once cleaned; the output is named after the input",
        fr: "Le nom de sortie {pattern} : `{key}` n’a ni lettre ni chiffre une fois nettoyé ; la sortie prend le nom du fichier d’entrée",
    }
    prf_02_empty_name(pattern) "PRF-02.empty-name" {
        en: "output name pattern {pattern} gives an empty file name once cleaned; the output is named after the input",
        fr: "Le nom de sortie {pattern} donne un nom de fichier vide une fois nettoyé ; la sortie prend le nom du fichier d’entrée",
    }
    prf_02_malformed_pattern(pattern) "PRF-02.malformed-pattern" {
        en: "output name pattern {pattern} has a `{` without its `}` or an empty `{}` key; the text is used as it is",
        fr: "Le nom de sortie {pattern} a une `{` sans sa `}` ou une clé `{}` vide ; le texte est utilisé tel quel",
    }
    prf_03_missing_lang(id, lang, default) "PRF-03.missing-lang" {
        en: "profile {id} has no {lang} variant; its {default} variant is used",
        fr: "Le profil {id} n’a pas de variante {lang} ; sa variante {default} est utilisée",
    }
    prf_04_default_removed(id, removed, default) "PRF-04.default-removed" {
        en: "the {removed} variant was the default of profile {id}; {default} is the default now",
        fr: "La variante {removed} était celle par défaut du profil {id} ; c’est maintenant {default}",
    }
    prf_05_previews(id, lang, reason) "PRF-05.previews" {
        en: "profile {id}: the preview images of its {lang} variant cannot be read ({reason}) and are left out; render them again",
        fr: "Profil {id} : les aperçus de sa variante {lang} sont illisibles ({reason}) et sont ignorés ; générez-les de nouveau",
    }
    prf_06_newer_format(path) "PRF-06.newer-format" {
        en: "skipped profile {path}: it needs a later Formwork",
        fr: "Profil {path} ignoré : il demande une version plus récente de Formwork",
    }
    prf_07_unsafe_entry(id, name) "PRF-07.unsafe-entry" {
        en: "profile {id}: the file {name} in its package has an unsafe path and is left out",
        fr: "Profil {id} : le fichier {name} de son paquet a un chemin non sûr et est ignoré",
    }
    prf_07_too_many(id, count, limit) "PRF-07.too-many" {
        en: "profile {id}: {count} theme files are left out: a profile keeps at most {limit}",
        fr: "Profil {id} : {count} fichiers de thème sont omis : un profil en garde au plus {limit}",
    }
    prf_07_too_large(id, name, limit) "PRF-07.too-large" {
        en: "profile {id}: the file {name} in its package is left out, as the files this Formwork does not know would take more than {limit} MB",
        fr: "Profil {id} : le fichier {name} de son paquet est ignoré, car les fichiers que cette version de Formwork ne connaît pas dépasseraient {limit} Mo",
    }
    prf_07_package_too_large(path, limit) "PRF-07.package-too-large" {
        en: "skipped profile {path}: its package is larger than {limit} MB",
        fr: "Profil {path} ignoré : son paquet dépasse {limit} Mo",
    }
    prf_08_theme_pdf(id, lang, engine) "PRF-08.theme-pdf" {
        en: "profile {id} has no Word template for {lang}: the PDF is made from its theme, not with {engine}",
        fr: "Le profil {id} n’a pas de modèle Word pour {lang} : le PDF est fait d’après son thème, et non avec {engine}",
    }
    prf_09_theme_engine(id, lang) "PRF-09.theme-engine" {
        en: "profile {id}: options.pdf_engine of its {lang} variant asks for the theme, which a profile option cannot do; it is ignored and goes at the next save; set `theme: { pdf: default }` on the variant instead",
        fr: "Profil {id} : options.pdf_engine de sa variante {lang} demande le thème, ce qu’une option de profil ne peut pas faire ; elle est ignorée et disparaîtra au prochain enregistrement ; indiquez plutôt `theme: { pdf: default }` dans la variante",
    }
    prf_09_onlyoffice_engine(id, lang) "PRF-09.onlyoffice-engine" {
        en: "profile {id}: options.pdf_engine of its {lang} variant is onlyoffice, which a profile option cannot be since Formwork 4.9 cannot read it; it is ignored and goes at the next save; choose ONLYOFFICE for the conversion (`--pdf-engine onlyoffice`, MCP `pdf_engine` or the app's Settings)",
        fr: "Profil {id} : options.pdf_engine de sa variante {lang} vaut onlyoffice, ce qu’une option de profil ne peut pas valoir car Formwork 4.9 ne sait pas le lire ; elle est ignorée et disparaîtra au prochain enregistrement ; choisissez ONLYOFFICE pour la conversion (`--pdf-engine onlyoffice`, `pdf_engine` du MCP ou les Réglages de l’app)",
    }
    prf_10_near_limit(id, size, limit) "PRF-10.near-limit" {
        en: "profile {id}: its theme files and kept originals take {size} MB of the {limit} MB a profile keeps; past that, Formwork 4.0 leaves files out",
        fr: "Profil {id} : ses fichiers de thème et ses originaux en gardent {size} Mo sur les {limit} Mo qu’un profil conserve ; au-delà, Formwork 4.0 omet des fichiers",
    }
    prf_11_original_missing(id, lang) "PRF-11.original-missing" {
        en: "profile {id}: the original template of its {lang} variant is missing or belongs to another language; the variant has none",
        fr: "Profil {id} : le modèle d’origine de sa variante {lang} est absent ou appartient à une autre langue ; la variante n’en a pas",
    }
    prf_11_template_unmarked(id, lang) "PRF-11.template-unmarked" {
        en: "profile {id}: the template of its {lang} variant was replaced without its marks (by Formwork 4.0); it becomes the variant's original",
        fr: "Profil {id} : le modèle de sa variante {lang} a été remplacé sans ses marques (par Formwork 4.0) ; il devient le modèle d’origine de la variante",
    }
    prf_12_field_unplaced(id, lang, key) "PRF-12.field-unplaced" {
        en: "profile {id}: the field {key} of its {lang} variant has no place in the Word template and is disabled",
        fr: "Profil {id} : le champ {key} de sa variante {lang} n’a pas d’emplacement dans le modèle Word et est désactivé",
    }
    prf_13_template_damaged(id, lang, path) "PRF-13.template-damaged" {
        en: "profile {id}: the Word template {path} of its {lang} variant is damaged in the package; replace it (profile template replace) or import the profile again",
        fr: "Profil {id} : le modèle Word {path} de sa variante {lang} est endommagé dans le paquet ; remplacez-le (profile template replace) ou importez de nouveau le profil",
    }
    quo_01_nested() "QUO-01.nested" {
        en: "nested quotes were flattened into one quote",
        fr: "Les citations imbriquées ont été réunies en une seule citation",
    }
    quo_02_in_list() "QUO-02.in-list" {
        en: "a quote inside a list item is not restored",
        fr: "Une citation dans un élément de liste n’est pas restituée",
    }
    quo_04_custom_title() "QUO-04.custom-title" {
        en: "Custom alert titles are not GitHub syntax; the title becomes bold text",
        fr: "Un titre d’alerte personnalisé n’est pas de la syntaxe GitHub ; le titre devient du texte en gras",
    }
    quo_04_unknown_type(name) "QUO-04.unknown-type" {
        en: "Unknown alert type `{name}` becomes a NOTE",
        fr: "Le type d’alerte inconnu `{name}` devient NOTE",
    }
    quo_05_read_apart() "QUO-05.read-apart" {
        en: "blocks that Word kept outside their alert or quote come back after it",
        fr: "Des blocs que Word a gardés hors de leur alerte ou citation reviennent après elle",
    }
    smp_01_comment() "SMP-01.comment" {
        en: "HTML comments are left out of the PDF made from the theme",
        fr: "Les commentaires HTML sont omis du PDF fait d’après le thème",
    }
    smp_02_remote_image(src) "SMP-02.remote-image" {
        en: "Remote image `{src}` is not fetched: its alt text and a link to it stand in its place",
        fr: "L’image distante `{src}` n’est pas téléchargée : son texte de remplacement et un lien vers elle la remplacent",
    }
    smp_03_font(font, fallback) "SMP-03.font" {
        en: "Font {font} is not available: {fallback} is used instead",
        fr: "La police {font} n’est pas disponible : {fallback} la remplace",
    }
    smp_04_unknown_key(id, key) "SMP-04.unknown-key" {
        en: "profile {id}: the theme setting `{key}` is unknown to this Formwork; it is kept but has no effect",
        fr: "Profil {id} : le réglage de thème `{key}` est inconnu de cette version de Formwork ; il est gardé mais sans effet",
    }
    smp_05_profile_ignored(profile, theme) "SMP-05.profile-ignored" {
        en: "the document names profile {profile}, but the conversion uses the built-in theme {theme}",
        fr: "Le document désigne le profil {profile}, mais la conversion utilise le thème intégré {theme}",
    }
    smp_07_page_fonts(detail) "SMP-07.page-fonts" {
        en: "The fonts of the web page could not be embedded, so it names them and shows the reader's own: {detail}",
        fr: "Les polices de la page web n’ont pas pu y être intégrées : elle les nomme et s’affiche avec celles du lecteur : {detail}",
    }
    smp_08_script(characters) "SMP-08.script" {
        en: "Some characters have no font on this computer ({characters}): they show as empty boxes in the PDF made from the theme",
        fr: "Des caractères n’ont aucune police sur cet ordinateur ({characters}) : ils apparaissent comme des cases vides dans le PDF fait d’après le thème",
    }
    smp_09_typst(detail) "SMP-09.typst" {
        en: "Typst, making the PDF from the theme: {detail}",
        fr: "Typst, en faisant le PDF d’après le thème : {detail}",
    }
    smp_11_unsafe_link(scheme) "SMP-11.unsafe-link" {
        en: "A `{scheme}:` link is left out of the web page, as it could run code; its text is kept",
        fr: "Un lien `{scheme}:` est omis de la page web, car il pourrait exécuter du code ; son texte est gardé",
    }
    smp_15_token(token) "SMP-15.token" {
        en: "A theme text (header, footer, notice, cover note or closing text) names `{token}`, which is no field or front matter key of the document: it shows nothing there",
        fr: "Un texte du thème (en-tête, pied de page, mention, note de garde ou texte de fin) cite `{token}`, qui n’est ni un champ ni une clé de l’en-tête du document : il n’y affiche rien",
    }
    smp_14_not_text(key) "SMP-14.not-text" {
        en: "The front matter key `{key}` holds a mapping or nested lists, which the theme cannot show: it is left out of the theme outputs",
        fr: "La clé `{key}` de l’en-tête contient un dictionnaire ou des listes imbriquées, que le thème ne sait pas afficher : elle est omise des sorties du thème",
    }
    smp_13_sidenotes() "SMP-13.sidenotes" {
        en: "Some margin notes of the PDF made from the theme did not fit beside their text: they are printed after it",
        fr: "Des notes en marge du PDF fait d’après le thème ne tenaient pas à côté de leur texte : elles sont imprimées après lui",
    }
    smp_18_unknown_notice() "SMP-18.unknown-notice" {
        en: "The profile's custom Typst raised a notice Formwork does not know: it is left out",
        fr: "Le Typst personnalisé du profil a émis une remarque inconnue de Formwork : elle est omise",
    }
    smp_16_missing(id, file) "SMP-16.missing" {
        en: "profile {id}: the theme names {file}, which the profile does not hold: that setting has no effect",
        fr: "Profil {id} : le thème cite {file}, que le profil ne contient pas : ce réglage est sans effet",
    }
    smp_16_logo(file, detail) "SMP-16.logo" {
        en: "The theme logo {file} cannot be shown ({detail}): it is left out",
        fr: "Le logo du thème {file} ne peut pas être affiché ({detail}) : il est omis",
    }
    smp_12_light_only(theme, setting) "SMP-12.light-only" {
        en: "The theme {theme} has light colours only: `{setting}` is ignored in the web page",
        fr: "Le thème {theme} n’a que des couleurs claires : `{setting}` est ignoré dans la page web",
    }
    smp_19_english_words(lang, words) "SMP-19.english-words" {
        en: "{lang}: no built-in theme words; English used for {words}: set them in the profile's theme words",
        fr: "{lang} : aucun mot de thème intégré ; l’anglais est utilisé pour {words} : définissez-les dans les mots du thème du profil",
    }
    smp_20_not_inline(slot) "SMP-20.not-inline" {
        en: "The theme text `{slot}` holds a picture, raw HTML or a block (heading, list, table), which it cannot show: that part shows as plain text",
        fr: "Le texte de thème `{slot}` contient une image, du HTML brut ou un bloc (titre, liste, tableau), qu’il ne peut pas afficher : cette partie apparaît en texte simple",
    }
    tbl_01_footnote() "TBL-01.footnote" {
        en: "A footnote in a table kept as HTML is dropped: an HTML table cannot hold footnotes",
        fr: "Une note de bas de page dans un tableau gardé en HTML est supprimée : un tableau HTML ne peut pas contenir de notes",
    }
    tbl_01_html() "TBL-01.html" {
        en: "a table with nested tables or lists in its cells was kept as HTML; those cells keep their text only",
        fr: "Un tableau avec des tableaux imbriqués ou des listes dans ses cellules a été gardé en HTML ; ces cellules ne gardent que leur texte",
    }
    tbl_04_no_header() "TBL-04.no-header" {
        en: "a table without a header row uses its first row as header",
        fr: "Un tableau sans ligne d’en-tête prend sa première ligne comme en-tête",
    }
    tbl_06_widths(count) "TBL-06.widths" {
        en: "Column widths set in the document are dropped, as Markdown has none: the next conversion works them out again; tables concerned: {count}",
        fr: "Les largeurs de colonnes définies dans le document sont perdues, car le Markdown n’en a pas : la prochaine conversion les recalculera ; tableaux concernés : {count}",
    }
    tbl_08_extra_cells(columns) "TBL-08.extra-cells" {
        en: "A row has more cells than the header; the table gets {columns} columns",
        fr: "Une ligne a plus de cellules que l’en-tête ; le tableau aura {columns} colonnes",
    }
    tbl_09_columns(columns) "TBL-09.columns" {
        en: "A table is far too large for its content: only its first {columns} columns are kept, the most Word allows, and the text of the others is dropped",
        fr: "Un tableau est bien trop grand pour son contenu : seules ses {columns} premières colonnes sont gardées, le maximum de Word, et le texte des autres est supprimé",
    }
    tbl_09_skipped() "TBL-09.skipped" {
        en: "A table row skips more columns than any table has; its cells now start at the first column",
        fr: "Une ligne de tableau saute plus de colonnes qu’aucun tableau n’en a ; ses cellules commencent maintenant à la première colonne",
    }
    tbl_09_span() "TBL-09.span" {
        en: "A cell span overlaps another cell, passes the last row or is larger than a table can hold; it is shortened",
        fr: "Une fusion de cellules chevauche une autre cellule, dépasse la dernière ligne ou est plus grande qu’un tableau ne le permet ; elle est raccourcie",
    }
    tbl_09_unmerged() "TBL-09.unmerged" {
        en: "The merged cells of a table cover far more cells than it holds; they are split, and the cells next to them may move to other columns",
        fr: "Les cellules fusionnées d’un tableau couvrent bien plus de cellules qu’il n’en contient ; elles sont séparées, et leurs voisines peuvent changer de colonne",
    }
    tpl_01_not_found(target, key) "TPL-01.not-found" {
        en: "{target} not found in the template; field {key} not filled",
        fr: "{target} introuvable dans le modèle ; le champ {key} n’est pas rempli",
    }
    tpl_01_required_empty(key, target) "TPL-01.required-empty" {
        en: "required field {key} has no value; {target} keeps its template text",
        fr: "Le champ obligatoire {key} n’a pas de valeur ; {target} garde le texte du modèle",
    }
    tpl_06_not_found(target, key) "TPL-06.not-found" {
        en: "{target} not found in the template; field {key} not filled",
        fr: "{target} introuvable dans le modèle ; le champ {key} n’est pas rempli",
    }
    tpl_06_required_empty(key, target) "TPL-06.required-empty" {
        en: "required field {key} has no value; {target} keeps its template text",
        fr: "Le champ obligatoire {key} n’a pas de valeur ; {target} garde le texte du modèle",
    }
    tpl_06_not_an_option(text, target) "TPL-06.not-an-option" {
        en: "{text} is not an option of {target}; boxes left as they are",
        fr: "{text} n’est pas une option de {target} ; les cases restent telles quelles",
    }
    tpl_07_no_header(header) "TPL-07.no-header" {
        en: "version table header {header} not found; history not written",
        fr: "En-tête du tableau des versions {header} introuvable ; l’historique n’est pas écrit",
    }
    tpl_08_no_sample_row() "TPL-08.no-sample-row" {
        en: "the version table has no sample row; history rows copy the header row",
        fr: "Le tableau des versions n’a pas de ligne d’exemple ; les lignes de l’historique copient la ligne d’en-tête",
    }
    tpl_09_bookmark_order(bookmark) "TPL-09.bookmark-order" {
        en: "the {bookmark} bookmark ends before it starts; body.start used instead",
        fr: "Le signet {bookmark} finit avant de commencer ; body.start est utilisé à la place",
    }
    tpl_09_replace_all() "TPL-09.replace-all" {
        en: "no body marker and no table of contents; body.start replace-all proposed",
        fr: "Ni marqueur de corps ni table des matières ; body.start replace-all est proposé",
    }
    tpl_10_toc_layout() "TPL-10.toc-layout" {
        en: "the template TOC has an unusual layout; its entries are kept as they are",
        fr: "La table des matières du modèle a une mise en page inhabituelle ; ses entrées restent telles quelles",
    }
    tpl_14_other_languages(styles, lang) "TPL-14.other-languages" {
        en: "styles of the template proof their text in another language than {lang}: {styles}; the variant option align_proofing proofs them in the document's language",
        fr: "Des styles du modèle vérifient leur texte dans une autre langue que {lang} : {styles} ; l’option de variante align_proofing les vérifie dans la langue du document",
    }
    tpl_14_no_region(lang) "TPL-14.no-region" {
        en: "Word cannot proof in the language {lang} without a region, and Formwork knows none for it; the template's proofing language is kept",
        fr: "Word ne peut pas corriger la langue {lang} sans région, et Formwork n’en connaît aucune pour elle ; la langue de correction du modèle est gardée",
    }
    tpl_19_binding_dropped(name) "TPL-19.binding-dropped" {
        en: "content control {name} is bound to data that could not be updated; the binding is removed so Word shows the new value",
        fr: "Le contrôle de contenu {name} est lié à des données qui n’ont pas pu être mises à jour ; la liaison est supprimée pour que Word affiche la nouvelle valeur",
    }
    tpl_15_style(name) "TPL-15.style" {
        en: "The template has no `{name}` style; the Formwork default is added",
        fr: "Le modèle n’a pas de style `{name}` ; celui de Formwork est ajouté",
    }
    tpl_15_no_styles() "TPL-15.no-styles" {
        en: "The template has no styles part; one made of the Formwork defaults is added",
        fr: "Le modèle n’a pas de partie de styles ; une partie faite des styles par défaut de Formwork est ajoutée",
    }
    tpl_15_numbered_list() "TPL-15.numbered-list" {
        en: "The template has no numbered list numbering; the Formwork default is added",
        fr: "Le modèle n’a pas de numérotation pour les listes numérotées ; celle de Formwork est ajoutée",
    }
    tpl_15_bulleted_list() "TPL-15.bulleted-list" {
        en: "The template has no bulleted list numbering; the Formwork default is added",
        fr: "Le modèle n’a pas de numérotation pour les listes à puces ; celle de Formwork est ajoutée",
    }
    tpl_16_restyle(styles) "TPL-16.restyle" {
        en: "sample paragraphs restyle {styles} in generated documents (styles_from_samples)",
        fr: "Les paragraphes d’exemple changent les styles {styles} dans les documents générés (styles_from_samples)",
    }
    tpl_16_unknown_numbering(numbering) "TPL-16.unknown-numbering" {
        en: "sample numbering {numbering} is not defined and is left out",
        fr: "La numérotation d’exemple {numbering} n’est pas définie ; elle est ignorée",
    }
    tpl_16_restyle_and_numbering(styles, numbering) "TPL-16.restyle-and-numbering" {
        en: "sample paragraphs restyle {styles} in generated documents (styles_from_samples); sample numbering {numbering} is not defined and is left out",
        fr: "Les paragraphes d’exemple changent les styles {styles} dans les documents générés (styles_from_samples) ; la numérotation d’exemple {numbering} n’est pas définie, elle est ignorée",
    }
    tpl_20_no_place(key) "TPL-20.no-place" {
        en: "field {key}: the new Word template has no place for it; the field is disabled and keeps its settings",
        fr: "Champ {key} : le nouveau modèle Word n’a pas d’emplacement pour lui ; le champ est désactivé et garde ses réglages",
    }
    tpl_20_lost(key, target) "TPL-20.lost" {
        en: "field {key}: the new template has no {target}; the field is disabled and keeps its target",
        fr: "Champ {key} : le nouveau modèle n’a pas {target} ; le champ est désactivé et garde son emplacement",
    }
    tpl_20_no_target(key, target) "TPL-20.no-target" {
        en: "field {key}: the template has no {target}, so the field writes nowhere; give it another place",
        fr: "Champ {key} : le modèle n’a pas {target}, donc le champ n’écrit nulle part ; donnez-lui un autre emplacement",
    }
    tpl_21_no_toc(lang) "TPL-21.no-toc" {
        en: "the new template of the {lang} variant has no table of contents, but the profile starts the body after it: previews and conversions fail until you choose another template or change where the body starts",
        fr: "Le nouveau modèle de la variante {lang} n’a pas de table des matières, mais le profil fait commencer le corps après elle : les aperçus et les conversions échouent tant que vous ne choisissez pas un autre modèle ou ne changez pas l’endroit où commence le corps",
    }
    tpl_21_no_marker(lang, tag, text) "TPL-21.no-marker" {
        en: "the new template of the {lang} variant has no body marker (a content control tagged {tag} or a {text} paragraph), but the profile starts the body there: previews and conversions fail until you choose another template or change where the body starts",
        fr: "Le nouveau modèle de la variante {lang} n’a pas de marqueur de corps (un contrôle de contenu marqué {tag} ou un paragraphe {text}), mais le profil fait commencer le corps à cet endroit : les aperçus et les conversions échouent tant que vous ne choisissez pas un autre modèle ou ne changez pas l’endroit où commence le corps",
    }
    tpl_21_no_heading(lang) "TPL-21.no-heading" {
        en: "the new template of the {lang} variant has no Heading 1 paragraph, but the profile starts the body at the first one: previews and conversions fail until you choose another template or change where the body starts",
        fr: "Le nouveau modèle de la variante {lang} n’a pas de paragraphe Titre 1, mais le profil fait commencer le corps au premier : les aperçus et les conversions échouent tant que vous ne choisissez pas un autre modèle ou ne changez pas l’endroit où commence le corps",
    }
    tpl_22_matched(key, old, new) "TPL-22.matched" {
        en: "field {key}: the new template has no {old}; the field now writes at the same place, {new}",
        fr: "Champ {key} : le nouveau modèle n’a pas {old} ; le champ écrit maintenant au même endroit, {new}",
    }
    tpl_23_conversion(detail) "TPL-23.conversion" {
        en: "the test document does not convert with this template: {detail}",
        fr: "Le document de test ne se convertit pas avec ce modèle : {detail}",
    }
    tpl_23_read_back(line, expected, found) "TPL-23.read-back" {
        en: "the test document does not come back the same from the Word file: line {line} reads {found} instead of {expected}",
        fr: "Le document de test ne revient pas à l’identique du fichier Word : la ligne {line} donne {found} au lieu de {expected}",
    }
    tpl_24_not_proposed(key) "TPL-24.not-proposed" {
        en: "content control `{key}` holds other controls or is a repeating section; no field is proposed for it",
        fr: "Le contrôle de contenu `{key}` contient d’autres contrôles ou est une section répétée ; aucun champ n’est proposé pour lui",
    }
    tpl_24_not_filled(key) "TPL-24.not-filled" {
        en: "the content control of field `{key}` holds other controls or is a repeating section; it is left as it is, since text there would break the document",
        fr: "Le contrôle de contenu du champ `{key}` contient d’autres contrôles ou est une section répétée ; il reste tel quel, car du texte à cet endroit casserait le document",
    }
    tpl_25_not_in_list(value, key) "TPL-25.not-in-list" {
        en: "{value} is not an item of the drop-down list of field `{key}`; it is written anyway",
        fr: "{value} n’est pas un choix de la liste déroulante du champ `{key}` ; la valeur est écrite quand même",
    }
    tpl_26_date_language(key, lid, lang) "TPL-26.date-language" {
        en: "the date control of field `{key}` is set to the language {lid}, not to the variant's {lang}: dates picked in Word follow {lid}",
        fr: "Le contrôle de date du champ `{key}` est réglé sur la langue {lid}, pas sur celle de la variante ({lang}) : les dates choisies dans Word suivent {lid}",
    }
    tpl_28_inside_control(target, key) "TPL-28.inside-control" {
        en: "the place {target} of field `{key}` is inside a content control of another tool or field; it is not marked",
        fr: "L’emplacement {target} du champ `{key}` est dans un contrôle de contenu d’un autre outil ou d’un autre champ ; il n’est pas marqué",
    }
    tpl_28_repeating(target, key) "TPL-28.repeating" {
        en: "the place {target} of field `{key}` is inside a repeating section; it is not marked",
        fr: "L’emplacement {target} du champ `{key}` est dans une section répétée ; il n’est pas marqué",
    }
    tpl_28_field_boxes(target, key) "TPL-28.field-boxes" {
        en: "the checkbox group {target} of field `{key}` is made of AUTOTEXTLIST fields, which LibreOffice shows with other spacing inside a mark; it is not marked and is still found by its label",
        fr: "Le groupe de cases {target} du champ `{key}` est fait de champs AUTOTEXTLIST, que LibreOffice affiche avec d’autres espacements dans une marque ; il n’est pas marqué et reste trouvé par son libellé",
    }
    tpl_28_split(target, key) "TPL-28.split" {
        en: "the place {target} of field `{key}` spans a field code, a link or a checkbox; it is not marked",
        fr: "L’emplacement {target} du champ `{key}` chevauche un code de champ, un lien ou une case à cocher ; il n’est pas marqué",
    }
    tpl_30_undeclared_prefix(controls) "TPL-30.undeclared-prefix" {
        en: "content controls of the template are bound to data by a path with a prefix their binding does not declare: {controls}; LibreOffice before 24.2 cannot open the documents made from it. Formwork leaves the bindings as they are: declare the prefix, or remove the binding, in the tool that made it",
        fr: "Des contrôles de contenu du modèle sont liés à des données par un chemin dont le préfixe n’est pas déclaré dans leur liaison : {controls} ; LibreOffice avant 24.2 ne peut pas ouvrir les documents faits avec lui. Formwork laisse les liaisons telles quelles : déclarez le préfixe, ou supprimez la liaison, dans l’outil qui l’a créée",
    }
    tpl_31_look(id) "TPL-31.look" {
        en: "text {id}: the runs the new text replaces looked different (bold, italic, another font); it takes the look of the first one",
        fr: "Texte {id} : les portions que le nouveau texte remplace avaient des mises en forme différentes (gras, italique, autre police) ; il prend celle de la première",
    }
    tpl_33_fallback(id) "TPL-33.fallback" {
        en: "text {id}: the copy of its text box that older readers show holds another text, so it keeps its old text",
        fr: "Texte {id} : la copie de sa zone de texte qu’affichent les anciens lecteurs contient un autre texte, donc elle garde son ancien texte",
    }
    tpl_34_accepted(id) "TPL-34.accepted" {
        en: "text {id}: its tracked changes are accepted",
        fr: "Texte {id} : ses modifications suivies sont acceptées",
    }
    tpl_36_untranslated(count, lang, from) "TPL-36.untranslated" {
        en: "{count} fixed texts of the {lang} template are the same as in {from}, so they read as untranslated; edit them as template texts",
        fr: "{count} textes fixes du modèle {lang} sont les mêmes qu’en {from}, donc ils restent à traduire ; modifiez-les comme textes du modèle",
    }
    tpl_37_unusable_section() "TPL-37.unusable-section" {
        en: "the version table's rows are in a repeating section without items, with items that are not one table row each, or beside other rows; the section is left as it is",
        fr: "Les lignes du tableau des versions sont dans une section répétée sans élément, dont les éléments ne sont pas chacun une ligne du tableau, ou à côté d’autres lignes ; la section reste telle quelle",
    }
    tpl_37_date_differs(row, text, picked) "TPL-37.date-differs" {
        en: "row {row} of the version table shows the date {text}, but its date picker holds {picked}; the date shown is kept",
        fr: "La ligne {row} du tableau des versions affiche la date {text}, mais son sélecteur de date contient {picked} ; la date affichée est gardée",
    }
    tpl_37_date_from_picker(row, text, picked) "TPL-37.date-from-picker" {
        en: "row {row} of the version table shows {text}, which does not read as a date; the date its date picker holds, {picked}, is used",
        fr: "La ligne {row} du tableau des versions affiche {text}, qui ne se lit pas comme une date ; la date de son sélecteur de date, {picked}, est utilisée",
    }
    tpl_38_synced(field, old, new) "TPL-38.synced" {
        en: "the copies of the bound field {field} disagree: {new} where it was edited, {old} elsewhere; {new} is used in every copy and in its data store",
        fr: "Les copies du champ lié {field} ne concordent pas : {new} là où il a été modifié, {old} ailleurs ; {new} est utilisé dans chaque copie et dans sa source de données",
    }
    tpl_38_conflict(field, values, kept) "TPL-38.conflict" {
        en: "the bound field {field} was edited to different values: {values}; Formwork cannot tell which is right and uses the first, {kept}, in every copy and in its data store",
        fr: "Le champ lié {field} a été modifié avec des valeurs différentes : {values} ; Formwork ne peut pas savoir laquelle est la bonne et utilise la première, {kept}, dans chaque copie et dans sa source de données",
    }
    tpl_39_repaired(parts) "TPL-39.repaired" {
        en: "the SharePoint properties part {parts} had lost its p:properties root, as an ONLYOFFICE save leaves it, so LibreOffice could not open the file; it is wrapped back in p:properties",
        fr: "La partie de propriétés SharePoint {parts} avait perdu sa racine p:properties, comme la laisse un enregistrement ONLYOFFICE, donc LibreOffice ne pouvait pas ouvrir le fichier ; elle est replacée dans p:properties",
    }
    tpl_39_broken(parts) "TPL-39.broken" {
        en: "the template's SharePoint properties part {parts} has lost its p:properties root, as an ONLYOFFICE save leaves it: LibreOffice cannot open such a file and Word's PDF export stalls on it. Formwork repairs it in every document it makes from the template",
        fr: "La partie de propriétés SharePoint {parts} du modèle a perdu sa racine p:properties, comme la laisse un enregistrement ONLYOFFICE : LibreOffice ne peut pas ouvrir un tel fichier et l’export PDF de Word s’y bloque. Formwork la répare dans chaque document qu’il fait avec ce modèle",
    }
    tpl_40_custom(property) "TPL-40.custom" {
        en: "the property {property} is linked, but it is a custom property, which Word cannot bind to content controls (only DOCPROPERTY fields show it); its places are filled without the link",
        fr: "La propriété {property} est liée, mais c’est une propriété personnalisée, que Word ne peut pas lier à des contrôles de contenu (seuls des champs DOCPROPERTY l’affichent) ; ses emplacements sont remplis sans le lien",
    }
    tpl_40_no_field(property) "TPL-40.no-field" {
        en: "the property {property} is linked, but no enabled field targets prop:{property}; there is nothing to link",
        fr: "La propriété {property} est liée, mais aucun champ actif ne cible prop:{property} ; il n’y a rien à lier",
    }
    tpl_40_no_control(property, key) "TPL-40.no-control" {
        en: "the property {property} is linked, but the value of `{key}` shows in no content control (a text: place cannot be bound; marking the template makes its places content controls); it is filled without the link",
        fr: "La propriété {property} est liée, mais la valeur de `{key}` ne s’affiche dans aucun contrôle de contenu (un emplacement text: ne peut pas être lié ; marquer le modèle fait de ses emplacements des contrôles de contenu) ; elle est remplie sans le lien",
    }
    tpl_40_control(property, control) "TPL-40.control" {
        en: "the content control {control} cannot be linked to the property {property}: it is bound to other data or holds no plain text (a date picker, a checkbox, other controls); it is filled without the link",
        fr: "Le contrôle de contenu {control} ne peut pas être lié à la propriété {property} : il est lié à d’autres données ou ne contient pas de texte simple (un sélecteur de date, une case à cocher, d’autres contrôles) ; il est rempli sans le lien",
    }
    tpl_41_first_item(key, value) "TPL-41.first-item" {
        en: "field `{key}` has several values, but its drop-down list holds one item: it gets the first, {value}",
        fr: "Le champ `{key}` a plusieurs valeurs, mais sa liste déroulante n’en contient qu’une : elle reçoit la première, {value}",
    }
    tpl_41_not_an_option(value, key) "TPL-41.not-an-option" {
        en: "{value} is not one of the options of field `{key}`; it is written anyway",
        fr: "{value} n’est pas une des options du champ `{key}` ; la valeur est écrite quand même",
    }
    tpl_41_no_box(value, target) "TPL-41.no-box" {
        en: "{value} is not an option of {target}; no box is checked for it, the boxes of the other values are",
        fr: "{value} n’est pas une option de {target} ; aucune case n’est cochée pour cette valeur, celles des autres valeurs le sont",
    }
    txt_05_not_reused() "TXT-05.not-reused" {
        en: "the Markdown source of the unchanged blocks could not be kept next to the edited ones; the whole body is canonical Markdown",
        fr: "La source Markdown des blocs inchangés n’a pas pu être gardée à côté des blocs modifiés ; tout le corps est en Markdown canonique",
    }
    txt_09_symbol() "TXT-09.symbol" {
        en: "a symbol character without a Unicode equivalent was dropped",
        fr: "Un caractère de symbole sans équivalent Unicode a été supprimé",
    }
    txt_12_replaced(chars) "TXT-12.replaced" {
        en: "Characters a Word document cannot hold are replaced by U+FFFD: {chars}",
        fr: "Des caractères qu’un document Word ne peut pas contenir sont remplacés par U+FFFD : {chars}",
    }
    wrd_03_text_box() "WRD-03.text-box" {
        en: "text box content was moved into the text as paragraphs",
        fr: "Le contenu des zones de texte a été déplacé dans le texte, en paragraphes",
    }
    wrd_06_hidden() "WRD-06.hidden" {
        en: "hidden text was dropped",
        fr: "Le texte masqué a été supprimé",
    }
    wrd_08_object() "WRD-08.object" {
        en: "an embedded object without a fallback image was dropped",
        fr: "Un objet incorporé sans image de secours a été supprimé",
    }
    wrd_09_no_marker(tag, text) "WRD-09.no-marker" {
        en: "the document has no body marker: a content control tagged {tag} or a {text} paragraph; its whole body is read",
        fr: "Le document n’a pas de marqueur de corps (un contrôle de contenu marqué {tag} ou un paragraphe {text}) ; tout son corps est lu",
    }
    wrd_09_no_toc() "WRD-09.no-toc" {
        en: "the document has no table of contents for body.start after-toc; its whole body is read",
        fr: "Le document n’a pas de table des matières pour body.start after-toc ; tout son corps est lu",
    }
    wrd_09_no_heading() "WRD-09.no-heading" {
        en: "the document has no Heading 1 paragraph for body.start first-heading; its whole body is read",
        fr: "Le document n’a pas de paragraphe Titre 1 pour body.start first-heading ; tout son corps est lu",
    }
    wrd_09_no_body() "WRD-09.no-body" {
        en: "the document has no body; its whole body is read",
        fr: "Le document n’a pas de corps ; tout son contenu est lu",
    }
    wrd_09_profile_missing(id, default) "WRD-09.profile-missing" {
        en: "profile {id} is not installed; read with the {default} profile",
        fr: "Le profil {id} n’est pas installé ; lecture avec le profil {default}",
    }
    // Plain mode reads the fields through the profile's places, with no embedded value to
    // fall back on: a value left out or guessed says so.
    wrd_09_text_fields(fields) "WRD-09.text-fields" {
        en: "the data Formwork stores in the document is missing, so the fields placed in the template text are not read: {fields}",
        fr: "Les données que Formwork enregistre dans le document manquent : les champs placés dans le texte du modèle ne sont donc pas lus : {fields}",
    }
    wrd_09_bad_date(field, value, format) "WRD-09.bad-date" {
        en: "field {field} is left out: {value} is not a date in the format {format}",
        fr: "Le champ {field} est laissé de côté : {value} n’est pas une date au format {format}",
    }
    wrd_09_no_option(field, target) "WRD-09.no-option" {
        en: "field {field} is left out: no option of {target} is checked, so its default applies",
        fr: "Le champ {field} est laissé de côté : aucune option de {target} n’est cochée, donc sa valeur par défaut s’applique",
    }
    wrd_09_several_options(field, target) "WRD-09.several-options" {
        en: "field {field} is left out: several options of {target} are checked",
        fr: "Le champ {field} est laissé de côté : plusieurs options de {target} sont cochées",
    }
    wrd_09_several_values(field, key) "WRD-09.several-values" {
        en: "field {field} is left out: {key} holds one value, but the document shows several",
        fr: "Le champ {field} est laissé de côté : {key} n’accepte qu’une valeur, mais le document en affiche plusieurs",
    }
    wrd_09_conflict(field, key, kept, other) "WRD-09.conflict" {
        en: "field {field} shows different values at several places: {key} takes the first, {kept}, and not {other}",
        fr: "Le champ {field} affiche des valeurs différentes à plusieurs endroits : {key} prend la première, {kept}, et non {other}",
    }
    wrd_09_split(field, key, text, count) "WRD-09.split" {
        en: "field {field}: {text} was read as {count} values for {key}; if one value holds \", \", write it as one value of {key} in the Markdown front matter",
        fr: "Champ {field} : {text} a été lu comme {count} valeurs pour {key} ; si une valeur contient « , », écrivez-la comme une seule valeur de {key} dans l’en-tête du Markdown",
    }
    wrd_09_history_row(row) "WRD-09.history-row" {
        en: "the version table is not read: row {row} under its header has merged cells or does not fit its columns; history is left out",
        fr: "Le tableau des versions n’est pas lu : la ligne {row} sous son en-tête a des cellules fusionnées ou ne correspond pas à ses colonnes ; l’historique est laissé de côté",
    }
    wrd_09_history_date(row, value, format) "WRD-09.history-date" {
        en: "the version table is not read: row {row} under its header has {value}, which is not a date in the format {format}; history is left out",
        fr: "Le tableau des versions n’est pas lu : la ligne {row} sous son en-tête contient {value}, qui n’est pas une date au format {format} ; l’historique est laissé de côté",
    }
    wrd_11_changed(field, key, old, new) "WRD-11.changed" {
        en: "field {field} was changed in Word: {key} goes from {old} to {new}",
        fr: "Le champ {field} a été modifié dans Word : {key} passe de {old} à {new}",
    }
    wrd_11_set(field, key, new) "WRD-11.set" {
        en: "field {field} was filled in Word: {key} is set to {new}",
        fr: "Le champ {field} a été rempli dans Word : {key} prend la valeur {new}",
    }
    wrd_11_emptied(field, key, old) "WRD-11.emptied" {
        en: "field {field} was emptied in Word: {key} ({old}) is removed",
        fr: "Le champ {field} a été vidé dans Word : {key} ({old}) est retiré",
    }
    wrd_11_not_found(field, target) "WRD-11.not-found" {
        en: "field {field} is not read back: {target} was not found",
        fr: "Le champ {field} n’est pas relu : {target} est introuvable",
    }
    wrd_11_text_not_found(field, target) "WRD-11.text-not-found" {
        en: "field {field} is not read back: the text around {target} was not found",
        fr: "Le champ {field} n’est pas relu : le texte autour de {target} est introuvable",
    }
    wrd_11_ambiguous(field, target) "WRD-11.ambiguous" {
        en: "field {field} is not read back: the text around {target} fits several places",
        fr: "Le champ {field} n’est pas relu : le texte autour de {target} correspond à plusieurs endroits",
    }
    wrd_11_no_option(field, target) "WRD-11.no-option" {
        en: "field {field} is not read back: no option of {target} is checked",
        fr: "Le champ {field} n’est pas relu : aucune option de {target} n’est cochée",
    }
    wrd_11_several_options(field, target) "WRD-11.several-options" {
        en: "field {field} is not read back: several options of {target} are checked",
        fr: "Le champ {field} n’est pas relu : plusieurs options de {target} sont cochées",
    }
    wrd_11_bad_date(field, value, format) "WRD-11.bad-date" {
        en: "field {field} is not read back: {value} is not a date in the format {format}; the embedded value is kept",
        fr: "Le champ {field} n’est pas relu : {value} n’est pas une date au format {format} ; la valeur enregistrée est gardée",
    }
    wrd_11_several_values(field, key) "WRD-11.several-values" {
        en: "field {field} is not read back: {key} holds one value, but Word shows several; the embedded value is kept",
        fr: "Le champ {field} n’est pas relu : {key} n’accepte qu’une valeur, mais Word en affiche plusieurs ; la valeur enregistrée est gardée",
    }
    wrd_11_conflict(field, key, kept, other) "WRD-11.conflict" {
        en: "field {field} was edited differently in Word at several places: {key} takes the first, {kept}, and not {other}",
        fr: "Le champ {field} a été modifié différemment dans Word à plusieurs endroits : {key} prend le premier, {kept}, et non {other}",
    }
    wrd_11_split(field, key, text, count) "WRD-11.split" {
        en: "field {field}: {text} was read as {count} values for {key}; if one value holds \", \", write it as one value of {key} in the Markdown front matter",
        fr: "Champ {field} : {text} a été lu comme {count} valeurs pour {key} ; si une valeur contient « , », écrivez-la comme une seule valeur de {key} dans l’en-tête du Markdown",
    }
    wrd_11_toc_removed() "WRD-11.toc-removed" {
        en: "the table of contents was deleted in Word: toc is removed",
        fr: "La table des matières a été supprimée dans Word : toc est retiré",
    }
    wrd_11_untraceable(field, target) "WRD-11.untraceable" {
        en: "field {field}: {target} cannot be found again in the generated document, so a change made to it in Word will not be read back",
        fr: "Champ {field} : {target} est introuvable dans le document généré ; une modification faite dans Word ne sera donc pas relue",
    }
    wrd_11_history_added(versions) "WRD-11.history-added" {
        en: "rows were added to the version table in Word, and history gets them: {versions}",
        fr: "Des lignes ont été ajoutées au tableau des versions dans Word et l’historique les reçoit : {versions}",
    }
    wrd_11_history_edited(versions) "WRD-11.history-edited" {
        en: "rows of the version table were edited in Word, and history follows them: {versions}",
        fr: "Des lignes du tableau des versions ont été modifiées dans Word et l’historique les suit : {versions}",
    }
    wrd_11_history_removed(versions) "WRD-11.history-removed" {
        en: "rows were removed from the version table in Word, and so are their history entries: {versions}",
        fr: "Des lignes ont été retirées du tableau des versions dans Word, et leurs entrées de l’historique aussi : {versions}",
    }
    wrd_11_version_follows(old, new) "WRD-11.version-follows" {
        en: "version {old} is lower than the highest history version {new}: version goes from {old} to {new}",
        fr: "La version {old} est plus basse que la plus haute version de l’historique, {new} : version passe de {old} à {new}",
    }
    wrd_11_version_ahead(version, highest) "WRD-11.version-ahead" {
        en: "version {version} is higher than the highest history version {highest}: it is kept, and history has no entry for it",
        fr: "La version {version} est plus haute que la plus haute version de l’historique, {highest} : elle est gardée, et l’historique n’a pas d’entrée pour elle",
    }
    wrd_11_history_dropped(version, keys) "WRD-11.history-dropped" {
        en: "history entry {version}, removed from the version table in Word, also had {keys}, which the table does not show; they are dropped with it",
        fr: "L’entrée {version} de l’historique, retirée du tableau des versions dans Word, avait aussi {keys}, que le tableau n’affiche pas ; ces valeurs sont retirées avec elle",
    }
    wrd_11_history_not_found() "WRD-11.history-not-found" {
        en: "the version table is not read back: it was not found; history keeps its embedded entries",
        fr: "Le tableau des versions n’est pas relu : il est introuvable ; l’historique garde ses entrées enregistrées",
    }
    wrd_11_history_row(row) "WRD-11.history-row" {
        en: "the version table is not read back: row {row} under its header has merged cells or does not fit its columns; history keeps its embedded entries",
        fr: "Le tableau des versions n’est pas relu : la ligne {row} sous son en-tête a des cellules fusionnées ou ne correspond pas à ses colonnes ; l’historique garde ses entrées enregistrées",
    }
    wrd_11_history_date(row, value, format) "WRD-11.history-date" {
        en: "the version table is not read back: row {row} under its header has {value}, which is not a date in the format {format}; history keeps its embedded entries",
        fr: "Le tableau des versions n’est pas relu : la ligne {row} sous son en-tête contient {value}, qui n’est pas une date au format {format} ; l’historique garde ses entrées enregistrées",
    }
}

#[cfg(test)]
mod tests;

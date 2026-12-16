//! The LibreOffice engine: `soffice` run headless with a private profile, copied from a
//! skeleton when one is kept (PDF-04), and a Basic macro that updates the table of
//! contents before export (PDF-03).

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use formwork_core::{Error, appimage, message};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::Engine;
use crate::found::Found;
use crate::process::{self, Run};
use crate::skeleton::Skeleton;
use crate::workspace::Workspace;

/// The `soffice` the last search found.
static SOFFICE: Found<Option<PathBuf>> = Found::new();

/// The `soffice` program, as the last search found it; searched again when it is gone.
pub(crate) fn find() -> Option<PathBuf> {
    SOFFICE.get(scan, |found| {
        found.as_ref().is_none_or(|path| path.is_file())
    })
}

/// The `soffice` program, looked up now.
pub(crate) fn search() -> Option<PathBuf> {
    SOFFICE.refresh(scan)
}

/// Looks for `soffice`: `$SOFFICE`, else `soffice` on `PATH`, else the default install
/// folder of this OS.
fn scan() -> Option<PathBuf> {
    locate(
        env::var_os("SOFFICE"),
        env::var_os("PATH"),
        &default_locations(),
    )
}

/// The command that installs LibreOffice on this OS, which the `pdf.no-engine` message names.
pub(crate) fn install_command() -> &'static str {
    if cfg!(target_os = "macos") {
        "brew install --cask libreoffice"
    } else if cfg!(windows) {
        "winget install TheDocumentFoundation.LibreOffice"
    } else {
        "sudo apt install libreoffice-writer"
    }
}

/// Where the LibreOffice installer puts `soffice` on this OS.
fn default_locations() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        vec!["/Applications/LibreOffice.app/Contents/MacOS/soffice".into()]
    } else if cfg!(windows) {
        ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(env::var_os)
            .map(|dir| Path::new(&dir).join(r"LibreOffice\program\soffice.exe"))
            .collect()
    } else {
        // Distribution packages, then the libreoffice.org packages (/opt/libreoffice<version>).
        let mut locations = vec![PathBuf::from("/usr/lib/libreoffice/program/soffice")];
        if let Ok(entries) = fs::read_dir("/opt") {
            let mut found: Vec<PathBuf> = entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("libreoffice"))
                .map(|e| e.path().join("program/soffice"))
                .collect();
            found.sort();
            locations.extend(found.into_iter().rev());
        }
        locations
    }
}

/// The first `soffice` of `soffice_env`, the folders of `path_env`, then `defaults`.
fn locate(
    soffice_env: Option<OsString>,
    path_env: Option<OsString>,
    defaults: &[PathBuf],
) -> Option<PathBuf> {
    let program = if cfg!(windows) {
        "soffice.exe"
    } else {
        "soffice"
    };
    let on_path = path_env
        .iter()
        .flat_map(env::split_paths)
        .map(|dir| dir.join(program));
    soffice_env
        .map(PathBuf::from)
        .into_iter()
        .chain(on_path)
        .chain(defaults.iter().cloned())
        .find(|path| path.is_file())
}

/// Exports `docx` to `pdf` with LibreOffice, until `cancelled` says to stop.
pub(crate) fn export(docx: &Path, pdf: &Path, cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
    let soffice = find().ok_or_else(|| Error::Pdf(message::pdf_not_found(Engine::LibreOffice)))?;
    let workspace = Workspace::new(&env::temp_dir(), Engine::LibreOffice)?;
    workspace.copy_in(docx)?;
    let profile = workspace.path().join("profile");
    let status = workspace.path().join("status.txt");

    // The time limit covers both runs. Without a skeleton to copy, a new profile is filled
    // on first start, then kept as the skeleton; the macro goes in afterwards.
    let deadline = Instant::now() + process::TIMEOUT;
    let skeleton = Skeleton::new(&env::temp_dir(), &soffice);
    if !skeleton.copy_to(&profile, workspace.path()) {
        // The first start reads no fonts, so it needs no font file.
        let init = init_args(&profile);
        run(&soffice, init, &None, &workspace, deadline, cancelled)?;
        skeleton.save(&profile);
    }
    let fonts = font_config(&soffice, &skeleton.font_cache(), &workspace)?;
    install_macro(&profile)?;
    let export = export_args(&profile, &workspace.input(), &workspace.output(), &status);
    run(&soffice, export, &fonts, &workspace, deadline, cancelled)?;

    match fs::read_to_string(&status) {
        Ok(text) if text.trim() == "ok" => workspace.deliver(pdf, Engine::LibreOffice),
        Ok(text) => Err(status_error(&text)),
        Err(_) => Err(failed(
            &fs::read_to_string(workspace.log()).unwrap_or_default(),
        )),
    }
}

/// Runs `soffice` with `args` and `fonts` as its fontconfig file (if any), stopping it at
/// `deadline` or when `cancelled` says so.
fn run(
    soffice: &Path,
    args: Vec<String>,
    fonts: &Option<PathBuf>,
    workspace: &Workspace,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<(), Error> {
    let mut command = Command::new(soffice);
    // LibreOffice fails with the libraries of an AppImage (PDF-11).
    appimage::user_environment(&mut command).args(args);
    if let Some(fonts) = fonts {
        command.env("FONTCONFIG_FILE", fonts);
    }
    let limit = deadline.saturating_duration_since(Instant::now());
    match process::run(command, &workspace.log(), limit, cancelled)? {
        Run::Exited { success: true, .. } => Ok(()),
        Run::Exited { output, .. } => Err(failed(&output)),
        Run::TimedOut => Err(Error::Pdf(message::pdf_timeout(
            Engine::LibreOffice,
            process::TIMEOUT.as_secs(),
        ))),
        Run::Cancelled => Err(crate::cancelled_error()),
    }
}

fn failed(detail: &str) -> Error {
    crate::failed(Engine::LibreOffice, detail)
}

/// The error the export macro wrote to its status file.
fn status_error(status: &str) -> Error {
    match status.trim() {
        NOT_OPENED => Error::Pdf(message::pdf_not_opened(Engine::LibreOffice)),
        status => failed(status),
    }
}

/// On macOS, writes the fontconfig file that lets `soffice` see the Mac's fonts (PDF-12) and
/// returns its path. Its font cache lives in the skeleton folder, which keeps it from one
/// export to the next: only the first export builds it. `None` elsewhere, and when the user set `FONTCONFIG_FILE`:
/// their file wins.
fn font_config(
    soffice: &Path,
    cache: &Path,
    workspace: &Workspace,
) -> Result<Option<PathBuf>, Error> {
    if !cfg!(target_os = "macos") || env::var_os("FONTCONFIG_FILE").is_some() {
        return Ok(None);
    }
    let soffice = fs::canonicalize(soffice).unwrap_or_else(|_| soffice.to_path_buf());
    let home = env::var_os("HOME").map(PathBuf::from);
    let path = workspace.path().join("fonts.conf");
    fs::write(&path, fonts_conf(&soffice, home.as_deref(), cache))?;
    Ok(Some(path))
}

/// The fontconfig file for macOS: the system, shared and user font folders, the fonts
/// folder of the LibreOffice app that `soffice` belongs to, and a cache folder of its own.
fn fonts_conf(soffice: &Path, home: Option<&Path>, cache: &Path) -> String {
    let app_fonts = soffice
        .parent()
        .and_then(Path::parent)
        .map(|contents| contents.join("Resources/fonts"));
    let folders = [
        Some(PathBuf::from("/System/Library/Fonts")),
        Some(PathBuf::from("/Library/Fonts")),
        home.map(|home| home.join("Library/Fonts")),
        app_fonts,
    ];
    let mut conf = String::from(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n<fontconfig>\n",
    );
    for folder in folders.iter().flatten() {
        conf.push_str(&format!("  <dir>{}</dir>\n", crate::xml_text(folder)));
    }
    conf.push_str(&format!(
        "  <cachedir>{}</cachedir>\n</fontconfig>\n",
        crate::xml_text(cache)
    ));
    conf
}

/// The options every run takes: the private profile, no window, no recovery prompt.
fn common_args(profile: &Path) -> Vec<String> {
    vec![
        format!("-env:UserInstallation={}", file_url(profile)),
        "--headless".into(),
        "--norestore".into(),
    ]
}

/// The command line that creates the profile and exits.
fn init_args(profile: &Path) -> Vec<String> {
    let mut args = common_args(profile);
    args.push("--terminate_after_init".into());
    args
}

/// The command line that runs the export macro.
fn export_args(profile: &Path, input: &Path, output: &Path, status: &Path) -> Vec<String> {
    let mut args = common_args(profile);
    args.push(format!(
        r#"macro:///Standard.Formwork.Export("{}","{}","{}")"#,
        file_url(input),
        file_url(output),
        file_url(status)
    ));
    args
}

/// Adds the `Formwork` module to the `Standard` Basic library of `profile`.
fn install_macro(profile: &Path) -> Result<(), Error> {
    let library = profile.join("user/basic/Standard");
    if !library.is_dir() {
        return Err(Error::Pdf(message::pdf_libreoffice_profile()));
    }
    fs::write(library.join("script.xlb"), LIBRARY)?;
    fs::write(library.join("Formwork.xba"), MODULE)?;
    Ok(())
}

/// What the macro reports when LibreOffice cannot open the document.
const NOT_OPENED: &str = "the document cannot be opened";

/// The `Standard` library index, with the `Formwork` module only.
const LIBRARY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE library:library PUBLIC "-//OpenOffice.org//DTD OfficeDocument 1.0//EN" "library.dtd">
<library:library xmlns:library="http://openoffice.org/2000/library" library:name="Standard" library:readonly="false" library:passwordprotected="false">
 <library:element library:name="Formwork"/>
</library:library>
"#;

/// The export macro. It loads the document hidden, updates every index twice (the second
/// pass sees the pages of the updated TOC) and the fields, exports the PDF, and writes
/// `ok` or the error to the status file. It always ends LibreOffice.
const MODULE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE script:module PUBLIC "-//OpenOffice.org//DTD OfficeDocument 1.0//EN" "module.dtd">
<script:module xmlns:script="http://openoffice.org/2000/script" script:name="Formwork" script:language="StarBasic">
Sub Export(source As String, target As String, status As String)
    On Error GoTo Failed
    Dim load(0) As New com.sun.star.beans.PropertyValue
    load(0).Name = &quot;Hidden&quot;
    load(0).Value = True
    doc = StarDesktop.loadComponentFromURL(source, &quot;_blank&quot;, 0, load())
    If IsNull(doc) Then
        Report(status, &quot;the document cannot be opened&quot;)
        StarDesktop.terminate()
        Exit Sub
    End If
    For pass = 1 To 2
        indexes = doc.getDocumentIndexes()
        For i = 0 To indexes.getCount() - 1
            indexes.getByIndex(i).update()
        Next i
    Next pass
    doc.getTextFields().refresh()
    Dim store(0) As New com.sun.star.beans.PropertyValue
    store(0).Name = &quot;FilterName&quot;
    store(0).Value = &quot;writer_pdf_Export&quot;
    doc.storeToURL(target, store())
    doc.close(True)
    Report(status, &quot;ok&quot;)
    StarDesktop.terminate()
    Exit Sub
Failed:
    Report(status, &quot;Basic error &quot; &amp; Err &amp; &quot; on line &quot; &amp; Erl &amp; &quot;: &quot; &amp; Error$)
    StarDesktop.terminate()
End Sub

Sub Report(status As String, text As String)
    n = FreeFile
    Open ConvertFromURL(status) For Output As #n
    Print #n, text
    Close #n
End Sub
</script:module>
"#;

/// Characters a file URL keeps as they are: the rest is percent-encoded, so that the
/// macro arguments never hold a quote or a comma.
const URL_KEEP: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b':')
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// The `file://` URL of an absolute path, on Unix or Windows.
fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let encoded = utf8_percent_encode(&path, URL_KEEP);
    if path.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soffice_comes_from_the_variable_then_path_then_the_default_folder() {
        let dir = tempfile::tempdir().unwrap();
        let program = if cfg!(windows) {
            "soffice.exe"
        } else {
            "soffice"
        };
        let make = |name: &str| {
            let folder = dir.path().join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(program), "").unwrap();
            folder.join(program)
        };
        let variable = make("variable");
        let on_path = make("path");
        let default = make("default");
        let path_env =
            env::join_paths([dir.path().join("empty"), on_path.parent().unwrap().into()]).unwrap();
        let defaults = [dir.path().join("missing/soffice"), default.clone()];

        let all = locate(
            Some(variable.clone().into()),
            Some(path_env.clone()),
            &defaults,
        );
        assert_eq!(all, Some(variable));
        let missing = Some(dir.path().join("nowhere").into());
        assert_eq!(locate(missing, Some(path_env), &defaults), Some(on_path));
        assert_eq!(locate(None, None, &defaults), Some(default));
        assert_eq!(locate(None, None, &[]), None);
    }

    // The font config serves macOS only; Windows paths join with a backslash.
    #[cfg(unix)]
    #[test]
    fn pdf_12_the_font_config_lists_the_mac_folders_and_its_own_cache() {
        let soffice = Path::new("/Applications/LibreOffice.app/Contents/MacOS/soffice");
        let cache = Path::new("/t/profile/fontcache");
        let conf = fonts_conf(soffice, Some(Path::new("/Users/a&b")), cache);
        for folder in [
            "/System/Library/Fonts",
            "/Library/Fonts",
            "/Users/a&amp;b/Library/Fonts",
            "/Applications/LibreOffice.app/Contents/Resources/fonts",
        ] {
            assert!(conf.contains(&format!("<dir>{folder}</dir>")), "{folder}");
        }
        assert!(conf.contains("<cachedir>/t/profile/fontcache</cachedir>"));
        assert!(conf.trim_end().ends_with("</fontconfig>"));
        assert_eq!(
            conf.matches("<dir>").count(),
            conf.matches("</dir>").count()
        );
        assert_eq!(fonts_conf(soffice, None, cache).matches("<dir>").count(), 3);
    }

    #[test]
    fn file_urls_escape_what_would_break_the_macro_call() {
        assert_eq!(
            file_url(Path::new("/tmp/a b/\"x\",(1)é.docx")),
            "file:///tmp/a%20b/%22x%22%2C%281%29%C3%A9.docx"
        );
        assert_eq!(
            file_url(Path::new(
                r"C:\Users\Ann\AppData\Local\Temp\formwork-1\input.docx"
            )),
            "file:///C:/Users/Ann/AppData/Local/Temp/formwork-1/input.docx"
        );
    }

    #[test]
    fn command_lines_use_a_private_profile_and_the_macro() {
        let profile = Path::new("/t/formwork-1/profile");
        let init = init_args(profile);
        assert_eq!(
            init,
            [
                "-env:UserInstallation=file:///t/formwork-1/profile",
                "--headless",
                "--norestore",
                "--terminate_after_init",
            ]
        );
        let export = export_args(
            profile,
            Path::new("/t/formwork-1/input.docx"),
            Path::new("/t/formwork-1/output.pdf"),
            Path::new("/t/formwork-1/status.txt"),
        );
        assert_eq!(export[..3], init[..3]);
        assert_eq!(
            export[3],
            r#"macro:///Standard.Formwork.Export("file:///t/formwork-1/input.docx","file:///t/formwork-1/output.pdf","file:///t/formwork-1/status.txt")"#
        );
    }

    #[test]
    fn the_macro_updates_indexes_before_the_export() {
        let update = MODULE.find("indexes.getByIndex(i).update()").unwrap();
        let store = MODULE.find("doc.storeToURL").unwrap();
        assert!(update < store);
        assert!(MODULE.contains("StarDesktop.terminate()"));
        assert!(LIBRARY.contains(r#"library:name="Formwork""#));
    }

    #[test]
    fn a_document_the_macro_cannot_open_is_said_in_the_catalog() {
        assert!(MODULE.contains(&format!("&quot;{NOT_OPENED}&quot;")));
        let key = |error: Error| match error {
            Error::Pdf(text) => text.key(),
            error => panic!("unexpected error {error:?}"),
        };
        assert_eq!(
            key(status_error(&format!("{NOT_OPENED}\n"))),
            "pdf.not-opened"
        );
        assert_eq!(
            key(status_error("Basic error 1 on line 9: x")),
            "pdf.failed"
        );
    }
}

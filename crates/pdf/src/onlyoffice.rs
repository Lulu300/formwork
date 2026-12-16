//! The ONLYOFFICE engine: the `x2t` converter of an installed ONLYOFFICE Desktop Editors or
//! Euro-Office, run headless with a task file. It needs the font list the desktop app
//! writes on its first start (PDF-13), and updates no field: the TOC page numbers come
//! from exporting in passes (PDF-15, PDF-17).

mod document;
mod fonts;
mod toc;

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use formwork_core::{Error, Warning, appimage, message};

use crate::Engine;
use crate::found::Found;
use crate::process::{self, Run};
use crate::workspace::Workspace;

/// A suite that ships `x2t`. Both run the same converter with the same task file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Suite {
    /// ONLYOFFICE Desktop Editors.
    OnlyOffice,
    /// Euro-Office, the fork of ONLYOFFICE that Nextcloud ships as Nextcloud Office.
    EuroOffice,
}

impl fmt::Display for Suite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Suite::OnlyOffice => "ONLYOFFICE",
            Suite::EuroOffice => "Euro-Office",
        })
    }
}

/// An operating system, so that the install layouts of every OS can be tested on any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Os {
    Mac,
    Windows,
    Linux,
}

/// The OS Formwork runs on.
const THIS_OS: Os = if cfg!(target_os = "macos") {
    Os::Mac
} else if cfg!(windows) {
    Os::Windows
} else {
    Os::Linux
};

/// Where each suite puts `x2t` under an apps folder (`/Applications`, `Program Files`,
/// `/opt`) and its font list folder under the user's data folder (`~/Library/Application
/// Support`, `%LOCALAPPDATA%`, `~/.local/share`), per OS. ONLYOFFICE comes first.
const LAYOUTS: [(Os, Suite, &str, &str); 6] = [
    (
        Os::Mac,
        Suite::OnlyOffice,
        "ONLYOFFICE.app/Contents/Resources/converter/x2t",
        "asc.onlyoffice.ONLYOFFICE/data/fonts",
    ),
    (
        Os::Mac,
        Suite::EuroOffice,
        "Nextcloud Office.app/Contents/Resources/converter/x2t",
        "asc.nextcloud-office.Nextcloud-Office/data/fonts",
    ),
    (
        Os::Windows,
        Suite::OnlyOffice,
        "ONLYOFFICE/DesktopEditors/converter/x2t.exe",
        "ONLYOFFICE/DesktopEditors/data/fonts",
    ),
    (
        Os::Windows,
        Suite::EuroOffice,
        "Euro-Office/DesktopEditors/converter/x2t.exe",
        "Euro-Office/DesktopEditors/data/fonts",
    ),
    (
        Os::Linux,
        Suite::OnlyOffice,
        "onlyoffice/desktopeditors/converter/x2t",
        "onlyoffice/desktopeditors/data/fonts",
    ),
    (
        Os::Linux,
        Suite::EuroOffice,
        "euro-office/euro-office/converter/x2t",
        "euro-office/desktopeditors/data/fonts",
    ),
];

/// The file name of the font list the desktop app writes.
const FONT_LIST: &str = "AllFonts.js";

/// An installed `x2t`, with the suite it belongs to and that suite's font list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Install {
    /// The suite.
    pub(crate) suite: Suite,
    /// The converter program.
    pub(crate) x2t: PathBuf,
    /// The suite's `AllFonts.js`, which may not exist yet; `None` without a user data folder.
    pub(crate) font_list: Option<PathBuf>,
}

/// The folders an install is looked for in.
struct Roots {
    /// The apps folders of this OS.
    apps: Vec<PathBuf>,
    /// The user's data folder, which holds the font lists.
    data: Option<PathBuf>,
}

/// The `x2t` the last search found.
static X2T: Found<Option<Install>> = Found::new();

/// The `x2t` program, as the last search found it; searched again when it is gone.
pub(crate) fn find() -> Option<Install> {
    X2T.get(scan, |found| {
        found.as_ref().is_none_or(|install| install.x2t.is_file())
    })
}

/// The `x2t` program, looked up now.
pub(crate) fn search() -> Option<Install> {
    X2T.refresh(scan)
}

/// The PDF-16 warning for the engine list: a font file is missing from the font list of the
/// ONLYOFFICE found.
pub(crate) fn list_warning() -> Option<message::Text> {
    fonts::list_warning(&find()?)
}

/// Turns the font watch on or off and adds the folders it watches (PDF-16).
pub(crate) fn set_font_watch(enabled: bool, extra: Vec<PathBuf>) {
    fonts::set_watch(enabled, extra);
}

/// The default font folders of this OS.
pub(crate) fn default_font_folders() -> Vec<PathBuf> {
    fonts::default_folders_here()
}

/// Looks for `x2t`: `$X2T`, else the default install folders of this OS.
fn scan() -> Option<Install> {
    locate(env::var_os("X2T"), THIS_OS, &roots())
}

/// The apps and data folders of this OS.
fn roots() -> Roots {
    let home = env::var_os("HOME").map(PathBuf::from);
    match THIS_OS {
        Os::Mac => Roots {
            apps: vec!["/Applications".into()],
            data: home.map(|home| home.join("Library/Application Support")),
        },
        Os::Windows => Roots {
            apps: ["ProgramFiles", "ProgramFiles(x86)"]
                .iter()
                .filter_map(env::var_os)
                .map(PathBuf::from)
                .collect(),
            data: env::var_os("LOCALAPPDATA").map(PathBuf::from),
        },
        Os::Linux => Roots {
            apps: vec!["/opt".into()],
            data: env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| home.map(|home| home.join(".local/share"))),
        },
    }
}

/// The `x2t` that `variable` names, else the first one installed under `roots` on `os`.
/// The suite of a named `x2t` is Euro-Office when its path names it, else ONLYOFFICE.
fn locate(variable: Option<OsString>, os: Os, roots: &Roots) -> Option<Install> {
    let layouts = || LAYOUTS.iter().filter(move |layout| layout.0 == os);
    let install = |suite: Suite, x2t: PathBuf| {
        let fonts = layouts()
            .find(|layout| layout.1 == suite)
            .map(|layout| layout.3);
        Install {
            suite,
            x2t,
            font_list: roots
                .data
                .as_ref()
                .zip(fonts)
                .map(|(data, fonts)| data.join(fonts).join(FONT_LIST)),
        }
    };
    if let Some(x2t) = variable.map(PathBuf::from).filter(|path| path.is_file()) {
        let path = x2t.to_string_lossy().to_lowercase();
        let euro = path.contains("euro-office") || path.contains("nextcloud office");
        let suite = if euro {
            Suite::EuroOffice
        } else {
            Suite::OnlyOffice
        };
        return Some(install(suite, x2t));
    }
    layouts()
        .flat_map(|layout| {
            roots
                .apps
                .iter()
                .map(|apps| (layout.1, apps.join(layout.2)))
        })
        .find(|(_, x2t)| x2t.is_file())
        .map(|(suite, x2t)| install(suite, x2t))
}

/// The suite of `install` and its version where its files tell it (the app bundle on
/// macOS), for the engine list: `ONLYOFFICE 10.0.0`, or `Euro-Office` alone.
pub(crate) fn label(install: &Install) -> String {
    match crate::version::onlyoffice(&install.x2t) {
        Some(version) => format!("{} {version}", install.suite),
        None => install.suite.to_string(),
    }
}

/// Exports `docx` to `pdf` with `x2t`, once per pass the TOC page numbers need, after
/// refreshing a stale font list. Returns the warnings about what the PDF misses: page
/// numbers left as stored (PDF-15) or that may be off (PDF-17), a font installed only as a
/// variable font (PDF-14), a font missing from the font list (PDF-16). Stops `x2t`, or the
/// app the font-list refresh started, as soon as `cancelled` says so.
pub(crate) fn export(
    docx: &Path,
    pdf: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<Warning>, Error> {
    let install = find().ok_or_else(|| Error::Pdf(message::pdf_not_found(Engine::OnlyOffice)))?;
    let font_list = install
        .font_list
        .clone()
        .filter(|list| list.is_file())
        .ok_or_else(|| no_font_list(&install))?;
    let mut warnings = document::warnings(docx, &font_list);
    warnings.extend(fonts::refresh(&install, &font_list, cancelled));

    let workspace = Workspace::new(&env::temp_dir(), Engine::OnlyOffice)?;
    let temp = workspace.path().join("x2t");
    fs::create_dir(&temp)?;
    let task = workspace.path().join("task.xml");
    let xml = task_xml(&workspace.input(), &workspace.output(), &font_list, &temp);
    fs::write(&task, xml)?;
    // One time limit for all the passes, which start after the font-list refresh (PDF-05).
    let deadline = Instant::now() + process::TIMEOUT;
    let convert = || run(&install.x2t, &task, &workspace.log(), deadline, cancelled);
    warnings.extend(toc::export(docx, &workspace, convert)?);
    workspace.deliver(pdf, Engine::OnlyOffice)?;
    Ok(warnings)
}

/// Runs `x2t` on the task file `task`, its console output in `log`, stopping it at
/// `deadline` or when `cancelled` says so.
fn run(
    x2t: &Path,
    task: &Path,
    log: &Path,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<(), Error> {
    let timeout = || {
        Error::Pdf(message::pdf_timeout(
            Engine::OnlyOffice,
            process::TIMEOUT.as_secs(),
        ))
    };
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(timeout());
    }
    let mut command = Command::new(x2t);
    appimage::user_environment(&mut command).arg(task);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW`, from the Windows process creation flags.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    match process::run(command, log, left, cancelled)? {
        Run::Exited { success: true, .. } => Ok(()),
        Run::Exited { output, .. } => Err(crate::failed(Engine::OnlyOffice, &output)),
        Run::TimedOut => Err(timeout()),
        Run::Cancelled => Err(crate::cancelled_error()),
    }
}

/// The error of a suite whose app never started, so it has no font list (PDF-13).
fn no_font_list(install: &Install) -> Error {
    let path = install.font_list.as_deref().unwrap_or(Path::new(FONT_LIST));
    Error::Pdf(message::pdf_no_font_list(install.suite, path.display()))
}

/// The task file of one export: `input` to the PDF `output` (format 513), with the font
/// list `font_list` and its folder, and `temp` for the converter's own files.
fn task_xml(input: &Path, output: &Path, font_list: &Path, temp: &Path) -> String {
    let font_dir = font_list.parent().unwrap_or(Path::new(""));
    let element =
        |name: &str, path: &Path| format!("  <{name}>{}</{name}>\n", crate::xml_text(path));
    [
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<TaskQueueDataConvert>\n".to_owned(),
        element("m_sFileFrom", input),
        element("m_sFileTo", output),
        "  <m_nFormatTo>513</m_nFormatTo>\n".to_owned(),
        element("m_sAllFontsPath", font_list),
        element("m_sFontDir", font_dir),
        element("m_sTempDir", temp),
        "</TaskQueueDataConvert>\n".to_owned(),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake install tree of `os` in a temp folder: `x2t` of each suite in `suites`.
    fn tree(os: Os, suites: &[Suite]) -> (tempfile::TempDir, Roots) {
        let dir = tempfile::tempdir().unwrap();
        let roots = Roots {
            apps: vec![dir.path().join("missing"), dir.path().join("apps")],
            data: Some(dir.path().join("data")),
        };
        for layout in LAYOUTS.iter().filter(|layout| layout.0 == os) {
            if suites.contains(&layout.1) {
                let x2t = roots.apps[1].join(layout.2);
                fs::create_dir_all(x2t.parent().unwrap()).unwrap();
                fs::write(x2t, "").unwrap();
            }
        }
        (dir, roots)
    }

    #[test]
    fn x2t_is_found_for_each_os_and_suite_onlyoffice_first() {
        let cases = [
            (
                Os::Mac,
                "apps/ONLYOFFICE.app/Contents/Resources/converter/x2t",
                "apps/Nextcloud Office.app/Contents/Resources/converter/x2t",
                "data/asc.onlyoffice.ONLYOFFICE/data/fonts/AllFonts.js",
                "data/asc.nextcloud-office.Nextcloud-Office/data/fonts/AllFonts.js",
            ),
            (
                Os::Windows,
                "apps/ONLYOFFICE/DesktopEditors/converter/x2t.exe",
                "apps/Euro-Office/DesktopEditors/converter/x2t.exe",
                "data/ONLYOFFICE/DesktopEditors/data/fonts/AllFonts.js",
                "data/Euro-Office/DesktopEditors/data/fonts/AllFonts.js",
            ),
            (
                Os::Linux,
                "apps/onlyoffice/desktopeditors/converter/x2t",
                "apps/euro-office/euro-office/converter/x2t",
                "data/onlyoffice/desktopeditors/data/fonts/AllFonts.js",
                "data/euro-office/desktopeditors/data/fonts/AllFonts.js",
            ),
        ];
        for (os, onlyoffice, euro, onlyoffice_fonts, euro_fonts) in cases {
            let (dir, roots) = tree(os, &[Suite::OnlyOffice, Suite::EuroOffice]);
            let found = locate(None, os, &roots).unwrap();
            assert_eq!(found.suite, Suite::OnlyOffice, "{os:?}");
            assert_eq!(found.x2t, dir.path().join(onlyoffice));
            assert_eq!(found.font_list, Some(dir.path().join(onlyoffice_fonts)));

            let (dir, roots) = tree(os, &[Suite::EuroOffice]);
            let found = locate(None, os, &roots).unwrap();
            assert_eq!(found.suite, Suite::EuroOffice, "{os:?}");
            assert_eq!(found.x2t, dir.path().join(euro));
            assert_eq!(found.font_list, Some(dir.path().join(euro_fonts)));

            let (_dir, roots) = tree(os, &[]);
            assert_eq!(locate(None, os, &roots), None, "{os:?}");
        }
    }

    #[test]
    fn the_variable_names_x2t_and_its_path_names_the_suite() {
        let (dir, roots) = tree(Os::Linux, &[Suite::OnlyOffice]);
        let unpacked = dir
            .path()
            .join("opt/euro-office/opt/euro-office/converter/x2t");
        fs::create_dir_all(unpacked.parent().unwrap()).unwrap();
        fs::write(&unpacked, "").unwrap();
        let found = locate(Some(unpacked.clone().into()), Os::Linux, &roots).unwrap();
        assert_eq!((found.suite, found.x2t), (Suite::EuroOffice, unpacked));
        assert_eq!(
            found.font_list,
            Some(
                dir.path()
                    .join("data/euro-office/desktopeditors/data/fonts/AllFonts.js")
            )
        );
        // A named x2t that is gone leaves the default folders.
        let gone = Some(dir.path().join("gone/x2t").into());
        assert_eq!(
            locate(gone, Os::Linux, &roots).unwrap().suite,
            Suite::OnlyOffice
        );
    }

    #[test]
    fn the_task_file_asks_for_a_pdf_with_the_font_list_and_escapes_paths() {
        let xml = task_xml(
            Path::new("/t/w&1/input.docx"),
            Path::new("/t/w&1/output.pdf"),
            Path::new("/u/fonts/AllFonts.js"),
            Path::new("/t/w&1/x2t"),
        );
        assert_eq!(
            xml,
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<TaskQueueDataConvert>\n  \
             <m_sFileFrom>/t/w&amp;1/input.docx</m_sFileFrom>\n  \
             <m_sFileTo>/t/w&amp;1/output.pdf</m_sFileTo>\n  \
             <m_nFormatTo>513</m_nFormatTo>\n  \
             <m_sAllFontsPath>/u/fonts/AllFonts.js</m_sAllFontsPath>\n  \
             <m_sFontDir>/u/fonts</m_sFontDir>\n  \
             <m_sTempDir>/t/w&amp;1/x2t</m_sTempDir>\n</TaskQueueDataConvert>\n"
        );
    }

    /// PDF-13: without the font list, the error names the suite and the file, and says to
    /// open the app once.
    #[test]
    fn pdf_13_a_missing_font_list_says_to_open_the_app_once() {
        let install = Install {
            suite: Suite::EuroOffice,
            x2t: PathBuf::from("/opt/euro-office/euro-office/converter/x2t"),
            font_list: Some(PathBuf::from("/h/euro-office/fonts/AllFonts.js")),
        };
        let Error::Pdf(text) = no_font_list(&install) else {
            panic!("not a PDF error");
        };
        assert_eq!(text.key(), "pdf.no-font-list");
        assert_eq!(
            text.render(formwork_core::message::Language::En),
            "Euro-Office has no font list yet (/h/euro-office/fonts/AllFonts.js), which its \
             converter needs: open Euro-Office once so that it lists the fonts of this \
             computer, then try again"
        );
    }

    /// PDF-05: the passes share one time limit; a pass that starts past it times out
    /// without running `x2t`.
    #[test]
    fn pdf_05_a_pass_past_the_deadline_times_out() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("x2t");
        let log = dir.path().join("log");
        let Err(Error::Pdf(text)) = run(&missing, &missing, &log, Instant::now(), &|| false) else {
            panic!("not a PDF error");
        };
        assert_eq!(text.key(), "pdf.timeout");
    }

    /// A cancelled pass stops `x2t` long before the time limit, with the cancel's error,
    /// which is no message for the user. `sh` stands for `x2t`, the task file for its
    /// script.
    #[cfg(unix)]
    #[test]
    fn a_cancelled_pass_stops_x2t() {
        let dir = tempfile::tempdir().unwrap();
        let task = dir.path().join("task.sh");
        fs::write(&task, "sleep 30\n").unwrap();
        let start = Instant::now();
        let soon = || start.elapsed() > std::time::Duration::from_millis(200);
        let deadline = start + process::TIMEOUT;
        let log = dir.path().join("log");
        let Err(Error::Io(error)) = run(Path::new("/bin/sh"), &task, &log, deadline, &soon) else {
            panic!("not cancelled");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn the_label_names_the_suite() {
        let install = Install {
            suite: Suite::EuroOffice,
            x2t: PathBuf::from("/nowhere/x2t"),
            font_list: None,
        };
        assert_eq!(label(&install), "Euro-Office");
    }
}

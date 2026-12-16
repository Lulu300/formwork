//! Word on macOS, scripted with JXA through `osascript`. Word is sandboxed and Formwork
//! cannot write in Word's container, so Word reads and writes in one fixed work folder of
//! Formwork that the user grants it once (PDF-01). The first run also asks the user to let
//! the calling app control Word (PDF-02).

use std::ffi::OsStr;
use std::path::Path;

use formwork_core::{Error, message};

use crate::Engine;

/// Exports `docx` to `pdf` with Word, until `cancelled` says to stop.
///
/// A cancel stops the script at once, then asks Word to close the document, as after a
/// failure. Word ends the step it is in first (a field update, the PDF save), so the
/// clean-up waits for it, for 20 s at most. A Word that Formwork started and that does not
/// answer by then is stopped; another Word keeps the document open, and the error says so.
#[cfg(target_os = "macos")]
pub(crate) fn export(docx: &Path, pdf: &Path, cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
    use std::process::Command;

    use crate::process::{self, Run};
    use crate::workspace::Workspace;

    if cancelled() {
        return Err(crate::cancelled_error());
    }
    let workspace = Workspace::fixed(&work_folder())?;
    let folder = workspace.path();
    workspace.copy_in(docx)?;
    // Quit Word at the end only if Formwork started it.
    let quit = !is_running();
    let script = export_script(folder, &workspace.input(), &workspace.output(), quit);
    let run = process::run(
        osascript(&script),
        &workspace.log(),
        process::TIMEOUT,
        cancelled,
    )?;
    let stopped = matches!(run, Run::TimedOut | Run::Cancelled);
    let was_cancelled = run == Run::Cancelled;
    let error = match run {
        Run::Exited { success: true, .. } => return workspace.deliver(pdf, Engine::Word),
        Run::Exited { output, .. } => script_error(&output, folder),
        Run::TimedOut => timeout(folder),
        Run::Cancelled => crate::cancelled_error(),
    };
    // The script cleans up as it ends, but a stopped script, or a Word that was busy at
    // that moment, may leave the document open or a Word Formwork started running: close
    // the document, and quit that Word if it has no other document open.
    let cleaned = process::run(
        osascript(&clean_up_script(folder, quit)),
        &workspace.log(),
        std::time::Duration::from_secs(20),
        &|| false,
    );
    let cleaned = matches!(cleaned, Ok(Run::Exited { success: true, .. }));
    // After a timeout or a cancel Word may be stuck: stop a Word Formwork started.
    if stopped && !cleaned {
        if quit {
            let _ = Command::new("pkill")
                .args(["-KILL", "-x", PROCESS])
                .status();
        } else if was_cancelled {
            return Err(not_interrupted());
        }
    }
    Err(error)
}

/// Whether Word is installed in the Applications folder.
#[cfg(target_os = "macos")]
pub(crate) fn is_installed() -> bool {
    Path::new("/Applications/Microsoft Word.app").is_dir()
}

/// The name of Word's process.
#[cfg(target_os = "macos")]
const PROCESS: &str = "Microsoft Word";

/// Whether Word is running now.
#[cfg(target_os = "macos")]
fn is_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", PROCESS])
        .stdout(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The folder where Word reads the DOCX and writes the PDF: `word-export` in the
/// Formwork folder, the same for every export. The user grants Word access to it once
/// (PDF-01).
#[cfg(target_os = "macos")]
fn work_folder() -> std::path::PathBuf {
    formwork_core::home::formwork_home().join("word-export")
}

/// `osascript` running a JXA script.
#[cfg(target_os = "macos")]
fn osascript(script: &str) -> std::process::Command {
    let mut command = std::process::Command::new("osascript");
    command.args(["-l", "JavaScript", "-e", script]);
    command
}

/// The start of every script: Word, the export folder, `list` (Word gives null rather than
/// an empty list for an empty collection), `docs` (Word's open documents), `plain`, and
/// `cleanUp`.
///
/// `plain` drops the `/private` that starts a resolved path such as `/private/var/…`: Word
/// reports the path of a document without it (`/var/…`), so Formwork compares paths
/// through `plain` (PDF-08).
///
/// `cleanUp` closes the documents of the folder without saving, then quits Word when
/// `quit` is set and no other document is open. Word keeps the path of a document whose
/// folder is gone, so its document is closed even then. It never throws, so that it cannot
/// hide the export's own result, and each step, and each document, is handled even if the
/// one before failed. It returns whether every step worked.
fn prelude(folder: &Path, quit: bool) -> String {
    format!(
        r#"const word = Application("com.microsoft.Word");
const folder = {folder};
const quit = {quit};
const list = (items) => items || [];
const docs = () => list(word.documents());
const plain = (path) => path.replace(/^\/private(?=\/)/, "");
function cleanUp() {{
    let ok = true;
    try {{
        if (!word.running()) return ok;
        // Last first: Word may name documents by their place, which a close shifts.
        for (const doc of docs().reverse()) {{
            try {{
                if (plain(doc.posixFullName()).startsWith(plain(folder) + "/")) doc.close({{ saving: "no" }});
            }} catch (e) {{
                ok = false;
            }}
        }}
    }} catch (e) {{
        ok = false;
    }}
    try {{
        if (quit && word.running() && docs().length === 0) word.quit({{ saving: "no" }});
    }} catch (e) {{
        ok = false;
    }}
    return ok;
}}
"#,
        folder = js_string(folder),
    )
}

/// What the export script throws when Word did not open the document.
const NOT_OPENED: &str = "Word did not open the document";

/// The export script: open the copy with alerts off, update every field and table of
/// contents (PDF-03), save as PDF, then clean up even on failure, including a failure of
/// the first call to a Word that is still starting. Only the export's own error fails the
/// script: restoring the alerts and cleaning up never throw.
///
/// Page numbers need a layout: the script repaginates, updates the fields, rebuilds each
/// table of contents, repaginates again, then refreshes the page numbers of each table.
/// Word lists an empty collection as null, so every list goes through `list`.
fn export_script(folder: &Path, input: &Path, output: &Path, quit: bool) -> String {
    format!(
        r#"{prelude}let alerts = null;
try {{
    alerts = word.displayAlerts();
    word.displayAlerts = "alerts none";
    word.open(Path({input}));
    const doc = docs().find((d) => plain(d.posixFullName()) === plain({input}));
    if (!doc) throw new Error({not_opened});
    word.repaginate(doc);
    for (const field of list(doc.fields())) word.updateField(field);
    for (const toc of list(doc.tablesOfContents())) word.update(toc);
    word.repaginate(doc);
    for (const toc of list(doc.tablesOfContents())) word.updatePageNumbers(toc);
    word.saveAs(doc, {{ fileName: {output}, fileFormat: "format PDF" }});
}} finally {{
    try {{
        if (alerts !== null && word.running()) word.displayAlerts = alerts;
    }} catch (e) {{}}
    cleanUp();
}}
"#,
        prelude = prelude(folder, quit),
        input = js_string(input),
        output = js_string(output),
        not_opened = js_string(NOT_OPENED),
    )
}

/// What the clean-up script throws when a step failed.
const NOT_CLEANED: &str = "Word could not be cleaned up";

/// The script run after every failed or stopped export: clean up only. It fails when a
/// step failed, so that after a timeout or a cancel Formwork then stops a Word it started.
fn clean_up_script(folder: &Path, quit: bool) -> String {
    format!(
        "{}if (!cleanUp()) throw new Error({});\n",
        prelude(folder, quit),
        js_string(NOT_CLEANED)
    )
}

/// The error of a cancelled export that the user's own Word did not let go: the document
/// may still be open in Word.
#[cfg(target_os = "macos")]
fn not_interrupted() -> Error {
    crate::failed(Engine::Word, NOT_CLEANED)
}

/// A path or a text as a JavaScript string literal.
fn js_string(text: impl AsRef<OsStr>) -> String {
    serde_json::to_string(&text.as_ref().to_string_lossy()).expect("a string serializes")
}

/// The error of a failed script: error -1743 means the user did not let the calling app
/// control Word (PDF-02). Word may not open a document in `folder` before the user grants
/// it access, and gives error -1708 when the user refuses the access (PDF-01): the help
/// comes first, then Word's own error.
fn script_error(output: &str, folder: &Path) -> Error {
    if output.contains("-1743") {
        return Error::Pdf(message::pdf_automation());
    }
    if output.contains("(-1708)") {
        let detail = output.trim().trim_start_matches("execution error: ");
        return Error::Pdf(message::pdf_word_refused(folder.display(), detail));
    }
    if output.contains(NOT_OPENED) {
        return Error::Pdf(message::pdf_word_not_opened(folder.display()));
    }
    crate::failed(
        Engine::Word,
        output.trim().trim_start_matches("execution error: "),
    )
}

/// The error of a run past the time limit. Word may be showing its "Grant File Access"
/// dialog for `folder`, which it does on the first export (PDF-01).
fn timeout(folder: &Path) -> Error {
    let seconds = crate::process::TIMEOUT.as_secs();
    Error::Pdf(message::pdf_word_timeout(seconds, folder.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_export_script_updates_fields_before_saving_and_always_cleans_up() {
        // Whole paths, not `join`: Windows would join with `\` and the test runs everywhere.
        let script = export_script(
            Path::new("/c/tmp/formwork-1"),
            Path::new("/c/tmp/formwork-1/input.docx"),
            Path::new("/c/tmp/formwork-1/output.pdf"),
            true,
        );
        assert!(script.contains(r#"const folder = "/c/tmp/formwork-1";"#));
        assert!(script.contains("const quit = true;"));
        assert!(script.contains(r#"word.open(Path("/c/tmp/formwork-1/input.docx"));"#));
        assert!(script.contains(r#"word.displayAlerts = "alerts none";"#));
        // Layout, fields, tables of contents, layout again, page numbers, then the PDF.
        let steps = [
            "word.repaginate(doc);",
            "for (const field of list(doc.fields())) word.updateField(field);",
            "for (const toc of list(doc.tablesOfContents())) word.update(toc);",
            "word.repaginate(doc);",
            "for (const toc of list(doc.tablesOfContents())) word.updatePageNumbers(toc);",
            r#"fileName: "/c/tmp/formwork-1/output.pdf", fileFormat: "format PDF""#,
            "} finally {",
        ];
        let mut rest = script.as_str();
        for step in steps {
            let at = rest
                .find(step)
                .unwrap_or_else(|| panic!("{step} missing or out of order"));
            rest = &rest[at + step.len()..];
        }
        let finally = script.find("} finally {").unwrap();
        assert!(script[finally..].contains("cleanUp();"));
        assert!(script.contains(r#"doc.close({ saving: "no" })"#));
        // Word gives null, not an empty list, when no document is open.
        assert!(script.contains("const list = (items) => items || [];"));
        assert!(script.contains("const docs = () => list(word.documents());"));
        assert!(script.contains("docs().find("));
        assert!(script.contains("if (quit && word.running() && docs().length === 0)"));
        assert!(!script.contains("word.documents()."));
        assert!(!script.contains("of doc."));
    }

    /// Runs `script` in `osascript` with `fake` in place of Word: Word is never contacted.
    /// Returns whether the script succeeded, and what it printed.
    #[cfg(target_os = "macos")]
    fn run_with_fake_word(fake: &str, script: &str) -> (bool, String) {
        let script = script.replace(r#"Application("com.microsoft.Word")"#, "fakeWord");
        let output = std::process::Command::new("osascript")
            .args(["-l", "JavaScript", "-e", &format!("{fake}\n{script}")])
            .output()
            .unwrap();
        let printed = String::from_utf8_lossy(&output.stdout).trim().to_string()
            + String::from_utf8_lossy(&output.stderr).trim();
        (output.status.success(), printed)
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn clean_up_quits_word_when_it_lists_no_documents_as_null() {
        let fake = r#"let events = [];
const fakeWord = {
    running: () => true,
    documents: () => null,
    quit: () => events.push("quit"),
};"#;
        let script = format!(
            "{}cleanUp() + ' ' + events.join(',');",
            prelude(Path::new("/f"), true)
        );
        assert_eq!(
            run_with_fake_word(fake, &script),
            (true, "true quit".into())
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_failed_close_still_quits_and_never_hides_a_successful_export() {
        let fake = r#"let events = [];
let open = [];
const doc = {
    posixFullName: () => "/f/input.docx",
    fields: () => null,
    tablesOfContents: () => null,
    close: () => { throw new Error("close failed"); },
};
const fakeWord = {
    running: () => true,
    displayAlerts: () => "alerts all",
    open: () => open.push(doc),
    documents: () => (open.length ? open : null),
    repaginate: () => events.push("repaginated"),
    saveAs: () => events.push("saved"),
    quit: () => events.push("quit"),
};"#;
        // The document stays listed after the failed close, so Word is not quit.
        let script = format!(
            "{}events.join(',');",
            export_script(
                Path::new("/f"),
                Path::new("/f/input.docx"),
                Path::new("/f/output.pdf"),
                true
            )
        );
        assert_eq!(
            run_with_fake_word(fake, &script),
            (true, "repaginated,repaginated,saved".into())
        );

        // After a timeout, a failed step fails the script, so that Formwork stops Word.
        open_and_fail_clean_up(fake);
    }

    /// The clean-up script fails when closing the document fails.
    #[cfg(target_os = "macos")]
    fn open_and_fail_clean_up(fake: &str) {
        let script = format!(
            "fakeWord.open();\n{}",
            clean_up_script(Path::new("/f"), true)
        );
        let (ok, printed) = run_with_fake_word(fake, &script);
        assert!(!ok);
        assert!(
            printed.contains("Word could not be cleaned up"),
            "{printed}"
        );
    }

    /// Runs the export script of `/f/input.docx` against `fake`, catching its error, and
    /// returns what the fake Word recorded, then `failed: <the error>`.
    #[cfg(target_os = "macos")]
    fn failed_export_events(fake: &str, quit: bool) -> String {
        let script = export_script(
            Path::new("/f"),
            Path::new("/f/input.docx"),
            Path::new("/f/output.pdf"),
            quit,
        );
        let script = format!(
            "try {{\n{script}\n}} catch (e) {{ events.push('failed: ' + e.message); }}\nevents.join(',');"
        );
        let (ok, printed) = run_with_fake_word(fake, &script);
        assert!(ok, "{printed}");
        printed
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_failed_export_quits_a_word_formwork_started_with_no_document_open() {
        // Word did not open the document (no access granted yet), or was still starting.
        let not_opened = r#"let events = [];
const fakeWord = {
    running: () => true,
    displayAlerts: () => "alerts all",
    open: () => {},
    documents: () => null,
    quit: () => events.push("quit"),
};"#;
        assert_eq!(
            failed_export_events(not_opened, true),
            format!("quit,failed: {NOT_OPENED}")
        );
        let starting = not_opened.replace(
            r#"displayAlerts: () => "alerts all","#,
            r#"displayAlerts: () => { throw new Error("busy"); },"#,
        );
        assert_eq!(failed_export_events(&starting, true), "quit,failed: busy");
        // A Word that Formwork did not start stays open.
        assert_eq!(
            failed_export_events(not_opened, false),
            format!("failed: {NOT_OPENED}")
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_export_through_a_symlink_finds_and_closes_its_document() {
        use std::fs;

        use crate::workspace::Workspace;

        // A Formwork folder reached through a link, in the temp folder: macOS resolves
        // `/var/…` to `/private/var/…`, but Word reports `/var/…` (PDF-08).
        let parent = tempfile::tempdir().unwrap();
        let real = parent.path().join("real");
        fs::create_dir(&real).unwrap();
        let link = parent.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let workspace = Workspace::fixed(&link.join("word-export")).unwrap();
        let folder = workspace.path();
        assert_eq!(folder, real.canonicalize().unwrap().join("word-export"));

        let input = workspace.input();
        let input = input.to_str().unwrap();
        let bare = input.strip_prefix("/private").unwrap_or(input);
        let script = format!(
            "{}events.join(',');",
            export_script(folder, &workspace.input(), &workspace.output(), true)
        );
        // Word may give the path with or without `/private`.
        for reported in [bare.to_string(), format!("/private{bare}")] {
            let fake = format!(
                r#"let events = [];
let open = [];
const input = {{
    posixFullName: () => {reported},
    fields: () => null,
    tablesOfContents: () => null,
    close: () => {{
        open = open.filter((d) => d !== input);
        events.push("closed input");
    }},
}};
const fakeWord = {{
    running: () => true,
    displayAlerts: () => "alerts all",
    open: () => open.push(input),
    documents: () => (open.length ? open : null),
    repaginate: () => {{}},
    saveAs: () => events.push("saved"),
    quit: () => events.push("quit"),
}};"#,
                reported = js_string(&reported),
            );
            assert_eq!(
                run_with_fake_word(&fake, &script),
                (true, "saved,closed input,quit".into()),
                "{reported}"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_failed_export_leaves_word_and_its_own_documents_open() {
        let fake = r#"let events = [];
const report = {
    posixFullName: () => "/Users/u/report.docx",
    close: () => events.push("closed report"),
};
let open = [report];
const input = {
    posixFullName: () => "/f/input.docx",
    fields: () => null,
    tablesOfContents: () => null,
    close: () => {
        open = open.filter((d) => d !== input);
        events.push("closed input");
    },
};
const fakeWord = {
    running: () => true,
    displayAlerts: () => "alerts all",
    open: () => open.push(input),
    documents: () => (open.length ? open : null),
    repaginate: () => {},
    saveAs: () => { throw new Error("disk full"); },
    quit: () => events.push("quit"),
};"#;
        assert_eq!(
            failed_export_events(fake, true),
            "closed input,failed: disk full"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_clean_up_closes_the_document_of_a_folder_that_is_gone() {
        // Word keeps the path of a document whose folder was removed (checked with Word
        // 16 on macOS), so the clean-up still finds it. A document whose path Word cannot
        // give does not stop it.
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("word-export");
        let fake = format!(
            r#"let events = [];
const unreadable = {{
    posixFullName: () => {{ throw new Error("no path"); }},
    close: () => events.push("closed unreadable"),
}};
const input = {{
    posixFullName: () => {input},
    close: () => {{
        open = open.filter((d) => d !== input);
        events.push("closed input");
    }},
}};
let open = [unreadable, input];
const fakeWord = {{
    running: () => true,
    documents: () => (open.length ? open : null),
    quit: () => events.push("quit"),
}};"#,
            input = js_string(folder.join("input.docx")),
        );
        assert!(!folder.exists());
        let script = format!(
            "{}cleanUp() + ' ' + events.join(',');",
            prelude(&folder, true)
        );
        assert_eq!(
            run_with_fake_word(&fake, &script),
            (true, "false closed input".into())
        );

        // Alone, the document of the gone folder is closed and Word quits.
        let alone = fake.replace("let open = [unreadable, input];", "let open = [input];");
        assert_eq!(
            run_with_fake_word(&alone, &script),
            (true, "true closed input,quit".into())
        );
    }

    #[test]
    fn paths_are_escaped_as_javascript_strings() {
        let script = export_script(
            Path::new("/c/a\"b"),
            Path::new("/c/a\"b/in\\put.docx"),
            Path::new("/c/a\"b/out.pdf"),
            false,
        );
        assert!(script.contains(r#"const folder = "/c/a\"b";"#));
        assert!(script.contains(r#"Path("/c/a\"b/in\\put.docx")"#));
        assert!(script.contains("const quit = false;"));
    }

    #[test]
    fn the_clean_up_script_only_cleans_up() {
        let script = clean_up_script(Path::new("/c/formwork-1"), false);
        assert!(
            script.ends_with(
                "}\nif (!cleanUp()) throw new Error(\"Word could not be cleaned up\");\n"
            )
        );
        assert!(!script.contains("saveAs"));
    }

    #[test]
    fn a_timeout_says_word_may_wait_for_file_access() {
        let text = timeout(Path::new("/u/Formwork/word-export")).to_string();
        assert_eq!(
            text,
            "Word did not finish the PDF within 120 s and was stopped; it may be waiting for access to /u/Formwork/word-export: grant it in Word, then try again"
        );
    }

    #[test]
    fn a_refused_automation_says_where_to_allow_it() {
        let error = script_error(
            "execution error: Error: Error: Not authorized to send Apple events to Microsoft Word. (-1743)",
            Path::new("/f"),
        );
        assert!(matches!(&error, Error::Pdf(text) if text.key() == "pdf.automation"));
        assert!(
            error
                .to_string()
                .contains("Privacy & Security › Automation")
        );
    }

    #[test]
    fn a_document_word_did_not_open_says_to_grant_access_to_the_folder() {
        let output = format!("execution error: Error: {NOT_OPENED} (-2700)\n");
        let error = script_error(&output, Path::new("/u/Formwork/word-export"));
        let Error::Pdf(text) = &error else {
            panic!("not a PDF error: {error:?}");
        };
        assert_eq!(text.key(), "pdf.word-not-opened");
        assert_eq!(
            text.render(formwork_core::message::Language::Fr),
            "Word n’a pas pu ouvrir le document pour exporter le PDF ; si Word a demandé l’accès à /u/Formwork/word-export, accordez-le, puis réessayez"
        );
    }

    #[test]
    fn a_refused_access_says_to_grant_it_then_gives_words_error() {
        // What osascript printed when the user refused Word's "Grant File Access" dialog.
        let output = "execution error: Error: Error: Message incompréhensible. (-1708)\n";
        let error = script_error(output, Path::new("/u/Formwork/word-export"));
        let Error::Pdf(text) = &error else {
            panic!("not a PDF error: {error:?}");
        };
        assert_eq!(text.key(), "pdf.word-refused");
        assert_eq!(
            text.render_apart(formwork_core::message::Language::Fr),
            (
                "Word n’a pas eu le droit d’utiliser /u/Formwork/word-export pour exporter le PDF ; réessayez et accordez à Word l’accès à ce dossier quand il le demande".into(),
                Some("Error: Error: Message incompréhensible. (-1708)".into())
            )
        );
    }

    #[test]
    fn other_script_failures_carry_the_message() {
        let folder = Path::new("/f");
        assert_eq!(
            script_error(
                "execution error: Error: Can’t get object. (-1728)\n",
                folder
            )
            .to_string(),
            "Word could not export the PDF: Error: Can’t get object. (-1728)"
        );
        assert_eq!(
            script_error("", folder).to_string(),
            "Word could not export the PDF and stopped without a message"
        );
    }
}

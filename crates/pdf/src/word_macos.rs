//! Word on macOS, scripted with JXA through `osascript`. Word is sandboxed and Formwork
//! cannot write in Word's container, so Word reads and writes in a work folder of
//! Formwork that the user grants it once (PDF-01). The first run also asks the user to let
//! the calling app control Word (PDF-02).

use std::path::Path;

use formwork_core::{Error, message};

use crate::Engine;

/// Exports `docx` to `pdf` with Word.
#[cfg(target_os = "macos")]
pub(crate) fn export(docx: &Path, pdf: &Path) -> Result<(), Error> {
    use std::process::Command;

    use crate::process::{self, Run};
    use crate::workspace::Workspace;

    let folder = work_folder();
    std::fs::create_dir_all(&folder)?;
    let workspace = Workspace::new(&folder)?;
    workspace.copy_in(docx)?;
    // Quit Word at the end only if Formwork started it.
    let quit = !is_running();
    let script = export_script(
        workspace.path(),
        &workspace.input(),
        &workspace.output(),
        quit,
    );
    match process::run(osascript(&script), &workspace.log(), process::TIMEOUT)? {
        Run::Exited { success: true, .. } => workspace.deliver(pdf, Engine::Word),
        Run::Exited { output, .. } => Err(script_error(&output)),
        Run::TimedOut => {
            // Word may still hold the document: close it, and stop a Word Formwork started.
            let closed = process::run(
                osascript(&clean_up_script(workspace.path(), quit)),
                &workspace.log(),
                std::time::Duration::from_secs(20),
            );
            if quit && !matches!(closed, Ok(Run::Exited { success: true, .. })) {
                let _ = Command::new("pkill")
                    .args(["-KILL", "-x", PROCESS])
                    .status();
            }
            Err(timeout(&folder))
        }
    }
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
/// Formwork folder. The user grants Word access to it once (PDF-01).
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

/// The start of every script: Word, the export folder, and `cleanUp`, which closes the
/// documents of that folder without saving and quits Word when `quit` is set and no other
/// document is open.
fn prelude(folder: &Path, quit: bool) -> String {
    format!(
        r#"const word = Application("com.microsoft.Word");
const folder = {folder};
const quit = {quit};
function cleanUp() {{
    if (!word.running()) return;
    for (const doc of word.documents()) {{
        if (doc.posixFullName().startsWith(folder)) doc.close({{ saving: "no" }});
    }}
    if (quit && word.documents().length === 0) word.quit({{ saving: "no" }});
}}
"#,
        folder = js_string(folder),
    )
}

/// The export script: open the copy with alerts off, update every field and table of
/// contents (PDF-03), save as PDF, then clean up even on failure.
fn export_script(folder: &Path, input: &Path, output: &Path, quit: bool) -> String {
    format!(
        r#"{prelude}const alerts = word.displayAlerts();
word.displayAlerts = "alerts none";
try {{
    word.open(Path({input}));
    const doc = word.documents().find((d) => d.posixFullName() === {input});
    if (!doc) throw new Error("Word did not open the document");
    for (const field of doc.fields()) word.updateField(field);
    for (const toc of doc.tablesOfContents()) word.update(toc);
    word.saveAs(doc, {{ fileName: {output}, fileFormat: "format PDF" }});
}} finally {{
    if (word.running()) word.displayAlerts = alerts;
    cleanUp();
}}
"#,
        prelude = prelude(folder, quit),
        input = js_string(input),
        output = js_string(output),
    )
}

/// The script run after a timeout: clean up only.
fn clean_up_script(folder: &Path, quit: bool) -> String {
    format!("{}cleanUp();\n", prelude(folder, quit))
}

/// A path as a JavaScript string literal.
fn js_string(path: &Path) -> String {
    serde_json::to_string(&path.to_string_lossy()).expect("a string serializes")
}

/// The error of a failed script: error -1743 means the user did not let the calling app
/// control Word (PDF-02).
fn script_error(output: &str) -> Error {
    if output.contains("-1743") {
        return Error::Pdf(message::pdf_automation());
    }
    let detail = output.trim().trim_start_matches("execution error: ");
    failed(if detail.is_empty() {
        "osascript stopped without a message"
    } else {
        detail
    })
}

/// The error of a run past the time limit. Word may be showing its "Grant File Access"
/// dialog for `folder`, which it does on the first export (PDF-01).
fn timeout(folder: &Path) -> Error {
    let seconds = crate::process::TIMEOUT.as_secs();
    Error::Pdf(message::pdf_word_timeout(seconds, folder.display()))
}

fn failed(detail: &str) -> Error {
    Error::Pdf(message::pdf_failed(Engine::Word, detail))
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
        let fields = script.find("word.updateField(field)").unwrap();
        let tocs = script.find("word.update(toc)").unwrap();
        let save = script
            .find(r#"fileName: "/c/tmp/formwork-1/output.pdf", fileFormat: "format PDF""#)
            .unwrap();
        let finally = script.find("} finally {").unwrap();
        assert!(fields < tocs && tocs < save && save < finally);
        assert!(script[finally..].contains("cleanUp();"));
        assert!(script.contains(r#"doc.close({ saving: "no" })"#));
        assert!(script.contains("if (quit && word.documents().length === 0)"));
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
        assert!(script.ends_with("}\ncleanUp();\n"));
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
        );
        assert!(matches!(&error, Error::Pdf(text) if text.key() == "pdf.automation"));
        assert!(
            error
                .to_string()
                .contains("Privacy & Security › Automation")
        );
    }

    #[test]
    fn other_script_failures_carry_the_message() {
        assert_eq!(
            script_error("execution error: Error: Word did not open the document (-2700)\n")
                .to_string(),
            "Word could not export the PDF: Error: Word did not open the document (-2700)"
        );
        assert_eq!(
            script_error("").to_string(),
            "Word could not export the PDF: osascript stopped without a message"
        );
    }
}

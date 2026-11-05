//! Word on Windows, driven through COM by a Windows PowerShell script. Each export starts
//! its own hidden Word instance and quits it, so a Word the user has open is never touched.

use std::path::Path;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use formwork_core::{Error, message};

use crate::Engine;

/// Exports `docx` to `pdf` with Word.
#[cfg(windows)]
pub(crate) fn export(docx: &Path, pdf: &Path) -> Result<(), Error> {
    use std::process::{Command, Stdio};

    use crate::process::{self, Run};
    use crate::workspace::Workspace;

    let workspace = Workspace::new(&std::env::temp_dir())?;
    workspace.copy_in(docx)?;
    let mut command = Command::new("powershell.exe");
    command.args(powershell_args(&script(
        &workspace.input(),
        &workspace.output(),
    )));
    match process::run(command, &workspace.log(), process::TIMEOUT)? {
        Run::Exited { success: true, .. } => workspace.deliver(pdf, Engine::Word),
        Run::Exited { output, .. } => Err(failed(&output)),
        Run::TimedOut => {
            // The Word instance runs outside the PowerShell process tree: stop it by its id.
            let log = std::fs::read_to_string(workspace.log()).unwrap_or_default();
            for pid in word_pids(&log) {
                let _ = Command::new("taskkill")
                    .args(["/F", "/PID", &pid.to_string()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            Err(Error::Pdf(message::pdf_timeout(
                Engine::Word,
                process::TIMEOUT.as_secs(),
            )))
        }
    }
}

/// Whether Word is registered for COM automation.
#[cfg(windows)]
pub(crate) fn is_installed() -> bool {
    std::process::Command::new("reg")
        .args(["query", r"HKCR\Word.Application\CLSID"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The line prefix the script prints with the id of the Word instance it started.
const PID_LINE: &str = "formwork-word-pid ";

/// The export script: open the copy read-only with alerts off, update the fields and the
/// tables of contents (PDF-03), export as PDF, close without saving and quit Word, even
/// on failure.
fn script(input: &Path, output: &Path) -> String {
    format!(
        r#"$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$before = @(Get-Process WINWORD -ErrorAction SilentlyContinue | ForEach-Object {{ $_.Id }})
$word = New-Object -ComObject Word.Application
Get-Process WINWORD -ErrorAction SilentlyContinue |
    Where-Object {{ $before -notcontains $_.Id }} |
    ForEach-Object {{ "{PID_LINE}$($_.Id)" }}
try {{
    $word.Visible = $false
    $word.DisplayAlerts = 0
    $doc = $word.Documents.Open({input}, $false, $true, $false)
    try {{
        $doc.Fields.Update() | Out-Null
        foreach ($toc in $doc.TablesOfContents) {{ $toc.Update() }}
        $doc.ExportAsFixedFormat({output}, 17)
    }} finally {{
        $doc.Close(0)
    }}
}} finally {{
    $word.Quit(0)
    [void][Runtime.InteropServices.Marshal]::ReleaseComObject($word)
}}
"#,
        input = quote(input),
        output = quote(output),
    )
}

/// The `powershell.exe` arguments that run `script`, passed encoded so that no quoting
/// can break it.
fn powershell_args(script: &str) -> Vec<String> {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    vec![
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-EncodedCommand".into(),
        BASE64_STANDARD.encode(utf16),
    ]
}

/// A path as a single-quoted PowerShell string.
fn quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "''"))
}

/// The ids of the Word instances the script reported.
fn word_pids(log: &str) -> Vec<u32> {
    log.lines()
        .filter_map(|line| line.trim().strip_prefix(PID_LINE)?.parse().ok())
        .collect()
}

fn failed(detail: &str) -> Error {
    let detail = detail.trim();
    let detail = if detail.is_empty() {
        "PowerShell stopped without a message"
    } else {
        detail
    };
    Error::Pdf(message::pdf_failed(Engine::Word, detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_exports_read_only_and_always_quits() {
        let script = script(
            Path::new(r"C:\Temp\formwork-1\input.docx"),
            Path::new(r"C:\Temp\formwork-1\output.pdf"),
        );
        assert!(script.contains(
            r"$word.Documents.Open('C:\Temp\formwork-1\input.docx', $false, $true, $false)"
        ));
        assert!(script.contains("$word.DisplayAlerts = 0"));
        let fields = script.find("$doc.Fields.Update()").unwrap();
        let tocs = script.find("$toc.Update()").unwrap();
        let export = script
            .find(r"$doc.ExportAsFixedFormat('C:\Temp\formwork-1\output.pdf', 17)")
            .unwrap();
        let close = script.find("$doc.Close(0)").unwrap();
        let quit = script.find("$word.Quit(0)").unwrap();
        assert!(fields < tocs && tocs < export && export < close && close < quit);
        assert_eq!(script.matches("} finally {").count(), 2);
    }

    #[test]
    fn quotes_in_paths_are_doubled() {
        assert_eq!(
            quote(Path::new(r"C:\O'Neil\a.docx")),
            r"'C:\O''Neil\a.docx'"
        );
    }

    #[test]
    fn the_script_is_passed_encoded() {
        let args = powershell_args("'é'");
        assert_eq!(
            args[..3],
            ["-NoProfile", "-NonInteractive", "-EncodedCommand"]
        );
        let bytes = BASE64_STANDARD.decode(&args[3]).unwrap();
        let units: Vec<u16> = bytes
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "'é'");
    }

    #[test]
    fn the_word_instance_ids_come_from_the_log() {
        let log = "formwork-word-pid 4120\r\nException calling Open\r\nformwork-word-pid 77\r\n";
        assert_eq!(word_pids(log), [4120, 77]);
    }

    #[test]
    fn a_failure_carries_the_powershell_message() {
        assert_eq!(
            failed("Exception calling \"Open\"\r\n").to_string(),
            "Word could not export the PDF: Exception calling \"Open\""
        );
        assert_eq!(
            failed("").to_string(),
            "Word could not export the PDF: PowerShell stopped without a message"
        );
    }
}

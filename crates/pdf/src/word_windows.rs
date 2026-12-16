//! Word on Windows, driven through COM (late binding over `IDispatch`). Each export starts
//! its own hidden Word instance and quits it, so a Word the user has open is never touched.
//! Windows PowerShell 5.1 hangs while Word exports (PDF-09), so Formwork talks to Word
//! itself.

#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
use formwork_core::Error;

use crate::Engine;

/// Exports `docx` to `pdf` with Word, until `cancelled` says to stop.
///
/// Word runs on a thread of its own, in a single-threaded COM apartment. When it does not
/// answer within the time limit, or the export is cancelled, the Word that this export
/// started is killed, which ends the thread's pending call. That Word is Formwork's own,
/// hidden, with only this document open.
#[cfg(windows)]
pub(crate) fn export(docx: &Path, pdf: &Path, cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Instant;

    use crate::process;
    use crate::workspace::Workspace;

    if cancelled() {
        return Err(crate::cancelled_error());
    }
    let workspace = Workspace::new(&std::env::temp_dir(), Engine::Word)?;
    workspace.copy_in(docx)?;
    let (input, output) = (workspace.input(), workspace.output());

    let before = word_pids();
    let started = Arc::new(Mutex::new(Vec::new()));
    let (sender, receiver) = mpsc::channel();
    thread::spawn({
        let (before, started) = (before.clone(), Arc::clone(&started));
        move || {
            let _ = sender.send(com::export(&input, &output, &before, &started));
        }
    });
    // Kills the Word this export started, so that its pending call ends.
    let stop_word = || {
        let mut pids = started.lock().map(|p| p.clone()).unwrap_or_default();
        if pids.is_empty() {
            // Word did not even answer the start: find it the same way the thread would.
            pids = new_pids(&before, &word_pids());
        }
        for pid in pids {
            kill(pid);
        }
    };
    let deadline = Instant::now() + process::TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(left.min(process::POLL)) {
            Ok(Ok(())) => return workspace.deliver(pdf, Engine::Word),
            Ok(Err(detail)) => return Err(crate::failed(Engine::Word, &detail)),
            Err(mpsc::RecvTimeoutError::Timeout) if cancelled() => {
                stop_word();
                return Err(crate::cancelled_error());
            }
            Err(mpsc::RecvTimeoutError::Timeout) if left.is_zero() => {
                stop_word();
                return Err(Error::Pdf(formwork_core::message::pdf_timeout(
                    Engine::Word,
                    process::TIMEOUT.as_secs(),
                )));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(crate::failed(
                    Engine::Word,
                    "the export stopped unexpectedly",
                ));
            }
        }
    }
}

/// Whether Word is registered for COM automation.
#[cfg(windows)]
pub(crate) fn is_installed() -> bool {
    hidden("reg")
        .args(["query", r"HKCR\Word.Application\CLSID"])
        .status()
        .is_ok_and(|s| s.success())
}

/// A command whose console input and output are discarded, so nothing it prints reaches
/// Formwork's own output (`--json`), and that opens no console window, even when the app
/// (which has none) runs it.
#[cfg(windows)]
fn hidden(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    /// The Win32 flag that starts a console program without a window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// The ids of the Word processes running now.
#[cfg(windows)]
fn word_pids() -> Vec<u32> {
    let output = hidden("tasklist")
        .args(["/FO", "CSV", "/NH", "/FI", "IMAGENAME eq WINWORD.EXE"])
        .stdout(std::process::Stdio::piped())
        .output();
    output.map_or_else(
        |_| Vec::new(),
        |output| parse_tasklist(&String::from_utf8_lossy(&output.stdout)),
    )
}

/// Stops the process `pid`. A failure is ignored: the process may have ended already.
#[cfg(windows)]
fn kill(pid: u32) {
    let _ = hidden("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
}

/// The process ids in the `tasklist /FO CSV /NH` output, one `"name","pid",...` row each.
/// A line that is not a row (a message that no process matches) is skipped.
fn parse_tasklist(output: &str) -> Vec<u32> {
    output
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix('"')?
                .split("\",\"")
                .nth(1)?
                .parse()
                .ok()
        })
        .collect()
}

/// The ids in `after` that are not in `before`: the processes started in between.
fn new_pids(before: &[u32], after: &[u32]) -> Vec<u32> {
    after
        .iter()
        .copied()
        .filter(|pid| !before.contains(pid))
        .collect()
}

/// The text of a failed COM call: the step, then what Windows or Word said and the code.
fn describe(step: &str, detail: &str, code: i32) -> String {
    let detail = detail.trim();
    if detail.is_empty() {
        format!("{step} failed (0x{code:08X})")
    } else {
        format!("{step} failed: {detail} (0x{code:08X})")
    }
}

/// The COM calls of one export.
#[cfg(windows)]
mod com {
    use std::mem::ManuallyDrop;
    use std::path::Path;
    use std::ptr;
    use std::sync::Mutex;

    use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
    use windows::Win32::System::Com::{
        CLSCTX_LOCAL_SERVER, CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoCreateInstance,
        CoInitializeEx, CoUninitialize, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET,
        DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO, IDispatch,
    };
    use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
    use windows::Win32::System::Variant::{
        VARENUM, VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BOOL, VT_BSTR, VT_DISPATCH,
        VT_I4, VariantClear,
    };
    use windows::core::{BSTR, GUID, HSTRING, PCWSTR, w};

    use super::{describe, new_pids, word_pids};

    /// The language of the call: the user's, as for a call from a script.
    const LOCALE_USER_DEFAULT: u32 = 0x0400;
    /// `wdDoNotSaveChanges`.
    const DO_NOT_SAVE: i32 = 0;
    /// `wdExportFormatPDF`.
    const FORMAT_PDF: i32 = 17;

    /// Exports `input` to `output`, in a Word of its own. The ids of that Word go to
    /// `started`, so that a caller who gave up on it can kill it. The error says which step
    /// failed.
    pub(super) fn export(
        input: &Path,
        output: &Path,
        before: &[u32],
        started: &Mutex<Vec<u32>>,
    ) -> Result<(), String> {
        // SAFETY: balanced by the `CoUninitialize` of `Apartment`'s drop.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(|e| describe("Starting COM", &e.message(), e.code().0))?;
        let _apartment = Apartment;
        // Every COM object is dropped inside `drive`, before the apartment ends.
        drive(input, output, before, started)
    }

    /// Ends the COM apartment of the thread when dropped.
    struct Apartment;

    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: the thread initialized COM in `export`.
            unsafe { CoUninitialize() };
        }
    }

    /// Starts Word, exports with it, and quits it, even when the export failed.
    fn drive(
        input: &Path,
        output: &Path,
        before: &[u32],
        started: &Mutex<Vec<u32>>,
    ) -> Result<(), String> {
        let start = |e: windows::core::Error| describe("Starting Word", &e.message(), e.code().0);
        // SAFETY: plain COM calls with valid arguments.
        let clsid = unsafe { CLSIDFromProgID(w!("Word.Application")) }.map_err(start)?;
        // SAFETY: as above; a local server, so Word runs in a process of its own.
        let word: IDispatch =
            unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }.map_err(start)?;
        if let Ok(mut pids) = started.lock() {
            *pids = new_pids(before, &word_pids());
        }
        let word = Object(word);
        let exported = export_with(&word, input, output);
        // Quit even after a failure. When the export worked, a Word that does not quit is
        // not worth failing for.
        let quit = word.call("Quit", vec![Var::int(DO_NOT_SAVE)]);
        exported.and(quit.or(Ok(())))
    }

    /// Opens a copy read-only, updates its fields and tables of contents (PDF-03), exports
    /// it and closes it without saving.
    fn export_with(word: &Object, input: &Path, output: &Path) -> Result<(), String> {
        word.put("Visible", Var::bool(false))?;
        word.put("DisplayAlerts", Var::int(0))?;
        let documents = word.object("Documents", vec![])?;
        let document = documents.object(
            "Open",
            vec![
                Var::text(&input.to_string_lossy()),
                Var::bool(false),
                Var::bool(true),
                Var::bool(false),
            ],
        )?;
        let exported = update_and_export(&document, output);
        let closed = document.call("Close", vec![Var::int(DO_NOT_SAVE)]);
        exported.and(closed)
    }

    /// The part of the export that needs the open document.
    fn update_and_export(document: &Object, output: &Path) -> Result<(), String> {
        document.object("Fields", vec![])?.call("Update", vec![])?;
        let tocs = document.object("TablesOfContents", vec![])?;
        for index in 1..=tocs.int("Count")? {
            tocs.object("Item", vec![Var::int(index)])?
                .call("Update", vec![])?;
        }
        document.call(
            "ExportAsFixedFormat",
            vec![Var::text(&output.to_string_lossy()), Var::int(FORMAT_PDF)],
        )
    }

    /// A COM object, called by member name.
    struct Object(IDispatch);

    impl Object {
        /// Calls the method `name`, ignoring what it returns.
        fn call(&self, name: &str, args: Vec<Var>) -> Result<(), String> {
            self.invoke(name, DISPATCH_METHOD, args).map(drop)
        }

        /// Sets the property `name`.
        fn put(&self, name: &str, value: Var) -> Result<(), String> {
            self.invoke(name, DISPATCH_PROPERTYPUT, vec![value])
                .map(drop)
        }

        /// The object that the property or method `name` gives.
        fn object(&self, name: &str, args: Vec<Var>) -> Result<Object, String> {
            let result = self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, args)?;
            result.into_object().ok_or_else(|| {
                // `Documents.Open` answers nothing when Word has no access to the file.
                describe(name, "Word returned no object", 0)
            })
        }

        /// The number that the property `name` gives.
        fn int(&self, name: &str) -> Result<i32, String> {
            self.invoke(name, DISPATCH_PROPERTYGET, vec![])?
                .to_int()
                .ok_or_else(|| describe(name, "Word returned no number", 0))
        }

        /// Calls the member `name` through `IDispatch::Invoke`. The error names `name`.
        fn invoke(
            &self,
            name: &str,
            flags: DISPATCH_FLAGS,
            mut args: Vec<Var>,
        ) -> Result<Var, String> {
            let failed = |e: windows::core::Error| describe(name, &e.message(), e.code().0);
            let wide = HSTRING::from(name);
            let mut id = 0;
            // SAFETY: `wide` and `id` outlive the call; one name, one id.
            unsafe {
                self.0.GetIDsOfNames(
                    &GUID::zeroed(),
                    &PCWSTR(wide.as_ptr()),
                    1,
                    LOCALE_USER_DEFAULT,
                    &mut id,
                )
            }
            .map_err(failed)?;
            // IDispatch reads the arguments last to first.
            args.reverse();
            let mut put_id = DISPID_PROPERTYPUT;
            let setting = flags == DISPATCH_PROPERTYPUT;
            let params = DISPPARAMS {
                rgvarg: args.as_mut_ptr().cast(),
                rgdispidNamedArgs: if setting {
                    &mut put_id
                } else {
                    ptr::null_mut()
                },
                cArgs: args.len() as u32,
                cNamedArgs: u32::from(setting),
            };
            let mut result = Var::default();
            let mut exception = EXCEPINFO::default();
            // SAFETY: `params` points to `args`, a `repr(transparent)` list of variants
            // that lives until the end of the call; the outputs are valid, zeroed values.
            let invoked = unsafe {
                self.0.Invoke(
                    id,
                    &GUID::zeroed(),
                    LOCALE_USER_DEFAULT,
                    flags,
                    &params,
                    Some(&mut result.0),
                    Some(&mut exception),
                    None,
                )
            };
            invoked.map_err(|e| {
                // Word explains its own refusals in the exception, not in the error code.
                // SAFETY: the strings are zeroed or set by `Invoke`, and taken only once.
                let said = unsafe {
                    drop(ManuallyDrop::take(&mut exception.bstrSource));
                    drop(ManuallyDrop::take(&mut exception.bstrHelpFile));
                    ManuallyDrop::take(&mut exception.bstrDescription)
                };
                if said.is_empty() {
                    failed(e)
                } else {
                    describe(name, &said.to_string(), e.code().0)
                }
            })?;
            Ok(result)
        }
    }

    /// A `VARIANT` that clears itself.
    #[repr(transparent)]
    #[derive(Default)]
    struct Var(VARIANT);

    impl Var {
        fn new(vt: VARENUM, value: VARIANT_0_0_0) -> Self {
            Self(VARIANT {
                Anonymous: VARIANT_0 {
                    Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                        vt,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: value,
                    }),
                },
            })
        }

        fn int(value: i32) -> Self {
            Self::new(VT_I4, VARIANT_0_0_0 { lVal: value })
        }

        fn bool(value: bool) -> Self {
            let boolean = if value { VARIANT_TRUE } else { VARIANT_FALSE };
            Self::new(VT_BOOL, VARIANT_0_0_0 { boolVal: boolean })
        }

        fn text(value: &str) -> Self {
            let bstr = ManuallyDrop::new(BSTR::from(value));
            Self::new(VT_BSTR, VARIANT_0_0_0 { bstrVal: bstr })
        }

        /// The type tag of the variant.
        fn vt(&self) -> VARENUM {
            // SAFETY: every variant is built with its tag, or zeroed (`VT_EMPTY`).
            unsafe { self.0.Anonymous.Anonymous.vt }
        }

        fn to_int(&self) -> Option<i32> {
            // SAFETY: the tag says which member is set.
            (self.vt() == VT_I4).then(|| unsafe { self.0.Anonymous.Anonymous.Anonymous.lVal })
        }

        /// The object the variant holds, if it holds one.
        fn into_object(self) -> Option<Object> {
            if self.vt() != VT_DISPATCH {
                return None;
            }
            // SAFETY: the tag says the variant holds an interface; cloning adds a reference
            // of its own, and dropping `self` releases the variant's.
            let dispatch = unsafe { (*self.0.Anonymous.Anonymous.Anonymous.pdispVal).clone() };
            dispatch.map(Object)
        }
    }

    impl Drop for Var {
        fn drop(&mut self) {
            // SAFETY: the variant is valid, and clearing is allowed on any tag.
            let _ = unsafe { VariantClear(&mut self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_ids_come_from_the_tasklist_rows() {
        let output = "\"WINWORD.EXE\",\"4120\",\"Console\",\"1\",\"85,340 K\"\r\n\
                      \"WINWORD.EXE\",\"77\",\"Services\",\"0\",\"1,200 K\"\r\n";
        assert_eq!(parse_tasklist(output), [4120, 77]);
    }

    #[test]
    fn a_tasklist_without_a_match_gives_no_ids() {
        assert_eq!(
            parse_tasklist("INFO: No tasks are running which match the specified criteria.\r\n"),
            Vec::<u32>::new()
        );
        assert_eq!(parse_tasklist(""), Vec::<u32>::new());
    }

    #[test]
    fn only_the_word_started_in_between_is_new() {
        assert_eq!(new_pids(&[10, 20], &[10, 20, 30]), [30]);
        assert_eq!(new_pids(&[10, 20], &[20]), Vec::<u32>::new());
        assert_eq!(new_pids(&[], &[5, 6]), [5, 6]);
    }

    #[test]
    fn a_com_error_names_the_step_and_keeps_the_code() {
        assert_eq!(
            describe("Open", "The file is locked.\r\n", 0x800A_175D_u32 as i32),
            "Open failed: The file is locked. (0x800A175D)"
        );
        assert_eq!(
            describe("Starting Word", "", 0x8000_4005_u32 as i32),
            "Starting Word failed (0x80004005)"
        );
    }

    #[test]
    fn a_step_error_reaches_the_user_as_a_pdf_failure() {
        let message = crate::failed(Engine::Word, &describe("Open", "No access.", -1)).to_string();
        assert_eq!(
            message,
            "Word could not export the PDF: Open failed: No access. (0xFFFFFFFF)"
        );
    }
}

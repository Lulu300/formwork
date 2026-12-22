//! The processes a helper started, to stop the ones that outlive it, e.g. when it crashed
//! or was killed: its process group on macOS and Linux, a job object on Windows.

use std::process::{Child, Command};

/// Makes the process `command` starts the leader of a group that its own processes join.
/// On Windows, [`ProcessTree::of`] does it.
pub(super) fn lead(command: &mut Command) {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    #[cfg(windows)]
    let _ = command;
}

/// The process group of a helper, named by the helper's process id.
#[cfg(unix)]
pub(super) struct ProcessTree(u32);

#[cfg(unix)]
impl ProcessTree {
    /// The group that `helper` leads ([`lead`]).
    pub(super) fn of(helper: &Child) -> Self {
        Self(helper.id())
    }

    /// Kills the processes left in the group, if any.
    pub(super) fn kill(&self) {
        let mut command = Command::new("kill");
        command
            .args(["-s", "KILL", "--", &format!("-{}", self.0)])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let _ = formwork_core::appimage::user_environment(&mut command).status();
    }
}

/// The job object that holds a helper and the processes it starts; `None` when Windows
/// refused it.
#[cfg(windows)]
pub(super) struct ProcessTree(Option<std::os::windows::io::OwnedHandle>);

#[cfg(windows)]
impl ProcessTree {
    /// Puts `helper` in a job object. It has started nothing yet: it waits for its request.
    pub(super) fn of(helper: &Child) -> Self {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};

        // SAFETY: null attributes and a null name are allowed: a private, unnamed object.
        let object = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if object.is_null() {
            return Self(None);
        }
        // SAFETY: the handle was just created, is valid, and has no other owner.
        let object = unsafe { OwnedHandle::from_raw_handle(object) };
        // SAFETY: both handles are open for the length of the call.
        let assigned =
            unsafe { AssignProcessToJobObject(object.as_raw_handle(), helper.as_raw_handle()) };
        Self((assigned != 0).then_some(object))
    }

    /// Kills the processes left in the job object, if any.
    pub(super) fn kill(&self) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::TerminateJobObject;

        if let Some(object) = &self.0 {
            // SAFETY: the handle is open as long as `self`.
            unsafe { TerminateJobObject(object.as_raw_handle(), 1) };
        }
    }
}

//! Windows: the watch lets go of the folders it holds open (SPEC §14, "Live changes").
//! ReadDirectoryChangesW keeps each watched folder open, which blocks renaming its parent
//! or ejecting its drive. So the watch stops while the main window is minimized or hidden,
//! and lets go of a drive as soon as Windows asks to eject it.
//!
//! Tauri gives no hook for the window's messages, so the main window is subclassed
//! (`SetWindowSubclass`) to see `WM_SIZE`, `WM_SHOWWINDOW` and `WM_DEVICECHANGE`. Windows
//! asks about an eject only the windows registered for a handle on the drive
//! (`RegisterDeviceNotificationW`, `DBT_DEVTYP_HANDLE`): the main window registers one on
//! the root folder of each drive that holds a watched folder.

use std::collections::{BTreeMap, BTreeSet};
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::ptr;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::{Runtime, WebviewWindow};
use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_READ, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DBT_DEVICEQUERYREMOVE, DBT_DEVICEQUERYREMOVEFAILED, DBT_DEVICEREMOVECOMPLETE,
    DBT_DEVTYP_HANDLE, DEV_BROADCAST_HANDLE, DEV_BROADCAST_HDR, DEVICE_NOTIFY_WINDOW_HANDLE,
    HDEVNOTIFY, IsIconic, IsWindowVisible, RegisterDeviceNotificationW, SIZE_MAXIMIZED,
    SIZE_MINIMIZED, SIZE_RESTORED, UnregisterDeviceNotification, WM_DEVICECHANGE, WM_NCDESTROY,
    WM_SHOWWINDOW, WM_SIZE,
};

/// The id of the subclass among the main window's subclasses.
const SUBCLASS_ID: usize = 0x466f_726d;

/// A drive that holds a watched folder, whose removal the main window hears of. Handles
/// are kept as numbers, which may cross threads.
struct Drive {
    /// The handle on its root folder; closed once Windows asks to eject the drive.
    root: Option<usize>,
    /// The main window's registration for its removal events.
    notify: usize,
}

impl Drive {
    /// Registers `window` for the removal events of the drive whose root folder is `root`.
    fn register(window: usize, root: &Path) -> Option<Self> {
        let wide: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `wide` is a NUL-terminated path; `Drive::drop` closes the handle.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: a plain C struct, for which zeros are valid.
        let mut filter: DEV_BROADCAST_HANDLE = unsafe { std::mem::zeroed() };
        filter.dbch_size = size_of::<DEV_BROADCAST_HANDLE>() as u32;
        filter.dbch_devicetype = DBT_DEVTYP_HANDLE;
        filter.dbch_handle = handle;
        // SAFETY: `window` is the main window and `filter` outlives the call.
        let notify = unsafe {
            RegisterDeviceNotificationW(
                window as HANDLE,
                (&raw const filter).cast(),
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        };
        if notify.is_null() {
            // SAFETY: the handle opened above, not used after.
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self {
            root: Some(handle as usize),
            notify: notify as usize,
        })
    }

    /// Closes the handle on the root folder, so that it does not block the eject.
    fn let_go(&mut self) {
        if let Some(root) = self.root.take() {
            // SAFETY: the handle `register` opened, closed once.
            unsafe { CloseHandle(root as HANDLE) };
        }
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        self.let_go();
        // SAFETY: the registration `register` made, ended once.
        unsafe { UnregisterDeviceNotification(self.notify as HDEVNOTIFY) };
    }
}

/// The main window and the drives it hears of, by root folder.
struct Drives {
    window: usize,
    list: BTreeMap<PathBuf, Drive>,
}

/// The drives, once the main window is subclassed.
static DRIVES: Mutex<Option<Drives>> = Mutex::new(None);

fn drives() -> MutexGuard<'static, Option<Drives>> {
    DRIVES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Subclasses the main window, so that the watch follows its visibility and the drives to
/// eject. Called before the watch starts, which starts stopped if the window is still
/// hidden or minimized.
pub(crate) fn install<R: Runtime>(window: &WebviewWindow<R>) {
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let hwnd: HWND = hwnd.0;
    // SAFETY: `hwnd` is the live main window; `subclass` stays valid for the whole run.
    if unsafe { SetWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID, 0) } != 0 {
        *drives() = Some(Drives {
            window: hwnd as usize,
            list: BTreeMap::new(),
        });
        // SAFETY: `hwnd` is the live main window.
        crate::watch::suspend(unsafe { IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 });
    }
}

/// Registers the main window for the removal of each drive that holds one of `folders`,
/// and ends the registrations of the others. A drive being ejected keeps its registration
/// until the eject ends.
pub(crate) fn holding<'a>(folders: impl Iterator<Item = &'a Path>) {
    let roots: BTreeSet<PathBuf> = folders.filter_map(drive_root).collect();
    let mut drives = drives();
    let Some(drives) = drives.as_mut() else {
        return;
    };
    drives
        .list
        .retain(|root, drive| roots.contains(root) || drive.root.is_none());
    for root in roots {
        if !drives.list.contains_key(&root)
            && let Some(drive) = Drive::register(drives.window, &root)
        {
            drives.list.insert(root, drive);
        }
    }
}

/// The root folder of the drive of `folder`, e.g. `E:\`; `None` on a network share.
fn drive_root(folder: &Path) -> Option<PathBuf> {
    let Component::Prefix(prefix) = folder.components().next()? else {
        return None;
    };
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            Some(PathBuf::from(format!("{}:\\", char::from(letter))))
        }
        _ => None,
    }
}

/// The main window's messages, seen before its own handling.
unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_SIZE => match wparam as u32 {
            SIZE_MINIMIZED => crate::watch::suspend(true),
            // A size set while the window is hidden, e.g. before it first shows, does not
            // show it.
            SIZE_RESTORED | SIZE_MAXIMIZED => {
                // SAFETY: the window being handled.
                crate::watch::suspend(unsafe { IsWindowVisible(hwnd) } == 0);
            }
            _ => {}
        },
        // Sent before the change: a window shown minimized stays stopped.
        // SAFETY: the window being handled.
        WM_SHOWWINDOW => crate::watch::suspend(wparam == 0 || unsafe { IsIconic(hwnd) } != 0),
        WM_DEVICECHANGE => device_change(wparam as u32, lparam),
        WM_NCDESTROY => {
            // SAFETY: the subclass `install` set on this window.
            unsafe { RemoveWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID) };
        }
        _ => {}
    }
    // SAFETY: the arguments of the message being handled.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Lets go of a drive Windows asks to eject before answering, and watches again once the
/// eject failed or ended.
fn device_change(event: u32, data: LPARAM) {
    let query = event == DBT_DEVICEQUERYREMOVE;
    let ended = matches!(
        event,
        DBT_DEVICEQUERYREMOVEFAILED | DBT_DEVICEREMOVECOMPLETE
    );
    if !(query || ended) || data == 0 {
        return;
    }
    // SAFETY: with these events `data` points to a header that tells the kind of device,
    // and to a `DEV_BROADCAST_HANDLE` for a registration on a handle.
    let notify = unsafe {
        if (*(data as *const DEV_BROADCAST_HDR)).dbch_devicetype != DBT_DEVTYP_HANDLE {
            return;
        }
        (*(data as *const DEV_BROADCAST_HANDLE)).dbch_hdevnotify as usize
    };
    {
        let mut drives = drives();
        let Some(drives) = drives.as_mut() else {
            return;
        };
        let ours = |drive: &Drive| drive.notify == notify;
        if query {
            let Some(drive) = drives.list.values_mut().find(|drive| ours(drive)) else {
                return;
            };
            drive.let_go();
        } else {
            let before = drives.list.len();
            drives.list.retain(|_, drive| !ours(drive));
            if drives.list.len() == before {
                return;
            }
        }
    }
    // The watch thread updates the drives: the lock is released.
    if query {
        crate::watch::pause();
    } else {
        crate::watch::retarget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_names_the_root_of_its_drive() {
        assert_eq!(
            drive_root(Path::new(r"\\?\E:\Specs\2026")),
            Some(PathBuf::from(r"E:\"))
        );
        assert_eq!(
            drive_root(Path::new(r"C:\Users")),
            Some(PathBuf::from(r"C:\"))
        );
        assert_eq!(drive_root(Path::new(r"\\?\UNC\nas\share\Specs")), None);
    }
}

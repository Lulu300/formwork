//! How much memory the window's web view keeps, on each platform (SPEC §15): each engine
//! is told to keep only what the window shows, through the setting it offers.

#[cfg(target_os = "linux")]
mod webkitgtk;
#[cfg(windows)]
mod webview2;
#[cfg(target_os = "macos")]
mod wkwebview;

use tauri::{Runtime, WebviewWindow};

#[cfg(target_os = "macos")]
pub use wkwebview::keep_drawing;

/// Makes the web view of `window` keep less memory: WebKit on macOS and Linux frees the
/// pictures no screen shows; WebView2 on Windows lowers its memory use while the window
/// is minimized. A platform without the setting is left as it is.
pub fn save_memory<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    wkwebview::release_pictures(window);
    #[cfg(target_os = "linux")]
    webkitgtk::release_pictures(window);
    #[cfg(windows)]
    webview2::lower_while_minimized(window);
}

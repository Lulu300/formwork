//! How much memory the window's web view keeps, on each platform (SPEC §15): each engine
//! is told to keep only what the window shows, through the setting it offers, and gives
//! its caches back while the window is minimized or hidden.

#[cfg(target_os = "linux")]
mod webkitgtk;
#[cfg(windows)]
mod webview2;
#[cfg(target_os = "macos")]
mod wkwebview;

use tauri::{Runtime, WebviewWindow};

#[cfg(target_os = "linux")]
pub use webkitgtk::memory_pressure;
#[cfg(target_os = "macos")]
pub use wkwebview::keep_drawing;

/// Makes the web view of `window` keep less memory: WebKit on macOS and Linux frees the
/// pictures no screen shows and drops its caches and the host's free heap once the window
/// is minimized or hidden; macOS keeps no URL cache in the app; WebView2 on Windows lowers
/// its memory use while the window is minimized. A platform without the setting is left
/// as it is.
pub fn save_memory<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    {
        wkwebview::release_pictures(window);
        wkwebview::cap_url_cache();
    }
    #[cfg(target_os = "linux")]
    webkitgtk::release_pictures(window);
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    release_when_hidden(window);
    #[cfg(windows)]
    webview2::lower_while_minimized(window);
}

/// How long after the window loses the focus it is checked for minimized or hidden: the
/// minimize animation ends first.
#[cfg(any(target_os = "macos", target_os = "linux"))]
const HIDE_SETTLE: std::time::Duration = std::time::Duration::from_secs(1);

/// Once `window` is minimized or hidden, a moment after it loses the focus, clears the
/// web view's browsing data (its memory caches; the window stores nothing else) and trims
/// the host's heap, once until it gets the focus again.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn release_when_hidden<R: Runtime>(window: &WebviewWindow<R>) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri::WindowEvent;

    let released = Arc::new(AtomicBool::new(false));
    let watched = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(true) => released.store(false, Ordering::Relaxed),
        WindowEvent::Focused(false) => {
            let (window, released) = (watched.clone(), Arc::clone(&released));
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(HIDE_SETTLE).await;
                crate::memory::blocking(move || {
                    let hidden = window.is_minimized().unwrap_or(false)
                        || !window.is_visible().unwrap_or(true);
                    if hidden && !released.swap(true, Ordering::Relaxed) {
                        let _ = window.clear_all_browsing_data();
                        crate::memory::trim_heap();
                    }
                })
                .await;
            });
        }
        _ => {}
    });
}

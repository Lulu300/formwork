//! The WebView2 view of the window on Windows.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Runtime, WebviewWindow, WindowEvent};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_19,
};
use windows_core::Interface;

/// Lowers WebView2's memory use while the window is minimized, and restores it when the
/// window comes back: the use WebView2 documents for an inactive app whose scripts keep
/// running, as a conversion does. Lowered, WebView2 may page some of its memory out to
/// disk, so the level is not lowered when the window merely loses the focus. A WebView2
/// older than 1.0.1823 (`ICoreWebView2_19`) is left as it is.
pub fn lower_while_minimized<R: Runtime>(window: &WebviewWindow<R>) {
    let watched = window.clone();
    let lowered = AtomicBool::new(false);
    window.on_window_event(move |event| {
        // Windows resizes the window to 0 × 0 when it minimizes it, and back when it restores it.
        if !matches!(event, WindowEvent::Resized(_)) {
            return;
        }
        let minimized = watched.is_minimized().unwrap_or(false);
        if lowered.swap(minimized, Ordering::Relaxed) == minimized {
            return;
        }
        let level = if minimized {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let _ = watched.with_webview(move |platform| {
            // SAFETY: COM calls on the window's own WebView2, on the thread that owns it.
            unsafe {
                if let Ok(webview) = platform.controller().CoreWebView2()
                    && let Ok(webview) = webview.cast::<ICoreWebView2_19>()
                {
                    let _ = webview.SetMemoryUsageTargetLevel(level);
                }
            }
        });
    });
}

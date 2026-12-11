//! The WebView2 view of the window on Windows.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Runtime, WebviewWindow, WindowEvent};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_3, ICoreWebView2_19,
};
use webview2_com::TrySuspendCompletedHandler;
use windows_core::Interface;

/// Lowers WebView2's memory use while the window is minimized, and suspends the renderer
/// (`ICoreWebView2_3::TrySuspend` after hiding the controller) when no conversion or
/// preview render is active; restores visibility and resumes when the window comes back.
/// Lowered or suspended, WebView2 pages memory out and pauses timers, so this only runs
/// while minimized, never on mere focus loss. Older WebView2 runtimes lacking
/// `ICoreWebView2_19` or `ICoreWebView2_3` are skipped quietly.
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
        let suspend = minimized && !crate::memory::has_active_jobs();
        let _ = watched.with_webview(move |platform| {
            // SAFETY: COM calls on the window's own WebView2, on the thread that owns it.
            unsafe {
                let controller = platform.controller();
                if let Ok(webview) = controller.CoreWebView2() {
                    if let Ok(v19) = webview.cast::<ICoreWebView2_19>() {
                        let _ = v19.SetMemoryUsageTargetLevel(level);
                    }
                    if let Ok(v3) = webview.cast::<ICoreWebView2_3>() {
                        if suspend {
                            // WebView2 requires the controller to be hidden before TrySuspend.
                            if controller.SetIsVisible(false).is_ok() {
                                let handler =
                                    TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                                let _ = v3.TrySuspend(&handler);
                            }
                        } else if !minimized {
                            let _ = controller.SetIsVisible(true);
                            let _ = v3.Resume();
                        }
                    }
                }
            }
        });
    });
}

//! The WebView2 view of the window on Windows.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use formwork_ops::memory;
use tauri::{Runtime, WebviewWindow, WindowEvent};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_3, ICoreWebView2_19,
};
use webview2_com::TrySuspendCompletedHandler;
use windows_core::Interface;

/// Whether the window is minimized, and whether its renderer is suspended.
#[derive(Default)]
struct Minimized {
    lowered: AtomicBool,
    suspended: AtomicBool,
}

/// Lowers WebView2's memory use while the window is minimized, and suspends the renderer
/// (`ICoreWebView2_3::TrySuspend` after hiding the controller) when no conversion or
/// preview render is active, or once the last one ends while the window is still
/// minimized; the app's heap and working set are trimmed then. Restores visibility and
/// resumes when the window comes back. Lowered or suspended, WebView2 pages memory out and
/// pauses timers, so this only runs while minimized, never on mere focus loss. Older
/// WebView2 runtimes lacking `ICoreWebView2_19` or `ICoreWebView2_3` are skipped quietly.
pub fn lower_while_minimized<R: Runtime>(window: &WebviewWindow<R>) {
    let state = Arc::new(Minimized::default());
    {
        let (window, state) = (window.clone(), Arc::clone(&state));
        // A job kept the renderer awake when the window was minimized: suspend it now.
        memory::on_idle(move || {
            if state.lowered.load(Ordering::Acquire) && window.is_minimized().unwrap_or(false) {
                suspend(&window, &state);
            }
        });
    }
    let watched = window.clone();
    window.on_window_event(move |event| {
        // Windows resizes the window to 0 × 0 when it minimizes it, and back when it restores it.
        if !matches!(event, WindowEvent::Resized(_)) {
            return;
        }
        let minimized = watched.is_minimized().unwrap_or(false);
        if state.lowered.swap(minimized, Ordering::AcqRel) == minimized {
            return;
        }
        if minimized {
            set_level(&watched, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            if !memory::has_active_jobs() {
                suspend(&watched, &state);
            }
        } else {
            set_level(&watched, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            resume(&watched, &state);
        }
    });
}

/// Sets the memory usage target level of the window's WebView2.
fn set_level<R: Runtime>(window: &WebviewWindow<R>, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
    let _ = window.with_webview(move |platform| {
        // SAFETY: COM calls on the window's own WebView2, on the thread that owns it.
        unsafe {
            if let Ok(webview) = platform.controller().CoreWebView2()
                && let Ok(v19) = webview.cast::<ICoreWebView2_19>()
            {
                let _ = v19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

/// Hides the controller and suspends the renderer, once until [`resume`], then trims the
/// app's heap and working set.
fn suspend<R: Runtime>(window: &WebviewWindow<R>, state: &Minimized) {
    if state.suspended.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = window.with_webview(|platform| {
        // SAFETY: COM calls on the window's own WebView2, on the thread that owns it.
        unsafe {
            let controller = platform.controller();
            if let Ok(webview) = controller.CoreWebView2()
                && let Ok(v3) = webview.cast::<ICoreWebView2_3>()
                // WebView2 requires the controller to be hidden before TrySuspend.
                && controller.SetIsVisible(false).is_ok()
            {
                let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = v3.TrySuspend(&handler);
            }
        }
    });
    memory::trim_heap();
    memory::trim_working_set();
}

/// Shows the controller again and resumes the renderer.
fn resume<R: Runtime>(window: &WebviewWindow<R>, state: &Minimized) {
    state.suspended.store(false, Ordering::Release);
    let _ = window.with_webview(|platform| {
        // SAFETY: COM calls on the window's own WebView2, on the thread that owns it.
        unsafe {
            let controller = platform.controller();
            let _ = controller.SetIsVisible(true);
            if let Ok(webview) = controller.CoreWebView2()
                && let Ok(v3) = webview.cast::<ICoreWebView2_3>()
            {
                let _ = v3.Resume();
            }
        }
    });
}

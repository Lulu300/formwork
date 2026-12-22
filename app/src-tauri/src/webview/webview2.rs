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

use super::{Renderer, renderer_step};

/// Whether the window is minimized, as its last resize on the main thread said, and
/// whether its renderer is suspended. Both change on the main thread only.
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
pub(super) fn lower_while_minimized<R: Runtime>(window: &WebviewWindow<R>) {
    let state = Arc::new(Minimized::default());
    {
        let (window, state) = (window.clone(), Arc::clone(&state));
        // A job kept the renderer awake when the window was minimized: suspend it now.
        memory::on_idle(move || {
            if state.lowered.load(Ordering::Acquire) {
                settle(&window, &state);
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
        set_level(
            &watched,
            if minimized {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            },
        );
        settle(&watched, &state);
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

/// Suspends or resumes the renderer to match the window. The step is chosen inside the
/// main-thread call, from the state there, so it follows the resizes before it: a suspend
/// queued just before the window is restored finds it restored and does nothing.
fn settle<R: Runtime>(window: &WebviewWindow<R>, state: &Arc<Minimized>) {
    let state = Arc::clone(state);
    let _ = window.with_webview(move |platform| {
        let step = renderer_step(
            state.lowered.load(Ordering::Acquire),
            state.suspended.load(Ordering::Acquire),
            memory::has_active_jobs(),
        );
        let controller = platform.controller();
        // SAFETY: COM calls on the window's own WebView2, on the thread that owns it.
        unsafe {
            match step {
                Renderer::Suspend => {
                    state.suspended.store(true, Ordering::Release);
                    if let Ok(webview) = controller.CoreWebView2()
                        && let Ok(v3) = webview.cast::<ICoreWebView2_3>()
                        // WebView2 requires the controller to be hidden before TrySuspend.
                        && controller.SetIsVisible(false).is_ok()
                    {
                        let handler = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = v3.TrySuspend(&handler);
                    }
                    memory::trim_heap();
                    memory::trim_working_set();
                }
                Renderer::Resume => {
                    state.suspended.store(false, Ordering::Release);
                    let _ = controller.SetIsVisible(true);
                    if let Ok(webview) = controller.CoreWebView2()
                        && let Ok(v3) = webview.cast::<ICoreWebView2_3>()
                    {
                        let _ = v3.Resume();
                    }
                }
                Renderer::Keep => {}
            }
        }
    });
}

//! The WebKitGTK view of the window on Linux.

use tauri::{Runtime, WebviewWindow};
use webkit2gtk::{CacheModel, WebContextExt, WebViewExt};

/// Frees a picture's pixels as soon as no screen shows it: WebKitGTK's default cache
/// model, `WEBKIT_CACHE_MODEL_WEB_BROWSER`, keeps them for a page it may show again.
pub fn release_pictures<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.with_webview(|platform| {
        if let Some(context) = platform.inner().context() {
            context.set_cache_model(CacheModel::DocumentViewer);
        }
    });
}

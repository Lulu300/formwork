//! The WebKitGTK view of the window on Linux.

use tauri::{Runtime, WebviewWindow};
use webkit2gtk::{CacheModel, SettingsExt, WebContextExt, WebViewExt};

/// Frees a picture's pixels as soon as no screen shows it and disables the back/forward
/// page cache: WebKitGTK's default cache model (`WEBKIT_CACHE_MODEL_WEB_BROWSER`) and wry's
/// default page cache keep decoded content for pages the SPA never navigates back to.
pub fn release_pictures<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.with_webview(|platform| {
        let view = platform.inner();
        if let Some(context) = view.context() {
            context.set_cache_model(CacheModel::DocumentViewer);
        }
        if let Some(settings) = WebViewExt::settings(&view) {
            settings.set_enable_page_cache(false);
        }
    });
}

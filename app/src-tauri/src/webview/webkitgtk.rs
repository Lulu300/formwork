//! The WebKitGTK view of the window on Linux.

use tauri::{Runtime, WebviewWindow};
use webkit2gtk::{
    CacheModel, MemoryPressureSettings, SettingsExt, WebContextExt, WebViewExt, WebsiteDataManager,
};

/// The memory, in MB, past which WebKitGTK's network process starts to free its caches:
/// at a third of it, then harder at half of it. The app loads only local pages.
const NETWORK_MEMORY_LIMIT_MB: u32 = 128;

/// How often, in seconds, the network process checks its memory (WebKit's default: 30).
const MEMORY_POLL_SECONDS: f64 = 10.0;

/// Frees a picture's pixels as soon as no screen shows it and disables the back/forward
/// page cache: WebKitGTK's default cache model (`WEBKIT_CACHE_MODEL_WEB_BROWSER`) and wry's
/// default page cache keep decoded content for pages the SPA never navigates back to.
pub(super) fn release_pictures<R: Runtime>(window: &WebviewWindow<R>) {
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

/// Bounds the memory of WebKitGTK's network processes ([`NETWORK_MEMORY_LIMIT_MB`]). WebKit
/// reads the setting when it makes its first website data manager, so this runs on the
/// main thread after GTK starts and before the window's web view: from a plugin's setup.
/// The web process takes its own setting only from a web context made for it, which Tauri
/// makes itself.
pub(crate) fn memory_pressure() {
    let mut settings = MemoryPressureSettings::new();
    settings.set_memory_limit(NETWORK_MEMORY_LIMIT_MB);
    settings.set_conservative_threshold(0.33);
    settings.set_strict_threshold(0.5);
    settings.set_poll_interval(MEMORY_POLL_SECONDS);
    WebsiteDataManager::set_memory_pressure_settings(&mut settings);
}

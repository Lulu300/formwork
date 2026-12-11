//! The WebKitGTK view of the window on Linux.

use tauri::{Runtime, WebviewWindow};
use webkit2gtk::{
    CacheModel, MemoryPressureSettings, SettingsExt, WebContextExt, WebViewExt, WebsiteDataManager,
};

/// Frees a picture's pixels as soon as no screen shows it, disables the back/forward page
/// cache and installs WebKitGTK memory pressure thresholds so the web process runs GC and
/// releases unused memory aggressively without ever killing the view (`kill_threshold = 0`).
pub fn release_pictures<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.with_webview(|platform| {
        let mut pressure = MemoryPressureSettings::new();
        pressure.set_memory_limit(128);
        pressure.set_conservative_threshold(0.5);
        pressure.set_strict_threshold(0.75);
        pressure.set_poll_interval(5.0);
        pressure.set_kill_threshold(0.0);
        WebsiteDataManager::set_memory_pressure_settings(&mut pressure);

        let view = platform.inner();
        if let Some(context) = view.context() {
            context.set_cache_model(CacheModel::DocumentViewer);
        }
        if let Some(settings) = WebViewExt::settings(view) {
            settings.set_enable_page_cache(false);
        }
    });
}

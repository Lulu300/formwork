//! The Formwork desktop app: one Convert window (SPEC §14) over `formwork-ops`.
//!
//! The commands only forward to `formwork-ops`, so the app picks profiles, names
//! outputs and refuses overwrites exactly like the CLI and the MCP server.

mod commands;

pub use commands::{OpenablePaths, UiLanguage};

use tauri::ipc::Invoke;
use tauri::{Runtime, generate_handler};

/// The handler of every command the window may invoke.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    generate_handler![
        commands::locale,
        commands::set_language,
        commands::list_profiles,
        commands::import_profile,
        commands::form,
        commands::output_path,
        commands::convert,
        commands::open_path,
        commands::reveal_path,
    ]
}

/// Starts the app with the user's profile store.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(formwork_ops::profile_store())
        .manage(OpenablePaths::default())
        .manage(UiLanguage::default())
        .invoke_handler(handler())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

//! The Formwork desktop app: the Convert, Profiles and Settings screens (SPEC §14) over
//! `formwork-ops`.
//!
//! The commands only forward to `formwork-ops`, so the app picks profiles, names
//! outputs and refuses overwrites exactly like the CLI and the MCP server. Only the
//! settings are the app's own.

mod commands;
mod settings;

pub use commands::{OpenablePaths, UiLanguage};
pub use settings::{LoadedSettings, Settings, SettingsFile};

use tauri::ipc::Invoke;
use tauri::{Runtime, generate_handler};

/// The handler of every command the window may invoke.
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    generate_handler![
        commands::locale,
        commands::set_language,
        commands::list_profiles,
        commands::import_profile,
        commands::is_installed,
        commands::slug,
        commands::inspect_template,
        commands::new_blank_profile,
        commands::save_new_profile,
        commands::update_profile,
        commands::replace_template,
        commands::export_profile,
        commands::export_template,
        commands::remove_profile,
        commands::form,
        commands::document_profile,
        commands::output_paths,
        commands::convert,
        commands::open_path,
        commands::reveal_path,
        commands::pdf_engines,
        commands::settings,
        commands::save_settings,
        commands::detect_pdf_engines,
        commands::app_version,
        commands::export_settings,
        commands::import_settings,
        commands::reset_settings,
        commands::profiles_folder,
        commands::installed_profiles,
        commands::change_profiles_dir,
        commands::open_profiles_dir,
        commands::export_all_profiles,
        commands::remove_all_profiles,
    ]
}

/// Starts the app with the user's profile store and settings.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(formwork_ops::profile_store())
        .manage(SettingsFile::in_folder(
            &formwork_core::home::formwork_home(),
        ))
        .manage(OpenablePaths::default())
        .manage(UiLanguage::default())
        .invoke_handler(handler())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

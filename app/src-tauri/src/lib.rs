//! The Formwork desktop app: the Convert, Profiles and Settings screens (SPEC §14) over
//! `formwork-ops`.
//!
//! The commands only forward to `formwork-ops`, so the app picks profiles, names
//! outputs and refuses overwrites exactly like the CLI and the MCP server. Only the
//! settings, the conversion history, the pinned folders and the version that ran last are
//! the app's own.

mod command_line;
mod commands;
mod fonts;
mod history;
mod json_file;
mod memory;
mod pinned;
mod profiles;
mod settings;
mod themes;
mod thumbnails;
mod update_note;
mod updates;
mod watch;
#[cfg(windows)]
mod watch_windows;
mod webview;

pub use commands::UiLanguage;
pub use commands::job::{DiagramCli, JobCli};
pub use commands::open::OpenablePaths;
pub use profiles::{FormworkHome, ProfileListCache};
pub use settings::{LoadedSettings, Settings, SettingsFile};
pub use themes::requests::ThemeRequests;
use updates::PendingUpdate;

use tauri::ipc::Invoke;
use tauri::{Manager, Runtime, WindowEvent, generate_handler};

/// The handler of every command the window may invoke.
#[expect(
    clippy::too_many_lines,
    reason = "the list of every command, one per line"
)]
pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    generate_handler![
        commands::locale,
        commands::set_language,
        commands::tour,
        commands::document::template_styles,
        profiles::list_profiles,
        profiles::is_installed,
        profiles::slug,
        profiles::inspect::inspect_template,
        profiles::inspect::template_language,
        profiles::inspect::template_places,
        profiles::inspect::profile_places,
        profiles::inspect::template_links,
        profiles::inspect::profile_links,
        profiles::inspect::template_layout,
        profiles::inspect::profile_suggestions,
        profiles::install::save_blank_profile,
        profiles::install::save_new_profile,
        profiles::install::save_profile,
        profiles::install::add_variant,
        profiles::install::remove_variant,
        profiles::template::replace_template,
        profiles::template::copy_template,
        profiles::template::template_texts,
        profiles::template::edit_template_texts,
        profiles::template::check_template,
        profiles::template::pending_templates,
        profiles::template::accept_template,
        profiles::template::repair_template,
        profiles::template::restore_template,
        profiles::template::bake_template,
        profiles::template::export_template,
        profiles::template::mark_template,
        profiles::install::export_profile,
        profiles::template::template_copy,
        profiles::install::remove_profile,
        profiles::install::read_bundle,
        profiles::install::import_profiles,
        profiles::preview::profile_previews,
        profiles::preview::render_preview,
        profiles::preview::output_name_preview,
        profiles::preview::date_example,
        profiles::preview::typeset_sample,
        profiles::preview::typography_defaults,
        themes::theme_catalog,
        themes::system_fonts,
        themes::theme_profile_draft,
        themes::save_theme_profile,
        themes::set_theme,
        themes::remove_theme,
        themes::set_theme_file,
        themes::export_theme,
        themes::built_in_words,
        themes::add_theme_variant,
        themes::render::theme_preview,
        themes::gallery::theme_gallery,
        thumbnails::page_thumbnails,
        themes::render::theme_page,
        themes::render::theme_logo,
        commands::document::form,
        commands::document::check_file,
        commands::document::bump_version,
        commands::document::edit_document,
        commands::document::document_choice,
        commands::document::detect_language,
        commands::convert::output_paths,
        commands::convert::existing_outputs,
        commands::convert::convert,
        commands::convert::export_pdf,
        commands::convert::export_theme_pdf,
        commands::convert::built_in_themes,
        commands::open::open_path,
        commands::open::reveal_path,
        commands::document::new_document,
        commands::app_settings::settings,
        commands::app_settings::save_settings,
        commands::app_settings::detect_pdf_engines,
        commands::app_settings::default_font_folders,
        commands::app_version,
        command_line::command_line,
        commands::app_settings::export_settings,
        commands::app_settings::import_settings,
        commands::app_settings::reset_settings,
        commands::profiles_folder::profiles_folder,
        commands::profiles_folder::installed_profiles,
        commands::profiles_folder::change_profiles_dir,
        commands::profiles_folder::open_profiles_dir,
        commands::profiles_folder::export_all_profiles,
        commands::profiles_folder::remove_all_profiles,
        history::recent_files,
        history::most_used_profiles,
        history::forget_file,
        history::relocate_file,
        history::clear_history,
        pinned::pinned_folders,
        pinned::save_pinned_folders,
        pinned::pinned_states,
        pinned::home_snapshot,
        pinned::list_folder,
        pinned::document_summary,
        pinned::is_folder,
        updates::check_update,
        updates::install_update,
        updates::open_release_page,
        update_note::update_note,
        watch::watch_open_file,
    ]
}

/// Starts the app with the user's profile store and settings.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // An AppImage started from a terminal runs the CLI and never returns.
    #[cfg(target_os = "linux")]
    command_line::run_appimage_cli();
    let _runtime = memory::build_runtime();
    tauri::async_runtime::set(_runtime.handle().clone());
    let home = formwork_core::home::formwork_home();
    // Read before anything writes there: files of an earlier version mean Formwork ran
    // before, so a start with no version recorded follows an update from 4.7.0.
    let had_home = update_note::had_home(&home);
    let store = formwork_ops::profile_store();
    // Previews and theme files of profiles removed while the app was closed; off the
    // start-up path.
    {
        let (store, home) = (store.clone(), home.clone());
        std::thread::spawn(move || {
            themes::gallery::prune_caches(&store, &home);
            memory::trim_heap();
        });
    }
    let builder = tauri::Builder::default();
    // WebKitGTK reads its memory settings before the first web view (`webview`): a plugin
    // sets them up after GTK starts and before Tauri makes the window.
    #[cfg(target_os = "linux")]
    let builder = builder.plugin(
        tauri::plugin::Builder::<_, ()>::new("formwork-memory")
            .setup(|_, _| {
                webview::memory_pressure();
                Ok(())
            })
            .build(),
    );
    builder
        .plugin(tauri_plugin_dialog::init())
        // Makes no request by itself: the window asks for a check (`updates`).
        .plugin(tauri_plugin_updater::Builder::new().build())
        // The window shows the preview images and the theme files of the Formwork folder
        // in use, which `FORMWORK_HOME` may move out of the static asset scope. Its web
        // view keeps less memory (`webview`).
        .setup({
            let previews = home.join("cache").join("previews");
            let theme_files = themes::gallery::theme_files(&home);
            let home = home.clone();
            let store = store.clone();
            move |app| {
                // A tour shows the screens as they are, with no note of an update, and
                // leaves the version that ran last alone.
                app.manage(match commands::tour() {
                    Some(_) => update_note::PendingNote::default(),
                    None => update_note::PendingNote::at_start(
                        &home,
                        &app.package_info().version,
                        had_home,
                    ),
                });
                if let Some(window) = app.get_webview_window("main") {
                    webview::save_memory(&window);
                    // Before the window shows: WebKit reads the setting on a change of
                    // the window's visibility.
                    #[cfg(target_os = "macos")]
                    if commands::tour().is_some() {
                        webview::keep_drawing(&window);
                    }
                    // A screenshot of a tour at a set window size, e.g. the smallest.
                    if let Some((width, height)) = commands::tour_window() {
                        window.set_size(tauri::LogicalSize::new(width, height))?;
                    }
                    // Before the watch starts, which tells it the folders it holds.
                    #[cfg(windows)]
                    watch_windows::install(&window);
                }
                // Off the start-up path: the watch reads the folders on its own thread.
                watch::start(app.handle(), home.clone(), store);
                let scope = app.asset_protocol_scope();
                scope.allow_directory(previews, true)?;
                Ok(scope.allow_directory(theme_files, true)?)
            }
        })
        // A folder that answers again, e.g. on a drive plugged in again, is watched.
        .on_window_event(|_, event| {
            if let WindowEvent::Focused(true) = event {
                watch::refresh();
            }
        })
        .manage(store)
        .manage(profiles::ProfileListCache::default())
        .manage(SettingsFile::in_folder(&home))
        .manage(FormworkHome(home.clone()))
        .manage(OpenablePaths::default())
        .manage(UiLanguage::default())
        .manage(themes::requests::ThemeRequests::default())
        .manage(PendingUpdate::default())
        .manage(DiagramCli(formwork_ops::diagram::installed_cli()))
        .manage(JobCli(formwork_ops::diagram::installed_cli()))
        .invoke_handler(handler())
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_, event| {
            // A conversion or a preview render still running stops with the app.
            if let tauri::RunEvent::Exit = event {
                commands::job::stop_jobs();
            }
        });
}

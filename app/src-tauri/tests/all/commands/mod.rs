//! The app commands, called through Tauri's IPC as the window calls them, on a
//! temporary Formwork home with synthetic profiles. This file holds the mock app and
//! what the command groups share.

mod conversion;
mod history;
mod pdf;
mod profiles;
mod settings;
mod templates;
mod themes;

use crate::common::Home;
use formwork_ops::ProfileStore;
use serde_json::{Value, json};
use std::path::PathBuf;
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

/// The origin of the app's own pages, the only one allowed to call the commands. Tauri
/// serves them from `http://tauri.localhost` on Windows.
const APP_ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The app on a temporary home, with its window.
struct TestApp {
    home: Home,
    _app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl TestApp {
    /// The app without a diagram CLI: its diagrams stay code (MER-02). Its conversions and
    /// preview renders run in the CLI built with these tests, as in every `TestApp`.
    fn new() -> Self {
        Self::with_cli(|_| None)
    }

    /// The app whose diagrams the CLI `cli` draws, given the temporary home.
    fn with_cli(cli: impl FnOnce(&Home) -> Option<PathBuf>) -> Self {
        let home = Home::new();
        let cli = cli(&home);
        let app = mock_builder()
            .manage(ProfileStore::in_home(home.root()))
            .manage(formwork_app_lib::OpenablePaths::default())
            .manage(formwork_app_lib::UiLanguage::default())
            .manage(formwork_app_lib::DiagramCli(cli))
            .manage(formwork_app_lib::JobCli(built_cli()))
            .manage(formwork_app_lib::ThemeRequests::default())
            .manage(formwork_app_lib::ProfileListCache::default())
            .manage(formwork_app_lib::SettingsFile::in_folder(home.root()))
            .manage(formwork_app_lib::FormworkHome(home.root().to_path_buf()))
            .invoke_handler(formwork_app_lib::handler())
            .build(mock_context(tauri::test::noop_assets()))
            .expect("mock app");
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("window");
        Self {
            home,
            _app: app,
            window,
        }
    }

    /// Invokes a command with JSON arguments; the error is what the window receives.
    fn invoke(&self, cmd: &str, args: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: APP_ORIGIN.parse().expect("url"),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        get_ipc_response(&self.window, request)
            .map(|body| body.deserialize().expect("JSON response"))
    }

    fn convert(&self, request: Value) -> Result<Value, Value> {
        self.invoke("convert", json!({ "request": request }))
    }
}

const SPEC: &str =
    "---\ntitle: Spec\nversion: \"1.2\"\nprofile: corp\n---\n# Scope\n\nBody text.\n";

/// The `formwork` CLI built with these tests (`target/<profile>/formwork`), as the app
/// finds the one installed beside it, e.g. to render theme PDFs and pages; `None` when it
/// was not built.
fn built_cli() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "formwork.exe"
    } else {
        "formwork"
    };
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// The profile family `id` as the window gets it from the list.
fn listed(app: &TestApp, id: &str) -> Value {
    let listed = app.invoke("list_profiles", json!({})).expect("list");
    listed["value"]
        .as_array()
        .expect("profiles")
        .iter()
        .find(|p| p["id"] == id)
        .unwrap_or_else(|| panic!("{id} is not listed"))
        .clone()
}

/// Whether Word is installed: tests never drive it, so those that need a missing engine
/// skip.
fn word_installed() -> bool {
    let installed = formwork_pdf::available().contains(&formwork_pdf::Engine::Word);
    if installed {
        eprintln!("skipped: Word is installed");
    }
    installed
}

fn message(error: &Value) -> &str {
    error["message"].as_str().expect("message")
}

/// The ids of `warnings`, in order.
fn warning_ids(warnings: &Value) -> Vec<&str> {
    warnings
        .as_array()
        .expect("warnings")
        .iter()
        .map(|w| w["id"].as_str().expect("id"))
        .collect()
}

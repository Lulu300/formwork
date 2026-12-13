//! Desktop entry point for the Formwork webview and its native commands.

// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    formwork_app_lib::run()
}

//! Desktop application: windows, files, menus and updates around the web app.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). It only does what
//! the browser cannot do; the engine runs as WebAssembly in the webview
//! (docs/06-architecture.md §1).

// Release builds on Windows open no console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Opens the main window, which loads the web app.
fn main() -> Result<(), tauri::Error> {
    // `generate_context!` is Tauri's own macro: it embeds tauri.conf.json, the
    // icons and the web app built into dist/.
    tauri::Builder::default().run(tauri::generate_context!())
}

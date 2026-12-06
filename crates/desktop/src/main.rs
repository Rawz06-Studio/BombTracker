//! Desktop application: windows, files, menus and updates around the web app.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). It only does what
//! the browser cannot do; the engine runs as WebAssembly in the webview
//! (docs/06-architecture.md §1).

// Release builds on Windows open no console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialog_window;
mod packs;
mod protocol;
mod rename;
mod storage;
mod store_install;
mod update;
mod window;

use crate::dialog_window::{DialogRequest, PendingDialog};
use crate::packs::{PackEntry, PackFilesOutput, PackFolders};
use crate::storage::Storage;
use crate::store_install::Installer;
use crate::update::UpdateInfo;
use crate::window::WindowPlace;
use notify::{Event, RecursiveMode, Watcher};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State, Window, WindowEvent};

/// The event sent to the web app when a file of a pack changes.
const PACKS_CHANGED: &str = "packs-changed";

/// The event sent to the web app when the window moves or is resized.
const WINDOW_CHANGED: &str = "window-changed";

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    update::check(&app).await
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

#[tauri::command]
fn window_place(window: Window) -> Result<WindowPlace, String> {
    window::place_of(&window)
}

#[tauri::command]
fn move_window(window: Window, place: WindowPlace) -> Result<(), String> {
    window::move_to(&window, place)
}

#[tauri::command]
fn fit_window(window: Window, width: f64, height: f64, keep_center: bool) -> Result<(), String> {
    window::fit_to(&window, width, height, keep_center)
}

#[tauri::command]
fn release_window(window: Window) -> Result<(), String> {
    window::release(&window)
}

#[tauri::command]
fn set_always_on_top(window: Window, on_top: bool) -> Result<(), String> {
    window::set_on_top(&window, on_top)
}

/// Async: Tauri asks that windows be created outside the main thread.
#[tauri::command]
async fn open_dialog_window(
    app: AppHandle,
    kind: String,
    init: String,
    title: String,
) -> Result<(), String> {
    dialog_window::open(&app, DialogRequest { kind, init }, &title)
}

#[tauri::command]
fn dialog_request(pending: State<'_, PendingDialog>) -> Result<Option<DialogRequest>, String> {
    dialog_window::take_request(&pending)
}

#[tauri::command]
fn show_dialog_window(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    dialog_window::show(&app, width, height)
}

#[tauri::command]
fn close_dialog_window(app: AppHandle) -> Result<(), String> {
    dialog_window::close(&app)
}

#[tauri::command]
fn list_packs(folders: State<'_, PackFolders>) -> Vec<PackEntry> {
    folders.list()
}

#[tauri::command]
fn read_pack(folders: State<'_, PackFolders>, id: String) -> Result<PackFilesOutput, String> {
    folders.read(&id)
}

/// The folder where the player adds packs by hand.
#[tauri::command]
fn packs_folder(folders: State<'_, PackFolders>) -> String {
    folders.user.to_string_lossy().to_string()
}

/// Starts installing the pack `id` from the store.
#[tauri::command]
fn begin_pack_install(installer: State<'_, Installer>, id: String) -> Result<(), String> {
    installer.begin(&id)
}

/// One file of a pack being installed: its bytes as the body, the pack and
/// the path in the `pack` and `path` headers, escaped like a URL.
#[tauri::command]
fn write_pack_file(installer: State<'_, Installer>, request: Request<'_>) -> Result<(), String> {
    let header = |name: &str| -> Result<String, String> {
        let value: &str = request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| format!("The `{name}` of the file is missing."))?;
        store_install::percent_decoded(value)
    };
    let InvokeBody::Raw(content) = request.body() else {
        return Err("The file must be sent as bytes.".to_string());
    };
    installer.write(&header("pack")?, &header("path")?, content)
}

#[tauri::command]
fn finish_pack_install(installer: State<'_, Installer>, id: String) -> Result<(), String> {
    installer.finish(&id)
}

#[tauri::command]
fn uninstall_pack(installer: State<'_, Installer>, id: String) -> Result<(), String> {
    installer.uninstall(&id)
}

#[tauri::command]
fn open_packs_folder(folders: State<'_, PackFolders>) -> Result<(), String> {
    packs::open_in_file_manager(&folders.user)
}

#[tauri::command]
fn load_recent(storage: State<'_, Storage>) -> Result<Option<String>, String> {
    storage.load_recent()
}

#[tauri::command]
fn save_recent(storage: State<'_, Storage>, content: String) -> Result<(), String> {
    storage.save_recent(&content)
}

#[tauri::command]
fn load_settings(storage: State<'_, Storage>) -> Result<Option<String>, String> {
    storage.load_settings()
}

#[tauri::command]
fn save_settings(storage: State<'_, Storage>, content: String) -> Result<(), String> {
    storage.save_settings(&content)
}

#[tauri::command]
fn load_session(storage: State<'_, Storage>, id: String) -> Result<Option<String>, String> {
    storage.load_session(&id)
}

#[tauri::command]
fn save_session(storage: State<'_, Storage>, id: String, content: String) -> Result<(), String> {
    storage.save_session(&id, &content)
}

#[tauri::command]
fn delete_session(storage: State<'_, Storage>, id: String) -> Result<(), String> {
    storage.delete_session(&id)
}

#[tauri::command]
fn save_preset(
    storage: State<'_, Storage>,
    name: String,
    content: String,
) -> Result<String, String> {
    storage.save_preset(&name, &content)
}

/// Opens the main window, which loads the web app.
fn main() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .register_uri_scheme_protocol(protocol::SCHEME, |context, request| {
            let folders: State<'_, PackFolders> = context.app_handle().state();
            protocol::serve(&folders, &request)
        })
        .setup(|app| {
            // Before anything reads them, so the player keeps their files.
            rename::move_old_folders(&app.path().app_data_dir()?, &app.path().document_dir()?)
                .map_err(|error| format!("Cannot move the RawZTracker folders: {error}"))?;
            let folders: PackFolders = pack_folders(app.handle())?;
            watch_packs(app.handle(), &folders)?;
            app.manage(Installer {
                staging: app
                    .path()
                    .document_dir()?
                    .join(rename::DOCUMENTS_FOLDER)
                    .join(".store"),
                user: folders.user.clone(),
            });
            app.manage(folders);
            app.manage(PendingDialog(Mutex::new(None)));
            app.manage(Storage {
                data: app.path().app_data_dir()?,
                presets: app
                    .path()
                    .document_dir()?
                    .join(rename::DOCUMENTS_FOLDER)
                    .join("presets"),
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let is_main: bool = window.label() == dialog_window::MAIN;
            // Tauri's event list is open to additions: only these matter.
            if is_main && matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
                // A failed emit only means the web app does not listen yet.
                let _ignored = window.emit_to(dialog_window::MAIN, WINDOW_CHANGED, ());
            }
            if window.label() == dialog_window::DIALOG && matches!(event, WindowEvent::Destroyed) {
                dialog_window::closed(window.app_handle());
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            check_update,
            install_update,
            window_place,
            move_window,
            fit_window,
            release_window,
            set_always_on_top,
            open_dialog_window,
            dialog_request,
            show_dialog_window,
            close_dialog_window,
            list_packs,
            read_pack,
            packs_folder,
            open_packs_folder,
            begin_pack_install,
            write_pack_file,
            finish_pack_install,
            uninstall_pack,
            load_recent,
            save_recent,
            load_settings,
            save_settings,
            load_session,
            save_session,
            delete_session,
            save_preset
        ])
        // `generate_context!` is Tauri's own macro: it embeds tauri.conf.json,
        // the icons and the web app built into dist/.
        .run(tauri::generate_context!())
}

fn pack_folders(app: &AppHandle) -> Result<PackFolders, Box<dyn std::error::Error>> {
    let user: PathBuf = app
        .path()
        .document_dir()?
        .join(rename::DOCUMENTS_FOLDER)
        .join("packs");
    fs::create_dir_all(&user)?;
    Ok(PackFolders {
        official: official_packs(app)?,
        user,
    })
}

/// While developing, the packs of the repository, so that editing them
/// reloads the app; in a release, the packs bundled with it.
fn official_packs(app: &AppHandle) -> Result<PathBuf, tauri::Error> {
    if cfg!(debug_assertions) {
        return Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs"));
    }
    Ok(app.path().resource_dir()?.join("packs"))
}

/// Tells the web app which pack changed, so that it reloads it.
fn watch_packs(app: &AppHandle, folders: &PackFolders) -> notify::Result<()> {
    let handle: AppHandle = app.clone();
    let watched: PackFolders = PackFolders {
        official: folders.official.clone(),
        user: folders.user.clone(),
    };
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        let Ok(event) = result else {
            return;
        };
        for path in &event.paths {
            if let Some(pack) = watched.pack_of(path) {
                // A failed emit only means no window listens yet.
                let _ignored = handle.emit(PACKS_CHANGED, pack);
            }
        }
    })?;
    watcher.watch(&folders.user, RecursiveMode::Recursive)?;
    if cfg!(debug_assertions) {
        watcher.watch(&folders.official, RecursiveMode::Recursive)?;
    }
    // The watcher stops when dropped: the app keeps it until it closes.
    app.manage(WatcherHandle(Box::new(watcher)));
    Ok(())
}

/// Keeps the file watcher alive.
struct WatcherHandle(
    #[allow(dead_code, reason = "only kept alive")] Box<dyn Watcher + Send + Sync>,
);

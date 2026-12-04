//! Updates of the app itself (docs/06-architecture.md §9, docs/07-interface.md
//! §3.11), with Tauri's updater: it reads `latest.json` from the latest GitHub
//! release and checks the signature of what it downloads.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

/// A newer version than the one running, as the web app shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    /// The release notes, in Markdown.
    pub notes: Option<String>,
}

fn updater(app: &AppHandle) -> Result<Updater, String> {
    app.updater()
        .map_err(|error| format!("cannot start the updater: {error}"))
}

async fn newer_version(app: &AppHandle) -> Result<Option<Update>, String> {
    updater(app)?
        .check()
        .await
        .map_err(|error| format!("cannot check for updates: {error}"))
}

/// The newer version, if there is one.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let found: Option<Update> = newer_version(app).await?;
    Ok(found.map(|update| UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update.body.clone(),
    }))
}

/// Downloads and installs the newer version, then restarts the app on it.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update: Update = newer_version(app)
        .await?
        .ok_or_else(|| "there is no newer version".to_string())?;
    update
        .download_and_install(|_received, _total| {}, || {})
        .await
        .map_err(|error| format!("cannot install the update: {error}"))?;
    app.restart()
}

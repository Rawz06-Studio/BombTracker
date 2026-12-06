//! The dialog window: *Create room*, *Join room*, the choice of a room's
//! preset and the update open in a real window of the app, modal and centred
//! on the main window, instead of being drawn over the page
//! (docs/07-interface.md §5).
//!
//! The main window keeps the logic: the dialog window only shows the form and
//! sends what the player chose back through Tauri events.

use crate::window::Area;
use serde::Serialize;
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position, Size,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

/// The label of the main window, as Tauri names the first window.
pub const MAIN: &str = "main";

/// The label of the dialog window; there is at most one at a time.
pub const DIALOG: &str = "dialog";

/// The event sent to the main window when the dialog window is gone.
const DIALOG_CLOSED: &str = "dialog-closed";

/// Which dialog the dialog window shows, and what it starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DialogRequest {
    /// `room`, `room-choice` or `update`: the web app knows them.
    pub kind: String,
    /// The dialog's starting values, as JSON written by the web app.
    pub init: String,
}

/// The request of the dialog window being opened, until it reads it.
pub struct PendingDialog(pub Mutex<Option<DialogRequest>>);

fn main_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window(MAIN)
        .ok_or_else(|| "The main window is gone.".to_string())
}

/// Opens the dialog window, hidden until its page has measured its size.
/// The main window is disabled meanwhile: it waits for the answer.
pub fn open(app: &AppHandle, request: DialogRequest, title: &str) -> Result<(), String> {
    if let Some(previous) = app.get_webview_window(DIALOG) {
        previous.destroy().map_err(|error| error.to_string())?;
    }
    let main: WebviewWindow = main_window(app)?;
    let pending: tauri::State<'_, PendingDialog> = app.state();
    let mut slot = pending
        .0
        .lock()
        .map_err(|_poisoned| "The dialog request is unreadable.".to_string())?;
    *slot = Some(request);
    drop(slot);
    WebviewWindowBuilder::new(app, DIALOG, WebviewUrl::App("index.html".into()))
        .title(title)
        .parent(&main)
        .map_err(|error| error.to_string())?
        .inner_size(420.0, 320.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .visible(false)
        .disable_drag_drop_handler()
        .build()
        .map_err(|error| error.to_string())?;
    set_main_enabled(&main, false)
}

/// Disables or enables the main window while a dialog window is open. On
/// macOS, Tauri disables a window by covering it with a sheet, which takes
/// the clicks of the dialog window too and freezes the app: there, the page
/// of the main window blocks its own input instead (dialogs.ts).
#[cfg(not(target_os = "macos"))]
fn set_main_enabled(main: &WebviewWindow, enabled: bool) -> Result<(), String> {
    main.set_enabled(enabled).map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn set_main_enabled(_main: &WebviewWindow, _enabled: bool) -> Result<(), String> {
    Ok(())
}

/// What the dialog window shows; read once, when its page starts.
pub fn take_request(pending: &PendingDialog) -> Result<Option<DialogRequest>, String> {
    let mut slot = pending
        .0
        .lock()
        .map_err(|_poisoned| "The dialog request is unreadable.".to_string())?;
    Ok(slot.take())
}

/// Gives the dialog window the size of its content, centres it on the main
/// window and shows it.
pub fn show(app: &AppHandle, width: f64, height: f64) -> Result<(), String> {
    let dialog: WebviewWindow = app
        .get_webview_window(DIALOG)
        .ok_or_else(|| "The dialog window is gone.".to_string())?;
    let main: WebviewWindow = main_window(app)?;
    dialog
        .set_size(Size::Logical(LogicalSize::new(width, height)))
        .map_err(|error| error.to_string())?;
    let parent_position: PhysicalPosition<i32> =
        main.outer_position().map_err(|error| error.to_string())?;
    let parent_size: PhysicalSize<u32> = main.outer_size().map_err(|error| error.to_string())?;
    let own_size: PhysicalSize<u32> = dialog.outer_size().map_err(|error| error.to_string())?;
    let parent: Area = Area {
        x: parent_position.x,
        y: parent_position.y,
        width: parent_size.width,
        height: parent_size.height,
    };
    let (x, y): (i32, i32) = centred_in(parent, own_size.width, own_size.height);
    dialog
        .set_position(Position::Physical(PhysicalPosition::new(x, y)))
        .map_err(|error| error.to_string())?;
    dialog.show().map_err(|error| error.to_string())?;
    dialog.set_focus().map_err(|error| error.to_string())
}

pub fn close(app: &AppHandle) -> Result<(), String> {
    match app.get_webview_window(DIALOG) {
        Some(dialog) => dialog.destroy().map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

/// Once the dialog window is gone, gives the hand back to the main window and
/// tells it, so that a dialog closed by its title bar counts as cancelled.
pub fn closed(app: &AppHandle) {
    let Ok(main) = main_window(app) else {
        return;
    };
    // If these fail the app is closing: nothing is left to give back.
    let _enabled = set_main_enabled(&main, true);
    let _focused = main.set_focus();
    let _sent = main.emit_to(MAIN, DIALOG_CLOSED, ());
}

/// Where a window of `width` × `height` goes to be centred in `parent`.
fn centred_in(parent: Area, width: u32, height: u32) -> (i32, i32) {
    let half_gap = |outer: u32, inner: u32| -> i32 {
        let gap: i64 = (i64::from(outer) - i64::from(inner)) / 2;
        i32::try_from(gap).unwrap_or(0)
    };
    (
        parent.x + half_gap(parent.width, width),
        parent.y + half_gap(parent.height, height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parent() -> Area {
        Area {
            x: 100,
            y: 50,
            width: 800,
            height: 600,
        }
    }

    #[test]
    fn a_dialog_is_centred_on_the_main_window() {
        assert_eq!(centred_in(parent(), 400, 200), (300, 250));
    }

    #[test]
    fn a_dialog_bigger_than_the_main_window_overflows_it_evenly() {
        assert_eq!(centred_in(parent(), 1000, 600), (0, 50));
    }
}

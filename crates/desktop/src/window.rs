//! The main window: where it is, how big, and whether it stays on top
//! (docs/07-interface.md §5).

use serde::{Deserialize, Serialize};
use tauri::{LogicalSize, Monitor, PhysicalPosition, PhysicalSize, Position, Size, Window};

/// The place and size of the window, in pixels of the screen, as the web app
/// sends and receives it (`WindowPlaceView`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// A screen area, in pixels: where a monitor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// How much of the window's top must be on a screen to be grabbed, in pixels.
const GRAB_MARGIN: i32 = 40;

/// The smallest window, as in tauri.conf.json.
const MIN_WIDTH: u32 = 200;
const MIN_HEIGHT: u32 = 150;

pub fn place_of(window: &Window) -> Result<WindowPlace, String> {
    let position: PhysicalPosition<i32> =
        window.outer_position().map_err(|error| error.to_string())?;
    let size: PhysicalSize<u32> = window.inner_size().map_err(|error| error.to_string())?;
    Ok(WindowPlace {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

/// Puts the window at `place`. The size is always applied; the position only
/// when the top of the window would be on a screen, so that a window saved
/// on a screen that is now unplugged does not open out of reach.
pub fn move_to(window: &Window, place: WindowPlace) -> Result<(), String> {
    let size: PhysicalSize<u32> =
        PhysicalSize::new(place.width.max(MIN_WIDTH), place.height.max(MIN_HEIGHT));
    window
        .set_size(Size::Physical(size))
        .map_err(|error| error.to_string())?;
    let monitors: Vec<Monitor> = window
        .available_monitors()
        .map_err(|error| error.to_string())?;
    let screens: Vec<Area> = monitors.iter().map(area_of).collect();
    if is_reachable(place, &screens) {
        window
            .set_position(Position::Physical(PhysicalPosition::new(place.x, place.y)))
            .map_err(|error| error.to_string())?;
    } else {
        window.center().map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Gives the window the size of the tracker, in logical pixels, and keeps the
/// player from resizing it: layouts keep their size (docs/07-interface.md §5).
pub fn fit_to(window: &Window, width: f64, height: f64) -> Result<(), String> {
    window
        .set_resizable(false)
        .map_err(|error| error.to_string())?;
    let size: LogicalSize<f64> = LogicalSize::new(
        width.max(f64::from(MIN_WIDTH)),
        height.max(f64::from(MIN_HEIGHT)),
    );
    window
        .set_size(Size::Logical(size))
        .map_err(|error| error.to_string())
}

/// Lets the player resize the window again, away from the tracker.
pub fn release(window: &Window) -> Result<(), String> {
    window
        .set_resizable(true)
        .map_err(|error| error.to_string())
}

pub fn set_on_top(window: &Window, on_top: bool) -> Result<(), String> {
    window
        .set_always_on_top(on_top)
        .map_err(|error| error.to_string())
}

fn area_of(monitor: &Monitor) -> Area {
    Area {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width,
        height: monitor.size().height,
    }
}

/// Whether a strip of the window's top, where it is grabbed, is on a screen.
fn is_reachable(place: WindowPlace, screens: &[Area]) -> bool {
    let left: i64 = i64::from(place.x);
    let right: i64 = left + i64::from(place.width);
    let top: i64 = i64::from(place.y);
    let margin: i64 = i64::from(GRAB_MARGIN);
    screens.iter().any(|screen| {
        let screen_left: i64 = i64::from(screen.x);
        let screen_right: i64 = screen_left + i64::from(screen.width);
        let screen_top: i64 = i64::from(screen.y);
        let screen_bottom: i64 = screen_top + i64::from(screen.height);
        let overlap: i64 = right.min(screen_right) - left.max(screen_left);
        overlap >= margin && top >= screen_top && top + margin <= screen_bottom
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    fn place(x: i32, y: i32) -> WindowPlace {
        WindowPlace {
            x,
            y,
            width: 300,
            height: 320,
        }
    }

    #[test]
    fn a_window_on_the_screen_keeps_its_place() {
        assert!(is_reachable(place(100, 100), &[SCREEN]));
        assert!(is_reachable(place(-200, 0), &[SCREEN]));
    }

    #[test]
    fn a_window_out_of_reach_is_not_put_back_there() {
        assert!(!is_reachable(place(2500, 100), &[SCREEN]));
        assert!(!is_reachable(place(100, -50), &[SCREEN]));
        assert!(!is_reachable(place(100, 1060), &[SCREEN]));
        assert!(!is_reachable(place(100, 100), &[]));
    }

    #[test]
    fn a_second_screen_counts() {
        let left_screen: Area = Area {
            x: -1280,
            y: 0,
            width: 1280,
            height: 1024,
        };
        assert!(is_reachable(place(-1000, 200), &[SCREEN, left_screen]));
    }
}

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
        let outer: PhysicalSize<u32> = window.outer_size().map_err(|error| error.to_string())?;
        keep_on_screen(
            window,
            WindowPlace {
                width: outer.width,
                height: outer.height,
                ..place
            },
        )
    } else {
        window.center().map_err(|error| error.to_string())
    }
}

/// Gives the window the size of the tracker, in logical pixels, and keeps the
/// player from resizing it: layouts keep their size (docs/07-interface.md §5).
/// `keep_center`: the window shrinks or grows around its middle, so that a
/// tracker opened from the home screen stays where the home window was.
pub fn fit_to(window: &Window, width: f64, height: f64, keep_center: bool) -> Result<(), String> {
    let before: WindowPlace = outer_place_of(window)?;
    window
        .set_resizable(false)
        .map_err(|error| error.to_string())?;
    let size: LogicalSize<f64> = LogicalSize::new(
        width.max(f64::from(MIN_WIDTH)),
        height.max(f64::from(MIN_HEIGHT)),
    );
    let inner_before: PhysicalSize<u32> = window.inner_size().map_err(|error| error.to_string())?;
    window
        .set_size(Size::Logical(size))
        .map_err(|error| error.to_string())?;
    // Some systems apply the new size later: it is computed, not read back.
    let inner_after: PhysicalSize<u32> =
        size.to_physical(window.scale_factor().map_err(|error| error.to_string())?);
    let after: WindowPlace = resized(before, inner_before, inner_after, keep_center);
    keep_on_screen(window, after)
}

/// `before` with its inner size going from `inner_before` to `inner_after`,
/// around its middle or from its top left corner.
fn resized(
    before: WindowPlace,
    inner_before: PhysicalSize<u32>,
    inner_after: PhysicalSize<u32>,
    keep_center: bool,
) -> WindowPlace {
    let grow_x: i64 = i64::from(inner_after.width) - i64::from(inner_before.width);
    let grow_y: i64 = i64::from(inner_after.height) - i64::from(inner_before.height);
    let width: u32 = u32::try_from(i64::from(before.width) + grow_x).unwrap_or(inner_after.width);
    let height: u32 =
        u32::try_from(i64::from(before.height) + grow_y).unwrap_or(inner_after.height);
    let (x, y): (i64, i64) = if keep_center {
        (
            i64::from(before.x) - grow_x / 2,
            i64::from(before.y) - grow_y / 2,
        )
    } else {
        (i64::from(before.x), i64::from(before.y))
    };
    WindowPlace {
        x: i32::try_from(x).unwrap_or(before.x),
        y: i32::try_from(y).unwrap_or(before.y),
        width,
        height,
    }
}

/// Where the window is and its size with its frame, in pixels of the screen.
fn outer_place_of(window: &Window) -> Result<WindowPlace, String> {
    let position: PhysicalPosition<i32> =
        window.outer_position().map_err(|error| error.to_string())?;
    let size: PhysicalSize<u32> = window.outer_size().map_err(|error| error.to_string())?;
    Ok(WindowPlace {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

/// Moves the window back inside the screen it is mostly on, when a new size
/// made it go past an edge: a small tracker in the middle of the screen gives
/// back a large home window that would end off screen.
fn keep_on_screen(window: &Window, place: WindowPlace) -> Result<(), String> {
    let current: WindowPlace = outer_place_of(window)?;
    let screens: Vec<Area> = window
        .available_monitors()
        .map_err(|error| error.to_string())?
        .iter()
        .map(work_area_of)
        .collect();
    match inside_screen(place, &screens) {
        Some((x, y)) if (x, y) != (current.x, current.y) => window
            .set_position(Position::Physical(PhysicalPosition::new(x, y)))
            .map_err(|error| error.to_string()),
        Some(_) | None => Ok(()),
    }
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

/// The part of a monitor that windows may use, without the task bar or dock.
fn work_area_of(monitor: &Monitor) -> Area {
    let work_area = monitor.work_area();
    Area {
        x: work_area.position.x,
        y: work_area.position.y,
        width: work_area.size.width,
        height: work_area.size.height,
    }
}

/// Where the window goes to be whole on the screen it overlaps most, or as
/// much as fits from the top left corner. None when it is on no screen.
fn inside_screen(place: WindowPlace, screens: &[Area]) -> Option<(i32, i32)> {
    let screen: &Area = screens
        .iter()
        .filter(|screen| overlap(place, screen) > 0)
        .max_by_key(|screen| overlap(place, screen))?;
    let x: i32 = along(place.x, place.width, screen.x, screen.width);
    let y: i32 = along(place.y, place.height, screen.y, screen.height);
    Some((x, y))
}

/// The start of a window side of `length` at `start`, moved inside a screen
/// side; a window longer than the screen starts at the screen's start.
fn along(start: i32, length: u32, screen_start: i32, screen_length: u32) -> i32 {
    let end: i64 = i64::from(start) + i64::from(length);
    let screen_end: i64 = i64::from(screen_start) + i64::from(screen_length);
    let moved_back: i64 = if end > screen_end {
        i64::from(start) - (end - screen_end)
    } else {
        i64::from(start)
    };
    let inside: i64 = moved_back.max(i64::from(screen_start));
    i32::try_from(inside).unwrap_or(screen_start)
}

/// How many pixels of the window are on `screen`.
fn overlap(place: WindowPlace, screen: &Area) -> i64 {
    let width: i64 = (i64::from(place.x) + i64::from(place.width))
        .min(i64::from(screen.x) + i64::from(screen.width))
        - i64::from(place.x).max(i64::from(screen.x));
    let height: i64 = (i64::from(place.y) + i64::from(place.height))
        .min(i64::from(screen.y) + i64::from(screen.height))
        - i64::from(place.y).max(i64::from(screen.y));
    width.max(0) * height.max(0)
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
    fn a_window_past_the_edge_comes_back_inside() {
        let home: WindowPlace = WindowPlace {
            x: 1700,
            y: 900,
            width: 900,
            height: 700,
        };
        assert_eq!(inside_screen(home, &[SCREEN]), Some((1020, 380)));
        assert_eq!(inside_screen(place(100, 100), &[SCREEN]), Some((100, 100)));
    }

    #[test]
    fn a_tracker_opened_from_home_keeps_the_middle_of_the_window() {
        let home: WindowPlace = WindowPlace {
            x: 500,
            y: 200,
            width: 962,
            height: 712,
        };
        let tracker = resized(
            home,
            PhysicalSize::new(960, 680),
            PhysicalSize::new(300, 400),
            true,
        );
        assert_eq!((tracker.x, tracker.y), (830, 340));
        assert_eq!((tracker.width, tracker.height), (302, 432));
        let kept = resized(
            home,
            PhysicalSize::new(960, 680),
            PhysicalSize::new(300, 400),
            false,
        );
        assert_eq!((kept.x, kept.y), (500, 200));
    }

    #[test]
    fn a_window_larger_than_the_screen_starts_at_its_corner() {
        let huge: WindowPlace = WindowPlace {
            x: 300,
            y: 200,
            width: 2500,
            height: 1200,
        };
        assert_eq!(inside_screen(huge, &[SCREEN]), Some((0, 0)));
        assert_eq!(inside_screen(place(5000, 100), &[SCREEN]), None);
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

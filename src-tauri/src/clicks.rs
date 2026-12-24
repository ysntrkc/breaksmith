//! A break in a corner of the screen must not be in the way: only its buttons take clicks, all others
//! go to the app below.

use serde_json::Value;
use tauri::WebviewWindow;

/// Something to click, in the units of the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Reads what the page sends, a list of [x, y, width, height].
pub fn read(value: &Value) -> Vec<Spot> {
    let spots = value.as_array().into_iter().flatten();
    spots
        .filter_map(|spot| {
            let number = |index: usize| spot[index].as_f64();
            Some(Spot { x: number(0)?, y: number(1)?, width: number(2)?, height: number(3)? })
        })
        .collect()
}

/// X11 and Wayland know which parts of a window take the mouse.
#[cfg(target_os = "linux")]
pub fn keep_only(window: &WebviewWindow, spots: Vec<Spot>) {
    use gtk::cairo::{RectangleInt, Region};
    use gtk::prelude::WidgetExt;
    let on_main = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(window) = on_main.gtk_window() else { return };
        let mut areas: Vec<RectangleInt> = spots
            .iter()
            .map(|spot| {
                let (x, y) = (spot.x.floor(), spot.y.floor());
                let (right, bottom) = ((spot.x + spot.width).ceil(), (spot.y + spot.height).ceil());
                RectangleInt::new(x as i32, y as i32, (right - x) as i32, (bottom - y) as i32)
            })
            .collect();
        if areas.is_empty() {
            // No area at all would mean the whole window.
            areas.push(RectangleInt::new(0, 0, 1, 1));
        }
        window.input_shape_combine_region(Some(&Region::create_rectangles(&areas)));
    });
}

/// Windows and the Mac only know this for a whole window, so it changes with the place of the mouse.
#[cfg(not(target_os = "linux"))]
pub fn keep_only(window: &WebviewWindow, spots: Vec<Spot>) {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::Duration;
    use tauri::Manager;
    static SPOTS: Mutex<Option<HashMap<String, Vec<Spot>>>> = Mutex::new(None);

    let label = window.label().to_string();
    let is_followed = SPOTS.lock().unwrap().get_or_insert_default().insert(label.clone(), spots).is_some();
    if is_followed {
        return;
    }
    let app = window.app_handle().clone();
    std::thread::spawn(move || {
        while let Some(window) = app.get_webview_window(&label) {
            let spots = SPOTS.lock().unwrap().as_ref().and_then(|all| all.get(&label).cloned()).unwrap_or_default();
            crate::monitors::on_main(&app, move |_| follow_mouse(&window, &spots));
            std::thread::sleep(Duration::from_millis(30));
        }
        if let Some(all) = SPOTS.lock().unwrap().as_mut() {
            all.remove(&label);
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn is_on_any(spots: &[Spot], x: f64, y: f64) -> bool {
    spots.iter().any(|spot| (spot.x..spot.x + spot.width).contains(&x) && (spot.y..spot.y + spot.height).contains(&y))
}

/// Changes the style itself, because the window library would also show the window again, which can
/// take the focus from a game.
#[cfg(windows)]
fn follow_mouse(window: &WebviewWindow, spots: &[Spot]) {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowLongPtrW, GetWindowRect, SetLayeredWindowAttributes, SetWindowLongPtrW, GWL_EXSTYLE,
        LWA_ALPHA, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    let (Ok(handle), Ok(scale)) = (window.hwnd(), window.scale_factor()) else { return };
    let handle = handle.0 as _;
    // SAFETY: plain calls with structures of the right size, on the thread that owns the window.
    unsafe {
        let (mut mouse, mut frame) = (POINT { x: 0, y: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
        if GetCursorPos(&mut mouse) == 0 || GetWindowRect(handle, &mut frame) == 0 {
            return;
        }
        let place = |at: i32, start: i32| (at - start) as f64 / scale;
        let is_clickable = is_on_any(spots, place(mouse.x, frame.left), place(mouse.y, frame.top));
        let old = GetWindowLongPtrW(handle, GWL_EXSTYLE);
        // Only layered windows let clicks through to other apps.
        let mut style = old | WS_EX_LAYERED as isize | WS_EX_TRANSPARENT as isize;
        if is_clickable {
            style &= !(WS_EX_TRANSPARENT as isize);
        }
        if style != old {
            SetWindowLongPtrW(handle, GWL_EXSTYLE, style);
            if old & WS_EX_LAYERED as isize == 0 {
                SetLayeredWindowAttributes(handle, 0, 255, LWA_ALPHA);
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn follow_mouse(window: &WebviewWindow, spots: &[Spot]) {
    use objc2_app_kit::{NSEvent, NSWindow};
    let Ok(handle) = window.ns_window() else { return };
    // SAFETY: the window lives as long as its handle, and this is the main thread.
    let window = unsafe { &*handle.cast::<NSWindow>() };
    let (mouse, frame) = (NSEvent::mouseLocation(), window.frame());
    // The Mac counts from the bottom.
    let y = frame.origin.y + frame.size.height - mouse.y;
    window.setIgnoresMouseEvents(!is_on_any(spots, mouse.x - frame.origin.x, y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_places_of_the_buttons() {
        let spot = Spot { x: 1.5, y: 2.0, width: 30.0, height: 4.0 };
        assert_eq!(read(&json!([[1.5, 2, 30, 4], [1, 2], "x"])), [spot]);
        assert_eq!(read(&json!(null)), []);
    }
}

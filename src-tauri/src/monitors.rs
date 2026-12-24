//! Which monitors breaks go on.

use crate::settings::Settings;
use serde_json::{json, Value};
use tauri::{AppHandle, Monitor, WebviewWindow};

pub struct Monitors {
    all: Vec<Monitor>,
    primary: usize,
    /// The one with the mouse on it.
    pub current: usize,
}

/// A place on the desktop in the units that the system places windows with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Runs something on the main thread, where the Mac wants everything about windows to happen.
pub fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> Option<T> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = sender.send(work(&handle));
    })
    .ok()?;
    receiver.recv().ok()
}

impl Monitors {
    pub fn read(app: &AppHandle) -> Self {
        on_main(app, |app| {
            let all = app.available_monitors().unwrap_or_default();
            let place = |monitor: Option<Monitor>| {
                let position = *monitor?.position();
                all.iter().position(|monitor| *monitor.position() == position)
            };
            let primary = place(app.primary_monitor().ok().flatten()).unwrap_or(0);
            let cursor = app.cursor_position().ok();
            let current = cursor
                .and_then(|at| place(app.monitor_from_point(at.x, at.y).ok().flatten()))
                .unwrap_or(primary);
            Self { all, primary, current }
        })
        .unwrap_or(Self { all: vec![], primary: 0, current: 0 })
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn get(&self, index: usize) -> Option<&Monitor> {
        self.all.get(index)
    }

    fn name(&self, index: usize) -> String {
        self.all[index].name().cloned().unwrap_or_else(|| format!("{}", index + 1))
    }

    pub fn describe(&self) -> Value {
        (0..self.all.len())
            .map(|index| {
                let name = self.name(index);
                let scale = self.all[index].scale_factor();
                let size = self.all[index].size();
                json!({
                    "key": format!("id:{name}"),
                    "label": name.trim_start_matches(r"\\.\"),
                    "width": (size.width as f64 / scale).round(),
                    "height": (size.height as f64 / scale).round(),
                    "primary": index == self.primary
                })
            })
            .collect()
    }

    /// The monitors for a break.
    pub fn chosen(&self, settings: &Settings) -> Vec<usize> {
        if settings.flag("allScreens") {
            return (0..self.all.len()).collect();
        }
        let names: Vec<String> = (0..self.all.len()).map(|index| self.name(index)).collect();
        choose(settings.get("screen"), &names, self.primary, self.current).into_iter().collect()
    }

    /// The only monitor that shows the content of a break, unless all do.
    pub fn content(&self, settings: &Settings) -> Option<usize> {
        let index = match settings.get("breakContentScreen") {
            Value::String(choice) if choice == "all" => return None,
            Value::String(choice) if choice == "primary" => Some(self.primary),
            Value::String(choice) if choice == "cursor" => Some(self.current),
            choice => number(choice),
        };
        let index = index.filter(|index| *index < self.all.len());
        if index.is_none() {
            crate::warning!("invalid breakContentScreen, showing break content on all screens");
        }
        index
    }
}

fn number(value: &Value) -> Option<usize> {
    value.as_u64().map(|number| number as usize).or_else(|| value.as_str()?.parse().ok())
}

fn choose(choice: &Value, names: &[String], primary: usize, current: usize) -> Option<usize> {
    let index = match choice.as_str() {
        Some("cursor") => Some(current),
        Some("secondary") => (0..names.len()).find(|index| *index != primary),
        Some(key) if key.starts_with("id:") => names.iter().position(|name| *name == key[3..]),
        Some("primary") => None,
        _ => number(choice).filter(|index| *index < names.len()).or(Some(current)),
    };
    index.or(Some(primary)).filter(|index| *index < names.len())
}

/// The Mac counts in points across all monitors; the others count in pixels.
fn units(monitor: &Monitor) -> f64 {
    if cfg!(target_os = "macos") { monitor.scale_factor() } else { 1.0 }
}

pub fn area(monitor: &Monitor) -> Area {
    let units = units(monitor);
    Area {
        x: monitor.position().x as f64 / units,
        y: monitor.position().y as f64 / units,
        width: monitor.size().width as f64 / units,
        height: monitor.size().height as f64 / units,
    }
}

/// A corner like "top-left", free of the taskbar.
pub fn corner(monitor: &Monitor, corner: &str, width: f64, height: f64, margin: f64) -> Area {
    let units = units(monitor);
    let scale = monitor.scale_factor() / units;
    let work = monitor.work_area();
    let work = Area {
        x: work.position.x as f64 / units,
        y: work.position.y as f64 / units,
        width: work.size.width as f64 / units,
        height: work.size.height as f64 / units,
    };
    work.corner(corner, width * scale, height * scale, margin * scale)
}

impl Area {
    /// Anything that is not another corner means the bottom right one.
    fn corner(self, corner: &str, width: f64, height: f64, margin: f64) -> Self {
        let x = if corner.ends_with("-left") { margin } else { self.width - width - margin };
        let y = if corner.starts_with("top-") { margin } else { self.height - height - margin };
        Self { x: self.x + x, y: self.y + y, width, height }
    }

    pub fn centered(self, width: f64, height: f64) -> Self {
        let (width, height) = (width.floor(), height.floor());
        Self {
            x: (self.x + (self.width - width) / 2.0).floor(),
            y: (self.y + (self.height - height) / 2.0).floor(),
            width,
            height,
        }
    }
}

pub fn move_to(window: &WebviewWindow, area: Area) {
    use tauri::{LogicalPosition, PhysicalPosition};
    let _ = if cfg!(target_os = "macos") {
        window.set_position(LogicalPosition::new(area.x, area.y))
    } else {
        window.set_position(PhysicalPosition::new(area.x as i32, area.y as i32))
    };
}

pub fn place(window: &WebviewWindow, area: Area) {
    use tauri::{LogicalSize, PhysicalSize};
    move_to(window, area);
    let _ = if cfg!(target_os = "macos") {
        window.set_size(LogicalSize::new(area.width, area.height))
    } else {
        window.set_size(PhysicalSize::new(area.width as u32, area.height as u32))
    };
    // Another size, or a monitor with another scale, can move the window once more.
    move_to(window, area);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_the_monitor_from_the_settings() {
        let names = ["left".to_string(), "main".to_string(), "right".to_string()];
        let choose = |choice: Value| choose(&choice, &names, 1, 2);
        assert_eq!(choose(json!("primary")), Some(1));
        assert_eq!(choose(json!("secondary")), Some(0));
        assert_eq!(choose(json!("cursor")), Some(2));
        assert_eq!(choose(json!("id:right")), Some(2));
        assert_eq!(choose(json!("id:unplugged")), Some(1));
        assert_eq!(choose(json!(0)), Some(0));
        assert_eq!(choose(json!("0")), Some(0));
        assert_eq!(choose(json!(7)), Some(2));
        assert_eq!(super::choose(&json!("secondary"), &names[..1], 0, 0), Some(0));
    }

    #[test]
    fn finds_the_corners_of_an_area() {
        let area = Area { x: -1920.0, y: 40.0, width: 1920.0, height: 1040.0 };
        let place = |corner: &str| {
            let place = area.corner(corner, 400.0, 200.0, 10.0);
            assert_eq!((place.width, place.height), (400.0, 200.0));
            (place.x, place.y)
        };
        assert_eq!(place("top-left"), (-1910.0, 50.0));
        assert_eq!(place("top-right"), (-410.0, 50.0));
        assert_eq!(place("bottom-left"), (-1910.0, 870.0));
        assert_eq!(place("bottom-right"), (-410.0, 870.0));
        assert_eq!(place("elsewhere"), place("bottom-right"));
    }

    #[test]
    fn centers_an_area() {
        let area = Area { x: -1920.0, y: 0.0, width: 1920.0, height: 1080.0 };
        assert_eq!(
            area.centered(1632.0, 918.0),
            Area { x: -1776.0, y: 81.0, width: 1632.0, height: 918.0 }
        );
    }
}

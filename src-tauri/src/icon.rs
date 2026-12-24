//! Which tray icon to show, and the mark on it when an update is ready.

use tauri::image::Image;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look<'a> {
    pub paused: bool,
    pub in_break: bool,
    pub monochrome: bool,
    pub dark: bool,
    pub style: &'a str,
    pub minutes: Option<i64>,
    pub progress: i64,
}

pub fn file_name(look: Look, is_mac: bool) -> String {
    let paused = if look.paused { "Paused" } else { "" };
    let detail = match (look.paused || look.in_break, look.style, look.minutes) {
        (false, "progress", _) => format!("Progress{}", look.progress.clamp(0, 100)),
        (false, "time", Some(minutes @ 0..=99)) => format!("Number{minutes}"),
        _ => String::new(),
    };
    let dark = if look.dark { "Dark" } else { "" };
    let inverted = if look.dark { "Inverted" } else { "" };
    match (look.monochrome, is_mac) {
        (true, true) => format!("trayMacMonochrome{paused}{detail}Template@2x.png"),
        (true, false) => format!("trayMonochrome{inverted}{paused}{detail}.png"),
        (false, true) => format!("trayMac{paused}{dark}{detail}@2x.png"),
        (false, false) => format!("tray{paused}{dark}{detail}.png"),
    }
}

/// Draws a dot with a clear edge into the top right corner. A template icon, which the Mac colors
/// itself, gets it in black.
pub fn mark(image: &Image, is_template: bool) -> Image<'static> {
    let (width, height) = (image.width(), image.height());
    let mut pixels = image.rgba().to_vec();
    let radius = width as f64 * 0.2;
    let edge = radius + width as f64 * 0.07;
    let (x, y) = (width as f64 - radius, radius);
    let color = if is_template { [0, 0, 0] } else { [0x2E, 0xA0, 0xFF] };
    for row in 0..height {
        for column in 0..width {
            let distance = (column as f64 + 0.5 - x).hypot(row as f64 + 0.5 - y);
            let cover = |radius: f64| (radius - distance + 0.5).clamp(0.0, 1.0);
            let pixel = &mut pixels[((row * width + column) * 4) as usize..][..4];
            let below = pixel[3] as f64 * (1.0 - cover(edge));
            let dot = cover(radius);
            if dot > 0.0 {
                pixel[..3].copy_from_slice(&color);
            }
            pixel[3] = below.max(dot * 255.0) as u8;
        }
    }
    Image::new_owned(pixels, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Look = Look {
        paused: false, in_break: false, monochrome: false, dark: false,
        style: "default", minutes: Some(5), progress: 40,
    };

    #[test]
    fn names_an_icon_that_exists_for_every_look() {
        let folder = format!("{}/../app/images/app-icons", env!("CARGO_MANIFEST_DIR"));
        for bits in 0..32 {
            let bit = |place: u32| bits >> place & 1 == 1;
            for style in ["default", "time", "progress"] {
                for number in 0..=100 {
                    let look = Look {
                        paused: bit(0), in_break: bit(1), monochrome: bit(2), dark: bit(3),
                        style, minutes: Some(number), progress: number,
                    };
                    let name = file_name(look, bit(4));
                    assert!(std::path::Path::new(&folder).join(&name).exists(), "{name}");
                }
            }
        }
    }

    #[test]
    fn shows_time_and_progress_only_while_counting() {
        assert_eq!(file_name(LOOK, false), "tray.png");
        assert_eq!(file_name(Look { style: "time", ..LOOK }, false), "trayNumber5.png");
        assert_eq!(file_name(Look { style: "progress", dark: true, ..LOOK }, true), "trayMacDarkProgress40@2x.png");
        assert_eq!(file_name(Look { style: "time", paused: true, ..LOOK }, false), "trayPaused.png");
        assert_eq!(file_name(Look { style: "time", in_break: true, ..LOOK }, false), "tray.png");
        assert_eq!(file_name(Look { style: "time", minutes: Some(120), ..LOOK }, false), "tray.png");
    }

    #[test]
    fn marks_the_corner_only() {
        let plain = Image::new_owned(vec![255; 32 * 32 * 4], 32, 32);
        let marked = mark(&plain, false);
        let pixel = |x: usize, y: usize| &marked.rgba()[(y * 32 + x) * 4..][..4];
        assert_eq!(pixel(25, 6), [0x2E, 0xA0, 0xFF, 255]);
        assert_eq!(pixel(5, 25), [255; 4]);
        assert_eq!(pixel(16, 7)[3], 255);
    }
}

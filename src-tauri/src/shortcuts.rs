//! Shortcuts that work in every app. The settings write them the way Electron did, "CmdOrCtrl+X".

use std::str::FromStr;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Rewrites the names that Electron has for some keys.
pub fn normalize(text: &str) -> Option<String> {
    let parts: Vec<&str> = text
        .split('+')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "return" => "Enter",
            "meta" => "Super",
            "altgr" => "Ctrl+Alt",
            "plus" => "Shift+Equal",
            "esc" => "Escape",
            "numsub" => "NumSubtract",
            "nummult" => "NumMultiply",
            "numdiv" => "NumDivide",
            "numdec" => "NumDecimal",
            _ => part.trim(),
        })
        .collect();
    let normal = parts.join("+");
    Shortcut::from_str(&normal).is_ok().then_some(normal)
}

pub fn register(app: &AppHandle, name: &str, text: &str, action: impl Fn() + Send + Sync + 'static) {
    if text.is_empty() {
        return;
    }
    let result = normalize(text).ok_or("the shortcut is not valid".to_string()).and_then(|shortcut| {
        app.global_shortcut()
            .on_shortcut(shortcut.as_str(), move |_, _, event| {
                if event.state == ShortcutState::Pressed {
                    action();
                }
            })
            .map_err(|error| error.to_string())
    });
    match result {
        Ok(()) => crate::info!("{name} registration successful ({text})"),
        Err(error) => crate::warning!("{name} registration failed ({text}): {error}"),
    }
}

pub fn unregister(app: &AppHandle, text: &str) {
    if let Some(shortcut) = normalize(text) {
        if app.global_shortcut().is_registered(shortcut.as_str()) {
            let _ = app.global_shortcut().unregister(shortcut.as_str());
        }
    }
}

pub fn unregister_all(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_shortcuts_written_for_electron() {
        for text in ["CmdOrCtrl+X", "CommandOrControl+Shift+F12", "Alt+Return", "Super+num5", "Ctrl+Plus", "Esc"] {
            assert!(normalize(text).is_some(), "{text}");
        }
        for text in ["", "Ctrl+", "Ctrl+Nothing"] {
            assert!(normalize(text).is_none(), "{text}");
        }
    }
}

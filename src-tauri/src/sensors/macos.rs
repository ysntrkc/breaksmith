use super::{log_once, output_of};
use crate::planner::Reading;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPMCopyAssertionsStatus(status: *mut CFDictionaryRef) -> i32;
}

const COMBINED_SESSION_STATE: i32 = 0;
const ANY_INPUT_EVENT: u32 = u32::MAX;

#[derive(Default)]
pub struct System {
    major_version: Option<u32>,
    was_on: bool,
}

impl System {
    pub fn read(&mut self) -> Reading {
        // SAFETY: a plain query without pointers.
        let idle =
            unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT_EVENT) };
        Reading { idle: (idle * 1000.0) as i64, display_in_use: is_display_in_use(), locked: is_locked() }
    }

    pub fn do_not_disturb(&mut self) -> bool {
        let version = *self.major_version.get_or_insert_with(|| {
            let version = output_of("sw_vers", &["-productVersion"]).unwrap_or_default();
            version.split('.').next().and_then(|major| major.parse().ok()).unwrap_or(0)
        });
        if version >= 27 {
            self.was_on = read_focus().unwrap_or_else(|error| {
                log_once("macos-focus", error);
                self.was_on
            });
            return self.was_on;
        }
        let key = if version >= 26 { "NSStatusItem VisibleCC FocusModes" } else { "NSStatusItem Visible FocusModes" };
        // The entry does not exist while no focus mode is on.
        output_of("defaults", &["read", "com.apple.controlcenter", key]).is_some_and(|value| value == "1")
    }
}

/// Newer systems only tell this to apps with Full Disk Access.
fn read_focus() -> Result<bool, String> {
    let path = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Library/DoNotDisturb/DB/Assertions.json");
    let text = std::fs::read_to_string(path).map_err(|error| {
        format!("grant Breaksmith Full Disk Access in System Settings > Privacy & Security, then restart Breaksmith ({error})")
    })?;
    let content: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let stores = content["data"].as_array().ok_or("invalid macOS Focus assertion data")?;
    Ok(stores.iter().any(|store| {
        store["storeAssertionRecords"].as_array().into_iter().flatten().any(|record| {
            let mode = &record["assertionDetails"]["assertionDetailsModeIdentifier"];
            mode.as_str().is_some_and(|mode| !mode.is_empty())
        })
    }))
}

/// Video players and calls ask the system to keep the display on while they play.
fn is_display_in_use() -> bool {
    // SAFETY: on success the function hands over a dictionary that we have to release.
    let status: CFDictionary<CFString, CFNumber> = unsafe {
        let mut status = std::ptr::null();
        if IOPMCopyAssertionsStatus(&mut status) != 0 || status.is_null() {
            return false;
        }
        TCFType::wrap_under_create_rule(status)
    };
    ["PreventUserIdleDisplaySleep", "NoDisplaySleepAssertion"].iter().any(|name| {
        status.find(CFString::new(name)).and_then(|count| count.to_i64()).is_some_and(|count| count > 0)
    })
}

pub fn is_locked() -> bool {
    // SAFETY: the function hands over a dictionary, or null outside of a desktop session.
    let session: CFDictionary<CFString, CFType> = unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return false;
        }
        TCFType::wrap_under_create_rule(session)
    };
    session
        .find(CFString::new("CGSSessionScreenIsLocked"))
        .and_then(|locked| locked.downcast::<CFBoolean>())
        .is_some_and(bool::from)
}

pub fn running_apps() -> Vec<String> {
    output_of("ps", &["-axww", "-o", "args="]).unwrap_or_default().lines().map(String::from).collect()
}

pub fn are_apps_dark() -> bool {
    use objc2_foundation::{ns_string, NSUserDefaults};
    // The entry only exists while the system is dark.
    NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle")).is_some()
}

pub fn is_taskbar_dark(apps_are_dark: bool) -> bool {
    apps_are_dark
}

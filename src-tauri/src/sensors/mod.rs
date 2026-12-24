//! What the operating system tells about the person at the desk. Each system has its own file.

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

use crate::planner::Reading;

pub use system::{are_apps_dark, is_locked, is_taskbar_dark};

#[derive(Default)]
pub struct Sensors {
    system: system::System,
}

impl crate::planner::Sensors for Sensors {
    fn read(&mut self) -> Reading {
        self.system.read()
    }

    fn do_not_disturb(&mut self) -> bool {
        self.system.do_not_disturb()
    }

    #[cfg(windows)]
    fn is_full_screen(&mut self) -> bool {
        system::is_full_screen()
    }

    fn running(&mut self, commands: &[String]) -> Option<String> {
        let running = system::running_apps();
        commands
            .iter()
            .find(|command| !command.is_empty() && running.iter().any(|app| app.contains(*command)))
            .cloned()
    }
}

/// Runs a small system tool and returns what it prints.
#[cfg(not(windows))]
fn output_of(program: &str, arguments: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program).args(arguments).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(not(windows))]
fn log_once(what: &'static str, error: impl std::fmt::Display) {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<&str>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap();
    if !seen.contains(&what) {
        seen.push(what);
        crate::error!("DND detection error in {what}: {error}");
    }
}

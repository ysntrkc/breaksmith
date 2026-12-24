//! Writes the log file that the About page links to.

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;

const MAX_SIZE: u64 = 1024 * 1024;
static LOCK: Mutex<()> = Mutex::new(());

pub fn write(level: &str, message: std::fmt::Arguments) {
    let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
    let line = format!("[{time}] [{level}]  Breaksmith: {message}\n");
    eprint!("{line}");
    if cfg!(test) {
        return;
    }
    let _lock = LOCK.lock();
    let path = crate::paths::log_file();
    if std::fs::metadata(&path).is_ok_and(|file| file.len() > MAX_SIZE) {
        let _ = std::fs::rename(&path, path.with_file_name("main.old.log"));
    }
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[macro_export]
macro_rules! info {
    ($($text:tt)*) => { $crate::log::write("info", format_args!($($text)*)) };
}

#[macro_export]
macro_rules! warning {
    ($($text:tt)*) => { $crate::log::write("warn", format_args!($($text)*)) };
}

#[macro_export]
macro_rules! error {
    ($($text:tt)*) => { $crate::log::write("error", format_args!($($text)*)) };
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autostart;
mod clicks;
mod commands;
mod dnd;
mod exclusions;
mod history;
mod i18n;
mod icon;
mod images;
mod log;
mod monitors;
mod morning;
mod paths;
mod planner;
mod platform;
mod presence;
mod rhythm;
mod sensors;
mod settings;
mod shortcuts;
mod shuffled;
mod sound;
mod status;
mod sync;
mod tray;
mod update;
mod windows;

use app::{App, Message, IS_LOCKED};
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

/// Where everything goes that has to happen.
struct Inbox(Mutex<Sender<Message>>);

impl Inbox {
    fn send(&self, message: Message) {
        let _ = self.0.lock().unwrap().send(message);
    }
}

#[tauri::command]
fn page_action(window: WebviewWindow, inbox: State<Inbox>, action: String, value: Value) {
    inbox.send(Message::Page { label: window.label().into(), action, value });
}

#[tauri::command(async)]
fn page_question(window: WebviewWindow, inbox: State<Inbox>, question: String, value: Value) -> Value {
    let (reply, answer) = channel();
    inbox.send(Message::Ask { label: window.label().into(), question, value, reply });
    answer.recv().unwrap_or_default()
}

#[tauri::command]
fn save_setting(inbox: State<Inbox>, key: String, value: Value) {
    inbox.send(Message::Save { key, value });
}

#[tauri::command(async)]
fn open_link(url: String) {
    let is_link = ["https://", "http://", "mailto:"].iter().any(|start| url.starts_with(start));
    if !is_link {
        crate::warning!("not opening {url}");
    } else if let Err(error) = tauri_plugin_opener::open_url(&url, None::<&str>) {
        crate::error!("could not open {url}: {error}");
    }
}

#[tauri::command(async)]
fn open_file(path: String) {
    let is_own = Path::new(&path).starts_with(paths::user_data()) || Path::new(&path) == paths::log_file();
    if !is_own || path.contains("..") {
        crate::warning!("not opening {path}");
    } else if let Err(error) = tauri_plugin_opener::open_path(&path, None::<&str>) {
        crate::error!("could not open {path}: {error}");
    }
}

#[tauri::command]
fn write_log(level: String, message: String) {
    let level = if ["info", "warn"].contains(&level.as_str()) { &level } else { "error" };
    let message = message.trim_start_matches("Stretchly: ").replace('\n', " ");
    log::write(level, format_args!("{message}"));
}

#[tauri::command]
fn show_message(app: AppHandle, window: WebviewWindow, message: String) {
    app.dialog().message(message).title("Breaksmith").parent(&window).show(|_| {});
}

/// The Mac's own Quit would also end a strict break, and without a menu copying does not work.
#[cfg(target_os = "macos")]
fn mac_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
    let quit = MenuItem::with_id(app, "quit", "Quit Breaksmith", true, Some("Cmd+Q"))?;
    Menu::with_items(app, &[
        &Submenu::with_items(app, "Breaksmith", true, &[
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ])?,
        &Submenu::with_items(app, "Edit", true, &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ])?,
        &Submenu::with_items(app, "Window", true, &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ])?,
    ])
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if !arguments.is_empty() {
        match commands::Command::parse(&arguments) {
            None => {
                platform::print("Unknown command. See: breaksmith help");
                std::process::exit(1);
            }
            Some(command) => {
                if let Some(answer) = command.answer() {
                    platform::print(&answer);
                    return;
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && Path::new("/proc/driver/nvidia/version").exists()
    {
        // With NVIDIA's own driver the web view can stay empty otherwise.
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() {
        // Wayland lets no app choose where its windows go or keep them on top. X11 does.
        // Only looked at, because the app that already runs owns the file.
        let saved = std::fs::read(paths::user_data().join("config.json")).unwrap_or_default();
        let saved: Value = serde_json::from_slice(&saved).unwrap_or_default();
        if saved["forceX11OnWayland"] != false {
            std::env::set_var("GDK_BACKEND", "x11,wayland");
        }
    }

    let (sender, receiver) = channel();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu);
    let app = builder
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if arguments.len() > 1 {
                app.state::<Inbox>().send(Message::Command(arguments[1..].to_vec()));
            } else if cfg!(target_os = "linux") {
                // Not every Linux desktop shows tray icons, so this is the way in.
                app.state::<Inbox>().send(Message::Do("preferences".into()));
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Inbox(Mutex::new(sender.clone())))
        .register_uri_scheme_protocol(images::SCHEME, |_, request| images::answer(request))
        .invoke_handler(tauri::generate_handler![
            page_action, page_question, save_setting, open_link, open_file, write_log, show_message
        ])
        .on_menu_event(|app, event| app.state::<Inbox>().send(Message::Do(event.id().0.clone())))
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label().starts_with("break-") && IS_LOCKED.load(Ordering::Relaxed) {
                    crate::info!("preventing closing break window as in strict mode");
                    api.prevent_close();
                }
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            std::thread::spawn(move || App::run(handle, sender, receiver));
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match app {
        Ok(app) => app,
        Err(error) => {
            crate::error!("could not start: {error}");
            std::process::exit(1);
        }
    };
    app.run(|_, event| {
        // Stay in the tray when the last window closes.
        if let RunEvent::ExitRequested { code: None, api, .. } = event {
            api.prevent_exit();
        }
    });
}

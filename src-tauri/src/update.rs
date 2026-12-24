//! Looks for new versions on GitHub and installs them.

use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

pub const RELEASES: &str = "https://github.com/ysntrkc/breaksmith/releases/latest";

pub enum Found {
    New(Box<Update>),
    Nothing,
    /// No answer, for example without a network.
    Unknown,
}

pub fn look(app: &AppHandle, then: impl FnOnce(Found) + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = match app.updater() {
            Ok(updater) => updater.check().await,
            Err(error) => Err(error),
        };
        then(match result {
            Ok(Some(update)) => {
                crate::info!("version {} is available", update.version);
                Found::New(Box::new(update))
            }
            Ok(None) => {
                crate::info!("this is the latest version");
                Found::Nothing
            }
            Err(error) => {
                crate::info!("could not check for new version: {error}");
                Found::Unknown
            }
        });
    });
}

/// Replaces the app and starts it again. Only comes back if that did not work.
pub fn install(app: &AppHandle, update: Update, failed: impl FnOnce() + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        crate::info!("installing version {}", update.version);
        match update.download_and_install(|_, _| {}, || crate::info!("downloaded the update")).await {
            Ok(()) => app.restart(),
            Err(error) => {
                crate::error!("could not install the update: {error}");
                failed();
            }
        }
    });
}

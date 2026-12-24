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

#[cfg(not(target_os = "linux"))]
async fn download_and_install(update: Update) -> Result<(), String> {
    let result = update.download_and_install(|_, _| {}, || crate::info!("downloaded the update")).await;
    result.map_err(|error| error.to_string())
}

/// Linux asks for the password, because the package belongs to the whole computer. The updater could
/// do this too, but it asks up to three times when the first question is turned down.
#[cfg(target_os = "linux")]
async fn download_and_install(update: Update) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    use tauri::utils::{config::BundleType, platform::bundle_type};
    let (program, argument) = match bundle_type() {
        Some(BundleType::Deb) => ("dpkg", "-i"),
        Some(BundleType::Rpm) => ("rpm", "-U"),
        _ => return Err("this is not an installed package".into()),
    };
    let bytes = update.download(|_, _| {}, || crate::info!("downloaded the update")).await;
    let bytes = bytes.map_err(|error| error.to_string())?;
    let folder = std::env::temp_dir().join(format!("breaksmith-update-{}", crate::app::now()));
    let install = || {
        std::fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let package = folder.join("package");
        std::fs::write(&package, bytes)?;
        std::process::Command::new("pkexec").args([program, argument]).arg(package).status()
    };
    let result = install();
    let _ = std::fs::remove_dir_all(&folder);
    match result {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} was not allowed or failed ({status})")),
        Err(error) => Err(error.to_string()),
    }
}

/// Replaces the app and starts it again. Only comes back if that did not work.
pub fn install(app: &AppHandle, update: Update, failed: impl FnOnce() + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        crate::info!("installing version {}", update.version);
        match download_and_install(update).await {
            Ok(()) => app.restart(),
            Err(error) => {
                crate::error!("could not install the update: {error}");
                failed();
            }
        }
    });
}

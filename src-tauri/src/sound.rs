//! Plays the app's sounds and the ones people put into their audio folder.

use crate::images::is_file_name;
use std::io::Cursor;
use tauri::AppHandle;

fn load(app: &AppHandle, name: &str) -> Option<Vec<u8>> {
    let file = format!("{name}.wav");
    if !is_file_name(&file, &["wav"]) {
        return None;
    }
    std::fs::read(crate::paths::user_data().join("audio").join(&file))
        .ok()
        .or_else(|| Some(app.asset_resolver().get(format!("audio/{file}"))?.bytes))
}

pub fn play(app: &AppHandle, name: &str, volume: f64) {
    if name == "silence" {
        return;
    }
    let Some(bytes) = load(app, name) else {
        crate::error!("could not find the sound '{name}'");
        return;
    };
    crate::info!("playing {name} (volume: {volume})");
    // The device is only open while a sound plays.
    std::thread::spawn(move || {
        let result = rodio::DeviceSinkBuilder::open_default_sink()
            .map_err(|error| error.to_string())
            .and_then(|mut sink| {
                sink.log_on_drop(false);
                let player = rodio::play(sink.mixer(), Cursor::new(bytes)).map_err(|error| error.to_string())?;
                player.set_volume(volume.clamp(0.0, 1.0) as f32);
                player.sleep_until_end();
                Ok(())
            });
        if let Err(error) = result {
            crate::warning!("could not play a sound: {error}");
        }
    });
}

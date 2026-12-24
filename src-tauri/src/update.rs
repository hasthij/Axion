//! Updates from GitHub releases. Every download is checked against the public key in tauri.conf.json.

use crate::bot::BotState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct UpdateView {
    version: String,
    notes: Option<String>,
}

/// The newer version, if there is one.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateView>, String> {
    let found = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(found.map(|u| UpdateView { version: u.version, notes: u.body }))
}

/// Downloads the update, takes the bot offline cleanly and runs the installer, which restarts Axion.
#[tauri::command]
pub async fn update_install(app: AppHandle, bot: State<'_, BotState>) -> Result<(), String> {
    let found = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let update = found.ok_or("Axion is already up to date.")?;
    let (mut got, mut shown) = (0u64, 0u64);
    let progress = |chunk: usize, total: Option<u64>| {
        got += chunk as u64;
        let percent = total.filter(|t| *t > 0).map_or(0, |t| got * 100 / t);
        if percent > shown {
            shown = percent;
            // fails only while the window is closing
            let _ = app.emit("update", percent);
        }
    };
    let bytes = update.download(progress, || {}).await.map_err(|e| e.to_string())?;
    bot.stop().await;
    update.install(bytes).map_err(|e| e.to_string())
}

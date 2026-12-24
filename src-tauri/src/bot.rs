//! Commands for the bot tabs. The bot token never reaches the window.

use crate::{files::Files, text};
use axion_bot::{Action, Bot, Clip, Draft, Emit, Event, Id, Library, MessageView, Outcome, OwnSound, Profile, Sounds, EXTENSIONS};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;

pub type Reply<T> = Result<T, String>;

#[derive(Default)]
pub struct BotState {
    bot: tokio::sync::Mutex<Option<Arc<Bot>>>,
}

impl BotState {
    async fn get(&self) -> Reply<Arc<Bot>> {
        self.bot.lock().await.clone().ok_or_else(|| "The bot is off. Turn it on in Settings.".into())
    }

    pub async fn stop(&self) {
        // held until it is offline, so a new start can't overlap it
        let mut slot = self.bot.lock().await;
        if let Some(b) = slot.take() {
            b.stop().await;
        }
    }
}

fn send_event(app: &AppHandle, event: Event) {
    // fails only while the window is closing
    let _ = app.emit("bot", event);
}

fn off(app: &AppHandle) {
    send_event(app, Event::Status { state: axion_bot::State::Off, error: None, profile: None });
}

fn library(app: &AppHandle) -> Reply<Library> {
    Ok(Library::new(app.path().app_data_dir().map_err(|e| e.to_string())?.join("sounds")))
}

/// Starts the bot with the stored token. Does nothing if it is already running.
#[tauri::command]
pub async fn bot_start(app: AppHandle, state: State<'_, BotState>) -> Reply<()> {
    let mut slot = state.bot.lock().await;
    if slot.is_some() {
        return Ok(());
    }
    let token = axion_auth::load_bot_token().map_err(text)?.ok_or("Add your bot token first.")?;
    let emit: Emit = Arc::new(move |e| send_event(&app, e));
    *slot = Some(Arc::new(Bot::start(token, emit)));
    Ok(())
}

#[tauri::command]
pub async fn bot_stop(app: AppHandle, state: State<'_, BotState>) -> Reply<()> {
    state.stop().await;
    off(&app);
    Ok(())
}

/// Sends the current state again, for a freshly loaded window.
#[tauri::command]
pub async fn bot_snapshot(app: AppHandle, state: State<'_, BotState>) -> Reply<()> {
    match state.bot.lock().await.as_ref() {
        Some(b) => b.snapshot(),
        None => off(&app),
    }
    Ok(())
}

/// Checks a token with Discord, then stores it in Windows Credential Manager.
#[tauri::command]
pub async fn bot_token_set(app: AppHandle, state: State<'_, BotState>, token: String) -> Reply<Profile> {
    let token = axion_auth::clean_bot_token(&token).map_err(text)?;
    let profile = axion_bot::verify(&token).await.map_err(text)?;
    state.stop().await;
    axion_auth::save_bot_token(&token).map_err(text)?;
    off(&app);
    Ok(profile)
}

#[tauri::command]
pub async fn bot_token_forget(app: AppHandle, state: State<'_, BotState>) -> Reply<()> {
    state.stop().await;
    off(&app);
    axion_auth::forget_bot_token().map_err(text)
}

#[tauri::command]
pub async fn bot_act(state: State<'_, BotState>, guild: Id, users: Vec<Id>, action: Action) -> Reply<Outcome> {
    state.get().await?.act(guild, users, action).await.map_err(text)
}

#[tauri::command]
pub async fn bot_ask_reconnect(state: State<'_, BotState>, channel: Id, user: Id, template: String) -> Reply<()> {
    state.get().await?.ask_reconnect(channel, user, &template).await.map_err(text)
}

#[tauri::command]
pub async fn bot_open(state: State<'_, BotState>, channel: Option<Id>) -> Reply<Vec<MessageView>> {
    state.get().await?.open(channel).await.map_err(text)
}

/// Sends a message along with the waiting files listed in `attached`.
#[tauri::command]
pub async fn bot_send(state: State<'_, BotState>, files: State<'_, Files>, channel: Id, draft: Draft, attached: Vec<u32>) -> Reply<()> {
    let bot = state.get().await?;
    let uploads = files.take(&attached).await?;
    let sent = bot.send(channel, &draft, &uploads).await.map_err(text);
    match sent {
        Ok(_) => files.remove(&attached),
        Err(_) => files.put_back(&attached),
    }
    sent.map(drop)
}

#[tauri::command]
pub async fn bot_edit(state: State<'_, BotState>, channel: Id, message: Id, content: String) -> Reply<()> {
    state.get().await?.edit(channel, message, &content).await.map_err(text)
}

#[tauri::command]
pub async fn bot_delete(state: State<'_, BotState>, channel: Id, message: Id) -> Reply<()> {
    state.get().await?.delete(channel, message).await.map_err(text)
}

pub async fn pick(window: &WebviewWindow, set_up: impl FnOnce(FileDialogBuilder<tauri::Wry>) -> FileDialogBuilder<tauri::Wry>) -> Reply<Vec<PathBuf>> {
    let (tx, rx) = oneshot::channel();
    set_up(window.dialog().file().set_parent(window)).pick_files(move |paths: Option<Vec<FilePath>>| {
        // the receiver only goes away with the app
        let _ = tx.send(paths.unwrap_or_default());
    });
    let paths = rx.await.map_err(|e| e.to_string())?;
    paths.into_iter().map(|p| p.into_path().map_err(|e| e.to_string())).collect()
}

#[tauri::command]
pub async fn bot_sounds(state: State<'_, BotState>, guild: Id) -> Reply<Sounds> {
    state.get().await?.sounds(guild).await.map_err(text)
}

#[tauri::command]
pub async fn sounds_list(app: AppHandle) -> Reply<Vec<OwnSound>> {
    library(&app)?.list().map_err(text)
}

#[tauri::command]
pub async fn sounds_add(app: AppHandle, window: WebviewWindow) -> Reply<Vec<OwnSound>> {
    let paths = pick(&window, |d| d.set_title("Add sounds").add_filter("Audio", &EXTENSIONS)).await?;
    let lib = library(&app)?;
    for p in &paths {
        lib.add(p).map_err(text)?;
    }
    lib.list().map_err(text)
}

#[tauri::command]
pub async fn sounds_remove(app: AppHandle, id: String) -> Reply<Vec<OwnSound>> {
    let lib = library(&app)?;
    lib.remove(&id).map_err(text)?;
    lib.list().map_err(text)
}

#[tauri::command]
pub async fn play_own(app: AppHandle, state: State<'_, BotState>, guild: Id, channel: Id, id: String, name: String) -> Reply<()> {
    let bot = state.get().await?;
    let audio = library(&app)?.read(&id).map_err(text)?.into();
    bot.play(guild, channel, Clip { key: id, name, gain: 1.0, audio }).await.map_err(text)
}

#[tauri::command]
pub async fn play_discord(state: State<'_, BotState>, guild: Id, channel: Id, sound: Id, name: String, gain: f32) -> Reply<()> {
    state.get().await?.play_discord(guild, channel, sound, name, gain).await.map_err(text)
}

#[tauri::command]
pub async fn bot_join(state: State<'_, BotState>, guild: Id, channel: Id) -> Reply<()> {
    state.get().await?.join(guild, channel).await.map_err(text)
}

#[tauri::command]
pub async fn bot_leave(state: State<'_, BotState>) -> Reply<()> {
    state.get().await?.leave().await.map_err(text)
}

#[tauri::command]
pub async fn sounds_stop(state: State<'_, BotState>) -> Reply<()> {
    state.get().await?.stop_sounds().map_err(text)
}

#[tauri::command]
pub async fn sounds_volume(state: State<'_, BotState>, volume: f32) -> Reply<()> {
    state.get().await?.set_volume(volume).map_err(text)
}

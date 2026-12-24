//! Commands for the bot tabs. The bot token and file paths never reach the window.

use crate::text;
use axion_bot::{Action, Bot, Clip, Draft, Emit, Event, Id, Library, MessageView, Outcome, OwnSound, Profile, Sounds, StreamCheck, Upload, EXTENSIONS};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;

/// Discord's limits for one message from a bot.
const MAX_FILES: usize = 10;
const MAX_BYTES: u64 = 10 * 1024 * 1024;

type Reply<T> = Result<T, String>;

#[derive(Default)]
pub struct BotState {
    bot: tokio::sync::Mutex<Option<Arc<Bot>>>,
    /// Files picked for the next message.
    files: Mutex<Vec<Picked>>,
}

#[derive(Clone)]
struct Picked {
    path: PathBuf,
    name: String,
    size: u64,
}

#[derive(Serialize)]
pub struct FileView {
    name: String,
    size: u64,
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

    fn picked(&self) -> std::sync::MutexGuard<'_, Vec<Picked>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file_views(&self) -> Vec<FileView> {
        self.picked().iter().map(|p| FileView { name: p.name.clone(), size: p.size }).collect()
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

/// Sends a message along with any picked files.
#[tauri::command]
pub async fn bot_send(state: State<'_, BotState>, channel: Id, draft: Draft) -> Reply<()> {
    let bot = state.get().await?;
    let picked = state.picked().clone();
    let mut files = Vec::with_capacity(picked.len());
    for p in picked {
        let bytes = tokio::fs::read(&p.path).await.map_err(|e| format!("{}: {e}", p.name))?;
        files.push(Upload { name: p.name, bytes });
    }
    if files.iter().map(|f| f.bytes.len() as u64).sum::<u64>() > MAX_BYTES {
        return Err(TOO_BIG.into());
    }
    bot.send(channel, &draft, &files).await.map_err(text)?;
    state.picked().clear();
    Ok(())
}

#[tauri::command]
pub async fn bot_edit(state: State<'_, BotState>, channel: Id, message: Id, content: String) -> Reply<()> {
    state.get().await?.edit(channel, message, &content).await.map_err(text)
}

#[tauri::command]
pub async fn bot_delete(state: State<'_, BotState>, channel: Id, message: Id) -> Reply<()> {
    state.get().await?.delete(channel, message).await.map_err(text)
}

const TOO_BIG: &str = "Those files add up to more than 10 MB.";

async fn pick(window: &WebviewWindow, set_up: impl FnOnce(FileDialogBuilder<tauri::Wry>) -> FileDialogBuilder<tauri::Wry>) -> Reply<Vec<PathBuf>> {
    let (tx, rx) = oneshot::channel();
    set_up(window.dialog().file().set_parent(window)).pick_files(move |paths: Option<Vec<FilePath>>| {
        // the receiver only goes away with the app
        let _ = tx.send(paths.unwrap_or_default());
    });
    let paths = rx.await.map_err(|e| e.to_string())?;
    paths.into_iter().map(|p| p.into_path().map_err(|e| e.to_string())).collect()
}

/// Adds files to the next message.
#[tauri::command]
pub async fn files_pick(window: WebviewWindow, state: State<'_, BotState>) -> Reply<Vec<FileView>> {
    let paths = pick(&window, |d| d.set_title("Attach files")).await?;
    let mut all = state.picked().clone();
    for path in paths {
        let size = tokio::fs::metadata(&path).await.map_err(|e| e.to_string())?.len();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("that isn't a file")?;
        all.push(Picked { path, name, size });
    }
    if all.len() > MAX_FILES {
        return Err(format!("A message can have {MAX_FILES} files at most."));
    }
    if all.iter().map(|p| p.size).sum::<u64>() > MAX_BYTES {
        return Err(TOO_BIG.into());
    }
    *state.picked() = all;
    Ok(state.file_views())
}

/// Takes one file off the next message.
#[tauri::command]
pub fn files_drop(state: State<'_, BotState>, index: usize) -> Vec<FileView> {
    {
        let mut files = state.picked();
        if index < files.len() {
            files.remove(index);
        }
    }
    state.file_views()
}

#[tauri::command]
pub fn files_list(state: State<'_, BotState>) -> Vec<FileView> {
    state.file_views()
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

#[tauri::command]
pub async fn stream_check(state: State<'_, BotState>, guild: Id, user: Id) -> Reply<StreamCheck> {
    state.get().await?.check_stream(guild, user).await.map_err(text)
}

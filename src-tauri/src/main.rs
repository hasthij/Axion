#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bot;
mod files;
mod update;

use axion_auth::Config;
use bot::BotState;
use axion_discord::{
    login,
    mixer::{self, Cmd, Emit, Handle},
    Build, User,
};
use serde::Serialize;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use tokio::{sync::Mutex, task::JoinHandle};

/// Arg added by the Windows autostart entry.
const MINIMIZED: &str = "--minimized";

/// An error as the UI shows it, causes included.
pub(crate) fn text(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[derive(Default)]
struct AppState {
    /// Live mixer handle; the supervisor swaps it on every reconnect.
    mixer: Arc<Mutex<Option<Handle>>>,
    /// Supervisor task: keeps the session alive until `disconnect`.
    sup: Mutex<Option<JoinHandle<()>>>,
    /// Counts stops, so a sign-in that was overtaken by one doesn't start a session.
    stops: AtomicU64,
    /// Last Auto Mix setting, re-applied after a reconnect.
    auto: Arc<Mutex<Option<(bool, f64, f64)>>>,
}

/// Aborts the mixer task when dropped, so a stopped/replaced session can't keep writing volumes.
struct Reap(JoinHandle<()>);
impl Drop for Reap {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl AppState {
    /// Ends the session and returns this stop's number.
    async fn stop(&self) -> u64 {
        let turn = self.stops.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(t) = self.sup.lock().await.take() {
            t.abort();
        }
        *self.mixer.lock().await = None;
        turn
    }
}

#[tauri::command]
/// `build`: only attach to that Discord build; None = first one found.
async fn connect(app: AppHandle, state: State<'_, AppState>, build: Option<Build>) -> Result<User, String> {
    let turn = state.stop().await;
    let cfg = Config::load().map_err(text)?.ok_or("Add your Client ID and Client Secret first.")?;
    let a = app.clone();
    let mut s = login(&cfg, build, move |st| {
        let _ = a.emit("status", st);
    })
    .await
    .map_err(text)?;
    let user = s.user.clone();
    let (mixer_slot, auto) = (state.mixer.clone(), state.auto.clone());
    let a = app.clone();
    let emit: Emit = Arc::new(move |o| {
        let _ = a.emit("mixer", o);
    });
    let mut sup = state.sup.lock().await;
    if state.stops.load(Ordering::SeqCst) != turn {
        return Err("The connection was cancelled.".into());
    }
    // Supervisor: when Discord's pipe drops, retry quietly (stored token => no prompt)
    // until it is back, then resume with the same Auto Mix setting.
    let task = tokio::spawn(async move {
        loop {
            let _ = app.emit("build", s.build);
            let (h, run) = mixer::spawn(s.rpc, s.user.id.clone(), s.build, emit.clone());
            let mut run = Reap(run);
            if let Some((enabled, target_db, smooth)) = *auto.lock().await {
                let _ = h.send(Cmd::Auto { enabled, target_db, smooth });
            }
            *mixer_slot.lock().await = Some(h);
            let _ = (&mut run.0).await;
            *mixer_slot.lock().await = None;
            let mut delay = 500;
            s = loop {
                tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
                if let Ok(n) = login(&cfg, build, |_| {}).await {
                    break n;
                }
                delay = (delay * 2).min(4000);
            };
        }
    });
    *sup = Some(task);
    Ok(user)
}

#[tauri::command]
fn autostart_get(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn autostart_set(app: AppHandle, on: bool) -> Result<(), String> {
    let a = app.autolaunch();
    (if on { a.enable() } else { a.disable() }).map_err(|e| e.to_string())
}

/// Which keys are stored. The secrets themselves are never sent to the window.
#[derive(Serialize)]
struct Keys {
    client_id: Option<String>,
    has_bot: bool,
    /// Signed in before, so the mixer can connect without asking.
    signed_in: bool,
}

#[tauri::command]
fn keys() -> Result<Keys, String> {
    Ok(Keys {
        client_id: Config::load().map_err(text)?.map(|c| c.client_id),
        has_bot: axion_auth::load_bot_token().map_err(text)?.is_some(),
        signed_in: axion_auth::load().is_some(),
    })
}

/// Stores the user's own Discord application keys in Windows Credential Manager.
#[tauri::command]
async fn app_keys_set(state: State<'_, AppState>, client_id: String, client_secret: String) -> Result<(), String> {
    let cfg = Config::new(&client_id, &client_secret).map_err(text)?;
    state.stop().await;
    cfg.save().map_err(text)
}

#[tauri::command]
async fn app_keys_forget(state: State<'_, AppState>) -> Result<(), String> {
    state.stop().await;
    Config::forget().map_err(text)
}

/// Opens a link in the user's browser. Web pages only, so a message can't launch anything else.
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https links can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Versions before 0.3 shipped the developer's own keys next to the exe. Remove what they left.
#[cfg(not(debug_assertions))]
fn remove_old_env() {
    let old = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join(".env")));
    if let Some(Err(e)) = old.map(std::fs::remove_file) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("axion: could not remove the old .env: {e}");
        }
    }
}

fn reveal(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        // nothing to do if Windows refuses to focus
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
async fn set_user(
    state: State<'_, AppState>,
    user_id: String,
    volume: Option<f64>,
    muted: Option<bool>,
) -> Result<(), String> {
    match state.mixer.lock().await.as_ref() {
        Some(tx) => tx.send(Cmd::Set { user_id, volume, muted }).map_err(|e| e.to_string()),
        None => Err("not connected".into()),
    }
}

#[tauri::command]
async fn set_auto(state: State<'_, AppState>, enabled: bool, target_db: f64, smooth: f64) -> Result<(), String> {
    *state.auto.lock().await = enabled.then_some((true, target_db, smooth));
    match state.mixer.lock().await.as_ref() {
        Some(tx) => tx.send(Cmd::Auto { enabled, target_db, smooth }).map_err(|e| e.to_string()),
        None => Err("not connected".into()),
    }
}

#[tauri::command]
async fn refresh(state: State<'_, AppState>) -> Result<(), String> {
    match state.mixer.lock().await.as_ref() {
        Some(tx) => tx.send(Cmd::Refresh).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[tauri::command]
async fn disconnect(state: State<'_, AppState>) -> Result<(), String> {
    state.stop().await;
    Ok(())
}

/// Drop the session and forget the saved token (next connect asks Discord again).
#[tauri::command]
async fn sign_out(state: State<'_, AppState>) -> Result<(), String> {
    state.stop().await;
    axion_auth::clear().map_err(text)
}

fn main() {
    #[cfg(not(debug_assertions))]
    remove_old_env();
    tauri::Builder::default()
        // first: a second launch shows the running window instead of connecting the bot twice
        .plugin(tauri_plugin_single_instance::init(|app, _, _| reveal(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .manage(BotState::default())
        .manage(files::Files::default())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![MINIMIZED])))
        .setup(|app| {
            use tauri::{
                menu::{Menu, MenuItem},
                tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
            };
            let show = MenuItem::with_id(app, "show", "Show Axion", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().ok_or("no icon")?)
                .tooltip("Axion")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, e| match e.id().as_ref() {
                    "show" => reveal(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        reveal(tray.app_handle());
                    }
                })
                .build(app)?;
            // launched by autostart: stay in the tray
            if !std::env::args().any(|a| a == MINIMIZED) {
                reveal(app.handle());
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            // close button hides to tray; Quit in the tray menu exits
            match e {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = w.hide();
                }
                tauri::WindowEvent::DragDrop(drag) => files::on_drag(w, drag),
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            connect,
            keys,
            app_keys_set,
            app_keys_forget,
            open_url,
            set_user,
            set_auto,
            refresh,
            disconnect,
            sign_out,
            autostart_get,
            autostart_set,
            bot::bot_start,
            bot::bot_stop,
            bot::bot_snapshot,
            bot::bot_token_set,
            bot::bot_token_forget,
            bot::bot_act,
            bot::bot_ask_reconnect,
            bot::bot_open,
            bot::bot_send,
            bot::bot_edit,
            bot::bot_delete,
            files::files_pick,
            files::files_take_drop,
            files::files_paste,
            files::files_read,
            files::files_remove,
            files::files_clear,
            files::files_list,
            bot::bot_sounds,
            bot::sounds_list,
            bot::sounds_add,
            bot::sounds_remove,
            bot::play_own,
            bot::play_discord,
            bot::bot_join,
            bot::bot_leave,
            bot::sounds_stop,
            bot::sounds_volume,
            update::update_check,
            update::update_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Axion")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                // the bot leaves voice and goes offline with the app
                tauri::async_runtime::block_on(app.state::<BotState>().stop());
            }
        });
}

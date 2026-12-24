//! The Discord bot that runs inside Axion.
//!
//! One gateway connection, controlled only by this process: there are no slash commands and
//! nothing said in a server can trigger it. Kick and ban are not implemented.
//! Never log the token.

mod cache;
mod id;
mod messages;
mod rest;
mod sounds;
mod stream;
mod voice;

pub use cache::{perm, GuildView, VoiceView};
pub use id::Id;
pub use messages::{Draft, Embed, MessageView};
pub use rest::{Sound, Upload};
pub use sounds::{Library, OwnSound, EXTENSIONS};
pub use stream::StreamCheck;
pub use voice::{Clip, NowPlaying};

use anyhow::{bail, Context, Result};
use cache::{Cache, Change};
use futures::StreamExt;
use rest::Rest;
use serde::{Deserialize, Serialize};
use serde_json::{json, value::RawValue, Value};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, PoisonError, RwLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use stream::Watcher;
use tokio::{task::JoinHandle, time};
use twilight_gateway::{CloseFrame, ConfigBuilder, Intents, Message, MessageSender, Shard, ShardId};
use twilight_model::util::Timestamp;
use voice::Voice;

/// Several people joining at once become one update.
const DEBOUNCE: Duration = Duration::from_millis(60);
const MAX_RETRY: Duration = Duration::from_secs(60);
const CLOSE_WAIT: Duration = Duration::from_secs(2);
/// How long stopping waits for Discord to confirm the bot left voice.
const LEAVE_WAIT: Duration = Duration::from_secs(1);
const LEAVE_POLL: Duration = Duration::from_millis(25);
/// Discord's longest timeout is 28 days.
const MAX_TIMEOUT: u64 = 28 * 24 * 60 * 60;
/// Requests in flight during a group action.
const PARALLEL: usize = 4;
const SOUND_CACHE: usize = 32;

pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Off,
    Connecting,
    Online,
    Error,
}

/// Who the bot is, plus setup problems worth telling the user about.
#[derive(Serialize, Clone)]
pub struct Profile {
    pub id: Id,
    pub name: String,
    pub avatar: Option<String>,
    pub invite: String,
    /// Message Content intent is on.
    pub can_read: bool,
    /// Anyone could add this bot to their own server.
    pub public: bool,
}

#[derive(Serialize, Clone)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Status { state: State, error: Option<String>, profile: Option<Profile> },
    Guild(GuildView),
    Gone { guild: Id },
    Voice(VoiceView),
    Message { message: Box<MessageView> },
    Deleted { channel: Id, ids: Vec<Id> },
    Player { playing: Vec<NowPlaying>, error: Option<String> },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Action {
    Disconnect,
    Move { channel: Id },
    Mute { on: bool },
    Deafen { on: bool },
    /// Zero ends a timeout.
    Timeout { seconds: u64 },
}

#[derive(Serialize)]
pub struct Failed {
    pub id: Id,
    pub error: String,
}

#[derive(Serialize, Default)]
pub struct Outcome {
    pub done: Vec<Id>,
    pub failed: Vec<Failed>,
}

#[derive(Serialize)]
pub struct Sounds {
    pub server: Vec<Sound>,
    pub default: Vec<Sound>,
}

/// A connected bot.
struct Live {
    rest: Rest,
    profile: Profile,
    cache: Arc<RwLock<Cache>>,
    sender: MessageSender,
    voice: Arc<Voice>,
    emit: Emit,
    /// Channel whose messages the dashboard is showing.
    open: Mutex<Option<Id>>,
    defaults: tokio::sync::OnceCell<Vec<Sound>>,
    fetched: Mutex<VecDeque<(Id, Arc<[u8]>)>>,
    watcher: Watcher,
}

type Slot = Arc<Mutex<Option<Arc<Live>>>>;

pub struct Bot {
    live: Slot,
    emit: Emit,
    /// The latest status event, repeated to a freshly loaded window.
    status: Arc<Mutex<Option<Event>>>,
    task: Mutex<Option<JoinHandle<()>>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Passes events on, keeping a copy of the latest status.
fn remember(emit: Emit, status: Arc<Mutex<Option<Event>>>) -> Emit {
    Arc::new(move |e| {
        if matches!(e, Event::Status { .. }) {
            *lock(&status) = Some(e.clone());
        }
        emit(e);
    })
}

/// Checks a token with Discord and returns whose it is.
pub async fn verify(token: &str) -> Result<Profile> {
    profile(&Rest::new(token)?).await
}

async fn profile(rest: &Rest) -> Result<Profile> {
    let (me, app) = tokio::try_join!(rest.me(), rest.application())?;
    Ok(Profile {
        id: me.id,
        avatar: me.avatar.as_ref().map(|h| format!("https://cdn.discordapp.com/avatars/{}/{h}.webp?size=64", me.id)),
        name: me.username,
        invite: format!(
            "https://discord.com/oauth2/authorize?client_id={}&scope=bot&permissions={}",
            app.id,
            perm::invite()
        ),
        can_read: app.can_read_messages(),
        public: app.bot_public,
    })
}

fn action_body(action: Action, now: u64) -> Result<Value> {
    Ok(match action {
        Action::Disconnect => json!({ "channel_id": null }),
        Action::Move { channel } => json!({ "channel_id": channel }),
        Action::Mute { on } => json!({ "mute": on }),
        Action::Deafen { on } => json!({ "deaf": on }),
        Action::Timeout { seconds: 0 } => json!({ "communication_disabled_until": null }),
        Action::Timeout { seconds } if seconds > MAX_TIMEOUT => bail!("A timeout can last 28 days at most."),
        Action::Timeout { seconds } => {
            let until = i64::try_from(now + seconds).ok().and_then(|s| Timestamp::from_secs(s).ok());
            let until = until.context("bad timeout length")?;
            json!({ "communication_disabled_until": until.iso_8601().to_string() })
        }
    })
}

impl Bot {
    /// Connects in the background and keeps reconnecting until stopped.
    pub fn start(token: String, emit: Emit) -> Self {
        let live = Slot::default();
        let status = Arc::default();
        let emit = remember(emit, Arc::clone(&status));
        emit(Event::Status { state: State::Connecting, error: None, profile: None });
        let (slot, out) = (live.clone(), emit.clone());
        let task = tokio::spawn(async move {
            // without an error it was stopped on purpose
            if let Err(e) = run(&token, &slot, &out).await {
                let profile = lock(&slot).take().map(|l| l.profile.clone());
                out(Event::Status { state: State::Error, error: Some(format!("{e:#}")), profile });
            }
        });
        Self { live, emit, status, task: Mutex::new(Some(task)) }
    }

    fn live(&self) -> Result<Arc<Live>> {
        lock(&self.live).clone().context("The bot isn't connected.")
    }

    /// Leaves voice and goes offline.
    pub async fn stop(&self) {
        let live = lock(&self.live).take();
        let Some(mut task) = lock(&self.task).take() else { return };
        let Some(live) = live else {
            task.abort();
            return;
        };
        let bye = async {
            live.voice.leave().await;
            // the shard sends a close before anything still queued, so let the leave go out first
            let _ = time::timeout(LEAVE_WAIT, live.left_voice()).await;
            // an error means the connection is already gone
            let _ = live.sender.close(CloseFrame::NORMAL);
            let _ = (&mut task).await;
        };
        let _ = time::timeout(CLOSE_WAIT, bye).await;
        task.abort();
    }

    /// Sends everything the dashboard shows, for a freshly loaded window.
    pub fn snapshot(&self) {
        let status = lock(&self.status).clone();
        if let Some(e) = status {
            (self.emit)(e);
        }
        let Ok(live) = self.live() else { return };
        let ids = live.cache().guild_ids();
        for id in ids {
            live.show(id);
        }
        live.voice.report();
    }

    pub async fn act(&self, guild: Id, users: Vec<Id>, action: Action) -> Result<Outcome> {
        let live = self.live()?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).context("the clock is wrong")?.as_secs();
        let body = action_body(action, now)?;
        let jobs = users.into_iter().map(|user| {
            let (live, body) = (&live, &body);
            async move { (user, live.rest.edit_member(guild, user, body).await) }
        });
        let results: Vec<_> = futures::stream::iter(jobs).buffered(PARALLEL).collect().await;
        let mut out = Outcome::default();
        for (id, r) in results {
            match r {
                Ok(member) => {
                    if matches!(action, Action::Timeout { .. }) {
                        let until = member["communication_disabled_until"].as_str().map(str::to_owned);
                        live.cache_mut().set_timeout(guild, id, until);
                    }
                    out.done.push(id);
                }
                Err(e) => out.failed.push(Failed { id, error: e.to_string() }),
            }
        }
        if matches!(action, Action::Timeout { .. }) {
            live.show_voice(guild);
        }
        Ok(out)
    }

    /// Asks someone to rejoin voice, tagging only them.
    pub async fn ask_reconnect(&self, channel: Id, user: Id, template: &str) -> Result<()> {
        let payload = messages::reconnect_ping(user, template)?;
        self.live()?.rest.send_message(channel, &payload, &[]).await?;
        Ok(())
    }

    /// Shows a channel: its last messages, oldest first, then new ones as they arrive.
    pub async fn open(&self, channel: Option<Id>) -> Result<Vec<MessageView>> {
        let live = self.live()?;
        *lock(&live.open) = channel;
        let Some(channel) = channel else { return Ok(vec![]) };
        let raw = live.rest.messages(channel).await?;
        let cache = live.cache();
        Ok(raw.iter().rev().filter_map(|m| messages::view(m, live.profile.id, &cache)).collect())
    }

    pub async fn send(&self, channel: Id, draft: &Draft, files: &[Upload]) -> Result<()> {
        self.live()?.rest.send_message(channel, &draft.payload(!files.is_empty())?, files).await?;
        Ok(())
    }

    pub async fn edit(&self, channel: Id, message: Id, content: &str) -> Result<()> {
        let draft = Draft { content: content.into(), ..Default::default() };
        let mut p = draft.payload(false)?;
        // leave the message's own embeds alone
        p.as_object_mut().context("payload")?.remove("embeds");
        self.live()?.rest.edit_message(channel, message, &p).await
    }

    /// Only the bot's own messages: checked here because Manage Messages would allow others.
    pub async fn delete(&self, channel: Id, message: Id) -> Result<()> {
        let live = self.live()?;
        let recent = live.rest.messages(channel).await?;
        let mine = recent.iter().any(|m| {
            m["id"].as_str() == Some(&message.to_string()) && m["author"]["id"].as_str() == Some(&live.profile.id.to_string())
        });
        if !mine {
            bail!("Only the bot's own recent messages can be deleted.");
        }
        live.rest.delete_message(channel, message).await
    }

    pub async fn sounds(&self, guild: Id) -> Result<Sounds> {
        let live = self.live()?;
        let (server, default) =
            tokio::try_join!(live.rest.guild_sounds(guild), live.defaults.get_or_try_init(|| live.rest.default_sounds()))?;
        Ok(Sounds { server, default: default.clone() })
    }

    pub async fn play(&self, guild: Id, channel: Id, clip: Clip) -> Result<()> {
        self.live()?.voice.play(guild, channel, clip).await
    }

    pub async fn play_discord(&self, guild: Id, channel: Id, sound: Id, name: String, gain: f32) -> Result<()> {
        let live = self.live()?;
        let audio = live.sound(sound).await?;
        let gain = if gain.is_finite() { gain.clamp(0.0, 1.0) } else { 1.0 };
        live.voice.play(guild, channel, Clip { key: sound.to_string(), name, gain, audio }).await
    }

    pub async fn join(&self, guild: Id, channel: Id) -> Result<()> {
        self.live()?.voice.join(guild, channel).await
    }

    pub async fn leave(&self) -> Result<()> {
        self.live()?.voice.leave().await;
        Ok(())
    }

    pub fn stop_sounds(&self) -> Result<()> {
        self.live()?.voice.stop();
        Ok(())
    }

    pub fn set_volume(&self, volume: f32) -> Result<()> {
        self.live()?.voice.set_volume(volume);
        Ok(())
    }

    /// Asks Discord to let the bot watch someone's stream and reports what it says.
    pub async fn check_stream(&self, guild: Id, user: Id) -> Result<StreamCheck> {
        let live = self.live()?;
        let channel = live.cache().person_channel(guild, user).context("They left voice.")?;
        let before = live.cache().bot_channels().first().copied();
        live.voice.join(guild, channel).await?;
        let result = live.watcher.check(&live.sender, guild, channel, user).await;
        let back = match before {
            Some(place) if place == (guild, channel) => true,
            Some((g, c)) => live.voice.join(g, c).await.is_ok(),
            None => false,
        };
        // nothing to go back to, or everyone there has left meanwhile
        if !back {
            live.voice.leave().await;
        }
        result
    }
}

impl Live {
    fn cache(&self) -> std::sync::RwLockReadGuard<'_, Cache> {
        self.cache.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn cache_mut(&self) -> std::sync::RwLockWriteGuard<'_, Cache> {
        self.cache.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until Discord says the bot is in no voice channel.
    async fn left_voice(&self) {
        while !self.cache().bot_channels().is_empty() {
            time::sleep(LEAVE_POLL).await;
        }
    }

    fn online(&self) {
        (self.emit)(Event::Status { state: State::Online, error: None, profile: Some(self.profile.clone()) });
    }

    fn show(&self, guild: Id) {
        let view = self.cache().guild_view(guild);
        if let Some(v) = view {
            (self.emit)(Event::Guild(v));
        }
        self.show_voice(guild);
    }

    fn show_voice(&self, guild: Id) {
        let view = self.cache().voice_view(guild);
        if let Some(v) = view {
            (self.emit)(Event::Voice(v));
        }
    }

    async fn sound(&self, id: Id) -> Result<Arc<[u8]>> {
        if let Some((_, audio)) = lock(&self.fetched).iter().find(|(i, _)| *i == id) {
            return Ok(audio.clone());
        }
        let audio: Arc<[u8]> = self.rest.sound_file(id).await?.into();
        let mut kept = lock(&self.fetched);
        kept.push_back((id, audio.clone()));
        if kept.len() > SOUND_CACHE {
            kept.pop_front();
        }
        Ok(audio)
    }

    fn is_open(&self, d: &Value) -> bool {
        lock(&self.open).is_some_and(|c| d["channel_id"].as_str() == Some(&c.to_string()))
    }

    /// Handles one gateway event and says which views need redrawing.
    async fn on_event(self: &Arc<Self>, name: &str, d: &Value) -> Result<Change> {
        match name {
            "READY" => {
                let guilds = d["guilds"].as_array().into_iter().flatten();
                let keep: HashSet<Id> = guilds.filter_map(|g| Id::deserialize(&g["id"]).ok()).collect();
                let gone = self.cache_mut().retain(&keep);
                for guild in gone {
                    (self.emit)(Event::Gone { guild });
                }
                self.online();
            }
            "RESUMED" => self.online(),
            "MESSAGE_CREATE" | "MESSAGE_UPDATE" if self.is_open(d) => {
                let view = messages::view(d, self.profile.id, &self.cache());
                if let Some(m) = view {
                    (self.emit)(Event::Message { message: Box::new(m) });
                }
            }
            "MESSAGE_DELETE" if self.is_open(d) => {
                (self.emit)(Event::Deleted { channel: Id::deserialize(&d["channel_id"])?, ids: vec![Id::deserialize(&d["id"])?] })
            }
            "MESSAGE_DELETE_BULK" if self.is_open(d) => {
                (self.emit)(Event::Deleted { channel: Id::deserialize(&d["channel_id"])?, ids: Vec::deserialize(&d["ids"])? })
            }
            "VOICE_SERVER_UPDATE" => {
                if let (Some(endpoint), Some(token)) = (d["endpoint"].as_str(), d["token"].as_str()) {
                    self.voice.on_server(Id::deserialize(&d["guild_id"])?, endpoint.into(), token.into()).await;
                }
            }
            _ if name.starts_with("STREAM_") => self.watcher.on_event(name, d),
            _ => {}
        }
        let change = self.cache_mut().apply(name, d)?;
        if name == "VOICE_STATE_UPDATE" && d["user_id"].as_str() == Some(&self.profile.id.to_string()) {
            let session = d["session_id"].as_str().unwrap_or_default().to_owned();
            let channel = Option::<Id>::deserialize(&d["channel_id"])?;
            self.voice.on_state(Id::deserialize(&d["guild_id"])?, session, channel).await;
        }
        let voice_may_change = matches!(change, Change::Voice(_)) || matches!(name, "GUILD_CREATE" | "CHANNEL_DELETE");
        if voice_may_change && !self.cache().bot_channels().is_empty() {
            let voice = self.voice.clone();
            // on its own task: leaving waits for a join in progress, which waits for these events
            tokio::spawn(async move { voice.leave_if_alone().await });
        }
        Ok(change)
    }
}

#[derive(Deserialize)]
struct Envelope<'a> {
    op: u8,
    #[serde(borrow)]
    t: Option<Cow<'a, str>>,
    #[serde(borrow)]
    d: Option<&'a RawValue>,
}

/// Events worth parsing. Everything else is dropped unread.
fn wanted(name: &str) -> bool {
    const PREFIXES: [&str; 8] = ["GUILD_ROLE_", "CHANNEL_", "MESSAGE_", "VOICE_", "STREAM_", "READY", "RESUMED", "GUILD_MEMBER_UPDATE"];
    matches!(name, "GUILD_CREATE" | "GUILD_UPDATE" | "GUILD_DELETE") || PREFIXES.iter().any(|p| name.starts_with(p))
}

fn close_reason(code: Option<u16>) -> &'static str {
    match code {
        Some(4004) => "Discord rejected the bot token. Paste a new one in Settings.",
        Some(4014) => "Turn on Message Content Intent on the Bot page of the developer portal.",
        _ => "Discord closed the connection. Turn the bot off and on again.",
    }
}

async fn connect(token: &str) -> Result<(Rest, Profile)> {
    let rest = Rest::new(token)?;
    let mut wait = Duration::from_secs(1);
    loop {
        match profile(&rest).await {
            Ok(p) => return Ok((rest, p)),
            Err(e) if rest::is_unauthorized(&e) => return Err(e),
            // no internet yet, which is normal right after Windows starts
            Err(_) => time::sleep(wait).await,
        }
        wait = (wait * 2).min(MAX_RETRY);
    }
}

/// Runs until the token stops working (an error) or the bot is stopped, which empties the slot.
async fn run(token: &str, slot: &Slot, emit: &Emit) -> Result<()> {
    let (rest, profile) = connect(token).await?;
    let mut intents = Intents::GUILDS | Intents::GUILD_VOICE_STATES | Intents::GUILD_MESSAGES;
    if profile.can_read {
        intents |= Intents::MESSAGE_CONTENT;
    }
    let mut shard = Shard::with_config(ShardId::ONE, ConfigBuilder::new(token.to_owned(), intents).build());
    let cache = Arc::new(RwLock::new(Cache::new(profile.id)));
    let voice = Arc::new(Voice::new(profile.id, shard.sender(), cache.clone(), emit.clone()));
    let live = Arc::new(Live {
        rest,
        profile,
        cache,
        sender: shard.sender(),
        voice,
        emit: emit.clone(),
        open: Mutex::default(),
        defaults: Default::default(),
        fetched: Mutex::default(),
        watcher: Watcher::default(),
    });
    *lock(slot) = Some(live.clone());

    let mut dirty: HashMap<Id, bool> = HashMap::new();
    let mut flush_at: Option<time::Instant> = None;
    let mut closed = None;
    loop {
        let flush = async {
            match flush_at {
                Some(t) => time::sleep_until(t).await,
                None => futures::future::pending().await,
            }
        };
        let msg = tokio::select! {
            m = shard.next() => m,
            _ = flush => {
                flush_at = None;
                for (guild, whole) in dirty.drain() {
                    if whole { live.show(guild) } else { live.show_voice(guild) }
                }
                continue;
            }
        };
        let text = match msg {
            None => bail!(close_reason(closed)),
            Some(Ok(Message::Text(t))) => t,
            // the shard would connect again
            Some(Ok(Message::Close(_))) if lock(slot).is_none() => return Ok(()),
            Some(Ok(Message::Close(frame))) => {
                closed = frame.map(|f| f.code);
                live.watcher.on_close(closed);
                emit(Event::Status { state: State::Connecting, error: None, profile: Some(live.profile.clone()) });
                continue;
            }
            // the shard reconnects by itself
            Some(Err(_)) => continue,
        };
        let Ok(Envelope { op: 0, t: Some(name), d: Some(d) }) = serde_json::from_str(&text) else { continue };
        if !wanted(&name) {
            continue;
        }
        let data: Value = serde_json::from_str(d.get())?;
        // a malformed event only costs that one update
        let (guild, whole) = match live.on_event(&name, &data).await {
            Ok(Change::Guild(g)) => (g, true),
            Ok(Change::Voice(g)) => (g, false),
            Ok(Change::Gone(guild)) => {
                dirty.remove(&guild);
                emit(Event::Gone { guild });
                continue;
            }
            Ok(Change::None) => continue,
            Err(e) => {
                eprintln!("axion-bot: skipped {name}: {e}");
                continue;
            }
        };
        *dirty.entry(guild).or_default() |= whole;
        flush_at.get_or_insert_with(|| time::Instant::now() + DEBOUNCE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_change_only_what_they_say() {
        let body = |s: &str| action_body(serde_json::from_str(s).unwrap(), 1_700_000_000).unwrap();
        assert_eq!(body(r#"{"do":"disconnect"}"#), json!({ "channel_id": null }));
        assert_eq!(body(r#"{"do":"move","channel":"20"}"#), json!({ "channel_id": "20" }));
        assert_eq!(body(r#"{"do":"mute","on":true}"#), json!({ "mute": true }));
        assert_eq!(body(r#"{"do":"deafen","on":false}"#), json!({ "deaf": false }));
        assert_eq!(body(r#"{"do":"timeout","seconds":0}"#), json!({ "communication_disabled_until": null }));
        let t = body(r#"{"do":"timeout","seconds":60}"#);
        assert!(t["communication_disabled_until"].as_str().unwrap().starts_with("2023-11-14T22:14:20"));
        assert!(action_body(Action::Timeout { seconds: MAX_TIMEOUT + 1 }, 0).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"do":"kick"}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"do":"ban"}"#).is_err());
    }

    #[test]
    fn only_useful_events_are_parsed() {
        assert!(wanted("VOICE_STATE_UPDATE") && wanted("GUILD_CREATE") && wanted("STREAM_CREATE"));
        assert!(!wanted("PRESENCE_UPDATE") && !wanted("TYPING_START") && !wanted("INTERACTION_CREATE"));
    }

    #[test]
    fn events_have_the_shape_the_dashboard_expects() {
        let e = Event::Deleted { channel: cache::tests::id(1), ids: vec![cache::tests::id(2)] };
        assert_eq!(serde_json::to_value(e).unwrap(), json!({ "type": "deleted", "channel": "1", "ids": ["2"] }));
        let e = Event::Voice(cache::tests::sample().voice_view(cache::tests::id(1)).unwrap());
        assert_eq!(serde_json::to_value(e).unwrap()["type"], "voice");
    }

    #[test]
    fn the_latest_status_is_remembered() {
        let (status, seen) = (Arc::default(), Arc::new(Mutex::new(0)));
        let count = seen.clone();
        let emit = remember(Arc::new(move |_| *lock(&count) += 1), Arc::clone(&status));
        emit(Event::Status { state: State::Connecting, error: None, profile: None });
        emit(Event::Status { state: State::Error, error: Some("why".into()), profile: None });
        emit(Event::Player { playing: vec![], error: None });
        assert_eq!(*lock(&seen), 3);
        let last = serde_json::to_value(lock(&status).clone().unwrap()).unwrap();
        assert_eq!((&last["state"], &last["error"]), (&json!("error"), &json!("why")));
    }

    /// Talks to Discord. A made-up token must be refused with a clear message.
    #[tokio::test]
    #[ignore = "needs internet"]
    async fn bad_token_is_refused_by_the_gateway() {
        let config = ConfigBuilder::new("MTIz.abc.def".into(), Intents::GUILDS).build();
        let mut shard = Shard::with_config(ShardId::ONE, config);
        let code = loop {
            match shard.next().await {
                Some(Ok(Message::Close(f))) => break f.map(|f| f.code),
                Some(Ok(_)) => {}
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(code, Some(4004));
        assert!(shard.next().await.is_none());
        assert!(rest::is_unauthorized(&verify("MTIz.abc.def").await.err().unwrap()));
    }
}

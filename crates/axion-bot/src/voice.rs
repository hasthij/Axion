//! Joining voice and playing sounds. The bot sits in one channel at a time, deafened.

use crate::{cache::Cache, Emit, Event, Id};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::json;
use songbird::{
    events::{Event as TrackEventKind, EventContext, EventHandler, TrackEvent},
    shards::TwilightMap,
    tracks::{PlayMode, Track, TrackHandle},
    Config, Songbird,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard, PoisonError, RwLock,
    },
};
use tokio::sync::Mutex as AsyncMutex;
use twilight_gateway::MessageSender;

pub const MAX_VOLUME: f32 = 2.0;
/// Enough for mashing buttons; beyond it the oldest sound makes room.
const MAX_AT_ONCE: usize = 8;

struct Playing {
    key: String,
    name: String,
    /// The sound's own volume, before the master volume.
    gain: f32,
    track: TrackHandle,
}

#[derive(Serialize, Clone)]
pub struct NowPlaying {
    pub id: u64,
    pub key: String,
    pub name: String,
}

#[derive(Default)]
struct Deck {
    playing: Vec<(u64, Playing)>,
    volume: Option<f32>,
}

pub struct Voice {
    songbird: Arc<Songbird>,
    sender: MessageSender,
    cache: Arc<RwLock<Cache>>,
    emit: Emit,
    deck: Arc<Mutex<Deck>>,
    next: AtomicU64,
    /// Joining and leaving happen one after another.
    moving: AsyncMutex<()>,
}

pub struct Clip {
    pub key: String,
    pub name: String,
    pub gain: f32,
    pub audio: Arc<[u8]>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Removes a finished sound from the deck and reports ones that couldn't play.
struct Done {
    id: u64,
    deck: Arc<Mutex<Deck>>,
    emit: Emit,
}

#[async_trait::async_trait]
impl EventHandler for Done {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<TrackEventKind> {
        let failed = matches!(ctx, EventContext::Track(t) if t.iter().any(|(s, _)| matches!(s.playing, PlayMode::Errored(_))));
        let gone = {
            let mut d = lock(&self.deck);
            let at = d.playing.iter().position(|(id, _)| *id == self.id)?;
            d.playing.remove(at).1
        };
        let error = failed.then(|| format!("Couldn't play {}. The file may be damaged or an unsupported type.", gone.name));
        report(&self.deck, &self.emit, error);
        None
    }
}

fn report(deck: &Mutex<Deck>, emit: &Emit, error: Option<String>) {
    let now = |(id, p): &(u64, Playing)| NowPlaying { id: *id, key: p.key.clone(), name: p.name.clone() };
    let playing: Vec<_> = lock(deck).playing.iter().map(now).collect();
    emit(Event::Player { playing, error });
}

impl Voice {
    pub fn new(me: Id, sender: MessageSender, cache: Arc<RwLock<Cache>>, emit: Emit) -> Self {
        let shards = TwilightMap::new(HashMap::from([(0, sender.clone())]));
        let songbird = Songbird::twilight_from_config(Arc::new(shards), me.0, Config::default());
        Self {
            songbird: Arc::new(songbird),
            sender,
            cache,
            emit,
            deck: Default::default(),
            next: AtomicU64::new(1),
            moving: AsyncMutex::new(()),
        }
    }

    fn cache(&self) -> std::sync::RwLockReadGuard<'_, Cache> {
        self.cache.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// The bot's own voice state changed.
    pub async fn on_state(&self, guild: Id, session: String, channel: Option<Id>) {
        if let Some(call) = self.songbird.get(guild.0) {
            call.lock().await.update_state(session, channel.map(|c| c.0));
        }
        if channel.is_none() {
            self.stop();
        }
    }

    pub async fn on_server(&self, guild: Id, endpoint: String, token: String) {
        if let Some(call) = self.songbird.get(guild.0) {
            call.lock().await.update_server(endpoint, token);
        }
    }

    /// Joins `channel`, leaving any other. Does nothing if already there.
    pub async fn join(&self, guild: Id, channel: Id) -> Result<()> {
        let _one = self.moving.lock().await;
        {
            let c = self.cache();
            let missing = c.missing_in(guild, channel).context("That channel no longer exists.")?;
            if let Some(p) = ["View Channels", "Connect", "Speak"].iter().find(|p| missing.contains(p)) {
                bail!("The bot needs the {p} permission in that channel.");
            }
            if c.humans(guild, channel) == 0 {
                bail!("Nobody is in that channel, so the bot won't join it.");
            }
        }
        let here = self.cache().bot_channel(guild);
        let has_call = self.songbird.get(guild.0).is_some();
        if here == Some(channel) && has_call {
            return Ok(());
        }
        if here.is_none() && has_call {
            // left over from before the bot was disconnected; songbird would think it's still there
            self.drop_call(guild).await;
        }
        let others = self.cache().bot_channels();
        for (g, _) in others.into_iter().filter(|(g, _)| *g != guild) {
            self.drop_call(g).await;
        }
        let call = match self.songbird.join(guild.0, channel.0).await {
            Ok(call) => call,
            Err(e) => {
                self.drop_call(guild).await;
                bail!("Couldn't join voice: {e}");
            }
        };
        let mut call = call.lock().await;
        if !call.is_deaf() {
            // shows everyone that the bot isn't listening
            call.deafen(true).await.context("deafen the bot")?;
        }
        Ok(())
    }

    /// Leaves one server's voice, even if this run of Axion didn't join it.
    async fn drop_call(&self, guild: Id) {
        if self.songbird.remove(guild.0).await.is_err() {
            let leave = json!({ "op": 4, "d": { "guild_id": guild, "channel_id": null, "self_mute": false, "self_deaf": false } });
            // an error here means the connection is already closed, which also ends the voice session
            let _ = self.sender.send(leave.to_string());
        }
    }

    pub async fn leave(&self) {
        self.stop();
        let _one = self.moving.lock().await;
        self.leave_all().await;
    }

    async fn leave_all(&self) {
        let here = self.cache().bot_channels();
        for (guild, _) in here {
            self.drop_call(guild).await;
        }
    }

    /// Leaves if the last person has gone, or if the bot was left behind by an earlier run.
    pub async fn leave_if_alone(&self) {
        let _one = self.moving.lock().await;
        let here = self.cache().bot_channels();
        for (guild, channel) in here {
            let alone = self.cache().humans(guild, channel) == 0;
            if alone || self.songbird.get(guild.0).is_none() {
                self.stop();
                self.drop_call(guild).await;
            }
        }
    }

    /// Plays over whatever is already playing.
    pub async fn play(&self, guild: Id, channel: Id, clip: Clip) -> Result<()> {
        self.join(guild, channel).await?;
        let call = self.songbird.get(guild.0).context("The bot left voice.")?;
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let master = lock(&self.deck).volume.unwrap_or(1.0);
        let track = call.lock().await.play(Track::new(clip.audio.into()).volume(clip.gain * master));
        let entry = Playing { key: clip.key, name: clip.name, gain: clip.gain, track: track.clone() };
        let oldest = {
            let mut d = lock(&self.deck);
            d.playing.push((id, entry));
            (d.playing.len() > MAX_AT_ONCE).then(|| d.playing.remove(0).1.track)
        };
        if let Some(t) = oldest {
            // already finished is fine
            let _ = t.stop();
        }
        for on in [TrackEvent::End, TrackEvent::Error] {
            let done = Done { id, deck: self.deck.clone(), emit: self.emit.clone() };
            if track.add_event(TrackEventKind::Track(on), done).is_err() {
                // it has already ended
                lock(&self.deck).playing.retain(|(i, _)| *i != id);
            }
        }
        report(&self.deck, &self.emit, None);
        Ok(())
    }

    /// Stops every sound but stays in the channel.
    pub fn stop(&self) {
        let playing = std::mem::take(&mut lock(&self.deck).playing);
        for (_, p) in playing {
            let _ = p.track.stop();
        }
        report(&self.deck, &self.emit, None);
    }

    pub fn set_volume(&self, volume: f32) {
        let volume = if volume.is_finite() { volume.clamp(0.0, MAX_VOLUME) } else { 1.0 };
        let mut d = lock(&self.deck);
        d.volume = Some(volume);
        for (_, p) in &d.playing {
            // fails only for a sound that just ended
            let _ = p.track.set_volume(p.gain * volume);
        }
    }

    pub fn report(&self) {
        report(&self.deck, &self.emit, None);
    }
}

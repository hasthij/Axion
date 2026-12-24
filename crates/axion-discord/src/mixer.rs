//! Voice roster sync + per-user volume writes, one task owning the RPC connection.
//! Volume changes are coalesced per user and flushed every 50 ms (latest wins).

use crate::{presets::Presets, Build};
use axion_audio::{Capture, Level};
use axion_rpc::{Rpc, RpcError};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::mpsc,
    task::JoinHandle,
    time::{interval, MissedTickBehavior},
};

const T: Duration = Duration::from_secs(5);
/// Nobody started or stopped speaking for this long = the measured audio is one steady voice, not an
/// onset, a fading tail or two people overlapping.
const STEADY: Duration = Duration::from_millis(350);
/// Re-derive each voice's level from its recent speech this often.
const RECHECK: Duration = Duration::from_secs(3);
/// Speech blocks (50 ms each) kept per voice for the recheck: ~3 s of talking.
const RECENT: usize = 60;
/// Fewest blocks (~1 s) a recheck needs before it is trusted.
const MIN_RECENT: usize = 20;
const CHANNEL_EVTS: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub volume: f64,
    pub muted: bool,
    pub is_self: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Out {
    Roster { channel: Option<String>, members: Vec<Member> },
    Speaking { user_id: String, on: bool },
    /// Discord output loudness (dBFS), throttled for a meter.
    Level { rms_db: f32, peak_db: f32, speakers: usize },
    /// Learned loudness of a user's voice at 100% (dBFS) while Auto Mix is on.
    Learned { user_id: String, rms_db: f32 },
    Auto { enabled: bool, error: Option<String> },
    Closed { reason: String },
}

#[derive(Debug)]
pub enum Cmd {
    Set { user_id: String, volume: Option<f64>, muted: Option<bool> },
    /// Auto Mix: level every speaker to `target_db` (RMS dBFS) from locally measured audio.
    Auto { enabled: bool, target_db: f64, smooth: f64 },
    /// Re-emit roster + Auto Mix state (a freshly opened window asks for this).
    Refresh,
    #[doc(hidden)]
    Level(Level),
}

type Pending = HashMap<String, (Option<f64>, Option<bool>)>;

pub type Emit = Arc<dyn Fn(Out) + Send + Sync>;
pub type Handle = mpsc::UnboundedSender<Cmd>;

pub fn spawn(rpc: Rpc, self_id: String, build: Build, emit: Emit) -> (Handle, JoinHandle<()>) {
    let (tx, rx) = mpsc::unbounded_channel();
    let own = tx.clone();
    let task = tokio::spawn(async move {
        let reason = match run(rpc, self_id, build.exe(), rx, own, &emit).await {
            Ok(()) => return,
            Err(e) => e.to_string(),
        };
        emit(Out::Closed { reason });
    });
    (tx, task)
}

fn parse_member(v: &Value, self_id: &str) -> Option<Member> {
    let u = &v["user"];
    let id = u["id"].as_str()?.to_string();
    let username = u["username"].as_str()?;
    let name = v["nick"].as_str().or(u["global_name"].as_str()).unwrap_or(username).to_string();
    let avatar_url = u["avatar"]
        .as_str()
        .map(|h| format!("https://cdn.discordapp.com/avatars/{id}/{h}.png?size=64"));
    Some(Member {
        is_self: id == self_id,
        id,
        name,
        avatar_url,
        volume: v["volume"].as_f64().unwrap_or(100.0),
        muted: v["mute"].as_bool().unwrap_or(false),
    })
}

/// Discord-side failures (bad channel, unknown user) are not fatal; a dead pipe is.
fn soft(r: Result<Value, RpcError>) -> Result<(), RpcError> {
    match r {
        Err(e @ (RpcError::Closed | RpcError::Ipc(_))) => Err(e),
        _ => Ok(()),
    }
}

/// Per-user loudness of their voice at 100% volume (dBFS), learned while they speak alone.
#[derive(Clone, Copy)]
struct Est { rms: f32, peak: f32, n: u32 }

/// Robust (rms, peak) of recent speech blocks: median rms ignores word onsets and shouts, and a 90th
/// percentile peak ignores a single click while still respecting real headroom.
fn robust(blocks: &VecDeque<(f32, f32)>) -> (f32, f32) {
    let pick = |f: fn(&(f32, f32)) -> f32, q: f32| {
        let mut v: Vec<f32> = blocks.iter().map(f).collect();
        v.sort_by(f32::total_cmp);
        v[((v.len() - 1) as f32 * q).round() as usize]
    };
    (pick(|b| b.0, 0.5), pick(|b| b.1, 0.9))
}

fn steady(last_change: Option<std::time::Instant>) -> bool {
    last_change.is_none_or(|t| t.elapsed() >= STEADY)
}

#[derive(Default)]
struct State {
    channel_id: Option<String>,
    channel_name: Option<String>,
    members: Vec<Member>,
    auto: Option<f64>,
    /// 0 = quick, 1 = smooth (set from the UI)
    smooth: f32,
    speaking: HashSet<String>,
    est: HashMap<String, Est>,
    /// Recent per-voice speech blocks at 100% volume, for the periodic recheck.
    recent: HashMap<String, VecDeque<(f32, f32)>>,
    /// When anyone else last started or stopped speaking.
    last_change: Option<std::time::Instant>,
    capture: Option<Capture>,
    last_meter: Option<std::time::Instant>,
    settle: HashMap<String, std::time::Instant>,
    dirty: bool,
    presets: Presets,
}

impl State {
    fn roster(&self) -> Out {
        Out::Roster { channel: self.channel_name.clone(), members: self.members.clone() }
    }

    /// Fill in what Discord shows as untouched (100%, unmuted) from remembered settings, and seed
    /// Auto Mix with remembered loudness. Never overrides a value Discord already customised.
    fn restore(&mut self, pending: &mut Pending) -> bool {
        let auto = self.auto.is_some();
        let mut changed = false;
        for m in self.members.iter_mut().filter(|m| !m.is_self) {
            let Some(p) = self.presets.get(&m.id) else { continue };
            if let Some((rms, peak)) = p.est {
                // n = 20: a remembered voice is trusted, so new blocks only nudge it
                self.est.entry(m.id.clone()).or_insert(Est { rms, peak, n: 20 });
                self.dirty |= auto;
            }
            if !auto && m.volume == 100.0 && p.volume != 100.0 {
                m.volume = p.volume;
                pending.entry(m.id.clone()).or_default().0 = Some(p.volume);
                changed = true;
            }
            if !m.muted && p.muted {
                m.muted = true;
                pending.entry(m.id.clone()).or_default().1 = Some(true);
                changed = true;
            }
        }
        changed
    }

    /// Fold one measured block into the estimate of the lone speaker.
    fn others(&self, self_id: &str) -> Vec<String> {
        self.speaking.iter().filter(|s| s.as_str() != self_id).cloned().collect()
    }

    fn learn(&mut self, lv: Level, self_id: &str) -> Option<(String, f32)> {
        let o = self.others(self_id);
        if o.len() != 1 || lv.rms_db < -60.0 || !steady(self.last_change) { return None; }
        let id = o[0].clone();
        let m = self.members.iter().find(|m| m.id == id)?;
        if m.muted || m.volume < 1.0 { return None; }
        let gain_db = 20.0 * (m.volume as f32 / 100.0).log10();
        // Discord applies a volume change a moment late; don't learn from that window.
        if self.settle.get(&id).is_some_and(|t| t.elapsed() < Duration::from_millis(120)) { return None; }
        let (rms, peak) = (lv.rms_db - gain_db, lv.peak_db - gain_db);
        let known = self.est.get(&id).copied();
        // pauses between words are quiet: skip them so they don't drag the estimate down
        if known.is_some_and(|e| rms < e.rms - 10.0) { return None; }
        let recent = self.recent.entry(id.clone()).or_default();
        if recent.len() >= RECENT { recent.pop_front(); }
        recent.push_back((rms, peak));
        let e = match self.est.get_mut(&id) {
            Some(e) => {
                // running average at first, then a gentle EMA so word onsets can't make it overshoot
                let a = (1.0 / (e.n as f32 + 1.0)).max(if rms > e.rms { 0.12 } else { 0.08 });
                e.rms += a * (rms - e.rms);
                e.peak += a * (peak - e.peak);
                e.n = e.n.saturating_add(1);
                *e
            }
            None => *self.est.entry(id.clone()).or_insert(Est { rms, peak, n: 1 }),
        };
        self.presets.set_est(&id, e.rms, e.peak);
        self.dirty = true;
        Some((id, e.rms))
    }

    /// Every few seconds: replace each voice's estimate with the robust level of its recent speech when
    /// it has drifted, so one bad stretch (overlap, a shout, a mic change) can't linger.
    fn recheck(&mut self) -> bool {
        let mut changed = false;
        for (id, blocks) in self.recent.iter().filter(|(_, b)| b.len() >= MIN_RECENT) {
            let (rms, peak) = robust(blocks);
            let e = self.est.entry(id.clone()).or_insert(Est { rms, peak, n: 20 });
            if (e.rms - rms).abs() > 1.0 || (e.peak - peak).abs() > 2.0 {
                (e.rms, e.peak, e.n) = (rms, peak, e.n.max(10));
                self.presets.set_est(id, rms, peak);
                changed = true;
            }
        }
        self.dirty |= changed;
        changed
    }

    /// Move each known user's volume toward the target (RMS), never letting peaks pass -1 dBFS.
    fn queue_auto(&mut self, pending: &mut Pending, self_id: &str) -> bool {
        let Some(target) = self.auto else { return false };
        if !std::mem::take(&mut self.dirty) { return false; }
        let (mut changed, mut more) = (false, false);
        for m in self.members.iter_mut().filter(|m| m.id != self_id && !m.muted) {
            let Some(e) = self.est.get(&m.id) else { continue };
            let gain_db = (target as f32 - e.rms).min(-1.0 - e.peak);
            let want = (100.0 * 10f32.powf(gain_db / 20.0)).clamp(0.0, 200.0) as f64;
            // damped by `smooth`: min gap 150-800 ms, deadband 0.5-2 dB, max step 6-1 dB
            if self.settle.get(&m.id).is_some_and(|t| t.elapsed() < Duration::from_millis((150.0 + 650.0 * self.smooth) as u64)) { more = true; continue; }
            let Some(v) = next_volume(m.volume, want, self.smooth, e.n) else { continue };
            self.settle.insert(m.id.clone(), std::time::Instant::now());
            m.volume = v;
            pending.entry(m.id.clone()).or_default().0 = Some(v);
            changed = true;
            more = true;
        }
        // keep stepping toward the target on the control tick until every voice is inside its deadband
        self.dirty = more;
        changed
    }
}

/// One control step from `cur` toward `want` (both % volume). Cuts land fast so a sudden shout is
/// tamed quickly; boosts creep up at half the pace so noise and breaths aren't pumped. A voice we've
/// barely measured (`n` small) moves at half pace both ways. `smooth` (0..1) widens the deadband and
/// shrinks the steps. `None` = leave it alone.
fn next_volume(cur: f64, want: f64, smooth: f32, n: u32) -> Option<f64> {
    let db = |v: f64| 20.0 * (v.max(1.0) as f32 / 100.0).log10();
    let err = db(want) - db(cur);
    if err.abs() < 0.5 + 1.5 * smooth { return None; }
    let down = 6.0 - 5.0 * smooth;
    let up = (down / 2.0).max(0.5);
    let caution = if n < 5 { 0.5 } else { 1.0 };
    let step = err.clamp(-down * caution, up * caution);
    let v = (100.0 * 10f32.powf((db(cur) + step) / 20.0)).clamp(0.0, 200.0).round() as f64;
    (v != cur).then_some(v)
}

async fn flush(rpc: &mut Rpc, pending: &mut Pending) -> Result<(), RpcError> {
    for (id, (v, m)) in pending.drain() {
        let mut args = json!({ "user_id": id });
        if let Some(v) = v { args["volume"] = json!(v.clamp(0.0, 200.0)); }
        if let Some(m) = m { args["mute"] = json!(m); }
        soft(rpc.request("SET_USER_VOICE_SETTINGS", args, T).await)?;
    }
    Ok(())
}

async fn sync(rpc: &mut Rpc, st: &mut State, pending: &mut Pending, self_id: &str, emit: &Emit) -> Result<(), RpcError> {
    if let Some(old) = st.channel_id.take() {
        for e in CHANNEL_EVTS {
            soft(rpc.request_evt("UNSUBSCRIBE", Some(e), json!({ "channel_id": old }), T).await)?;
        }
    }
    st.members.clear();
    st.recent.clear();
    st.channel_name = None;
    let data = rpc.request("GET_SELECTED_VOICE_CHANNEL", json!({}), T).await.unwrap_or(Value::Null);
    if let Some(id) = data["id"].as_str() {
        st.channel_id = Some(id.to_string());
        st.channel_name = data["name"].as_str().map(str::to_string);
        st.members = data["voice_states"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| parse_member(v, self_id)).collect())
            .unwrap_or_default();
        for e in CHANNEL_EVTS {
            soft(rpc.request_evt("SUBSCRIBE", Some(e), json!({ "channel_id": id }), T).await)?;
        }
    }
    st.restore(pending);
    emit(st.roster());
    Ok(())
}

async fn run(mut rpc: Rpc, self_id: String, exe: &'static str, mut rx: mpsc::UnboundedReceiver<Cmd>, tx: Handle, emit: &Emit) -> Result<(), RpcError> {
    let mut st = State::default();
    soft(rpc.request_evt("SUBSCRIBE", Some("VOICE_CHANNEL_SELECT"), json!({}), T).await)?;
    let mut pending: Pending = HashMap::new();
    sync(&mut rpc, &mut st, &mut pending, &self_id, emit).await?;
    let mut tick = interval(Duration::from_millis(20));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut ctl = interval(Duration::from_millis(100));
    ctl.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut beat = interval(RECHECK);
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            cmd = rx.recv() => {
                match cmd {
                    None => return Ok(()),
                    Some(Cmd::Level(lv)) => {
                        let learned = st.learn(lv, &self_id);
                        st.presets.save(false);
                        // apply right away: no waiting for the next control tick
                        if learned.is_some() && st.queue_auto(&mut pending, &self_id) {
                            emit(st.roster());
                            flush(&mut rpc, &mut pending).await?;
                        }
                        let now = std::time::Instant::now();
                        if st.last_meter.is_none_or(|t| now.duration_since(t) >= Duration::from_millis(100)) {
                            st.last_meter = Some(now);
                            emit(Out::Level { rms_db: lv.rms_db, peak_db: lv.peak_db, speakers: st.others(&self_id).len() });
                            if let Some((user_id, rms_db)) = learned { emit(Out::Learned { user_id, rms_db }); }
                        }
                    }
                    Some(Cmd::Auto { enabled, target_db, smooth }) => {
                        st.smooth = smooth.clamp(0.0, 1.0) as f32;
                        if enabled && st.capture.is_none() {
                            let t = tx.clone();
                            match axion_audio::start(exe, move |lv| { let _ = t.send(Cmd::Level(lv)); }) {
                                Ok(c) => st.capture = Some(c),
                                Err(e) => { emit(Out::Auto { enabled: false, error: Some(e) }); continue; }
                            }
                        }
                        if !enabled { st.capture = None; st.auto = None; st.presets.save(true); } else { st.auto = Some(target_db); st.dirty = true; }
                        emit(Out::Auto { enabled, error: None });
                    }
                    Some(Cmd::Refresh) => {
                        emit(st.roster());
                        emit(Out::Auto { enabled: st.auto.is_some(), error: None });
                    }
                    Some(Cmd::Set { user_id, volume, muted }) => {
                        if user_id == self_id { continue; }
                        // while Auto Mix runs it owns volume; mute stays manual
                        let volume = if st.auto.is_some() { None } else { volume };
                        st.presets.set_manual(&user_id, volume, muted);
                        if let Some(m) = st.members.iter_mut().find(|m| m.id == user_id) {
                            if let Some(v) = volume { m.volume = v; }
                            if let Some(x) = muted { m.muted = x; }
                        }
                        let p = pending.entry(user_id).or_default();
                        if volume.is_some() { p.0 = volume; }
                        if muted.is_some() { p.1 = muted; }
                    }
                }
            }
            // runs only while a voice is still being walked to its target
            _ = ctl.tick(), if st.auto.is_some() && st.dirty => {
                if st.queue_auto(&mut pending, &self_id) { emit(st.roster()); }
            }
            _ = beat.tick(), if st.auto.is_some() => {
                if st.recheck() && st.queue_auto(&mut pending, &self_id) { emit(st.roster()); }
            }
            _ = tick.tick(), if !pending.is_empty() => {
                flush(&mut rpc, &mut pending).await?;
            }
            ev = rpc.next_event() => {
                let ev = ev?;
                let d = &ev["data"];
                match ev["evt"].as_str().unwrap_or("") {
                    "VOICE_CHANNEL_SELECT" => {
                        pending.clear();
                        st.speaking.clear();
                        sync(&mut rpc, &mut st, &mut pending, &self_id, emit).await?;
                    }
                    "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
                        if let Some(m) = parse_member(d, &self_id) {
                            match st.members.iter_mut().find(|x| x.id == m.id) {
                                Some(x) => {
                                    // keep what we last set; Discord's echo can lag behind
                                    let new = Member { volume: x.volume, muted: x.muted, ..m };
                                    if *x == new { continue; } // pure echo: nothing to redraw
                                    *x = new;
                                }
                                None => {
                                    st.members.push(m);
                                    st.restore(&mut pending);
                                }
                            }
                            emit(st.roster());
                        }
                    }
                    "VOICE_STATE_DELETE" => {
                        if let Some(id) = d["user"]["id"].as_str() {
                            pending.remove(id);
                            st.speaking.remove(id);
                            st.recent.remove(id);
                            st.members.retain(|m| m.id != id);
                            emit(st.roster());
                        }
                    }
                    e @ ("SPEAKING_START" | "SPEAKING_STOP") => {
                        if let Some(id) = d["user_id"].as_str() {
                            if e == "SPEAKING_START" { st.speaking.insert(id.to_string()); } else { st.speaking.remove(id); }
                            if id != self_id { st.last_change = Some(std::time::Instant::now()); }
                            emit(Out::Speaking { user_id: id.to_string(), on: e == "SPEAKING_START" });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(v: &[(f32, f32)]) -> VecDeque<(f32, f32)> {
        v.iter().copied().collect()
    }

    #[test]
    fn robust_ignores_a_shout_and_a_click() {
        let mut v = vec![(-30.0, -12.0); 19];
        v.push((-10.0, -1.0)); // shout block
        let (rms, peak) = robust(&blocks(&v));
        assert_eq!((rms, peak), (-30.0, -12.0));
    }

    #[test]
    fn steady_waits_out_a_recent_change() {
        let now = std::time::Instant::now();
        assert!(steady(None));
        assert!(!steady(Some(now)));
        assert!(steady(now.checked_sub(STEADY * 2)));
    }

    #[test]
    fn inside_deadband_does_nothing() {
        assert_eq!(next_volume(100.0, 104.0, 0.0, 50), None);
    }

    #[test]
    fn cuts_faster_than_boosts() {
        let cut = 100.0 - next_volume(100.0, 10.0, 0.0, 50).unwrap();
        let boost = next_volume(50.0, 200.0, 0.0, 50).unwrap() - 50.0;
        // 6 dB down from 100 is ~50 (-50); 3 dB up from 50 is ~71 (+21)
        assert!(cut > 40.0 && boost > 15.0 && boost < 30.0, "cut {cut} boost {boost}");
    }

    #[test]
    fn unmeasured_voice_moves_gently() {
        let fresh = 100.0 - next_volume(100.0, 10.0, 0.0, 1).unwrap();
        let known = 100.0 - next_volume(100.0, 10.0, 0.0, 50).unwrap();
        assert!(fresh < known);
    }

    #[test]
    fn smooth_mode_takes_smaller_steps() {
        let quick = 100.0 - next_volume(100.0, 10.0, 0.0, 50).unwrap();
        let smooth = 100.0 - next_volume(100.0, 10.0, 1.0, 50).unwrap();
        assert!(smooth < quick);
    }

    #[test]
    fn never_leaves_the_volume_range() {
        assert!(next_volume(190.0, 400.0, 0.0, 50).unwrap() <= 200.0);
        assert!(next_volume(1.0, 0.0, 0.0, 50).is_none_or(|v| v >= 0.0));
    }
}

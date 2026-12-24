//! What the bot knows about its servers, kept up to date from gateway events.
//! Only the fields the dashboard shows are kept, which is a few KB per server.

use crate::Id;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub mod perm {
    pub const ADMINISTRATOR: u64 = 1 << 3;
    pub const VIEW: u64 = 1 << 10;
    pub const SEND: u64 = 1 << 11;
    pub const EMBED: u64 = 1 << 14;
    pub const ATTACH: u64 = 1 << 15;
    pub const HISTORY: u64 = 1 << 16;
    pub const CONNECT: u64 = 1 << 20;
    pub const SPEAK: u64 = 1 << 21;
    pub const MUTE: u64 = 1 << 22;
    pub const DEAFEN: u64 = 1 << 23;
    pub const MOVE: u64 = 1 << 24;
    pub const TIMEOUT: u64 = 1 << 40;

    /// Everything Axion can use. Kick, ban and administrator are deliberately absent.
    pub const NEEDED: [(u64, &str); 11] = [
        (VIEW, "View Channels"),
        (SEND, "Send Messages"),
        (EMBED, "Embed Links"),
        (ATTACH, "Attach Files"),
        (HISTORY, "Read Message History"),
        (CONNECT, "Connect"),
        (SPEAK, "Speak"),
        (MUTE, "Mute Members"),
        (DEAFEN, "Deafen Members"),
        (MOVE, "Move Members"),
        (TIMEOUT, "Timeout Members"),
    ];

    /// Permission number for the invite link.
    pub fn invite() -> u64 {
        NEEDED.iter().fold(0, |all, (bit, _)| all | bit)
    }

    pub fn missing(have: u64) -> Vec<&'static str> {
        NEEDED.iter().filter(|(bit, _)| have & bit == 0).map(|(_, name)| *name).collect()
    }
}

const TEXT: u8 = 0;
const VOICE: u8 = 2;
const CATEGORY: u8 = 4;
const NEWS: u8 = 5;
const STAGE: u8 = 13;

/// Permission sets arrive as decimal strings.
fn bits<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let s = std::borrow::Cow::<str>::deserialize(d)?;
    s.parse().map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct Overwrite {
    id: Id,
    #[serde(deserialize_with = "bits")]
    allow: u64,
    #[serde(deserialize_with = "bits")]
    deny: u64,
}

#[derive(Deserialize)]
struct Channel {
    id: Id,
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default)]
    name: String,
    #[serde(default)]
    position: i64,
    #[serde(default)]
    parent_id: Option<Id>,
    #[serde(default)]
    user_limit: Option<u32>,
    #[serde(default)]
    permission_overwrites: Vec<Overwrite>,
}

impl Channel {
    fn is_voice(&self) -> bool {
        matches!(self.kind, VOICE | STAGE)
    }
    fn is_text(&self) -> bool {
        matches!(self.kind, TEXT | NEWS)
    }
}

#[derive(Deserialize)]
struct Role {
    id: Id,
    name: String,
    #[serde(deserialize_with = "bits")]
    permissions: u64,
}

#[derive(Deserialize)]
struct User {
    id: Id,
    username: String,
    #[serde(default)]
    global_name: Option<String>,
    #[serde(default)]
    avatar: Option<String>,
    #[serde(default)]
    bot: bool,
}

#[derive(Deserialize)]
struct Member {
    user: User,
    #[serde(default)]
    nick: Option<String>,
    #[serde(default)]
    avatar: Option<String>,
    #[serde(default)]
    roles: Vec<Id>,
    #[serde(default)]
    communication_disabled_until: Option<String>,
}

#[derive(Deserialize)]
struct RawGuild {
    id: Id,
    name: String,
    icon: Option<String>,
    owner_id: Id,
    roles: Vec<Role>,
    #[serde(default)]
    channels: Vec<Channel>,
    #[serde(default)]
    voice_states: Vec<VoiceState>,
    #[serde(default)]
    members: Vec<Member>,
}

#[derive(Deserialize)]
struct VoiceState {
    channel_id: Option<Id>,
    user_id: Id,
    #[serde(default)]
    member: Option<Member>,
    deaf: bool,
    mute: bool,
    self_deaf: bool,
    self_mute: bool,
    #[serde(default)]
    self_stream: bool,
    self_video: bool,
}

/// Someone in a voice channel, as sent to the dashboard.
#[derive(Clone, Serialize)]
pub struct Person {
    pub id: Id,
    pub channel: Id,
    pub name: String,
    pub avatar: String,
    pub bot: bool,
    pub mute: bool,
    pub deaf: bool,
    pub self_mute: bool,
    pub self_deaf: bool,
    pub stream: bool,
    pub video: bool,
    pub timeout_until: Option<String>,
}

struct Guild {
    name: String,
    icon: Option<String>,
    owner: Id,
    roles: HashMap<Id, Role>,
    channels: HashMap<Id, Channel>,
    /// The bot's own roles.
    mine: Vec<Id>,
    voice: HashMap<Id, Person>,
}

#[derive(Serialize, Clone)]
pub struct ChannelView {
    pub id: Id,
    pub name: String,
    pub category: Option<String>,
    pub voice: bool,
    pub stage: bool,
    pub user_limit: u32,
    /// What the bot may not do here.
    pub missing: Vec<&'static str>,
}

#[derive(Serialize, Clone)]
pub struct GuildView {
    pub id: Id,
    pub name: String,
    pub icon: Option<String>,
    /// Server-wide permissions the bot lacks.
    pub missing: Vec<&'static str>,
    pub channels: Vec<ChannelView>,
}

#[derive(Serialize, Clone)]
pub struct VoiceView {
    pub guild: Id,
    pub people: Vec<Person>,
    pub bot_channel: Option<Id>,
}

/// What a gateway event changed.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    None,
    Guild(Id),
    Voice(Id),
    Gone(Id),
}

pub struct Cache {
    me: Id,
    guilds: HashMap<Id, Guild>,
}

fn avatar_url(user: Id, hash: Option<&str>) -> String {
    match hash {
        Some(h) => format!("https://cdn.discordapp.com/avatars/{user}/{h}.webp?size=64"),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user.0.get() >> 22) % 6),
    }
}

/// Name and picture of a user object found in a message.
pub fn user_face(u: &Value) -> Option<(Id, String, String, bool)> {
    let u = User::deserialize(u).ok()?;
    let url = avatar_url(u.id, u.avatar.as_deref());
    Some((u.id, u.global_name.unwrap_or(u.username), url, u.bot))
}

impl Person {
    fn new(guild: Id, channel: Id, m: Member, s: &VoiceState) -> Self {
        let avatar = match &m.avatar {
            Some(h) => {
                format!("https://cdn.discordapp.com/guilds/{guild}/users/{}/avatars/{h}.webp?size=64", m.user.id)
            }
            None => avatar_url(m.user.id, m.user.avatar.as_deref()),
        };
        let mut p = Person {
            id: m.user.id,
            channel,
            name: m.nick.or(m.user.global_name).unwrap_or(m.user.username),
            avatar,
            bot: m.user.bot,
            mute: false,
            deaf: false,
            self_mute: false,
            self_deaf: false,
            stream: false,
            video: false,
            timeout_until: m.communication_disabled_until,
        };
        p.set(channel, s);
        p
    }

    fn set(&mut self, channel: Id, s: &VoiceState) {
        self.channel = channel;
        self.mute = s.mute;
        self.deaf = s.deaf;
        self.self_mute = s.self_mute;
        self.self_deaf = s.self_deaf;
        self.stream = s.self_stream;
        self.video = s.self_video;
    }
}

impl Guild {
    fn base_permissions(&self, guild: Id, me: Id) -> u64 {
        if self.owner == me {
            return u64::MAX;
        }
        // @everyone has the guild's own id
        let all = self.mine.iter().chain([&guild]).filter_map(|r| self.roles.get(r)).fold(0, |p, r| p | r.permissions);
        if all & perm::ADMINISTRATOR != 0 {
            u64::MAX
        } else {
            all
        }
    }

    fn permissions_in(&self, guild: Id, me: Id, channel: &Channel) -> u64 {
        let mut p = self.base_permissions(guild, me);
        if p == u64::MAX {
            return p;
        }
        let mut apply = |allow: u64, deny: u64| p = p & !deny | allow;
        let find = |id: Id| channel.permission_overwrites.iter().find(move |o| o.id == id);
        if let Some(o) = find(guild) {
            apply(o.allow, o.deny);
        }
        let roles = self.mine.iter().filter_map(|r| find(*r));
        let (allow, deny) = roles.fold((0, 0), |(a, d), o| (a | o.allow, d | o.deny));
        apply(allow, deny);
        if let Some(o) = find(me) {
            apply(o.allow, o.deny);
        }
        p
    }

    fn put_voice(&mut self, guild: Id, mut s: VoiceState) {
        let Some(channel) = s.channel_id else {
            self.voice.remove(&s.user_id);
            return;
        };
        if let Some(m) = s.member.take() {
            self.voice.insert(s.user_id, Person::new(guild, channel, m, &s));
        } else if let Some(p) = self.voice.get_mut(&s.user_id) {
            p.set(channel, &s);
        }
    }
}

impl Cache {
    pub fn new(me: Id) -> Self {
        Self { me, guilds: HashMap::new() }
    }

    /// Applies one gateway event.
    pub fn apply(&mut self, event: &str, d: &Value) -> serde_json::Result<Change> {
        let id = |key: &str| Id::deserialize(&d[key]);
        Ok(match event {
            "GUILD_CREATE" => {
                if d["unavailable"] == true {
                    return Ok(Change::None);
                }
                Change::Guild(self.add_guild(RawGuild::deserialize(d)?))
            }
            "GUILD_UPDATE" => {
                let raw = RawGuild::deserialize(d)?;
                let Some(g) = self.guilds.get_mut(&raw.id) else { return Ok(Change::None) };
                g.name = raw.name;
                g.icon = raw.icon;
                g.owner = raw.owner_id;
                g.roles = raw.roles.into_iter().map(|r| (r.id, r)).collect();
                Change::Guild(raw.id)
            }
            "GUILD_DELETE" => {
                let id = id("id")?;
                self.guilds.remove(&id);
                Change::Gone(id)
            }
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
                let id = id("guild_id")?;
                let c = Channel::deserialize(d)?;
                self.edit(id, |g| drop(g.channels.insert(c.id, c)))
            }
            "CHANNEL_DELETE" => {
                let channel = id("id")?;
                self.edit(id("guild_id")?, |g| {
                    g.channels.remove(&channel);
                    g.voice.retain(|_, p| p.channel != channel);
                })
            }
            "GUILD_ROLE_CREATE" | "GUILD_ROLE_UPDATE" => {
                let r = Role::deserialize(&d["role"])?;
                self.edit(id("guild_id")?, |g| drop(g.roles.insert(r.id, r)))
            }
            "GUILD_ROLE_DELETE" => {
                let role = id("role_id")?;
                self.edit(id("guild_id")?, |g| {
                    g.roles.remove(&role);
                    g.mine.retain(|r| *r != role);
                })
            }
            "GUILD_MEMBER_UPDATE" => {
                let m = Member::deserialize(d)?;
                let id = id("guild_id")?;
                if m.user.id == self.me {
                    self.edit(id, |g| g.mine = m.roles)
                } else {
                    self.set_timeout(id, m.user.id, m.communication_disabled_until)
                }
            }
            "VOICE_STATE_UPDATE" => {
                let id = id("guild_id")?;
                let s = VoiceState::deserialize(d)?;
                let Some(g) = self.guilds.get_mut(&id) else { return Ok(Change::None) };
                g.put_voice(id, s);
                Change::Voice(id)
            }
            _ => Change::None,
        })
    }

    fn edit(&mut self, id: Id, f: impl FnOnce(&mut Guild)) -> Change {
        match self.guilds.get_mut(&id) {
            Some(g) => {
                f(g);
                Change::Guild(id)
            }
            None => Change::None,
        }
    }

    fn add_guild(&mut self, raw: RawGuild) -> Id {
        let mut members: HashMap<Id, Member> = raw.members.into_iter().map(|m| (m.user.id, m)).collect();
        let mut g = Guild {
            name: raw.name,
            icon: raw.icon,
            owner: raw.owner_id,
            roles: raw.roles.into_iter().map(|r| (r.id, r)).collect(),
            channels: raw.channels.into_iter().map(|c| (c.id, c)).collect(),
            mine: members.get(&self.me).map(|m| m.roles.clone()).unwrap_or_default(),
            voice: HashMap::new(),
        };
        for mut s in raw.voice_states {
            if s.member.is_none() {
                s.member = members.remove(&s.user_id);
            }
            g.put_voice(raw.id, s);
        }
        self.guilds.insert(raw.id, g);
        raw.id
    }

    pub fn set_timeout(&mut self, guild: Id, user: Id, until: Option<String>) -> Change {
        match self.guilds.get_mut(&guild).and_then(|g| g.voice.get_mut(&user)) {
            Some(p) => {
                p.timeout_until = until;
                Change::Voice(guild)
            }
            None => Change::None,
        }
    }

    /// Drops every server not in `keep` (sent when a new session starts).
    pub fn retain(&mut self, keep: &HashSet<Id>) -> Vec<Id> {
        let gone: Vec<Id> = self.guilds.keys().filter(|g| !keep.contains(g)).copied().collect();
        self.guilds.retain(|g, _| keep.contains(g));
        gone
    }

    pub fn guild_ids(&self) -> Vec<Id> {
        self.guilds.keys().copied().collect()
    }

    /// Where the bot itself is in voice, across all servers.
    pub fn bot_channels(&self) -> Vec<(Id, Id)> {
        self.guilds.iter().filter_map(|(id, g)| Some((*id, g.voice.get(&self.me)?.channel))).collect()
    }

    pub fn bot_channel(&self, guild: Id) -> Option<Id> {
        Some(self.guilds.get(&guild)?.voice.get(&self.me)?.channel)
    }

    pub fn person_channel(&self, guild: Id, user: Id) -> Option<Id> {
        Some(self.guilds.get(&guild)?.voice.get(&user)?.channel)
    }

    /// People in a channel, not counting bots.
    pub fn humans(&self, guild: Id, channel: Id) -> usize {
        let people = self.guilds.get(&guild).map(|g| g.voice.values());
        people.into_iter().flatten().filter(|p| p.channel == channel && !p.bot).count()
    }

    /// Permissions the bot lacks in a channel; None if it doesn't know the channel.
    pub fn missing_in(&self, guild: Id, channel: Id) -> Option<Vec<&'static str>> {
        let g = self.guilds.get(&guild)?;
        Some(perm::missing(g.permissions_in(guild, self.me, g.channels.get(&channel)?)))
    }

    pub fn channel_name(&self, channel: Id) -> Option<&str> {
        self.guilds.values().find_map(|g| g.channels.get(&channel)).map(|c| c.name.as_str())
    }

    pub fn role_name(&self, role: Id) -> Option<&str> {
        self.guilds.values().find_map(|g| g.roles.get(&role)).map(|r| r.name.as_str())
    }

    pub fn guild_view(&self, id: Id) -> Option<GuildView> {
        let g = self.guilds.get(&id)?;
        let visible = |c: &&Channel| c.is_voice() || c.is_text();
        let mut channels: Vec<&Channel> = g.channels.values().filter(visible).collect();
        let parent = |c: &Channel| c.parent_id.and_then(|p| g.channels.get(&p)).filter(|p| p.kind == CATEGORY);
        // Discord's order: loose channels, then categories; text above voice in each
        channels.sort_by_key(|c| (parent(c).map(|p| (p.position, p.id)), c.is_voice(), c.position, c.id));
        let channels = channels
            .into_iter()
            .map(|c| ChannelView {
                id: c.id,
                name: c.name.clone(),
                category: parent(c).map(|p| p.name.clone()),
                voice: c.is_voice(),
                stage: c.kind == STAGE,
                user_limit: c.user_limit.unwrap_or(0),
                missing: perm::missing(g.permissions_in(id, self.me, c)),
            })
            .collect();
        Some(GuildView {
            id,
            name: g.name.clone(),
            icon: g.icon.as_ref().map(|h| format!("https://cdn.discordapp.com/icons/{id}/{h}.webp?size=64")),
            missing: perm::missing(g.base_permissions(id, self.me)),
            channels,
        })
    }

    pub fn voice_view(&self, id: Id) -> Option<VoiceView> {
        let g = self.guilds.get(&id)?;
        let mut people: Vec<Person> = g.voice.values().cloned().collect();
        people.sort_by_cached_key(|p| (p.name.to_lowercase(), p.id));
        Some(VoiceView { guild: id, people, bot_channel: self.bot_channel(id) })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub fn id(n: u64) -> Id {
        n.to_string().parse().unwrap()
    }

    fn voice(user: &str, channel: Option<&str>) -> Value {
        json!({ "guild_id": "1", "channel_id": channel, "user_id": user, "session_id": "s", "deaf": false, "mute": false,
                "self_deaf": false, "self_mute": true, "self_video": false, "suppress": false })
    }

    /// Server 1: bot is user 9 with role 5. Ann (7) is in Lounge (20).
    pub fn sample() -> Cache {
        let mut c = Cache::new(id(9));
        let change = c
            .apply(
                "GUILD_CREATE",
                &json!({
                    "id": "1", "name": "Home", "icon": null, "owner_id": "7",
                    "roles": [
                        { "id": "1", "name": "@everyone", "permissions": (perm::VIEW | perm::CONNECT).to_string() },
                        { "id": "5", "name": "Axion", "permissions": (perm::MOVE | perm::SEND).to_string() }
                    ],
                    "channels": [
                        { "id": "20", "type": 2, "name": "Lounge", "position": 0, "parent_id": "30" },
                        { "id": "10", "type": 0, "name": "general", "position": 3, "parent_id": "30",
                          "permission_overwrites": [
                            { "id": "1", "type": 0, "allow": "0", "deny": perm::VIEW.to_string() },
                            { "id": "5", "type": 0, "allow": perm::VIEW.to_string(), "deny": perm::SEND.to_string() },
                            { "id": "9", "type": 1, "allow": perm::ATTACH.to_string(), "deny": "0" }
                          ] },
                        { "id": "11", "type": 0, "name": "rules", "position": 9 },
                        { "id": "30", "type": 4, "name": "Main", "position": 0 }
                    ],
                    "members": [
                        { "user": { "id": "9", "username": "axion", "bot": true }, "roles": ["5"] },
                        { "user": { "id": "7", "username": "ann", "global_name": "Ann" }, "roles": [], "nick": null }
                    ],
                    "voice_states": [voice("7", Some("20"))]
                }),
            )
            .unwrap();
        assert_eq!(change, Change::Guild(id(1)));
        c
    }

    #[test]
    fn guild_view_follows_discord_order() {
        let v = sample().guild_view(id(1)).unwrap();
        let names: Vec<_> = v.channels.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["rules", "general", "Lounge"]);
        assert_eq!(v.channels[1].category.as_deref(), Some("Main"));
        assert!(v.missing.contains(&"Speak") && !v.missing.contains(&"Move Members"));
    }

    #[test]
    fn overwrites_apply_in_order() {
        let missing = sample().missing_in(id(1), id(10)).unwrap();
        assert!(!missing.contains(&"View Channels"), "role allow beats @everyone deny");
        assert!(missing.contains(&"Send Messages"), "role deny removes a server permission");
        assert!(!missing.contains(&"Attach Files"), "member overwrite applies last");
    }

    #[test]
    fn owner_and_administrator_have_everything() {
        let mut c = sample();
        let admin = json!({ "guild_id": "1", "role": { "id": "5", "name": "Axion", "permissions": "8" } });
        c.apply("GUILD_ROLE_UPDATE", &admin).unwrap();
        assert!(c.missing_in(id(1), id(10)).unwrap().is_empty());
    }

    #[test]
    fn voice_follows_joins_moves_and_leaves() {
        let mut c = sample();
        assert_eq!(c.humans(id(1), id(20)), 1);
        assert_eq!(c.voice_view(id(1)).unwrap().people[0].name, "Ann");
        // a state without `member` keeps the known name
        assert_eq!(c.apply("VOICE_STATE_UPDATE", &voice("7", Some("21"))).unwrap(), Change::Voice(id(1)));
        assert_eq!(c.person_channel(id(1), id(7)), Some(id(21)));
        c.apply("VOICE_STATE_UPDATE", &voice("7", None)).unwrap();
        assert!(c.voice_view(id(1)).unwrap().people.is_empty());
    }

    #[test]
    fn bots_do_not_count_as_people() {
        let mut c = sample();
        let mut s = voice("9", Some("20"));
        s["member"] = json!({ "user": { "id": "9", "username": "axion", "bot": true }, "roles": [] });
        c.apply("VOICE_STATE_UPDATE", &s).unwrap();
        assert_eq!(c.bot_channels(), [(id(1), id(20))]);
        assert_eq!(c.humans(id(1), id(20)), 1);
    }

    #[test]
    fn unknown_guild_and_outage_are_ignored() {
        let mut c = sample();
        let outage = json!({ "id": "2", "unavailable": true });
        assert_eq!(c.apply("GUILD_CREATE", &outage).unwrap(), Change::None);
        let other = json!({ "id": "50", "guild_id": "2", "type": 0, "name": "x" });
        assert_eq!(c.apply("CHANNEL_CREATE", &other).unwrap(), Change::None);
        assert_eq!(c.retain(&HashSet::new()), [id(1)]);
        assert!(c.guild_view(id(1)).is_none());
    }

    #[test]
    fn invite_never_asks_for_kick_ban_or_admin() {
        assert_eq!(perm::invite() & (1 << 1 | 1 << 2 | perm::ADMINISTRATOR), 0);
    }
}

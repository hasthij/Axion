//! Turning Discord messages into something to show, and drafts into something to send.

use crate::{
    cache::{user_face, Cache},
    Id,
};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const MAX_CONTENT: usize = 2000;
const MAX_TITLE: usize = 256;
const MAX_DESCRIPTION: usize = 4096;
const MAX_FOOTER: usize = 2048;
const PREVIEW: usize = 120;

#[derive(Serialize, Clone)]
pub struct MessageView {
    pub id: Id,
    pub channel: Id,
    pub author: String,
    pub avatar: String,
    pub bot: bool,
    /// Sent by Axion's bot, so it can be edited and deleted.
    pub mine: bool,
    /// As typed, for editing.
    pub raw: String,
    /// With mentions and emoji turned into names.
    pub text: String,
    pub time: String,
    pub edited: bool,
    pub reply: Option<Reply>,
    pub files: Vec<File>,
    pub embeds: Vec<EmbedView>,
}

#[derive(Serialize, Clone)]
pub struct Reply {
    pub author: String,
    pub text: String,
}

#[derive(Serialize, Clone)]
pub struct File {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub image: bool,
}

#[derive(Serialize, Clone)]
pub struct EmbedView {
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<u64>,
    pub url: Option<String>,
    pub image: Option<String>,
    pub footer: Option<String>,
}

fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Stands before every symbol of an inserted name, so the window never reads a name as formatting.
/// A private-use character: nothing else gives it a meaning. `markdown.ts` knows it too.
const LITERAL: char = '\u{E000}';

fn literal(name: &str) -> String {
    let mut out = String::with_capacity(name.len() * 2);
    for c in name.chars() {
        if c.is_ascii_punctuation() {
            out.push(LITERAL);
        }
        out.push(c);
    }
    out
}

/// Replaces `<@1>`, `<@&1>`, `<#1>` and `<:name:1>` with readable names, marked with [`LITERAL`].
fn readable(content: &str, mentions: &Value, cache: &Cache) -> String {
    let user = |id: Id| {
        let mut people = mentions.as_array().into_iter().flatten().filter_map(user_face);
        people.find(|(u, ..)| *u == id).map(|(_, name, ..)| name)
    };
    let name = |tag: &str| -> Option<String> {
        if let Some(role) = tag.strip_prefix("@&") {
            return Some(format!("@{}", cache.role_name(role.parse().ok()?)?));
        }
        if let Some(u) = tag.strip_prefix("@!").or(tag.strip_prefix('@')) {
            return Some(format!("@{}", user(u.parse().ok()?)?));
        }
        if let Some(c) = tag.strip_prefix('#') {
            return Some(format!("#{}", cache.channel_name(c.parse().ok()?)?));
        }
        let (emoji, id) = tag.strip_prefix("a:").or(tag.strip_prefix(':'))?.split_once(':')?;
        id.parse::<Id>().ok().map(|_| format!(":{emoji}:"))
    };
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        match rest.find('>').and_then(|end| Some((end, name(&rest[1..end])?))) {
            Some((end, n)) => {
                out.push_str(&literal(&n));
                rest = &rest[end + 1..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// None for anything that isn't a complete message.
pub fn view(m: &Value, me: Id, cache: &Cache) -> Option<MessageView> {
    let (author_id, author, avatar, bot) = user_face(&m["author"])?;
    let raw = m["content"].as_str()?.to_owned();
    let reply = user_face(&m["referenced_message"]["author"]).map(|(_, author, ..)| {
        let r = &m["referenced_message"];
        let t = readable(r["content"].as_str().unwrap_or_default(), &r["mentions"], cache);
        Reply { author, text: t.chars().filter(|c| *c != LITERAL).take(PREVIEW).collect() }
    });
    let files = m["attachments"].as_array().into_iter().flatten().filter_map(|a| {
        Some(File {
            name: text(&a["filename"])?,
            url: text(&a["url"])?,
            size: a["size"].as_u64().unwrap_or(0),
            image: a["content_type"].as_str().is_some_and(|t| t.starts_with("image/")),
        })
    });
    let embeds = m["embeds"].as_array().into_iter().flatten().map(|e| EmbedView {
        title: text(&e["title"]),
        description: text(&e["description"]).map(|d| readable(&d, &m["mentions"], cache)),
        color: e["color"].as_u64(),
        url: text(&e["url"]),
        // proxied by Discord, so opening a chat never contacts a stranger's server
        image: text(&e["image"]["proxy_url"]).or(text(&e["thumbnail"]["proxy_url"])),
        footer: text(&e["footer"]["text"]),
    });
    Some(MessageView {
        id: Id::deserialize(&m["id"]).ok()?,
        channel: Id::deserialize(&m["channel_id"]).ok()?,
        author,
        avatar,
        bot,
        mine: author_id == me,
        text: readable(&raw, &m["mentions"], cache),
        raw,
        time: text(&m["timestamp"])?,
        edited: m["edited_timestamp"].is_string(),
        reply,
        files: files.collect(),
        embeds: embeds.collect(),
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Draft {
    pub content: String,
    pub embed: Option<Embed>,
    pub reply_to: Option<Id>,
    /// @everyone, @here and role pings stay silent unless this is on.
    pub ping_everyone: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Embed {
    pub title: String,
    pub description: String,
    pub url: String,
    pub image: String,
    pub footer: String,
    pub color: Option<u32>,
}

fn check(what: &str, s: &str, max: usize) -> Result<()> {
    let n = s.chars().count();
    if n > max {
        bail!("{what} is {n} characters; Discord allows {max}.");
    }
    Ok(())
}

fn link(what: &str, s: &str) -> Result<Option<String>> {
    match s.trim() {
        "" => Ok(None),
        s if s.starts_with("https://") || s.starts_with("http://") => Ok(Some(s.into())),
        _ => bail!("{what} must start with https://"),
    }
}

impl Embed {
    fn payload(&self) -> Result<Option<Value>> {
        check("The embed title", &self.title, MAX_TITLE)?;
        check("The embed text", &self.description, MAX_DESCRIPTION)?;
        check("The embed footer", &self.footer, MAX_FOOTER)?;
        let image = link("The image link", &self.image)?;
        let url = link("The title link", &self.url)?;
        let blank = |s: &str| s.trim().is_empty();
        if blank(&self.title) && blank(&self.description) && blank(&self.footer) && image.is_none() {
            return Ok(None);
        }
        Ok(Some(json!({
            "title": self.title,
            "description": self.description,
            "url": url,
            "color": self.color.map(|c| c & 0xFF_FFFF),
            "image": image.map(|url| json!({ "url": url })),
            "footer": (!blank(&self.footer)).then(|| json!({ "text": self.footer })),
        })))
    }
}

impl Draft {
    /// Checks the draft and builds what Discord expects.
    pub fn payload(&self, has_files: bool) -> Result<Value> {
        check("The message", &self.content, MAX_CONTENT)?;
        let embed = self.embed.as_ref().map(Embed::payload).transpose()?.flatten();
        if self.content.trim().is_empty() && embed.is_none() && !has_files {
            bail!("Write something, or add an embed or a file.");
        }
        let parse: &[&str] = if self.ping_everyone { &["users", "roles", "everyone"] } else { &["users"] };
        let mut p = json!({
            "content": self.content,
            "embeds": embed.into_iter().collect::<Vec<_>>(),
            "allowed_mentions": { "parse": parse },
        });
        if let Some(id) = self.reply_to {
            p["message_reference"] = json!({ "message_id": id, "fail_if_not_exists": false });
        }
        Ok(p)
    }
}

/// The automatic "please reconnect" message. It can only ping the one person.
pub fn reconnect_ping(user: Id, template: &str) -> Result<Value> {
    let tag = format!("<@{user}>");
    let t = template.trim();
    let content = if t.contains("{user}") { t.replace("{user}", &tag) } else { format!("{tag} {t}") };
    check("The message", &content, MAX_CONTENT)?;
    Ok(json!({ "content": content, "allowed_mentions": { "users": [user] } }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::tests::{id, sample};

    #[test]
    fn symbols_in_names_are_marked() {
        assert_eq!(literal("[a](https://b.c)"), "~[a~]~(https~:~/~/b~.c~)".replace('~', &LITERAL.to_string()));
        assert_eq!(literal("Zoë 猫"), "Zoë 猫");
    }

    #[test]
    fn mentions_become_names() {
        let mentions = json!([{ "id": "7", "username": "ann", "global_name": "Ann" }]);
        let show = |s: &str| readable(s, &mentions, &sample()).replace(LITERAL, "");
        assert_eq!(show("hi <@7> and <@!7>, see <#11>"), "hi @Ann and @Ann, see #rules");
        assert_eq!(show("<@&5> <:wave:123> <a:spin:4>"), "@Axion :wave: :spin:");
        // unknown or unfinished tags stay as typed
        assert_eq!(show("<@99> 1 < 2 > 0 <b> é<"), "<@99> 1 < 2 > 0 <b> é<");
    }

    #[test]
    fn view_marks_own_messages_and_replies() {
        let m = json!({
            "id": "100", "channel_id": "10", "content": "yo", "timestamp": "2026-01-01T00:00:00+00:00",
            "edited_timestamp": null, "author": { "id": "9", "username": "axion", "bot": true }, "mentions": [],
            "attachments": [{ "filename": "a.png", "url": "https://cdn.discordapp.com/a.png", "size": 3, "content_type": "image/png" }],
            "embeds": [{ "title": "T", "image": { "url": "https://evil.example/x.png" } }],
            "referenced_message": { "content": "first", "author": { "id": "7", "username": "ann" }, "mentions": [] }
        });
        let v = view(&m, id(9), &sample()).unwrap();
        assert!(v.mine && !v.edited && v.files[0].image);
        assert_eq!(v.reply.unwrap().text, "first");
        assert_eq!(v.embeds[0].image, None, "only Discord's proxy is ever loaded");
        assert!(view(&json!({ "id": "1" }), id(9), &sample()).is_none());
    }

    #[test]
    fn everyone_is_silent_unless_asked() {
        let d = |ping_everyone| Draft { content: "@everyone".into(), ping_everyone, ..Default::default() };
        assert_eq!(d(false).payload(false).unwrap()["allowed_mentions"], json!({ "parse": ["users"] }));
        assert_eq!(d(true).payload(false).unwrap()["allowed_mentions"]["parse"][2], "everyone");
    }

    #[test]
    fn drafts_are_checked() {
        assert!(Draft::default().payload(false).is_err());
        assert!(Draft::default().payload(true).is_ok());
        assert!(Draft { content: "é".repeat(2000), ..Default::default() }.payload(false).is_ok());
        assert!(Draft { content: "é".repeat(2001), ..Default::default() }.payload(false).is_err());
        let bad = Embed { title: "x".into(), image: "javascript:1".into(), ..Default::default() };
        assert!(Draft { embed: Some(bad), ..Default::default() }.payload(false).is_err());
        let blank = Draft { embed: Some(Embed::default()), ..Default::default() };
        assert!(blank.payload(false).is_err());
    }

    #[test]
    fn reconnect_ping_only_pings_that_person() {
        let p = reconnect_ping(id(7), "{user} come back @everyone").unwrap();
        assert_eq!(p["content"], "<@7> come back @everyone");
        assert_eq!(p["allowed_mentions"], json!({ "users": ["7"] }));
        assert_eq!(reconnect_ping(id(7), "please rejoin").unwrap()["content"], "<@7> please rejoin");
    }
}

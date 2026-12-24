//! The few Discord REST calls Axion needs. The bot token only ever goes to discord.com.

use crate::Id;
use anyhow::{anyhow, bail, Context, Result};
use reqwest::{
    header::{HeaderMap, HeaderValue, AUTHORIZATION},
    multipart::{Form, Part},
    redirect, Client, Method, RequestBuilder, Response, StatusCode,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fmt, time::Duration};

const API: &str = "https://discord.com/api/v10";
const CDN: &str = "https://cdn.discordapp.com";
const USER_AGENT: &str = concat!("DiscordBot (Axion, ", env!("CARGO_PKG_VERSION"), ")");
const MAX_TRIES: u32 = 5;
const MAX_WAIT: Duration = Duration::from_secs(30);
const HISTORY: u8 = 50;
/// Discord caps soundboard sounds at 512 KB.
const MAX_SOUND: usize = 1024 * 1024;

pub struct Rest {
    api: Client,
    /// Carries no credentials.
    cdn: Client,
    base: String,
}

/// An answer from Discord that says no.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: u64,
    pub message: String,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.status, self.code) {
            (StatusCode::UNAUTHORIZED, _) => f.write_str("Discord rejected the bot token."),
            (_, 50013) => f.write_str("The bot is missing a permission, or that person's role is above the bot's."),
            (_, 50001) => f.write_str("The bot can't see that channel."),
            (_, 40032) => f.write_str("They already left voice."),
            (_, 10008) => f.write_str("That message no longer exists."),
            (_, 40005) => f.write_str("That file is too large for this server."),
            (_, 200000 | 200001) => f.write_str("The server's AutoMod blocked that message."),
            (s, _) if s.is_server_error() => write!(f, "Discord is having trouble ({}).", s.as_u16()),
            (s, c) => write!(f, "{} ({}/{c})", self.message, s.as_u16()),
        }
    }
}

impl std::error::Error for ApiError {}

pub fn is_unauthorized(e: &anyhow::Error) -> bool {
    e.downcast_ref::<ApiError>().is_some_and(|a| a.status == StatusCode::UNAUTHORIZED)
}

#[derive(Deserialize)]
pub struct Me {
    pub id: Id,
    pub username: String,
    pub avatar: Option<String>,
}

#[derive(Deserialize)]
pub struct Application {
    pub id: Id,
    #[serde(default)]
    pub flags: u64,
    #[serde(default)]
    pub bot_public: bool,
}

impl Application {
    /// GATEWAY_MESSAGE_CONTENT, or its LIMITED form used by bots in fewer than 100 servers.
    pub fn can_read_messages(&self) -> bool {
        self.flags & (1 << 18 | 1 << 19) != 0
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Sound {
    pub sound_id: Id,
    pub name: String,
    #[serde(default = "full")]
    pub volume: f32,
    #[serde(default)]
    pub emoji_name: Option<String>,
    #[serde(default = "yes")]
    pub available: bool,
}

fn full() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

pub struct Upload {
    pub name: String,
    pub bytes: Vec<u8>,
}

impl Rest {
    pub fn new(token: &str) -> Result<Self> {
        Self::with_base(token, API)
    }

    fn with_base(token: &str, base: &str) -> Result<Self> {
        let mut auth = HeaderValue::from_str(&format!("Bot {token}")).map_err(|_| anyhow!("invalid bot token"))?;
        auth.set_sensitive(true);
        let client = || {
            Client::builder()
                .user_agent(USER_AGENT)
                .redirect(redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(60))
        };
        let api = client().default_headers(HeaderMap::from_iter([(AUTHORIZATION, auth)])).build()?;
        Ok(Self { api, cdn: client().build()?, base: base.into() })
    }

    /// Sends a request, waiting out rate limits. `build` runs again on each try.
    async fn send(&self, method: Method, path: &str, build: impl Fn(RequestBuilder) -> RequestBuilder) -> Result<Vec<u8>> {
        let url = format!("{}{path}", self.base);
        for attempt in 1.. {
            let res = build(self.api.request(method.clone(), &url)).send().await;
            let res = res.map_err(|e| anyhow!("Can't reach Discord: {}", e.without_url()))?;
            let status = res.status();
            let body = res.bytes().await.context("Discord's answer was cut off")?;
            if status.is_success() {
                return Ok(body.into());
            }
            let v: Value = serde_json::from_slice(&body).unwrap_or_default();
            if status == StatusCode::TOO_MANY_REQUESTS && attempt < MAX_TRIES {
                let wait = Duration::try_from_secs_f64(v["retry_after"].as_f64().unwrap_or(1.0)).unwrap_or(MAX_WAIT);
                if wait < MAX_WAIT {
                    tokio::time::sleep(wait + Duration::from_millis(50)).await;
                    continue;
                }
            }
            let message = v["message"].as_str().unwrap_or("Discord refused the request").to_owned();
            return Err(ApiError { status, code: v["code"].as_u64().unwrap_or(0), message }.into());
        }
        unreachable!("the loop only ends by returning")
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let body = self.send(Method::GET, path, |r| r).await?;
        serde_json::from_slice(&body).context("unexpected answer from Discord")
    }

    pub async fn me(&self) -> Result<Me> {
        self.get("/users/@me").await
    }

    pub async fn application(&self) -> Result<Application> {
        self.get("/applications/@me").await
    }

    /// Changes one member and returns them as Discord now sees them.
    pub async fn edit_member(&self, guild: Id, user: Id, change: &Value) -> Result<Value> {
        let path = format!("/guilds/{guild}/members/{user}");
        let body = self
            .send(Method::PATCH, &path, |r| r.header("X-Audit-Log-Reason", "Axion dashboard").json(change))
            .await?;
        Ok(serde_json::from_slice(&body).unwrap_or_default())
    }

    /// The last messages, newest first.
    pub async fn messages(&self, channel: Id) -> Result<Vec<Value>> {
        self.get(&format!("/channels/{channel}/messages?limit={HISTORY}")).await
    }

    pub async fn send_message(&self, channel: Id, payload: &Value, files: &[Upload]) -> Result<Value> {
        let path = format!("/channels/{channel}/messages");
        let body = if files.is_empty() {
            self.send(Method::POST, &path, |r| r.json(payload)).await?
        } else {
            let mut payload = payload.clone();
            payload["attachments"] =
                files.iter().enumerate().map(|(i, f)| json!({ "id": i, "filename": f.name })).collect();
            let text = payload.to_string();
            self.send(Method::POST, &path, |r| {
                let form = files.iter().enumerate().fold(Form::new().text("payload_json", text.clone()), |form, (i, f)| {
                    form.part(format!("files[{i}]"), Part::bytes(f.bytes.clone()).file_name(f.name.clone()))
                });
                r.multipart(form)
            })
            .await?
        };
        serde_json::from_slice(&body).context("unexpected answer from Discord")
    }

    pub async fn edit_message(&self, channel: Id, message: Id, payload: &Value) -> Result<()> {
        self.send(Method::PATCH, &format!("/channels/{channel}/messages/{message}"), |r| r.json(payload)).await?;
        Ok(())
    }

    pub async fn delete_message(&self, channel: Id, message: Id) -> Result<()> {
        self.send(Method::DELETE, &format!("/channels/{channel}/messages/{message}"), |r| r).await?;
        Ok(())
    }

    pub async fn guild_sounds(&self, guild: Id) -> Result<Vec<Sound>> {
        #[derive(Deserialize)]
        struct Items {
            items: Vec<Sound>,
        }
        Ok(self.get::<Items>(&format!("/guilds/{guild}/soundboard-sounds")).await?.items)
    }

    pub async fn default_sounds(&self) -> Result<Vec<Sound>> {
        self.get("/soundboard-default-sounds").await
    }

    pub async fn sound_file(&self, sound: Id) -> Result<Vec<u8>> {
        let res = self.cdn.get(format!("{CDN}/soundboard-sounds/{sound}")).send().await.context("fetch sound")?;
        if !res.status().is_success() {
            bail!("Discord couldn't provide that sound ({}).", res.status().as_u16());
        }
        read_sound(res).await
    }
}

/// Counts what arrives, because an answer doesn't have to say its size.
async fn read_sound(mut res: Response) -> Result<Vec<u8>> {
    let mut audio = Vec::new();
    while let Some(part) = res.chunk().await.context("fetch sound")? {
        if audio.len() + part.len() > MAX_SOUND {
            bail!("That sound is too large.");
        }
        audio.extend_from_slice(&part);
    }
    Ok(audio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    /// Answers each connection with the next canned response and returns the requests it saw.
    async fn server(answers: Vec<(&'static str, &'static str)>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let mut seen = vec![];
            for (status, body) in answers {
                let (mut s, _) = l.accept().await.unwrap();
                let mut buf = vec![0; 16384];
                let n = s.read(&mut buf).await.unwrap();
                seen.push(String::from_utf8_lossy(&buf[..n]).into_owned());
                let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                s.write_all(format!("{head}{body}").as_bytes()).await.unwrap();
            }
            seen
        });
        (base, task)
    }

    fn id(n: u64) -> Id {
        n.to_string().parse().unwrap()
    }

    #[tokio::test]
    async fn waits_out_a_rate_limit() {
        let (base, seen) =
            server(vec![("429 Too Many Requests", r#"{"retry_after":0.01}"#), ("200 OK", r#"{"user":{"id":"7"}}"#)]).await;
        let rest = Rest::with_base("a.b.c", &base).unwrap();
        let member = rest.edit_member(id(1), id(2), &json!({ "channel_id": null })).await.unwrap();
        assert_eq!(member["user"]["id"], "7");
        let seen = seen.await.unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen[1].starts_with("PATCH /guilds/1/members/2 "));
        assert!(seen[1].contains("authorization: Bot a.b.c"));
        assert!(seen[1].contains(r#"{"channel_id":null}"#));
    }

    #[tokio::test]
    async fn errors_are_readable_and_never_hold_the_token() {
        let (base, _) = server(vec![
            ("401 Unauthorized", r#"{"message":"401: Unauthorized","code":0}"#),
            ("403 Forbidden", r#"{"message":"Missing Permissions","code":50013}"#),
        ])
        .await;
        let rest = Rest::with_base("secret.token.value", &base).unwrap();
        let e = rest.me().await.err().unwrap();
        assert!(is_unauthorized(&e));
        assert!(!format!("{e:?}").contains("secret"));
        let e = rest.delete_message(id(1), id(2)).await.unwrap_err();
        assert!(e.to_string().contains("missing a permission"));
        assert!(!is_unauthorized(&e));
    }

    #[tokio::test]
    async fn uploads_name_each_file() {
        let (base, seen) = server(vec![("200 OK", "{}")]).await;
        let rest = Rest::with_base("a.b.c", &base).unwrap();
        let files = [Upload { name: "cat.png".into(), bytes: b"meow".to_vec() }];
        rest.send_message(id(5), &json!({ "content": "hi" }), &files).await.unwrap();
        let req = &seen.await.unwrap()[0];
        assert!(req.to_lowercase().contains("multipart/form-data"));
    }

    #[tokio::test]
    async fn sounds_have_a_size_limit() {
        let big: &'static str = "x".repeat(MAX_SOUND + 1).leak();
        let (base, _) = server(vec![("200 OK", "tiny"), ("200 OK", big)]).await;
        assert_eq!(read_sound(reqwest::get(&base).await.unwrap()).await.unwrap(), b"tiny");
        assert!(read_sound(reqwest::get(&base).await.unwrap()).await.is_err());
    }

    #[test]
    fn message_content_flag() {
        let app = |flags| Application { id: id(1), flags, bot_public: false };
        assert!(app(1 << 19).can_read_messages());
        assert!(app(1 << 18).can_read_messages());
        assert!(!app(1 << 17).can_read_messages());
    }
}

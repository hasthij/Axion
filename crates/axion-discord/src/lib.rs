//! Shared connect + login flow used by the CLI and the desktop app.
//! pipe -> HANDSHAKE -> (stored | refreshed | fresh AUTHORIZE) token -> AUTHENTICATE.

pub mod mixer;
pub mod presets;

use anyhow::{Context, Result};
use axion_auth::{self as auth, Config, Tokens};
use axion_rpc::{Rpc, RpcError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Status {
    Connecting,
    Handshaking { slot: u8 },
    Authorizing,
    Authenticating,
    Ready,
}

/// Which Discord desktop build an IPC slot belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Build {
    Stable,
    Ptb,
    Canary,
    /// Vesktop (Vencord's desktop client). Speaks the same RPC as stable, so only the process differs.
    Vesktop,
}

impl Build {
    /// Process image name, used to capture only this build's audio.
    pub fn exe(self) -> &'static str {
        match self {
            Build::Stable => "Discord.exe",
            Build::Ptb => "DiscordPTB.exe",
            Build::Canary => "DiscordCanary.exe",
            Build::Vesktop => "vesktop.exe",
        }
    }

    /// Detect from the READY payload: `config.api_endpoint` is `//canary.discord.com/api` etc.
    fn from_ready(ready: &Value) -> Self {
        let ep = ready["config"]["api_endpoint"].as_str().unwrap_or("");
        if ep.contains("canary.") {
            Build::Canary
        } else if ep.contains("ptb.") {
            Build::Ptb
        } else {
            Build::Stable
        }
    }

    /// Vesktop's READY looks exactly like stable's. If no stable client is running but Vesktop is,
    /// the pipe can only be Vesktop's.
    fn resolve(self, running: impl Fn(&str) -> bool) -> Self {
        if self == Build::Stable && !running(Build::Stable.exe()) && running(Build::Vesktop.exe()) {
            Build::Vesktop
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub name: String,
    pub avatar_url: Option<String>,
}

impl User {
    fn from_json(v: &Value) -> Option<Self> {
        let id = v["id"].as_str()?.to_string();
        let username = v["username"].as_str()?.to_string();
        let name = v["global_name"].as_str().unwrap_or(&username).to_string();
        let avatar_url = v["avatar"]
            .as_str()
            .map(|h| format!("https://cdn.discordapp.com/avatars/{id}/{h}.png?size=128"));
        Some(Self { id, username, name, avatar_url })
    }
}

pub struct Session {
    pub rpc: Rpc,
    pub user: User,
    pub slot: u8,
    pub build: Build,
}

/// Stored token if usable, else refresh, else (or if `force`) ask the user inside Discord.
async fn obtain(rpc: &mut Rpc, cfg: &Config, force: bool, status: &(impl Fn(Status) + Send + Sync)) -> Result<Tokens> {
    if !force {
        if let Some(t) = auth::load() {
            if !t.expiring() {
                return Ok(t);
            }
            if let Ok(n) = auth::refresh(cfg, &t).await {
                auth::save(&n)?;
                return Ok(n);
            }
        }
    }
    status(Status::Authorizing);
    let data = rpc
        .request(
            "AUTHORIZE",
            json!({ "client_id": cfg.client_id, "scopes": auth::SCOPES }),
            Duration::from_secs(120),
        )
        .await
        .context("authorization was denied or timed out")?;
    let code = data["code"].as_str().context("no code in AUTHORIZE reply")?;
    let t = auth::exchange_code(cfg, code).await?;
    auth::save(&t)?;
    Ok(t)
}

async fn authenticate(rpc: &mut Rpc, t: &Tokens) -> Result<Value, RpcError> {
    rpc.request("AUTHENTICATE", json!({ "access_token": t.access_token }), Duration::from_secs(10)).await
}

/// `want`: only accept this build (None = first Discord found).
pub async fn login(cfg: &Config, want: Option<Build>, status: impl Fn(Status) + Send + Sync) -> Result<Session> {
    status(Status::Connecting);
    // A slot can open yet never answer (stale pipe, other Discord build): try the next one.
    let mut found = None;
    let mut last = match want {
        Some(w) => format!("Discord {w:?} is not running"),
        None => String::from("Discord Desktop is not running"),
    };
    for n in axion_ipc::SLOTS {
        // os error 231 = pipe busy: Discord is mid-accept (just after a disconnect); wait and retry.
        let mut tries = 0;
        let conn = loop {
            match axion_ipc::connect_slot(n) {
                Ok(c) => break Some(c),
                Err(e) if e.raw_os_error() == Some(231) && tries < 40 => {
                    tries += 1;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(e) => {
                    if n == 0 { last = format!("slot 0 pipe: {e}") }
                    break None;
                }
            }
        };
        let Some(conn) = conn else { continue };
        status(Status::Handshaking { slot: n });
        let mut rpc = Rpc::new(conn);
        match rpc.handshake(&cfg.client_id).await {
            Ok(ready) => {
                let running = |exe: &str| axion_audio::discord_pid(exe).is_some();
                let mut build = Build::from_ready(&ready).resolve(running);
                // Both running: the two look identical on the pipe, so trust an explicit Vesktop pick.
                if want == Some(Build::Vesktop) && build == Build::Stable && running(Build::Vesktop.exe()) {
                    build = Build::Vesktop;
                }
                if want.is_some_and(|w| w != build) {
                    last = format!("slot {n} is Discord {build:?}, wanted {:?}", want.unwrap());
                    continue;
                }
                found = Some((n, rpc, build));
                break;
            }
            Err(e) => last = format!("slot {n}: {e}"),
        }
    }
    let (slot, mut rpc, build) = found.with_context(|| format!("handshake failed (check CLIENT_ID): {last}"))?;

    let mut tokens = obtain(&mut rpc, cfg, false, &status).await?;
    status(Status::Authenticating);
    let data = match authenticate(&mut rpc, &tokens).await {
        Ok(d) => d,
        Err(RpcError::Discord { .. }) => {
            // Stored token revoked/invalid: start over with a fresh authorization.
            auth::clear().context("removing the old Discord sign-in")?;
            tokens = obtain(&mut rpc, cfg, true, &status).await?;
            status(Status::Authenticating);
            authenticate(&mut rpc, &tokens).await?
        }
        Err(e) => return Err(e.into()),
    };
    let user = User::from_json(&data["user"]).context("no user in AUTHENTICATE reply")?;
    status(Status::Ready);
    Ok(Session { rpc, user, slot, build })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(ep: &str) -> Value {
        json!({ "config": { "api_endpoint": ep } })
    }

    #[test]
    fn build_detected_from_api_endpoint() {
        assert_eq!(Build::from_ready(&ready("//canary.discord.com/api")), Build::Canary);
        assert_eq!(Build::from_ready(&ready("//ptb.discord.com/api")), Build::Ptb);
        assert_eq!(Build::from_ready(&ready("//discord.com/api")), Build::Stable);
        assert_eq!(Build::from_ready(&Value::Null), Build::Stable);
    }

    #[test]
    fn stable_pipe_is_vesktop_when_only_vesktop_runs() {
        let only = |name: &'static str| move |exe: &str| exe == name;
        assert_eq!(Build::Stable.resolve(only("vesktop.exe")), Build::Vesktop);
        assert_eq!(Build::Stable.resolve(only("Discord.exe")), Build::Stable);
        assert_eq!(Build::Stable.resolve(|_| true), Build::Stable);
        assert_eq!(Build::Stable.resolve(|_| false), Build::Stable);
        assert_eq!(Build::Canary.resolve(only("vesktop.exe")), Build::Canary);
    }

    #[test]
    fn build_exe_names() {
        assert_eq!(Build::Vesktop.exe(), "vesktop.exe");
        assert_eq!(Build::Canary.exe(), "DiscordCanary.exe");
        assert_eq!(Build::Ptb.exe(), "DiscordPTB.exe");
        assert_eq!(Build::Stable.exe(), "Discord.exe");
    }
}

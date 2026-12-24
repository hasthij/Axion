//! OAuth2 code exchange/refresh against Discord, plus storage of every key Axion uses in
//! Windows Credential Manager (encrypted by Windows for this user account).
//! Each install holds its owner's own Discord app and bot. Nothing is bundled or shared.
//! Never log token or secret values.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

const TOKEN_URL: &str = "https://discord.com/api/oauth2/token";
/// Refresh this many seconds before real expiry.
const SKEW: u64 = 300;

/// Must be listed under OAuth2 > Redirects in the user's Discord application.
pub const REDIRECT_URI: &str = "http://localhost:47831";

const SERVICE: &str = "axion";
const APP_ENTRY: &str = "discord-app";
const BOT_ENTRY: &str = "discord-bot";
const OAUTH_ENTRY: &str = "discord-oauth";

pub const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];

#[derive(Clone)]
pub struct Config {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let get = |k: &str| std::env::var(k).with_context(|| format!("{k} not set (.env)"));
        Ok(Self {
            client_id: get("CLIENT_ID")?,
            client_secret: get("CLIENT_SECRET")?,
            redirect_uri: get("REDIRECT_URI")?,
        })
    }

    /// Checks the shape of pasted keys. Discord itself decides whether they are valid.
    pub fn new(client_id: &str, client_secret: &str) -> Result<Self> {
        let (id, secret) = (client_id.trim(), client_secret.trim());
        if !(15..=21).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_digit()) {
            bail!("The Client ID should be a number of 17 to 20 digits.");
        }
        if !(20..=64).contains(&secret.len()) || !secret.bytes().all(is_key_byte) {
            bail!("That doesn't look like a Client Secret. Copy it again from the OAuth2 page.");
        }
        Ok(Self { client_id: id.into(), client_secret: secret.into(), redirect_uri: REDIRECT_URI.into() })
    }

    /// The user's own Discord app, or None until they have entered it.
    pub fn load() -> Result<Option<Self>> {
        let Some(raw) = read(APP_ENTRY)? else { return Ok(None) };
        let a: StoredApp = serde_json::from_str(&raw).context("stored app keys")?;
        Self::new(&a.client_id, &a.client_secret).map(Some)
    }

    /// Stores the keys and forgets any login made with a previous app.
    pub fn save(&self) -> Result<()> {
        clear()?;
        let app = StoredApp { client_id: self.client_id.clone(), client_secret: self.client_secret.clone() };
        write(APP_ENTRY, &serde_json::to_string(&app)?)
    }

    /// Forgets the app keys and the login that depends on them.
    pub fn forget() -> Result<()> {
        clear()?;
        delete(APP_ENTRY)
    }
}

#[derive(Serialize, Deserialize)]
struct StoredApp {
    client_id: String,
    client_secret: String,
}

fn is_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// Trims a pasted bot token and rejects anything that isn't shaped like one.
pub fn clean_bot_token(raw: &str) -> Result<String> {
    let t = raw.trim();
    let t = t.strip_prefix("Bot ").unwrap_or(t).trim();
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() != 3 || t.len() > 200 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(is_key_byte)) {
        bail!("That doesn't look like a bot token. Use Reset Token on the Bot page and copy the new one.");
    }
    Ok(t.into())
}

pub fn load_bot_token() -> Result<Option<String>> {
    read(BOT_ENTRY)
}

pub fn save_bot_token(token: &str) -> Result<()> {
    write(BOT_ENTRY, token)
}

pub fn forget_bot_token() -> Result<()> {
    delete(BOT_ENTRY)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix seconds.
    pub expires_at: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Tokens {
    pub fn expiring(&self) -> bool {
        now() + SKEW >= self.expires_at
    }
}

#[derive(Deserialize)]
struct TokenResp {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

impl From<TokenResp> for Tokens {
    fn from(r: TokenResp) -> Self {
        Tokens { access_token: r.access_token, refresh_token: r.refresh_token, expires_at: now() + r.expires_in }
    }
}

async fn post_token(form: &[(&str, &str)]) -> Result<Tokens> {
    let res = reqwest::Client::new().post(TOKEN_URL).form(form).send().await.context("token request")?;
    let status = res.status();
    if !status.is_success() {
        // Body has Discord's error name (e.g. invalid_grant); it never echoes secrets.
        let body = res.text().await.unwrap_or_default();
        bail!("token endpoint {status}: {body}");
    }
    Ok(res.json::<TokenResp>().await.context("token response")?.into())
}

pub async fn exchange_code(cfg: &Config, code: &str) -> Result<Tokens> {
    post_token(&[
        ("client_id", &cfg.client_id),
        ("client_secret", &cfg.client_secret),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &cfg.redirect_uri),
    ])
    .await
}

pub async fn refresh(cfg: &Config, t: &Tokens) -> Result<Tokens> {
    post_token(&[
        ("client_id", &cfg.client_id),
        ("client_secret", &cfg.client_secret),
        ("grant_type", "refresh_token"),
        ("refresh_token", &t.refresh_token),
    ])
    .await
}

fn entry(name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, name).context("Windows Credential Manager")
}

fn read(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e).context("read from Windows Credential Manager"),
    }
}

fn write(name: &str, value: &str) -> Result<()> {
    entry(name)?.set_password(value).context("save to Windows Credential Manager")
}

fn delete(name: &str) -> Result<()> {
    match entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e).context("delete from Windows Credential Manager"),
    }
}

pub fn load() -> Option<Tokens> {
    serde_json::from_str(&read(OAUTH_ENTRY).ok()??).ok()
}

pub fn save(t: &Tokens) -> Result<()> {
    write(OAUTH_ENTRY, &serde_json::to_string(t)?)
}

pub fn clear() -> Result<()> {
    delete(OAUTH_ENTRY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiring_respects_skew() {
        let t = |exp| Tokens { access_token: "a".into(), refresh_token: "r".into(), expires_at: exp };
        assert!(t(now() + 100).expiring());
        assert!(t(0).expiring());
        assert!(!t(now() + 3600).expiring());
    }

    #[test]
    fn token_resp_parses() {
        let r: TokenResp = serde_json::from_str(
            r#"{"access_token":"a","refresh_token":"r","expires_in":604800,"scope":"rpc","token_type":"Bearer"}"#,
        )
        .unwrap();
        let t: Tokens = r.into();
        assert!(!t.expiring());
    }

    #[test]
    fn app_keys_are_trimmed_and_checked() {
        let c = Config::new(" 123456789012345678 ", "abcdefghijklmnopqrstuvwxyz-_0123\n").unwrap();
        assert_eq!(c.client_id, "123456789012345678");
        assert_eq!(c.client_secret, "abcdefghijklmnopqrstuvwxyz-_0123");
        assert_eq!(c.redirect_uri, REDIRECT_URI);
        assert!(Config::new("not-a-number-1234", "abcdefghijklmnopqrstuvwxyz").is_err());
        assert!(Config::new("123456789012345678", "short").is_err());
        assert!(Config::new("123456789012345678", "has spaces in the middle of it").is_err());
    }

    #[test]
    fn bot_token_is_cleaned_and_checked() {
        assert_eq!(clean_bot_token("  Bot aaa.bbb.c-c_c \n").unwrap(), "aaa.bbb.c-c_c");
        for bad in ["", "abc", "a.b", "a..c", "a.b.c.d", "a.b.c\r\nX: y", "a.b.c d"] {
            assert!(clean_bot_token(bad).is_err(), "{bad:?}");
        }
    }
}

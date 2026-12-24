//! Finds out whether Discord lets a bot watch a Go Live stream.
//! Discord documents no way to do this for bots, so Axion asks and reports the answer.

use crate::{lock, Id};
use anyhow::{Context, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::{sync::Mutex, time::Duration};
use tokio::{sync::mpsc, time};
use twilight_gateway::MessageSender;

const WATCH: u8 = 20;
const STOP_WATCHING: u8 = 19;
const PATIENCE: Duration = Duration::from_secs(8);

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum StreamCheck {
    /// Discord offered a media server for the stream.
    Allowed,
    Refused,
    /// Discord ignored the request.
    Silent,
}

#[derive(Default)]
pub struct Watcher {
    answer: Mutex<Option<mpsc::UnboundedSender<StreamCheck>>>,
}

impl Watcher {
    fn reply(&self, r: StreamCheck) {
        if let Some(tx) = lock(&self.answer).as_ref() {
            // the check may have just timed out
            let _ = tx.send(r);
        }
    }

    pub fn on_event(&self, name: &str, d: &Value) {
        match name {
            "STREAM_SERVER_UPDATE" if d["endpoint"].is_string() => self.reply(StreamCheck::Allowed),
            "STREAM_DELETE" => self.reply(StreamCheck::Refused),
            _ => {}
        }
    }

    pub fn on_close(&self, code: Option<u16>) {
        // 4001 unknown opcode, 4002 decode error, 4003 not authenticated
        if matches!(code, Some(4001..=4003)) {
            self.reply(StreamCheck::Refused);
        }
    }

    pub async fn check(&self, gateway: &MessageSender, guild: Id, channel: Id, user: Id) -> Result<StreamCheck> {
        let (tx, mut rx) = mpsc::unbounded_channel();
        *lock(&self.answer) = Some(tx);
        let key = format!("guild:{guild}:{channel}:{user}");
        let ask = |op: u8| json!({ "op": op, "d": { "stream_key": key } }).to_string();
        gateway.send(ask(WATCH)).context("The bot isn't connected.")?;
        let answer = time::timeout(PATIENCE, rx.recv()).await.ok().flatten().unwrap_or(StreamCheck::Silent);
        *lock(&self.answer) = None;
        if answer == StreamCheck::Allowed {
            gateway.send(ask(STOP_WATCHING)).context("The bot isn't connected.")?;
        }
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_understood() {
        let w = Watcher::default();
        let (tx, mut rx) = mpsc::unbounded_channel();
        *lock(&w.answer) = Some(tx);
        w.on_event("STREAM_CREATE", &json!({ "rtc_server_id": "1" }));
        assert!(rx.try_recv().is_err(), "a stream without a server can't be watched yet");
        w.on_event("STREAM_SERVER_UPDATE", &json!({ "endpoint": "x.discord.media", "token": "t" }));
        assert_eq!(rx.try_recv().unwrap(), StreamCheck::Allowed);
        w.on_close(Some(4001));
        assert_eq!(rx.try_recv().unwrap(), StreamCheck::Refused);
        w.on_close(Some(1000));
        assert!(rx.try_recv().is_err());
    }
}

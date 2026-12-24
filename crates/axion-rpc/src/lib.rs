//! Request/response layer over `axion-ipc`: nonce correlation, PING/PONG, error mapping.
//! Dispatched events are ignored here for now (event stream arrives in P3).

use axion_ipc::{Connection, Frame, IpcError, Op};
use futures::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum RpcError {
    #[error(transparent)]
    Ipc(#[from] IpcError),
    #[error("pipe closed by discord")]
    Closed,
    #[error("timed out")]
    Timeout,
    #[error("discord error {code}: {message}")]
    Discord { code: i64, message: String },
    #[error("bad json: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct Rpc {
    conn: Connection,
    next: u64,
    events: std::collections::VecDeque<Value>,
}

impl Rpc {
    pub fn new(conn: Connection) -> Self {
        Self { conn, next: 0, events: Default::default() }
    }

    /// Next JSON frame; answers PING, fails on CLOSE/EOF.
    async fn read_json(&mut self) -> Result<Value, RpcError> {
        loop {
            let f = self.conn.next().await.ok_or(RpcError::Closed)??;
            match f.op {
                Op::Ping => self.conn.send(Frame::new(Op::Pong, f.payload)).await?,
                Op::Close => return Err(RpcError::Closed),
                Op::Frame => return Ok(serde_json::from_slice(&f.payload)?),
                _ => {}
            }
        }
    }

    /// Send HANDSHAKE, wait for READY; returns READY `data` (contains `user`).
    pub async fn handshake(&mut self, client_id: &str) -> Result<Value, RpcError> {
        let hs = json!({ "v": 1, "client_id": client_id }).to_string();
        self.conn.send(Frame::new(Op::Handshake, hs)).await?;
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let v = self.read_json().await?;
                if v["evt"] == "READY" {
                    return Ok(v["data"].clone());
                }
            }
        })
        .await
        .map_err(|_| RpcError::Timeout)?
    }

    pub async fn request(&mut self, cmd: &str, args: Value, timeout: Duration) -> Result<Value, RpcError> {
        self.request_evt(cmd, None, args, timeout).await
    }

    /// Next dispatched event (`{cmd:"DISPATCH", evt, data}`), queued ones first. Cancel-safe.
    pub async fn next_event(&mut self) -> Result<Value, RpcError> {
        if let Some(v) = self.events.pop_front() {
            return Ok(v);
        }
        loop {
            let v = self.read_json().await?;
            if v["cmd"] == "DISPATCH" {
                return Ok(v);
            }
        }
    }

    /// Send a command (`evt` is set for SUBSCRIBE/UNSUBSCRIBE), wait for the frame
    /// carrying its nonce; returns `data`. Events seen meanwhile are queued.
    pub async fn request_evt(&mut self, cmd: &str, evt: Option<&str>, args: Value, timeout: Duration) -> Result<Value, RpcError> {
        self.next += 1;
        let nonce = self.next.to_string();
        let mut body = json!({ "cmd": cmd, "args": args, "nonce": nonce });
        if let Some(e) = evt {
            body["evt"] = json!(e);
        }
        self.conn.send(Frame::new(Op::Frame, body.to_string())).await?;
        tokio::time::timeout(timeout, async {
            loop {
                let v = self.read_json().await?;
                if v["nonce"] != nonce.as_str() {
                    if v["cmd"] == "DISPATCH" {
                        self.events.push_back(v);
                    }
                    continue;
                }
                if v["evt"] == "ERROR" {
                    return Err(RpcError::Discord {
                        code: v["data"]["code"].as_i64().unwrap_or(-1),
                        message: v["data"]["message"].as_str().unwrap_or("").to_string(),
                    });
                }
                return Ok(v["data"].clone());
            }
        })
        .await
        .map_err(|_| RpcError::Timeout)?
    }
}

use bytes::{Buf, BufMut, BytesMut};
use tokio_util::codec::{Decoder, Encoder};

/// Hard cap on a single payload; a bogus length must not allocate GBs.
pub const MAX_PAYLOAD: usize = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum IpcError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("payload too large: {0} bytes")]
    TooLarge(usize),
    #[error("unknown opcode {0}")]
    BadOp(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Op {
    Handshake = 0,
    Frame = 1,
    Close = 2,
    Ping = 3,
    Pong = 4,
}

impl Op {
    fn from_u32(v: u32) -> Result<Self, IpcError> {
        Ok(match v {
            0 => Op::Handshake,
            1 => Op::Frame,
            2 => Op::Close,
            3 => Op::Ping,
            4 => Op::Pong,
            n => return Err(IpcError::BadOp(n)),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub op: Op,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn new(op: Op, payload: impl Into<Vec<u8>>) -> Self {
        Self { op, payload: payload.into() }
    }
    pub fn json(&self) -> Option<&str> {
        std::str::from_utf8(&self.payload).ok()
    }
}

#[derive(Debug, Default)]
pub struct FrameCodec;

impl Decoder for FrameCodec {
    type Item = Frame;
    type Error = IpcError;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Frame>, IpcError> {
        if src.len() < 8 {
            return Ok(None);
        }
        let op = u32::from_le_bytes(src[0..4].try_into().unwrap());
        let len = u32::from_le_bytes(src[4..8].try_into().unwrap()) as usize;
        if len > MAX_PAYLOAD {
            return Err(IpcError::TooLarge(len));
        }
        if src.len() < 8 + len {
            src.reserve(8 + len - src.len());
            return Ok(None);
        }
        let op = Op::from_u32(op)?;
        src.advance(8);
        let payload = src.split_to(len).to_vec();
        Ok(Some(Frame { op, payload }))
    }
}

impl Encoder<Frame> for FrameCodec {
    type Error = IpcError;

    fn encode(&mut self, f: Frame, dst: &mut BytesMut) -> Result<(), IpcError> {
        if f.payload.len() > MAX_PAYLOAD {
            return Err(IpcError::TooLarge(f.payload.len()));
        }
        dst.reserve(8 + f.payload.len());
        dst.put_u32_le(f.op as u32);
        dst.put_u32_le(f.payload.len() as u32);
        dst.extend_from_slice(&f.payload);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut c = FrameCodec;
        let mut b = BytesMut::new();
        c.encode(Frame::new(Op::Handshake, r#"{"v":1}"#), &mut b).unwrap();
        assert_eq!(&b[..8], &[0, 0, 0, 0, 7, 0, 0, 0]);
        let f = c.decode(&mut b).unwrap().unwrap();
        assert_eq!(f, Frame::new(Op::Handshake, r#"{"v":1}"#));
        assert!(b.is_empty());
    }

    #[test]
    fn partial_then_complete() {
        let mut c = FrameCodec;
        let mut full = BytesMut::new();
        c.encode(Frame::new(Op::Frame, "hello"), &mut full).unwrap();
        let mut b = BytesMut::new();
        for byte in full.iter() {
            assert!(c.decode(&mut b).unwrap().is_none());
            b.put_u8(*byte);
        }
        assert_eq!(c.decode(&mut b).unwrap().unwrap().payload, b"hello");
    }

    #[test]
    fn two_frames_one_buffer() {
        let mut c = FrameCodec;
        let mut b = BytesMut::new();
        c.encode(Frame::new(Op::Ping, "1"), &mut b).unwrap();
        c.encode(Frame::new(Op::Pong, "2"), &mut b).unwrap();
        assert_eq!(c.decode(&mut b).unwrap().unwrap().op, Op::Ping);
        assert_eq!(c.decode(&mut b).unwrap().unwrap().op, Op::Pong);
        assert!(c.decode(&mut b).unwrap().is_none());
    }

    #[test]
    fn oversized_length_rejected() {
        let mut c = FrameCodec;
        let mut b = BytesMut::new();
        b.put_u32_le(1);
        b.put_u32_le(u32::MAX);
        assert!(matches!(c.decode(&mut b), Err(IpcError::TooLarge(_))));
    }

    #[test]
    fn bad_opcode_rejected() {
        let mut c = FrameCodec;
        let mut b = BytesMut::new();
        b.put_u32_le(99);
        b.put_u32_le(0);
        assert!(matches!(c.decode(&mut b), Err(IpcError::BadOp(99))));
    }
}

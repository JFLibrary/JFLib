// wire -- the messages between a Chat and a Relay (docs/VOICECHAT.md "Das Format auf der Leitung")
//
//   byte 0  TAG, so that they share a connection with an app's own messages; byte 1  the kind; numbers little-endian
//
//   to the server     SAY      a Head without peer and volume (channel 1, seq 2), the codec's packet
//                     HEAR     the channels listened to (8, a bit each), the peers not heard (2 each)
//                     PLAIN    nothing more: speech may go over this connection, which is not encrypted
//                              (ChatConfig::allow_plain; without it the relay sends it no voice)
//   to the client     VOICES   for each voice: the packet's length (1), peer (2), volume (1), channel (1), seq (2),
//                              the codec's packet
//                     STATE    the status (1; bit 7: another room, the voices so far are gone)
//
// The channel's byte holds the channel (bits 0 ..= 5) and where the packet stands in its spurt (bit 6 the first, bit
// 7 the last).  Every reader gives None for what is malformed: bytes from the network never panic.

use alloc::vec::Vec;

use crate::codec::{MAX_BYTES, MIN_BYTES};

/// byte 0 of every voice message: `V`.  game::net's messages begin with 1 ..= 8 (and bit 7)
pub const TAG: u8 = b'V';

const SAY: u8 = 1;
const HEAR: u8 = 2;
const VOICES: u8 = 3;
const STATE: u8 = 4;
const PLAIN: u8 = 5;

/// channels of a room: 0 ..= 63
pub const CHANNELS: u8 = 64;
/// peers a client can ask not to hear
pub(crate) const MUTES: usize = 255;
/// the bytes of a voice before its packet
pub(crate) const ENTRY: usize = 7;

const FIRST: u8 = 1 << 6;
const LAST: u8 = 1 << 7;

/// how a client stands with the server's voice chat
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Status {
    /// speak and hear
    Open,
    /// the server muted this client: it hears, its speech is dropped
    Muted,
    /// the connection is not encrypted: no voice either way, unless both sides allow it (RelayConfig::allow_plain
    /// and ChatConfig::allow_plain: the relay sends a client speech over it only after that client said it may)
    Unencrypted,
}

/// a packet of speech on its way
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Head {
    pub peer: u16,
    /// as the server lets the listener hear it (255: whole)
    pub volume: u8,
    pub channel: u8,
    pub first: bool,
    pub last: bool,
    pub seq: u16,
}

impl Head {
    fn channel_byte(&self) -> u8 {
        self.channel & (CHANNELS - 1) | self.first as u8 * FIRST | self.last as u8 * LAST
    }

    fn read(peer: u16, volume: u8, b: &[u8]) -> Head {
        Head { peer, volume, channel: b[0] & (CHANNELS - 1), first: b[0] & FIRST != 0, last: b[0] & LAST != 0, seq: u16::from_le_bytes([b[1], b[2]]) }
    }
}

pub(crate) enum ToServer<'a> {
    Say(Head, &'a [u8]),
    Hear { channels: u64, muted: Vec<u16> },
    Plain,
}

pub(crate) enum ToClient<'a> {
    Voices(Vec<(Head, &'a [u8])>),
    State { status: Status, fresh: bool },
}

pub(crate) fn say(h: &Head, speech: &[u8]) -> Vec<u8> {
    let s = h.seq.to_le_bytes();
    [&[TAG, SAY, h.channel_byte(), s[0], s[1]], speech].concat()
}

pub(crate) fn hear(channels: u64, muted: &[u16]) -> Vec<u8> {
    let mut v = [&[TAG, HEAR][..], &channels.to_le_bytes()].concat();
    v.extend(muted.iter().take(MUTES).flat_map(|p| p.to_le_bytes()));
    v
}

pub(crate) fn plain() -> Vec<u8> {
    alloc::vec![TAG, PLAIN]
}

pub(crate) fn state(status: Status, fresh: bool) -> Vec<u8> {
    let s = match status {
        Status::Open => 0,
        Status::Muted => 1,
        Status::Unencrypted => 2,
    };
    alloc::vec![TAG, STATE, s | (fresh as u8) << 7]
}

/// the beginning of a VOICES message
pub(crate) const VOICES_HEAD: [u8; 2] = [TAG, VOICES];

/// a voice at the end of a VOICES message
pub(crate) fn add_voice(to: &mut Vec<u8>, h: &Head, speech: &[u8]) {
    let (p, s) = (h.peer.to_le_bytes(), h.seq.to_le_bytes());
    to.extend([speech.len() as u8, p[0], p[1], h.volume, h.channel_byte(), s[0], s[1]]);
    to.extend_from_slice(speech);
}

fn speech(b: &[u8]) -> Option<&[u8]> {
    (MIN_BYTES..=MAX_BYTES).contains(&b.len()).then_some(b)
}

pub(crate) fn to_server(data: &[u8]) -> Option<ToServer<'_>> {
    match data {
        [TAG, SAY, rest @ ..] if rest.len() > 3 => Some(ToServer::Say(Head::read(0, 0, rest), speech(&rest[3..])?)),
        [TAG, HEAR, rest @ ..] => {
            let (channels, muted) = rest.split_first_chunk::<8>()?;
            if muted.len() % 2 != 0 || muted.len() > 2 * MUTES {
                return None;
            }
            let muted = muted.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
            Some(ToServer::Hear { channels: u64::from_le_bytes(*channels), muted })
        }
        [TAG, PLAIN] => Some(ToServer::Plain),
        _ => None,
    }
}

pub(crate) fn to_client(data: &[u8]) -> Option<ToClient<'_>> {
    match data {
        [TAG, VOICES, rest @ ..] => {
            let (mut rest, mut v) = (rest, Vec::new());
            while !rest.is_empty() {
                let (h, after) = rest.split_first_chunk::<ENTRY>()?;
                let n = h[0] as usize;
                v.push((Head::read(u16::from_le_bytes([h[1], h[2]]), h[3], &h[4..]), speech(after.get(..n)?)?));
                rest = &after[n..];
            }
            Some(ToClient::Voices(v))
        }
        &[TAG, STATE, s] => {
            let status = match s & 0x7F {
                0 => Status::Open,
                1 => Status::Muted,
                2 => Status::Unencrypted,
                _ => return None,
            };
            Some(ToClient::State { status, fresh: s & 0x80 != 0 })
        }
        _ => None,
    }
}

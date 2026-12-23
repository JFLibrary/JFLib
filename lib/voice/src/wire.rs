// wire -- the messages between a Chat and a Relay (docs/VOICECHAT.md "Das Format auf der Leitung")
//
//   byte 0  TAG, so that they share a connection with an app's own messages; byte 1  the kind; numbers little-endian
//   byte 2  the membership (2; STATE has it after the status): the relay counts every join, STATE tells the client
//           its number, and every message names the one it belongs to.  What was said, heard or allowed in the room
//           before and arrives after the move is dropped on both sides
//
//   to the server     SAY      a Head without peer and volume (channel 1, seq 2), the codec's packet
//                     HEAR     the channels listened to (8, a bit each), the peers not heard (2 each)
//                     PLAIN    nothing more: speech may go over this connection, which is not encrypted
//                              (ChatConfig::allow_plain; without it the relay sends it no voice)
//   to the client     VOICES   for each voice: the packet's length (1), peer (2), volume (1), channel (1), seq (2),
//                              the codec's packet
//                     STATE    the status (1), the membership (2; another one: another room or peer, the voices so
//                              far are gone).  With Left the membership ends: nothing more is said or heard
//
// The channel's byte holds the channel (bits 0 ..= 5) and where the packet stands in its spurt (bit 6 the first, bit
// 7 the last).  Every reader gives None for what is malformed: bytes from the network never panic.

use alloc::vec::Vec;

use crate::codec::{MAX_BYTES, MIN_BYTES};

/// byte 0 of every voice message: `V`.  game::net's messages begin with 1 ..= 8 (and bit 7)
pub const TAG: u8 = b'V';

const SAY: u8 = 1;
pub(crate) const HEAR: u8 = 2;
const VOICES: u8 = 3;
const STATE: u8 = 4;
const PLAIN: u8 = 5;

/// channels of a room: 0 ..= 63
pub const CHANNELS: u8 = 64;
/// peers a client can ask not to hear
pub(crate) const MUTES: usize = 255;
/// the bytes of a VOICES message before its first voice, those of a voice before its packet
pub(crate) const VOICES_HEAD: usize = 4;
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
    /// the server took this client out (Relay::leave): it neither speaks nor hears until it is let in again
    Left,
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
    /// of this membership
    Voices(u16, Vec<(Head, &'a [u8])>),
    State { status: Status, member: u16 },
}

fn begin(kind: u8, member: u16) -> [u8; VOICES_HEAD] {
    let m = member.to_le_bytes();
    [TAG, kind, m[0], m[1]]
}

pub(crate) fn say(member: u16, h: &Head, speech: &[u8]) -> Vec<u8> {
    let s = h.seq.to_le_bytes();
    [&begin(SAY, member)[..], &[h.channel_byte(), s[0], s[1]], speech].concat()
}

pub(crate) fn hear(member: u16, channels: u64, muted: &[u16]) -> Vec<u8> {
    let mut v = [&begin(HEAR, member)[..], &channels.to_le_bytes()].concat();
    v.extend(muted.iter().take(MUTES).flat_map(|p| p.to_le_bytes()));
    v
}

pub(crate) fn plain(member: u16) -> Vec<u8> {
    begin(PLAIN, member).to_vec()
}

pub(crate) fn state(status: Status, member: u16) -> Vec<u8> {
    let s = match status {
        Status::Open => 0,
        Status::Muted => 1,
        Status::Unencrypted => 2,
        Status::Left => 3,
    };
    let m = member.to_le_bytes();
    alloc::vec![TAG, STATE, s, m[0], m[1]]
}

/// the beginning of a VOICES message
pub(crate) fn voices(member: u16) -> [u8; VOICES_HEAD] {
    begin(VOICES, member)
}

/// a voice at the end of a VOICES message
pub(crate) fn add_voice(to: &mut Vec<u8>, h: &Head, speech: &[u8]) {
    let (p, s) = (h.peer.to_le_bytes(), h.seq.to_le_bytes());
    to.extend([speech.len() as u8, p[0], p[1], h.volume, h.channel_byte(), s[0], s[1]]);
    to.extend_from_slice(speech);
}

/// the voices add_voice wrote one after the other: whose each is, and its bytes
pub(crate) fn entries(b: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    let mut rest = b;
    core::iter::from_fn(move || {
        let &[n, p0, p1, ..] = rest else { return None };
        let (entry, after) = rest.split_at_checked(ENTRY + n as usize)?;
        rest = after;
        Some((u16::from_le_bytes([p0, p1]), entry))
    })
}

fn speech(b: &[u8]) -> Option<&[u8]> {
    (MIN_BYTES..=MAX_BYTES).contains(&b.len()).then_some(b)
}

/// the membership the message belongs to, and what it says
pub(crate) fn to_server(data: &[u8]) -> Option<(u16, ToServer<'_>)> {
    let [TAG, kind, m0, m1, rest @ ..] = data else { return None };
    let what = match (*kind, rest) {
        (SAY, rest) if rest.len() > 3 => ToServer::Say(Head::read(0, 0, rest), speech(&rest[3..])?),
        (HEAR, rest) => {
            let (channels, muted) = rest.split_first_chunk::<8>()?;
            if muted.len() % 2 != 0 || muted.len() > 2 * MUTES {
                return None;
            }
            let muted = muted.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
            ToServer::Hear { channels: u64::from_le_bytes(*channels), muted }
        }
        (PLAIN, []) => ToServer::Plain,
        _ => return None,
    };
    Some((u16::from_le_bytes([*m0, *m1]), what))
}

pub(crate) fn to_client(data: &[u8]) -> Option<ToClient<'_>> {
    match data {
        [TAG, VOICES, m0, m1, rest @ ..] => {
            let (mut rest, mut v) = (rest, Vec::new());
            while !rest.is_empty() {
                let (h, after) = rest.split_first_chunk::<ENTRY>()?;
                let n = h[0] as usize;
                v.push((Head::read(u16::from_le_bytes([h[1], h[2]]), h[3], &h[4..]), speech(after.get(..n)?)?));
                rest = &after[n..];
            }
            Some(ToClient::Voices(u16::from_le_bytes([*m0, *m1]), v))
        }
        &[TAG, STATE, s, m0, m1] => {
            let status = match s {
                0 => Status::Open,
                1 => Status::Muted,
                2 => Status::Unencrypted,
                3 => Status::Left,
                _ => return None,
            };
            Some(ToClient::State { status, member: u16::from_le_bytes([m0, m1]) })
        }
        _ => None,
    }
}

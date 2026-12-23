// voice -- voice chat for several people (docs/VOICECHAT.md)
//
//   Chat      a client: its microphone's samples in, messages out; messages in, stereo samples out;
//             push to talk, voice activation or an open microphone, channels, mute, volume and place
//             of each speaker, who speaks
//   Relay     the server: takes the clients' messages and passes them on to those who may hear them
//             (the trait Hearing is the app's say), within limits, without decoding or keeping them
//   codec     speech in packets of a constant size: 16 kHz, 20 ms, 8 ..= 32 kbit/s; covers lost ones
//   front     level control and "is somebody speaking?" for a microphone
//   jitter    packets that arrive when they like, played every 20 ms
//   mix       voices into stereo
//
// No I/O and no clock, like lib/netchan's cores and game::net: samples and messages go in and out
// of plain functions, the time comes with them.  The microphone and the loudspeakers are
// plat::audio's (Capture and Stream, both at RATE), the connection any that carries messages;
// netchan's carries them beside the app's own and beside game::net's (game::net::link::serve_with,
// NetLink::pump_with).  apps/voicechat shows all of it together.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::vec::Vec;

/// a client's voice chat
pub mod chat;
/// the speech codec
pub mod codec;
mod entropy;
/// the microphone's side: level, speech or not
pub mod front;
/// packets in order and in time
pub mod jitter;
mod math;
/// voices into stereo
pub mod mix;
mod pitch;
/// the server's side
pub mod relay;
mod transform;
mod wire;

pub use chat::{Chat, ChatConfig, Event, Filter, Speaker, Talk};
pub use relay::{Everyone, Hearing, Relay, RelayConfig, RelayStats};
pub use wire::{CHANNELS, Status, TAG};

/// samples a second of everything here: the microphone's (mono) and the loudspeakers' (stereo)
pub const RATE: u32 = 16_000;
/// samples of a frame: 20 ms
pub const FRAME: usize = 320;
/// a frame in milliseconds
pub const FRAME_MS: u32 = 20;

/// a message to send over the app's connection
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Relay: the connection it goes to (as given to Relay::join); Chat: 0, the server
    pub conn: u32,
    /// over the reliable channel (netchan's send_reliable), otherwise send: speech that is late is worth nothing
    pub reliable: bool,
    pub data: Vec<u8>,
}

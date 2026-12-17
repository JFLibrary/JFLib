// voice -- voice chat for several people (docs/VOICECHAT.md)
//
//   codec     speech in packets of a constant size: 16 kHz, 20 ms, 8 ..= 32 kbit/s; covers lost ones
//   front     level control and "is somebody speaking?" for a microphone
//   jitter    packets that arrive when they like, played every 20 ms
//   mix       voices into stereo
//
// No I/O and no clock, like lib/netchan's cores and game::net: samples and messages go in and out
// of plain functions, the time comes with them.  The microphone and the loudspeakers are
// plat::audio's (Capture and Stream, both at RATE).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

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
mod transform;

/// samples a second of everything here: the microphone's (mono) and the loudspeakers' (stereo)
pub const RATE: u32 = 16_000;
/// samples of a frame: 20 ms
pub const FRAME: usize = 320;
/// a frame in milliseconds
pub const FRAME_MS: u32 = 20;

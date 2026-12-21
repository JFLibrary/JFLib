// linux_capture -- (linux_audio.rs) the microphone through the PulseAudio server (pipewire-pulse on current
// desktops), one connection and thread per capture, on linux_pulse.rs like the output streams
//
//   open(sink, name) -> Dev   the thread connects and creates a record stream (float32le, the capture's rate
//                             and channels, fragsize = InCore::dev_ms, ADJUST_LATENCY) from the server's
//                             default source, or the one $PULSE_SOURCE names; open waits for that first
//                             answer (no server, no source: Unavailable; PA_ERR_ACCESS: Denied)
//   a monitor                 is what the speakers play, offered as a source; without a microphone the
//                             server's default source is one.  It is no microphone: refused unless
//                             $PULSE_SOURCE asks for it
//   voice                     media.role=phone and filter.want=echo-cancel: PulseAudio's
//                             module-filter-heuristics / -apply then put its echo canceller in;
//                             pipewire-pulse leaves that to a canceller the user has set up as the source
//   the loop                  poll on the socket and an eventfd (kicks): the stream's packets go into the
//                             Sink, pause = CORK (the source is suspended when nobody else records);
//                             RECORD_STREAM_MOVED: the new device's name, device_changes(); a killed stream
//                             or a lost connection: CaptureState::Lost, made anew every second

use super::super::capture::{InCore, Sink};
use super::*;
pub(crate) use super::{Dev, close, kick};

const NO_ACCESS: i32 = -3;
// pulse/def.h
const ERR_ACCESS: i32 = 1;
const ERR_NOENTITY: i32 = 5;

pub(crate) fn open(sink: Sink, name: &str) -> Result<Dev, AudioError> {
    let name = String::from(name);
    start(move |c| run(sink, c, name)).map_err(|e| if e == AudioError::Failed(NO_ACCESS) { AudioError::Denied } else { e })
}

/// a server answers; whether it has a microphone only a stream tells
pub(crate) fn available() -> bool {
    pulse::reachable()
}

/// a record stream on its connection
struct RStream {
    conn: Conn,
    channel: u32,
    corked: bool,
    /// a source $PULSE_SOURCE names
    chosen: bool,
    gone: bool,
}

impl RStream {
    fn create(core: &InCore, name: &str) -> Result<RStream, i32> {
        let app = crate::vfs::app_id();
        let mut conn = Conn::open(&app).ok_or(NO_SERVER)?;
        let ch = core.channels;
        let fragsize = (core.rate as u64 * core.dev_ms as u64 / 1000) as u32 * 4 * ch as u32;
        let corked = !core.want();
        let v = conn.version;
        let positions = pulse::channel_positions(ch);
        let volume = vec![pulse::VOLUME_NORM; ch as usize];
        let source = crate::env("PULSE_SOURCE").filter(|s| !s.is_empty());
        let mut props = vec![("media.name", name), ("application.name", app.as_str())];
        if core.voice {
            props.extend([("media.role", "phone"), ("filter.want", "echo-cancel")]);
        }
        let rep = conn.call(pulse::CMD_CREATE_RECORD_STREAM, |t| {
            t.sample_spec(pulse::FORMAT_F32LE, ch as u8, core.rate).channel_map(&positions);
            // the source by its name (none: the default one); maxlength: the server's
            t.u32(u32::MAX).str(source.as_deref()).u32(u32::MAX).bool(corked).u32(fragsize);
            // no remap, no remix, fix format / rate / channels, don't move, variable rate
            t.bool(false).bool(false).bool(false).bool(false).bool(false).bool(false).bool(false);
            // peak detect, adjust latency, the properties, not the output of one sink input
            t.bool(false).bool(true).proplist(&props).u32(u32::MAX);
            if v >= 14 {
                t.bool(false); // early requests
            }
            if v >= 15 {
                t.bool(false).bool(false); // don't inhibit suspend, fail on suspend
            }
            if v >= 22 {
                // no formats: the sample spec; volume, muted, whether both are set, relative volume, passthrough
                t.u8(0).cvolume(&volume).bool(false).bool(false).bool(false).bool(false).bool(false);
            }
        });
        let rep = rep.map_err(|e| match e {
            ERR_ACCESS => NO_ACCESS,
            ERR_NOENTITY => NO_SERVER,
            e => e,
        })?;
        let mut r = rep.args();
        let channel = r.u32().ok_or(-1)?;
        // the source output; maxlength, fragsize; spec, map, source index and name, suspended, its latency
        let _ = (r.u32(), r.u32(), r.u32(), r.sample_spec(), r.channel_map(), r.u32());
        let mut s = RStream { conn, channel, corked, chosen: source.is_some(), gone: false };
        let dev = r.str().flatten().unwrap_or_default();
        let _ = r.bool();
        s.device(core, &dev, r.usec());
        if s.gone { Err(NO_SERVER) } else { Ok(s) }
    }

    // the source the server records from
    fn device(&mut self, core: &InCore, name: &str, latency_us: Option<u64>) {
        if name.ends_with(".monitor") && !self.chosen {
            self.gone = true;
            return;
        }
        core.set_device(name);
        if let Some(l) = latency_us {
            core.dev_extra_us.store(l.min(u32::MAX as u64) as u32, Ordering::Relaxed);
        }
    }

    fn cork(&mut self, on: bool) {
        let ch = self.channel;
        self.conn.send(pulse::CMD_CORK_RECORD_STREAM, |t| {
            t.u32(ch).bool(on);
        });
        self.corked = on;
    }

    /// what the server sent: sound into the sink, the stream's fate (gone: what follows is not from a microphone)
    fn take(&mut self, sink: &mut Sink, buf: &mut Vec<f32>) {
        while !self.gone
            && let Some(pk) = if self.conn.pending.is_empty() { self.conn.read(0) } else { Some(self.conn.pending.remove(0)) } {
            if pk.channel == self.channel {
                buf.clear();
                buf.extend(pk.data.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                sink.push(buf, 0);
                continue;
            }
            let Some((cmd, _, mut r)) = pk.command() else { continue };
            if !matches!(cmd, pulse::CMD_RECORD_STREAM_KILLED | pulse::CMD_RECORD_STREAM_MOVED) || r.u32() != Some(self.channel) {
                continue;
            }
            if cmd == pulse::CMD_RECORD_STREAM_KILLED {
                self.gone = true;
                continue;
            }
            // the new source's index and name, suspended; maxlength, fragsize, its latency
            let _ = r.u32();
            let dev = r.str().flatten().unwrap_or_default();
            let _ = (r.bool(), r.u32(), r.u32());
            self.device(&sink.core, &dev, r.usec());
            sink.core.changes.fetch_add(!self.gone as u32, Ordering::Relaxed);
        }
    }
}

// the capture's thread
fn run(mut sink: Sink, ctl: Arc<Ctl>, name: String) {
    let core = sink.core.clone();
    let mut stream = match RStream::create(&core, &name) {
        Ok(s) => {
            core.dev.store(D_RUNNING, Ordering::Release);
            ctl.result.store(0, Ordering::Release);
            ctl.ready.post(1);
            Some(s)
        }
        Err(e) => {
            ctl.result.store(e, Ordering::Release);
            ctl.ready.post(1);
            return;
        }
    };
    let mut buf = Vec::new();
    loop {
        ctl.take_kicks();
        if ctl.closing.load(Ordering::Acquire) {
            if let Some(s) = stream.as_mut() {
                let ch = s.channel;
                s.conn.send(pulse::CMD_DELETE_RECORD_STREAM, |t| {
                    t.u32(ch);
                });
            }
            break;
        }
        let Some(s) = stream.as_mut() else {
            // lost: a new connection and stream every second
            wait(&[ctl.efd], 1000);
            if let Ok(s) = RStream::create(&core, &name) {
                stream = Some(s);
                core.changes.fetch_add(1, Ordering::Relaxed);
                core.dev.store(D_RUNNING, Ordering::Release);
            }
            continue;
        };
        s.take(&mut sink, &mut buf);
        if core.test_change.swap(false, Ordering::AcqRel) {
            s.gone = true; // (tests) as if the server went away
        }
        if s.conn.broken || s.gone {
            stream = None;
            core.dev.store(D_LOST, Ordering::Release);
            continue;
        }
        if s.corked == core.want() {
            s.cork(!core.want());
        }
        wait(&[s.conn.fd(), ctl.efd], -1);
    }
}

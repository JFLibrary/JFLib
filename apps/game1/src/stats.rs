// stats -- `game1 --stats`: what the window measures while it plays in a room, for measurements in a real window and in a
// real browser (tests/browser_window.mjs; docs/GAME1.md, "Messwerte"): every 10 s and when it leaves the room one line
// on stdout (in the browser: the console), "game1 stats: ...".  The counts are since joining; the frames are those of
// the last period: how many the view drew a second and the gaps between them (frame() runs at least once per drawn
// frame, so a gap is measured to the frame() call that saw it drawn).  Nothing of it reaches the game.
//
//   game1 stats: KIND room CODE PHASE, lock L, round R map M mode X phase P (red B blue B), rtt R ms, view F/s (gap p50
//   p99 max ms), snapshots N (mean B bytes; bad, no base, stale), predictions compared C, corrections K (error max E m;
//   smoothed S, snapped P), shots S hits H kills K, health H

use alloc::format;
use alloc::vec::Vec;

use crate::play::{Conn, Play};

/// a line every this long
const EVERY_US: u64 = 10_000_000;

#[derive(Default)]
pub struct Stats {
    /// the period's start and frames drawn then; the last frame seen drawn and when
    since: Option<(u64, u64)>,
    last: (u64, u64),
    gaps: Vec<f64>,
}

impl Stats {
    /// `--stats` on the command line (the browser: the loader's arguments)
    pub fn wanted() -> Option<Stats> {
        plat::args().iter().any(|a| a == "--stats").then(Stats::default)
    }

    /// a frame of the window while it plays: `drawn` the view's frames so far
    pub fn frame(&mut self, now_us: u64, drawn: u64, p: &Play, lock: plat::PointerLock) {
        let Some((t0, _)) = self.since else {
            self.since = Some((now_us, drawn));
            self.last = (now_us, drawn);
            return;
        };
        if drawn != self.last.1 {
            self.gaps.push(now_us.saturating_sub(self.last.0) as f64 / 1000.0);
            self.last = (now_us, drawn);
        }
        if now_us >= t0 + EVERY_US {
            self.line(now_us, drawn, p, lock);
            self.since = Some((now_us, drawn));
        }
    }

    /// the room is left: the last line, and the next room starts anew
    pub fn end(&mut self, now_us: u64, drawn: u64, p: &Play, lock: plat::PointerLock) {
        if self.since.is_some() {
            self.line(now_us, drawn, p, lock);
        }
        *self = Stats::default();
    }

    fn line(&mut self, now_us: u64, drawn: u64, p: &Play, lock: plat::PointerLock) {
        let (t0, d0) = self.since.unwrap_or((now_us, drawn));
        let secs = (now_us.saturating_sub(t0) as f64 * 1e-6).max(1e-3);
        let mut g = core::mem::take(&mut self.gaps);
        g.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
        let q = |f: f64| if g.is_empty() { 0.0 } else { g[((g.len() as f64 * f) as usize).min(g.len() - 1)] };
        let kind = match &p.conn {
            Conn::Local(_) => "practice",
            Conn::Online(l) if l.channel().reliable() => "WebSocket",
            Conn::Online(_) => "UDP",
        };
        let c = p.client();
        let (st, ps, sm) = (c.stats(), c.predictor().stats(), c.smoother());
        let err = ps.errors.iter().fold(0.0f32, |a, b| a.max(*b));
        let round = p.hud.round.map_or(alloc::string::String::from("-"), |r| {
            format!("{} map {} mode {} phase {} (red {} blue {})", r.round, r.map, r.mode, r.phase, r.red, r.blue)
        });
        crate::out(&format!(
            "game1 stats: {} room {} {:?}, lock {:?}, round {}, rtt {:.1} ms, view {:.1}/s (gap p50 {:.1} p99 {:.1} max {:.1} ms), snapshots {} (mean {:.0} bytes; {} bad, {} no base, {} stale), predictions compared {}, corrections {} (error max {:.3} m; smoothed {}, snapped {}), shots {} hits {} kills {}, health {}\n",
            kind,
            if p.hud.room.is_empty() { "-" } else { &p.hud.room },
            p.hud.phase,
            lock,
            round,
            p.hud.ping_ms.unwrap_or(0.0),
            drawn.saturating_sub(d0) as f64 / secs,
            q(0.5),
            q(0.99),
            g.last().copied().unwrap_or(0.0),
            st.snapshots,
            if st.snapshots == 0 { 0.0 } else { st.bytes_in as f64 / st.snapshots as f64 },
            st.bad,
            st.no_base,
            st.stale,
            ps.checks,
            ps.mismatches,
            err,
            sm.corrections,
            sm.snaps,
            p.counts[0],
            p.counts[1],
            p.counts[2],
            p.hud.health
        ));
    }
}

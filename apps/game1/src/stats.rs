// stats -- `game1 --stats`: what the window measures while it plays in a room, for measurements in a real window and in a
// real browser (tests/browser_window.mjs; docs/GAME1.md, "Messwerte"): every 10 s and when it leaves the room one line
// on stdout (in the browser: the console), "game1 stats: ...".  The counts are since joining; the frames are those of
// the last period: how many the scene prepared a second and the gaps between them (frame() runs at least once per drawn
// frame, so a gap is measured to the frame() call that saw it drawn), and what lib/ui says of the view (its frames,
// the CPU time of recording them, read-backs, frames held back, its device).  Nothing of it reaches the game.
//
//   game1 stats: KIND room CODE PHASE, lock L, round R map M mode X phase P (red B blue B), rtt R ms, view F/s (gap p50
//   p99 max ms), gpu view F/s (draw us, reads R, held H, level, output O, apart A, W x H, GPU class C: shadows N x S, P %
//   [, error]), snapshots N (mean B
//   bytes; bad, no base, stale), predictions compared C, corrections K (error max E m; smoothed S, snapped P), shots S
//   hits H kills K, health H

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::play::{Conn, Play};

/// a line every this long
const EVERY_US: u64 = 10_000_000;

#[derive(Default)]
pub struct Stats {
    /// the period's start, frames prepared then and lib/ui's frames of the view then; the last frame seen prepared and when
    since: Option<(u64, u64, u64)>,
    last: (u64, u64),
    gaps: Vec<f64>,
}

impl Stats {
    /// `--stats` on the command line (the browser: the loader's arguments)
    pub fn wanted() -> Option<Stats> {
        plat::args().iter().any(|a| a == "--stats").then(Stats::default)
    }

    /// a frame of the window while it plays: `drawn` the scene's frames so far, `view` the gpu_view's id
    pub fn frame(&mut self, ui: &ui::Ui, view: u32, now_us: u64, drawn: u64, p: &Play) {
        let Some((t0, _, _)) = self.since else {
            self.since = Some((now_us, drawn, ui.gpu_view_info(0, view).map_or(0, |i| i.frames)));
            self.last = (now_us, drawn);
            return;
        };
        if drawn != self.last.1 {
            self.gaps.push(now_us.saturating_sub(self.last.0) as f64 / 1000.0);
            self.last = (now_us, drawn);
        }
        if now_us >= t0 + EVERY_US {
            self.line(ui, view, now_us, drawn, p);
        }
    }

    /// the room is left: the last line, and the next room starts anew
    pub fn end(&mut self, ui: &ui::Ui, view: u32, now_us: u64, drawn: u64, p: &Play) {
        if self.since.is_some() {
            self.line(ui, view, now_us, drawn, p);
        }
        *self = Stats::default();
    }

    fn line(&mut self, ui: &ui::Ui, view: u32, now_us: u64, drawn: u64, p: &Play) {
        let (t0, d0, v0) = self.since.unwrap_or((now_us, drawn, 0));
        let secs = (now_us.saturating_sub(t0) as f64 * 1e-6).max(1e-3);
        let mut g = core::mem::take(&mut self.gaps);
        g.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
        let q = |f: f64| if g.is_empty() { 0.0 } else { g[((g.len() as f64 * f) as usize).min(g.len() - 1)] };
        let kind = match &p.conn {
            Conn::Local(_) => "practice",
            Conn::Online(l) if l.channel().reliable() => "WebSocket",
            Conn::Online(_) => "UDP",
        };
        let vi = ui.gpu_view_info(0, view);
        let picture = crate::scene::picture().map_or(String::new(), |(class, r)| format!(", GPU class {:?}: {}", class, r.text()));
        let gv = match &vi {
            Some(i) => format!(
                "{:.1}/s ({} us a frame, reads {}, held {}, level {:?}, output {}, apart {}, {} x {}{}{})",
                i.frames.saturating_sub(v0) as f64 / secs,
                i.draw_us / i.frames.max(1),
                i.reads,
                i.held,
                i.level,
                i.output,
                i.apart,
                i.size.0,
                i.size.1,
                picture,
                i.error.as_ref().map_or(String::new(), |e| format!(", error {}", e))
            ),
            None => String::from("-"),
        };
        self.since = Some((now_us, drawn, vi.map_or(0, |i| i.frames)));
        let c = p.client();
        let (st, ps, sm) = (c.stats(), c.predictor().stats(), c.smoother());
        let err = ps.errors.iter().fold(0.0f32, |a, b| a.max(*b));
        let round = p.hud.round.map_or(String::from("-"), |r| format!("{} map {} mode {} phase {} (red {} blue {})", r.round, r.map, r.mode, r.phase, r.red, r.blue));
        crate::out(&format!(
            "game1 stats: {} room {} {:?}, lock {:?}, round {}, rtt {:.1} ms, view {:.1}/s (gap p50 {:.1} p99 {:.1} max {:.1} ms), gpu view {}, snapshots {} (mean {:.0} bytes; {} bad, {} no base, {} stale), predictions compared {}, corrections {} (error max {:.3} m; smoothed {}, snapped {}), shots {} hits {} kills {}, health {}\n",
            kind,
            if p.hud.room.is_empty() { "-" } else { &p.hud.room },
            p.hud.phase,
            ui.pointer_lock_state(),
            round,
            p.hud.ping_ms.unwrap_or(0.0),
            drawn.saturating_sub(d0) as f64 / secs,
            q(0.5),
            q(0.99),
            g.last().copied().unwrap_or(0.0),
            gv,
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

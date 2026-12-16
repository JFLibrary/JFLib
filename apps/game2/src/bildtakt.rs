// bildtakt -- (foundation round, S35) how many pictures a second the window draws.  Until then it drew as many as the machine could, a
// new one as soon as the last was done, and kept a fast graphics card at four fifths of its work for pictures nobody sees
//
//   as the display needs (the default)   its refresh rate, or the half, the third of it when that is above 80: at 144 Hz 72 pictures,
//                                        each shown twice, evenly
//   setzen(Some(hz))                     so many (game2 --rate N; an option of the pause menu may come later); Some(0.0): no bound
//
// The game's ticks do not depend on it (60 a second from the clock, the picture between two of them).

/// above this many a second a picture more is not worth its work
const GENUG: f64 = 80.0;

/// the pictures a second for a display of `hz` (0: unknown)
pub fn fuer_anzeige(hz: f64) -> f64 {
    if !(20.0..=1000.0).contains(&hz) {
        return 60.0;
    }
    let mut n = 1.0;
    while hz / n > GENUG {
        n += 1.0;
    }
    hz / n
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Bildtakt {
    wunsch: Option<f64>,
    /// microseconds between two pictures (0: no bound), when the next one is due, when the display was asked
    abstand: u64,
    faellig: u64,
    gefragt: u64,
    fein: bool,
}

impl Bildtakt {
    /// so many pictures a second: None as the display needs, Some(0.0) no bound
    pub fn setzen(&mut self, hz: Option<f64>) {
        self.wunsch = hz.filter(|h| h.is_finite() && *h >= 0.0);
        self.gefragt = 0;
    }

    fn rate(&self, anzeige: &dyn Fn() -> f64) -> f64 {
        match self.wunsch {
            Some(h) if h <= 0.0 => 0.0,
            Some(h) => h.clamp(10.0, 1000.0),
            None => fuer_anzeige(anzeige()),
        }
    }

    /// at the clock's `jetzt` (microseconds): is a picture due.  The next one is due a step after this one was, not after it was
    /// drawn, so a wait that ends late does not add up; after a standstill it begins anew.  `anzeige`: the display's rate, asked
    /// for every few seconds (a window moves to another display)
    pub fn faellig(&mut self, jetzt: u64, anzeige: &dyn Fn() -> f64) -> bool {
        if self.gefragt == 0 || jetzt >= self.gefragt + 5_000_000 {
            self.gefragt = jetzt.max(1);
            let r = self.rate(anzeige);
            self.abstand = if r > 0.0 { (1e6 / r) as u64 } else { 0 };
        }
        // (half a millisecond early is in time: a timer has whole ones)
        if jetzt + 500 < self.faellig && self.faellig <= jetzt + 200_000 {
            return false;
        }
        self.faellig = if self.faellig + 2 * self.abstand < jetzt || self.faellig > jetzt + 200_000 { jetzt } else { self.faellig } + self.abstand;
        true
    }

    /// milliseconds until the next one is due (at least one: the event loop comes round)
    pub fn warten(&mut self, jetzt: u64) -> u32 {
        if !self.fein && self.abstand > 0 {
            self.fein = plat::fine_timers(true);
        }
        ((self.faellig.saturating_sub(jetzt) + 500) / 1000).clamp(1, 200) as u32
    }
}

/// the primary display's refresh rate (0: unknown)
pub fn anzeige() -> f64 {
    let m = plat::monitors();
    m.iter().find(|m| m.primary).or(m.first()).map_or(0.0, |m| m.refresh_mhz as f64 / 1000.0)
}

/// (game2 --test menu) the rates, and a simulated loop: as many pictures as wanted, whatever the events between and late timers
pub fn test(c: &mut crate::Ctx) {
    for (hz, soll) in [(60.0, 60.0), (59.94, 59.94), (75.0, 75.0), (100.0, 50.0), (120.0, 60.0), (144.0, 72.0), (165.0, 55.0), (240.0, 80.0), (0.0, 60.0), (f64::NAN, 60.0)] {
        let r = fuer_anzeige(hz);
        c.check((r - soll).abs() < 1e-9, || alloc::format!("{hz} Hz: {r} Bilder, {soll} erwartet"));
    }
    for (wunsch, hz, soll) in [(None, 144.0, 72.0), (None, 60.0, 60.0), (Some(30.0), 144.0, 30.0), (Some(0.0), 60.0, 1000.0)] {
        let mut t = Bildtakt { fein: true, ..Bildtakt::default() };
        t.setzen(wunsch);
        let (mut jetzt, mut n, mut k, mut wecker) = (5_000_000u64, 0u32, 0u64, 0u64);
        let ende = jetzt + 10_000_000;
        while jetzt < ende {
            n += t.faellig(jetzt, &|| hz) as u32;
            if jetzt >= wecker {
                // (a timer of whole milliseconds that ends up to 0.9 ms late)
                wecker = jetzt + t.warten(jetzt) as u64 * 1000 + (k * 37) % 900;
            }
            k += 1;
            // the mouse wakes the loop between
            jetzt = wecker.min(jetzt + 1300 + (k * 131) % 700);
        }
        let je = n as f64 / 10.0;
        c.check(if soll < 1000.0 { (je - soll).abs() <= 0.03 * soll } else { je > 400.0 }, || alloc::format!("gewünscht {wunsch:?}, Anzeige {hz}: {je} Bilder je Sekunde, {soll} erwartet"));
    }
}

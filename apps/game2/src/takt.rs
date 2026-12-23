// takt -- (2026-12-16, the user: micro stutters, the picture jumps by a few pixels) when the window draws its next picture and
// which moment that picture shows
//
// Before: a picture was begun whenever the window's loop came round (a timer of 1 ms, which Windows may round up to its clock of
// 15.6 ms), it showed the moment it was begun at, and the display took the newest finished one at each refresh (mailbox).  64
// pictures a second, or as many as the machine could draw (120 to 170 measured in a window, taktfenster.rs): some refreshes show a
// picture that is older than the next one's, and the steps of the motion do not fit the time they are seen at.  At the feet of the
// figure 2.5 cm of walking are six pixels: the ground jumped by some of them, up and down as it seems.
//
// Now: every picture belongs to a refresh of the display.  Every nth one, as the machine can keep up with (n from what the
// pictures cost the CPU and the GPU), never more than the display shows.  A picture is begun early enough to be ready for its
// refresh, and the game goes on by the time from one refresh to the next, not by the time between two beginnings: what is begun a
// millisecond late still shows the right moment.  A picture that misses its refresh goes to the next one; nothing is caught up.
//
//   Takt::faellig(now)    is a picture due? -> the moment it will be seen (us); None: later (warten)
//   Takt::gebraucht(..)   what the last pictures cost: the CPU's time, the GPU's
//   Takt::warten(now)     ms until the window should look again
//   Takt::anzeige(..)     the display: its refresh (us), the moment of one of them (0: not known), from plat
//   Takt::grenze(hz)      never more than so many pictures a second (0: as many as the display shows).  The window has GENUG: at
//                         144 Hz 72 pictures, each shown twice, evenly; a fast graphics card that draws all it can works at four
//                         fifths of its power for pictures nobody sees (S35).  A display whose half or third lies a hair above the
//                         bound (EBEN) gets it: 82.5 pictures at 165 Hz, not 55
//
// (2026-12-23, the user: nearly unplayable, everything smeared and flickering) What it costs is what the pictures of the last second cost, and the step
// follows it at once, in both directions.  Before, five slow pictures of the last 48 sent the step up by one every eight pictures, for as long as they were
// among them, up to its limit; down it went by one every 90 pictures, which at 14 a second are six seconds.  And few pictures a second make each
// of them dearer, as it has more of the game's ticks to play: that kept it there.  In the window 13 pictures a second were seen of a scene that could
// have 55, on the test's display 6.  So:
//   - only the last second counts (JUNG), and a share of slow pictures is let pass (LANGSAM, LANG): they are late, the others are not
//   - the ticks are counted apart: with a step half as long a picture has half of them to play (gebraucht_mit, nach)
//   - down it goes as far as it fits, after half a second; where that proves too much the next try comes later (geduld)
//
// (The group `takt` of the tests plays the display, the window's loop and the costs on 60, 120, 144 and 165 Hz and compares both
// ways; game2 --takt-fenster measures a real window, taktfenster.rs.  Where nobody knows the moments of the refreshes, on Linux, the
// steps are as even, but a picture whose completion falls just around a refresh is seen now at it and now at the next one: how
// often is luck, about the share of a refresh by which the costs vary.)

use alloc::format;
use alloc::string::String;

/// the pictures whose cost is remembered
const N: usize = 48;
/// time between a picture's completion and its refresh that is left free (us): the compositor takes it a little before.  Where the
/// window's loop wakes late (other programs keep the processor busy) it grows up to this share of a refresh
const LUFT: f64 = 1_200.0;
const LUFT_HOECHSTENS: f64 = 0.45;
/// the share of a step the cost may take (the rest: what varies)
const VOLL: f64 = 0.88;
/// the same for a shorter step than now (there and back would be seen)
const KNAPP: f64 = 0.80;
/// ... and what the GPU may take of it for a try
const VERSUCH: f64 = 1.10;
/// how old a picture's cost may be to count for the step (us), and the least number of them
const JUNG: f64 = 1_000_000.0;
const WENIGSTENS: usize = 12;
/// the share of the pictures that has to fit
const LANGSAM: f64 = 0.80;
/// ... and how much longer than the middle one a picture is taken to be at most.  On a machine full of other work every fifth takes three times as
/// long or six: no step would have them in time, and one long enough for them has five pictures wait for one
const LANG: f64 = 1.35;
/// the time between two changes of the step (us): to a longer one, to a shorter one at first and at most
const HOCH: f64 = 500_000.0;
/// ... to a longer one when the shorter one was only a try (VERSUCH)
const ZURUECK: f64 = 250_000.0;
const GEDULD: f64 = 500_000.0;
const GEDULD_HOECHSTENS: f64 = 4_000_000.0;
/// a tick of the game (us)
const SCHRITT: f64 = 1e6 / 60.0;
/// (S35) above this many a second a picture more is not worth its work (game2 --rate N: another number, 0: no bound)
pub const GENUG: f64 = 80.0;
/// (2026-12-22) so far above the bound a rate still counts as within it.  165 Hz can show 82.5 or 55 pictures evenly, nothing between; with 80 as
/// a wall it was 55, a third fewer than every other display's 60 to 80, for 2.5 a second too many
const EBEN: f64 = 0.035;
/// the most refreshes a picture may take (20 pictures a second at 60 Hz)
const MEHR: u32 = 12;

#[derive(Clone, Debug)]
pub struct Takt {
    /// the display's refresh (us), the moment of one
    periode: f64,
    phase: f64,
    /// a picture every so many refreshes
    pub teiler: u32,
    /// the moment the next picture is for (0: none yet), the last one's
    ziel: f64,
    letzte: f64,
    /// the last pictures' costs (us): the CPU's, the GPU's; how many are there, where the next goes
    cpu: [f32; N],
    gpu: [f32; N],
    /// of the CPU's cost the game's ticks, how many they were, and when the picture was handed over (us)
    spiel: [f32; N],
    takte: [u8; N],
    wann: [f64; N],
    da: usize,
    hin: usize,
    /// the time left free now (us, LUFT and more)
    luft: f64,
    /// the window's clock when a picture was last asked for (us); when the step was last changed, how long it stays before it is made
    /// shorter, and whether that was the last change
    uhr: f64,
    seit: f64,
    geduld: f64,
    gekuerzt: bool,
    versuch: bool,
    /// never more pictures a second (0: no bound)
    grenze: f64,
}

impl Default for Takt {
    fn default() -> Takt {
        Takt { periode: 1e6 / 60.0, phase: 0.0, teiler: 1, ziel: 0.0, letzte: 0.0, cpu: [0.0; N], gpu: [0.0; N], spiel: [0.0; N], takte: [0; N], wann: [0.0; N], da: 0, hin: 0, luft: LUFT, uhr: 0.0, seit: 0.0,
               geduld: GEDULD, gekuerzt: false, versuch: false, grenze: 0.0 }
    }
}

/// the value that a share `q` of the pictures stays below
fn anteil(v: &[f32], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = [0.0f32; N];
    s[..v.len()].copy_from_slice(v);
    let s = &mut s[..v.len()];
    s.sort_unstable_by(|a, b| a.total_cmp(b));
    s[((v.len() - 1) as f64 * q + 0.5) as usize] as f64
}

impl Takt {
    /// the display: a refresh takes `periode` us; `moment` (us, plat's clock): one of its refreshes, 0 when nobody knows
    pub fn anzeige(&mut self, periode: f64, moment: f64) {
        if !(1_000.0..=100_000.0).contains(&periode) {
            return;
        }
        if (periode - self.periode).abs() > 0.01 * self.periode {
            // (another display: from nothing)
            (self.ziel, self.teiler, self.seit) = (0.0, 1, self.uhr);
        }
        self.periode = periode;
        if moment > 0.0 {
            self.phase = moment;
        }
    }

    /// never more than `hz` pictures a second; 0 (or nonsense): as many as the display shows
    pub fn grenze(&mut self, hz: f64) {
        self.grenze = if hz.is_finite() && hz > 0.0 { hz.max(10.0) } else { 0.0 };
        (self.teiler, self.seit) = (1, self.uhr);
    }

    /// the least refreshes between two pictures that keep to the bound, or are over it by no more than EBEN
    fn mindestens(&self) -> u32 {
        if self.grenze == 0.0 {
            return 1;
        }
        let n = 1e6 / self.periode / (self.grenze * (1.0 + EBEN));
        (n as u32 + (n > n as u32 as f64) as u32).clamp(1, MEHR)
    }

    pub fn periode(&self) -> f64 {
        self.periode
    }

    /// the refresh at or after t
    fn ab(&self, t: f64) -> f64 {
        let k = (t - self.phase) / self.periode;
        let g = k as i64 as f64;
        self.phase + if g >= k { g } else { g + 1.0 } * self.periode
    }

    /// the refresh nearest to t
    fn bei(&self, t: f64) -> f64 {
        self.ab(t - 0.5 * self.periode)
    }

    /// from a picture's beginning to its refresh (us): the CPU's part, the GPU's, the time left free.  Never so much that the quick
    /// pictures are ready before the refresh that comes before theirs (they would be seen a refresh early): where the costs vary by
    /// about a refresh, the middle of them lies in the middle of it
    fn vorlauf(&self) -> f64 {
        let beide = |q: f64| self.letzte_sekunde(q, |i| self.cpu[i]) + self.letzte_sekunde(q, |i| self.gpu[i]);
        let (lang, kurz) = (beide(0.9), beide(0.1));
        (lang + self.luft).min(0.5 * (lang + kurz + self.periode)).max(0.0)
    }

    /// what a picture takes as a rule, with the least time the compositor wants
    fn dauer(&self) -> f64 {
        self.letzte_sekunde(0.5, |i| self.cpu[i]) + self.letzte_sekunde(0.5, |i| self.gpu[i]) + 0.3 * LUFT
    }

    /// a refresh was missed: the next pictures are begun a little earlier
    fn frueher(&mut self) {
        self.luft = (1.3 * self.luft).min(LUFT_HOECHSTENS * self.periode).max(LUFT);
    }

    /// a picture's cost: the CPU's time from its beginning until it was handed over, the GPU's (0: not known)
    pub fn gebraucht(&mut self, cpu_us: f64, gpu_us: f64) {
        self.gebraucht_mit(cpu_us, gpu_us, 0.0, 0);
    }

    /// the same, with what of the CPU's time the game's ticks took and how many there were
    pub fn gebraucht_mit(&mut self, cpu_us: f64, gpu_us: f64, spiel_us: f64, takte: u32) {
        // (one that took longer than it was begun ahead has missed its refresh)
        if self.da >= 8 && cpu_us + gpu_us > self.vorlauf() - 0.3 * LUFT {
            self.frueher();
        }
        self.cpu[self.hin] = cpu_us.clamp(0.0, 1e6) as f32;
        self.gpu[self.hin] = gpu_us.clamp(0.0, 1e6) as f32;
        self.spiel[self.hin] = spiel_us.clamp(0.0, cpu_us.clamp(0.0, 1e6)) as f32;
        self.takte[self.hin] = takte.min(255) as u8;
        self.wann[self.hin] = self.uhr;
        self.hin = (self.hin + 1) % N;
        self.da = (self.da + 1).min(N);
    }

    /// the costs so far forgotten (another scene): a picture for every refresh again until they are known
    pub fn neu_messen(&mut self) {
        (self.da, self.hin, self.teiler, self.seit) = (0, 0, 1, self.uhr);
        (self.geduld, self.gekuerzt, self.versuch) = (GEDULD, false, false);
    }

    /// what a picture would cost with a step of n refreshes (us), from those of the last second: the slower of the CPU and the GPU, which work
    /// side by side.  A picture has the ticks to play that its step brings
    fn nach(&self, n: u32) -> f64 {
        let (cpu, gpu) = self.teile(n);
        cpu.max(gpu)
    }

    fn teile(&self, n: u32) -> (f64, f64) {
        // (between two whole numbers of ticks some pictures have the one, some the other: the larger one counts when more have it than may be late)
        let je = n as f64 * self.periode / SCHRITT;
        let takte = je as u32 as f64 + if je - je as u32 as f64 > 1.0 - LANGSAM { 1.0 } else { 0.0 };
        // (a tick as the middle one takes, of the pictures that had some)
        let (mut v, mut m) = ([0.0f32; N], 0);
        for i in (0..self.frische()).map(|k| self.platz(k)).filter(|i| self.takte[*i] > 0) {
            (v[m], m) = (self.spiel[i] / self.takte[i] as f32, m + 1);
        }
        let neu = (takte * anteil(&v[..m], 0.5)) as f32;
        (self.meist(|i| self.cpu[i] - self.spiel[i] + neu), self.meist(|i| self.gpu[i]))
    }

    /// what most of these take: the share LANGSAM of them, but those that take far longer than the middle one count no more than that (LANG)
    fn meist(&self, f: impl Fn(usize) -> f32) -> f64 {
        self.junge(LANGSAM, &f).min(LANG * self.junge(0.5, &f))
    }

    /// (mitschnitt.rs) the step, what a picture is taken to cost with it and with one shorter (us: the CPU, the GPU), how long it is so and has to be (s)
    pub fn stand(&self) -> String {
        let (a, b) = (self.teile(self.teiler), self.teile(self.teiler.max(2) - 1));
        format!("jeder {:2}.  CPU {:6.0} GPU {:6.0}  kürzer CPU {:6.0} GPU {:6.0}  seit {:6.2} Geduld {:4.1} Luft {:5.0}", self.teiler, a.0, a.1, b.0, b.1, (self.uhr - self.seit) * 1e-6, self.geduld * 1e-6, self.luft)
    }

    /// where the k-th newest picture's cost lies
    fn platz(&self, k: usize) -> usize {
        (self.hin + N - 1 - k) % N
    }

    /// how many of the newest count: those of the last second with the step as it is, eight at least
    fn frische(&self) -> usize {
        self.seit_wann((self.uhr - JUNG).max(self.seit))
    }

    fn seit_wann(&self, ab: f64) -> usize {
        (0..self.da).find(|k| *k >= WENIGSTENS && self.wann[self.platz(*k)] < ab).unwrap_or(self.da)
    }

    /// the value that a share q of these stays below; f: what of the i-th
    fn junge(&self, q: f64, f: impl Fn(usize) -> f32) -> f64 {
        self.von(self.frische(), q, f)
    }

    /// the same of all of the last second's, whatever the step was: when a picture is begun
    fn letzte_sekunde(&self, q: f64, f: impl Fn(usize) -> f32) -> f64 {
        self.von(self.seit_wann(self.uhr - JUNG), q, f)
    }

    fn von(&self, m: usize, q: f64, f: impl Fn(usize) -> f32) -> f64 {
        let mut v = [0.0f32; N];
        for (k, x) in v[..m].iter_mut().enumerate() {
            *x = f(self.platz(k));
        }
        anteil(&v[..m], q)
    }

    fn passt(&self, n: u32, voll: f64) -> bool {
        self.nach(n) <= voll * n as f64 * self.periode
    }

    /// the step for what the pictures cost: a longer one soon when they do not fit, a shorter one as soon as it has fitted for a while.  (Only for what
    /// they cost: a loop that wakes late gets no more done with fewer pictures, it would end at a few a second)
    fn stellen(&mut self) {
        if self.da < WENIGSTENS {
            return;
        }
        let seit = self.uhr - self.seit;
        if !self.passt(self.teiler, VOLL) {
            if self.teiler < MEHR && seit >= if self.versuch { ZURUECK } else { HOCH } {
                // (the shorter step did not hold: the next try waits longer)
                self.geduld = if self.gekuerzt && seit < 4.0 * GEDULD { (2.0 * self.geduld).min(GEDULD_HOECHSTENS) } else { self.geduld };
                let n = (self.teiler + 1..MEHR).find(|n| self.passt(*n, VOLL)).unwrap_or(MEHR);
                (self.teiler, self.seit, self.gekuerzt, self.versuch) = (n, self.uhr, false, false);
            }
            return;
        }
        if seit >= 2.0 * GEDULD_HOECHSTENS {
            self.geduld = GEDULD;
        }
        if seit >= self.geduld {
            // (a GPU that has little to do lowers its clock, and what it draws takes longer than it would: where it alone is a little over, a try)
            let versuch = |n: u32| {
                let (cpu, gpu) = self.teile(n);
                let schritt = n as f64 * self.periode;
                n + 1 == self.teiler && seit >= 4.0 * self.geduld && cpu <= KNAPP * schritt && gpu <= VERSUCH * schritt
            };
            if let Some(n) = (self.mindestens()..self.teiler).find(|n| self.passt(*n, KNAPP) || versuch(*n)) {
                (self.versuch, self.teiler, self.seit, self.gekuerzt) = (!self.passt(n, KNAPP), n, self.uhr, true);
            }
        }
    }

    /// is a picture due now -> the moment it will be seen (us); the next one is then due a step later
    pub fn faellig(&mut self, now: u64) -> Option<u64> {
        let now = now as f64;
        if now < self.uhr {
            // (a clock that jumped back)
            (self.da, self.hin, self.seit) = (0, 0, now);
        }
        self.uhr = now;
        self.teiler = self.teiler.max(self.mindestens());
        let fertig = now + self.vorlauf();
        let schritt = self.teiler as f64 * self.periode;
        if self.ziel == 0.0 || self.ziel > now + 8.0 * schritt + 1e5 {
            // (the first one, or a clock that jumped)
            (self.ziel, self.letzte) = (self.ab(fertig), 0.0);
        }
        // (the window's loop counts in ms: one that comes within the ms before is in time)
        if fertig + 1_000.0 < self.ziel {
            return None;
        }
        let mut t = self.bei(self.ziel);
        if now + self.dauer() > t {
            // (too late for it: the next refresh it can still reach; and the next ones are begun a little earlier)
            t = self.ab(now + self.dauer());
            self.frueher();
        } else {
            self.luft -= 0.002 * (self.luft - LUFT);
        }
        // (never two pictures for one refresh)
        if t < self.letzte + 0.5 * self.periode {
            t = self.bei(self.letzte + self.periode);
        }
        self.letzte = t;
        self.stellen();
        self.ziel = t + self.teiler as f64 * self.periode;
        Some(t as u64)
    }

    /// ms until the window should look again (1 ..= 50)
    pub fn warten(&self, now: u64) -> u32 {
        let in_us = self.ziel - self.vorlauf() - now as f64;
        (in_us / 1000.0).clamp(1.0, 50.0) as u32
    }
}

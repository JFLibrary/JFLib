// ruhe_maus -- (2026-12-21, the round "Flimmern beim Umsehen") the player's mouse as data, for ruhe_fenster.rs: a hand that turns the
// view, the mouse's reports, the moments the window begins its pictures and those they are seen at.  No system input: numbers.
//
//   Hand          the angle a hand has turned to at a time: so many degrees a second to the right in the mean, uneven as a hand is (three
//                 slow waves of a fixed seed on its speed, up and down a little); the same at every rate of pictures and reports
//   Maus          a mouse that reports it so many times a second in whole counts, each count the angle the game gives it (app.rs:
//                 DREH_ZAEHLER, the user's speed of 60 %)
//   bildzeiten    when the window begins its pictures and when they are seen, played with the window's own Takt (takt.rs): a display of
//                 165 Hz (55 and 82.5 pictures a second; 72: 144 Hz, 80: 240 Hz), the town's costs, a loop that every report wakes
//   schritte      game2 --ruhe DIR --ruhe-teil fenster-schritte: how even the camera's steps are from picture to picture.  The view of
//                 each picture against the hand's own angle at the moment the picture is seen, less one constant delay (the one that fits
//                 best; it is printed): what is left is unevenness, in pixels in the middle of 1080 lines, for something far away
//                 (the angle alone), and up and down for the ground 3 m before the eye and 1.6 m under it: the camera's pivot is the
//                 figure's shoulder and goes round the figure with the view; where it is not the one of the picture's angle, the eye is too
//                 near or too far.  An eye that follows the ground sees the difference of two pictures of it as a jump

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::spiel::Eingabe;
use physics::Vec3;

use crate::bilder::Studio;
use crate::out;
use crate::takt::Takt;

/// the angle of a mouse's count: the game's at a speed of 60 % (the user's)
const ZAEHLER: f64 = crate::app::DREH_ZAEHLER * 0.6;
/// pixels per radian in the middle of a picture of 1080 lines with the game's field of view
pub const PIXEL: f64 = 1037.3;

/// a hand that turns the view
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// degrees a second to the right, in the mean
    pub grad: f64,
    /// how uneven (0: as a machine, 1: as a hand)
    pub uneben: f64,
}

/// the waves on a hand's speed: how often a second, how much of the speed, where they begin
const WELLEN: [[f64; 3]; 3] = [[0.6, 0.22, 0.7], [1.7, 0.18, 2.9], [3.9, 0.10, 5.1]];

impl Hand {
    /// the angle turned since the time 0 (rad: right, down)
    pub fn winkel(&self, t: f64) -> [f64; 2] {
        let tau = core::f64::consts::TAU;
        let mut s = t;
        let mut hoch = 0.0;
        for [f, a, p] in WELLEN {
            let (w, u) = (tau * f, self.uneben * a);
            s += u / w * (physics::math::sincos(p).1 - physics::math::sincos(w * t + p).1);
            hoch += 0.12 * u / w * (physics::math::sincos(0.7 * w * t + p).0 - physics::math::sincos(p).0);
        }
        let r = self.grad * core::f64::consts::PI / 180.0;
        [r * s, r * hoch]
    }
}

/// a mouse in a hand
pub struct Maus {
    hand: Hand,
    /// reports a second
    melde: f64,
    /// the reports so far, the counts so far
    n: u64,
    gesamt: [i64; 2],
}

fn runden(x: f64) -> i64 {
    if x >= 0.0 { (x + 0.5) as i64 } else { -((0.5 - x) as i64) }
}

impl Maus {
    pub fn neu(hand: Hand, melde: f64) -> Maus {
        Maus { hand, melde, n: 0, gesamt: [0; 2] }
    }

    /// what the reports up to the time t (s) say since the last call (rad: right, down)
    pub fn bis(&mut self, t: f64) -> (f64, f64) {
        // (the first report 0.37 of a report's time after 0)
        let n = (t * self.melde - 0.37).max(-1.0) + 1.0;
        self.n = self.n.max(n as u64);
        if self.n == 0 {
            return (0.0, 0.0);
        }
        let w = self.hand.winkel(((self.n - 1) as f64 + 0.37) / self.melde);
        let neu = [runden(w[0] / ZAEHLER), runden(w[1] / ZAEHLER)];
        let d = [neu[0] - self.gesamt[0], neu[1] - self.gesamt[1]];
        self.gesamt = neu;
        (d[0] as f64 * ZAEHLER, d[1] as f64 * ZAEHLER)
    }
}

/// a picture: begun, seen (s)
#[derive(Clone, Copy, Debug, Default)]
pub struct Bildzeit {
    pub beginn: f64,
    pub zeigt: f64,
}

struct Zufall(u32);

impl Zufall {
    /// 0 ..< 1
    fn zahl(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / 4_294_967_296.0
    }
}

/// `n` pictures at `rate` a second as the window's Takt gives them, the loop woken by every report of the mouse; the display's rate is
/// the least of the usual ones that is a multiple of it.  The first ones, in which the Takt learns the costs, are left out; the first
/// picture given is seen at 0.1 s
pub fn bildzeiten(rate: f64, melde: f64, n: usize) -> Vec<Bildzeit> {
    let hz = [165.0, 144.0, 240.0, 120.0, 60.0].into_iter().find(|h: &f64| { let k = h / rate; (k - (k + 0.5) as u64 as f64).abs() < 0.01 }).unwrap_or(rate);
    let periode = 1e6 / hz;
    let mut takt = Takt::default();
    takt.grenze(rate + 0.5);
    let mut z = Zufall(0x51F1_5E3D);
    let (mut t, mut gpu_frei) = (10_000.0f64, 0.0f64);
    let mut fertig: Vec<f64> = Vec::new();
    let mut b: Vec<Bildzeit> = Vec::new();
    let mut anzeige = 0.0;
    const LERNEN: usize = 120;
    while b.len() < n + LERNEN {
        if t >= anzeige {
            anzeige = t + 500_000.0;
            takt.anzeige(periode, 1_000.0 + periode);
        }
        if let Some(s) = takt.faellig(t as u64) {
            b.push(Bildzeit { beginn: t * 1e-6, zeigt: s as f64 * 1e-6 });
            let (cpu, gpu) = (3_000.0 * (1.0 + 0.3 * (z.zahl() - 0.5)), 7_000.0 * (1.0 + 0.3 * (z.zahl() - 0.5)));
            let ab = t + cpu;
            let frei = if fertig.len() >= 2 { fertig[fertig.len() - 2] } else { 0.0 };
            gpu_frei = ab.max(gpu_frei) + gpu;
            fertig.push(gpu_frei);
            takt.gebraucht(cpu, gpu);
            t = ab.max(frei) + 60.0;
            continue;
        }
        // (the timer, or the next report; a wake-up takes a moment)
        let uhr = t + takt.warten(t as u64) as f64 * 1_000.0;
        let k = (t * 1e-6 * melde) as u64 + 1;
        let maus = k as f64 / melde * 1e6;
        t = uhr.min(maus.max(t + 20.0)) + 30.0 + 90.0 * z.zahl();
    }
    let b = b.split_off(LERNEN);
    let von = b[0].zeigt - 0.1;
    b.into_iter().map(|x| Bildzeit { beginn: x.beginn - von, zeigt: x.zeigt - von }).collect()
}

/// what the steps of a row of values are beside even ones: the root mean square and the largest
fn ungleich(v: &[f64]) -> (f64, f64) {
    let (mut s, mut g) = (0.0, 0.0f64);
    for w in v.windows(2) {
        let d = (w[1] - w[0]).abs();
        s += d * d;
        g = g.max(d);
    }
    (physics::math::sqrt(s / (v.len().max(2) - 1) as f64), g)
}

/// game2 --ruhe DIR --ruhe-teil fenster-schritte (see the module's head)
pub fn schritte(st: &mut Studio, raten: &[f64]) -> Result<(), String> {
    out("  Kamera von Bild zu Bild, neben der Bewegung der Hand (Pixel in der Bildmitte; 1080 Zeilen):\n");
    for &rate in raten {
        for melde in [1000.0, 500.0, 125.0] {
            for (grad, vor) in [(10.0, 0.0), (30.0, 0.0), (90.0, 0.0), (30.0, 1.0)] {
                let hand = Hand { grad, uneben: 1.0 };
                let mut maus = Maus::neu(hand, melde);
                let zeiten = bildzeiten(rate, melde, (4.0 * rate) as usize);
                st.s.figur = physics::CharacterState::new(Vec3::new(-262.0, -0.15, -10.0));
                st.s.kamera_setzen();
                for _ in 0..30 {
                    st.s.tick(&Eingabe::default());
                }
                let gier0 = st.s.kamera.yaw;
                let mut f = crate::ruhe_fenster::Fenster::neu(&st.s);
                let e = Eingabe { vor, ..Eingabe::default() };
                // (per picture: the angle turned; how far the eye is before its place for that angle, along the ground)
                let (mut winkel, mut punkt): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
                let mut alt = zeiten[0].zeigt;
                let mut gedreht = 0.0;
                let mut letzte = gier0;
                for z in &zeiten {
                    f.bild(st, z.zeigt - alt, maus.bis(z.beginn), &e);
                    alt = z.zeigt;
                    let v = st.sz.bild.ansicht;
                    let gier = physics::math::atan2(-v.forward.x, -v.forward.z);
                    gedreht -= game::camera::wrap_angle(gier - letzte);
                    letzte = gier;
                    winkel.push(gedreht);
                    // (the pivot: the eye put forward again by the arm's length; its part along the view, from the figure)
                    let vorn = Vec3::new(v.forward.x, 0.0, v.forward.z).try_normalize().unwrap_or(Vec3::Z);
                    let figur = st.sz.bild.figur.map_or(Vec3::ZERO, |b| b.ort);
                    punkt.push((f.drehpunkt() - figur).dot(vorn));
                }
                // (the delay that fits best, to a quarter of a millisecond; the first tenth of a second left out)
                let ab = (0.3 * rate) as usize;
                let rest = |l: f64| -> Vec<f64> { zeiten.iter().zip(&winkel).skip(ab).map(|(z, w)| w - hand.winkel(z.zeigt - l)[0]).collect() };
                let streuung = |v: &[f64]| { let m = v.iter().sum::<f64>() / v.len() as f64; v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64 };
                let l = (0..400).map(|k| k as f64 * 0.00025).min_by(|a, b| streuung(&rest(*a)).total_cmp(&streuung(&rest(*b)))).unwrap_or(0.0);
                let r = rest(l);
                let fern: Vec<f64> = r.iter().map(|x| x * PIXEL).collect();
                // (a point 3 m before the eye and 1.6 m under it: the eye a metre nearer, the point PIXEL * 1.6 / 9 pixels lower)
                let nah: Vec<f64> = punkt[ab..].iter().map(|p| p * PIXEL * 1.6 / 9.0).collect();
                let (a, b) = (ungleich(&fern), ungleich(&nah));
                let beginn: Vec<f64> = zeiten.iter().skip(ab).map(|z| (z.zeigt - z.beginn) * 1000.0).collect();
                let (lo, hi) = beginn.iter().fold((f64::INFINITY, 0.0f64), |m, &x| (m.0.min(x), m.1.max(x)));
                out(&format!("    {rate} Bilder/s, Maus {melde:.0} Hz, {grad:.0} Grad/s{}: {:.1} Pixel je Bild; um {:.2} ungleich (größter {:.2}), der Boden vor den Füßen auf und ab {:.2} ({:.2}); {:.1} ms hinter der Hand; begonnen {lo:.1} bis {hi:.1} ms vor dem Zeigen\n",
                             if vor > 0.0 { " im Gehen" } else { "" }, grad * core::f64::consts::PI / 180.0 * PIXEL / rate, a.0, a.1, b.0, b.1, l * 1000.0));
            }
        }
    }
    Ok(())
}

// ruhe_fenster -- (2026-12-18, the fix round after engine wave 1: the user still sees the ground, the tram's roof and the window bars
// flicker in the window, ruhe.rs' places said the picture was as calm as before)
// game2 --ruhe DIR --ruhe-teil fenster | fenster-ursachen: the calm of the picture as the window draws it, offscreen
//
//   What ruhe.rs' places leave out: they draw a straight walk with even steps of 2.5 cm, the scene's clock stands (clouds and their
//   shadows do not move), no people, no traffic, no tram, no smoke.  The window (app.rs, App2::bild; takt.rs) ticks the game 60 times a
//   second and shows 72 or 80 pictures a second, each between two ticks: the figure, its camera (the pivot and the arm interpolated, the
//   turn taken back by the rest of the tick), the people, the vehicles and the tram, and the scene's clock running with the ticks.  Here a
//   game in the whole town with its life is driven exactly so, offscreen, by a clock that gives every picture 1 / rate seconds.
//
//   A place is walked (the game's own camera behind the figure) or seen from a fixed eye (the tram at its stop, passing by).  A run:
//   VORLAUF pictures for the history to settle, then the measured ones.  Every picture's state (the Bild and the scene's clock) is kept,
//   so that the same pictures can be drawn again: with a part switched off (fenster-ursachen), and as their reference (36 samples a
//   pixel, ruhe.rs' way).  The smoke is a simulation on the GPU that cannot be drawn twice: it is in the first run only (the window's
//   picture), the others go without it; what it adds is the first run against the second.
//
//   The neighbouring frames of a pixel are taken where its surface lies in them: its point from the depth (of the reference) moved into
//   the other frame's camera; on the tram, with the tram's own motion.  A pixel whose surface is not there in a neighbour (its depth
//   there differs: something moved before it, it came out from behind something) does not count for that frame.  Two numbers, as in
//   ruhe.rs: the flicker beside the reference (|E(t-1) - 2 E(t) + E(t+1)| / 2 of the error E, after a blur of one pixel), and the
//   picture's own ("auf der Fläche": the same of the picture itself), each over all pixels that count and over the ground's alone
//   (points less than 25 cm over the feet).  DIR gets per place a frame, the flicker as a picture (black 0, white 16 steps and more), and
//   a strip of STREIFEN frames of the window's run (--ruhe-streifen ganz: the whole picture smaller, else the part around the middle).
//
//   --ruhe-rate 72,80      the pictures a second (each of them a run of its own; default both)
//   --nur NAME,..          some of the places (fenster: alle; fenster-ursachen: hohe_strasse, gasse, markt_boden, bahn_steht)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::camera::{basis, wrap_angle, View};
use game2_core::gang::Gangwerk;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt::{self, Zellkoerper};
use physics::{Iso, Vec3};
use render3d::Antialias;

use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::out;
use crate::ruhe::{self, Tafel, Weise};
use crate::szene::{licht, Bild, LebenBild, Moment, Ort, Tageszeit, Wetter};

/// pictures for the history to settle, measured (two more at the ends), in the strip
const VORLAUF: usize = 36;
const BILDER: usize = 12;
const STREIFEN: usize = 60;

/// how a place is seen
#[derive(Clone, Copy, Debug)]
enum Kamera {
    /// the figure stands at `fuss` and walks (vor) towards `ziel` with the game's camera behind it
    Spiel { fuss: [f64; 3], ziel: [f64; 3], vor: f64 },
    /// a fixed eye (moving by `weg` metres a second), in the frame of the tram where it stands when the run begins; `mit`: in its frame as it
    /// goes (the eye rides with it)
    Bahn { eye: [f64; 3], ziel: [f64; 3], weg: [f64; 3], mit: bool },
    /// the figure walks towards the smoking chimney nearest to the market, from `abstand` metres away on the ground
    Kamin { abstand: f64 },
    /// the uncle's car drives from `von` towards `nach` (x, z), `ab` metres along when the run begins (two seconds of it before), at
    /// `tempo` m/s; the eye behind it as the game's while driving, or fixed beside the road (eye, target)
    Fahrt { von: [f64; 2], nach: [f64; 2], ab: f64, tempo: f64, seite: Option<([f64; 3], [f64; 3])> },
}

/// what the tram does before a run begins
#[derive(Clone, Copy, Debug, PartialEq)]
enum Warten {
    Nichts,
    /// it stands at the stop "Markt" (and has stood there for a second)
    Halt,
    /// it runs towards the castle and its middle is this far along the line
    Bei(f64),
}

#[derive(Clone, Copy, Debug)]
struct Platz {
    name: &'static str,
    kamera: Kamera,
    warten: Warten,
    abend: bool,
    /// the view turns so fast to the right (degrees a second), as a player's mouse turns it
    dreh: f64,
}

const fn gang(name: &'static str, fuss: [f64; 3], ziel: [f64; 3], abend: bool) -> Platz {
    Platz { name, kamera: Kamera::Spiel { fuss, ziel, vor: 1.0 }, warten: Warten::Nichts, abend, dreh: 0.0 }
}

const fn dreh(name: &'static str, fuss: [f64; 3], ziel: [f64; 3], vor: f64, dreh: f64) -> Platz {
    Platz { name, kamera: Kamera::Spiel { fuss, ziel, vor }, warten: Warten::Nichts, abend: false, dreh }
}

/// ruhe.rs' eight places walked by the figure (its feet where their eye was), the ground of the market, facades with many windows at 10 to
/// 40 m, the tram: at its stop at the market seen from the pavement by its front platform (as in the user's picture of 18 Dec), the same
/// walking past it, and passing by on its way to the bridge
const PLAETZE: [Platz; 22] = [
    gang("hohe_strasse", [-285.0, -0.15, -12.0], [-400.0, 4.0, -1.0], false),
    gang("kirche", [-285.0, -0.15, -2.0], [-200.0, 9.0, -75.0], false),
    gang("bruecke", [-235.0, -0.15, -14.0], [-100.0, 6.0, -42.0], false),
    gang("ferne_daecher", [-258.0, -0.15, -22.0], [-420.0, 12.0, 40.0], false),
    gang("draehte", [-300.0, -0.15, -10.5], [-370.0, 11.0, -4.5], false),
    gang("schaufenster", [-285.0, -0.15, 4.0], [-272.0, 2.4, 14.5], false),
    gang("gasse", [-304.8, -0.15, 22.0], [-316.0, 3.0, 70.0], false),
    gang("abend", [-250.0, -0.15, -9.0], [-340.0, 5.0, -14.0], true),
    gang("markt_boden", [-240.0, -0.15, -30.0], [-262.0, -0.2, -8.0], false),
    gang("fassaden_nah", [-262.0, -0.15, -2.0], [-284.0, 4.5, 16.0], false),
    gang("fassaden_weit", [-224.0, -0.15, -24.0], [-330.0, 6.0, -8.0], false),
    // (the view turned by the mouse: walking, standing)
    dreh("hohe_strasse_dreh", [-285.0, -0.15, -12.0], [-400.0, 4.0, -20.0], 1.0, 20.0),
    dreh("markt_dreh", [-262.0, -0.15, -10.0], [-300.0, 3.0, -30.0], 0.0, 30.0),
    // (the smoke: the fountain's splashes, a chimney's smoke over the roofs)
    gang("brunnen", [-253.5, -0.15, -23.5], [-262.0, 0.6, -30.0], false),
    Platz { name: "kamin", kamera: Kamera::Kamin { abstand: 24.0 }, warten: Warten::Nichts, abend: false, dreh: 0.0 },
    // (dust: the car on the gravel road to Erlenried, the eye behind it, and beside the road as it goes by (t_rauch.rs' strasse))
    Platz { name: "staub_hinterher", kamera: Kamera::Fahrt { von: [100.0, -45.0], nach: [140.0, 150.0], ab: 60.0, tempo: 9.0, seite: None }, warten: Warten::Nichts, abend: false, dreh: 0.0 },
    Platz { name: "staub_seite", kamera: Kamera::Fahrt { von: [100.0, -45.0], nach: [140.0, 150.0], ab: 118.0, tempo: 9.0, seite: Some(([123.0, 1.9, 62.0], [129.0, 1.0, 90.0])) }, warten: Warten::Nichts, abend: false, dreh: 0.0 },
    // (the tram's frame, bahn_masse.jfs: +z towards the castle, +x to the left seen that way, the platform's rail ends at z = 4.1, the roof over
    // it at 4.2, 2.96 m up)
    Platz { name: "bahn_steht", kamera: Kamera::Bahn { eye: [2.6, 1.35, 5.4], ziel: [0.2, 2.6, 3.4], weg: [0.0; 3], mit: false }, warten: Warten::Halt, abend: false, dreh: 0.0 },
    Platz { name: "bahn_steht_gehen", kamera: Kamera::Bahn { eye: [3.0, 1.6, 9.0], ziel: [0.6, 2.3, 4.0], weg: [0.0, 0.0, -1.4], mit: false }, warten: Warten::Halt, abend: false, dreh: 0.0 },
    Platz { name: "bahn_faehrt", kamera: Kamera::Bahn { eye: [5.5, 1.6, 14.0], ziel: [0.0, 2.0, 11.0], weg: [0.0; 3], mit: false }, warten: Warten::Bei(536.0), abend: false, dreh: 0.0 },
    // (slowly into the stop, the eye standing; and riding with it on its way to the bridge, as on its platform: on the screen it stands)
    Platz { name: "bahn_kommt", kamera: Kamera::Bahn { eye: [2.6, 1.35, 9.0], ziel: [0.2, 2.6, 6.5], weg: [0.0; 3], mit: false }, warten: Warten::Bei(442.0), abend: false, dreh: 0.0 },
    Platz { name: "bahn_mit", kamera: Kamera::Bahn { eye: [2.6, 1.35, 5.4], ziel: [0.2, 2.6, 3.4], weg: [0.0; 3], mit: true }, warten: Warten::Bei(500.0), abend: false, dreh: 0.0 },
];

/// what a run switches off (fenster-ursachen); all false: the picture as the game draws it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Aus {
    wolken: bool,
    wolkenschatten: bool,
    nebel: bool,
    luft: bool,
    fern: bool,
    ao: bool,
    weich: bool,
    schatten: bool,
    /// the scene's clock stands at the first picture's
    uhr: bool,
    /// no people, no vehicles, no tram
    leben: bool,
}

/// the game driven as the window drives it
struct Fenster {
    vorher: Moment,
    jetzt: Moment,
    leben: [LebenBild; 2],
    gang: Gangwerk,
    leute: Vec<Gangwerk>,
    akku: f64,
    /// (S36) what the last tick turned the camera by: the picture takes it back by the rest of the tick
    rest: [f64; 2],
}

impl Fenster {
    fn neu(s: &Spiel) -> Fenster {
        let m = Moment::von(s);
        Fenster { vorher: m, jetzt: m, leben: [LebenBild::von(s), LebenBild::von(s)], gang: Gangwerk::default(), leute: vec![Gangwerk::default(); s.leute.len()], akku: 0.0, rest: [0.0; 2] }
    }

    /// the next picture `dt` seconds after the last one, as App2::frame and App2::bild make it
    fn bild(&mut self, st: &mut Studio, dt: f64, e: &Eingabe) {
        self.akku += dt;
        let mut n = 0;
        while self.akku >= DT && n < 8 {
            let soll = st.s.kamera;
            st.s.tick(e);
            self.rest = [wrap_angle(st.s.kamera.yaw - soll.yaw), st.s.kamera.pitch - soll.pitch];
            self.vorher = self.jetzt;
            self.jetzt = Moment::von(&st.s);
            self.leben.swap(0, 1);
            self.leben[1] = LebenBild::von(&st.s);
            self.akku -= DT;
            n += 1;
        }
        if n == 8 {
            self.akku = 0.0;
        }
        let s = &st.s;
        let k = (self.akku / DT).clamp(0.0, 1.0);
        let takt = st.sz.gang_takt().clone();
        self.gang.step(&takt, if s.modus == Modus::ZuFuss { s.tempo() } else { 0.0 }, dt);
        self.gang.fliegt(s.modus == Modus::ZuFuss && s.luft > 2, dt);
        for g in self.leute.iter_mut() {
            g.step(&takt, 0.0, dt);
        }
        let (a, b) = (self.vorher, self.jetzt);
        let bild = &mut st.sz.bild;
        bild.setzen(s, &a, &b, k, self.gang, &self.leute);
        bild.leben = LebenBild::zwischen(&self.leben[0], &self.leben[1], k);
        let mut kam = s.kamera;
        kam.yaw -= self.rest[0] * (1.0 - k);
        kam.pitch -= self.rest[1] * (1.0 - k);
        kam.look(0.0, 0.0);
        let (forward, _, up) = basis(kam.yaw, kam.pitch);
        bild.ansicht = View { eye: a.ziel.lerp(b.ziel, k) - forward * (a.arm + (b.arm - a.arm) * k), forward, up };
    }
}

/// a game in the whole town with its life, as App2::neues_spiel begins one (the collision of every block from the scene's streamer)
fn spiel_mit_leben(st: &Studio, abend: bool) -> Result<Spiel, String> {
    let w = st.sz.welt.clone().ok_or("keine gebackene Welt")?;
    let orte = st.s.orte.clone();
    if !w.ganze_stadt(&orte) || !w.hat_modell("bahn") {
        return Err(String::from("das Leben der Stadt braucht die ganze Stadt (--welt build/game2-stadt)"));
    }
    let innen = crate::welt::Innen::aus(&w.werkstatt, &orte)?;
    let mut s = Spiel::neu(orte.clone(), Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), &innen.nutz);
    welt::statisch(&mut s.sim, &innen.pos, &innen.idx).ok_or("die Möbel der Werkstatt: kein gültiges Netz")?;
    welt::grenzen_bei(&mut s.sim, w.grenze(&orte));
    for [x0, z0, x1, z1] in w.luecken() {
        welt::kiste(&mut s.sim, Vec3::new(x0, -1.3, z0), Vec3::new(x1, -0.3, z1));
    }
    s.einrichten(Arc::new(game2_core::geraete::Daten::eingebaut()?));
    s.beleben();
    if let Some(l) = s.leben.as_mut() {
        l.verkehr.tageszeit(abend);
        l.passanten.phase = if abend { game2_core::passanten::Phase::Abend } else { game2_core::passanten::Phase::Morgen };
    }
    let mut zk = Zellkoerper::neu();
    crate::app::beginnen(&st.sz, &mut zk, &mut s.sim);
    Ok(s)
}

/// a picture's state: what Szene::prepare draws from (the Bild, the scene's clock)
#[derive(Clone)]
struct Zustand {
    bild: Bild,
    uhr: (f64, f64),
}

/// a run of a place: every picture's state, the measured ones' grey (steps of 255) and the first of them, the strip's parts
struct Lauf {
    zustaende: Vec<Zustand>,
    grau: Vec<Vec<f32>>,
    bild: Vec<u8>,
    streifen: Vec<Vec<u8>>,
    /// the height of the feet (the ground's)
    boden: f64,
}

fn g(e: gpu::GpuError) -> String {
    format!("{e}")
}

/// the tram's placement in a picture's state
fn bahn_lage(b: &Bild) -> Option<Iso> {
    b.leben.verkehr.bahn.as_ref().map(|x| x.lage)
}

/// the place's view at the time t (s) of its run, in the frame of the tram `lage` (where it stands when the run begins; or in the picture now)
fn fest(k: &Kamera, lage: &Iso, jetzt: Option<Iso>, t: f64) -> Option<View> {
    let Kamera::Bahn { eye, ziel, weg, mit } = *k else { return None };
    let lage = if mit { jetzt.as_ref().unwrap_or(lage) } else { lage };
    let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
    let d = v(weg) * t;
    Some(ansicht(lage.transform_point(v(eye) + d), lage.transform_point(v(ziel) + d)))
}

/// the car of a drive at the time t (s) of its run, and the view of it
fn fahrt(k: &Kamera, t: f64) -> Option<(Iso, View)> {
    let Kamera::Fahrt { von, nach, ab, tempo, seite } = *k else { return None };
    let (a, b) = (Vec3::new(von[0], 0.0, von[1]), Vec3::new(nach[0], 0.0, nach[1]));
    let weg = (b - a).normalize_or_zero();
    let p = a + weg * (ab + tempo * t);
    let auto = Iso::new(p + Vec3::new(0.0, game2_core::spiel::AUTO_HOCH + 2.0 * game2_core::verkehr::FAHRBAHN, 0.0), physics::Quat::from_axis_angle(Vec3::Y, physics::math::atan2(-weg.x, -weg.z)));
    let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
    let sicht = match seite {
        Some((e, z)) => ansicht(v(e), v(z)),
        None => ansicht(p - weg * 7.0 + Vec3::new(0.0, 2.3, 0.0), p + weg * 20.0 + Vec3::new(0.0, 0.6, 0.0)),
    };
    Some((auto, sicht))
}

/// the place's view (and car) at the time t of its run
fn setzen_fest(st: &mut Studio, k: &Kamera, lage: &Iso, t: f64) {
    if let Some(v) = fest(k, lage, bahn_lage(&st.sz.bild), t) {
        st.sz.bild.ansicht = v;
    }
    if let Some((auto, v)) = fahrt(k, t) {
        st.sz.bild.auto = auto;
        st.sz.bild.ansicht = v;
    }
}

/// the scene of a run's pictures as the game sets it, or with parts switched off (and their reference: no anti-aliasing, 36 samples); the
/// smoke only in the window's run (`rauch`)
fn stellen(st: &mut Studio, w: &Weise, aus: &Aus, rauch: bool) -> Result<(), String> {
    ruhe::stellen(st, w)?;
    let q = st.sz.quality().ok_or("keine Szene")?;
    st.sz.rauch_fein(if rauch { q.smoke } else { None }).map_err(g)?;
    let zeit = st.sz.bild.zeit;
    let s = st.sz.scene_mut().ok_or("keine Szene")?;
    if aus.wolken || aus.wolkenschatten || aus.nebel {
        let mut l = licht(Ort::Stadt, zeit, Wetter::Klar).luft;
        if aus.wolken {
            l.clouds = None;
        }
        if let Some(c) = l.clouds.as_mut().filter(|_| aus.wolkenschatten) {
            c.shadow = 0.0;
        }
        if aus.nebel {
            l.fog = None;
        }
        s.set_air(Some(&l.for_class(q.class))).map_err(g)?;
    }
    if aus.luft {
        s.set_air(None).map_err(g)?;
    }
    if aus.ao {
        s.set_ao(None).map_err(g)?;
    }
    if aus.weich {
        s.set_soft_shadows(None).map_err(g)?;
    }
    if aus.schatten {
        s.set_shadows(None).map_err(g)?;
    }
    Ok(())
}

/// the cells around an eye in the picture, every texture up; then nothing comes or goes any more (Szene::halt)
fn hin(st: &mut Studio, eye: Vec3, v: View) -> Result<(), String> {
    st.sz.halt = false;
    st.sz.bild.ansicht = v;
    for _ in 0..4000 {
        st.sz.streamen(eye);
        st.zeichnen()?;
        if st.sz.alles_da(eye) {
            st.sz.halt = true;
            return Ok(());
        }
    }
    Err(String::from("die Zellen um den Ort kommen nicht"))
}

/// a part of a picture (sw x sh around the fractions m of its size)
fn teil(img: &[u8], w: u32, h: u32, sw: u32, sh: u32, m: [f32; 2]) -> Vec<u8> {
    let x0 = ((m[0] * w as f32) as u32).saturating_sub(sw / 2).min(w - sw);
    let y0 = ((m[1] * h as f32) as u32).saturating_sub(sh / 2).min(h - sh);
    let mut t = Vec::with_capacity((sw * sh * 4) as usize);
    for y in 0..sh {
        let a = (((y0 + y) * w + x0) * 4) as usize;
        t.extend_from_slice(&img[a..a + (sw * 4) as usize]);
    }
    t
}

/// a picture made smaller by an integer factor (the mean of each square, in sRGB codes: only to look at)
fn kleiner(img: &[u8], w: u32, h: u32, f: u32) -> Vec<u8> {
    let (kw, kh) = (w / f, h / f);
    let mut o = vec![0u8; (kw * kh * 4) as usize];
    for y in 0..kh {
        for x in 0..kw {
            let mut s = [0u32; 3];
            for j in 0..f {
                for i in 0..f {
                    let p = (((y * f + j) * w + x * f + i) * 4) as usize;
                    for c in 0..3 {
                        s[c] += img[p + c] as u32;
                    }
                }
            }
            let q = ((y * kw + x) * 4) as usize;
            for c in 0..3 {
                o[q + c] = (s[c] / (f * f)) as u8;
            }
            o[q + 3] = 255;
        }
    }
    o
}

/// the strip's part of a picture: the part around the middle, or (--ruhe-streifen ganz) the whole picture a third as large
fn streifen_teil(img: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    if crate::arg("--ruhe-streifen").as_deref() == Some("ganz") {
        return (kleiner(img, w, h, 3), w / 3, h / 3);
    }
    let (sw, sh) = (w / 6, h / 6);
    (teil(img, w, h, sw, sh, [0.5, 0.5]), sw, sh)
}

/// the window's run of a place at `rate` pictures a second: the tram waited for, the figure or the eye set, its cells in, then VORLAUF and
/// the measured pictures (and the strip's), each read back
fn laufen(st: &mut Studio, p: &Platz, rate: f64, streifen: bool) -> Result<Lauf, String> {
    let zeit = if p.abend { Tageszeit::Abend } else { Tageszeit::Morgen };
    st.bild(zeit);
    st.sz.bild.figur = None;
    st.s = spiel_mit_leben(st, p.abend)?;
    // the tram where it has to be (the game goes on without pictures; the figure stands at the start)
    let ruhig = Eingabe::default();
    let mut gestanden = 0;
    for n in 0..60 * 240 {
        let ok = match (p.warten, st.s.leben.as_ref()) {
            (Warten::Nichts, _) => true,
            (_, None) => return Err(String::from("keine Straßenbahn")),
            (Warten::Halt, Some(l)) => {
                let halt = matches!(l.bahn.phase, game2_core::bahn::Phase::Halt(_)) && l.bahn.linie.halte.get(l.bahn.ziel).is_some_and(|h| h.name == "Markt");
                gestanden = if halt { gestanden + 1 } else { 0 };
                gestanden > 60
            }
            (Warten::Bei(s), Some(l)) => l.bahn.richtung > 0 && l.bahn.s >= s,
        };
        if ok {
            if n > 0 {
                out(&format!("    ({} s gewartet, bis die Bahn da ist)\n", n / 60));
            }
            break;
        }
        st.s.tick(&ruhig);
    }
    let lage = st.s.leben.as_ref().map_or(Iso::IDENTITY, |l| l.bahn.lage(l.bahn.s));
    // (a chimney: the figure where it sees it)
    let kamera = match p.kamera {
        Kamera::Kamin { abstand } => {
            let markt = Vec3::new(-262.0, 0.0, -14.0);
            let flach = |p: Vec3| (Vec3::new(p.x, 0.0, p.z) - markt).length();
            let k = crate::stadtrauch::rauchende().into_iter().min_by(|a, b| flach(*a).total_cmp(&flach(*b))).ok_or("kein Schornstein raucht")?;
            let zu = (markt - Vec3::new(k.x, 0.0, k.z)).normalize_or_zero() * abstand;
            Kamera::Spiel { fuss: [k.x + zu.x, -0.15, k.z + zu.z], ziel: [k.x, k.y + 2.0, k.z], vor: 0.6 }
        }
        k => k,
    };
    let (eingabe, boden) = match kamera {
        Kamera::Spiel { fuss, ziel, vor } => {
            st.s.figur = physics::CharacterState::new(Vec3::new(fuss[0], fuss[1], fuss[2]));
            st.s.kamera_setzen();
            let (gier, nick) = st.s.blick_auf(Vec3::new(ziel[0], ziel[1], ziel[2]));
            (st.s.kamera.yaw, st.s.kamera.pitch, st.s.gier) = (gier, nick, gier);
            st.s.kamera_setzen();
            // (a few ticks standing: the figure settles on the ground, the camera's arm and pivot take their places)
            for _ in 0..30 {
                st.s.tick(&ruhig);
            }
            (Eingabe { vor, blick_x: p.dreh * core::f64::consts::PI / 180.0 * DT, ..Eingabe::default() }, st.s.figur.position.y)
        }
        Kamera::Fahrt { .. } => (ruhig, 0.0),
        _ => (ruhig, lage.pos.y),
    };
    let mut f = Fenster::neu(&st.s);
    // (the first picture where the run begins: its cells)
    // (a drive begins two seconds early: the dust behind the car is there)
    let dt = 1.0 / rate;
    let vorspiel = if matches!(p.kamera, Kamera::Fahrt { .. }) { (2.0 * rate) as usize } else { 0 };
    f.bild(st, 0.0, &eingabe);
    setzen_fest(st, &p.kamera, &lage, -(vorspiel as f64) * dt);
    let v0 = st.sz.bild.ansicht;
    hin(st, v0.eye, v0)?;
    stellen(st, &ruhe::jetzt(st), &Aus::default(), true)?;
    st.sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
    let (w, h) = (st.off.w, st.off.h);
    let n = VORLAUF + if streifen { STREIFEN.max(BILDER + 2) } else { BILDER + 2 };
    let mut lauf = Lauf { zustaende: Vec::new(), grau: Vec::new(), bild: Vec::new(), streifen: Vec::new(), boden };
    for j in 0..vorspiel + n {
        f.bild(st, if j == 0 { 0.0 } else { dt }, &eingabe);
        setzen_fest(st, &p.kamera, &lage, (j as f64 - vorspiel as f64) * dt);
        let Some(i) = j.checked_sub(vorspiel) else {
            st.zeichnen()?;
            continue;
        };
        let messen = i >= VORLAUF && i < VORLAUF + BILDER + 2;
        let img = if i >= VORLAUF { Some(st.bild_lesen(0)?) } else {
            st.zeichnen()?;
            None
        };
        lauf.zustaende.push(Zustand { bild: st.sz.bild.clone(), uhr: st.sz.uhr() });
        if let Some(img) = img {
            if messen {
                lauf.grau.push(ruhe::grau_bild(&img));
            }
            if i == VORLAUF {
                lauf.bild = img.clone();
            }
            if streifen && i < VORLAUF + STREIFEN {
                lauf.streifen.push(streifen_teil(&img, w, h).0);
            }
        }
    }
    Ok(lauf)
}

/// a picture of a kept state drawn again (the scene's clock as then, or `uhr`)
fn zustand_setzen(st: &mut Studio, z: &Zustand, aus: &Aus, uhr0: (f64, f64)) {
    st.sz.bild = z.bild.clone();
    if aus.leben {
        st.sz.bild.leben = LebenBild { takt: z.bild.leben.takt, ..LebenBild::default() };
        st.sz.bild.leute.clear();
    }
    st.sz.uhr_stellen(if aus.uhr { (z.uhr.0, uhr0.1) } else { z.uhr });
}

/// the run's pictures drawn again with parts switched off (and without smoke): the measured ones' grey
fn nachspielen(st: &mut Studio, lauf: &Lauf, aus: &Aus, aa: Option<Antialias>) -> Result<Vec<Vec<f32>>, String> {
    let mut w = ruhe::jetzt(st);
    if let Some(a) = aa {
        w.aa = a;
    }
    stellen(st, &w, aus, false)?;
    let fern = st.sz.scene_mut().ok_or("keine Szene")?.far_shadows();
    if aus.fern {
        st.sz.scene_mut().ok_or("keine Szene")?.set_far_shadows(None).map_err(g)?;
    }
    st.sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
    let uhr0 = lauf.zustaende[0].uhr;
    let mut grau = Vec::new();
    for (i, z) in lauf.zustaende.iter().enumerate() {
        zustand_setzen(st, z, aus, uhr0);
        if i >= VORLAUF && i < VORLAUF + BILDER + 2 {
            grau.push(ruhe::grau_bild(&st.bild_lesen(0)?));
        } else if i < VORLAUF {
            st.zeichnen()?;
        } else {
            break;
        }
    }
    if aus.fern {
        st.sz.scene_mut().ok_or("keine Szene")?.set_far_shadows(fern.as_ref()).map_err(g)?;
    }
    Ok(grau)
}

/// the measured pictures' reference (ruhe.rs: 36 samples a pixel, no anti-aliasing, the finest levels): grey and depth, the first as a
/// picture; with `nur_tiefe` the depths alone
fn referenz(st: &mut Studio, t: &Tafel, lauf: &Lauf, aus: &Aus, nur_tiefe: bool) -> Result<(Vec<Vec<f32>>, Vec<Vec<f32>>, Vec<u8>), String> {
    let n = if nur_tiefe { 1 } else { crate::arg("--proben").and_then(|p| p.parse().ok()).unwrap_or(6u32).clamp(1, 16) };
    let w = ruhe::referenz(&ruhe::jetzt(st));
    stellen(st, &w, aus, false)?;
    let mut tiefe = crate::tiefe::Tiefe::new(&st.dev, st.off.w, st.off.h).map_err(g)?;
    let (mut grau, mut tiefen, mut bild) = (Vec::new(), Vec::new(), Vec::new());
    let uhr0 = lauf.zustaende[0].uhr;
    for z in &lauf.zustaende[VORLAUF..VORLAUF + BILDER + 2] {
        zustand_setzen(st, z, aus, uhr0);
        st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
        tiefen.push(tiefe.lesen(&st.dev, &mut st.sz).map_err(g)?);
        if nur_tiefe {
            continue;
        }
        let mut sum: Vec<[f32; 3]> = Vec::new();
        for i in 0..n * n {
            let p = [((i % n) as f64 + 0.5) / n as f64 - 0.5, ((i / n) as f64 + 0.5) / n as f64 - 0.5];
            st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(Some(p));
            let img = st.bild_lesen(0)?;
            if sum.is_empty() {
                sum = vec![[0.0; 3]; img.len() / 4];
            }
            for (s, p) in sum.iter_mut().zip(img.chunks_exact(4)) {
                s[0] += t.lin[p[0] as usize];
                s[1] += t.lin[p[1] as usize];
                s[2] += t.lin[p[2] as usize];
            }
        }
        let f = 1.0 / (n * n) as f32;
        let codes: Vec<[f32; 3]> = sum.iter().map(|s| [t.code(s[0] * f), t.code(s[1] * f), t.code(s[2] * f)]).collect();
        if bild.is_empty() {
            bild = codes.iter().flat_map(|c| [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]).collect();
        }
        grau.push(codes.iter().map(|c| ruhe::grau(c[0], c[1], c[2])).collect());
    }
    st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
    Ok((grau, tiefen, bild))
}

/// a picture's camera on the CPU, as Szene::prepare gives it to render3d (reverse Z: a depth is near / distance along the view)
#[derive(Clone, Copy)]
struct Auge {
    eye: Vec3,
    r: Vec3,
    up: Vec3,
    f: Vec3,
    tx: f64,
    ty: f64,
    near: f64,
}

impl Auge {
    fn von(b: &Bild, w: usize, h: usize) -> Auge {
        let (s, c) = physics::math::sincos(0.5 * b.fov);
        let ty = s / c;
        Auge { eye: b.ansicht.eye, r: b.ansicht.right(), up: b.ansicht.up, f: b.ansicht.forward, tx: ty * w as f64 / h as f64, ty, near: b.ab }
    }

    /// the point a pixel shows at its depth (the sky: a point very far along its way)
    fn punkt(&self, x: usize, y: usize, d: f32, w: usize, h: usize) -> Vec3 {
        let t = if d > 0.0 { self.near / d as f64 } else { 1.0e7 };
        let (nx, ny) = ((x as f64 + 0.5) / w as f64 * 2.0 - 1.0, 1.0 - (y as f64 + 0.5) / h as f64 * 2.0);
        self.eye + self.r * (nx * self.tx * t) + self.up * (ny * self.ty * t) + self.f * t
    }

    /// where a point is in the picture (pixels, their middles at whole numbers) and its distance along the view
    fn bei(&self, p: Vec3, w: usize, h: usize) -> Option<(f32, f32, f64)> {
        let q = p - self.eye;
        let z = q.dot(self.f);
        if z <= self.near {
            return None;
        }
        let (qx, qy) = (q.dot(self.r) / (z * self.tx), q.dot(self.up) / (z * self.ty));
        Some((((qx + 1.0) * 0.5 * w as f64 - 0.5) as f32, ((1.0 - qy) * 0.5 * h as f64 - 0.5) as f32, z))
    }
}

/// where the surface of each pixel of the frame in the middle lies in the frame before and after (None: not there), and which pixels are
/// ground; per middle frame of a run
struct Wege {
    /// per middle frame k (1 ..= BILDER) and pixel: the places in frame k - 1 and k + 1
    wo: Vec<Vec<Option<[f32; 4]>>>,
    boden: Vec<bool>,
}

/// the depth of a picture near (x, y) agrees with a distance along its view
fn passt(tiefe: &[f32], a: &Auge, x: f32, y: f32, z: f64, w: usize, h: usize, himmel: bool) -> bool {
    if !(x >= -0.5 && y >= -0.5 && x < w as f32 - 0.5 && y < h as f32 - 0.5) {
        return false;
    }
    let (ix, iy) = ((x + 0.5) as usize, (y + 0.5) as usize);
    let d = tiefe[iy.min(h - 1) * w + ix.min(w - 1)];
    if himmel {
        return d == 0.0;
    }
    if d <= 0.0 {
        return false;
    }
    let t = a.near / d as f64;
    (t - z).abs() <= 0.02 * z + 0.02
}

fn wege(lauf: &Lauf, tiefen: &[Vec<f32>], wh: (usize, usize)) -> Wege {
    let (w, h) = wh;
    let augen: Vec<Auge> = lauf.zustaende[VORLAUF..VORLAUF + BILDER + 2].iter().map(|z| Auge::von(&z.bild, w, h)).collect();
    let bahn: Vec<Option<Iso>> = lauf.zustaende[VORLAUF..VORLAUF + BILDER + 2].iter().map(|z| bahn_lage(&z.bild)).collect();
    let mut alle = Vec::new();
    let mut boden = vec![false; w * h];
    for k in 1..=BILDER {
        let mut wo = vec![None; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let d = tiefen[k][i];
                let p = augen[k].punkt(x, y, d, w, h);
                if k == BILDER / 2 && d > 0.0 {
                    boden[i] = p.y < lauf.boden + 0.25;
                }
                let mut q = [0.0f32; 4];
                let mut ok = true;
                // (a point in the tram's box (bahn_masse.jfs, the pole up to the wire) goes with it)
                let auf_bahn = bahn[k].filter(|_| d > 0.0).map(|a| a.inverse_transform_point(p)).is_some_and(|l| l.x.abs() < 1.3 && l.y > -0.3 && l.y < 6.0 && l.z.abs() < 4.6);
                for (n, j) in [k - 1, k + 1].into_iter().enumerate() {
                    let r = match (auf_bahn, bahn[k], bahn[j]) {
                        (true, Some(a), Some(b)) => b.transform_point(a.inverse_transform_point(p)),
                        _ => p,
                    };
                    match augen[j].bei(r, w, h).filter(|&(x, y, z)| passt(&tiefen[j], &augen[j], x, y, z, w, h, d == 0.0)) {
                        Some((x, y, _)) => (q[2 * n], q[2 * n + 1]) = (x, y),
                        None => ok = false,
                    }
                }
                if ok {
                    wo[i] = Some(q);
                }
            }
        }
        alle.push(wo);
    }
    Wege { wo: alle, boden }
}

/// per pixel the flicker of a row of pictures of values: the mean of |a - 2 m + z| / 2 over the middle frames where its surface is in both
/// neighbours (a and z taken there, after a blur of WEICH); None where it is in fewer than half of them
fn flimmern(bilder: &[Vec<f32>], wege: &Wege, wh: (usize, usize)) -> Vec<Option<f32>> {
    let (w, h) = wh;
    let kern: Vec<[f32; 6]> = (0..=ruhe::KERN).map(|i| ruhe::lanczos(i as f32 / ruhe::KERN as f32)).collect();
    let e: Vec<Vec<f32>> = bilder.iter().map(|b| ruhe::weich(b, w, h, ruhe::WEICH)).collect();
    let mut sum = vec![0.0f32; w * h];
    let mut n = vec![0u32; w * h];
    for k in 1..=BILDER {
        for (i, wo) in wege.wo[k - 1].iter().enumerate() {
            let Some(q) = wo else { continue };
            if let (Some(a), Some(z)) = (ruhe::zwischen(&kern, &e[k - 1], w, h, q[0], q[1]), ruhe::zwischen(&kern, &e[k + 1], w, h, q[2], q[3])) {
                sum[i] += (a - 2.0 * e[k][i] + z).abs() * 0.5;
                n[i] += 1;
            }
        }
    }
    sum.iter().zip(&n).map(|(s, &c)| (c as usize * 2 >= BILDER).then(|| s / c as f32)).collect()
}

/// the numbers of a flicker: the mean, the shares above 4 and 16 steps (percent), over the pixels that count (and the ground's alone)
#[derive(Clone, Copy, Default)]
struct Zahlen {
    mittel: f64,
    ueber4: f64,
    ueber16: f64,
    boden: [f64; 2],
    gueltig: f64,
}

fn zahlen(f: &[Option<f32>], boden: &[bool]) -> Zahlen {
    let (mut n, mut s, mut a, mut b, mut nb, mut sb, mut ab) = (0usize, 0.0f64, 0usize, 0usize, 0usize, 0.0f64, 0usize);
    for (v, &bo) in f.iter().zip(boden) {
        let Some(v) = *v else { continue };
        n += 1;
        s += v as f64;
        a += (v > 4.0) as usize;
        b += (v > 16.0) as usize;
        if bo {
            nb += 1;
            sb += v as f64;
            ab += (v > 4.0) as usize;
        }
    }
    let p = |x: usize, n: usize| x as f64 / n.max(1) as f64 * 100.0;
    Zahlen { mittel: s / n.max(1) as f64, ueber4: p(a, n), ueber16: p(b, n), boden: [sb / nb.max(1) as f64, p(ab, nb)], gueltig: p(n, f.len()) }
}

fn karte(f: &[Option<f32>]) -> Vec<u8> {
    f.iter().flat_map(|x| match x {
        Some(x) => {
            let v = (x * 16.0).min(255.0) as u8;
            [v, v, v, 255]
        }
        // (not counted: dark blue)
        None => [0, 0, 60, 255],
    }).collect()
}

fn raten() -> Vec<f64> {
    crate::arg("--ruhe-rate").unwrap_or_else(|| String::from("72,80")).split(',').filter_map(|r| r.trim().parse::<f64>().ok()).filter(|r| *r >= 20.0 && *r <= 400.0).collect()
}

fn plaetze(vorgabe: &[&str]) -> Vec<Platz> {
    let nur = crate::arg("--nur");
    PLAETZE.iter().filter(|p| match &nur {
        Some(n) => n.split(',').any(|x| x == p.name),
        None => vorgabe.is_empty() || vorgabe.contains(&p.name),
    }).copied().collect()
}

/// game2 --ruhe DIR --ruhe-teil fenster: every place at every rate, the picture as the window draws it, against its reference
pub fn fenster(st: &mut Studio, dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let wh = (w as usize, h as usize);
    let t = Tafel::neu();
    for rate in raten() {
        for p in plaetze(&[]) {
            let lauf = laufen(st, &p, rate, true)?;
            let ohne = nachspielen(st, &lauf, &Aus::default(), None)?;
            let (r, tiefen, rbild) = referenz(st, &t, &lauf, &Aus::default(), false)?;
            let wg = wege(&lauf, &tiefen, wh);
            let fehler: Vec<Vec<f32>> = ohne.iter().zip(&r).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect()).collect();
            let fl = flimmern(&ohne, &wg, wh);
            let eigen = zahlen(&fl, &wg.boden);
            let flr = flimmern(&fehler, &wg, wh);
            let rauch = zahlen(&flimmern(&lauf.grau, &wg, wh), &wg.boden);
            let refz = zahlen(&flimmern(&r, &wg, wh), &wg.boden);
            let gegen = zahlen(&flr, &wg.boden);
            let mittlerer = fehler.iter().map(|e| e.iter().map(|x| x.abs() as f64).sum::<f64>() / e.len() as f64).sum::<f64>() / fehler.len() as f64;
            let name = format!("{}_{}", p.name, rate as u32);
            out(&format!("  {name}: neben der Referenz {:.3} Stufen, {:.2} % über 4, {:.2} % über 16, Boden {:.3} und {:.2} %; auf der Fläche {:.3}, {:.2} % über 4, Boden {:.3} und {:.2} % (mit Rauch {:.3}, {:.2} %; die Referenz {:.3}, {:.2} %); Fehler {:.3}; gezählt {:.1} % der Pixel\n",
                         gegen.mittel, gegen.ueber4, gegen.ueber16, gegen.boden[0], gegen.boden[1], eigen.mittel, eigen.ueber4, eigen.boden[0], eigen.boden[1], rauch.mittel, rauch.ueber4, refz.mittel, refz.ueber4, mittlerer, gegen.gueltig));
            speichern(dir, &format!("f_{name}"), &lauf.bild, w, h);
            speichern(dir, &format!("f_{name}_referenz"), &rbild, w, h);
            speichern(dir, &format!("f_{name}_flimmern"), &karte(&fl), w, h);
            speichern(dir, &format!("f_{name}_flimmern_referenz"), &karte(&flr), w, h);
            if !lauf.streifen.is_empty() {
                let (_, sw, sh) = streifen_teil(&lauf.bild, w, h);
                let reihe = 6u32;
                let (bw, bh) = (sw * reihe, sh * (lauf.streifen.len() as u32).div_ceil(reihe));
                let mut blatt = vec![0u8; (bw * bh * 4) as usize];
                for (k, s) in lauf.streifen.iter().enumerate() {
                    let (bx, by) = (k as u32 % reihe * sw, k as u32 / reihe * sh);
                    for y in 0..sh {
                        let a = (y * sw * 4) as usize;
                        let z = (((by + y) * bw + bx) * 4) as usize;
                        blatt[z..z + (sw * 4) as usize].copy_from_slice(&s[a..a + (sw * 4) as usize]);
                    }
                }
                speichern(dir, &format!("f_{name}_streifen"), &blatt, bw, bh);
            }
        }
    }
    Ok(())
}

/// game2 --ruhe DIR --ruhe-teil fenster-verlauf: a long walk as in the window (--ruhe-bilder N pictures, 600), the town streaming as there
/// (nothing held): per picture what moved by itself (render3d's TemporalStats: instances drawn into the motion image, their triangles), the
/// pieces and textures that came, and the picture's change from the last one; the pictures that stand out (a history begun anew in a large
/// part of the picture would show as one rough picture among calm ones)
pub fn verlauf(st: &mut Studio) -> Result<(), String> {
    let n: usize = crate::arg("--ruhe-bilder").and_then(|x| x.parse().ok()).unwrap_or(600).clamp(10, 20_000);
    for rate in raten() {
        for p in plaetze(&["hohe_strasse", "gasse"]).into_iter().filter(|p| matches!(p.kamera, Kamera::Spiel { .. })) {
            let zeit = if p.abend { Tageszeit::Abend } else { Tageszeit::Morgen };
            st.bild(zeit);
            let mut lauf = laufen(st, &p, rate, false)?;
            // (on from where the run stopped: the same game, its streamer as in the window)
            st.sz.halt = false;
            let eingabe = match p.kamera {
                Kamera::Spiel { vor, .. } => Eingabe { vor, ..Eingabe::default() },
                _ => Eingabe::default(),
            };
            let mut f = Fenster::neu(&st.s);
            let dt = 1.0 / rate;
            let mut zeilen: Vec<(f64, usize, u32, u64, u32, u32)> = Vec::new();
            let mut alt: Option<Vec<f32>> = None;
            for i in 0..n {
                f.bild(st, dt, &eingabe);
                let fokus = st.s.fernblick();
                st.sz.streamen(fokus);
                let img = st.bild_lesen(0)?;
                let g = ruhe::grau_bild(&img);
                let d = alt.as_ref().map_or(0.0, |a| a.iter().zip(&g).map(|(x, y)| (x - y).abs() as f64).sum::<f64>() / g.len() as f64);
                alt = Some(g);
                let s = st.sz.scene_mut().ok_or("keine Szene")?.temporal_stats();
                zeilen.push((d, i, s.movers, s.triangles, st.sz.stats.cells_up, st.sz.stats.textures_up));
            }
            lauf.zustaende.clear();
            let name = format!("{}_{}", p.name, rate as u32);
            let mut d: Vec<f64> = zeilen.iter().map(|z| z.0).collect();
            d.sort_by(|a, b| a.total_cmp(b));
            let m: Vec<u32> = zeilen.iter().map(|z| z.2).collect();
            out(&format!("  {name}: {n} Bilder; Änderung zum Bild davor im Median {:.2}, 95. Perzentil {:.2}, höchstens {:.2} Stufen; was sich selbst bewegt: {} bis {} Instanzen\n",
                         d[d.len() / 2], d[d.len() * 95 / 100], d[d.len() - 1], m.iter().min().unwrap_or(&0), m.iter().max().unwrap_or(&0)));
            let mut auf = zeilen.clone();
            auf.sort_by(|a, b| b.0.total_cmp(&a.0));
            for z in auf.iter().take(6) {
                out(&format!("    Bild {}: Änderung {:.2}, {} Instanzen bewegt ({} Dreiecke), {} Stücke und {} Texturen kamen\n", z.1, z.0, z.2, z.3, z.4, z.5));
            }
            let mut viele = zeilen.clone();
            viele.sort_by(|a, b| b.2.cmp(&a.2));
            for z in viele.iter().take(3) {
                out(&format!("    die meisten Bewegten: Bild {}: {} Instanzen ({} Dreiecke), Änderung {:.2}\n", z.1, z.2, z.3, z.0));
            }
            for z in zeilen.iter().filter(|z| z.4 > 0 || z.5 > 0).take(12) {
                out(&format!("    Bild {}: {} Stücke, {} Texturen kamen; {} Instanzen bewegt; Änderung {:.2}\n", z.1, z.4, z.5, z.2, z.0));
            }
        }
    }
    Ok(())
}

/// game2 --ruhe DIR --ruhe-teil fenster-ursachen: the same runs drawn again with one part switched off at a time; the picture's own flicker
pub fn ursachen(st: &mut Studio, dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let wh = (w as usize, h as usize);
    let t = Tafel::neu();
    let a = Aus::default();
    let wege_aus: [(&str, Aus, Option<Antialias>); 13] = [
        ("wie im Spiel", a, None),
        ("ohne Wolken", Aus { wolken: true, ..a }, None),
        ("ohne Schatten der Wolken", Aus { wolkenschatten: true, ..a }, None),
        ("die Uhr steht (Wolken und Schatten stehen)", Aus { uhr: true, ..a }, None),
        ("ohne Nebel", Aus { nebel: true, ..a }, None),
        ("ohne Luft", Aus { luft: true, ..a }, None),
        ("ohne ferne Schatten", Aus { fern: true, ..a }, None),
        ("ohne Umgebungsverdeckung", Aus { ao: true, ..a }, None),
        ("ohne weiche Schatten", Aus { weich: true, ..a }, None),
        ("ohne Schatten der Sonne", Aus { schatten: true, ..a }, None),
        ("ohne Leute, Wagen, Bahn", Aus { leben: true, ..a }, None),
        ("FXAA statt zeitlich", a, Some(Antialias::Fxaa)),
        ("keine Kantenglättung", a, Some(Antialias::None)),
    ];
    for rate in raten() {
        for p in plaetze(&["hohe_strasse", "gasse", "markt_boden", "bahn_steht"]) {
            let lauf = laufen(st, &p, rate, false)?;
            let (_, tiefen, _) = referenz(st, &t, &lauf, &a, true)?;
            let wg = wege(&lauf, &tiefen, wh);
            let name = format!("{}_{}", p.name, rate as u32);
            let z = zahlen(&flimmern(&lauf.grau, &wg, wh), &wg.boden);
            out(&format!("  {name}, im Fenster (mit Rauch): auf der Fläche {:.3}, {:.2} % über 4, Boden {:.3} und {:.2} %\n", z.mittel, z.ueber4, z.boden[0], z.boden[1]));
            for (k, (was, aus, aa)) in wege_aus.iter().enumerate() {
                let grau = nachspielen(st, &lauf, aus, *aa)?;
                let fl = flimmern(&grau, &wg, wh);
                let z = zahlen(&fl, &wg.boden);
                out(&format!("  {name}, {was}: auf der Fläche {:.3}, {:.2} % über 4, {:.2} % über 16, Boden {:.3} und {:.2} %\n", z.mittel, z.ueber4, z.ueber16, z.boden[0], z.boden[1]));
                if crate::flag("--ruhe-karten") {
                    speichern(dir, &format!("u_{name}_{k:02}_flimmern"), &karte(&fl), w, h);
                }
            }
        }
    }
    Ok(())
}

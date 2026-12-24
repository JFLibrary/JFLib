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
//   (2026-12-21, the round "Flimmern beim Umsehen") The player's screen has 165 Hz: the window shows 55 pictures a second there, and since
//   S36 the view follows the mouse.  So the places where the view turns are turned by a hand (ruhe_maus.rs: uneven, a mouse of 1000
//   reports a second, whole counts), its counts taken as App2::frame takes them, the pictures begun and shown when the window's Takt
//   says; and the rates are 55 and 82.5.  The place's target is in the picture's middle in the middle of the measured pictures.
//
//   The measure follows surfaces: each pixel of the measured frame in the middle is a point of the world (its depth), looked up in every
//   other measured frame where that camera sees it (on the tram: with the tram's motion); where something else is there (its depth
//   differs) it does not count.  So each point has its row of values, BILDER + 2 long.  (Until this round the flicker was summed up at
//   the same place of the screen: while the view turns by ten pixels a frame that is another point in each, and the mean over twelve of
//   them hid most of what flickers.  Standing, both are the same.)  Of each row, after a blur of one pixel:
//     flicker    the mean of |a - 2 m + z| / 2 over neighbours in time
//     sway       the root mean square around its straight line over all the frames: what beats slower than from picture to picture
//     spots      the flicker after a blur of three pixels (GROB).  A sharp edge that moves by fractions of a pixel changes its row even in a
//                perfect picture (the reference's own flicker is printed too); in a spot of six pixels that cancels, and what is left is
//                light that comes and goes: bars some pictures do not have, shadows that jump
//   beside the reference (rows of the error) and of the picture alone, over all points, over the ground's (less than 25 cm over the
//   feet) and over the windows' (frames, bars, shutters: the pixels that change when the materials rahmen*, laden* glow).
//
//   DIR gets per place a frame, its reference, the flicker as a picture (black 0, white 16 steps and more; red: not counted), and a
//   strip of STREIFEN frames of the window's run (--ruhe-streifen ganz: the whole picture smaller, else a part that goes with the point
//   in the middle).
//
//   --ruhe-rate 55,82.5    the pictures a second (each of them a run of its own; default both; 72 and 80 as until this round)
//   --nur NAME,..          some of the places, or umsehen, gehen, bahn (fenster: alle; fenster-ursachen: umsehen)
//   --ruhe-lupe X,Y;..     crops of 72 x 54 pixels, four times as large, that go with the point at the pixel X,Y of the middle picture through
//                          the measured pictures: the game's two rows, the reference's two (fenster-ursachen: every variant's)
//   --ruhe-schnell         every fifth point of the middle picture only
//   --ruhe-hz N            the mouse's reports a second (1000)
//   --versuch "N:a=1,b=2;N2:.."   fenster-ursachen: settings of the anti-aliasing over time to try instead of the list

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
use crate::ruhe_maus::{bildzeiten, Hand, Maus};
use crate::szene::{licht, Bild, LebenBild, Moment, Ort, Tageszeit, Wetter};

/// pictures for the history to settle, measured (two more at the ends), in the strip
const VORLAUF: usize = 36;
const BILDER: usize = 12;
const STREIFEN: usize = 60;
/// the measured frames with the two at the ends; the one whose pixels are followed
const REIHE: usize = BILDER + 2;
const MITTE: usize = REIHE / 2;
/// the blur (pixels) before the flicker of spots
const GROB: f32 = 3.0;
/// a magnified crop: its size, how much larger, how many side by side
const LUPE: (usize, usize, usize, usize) = (72, 54, 4, 7);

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
    /// the hand on the mouse that turns the view (0 degrees a second: nobody touches it)
    hand: Hand,
}

const STILL: Hand = Hand { grad: 0.0, uneben: 0.0 };

const fn gang(name: &'static str, fuss: [f64; 3], ziel: [f64; 3], abend: bool) -> Platz {
    Platz { name, kamera: Kamera::Spiel { fuss, ziel, vor: 1.0 }, warten: Warten::Nichts, abend, hand: STILL }
}

const fn dreh(name: &'static str, fuss: [f64; 3], ziel: [f64; 3], vor: f64, grad: f64) -> Platz {
    Platz { name, kamera: Kamera::Spiel { fuss, ziel, vor }, warten: Warten::Nichts, abend: false, hand: Hand { grad, uneben: 1.0 } }
}

/// ruhe.rs' eight places walked by the figure (its feet where their eye was), the ground of the market, facades with many windows at 10 to
/// 40 m, the tram: at its stop at the market seen from the pavement by its front platform (as in the user's picture of 18 Dec), the same
/// walking past it, and passing by on its way to the bridge
const PLAETZE: [Platz; 29] = [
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
    // (the view turned by the mouse: slowly, looking around, quickly; standing and walking; at the market, in the Hohe Strasse, in a
    // lane, before facades 10 to 28 m away, at the ground)
    dreh("markt_um10", [-262.0, -0.15, -10.0], [-300.0, 3.0, -30.0], 0.0, 10.0),
    dreh("markt_um30", [-262.0, -0.15, -10.0], [-300.0, 3.0, -30.0], 0.0, 30.0),
    dreh("markt_um90", [-262.0, -0.15, -10.0], [-300.0, 3.0, -30.0], 0.0, 90.0),
    dreh("markt_geh30", [-262.0, -0.15, -10.0], [-300.0, 3.0, -30.0], 1.0, 30.0),
    dreh("strasse_um30", [-285.0, -0.15, -12.0], [-400.0, 4.0, -20.0], 0.0, 30.0),
    dreh("strasse_geh30", [-285.0, -0.15, -12.0], [-400.0, 4.0, -20.0], 1.0, 30.0),
    dreh("gasse_um30", [-304.8, -0.15, 22.0], [-316.0, 3.0, 70.0], 0.0, 30.0),
    // (nobody touches anything: the figure breathes)
    dreh("figur_steht", [-262.0, -0.15, -10.0], [-300.0, 3.0, -30.0], 0.0, 0.0),
    dreh("fassaden_um30", [-262.0, -0.15, -2.0], [-284.0, 4.5, 16.0], 0.0, 30.0),
    // (the smoke: the fountain's splashes, a chimney's smoke over the roofs)
    gang("brunnen", [-253.5, -0.15, -23.5], [-262.0, 0.6, -30.0], false),
    Platz { name: "kamin", kamera: Kamera::Kamin { abstand: 24.0 }, warten: Warten::Nichts, abend: false, hand: STILL },
    // (dust: the car on the gravel road to Erlenried, the eye behind it, and beside the road as it goes by (t_rauch.rs' strasse))
    Platz { name: "staub_hinterher", kamera: Kamera::Fahrt { von: [100.0, -45.0], nach: [140.0, 150.0], ab: 60.0, tempo: 9.0, seite: None }, warten: Warten::Nichts, abend: false, hand: STILL },
    Platz { name: "staub_seite", kamera: Kamera::Fahrt { von: [100.0, -45.0], nach: [140.0, 150.0], ab: 118.0, tempo: 9.0, seite: Some(([123.0, 1.9, 62.0], [129.0, 1.0, 90.0])) }, warten: Warten::Nichts, abend: false, hand: STILL },
    // (the tram's frame, bahn_masse.jfs: +z towards the castle, +x to the left seen that way, the platform's rail ends at z = 4.1, the roof over
    // it at 4.2, 2.96 m up)
    Platz { name: "bahn_steht", kamera: Kamera::Bahn { eye: [2.6, 1.35, 5.4], ziel: [0.2, 2.6, 3.4], weg: [0.0; 3], mit: false }, warten: Warten::Halt, abend: false, hand: STILL },
    Platz { name: "bahn_steht_gehen", kamera: Kamera::Bahn { eye: [3.0, 1.6, 9.0], ziel: [0.6, 2.3, 4.0], weg: [0.0, 0.0, -1.4], mit: false }, warten: Warten::Halt, abend: false, hand: STILL },
    Platz { name: "bahn_faehrt", kamera: Kamera::Bahn { eye: [5.5, 1.6, 14.0], ziel: [0.0, 2.0, 11.0], weg: [0.0; 3], mit: false }, warten: Warten::Bei(536.0), abend: false, hand: STILL },
    // (slowly into the stop, the eye standing; and riding with it on its way to the bridge, as on its platform: on the screen it stands)
    Platz { name: "bahn_kommt", kamera: Kamera::Bahn { eye: [2.6, 1.35, 9.0], ziel: [0.2, 2.6, 6.5], weg: [0.0; 3], mit: false }, warten: Warten::Bei(442.0), abend: false, hand: STILL },
    Platz { name: "bahn_mit", kamera: Kamera::Bahn { eye: [2.6, 1.35, 5.4], ziel: [0.2, 2.6, 3.4], weg: [0.0; 3], mit: true }, warten: Warten::Bei(500.0), abend: false, hand: STILL },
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
    /// (2026-12-21) the normal maps flat; every texture its mean colour; the occlusion at full resolution; so many cascades only (0:
    /// as in the game)
    normalen: bool,
    texturen: bool,
    ao_voll: bool,
    kaskaden: u32,
}

/// the game driven as the window drives it
pub(crate) struct Fenster {
    vorher: Moment,
    jetzt: Moment,
    leben: [LebenBild; 2],
    gang: Gangwerk,
    leute: Vec<Gangwerk>,
    akku: f64,
    /// (S36) what the last tick turned the camera by besides the mouse: the picture takes it back by the rest of the tick
    rest: [f64; 2],
    /// what the mouse turned and no tick has taken yet
    blick: (f64, f64),
    punkt: Vec3,
    /// (2026-12-23, bewegung.rs: the training area) the soldier's limbs
    soldat: game2_core::soldat::Soldatwerk,
}

impl Fenster {
    pub(crate) fn neu(s: &Spiel) -> Fenster {
        let m = Moment::von(s);
        Fenster { vorher: m, jetzt: m, leben: [LebenBild::von(s), LebenBild::von(s)], gang: Gangwerk::default(), leute: vec![Gangwerk::default(); s.leute.len()], akku: 0.0, rest: [0.0; 2], blick: (0.0, 0.0), punkt: Vec3::ZERO, soldat: Default::default() }
    }

    /// the next picture `dt` seconds after the last one, `maus` turned since it (rad), as App2::frame and App2::bild make it
    pub(crate) fn bild(&mut self, st: &mut Studio, dt: f64, maus: (f64, f64), e: &Eingabe) {
        self.blick = (self.blick.0 + maus.0, self.blick.1 + maus.1);
        self.akku += dt;
        let mut n = 0;
        while self.akku >= DT && n < 8 {
            let maus = core::mem::take(&mut self.blick);
            let mut soll = st.s.kamera;
            st.s.tick(&Eingabe { blick_x: e.blick_x + maus.0, blick_y: e.blick_y + maus.1, ..*e });
            soll.look(maus.0, maus.1);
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
        if s.karte.is_some() {
            self.soldat.step(st.sz.soldat_schritt(), &crate::szene::soldatbild(s), dt);
        }
        let (a, b) = (self.vorher, self.jetzt);
        let bild = &mut st.sz.bild;
        bild.setzen(s, &a, &b, k, self.gang, &self.leute);
        bild.soldat_setzen(s, self.soldat);
        crate::app::zwischenbild(bild, s, (&a, &b, k), &self.leben, self.rest, self.blick);
        let mut kam = s.kamera;
        kam.yaw -= self.rest[0] * (1.0 - k);
        kam.pitch -= self.rest[1] * (1.0 - k);
        kam.look(self.blick.0, self.blick.1);
        self.punkt = Moment::blick(&a, &b, k, kam.yaw, kam.pitch).1;
    }

    /// the point the last picture's camera turned around
    pub(crate) fn drehpunkt(&self) -> Vec3 {
        self.punkt
    }
}

/// a game in the whole town with its life, as App2::neues_spiel begins one (the collision of every block from the scene's streamer)
fn spiel_mit_leben(st: &Studio, abend: bool) -> Result<Spiel, String> {
    let w = st.sz.welt.clone().ok_or("keine gebackene Welt")?;
    let orte = st.s.orte.clone();
    if !w.ganze_stadt(&orte) || !w.hat_modell("bahn") {
        // (the quarter: its ground and houses, nobody in it)
        out("  (ohne das Leben der Stadt, das braucht die ganze: --welt build/game2-stadt)\n");
        return Ok(crate::t_spiel::welt_spiel(&w)?.0);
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
    rate: f64,
    /// (--ruhe-lupe) the measured pictures
    voll: Vec<Vec<u8>>,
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
    if aus.ao_voll {
        let mut a = s.ao();
        if let Some(a) = a.as_mut() {
            a.half = false;
        }
        s.set_ao(a.as_ref()).map_err(g)?;
    }
    if aus.texturen {
        s.set_texture_bias(12.0);
    }
    if let Some(sh) = s.shadows().filter(|_| aus.kaskaden > 0) {
        s.set_shadows(Some(&render3d::Shadows { cascades: aus.kaskaden, ..sh })).map_err(g)?;
    }
    if aus.weich {
        s.set_soft_shadows(None).map_err(g)?;
    }
    if aus.schatten {
        s.set_shadows(None).map_err(g)?;
    }
    let flach = aus.normalen;
    st.sz.materialien(&|_, d| if flach { d.material.normal_scale = 0.0 }).map_err(g)?;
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

/// the strip's part of a picture: the part around the fractions m of its size, or (--ruhe-streifen ganz) the whole picture a third as large
fn streifen_teil(img: &[u8], w: u32, h: u32, m: [f32; 2]) -> (Vec<u8>, u32, u32) {
    if crate::arg("--ruhe-streifen").as_deref() == Some("ganz") {
        return (kleiner(img, w, h, 3), w / 3, h / 3);
    }
    let (sw, sh) = (w / 6, h / 6);
    (teil(img, w, h, sw, sh, m), sw, sh)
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
            // (the hand turns the view onto the target by the middle of the measured pictures)
            let w = p.hand.winkel(0.1 + (VORLAUF + MITTE) as f64 / rate);
            st.s.kamera.look(-w[0], -w[1]);
            st.s.kamera_setzen();
            (Eingabe { vor, ..Eingabe::default() }, st.s.figur.position.y)
        }
        Kamera::Fahrt { .. } => (ruhig, 0.0),
        _ => (ruhig, lage.pos.y),
    };
    let mut f = Fenster::neu(&st.s);
    // (the first picture where the run begins: its cells)
    // (a drive begins two seconds early: the dust behind the car is there)
    let dt = 1.0 / rate;
    let vorspiel = if matches!(p.kamera, Kamera::Fahrt { .. }) { (2.0 * rate) as usize } else { 0 };
    f.bild(st, 0.0, (0.0, 0.0), &eingabe);
    setzen_fest(st, &p.kamera, &lage, -(vorspiel as f64) * dt);
    let v0 = st.sz.bild.ansicht;
    hin(st, v0.eye, v0)?;
    stellen(st, &ruhe::jetzt(st), &Aus::default(), true)?;
    st.sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
    let (w, h) = (st.off.w, st.off.h);
    let n = VORLAUF + if streifen { STREIFEN.max(BILDER + 2) } else { BILDER + 2 };
    let mut lauf = Lauf { zustaende: Vec::new(), grau: Vec::new(), bild: Vec::new(), streifen: Vec::new(), boden, rate, voll: Vec::new() };
    // (when the window's Takt begins and shows its pictures, and what the mouse has said by then)
    let melde = crate::arg("--ruhe-hz").and_then(|x| x.parse::<f64>().ok()).filter(|x| (20.0..=10_000.0).contains(x)).unwrap_or(1000.0);
    let zeiten = bildzeiten(rate, melde, vorspiel + n);
    let mut maus = Maus::neu(p.hand, melde);
    let dreht = p.hand.grad != 0.0;
    let punkt = blickpunkt(st, &p.hand);
    for (j, z) in zeiten.iter().enumerate() {
        let dt = if j == 0 { 0.0 } else { z.zeigt - zeiten[j - 1].zeigt };
        f.bild(st, dt, if dreht { maus.bis(z.beginn) } else { (0.0, 0.0) }, &eingabe);
        setzen_fest(st, &p.kamera, &lage, (j as f64 - vorspiel as f64) * dt);
        let Some(i) = j.checked_sub(vorspiel) else {
            st.zeichnen()?;
            continue;
        };
        let messen = i >= VORLAUF && i < VORLAUF + REIHE;
        let img = if i >= VORLAUF { Some(st.bild_lesen(0)?) } else {
            st.zeichnen()?;
            None
        };
        lauf.zustaende.push(Zustand { bild: st.sz.bild.clone(), uhr: st.sz.uhr() });
        if let Some(img) = img {
            if messen {
                lauf.grau.push(ruhe::grau_bild(&img));
                if crate::arg("--ruhe-lupe").is_some() {
                    lauf.voll.push(img.clone());
                }
            }
            if i == VORLAUF + MITTE {
                lauf.bild = img.clone();
            }
            if streifen && i < VORLAUF + STREIFEN {
                let m = match punkt.filter(|_| dreht) {
                    Some(q) => Auge::von(&st.sz.bild, w as usize, h as usize).bei(q, w as usize, h as usize).map_or([0.5; 2], |(x, y, _)| [x / w as f32, y / h as f32]),
                    None => [0.5; 2],
                };
                lauf.streifen.push(streifen_teil(&img, w, h, m).0);
            }
        }
    }
    Ok(lauf)
}

/// the point the strip of a place goes with: 14 m along the view the hand turns onto (a little below the middle: ground and facade)
fn blickpunkt(st: &Studio, hand: &Hand) -> Option<Vec3> {
    let w = hand.winkel(0.1 + (VORLAUF + MITTE) as f64 / 55.0);
    let mut kam = st.s.kamera;
    kam.look(w[0], w[1] + 0.05);
    let (vorn, _, _) = basis(kam.yaw, kam.pitch);
    Some(st.s.kamera.target + vorn * 14.0)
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
fn nachspielen(st: &mut Studio, lauf: &Lauf, aus: &Aus, aa: Option<Antialias>, voll: &mut Vec<Vec<u8>>) -> Result<Vec<Vec<f32>>, String> {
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
        if i >= VORLAUF && i < VORLAUF + REIHE {
            let img = st.bild_lesen(0)?;
            grau.push(ruhe::grau_bild(&img));
            if crate::arg("--ruhe-lupe").is_some() {
                voll.push(img);
            }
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
fn referenz(st: &mut Studio, t: &Tafel, lauf: &Lauf, aus: &Aus, nur_tiefe: bool) -> Result<(Vec<Vec<f32>>, Vec<Vec<f32>>, Vec<Vec<u8>>), String> {
    let n = if nur_tiefe { 1 } else { crate::arg("--proben").and_then(|p| p.parse().ok()).unwrap_or(6u32).clamp(1, 16) };
    let w = ruhe::referenz(&ruhe::jetzt(st));
    stellen(st, &w, aus, false)?;
    let mut tiefe = crate::tiefe::Tiefe::new(&st.dev, st.off.w, st.off.h).map_err(g)?;
    let (mut grau, mut tiefen, mut bild) = (Vec::new(), Vec::new(), Vec::new());
    let uhr0 = lauf.zustaende[0].uhr;
    for z in &lauf.zustaende[VORLAUF..VORLAUF + REIHE] {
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
        bild.push(if grau.len() == MITTE || crate::arg("--ruhe-lupe").is_some() {
            codes.iter().flat_map(|c| [(c[0] + 0.5) as u8, (c[1] + 0.5) as u8, (c[2] + 0.5) as u8, 255]).collect()
        } else {
            Vec::new()
        });
        grau.push(codes.iter().map(|c| ruhe::grau(c[0], c[1], c[2])).collect());
    }
    st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
    Ok((grau, tiefen, bild))
}

/// a picture's camera on the CPU, as Szene::prepare gives it to render3d (reverse Z: a depth is near / distance along the view)
#[derive(Clone, Copy)]
pub(crate) struct Auge {
    eye: Vec3,
    r: Vec3,
    up: Vec3,
    f: Vec3,
    tx: f64,
    ty: f64,
    near: f64,
}

impl Auge {
    pub(crate) fn von(b: &Bild, w: usize, h: usize) -> Auge {
        let (s, c) = physics::math::sincos(0.5 * b.fov);
        let ty = s / c;
        Auge { eye: b.ansicht.eye, r: b.ansicht.right(), up: b.ansicht.up, f: b.ansicht.forward, tx: ty * w as f64 / h as f64, ty, near: b.ab }
    }

    /// the point a pixel shows at its depth (the sky: a point very far along its way)
    pub(crate) fn punkt(&self, x: usize, y: usize, d: f32, w: usize, h: usize) -> Vec3 {
        let t = if d > 0.0 { self.near / d as f64 } else { 1.0e7 };
        let (nx, ny) = ((x as f64 + 0.5) / w as f64 * 2.0 - 1.0, 1.0 - (y as f64 + 0.5) / h as f64 * 2.0);
        self.eye + self.r * (nx * self.tx * t) + self.up * (ny * self.ty * t) + self.f * t
    }

    /// where a point is in the picture (pixels, their middles at whole numbers) and its distance along the view
    pub(crate) fn bei(&self, p: Vec3, w: usize, h: usize) -> Option<(f32, f32, f64)> {
        let q = p - self.eye;
        let z = q.dot(self.f);
        if z <= self.near {
            return None;
        }
        let (qx, qy) = (q.dot(self.r) / (z * self.tx), q.dot(self.up) / (z * self.ty));
        Some((((qx + 1.0) * 0.5 * w as f64 - 0.5) as f32, ((1.0 - qy) * 0.5 * h as f64 - 0.5) as f32, z))
    }
}

/// where the points of the middle frame's pixels are in every measured frame (x below 0: not there), and which are ground, windows
struct Wege {
    wo: Vec<[[f32; 2]; REIHE]>,
    boden: Vec<bool>,
    fenster: Vec<bool>,
}

/// a place that is not in a picture
const FORT: [f32; 2] = [-1.0e9, 0.0];

/// the depth of a picture near (x, y) agrees with a distance along its view
pub(crate) fn passt(tiefe: &[f32], a: &Auge, x: f32, y: f32, z: f64, w: usize, h: usize, himmel: bool) -> bool {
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

fn wege(lauf: &Lauf, tiefen: &[Vec<f32>], fenster: Vec<bool>, wh: (usize, usize)) -> Wege {
    let (w, h) = wh;
    let bilder = &lauf.zustaende[VORLAUF..VORLAUF + REIHE];
    let augen: Vec<Auge> = bilder.iter().map(|z| Auge::von(&z.bild, w, h)).collect();
    let bahn: Vec<Option<Iso>> = bilder.iter().map(|z| bahn_lage(&z.bild)).collect();
    let mut boden = vec![false; w * h];
    let mut wo = vec![[FORT; REIHE]; w * h];
    let schnell = crate::flag("--ruhe-schnell");
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let d = tiefen[MITTE][i];
            let p = augen[MITTE].punkt(x, y, d, w, h);
            boden[i] = d > 0.0 && p.y < lauf.boden + 0.25;
            if schnell && (x + 2 * y) % 5 != 0 {
                continue;
            }
            // (a point in the tram's box (bahn_masse.jfs, the pole up to the wire) goes with it)
            let auf_bahn = bahn[MITTE].filter(|_| d > 0.0).map(|a| a.inverse_transform_point(p)).filter(|l| l.x.abs() < 1.3 && l.y > -0.3 && l.y < 6.0 && l.z.abs() < 4.6);
            for j in 0..REIHE {
                if j == MITTE {
                    wo[i][j] = [x as f32, y as f32];
                    continue;
                }
                let r = match (auf_bahn, bahn[j]) {
                    (Some(l), Some(b)) => b.transform_point(l),
                    _ => p,
                };
                if let Some((x, y, _)) = augen[j].bei(r, w, h).filter(|&(x, y, z)| passt(&tiefen[j], &augen[j], x, y, z, w, h, d == 0.0)) {
                    wo[i][j] = [x, y];
                }
            }
        }
    }
    Wege { wo, boden, fenster }
}

/// per point the flicker and the sway of its row in a row of pictures of values (after a blur of WEICH); None where it is in fewer than
/// half of the neighbourhoods in time, or in fewer than two thirds of the frames
fn flimmern(bilder: &[Vec<f32>], wege: &Wege, wh: (usize, usize)) -> Vec<Option<[f32; 3]>> {
    let (w, h) = wh;
    let grob: Vec<Vec<f32>> = bilder.iter().map(|b| ruhe::weich(b, w, h, GROB)).collect();
    let kern: Vec<[f32; 6]> = (0..=ruhe::KERN).map(|i| ruhe::lanczos(i as f32 / ruhe::KERN as f32)).collect();
    let e: Vec<Vec<f32>> = bilder.iter().map(|b| ruhe::weich(b, w, h, ruhe::WEICH)).collect();
    wege.wo.iter().map(|wo| {
        let mut v = [None; REIHE];
        let mut u = [None; REIHE];
        for (k, p) in wo.iter().enumerate() {
            v[k] = ruhe::zwischen(&kern, &e[k], w, h, p[0], p[1]);
            u[k] = ruhe::zwischen(&kern, &grob[k], w, h, p[0], p[1]);
        }
        let schlag = |v: &[Option<f32>; REIHE]| {
            let (mut s, mut n) = (0.0f32, 0);
            for t in v.windows(3) {
                if let [Some(a), Some(m), Some(z)] = *t {
                    s += (a - 2.0 * m + z).abs() * 0.5;
                    n += 1;
                }
            }
            (s, n)
        };
        let (s, n) = schlag(&v);
        let fleck = schlag(&u).0;
        // the straight line through the row, what lies beside it
        let (mut c, mut st, mut sv, mut stt, mut stv, mut svv) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let null = v[MITTE].unwrap_or(0.0);
        for (k, x) in v.iter().enumerate() {
            let Some(x) = *x else { continue };
            let (t, x) = (k as f32 - MITTE as f32, x - null);
            (c, st, sv, stt, stv, svv) = (c + 1.0, st + t, sv + x, stt + t * t, stv + t * x, svv + x * x);
        }
        if n * 2 < BILDER || (c as usize) * 3 < REIHE * 2 {
            return None;
        }
        let (tt, tv, vv) = (stt - st * st / c, stv - st * sv / c, svv - sv * sv / c);
        let rest = (vv - tv * tv / tt).max(0.0) / c;
        Some([s / n as f32, physics::math::sqrt(rest as f64) as f32, fleck / n as f32])
    }).collect()
}

/// the numbers of a class of points: the flicker's mean, its shares above 4 and 16 steps (percent), the sway's mean, its share above 4;
/// the spots' mean, their share above 1 step
#[derive(Clone, Copy, Default)]
struct Klasse {
    n: usize,
    mittel: f64,
    ueber4: f64,
    ueber16: f64,
    schwanken: f64,
    schwank4: f64,
    fleck: f64,
    fleck1: f64,
}

/// over all points that count, the ground's, the windows'
#[derive(Clone, Copy, Default)]
struct Zahlen {
    alles: Klasse,
    boden: Klasse,
    fenster: Klasse,
    gueltig: f64,
}

impl core::fmt::Display for Klasse {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:.3} ({:.2} %, {:.3} %) schwankt {:.2} ({:.2} %) Flecken {:.3} ({:.2} %)", self.mittel, self.ueber4, self.ueber16, self.schwanken, self.schwank4, self.fleck, self.fleck1)
    }
}

impl core::fmt::Display for Zahlen {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "alles {} | Boden {} | Fenster {}", self.alles, self.boden, self.fenster)
    }
}

fn zahlen(f: &[Option<[f32; 3]>], w: &Wege) -> Zahlen {
    let klasse = |gehoert: &dyn Fn(usize) -> bool| {
        let mut k = Klasse::default();
        for (i, v) in f.iter().enumerate() {
            let Some([v, u, g]) = v.filter(|_| gehoert(i)) else { continue };
            k.n += 1;
            k.mittel += v as f64;
            k.ueber4 += (v > 4.0) as u32 as f64;
            k.ueber16 += (v > 16.0) as u32 as f64;
            k.schwanken += u as f64;
            k.schwank4 += (u > 4.0) as u32 as f64;
            k.fleck += g as f64;
            k.fleck1 += (g > 1.0) as u32 as f64;
        }
        let n = k.n.max(1) as f64;
        Klasse { n: k.n, mittel: k.mittel / n, ueber4: k.ueber4 / n * 100.0, ueber16: k.ueber16 / n * 100.0, schwanken: k.schwanken / n, schwank4: k.schwank4 / n * 100.0, fleck: k.fleck / n, fleck1: k.fleck1 / n * 100.0 }
    };
    let alles = klasse(&|_| true);
    Zahlen { alles, boden: klasse(&|i| w.boden[i]), fenster: klasse(&|i| w.fenster[i]), gueltig: alles.n as f64 / f.len() as f64 * 100.0 }
}

/// holes in the ground: pixels of a measured frame that see something more than 10 cm under the ground on both sides of them (two pixels
/// up and down, or left and right) -> how many, and how many of them lie along which line of the world (x or z, to 5 cm: the most
/// frequent), with the depth under it
fn loecher(lauf: &Lauf, tiefe: &[f32], z: usize, wh: (usize, usize)) -> (usize, Vec<(String, usize)>) {
    let (w, h) = wh;
    let a = Auge::von(&lauf.zustaende[VORLAUF + z].bild, w, h);
    let boden = |x: usize, y: usize| {
        let d = tiefe[y * w + x];
        let p = a.punkt(x, y, d, w, h);
        (d > 0.0 && (p.y - lauf.boden).abs() < 0.3).then_some(p)
    };
    let mut n = 0;
    let mut linien: alloc::collections::BTreeMap<(char, i64), (usize, f64)> = alloc::collections::BTreeMap::new();
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let hier = a.punkt(x, y, tiefe[y * w + x], w, h);
            let tief = |p: Vec3, q: Vec3| tiefe[y * w + x] == 0.0 || hier.y < p.y.min(q.y) - 0.1;
            let paar = [((x, y - 2), (x, y + 2)), ((x - 2, y), (x + 2, y))].into_iter().filter_map(|(p, q)| Some((boden(p.0, p.1)?, boden(q.0, q.1)?))).find(|(p, q)| (*p - *q).length() < 1.0 && tief(*p, *q));
            if let Some((p, q)) = paar {
                n += 1;
                let m = p.lerp(q, 0.5);
                for (c, v) in [('x', m.x), ('z', m.z)] {
                    let e = linien.entry((c, runden(v * 20.0))).or_insert((0, 0.0));
                    e.0 += 1;
                    e.1 += m.y - hier.y;
                }
            }
        }
    }
    let mut l: Vec<((char, i64), (usize, f64))> = linien.into_iter().collect();
    l.sort_by_key(|x| core::cmp::Reverse(x.1.0));
    (n, l.into_iter().take(4).map(|((c, v), (n, t))| (format!("{c} = {:.2} ({:.2} m tief)", v as f64 / 20.0, t / n as f64), n)).collect())
}

fn runden(x: f64) -> i64 {
    if x >= 0.0 { (x + 0.5) as i64 } else { -((0.5 - x) as i64) }
}

/// the windows' pixels of a run's middle frame: the frames, the bars and the shutters (the materials of those names; near pieces and
/// stand-ins), where the picture without anti-aliasing changes when they glow, and a pixel around
fn fenster_maske(st: &mut Studio, lauf: &Lauf) -> Result<Vec<bool>, String> {
    let mut w = ruhe::jetzt(st);
    w.aa = Antialias::None;
    stellen(st, &w, &Aus { ao: true, luft: true, schatten: true, ..Aus::default() }, false)?;
    st.sz.scene_mut().ok_or("keine Szene")?.set_bloom(None).map_err(g)?;
    let uhr0 = lauf.zustaende[0].uhr;
    zustand_setzen(st, &lauf.zustaende[VORLAUF + MITTE], &Aus::default(), uhr0);
    let a = st.bild_lesen(0)?;
    st.sz.materialien(&|name, d| if name.starts_with("rahmen") || name.starts_with("laden") {
        d.material.emissive = [3.0, 0.0, 3.0];
    }).map_err(g)?;
    let b = st.bild_lesen(0)?;
    st.sz.materialien(&|_, _| ()).map_err(g)?;
    let (bw, bh) = (st.off.w as usize, st.off.h as usize);
    let m: Vec<bool> = a.chunks_exact(4).zip(b.chunks_exact(4)).map(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12)).collect();
    let mut o = m.clone();
    for y in 1..bh - 1 {
        for x in 1..bw - 1 {
            let i = y * bw + x;
            o[i] = m[i] || m[i - 1] || m[i + 1] || m[i - bw] || m[i + bw];
        }
    }
    Ok(o)
}

/// the pictures beside their references, over all of them, the ground's and the windows' points: the mean error (steps), and how much fine
/// detail (what a blur of a pixel takes away) they have, in percent of the reference's (less than 100: softer)
fn treue(a: &[Vec<f32>], r: &[Vec<f32>], wg: &Wege, wh: (usize, usize)) -> [[f64; 2]; 3] {
    let (w, h) = wh;
    let mut s = [[0.0f64; 4]; 3];
    for (k, (a, r)) in a.iter().zip(r).enumerate() {
        let (wa, wr) = (ruhe::weich(a, w, h, ruhe::WEICH), ruhe::weich(r, w, h, ruhe::WEICH));
        for (i, wo) in wg.wo.iter().enumerate() {
            let q = wo[k];
            if q[0] < 0.0 || q[1] < 0.0 {
                continue;
            }
            let j = ((q[1] + 0.5) as usize).min(h - 1) * w + ((q[0] + 0.5) as usize).min(w - 1);
            // (the last class: a point that was not to be seen one or two pictures before)
            let frisch = k > 1 && (wo[k - 1][0] < 0.0 || wo[k - 2][0] < 0.0) && q[0] > 60.0 && q[0] < w as f32 - 60.0;
            for (s, m) in s.iter_mut().zip([wg.boden[i], wg.fenster[i], frisch]) {
                if m {
                    s[0] += (a[j] - r[j]).abs() as f64;
                    s[1] += (a[j] - wa[j]).abs() as f64;
                    s[2] += (r[j] - wr[j]).abs() as f64;
                    s[3] += 1.0;
                }
            }
        }
    }
    s.map(|s| [s[0] / s[3].max(1.0), s[1] / s[2].max(1e-9) * 100.0])
}

fn karte(f: &[Option<[f32; 3]>]) -> Vec<u8> {
    f.iter().flat_map(|x| match x {
        Some([x, _, _]) => {
            let v = (x * 16.0).min(255.0) as u8;
            [v, v, v, 255]
        }
        // (not counted: dark blue)
        None => [0, 0, 60, 255],
    }).collect()
}

pub(crate) fn raten() -> Vec<f64> {
    crate::arg("--ruhe-rate").unwrap_or_else(|| String::from("55,82.5")).split(',').filter_map(|r| r.trim().parse::<f64>().ok()).filter(|r| *r >= 20.0 && *r <= 400.0).collect()
}

fn plaetze(vorgabe: &[&str]) -> Vec<Platz> {
    let nur = crate::arg("--nur");
    let in_gruppe = |p: &Platz, n: &str| match n {
        "umsehen" => p.hand.grad != 0.0,
        "gehen" => p.hand.grad == 0.0 && matches!(p.kamera, Kamera::Spiel { .. }),
        "bahn" => matches!(p.kamera, Kamera::Bahn { .. }),
        n => n == p.name,
    };
    PLAETZE.iter().filter(|p| match &nur {
        Some(n) => n.split(',').any(|x| in_gruppe(p, x)),
        None => vorgabe.is_empty() || vorgabe.iter().any(|x| in_gruppe(p, x)),
    }).copied().collect()
}

/// the name of a place at a rate, for the files
fn name(p: &Platz, rate: f64) -> String {
    format!("{}_{}", p.name, rate as u32)
}

/// (--ruhe-lupe) the crops around the points asked for, a sheet each: per row of pictures LUPE.3 side by side
fn lupen(dir: &str, name: &str, reihen: &[&[Vec<u8>]], wg: &Wege, wh: (usize, usize)) {
    let Some(a) = crate::arg("--ruhe-lupe") else { return };
    let (lw, lh, f, quer) = LUPE;
    let zeilen = REIHE.div_ceil(quer);
    for (n, p) in a.split(';').enumerate() {
        let Some((x, y)) = p.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<usize>().ok()?, y.trim().parse::<usize>().ok()?))) else { continue };
        let (x, y) = (x.min(wh.0 - 1), y.min(wh.1 - 1));
        let (bw, bh) = (lw * f * quer, (lh * f + 4) * zeilen * reihen.len());
        let mut blatt = vec![255u8; bw * bh * 4];
        for (r, bilder) in reihen.iter().enumerate() {
            let mut bei = wg.wo[y * wh.0 + x][MITTE];
            for (k, b) in bilder.iter().enumerate().filter(|b| !b.1.is_empty()) {
                let q = wg.wo[y * wh.0 + x][k];
                bei = if q[0] < 0.0 { bei } else { q };
                let x0 = ((bei[0] + 0.5) as usize).saturating_sub(lw / 2).min(wh.0 - lw);
                let y0 = ((bei[1] + 0.5) as usize).saturating_sub(lh / 2).min(wh.1 - lh);
                let (bx, by) = (k % quer * lw * f, (r * zeilen + k / quer) * (lh * f + 4));
                for j in 0..lh * f {
                    for i in 0..lw * f - 2 {
                        let von = ((y0 + j / f) * wh.0 + x0 + i / f) * 4;
                        let nach = ((by + j) * bw + bx + i) * 4;
                        blatt[nach..nach + 4].copy_from_slice(&b[von..von + 4]);
                    }
                }
            }
        }
        speichern(dir, &format!("{name}_lupe{n}"), &blatt, bw as u32, bh as u32);
    }
}

/// game2 --ruhe DIR --ruhe-teil fenster: every place at every rate, the picture as the window draws it, against its reference
pub fn fenster(st: &mut Studio, dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let wh = (w as usize, h as usize);
    let t = Tafel::neu();
    out("  je Ort: Flimmern in Stufen (Anteil über 4, über 16), Schwanken (Anteil über 4)\n");
    for rate in raten() {
        for p in plaetze(&[]) {
            let lauf = laufen(st, &p, rate, true)?;
            let ohne = nachspielen(st, &lauf, &Aus::default(), None, &mut Vec::new())?;
            let maske = fenster_maske(st, &lauf)?;
            let (r, tiefen, rbild) = referenz(st, &t, &lauf, &Aus::default(), false)?;
            let wg = wege(&lauf, &tiefen, maske, wh);
            let fehler: Vec<Vec<f32>> = ohne.iter().zip(&r).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect()).collect();
            let fl = flimmern(&ohne, &wg, wh);
            let flr = flimmern(&fehler, &wg, wh);
            let gegen = zahlen(&flr, &wg);
            let tr = treue(&ohne, &r, &wg, wh);
            let name = name(&p, lauf.rate);
            out(&format!("  {name} neben der Referenz: {gegen}\n"));
            out(&format!("  {name} auf der Fläche: {}\n", zahlen(&fl, &wg)));
            out(&format!("  {name} die Referenz selbst: {}\n", zahlen(&flimmern(&r, &wg, wh), &wg)));
            if lauf.grau.iter().zip(&ohne).any(|(a, b)| a != b) {
                out(&format!("  {name} mit Rauch: {}\n", zahlen(&flimmern(&lauf.grau, &wg, wh), &wg)));
            }
            out(&format!("  {name} Fehler neben der Referenz: Boden {:.3}, Fenster {:.3}; Schärfe: Boden {:.1} %, Fenster {:.1} %; frisch aufgedeckt {:.2}; gezählt {:.1} % der Pixel (Boden {}, Fenster {})\n", tr[0][0], tr[1][0], tr[0][1], tr[1][1], tr[2][0], gegen.gueltig, gegen.boden.n, gegen.fenster.n));
            let (n, linien) = loecher(&lauf, &tiefen[MITTE], MITTE, wh);
            out(&format!("  {name} Löcher im Boden: {n} Pixel{}\n", linien.iter().map(|(l, n)| format!("; {l}: {n}")).collect::<String>()));
            speichern(dir, &format!("f_{name}"), &lauf.bild, w, h);
            speichern(dir, &format!("f_{name}_referenz"), &rbild[MITTE], w, h);
            lupen(dir, &format!("f_{name}"), &[&lauf.voll, &rbild], &wg, wh);
            speichern(dir, &format!("f_{name}_flimmern"), &karte(&fl), w, h);
            speichern(dir, &format!("f_{name}_flimmern_referenz"), &karte(&flr), w, h);
            if crate::flag("--ruhe-karten") {
                let m: Vec<u8> = wg.boden.iter().zip(&wg.fenster).flat_map(|(b, f)| [if *f { 255 } else { 0 }, if *b { 255 } else { 0 }, 0, 255]).collect();
                speichern(dir, &format!("f_{name}_masken"), &m, w, h);
            }
            if !lauf.streifen.is_empty() {
                let (_, sw, sh) = streifen_teil(&lauf.bild, w, h, [0.5; 2]);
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

/// the player's figure in each measured picture: where the depth is another one without it
fn figur_masken(st: &mut Studio, lauf: &Lauf) -> Result<Vec<Vec<bool>>, String> {
    let w = ruhe::referenz(&ruhe::jetzt(st));
    stellen(st, &w, &Aus::default(), false)?;
    let mut tiefe = crate::tiefe::Tiefe::new(&st.dev, st.off.w, st.off.h).map_err(g)?;
    let uhr0 = lauf.zustaende[0].uhr;
    let mut masken = Vec::new();
    for z in &lauf.zustaende[VORLAUF..VORLAUF + REIHE] {
        zustand_setzen(st, z, &Aus::default(), uhr0);
        st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
        let mit = tiefe.lesen(&st.dev, &mut st.sz).map_err(g)?;
        st.sz.bild.figur = None;
        let ohne = tiefe.lesen(&st.dev, &mut st.sz).map_err(g)?;
        masken.push(mit.iter().zip(&ohne).map(|(a, b)| a > b).collect());
    }
    Ok(masken)
}

/// a mask with every pixel within `n` of one of it
fn breiter(m: &[bool], bw: usize, bh: usize, n: usize) -> Vec<bool> {
    let zug = |m: &[bool], laenge: usize, zeilen: usize, i: &dyn Fn(usize, usize) -> usize| {
        let mut o = vec![false; m.len()];
        for z in 0..zeilen {
            let mut zuletzt = [None::<usize>; 2];
            for x in 0..laenge {
                for (r, letzt) in zuletzt.iter_mut().enumerate() {
                    let j = i(z, if r == 0 { x } else { laenge - 1 - x });
                    if m[j] {
                        *letzt = Some(x);
                    }
                    o[j] |= letzt.is_some_and(|l| x - l <= n);
                }
            }
        }
        o
    };
    let quer = zug(m, bw, bh, &|z, x| z * bw + x);
    zug(&quer, bh, bw, &|z, y| y * bw + z)
}

/// (--ruhe-lupe) the crops at the places of the screen asked for, the same place in each picture: the figure stands there
fn lupen_fest(dir: &str, name: &str, reihen: &[&[Vec<u8>]], wh: (usize, usize)) {
    let Some(a) = crate::arg("--ruhe-lupe") else { return };
    let (lw, lh, f, quer) = LUPE;
    let zeilen = REIHE.div_ceil(quer);
    for (n, p) in a.split(';').enumerate() {
        let Some((x, y)) = p.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<usize>().ok()?, y.trim().parse::<usize>().ok()?))) else { continue };
        let (x0, y0) = (x.saturating_sub(lw / 2).min(wh.0 - lw), y.saturating_sub(lh / 2).min(wh.1 - lh));
        let (bw, bh) = (lw * f * quer, (lh * f + 4) * zeilen * reihen.len());
        let mut blatt = vec![255u8; bw * bh * 4];
        for (r, bilder) in reihen.iter().enumerate() {
            for (k, b) in bilder.iter().enumerate().filter(|b| !b.1.is_empty()) {
                let (bx, by) = (k % quer * lw * f, (r * zeilen + k / quer) * (lh * f + 4));
                for j in 0..lh * f {
                    for i in 0..lw * f - 2 {
                        let von = ((y0 + j / f) * wh.0 + x0 + i / f) * 4;
                        let nach = ((by + j) * bw + bx + i) * 4;
                        blatt[nach..nach + 4].copy_from_slice(&b[von..von + 4]);
                    }
                }
            }
        }
        speichern(dir, &format!("{name}_lupe{n}"), &blatt, bw as u32, bh as u32);
    }
}

/// so far beside the figure (pixels) its strip goes
const NEBEN: usize = 24;

/// (2026-12-22) game2 --ruhe DIR --ruhe-teil figur: how much the player's figure flickers.  It goes with the camera and its limbs move, so
/// `flimmern`, which follows the town's points, never counts it: here the picture's error beside its reference at a pixel that shows the
/// figure in three pictures running, the middle one against the mean of the others (steps of 255).  `Rand`: within two pixels of the
/// figure's outline; `Saum`: the same outside of it; `Streifen`: from there to
/// NEBEN pixels, where it uncovers the town as the view turns
pub fn figur(st: &mut Studio, dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let (bw, bh) = (w as usize, h as usize);
    let t = Tafel::neu();
    for rate in raten() {
        for p in plaetze(&["figur_steht", "markt_um10", "markt_um30", "markt_geh30", "hohe_strasse"]) {
            let lauf = laufen(st, &p, rate, false)?;
            let mut voll = Vec::new();
            let bilder = nachspielen(st, &lauf, &Aus::default(), None, &mut voll)?;
            let masken = figur_masken(st, &lauf)?;
            let (r, _, rbild) = referenz(st, &t, &lauf, &Aus::default(), false)?;
            let fehler: Vec<Vec<f32>> = bilder.iter().zip(&r).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect()).collect();
            // (inside, at the outline, outside of it: the sum, how many over 4 and over 16 steps, how many; the error's sum)
            // (`allein`: the picture's own change, its reference's own beside it: what jumps in both, a shadow, a pose)
            let mut z = [[0.0f64; 5]; 4];
            let mut allein = [[0.0f64; 4]; 4];
            let mut karte = vec![0u8; bw * bh * 4];
            for k in 1..REIHE - 1 {
                let m = &masken[k];
                let neben = breiter(m, bw, bh, NEBEN);
                for y in 2..bh - 2 {
                    for x in 2..bw - 2 {
                        let i = y * bw + x;
                        let nah = |soll: bool| (-2i32..=2).any(|j| (-2i32..=2).any(|l| m[(i as i32 + j * bw as i32 + l) as usize] == soll));
                        let klasse = if m[i] {
                            if !(masken[k - 1][i] && masken[k + 1][i]) {
                                continue;
                            }
                            nah(false) as usize
                        } else if !neben[i] {
                            continue;
                        } else if nah(true) {
                            2
                        } else {
                            3
                        };
                        let f = (fehler[k][i] - 0.5 * (fehler[k - 1][i] + fehler[k + 1][i])).abs();
                        let s = &mut z[klasse];
                        s[0] += f as f64;
                        s[1] += (f > 4.0) as u8 as f64;
                        s[2] += (f > 16.0) as u8 as f64;
                        s[3] += 1.0;
                        s[4] += fehler[k][i].abs() as f64;
                        for (j, b) in [&bilder, &r].iter().enumerate() {
                            let f = (b[k][i] - 0.5 * (b[k - 1][i] + b[k + 1][i])).abs();
                            allein[klasse][2 * j] += f as f64;
                            allein[klasse][2 * j + 1] += (f > 16.0) as u8 as f64;
                        }
                        if k == MITTE {
                            let v = (f * 16.0).min(255.0) as u8;
                            karte[4 * i..4 * i + 4].copy_from_slice(&[v, if klasse >= 2 { v } else { v / 2 }, if klasse == 0 { 40 } else { 0 }, 255]);
                        }
                    }
                }
            }
            let name = name(&p, lauf.rate);
            for ((n, s), a) in ["innen", "Rand", "Saum", "Streifen"].iter().zip(&z).zip(&allein) {
                let c = s[3].max(1.0);
                out(&format!("  {name} Figur {n}: {:.3} (über 4: {:.2} %, über 16: {:.3} %), Fehler {:.2}, {} Pixel; allein {:.3} (über 16: {:.3} %), die Referenz {:.3} ({:.3} %)\n", s[0] / c, s[1] / c * 100.0, s[2] / c * 100.0, s[4] / c, (s[3] / (REIHE - 2) as f64) as usize,
                             a[0] / c, a[1] / c * 100.0, a[2] / c, a[3] / c * 100.0));
            }
            lupen_fest(dir, &format!("figur_{name}"), &[&voll, &rbild], (bw, bh));
            speichern(dir, &format!("figur_{name}"), &karte, w, h);
            speichern(dir, &format!("figur_{name}_bild"), &lauf.bild, w, h);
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
                f.bild(st, dt, (0.0, 0.0), &eingabe);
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

/// a way to draw a run's pictures again
struct Versuch {
    name: String,
    aus: Aus,
    aa: Option<Antialias>,
    /// other settings of the anti-aliasing over time
    werte: Option<render3d::Temporal>,
}

fn versuche() -> Vec<Versuch> {
    let a = Aus::default();
    let v = |name: &str, aus: Aus, aa: Option<Antialias>, werte: &str| Versuch { name: String::from(name), aus, aa, werte: (!werte.is_empty()).then(|| crate::szene::zeitlich_aus(werte)) };
    if let Some(t) = crate::arg("--versuch") {
        let mut alle = vec![v("wie im Spiel", a, None, "")];
        alle.extend(t.split(';').filter(|x| !x.trim().is_empty()).map(|x| {
            let (n, w) = x.split_once(':').unwrap_or((x, x));
            v(n, a, None, w)
        }));
        return alle;
    }
    vec![
        v("wie im Spiel", a, None, ""),
        v("ohne Wolken", Aus { wolken: true, ..a }, None, ""),
        v("ohne Schatten der Wolken", Aus { wolkenschatten: true, ..a }, None, ""),
        v("die Uhr steht (Wolken und Schatten stehen)", Aus { uhr: true, ..a }, None, ""),
        v("ohne Nebel", Aus { nebel: true, ..a }, None, ""),
        v("ohne Luft", Aus { luft: true, ..a }, None, ""),
        v("ohne ferne Schatten", Aus { fern: true, ..a }, None, ""),
        v("ohne Umgebungsverdeckung", Aus { ao: true, ..a }, None, ""),
        v("Umgebungsverdeckung in voller Auflösung", Aus { ao_voll: true, ..a }, None, ""),
        v("ohne weiche Schatten", Aus { weich: true, ..a }, None, ""),
        v("ohne Schatten der Sonne", Aus { schatten: true, ..a }, None, ""),
        v("eine Kaskade", Aus { kaskaden: 1, ..a }, None, ""),
        v("zwei Kaskaden", Aus { kaskaden: 2, ..a }, None, ""),
        v("ohne Normalenkarten", Aus { normalen: true, ..a }, None, ""),
        v("ohne Texturen", Aus { texturen: true, normalen: true, ..a }, None, ""),
        v("ohne Leute, Wagen, Bahn", Aus { leben: true, ..a }, None, ""),
        v("Mip-Stufen nicht verschoben", a, None, "mip_bias=0"),
        v("ohne Schärfen", a, None, "sharpness=0"),
        v("ohne Hineinziehen der Geschichte", a, None, "clamp=8"),
        v("16 Bilder in Bewegung", a, None, "moving=16"),
        v("32 Bilder in Bewegung", a, None, "moving=32"),
        v("32 Bilder, kaum Hineinziehen", a, None, "moving=32,clamp=3"),
        v("FXAA statt zeitlich", a, Some(Antialias::Fxaa), ""),
        v("keine Kantenglättung", a, Some(Antialias::None), ""),
    ]
}

/// game2 --ruhe DIR --ruhe-teil fenster-ursachen: the same runs drawn again with one part switched off at a time; the picture's own flicker
pub fn ursachen(st: &mut Studio, dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let wh = (w as usize, h as usize);
    let t = Tafel::neu();
    for rate in raten() {
        for p in plaetze(&["markt_um30", "strasse_um30"]) {
            let lauf = laufen(st, &p, rate, false)?;
            let maske = fenster_maske(st, &lauf)?;
            // (with --gegen the reference too: the flicker beside it, the error)
            let gegen = crate::flag("--gegen-referenz");
            let (r, tiefen, rbild) = referenz(st, &t, &lauf, &Aus::default(), !gegen)?;
            let wg = wege(&lauf, &tiefen, maske, wh);
            let name = name(&p, lauf.rate);
            out(&format!("  {name}, im Fenster (mit Rauch): {}\n", zahlen(&flimmern(&lauf.grau, &wg, wh), &wg)));
            if gegen {
                lupen(dir, &format!("u_{name}_ref"), &[&rbild], &wg, wh);
            }
            for (k, v) in versuche().iter().enumerate() {
                st.werte = v.werte;
                let mut voll = Vec::new();
                let grau = nachspielen(st, &lauf, &v.aus, v.aa, &mut voll);
                st.werte = None;
                let grau = grau?;
                let fl = flimmern(&grau, &wg, wh);
                out(&format!("  {name}, {}: {}\n", v.name, zahlen(&fl, &wg)));
                lupen(dir, &format!("u_{name}_{k:02}"), &[&voll], &wg, wh);
                if gegen {
                    let fehler: Vec<Vec<f32>> = grau.iter().zip(&r).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect()).collect();
                    let tr = treue(&grau, &r, &wg, wh);
                    out(&format!("  {name}, {} neben der Referenz: {}; Fehler Boden {:.3}, Fenster {:.3}; Schärfe Boden {:.1} %, Fenster {:.1} %; frisch aufgedeckt {:.2}\n", v.name, zahlen(&flimmern(&fehler, &wg, wh), &wg), tr[0][0], tr[1][0], tr[0][1], tr[1][1], tr[2][0]));
                }
                if crate::flag("--ruhe-karten") {
                    speichern(dir, &format!("u_{name}_{k:02}_flimmern"), &karte(&fl), w, h);
                }
            }
            st.sz.scene_mut().ok_or("keine Szene")?.set_temporal(&crate::szene::zeitlich()).map_err(g)?;
        }
    }
    Ok(())
}

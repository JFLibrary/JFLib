// fernglas -- (military wave 3) the soldier's field glasses: they are in his own hands, on foot and at the observer's place of a vehicle
// (panzer.rs: Platz::Beobachter), and belong to no car.  On the training area only; the town of 1912 has none.
//
//   raise      N puts the weapon away and raises the glasses to the eyes, N again (or a digit) takes them down and the weapon comes back.
//              Running, jumping, crawling and lying down need the hands: the glasses go down (while he only lies down or crawls they come
//              back up by themselves)
//   look       two magnifications (the wheel), the view turns as much slower as it is nearer; the hands tremble: less kneeling, least lying
//              (schuetze.rs: RUHE_SCHWANKEN, the same ease the weapons have), more while he walks or the vehicle drives
//   weite      how far it is to what the middle of the picture shows
//   entdecken  a vehicle of the other side that he keeps in the picture, near enough for the magnification and with no hill, house or wood
//              between, is known after a moment and goes onto the map as a find (aufklaerung.rs: the map's finds are the Pegasus' and his)
//
// Worked out in the fixed tick with physics::math: the same on every system.  The picture: src/bild_fernglas.rs, src/fernglas_hud.rs; how he
// holds them: content/militaer/glashaltung.jfs (soldat.rs: GLAS).

use alloc::string::String;
use alloc::vec::Vec;

use game::View;
use physics::math::{clamp, cos, sin, sqrt};
use physics::{Filter, Vec3};

use crate::beschuss::strahl;
use crate::haltung::Haltung;
use crate::munster::{wald, Gelaende};
use crate::panzer::Platz;
use crate::soldat::GLAS;
use crate::spiel::{Eingabe, Modus, Spiel, DT};
use crate::welt::{EBENE_TUER, EBENE_WELT};

/// the two magnifications
pub const STUFEN: [f64; 2] = [8.0, 15.0];
/// the picture's field of view up to its height with the bare eye (rad; the window's, src/szene.rs: FELD)
pub const FELD: f64 = 55.0 * core::f64::consts::PI / 180.0;
/// from the chest to the eyes (s)
pub const HEBEN: f64 = 0.55;
/// from here on (of `auf`) the picture is the one through the glasses
pub const AM_AUGE: f64 = 0.80;
/// the hands' tremble standing still (rad)
const ZITTERN: f64 = 0.0015;
/// how much more of it at a brisk walk, at 30 km/h on a vehicle
const ZITTERN_GEHEN: f64 = 2.2;
const ZITTERN_FAHREN: f64 = 1.6;
/// how far it measures (m)
pub const MISST: f64 = 6000.0;
/// a vehicle is made out at so many metres for each metre of its half length and each time of the magnification
const ERKENNT: f64 = 62.0;
/// it is looked for so often (ticks), and named after so long in the picture: near, at the limit (s)
pub(crate) const SUCHT: u64 = 6;
const ZEIT: [f64; 2] = [0.6, 2.2];
pub(crate) const ERKANNT: f64 = ZEIT[1];
/// so much wood between hides it (m)
const WALD: f64 = 36.0;

/// what the player does with his field glasses
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fernglas {
    /// he wants them at his eyes; how far they are up (0 the chest, or away .. 1)
    pub gewollt: bool,
    pub auf: f64,
    /// which of STUFEN; the magnification as it eases there
    pub stufe: usize,
    pub mal: f64,
    /// (F3 on foot) seen from outside, F1: through them
    pub aussen: bool,
    /// taken on foot, not at a vehicle's place
    zu_fuss: bool,
    /// the weapon's slot that comes back afterwards
    zurueck: Option<u8>,
    /// how far it is to the middle of the picture (m; None: the sky)
    pub weite: Option<f64>,
    /// the vehicles in the picture: whose, for how long (s); from ZEIT on it is on the map
    sieht: Vec<(usize, f64)>,
}

impl Fernglas {
    /// they are in his hands (the weapon is not)
    pub fn in_der_hand(&self) -> bool {
        self.gewollt || self.auf > 0.0
    }

    /// the picture is the one through them
    pub fn am_auge(&self) -> bool {
        self.auf >= AM_AUGE && !self.aussen
    }

    /// how far the picture has gone from the bare eye's to theirs (0 .. 1)
    pub fn durchblick(&self) -> f64 {
        if self.aussen {
            return 0.0;
        }
        let k = clamp((self.auf - AM_AUGE) / (1.0 - AM_AUGE), 0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    }

    /// how many times nearer the picture is now
    pub fn vergroesserung(&self) -> f64 {
        1.0 + (self.mal.max(1.0) - 1.0) * self.durchblick()
    }

    /// the vehicles of the other side he has made out and has in the picture now (whose)
    pub fn erkannt(&self) -> impl Iterator<Item = usize> + '_ {
        self.sieht.iter().filter(|x| x.1 >= ZEIT[1]).map(|x| x.0)
    }

    /// the tremble at a tick [right, up] (rad): the breath and two slow waves, the pulse's small one on top
    fn zittern(takt: f64, a: f64) -> [f64; 2] {
        let t = takt * DT;
        [a * (0.62 * sin(1.21 * t) + 0.34 * sin(2.93 * t + 1.1) + 0.12 * sin(11.3 * t + 0.4)), a * (0.72 * sin(1.57 * t + 0.6) + 0.30 * sin(3.41 * t) + 0.13 * sin(9.7 * t + 2.0))]
    }
}

/// a wood between two places hides what is behind it: the line of sight below its tops for more than WALD metres
pub(crate) fn wald_dazwischen(g: &Gelaende, a: Vec3, b: Vec3) -> bool {
    let d = b - a;
    let l = sqrt(d.x * d.x + d.z * d.z).max(1.0);
    let schritt = (l / 160.0).max(9.0);
    let (mut w, mut im_wald) = (schritt, 0.0);
    while w < l - 6.0 {
        let q = a + d * (w / l);
        if wald(q.x, q.z) > 0.3 && q.y < g.hoehe(q.x, q.z) + 11.0 {
            im_wald += schritt;
            if im_wald > WALD {
                return true;
            }
        }
        w += schritt;
    }
    false
}

impl Spiel {
    /// he may take them now: on foot on the training area, at an observer's place
    fn fernglas_geht(&self) -> bool {
        match self.modus {
            Modus::ZuFuss => self.karte.is_some() && self.schirm.is_none() && self.gespraech.is_none(),
            // (a head on a mast is there instead of them: mast.rs)
            Modus::ImPanzer => self.platz() == Some(Platz::Beobachter) && self.panzer().is_some_and(|p| p.mast.is_none()),
            Modus::ImAuto => false,
        }
    }

    /// (before the tick) the keys while the glasses are in his hands -> what is left of the input for the rest of the game
    pub(crate) fn fernglas_tick(&mut self, e: &Eingabe) -> Eingabe {
        let mut a = *e;
        let zu_fuss = self.modus == Modus::ZuFuss;
        // (getting in or out needs the hands: they are away)
        if !self.fernglas_geht() || self.glas.in_der_hand() && self.glas.zu_fuss != zu_fuss {
            if self.glas != Fernglas::default() {
                self.glas = Fernglas { stufe: self.glas.stufe, ..Fernglas::default() };
            }
            return a;
        }
        // ---- taken, put down
        if e.fernglas {
            self.glas.gewollt = !self.glas.gewollt;
            if self.glas.gewollt {
                (self.glas.aussen, self.glas.zu_fuss) = (false, zu_fuss);
            }
        }
        if zu_fuss && self.glas.gewollt && (e.laufen && (e.vor != 0.0 || e.seite != 0.0) || e.springen) {
            self.glas.gewollt = false;
        }
        if !self.glas.in_der_hand() {
            return a;
        }
        // ---- the weapon goes away for them and comes back after them; a digit is the weapon he wants instead
        if let Some(s) = self.schuetze.as_mut().filter(|_| zu_fuss) {
            if let Some(k) = e.waffe.filter(|k| *k < 3) {
                self.glas.gewollt = false;
                self.glas.zurueck = Some(k).filter(|k| s.faecher.get(*k as usize).is_some_and(|f| f.is_some()));
            } else if s.soll.is_some() {
                self.glas.zurueck = s.soll;
            }
            s.soll = None;
        }
        // (the hands are busy: with the weapon still, on the ground)
        let boden = zu_fuss && (self.haltung.legt_sich() || self.haltung.haltung == Haltung::Liegen && self.tempo() > 0.15);
        let frei = !boden && !(zu_fuss && self.schuetze.as_ref().is_some_and(|s| s.hand.is_some()));
        if self.glas.auf <= 0.0 {
            self.glas.mal = STUFEN[self.glas.stufe];
        }
        self.glas.auf = clamp(self.glas.auf + if self.glas.gewollt && frei { DT } else { -DT } / HEBEN, 0.0, 1.0);
        if !self.glas.gewollt && self.glas.auf <= 0.0 {
            // (away: the weapon in the same tick, the view does not jump out of the head in between)
            let k = self.glas.zurueck.take();
            if let Some(s) = self.schuetze.as_mut().filter(|_| zu_fuss) {
                s.soll = k;
            }
            (self.glas.weite, self.glas.sieht) = (None, Vec::new());
            return Eingabe { waffe: None, ..a };
        }
        // ---- the two magnifications; the view turns slower
        if a.zoom != 0.0 {
            self.glas.stufe = usize::from(a.zoom > 0.0);
        }
        self.glas.mal += (STUFEN[self.glas.stufe] - self.glas.mal) * 0.2;
        let nah = self.glas.vergroesserung();
        (a.blick_x, a.blick_y, a.zoom) = (a.blick_x / nah, a.blick_y / nah, 0.0);
        if zu_fuss {
            if let Some(p) = a.platz.take() {
                self.glas.aussen = p == 2;
            }
            // (no trigger, no reload; and R does not put every vehicle back while his weapon only hangs at his side)
            (a.feuer, a.halten, a.mg, a.nachladen, a.arbeit, a.waffe) = (false, false, false, false, false, None);
            a.zuruecksetzen &= self.schuetze.is_none();
        }
        a
    }

    /// (after the vehicles' tick) what he sees through them: how far it is, whose vehicles
    pub(crate) fn fernglas_schauen(&mut self) {
        // (the soldier's picture: they are what his hands hold, before the chest and at the eyes)
        if self.modus == Modus::ZuFuss && self.glas.in_der_hand() && self.soldat_waffe.is_none_or(|w| w == GLAS) {
            (self.soldat_waffe, self.soldat_zielt) = (Some(GLAS), self.glas.gewollt && self.glas.auf > 0.0);
        } else if self.soldat_waffe == Some(GLAS) {
            (self.soldat_waffe, self.soldat_zielt) = (None, false);
        }
        if !self.glas.am_auge() || !self.takt.is_multiple_of(SUCHT) {
            if !self.glas.am_auge() {
                self.glas.weite = None;
                self.glas.sieht.clear();
            }
            return;
        }
        let v = self.ansicht();
        let eigen = self.panzer().filter(|_| self.modus == Modus::ImPanzer).map(|p| p.nr);
        // (the vehicles as a shell meets them, with their turrets: the physics' own bodies are the hulls alone)
        let ziele = self.gefecht.as_ref().map_or_else(Vec::new, |g| g.ziele(&self.sim));
        self.glas.weite = strahl(&self.sim, &ziele, eigen, v.eye, v.forward, MISST).map(|h| h.t);
        let mal = self.glas.vergroesserung();
        let alt = core::mem::take(&mut self.glas.sieht);
        let (neu, gefunden) = self.absuchen(&v, mal, alt, eigen);
        self.glas.sieht = neu;
        if let Some((art, weit)) = gefunden {
            self.melde("Entdeckt und auf der Karte: {} in {} m.", alloc::vec![String::from(art.name()), alloc::format!("{}", rund(weit))]);
        }
    }

    /// the vehicles of the other side in a picture that is `mal` times nearer (the glasses', a drone's camera: drohnenflug.rs), `alt`: those it saw a
    /// moment ago -> those it sees now and for how long, the last one that was made out just now: its kind, how far
    pub(crate) fn absuchen(&mut self, v: &View, mal: f64, mut alt: Vec<(usize, f64)>, eigen: Option<usize>) -> (Vec<(usize, f64)>, Option<(crate::bauart::Art, f64)>) {
        // ---- in the round picture (fernglas_hud.rs: a little less than its height)
        let rand = cos(0.42 * FELD / mal);
        let mut neu: Vec<(usize, f64)> = Vec::new();
        let mut gefunden = None;
        if let Some(g) = self.gefecht.as_mut() {
            for (i, p) in g.panzer.iter().enumerate() {
                if p.seite == g.seite || p.zerstoert() || p.zug.is_some() || eigen == Some(p.nr) {
                    continue;
                }
                let l = p.lage(&self.sim);
                let mitte = l.transform_point(Vec3::new(0.0, 0.6 * p.bau.halb.y + 0.9, 0.0));
                let d = mitte - v.eye;
                let weit = d.length().max(1.0);
                let reicht = ERKENNT * p.bau.halb.z.max(p.bau.halb.x) * mal;
                if weit > reicht || v.forward.dot(d * (1.0 / weit)) < rand {
                    continue;
                }
                // (up to its hull: a hill, a house; then the wood)
                let bis = (weit - p.bau.halb.z - 0.5).max(0.0);
                if self.sim.world().ray_cast(v.eye, d * (1.0 / weit), bis, &Filter::mask(EBENE_WELT | EBENE_TUER)).is_some() {
                    continue;
                }
                if self.karte.as_ref().is_some_and(|k| wald_dazwischen(&k.gelaende, v.eye, mitte)) {
                    continue;
                }
                let vorher = alt.iter_mut().find(|x| x.0 == i).map_or(0.0, |x| x.1);
                // (by the time it takes at this distance: 2.2 s of the measure are 0.6 s near by)
                let dauer = ZEIT[0] + (ZEIT[1] - ZEIT[0]) * weit / reicht;
                let jetzt = vorher + SUCHT as f64 * DT * ZEIT[1] / dauer;
                if jetzt >= ZEIT[1] {
                    let faehrt = p.tempo(&self.sim).abs() > 0.8;
                    if g.aufklaerung.gesehen(i, p.bau.art, [l.pos.x, l.pos.z], faehrt) {
                        gefunden = Some((p.bau.art, weit));
                    }
                }
                neu.push((i, jetzt.min(2.0 * ZEIT[1])));
            }
        }
        (neu, gefunden)
    }

    /// the view trembles as the hands do (nothing while the glasses are down)
    pub(crate) fn fernglas_blick(&self, v: View) -> View {
        let k = self.glas.durchblick();
        if k <= 0.0 {
            return v;
        }
        let bewegt = match self.modus {
            Modus::ImPanzer => 1.0 + ZITTERN_FAHREN * clamp(self.panzer().map_or(0.0, |p| p.tempo(&self.sim).abs()) / 8.3, 0.0, 1.5),
            _ => self.ruhe().schwanken * (1.0 + ZITTERN_GEHEN * clamp(self.tempo() / 1.5, 0.0, 1.5)),
        };
        let z = Fernglas::zittern(self.takt as f64, ZITTERN * bewegt * k);
        let forward = (v.forward + v.right() * z[0] + v.up * z[1]).normalize_or_zero();
        View { eye: v.eye, forward, up: (v.up - forward * v.up.dot(forward)).normalize_or_zero() }
    }
}

/// a distance as it is said and shown (m): to the metre near by, to 5, to 10 far away
pub fn rund(weit: f64) -> i64 {
    let s = if weit < 200.0 { 1.0 } else if weit < 1000.0 { 5.0 } else { 10.0 };
    ((weit / s + 0.5) as i64) * s as i64
}

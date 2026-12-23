// mast -- (Munster) a scout car's observation head on its mast (the Fennek): it stands on the roof, or a good metre higher on two tubes, so that the
// car waits behind a rise and only the head looks over it
//
//   Technik    what the model's file says of it (Bauart::mast): the joints (GELENKE: "mast", its second tube with "mit", twice "kopf"), the eye
//              (MAST_AUGE), the way of the gun that the tubes stand in
//   the key    B at every seat: out or in.  Out it goes only at a walk; until it is in again the car drives no faster than one (panzer.rs: lenken)
//   the look   at the observer's seat (Platz::Beobachter) through the head: the mouse turns it, the wheel is the zoom, N the thermal picture.  It
//              stays on its bearing while the car turns under it, its picture level
//   the find   a vehicle of the other side that is in the picture for a moment, near enough and with no hill, house, wood or smoke between, goes
//              onto the map (aufklaerung.rs), for the howitzers and the crews too (Gefecht::hinweise).  While the player drives or fires, or a crew
//              of its own has the car, the observer sweeps the head from side to side and reports by himself
//
// Worked out in the fixed tick with physics::math: the same on every system.  The picture: src/mast_hud.rs; how a crew uses it: spaeher.rs.

use alloc::string::String;
use alloc::vec::Vec;

use game::camera::wrap_angle;
use game::View;
use physics::math::{atan2, clamp, cos, sqrt};
use physics::{Filter, Iso, Simulation, Vec3};

use crate::bauart::{Bauart, Bewegung, Gruppe, Nutzen, Teil};
use crate::beschuss::strahl;
use crate::fernglas::{rund, wald_dazwischen, FELD, MISST};
use crate::gefecht::Gefecht;
use crate::munster::Gelaende;
use crate::panzer::{dreh, einheit, gelenk_iso, hin, im_rumpf, Befehl, Hand, Panzer, Platz, VORN};
use crate::spiel::{Modus, Spiel, DT};
use crate::welt::{EBENE_TUER, EBENE_WELT};

const GRAD: f64 = core::f64::consts::PI / 180.0;

/// the head's three magnifications; the one the observer sweeps with by himself
pub const STUFEN: [f64; 3] = [2.0, 6.0, 14.0];
const ALLEIN: f64 = 6.0;
/// no faster than this with the mast out (m/s: a brisk walk), so fast it may still roll as the mast starts
pub const SCHRITT: f64 = 1.4;
const SCHRITT_NOCH: f64 = 2.2;
/// a vehicle is made out at so many metres for each metre of its half length and each time of the magnification; so much farther by its warmth
const ERKENNT: f64 = 62.0;
const WARM: f64 = 1.25;
/// it is looked for so often (ticks), and named after so long in the picture: near, at the limit (s)
const SUCHT: u64 = 6;
const ZEIT: [f64; 2] = [0.5, 2.0];
/// the crew's own sweep: how far to each side (rad), how fast (rad/s), what it sees beside the middle, how long it stays on somebody it knows (s)
const SCHWENKT: f64 = 78.0 * GRAD;
const SCHWENK_TEMPO: f64 = 16.0 * GRAD;
const SCHWENK_FELD: f64 = 24.0 * GRAD;
const BLEIBT: f64 = 1.5;
/// from this share of its way on the head is out: the sweep begins, the tubes stand in the gun's way
const DRAUSSEN: f64 = 0.02;
const OBEN: f64 = 0.85;
/// how wide the tubes and the head are for the barrel that passes them (m to each side)
const BREIT: f64 = 0.30;
/// the turret goes out of their way by itself (rad/s)
const WEG_DAVON: f64 = 0.9;
/// so near to the edge it counts as there (rad)
const AM_RAND: f64 = 1e-3;
/// so long between two reports of a car the player is not in (s)
const MELDEPAUSE: f64 = 14.0;

/// what a model's file says of its mast
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Technik {
    /// the joints: the lower tube (Nutzen::Mast), what turns, what nods (both Nutzen::Kopf)
    pub hub: usize,
    pub gier: usize,
    pub nick: usize,
    /// the eye in the frame of what nods
    pub auge: Vec3,
    /// where the turret would point at the tubes, how far to each side of that the barrel does not go by (rad; None: the gun is too short for it)
    pub sperrt: Option<[f64; 2]>,
}

impl Technik {
    /// (bauart.rs, once the joints are read)
    pub fn aus(b: &Bauart, auge: Vec3) -> Result<Technik, String> {
        let kopf: Vec<usize> = b.gelenke.iter().enumerate().filter(|(_, g)| g.nutzen == Nutzen::Kopf && g.art == Bewegung::Dreh).map(|(k, _)| k).collect();
        let hub = b.gelenke.iter().position(|g| g.nutzen == Nutzen::Mast && g.art == Bewegung::Schub && g.bis > 0.0);
        let (Some(hub), &[gier, nick]) = (hub, kopf.as_slice()) else { return Err(String::from("MAST_AUGE: ein Gelenk \"mast\" (schub) und zwei \"kopf\" (dreh) erwartet")) };
        let fuss = b.gelenke[hub].ort;
        let (x, z) = (fuss.x - b.turm_x, fuss.z - b.turm_z);
        let weit = sqrt(x * x + z * z);
        Ok(Technik { hub, gier, nick, auge, sperrt: (weit < b.muendung + BREIT).then(|| [atan2(x, z), atan2(BREIT, weit)]) })
    }
}

/// the mast as it stands (Panzer::mast)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mast {
    /// it shall be out
    pub gewollt: bool,
    /// where the head looks: to the left of where the car points, up (both on the level: rad)
    pub blick: [f64; 2],
    /// which of STUFEN, the magnification as it glides there
    pub stufe: usize,
    pub zoom: f64,
    /// the thermal picture
    pub waerme: bool,
    /// how far it is to the middle of the picture (m; None: the sky, or nobody at the observer's seat)
    pub weite: Option<f64>,
    /// somebody is at its screen; it is the player himself
    pub besetzt: bool,
    pub selbst: bool,
    /// where the car pointed a tick ago
    kurs: Option<f64>,
    /// the crew's sweep: about where (to the left of the car's bearing), to the left or the right; whom it stays on (where the head looks then), for how long
    mitte: f64,
    links: bool,
    bleibt: Option<([f64; 2], f64)>,
    /// the vehicles in the picture: whose, for how long (s); from ZEIT on it is on the map
    sieht: Vec<(usize, f64)>,
    /// since the last report (s)
    gesagt: f64,
}

impl Mast {
    pub fn neu() -> Mast {
        Mast { zoom: STUFEN[0], gesagt: MELDEPAUSE, ..Mast::default() }
    }

    /// the vehicles of the other side made out and in the picture now (whose)
    pub fn erkannt(&self) -> impl Iterator<Item = usize> + '_ {
        self.sieht.iter().filter(|x| x.1 >= ZEIT[1]).map(|x| x.0)
    }

    /// the magnification it looks with
    fn mal(&self) -> f64 {
        if self.selbst { self.zoom } else { ALLEIN }
    }
}

/// where a hull points on the level (rad: 0 along +z, to the left positive)
fn kurs(l: &Iso) -> f64 {
    let v = l.rot.rotate(VORN);
    atan2(v.x, v.z)
}

impl Panzer {
    /// how far the mast is out (0 in or none .. 1)
    pub fn mast_aus(&self) -> f64 {
        self.bau.mast.as_ref().map_or(0.0, |m| clamp(self.gelenke[m.hub] / self.bau.gelenke[m.hub].bis, 0.0, 1.0))
    }

    /// the tubes are out or on their way: no faster than a walk
    pub fn mast_haelt(&self) -> bool {
        self.mast.as_ref().is_some_and(|m| m.gewollt) || self.mast_aus() > DRAUSSEN
    }

    /// the head on it is whole (its part is the hull's sight; the gun's own is the barrel's)
    pub fn kopf_ganz(&self) -> bool {
        self.bau.module.iter().zip(&self.schaden.teile).all(|(m, h)| m.teil != Teil::Optik || m.gruppe != Gruppe::Wanne || *h > 0.0)
    }

    /// (before the step) the key, the observer's hands, his own sweep -> what is said of it
    pub(crate) fn mast_tick(&mut self, hand: &Hand, l: &Iso) -> Option<&'static str> {
        let t = self.bau.mast?;
        let (ganz, schnell, da) = (self.kopf_ganz(), self.fahrt.abs() > SCHRITT_NOCH, self.mast_aus());
        let (lo, hi) = (self.bau.gelenke[t.nick].von, self.bau.gelenke[t.nick].bis);
        let platz = self.platz;
        let m = self.mast.as_mut()?;
        m.gesagt += DT;
        m.besetzt = ganz && !matches!(hand, Hand::Niemand);
        m.selbst = matches!(hand, Hand::Spieler(_)) && platz == Platz::Beobachter;
        // (it keeps its bearing while the car turns under it)
        let k = kurs(l);
        if let Some(alt) = m.kurs.replace(k).filter(|_| m.besetzt) {
            m.blick[0] = wrap_angle(m.blick[0] - wrap_angle(k - alt));
        }
        let mut sagt = None;
        match hand {
            Hand::Niemand => {}
            Hand::Besatzung(a) => {
                m.gewollt = a.mast.is_some() && (m.gewollt || !schnell);
                m.mitte = a.mast.unwrap_or(0.0);
            }
            Hand::Spieler(b) => {
                m.mitte = 0.0;
                if b.arbeit {
                    sagt = Some(if !m.gewollt && schnell {
                        "Zum Ausfahren des Masts langsamer fahren."
                    } else {
                        m.gewollt = !m.gewollt;
                        if m.gewollt { "Der Mast fährt aus." } else { "Der Mast fährt ein." }
                    });
                }
            }
        }
        match hand {
            Hand::Spieler(b) if m.selbst => {
                if ganz {
                    m.hand(b, &[lo, hi]);
                }
            }
            _ if m.besetzt && da >= OBEN => m.schwenken(&[lo, hi]),
            _ => (m.bleibt, m.sieht) = (None, Vec::new()),
        }
        sagt
    }

    /// (after the step) the tubes on their way, the head where it shall look
    pub(crate) fn mast_nach(&mut self, l: &Iso) {
        let Some(t) = self.bau.mast else { return };
        // (a wreck's stays as it is)
        if self.zerstoert() {
            return;
        }
        let Some(m) = &self.mast else { return };
        let bau = self.bau.clone();
        let g = &bau.gelenke;
        // (not while the barrel is over it: the turret goes aside first)
        let frei = t.sperrt.is_none_or(|[mitte, halb]| wrap_angle(self.turm - mitte).abs() >= halb - AM_RAND);
        let soll = if m.gewollt { if frei { g[t.hub].bis } else { self.gelenke[t.hub] } } else { g[t.hub].ruhe };
        self.gelenke[t.hub] = hin(self.gelenke[t.hub], soll, g[t.hub].tempo * DT);
        // (somebody at its screen: where he looks, level; else home)
        let q = if m.besetzt && (m.selbst || m.gewollt) {
            // (the bearing it had before the step: the car has turned under it since)
            let k = m.kurs.unwrap_or_else(|| kurs(l)) + m.blick[0];
            im_rumpf(l, dreh([k, m.blick[1]]).rotate(VORN))
        } else {
            [0.0; 2]
        };
        let um = wrap_angle(q[0] - self.gelenke[t.gier]);
        // (the ways round are as long: over the back too)
        self.gelenke[t.gier] = wrap_angle(self.gelenke[t.gier] + clamp(um, -2.0 * g[t.gier].tempo * DT, 2.0 * g[t.gier].tempo * DT));
        self.gelenke[t.nick] = hin(self.gelenke[t.nick], clamp(q[1], g[t.nick].von, g[t.nick].bis), 2.0 * g[t.nick].tempo * DT);
        for (k, x) in g.iter().enumerate().filter(|(_, x)| x.wie == Some(t.hub)) {
            self.gelenke[k] = x.von + (self.gelenke[t.hub] - g[t.hub].von) / (g[t.hub].bis - g[t.hub].von) * (x.bis - x.von);
        }
    }

    /// the turret does not go through the tubes; it stands over them as the mast shall go out: aside by the shorter way
    pub(crate) fn am_mast_vorbei(&mut self, vorher: f64) {
        let Some([mitte, halb]) = self.bau.mast.and_then(|t| t.sperrt).filter(|_| self.mast_haelt()) else { return };
        let (a, n) = (wrap_angle(vorher - mitte), wrap_angle(self.turm - mitte));
        let seite = if a < 0.0 { -1.0 } else { 1.0 };
        // (its stabilizer moves it by a hair on a slope: that is still at the edge, and from there it turns away again)
        if a.abs() < halb - AM_RAND {
            (self.turm, self.turm_tempo) = (wrap_angle(mitte + hin(a, seite * halb, WEG_DAVON * DT)), 0.0);
        } else if n.abs() < halb {
            (self.turm, self.turm_tempo) = (wrap_angle(mitte + seite * halb), if (n - a) * seite > 0.0 { self.turm_tempo } else { 0.0 });
        }
    }

    /// the same, whoever sits there (the tests)
    pub fn ansicht_kopf(&self, sim: &Simulation) -> Option<View> {
        self.ansicht_mast(&self.lage(sim))
    }

    /// through the head: its picture level
    pub(crate) fn ansicht_mast(&self, l: &Iso) -> Option<View> {
        let t = self.bau.mast?;
        let k = gelenk_iso(&self.bau, l, self.turm, self.rohr, &self.gelenke, t.nick);
        let forward = k.rot.rotate(VORN);
        let up = einheit(Vec3::Y - forward * forward.y, l.rot.rotate(Vec3::Y));
        Some(View { eye: k.transform_point(t.auge), forward, up })
    }
}

impl Mast {
    /// the player at the observer's screen
    fn hand(&mut self, b: &Befehl, nick: &[f64; 2]) {
        self.bleibt = None;
        if b.waerme {
            self.waerme = !self.waerme;
        }
        if b.zoom != 0.0 {
            self.stufe = if b.zoom > 0.0 { (self.stufe + 1).min(STUFEN.len() - 1) } else { self.stufe.saturating_sub(1) };
        }
        self.zoom += (STUFEN[self.stufe] - self.zoom) * 0.2;
        self.blick[0] = wrap_angle(self.blick[0] - b.blick[0] / self.zoom);
        self.blick[1] = clamp(self.blick[1] - b.blick[1] / self.zoom, nick[0], nick[1]);
    }

    /// the observer by himself: from side to side, a moment on whom he finds
    fn schwenken(&mut self, nick: &[f64; 2]) {
        let zu = |von: [f64; 2], nach: [f64; 2], t: f64| [wrap_angle(von[0] + clamp(wrap_angle(nach[0] - von[0]), -t, t)), hin(von[1], clamp(nach[1], nick[0], nick[1]), t)];
        if let Some((wohin, t)) = self.bleibt.as_mut() {
            *t -= DT;
            let (nach, vorbei) = (*wohin, *t <= 0.0);
            self.blick = zu(self.blick, nach, 90.0 * GRAD * DT);
            if vorbei {
                self.bleibt = None;
            }
            return;
        }
        let ende = wrap_angle(self.mitte + if self.links { SCHWENKT } else { -SCHWENKT });
        self.blick = zu(self.blick, [ende, -0.6 * GRAD], SCHWENK_TEMPO * DT);
        if wrap_angle(self.blick[0] - ende).abs() < 0.02 {
            self.links = !self.links;
        }
    }
}

/// somebody in the picture
struct Fund {
    wer: usize,
    weit: f64,
    /// where the head would have to look: to the left of the car's bearing, up
    richtung: [f64; 2],
    /// how long it has been in the picture, by the measure of ZEIT[1]
    seit: f64,
}

/// whom the head of the `i`-th vehicle sees
fn im_bild(g: &Gefecht, sim: &Simulation, land: Option<&Gelaende>, i: usize, v: &View) -> Vec<Fund> {
    let p = &g.panzer[i];
    let Some(m) = &p.mast else { return Vec::new() };
    let mal = m.mal();
    let rand = cos(if m.selbst { 0.46 * FELD / mal } else { SCHWENK_FELD });
    let eigen = kurs(&p.lage(sim));
    let mut aus = Vec::new();
    for (k, q) in g.panzer.iter().enumerate() {
        if k == i || q.seite == p.seite || q.zerstoert() || q.zug.is_some() || q.fracht.is_some() {
            continue;
        }
        let l = q.lage(sim);
        let mitte = l.transform_point(Vec3::new(0.0, 0.6 * q.bau.halb.y + 0.9, 0.0));
        let d = mitte - v.eye;
        let weit = d.length().max(1.0);
        let reicht = ERKENNT * q.bau.halb.z.max(q.bau.halb.x) * mal * if m.waerme { WARM } else { 1.0 };
        let r = d * (1.0 / weit);
        if weit > reicht || v.forward.dot(r) < rand {
            continue;
        }
        // (up to its hull: a hill, a house; the smoke; then the wood)
        let bis = (weit - q.bau.halb.z - 0.5).max(0.0);
        if sim.world().ray_cast(v.eye, r, bis, &Filter::mask(EBENE_WELT | EBENE_TUER)).is_some() || p.wolken.verdeckt(v.eye, mitte) || land.is_some_and(|x| wald_dazwischen(x, v.eye, mitte)) {
            continue;
        }
        let vorher = m.sieht.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
        let dauer = ZEIT[0] + (ZEIT[1] - ZEIT[0]) * weit / reicht;
        let seit = (vorher + SUCHT as f64 * DT * ZEIT[1] / dauer).min(2.0 * ZEIT[1]);
        aus.push(Fund { wer: k, weit, richtung: [wrap_angle(atan2(r.x, r.z) - eigen), atan2(r.y, sqrt(r.x * r.x + r.z * r.z))], seit });
    }
    aus
}

impl Spiel {
    /// (after the vehicles' tick) what the heads on their masts see: onto the map, and it is said
    pub(crate) fn mast_schauen(&mut self) {
        let drin = self.modus == Modus::ImPanzer;
        let takt = self.takt;
        let Some(g) = self.gefecht.as_mut() else { return };
        let land = self.karte.as_ref().map(|k| &*k.gelaende);
        let mut satz = None;
        for i in 0..g.panzer.len() {
            let p = &g.panzer[i];
            let Some(m) = p.mast.as_ref().filter(|m| m.besetzt && (m.selbst || p.mast_aus() >= OBEN)) else {
                if let Some(m) = g.panzer[i].mast.as_mut() {
                    m.weite = None;
                    m.sieht.clear();
                }
                continue;
            };
            if !(takt + i as u64).is_multiple_of(SUCHT) {
                continue;
            }
            let selbst = m.selbst;
            let Some(v) = p.ansicht_mast(&p.lage(&self.sim)) else { continue };
            let weite = if selbst { strahl(&self.sim, &g.ziele(&self.sim), Some(p.nr), v.eye, v.forward, MISST).map(|h| h.t) } else { None };
            let funde = im_bild(g, &self.sim, land, i, &v);
            let (seite, mein) = (p.seite, drin && i == g.mein);
            // ---- onto the map: those of the player's side report to him
            let mut neu = None;
            for f in funde.iter().filter(|f| f.seit >= ZEIT[1] && seite == g.seite) {
                let q = &g.panzer[f.wer];
                let (art, ort, faehrt) = (q.bau.art, q.lage(&self.sim).pos, q.tempo(&self.sim).abs() > 0.8);
                if g.aufklaerung.vom_mast(f.wer, art, [ort.x, ort.z], faehrt) {
                    neu = Some((art, f.weit));
                }
            }
            let Some(m) = g.panzer[i].mast.as_mut() else { continue };
            // (the crew's own: it stays on the one it has not named yet, the nearest first)
            if !selbst && m.bleibt.is_none() {
                m.bleibt = funde.iter().filter(|f| f.seit < ZEIT[1]).min_by(|a, b| a.weit.total_cmp(&b.weit)).map(|f| (f.richtung, BLEIBT));
            }
            m.weite = weite;
            m.sieht = funde.iter().map(|f| (f.wer, f.seit)).collect();
            if let Some((art, weit)) = neu.filter(|_| mein || m.gesagt >= MELDEPAUSE) {
                m.gesagt = 0.0;
                let name = String::from(art.name());
                satz = Some(match (selbst, mein) {
                    (true, _) => ("Entdeckt und auf der Karte: {} in {} m.", alloc::vec![name, alloc::format!("{}", rund(weit))]),
                    (_, true) => ("Der Beobachter meldet: {} in {} m.", alloc::vec![name, alloc::format!("{}", rund(weit))]),
                    _ => ("Der Fennek meldet: {}. Auf der Karte (M).", alloc::vec![name]),
                });
            }
        }
        if let Some((text, werte)) = satz {
            self.melde(text, werte);
        }
    }
}

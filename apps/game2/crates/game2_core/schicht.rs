//! (Wave 5, part 2) The tram's shift: the player drives line 1, once round or one way.
//!
//! At each end of the line the man who sets the cars off stands beside the stop.  He offers a shift (content/spiel/geschichte/
//! fahrten.txt); the picture goes dark for a moment, the car stands at his stop with its gates open and the player at the controls of
//! its front platform.  From then on the car is the player's (bahn.rs, Fahrer::Spieler): `vor` turns the controller notch by notch
//! and the brake's wheel behind it, `bremse` puts the brake on at once, `hupe` rings the foot bell, `benutzen` works the gates, at
//! the end of the line sends him through the car to the other platform (the pole swings round meanwhile).  A stop is a stretch of
//! HALT_NAH on both sides of its place.  Off he gets with `kuppeln` or, after a while of doing nothing, by himself; the timetable's
//! driver takes the car over at once, so that the traffic never waits for nobody.
//!
//! What he is paid for: the time against a timetable of the line's own speeds (never a clock in the picture), how calmly he drove
//! (braking hard, bends too fast), stops where people were left.  He hears it in words when he has himself paid.
//!
//! State::  Spiel::fahrten -> Fahrten::schicht; in the save and the checksum with the errands' (section FAHR).

use alloc::string::String;
use alloc::vec::Vec;

use game::camera::wrap_angle;
use game::save::{Reader, SaveError, Writer};
use game::story::{CounterOp, Effect, Facts, Story};
use physics::math::{clamp, sincos, sqrt};
use physics::{CharacterState, Iso, Vec3};

use crate::ablauf::Summe;
use crate::bahn::{Bahn, Fahrer, Linie, STUFEN};
use crate::fahrten::{wuerfel, Gestalt, Tut, NUMMER};
use crate::passanten::fahrgaeste::{Tore, VOR_DEM_TOR};
use crate::passanten::{Art, Passanten};
use crate::spiel::{Eingabe, Ereignis, Hinweis, Spiel, DT, TAKTE};
use crate::umfeld::{Absicht, Art as Hinderart, Hindernis};

/// a car that stands so near a stop's place stands at the stop (m)
pub const HALT_NAH: f64 = 4.0;
/// the picture is dark after so many ticks, and stays so for so many
const DUNKEL: u32 = 34;
const BLEIBT: u32 = 14;
/// people have to get off the rails before the car stands there: waited for so long before the picture goes dark, and once more in the dark
const RAEUMEN: u32 = 12 * TAKTE;
const RAEUMEN_DUNKEL: u32 = 2 * TAKTE;
/// the man at the line's end stands there while the player is within this distance of him (m)
pub const AUFSICHT_WEIT: f64 = 95.0;
/// a turn of the controller's crank a notch (degrees), of the brake's from loose to fast (hebel.jfs)
const GRAD_STUFE: f64 = 20.0;
const GRAD_BREMSE: f64 = 100.0;
/// the gates have to stand open so long for a stop that counts (ticks); before the end he does not get off sooner either
const OFFEN: u32 = 5 * TAKTE;
/// standing and doing nothing: a word after, then the timetable's driver comes (ticks)
const MAHNEN: u32 = 55 * TAKTE;
const ABLOESEN: u32 = 150 * TAKTE;
/// the timetable: a stop's time (s), the margin on the way between two
const PLAN_HALT: f64 = 15.0;
const PLAN_LUFT: f64 = 1.12;
/// late by so much at the worst stop: still on time, still nearly (s)
const PUENKTLICH: f64 = 40.0;
const FAST: f64 = 110.0;
/// calm (one way): up to here nobody noticed, up to here nobody complained
const RUHIG: f64 = 1.5;
const ORDENTLICH: f64 = 7.0;
/// the camera: its pivot over the platform's roof and a little before the driver when it looks ahead, before the driver's chest when it looks back at them; to the
/// right of the car's middle; its arm; back behind the car so long after the last look round (ticks)
const AUGE_HOCH: f64 = 4.25;
const AUGE_VORN: f64 = 0.6;
const AUGE_TIEF: f64 = 1.95;
const AUGE_QUER: f64 = 0.62;
const AUGE_ARM: f64 = 4.4;
const AUGE_FREI: u32 = 150;

/// where the shift is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Keine,
    /// the picture darkens, the car is fetched, it is light again
    Beginnt(u32),
    /// at the controls
    Faehrt,
    /// ... and off the car: true to the man who pays, else beside the car
    Endet(u32, bool),
    /// the pay waits with him
    Fertig,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schicht {
    pub stand: Stand,
    /// there and back (else one way), begun at the castle's end
    pub ganz: bool,
    pub oben: bool,
    /// the cranks' turn: controller, brake (degrees)
    pub hebel: [f64; 2],
    /// the hands: 0 off them .. 1 on them
    pub griff: f64,
    /// ticks until the held key turns the controller again
    wieder: u32,
    /// the stop it goes to or stands at, how long its gates have been open there, the ways done
    pub halt: u32,
    pub offen: u32,
    pub wege: u32,
    /// it goes that way (another one: it was turned round)
    richtung: i8,
    /// the time since the first stop's gates shut, the timetable's for this stop, late by at the worst stop (s)
    uhr: f64,
    soll: f64,
    pub spaet: f64,
    pub unruhe: f64,
    /// stops where people were left
    pub aus: u32,
    /// standing idle (ticks); nothing new is said before this tick
    steht: u32,
    sagt: u64,
    /// the view: ticks until it swings back, the car's yaw of the last tick, the arm before the shift
    frei: u32,
    gier: f64,
    arm: f64,
    /// what "use" does now (told anew each tick, not in the save)
    hinweis: Option<&'static str>,
    /// who sits where in the saloon (the person's number + 1; 0: nobody), the gates free again from, the dice for who waits
    sitze: [u16; SITZE],
    tor_ab: [u64; 2],
    zufall: u64,
    /// (told anew each tick) the car's placement, how those look who sit in it
    wagen: Iso,
    gaeste: [Option<(Art, u32)>; SITZE],
}

/// seats on the two benches along the saloon
const SITZE: usize = 12;
/// so many people wait where the car comes to
const WARTEN: [u64; 2] = [2, 5];

impl Schicht {
    /// may the player drive: the story opens it (`schicht.frei`, in its fourth chapter)
    pub fn frei(story: &Story) -> bool {
        story.flag("schicht.frei")
    }

    /// from the dark before it to the light after it
    pub fn laeuft(&self) -> bool {
        matches!(self.stand, Stand::Beginnt(_) | Stand::Faehrt | Stand::Endet(..))
    }

    pub fn neu() -> Schicht {
        Schicht {
            stand: Stand::Keine,
            ganz: false,
            oben: false,
            hebel: [0.0; 2],
            griff: 0.0,
            wieder: 0,
            halt: 0,
            offen: 0,
            wege: 0,
            richtung: 1,
            uhr: 0.0,
            soll: 0.0,
            spaet: 0.0,
            unruhe: 0.0,
            aus: 0,
            steht: 0,
            sagt: 0,
            frei: 0,
            gier: 0.0,
            arm: crate::kamera::ARM,
            hinweis: None,
            sitze: [0; SITZE],
            tor_ab: [0; 2],
            zufall: 0x57ac_1912,
            wagen: Iso::IDENTITY,
            gaeste: [None; SITZE],
        }
    }

    /// how dark the picture is (0 .. 1)
    pub fn dunkel(&self) -> f64 {
        let (Stand::Beginnt(t) | Stand::Endet(t, _)) = self.stand else { return 0.0 };
        let k = if t < DUNKEL { t as f64 / DUNKEL as f64 } else { 1.0 - (t.saturating_sub(DUNKEL + BLEIBT)) as f64 / DUNKEL as f64 };
        clamp(k * 1.15, 0.0, 1.0)
    }

    /// before the first start: the keys are told
    pub fn faengt_an(&self) -> bool {
        self.stand == Stand::Faehrt && self.wege == 0 && self.uhr < 4.0
    }

    /// the player stands at the controls (seen so: from the dark on, to the dark)
    pub fn dran(&self) -> bool {
        match self.stand {
            Stand::Beginnt(t) => t > DUNKEL,
            Stand::Faehrt => true,
            Stand::Endet(t, _) => t <= DUNKEL,
            Stand::Keine | Stand::Fertig => false,
        }
    }

    fn letzte_fahrt(&self) -> bool {
        self.wege + 1 >= if self.ganz { 2 } else { 1 }
    }

    /// what he hears (time, calm: 0 .. 2) and what he gets (Pfennig)
    pub fn urteil(&self) -> (i64, i64, i64) {
        let zeit = if self.spaet <= PUENKTLICH { 2 } else if self.spaet <= FAST { 1 } else { 0 };
        let k = if self.ganz { 2 } else { 1 };
        let ruhe = if self.unruhe <= RUHIG * k as f64 { 2 } else if self.unruhe <= ORDENTLICH * k as f64 { 1 } else { 0 };
        (zeit, ruhe, k * (400 + 50 * (zeit + ruhe)))
    }

    pub fn schreiben(&self, w: &mut Writer) {
        let (k, t, b) = match self.stand {
            Stand::Keine => (0u8, 0, false),
            Stand::Beginnt(t) => (1, t, false),
            Stand::Faehrt => (2, 0, false),
            Stand::Endet(t, b) => (3, t, b),
            Stand::Fertig => (4, 0, false),
        };
        w.u8(k);
        w.u32(t);
        w.bool(b);
        w.bool(self.ganz);
        w.bool(self.oben);
        w.bool(self.richtung > 0);
        for x in [self.wieder, self.halt, self.offen, self.wege, self.aus, self.steht, self.frei] {
            w.u32(x);
        }
        for x in self.sitze {
            w.u16(x);
        }
        for x in [self.sagt, self.tor_ab[0], self.tor_ab[1], self.zufall] {
            w.u64(x);
        }
        for x in [self.hebel[0], self.hebel[1], self.griff, self.uhr, self.soll, self.spaet, self.unruhe, self.gier, self.arm] {
            w.f64(x);
        }
    }

    pub fn lesen(r: &mut Reader<'_>) -> Result<Schicht, SaveError> {
        let (k, t, b) = (r.u8()?, r.u32()?, r.bool()?);
        let stand = match k {
            0 => Stand::Keine,
            1 => Stand::Beginnt(t),
            2 => Stand::Faehrt,
            3 => Stand::Endet(t, b),
            4 => Stand::Fertig,
            _ => return Err(r.malformed("schicht")),
        };
        let (ganz, oben, richtung) = (r.bool()?, r.bool()?, if r.bool()? { 1 } else { -1 });
        let mut n = [0u32; 7];
        for x in &mut n {
            *x = r.u32()?;
        }
        let mut sitze = [0u16; SITZE];
        for x in &mut sitze {
            *x = r.u16()?;
        }
        let (sagt, tor_ab, zufall) = (r.u64()?, [r.u64()?, r.u64()?], r.u64()?);
        let mut f = [0.0f64; 9];
        for x in &mut f {
            *x = r.finite()?;
        }
        let [wieder, halt, offen, wege, aus, steht, frei] = n;
        let [h0, h1, griff, uhr, soll, spaet, unruhe, gier, arm] = f;
        if halt > 64 || wege > 2 || !(0.0..=130.0).contains(&h0) || !(0.0..=110.0).contains(&h1) || !(0.0..=1.0).contains(&griff) || !(0.5..=20.0).contains(&arm) {
            return Err(r.malformed("schicht"));
        }
        Ok(Schicht { stand, ganz, oben, hebel: [h0, h1], griff, wieder, halt, offen, wege, richtung, uhr, soll, spaet, unruhe, aus, steht, sagt, frei, gier, arm, sitze, tor_ab, zufall, ..Schicht::neu() })
    }

    pub fn summe(&self, s: &mut Summe) {
        if self.stand == Stand::Keine {
            return;
        }
        s.u(self.halt as u64 | (self.wege as u64) << 16 | (self.aus as u64) << 24);
        s.f(self.hebel[0]);
        s.f(self.hebel[1]);
        s.f(self.uhr);
        s.f(self.spaet);
        s.f(self.unruhe);
        self.sitze.iter().for_each(|&x| s.u(x as u64));
        s.u(self.zufall);
    }

    /// who rides along, on the benches
    pub fn gestalten(&self, m: &crate::bahn::Masse, out: &mut Vec<Gestalt>) {
        if !self.dran() {
            return;
        }
        let gier = crate::spiel::gier_von_iso(&self.wagen);
        for (k, g) in self.gaeste.iter().enumerate() {
            let Some((art, aussehen)) = *g else { continue };
            // (six on each side, a little towards the front of the bench; they look at each other)
            let r = if k % 2 == 0 { 1.0 } else { -1.0 };
            let z = (k / 2) as f64 * 0.68 - 1.70;
            let ort = self.wagen.transform_point(Vec3::new(r * (m.bank[0] + 0.17), m.boden, z));
            let quer = r * core::f64::consts::FRAC_PI_2;
            out.push(Gestalt { nr: NUMMER + 10_000 + self.sitze[k] as u32, art, aussehen, ort, gier: wrap_angle(gier + quer), tut: Tut::Sitzt(0.5) });
        }
    }
}

/// how long a calm driver takes from one place of the line to another (s)
pub fn fahrzeit(l: &Linie, von: f64, nach: f64) -> f64 {
    let n = ((nach - von).abs() as usize).max(1);
    let r = if nach > von { 1.0 } else { -1.0 };
    let mut v: Vec<f64> = (0..=n).map(|i| l.erlaubt(von + r * i as f64).min(6.6)).collect();
    v[0] = 0.0;
    v[n] = 0.0;
    for i in 1..=n {
        v[i] = v[i].min(sqrt(v[i - 1] * v[i - 1] + 2.0 * 0.42));
    }
    for i in (0..n).rev() {
        v[i] = v[i].min(sqrt(v[i + 1] * v[i + 1] + 2.0 * 0.55));
    }
    (0..n).map(|i| 2.0 / (v[i] + v[i + 1]).max(0.5)).sum()
}

/// the stop's place, so far ahead in the car's direction
fn bis(b: &Bahn, halt: u32) -> f64 {
    let h = &b.linie.halte;
    (h[(halt as usize).min(h.len() - 1)].s - b.s) * b.richtung as f64
}

fn rechts(b: &Bahn) -> usize {
    if b.richtung > 0 { 1 } else { 0 }
}

/// people wait at the stop `k` after the one it goes to, on the side where the gates will open
fn leute_hin(b: &Bahn, leute: &mut Passanten, s: &mut Schicht, k: i32) {
    let n = s.halt as i32 + k * b.richtung as i32;
    // (at the end of the line everybody gets off)
    if n < 0 || n as usize >= b.linie.halte.len() || n as usize == if b.richtung > 0 { b.linie.halte.len() - 1 } else { 0 } {
        return;
    }
    let h = &b.linie.halte[n as usize];
    let lage = b.lage(h.s);
    let quer = if rechts(b) == 0 { 1.0 } else { -1.0 };
    let viele = WARTEN[0] + wuerfel(&mut s.zufall) % (WARTEN[1] - WARTEN[0] + 1);
    let name = h.name.clone();
    leute.warten_lassen(&name, lage.pos, lage.transform_vector(Vec3::new(quer, 0.0, 0.0)), viele as usize, &mut s.zufall);
}

impl Spiel {
    /// a shift on the tram runs: no walking (the dark moments at its two ends are part of it)
    pub fn in_schicht(&self) -> bool {
        self.fahrten.as_ref().is_some_and(|f| f.schicht.laeuft())
    }

    /// what "use" does at the tram's controls
    pub(crate) fn schicht_hinweis(&self) -> Option<Hinweis> {
        let text = self.fahrten.as_ref()?.schicht.hinweis?;
        Some(Hinweis { text: String::from(text), anker: self.figur.position + Vec3::new(0.0, crate::spiel::KOPF, 0.0) })
    }

    /// the man at the line's end spoken to
    pub(crate) fn schicht_reden(&mut self, stelle: usize) {
        let Some(f) = &self.fahrten else { return };
        let ort = f.daten.stellen[stelle].ort;
        let fertig = f.schicht.stand == Stand::Fertig;
        let voll = f.in_haenden().is_some() || f.taxi.besetzt();
        if fertig {
            self.schicht_zaehler();
        }
        self.fahrten_reden(if fertig { 4 } else if voll { 5 } else { 3 }, Some(ort));
    }

    /// the player has the tram's controls in hand
    pub fn am_fahrschalter(&self) -> bool {
        self.fahrten.as_ref().is_some_and(|f| f.schicht.dran())
    }

    /// what the car is to stop at: the name, how far ahead (negative: past it), the terminus it goes to
    pub fn schicht_halt(&self) -> Option<(&str, f64, &str)> {
        let (f, l) = (self.fahrten.as_ref()?, self.leben.as_ref()?);
        if !f.schicht.dran() {
            return None;
        }
        let b = &l.bahn;
        Some((b.linie.halte.get(f.schicht.halt as usize)?.name.as_str(), bis(b, f.schicht.halt), b.fahrtziel()))
    }

    /// an event of the dialog with the man at the line's end
    pub(crate) fn schicht_ereignis(&mut self, was: &str) {
        let Some(f) = self.fahrten.as_mut() else { return };
        match was {
            "ganz" | "halb" if f.schicht.stand == Stand::Keine => {
                f.begonnen = true;
                // (at the end the player stands at)
                let p = self.figur.position;
                let weit = |k: usize| {
                    let o = f.daten.stellen[f.daten.aufsicht[k]].ort;
                    (o.x - p.x) * (o.x - p.x) + (o.z - p.z) * (o.z - p.z)
                };
                let oben = weit(1) < weit(0);
                f.schicht = Schicht { stand: Stand::Beginnt(0), ganz: was == "ganz", oben, ..Schicht::neu() };
                self.ereignisse.push(Ereignis::AuftragNeu);
            }
            "lohn" if f.schicht.stand == Stand::Fertig => {
                let (_, _, lohn) = f.schicht.urteil();
                f.schicht = Schicht::neu();
                self.story_tun(alloc::vec![Effect::Earn(lohn), Effect::Counter(String::from("schicht.zahl"), CounterOp::Add, 1)]);
                self.ereignisse.push(Ereignis::AuftragFertig);
            }
            _ => {}
        }
    }

    /// what the dialog asks for before the pay
    pub(crate) fn schicht_zaehler(&mut self) {
        let Some(f) = &self.fahrten else { return };
        let (zeit, ruhe, _) = f.schicht.urteil();
        let aus = f.schicht.aus as i64;
        let setzen = |n: &str, v: i64| Effect::Counter(String::from(n), CounterOp::Set, v);
        self.story_tun(alloc::vec![setzen("schicht.zeit", zeit), setzen("schicht.ruhe", ruhe), setzen("schicht.aus", aus)]);
    }

    /// (before the town's life) the dark moments: into the car, off it
    pub(crate) fn schicht_tick(&mut self) {
        let Some(mut f) = self.fahrten.take() else { return };
        let s = &mut f.schicht;
        let mut sagen = None;
        // (until the car stands there the people see where it will: they leave the rails and do not step onto them)
        if let (Stand::Beginnt(..=DUNKEL), Some(l)) = (s.stand, self.leben.as_mut()) {
            let a = l.bahn.platz_absicht(if s.oben { l.bahn.linie.halte.len() - 1 } else { 0 });
            l.sammlung.absichten.push(a);
        }
        match s.stand {
            // (the picture stays as it is as long as somebody is in the way: nobody looks into the dark and wonders)
            Stand::Beginnt(0) => {
                let frei = self.leben.as_ref().is_none_or(|l| l.bahn.platz_frei(if s.oben { l.bahn.linie.halte.len() - 1 } else { 0 }, &l.sammlung.hindernisse));
                s.steht += 1;
                if frei || s.steht > RAEUMEN {
                    (s.stand, s.steht) = (Stand::Beginnt(1), 0);
                } else if s.steht == TAKTE {
                    sagen = Some("Der Wagen kommt, sobald das Gleis frei ist.");
                }
            }
            Stand::Beginnt(t) if t == DUNKEL => {
                if let Some(mut l) = self.leben.take() {
                    let k = if s.oben { l.bahn.linie.halte.len() - 1 } else { 0 };
                    s.steht += 1;
                    if s.steht > RAEUMEN_DUNKEL || l.bahn.platz_frei(k, &l.sammlung.hindernisse) {
                        l.bahn.bereitstellen(k, &mut self.sim);
                        s.halt = k as u32;
                        s.richtung = l.bahn.richtung;
                        s.gier = l.bahn.fahrtgier();
                        s.hebel = [0.0, 0.6 * GRAD_BREMSE];
                        s.steht = 0;
                        s.arm = self.kamera.distance;
                        // (first the driver from ahead: the view swings behind the car when he takes the crank)
                        s.frei = u32::MAX;
                        self.kamera.yaw = wrap_angle(s.gier + core::f64::consts::PI - 0.62);
                        self.kamera.pitch = -0.10;
                        self.kamera.distance = AUGE_ARM;
                        self.kamera_abstand = AUGE_ARM;
                        s.stand = Stand::Beginnt(t + 1);
                    }
                    self.leben = Some(l);
                }
            }
            Stand::Beginnt(t) => s.stand = if t >= 2 * DUNKEL + BLEIBT { Stand::Faehrt } else { Stand::Beginnt(t + 1) },
            Stand::Endet(t, fertig) if t == DUNKEL => {
                if let Some(l) = self.leben.as_mut() {
                    let b = &mut l.bahn;
                    let (lage, r) = (b.lage(b.s_vor), b.richtung as f64);
                    b.setze_fahrer(Fahrer::Fahrplan);
                    // (before the man who pays, else on the ground beside the platform, where there is room)
                    let ende = usize::from(b.s > 0.5 * b.linie.weg.laenge());
                    let st = &f.daten.stellen[f.daten.aufsicht[ende]];
                    let (si, co) = sincos(st.gier);
                    let vor_ihm = st.ort + Vec3::new(-si * 1.7, 0.05, -co * 1.7);
                    let neben = [(-1.0, 3.2), (1.0, 3.2), (-1.0, 0.0), (1.0, 0.0), (-1.0, -3.2), (1.0, -3.2)].map(|(q, z)| lage.transform_point(Vec3::new(q * r * 2.1, 0.0, z * r)));
                    let zu = |p: &Vec3| crate::taxi::platz(&self.sim, *p, None);
                    let p = if fertig { Some(vor_ihm) } else { neben.into_iter().find(zu) };
                    let mut p = p.unwrap_or(vor_ihm);
                    if let Some((_, h)) = self.sim.world().ray_cast(p + Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, -1.0, 0.0), 3.0, &physics::Filter::mask(crate::welt::EBENE_WELT)) {
                        p.y = h.point.y + 0.02;
                    }
                    self.figur = CharacterState::new(p);
                    self.luft = 0;
                    self.gier = if fertig { wrap_angle(st.gier + core::f64::consts::PI) } else { wrap_angle(b.fahrtgier()) };
                    self.kamera.yaw = self.gier;
                    self.kamera.pitch = -0.12;
                    self.kamera.distance = s.arm;
                    self.kamera_setzen();
                }
                s.stand = Stand::Endet(t + 1, fertig);
            }
            Stand::Endet(t, fertig) if t >= 2 * DUNKEL + BLEIBT => {
                s.stand = if fertig { Stand::Fertig } else { Stand::Keine };
                if fertig {
                    // (he has the money in his hand already)
                    let p = self.figur.position;
                    let wo = f.daten.aufsicht.into_iter().find(|&k| (f.daten.stellen[k].ort - p).length() < 4.0);
                    self.fahrten = Some(f);
                    if let Some(k) = wo {
                        self.schicht_reden(k);
                    }
                    return;
                }
            }
            Stand::Endet(t, fertig) => s.stand = Stand::Endet(t + 1, fertig),
            Stand::Keine | Stand::Faehrt | Stand::Fertig => {}
        }
        // ---- the car for the people: its gates, or the timetable's tram again
        let s = &mut f.schicht;
        if let Some(l) = self.leben.as_mut() {
            let b = &l.bahn;
            let alt = l.passanten.tore.is_some();
            l.passanten.tore = (s.dran() && b.fahrer == Fahrer::Spieler).then(|| {
                let (lage, m, k) = (b.lage(b.s), &b.masse, rechts(b));
                let quer = if k == 0 { 1.0 } else { -1.0 };
                let z = 0.5 * (m.einstieg[0] + m.einstieg[1]);
                let tor = [z, -z].map(|z| lage.transform_point(Vec3::new(quer * (m.halb + VOR_DEM_TOR), 0.0, z)));
                let ende = b.richtung == s.richtung && s.halt as usize == if b.richtung > 0 { b.linie.halte.len() - 1 } else { 0 };
                let offen = b.gitter[k] >= 1.0 && bis(b, s.halt).abs() <= HALT_NAH;
                Tore { tor, hinein: lage.transform_vector(Vec3::new(-quer, 0.0, 0.0)), offen, herein: !ende, alle_heraus: ende, frei_ab: s.tor_ab }
            });
            // (the first two stops while it is dark, then always the one after the next: far enough ahead)
            if !alt && l.passanten.tore.is_some() && s.wege == 0 && s.uhr == 0.0 {
                for k in 0..3 {
                    leute_hin(b, &mut l.passanten, s, k);
                }
            }
        }
        self.fahrten = Some(f);
        if let Some(t) = sagen {
            self.melde(t, Vec::new());
        }
    }

    /// the controls in the player's hands (instead of walking)
    pub(crate) fn schicht_fahren(&mut self, e: &Eingabe) {
        self.figur.velocity = Vec3::ZERO;
        if !self.am_fahrschalter() {
            return;
        }
        let Some(mut f) = self.fahrten.take() else { return };
        let Some(mut l) = self.leben.take() else {
            self.fahrten = Some(f);
            return;
        };
        let s = &mut f.schicht;
        let mut sagen: Option<(&'static str, Vec<String>)> = None;
        let mut marke = false;
        let leer = Eingabe::default();
        let e = if s.stand == Stand::Faehrt { e } else { &leer };
        let b = &l.bahn;
        let steht = b.v == 0.0;
        // ---- the cranks: ahead takes the brake off, then a notch at a time; back takes the notches off, then brakes
        let mut g = b.fuehrung;
        g.klingel = e.hupe;
        g.wechsel = false;
        s.wieder = s.wieder.saturating_sub(1);
        let (hoch, runter) = (e.vor > 0.5, e.vor < -0.5);
        if !hoch && !runter {
            s.wieder = 0;
        }
        if e.bremse {
            g.stufe = 0;
            g.bremse = (g.bremse + 1.6 * DT).min(1.0);
        } else if hoch {
            if g.bremse > 0.0 {
                g.bremse = (g.bremse - 2.0 * DT).max(0.0);
                s.wieder = 14;
            } else if s.wieder == 0 && !g.tueren && g.stufe < STUFEN {
                g.stufe += 1;
                s.wieder = 24;
            }
        } else if runter {
            if g.stufe > 0 {
                if s.wieder == 0 {
                    g.stufe -= 1;
                    s.wieder = 7;
                }
            } else {
                g.bremse = (g.bremse + 0.55 * DT).min(1.0);
            }
        }
        if (hoch || runter) && s.frei == u32::MAX {
            s.frei = 0;
        }
        // ---- the stops
        let letzter = b.linie.halte.len() as u32 - 1;
        if b.richtung != s.richtung {
            // (turned round: the same stop is the first of the way back)
            s.richtung = b.richtung;
            s.wege += 1;
            (s.offen, s.uhr, s.soll) = (0, 0.0, 0.0);
            for k in 0..3 {
                leute_hin(b, &mut l.passanten, s, k);
            }
        }
        let ende = s.halt == if b.richtung > 0 { letzter } else { 0 };
        let anfang = s.halt == if b.richtung > 0 { 0 } else { letzter };
        let weit = bis(b, s.halt);
        let am_halt = steht && weit.abs() <= HALT_NAH && b.platz.abs() >= 1.0;
        if b.gitter[rechts(b)] >= 1.0 && am_halt {
            if s.offen == 0 {
                // (there: against the timetable; who is early waits for nobody)
                s.spaet = s.spaet.max(s.uhr - s.soll);
                s.uhr = s.uhr.max(s.soll);
                marke = s.halt == letzter;
            }
            s.offen += 1;
        }
        if !anfang || b.v > 0.0 {
            s.uhr += DT;
        }
        // (on to the next: he leaves it, or has driven past)
        if !ende && (weit < -HALT_NAH || s.offen >= OFFEN && b.v > 0.2) {
            if s.offen < OFFEN {
                s.aus += 1;
                sagen = Some(("An der Haltestelle {} stehen noch Leute.", alloc::vec![b.linie.halte[s.halt as usize].name.clone()]));
            }
            let von = b.linie.halte[s.halt as usize].s;
            s.halt = if b.richtung > 0 { s.halt + 1 } else { s.halt - 1 };
            s.soll += if anfang { 0.0 } else { PLAN_HALT } + fahrzeit(&b.linie, von, b.linie.halte[s.halt as usize].s) * PLAN_LUFT;
            s.offen = 0;
            leute_hin(b, &mut l.passanten, s, 1);
        }
        // ---- calm: the brake people feel, a bend taken too fast
        // (the brake the car puts on by itself for somebody on the rails is not his)
        let hart = if g.bremse * crate::bahn::BREMSE_MAX > 1.0 { (-b.a - 1.0).max(0.0) } else { 0.0 };
        let ruck = hart + (b.v - b.linie.erlaubt(b.s) - 0.9).max(0.0) * 0.6;
        if b.v > 0.3 && ruck > 0.0 {
            s.unruhe += ruck * DT;
            if ruck > 0.35 && self.takt >= s.sagt {
                s.sagt = self.takt + 14 * TAKTE as u64;
                sagen = Some((if hart > 0.0 { "Hinten hält sich jemand fest. Sachter bremsen." } else { "Der Wagen legt sich in den Bogen. Langsamer." }, Vec::new()));
            }
        }
        // ---- use: the gates, the other end, off the car
        let zu = b.gitter == [0.0, 0.0];
        let mut hinweis = None;
        if s.stand == Stand::Faehrt && steht && b.platz.abs() >= 1.0 {
            let fertig = ende && s.offen >= OFFEN;
            if g.tueren {
                hinweis = Some(if fertig && s.letzte_fahrt() { "Aussteigen und abrechnen" } else { "Die Gitter schließen" });
                if e.benutzen {
                    if fertig && s.letzte_fahrt() {
                        s.stand = Stand::Endet(0, true);
                    } else {
                        g.tueren = false;
                    }
                }
            } else if zu && fertig && !s.letzte_fahrt() {
                hinweis = Some("Die Stange umlegen, ans andere Ende gehen");
                g.wechsel = e.benutzen;
                g.bremse = 0.6;
            } else if am_halt && (s.offen < OFFEN || zu && e.benutzen) {
                hinweis = Some("Die Gitter öffnen");
                if e.benutzen {
                    g.tueren = true;
                    g.stufe = 0;
                    g.bremse = g.bremse.max(0.5);
                }
            }
        }
        if e.benutzen {
            hinweis = None;
        }
        // ---- off the car: when he wants to and it stands; when nobody has touched a crank for long
        let tut = e.vor != 0.0 || e.bremse || e.benutzen || e.hupe || e.blick_x != 0.0 || e.blick_y != 0.0 || b.gewartet > 0 || b.platz.abs() < 1.0;
        s.steht = if steht && !tut { s.steht + 1 } else { 0 };
        if s.steht == MAHNEN {
            sagen = Some(("Die Leute im Wagen sehen auf ihre Uhren.", Vec::new()));
        }
        if s.stand == Stand::Faehrt && steht && b.platz.abs() >= 1.0 && (e.kuppeln || s.steht >= ABLOESEN) {
            // (a way of the two done is paid)
            if s.wege > 0 {
                s.ganz = false;
            }
            s.stand = Stand::Endet(0, s.wege > 0 && weit.abs() <= HALT_NAH && anfang);
            sagen = Some(("Der Wagenführer übernimmt wieder.", Vec::new()));
        }
        // ---- the cranks go where the hands turn them
        for (h, ziel, tempo) in [(0, g.stufe as f64 * GRAD_STUFE, 190.0), (1, g.bremse * GRAD_BREMSE, 230.0)] {
            s.hebel[h] += clamp(ziel - s.hebel[h], -tempo * DT, tempo * DT);
        }
        let hand = if b.platz.abs() >= 1.0 { 1.0 / 24.0 } else { -1.0 / 24.0 };
        s.griff = clamp(s.griff + hand, 0.0, 1.0);
        s.hinweis = hinweis;
        l.bahn.fuehrung = g;
        let nach = marke && !self.story.flag("schicht.schloss");
        self.leben = Some(l);
        self.fahrten = Some(f);
        if nach {
            self.story_tun(alloc::vec![Effect::Set(String::from("schicht.schloss"))]);
        }
        if let Some((t, w)) = sagen {
            self.melde(t, w);
        }
    }

    /// (after the town's life moved the car) the figure at its controls; on its way through the car between them
    pub(crate) fn schicht_folgen(&mut self) {
        if !self.am_fahrschalter() {
            return;
        }
        let (Some(f), Some(l)) = (self.fahrten.as_mut(), self.leben.as_ref()) else { return };
        let b = &l.bahn;
        if b.fahrer != Fahrer::Spieler {
            return;
        }
        // (who rides along: everybody keeps his seat, the new ones take the next)
        {
            let s = &mut f.schicht;
            s.wagen = b.lage(b.s_vor);
            if let Some(t) = &l.passanten.tore {
                s.tor_ab = t.frei_ab;
            }
            let da: Vec<(u16, Art, u32)> = l.passanten.im_wagen().collect();
            for x in &mut s.sitze {
                if *x > 0 && !da.iter().any(|d| d.0 + 1 == *x) {
                    *x = 0;
                }
            }
            for d in &da {
                if !s.sitze.contains(&(d.0 + 1)) {
                    // (not the one beside somebody while there are others)
                    let k = (0..SITZE).map(|k| k * 5 % SITZE).find(|&k| s.sitze[k] == 0);
                    if let Some(k) = k {
                        s.sitze[k] = d.0 + 1;
                    }
                }
            }
            for k in 0..SITZE {
                s.gaeste[k] = da.iter().find(|d| d.0 + 1 == s.sitze[k]).map(|d| (d.1, d.2));
            }
        }
        let (m, p) = (&b.masse, clamp(b.platz, -1.0, 1.0));
        let z = m.fahrer[1] * p;
        // (the saloon's floor is a step higher)
        let hoch = clamp((m.kasten + 0.35 - z.abs()) / 0.35, 0.0, 1.0);
        let ort = b.lage(b.s_vor).transform_point(Vec3::new(m.fahrer[0] * p, m.perron + (m.boden - m.perron) * hoch, z));
        let geht = p.abs() < 1.0;
        let alt = self.figur.position;
        self.figur = CharacterState::new(ort);
        if geht {
            let d = Vec3::new(ort.x - alt.x, 0.0, ort.z - alt.z) * (1.0 / DT);
            if d.length() < 3.0 {
                self.figur.velocity = d;
            }
        }
        self.luft = 0;
        // (he faces the way he drives, and the way he walks; the view turns with the car)
        let (vorn, s) = (b.fahrtgier(), &mut f.schicht);
        self.gier = if geht { wrap_angle(vorn + core::f64::consts::PI) } else { vorn };
        let dreh = wrap_angle(vorn - s.gier);
        if dreh.abs() < 0.5 {
            self.kamera.yaw = wrap_angle(self.kamera.yaw + dreh);
        }
        s.gier = vorn;
    }

    /// the view of the shift: over the platform's roof along the rails; turned round, the driver at the controls
    pub(crate) fn schicht_kamera(&mut self, umsehen: bool) {
        let (Some(f), Some(l)) = (self.fahrten.as_mut(), self.leben.as_ref()) else { return };
        let (b, s) = (&l.bahn, &mut f.schicht);
        let vorn = b.fahrtgier();
        if umsehen {
            s.frei = AUGE_FREI;
        } else if s.frei > 0 {
            s.frei -= u32::from(s.frei != u32::MAX);
        } else {
            let d = wrap_angle(vorn - self.kamera.yaw);
            let max = (0.25 + d.abs() * 1.6).min(2.2) * DT;
            self.kamera.yaw = wrap_angle(self.kamera.yaw + clamp(d, -max, max));
            self.kamera.pitch += clamp(-0.17 - self.kamera.pitch, -0.5 * DT, 0.5 * DT);
        }
        // (0 looking along the rails .. 1 looking back)
        let (_, c) = sincos(self.kamera.yaw - vorn);
        let k = clamp((0.94 - c) / 1.2, 0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        let r = b.richtung as f64;
        let ort = Vec3::new(-AUGE_QUER * r * (1.0 - k), AUGE_HOCH + (AUGE_TIEF - AUGE_HOCH) * k, b.masse.fahrer[1] * clamp(b.platz, -1.0, 1.0) + AUGE_VORN * r * (1.0 - k));
        self.kamera.target = b.lage(b.s_vor).transform_point(ort);
    }
}

impl Bahn {
    /// the yaw of the way it goes
    pub fn fahrtgier(&self) -> f64 {
        let g = self.gier(self.s_vor);
        if self.richtung > 0 { g } else { wrap_angle(g + core::f64::consts::PI) }
    }

    /// is the ground free where the car stands at a stop
    pub fn platz_frei(&self, k: usize, hs: &[Hindernis]) -> bool {
        let l = self.lage(self.linie.halte[k].s);
        hs.iter().filter(|h| h.art != Hinderart::Bahn).all(|h| {
            let q = l.inverse_transform_point(h.ort);
            let r = h.halb[0].max(h.halb[1]);
            // (who waits for it at the kerb stands as near as it passes him by)
            let luft = if h.art == Hinderart::Passant { 0.05 } else { 0.35 };
            q.x.abs() > self.masse.halb + luft + r || q.z.abs() > self.masse.puffer + luft + 0.15 + r
        })
    }

    /// the ground of a stop shown to the people as where a car is about to be, from a little behind its rear to a little before its front
    pub fn platz_absicht(&self, k: usize) -> Absicht {
        let r = if k == 0 { 1.0 } else { -1.0 };
        let von = self.linie.halte[k].s + r * self.masse.puffer;
        let weg = &self.linie.weg;
        Absicht::neu(Hinderart::Bahn, u32::MAX, self.masse.halb, 2.0 * self.masse.puffer + 1.0, 0.0, 0.8, 3.0, 0.3, 0.0, |d| weg.bei((von + r * d).clamp(0.0, weg.laenge())).0)
    }
}

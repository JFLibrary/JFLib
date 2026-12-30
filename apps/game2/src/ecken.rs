// ecken -- (Munster) the display of the training area, "four corners": each corner answers one question, the middle belongs to the aim and to one
// hint (docs/GAME2.md, "Die Anzeige")
//
//   top left      where am I?  the map about the player, the way he looks, the grid square
//   top right     what goes on?  the fight or the range, under it what happened in the last seconds
//   bottom left   how is it with me?  the vehicle from above with what is hurt, its speed (an aircraft: and its height), what is out; its seats
//   bottom right  what do I shoot with?  the weapon, what is in it, the loading; the others above it.  At an arm its joints, in a transport in
//                 the air its ramp and what is in its hold
//   the middle    panzer_hud, flug_hud, jet_hud, handwaffe_hud; from where one was hit; what one has to know at once, under a red line
//   at the bottom one hint at a time: what a key does here, else for some seconds the first keys of a new seat; Tab held: all of them
//
// Nothing here asks for a kind of vehicle: what a vehicle has (weapons, joints, a hold, seats) says what is shown.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::View;
use game2_core::bauart::{Antrieb, Art, Bewegung, Gruppe, Teil};
use game2_core::beschuss::Ausgang;
use game2_core::jet::{NACHBRENNER, VOLL};
use game2_core::munster::{BAHN_X, BAHN_Z};
use game2_core::panzer::{self, Ende, Flick, Panzer, Platz, Stand, FANG};
use game2_core::spiel::{Modus, Spiel, DT};
use game2_core::waffen::{Flug, Munition, Waffe};
use game2_core::wurf::WUERFE;
use physics::math::{atan2, sincos, sqrt};
use physics::Vec3;
use ui::Ui;

use crate::bild_handwaffe::Stand as Hand;
use crate::handwaffe_hud::Absehen;
use crate::hud::{blass, komma, Blick, Form, Griff, Hud, Lager, Masz, Schrift, Warnung, BLAU, DUNKEL, FASE, GELB, GRUEN, HELL, LEISE, OL, OR, ROT, UL, UR};
use crate::hud_mini::{Bilder, Lage, Quelle, Zone};
use crate::panzer_hud::{gelenkname, stufe, Optik};
use crate::spielerkarte::Spielerkarte;
use crate::tasten::{blatt, plaetze, Blatt};
use crate::texte::{fuell, t};
use crate::welt::Welt;

/// how long a message stays, how long the first keys of a seat, how often those are told (s)
const BLEIBT: f64 = 5.0;
const ERKLAERT: f64 = 7.0;
const OFT: u8 = 3;

/// something that happened
struct Nachricht {
    takt: u64,
    text: String,
    art: Was,
}

#[derive(Clone, Copy, PartialEq)]
enum Was {
    /// what one hit, that one was hit, one of ours or of theirs is out
    Treffer,
    Mich,
    Aus,
    /// a target is held (as long as it is)
    Ziel,
}

#[derive(Default)]
pub struct Ecken {
    pub lager: Lager,
    bilder: Bilder,
    optik: Optik,
    absehen: Absehen,
    nachrichten: Vec<Nachricht>,
    /// the ticks of the last hit and of the last one on the range that were told
    treffer: Option<u64>,
    bahn: Option<u64>,
    /// the seat (tasten::Blatt::rolle), since when (s), how often each one's keys were told
    rolle: String,
    seit: f64,
    erklaert: Vec<(String, u8)>,
}

/// what the display is told of the game
pub struct Umfeld<'a> {
    pub s: &'a Spiel,
    pub welt: Option<&'a Welt>,
    pub karte: &'a mut Spielerkarte,
    pub sicht: &'a View,
    pub fov: f64,
    /// the player's vehicle and his weapon in the picture
    pub stand: Option<&'a Stand>,
    pub hand: &'a Hand,
    /// the game's message, translated
    pub meldung: Option<String>,
    /// a pad was used last; Tab is held; a script's run has every picture at once
    pub pad: bool,
    pub tab: bool,
    pub warten: bool,
}

impl Ecken {
    /// another game: nothing of the last one stays
    pub fn neues_spiel(&mut self) {
        self.nachrichten.clear();
        (self.treffer, self.bahn) = (None, None);
        (self.rolle, self.seit) = (String::new(), 0.0);
        self.erklaert.clear();
    }

    pub fn zeichnen(&mut self, ui: &mut Ui, w: i32, h: i32, u: Umfeld) {
        self.lager.neues_bild();
        self.bilder.neues_bild();
        let s = u.s;
        self.hoeren(s);
        let m = Masz::neu(w, h, f64::from(ui.dp(100)) / 100.0);
        let b = Blick::neu(u.sicht, u.fov, &m);
        let (p, platz) = (s.panzer().filter(|_| s.modus == Modus::ImPanzer), s.platz());
        let heil = p.zip(platz).filter(|(p, _)| !p.zerstoert());
        let jetzt = s.takt as f64 * DT;
        let blatt = blatt(s);
        self.sitzt(&blatt, jetzt);
        if let Some((p, platz)) = heil.filter(|(p, platz)| p.flug.is_none() && (p.feuerleit.is_none() || *platz != Platz::Richtschuetze)) {
            self.optik.rahmen(ui, w, h, p, platz);
        }
        let Ecken { lager, bilder, absehen, nachrichten, rolle, seit, erklaert, .. } = self;
        let mut hud = Hud { ui, m, lager, pad: u.pad };
        let h = &mut hud;
        // ---- the middle
        if let Some(((p, platz), st)) = heil.zip(u.stand) {
            let karte = p.feuerleit.is_some() && platz == Platz::Richtschuetze;
            if !karte && p.am_pult().is_none() {
                crate::pegasus_hud::im_blick(h, s, p, &b);
            }
            if p.am_pult().is_some() {
            } else if p.jet().is_some() {
                crate::jet_hud::mitte(h, s, p, st, platz, &b);
            } else if p.flug.is_some() {
                crate::flug_hud::mitte(h, s, p, st, platz, &b);
            } else {
                crate::raeum_hud::marke(h, s, &b);
                crate::kran_hud::mitte(h, s, p, &b);
                crate::ponton_hud::marke(h, s, &b);
                crate::container_hud::mitte(h, s, &b);
                crate::abschlepp_hud::mitte(h, s, &b);
                crate::panzer_hud::mitte(h, s, p, st, platz, &b);
            }
        } else if s.drohnen.steuert.is_some() {
            crate::drohnen_hud::mitte(h, s, &b);
        } else if s.modus == Modus::ZuFuss {
            crate::handwaffe_hud::mitte(h, absehen, s, u.hand, &b);
            crate::bild_drohnen::umriss(h, s, &b);
        }
        if u.tab {
            tastenblatt(h, &blatt);
            return;
        }
        getroffen(h, s, &b);
        // ---- the corners
        karte_ecke(h, u.karte, s, u.sicht, u.warten);
        lage(h, s, nachrichten, p);
        if let Some(((p, platz), st)) = heil.zip(u.stand) {
            zustand(h, bilder, u.welt, p, platz, st, s, u.warten);
            if p.arbeitet {
                gelenke(h, p);
            } else if !crate::abschlepp_hud::ecke(h, s) && !crate::kran_hud::ecke(h, s) && !crate::container_hud::ecke(h, s) && !crate::slt_hud::ecke(h, bilder, u.welt, s, p, u.warten) && !crate::ponton_hud::ecke(h, s) && !laderaum(h, bilder, u.welt, s, p, u.warten) {
                waffen(h, p, platz);
            }
        } else if s.drohnen.steuert.is_some() {
            crate::drohnen_hud::ecken(h, s);
        } else if p.is_none() {
            if let Some(k) = &s.karte {
                crate::schiessbahn_hud::zeichnen(h, s, &k.schiessbahn);
            }
            handwaffen(h, bilder, u.welt, s, u.warten);
        }
        // ---- what one has to know at once, one hint at the bottom
        let mut rat: Option<Vec<Griff>> = s.gesteuerte().and_then(crate::drohnen_hud::warnung).map(|w| alloc::vec![Griff::wort(w)]);
        if let Some((p, _)) = heil {
            let warnt = if p.jet().is_some() { crate::jet_hud::warnung(s, p) } else { crate::flug_hud::warnung(s, p) };
            let mut y = 0.5 * m.h - 290.0;
            let brennt = (p.schaden.brennt > 0.0).then(|| Warnung { text: t(if p.schaden.loescher > 0 { "Feuer! Die Besatzung löscht." } else { "Feuer! Nichts mehr zum Löschen da." }), schlimm: true });
            for w in brennt.into_iter().chain(warnt) {
                if w.schlimm {
                    alarm(h, &w.text, y);
                    y += 56.0;
                } else {
                    rat = Some(alloc::vec![Griff::wort(w.text)]);
                }
            }
            let kaputt = !p.faehrt() && p.flug.is_none() && p.schaden.flickt.is_none() && p.schaden.brennt == 0.0 && p.tempo(&s.sim).abs() > 0.4;
            rat = rat.or_else(|| crate::jet_hud::boden(p)).or_else(|| crate::flug_hud::boden(p)).or_else(|| crate::pegasus_hud::rat(s, p)).or_else(|| crate::raeum_hud::hinweis(s)).or_else(|| crate::kran_hud::hinweis(s)).or_else(|| crate::ponton_hud::hinweis(s)).or_else(|| crate::container_hud::hinweis(s)).or_else(|| crate::abschlepp_hud::hinweis(s)).or_else(|| crate::mast_hud::rat(p)).or_else(|| kaputt.then(|| alloc::vec![Griff::wort(t("Zum Flicken anhalten."))]));
        }
        if let Some(p) = p.filter(|p| p.zerstoert()) {
            zu_ende(h, p);
            return;
        }
        let am_tieflader = crate::slt_hud::hinweis(s).or_else(|| crate::sanitaet_hud::hinweis(s));
        // (beside a low-loader or before what its rope is for, beside an ambulance: their keys, after them who is to be got into)
        let benutzen = s.hinweis.as_ref().map(|x| {
            let e = Griff::neu("E", "A", &x.text);
            match &am_tieflader {
                Some(v) => (v.iter().cloned().chain([e]).collect(), None),
                None => (alloc::vec![e], Some(format!("[E]  {}", t(&x.text)))),
            }
        });
        let hier = || am_tieflader.clone().or_else(|| crate::panzer_hud::laden(s)).or_else(|| crate::pegasus_hud::tuer(s).or_else(|| crate::geschuetz_hud::kuppeln(s)).map(|g| alloc::vec![g])).or_else(|| crate::wasser_hud::hinweis(s));
        let neu = || {
            // (told a few times only; with a pad what it has)
            let oft = erklaert.iter().find(|e| e.0 == *rolle).map_or(0, |e| e.1);
            let l: Vec<Griff> = blatt.kurz.iter().filter(|g| !u.pad || !g.pad.is_empty()).cloned().collect();
            (jetzt - *seit < ERKLAERT && oft <= OFT && !l.is_empty()).then_some(l)
        };
        // (in a civil vehicle's seat its gauges stand at the bottom in the middle: the keys go to the corner on the right, where such a one has nothing)
        let rechts = heil.is_some_and(|(p, platz)| platz == Platz::Fahrer && p.zivil.is_some() && !p.arbeitet);
        let hoch = match benutzen.or_else(|| hier().or(rat).or_else(neu).map(|g| (g, None))) {
            Some((g, name)) => hinweis(h, &g, name.as_deref(), rechts),
            None if rechts => {
                let g = [Griff::neu("Tab", "", "Tasten")];
                let f = Schrift::neu(16.0, HELL).rand();
                let b = h.griffe_breit(&g, f);
                h.griffe(m.w - m.rand() - b, m.h - m.rand() - 4.0, &g, f, None);
                34.0
            }
            None => {
                let g = [Griff::neu("Tab", "", "Tasten")];
                let f = Schrift::neu(16.0, HELL).rand();
                // (on foot nothing stands in the corner on the left)
                if p.is_some() || s.drohnen.steuert.is_some() {
                    h.griffe(0.5 * m.w, m.h - m.rand() - 4.0, &g, f.mitte(), None);
                } else {
                    h.griffe(m.rand(), m.h - m.rand() - 4.0, &g, f, None);
                }
                34.0
            }
        };
        // (one's own vehicle's name stands in the corner already)
        let eigen = p.map(|p| t(p.bau.art.name()));
        if let Some(z) = u.meldung.as_ref().filter(|z| eigen.as_ref() != Some(*z)) {
            let f = Schrift::neu(19.0, HELL);
            // (each line of the message is a text of its own, for a reader too: which of them, the line itself)
            let mut zeilen: Vec<(usize, String)> = Vec::new();
            for (n, s) in z.split('\n').enumerate() {
                zeilen.extend(h.umbruch(s, unten_breit(&m, rechts), f).into_iter().map(|x| (n, x)));
            }
            let b = zeilen.iter().map(|z| h.breit(&z.1, f)).fold(0.0, f64::max) + 40.0;
            let hoch_m = 16.0 + 25.0 * zeilen.len() as f64;
            let (x, y) = (unten_ab(&m, b, rechts), m.h - m.rand() - hoch - 8.0 - hoch_m);
            h.platte(x, y, b, hoch_m, OL | UR, 0.8);
            for (i, z) in zeilen.iter().enumerate() {
                h.stumm(x + 0.5 * b, y + 27.0 + 25.0 * i as f64, &z.1, f.mitte());
            }
            for (n, s) in z.split('\n').enumerate() {
                let (ab, zahl) = (zeilen.iter().filter(|z| z.0 < n).count(), zeilen.iter().filter(|z| z.0 == n).count());
                let feld = [h.px(x), h.px(y + 8.0 + 25.0 * ab as f64), h.px(b), h.px(25.0 * zahl as f64)];
                h.sage(feld, s);
            }
        }
    }

    /// what happened since the last picture
    fn hoeren(&mut self, s: &Spiel) {
        self.nachrichten.retain(|n| s.takt >= n.takt && (s.takt - n.takt) as f64 * DT < BLEIBT);
        let frisch = |takt: u64| s.takt.saturating_sub(takt) as f64 * DT < BLEIBT;
        if let Some(m) = s.gefecht.as_ref().and_then(|g| g.meldung.as_ref()).filter(|m| self.treffer != Some(m.takt)) {
            self.treffer = Some(m.takt);
            if frisch(m.takt) {
                let was = t(match m.ausgang {
                    Ausgang::Abgeprallt => "Abgeprallt",
                    Ausgang::Gestoppt => "Nicht durchschlagen",
                    Ausgang::Kette => "Kette getroffen",
                    Ausgang::Durchschlagen => "Durchschlag",
                    Ausgang::Gesprengt => "Splitter",
                });
                let name = t(m.art.name());
                let mut text = if m.auf_mich { format!("{}  ·  {was}", t("Wir sind getroffen")) } else { format!("{name}: {was}") };
                let mut teile: Vec<String> = m.teile.iter().map(|x| t(x.name())).collect();
                teile.dedup();
                if m.kette && m.ausgang != Ausgang::Kette {
                    teile.push(t("Kette gerissen"));
                }
                for x in teile.iter().take(3) {
                    text = format!("{text}  ·  {x}");
                }
                self.nachrichten.insert(0, Nachricht { takt: m.takt, text, art: if m.auf_mich { Was::Mich } else { Was::Treffer } });
                if let (Some(e), false) = (m.ende, m.auf_mich) {
                    let text = format!("{name}: {}", t(if e == Ende::Ausgebrannt { "brennt aus" } else { "außer Gefecht" }));
                    self.nachrichten.insert(0, Nachricht { takt: m.takt, text, art: Was::Aus });
                }
            }
        }
        if let Some(l) = s.karte.as_ref().and_then(|k| k.letzter).filter(|l| self.bahn != Some(l.takt)) {
            self.bahn = Some(l.takt);
            if frisch(l.takt) {
                let text = fuell(&t("Treffer auf {} m: +{}"), &[format!("{}", (l.weit + 0.5) as i64), format!("{}", l.punkte)]);
                self.nachrichten.insert(0, Nachricht { takt: l.takt, text, art: Was::Treffer });
            }
        }
        self.nachrichten.truncate(4);
    }

    /// another seat: its first keys are told again
    fn sitzt(&mut self, b: &Blatt, jetzt: f64) {
        if self.rolle == b.rolle && jetzt >= self.seit {
            return;
        }
        (self.rolle, self.seit) = (b.rolle.clone(), jetzt);
        match self.erklaert.iter_mut().find(|e| e.0 == b.rolle) {
            Some(e) => e.1 = e.1.saturating_add(1),
            None => self.erklaert.push((b.rolle.clone(), 1)),
        }
    }
}

/// how wide something at the bottom may be between the two corners; `rechts`: in the one on the right, beside a car's gauges
fn unten_breit(m: &Masz, rechts: bool) -> f64 {
    if rechts { 0.5 * m.w - 0.25 * m.h - m.rand() - 40.0 } else { m.w - 2.0 * (m.rand() + if m.klein { 336.0 } else { 372.0 }) - 80.0 }
}

/// ... where that begins
fn unten_ab(m: &Masz, b: f64, rechts: bool) -> f64 {
    if rechts { m.w - m.rand() - b } else { 0.5 * (m.w - b) }
}

// ---- the middle

/// from where one was hit: a red bow on that side of the middle, an arrow outwards
fn getroffen(h: &mut Hud, s: &Spiel, b: &Blick) {
    let Some(m) = s.gefecht.as_ref().and_then(|g| g.meldung.as_ref()).filter(|m| m.auf_mich) else { return };
    let alter = s.takt.saturating_sub(m.takt) as f64 * DT;
    let hell = 1.0 - stufe(1.8, 2.8, alter);
    let (x, z) = (m.her.dot(b.sicht.right()), m.her.dot(Vec3::new(b.sicht.forward.x, 0.0, b.sicht.forward.z).normalize_or_zero()));
    if hell <= 0.0 || x * x + z * z < 0.02 {
        return;
    }
    let (w, r, [cx, cy]) = (atan2(x, z), 150.0, b.mitte());
    let ort = |a: f64, r: f64| {
        let (sn, cs) = sincos(a);
        [cx + r * sn, cy - r * cs]
    };
    for (dick, farbe) in [(14.0, 0xD014_170Fu32), (9.0, ROT)] {
        for i in -9..9 {
            let a = |i: i32| w + f64::from(i) * 0.036;
            h.linie(ort(a(i), r), ort(a(i + 1), r), dick, blass(farbe, hell));
        }
    }
    h.pfeil(ort(w, r + 20.0), 9.0, w, blass(ROT, hell));
}

/// what one has to know now: large, under a red line
fn alarm(h: &mut Hud, text: &str, y: f64) {
    let f = Schrift::neu(24.0, HELL).fett();
    let b = h.breit(text, f) + 86.0;
    let x = 0.5 * (h.m.w - b);
    h.platte(x, y, b, 50.0, OL | UR, 0.9);
    h.rechteck(x + FASE, y, b - FASE, 4.0, ROT);
    h.warnzeichen(x + 22.0, y + 14.0, 23.0, ROT);
    h.text(x + 62.0, y + 34.0, text, f);
}

/// one hint at the bottom, in one line or two -> how high it is
fn hinweis(h: &mut Hud, g: &[Griff], name: Option<&str>, rechts: bool) -> f64 {
    let (m, platz) = (h.m, unten_breit(&h.m, rechts));
    for gross in [20.0, 18.0, 17.0] {
        let f = Schrift::neu(gross, HELL).fett();
        let b = h.griffe_breit(g, f);
        if b <= platz {
            let (x, y) = (unten_ab(&m, b + 40.0, rechts), m.h - m.rand() - 44.0);
            h.platte(x, y, b + 40.0, 44.0, OL | UR, 0.8);
            h.griffe(x + 20.0, y + 29.0, g, f, name);
            return 44.0;
        }
    }
    // ---- too long for one line: a long word in lines of its own width, the keys under it
    let f = Schrift::neu(17.0, HELL).fett();
    let mut zeilen: Vec<Vec<Griff>> = Vec::new();
    let mut reihe: Vec<Griff> = Vec::new();
    for x in g {
        if x.tasten.is_empty() && h.breit(&x.wort, f) > platz {
            zeilen.extend(h.umbruch(&x.wort, platz, f).into_iter().map(|z| alloc::vec![Griff::wort(z)]));
            continue;
        }
        reihe.push(x.clone());
        if h.griffe_breit(&reihe, f) > platz {
            reihe.pop();
            zeilen.push(core::mem::replace(&mut reihe, alloc::vec![x.clone()]));
        }
    }
    if !reihe.is_empty() {
        zeilen.push(reihe);
    }
    let b = zeilen.iter().map(|z| h.griffe_breit(z, f)).fold(0.0, f64::max) + 40.0;
    let hoch = 16.0 + 28.0 * zeilen.len() as f64;
    let (x, y) = (unten_ab(&m, b, rechts), m.h - m.rand() - hoch);
    h.platte(x, y, b, hoch, OL | UR, 0.8);
    // (one record for all of it: what a reader hears is the whole sentence)
    let ganz = name.map_or_else(|| crate::hud::satz(g, h.pad), String::from);
    for (i, z) in zeilen.iter().enumerate() {
        let gb = h.griffe_breit(z, f);
        h.griffe_stumm(x + 0.5 * (b - gb), y + 26.0 + 28.0 * i as f64, z, f);
    }
    let feld = [h.px(x), h.px(y), h.px(b), h.px(hoch)];
    h.sage(feld, &ganz);
    hoch
}

/// the vehicle is lost
fn zu_ende(h: &mut Hud, p: &Panzer) {
    let aus = p.schaden.ende.is_some_and(|e| e.ende == Ende::Ausgebrannt);
    let titel = fuell(&t(if aus { "{}: ausgebrannt" } else { "{}: außer Gefecht" }), &[t(p.bau.art.name())]);
    let g = [Griff::neu("E", "A", "aussteigen"), Griff::neu("R", "", "alle neu aufstellen")];
    let (ft, fg) = (Schrift::neu(28.0, HELL).fett().mitte(), Schrift::neu(18.0, HELL).fett().mitte());
    let b = h.breit(&titel, ft).max(h.griffe_breit(&g, fg)) + 72.0;
    let (cx, y) = (0.5 * h.m.w, h.m.h - h.m.rand() - 108.0);
    h.platte(cx - 0.5 * b, y, b, 108.0, OL | UR, 0.9);
    h.rechteck(cx - 0.5 * b + FASE, y, b - FASE, 4.0, ROT);
    h.text(cx, y + 46.0, &titel, ft);
    h.griffe(cx, y + 84.0, &g, fg, None);
}

/// all the keys of the seat, over the darkened picture
fn tastenblatt(h: &mut Hud, b: &Blatt) {
    let m = h.m;
    h.rechteck(0.0, 0.0, m.w, m.h, 0x8C0B_0D08);
    let je = ((m.h - 2.0 * m.rand() - 130.0) / b.alle.len().max(1) as f64).min(33.0);
    let g = (0.54 * je).clamp(14.0, 18.0);
    let (breit, hoch) = (900.0, 88.0 + je * b.alle.len() as f64 + 14.0);
    let (x, y) = (0.5 * (m.w - breit), 0.5 * (m.h - hoch));
    h.platte(x, y, breit, hoch, OL | UR, 0.95);
    h.text_in(x + 40.0, y + 48.0, &b.titel, 0.55 * breit, Schrift::neu(26.0, HELL).fett());
    // (the pad's column only says something with one)
    let kopf = Schrift::neu(15.0, LEISE);
    h.text(x + 0.70 * breit, y + 48.0, &t("Gamepad"), kopf);
    h.leiste(x + 40.0, y + 66.0, breit - 80.0);
    let f = Schrift::neu(g, HELL);
    for (i, k) in b.alle.iter().enumerate() {
        let zeile = y + 96.0 + je * i as f64;
        let hoch = 1.42 * g;
        h.tasten_von(x + 40.0, zeile, k.tasten, hoch, false);
        if k.tasten.is_empty() {
            h.text_in(x + 40.0, zeile, &k.wort, breit - 80.0, Schrift { farbe: LEISE, ..f });
            continue;
        }
        let wf = h.passend(&k.wort, 0.38 * breit, f);
        h.stumm(x + 0.30 * breit, zeile, &k.wort, wf);
        if k.pad.is_empty() {
            h.stumm(x + 0.70 * breit, zeile, "–", Schrift { farbe: LEISE, ..f });
        } else {
            h.tasten_von(x + 0.70 * breit, zeile, k.pad, hoch, true);
        }
        let feld = [h.px(x + 40.0), h.px(zeile - hoch), h.px(breit - 80.0), h.px(je)];
        h.sage(feld, &crate::hud::satz(core::slice::from_ref(k), false));
    }
}

// ---- top left

fn karte_ecke(h: &mut Hud, karte: &mut Spielerkarte, s: &Spiel, sicht: &View, warten: bool) {
    let Some(k) = &s.karte else { return };
    let (m, b) = (h.m, if h.m.klein { 204.0 } else { 232.0 });
    let r = m.rand();
    h.platte(r, r, b, b + 38.0, UR, 0.9);
    let f = [h.px(r + 5.0), h.px(r + 5.0), h.px(b - 10.0), h.px(b - 10.0)];
    let hier = s.fokus();
    // (a plane is over the next kilometre in no time: more of it)
    let jet = s.modus == Modus::ImPanzer && s.panzer().is_some_and(|p| p.jet().is_some_and(|j| !j.boden));
    // (and beyond the area's border so much that its edge stays in sight)
    let weit = crate::spielerkarte::daneben(hier.x, hier.z);
    let soll = [if jet { 8.0 } else { 2.9 }, 8.0, 14.0, 24.0, 40.0].into_iter().find(|v| weit == 0.0 || 0.5 * b * v > weit + 500.0).unwrap_or(60.0);
    // (a region: outside the maps its own map, on the second airfield the training area's again)
    let ost = game2_core::flugplatz::platz(hier.x);
    let land = k.gelaende.land.filter(|_| (hier.x - ost).abs().max(hier.z.abs()) > game2_core::munster::HALB);
    let mpp = match land {
        Some(l) => {
            let hoch = s.modus == Modus::ImPanzer && s.panzer().is_some_and(|p| p.flug.as_ref().is_some_and(|f| f.luft));
            let mpp = if jet { 16.0 } else if hoch { 9.0 } else if s.modus == Modus::ImPanzer { 5.0 } else { 2.6 } / m.s;
            karte.landecke.zeichnen(h.ui, f, [hier.x, hier.z], mpp, l, s, warten);
            mpp
        }
        None => karte.ecke(h.ui, f, [hier.x - ost, hier.z], if ost > 0.0 { if jet { 8.0 } else { 2.9 } } else { soll } / m.s, &k.gelaende, warten),
    };
    let mitte = [f64::from(f[0]) + 0.5 * f64::from(f[2]), f64::from(f[1]) + 0.5 * f64::from(f[3])];
    let punkt = move |o: [f64; 2]| [mitte[0] + (o[0] - hier.x) / mpp, mitte[1] + (o[1] - hier.z) / mpp];
    let einheit = move |o: [f64; 2]| punkt(o).map(|v| v / m.s);
    h.ui.draw_clip(f[0], f[1], f[2], f[3]);
    // ---- the way he looks, one's own, what the scouting planes found, the markers, where a load would come down
    let blick = atan2(sicht.forward.x, -sicht.forward.z);
    let c = mitte.map(|v| v / m.s);
    for a in [-0.42, 0.42] {
        let (sn, cs) = sincos(blick + a);
        h.linie([c[0] + 14.0 * sn, c[1] - 14.0 * cs], [c[0] + 62.0 * sn, c[1] - 62.0 * cs], 1.6, 0x9014_170F);
    }
    let drin = |q: &[f64; 2]| (q[0] - c[0]).abs() < 0.5 * b && (q[1] - c[1]).abs() < 0.5 * b;
    for u in crate::spielerkarte::einheiten(s) {
        if let Some(q) = Some(einheit(u.ort)).filter(|q| !u.meiner && !u.wrack && drin(q)) {
            h.quadrat(q, 4.0, BLAU);
        }
    }
    for q in crate::pegasus_hud::orte(s).into_iter().map(einheit).filter(|q| drin(q)) {
        h.raute(q, 6.5, ROT);
    }
    for b in k.kasernen.iter().flat_map(|k| &k.liste) {
        let q = [b.fahne.x, b.fahne.z];
        if drin(&einheit(q)) {
            crate::landkarte::flagge(h.ui, punkt(q), 1.1 * m.s, b.seite);
        }
    }
    for x in &karte.marken {
        crate::spielerkarte::marke(h.ui, punkt(x.ort), x.art, 0.8 * m.s);
    }
    crate::abwurf_hud::karte(h.ui, &punkt, f, s, m.s);
    h.pfeil(c, 11.0, crate::spielerkarte::mein_kurs(s), GELB);
    h.ui.draw_unclip();
    h.pfeil([r + 18.0, r + 17.0], 5.0, 0.0, DUNKEL);
    h.stumm(r + 18.0, r + 39.0, "N", Schrift::neu(16.0, DUNKEL).fett().mitte());
    // ---- under it: the way he looks, the grid square, the key of the large map
    let grad = ((blick.to_degrees() + 360.5) as i64).rem_euclid(360);
    let y = r + b + 24.0;
    let zahl = format!("{grad:03}°");
    h.text(r + 14.0, y, &zahl, Schrift::neu(20.0, HELL).fett());
    let feld = match land.and_then(|l| crate::landkarte::ort_bei(l, hier.x, hier.z)) {
        Some((name, true)) => String::from(name),
        Some((name, false)) => fuell(&t("bei {}"), &[String::from(name)]),
        None if ost > 0.0 => crate::spielerkarte::planquadrat(hier.x - ost, hier.z),
        None if weit > 0.0 => t("außerhalb"),
        None => crate::spielerkarte::planquadrat(hier.x, hier.z),
    };
    let g = Griff::neu("M", "Zurück", "Karte");
    let tb = h.tasten_breite(&g, 20.0);
    if land.is_some() {
        h.text_in(r + 70.0, y, &feld, b - 70.0 - FASE - 14.0 - tb, Schrift::neu(17.0, LEISE));
    } else {
        h.text(r + 74.0, y, &feld, Schrift::neu(17.0, LEISE));
    }
    h.tasten(r + b - FASE - 6.0 - tb, y - 1.0, &g, 20.0);
}

// ---- top right

fn lage(h: &mut Hud, s: &Spiel, nachrichten: &[Nachricht], p: Option<&Panzer>) {
    let m = h.m;
    let b = if m.klein { 330.0 } else { 372.0 };
    let (x, mut y) = (m.w - m.rand() - b, m.rand());
    // ---- the fight; the range while one is on it or has just hit there
    let gefecht = s.gefecht.as_ref().filter(|g| g.an);
    let bahn = s.karte.as_ref().filter(|k| {
        let o = s.fokus();
        (o.x - BAHN_X).abs() < 190.0 && o.z < BAHN_Z + 120.0 && s.panzer().is_none_or(|p| s.modus != Modus::ImPanzer || !p.flug.as_ref().is_some_and(|f| f.luft)) || k.letzter.is_some_and(|l| s.takt.saturating_sub(l.takt) as f64 * DT < 2.0 * BLEIBT)
    });
    let (gross, klein) = (Schrift::neu(17.0, HELL).fett(), Schrift::neu(16.0, LEISE));
    if let Some(g) = gefecht {
        h.platte(x, y, b, 46.0, if nachrichten.is_empty() && bahn.is_none() { UL } else { 0 }, 0.8);
        h.stumm(x + 20.0, y + 30.0, &t("Gefecht"), gross);
        let lebt = |seite: u8| g.panzer.iter().filter(|q| q.seite == seite && !q.zerstoert()).count();
        let mein = g.seite;
        let (wir, sie) = (format!("{}", lebt(mein)), format!("{}", lebt(1 - mein)));
        let zf = Schrift::neu(20.0, HELL).fett();
        let gegen = t("gegen");
        // (from the right: their sign, their count, ours)
        let mut r = x + b - 38.0;
        h.raute([r + 6.0, y + 23.0], 9.0, ROT);
        r -= 12.0;
        h.stumm(r, y + 30.0, &sie, zf.rechts());
        r -= h.breit(&sie, zf).max(24.0) + 14.0;
        h.stumm(r, y + 30.0, &gegen, klein.rechts());
        r -= h.breit(&gegen, klein) + 14.0;
        h.stumm(r, y + 30.0, &wir, zf.rechts());
        r -= h.breit(&wir, zf).max(24.0) + 16.0;
        h.quadrat([r, y + 23.0], 6.5, BLAU);
        let feld = [h.px(x), h.px(y), h.px(b), h.px(46.0)];
        h.sage(feld, &fuell(&t("Gefecht: {} gegen {}"), &[wir, sie]));
        y += 52.0;
    }
    if let Some(k) = bahn {
        h.platte(x, y, b, 46.0, if nachrichten.is_empty() { UL } else { 0 }, 0.8);
        let name = t("Schießbahn 7");
        let nb = h.text(x + 20.0, y + 30.0, &name, gross);
        let zahl = fuell(&t("{} Treffer  ·  {} Punkte"), &[format!("{}", k.treffer), format!("{}", k.punkte)]);
        h.text_in(x + b - 16.0, y + 30.0, &zahl, b - nb - 52.0, klein.rechts());
        y += 52.0;
    }
    // ---- what is held as long as it is, what happened
    let ziel = p.filter(|p| !p.zerstoert()).and_then(|p| p.fang.filter(|f| f.1 >= FANG)).and_then(|(i, _)| {
        let g = s.gefecht.as_ref()?;
        let weit = (g.ziele(&s.sim).get(i)?.wanne_mitte() - s.fokus()).length();
        let zahl = if weit < 950.0 { format!("{} m", (weit / 10.0 + 0.5) as i64 * 10) } else { fuell(&t("{} km"), &[komma(weit / 1000.0, 1)]) };
        Some(Nachricht { takt: s.takt, text: format!("{}: {zahl}", t("Ziel erfasst")), art: Was::Ziel })
    });
    let ganz = usize::from(ziel.is_some()) + nachrichten.len();
    for (i, n) in ziel.iter().chain(nachrichten).enumerate() {
        let hell = 1.0 - stufe(BLEIBT - 0.8, BLEIBT, s.takt.saturating_sub(n.takt) as f64 * DT);
        let mich = n.art == Was::Mich;
        let f = Schrift { fett: mich, ..Schrift::neu(17.0, blass(HELL, hell)) };
        let mut zeilen = h.umbruch(&n.text, b - 62.0, f);
        zeilen.truncate(2);
        let hoch = 14.0 + 24.0 * zeilen.len() as f64;
        h.platte(x, y, b, hoch, if i + 1 == ganz { UL } else { 0 }, 0.8 * hell);
        let q = [x + 25.0, y + 19.0];
        match n.art {
            Was::Mich => {
                h.rechteck(x, y, 5.0, hoch - if i + 1 == ganz { FASE } else { 0.0 }, blass(ROT, hell));
                h.warnzeichen(x + 15.0, y + 10.0, 17.0, blass(ROT, hell));
            }
            Was::Treffer => {
                h.kreis(q, 8.0, 3.0, blass(GELB, hell));
                h.kreis(q, 2.4, 0.0, blass(GELB, hell));
            }
            Was::Aus => {
                h.rechteck(q[0] - 7.0, q[1] - 7.0, 14.0, 14.0, blass(LEISE, hell));
                for v in [-1.0, 1.0] {
                    h.linie([q[0] - 6.0, q[1] - 6.0 * v], [q[0] + 6.0, q[1] + 6.0 * v], 2.2, blass(DUNKEL, hell));
                }
            }
            Was::Ziel => h.kasten(q, 8.0, 0.4, 2.0, ROT),
        }
        for (k, z) in zeilen.iter().enumerate() {
            h.stumm(x + 46.0, y + 25.0 + 24.0 * k as f64, z, f);
        }
        let feld = [h.px(x), h.px(y), h.px(b), h.px(hoch)];
        h.sage(feld, &n.text);
        y += hoch + 5.0;
    }
}

// ---- bottom left

/// a row under the figures: a mark (amber: hurt, red with a cross: gone; nothing: it only says how something stands)
pub struct Zeile {
    pub text: String,
    pub marke: Option<bool>,
    farbe: u32,
    anteil: Option<f64>,
    /// the same shorter, where that finds no room
    kurz: Option<String>,
}

impl Zeile {
    fn sagt(text: String, farbe: u32) -> Zeile {
        Zeile { text, marke: None, farbe, anteil: None, kurz: None }
    }

    /// something that is hurt (amber) or out (red, crossed)
    fn wund(text: String, aus: bool) -> Zeile {
        Zeile { text, marke: Some(aus), farbe: HELL, anteil: None, kurz: None }
    }
}

/// what is hurt and what is out, the worst first
pub fn schaden(p: &Panzer) -> Vec<Zeile> {
    let z = &p.schaden;
    let mut aus: Vec<Zeile> = Vec::new();
    let mut leicht: Vec<Zeile> = Vec::new();
    // (its row: what happened to it, or how long its mending takes yet)
    let weg = |name: String, f: Flick, wie: &str| {
        let noch = z.flickt.filter(|x| x.0 == f).map(|x| format!("{}", (x.1 + 0.99) as i64));
        let (text, kurz) = match noch {
            Some(n) => (fuell(&t("{}: fertig in {} s"), &[name.clone(), n.clone()]), format!("{name}: {n} s")),
            None => (fuell(&t(wie), &[name.clone()]), name),
        };
        Zeile { kurz: Some(kurz), ..Zeile::wund(text, true) }
    };
    for (k, name) in ["Linke Kette", "Rechte Kette"].into_iter().enumerate() {
        if z.kette[k] > 0.0 {
            aus.push(weg(t(name), Flick::Kette(k), "{} gerissen"));
        }
    }
    for (k, m) in p.bau.module.iter().enumerate() {
        let zeile = match z.teile[k] {
            h if h <= 0.0 => weg(t(m.teil.name()), Flick::Modul(k), "{} ausgefallen"),
            h if h < WUND => Zeile::wund(t(m.teil.name()), false),
            _ => continue,
        };
        let l = if z.teile[k] <= 0.0 { &mut aus } else { &mut leicht };
        if !l.iter().any(|q| q.text == zeile.text) {
            l.push(zeile);
        }
    }
    if z.reifen != 0 {
        leicht.push(Zeile::wund(fuell(&t("{} Reifen platt"), &[format!("{}", platte_reifen(p).count_ones())]), false));
    }
    if z.abgeblasen {
        leicht.push(Zeile::wund(t("lädt langsamer"), false));
    }
    aus.extend(leicht);
    aus
}

/// a part below this is marked as hurt
const WUND: f64 = 0.75;

/// the same on the vehicle from above
pub fn zonen(p: &Panzer) -> Vec<Zone> {
    let (b, z) = (&*p.bau, &p.schaden);
    let mut v = Vec::new();
    for (m, &h) in b.module.iter().zip(&z.teile) {
        if h >= WUND {
            continue;
        }
        let aus = h <= 0.0;
        if m.teil == Teil::Turmkranz {
            let r = 0.72 * b.turm_halb.x;
            v.push(Zone { am_turm: true, ring: true, von: [0.0, 0.0], bis: [r, r], aus });
            continue;
        }
        // (the barrel's parts are told from the trunnion)
        let vor = if m.gruppe == Gruppe::Rohr { b.zapfen[1] } else { 0.0 };
        v.push(Zone { am_turm: m.gruppe != Gruppe::Wanne, ring: false, von: [m.lo.x, m.lo.z + vor], bis: [m.hi.x, m.hi.z + vor], aus });
    }
    for (k, seite) in [1.0, -1.0].into_iter().enumerate() {
        if z.kette[k] > 0.0 {
            v.push(Zone { am_turm: false, ring: false, von: [seite * b.spur - 0.5 * b.breite, b.mitte.z - b.halb.z], bis: [seite * b.spur + 0.5 * b.breite, b.mitte.z + b.halb.z], aus: true });
        }
    }
    if b.antrieb == Antrieb::Rad {
        let reifen = platte_reifen(p);
        for k in (0..2 * b.n()).filter(|k| reifen & 1 << k != 0) {
            let x = if einspurig(p) { 0.0 } else if k % 2 == 0 { b.spur_je[k / 2] } else { -b.spur_je[k / 2] };
            v.push(Zone { am_turm: false, ring: false, von: [x - 0.6 * b.breite, b.achsen[k / 2] - b.rolle_r], bis: [x + 0.6 * b.breite, b.achsen[k / 2] + b.rolle_r], aus: true });
        }
    }
    v
}

/// a motorcycle: its two wheels are one behind the other, the game has them in pairs
fn einspurig(p: &Panzer) -> bool {
    p.bau.art == Art::Zivil(game2_core::autos::Wagenart::Motorrad)
}

/// which tyres are flat, a motorcycle's each once
fn platte_reifen(p: &Panzer) -> u32 {
    let r = p.schaden.reifen as u32;
    if einspurig(p) { (r | r >> 1) & 0x5555 } else { r }
}

/// where he sits (x to the left, z ahead; in the turret's frame or the hull's)
pub fn sitzplatz(p: &Panzer, platz: Platz) -> Option<([f64; 2], bool)> {
    let b = &*p.bau;
    if p.zug.is_some() || p.am_pult().is_some() {
        return None;
    }
    match platz {
        Platz::Fahrer => Some(([b.sehschlitz.x, b.sehschlitz.z], false)),
        Platz::Richtschuetze => Some(b.luft.as_ref().map_or(([b.optik.x, b.zapfen[1]], true), |l| ([l.schuetze.x, l.schuetze.z], false))),
        Platz::Kommandant if p.flug.is_some() || b.gabel.is_some() || b.zivil.is_some() => None,
        Platz::Kommandant => Some((b.kuppel, !b.luke_fest)),
        // (at the screen of a head on a mast he sits inside, the last of the crew)
        Platz::Beobachter if b.mast.is_some() => b.insassen.last().map(|o| ([o.0.x, o.0.z], false)),
        Platz::Beobachter => b.beobachter.map(|o| ([o.x, o.z], false)),
    }
}

/// what it carries besides what it fires, a row each at the foot of its corner: the key, how many are left
fn vorrat(p: &Panzer) -> Vec<(Griff, String)> {
    let mut v = Vec::new();
    if p.am_pult().is_some() {
        return v;
    }
    let jet = p.jet().is_some();
    if p.nebel > 0 && (!p.bau.nebel.is_empty() || jet) {
        v.push((Griff::neu("X", "RS_drücken", if jet { "Täuschkörper" } else { "Nebel" }), format!("{}", p.nebel)));
    }
    if p.raeumt() {
        v.push((Griff::neu("V", "Y", "Räumschnur"), format!("{}", p.raeumt.da(&p.bau))));
    }
    v
}

#[allow(clippy::too_many_arguments)]
fn zustand(h: &mut Hud, bilder: &mut Bilder, welt: Option<&Welt>, p: &Panzer, platz: Platz, st: &Stand, s: &Spiel, warten: bool) {
    let m = h.m;
    let (b, mb) = if m.klein { (336.0, 132.0) } else { (372.0, 148.0) };
    let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
    let flug = p.flug.as_ref();
    let jet = p.jet();
    // ---- the rows
    let mut zeilen = Vec::new();
    if let Some((darf, ab, bricht)) = crate::abwurf_hud::grenzen(p) {
        zeilen.push(Zeile::sagt(fuell(&t("Abwurf bis {} km/h"), &[format!("{darf}")]), if bricht[0] { ROT } else { LEISE }));
        zeilen.push(Zeile::sagt(fuell(&t("und ab {} m"), &[format!("{ab}")]), if bricht[1] { ROT } else { LEISE }));
    }
    let schaeden = schaden(p);
    if let Some(j) = jet {
        let schub = if j.hebel > VOLL { t("Nachbrenner") } else { fuell(&t("Schub {} %"), &[format!("{}", (j.hebel * 100.0 + 0.5) as i64)]) };
        zeilen.push(Zeile { text: schub, marke: None, farbe: if j.hebel > VOLL { GELB } else { HELL }, anteil: Some(j.hebel / if p.waffen.is_empty() { VOLL } else { NACHBRENNER }), kurz: None });
        let last = (!j.boden && j.last > 8.0).then(|| (format!("{} g", komma(j.last, 1)), GELB));
        let lampen = [
            (j.fahrwerk > 0.0 && !j.boden).then(|| (t(if j.fahrwerk >= 1.0 { "Fahrwerk draußen" } else { "Fahrwerk läuft" }), if j.fahrwerk >= 1.0 { GRUEN } else { GELB })),
            (j.klappe > 0.5 && !j.boden).then(|| (t("Luftbremse"), GELB)),
            (j.schirm > 0.0).then(|| (t("Bremsschirm"), GRUEN)),
            j.anflug.then(|| (t("Anflughilfe"), GRUEN)),
            last,
        ];
        zeilen.extend(lampen.into_iter().flatten().map(|(text, farbe)| Zeile::sagt(text, farbe)));
        let (bahn, wartet) = crate::pegasus_hud::autopilot(p);
        zeilen.extend(bahn.into_iter().map(|x| Zeile::sagt(x, if wartet { GELB } else { GRUEN })));
    } else if let Some(f) = flug {
        let steigt = (v.y.abs() + 0.5) as i64;
        let text = if !f.luft { t("am Boden") } else if steigt == 0 { t("hält die Höhe") } else { fuell(&t(if v.y > 0.0 { "steigt {} m/s" } else { "sinkt {} m/s" }), &[format!("{steigt}")]) };
        zeilen.push(Zeile::sagt(text, LEISE));
    }
    if let Some(f) = &p.zivil {
        // (a civil car: its gear where it has any to change, its lamps)
        if p.bau.zivil.as_ref().is_some_and(|z| z.fahrart.gaenge.len() > 1) {
            zeilen.push(Zeile::sagt(if f.gang < 0 { t("Rückwärtsgang") } else { fuell(&t("{}. Gang"), &[format!("{}", f.gang.max(1))]) }, LEISE));
        }
        if f.licht {
            zeilen.push(Zeile::sagt(t("Licht an"), GRUEN));
        }
    }
    if let Some((text, anteil)) = crate::mast_hud::stand(p) {
        zeilen.push(Zeile { text, marke: None, farbe: GELB, anteil: Some(anteil), kurz: None });
    }
    zeilen.extend(crate::wasser_hud::zeilen(p).into_iter().map(|(text, farbe, anteil, kurz)| Zeile { anteil, kurz, ..Zeile::sagt(text, farbe) }));
    if schaeden.is_empty() {
        if zeilen.is_empty() && p.zug.is_none() {
            zeilen.push(Zeile::sagt(t("alles heil"), LEISE));
        }
    } else {
        zeilen.extend(schaeden);
    }
    zeilen.extend(crate::abschlepp_hud::zeilen(s, p).into_iter().map(|(text, farbe)| Zeile::sagt(text, farbe)));
    zeilen.extend(crate::slt_hud::zeilen(s, p).into_iter().chain(crate::sanitaet_hud::zeilen(p)).map(|(text, farbe)| Zeile::sagt(text, farbe)));
    let vorrat = vorrat(p);
    let unten = if vorrat.is_empty() { 10.0 } else { 12.0 + 24.0 * vorrat.len() as f64 };
    // (not into the map's corner)
    let hoechstens = m.h - 2.0 * m.rand() - if m.klein { 204.0 } else { 232.0 } - 38.0 - 60.0;
    let passen = (((hoechstens - 130.0 - unten) / 24.0) as usize).max(2);
    if zeilen.len() > passen {
        let mehr = zeilen.len() - passen + 1;
        zeilen.truncate(passen - 1);
        zeilen.push(Zeile::sagt(fuell(&t("und {} weitere"), &[format!("{mehr}")]), LEISE));
    }
    let hoch = (130.0 + 24.0 * zeilen.len() as f64 + unten).max(236.0);
    let (x, y) = (m.rand(), m.h - m.rand() - hoch);
    let x1 = x + mb + 8.0;
    let innen = b - mb - 22.0;
    h.platte(x, y, b, hoch, OR, 0.8);
    // ---- from above
    let feld = [x + 10.0, y + 10.0, mb - 12.0, hoch - 20.0];
    h.rechteck(feld[0], feld[1], feld[2], feld[3], 0xE61E_2319);
    // (at the sight the hull turns under the gun; where the mount stands far from the middle of a long hull that would leave it no room)
    let richtet = platz == Platz::Richtschuetze && flug.is_none() && (p.bau.turm_z - p.bau.mitte.z).abs() < 0.4 * p.bau.halb.z;
    let turm = if platz == Platz::Richtschuetze && flug.is_none() { p.turm } else { st.turm };
    let lage = Lage { w: h.px(feld[2]), h: h.px(216.0), s: m.s, richtet, turm: (turm.to_degrees() + if turm < 0.0 { -0.5 } else { 0.5 }) as i32, zonen: zonen(p), sitz: sitzplatz(p, platz) };
    if let Some((bild, ver, _)) = welt.and_then(|w| bilder.oben(w, &p.bau, lage, warten)) {
        let (px, py) = (h.px(feld[0]), h.px(feld[1] + 0.5 * (feld[3] - 216.0)));
        h.ui.draw_image(&bild, ver, px, py, bild.w, bild.h);
    }
    // ---- its name, how whole it is
    let struktur = (p.schaden.struktur * 100.0 + 0.5) as i64;
    let zf = Schrift::neu(20.0, if struktur < 50 { GELB } else { HELL }).fett().rechts();
    let zahl = format!("{struktur} %");
    let name = t(p.bau.art.name());
    let nf = Schrift::neu(18.0, HELL).fett();
    let zb = h.breit(&zahl, zf);
    let schmal = Schrift { g: 14.0, ..nf };
    if h.breit(&name, schmal) <= innen - zb - 9.0 {
        h.text(x + b - FASE - 6.0, y + 32.0, &zahl, zf);
        h.text_in(x1, y + 32.0, &name, innen - zb - 9.0, nf);
    } else {
        // (a long name has the line for itself; beside the speed there is room, an aircraft's height stands there: above it)
        let faehrt = flug.is_none() && crate::geschuetz_hud::stand(p).is_none();
        h.text(x1 + innen, y + if faehrt { 84.0 } else if flug.is_some() { 53.0 } else { 108.0 }, &zahl, zf);
        h.text_in(x1, y + 32.0, &name, innen - FASE, nf);
    }
    // ---- the figures
    let kmh = (if jet.is_some() { v.length() } else if flug.is_some() { sqrt(v.x * v.x + v.z * v.z) } else { p.tempo(&s.sim).abs() } * 3.6 + 0.5) as i64;
    let klein = Schrift::neu(15.0, LEISE);
    let tempo = format!("{kmh}");
    if let Some(stand) = crate::geschuetz_hud::stand(p) {
        // (what is towed has no speed of its own to tell: how it stands)
        let f = Schrift::neu(21.0, HELL).fett();
        for (i, z) in h.umbruch(&stand, innen, f).iter().take(3).enumerate() {
            h.stumm(x1, y + 62.0 + 26.0 * i as f64, z, f);
        }
        let feld = [h.px(x1), h.px(y + 42.0), h.px(innen), h.px(70.0)];
        h.sage(feld, &stand);
    } else if let Some(f) = flug {
        let hoehe = f.ueber.max(0.0);
        let hoehe = if hoehe < 100.0 { (hoehe + 0.5) as i64 } else { crate::jet_hud::rund(hoehe, 10.0) };
        let knapp = jet.is_some_and(|j| j.bis_boden < 4.0 && !j.boden && j.fahrwerk < 0.5);
        let langsam = jet.is_some_and(|j| j.grenze && j.tempo < 95.0 && !j.boden && j.senkrecht == 0.0);
        let je = if m.klein { 84.0 } else { 92.0 };
        let gross = Schrift::neu(38.0, HELL).fett();
        let a = h.passend(&tempo, je - 8.0, Schrift { farbe: if langsam { GELB } else { HELL }, ..gross });
        h.stumm(x1, y + 84.0, &tempo, a);
        let zahl = format!("{hoehe}");
        let c = h.passend(&zahl, innen - je, Schrift { farbe: if knapp { ROT } else { HELL }, ..gross });
        h.stumm(x1 + je, y + 84.0, &zahl, c);
        h.stumm(x1, y + 106.0, "km/h", klein);
        let ueber = t("m über Grund");
        let kf = h.passend(&ueber, innen - je, klein);
        h.stumm(x1 + je, y + 106.0, &ueber, kf);
        let (f0, f1) = ([h.px(x1), h.px(y + 50.0), h.px(je), h.px(60.0)], [h.px(x1 + je), h.px(y + 50.0), h.px(innen - je), h.px(60.0)]);
        h.sage(f0, &fuell(&t("{} km/h"), &[tempo]));
        h.sage(f1, &format!("{zahl} {ueber}"));
    } else {
        let gross = Schrift::neu(44.0, HELL).fett();
        h.stumm(x1, y + 84.0, &tempo, gross);
        let zb = h.breit(&tempo, gross);
        h.stumm(x1 + zb + 6.0, y + 84.0, "km/h", Schrift::neu(16.0, LEISE));
        h.stumm(x1, y + 106.0, &t("Tempo"), klein);
        let feld = [h.px(x1), h.px(y + 48.0), h.px(innen), h.px(60.0)];
        h.sage(feld, &fuell(&t("{} km/h"), &[tempo]));
    }
    h.leiste(x1, y + 118.0, innen);
    // ---- the rows
    for (i, z) in zeilen.iter().enumerate() {
        let zy = y + 145.0 + 24.0 * i as f64;
        let mut links = x1;
        if let Some(aus) = z.marke {
            h.rechteck(x1, zy - 10.5, 11.0, 11.0, if aus { ROT } else { GELB });
            if aus {
                for v in [-1.0, 1.0] {
                    h.linie([x1 + 2.0, zy - 5.0 - 3.5 * v], [x1 + 9.0, zy - 5.0 + 3.5 * v], 1.8, DUNKEL);
                }
            }
            links += 19.0;
        }
        let rechts = if z.anteil.is_some() { 62.0 } else { 0.0 };
        let f = Schrift { fett: z.marke == Some(true), ..Schrift::neu(16.0, z.farbe) };
        let platz = x1 + innen - links - rechts;
        let passt = z.kurz.is_none() || h.breit(&z.text, Schrift { g: 14.0, ..f }) <= platz;
        h.text_in(links, zy, if passt { &z.text } else { z.kurz.as_ref().unwrap_or(&z.text) }, platz, f);
        if let Some(a) = z.anteil {
            h.balken(x1 + innen - 56.0, zy - 8.0, 56.0, 7.0, a, z.farbe);
        }
    }
    for (i, (g, zahl)) in vorrat.iter().rev().enumerate() {
        let zy = y + hoch - 14.0 - 24.0 * i as f64;
        let f = Schrift::neu(16.0, LEISE);
        h.griffe(x1, zy, core::slice::from_ref(g), f, None);
        h.text(x1 + innen, zy, zahl, Schrift::neu(18.0, HELL).fett().rechts());
    }
    sitze(h, p, platz, y);
}

/// the seats over the corner: the one he sits on with its name
fn sitze(h: &mut Hud, p: &Panzer, platz: Platz, y: f64) {
    let namen = plaetze(p);
    let mut x = h.m.rand();
    const TASTEN: [&str; 4] = ["F1", "F2", "F3", "F4"];
    for (i, n) in namen.iter().enumerate().filter(|(i, n)| !n.is_empty() && *i < TASTEN.len()) {
        let an = i == platz.nr();
        let name = if an { crate::pegasus_hud::pult(p).filter(|_| i == 1).unwrap_or_else(|| t(n)) } else { t(n) };
        let kb = h.taste_breit(TASTEN[i], 21.0);
        let f = Schrift::neu(16.0, HELL).fett();
        let b = kb + if an { h.breit(&name, f) + 28.0 } else { 18.0 };
        h.platte(x, y - 42.0, b, 34.0, 0, if an { 0.8 } else { 0.6 });
        h.tasten_von(x + 9.0, y - 19.0, TASTEN[i], 21.0, false);
        if an {
            h.stumm(x + kb + 17.0, y - 19.0, &name, f);
        }
        let feld = [h.px(x), h.px(y - 42.0), h.px(b), h.px(34.0)];
        h.sage(feld, &format!("F{}  {name}", i + 1));
        x += b + 6.0;
    }
}

// ---- bottom right

/// a weapon as the corner shows it
struct Bewaffnung {
    griff: Option<Griff>,
    name: String,
    zahl: String,
    /// what is carried besides
    rest: Option<String>,
    /// how it is with it: for a reader always, in the picture where it is not simply ready
    stand: String,
    zeigt: Option<(String, u32)>,
    /// how far the loading is, how long it takes yet
    laedt: Option<(f64, String)>,
    bild: Zeichen,
}

enum Zeichen {
    Ohne,
    Gurt,
    Geschoss(&'static Waffe),
    Modell(Quelle),
}

const ZIFFER: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

fn sekunden(v: f64) -> String {
    fuell(&t("lädt, {} s"), &[format!("{}", (v + 0.99) as i64)])
}

/// the weapons of the vehicle's gun (the one chosen ready, loading, empty, ...)
fn bordwaffen(p: &Panzer) -> (Vec<Bewaffnung>, usize) {
    let jet = p.jet().is_some();
    let g = p.geladen();
    let v = p
        .waffen
        .iter()
        .zip(p.bau.w.waffen)
        .enumerate()
        .map(|(k, (r, w))| {
            let mein = k == p.wahl;
            let laedt = (mein && g < 1.0 && p.granaten() > 0 && p.bereit()).then(|| (g, sekunden((1.0 - g) * p.ladezeit())));
            let (stand, zeigt) = if !mein {
                (String::new(), None)
            } else if !p.bereit() {
                (t("nicht in Stellung"), Some((t("nicht in Stellung"), GELB)))
            } else if !p.kanone_ganz() && w.rohrwaffe() {
                (t("zerstört"), Some((t("zerstört"), ROT)))
            } else if p.granaten() == 0 {
                (t("leer"), Some((t("leer"), ROT)))
            } else if let Some((_, z)) = &laedt {
                (z.clone(), None)
            } else if w.flug == Flug::Lenk {
                // (a guided one: whether it has its target)
                let z = match p.fang {
                    Some((_, zeit)) if zeit >= FANG => (t("Ziel erfasst"), GRUEN),
                    Some(_) => (t("erfasst …"), GELB),
                    None => (t("kein Ziel"), LEISE),
                };
                (z.0.clone(), Some(z))
            } else {
                (t("bereit"), None)
            };
            let gurt = w.magazin > 1 && !jet;
            Bewaffnung {
                griff: (p.waffen.len() > 1).then(|| Griff::mit(ZIFFER.get(k).copied().unwrap_or(""), "", String::new())),
                name: t(w.name),
                zahl: format!("{}", if gurt { r.drin } else { r.alle() }),
                rest: gurt.then(|| format!("{}", r.vorrat)),
                stand,
                zeigt,
                laedt,
                bild: Zeichen::Geschoss(w),
            }
        })
        .collect();
    (v, p.wahl)
}

fn maschinengewehr(p: &Panzer, k: usize) -> Bewaffnung {
    let m = &p.mg[k];
    let laedt = (m.laedt > 0.0).then(|| (1.0 - m.laedt / panzer::GURTZEIT, sekunden(m.laedt)));
    let leer = m.gurt == 0 && laedt.is_none();
    Bewaffnung {
        griff: Some(Griff::mit("maus-r", "LB", String::new())),
        name: t(if k == 0 { "Turm-MG" } else { "Bug-MG" }),
        zahl: format!("{}", m.gurt),
        rest: Some(format!("{}", m.vorrat)),
        stand: laedt.as_ref().map_or_else(|| t(if leer { "leer" } else { "bereit" }), |l| l.1.clone()),
        zeigt: leer.then(|| (t("leer"), ROT)),
        laedt,
        bild: Zeichen::Gurt,
    }
}

fn waffen(h: &mut Hud, p: &Panzer, platz: Platz) {
    let feuert = platz == Platz::Richtschuetze || p.flug.is_some();
    let mg = p.bau.w.mg_vorrat > 0;
    if p.am_pult().is_some() {
        return;
    }
    let (mut v, mut an) = bordwaffen(p);
    if platz == Platz::Fahrer && p.bau.bug_mg.is_some() && mg {
        (v, an) = (alloc::vec![maschinengewehr(p, 1)], 0);
    } else if mg {
        v.push(maschinengewehr(p, 0));
    }
    if v.is_empty() {
        return;
    }
    // (who cannot fire it sees what it holds and which seat does)
    let fremd = !(feuert || platz == Platz::Fahrer && p.bau.bug_mg.is_some() && mg);
    if fremd {
        v.truncate(an + 1);
        v.drain(..an);
        an = 0;
        v[0].griff = None;
    }
    eck(h, &v, an, fremd.then(|| Griff::neu("F2", "X", "feuern")));
}

/// the corner of the weapons: the one in use large, the others in rows over it
fn eck(h: &mut Hud, l: &[Bewaffnung], an: usize, wer: Option<Griff>) {
    let m = h.m;
    let (b, hoch) = (if m.klein { 300.0 } else { 336.0 }, 124.0);
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    let mut oben = y - 8.0;
    if let Some(a) = l.get(an) {
        h.platte(x, y, b, hoch, OL, 0.8);
        h.rechteck(x + b - 5.0, y, 5.0, hoch, GELB);
        let rechts = x + b - 22.0;
        let mut platz = b - 44.0;
        if let Some(g) = &wer {
            let f = Schrift::neu(16.0, LEISE);
            let gb = h.griffe_breit(core::slice::from_ref(g), f);
            h.griffe(rechts - gb, y + 34.0, core::slice::from_ref(g), f, None);
            platz -= gb + 12.0;
        } else if let Some((z, farbe)) = &a.zeigt {
            let f = Schrift::neu(16.0, *farbe).rechts();
            platz -= h.breit(z, f) + 12.0;
            h.stumm(rechts, y + 34.0, z, f);
        }
        let nf = h.passend(&a.name, platz, Schrift::neu(19.0, HELL).fett());
        h.stumm(x + 22.0, y + 34.0, &a.name, nf);
        let feld = [h.px(x), h.px(y), h.px(b), h.px(42.0)];
        h.sage(feld, &if a.stand.is_empty() { a.name.clone() } else { format!("{}  ·  {}", a.name, a.stand) });
        // ---- how many
        let gross = Schrift::neu(52.0, HELL).fett();
        h.stumm(x + 22.0, y + 90.0, &a.zahl, gross);
        let zb = h.breit(&a.zahl, gross);
        let mut voll = zb;
        if let Some(r) = &a.rest {
            let r = format!("/ {r}");
            let f = Schrift::neu(20.0, LEISE);
            h.stumm(x + 30.0 + zb, y + 90.0, &r, f);
            voll += 8.0 + h.breit(&r, f);
        }
        let feld = [h.px(x + 22.0), h.px(y + 46.0), h.px(voll).max(1), h.px(48.0)];
        h.sage(feld, &a.rest.as_ref().map_or_else(|| a.zahl.clone(), |r| format!("{} / {r}", a.zahl)));
        // ---- the loading, or what it fires
        if let Some((g, z)) = &a.laedt {
            h.balken(x + 22.0, y + hoch - 19.0, b - 48.0, 7.0, *g, GELB);
            h.stumm(rechts, y + 88.0, z, Schrift::neu(22.0, GELB).fett().rechts());
        } else if voll < b - 160.0 {
            let (bx, by) = (x + b - 112.0, y + 74.0);
            match &a.bild {
                Zeichen::Geschoss(w) => {
                    let w: &'static Waffe = w;
                    h.zeichen(bx, by - 16.0, 90.0, 32.0, &format!("geschoss {}", geschossart(w)), || geschoss(geschossart(w)));
                }
                Zeichen::Gurt => h.zeichen(bx, by - 16.0, 90.0, 32.0, "gurt", || geschoss(0)),
                _ => {}
            }
        }
    } else {
        oben = m.h - m.rand();
    }
    // ---- the others
    let ein = if m.klein { 40.0 } else { 60.0 };
    for (_, a) in l.iter().enumerate().filter(|(i, _)| *i != an).rev() {
        oben -= 36.0;
        h.platte(x + ein, oben, b - ein, 32.0, 0, 0.66);
        let mut links = x + ein + 14.0;
        let mut taste = String::new();
        if let Some(g) = &a.griff {
            h.tasten(x + ein + 10.0, oben + 22.0, g, 21.0);
            links = x + ein + 46.0;
            if !g.tasten.starts_with("maus") {
                taste = format!("{}  ", g.tasten);
            }
        }
        let zf = Schrift::neu(18.0, HELL).fett().rechts();
        let zb = h.breit(&a.zahl, zf);
        h.stumm(x + b - 14.0, oben + 23.0, &a.zahl, zf);
        let nf = h.passend(&a.name, x + b - 14.0 - zb - 10.0 - links, Schrift::neu(16.0, LEISE));
        h.stumm(links, oben + 22.0, &a.name, nf);
        let feld = [h.px(x + ein), h.px(oben), h.px(b - ein - zb - 20.0), h.px(32.0)];
        h.sage(feld, &if a.stand.is_empty() { format!("{taste}{}", a.name) } else { format!("{taste}{}  ·  {}", a.name, a.stand) });
        if !a.zahl.is_empty() {
            let feld = [h.px(x + b - 14.0 - zb), h.px(oben), h.px(zb), h.px(32.0)];
            h.sage(feld, &a.rest.as_ref().map_or_else(|| a.zahl.clone(), |r| format!("{} / {r}", a.zahl)));
        }
        // (a belt that comes in again)
        if let Some((g, _)) = &a.laedt {
            h.balken(x + ein, oben + 29.0, b - ein, 3.0, *g, GELB);
        }
        oben -= 4.0;
    }
}

/// which picture stands for what a weapon fires: 1 a dart, 2 a full shell or a shaped charge, 3 a high explosive one, 4 a rocket, 5 a guided
/// missile, 6 a bomb
fn geschossart(w: &Waffe) -> u8 {
    match (w.flug, w.munition) {
        _ if w.gleitet => 6,
        (Flug::Lenk, _) => 5,
        (Flug::Rakete, _) => 4,
        (_, Munition::Pfeil) => 1,
        (_, Munition::Spreng) => 3,
        _ => 2,
    }
}

/// that picture, 90 x 32, its tip to the right (0: a belt)
fn geschoss(art: u8) -> Vec<(Form, u32)> {
    let p = |l: &[[f64; 2]]| Form::Flaeche(l.iter().map(|q| [q[0] + 1.0, 16.0 + q[1]]).collect());
    let s = |a: [f64; 2], b: [f64; 2], d: f64| Form::Strich(alloc::vec![[a[0] + 1.0, 16.0 + a[1]], [b[0] + 1.0, 16.0 + b[1]]], d, false);
    match art {
        0 => (0..3).map(|i| f64::from(i) * 29.0).map(|x| (p(&[[x, -6.5], [x + 15.0, -6.5], [x + 24.0, 0.0], [x + 15.0, 6.5], [x, 6.5]]), HELL)).collect(),
        1 => alloc::vec![(p(&[[0.0, -8.8], [30.0, -8.8], [30.0, -3.2], [75.0, -3.2], [88.0, 0.0], [75.0, 3.2], [30.0, 3.2], [30.0, 8.8], [0.0, 8.8]]), HELL), (s([26.0, -8.8], [26.0, 8.8], 1.6), DUNKEL)],
        2 => alloc::vec![(p(&[[0.0, -8.8], [46.0, -8.8], [66.0, -6.6], [88.0, 0.0], [66.0, 6.6], [46.0, 8.8], [0.0, 8.8]]), HELL), (s([42.0, -9.0], [42.0, 9.0], 1.8), DUNKEL)],
        3 => alloc::vec![
            (p(&[[0.0, -8.8], [54.0, -8.8], [66.0, -7.6], [76.0, -5.4], [84.0, -2.4], [88.0, 0.0], [84.0, 2.4], [76.0, 5.4], [66.0, 7.6], [54.0, 8.8], [0.0, 8.8]]), HELL),
            (s([26.0, -9.0], [26.0, 9.0], 1.8), DUNKEL),
            (s([63.0, -9.0], [63.0, 9.0], 1.8), DUNKEL),
        ],
        6 => alloc::vec![
            (p(&[[10.0, 0.0], [18.0, -6.0], [30.0, -9.6], [54.0, -9.6], [74.0, -6.0], [88.0, 0.0], [74.0, 6.0], [54.0, 9.6], [30.0, 9.6], [18.0, 6.0]]), HELL),
            (p(&[[0.0, -10.5], [9.0, -10.5], [20.0, -3.0], [20.0, 3.0], [9.0, 10.5], [0.0, 10.5], [5.0, 0.0]]), HELL),
        ],
        _ => {
            let mut v = alloc::vec![(p(&[[3.5, -3.8], [72.0, -3.8], [88.0, 0.0], [72.0, 3.8], [3.5, 3.8]]), HELL), (p(&[[0.0, -10.0], [6.5, -10.0], [18.0, -3.8], [18.0, 3.8], [6.5, 10.0], [0.0, 10.0]]), HELL)];
            if art == 5 {
                // (it steers: fins at its middle too)
                v.push((p(&[[46.0, -9.0], [50.0, -9.0], [59.0, -3.8], [59.0, 3.8], [50.0, 9.0], [46.0, 9.0]]), HELL));
            }
            v
        }
    }
}

/// on foot: what is in the hands, the rest
fn handwaffen(h: &mut Hud, bilder: &mut Bilder, welt: Option<&Welt>, s: &Spiel, warten: bool) {
    let Some(sch) = s.schuetze.as_ref().filter(|_| s.modus == Modus::ZuFuss) else { return };
    let mut l: Vec<Bewaffnung> = Vec::new();
    for (k, f) in sch.faecher.iter().enumerate() {
        let Some(f) = f else { continue };
        let w = &sch.waffen[f.waffe];
        let art = t(match w.feuer.get(f.art).map(String::as_str) {
            Some("einzel") => "Einzelfeuer",
            Some("dauer") => "Dauerfeuer",
            _ => "gesichert",
        });
        let mein = sch.hand == Some(k as u8);
        let laedt = sch.laden.filter(|_| mein).map(|x| (x.seit / x.dauer, t("lädt nach …")));
        let leer = f.geladen() == 0 && f.vorrat == 0;
        let zeigt = if leer { (t("leer"), ROT) } else if f.art == 0 { (art.clone(), GELB) } else { (art.clone(), LEISE) };
        l.push(Bewaffnung {
            griff: Some(Griff::mit(ZIFFER[k], "", String::new())),
            name: w.name.clone(),
            zahl: format!("{}", f.geladen()),
            rest: Some(format!("{}", f.vorrat)),
            stand: laedt.as_ref().map_or(zeigt.0.clone(), |x| x.1.clone()),
            zeigt: Some(zeigt),
            laedt,
            bild: Zeichen::Modell(Quelle::Waffe(w.clone())),
        });
    }
    l.push(Bewaffnung { griff: Some(Griff::mit("3", "", String::new())), name: t("Hände"), zahl: String::new(), rest: None, stand: String::new(), zeigt: None, laedt: None, bild: Zeichen::Ohne });
    // ---- the hand grenades; the one he throws is what he has in his hand
    for (k, (w, n)) in WUERFE.iter().zip(sch.granaten).enumerate() {
        l.push(Bewaffnung {
            griff: Some(Griff::mit(ZIFFER.get(k + 3).copied().unwrap_or(""), "", String::new())),
            name: t(w.name),
            zahl: format!("{n}"),
            rest: None,
            stand: String::new(),
            zeigt: None,
            laedt: None,
            bild: Zeichen::Ohne,
        });
    }
    // ((military wave 3) the field glasses)
    l.push(Bewaffnung { griff: Some(Griff::mit("N", "LS_drücken", String::new())), name: t("Fernglas"), zahl: String::new(), rest: None, stand: String::new(), zeigt: None, laedt: None, bild: Zeichen::Ohne });
    // (which one he takes up is lit at once, while it still comes up)
    let an = if s.glas.gewollt { l.len() - 1 } else { sch.wurf.map(|w| w.0 + 3).or(sch.soll).map_or(usize::MAX, |k| l.iter().position(|b| b.griff.as_ref().is_some_and(|g| g.tasten == ZIFFER[k as usize % 9])).unwrap_or(usize::MAX)) };
    eck(h, &l, an, None);
    // ---- the weapon itself from the side
    if let (Some(Bewaffnung { bild: Zeichen::Modell(q), laedt: None, rest, zahl, .. }), Some(welt)) = (l.get(an), welt) {
        let m = h.m;
        let b = if m.klein { 300.0 } else { 336.0 };
        let voll = h.breit(zahl, Schrift::neu(52.0, HELL).fett()) + rest.as_ref().map_or(0.0, |r| 8.0 + h.breit(&format!("/ {r}"), Schrift::neu(20.0, LEISE)));
        let platz = (b - 22.0 - voll - 40.0).min(150.0);
        let (pw, ph) = (h.px(platz), h.px(58.0));
        if let Some((bild, ver)) = (platz > 60.0).then(|| bilder.seite(welt, q, pw, ph, warten)).flatten() {
            let (rx, my) = (h.px(m.w - m.rand() - 20.0), h.px(m.h - m.rand() - 48.0));
            h.ui.draw_image(&bild, ver, rx - bild.w, my - bild.h / 2, bild.w, bild.h);
        }
    }
}

/// at an arm: its joints, where they stand, which one the keys move
fn gelenke(h: &mut Hud, p: &Panzer) {
    let m = h.m;
    let arme = p.arme();
    let je = 36.0;
    let (b, hoch) = (if m.klein { 300.0 } else { 336.0 }, 50.0 + je * arme.len() as f64 + 8.0);
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    h.platte(x, y, b, hoch, OL, 0.8);
    h.rechteck(x + b - 5.0, y, 5.0, hoch, GELB);
    h.text(x + 22.0, y + 32.0, &t(if p.zivil.is_some() { crate::tasten::arbeit(p)[2] } else if p.bau.gabel.is_some() { "Gabel" } else { "Arm" }), Schrift::neu(19.0, HELL).fett());
    h.leiste(x + 14.0, y + 44.0, b - 32.0);
    for (n, k) in arme.into_iter().enumerate() {
        let (g, v) = (&p.bau.gelenke[k], p.gelenke[k]);
        let an = n == p.griff;
        let oben = y + 50.0 + je * n as f64;
        if an {
            h.rechteck(x + 12.0, oben, b - 28.0, je - 3.0, 0xE63E_4633);
        }
        let wert = if g.art == Bewegung::Schub { format!("{} m", komma(v, 1)) } else { format!("{}°", crate::jet_hud::rund(v.to_degrees(), 1.0)) };
        if let Some(z) = ZIFFER.get(n) {
            h.tasten_von(x + 20.0, oben + 21.0, z, 21.0, false);
        }
        let zf = Schrift::neu(18.0, HELL).fett().rechts();
        let zb = h.text(x + b - 24.0, oben + 21.0, &wert, zf);
        let name = if p.zivil.is_some() { t(crate::tasten::arbeitsgelenk(p, k)) } else { gelenkname(&g.name) };
        let nf = h.passend(&name, b - 56.0 - 34.0 - zb, Schrift { fett: an, ..Schrift::neu(17.0, if an { HELL } else { LEISE }) });
        h.stumm(x + 56.0, oben + 21.0, &name, nf);
        let feld = [h.px(x + 12.0), h.px(oben), h.px(b - 40.0 - zb), h.px(je - 3.0)];
        h.sage(feld, &format!("{}  {name}", n + 1));
        // (where between its two ends)
        let spanne = (g.bis - g.von).abs().max(1e-6);
        h.balken(x + 56.0, oben + 27.0, b - 80.0, 3.0, (v - g.von.min(g.bis)) / spanne, if an { GELB } else { LEISE });
    }
}

/// a transport in the air: its ramp, what is in its hold and what goes next -> it is one
fn laderaum(h: &mut Hud, bilder: &mut Bilder, welt: Option<&Welt>, s: &Spiel, p: &Panzer, warten: bool) -> bool {
    let rampe = crate::abwurf_hud::zeilen(s, p);
    let Some(rampe) = rampe.first() else { return false };
    let m = h.m;
    let lasten = crate::abwurf_hud::lasten(s, p);
    let zahl = lasten.len().min(crate::abwurf_hud::ZEILEN);
    let mehr = lasten.len() - zahl;
    let offen = p.heck_offen().is_some_and(|a| a >= 0.999);
    let b = if m.klein { 330.0 } else { 372.0 };
    let hoch = 56.0 + 41.0 * zahl.max(1) as f64 + if mehr > 0 { 26.0 } else { 0.0 } + if zahl > 0 { 44.0 } else { 0.0 };
    let (x, y) = (m.w - m.rand() - b, m.h - m.rand() - hoch);
    h.platte(x, y, b, hoch, OL, 0.8);
    h.rechteck(x + b - 5.0, y, 5.0, hoch, GELB);
    // ---- the ramp
    h.griffe(x + 22.0, y + 32.0, &[Griff::neu("V", "Y", "Rampe")], Schrift::neu(18.0, HELL).fett(), None);
    h.text(x + b - 22.0, y + 32.0, &rampe.1, Schrift::neu(17.0, if offen { GRUEN } else { GELB }).fett().rechts());
    h.leiste(x + 14.0, y + 46.0, b - 34.0);
    if zahl == 0 {
        h.text(x + 22.0, y + 78.0, &t("Laderaum leer"), Schrift::neu(18.0, LEISE));
        return true;
    }
    // ---- the loads, the next one lit
    for (i, l) in lasten.iter().take(zahl).enumerate() {
        let oben = y + 54.0 + 41.0 * i as f64;
        if i == 0 {
            h.rechteck(x + 12.0, oben, b - 28.0, 38.0, 0xE63E_4633);
        }
        let (pw, ph) = (h.px(80.0), h.px(30.0));
        if let Some((bild, ver)) = welt.and_then(|w| bilder.seite(w, &l.bild, pw, ph, warten)) {
            let (px, py) = (h.px(x + 60.0) - bild.w / 2, h.px(oben + 19.0) - bild.h / 2);
            h.ui.draw_image(&bild, ver, px, py, bild.w, bild.h);
        }
        let kg = format!("{:.0} kg", l.kg);
        let kb = h.text(x + b - 24.0, oben + 25.0, &kg, Schrift::neu(16.0, LEISE).rechts());
        let nf = h.passend(&l.name, b - 112.0 - 34.0 - kb, Schrift { fett: i == 0, ..Schrift::neu(18.0, if i == 0 { HELL } else { LEISE }) });
        h.stumm(x + 112.0, oben + 25.0, &l.name, nf);
        let feld = [h.px(x + 12.0), h.px(oben), h.px(b - 44.0 - kb), h.px(38.0)];
        h.sage(feld, &if i == 0 { fuell(&t("Als Nächstes: {}"), &[l.name.clone()]) } else { l.name.clone() });
    }
    let mut unten = y + 54.0 + 41.0 * zahl as f64;
    if mehr > 0 {
        h.text(x + 112.0, unten + 17.0, &fuell(&t("und {} weitere"), &[format!("{mehr}")]), Schrift::neu(16.0, LEISE));
        unten += 26.0;
    }
    h.leiste(x + 14.0, unten + 2.0, b - 34.0);
    let farbe = if offen { GELB } else { LEISE };
    let g = [Griff::neu("maus-l", "RB", if offen { "abwerfen" } else { "erst die Rampe öffnen" })];
    h.griffe(x + 22.0, unten + 31.0, &g, Schrift::neu(18.0, farbe).fett(), None);
    true
}

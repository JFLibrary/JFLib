// t_hud -- (Munster) game2 --test hud: the training area's display (ecken.rs and what it draws), without a window
//
//   mass        the corners never meet and nothing gets too small to read, in every window
//   tasten      every seat of every vehicle and every weapon on foot: a key is told once, each has a word, the sheet finds room
//   schaden     each part that is hurt has its row and its place on the vehicle from above; a whole vehicle has neither; where one sits
//   platz       every vehicle on every seat, whole, hurt with all messages at once, in the air, at its arm, and the sheet of keys; every weapon on
//               foot; in six windows, German and English: no plate lies on another, none reaches out of the window, no text out of its plate, no
//               text on another
//   ruhe        the first keys go after some seconds and are not told for ever; a message goes; a hit on the range takes its row along

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;

use game::View;
use game2_core::bauart::{Antrieb, Art, Teil};
use game2_core::beschuss::Ausgang;
use game2_core::gefecht::Treffermeldung;
use game2_core::munster::Gelaende;
use game2_core::panzer::{Ende, Platz, Untergang};
use game2_core::spiel::{Eingabe, Hinweis, Modus, Spiel, DT};
use physics::math::sincos;
use physics::Vec3;
use ui::{App, AppDesc, Runtime, Ui};

use crate::bild_handwaffe::Stand as Hand;
use crate::ecken::{self, Ecken, Umfeld};
use crate::hud::{Gemessen, Masz};
use crate::spielerkarte::Spielerkarte;
use crate::t_panzer::lauf;
use crate::tasten::blatt;
use crate::texte::t;
use crate::Ctx;

/// the windows (px) and the system's scale; the smallest is the game's own
const FENSTER: [(i32, i32); 6] = [(1280, 720), (1920, 1080), (1024, 768), (640, 400), (3840, 2160), (2560, 1080)];

pub fn run(c: &mut Ctx) {
    masz(c);
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        let s = crate::t_munster::spiel(&g)?;
        let mut b = Buehne::neu(s, &g)?;
        tasten(c, &mut b);
        schweben(c, &mut b);
        schaden(c, &mut b);
        ruhe(c, &mut b);
        alle_fenster(c, &mut b, platz);
        kran(c, &mut Buehne::neu(crate::t_munster::spiel(&g)?, &g)?)?;
        container(c, &mut Buehne::neu(crate::t_munster::spiel(&g)?, &g)?)?;
        tieflader(c, &g)?;
        abschleppen(c, &g)?;
        let mut b = Buehne::neu(crate::t_handwaffen::spiel(&g, "g95", "panzerfaust_3")?, &g)?;
        zu_fuss(c, &mut b, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
    ui::i18n::set_language_code("de");
}

fn masz(c: &mut Ctx) {
    for dp in [1.0, 1.5, 2.0] {
        for (w, h) in FENSTER {
            let (w, h) = ((f64::from(w) * dp) as i32, (f64::from(h) * dp) as i32);
            let m = Masz::neu(w, h, dp);
            let ecken = 2.0 * (m.rand() + if m.klein { 336.0 } else { 372.0 });
            c.check(m.w - ecken >= 300.0, || format!("{w} x {h}: zwischen den Ecken bleiben {:.0} Einheiten", m.w - ecken));
            c.check((m.w * m.s - f64::from(w)).abs() < 1.0 && (m.h * m.s - f64::from(h)).abs() < 1.0, || format!("{w} x {h}: {m:?}"));
        }
    }
    // (twice the window: everything twice as large)
    let (a, b) = (Masz::neu(1920, 1080, 1.0), Masz::neu(3840, 2160, 1.0));
    c.check((b.s / a.s - 2.0).abs() < 1e-9 && a.w == b.w && a.klein == b.klein, || format!("doppelt so großes Fenster: {a:?}, {b:?}"));
}

/// a window's display without a window: the game in it, what it measured
struct Buehne {
    da: Rc<RefCell<Innen>>,
    rt: Runtime,
    uhr: u32,
}

struct Innen {
    s: Spiel,
    ecken: Ecken,
    karte: Spielerkarte,
    fenster: (i32, i32),
    sicht: View,
    hand: Hand,
    meldung: Option<String>,
    pad: bool,
    tab: bool,
    /// how long the pictures took so far (us), how many they were
    kosten: (u64, u64),
}

struct Zeichner(Rc<RefCell<Innen>>);

impl App for Zeichner {
    fn frame(&mut self, ui: &mut Ui) {
        let mut da = self.0.borrow_mut();
        let Innen { s, ecken, karte, fenster, sicht, hand, meldung, pad, tab, .. } = &mut *da;
        let stand = s.panzer().map(|p| p.stand(&s.sim));
        let u = Umfeld { s, welt: None, karte, sicht, fov: 1.0, stand: stand.as_ref(), hand, meldung: meldung.clone(), pad: *pad, tab: *tab, warten: false };
        let t0 = plat::time_us();
        ecken.zeichnen(ui, fenster.0, fenster.1, u);
        da.kosten.0 += plat::time_us() - t0;
        da.kosten.1 += 1;
    }
}

const DESC: AppDesc = AppDesc { title: "hud", w: 320, h: 200, ..AppDesc::NONE };

impl Buehne {
    fn neu(s: Spiel, _g: &Arc<Gelaende>) -> Result<Buehne, String> {
        let eye = s.fokus() + Vec3::new(0.0, 6.0, 12.0);
        let sicht = View::look_at(eye, s.fokus(), Vec3::Y).ok_or("die Kamera")?;
        let mut ecken = Ecken::default();
        ecken.lager.misst = true;
        let da = Rc::new(RefCell::new(Innen { s, ecken, karte: Spielerkarte::default(), fenster: FENSTER[1], sicht, hand: Hand::default(), meldung: None, pad: false, tab: false, kosten: (0, 0) }));
        let rt = Runtime::new(&DESC, Zeichner(da.clone()), &style::STYLE).map_err(|e| format!("die Oberfläche: {e}"))?;
        Ok(Buehne { da, rt, uhr: 0 })
    }

    /// one picture -> its plates and texts
    fn bild(&mut self) -> Vec<Gemessen> {
        self.uhr += 16;
        self.rt.command(0, 0);
        self.rt.step(self.uhr, &[]);
        self.da.borrow().ecken.lager.gemessen.clone()
    }

    /// the player on a seat of the vehicle with that number, all told anew
    fn setzen(&mut self, nr: usize, platz: Platz) {
        let mut da = self.da.borrow_mut();
        da.s.modus = Modus::ImPanzer;
        if let Some(g) = da.s.gefecht.as_mut() {
            g.mein = nr;
            if let Some(p) = g.panzer.get_mut(nr) {
                p.platz = platz;
            }
        }
        da.ecken.neues_spiel();
        let ort = da.s.fokus();
        if let Some(v) = View::look_at(ort + Vec3::new(0.0, 6.0, 12.0), ort, Vec3::Y) {
            da.sicht = v;
        }
    }
}

/// every kind on the place once: its number there, its name
fn arten(s: &Spiel) -> Vec<(usize, Art)> {
    let mut v: Vec<(usize, Art)> = Vec::new();
    for (i, p) in s.gefecht.iter().flat_map(|g| g.panzer.iter().enumerate()) {
        if !v.iter().any(|x| x.1 == p.bau.art) {
            v.push((i, p.bau.art));
        }
    }
    v
}

fn tasten(c: &mut Ctx, b: &mut Buehne) {
    let arten = arten(&b.da.borrow().s);
    c.check(arten.len() >= 20, || format!("nur {} Arten auf dem Platz", arten.len()));
    for (nr, art) in arten {
        for platz in Platz::ALLE {
            for (arm, luft) in [(false, false), (true, false), (false, true)] {
                b.setzen(nr, platz);
                let mut da = b.da.borrow_mut();
                if !zustand(&mut da.s, arm, luft) {
                    continue;
                }
                blatt_pruefen(c, &da.s, &format!("{} {platz:?} {}", art.name(), if arm { "am Arm" } else if luft { "in der Luft" } else { "" }));
                zustand(&mut da.s, false, false);
            }
        }
    }
}

/// the player's vehicle at its arm or in the air -> it can be that
fn zustand(s: &mut Spiel, arm: bool, luft: bool) -> bool {
    let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)) else { return false };
    if arm && p.arme().is_empty() || luft && p.flug.is_none() {
        return false;
    }
    p.arbeitet = arm;
    if let Some(f) = p.flug.as_mut() {
        (f.luft, f.ueber) = (luft, if luft { 1234.0 } else { 0.0 });
        if let Some(j) = f.jet.as_mut() {
            j.boden = !luft;
        }
    }
    true
}

fn blatt_pruefen(c: &mut Ctx, s: &Spiel, wer: &str) {
    let b = blatt(s);
    c.check(!b.titel.is_empty() && !b.rolle.is_empty(), || format!("{wer}: das Blatt hat keinen Titel"));
    c.check((3..=26).contains(&b.alle.len()), || format!("{wer}: {} Zeilen im Blatt", b.alle.len()));
    for (i, g) in b.alle.iter().enumerate() {
        c.check(!g.wort.is_empty(), || format!("{wer}: {:?} ohne Wort", g.tasten));
        // (the mouse's wheel and the mouse itself may stand for more: what it does while aiming is told on its own)
        for (z, n) in [(g.tasten, "Taste"), (g.pad, "Knopf")] {
            let frei = z.is_empty() || z == "maus" || z == "RS";
            c.check(frei || !b.alle[..i].iter().any(|x| if n == "Taste" { x.tasten == z } else { x.pad == z }), || format!("{wer}: {n} {z:?} steht zweimal im Blatt, zuletzt bei {:?}", g.wort));
        }
    }
    for g in &b.kurz {
        c.check(b.alle.iter().any(|x| x.tasten == g.tasten), || format!("{wer}: {:?} steht unten, aber nicht im Blatt", g.wort));
    }
}

fn schaden(c: &mut Ctx, b: &mut Buehne) {
    let da = arten(&b.da.borrow().s);
    for (nr, art) in da {
        b.setzen(nr, Platz::Fahrer);
        let mut da = b.da.borrow_mut();
        let Some(p) = da.s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(nr)) else { continue };
        let n = art.name();
        c.check(ecken::schaden(p).is_empty() && ecken::zonen(p).is_empty(), || format!("{n}: heil, aber {} Zeilen und {} Stellen", ecken::schaden(p).len(), ecken::zonen(p).len()));
        // ---- each part on its own: hurt, then gone
        for k in 0..p.schaden.teile.len() {
            for (wert, aus) in [(0.5, false), (0.0, true)] {
                p.schaden.teile[k] = wert;
                let (z, o) = (ecken::schaden(p), ecken::zonen(p));
                let name = t(p.bau.module[k].teil.name());
                c.check(z.len() == 1 && z[0].marke == Some(aus) && z[0].text.contains(&name), || format!("{n}: {name} bei {wert}: {:?}", z.iter().map(|z| z.text.clone()).collect::<Vec<_>>()));
                c.check(o.len() == 1 && o[0].aus == aus, || format!("{n}: {name} bei {wert}: {} Stellen", o.len()));
                // (on the vehicle, not beside it)
                // (an aircraft's wings and its tail reach far beyond the box it stands with)
                let (m, h) = (p.bau.mitte, if p.flug.is_some() { Vec3::new(1.8, 0.0, 2.2) * p.bau.halb.z + Vec3::new(4.5, 0.0, 4.5) } else { p.bau.halb });
                let drin = o.iter().filter(|o| !o.am_turm).all(|o| o.bis[0] > m.x - h.x - 0.6 && o.von[0] < m.x + h.x + 0.6 && o.bis[1] > m.z - h.z - 0.6 && o.von[1] < m.z + h.z + 0.6);
                c.check(drin, || format!("{n}: {name} liegt neben dem Fahrzeug: {:?} bis {:?}", o[0].von, o[0].bis));
                p.schaden.teile[k] = 1.0;
            }
        }
        // ---- a track, the tyres
        if p.bau.antrieb == Antrieb::Kette {
            p.schaden.kette[0] = 1.0;
            let (z, o) = (ecken::schaden(p), ecken::zonen(p));
            c.check(z.len() == 1 && z[0].text.contains(&t("Linke Kette")), || format!("{n}: linke Kette: {:?}", z.first().map(|z| z.text.clone())));
            // (x counts to the left)
            c.check(o.len() == 1 && o[0].von[0] > 0.0, || format!("{n}: die linke Kette liegt rechts: {:?}", o.first().map(|o| o.von)));
            p.schaden.kette[0] = 0.0;
        } else if p.bau.antrieb == Antrieb::Rad {
            p.schaden.reifen = 0b11;
            let (z, o) = (ecken::schaden(p), ecken::zonen(p));
            c.check(z.len() == 1 && z[0].text.starts_with('2') && o.len() == 2, || format!("{n}: zwei platte Reifen: {:?}, {} Stellen", z.first().map(|z| z.text.clone()), o.len()));
            p.schaden.reifen = 0;
        }
        // ---- where one sits: on the vehicle
        for platz in Platz::ALLE {
            if let Some(([x, z], turm)) = ecken::sitzplatz(p, platz) {
                let (m, h) = (p.bau.mitte, p.bau.halb);
                let (x, z) = if turm { (x + p.bau.turm_x, z + p.bau.turm_z) } else { (x, z) };
                c.check((x - m.x).abs() < h.x + 0.5 && (z - m.z).abs() < h.z + 0.5, || format!("{n}: {platz:?} sitzt bei ({x:.1}, {z:.1}) neben dem Fahrzeug"));
            }
        }
    }
}

/// what is told of a picture: `fehler` of its plates and texts
fn ordnung(l: &[Gemessen], m: &Masz) -> Vec<String> {
    let mut fehler = Vec::new();
    let schneidet = |a: &[f64; 4], b: &[f64; 4], luft: f64| a[0] + a[2] > b[0] + luft && b[0] + b[2] > a[0] + luft && a[1] + a[3] > b[1] + luft && b[1] + b[3] > a[1] + luft;
    let drin = |t: &[f64; 4], p: &[f64; 4]| {
        let (x, y) = (t[0] + 0.5 * t[2], t[1] + 0.5 * t[3]);
        x > p[0] && x < p[0] + p[2] && y > p[1] && y < p[1] + p[3]
    };
    let mut platten: Vec<([f64; 4], Vec<([f64; 4], &str)>)> = Vec::new();
    for g in l {
        match g {
            Gemessen::Platte(p) => {
                if p[0] < -0.5 || p[1] < -0.5 || p[0] + p[2] > m.w + 0.5 || p[1] + p[3] > m.h + 0.5 {
                    fehler.push(format!("eine Platte reicht aus dem Fenster: {p:.0?}"));
                }
                for (q, texte) in &platten {
                    if schneidet(p, q, 1.0) {
                        fehler.push(format!("eine Platte {p:.0?} liegt auf der mit {:?} {q:.0?}", texte.first().map_or("", |t| t.1)));
                    }
                }
                platten.push((*p, Vec::new()));
            }
            Gemessen::Gekuerzt(s) => fehler.push(format!("{s:?} findet keinen Platz")),
            Gemessen::Schrift(r, s) => {
                let Some((p, texte)) = platten.iter_mut().rev().find(|(p, _)| drin(r, p)) else { continue };
                if r[0] < p[0] - 0.5 || r[0] + r[2] > p[0] + p[2] + 0.5 {
                    fehler.push(format!("{s:?} reicht aus seiner Platte: {r:.0?} in {p:.0?}"));
                }
                if let Some((q, z)) = texte.iter().find(|(q, _)| schneidet(r, q, 1.0)) {
                    fehler.push(format!("{s:?} steht auf {z:?}: {r:.0?}, {q:.0?}"));
                }
                texte.push((*r, s));
            }
        }
    }
    fehler
}

/// a picture in order
fn ordentlich(c: &mut Ctx, b: &mut Buehne, wer: &str, mindestens: usize) {
    b.da.borrow_mut().ecken.neues_spiel();
    let l = b.bild();
    let f = b.da.borrow().fenster;
    let wo = || format!("{wer}, {} x {}, {}", f.0, f.1, ui::i18n::language_code());
    let platten = l.iter().filter(|g| matches!(g, Gemessen::Platte(_))).count();
    c.check(platten >= mindestens, || format!("{}: nur {platten} Platten", wo()));
    let e = ordnung(&l, &Masz::neu(f.0, f.1, 1.0));
    c.check(e.is_empty(), || format!("{}: {}", wo(), e.join("; ")));
}

/// a plane that can hangs on its nozzle, over the ground or on it (`false`: it flies as ever) -> whether it can
fn schwebt(s: &mut Spiel, an: bool, boden: bool) -> bool {
    let Some(j) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)).and_then(|p| p.flug.as_mut()).and_then(|f| f.jet.as_mut()).filter(|j| j.w.schwebt) else { return false };
    (j.schweben, j.senkrecht, j.boden) = (an, if an { 1.0 } else { 0.0 }, boden);
    true
}

/// what a plane that hangs on its nozzle is told, and one that never does is not; how many engines are out
fn schweben(c: &mut Ctx, b: &mut Buehne) {
    let mut mal = 0;
    let da = arten(&b.da.borrow().s);
    for (nr, art) in da {
        b.setzen(nr, Platz::Fahrer);
        let mut da = b.da.borrow_mut();
        let n = art.name();
        if !zustand(&mut da.s, false, true) || da.s.panzer().is_none_or(|p| p.jet().is_none()) {
            continue;
        }
        let v = |s: &Spiel| blatt(s).alle.iter().find(|g| g.tasten == "V").map(|g| g.wort.clone());
        // ---- its engines
        let langsam = |s: &mut Spiel, wie: bool| {
            let Some(j) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)).and_then(|p| p.flug.as_mut()).and_then(|f| f.jet.as_mut()) else { return };
            (j.grenze, j.tempo, j.steigt, j.bis_boden) = (wie, if wie { 1.0 } else { 150.0 }, 0.0, 1234.0);
        };
        let warnt = |s: &Spiel| s.panzer().and_then(|p| crate::jet_hud::warnung(s, p)).map_or(String::new(), |w| w.text);
        langsam(&mut da.s, false);
        c.check(warnt(&da.s).is_empty(), || format!("{n}: warnt im ruhigen Flug: {}", warnt(&da.s)));
        let mein = da.s.gefecht.as_ref().map_or(0, |g| g.mein);
        if let Some(p) = da.s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(mein)) {
            let motoren: Vec<usize> = (0..p.bau.module.len()).filter(|&k| p.bau.module[k].teil == Teil::Motor).collect();
            let soll = [t("Triebwerk aus! Gleiten und landen, oder zweimal E."), t("Beide Triebwerke aus! Gleiten und landen, oder zweimal E."), t("Alle Triebwerke aus! Gleiten und landen.")];
            let soll = &soll[if p.jet().is_some_and(|j| j.kabine.is_some()) { 2 } else { motoren.len().clamp(1, 2) - 1 }];
            for k in &motoren {
                p.schaden.teile[*k] = 0.0;
            }
            let ist = warnt(&da.s);
            c.check(ist == *soll, || format!("{n} mit {} Triebwerken, alle aus: {ist}", motoren.len()));
            if let Some(p) = da.s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(mein)) {
                for k in &motoren {
                    p.schaden.teile[*k] = 1.0;
                }
            }
        }
        // ---- too slow: when it flies, not when it hangs there
        langsam(&mut da.s, true);
        c.check(warnt(&da.s) == t("Zu langsam! Schub geben, Nase senken."), || format!("{n}: fällt gleich, gesagt wird {:?}", warnt(&da.s)));
        let kann = schwebt(&mut da.s, false, false);
        c.check((v(&da.s).as_ref() == Some(&t("schweben"))) == kann, || format!("{n}: V tut im Flug {:?}, schweben kann es {kann}", v(&da.s)));
        if kann {
            mal += 1;
            for boden in [false, true] {
                schwebt(&mut da.s, true, boden);
                blatt_pruefen(c, &da.s, &format!("{n}, schwebt, am Boden {boden}"));
                c.check(warnt(&da.s).is_empty(), || format!("{n}: warnt beim Schweben: {}", warnt(&da.s)));
                c.check(v(&da.s) == Some(t("weiterfliegen")), || format!("{n}: V tut beim Schweben {:?}", v(&da.s)));
                let rat = da.s.panzer().and_then(crate::jet_hud::boden).unwrap_or_default();
                c.check(rat.iter().any(|g| g.tasten == "V"), || format!("{n}: unten steht nicht, wie es weiterfliegt ({} Griffe)", rat.len()));
            }
            schwebt(&mut da.s, false, false);
        }
        langsam(&mut da.s, false);
        zustand(&mut da.s, false, false);
    }
    c.check(mal > 0, || String::from("kein Flugzeug, das schwebt"));
}

/// in every window, German and English (one after another: what is painted for one serves all its pictures)
fn alle_fenster(c: &mut Ctx, b: &mut Buehne, mut was: impl FnMut(&mut Ctx, &mut Buehne)) {
    for sprache in ["de", "en"] {
        ui::i18n::set_language_code(sprache);
        for f in FENSTER {
            b.da.borrow_mut().fenster = f;
            was(c, b);
        }
    }
    ui::i18n::set_language_code("de");
}

/// a vehicle that swims in the river, not ready, leaking and half full (`false`: on land again) -> whether it can
fn im_wasser(s: &mut Spiel, an: bool) -> bool {
    let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)).filter(|p| p.bau.schwimmer()) else { return false };
    let nass = game2_core::wasser::Nass { teil: 1.0, verdraengt: p.bau.w.masse, spiegel: 0.0, mitte: Vec3::ZERO, fahrt: Vec3::ZERO };
    (p.wasser.nass, p.wasser.tiefe) = if an { (Some(nass), p.bau.wasser.watet + 1.0) } else { (None, 0.0) };
    p.wasser.rumpf.voll = if an { 0.48 } else { 0.0 };
    p.schwimmen.loecher = (0..if an { 12 } else { 0 }).map(|_| game2_core::schwimmen::Loch { ort: Vec3::ZERO, weit: 0.01 }).collect();
    true
}

const LANG: &str = "Zum Anhängen rückwärts näher heran: Der Haken des Lkw muss an die Zugöse des Geschützes.";

fn platz(c: &mut Ctx, b: &mut Buehne) {
    let da = arten(&b.da.borrow().s);
    for (nr, art) in da {
        for platz in Platz::ALLE {
            // (a seat it does not have)
            b.setzen(nr, platz);
            if crate::tasten::plaetze(b.da.borrow().s.panzer().unwrap_or_else(|| unreachable!())).get(platz.nr()).is_none_or(|n| n.is_empty()) {
                continue;
            }
            let n = format!("{} {platz:?}", art.name());
            ordentlich(c, b, &format!("{n}, heil"), 4);
            b.da.borrow_mut().tab = true;
            ordentlich(c, b, &format!("{n}, Tasten"), 1);
            b.da.borrow_mut().tab = false;
            for (arm, luft, was) in [(true, false, "am Arm"), (false, true, "in der Luft")] {
                let geht = zustand(&mut b.da.borrow_mut().s, arm, luft);
                if geht {
                    ordentlich(c, b, &format!("{n}, {was}"), 4);
                }
                zustand(&mut b.da.borrow_mut().s, false, false);
            }
            let kann = schwebt(&mut b.da.borrow_mut().s, true, false);
            if kann {
                ordentlich(c, b, &format!("{n}, schwebt"), 4);
                b.da.borrow_mut().tab = true;
                ordentlich(c, b, &format!("{n}, schwebt, Tasten"), 1);
                b.da.borrow_mut().tab = false;
                schwebt(&mut b.da.borrow_mut().s, false, true);
            }
            let kann = im_wasser(&mut b.da.borrow_mut().s, true);
            if kann {
                ordentlich(c, b, &format!("{n}, im Wasser"), 4);
                b.da.borrow_mut().tab = true;
                ordentlich(c, b, &format!("{n}, im Wasser, Tasten"), 1);
                b.da.borrow_mut().tab = false;
                im_wasser(&mut b.da.borrow_mut().s, false);
            }
            // ---- everything at once: hurt all over, on fire, hit, a fight, a long message; then lost
            let Some(vorher) = b.da.borrow().s.panzer().map(|p| p.schaden.clone()) else { continue };
            b.da.borrow_mut().meldung = Some(String::from(LANG));
            for (zustand, was, mindestens) in [(3, "getroffen", 4), (4, "verloren", 3)] {
                stellen(&mut b.da.borrow_mut().s, zustand);
                ordentlich(c, b, &format!("{n}, {was}"), mindestens);
            }
            let mut da = b.da.borrow_mut();
            da.meldung = None;
            if let Some(g) = da.s.gefecht.as_mut() {
                (g.an, g.meldung, g.panzer[nr].schaden) = (false, None, vorher);
            }
        }
    }
}

/// (kran_hud.rs) a crane at work, on each of its seats and in every window: on its pads, its hook over a load, the load on it
fn kran(c: &mut Ctx, b: &mut Buehne) -> Result<(), String> {
    let nr = arten(&b.da.borrow().s).into_iter().find(|x| x.1 == Art::Kranwagen).ok_or("kein Kranwagen")?.0;
    let sagt = |l: &[Gemessen], s: &str| l.iter().any(|g| matches!(g, Gemessen::Schrift(_, x) if x.contains(s)));
    b.setzen(nr, Platz::Richtschuetze);
    let l = b.bild();
    c.check(sagt(&l, "nicht abgestützt") && sagt(&l, "Stützen ausfahren"), || String::from("Kran auf seinen Rädern: es fehlt, dass er auf die Stützen muss"));
    let (last, schwer) = {
        let mut da = b.da.borrow_mut();
        crate::t_kran::aufbauen(&mut da.s);
        let n = crate::t_kran::uebungslast(&da.s).ok_or("keine Last am Kran")?;
        let sorte = da.s.gefecht.as_ref().map_or(0, |g| g.ladung.stuecke[n].sorte);
        (crate::t_ladung::wo(&da.s, n).pos, format!("{} t", crate::hud::komma(game2_core::ladung::SORTEN[sorte].masse / 1000.0, 2)))
    };
    for (haengt, was) in [(false, "auf den Stützen"), (true, "mit Last")] {
        if haengt {
            crate::t_kran::aufnehmen(&mut b.da.borrow_mut().s, last, 62.0, 2.0)?;
        }
        alle_fenster(c, b, |c, b| {
            for platz in [Platz::Fahrer, Platz::Richtschuetze, Platz::Kommandant] {
                if let Some(p) = b.da.borrow_mut().s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(nr)) {
                    p.platz = platz;
                }
                ordentlich(c, b, &format!("Kranwagen {platz:?}, {was}"), 5);
                b.da.borrow_mut().tab = true;
                ordentlich(c, b, &format!("Kranwagen {platz:?}, {was}, Tasten"), 1);
                b.da.borrow_mut().tab = false;
                blatt_pruefen(c, &b.da.borrow().s, &format!("Kranwagen {platz:?}, {was}"));
            }
        });
    }
    b.da.borrow_mut().fenster = FENSTER[1];
    let l = b.bild();
    let fehlt: Vec<&str> = [schwer.as_str(), "Last über Grund", "%", "Ausladung"].into_iter().filter(|w| !sagt(&l, w)).collect();
    c.check(fehlt.is_empty(), || format!("am Kran mit Last fehlt in der Anzeige: {fehlt:?}"));
    Ok(())
}

/// (container_hud.rs) the hook lorry and the container lifter in every window: nothing there, one before them, at work, loaded, by hand
fn container(c: &mut Ctx, b: &mut Buehne) -> Result<(), String> {
    use crate::t_container::V;
    let sagt = |l: &[Gemessen], s: &str| l.iter().any(|g| matches!(g, Gemessen::Schrift(_, x) if x.contains(s)));
    let da = arten(&b.da.borrow().s);
    let lkw = da.iter().find(|x| x.1 == Art::ContainerLkw).ok_or("kein Container-LKW")?.0;
    let heber = da.iter().find(|x| x.1 == Art::Containerheber).ok_or("kein Containerheber")?.0;
    let ruhe = crate::t_jet::NICHTS;
    let mut sehen = |c: &mut Ctx, was: &str, tun: &mut dyn FnMut(&mut Spiel), muss: &[&str]| {
        tun(&mut b.da.borrow_mut().s);
        b.da.borrow_mut().ecken.neues_spiel();
        let l = b.bild();
        for m in muss {
            c.check(sagt(&l, m), || format!("{was}: „{m}“ fehlt: {}", l.iter().filter_map(|g| if let Gemessen::Schrift(_, x) = g { Some(x.as_str()) } else { None }).collect::<Vec<_>>().join(" | ")));
        }
        alle_fenster(c, b, |c, b| {
            ordentlich(c, b, was, 4);
            b.da.borrow_mut().tab = true;
            ordentlich(c, b, &format!("{was}, Tasten"), 1);
            b.da.borrow_mut().tab = false;
        });
        b.da.borrow_mut().fenster = FENSTER[1];
        blatt_pruefen(c, &b.da.borrow().s, was);
    };
    let hinein = |s: &mut Spiel, k: usize| {
        s.panzer_aussteigen();
        s.benutzen(&format!("panzer:{k}"));
        lauf(s, 30, &ruhe);
    };
    sehen(c, "Container-LKW vor einem Container", &mut |s| hinein(s, lkw), &["Container", "2,4 t", "Abstand", "Seite", "Winkel", "Der Haken passt.", "aufnehmen"]);
    let greift = |s: &Spiel| matches!(s.gefecht.as_ref().and_then(|g| g.hakenstand(&s.sim)), Some(game2_core::hakenlader::Hakenstand::Geht { was: "Der Haken greift", .. }));
    sehen(c, "Container-LKW nimmt auf", &mut |s| { s.tick(&V); while !greift(s) && s.takt % 6000 != 0 { s.tick(&ruhe) } }, &["Der Haken greift", "anhalten", "wieder absetzen"]);
    sehen(c, "Container-LKW angehalten", &mut |s| { s.tick(&V); lauf(s, 60, &ruhe) }, &["angehalten", "weiter"]);
    sehen(c, "Container-LKW beladen", &mut |s| { s.tick(&V); lauf(s, 60 * 40, &ruhe) }, &["Hier kann er stehen.", "absetzen"]);
    sehen(c, "Containerheber weit vor einem Container", &mut |s| hinein(s, heber), &["Container, Kisten", "noch ", "Näher heran."]);
    sehen(c, "Containerheber leer", &mut |s| { crate::t_anhaenger::hinsetzen(s, heber, Vec3::new(160.0, 12.1, 820.0), 0.0); lauf(s, 60, &ruhe) }, &["Greifrahmen", "leer", "hebt bis 24,0 t"]);
    sehen(c, "Containerheber vor einem Container", &mut |s| { let _ = crate::t_containerplatz::stellen(s, 4); }, &["Container, Kisten", "7,8 t", "Der Rahmen passt.", "aufnehmen"]);
    sehen(c, "Containerheber hebt", &mut |s| { s.tick(&V); lauf(s, 60 * 6, &ruhe) }, &["anhalten"]);
    sehen(c, "Containerheber trägt", &mut |s| lauf(s, 60 * 60, &ruhe), &["Hier kann er stehen.", "absetzen", "von Hand"]);
    sehen(c, "Containerheber von Hand", &mut |s| { s.tick(&crate::t_container::B); lauf(s, 20, &ruhe) }, &["Hebel", "wieder fahren"]);
    Ok(())
}

/// (slt_hud.rs) the heavy transporter in every window: what is on it with its weight, the ramps, before them how far and to which side, why not;
/// tied down or not; on foot the keys beside it and at a wreck
fn tieflader(c: &mut Ctx, gel: &Arc<Gelaende>) -> Result<(), String> {
    use crate::t_tieflader as slt;
    let sagt = |l: &[Gemessen], s: &str| l.iter().any(|g| matches!(g, Gemessen::Schrift(_, x) if x.contains(s)));
    let mut b = Buehne::neu(slt::heide(gel, [-20.0, 240.0], [-60.0, 130.0], &[(Art::Leopard, 8.0, 0.0), (Art::Feldhaubitze, 60.0, 0.0)])?, gel)?;
    // (something done in the game, then what the picture has to say, what not)
    let mut sehen = |c: &mut Ctx, was: &str, tun: &mut dyn FnMut(&mut Spiel) -> Result<(), String>, muss: &[&str], nicht: &[&str]| -> Result<(), String> {
        tun(&mut b.da.borrow_mut().s)?;
        let foot = b.da.borrow().s.modus == Modus::ZuFuss;
        b.da.borrow_mut().ecken.neues_spiel();
        let l = b.bild();
        let texte = || l.iter().filter_map(|g| if let Gemessen::Schrift(_, x) = g { Some(x.as_str()) } else { None }).collect::<Vec<_>>().join(" | ");
        for m in muss {
            c.check(sagt(&l, m), || format!("{was}: „{m}“ fehlt: {}", texte()));
        }
        for m in nicht {
            c.check(!sagt(&l, m), || format!("{was}: „{m}“ steht da: {}", texte()));
        }
        alle_fenster(c, &mut b, |c, b| {
            ordentlich(c, b, was, if foot { 2 } else { 4 });
            b.da.borrow_mut().tab = true;
            ordentlich(c, b, &format!("{was}, Tasten"), 1);
            b.da.borrow_mut().tab = false;
        });
        b.da.borrow_mut().fenster = FENSTER[1];
        blatt_pruefen(c, &b.da.borrow().s, was);
        Ok(())
    };
    let hinein = |s: &mut Spiel, k: usize| {
        s.benutzen(&format!("panzer:{k}"));
        lauf(s, 20, &slt::ruhe());
    };
    sehen(c, "SLT leer", &mut |s| { s.tick(&Eingabe { nebel: true, ..slt::ruhe() }); Ok(()) }, &["nichts geladen", "0,0 von 70 t", "Rundumleuchten an", "Zug: ", "oben"], &["-0,0", "klappen", "verzurrt", "Bordwände"])?;
    sehen(c, "SLT, Rampen unten", &mut |s| { slt::klappen(s, true); Ok(()) }, &["Rampen hoch", "unten"], &["Rampen herunter"])?;
    // ---- a Leopard before the ramps, on the deck, tied down
    sehen(c, "Leopard vor den Rampen", &mut |s| { hinein(s, slt::LAST); Ok(()) }, &["noch "], &["zu schwer", "verzurren"])?;
    sehen(c, "Leopard oben, lose", &mut |s| slt::hinauf(s, slt::LAST).map(|_| ()), &["verzurren"], &["losmachen", "noch "])?;
    sehen(c, "SLT, Leopard lose", &mut |s| { hinein(s, slt::ZUG); slt::klappen(s, false); Ok(()) }, &["nicht verzurrt", "lose", "Leopard 2"], &["Rampen hoch"])?;
    sehen(c, "SLT, Leopard verzurrt", &mut |s| { slt::taste_b(s); lauf(s, 10, &slt::ruhe()); Ok(()) }, &["von 70 t", "verzurrt", "Leopard 2"], &["nicht verzurrt", "lose"])?;
    sehen(c, "Tieflader mit Leopard", &mut |s| { hinein(s, slt::TIEF); Ok(()) }, &["aufgesattelt", "geladen: "], &["Bordwände", "Zum Anhängen"])?;
    // ---- on foot beside it; the rope at a wreck
    sehen(c, "zu Fuß am Tieflader", &mut |s| { let o = slt::lage(s, slt::TIEF).transform_point(Vec3::new(2.8, 0.1, 0.0)); slt::zu_fuss(s, o); Ok(()) }, &["Rampen herunter", "losmachen"], &["Bordwände"])?;
    // ---- the pad's stick does what the hint says, all along the trailer and behind its ramps; away from it it takes the field glasses
    let mut da = b.da.borrow_mut();
    let bett = da.s.gefecht.as_ref().and_then(|g| g.panzer[slt::TIEF].bau.tiefbett.as_ref()).map(|b| (b.hals[1], b.bis, b.lang)).ok_or("der Tieflader hat kein Bett")?;
    for (x, z, dort) in [(2.8, bett.0 + 0.3, true), (3.5, 0.0, true), (0.0, bett.1 + bett.2, true), (0.0, bett.1 + bett.2 + 12.0, false)] {
        let o = slt::lage(&da.s, slt::TIEF).transform_point(Vec3::new(x, 0.1, z));
        slt::hinstellen(&mut da.s, o);
        lauf(&mut da.s, 10, &slt::ruhe());
        let sagt = crate::slt_hud::hinweis(&da.s).is_some_and(|v| v.iter().any(|g| g.tasten == "T" && g.pad == "LS_drücken"));
        let glas = crate::app::pad_glas(&da.s);
        c.check(sagt == dort && glas != dort, || format!("zu Fuß bei x {x:.1}, z {z:.1} am Tieflader: der Hinweis nennt den Stick {sagt}, der Stick nimmt das Fernglas {glas}"));
    }
    Ok(())
}

/// the recovery lorry's display (abschlepp_hud.rs): the arm folded up, on its way, the way to the axle, why it does not go, the load, the winch
fn abschleppen(c: &mut Ctx, gel: &Arc<Gelaende>) -> Result<(), String> {
    use crate::t_abschleppen as berge;
    use crate::t_tieflader::{bremse, mit, ruhe, taste_t, taste_v};
    let sagt = |l: &[Gemessen], s: &str| l.iter().any(|g| matches!(g, Gemessen::Schrift(_, x) if x.contains(s)));
    let neu = |art: Art, wo: [f64; 3]| -> Result<Buehne, String> { Buehne::neu(berge::heide(gel, [-20.0, 240.0], [-60.0, 130.0], art, wo)?, gel) };
    let sehen = |c: &mut Ctx, b: &mut Buehne, was: &str, tun: &mut dyn FnMut(&mut Spiel) -> Result<(), String>, muss: &[&str], nicht: &[&str]| -> Result<(), String> {
        tun(&mut b.da.borrow_mut().s)?;
        b.da.borrow_mut().ecken.neues_spiel();
        let l = b.bild();
        let texte = || l.iter().filter_map(|g| if let Gemessen::Schrift(_, x) = g { Some(x.as_str()) } else { None }).collect::<Vec<_>>().join(" | ");
        for m in muss {
            c.check(sagt(&l, m), || format!("{was}: „{m}“ fehlt: {}", texte()));
        }
        for m in nicht {
            c.check(!sagt(&l, m), || format!("{was}: „{m}“ steht da: {}", texte()));
        }
        alle_fenster(c, b, |c, b| {
            ordentlich(c, b, was, 4);
            b.da.borrow_mut().tab = true;
            ordentlich(c, b, &format!("{was}, Tasten"), 1);
            b.da.borrow_mut().tab = false;
        });
        b.da.borrow_mut().fenster = FENSTER[1];
        blatt_pruefen(c, &b.da.borrow().s, was);
        Ok(())
    };
    // ---- a lorry of four axles behind it
    let mut b = neu(Art::SltMammut, [6.0, 0.30, 0.0])?;
    sehen(c, &mut b, "Bison, dahinter ein LKW", &mut |s| { s.tick(&Eingabe { nebel: true, ..ruhe() }); Ok(()) }, &["eingeklappt", "Hubarm ausklappen", "Rundumleuchten an"], &["Abstand", "von 16 t", "zurück"])?;
    sehen(c, &mut b, "Hubarm klappt aus", &mut |s| { taste_t(s); lauf(s, 60, &ruhe()); Ok(()) }, &["klappt aus"], &["eingeklappt"])?;
    sehen(c, &mut b, "Hubarm unten", &mut |s| berge::warten(s, 30.0, &ruhe(), berge::liegt).map(|_| ()).ok_or_else(|| String::from("er liegt nicht")), &["Abstand", "m zurück", "cm nach", "Winkel"], &["anheben", "schräg", "Zu schwer"])?;
    sehen(c, &mut b, "Hubarm vor der Achse", &mut |s| berge::heran(s).map(|_| ()), &["anheben", "passt"], &["noch ", "schräg"])?;
    sehen(c, &mut b, "Hubarm trägt", &mut |s| berge::anheben(s).map(|_| ()), &["gesichert", "höchstens 16 t", "SLT Mammut", "Räder über dem Boden", "schleppt: "], &["Abstand", "eingeklappt"])?;
    sehen(c, &mut b, "Hubarm trägt, im Stand", &mut |s| { lauf(s, 60, &bremse()); Ok(()) }, &["absetzen"], &["anheben"])?;
    // ---- one on tracks; one that is too heavy: the reason with its figures
    let mut b = neu(Art::Leopard, [5.0, 0.0, 0.0])?;
    sehen(c, &mut b, "dahinter ein Leopard", &mut |s| berge::ausklappen(s).map(|_| ()), &["Dieses hat Ketten.", "nicht zu heben"], &["anheben", "zurück", "Abstand"])?;
    // ---- its winch
    let mut b = neu(Art::LkwHx, [12.0, 0.4, 0.1])?;
    sehen(c, &mut b, "Winde eingehängt", &mut |s| { mit(s, |g, sim| g.beenden(sim, berge::LAST, Ende::Ausgebrannt, false)); lauf(s, 60 * 40, &ruhe()); taste_v(s); lauf(s, 10, &ruhe()); Ok(()) }, &["Winde", "hält", "Seil", "höchstens 240 kN", "Seil aushängen"], &["Hubarm ausklappen", "Abstand"])?;
    sehen(c, &mut b, "Winde zieht", &mut |s| { taste_v(s); lauf(s, 60, &ruhe()); Ok(()) }, &["zieht", "Winde anhalten"], &["hält"])
}

/// the player's vehicle as the display has to show it (`cmd 33 K` in a script too): 0 whole, 1 some of it hurt, 2 just hit from the right and
/// on fire, 3 everything out, 4 lost
pub fn stellen(s: &mut Spiel, k: usize) {
    let (sn, cs) = sincos(s.kamera.yaw);
    let (takt, rechts) = (s.takt, Vec3::new(cs, 0.0, -sn));
    let Some(g) = s.gefecht.as_mut() else { return };
    let mein = g.mein;
    let Some(p) = g.panzer.get_mut(mein) else { return };
    let n = p.schaden.teile.len();
    p.schaden.teile.iter_mut().for_each(|v| *v = if k >= 3 { 0.0 } else { 1.0 });
    (p.schaden.struktur, p.schaden.kette, p.schaden.reifen, p.schaden.brennt, p.schaden.abgeblasen, p.schaden.ende) = (1.0, [0.0; 2], 0, 0.0, false, None);
    let kette = p.bau.antrieb == Antrieb::Kette;
    match k {
        1 | 2 => {
            p.schaden.struktur = 0.62;
            for (i, wert) in [(0, 0.0), (n / 2, 0.4)] {
                if let Some(v) = p.schaden.teile.get_mut(i) {
                    *v = wert;
                }
            }
            if kette {
                p.schaden.kette[0] = 1.0;
            }
            p.schaden.brennt = if k == 2 { 0.5 } else { 0.0 };
        }
        3 => (p.schaden.struktur, p.schaden.kette, p.schaden.reifen, p.schaden.brennt, p.schaden.abgeblasen) = (0.31, if kette { [1.0; 2] } else { [0.0; 2] }, if kette { 0 } else { 0x0F }, 5.0, true),
        4 => p.schaden.ende = Some(Untergang { ende: Ende::Ausgebrannt, seit: 9.0, knall: false, wrack: true, turm_ab: None, stuerzt: false }),
        _ => {}
    }
    let (art, teile) = (p.bau.art, p.bau.module.iter().map(|m| m.teil).take(3).collect());
    g.an |= k >= 2;
    g.meldung = (k == 2 || k == 3).then(|| Treffermeldung { takt, auf_mich: true, zu_fuss: false, art, ausgang: Ausgang::Durchschlagen, platte: String::new(), wirksam: 100.0, winkel: 10.0, teile, kette, ende: None, her: rechts });
}

fn zu_fuss(c: &mut Ctx, b: &mut Buehne, g: &Arc<Gelaende>) -> Result<(), String> {
    let namen: Vec<String> = crate::militaer::waffen().iter().map(|w| String::from(w.id)).collect();
    let mut spiele: Vec<(String, Spiel)> = Vec::new();
    for (k, w) in namen.iter().enumerate() {
        let mut s = crate::t_handwaffen::spiel(g, w, &namen[(k + 1) % namen.len()])?;
        for hand in [2u8, 0, 1] {
            crate::t_handwaffen::in_der_hand(&mut s, hand);
            blatt_pruefen(c, &s, &format!("{w}, Fach {hand}"));
        }
        crate::t_handwaffen::in_der_hand(&mut s, 0);
        spiele.push((w.clone(), s));
    }
    alle_fenster(c, b, |c, b| {
        for (w, s) in &mut spiele {
            core::mem::swap(&mut b.da.borrow_mut().s, s);
            // (three plates at least: the map, the range, the weapon)
            ordentlich(c, b, w, 3);
            // (a hand grenade: its row, in the middle of the throw large in the corner)
            let namen: Vec<String> = game2_core::wurf::WUERFE.iter().map(|w| t(w.name)).collect();
            let gross = |b: &mut Buehne, n: &str| b.bild().iter().filter_map(|g| if let Gemessen::Schrift(r, x) = g { (x == n).then_some(r[1]) } else { None }).fold(0.0, f64::max);
            for (k, n) in namen.iter().enumerate() {
                let vorher = gross(b, n);
                c.check(vorher > 0.0, || format!("{w}: {n} steht nicht in der Ecke"));
                if let Some(x) = b.da.borrow_mut().s.schuetze.as_mut() {
                    x.wurf = Some((k as u8, 0.1));
                }
                let wirft = gross(b, n);
                c.check(wirft > vorher, || format!("{w}: {n} fliegt, steht aber nicht groß in der Ecke ({vorher:.0}, {wirft:.0})"));
                ordentlich(c, b, &format!("{w}, {n}"), 3);
                if let Some(x) = b.da.borrow_mut().s.schuetze.as_mut() {
                    x.wurf = None;
                }
            }
            {
                let mut da = b.da.borrow_mut();
                da.meldung = Some(String::from(LANG));
                da.s.hinweis = Some(Hinweis { text: String::from("In die Transall C-160 steigen"), anker: Vec3::ZERO });
            }
            ordentlich(c, b, &format!("{w}, Hinweis"), 5);
            b.da.borrow_mut().tab = true;
            ordentlich(c, b, &format!("{w}, Tasten"), 1);
            let mut da = b.da.borrow_mut();
            (da.tab, da.meldung, da.s.hinweis) = (false, None, None);
            core::mem::swap(&mut da.s, s);
        }
    });
    Ok(())
}

/// what goes by itself
fn ruhe(c: &mut Ctx, b: &mut Buehne) {
    let da = arten(&b.da.borrow().s);
    let Some((nr, art)) = da.into_iter().find(|x| x.1 == Art::Leopard) else { return };
    b.setzen(nr, Platz::Kommandant);
    b.da.borrow_mut().fenster = FENSTER[1];
    let hat = |l: &[Gemessen], s: &str| l.iter().any(|g| matches!(g, Gemessen::Schrift(_, x) if x.contains(s)));
    let vor = |b: &mut Buehne, s: f64| {
        let mut da = b.da.borrow_mut();
        da.s.takt += (s / DT) as u64;
    };
    let (fahren, tasten) = (t("fahren"), t("Tasten"));
    let l = b.bild();
    c.check(hat(&l, &fahren) && !hat(&l, &tasten), || String::from("gleich nach dem Einsteigen stehen die ersten Tasten da"));
    vor(b, 8.0);
    let l = b.bild();
    c.check(!hat(&l, &fahren) && hat(&l, &tasten), || String::from("nach 8 s stehen die ersten Tasten noch da"));
    // ---- what a picture costs when little changes
    let vorher = b.da.borrow().kosten;
    let t0 = plat::time_us();
    for _ in 0..200 {
        b.bild();
    }
    let ganz = plat::time_us() - t0;
    let k = b.da.borrow().kosten;
    c.note(&format!("ein Bild der Anzeige: {:.0} us ({} Aufrufe in 200 Bildern, zusammen mit der Oberfläche {} us)", (k.0 - vorher.0) as f64 / (k.1 - vorher.1).max(1) as f64, k.1 - vorher.1, ganz / 200));
    // ---- the same seat again and again: not for ever
    let mut mal = 1;
    for _ in 0..8 {
        for platz in [Platz::Fahrer, Platz::Kommandant] {
            if let Some(p) = b.da.borrow_mut().s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(nr)) {
                p.platz = platz;
            }
            let l = b.bild();
            mal += usize::from(platz == Platz::Kommandant && hat(&l, &fahren));
        }
    }
    c.check(mal == 3, || format!("die ersten Tasten des Kommandanten kamen {mal} mal"));
    // ---- a hit of one's own: its row for some seconds
    {
        let mut da = b.da.borrow_mut();
        let takt = da.s.takt;
        if let Some(g) = da.s.gefecht.as_mut() {
            g.meldung = Some(Treffermeldung { takt, auf_mich: false, zu_fuss: false, art, ausgang: Ausgang::Abgeprallt, platte: String::new(), wirksam: 100.0, winkel: 10.0, teile: Vec::new(), kette: false, ende: None, her: Vec3::X });
        }
    }
    let ab = t("Abgeprallt");
    let l = b.bild();
    c.check(hat(&l, &ab), || String::from("ein Treffer wird nicht gemeldet"));
    vor(b, 6.0);
    let l = b.bild();
    c.check(!hat(&l, &ab), || String::from("ein Treffer steht nach 6 s noch da"));
    if let Some(g) = b.da.borrow_mut().s.gefecht.as_mut() {
        g.meldung = None;
    }
    // ---- with a pad in the hands: its buttons, not the keys
    b.setzen(nr, Platz::Kommandant);
    b.da.borrow_mut().pad = true;
    let l = b.bild();
    c.check(hat(&l, "LS") && !hat(&l, "W"), || String::from("mit dem Pad stehen Tasten der Tastatur da"));
    b.da.borrow_mut().pad = false;
}

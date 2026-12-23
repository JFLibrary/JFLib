// t_schicht -- (wave 5, part 2) the shift on the tram in the group fahrten: the player made of rules (t_fahrten.rs, Bot) takes one at
// the station, drives line 1 there and back by the core's input alone, stops at every sign, opens the gates, waits, rings, goes, walks
// to the other end at the castle, is paid.  Then half a shift taken at the castle and left on the way: the timetable's driver goes on.
//
// What is checked: every stop reached within its stretch, nobody left behind, nobody touched, the car never through a red state (gates
// open while it moves), the timetable kept, the pay, the marks for the story, saving in the middle at the controls, the walk to the
// other end with the pole swung round, the traffic behind the car going on.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bahn::Fahrer;
use game2_core::schicht::{Stand, HALT_NAH};
use game2_core::spiel::{Eingabe, DT};
use game2_core::umfeld::Art as Hinderart;
use game::story::Facts;
use physics::math::{atan2, sqrt};
use physics::Vec3;

use crate::t_fahrten::{bot, weit, zaehler, Bot};
use crate::Ctx;

/// what the driver made of rules remembers
#[derive(Default)]
pub(crate) struct Hand {
    /// ticks until he presses the crank again
    pause: u32,
    /// how long the gates have been open
    offen: u32,
    geklingelt: u32,
    /// notes for the report: each stop and how far beside its place the car stood
    pub halte: Vec<String>,
    pub daneben: f64,
    pub vmax: f64,
    /// the most who rode along
    pub drin: usize,
    pub gefahren: f64,
    /// the longest stand on the way (ticks)
    steht: u32,
    pub laengster: u32,
}

impl Bot<'_> {
    /// a tick at the tram's controls, as somebody drives who has read the man's words
    pub(crate) fn bahn_schritt(&mut self, h: &mut Hand) -> Eingabe {
        let mut e = Eingabe::default();
        let (Some(l), Some((name, bis, _))) = (&self.s.leben, self.s.schicht_halt()) else { return e };
        let b = &l.bahn;
        let name = String::from(name);
        h.pause = h.pause.saturating_sub(1);
        h.vmax = h.vmax.max(b.v);
        h.gefahren += b.v * DT;
        let hinweis = self.s.hinweis.as_ref().map_or("", |x| x.text.as_str());
        if b.v == 0.0 {
            h.steht += 1;
            h.laengster = h.laengster.max(h.steht);
        } else {
            h.steht = 0;
        }
        if b.platz.abs() < 1.0 || self.s.fahrten.as_ref().is_none_or(|f| f.schicht.stand != Stand::Faehrt) {
            return e;
        }
        // ---- standing at a stop: the gates, the people, the bell
        if b.v == 0.0 && b.fuehrung.stufe == 0 {
            match hinweis {
                "Die Gitter öffnen" => {
                    let wartet = l.passanten.leute.iter().filter(|m| matches!(m.tun, game2_core::passanten::Tun::Steht { haltung: game2_core::passanten::Haltung::Wartet, .. }) && weit(m.ort, b.lage(b.s).pos) < 14.0).count();
                    h.halte.push(format!("{name} {bis:+.2} ({} s offen, {wartet} warten, {} fahren mit)", h.offen / 60, l.passanten.im_wagen().count()));
                    h.daneben = h.daneben.max(bis.abs());
                    (h.offen, h.geklingelt) = (0, 0);
                    e.benutzen = true;
                    return e;
                }
                "Die Gitter schließen" => {
                    h.offen += 1;
                    h.drin = h.drin.max(l.passanten.im_wagen().count());
                    let warten = l.passanten.steigt_ein() && h.offen < 40 * 60;
                    e.benutzen = h.offen > 9 * 60 && !warten;
                    return e;
                }
                "Die Stange umlegen, ans andere Ende gehen" | "Aussteigen und abrechnen" => {
                    e.benutzen = true;
                    return e;
                }
                _ if b.fuehrung.tueren || b.gitter != [0.0, 0.0] => return e,
                _ => {}
            }
            // (twice, then off)
            h.geklingelt += 1;
            if h.geklingelt == 5 || h.geklingelt == 35 {
                e.hupe = true;
                return e;
            }
            if h.geklingelt < 70 {
                return e;
            }
        }
        // ---- the speed wanted: the line's own, less before a bend, down to nothing at the stop
        let r = b.richtung as f64;
        let mut soll = (b.linie.erlaubt(b.s) - 0.2).min(6.4);
        for d in 1..60 {
            let v = b.linie.erlaubt(b.s + r * d as f64) - 0.2;
            soll = soll.min(sqrt(v * v + 2.0 * 0.55 * d as f64));
        }
        // (from the stop that is done: off)
        let bis = if self.s.fahrten.as_ref().is_some_and(|f| f.schicht.offen > 0) { 100.0 } else { bis };
        let halt = sqrt(2.0 * 0.6 * (bis - 0.4).max(0.0));
        soll = soll.min(halt);
        let g = &b.fuehrung;
        // (the last metre: the brake until it stands)
        if bis < 0.6 && bis > -HALT_NAH {
            e.vor = -1.0;
        } else if b.v > soll + 0.15 {
            // (as much brake as takes it down in a second or two)
            let muss = ((b.v - soll) * 0.5 + if halt < 6.0 && b.v > 0.6 * halt { 0.32 } else { 0.0 }).min(0.52);
            // (downhill the brake holds the car, too; uphill the slope helps)
            let muss = (muss - b.hang() / game2_core::bahn::BREMSE_MAX).clamp(0.0, 1.0);
            if g.stufe > 0 || g.bremse < muss {
                e.vor = -1.0;
            } else if g.bremse > muss + 0.05 {
                e.vor = 1.0;
            }
        } else if b.v < soll - 0.5 && (g.bremse > 0.0 || g.stufe < 6) || b.v < 0.3 && g.bremse > 0.0 {
            // (one notch after the other)
            if g.bremse > 0.0 || h.pause == 0 && (g.stufe as f64) < 2.0 + b.v * 1.4 + (b.hang() / game2_core::bahn::zug(1, 0.0)).max(0.0) {
                e.vor = 1.0;
                h.pause = 20;
            }
        } else if b.v > soll - 0.2 && g.stufe > 0 && h.pause == 0 {
            e.vor = -1.0;
            h.pause = 12;
        }
        e
    }

    /// nobody lies on the rails under the car, the gates stay shut while it moves
    fn bahn_pruefen(&mut self) -> Result<(), String> {
        let Some(l) = &self.s.leben else { return Ok(()) };
        let b = &l.bahn;
        if b.v > 0.0 && b.gitter != [0.0, 0.0] {
            return Err(format!("fährt mit offenem Gitter {:?} bei {:.1} m", b.gitter, b.s));
        }
        let lage = b.lage(b.s);
        for h in &l.sammlung.hindernisse {
            if h.art == Hinderart::Bahn || h.art == Hinderart::Figur && h.nr == 0 {
                continue;
            }
            let q = lage.inverse_transform_point(h.ort);
            if q.x.abs() < b.masse.halb - 0.1 && q.z.abs() < b.masse.puffer - 0.05 && q.y < 0.5 && b.v > 0.05 {
                return Err(format!("{:?} {} unter dem Wagen bei {:.1} m ({:.2}, {:.2}, {:.2}), {:.1} m/s", h.art, h.nr, b.s, q.x, q.y, q.z, b.v));
            }
        }
        // the player stands at the controls, not beside them
        let p = lage.inverse_transform_point(self.s.ort());
        let soll = b.masse.fahrer[1] * b.platz;
        if (p.z - soll).abs() > 0.25 || p.x.abs() > 0.3 || p.y < b.masse.perron - 0.05 || p.y > b.masse.boden + 0.05 {
            return Err(format!("steht bei ({:.2}, {:.2}, {:.2}) im Wagen", p.x, p.y, p.z));
        }
        Ok(())
    }

    /// to the man at an end of the line (0 the station, 1 the castle) and a shift taken -> how many ticks the rails were cleared in the
    /// light, how many it was dark
    pub(crate) fn schicht_nehmen(&mut self, ende: usize, antwort: &str) -> Result<[u32; 2], String> {
        let st = self.fahrten()?.daten.aufsicht[ende];
        let (p, kopf) = self.vor(st, 1.3)?;
        self.gehe_weit(p, 0.35)?;
        self.benutze(kopf, "Ansprechen")?;
        self.rede(antwort)?;
        let (mut t, mut zeit) = (0, [0; 2]);
        while !self.s.am_fahrschalter() || self.fahrten()?.schicht.stand != Stand::Faehrt {
            self.warte(1);
            t += 1;
            if matches!(self.fahrten()?.schicht.stand, Stand::Beginnt(_)) {
                zeit[usize::from(self.fahrten()?.schicht.dunkel() > 0.0)] += 1;
            }
            if t > 40 * 60 {
                return Err(format!("die Schicht beginnt nicht: {:?}", self.fahrten()?.schicht.stand));
            }
        }
        Ok(zeit)
    }

    /// the shift from its first stop to the money; `mitte`: after so many ticks a save is laid over itself
    pub(crate) fn schicht_fahren(&mut self, h: &mut Hand, mitte: &[u32]) -> Result<(), String> {
        for t in 0..40 * 60 * 60u32 {
            let e = self.bahn_schritt(h);
            self.tick(&e);
            if !self.s.am_fahrschalter() {
                break;
            }
            self.bahn_pruefen()?;
            if mitte.contains(&t) {
                self.speicherprobe("am Fahrschalter")?;
            }
            if h.steht > 90 * 60 {
                let l = self.s.leben.as_ref().map(|l| l.bahn.steht_weil(&l.sammlung.hindernisse, &l.sammlung.absichten));
                for l in self.s.leben.iter() {
                    let lage = l.bahn.lage(l.bahn.s);
                    for (i, m) in l.passanten.leute.iter().enumerate() {
                        let q = lage.inverse_transform_point(m.ort);
                        if q.z.abs() < 8.0 && q.x.abs() < 8.0 {
                            self.c.note(&format!("{i} {:?} nah {} bei ({:.2}, {:.2}, {:.2}) v {:.2?}", m.tun, m.nah, q.x, q.y, q.z, m.v));
                        }
                    }
                    self.c.note(&format!("{:?}", l.passanten.tore));
                }
                let f = self.s.leben.as_ref().map(|l| (l.bahn.fuehrung, l.bahn.gitter));
                return Err(format!("steht seit {} s: {f:?} {:?} {l:?}; {:?}", h.steht / 60, self.s.hinweis, self.fahrten()?.schicht));
            }
        }
        self.warte(120);
        Ok(())
    }
}

pub(crate) fn schicht(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let mut b = bot(c, w)?;
    let _ = b.s.story.apply(&game::story::Effects { list: alloc::vec![game::story::Effect::Set(String::from("schicht.frei"))] });
    // ---- a whole round from the station
    let ort = b.fahrten()?.daten.stellen[b.fahrten()?.daten.aufsicht[0]].ort;
    b.stelle(ort + Vec3::new(9.0, 0.0, -3.0));
    b.warte(60);
    let geld = b.s.geld();
    b.schicht_nehmen(0, "Eine ganze Runde")?;
    let (t0, mut h) = (b.s.takt, Hand::default());
    b.schicht_fahren(&mut h, &[400, 5000, 21000])?;
    let dauer = (b.s.takt - t0) / 60;
    let x = b.fahrten()?.schicht;
    b.c.note(&format!("eine Runde in {} min {:02} s, {:.0} m, höchstens {:.1} km/h, {:.2} m neben dem Schild, längster Halt {} s; höchstens {} Fahrgäste; spät {:.0} s, Unruhe {:.2}, stehen gelassen {}: {}", dauer / 60, dauer % 60, h.gefahren, h.vmax * 3.6, h.daneben, h.laengster / 60, h.drin, x.spaet, x.unruhe, x.aus, h.halte.join(", ")));
    b.c.check(h.halte.len() == 15, || format!("{} Halte statt 15 (der erste steht schon, am Schloß zwei)", h.halte.len()));
    b.c.check(x.aus == 0 && x.spaet < 40.0 && x.unruhe < 3.0, || format!("{x:?}"));
    b.c.check(b.s.story.flag("schicht.schloss"), || String::from("schicht.schloss fehlt"));
    let (_, _, lohn) = x.urteil();
    if b.s.gespraech.is_none() {
        return Err(format!("der Fahrmeister rechnet nicht ab: {x:?}, die Figur bei {:?}", b.s.ort()));
    }
    b.rede("")?;
    b.warte(3);
    let (g, z, x) = (b.s.geld() - geld, zaehler(&b.s, "schicht.zahl"), b.fahrten()?.schicht.stand);
    b.c.check(g == lohn && (800..=1200).contains(&g) && z == 1 && x == Stand::Keine, || format!("{g} statt {lohn} Pfennig, {z} Schichten, {x:?}"));
    // (the timetable's driver has the car again)
    let f = b.s.leben.as_ref().map(|l| l.bahn.fahrer);
    b.c.check(f == Some(Fahrer::Fahrplan), || format!("{f:?}"));
    // (... and goes on by it, whoever still stands about)
    let mut weit_weg = 0.0f64;
    let s0 = b.s.leben.as_ref().map_or(0.0, |l| l.bahn.s);
    for _ in 0..3 * 3600 {
        b.warte(1);
        weit_weg = weit_weg.max(b.s.leben.as_ref().map_or(0.0, |l| (l.bahn.s - s0).abs()));
    }
    let warum = b.s.leben.as_ref().map(|l| l.bahn.steht_weil(&l.sammlung.hindernisse, &l.sammlung.absichten));
    b.c.check(weit_weg > 200.0, || format!("drei Minuten nach der Schicht erst {weit_weg:.0} m weiter: {warum:?}"));
    // ---- half a shift from the castle, given up on the way
    let ort = b.fahrten()?.daten.stellen[b.fahrten()?.daten.aufsicht[1]].ort;
    b.stelle(ort + Vec3::new(6.0, 0.0, 6.0));
    b.warte(60);
    let geld = b.s.geld();
    b.schicht_nehmen(1, "Nur bis ans andere Ende")?;
    let mut h = Hand::default();
    for t in 0..12 * 60 * 60u32 {
        let e = b.bahn_schritt(&mut h);
        b.tick(&e);
        b.bahn_pruefen()?;
        // (between two stops)
        if h.halte.len() == 1 && h.gefahren > 280.0 {
            break;
        }
        if t > 10 * 60 * 60 {
            return Err(String::from("die halbe Schicht kommt nicht voran"));
        }
    }
    let mut t = 0;
    while b.s.leben.as_ref().is_some_and(|l| l.bahn.v > 0.0) {
        b.tick(&Eingabe { bremse: true, ..Eingabe::default() });
        t += 1;
        if t > 1200 {
            return Err(String::from("die Bremse hält den Wagen nicht"));
        }
    }
    b.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    b.warte(150);
    let (stand, p) = (b.fahrten()?.schicht.stand, b.s.ort());
    let bahn = b.s.leben.as_ref().map(|l| (l.bahn.fahrer, l.bahn.s, l.bahn.lage(l.bahn.s).inverse_transform_point(p)));
    b.c.check(stand == Stand::Keine && bahn.is_some_and(|x| x.0 == Fahrer::Fahrplan && x.2.x.abs() > 1.2), || format!("abgegeben: {stand:?}, {bahn:?}"));
    let s0 = bahn.map_or(0.0, |x| x.1);
    b.warte(25 * 60);
    let s1 = b.s.leben.as_ref().map_or(0.0, |l| l.bahn.s);
    b.c.check((s1 - s0).abs() > 40.0, || format!("der Wagen fährt nach dem Abgeben nur {:.1} m", (s1 - s0).abs()));
    b.c.check(b.s.geld() == geld, || String::from("Geld für eine abgebrochene Schicht"));
    // the player can walk on
    let v = p - b.s.leben.as_ref().map_or(p, |l| l.bahn.lage(s0).pos);
    let mut e = Eingabe { vor: 1.0, ..Eingabe::default() };
    e.blick_x = -game::camera::wrap_angle(atan2(-v.x, -v.z) - b.s.kamera.yaw);
    b.tick(&e);
    for _ in 0..60 {
        b.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
    }
    let q = b.s.ort();
    b.c.check(weit(p, q) > 0.6, || format!("neben dem Gleis geht es nicht weiter: {p:?} -> {q:?}"));
    // ---- however many people stand about at the stop: the picture is dark for a moment only, they clear the rails before it
    let mut zeiten = Vec::new();
    for ende in [0, 1, 0, 1, 0, 1] {
        let ort = b.fahrten()?.daten.stellen[b.fahrten()?.daten.aufsicht[ende]].ort;
        b.stelle(ort + if ende == 0 { Vec3::new(9.0, 0.0, -3.0) } else { Vec3::new(6.0, 0.0, 6.0) });
        b.warte(35 * 60);
        zeiten.push(b.schicht_nehmen(ende, "Nur bis ans andere Ende")?);
        b.warte(30);
        b.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
        b.warte(150);
        b.c.check(b.fahrten()?.schicht.stand == Stand::Keine, || String::from("die Schicht lässt sich nicht gleich wieder abgeben"));
    }
    b.c.note(&format!("Beginn einer Schicht, Takte [hell gewartet, dunkel]: {zeiten:?}"));
    b.c.check(zeiten.iter().all(|z| z[1] < 120 && z[0] < 6 * 60), || format!("eine Schicht beginnt zu langsam: {zeiten:?}"));
    Ok(())
}

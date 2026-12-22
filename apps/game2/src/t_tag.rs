// t_tag -- (wave 5, part 2) a day in the whole town (an hour and a half of play) in the group fahrten: the player made of rules (t_fahrten.rs) brings
// the bread on foot, the flour with the car, drives a guest, leaves the car at the station, drives a round of line 1 and takes another
// guest on the way home, with the town's people, its traffic and the tram around him the whole time, without a picture.
//
// What is checked beside each job's own checks: the money at the end is the sum of what each paid, the counters agree, nothing is left
// in the hands or in the car, nobody and nothing falls through the ground, the car stays on its wheels, no vehicle stands longer than a
// minute without a reason that is the player's or the tram's, the player is never without a way (each job would give up).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::ablauf::Summe;
use game2_core::spiel::{Spiel, AUTO_HALB, AUTO_HOCH};
use game2_core::umfeld::{Art, Hindernis};
use physics::Vec3;

use crate::t_fahrten::{bot, botengang_mit_wagen, brot, fahrgaeste, weit, zaehler};
use crate::t_schicht::Hand;
use crate::Ctx;

/// a vehicle stands longer than this without a good reason (ticks)
const STEHT: u32 = 60 * 60;

/// all a vehicle sees: the player and the car, the errands' people beside the town's own
pub(crate) fn alles(s: &Spiel) -> Vec<Hindernis> {
    let mut hs = s.leben.as_ref().map_or(Vec::new(), |l| l.sammlung.hindernisse.clone());
    if let Some(f) = &s.fahrten {
        f.hindernisse(&mut hs);
    }
    let a = s.auto_lage();
    let gier = game2_core::spiel::gier_von_iso(&a);
    hs.push(Hindernis { art: Art::Wagen, nr: 0, ort: a.pos - Vec3::new(0.0, AUTO_HOCH, 0.0), gier, halb: [AUTO_HALB.x, AUTO_HALB.z], tempo: Vec3::ZERO });
    if s.modus == game2_core::spiel::Modus::ZuFuss {
        hs.push(Hindernis { art: Art::Figur, nr: 0, ort: s.ort(), gier: s.gier, halb: [0.28, 0.28], tempo: Vec3::ZERO });
    }
    hs
}

/// looks at everything after each tick
#[derive(Default)]
pub(crate) struct Wache {
    takte: u32,
    /// who stood too long and why; what else is wrong
    ohne: Vec<String>,
    mit: u32,
    falsch: Vec<String>,
    tiefster: f64,
    schief: f64,
    /// the longest any vehicle stood (ticks)
    gestanden: u32,
    bahn: u32,
    grund: Vec<String>,
    /// how long each of the town's people near the player has been on the way without a step (ticks); the longest, who and where
    leute: Vec<u32>,
    laengster: (u32, String),
}

impl Wache {
    pub(crate) fn sehen(&mut self, s: &Spiel) {
        self.takte += 1;
        // (over the flat plan: the town has hills)
        let tief = s.orte.gelaende.ueber(s.ort());
        self.tiefster = self.tiefster.min(tief);
        if tief < -1.5 && self.falsch.len() < 3 {
            self.falsch.push(format!("Takt {}: die Figur bei {:?}", self.takte, s.ort()));
        }
        let hoch = s.auto_lage().transform_vector(Vec3::Y).y;
        if self.takte == 1 || hoch < self.schief {
            self.schief = hoch;
        }
        let Some(l) = &s.leben else { return };
        self.leute.resize(l.passanten.leute.len(), 0);
        for (i, m) in l.passanten.leute.iter().enumerate() {
            use game2_core::passanten::Tun;
            let geht = m.nah && matches!(m.tun, Tun::Geht | Tun::Ab | Tun::An | Tun::Aus) && m.v[0] * m.v[0] + m.v[1] * m.v[1] < 0.01;
            self.leute[i] = if geht { self.leute[i] + 1 } else { 0 };
            if self.leute[i] > self.laengster.0 {
                self.laengster = (self.leute[i], format!("{i} {:?} bei ({:.1}, {:.1})", m.tun, m.ort.x, m.ort.z));
            }
        }
        // (the tram: whoever drives it, it does not stand for two minutes)
        self.bahn = if l.bahn.v == 0.0 { self.bahn + 1 } else { 0 };
        if self.bahn == 2 * STEHT && self.ohne.len() < 6 {
            self.ohne.push(format!("Takt {}: {}", self.takte, l.bahn.steht_weil(&l.sammlung.hindernisse, &l.sammlung.absichten)));
        }
        self.gestanden = self.gestanden.max(l.verkehr.wagen.iter().map(|w| w.gewartet).max().unwrap_or(0));
        for (k, w) in l.verkehr.wagen.iter().enumerate().filter(|(_, w)| w.gewartet == STEHT) {
            let warum = l.verkehr.steht_weil(k, &alles(s));
            // (the tram at its stop, the player's car before it, or it waits behind one that waits: that one is looked at itself)
            if warum.contains(" Bahn ") || warum.contains("die Bahn kommt") || warum.contains(" Wagen ") || warum.contains(", 0.0)), Übergang") || warum.contains("Gleis Some(0.0") || warum.contains("vergeben an [\"") || warum.contains("m bis zu einem mit") {
                self.mit += 1;
                self.grund.push(format!("Takt {}: {:?} {} bei ({:.1}, {:.1}): {warum}", self.takte, w.sorte, w.nr, w.ort().x, w.ort().z));
            } else if self.ohne.len() < 6 {
                let o = w.ort();
                self.ohne.push(format!("Takt {}: {:?} {} bei ({:.1}, {:.1}): {warum}", self.takte, w.sorte, w.nr, o.x, o.z));
            }
        }
    }
}

pub(crate) fn tag(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let mut b = bot(c, w)?;
    let _ = b.s.story.apply(&game::story::Effects { list: alloc::vec![game::story::Effect::Set(String::from("schicht.frei"))] });
    b.wache = Some(Wache::default());
    let anfang = b.s.geld();
    let mut buch: Vec<(&str, i64)> = Vec::new();
    let mut zeit: Vec<String> = Vec::new();
    let mut vorher = anfang;
    let mut fertig = |b: &crate::t_fahrten::Bot<'_>, was: &'static str| {
        let g = b.s.geld();
        buch.push((was, g - vorher));
        zeit.push(format!("{was} {}:{:02} ({} Pf)", b.s.takt / 3600, b.s.takt / 60 % 60, g - vorher));
        vorher = g;
    };
    // ---- the morning: bread on foot, flour with the car
    brot(&mut b)?;
    fertig(&b, "Brot");
    botengang_mit_wagen(&mut b, "mehl", ["Den Sack abholen", "Den Sack übergeben", "Den Sack auf die Rückbank legen", "Den Sack vom Wagen nehmen"], true)?;
    fertig(&b, "Mehl");
    // ---- a guest, then to the station: the car waits there
    b.einsteigen()?;
    fahrgaeste(&mut b, 1)?;
    fertig(&b, "Gast");
    // (at the kerb in the Bahnhofstraße, where it is in nobody's way)
    let ort = b.fahrten()?.daten.halte[2].ort;
    // (somebody who waved on the way gets in where the car stops: first to where they want to go, the man at the tram gives nobody a shift
    // whose guest sits in the car)
    let mut mehr = 0;
    loop {
        b.fahre(ort, 0.0)?;
        for _ in 0..5 * 60 {
            b.tick(&game2_core::spiel::Eingabe { bremse: true, ..Default::default() });
        }
        if !b.fahrten()?.taxi.besetzt() {
            break;
        }
        fahrgaeste(&mut b, 1)?;
        mehr += 1;
        fertig(&b, "noch ein Gast");
        if mehr > 3 {
            return Err(String::from("vor der Schicht steigt immer noch jemand ein"));
        }
    }
    b.aussteigen()?;
    let auto = b.s.auto_lage().pos;
    b.schicht_nehmen(0, "Eine ganze Runde")?;
    let mut h = Hand::default();
    b.schicht_fahren(&mut h, &[9000])?;
    b.rede("")?;
    b.warte(5);
    fertig(&b, "Schicht");
    // (nobody drove off with it, nothing pushed it)
    let d = weit(auto, b.s.auto_lage().pos);
    b.c.check(d < 0.3, || format!("der Wagen am Bahnhof steht {d:.2} m weiter"));
    b.einsteigen()?;
    fahrgaeste(&mut b, 1)?;
    fertig(&b, "Gast");
    b.aussteigen()?;
    // ---- the evening: the till
    let summe: i64 = buch.iter().map(|x| x.1).sum();
    let g = b.s.geld();
    b.c.check(g == anfang + summe && buch.iter().all(|x| x.1 > 0), || format!("{g} statt {} Pfennig: {buch:?}", anfang + summe));
    let z = ["fahrten.zahl", "taxi.zahl", "schicht.zahl"].map(|n| zaehler(&b.s, n));
    b.c.check(z == [2, 2 + mehr, 1], || format!("gezählt {z:?} statt 2 Botengänge, {} Gäste, 1 Schicht", 2 + mehr));
    let f = b.fahrten()?;
    let (lauf, gast, laeuft) = (f.lauf, f.taxi.fahrt.is_some_and(|x| x.phase == game2_core::taxi::Phase::Sitzt), f.schicht.laeuft());
    b.c.check(lauf.is_none() && !gast && !laeuft, || format!("am Abend noch offen: {lauf:?}, Gast {gast}, Schicht {laeuft}"));
    let v = b.wache.take().unwrap_or_default();
    b.c.note(&format!("ein Tag von {} min: {}; {} Fahrzeuge standen eine Minute hinter Bahn oder Wagen, das längste {} s; die Figur nie unter {:.2} m, der Wagen nie schiefer als {:.2}; am längsten ohne einen Schritt unterwegs {} s: {}", v.takte / 3600, zeit.join(", "), v.mit, v.gestanden / 60, v.tiefster, v.schief, v.laengster.0 / 60, v.laengster.1));
    b.c.note(&v.grund.join("\n    "));
    b.c.check(v.takte > 28 * 3600, || format!("der Tag hat nur {} min", v.takte / 3600));
    b.c.check(v.falsch.is_empty() && v.schief > 0.8, || format!("{:?}, der Wagen lag {:.2} schief", v.falsch, v.schief));
    b.c.check(v.ohne.is_empty(), || format!("Fahrzeuge standen: {}", v.ohne.join(" | ")));
    Ok(())
}

/// a checksum of this part's own, the same on every system: the bread brought on foot, a shift driven to its second stop; every tick's
/// place of the player and everything of the errands' and the shift's state each second
fn rechnen(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(u64, u64), String> {
    // (without the story, whose people the traffic sees)
    let mut b = crate::t_fahrten::bot_mit(c, w, false)?;
    let _ = b.s.story.apply(&game::story::Effects { list: alloc::vec![game::story::Effect::Set(String::from("schicht.frei"))] });
    b.mit = Some(Summe::default());
    brot(&mut b)?;
    let ort = b.fahrten()?.daten.stellen[b.fahrten()?.daten.aufsicht[0]].ort;
    b.stelle(ort + Vec3::new(9.0, 0.0, -3.0));
    b.warte(60);
    b.schicht_nehmen(0, "Eine ganze Runde")?;
    let mut h = Hand::default();
    while h.halte.len() < 3 {
        let e = b.bahn_schritt(&mut h);
        b.tick(&e);
        if b.s.takt > 20 * 3600 {
            return Err(String::from("die Bahn kommt nicht zur zweiten Haltestelle"));
        }
    }
    let s = b.mit.take().unwrap_or_default();
    Ok((s.h, s.n))
}

pub(crate) fn summe(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let (h, n) = rechnen(c, w)?;
    c.note(&format!("Prüfsumme fahrten={h:016x} values={n}"));
    Ok(())
}

/// the line of `--sums` (only with the whole town's world)
pub(crate) fn zeile(w: &crate::welt::Welt) -> Option<String> {
    let mut c = Ctx::new("fahrten", true);
    let orte = game2_core::orte::Orte::eingebaut().ok()?;
    if !w.ganze_stadt(&orte) {
        return None;
    }
    Some(match rechnen(&mut c, w) {
        Ok((h, n)) => format!("game2 sums fahrten={h:016x} values={n}\n"),
        Err(e) => format!("game2: fahrten: {e}\n"),
    })
}

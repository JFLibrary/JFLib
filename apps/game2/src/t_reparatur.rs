// t_reparatur -- the group reparatur: (wave 5) the repairs at the workshop's bench (game2_core reparatur.rs, geraete.rs)
//
//   daten        geraete.jfs and kunden.jfs: every part can be reached (no part lies over itself by a detour), the wheels that
//                mesh turn against each other by their teeth, the note that fits is the first; broken files are refused
//   haende       every device with every fault, and every pair of faults of two parts, mended with the keys alone and with the
//                pointer alone (what it points at is what it hits), a wrong spare part tried first: it does not fit and costs
//                only time; how long each takes
//   aufstehen    getting up in the middle and sitting down again, at every fifth second: nothing is lost, it is mended in
//                the end; the wrong tool, what is covered and what is missing say so and change nothing
//   speichern    a save every few seconds of a repair laid over a new game and worked on from there: the same device, mended;
//                the same bytes again; a save from before the bench loads (the watch mended or not); every cut of a save with
//                a device on the bench refused without a change
//   ablauf       the play of game2_core's ablauf::werkstatt in the replica: the coachman's watch by hand, paid; the first
//                customer's letter, mantel clock, shelf, pay; twice the same checksum, a fixed one
//   kundschaft   the shop for an hour of play: every customer served and paid (later, in kind), enough for the creditor's
//                instalments, the passing trade goes on
//   dauer        what the bench costs: a tick of the game with and without it, the bench's own tick while the hands work
//   welt         the same play in the baked world (SKIP without it), every part of the data in the baked model

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::ablauf::{self, Handwerker, Spieler, Summe};
use game2_core::geraete::{Daten, Schaden, FAECHER, GERAETE_JFS, KUNDEN_JFS, WERKZEUGE};
use game2_core::reparatur::{Anweisung, Bankeingabe, Laden, Wahl, Wo};
use game2_core::speicher;
use game2_core::spiel::{Eingabe, Ereignis, Spiel};
use game::story::{Effects, QuestState};

use crate::Ctx;

/// the play of the bench in the replica: the same on every target
const SUMME_ABLAUF: u64 = 0x3128_2f87_62b1_e70c;

/// the longest play (ticks)
const MAX_TAKTE: u64 = 12 * 60 * 60;

/// a game in the replica with the bench
pub fn bank_spiel(d: &Arc<Daten>) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    s.einrichten(d.clone());
    Ok(s)
}

pub fn run(c: &mut Ctx) {
    let d = match Daten::eingebaut() {
        Ok(d) => Arc::new(d),
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    daten(c, &d);
    haende(c, &d);
    aufstehen(c, &d);
    speichern(c, &d);
    play(c, &d);
    kundschaft(c, &d);
    dauer(c, &d);
    welt(c, &d);
}

fn daten(c: &mut Ctx, d: &Daten) {
    c.check(d.geraete.len() == 5 && d.kunden.len() >= 7, || format!("{} Geräte, {} Kunden", d.geraete.len(), d.kunden.len()));
    for g in &d.geraete {
        let n = g.teile.len();
        // taken off from the outside in, every part comes off at last
        let mut weg = 0u32;
        for _ in 0..n {
            for (i, t) in g.teile.iter().enumerate() {
                if t.ueber & !weg == 0 {
                    weg |= 1 << i;
                }
            }
        }
        c.check(weg == (1 << n) - 1, || format!("{}: nicht jedes Teil lässt sich herausnehmen ({weg:b})", g.id));
        c.check(g.teile.iter().all(|t| t.r > 0.005 && t.weg.length() > 0.05 && (t.werkzeug as usize) < WERKZEUGE.len()), || format!("{}: ein Teil ohne Ausdehnung oder Weg", g.id));
        // wheel after wheel they turn the other way, the named one at its speed
        c.check(g.raeder.windows(2).all(|w| w[0].grad * w[1].grad < 0.0), || format!("{}: zwei Räder, die ineinander greifen, drehen sich gleich herum", g.id));
        c.check((1..=4).contains(&g.fehler.len()) && g.fehler.iter().all(|f| f.art == Schaden::Schmutz || f.zettel.len() == FAECHER), || format!("{}: {} Fehler", g.id, g.fehler.len()));
        // (the notes look alike: none is more than a third off)
        for f in &g.fehler {
            for z in f.zettel.iter().skip(1) {
                let nah = (0..2).all(|k| (z[k] / f.zettel[0][k] - 1.0).abs() < 0.34);
                c.check(nah && *z != f.zettel[0], || format!("{} {}: der Zettel {z:?} ähnelt {:?} nicht", g.id, f.id, f.zettel[0]));
            }
        }
    }
    // broken files: an unknown part, a wheel without its driver, a fault without notes, an unknown device of a customer
    let mut kaputt = 0;
    for (von, nach) in [("ueber: [\"deckel\"]", "ueber: [\"dekel\"]"), ("an: \"federhaus\"", "an: \"federhaus2\""), ("zettel: [[1.6, 300], [1.4, 300], [1.6, 260], [1.8, 300]]", "zettel: [[1.6, 300]]"), ("art: \"abgenutzt\"", "art: \"müde\""), ("werkzeug: 2", "werkzeug: 9"), ("mass: 0.3", "mass: \"0.3\""), ("[[1.6, 300], [1.4, 300]", "[[1.6, 300], [1.6, 300]")] {
        let t = GERAETE_JFS.replacen(von, nach, 1);
        kaputt += (t != GERAETE_JFS && Daten::lesen(&t, KUNDEN_JFS).is_err()) as u32;
    }
    for (von, nach) in [("geraet: \"spieluhr\"", "geraet: \"spieldose\""), ("fehler: [\"rad\"]", "fehler: [\"zahn\"]"), ("zahlt: \"ware\"", "zahlt: \"nie\"")] {
        let t = KUNDEN_JFS.replacen(von, nach, 1);
        kaputt += (t != KUNDEN_JFS && Daten::lesen(GERAETE_JFS, &t).is_err()) as u32;
    }
    c.check(kaputt == 10, || format!("{kaputt} von 10 kaputten Dateien abgewiesen"));
}

/// a game whose player sits at the bench with this device
fn am_tisch(d: &Arc<Daten>, geraet: u8, fehler: &[u8]) -> Result<Spiel, String> {
    let mut s = bank_spiel(d)?;
    let b = s.werkbank.as_mut().ok_or("keine Werkbank")?;
    b.same(0x5EED + geraet as u64 * 97 + fehler.iter().fold(0, |a, f| a * 7 + *f as u64 + 1));
    b.auflegen(1, geraet, fehler);
    b.laden = Laden::Bank;
    b.an = true;
    Ok(s)
}

/// ticks until the device runs (None: not within four minutes), and how often the bench said no
fn reparieren(s: &mut Spiel, hand: Handwerker) -> (Option<u32>, u32) {
    let (mut nein, mut falsch) = (0, false);
    for t in 0..4 * 60 * 60 {
        let Some(b) = s.werkbank.as_ref() else { return (None, nein) };
        if b.lauf.is_some() && b.arbeit.as_ref().is_some_and(|a| a.fertig) {
            return (Some(t), nein);
        }
        let e = Handwerker { erst_falsch: hand.erst_falsch && !falsch, ..hand }.eingabe(b);
        s.tick(&Eingabe { bank: e, ..Eingabe::default() });
        let n = s.ereignisse.iter().filter(|e| matches!(e, Ereignis::Bank(game2_core::reparatur::Banklaut::Falsch))).count() as u32;
        nein += n;
        falsch |= n > 0;
    }
    (None, nein)
}

fn haende(c: &mut Ctx, d: &Arc<Daten>) {
    let (mut laengste, mut kuerzeste, mut n) = (0u32, u32::MAX, 0);
    for (g, x) in d.geraete.iter().enumerate() {
        let k = x.fehler.len() as u8;
        let mut faelle: Vec<Vec<u8>> = (0..k).map(|f| vec![f]).collect();
        for a in 0..k {
            for b in a + 1..k {
                if x.fehler[a as usize].teil != x.fehler[b as usize].teil {
                    faelle.push(vec![a, b]);
                }
            }
        }
        for f in faelle {
            for zeiger in [false, true] {
                let Ok(mut s) = am_tisch(d, g as u8, &f) else { continue };
                let (t, nein) = reparieren(&mut s, Handwerker { zeiger, erst_falsch: false });
                let wie = if zeiger { "mit dem Zeiger" } else { "mit den Tasten" };
                let namen: Vec<&str> = f.iter().map(|i| x.fehler[*i as usize].id.as_str()).collect();
                let stand = s.werkbank.as_ref().and_then(|b| b.arbeit.clone());
                c.check(t.is_some() && nein == 0 && s.werkbank.as_ref().is_some_and(|b| b.bereit()), || format!("{} ({}) {wie}: {t:?} Takte, {nein} Mal abgewiesen, {stand:?}", x.id, namen.join(", ")));
                if let Some(t) = t {
                    laengste = laengste.max(t);
                    kuerzeste = kuerzeste.min(t);
                    n += 1;
                }
            }
            // a wrong spare part first
            if f.len() == 1 && x.fehler[f[0] as usize].art != Schaden::Schmutz {
                let Ok(mut s) = am_tisch(d, g as u8, &f) else { continue };
                let (t, nein) = reparieren(&mut s, Handwerker { zeiger: true, erst_falsch: true });
                c.check(t.is_some() && nein == 1, || format!("{} mit einem falschen Teil zuerst: {t:?} Takte, {nein} Mal abgewiesen", x.id));
            }
        }
    }
    // (hands that never think: a person looks, reads and chooses between them)
    c.check(kuerzeste > 3 * 60 && laengste < 60 * 60, || format!("eine Reparatur dauert {:.0} bis {:.0} s ohne zu überlegen", kuerzeste as f64 / 60.0, laengste as f64 / 60.0));
    c.note(&format!("{n} Reparaturen mit Tasten oder Zeiger: {:.0} bis {:.0} s, ohne zu überlegen", kuerzeste as f64 / 60.0, laengste as f64 / 60.0));
}

/// an input at the bench
fn bank(e: Bankeingabe) -> Eingabe {
    Eingabe { bank: e, ..Eingabe::default() }
}

fn aufstehen(c: &mut Ctx, d: &Arc<Daten>) {
    for (g, f) in [(0u8, vec![0u8]), (1, vec![0, 1]), (2, vec![0, 1]), (3, vec![1, 2]), (4, vec![0])] {
        let Ok(mut s) = am_tisch(d, g, &f) else { continue };
        let hand = Handwerker { zeiger: false, erst_falsch: false };
        let (mut t, mut auf) = (0u32, 0);
        let fertig = loop {
            let Some(b) = s.werkbank.as_ref() else { break false };
            if b.arbeit.as_ref().is_some_and(|a| a.fertig) {
                break true;
            }
            if t > 12 * 60 * 60 {
                break false;
            }
            if t % 300 == 299 && b.an {
                // up, the camera back, down again
                let vorher: Vec<(bool, bool, u8)> = b.arbeit.as_ref().map_or(Vec::new(), |a| a.teile.iter().map(|t| (t.wo == Wo::Drin, t.heil, t.schmutz)).collect());
                s.tick(&bank(Bankeingabe { verlassen: true, ..Bankeingabe::default() }));
                for _ in 0..60 {
                    s.tick(&Eingabe::default());
                }
                let frei = s.werkbank.as_ref().is_some_and(|b| !b.an && b.blende == 0.0);
                s.benutzen("werkbank");
                let nachher: Vec<(bool, bool, u8)> = s.werkbank.as_ref().and_then(|b| b.arbeit.as_ref()).map_or(Vec::new(), |a| a.teile.iter().map(|t| (t.wo == Wo::Drin, t.heil, t.schmutz)).collect());
                if vorher != nachher || !frei || !s.am_werk() {
                    c.check(false, || format!("{}: aufgestanden und wieder hingesetzt: {vorher:?} {nachher:?}", d.geraete[g as usize].id));
                }
                auf += 1;
            }
            let Some(b) = s.werkbank.as_ref() else { break false };
            let e = hand.eingabe(b);
            s.tick(&bank(e));
            t += 1;
        };
        c.check(fertig && auf > 0, || format!("{}: {auf} Mal aufgestanden, nicht fertig: {:?}", d.geraete[g as usize].id, s.werkbank.as_ref().and_then(|b| b.arbeit.clone())));
    }
    // the bench says no, and nothing changes: the wrong tool, a covered part, winding with something missing
    let Ok(mut s) = am_tisch(d, 0, &[0]) else { return };
    for _ in 0..60 {
        s.tick(&Eingabe::default());
    }
    let g = &d.geraete[0];
    let stand = |s: &Spiel| s.werkbank.as_ref().and_then(|b| b.arbeit.clone());
    let vorher = stand(&s);
    let waehle = |s: &mut Spiel, id: &str| {
        if let (Some(b), Some(i)) = (s.werkbank.as_mut(), g.teil(id)) {
            b.wahl = Wahl::Teil(i);
        }
    };
    waehle(&mut s, "federhaus");
    s.tick(&bank(Bankeingabe { tun: true, ..Bankeingabe::default() }));
    let verdeckt = s.meldung.as_ref().map(|m| m.text.clone());
    waehle(&mut s, "deckel");
    s.tick(&bank(Bankeingabe { werkzeug: Some(1), ..Bankeingabe::default() }));
    waehle(&mut s, "deckel");
    s.tick(&bank(Bankeingabe { tun: true, ..Bankeingabe::default() }));
    let werkzeug = s.meldung.as_ref().map(|m| m.text.clone());
    s.tick(&bank(Bankeingabe { aufziehen: true, ..Bankeingabe::default() }));
    let aufziehen = s.meldung.as_ref().map(|m| m.text.clone());
    c.check(verdeckt.as_deref() == Some("Darüber liegt noch: {}") && werkzeug.as_deref() == Some("Dafür braucht es: {}") && aufziehen.as_deref().is_some_and(|t| t.starts_with("So läuft es nicht an")), || format!("die Werkbank sagt: {verdeckt:?}, {werkzeug:?}, {aufziehen:?}"));
    c.check(stand(&s) == vorher, || String::from("ein abgewiesener Griff änderte das Gerät"));
    // without a device there is nothing to sit down for; the figure stands while it works
    if let Ok(mut leer) = bank_spiel(d) {
        leer.benutzen("werkbank");
        c.check(!leer.am_werk() && leer.meldung.as_ref().is_some_and(|m| m.text.contains("nichts zu tun")), || String::from("an die leere Werkbank gesetzt"));
    }
    let ort = s.ort();
    for _ in 0..60 {
        s.tick(&Eingabe { vor: 1.0, laufen: true, ..Eingabe::default() });
    }
    c.check((s.ort() - ort).length() < 1e-6, || String::from("die Figur geht, während sie an der Werkbank sitzt"));
    // turning is bounded, and the pointer finds a part of the turned device
    for _ in 0..300 {
        s.tick(&bank(Bankeingabe { drehen: [0.05, 0.05], ..Bankeingabe::default() }));
    }
    let ok = s.werkbank.as_ref().is_some_and(|b| b.dreh[0] < 0.71 && b.dreh[1] < 0.33 && b.dreh[0] > 0.6);
    let z = s.werkbank.as_ref().and_then(|b| b.zeiger_auf(Wahl::Teil(0)));
    s.tick(&bank(Bankeingabe { zeiger: z, ..Bankeingabe::default() }));
    c.check(ok && s.werkbank.as_ref().is_some_and(|b| b.wahl == Wahl::Teil(0)), || format!("gedreht: {:?}, der Zeiger trifft {:?}", s.werkbank.as_ref().map(|b| b.dreh), s.werkbank.as_ref().map(|b| b.wahl)));
}

fn speichern(c: &mut Ctx, d: &Arc<Daten>) {
    let hand = Handwerker { zeiger: false, erst_falsch: false };
    for (g, f) in [(0u8, vec![0u8, 2]), (2, vec![0, 1]), (3, vec![0])] {
        let Ok(mut s) = am_tisch(d, g, &f) else { continue };
        let id = &d.geraete[g as usize].id;
        let mut n = 0;
        for t in 0..60 * 60 {
            let Some(b) = s.werkbank.as_ref() else { break };
            if b.arbeit.as_ref().is_some_and(|a| a.fertig) {
                break;
            }
            let e = hand.eingabe(b);
            s.tick(&bank(e));
            if t % 200 != 199 {
                continue;
            }
            n += 1;
            let bytes = speicher::speichern(&s);
            let Ok(mut neu) = bank_spiel(d) else { continue };
            let ok = speicher::laden(&mut neu, &bytes);
            c.check(ok.is_ok() && speicher::speichern(&neu) == bytes && !neu.am_werk(), || format!("{id} nach {t} Takten: {ok:?}, nicht dieselben Bytes oder noch am Tisch"));
            // stood up by the save: sits down, goes on
            neu.benutzen("werkbank");
            let (fertig, nein) = reparieren(&mut neu, hand);
            c.check(fertig.is_some() && nein == 0, || format!("{id}: aus dem Spielstand nach {t} Takten nicht fertig geworden"));
            // every third cut of it refused, the game as it was
            if n == 2 {
                let Ok(mut leer) = bank_spiel(d) else { continue };
                let vorher = speicher::speichern(&leer);
                let mut angenommen = 0;
                for len in (0..bytes.len()).step_by(3) {
                    angenommen += speicher::laden(&mut leer, &bytes[..len]).is_ok() as u32;
                }
                let mut b = bytes.clone();
                for i in (0..b.len()).step_by(5) {
                    b[i] ^= 0x20;
                    angenommen += speicher::laden(&mut leer, &b).is_ok() as u32;
                    b[i] ^= 0x20;
                }
                c.check(angenommen == 0 && speicher::speichern(&leer) == vorher, || format!("{id}: {angenommen} beschädigte Spielstände angenommen"));
            }
        }
        c.check(n > 2, || format!("{id}: nur {n} Spielstände"));
    }
    // a save from before the bench: the watch not yet mended, mended and paid
    if let Ok(mut alt) = crate::t_spiel::nachbau_spiel() {
        let wirke = |s: &mut Spiel, t: &str| {
            if let Ok(fx) = Effects::parse(t) {
                let _ = s.story.apply(&fx);
            }
        };
        wirke(&mut alt, "start taschenuhr; give taschenuhr");
        let offen = speicher::speichern(&alt);
        wirke(&mut alt, "set uhr.offen; set uhr.repariert; finish taschenuhr; take taschenuhr");
        let fertig = speicher::speichern(&alt);
        if let Ok(mut n) = bank_spiel(d) {
            let ok = speicher::laden(&mut n, &offen).is_ok();
            n.benutzen("werkbank");
            c.check(ok && n.am_werk() && n.werkbank.as_ref().is_some_and(|b| b.arbeit.as_ref().is_some_and(|a| a.geraet == 0)), || String::from("ein Spielstand von früher: die Uhr liegt nicht auf der Werkbank"));
        }
        if let Ok(mut n) = bank_spiel(d) {
            let ok = speicher::laden(&mut n, &fertig).is_ok();
            c.check(ok && n.werkbank.as_ref().is_some_and(|b| matches!(b.laden, Laden::Wartet(_)) && b.kunde == 1), || String::from("ein Spielstand von früher nach der Uhr: der erste Kunde kommt nicht"));
        }
        // and a save with the bench loads into a game without it
        if let (Ok(mit), Ok(mut ohne)) = (am_tisch(d, 1, &[0]), crate::t_spiel::nachbau_spiel()) {
            c.check(speicher::laden(&mut ohne, &speicher::speichern(&mit)).is_ok() && ohne.werkbank.is_none(), || String::from("ein Spielstand mit Werkbank lädt nicht in ein Spiel ohne sie"));
        }
    }
}

/// what must hold at the marks of the bench's play
fn marken(c: &mut Ctx, wo: &str, p: &Spieler, st: &[(&'static str, i64, QuestState, QuestState, bool, u32)]) {
    c.check(p.fehler.is_none(), || format!("{wo}: das Spiel an der Werkbank scheitert: {}", p.fehler.clone().unwrap_or_default()));
    let names: Vec<&str> = st.iter().map(|s| s.0).collect();
    c.check(names == ["auftrag", "repariert", "bezahlt", "brief", "regal", "geholt", "ende"], || format!("{wo}: die Marken {names:?}"));
    for (m, geld, uhr, kamin, am_werk, federn) in st {
        let ok = match *m {
            "auftrag" => *geld == 1200 && matches!(uhr, QuestState::Active(0)),
            // (the quest's steps went with the hands: open, a spring from the drawers, fitted)
            "repariert" => matches!(uhr, QuestState::Active(3)) && *am_werk && *federn == 0,
            "bezahlt" => *geld == 1550 && *uhr == QuestState::Done,
            "brief" => *kamin == QuestState::NotStarted,
            "regal" => matches!(kamin, QuestState::Active(1)) && !*am_werk,
            "geholt" | "ende" => *geld == 1550 + 480 && *kamin == QuestState::Done,
            _ => false,
        };
        c.check(ok, || format!("{wo}: bei „{m}“: {geld} Pfennig, die Taschenuhr {uhr:?}, die Kaminuhr {kamin:?}, am Tisch {am_werk}, Federn {federn}"));
    }
}

type Stand = (&'static str, i64, QuestState, QuestState, bool, u32);

fn gespielt(s: &mut Spiel) -> (Summe, Spieler, Vec<Stand>) {
    let schritte = ablauf::werkstatt(&s.orte);
    let mut st: Vec<Stand> = Vec::new();
    let (sum, p) = ablauf::spielen(s, schritte, MAX_TAKTE, |m, s| st.push((m, s.geld(), s.story.quest_state("taschenuhr"), s.story.quest_state("kaminuhr"), s.am_werk(), s.story.state.inventory.count("zugfeder"))));
    (sum, p, st)
}

fn play(c: &mut Ctx, d: &Arc<Daten>) {
    let Ok(mut s) = bank_spiel(d) else { return };
    let (sum, p, st) = gespielt(&mut s);
    marken(c, "Nachbau", &p, &st);
    if let Ok(mut s2) = bank_spiel(d) {
        let (sum2, _, _) = gespielt(&mut s2);
        c.check(sum2 == sum, || format!("zweimal gespielt: {:016x} und {:016x}", sum.h, sum2.h));
    }
    c.check(sum.h == SUMME_ABLAUF, || format!("die Prüfsumme des Spiels an der Werkbank ist {:016x}, nicht {SUMME_ABLAUF:016x}", sum.h));
    c.note(&format!("reparatur ablauf={:016x} values={} ({} Takte, {:.0} s)", sum.h, sum.n, s.takt, s.takt as f64 / 60.0));
}

/// the checksum of the bench's play in the replica (`game2 --sums`)
pub fn summe() -> Option<String> {
    let d = Arc::new(Daten::eingebaut().ok()?);
    let mut s = bank_spiel(&d).ok()?;
    let (sum, p, _) = gespielt(&mut s);
    Some(match &p.fehler {
        None => format!("game2 sums werkbank={:016x} values={}\n", sum.h, sum.n),
        Some(f) => format!("game2: werkbank: {f}\n"),
    })
}

fn kundschaft(c: &mut Ctx, d: &Arc<Daten>) {
    let Ok(mut s) = bank_spiel(d) else { return };
    // (the coachman's watch is done)
    if let Ok(fx) = Effects::parse("start taschenuhr; finish taschenuhr") {
        let _ = s.story.apply(&fx);
    }
    let hand = Handwerker { zeiger: true, erst_falsch: false };
    let anfang = s.geld();
    let letzter = d.kunden.len() - 1;
    let (mut briefe, mut geraete, mut glocken, mut t) = (0, Vec::new(), 0, 0u64);
    let mut geld_nach: Vec<i64> = Vec::new();
    let (mut laeuft_seit, mut bedient) = (0u32, 0);
    while t < 70 * 60 * 60 && geld_nach.len() < letzter + 5 {
        t += 1;
        let Some(b) = s.werkbank.as_ref() else { break };
        if b.bedient != bedient {
            bedient = b.bedient;
            geld_nach.push(s.geld() - anfang);
        }
        let Some(b) = s.werkbank.as_ref() else { break };
        let mut e = Eingabe::default();
        if let Some(g) = &s.gespraech {
            // a letter: read on, take it on
            match &g.anzeige {
                game2_core::spiel::Anzeige::Zeile { .. } => e.weiter = true,
                game2_core::spiel::Anzeige::Wahl(_) => e.antwort = Some(0),
            }
        } else if b.an {
            if b.arbeit.as_ref().is_some_and(|a| a.fertig) {
                laeuft_seit += 1;
                e.bank.verlassen = laeuft_seit > 60;
            } else {
                laeuft_seit = 0;
                e.bank = hand.eingabe(b);
            }
        } else if b.laden == Laden::Theke {
            briefe += 1;
            s.benutzen("theke");
        } else if b.laden == Laden::Bank && b.blende <= 0.0 && b.arbeit.as_ref().is_some_and(|a| !a.fertig) {
            geraete.push(b.arbeit.as_ref().map_or(0, |a| a.geraet));
            s.benutzen("werkbank");
        }
        s.tick(&e);
        glocken += s.ereignisse.iter().filter(|e| matches!(e, Ereignis::Bank(game2_core::reparatur::Banklaut::Glocke))).count();
    }
    c.check(geld_nach.len() == letzter + 5 && briefe >= letzter + 3, || format!("{} Kunden bedient, {briefe} Briefe in {} Minuten", geld_nach.len(), t / 3600));
    let fertig = d.kunden.iter().take(letzter).skip(1).all(|k| s.story.quest_state(&k.id) == QuestState::Done);
    c.check(fertig, || String::from("nicht jeder Auftrag der Kunden ist erledigt"));
    // what they owe is what came, the honey with it; the creditor's 20 marks (with the 12 of the start and the coachman's
    // 3.50) after a few jobs
    let soll: i64 = d.kunden.iter().take(letzter).map(|k| k.lohn).sum();
    let bis = geld_nach.get(letzter).copied().unwrap_or(0);
    let schuldet = s.werkbank.as_ref().and_then(|b| b.schuldet).map_or(0, |x| x.1);
    c.check(bis >= soll && s.story.state.inventory.count("honig") == 1, || format!("{bis} Pfennig nach allen Kunden statt {soll} (offen {schuldet}), {} Gläser Honig", s.story.state.inventory.count("honig")));
    let rate = geld_nach.iter().position(|g| g + 1200 + 350 >= 2000);
    c.check(rate.is_some_and(|k| (1..=4).contains(&k)), || format!("Hagedorns Rate nach {rate:?} Kunden"));
    let mut arten = geraete.clone();
    arten.sort_unstable();
    arten.dedup();
    c.check(arten.len() == d.geraete.len() && glocken == 0, || format!("{} verschiedene Geräte; die Ladenglocke klang {glocken} Mal, obwohl der Spieler auf dem Markt steht", arten.len()));
    c.note(&format!("{} Kunden in {} Minuten Spielzeit, {} Pfennig; Hagedorns Rate von 20 Mark nach dem {}. Kunden; die Geräte {:?}", geld_nach.len(), t / 3600, s.geld() - anfang, rate.map_or(0, |k| k), geraete));
    // what is offered for a part at each moment agrees with what it does (no choice that only says no)
    let Ok(mut s) = am_tisch(d, 1, &[0, 2]) else { return };
    let mut nein = 0;
    for _ in 0..40 * 60 {
        let Some(b) = s.werkbank.as_ref() else { break };
        for w in b.ziele() {
            if let Wahl::Teil(i) = w {
                nein += matches!(b.anweisung_teil(i), Anweisung::Verdeckt(_) | Anweisung::Fehlt(_) | Anweisung::Nichts) as u32;
            }
        }
        let e = hand.eingabe(b);
        s.tick(&bank(e));
    }
    c.check(nein == 0, || format!("{nein} Mal stand mit den Tasten etwas zur Wahl, das gerade nicht geht"));
}

fn dauer(c: &mut Ctx, d: &Arc<Daten>) {
    let (Ok(mut ohne), Ok(mut mit), Ok(mut sitzt)) = (crate::t_spiel::nachbau_spiel(), bank_spiel(d), am_tisch(d, 2, &[0, 1])) else { return };
    let hand = Handwerker { zeiger: true, erst_falsch: false };
    let n = 900u64;
    let us = |s: &mut Spiel, arbeitet: bool| {
        let t0 = plat::time_us();
        for _ in 0..n {
            let e = if arbeitet { s.werkbank.as_ref().map_or(Bankeingabe::default(), |b| hand.eingabe(b)) } else { Bankeingabe::default() };
            s.tick(&bank(e));
        }
        (plat::time_us() - t0) as f64 / n as f64
    };
    let (a, b, w) = (us(&mut ohne, false), us(&mut mit, false), us(&mut sitzt, true));
    // (a millisecond is the share of a part of wave 5; a busy machine may take several times as long)
    c.check(w - a < 1000.0, || format!("ein Takt an der Werkbank dauert {w:.0} us, ohne sie {a:.0}"));
    c.note(&format!("ein Takt: ohne Werkbank {a:.1} us, mit ihr {b:.1}, während die Hände arbeiten {w:.1}"));
}

fn welt(c: &mut Ctx, d: &Arc<Daten>) {
    let Some(dir) = crate::welt::ordner() else {
        c.note("ohne gebackene Welt: das Modell der Geräte und das Spiel in der Welt nicht geprüft");
        return;
    };
    let w = match crate::welt::Welt::laden(&dir) {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    match w.modell("geraete") {
        Ok(Some(doc)) => {
            let mut fehlt: Vec<String> = Vec::new();
            for g in &d.geraete {
                for t in &g.teile {
                    let vorn = format!("{} {}", g.id, t.id);
                    if !doc.nodes.iter().any(|n| n.name == vorn || n.name.starts_with(&format!("{vorn} "))) {
                        fehlt.push(vorn);
                    }
                }
            }
            c.check(fehlt.is_empty(), || format!("im gebackenen Modell der Geräte fehlen {fehlt:?}"));
        }
        Ok(None) => {
            c.note("die Welt ist ohne die Geräte gebacken (python apps/game2/tools/welt.py)");
        }
        Err(e) => {
            c.check(false, || e);
        }
    }
    if c.quick {
        return;
    }
    if let Ok((mut s, _)) = crate::t_spiel::welt_spiel(&w) {
        s.einrichten(d.clone());
        let (sum, p, st) = gespielt(&mut s);
        marken(c, "Welt", &p, &st);
        c.note(&format!("in der Welt ablauf={:016x} values={}", sum.h, sum.n));
    }
}

// t_spiel -- the groups spiel, speichern and welt, and --sums: the scripted play of game2_core (ablauf.rs: the coachman's
// watch from the job to the pay, the door, the bench, the drawers, the ledger, the creditor, the car) in the replica of the
// market (welt::nachbau: the same places as the baked world, boxes for walls and furniture) and in the baked world
//
//   spiel       the play runs to its end; at each of its marks what must hold: the quest begun and the watch in the
//               pocket, the door unlocked and open, the figure in the room standing on its floor, the watch repaired, paid
//               (12,00 + 3,50 M), the creditor met, in the car, the car moved, out of it beside the car on the ground; the
//               closed door stops a figure that walks into it, the door does not shut on one standing in it, the car does
//               not let one out while it drives; twice the same checksum
//   speichern   a save at each mark laid over a new game, the play continued from there: the same state at the end as
//               without saving (the car within a centimetre: its wheels' inner state starts from rest); save, load, save
//               gives the same bytes; every cut and a flipped bit of a save refused, the game left as it was
//   welt        the same play in the baked world (its four blocks' collision, in which the door's leaves are not, the furniture of
//               werkstatt.jfs, the bounds); the anchors the bake printed (welt.txt) as orte.jfs has them (the shop door
//               and the room from the house's frame, to the print's rounding); the start, the people and the car on the
//               ground of the baked town (within 2 cm); SKIP without it (python apps/game2/tools/welt.py)

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::ablauf::{self, Schritt, Spieler, Summe};
use game2_core::inhalt::Inhalt;
use game2_core::orte::Orte;
use game2_core::spiel::{Eingabe, Modus, Spiel};
use game2_core::{speicher, welt};
use physics::Vec3;

use crate::{out, Ctx};

/// the longest play (ticks): 6 minutes
const MAX_TAKTE: u64 = 6 * 60 * 60;

/// a game in the replica of the market
pub fn nachbau_spiel() -> Result<Spiel, String> {
    let orte = Arc::new(Orte::eingebaut()?);
    let inhalt = Arc::new(Inhalt::eingebaut()?);
    let mut s = Spiel::neu(orte.clone(), inhalt, &welt::nutzdinge_nachbau());
    welt::nachbau(&mut s.sim, &orte);
    Ok(s)
}

/// a game in the baked world (the collision around the quarter at once) -> the game, the collision's triangles
pub fn welt_spiel(w: &crate::welt::Welt) -> Result<(Spiel, usize), String> {
    let orte = Arc::new(Orte::eingebaut()?);
    let inhalt = Arc::new(Inhalt::eingebaut()?);
    let innen = crate::welt::Innen::aus(&w.werkstatt, &orte)?;
    let mut s = Spiel::neu(orte.clone(), inhalt, &innen.nutz);
    let dreiecke = crate::szene::zellen_laden(w, &mut s.sim, &orte)?;
    welt::statisch(&mut s.sim, &innen.pos, &innen.idx).ok_or("die Möbel der Werkstatt: kein gültiges Netz")?;
    welt::grenzen(&mut s.sim, &orte);
    Ok((s, dreiecke))
}

/// what holds at a mark of the play
#[derive(Clone, Debug)]
struct Stand {
    marke: &'static str,
    takt: u64,
    modus: Modus,
    ort: Vec3,
    steht: bool,
    im_raum: bool,
    tuer: (bool, bool, f64),
    auftrag: game::story::QuestState,
    geld: i64,
    uhr: u32,
    flags: Vec<String>,
    auto: Vec3,
    speicher: Vec<u8>,
    kern: Summe,
}

fn stand(m: &'static str, s: &Spiel) -> Stand {
    Stand {
        marke: m,
        takt: s.takt,
        modus: s.modus,
        ort: s.ort(),
        steht: s.figur.grounded,
        im_raum: s.orte.werkstatt.im_raum(s.ort()),
        tuer: (s.tuer.aufgeschlossen, s.tuer.offen, s.tuer.auf),
        auftrag: s.story.quest_state("taschenuhr"),
        geld: s.geld(),
        uhr: s.story.state.inventory.count("taschenuhr"),
        flags: s.story.state.flags.iter().cloned().collect(),
        auto: s.auto_lage().pos,
        speicher: speicher::speichern(s),
        kern: kern(s),
    }
}

/// the play with a snapshot at each mark -> checksum, the player, the snapshots
fn spielen(s: &mut Spiel) -> (Summe, Spieler, Vec<Stand>) {
    let schritte = ablauf::geschichte(&s.orte);
    let mut staende: Vec<Stand> = Vec::new();
    let (sum, p) = ablauf::spielen(s, schritte, MAX_TAKTE, |m, s| staende.push(stand(m, s)));
    (sum, p, staende)
}

/// the checks of a play's marks (the replica and the baked world alike)
fn pruefe_ablauf(c: &mut Ctx, wo: &str, s: &Spiel, p: &Spieler, st: &[Stand]) {
    c.check(p.fehler.is_none(), || format!("{wo}: das Spiel scheitert: {}", p.fehler.clone().unwrap_or_default()));
    let names: Vec<&str> = st.iter().map(|s| s.marke).collect();
    c.check(names == ["auftrag", "tuer", "drinnen", "repariert", "bezahlt", "schulden", "auto", "gefahren", "ende"], || format!("{wo}: die Marken {names:?}"));
    let get = |m: &str| st.iter().find(|s| s.marke == m);
    use game::story::QuestState;
    if let Some(a) = get("auftrag") {
        c.check(matches!(a.auftrag, QuestState::Active(0)) && a.uhr == 1, || format!("{wo}: nach dem Gespräch: Auftrag {:?}, Uhren {}", a.auftrag, a.uhr));
        c.check(a.flags.iter().any(|f| f == "lindner.lohn"), || format!("{wo}: die Frage nach dem Lohn fehlt: {:?}", a.flags));
    }
    if let Some(t) = get("tuer") {
        c.check(t.tuer.0 && t.tuer.1 && t.tuer.2 == 1.0, || format!("{wo}: die Tür: aufgeschlossen, offen, auf {:?}", t.tuer));
        c.check(t.steht && !t.im_raum, || format!("{wo}: vor der Tür steht die Figur ({}) draußen ({})", t.steht, !t.im_raum));
    }
    if let Some(d) = get("drinnen") {
        let boden = s.orte.werkstatt.boden() + 0.03;
        c.check(d.im_raum && d.steht && (d.ort.y - boden).abs() < 0.01, || format!("{wo}: drinnen: im Raum {}, steht {}, die Füße bei {:.4} (Dielen {:.4})", d.im_raum, d.steht, d.ort.y, boden));
    }
    if let Some(r) = get("repariert") {
        c.check(r.flags.iter().any(|f| f == "uhr.offen") && r.flags.iter().any(|f| f == "uhr.repariert") && matches!(r.auftrag, QuestState::Active(3)), || format!("{wo}: repariert: {:?} {:?}", r.flags, r.auftrag));
    }
    if let Some(b) = get("bezahlt") {
        c.check(b.auftrag == QuestState::Done && b.geld == 1550 && b.uhr == 0, || format!("{wo}: bezahlt: {:?}, {} Pfennig, Uhren {}", b.auftrag, b.geld, b.uhr));
        c.check(b.flags.iter().any(|f| f == "ruf.uhrmacher"), || format!("{wo}: der Ruf als Uhrmacher fehlt"));
    }
    if let Some(h) = get("schulden") {
        c.check(h.flags.iter().any(|f| f == "hagedorn.kennt"), || format!("{wo}: Hagedorn nicht getroffen"));
    }
    if let (Some(a), Some(g), Some(e)) = (get("auto"), get("gefahren"), get("ende")) {
        c.check(a.modus == Modus::ImAuto, || format!("{wo}: nicht eingestiegen"));
        let weg = Vec3::new(g.auto.x - a.auto.x, 0.0, g.auto.z - a.auto.z).length();
        c.check(weg > 8.0, || format!("{wo}: der Wagen fuhr nur {weg:.2} m"));
        c.check(e.modus == Modus::ZuFuss && e.steht, || format!("{wo}: nicht ausgestiegen oder nicht auf dem Boden ({:?}, {})", e.modus, e.steht));
        let d = Vec3::new(e.ort.x - e.auto.x, 0.0, e.ort.z - e.auto.z).length();
        c.check(d > 1.0 && d < 2.0, || format!("{wo}: ausgestiegen {d:.2} m neben der Mitte des Wagens"));
        c.note(&format!("{wo}: der Wagen fuhr {weg:.1} m, das Spiel dauerte {} Takte ({:.0} s)", e.takt, e.takt as f64 / 60.0));
    }
}

/// a game that walks to the closed door and on into it for three seconds -> where the figure stands then (house frame)
fn gegen_die_tuer(s: &mut Spiel) -> Vec3 {
    let o = s.orte.clone();
    let vor = o.werkstatt.welt(Vec3::new(4.15, 0.0, 1.6));
    let mut p = Spieler::neu(alloc::vec![Schritt::Gehe { ziel: vor, laufen: false, nah: 0.2 }]);
    while !p.fertig() && s.takt < 60 * 60 {
        let e = p.eingabe(s);
        s.tick(&e);
    }
    // straight on into the door (the camera along the house's -z)
    let ziel = o.werkstatt.welt(Vec3::new(4.15, 0.28, -3.0));
    for _ in 0..180 {
        let d = ziel - s.ort();
        let soll = physics::math::atan2(-d.x, -d.z);
        let e = Eingabe { vor: 1.0, blick_x: -game::camera::wrap_angle(soll - s.kamera.yaw), ..Eingabe::default() };
        s.tick(&e);
    }
    o.werkstatt.haus(s.ort())
}

pub fn spiel(c: &mut Ctx) {
    let mut s = match nachbau_spiel() {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let (sum, p, st) = spielen(&mut s);
    pruefe_ablauf(c, "Nachbau", &s, &p, &st);
    c.note(&format!("Prüfsumme {:016x} ({} Werte)", sum.h, sum.n));
    // twice the same
    if let Ok(mut s2) = nachbau_spiel() {
        let (sum2, _, _) = spielen(&mut s2);
        c.check(sum2 == sum, || format!("zweimal gespielt: {:016x} und {:016x}", sum.h, sum2.h));
    }
    // the closed door stops the figure: it stays outside the corridor (in front of the leaves at z = -0.095 + 2.5 cm)
    if let Ok(mut s3) = nachbau_spiel() {
        let h = gegen_die_tuer(&mut s3);
        c.check(h.z > -0.02 && !s3.tuer.offen, || format!("die geschlossene Tür: die Figur kam bis z = {:.3} im Haus", h.z));
        // unlocked and open, the same walk goes in
        s3.tuer.aufgeschlossen = true;
        s3.tuer.offen = true;
        for _ in 0..80 {
            s3.tick(&Eingabe::default());
        }
        let h2 = gegen_die_tuer(&mut s3);
        c.check(h2.z < -1.5, || format!("die offene Tür: die Figur kam nur bis z = {:.3}", h2.z));
    }
    // in the doorway the door does not shut
    if let Ok(mut s4) = nachbau_spiel() {
        s4.tuer.aufgeschlossen = true;
        s4.tuer.offen = true;
        let mitte = s4.orte.werkstatt.welt(Vec3::new(4.15, 0.25, -0.6));
        s4.figur = physics::CharacterState::new(mitte);
        for _ in 0..80 {
            s4.tick(&Eingabe::default());
        }
        s4.benutzen("tuer");
        c.check(s4.tuer.offen, || String::from("die Tür schloss sich auf der Figur in ihr"));
    }
    // the car does not let one out while it moves
    if let Ok(mut s5) = nachbau_spiel() {
        s5.benutzen("auto");
        for _ in 0..120 {
            s5.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        }
        let schnell = s5.auto_tempo();
        let raus = s5.aussteigen();
        c.check(schnell > 1.0 && !raus && s5.modus == Modus::ImAuto, || format!("bei {schnell:.2} m/s ausgestiegen: {raus}"));
    }
}

/// the state a save promises to give back: all but the car's pose (its wheels' inner state starts from rest)
fn kern(s: &Spiel) -> Summe {
    let mut k = Summe::default();
    k.u(s.takt);
    k.v(s.figur.position);
    k.v(s.figur.velocity);
    k.f(s.gier);
    k.f(s.kamera.yaw);
    k.f(s.kamera.pitch);
    k.f(s.tuer.auf);
    let mut w = game::save::Writer::new();
    s.story.write_state(&mut w);
    k.bytes(&w.buf);
    k
}

pub fn speichern(c: &mut Ctx) {
    let mut s = match nachbau_spiel() {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let (_, p, st) = spielen(&mut s);
    c.check(p.fehler.is_none(), || format!("das Spiel scheitert: {}", p.fehler.clone().unwrap_or_default()));
    let auto_ende = s.auto_lage().pos;
    let schulden = st.iter().find(|m| m.marke == "schulden").map(|m| m.kern);
    let schritte = ablauf::geschichte(&s.orte);
    for m in &st {
        // a new game with the save laid over it, the play from the step after the mark
        let Ok(mut n) = nachbau_spiel() else { continue };
        let geladen = speicher::laden(&mut n, &m.speicher);
        c.check(geladen.is_ok(), || format!("{}: nicht geladen: {:?}", m.marke, geladen));
        // (the same bytes again while the car stands where it was parked; after a drive its placement goes through the
        // simulation's centre of mass and back, so its last bit may change: within a nanometre)
        let wieder = speicher::speichern(&n);
        let gefahren = matches!(m.marke, "gefahren" | "ende");
        c.check(wieder == m.speicher || gefahren && (n.auto_lage().pos - m.auto).length() < 1e-9, || format!("{}: gespeichert, geladen, gespeichert: andere Bytes", m.marke));
        c.check(kern(&n) == m.kern, || format!("{}: geladen nicht derselbe Zustand", m.marke));
        let Some(k) = schritte.iter().position(|x| *x == Schritt::Marke(m.marke)) else { continue };
        let mut q = Spieler::neu(schritte.clone());
        q.i = k + 1;
        let vor_dem_auto = matches!(m.marke, "auftrag" | "tuer" | "drinnen" | "repariert" | "bezahlt");
        let mut bei_schulden = None;
        let mut gesehen = 0;
        while !q.fertig() && n.takt < MAX_TAKTE {
            let e = q.eingabe(&n);
            while gesehen < q.marken.len() {
                if q.marken[gesehen].0 == "schulden" {
                    bei_schulden = Some(kern(&n));
                }
                gesehen += 1;
            }
            if q.fertig() {
                break;
            }
            n.tick(&e);
        }
        c.check(q.fehler.is_none(), || format!("{}: weitergespielt: {}", m.marke, q.fehler.clone().unwrap_or_default()));
        // on foot the same state as without saving (at the creditor, before the car)
        if vor_dem_auto {
            c.check(bei_schulden == schulden, || format!("{}: geladen und bis zu Hagedorn weitergespielt: {:?} statt {:?}", m.marke, bei_schulden.map(|k| k.h), schulden.map(|k| k.h)));
        }
        let d = (n.auto_lage().pos - auto_ende).length();
        c.check(d < 0.01 || !vor_dem_auto && m.marke != "schulden" && d < 0.5, || format!("{}: der Wagen steht am Ende {d:.4} m anders", m.marke));
    }
    // a save made in the middle of the creditor's first line by a version that still called the great-uncle Brenner (S13):
    // loaded, the line shows this version's text (the dialog's place is saved, its text comes from the dialog now); a
    // choice shows the answers of now
    if let Ok(mut alt) = nachbau_spiel() {
        alt.benutzen("rede:hagedorn");
        let erste = alt.gespraech.as_ref().map(|g| g.anzeige.clone());
        if let Some(g) = alt.gespraech.as_mut() {
            g.anzeige = game2_core::spiel::Anzeige::Zeile { sprecher: String::from("Herr Hagedorn"), text: String::from("Ah, Sie sind gewiss der Großneffe des alten Brenner. Hagedorn, von der Darlehenskasse.") };
        }
        let b = speicher::speichern(&alt);
        if let Ok(mut n) = nachbau_spiel() {
            let ok = speicher::laden(&mut n, &b).is_ok();
            let jetzt = n.gespraech.as_ref().map(|g| g.anzeige.clone());
            c.check(ok && jetzt == erste && matches!(&jetzt, Some(game2_core::spiel::Anzeige::Zeile { text, .. }) if text.contains("des alten Haberland")), || format!("an old save in the creditor's line: {jetzt:?}"));
            // on to the choice, saved and loaded: the same answers
            n.tick(&Eingabe { weiter: true, ..Eingabe::default() });
            n.tick(&Eingabe { weiter: true, ..Eingabe::default() });
            let wahl = n.gespraech.as_ref().map(|g| g.anzeige.clone());
            let b2 = speicher::speichern(&n);
            if let Ok(mut m) = nachbau_spiel() {
                let ok2 = speicher::laden(&mut m, &b2).is_ok();
                c.check(ok2 && matches!(&wahl, Some(game2_core::spiel::Anzeige::Wahl(a)) if !a.is_empty()) && m.gespraech.as_ref().map(|g| g.anzeige.clone()) == wahl, || format!("a save at the creditor's choice: {wahl:?}"));
            }
        }
    }
    // damaged saves: every cut, and one bit flipped at every 7th byte, refused; the game stays as it was
    if let Some(m) = st.iter().find(|m| m.marke == "repariert") {
        let Ok(mut n) = nachbau_spiel() else { return };
        let vorher = speicher::speichern(&n);
        let mut angenommen = 0;
        for len in 0..m.speicher.len() {
            if speicher::laden(&mut n, &m.speicher[..len]).is_ok() {
                angenommen += 1;
            }
        }
        let mut b = m.speicher.clone();
        for i in (0..b.len()).step_by(7) {
            b[i] ^= 0x10;
            if speicher::laden(&mut n, &b).is_ok() {
                angenommen += 1;
            }
            b[i] ^= 0x10;
        }
        c.check(angenommen == 0, || format!("{angenommen} beschädigte Spielstände angenommen"));
        c.check(speicher::speichern(&n) == vorher, || String::from("ein abgewiesener Spielstand änderte das Spiel"));
        c.note(&format!("ein Spielstand {} Bytes", m.speicher.len()));
    }
}

pub fn welt(c: &mut Ctx) {
    let Some(dir) = crate::welt::ordner() else {
        c.skip("keine gebackene Welt (python apps/game2/tools/welt.py)");
        return;
    };
    let w = match crate::welt::Welt::laden(&dir) {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let t0 = plat::time_us();
    let (mut s, dreiecke) = match welt_spiel(&w) {
        Ok(x) => x,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    c.note(&format!("die Welt aus {dir}: {} Körper in {:.2} s, {dreiecke} Dreiecke", s.sim.len(), (plat::time_us() - t0) as f64 / 1e6));
    // (the shop door's leaves are the game's: the bake leaves them out of the collision, the opening is free of the world)
    let ws = &s.orte.werkstatt;
    let (a, b) = (ws.welt(Vec3::new(4.15, 1.3, 1.0)), ws.welt(Vec3::new(4.15, 1.3, -1.5)));
    let frei = s.sim.world().ray_cast(a, (b - a).normalize_or_zero(), (b - a).length(), &physics::Filter::mask(welt::EBENE_WELT)).is_none();
    c.check(frei, || String::from("die geschlossene Ladentür steht in der Kollision der Welt"));
    anker_und_boden(c, &dir, &s);
    let (sum, p, st) = spielen(&mut s);
    pruefe_ablauf(c, "Welt", &s, &p, &st);
    c.note(&format!("Prüfsumme {:016x} ({} Werte)", sum.h, sum.n));
    // the closed door stops a figure in the baked world too
    if let Ok((mut s2, _)) = welt_spiel(&w) {
        let h = gegen_die_tuer(&mut s2);
        c.check(h.z > -0.02, || format!("die geschlossene Tür der Welt: die Figur kam bis z = {:.3} im Haus", h.z));
    }
}

/// the anchors of the bake (welt.txt: "anker NAME x y z gier G", as the town's script printed them, rounded to 1 cm and
/// 0.1 degrees) against orte.jfs, and the ground under the places of orte.jfs in the baked town
fn anker_und_boden(c: &mut Ctx, dir: &str, s: &Spiel) {
    let o = &s.orte;
    let w = &o.werkstatt;
    let txt = plat::read_file(&format!("{dir}/welt.txt")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut gebacken: Vec<(String, Vec3, f64)> = Vec::new();
    for l in txt.lines() {
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.len() == 7 && t[0] == "anker" && t[5] == "gier" {
            if let (Ok(x), Ok(y), Ok(z), Ok(g)) = (t[2].parse::<f64>(), t[3].parse::<f64>(), t[4].parse::<f64>(), t[6].parse::<f64>()) {
                gebacken.push((String::from(t[1]), Vec3::new(x, y, z), g));
            }
        }
    }
    let finde = |n: &str| gebacken.iter().find(|a| a.0 == n).map(|a| (a.1, a.2));
    let nah = |a: Vec3, b: Vec3| (a.x - b.x).abs() <= 0.006 && (a.y - b.y).abs() <= 0.006 && (a.z - b.z).abs() <= 0.006;
    let t = &w.tuer;
    let tuer = w.welt(Vec3::new(0.5 * (t.fluegel[0].angel[0] + t.fluegel[1].angel[0]), t.schwelle, 0.0));
    let raus = w.drehung().rotate(Vec3::new(0.0, 0.0, 1.0));
    let gier = game2_core::orte::gier_von(raus.x, raus.z).to_degrees();
    c.check(finde("werkstatt_tuer").is_some_and(|(p, g)| nah(p, tuer) && (g - gier).abs() <= 0.051), || format!("die Tür der Werkstatt: gebacken {:?}, orte.jfs {tuer:?} Gier {gier:.3}", finde("werkstatt_tuer")));
    c.check(finde("werkstatt_raum").is_some_and(|(p, _)| nah(p, w.raum_mitte())), || format!("der Raum der Werkstatt: gebacken {:?}, orte.jfs {:?}", finde("werkstatt_raum"), w.raum_mitte()));
    for (n, p) in &o.anker {
        if let Some((q, _)) = finde(n) {
            c.check((p.x - q.x).abs() <= 0.006 && (p.z - q.z).abs() <= 0.006, || format!("der Anker {n}: gebacken {q:?}, orte.jfs {p:?}"));
        }
    }
    c.note(&format!("{} Anker im Backen, {} davon in orte.jfs", gebacken.len(), o.anker.iter().filter(|(n, _)| finde(n).is_some()).count()));
    // the ground under the start, the people and the car (the town's collision)
    let boden = |p: Vec3| {
        s.sim.world().ray_cast(Vec3::new(p.x, p.y + 1.0, p.z), Vec3::new(0.0, -1.0, 0.0), 3.0, &physics::Filter::mask(welt::EBENE_WELT)).map(|(_, h)| h.point.y)
    };
    let mut orte_: Vec<(String, Vec3)> = alloc::vec![(String::from("start"), o.start.ort), (String::from("auto"), o.auto.ort)];
    for p in &o.leute {
        orte_.push((p.name.clone(), p.ort.ort));
    }
    for (n, p) in orte_ {
        let b = boden(p);
        c.check(b.is_some_and(|y| (y - p.y).abs() <= 0.02), || format!("{n}: orte.jfs y = {:.3}, der Boden der Stadt dort {b:?}", p.y));
    }
}

/// --sums: the checksums of the scripted play
pub fn sums() -> i32 {
    let mut s = match nachbau_spiel() {
        Ok(s) => s,
        Err(e) => {
            out(&format!("game2: {e}\n"));
            return 1;
        }
    };
    let (sum, p, _) = spielen(&mut s);
    if let Some(f) = &p.fehler {
        out(&format!("game2: {f}\n"));
        return 1;
    }
    out(&format!("game2 sums nachbau={:016x} values={}\n", sum.h, sum.n));
    // (wave 5) the town's people alone, two minutes of the market
    match crate::t_passanten::sums() {
        Ok((h, n)) => out(&format!("game2 sums leute={h:016x} values={n}\n")),
        Err(e) => out(&format!("game2: leute: {e}\n")),
    }
    if let Some(dir) = crate::welt::ordner() {
        if let Ok(w) = crate::welt::Welt::laden(&dir) {
            if let Ok((mut s, _)) = welt_spiel(&w) {
                let (sum, p, _) = spielen(&mut s);
                match &p.fehler {
                    None => out(&format!("game2 sums welt={:016x} values={}\n", sum.h, sum.n)),
                    Some(f) => out(&format!("game2: welt: {f}\n")),
                }
            }
        }
    }
    // (wave 5, part 2) the errands and the shift, in the whole town
    if let Some(z) = crate::welt::ordner().and_then(|d| crate::welt::Welt::laden(&d).ok()).and_then(|w| crate::t_tag::zeile(&w)) {
        out(&z);
    }
    // (wave 5) the play of the workshop's bench, in the replica
    if let Some(z) = crate::t_reparatur::summe() {
        out(&z);
    }
    // (wave 5, the story) the way through the six chapters, in the replica
    if let Some(h) = crate::t_kapitel::summen() {
        out(&format!("game2 sums kapitel={h:016x}\n"));
    }
    // (wave 5 part 2) castle Hohenkalm's doors and its clock
    out(&crate::t_schloss::sums());
    0
}

// t_drohnenkisten -- (Munster) game2 --test drohnenkisten: the small drones in their boxes (game2_core drohnenkiste.rs), driven by the game's own
// input, without a window
//
//   daten       the kinds, their boxes and handles are those of the content's data; what stands on the map for each has a collision
//   regal       the shelf's boxes stand at their places and sleep; one is picked by looking at it and E; the shelf gives out more, not without end
//   haende      the figure's hands are at the box in every step standing and kneeling, no arm stretched beyond its reach, the box clear of his chest
//   tragen      carried: always before him, no weapon, no running; put down: at rest where it is put, the weapon back
//   stapeln     one on another of its kind stands in its hollows; not into a wall
//   laden       into a lorry until it is full: none in another, all inside, none lost on the way; out again, the last one first
//   klappe      into each civilian car: in its place in the shelter, its gate shut at first, opened, shut again by driving off, all still there
//   aufstellen  the outline green on level ground, red on a slope and where something stands; set up it is there and solid, packed it is gone
//   zurueck     R, a fight, getting in with a box in the hands

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart};
use game2_core::daten::{Daten, Wert};
use game2_core::drohnenkiste::{drohne_in, regalplaetze, Ladeflaeche, ARTEN, AUFBAU, ERSTE, REGAL, VORRAT};
use game2_core::ladung::{Halt, SORTEN};
use game2_core::munster::{Gelaende, Kollision, LAGER_Y};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use physics::{CharacterState, Vec3};

use crate::t_ladung::{halt, wo};
use crate::t_panzer::lauf;
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let mut alle = || -> Result<(), String> {
        daten(c)?;
        flaeche(c);
        regal(c, &g)?;
        haende(c)?;
        tragen(c, &g)?;
        stapeln(c, &g)?;
        laden(c, &g)?;
        klappe(c, &g)?;
        aufstellen(c, &g)?;
        skript(c, &g)?;
        zurueck(c, &g)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// the training area with its forklift, the shelf's boxes and what `hat` says, the player before the shelf
pub fn spiel(g: &Arc<Gelaende>, hat: impl Fn(Art) -> bool) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    s.bewaffnen("g95", "p8")?;
    crate::app::munster_hinstellen(&mut s, |a| a == Art::Stapler || hat(a));
    hin(&mut s, REGAL[0], REGAL[1] + 2.2, 0.0);
    lauf(&mut s, 60, &NICHTS);
    Ok(s)
}

/// the player at a place, his view turned so (0: to the north)
pub fn hin(s: &mut Spiel, x: f64, z: f64, gier: f64) {
    let y = s.karte.as_ref().map_or(LAGER_Y, |k| k.hoehe(x, z));
    s.figur = CharacterState::new(Vec3::new(x, y + 0.02, z));
    (s.kamera.yaw, s.kamera.pitch, s.gier) = (gier, 0.0, gier);
    s.kamera_setzen();
    lauf(s, 12, &NICHTS);
}

/// the first box of a kind among the loads
pub fn kiste(s: &Spiel, art: &str) -> usize {
    let a = ARTEN.iter().position(|a| a.art == art).unwrap_or(0);
    s.gefecht.as_ref().and_then(|g| g.ladung.stuecke.iter().position(|x| x.sorte == ERSTE + a)).unwrap_or(0)
}

/// it is put into his hands wherever it stands
pub fn nimm(s: &mut Spiel, n: usize) -> bool {
    s.kiste_nehmen(n) && s.traegt()
}

fn sagt(s: &Spiel) -> String {
    s.meldung.as_ref().map_or(String::new(), |m| m.text.clone())
}

fn daten(c: &mut Ctx) -> Result<(), String> {
    let d = Daten::lesen(include_str!("../content/geraet/drohnenkiste_masse.jfs"))?;
    let l = d.get("KISTEN").and_then(|v| v.liste()).ok_or("KISTEN fehlt")?;
    c.check(l.len() == ARTEN.len() && SORTEN.len() == ERSTE + ARTEN.len(), || format!("{} Kisten in den Daten, {} im Spiel, {} Sorten", l.len(), ARTEN.len(), SORTEN.len()));
    let tief = d.get("MULDE_TIEF").and_then(Wert::zahl).unwrap_or(0.0);
    let masse = Kollision::eingebaut()?;
    for (k, (w, a)) in l.iter().zip(&ARTEN).enumerate() {
        let z = |n: &str| w.get(n).and_then(Wert::zahl).unwrap_or(f64::NAN);
        let so = &SORTEN[ERSTE + k];
        c.check(w.get("art").and_then(Wert::text) == Some(a.art) && w.get("name").and_then(Wert::text) == Some(a.name), || format!("{k}: {} / {}", a.art, a.name));
        let soll = [0.5 * z("laenge"), 0.5 * (z("hoehe") - tief), 0.5 * z("breite"), z("masse")];
        let ist = [so.halb.x, so.halb.y, so.halb.z, so.masse];
        c.check(soll.iter().zip(ist).all(|(a, b)| (a - b).abs() < 1e-9), || format!("{}: {ist:?} statt {soll:?}", a.art));
        let g = w.get("griffe").and_then(|v| v.liste()).and_then(|v| v.first()).and_then(|v| v.zahlen::<3>()).unwrap_or([f64::NAN; 3]);
        c.check((g[0] - a.griff[0]).abs() < 1e-9 && (g[1] - a.griff[1]).abs() < 1e-9, || format!("{}: der Griff bei {g:?} statt {:?}", a.art, a.griff));
        c.check(so.datei == format!("drohnenkiste_{}", a.art) && so.name.ends_with(a.name) && a.heben.starts_with(a.name), || format!("{}: {} {}", a.art, so.datei, so.name));
        c.check(masse.hat(a.bau) && game2_core::munster::DROHNEN.iter().any(|x| x.0 == a.bau), || format!("{}: {} steht nirgends", a.art, a.bau));
    }
    let r = regalplaetze()?;
    c.check(r.len() == ARTEN.len() && (0..ARTEN.len()).all(|a| r.iter().filter(|x| x.0 == a).count() == 1), || String::from("nicht jede Drohne hat einen Platz im Regal"));
    let mut lkw = 0;
    for b in Bauart::alle()? {
        let Some(f) = b.ladeflaeche else { continue };
        lkw += 1;
        c.check(f.boden > 0.3 && f.boden < 1.8 && f.von < f.bis - 0.5 && f.halb > 0.4 && f.hoch > 0.3 && f.von > b.mitte.z - b.halb.z - 0.3, || format!("{:?}: {f:?}", b.art));
    }
    c.check(lkw >= 5, || format!("nur {lkw} Fahrzeuge nehmen Kisten"));
    Ok(())
}

/// the room on a bed: none in another, all inside, on the floor first, as many as it holds
fn flaeche(c: &mut Ctx) {
    for (f, a, wenigstens) in [
        (Ladeflaeche { boden: 0.78, von: -2.69, bis: -1.15, halb: 0.555, hoch: 0.5, tore: [None; 2] }, 5, 2),
        (Ladeflaeche { boden: 0.78, von: -2.69, bis: -1.15, halb: 0.70, hoch: 0.95, tore: [None; 2] }, 6, 4),
        (Ladeflaeche { boden: 1.5, von: -3.4, bis: 0.0, halb: 1.15, hoch: 1.2, tore: [None; 2] }, 0, 60),
    ] {
        let h = SORTEN[ERSTE + a].halb;
        let mut da: Vec<(Vec3, Vec3)> = Vec::new();
        while let Some((m, laengs)) = f.frei(h, &da) {
            let q = if laengs { Vec3::new(h.z, h.y, h.x) } else { h };
            let drin = m.x.abs() + q.x < f.halb + 1e-6 && m.z - q.z > f.von - 1e-6 && m.z + q.z < f.bis + 1e-6 && m.y - q.y > f.boden - 1e-6 && m.y + q.y < f.boden + f.hoch.max(2.0 * q.y) + 1e-6;
            let frei = da.iter().all(|(o, p)| (m.x - o.x).abs() > q.x + p.x || (m.z - o.z).abs() > q.z + p.z || (m.y - o.y).abs() > q.y + p.y - 0.005);
            c.check(drin && frei, || format!("{}: die {}. Kiste bei {m:?} ragt hinaus oder in eine andere", ARTEN[a].art, da.len() + 1));
            da.push((m, q));
            if da.len() > 400 {
                break;
            }
        }
        c.check(da.len() >= wenigstens && da.len() <= 400, || format!("{}: nur {} Kisten auf {f:?}", ARTEN[a].art, da.len()));
    }
}

fn regal(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, |_| false)?;
    lauf(&mut s, 120, &NICHTS);
    let plaetze = regalplaetze()?;
    for &(a, ort, _) in &plaetze {
        let n = kiste(&s, ARTEN[a].art);
        let i = wo(&s, n);
        let soll = Vec3::new(REGAL[0], LAGER_Y, REGAL[1]) + ort;
        let schlaeft = s.gefecht.as_ref().is_some_and(|g| !s.sim.is_awake(g.ladung.stuecke[n].koerper));
        c.check((i.pos - soll).length() < 0.03 && schlaeft && halt(&s, n) == Halt::Frei, || format!("{} im Regal: {:?} statt {soll:?}, schläft {schlaeft}", ARTEN[a].art, i.pos));
    }
    // ---- looked at from before the shelf: E takes the one that is looked at
    for (name, seite) in [("rq_20_puma", 0.92), ("spy_ranger_330", 0.80)] {
        let n = kiste(&s, name);
        hin(&mut s, REGAL[0] + seite, REGAL[1] + 1.55, 0.0);
        let soll = ARTEN.iter().find(|a| a.art == name).map_or("", |a| a.heben);
        let mut da = false;
        for k in 0..40 {
            s.kamera.pitch = 0.35 - 0.03 * k as f64;
            s.kamera_setzen();
            lauf(&mut s, 2, &NICHTS);
            if s.hinweis.as_ref().is_some_and(|h| h.text == soll) {
                da = true;
                break;
            }
        }
        c.check(da, || format!("{name}: kein Hinweis „{soll}“ vor dem Regal"));
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        c.check(s.traegt() == da && s.getragene().is_some_and(|a| a.art == name) == da && halt(&s, n) == Halt::Hand, || format!("{name}: E nimmt sie nicht"));
        // (the tick that takes it says nothing yet)
        lauf(&mut s, 1, &NICHTS);
        c.check(s.hinweis.as_ref().is_some_and(|h| h.text == "Kiste abstellen"), || format!("{name}: in der Hand steht {:?} statt „Kiste abstellen“", s.hinweis.as_ref().map(|h| &h.text)));
        // (away from the shelf with it)
        hin(&mut s, REGAL[0] + 6.0 * seite, REGAL[1] + 9.0, core::f64::consts::PI);
        c.check(s.kiste_abstellen(false), || format!("{name}: nicht abgestellt ({})", sagt(&s)));
        lauf(&mut s, 60, &NICHTS);
    }
    // ---- more of them, but not without end
    let a = ARTEN.iter().position(|a| a.art == "rq_20_puma").unwrap_or(0);
    let mut geholt = 0;
    for k in 0..6 {
        hin(&mut s, REGAL[0] + 0.92, REGAL[1] + 1.55, 0.0);
        s.benutzen(&format!("kistennachschub:{a}"));
        if s.traegt() {
            geholt += 1;
            hin(&mut s, REGAL[0] - 8.0 + 2.0 * k as f64, REGAL[1] + 14.0, core::f64::consts::PI);
            s.kiste_abstellen(true);
        }
    }
    c.check(geholt == VORRAT && s.drohnen.vorrat(a) == 0, || format!("{geholt} neue Kisten statt {VORRAT}"));
    Ok(())
}

/// the pose with a box in every phase of the walk, standing, kneeling and in between: where the hands are at it
fn haende(c: &mut Ctx) -> Result<(), String> {
    use game2_core::gang::{Gang, GangDaten, Gangwerk};
    use game2_core::haltung::{Haltung, Stand};
    use game2_core::soldat::{kistenort, waffe_iso, Haltungen, Puffer, SoldatDaten, Soldatbild, Soldatwerk, KISTE};
    let d = SoldatDaten::eingebaut()?;
    let sk = crate::t_soldat::skelett();
    let h = Haltungen::neu(&d, &sk)?;
    let gang = Gang::neu(&GangDaten::eingebaut()?, &sk)?;
    let finde = |n: &str| sk.find(n).ok_or_else(|| format!("der Knochen {n} fehlt"));
    let arme = [[finde("upperarm_r")?, finde("forearm_r")?, finde("hand_r")?], [finde("upperarm_l")?, finde("forearm_l")?, finde("hand_l")?]];
    let brust = finde("spine_02")?;
    let (mut p, mut puffer, mut m) = (sk.rest_pose(), Puffer::neu(&sk), Vec::new());
    let mut weit = 0.0f64;
    for (k, a) in ARTEN.iter().enumerate() {
        let griff = h.griffe[KISTE + k];
        for (haltung, von, wechsel) in [(Haltung::Stehen, Haltung::Stehen, 1.0), (Haltung::Hocken, Haltung::Hocken, 1.0), (Haltung::Hocken, Haltung::Stehen, 0.5)] {
            let mut st = Stand::in_haltung(haltung);
            (st.von, st.wechsel) = (von, wechsel);
            // (the worst of all phases: the hands beside the box, the box behind its place, askew, near his spine)
            let (mut daneben, mut hinter, mut schief, mut nah, mut arm) = (0.0f64, 0.0f64, 0.0f64, f64::INFINITY, 0.0f64);
            for schritt in 0..12 {
                let t = schritt as f64 / 12.0;
                for tempo in [0.0, 1.5] {
                    let b = Soldatbild { stand: st, waffe: Some(KISTE + k), zielt: false, nick: 0.0, tempo, drehen: 0.0 };
                    let gw = Gangwerk { phase: t, zeit: t, tempo, luft: 0.0 };
                    let werk = Soldatwerk { phase: [t; 2], zeit: t, zielen: 0.0 };
                    let (schub, _) = h.pose(&gang, &gw, &sk, &b, &werk, &mut p, &mut puffer, &mut m);
                    let [hoch, vor] = kistenort(&d.kisten[k], &st);
                    // (it is drawn in his right hand; the left one's the mirror image)
                    let kiste = waffe_iso(&physics::Iso::at(schub), &m, &h, KISTE + k).ok_or("kein Griff")?;
                    let links = m[arme[1][2]];
                    let g = Vec3::new(-griff.pos.x, griff.pos.y, griff.pos.z);
                    daneben = daneben.max((links.pos + schub + links.rot.rotate(g) - kiste.pos).length());
                    hinter = hinter.max((kiste.pos - Vec3::new(0.0, hoch, vor)).length());
                    schief = schief.max((kiste.rot.rotate(Vec3::Y) - Vec3::Y).length().max((kiste.rot.rotate(Vec3::Z) - Vec3::Z).length()));
                    nah = nah.min(kiste.pos.z - SORTEN[ERSTE + k].halb.z - (m[brust].pos + schub).z);
                    // (how far an arm is stretched, as a share of its two bones: straight it would be 1)
                    let lang = |i: usize, k: usize| (m[k].pos - m[i].pos).length();
                    arm = arme.iter().fold(arm, |w, a| w.max(lang(a[0], a[2]) / (lang(a[0], a[1]) + lang(a[1], a[2]))));
                }
            }
            let wer = format!("{} {haltung:?} {wechsel}", a.art);
            c.check(daneben < 0.004 && arm < 0.9985, || format!("{wer}: die linke Hand {:.1} mm daneben, der Arm zu {:.2} % gestreckt", 1000.0 * daneben, 100.0 * arm));
            c.check(hinter < 0.13 && schief < 0.02, || format!("{wer}: die Kiste {:.0} mm hinter ihrem Platz, {schief:.3} schief", 1000.0 * hinter));
            c.check(nah > 0.10, || format!("{wer}: {nah:.2} m von der Wirbelsäule"));
            weit = weit.max(hinter);
        }
    }
    c.note(&format!("die Kisten gehen bis {:.0} mm mit den Händen", 1000.0 * weit));
    Ok(())
}

fn tragen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, |_| false)?;
    for a in &ARTEN {
        let n = kiste(&s, a.art);
        hin(&mut s, -30.0, 760.0, 0.0);
        s.tick(&Eingabe { waffe: Some(0), ..NICHTS });
        lauf(&mut s, 90, &NICHTS);
        c.check(s.bewaffnet(), || format!("{}: ohne Waffe in der Hand", a.art));
        c.check(nimm(&mut s, n), || format!("{}: nicht genommen", a.art));
        // (it does not push him: he stands where he stands, and walks to where he looks)
        let von = s.figur.position;
        lauf(&mut s, 60, &NICHTS);
        let steht = (s.figur.position - von).length();
        c.check(steht < 0.02, || format!("{}: mit der Kiste in den Händen rutscht er im Stehen {steht:.2} m", a.art));
        let (mut weit, mut hoch, mut schnell) = (0.0f64, f64::INFINITY, 0.0f64);
        for _ in 0..240 {
            s.tick(&Eingabe { vor: 1.0, laufen: true, springen: true, waffe: Some(1), hinlegen: false, ..NICHTS });
            let i = wo(&s, n);
            let (d, f) = (i.pos - s.figur.position, s.figur.position);
            weit = weit.max(physics::math::sqrt(d.x * d.x + d.z * d.z));
            hoch = hoch.min(i.pos.y - f.y);
            schnell = schnell.max(s.tempo());
        }
        let weg = von.z - s.figur.position.z;
        c.check(weg > 4.0 && weit < 0.62 && hoch > 0.80 && hoch < 1.12, || format!("{}: {weg:.1} m vorwärts gegangen, die Kiste bis {weit:.2} m vor ihm, {hoch:.2} m hoch", a.art));
        c.check(schnell < 2.2 && !s.bewaffnet(), || format!("{}: mit der Kiste {schnell:.1} m/s, bewaffnet {}", a.art, s.bewaffnet()));
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        c.check(!s.traegt() && halt(&s, n) == Halt::Frei, || format!("{}: E stellt sie nicht ab ({})", a.art, sagt(&s)));
        let gleich = wo(&s, n);
        lauf(&mut s, 150, &NICHTS);
        let i = wo(&s, n);
        let schief = crate::t_ladung::schief(&i);
        c.check((i.pos - gleich.pos).length() < 0.04 && schief < 3.0, || format!("{}: abgestellt rutscht sie um {:.3} m, {schief:.1}° schief", a.art, (i.pos - gleich.pos).length()));
        c.check(s.bewaffnet(), || format!("{}: die Waffe kommt nicht zurück", a.art));
        // (out of the next one's way)
        let _ = nimm(&mut s, n);
        hin(&mut s, -60.0 + (3 * n % 40) as f64, 780.0, 0.0);
        s.kiste_abstellen(true);
    }
    Ok(())
}

fn stapeln(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, |_| false)?;
    for (k, a) in ARTEN.iter().enumerate() {
        let x = -60.0 + 6.0 * k as f64;
        let n = kiste(&s, a.art);
        hin(&mut s, x, 770.0, 0.0);
        c.check(nimm(&mut s, n) && s.kiste_abstellen(false), || format!("{}: die untere", a.art));
        lauf(&mut s, 60, &NICHTS);
        s.benutzen(&format!("kistennachschub:{k}"));
        let m = s.drohnen.traegt.unwrap_or(n);
        // (a little beside and askew: it goes into the hollows all the same)
        hin(&mut s, x + 0.12, 770.0, 0.10);
        c.check(m != n && s.kiste_abstellen(false), || format!("{}: die obere ({})", a.art, sagt(&s)));
        lauf(&mut s, 180, &NICHTS);
        let (u, o) = (wo(&s, n), wo(&s, m));
        let soll = 2.0 * SORTEN[ERSTE + k].halb.y;
        let d = o.pos - u.pos;
        c.check((d.y - soll).abs() < 0.015 && d.x.abs() < 0.02 && d.z.abs() < 0.02, || format!("{}: die obere steht {:.3} m darüber statt {soll:.3}, {:.3} und {:.3} m daneben", a.art, d.y, d.x, d.z));
    }
    // ---- close before the shelter's wall: not into it
    let n = kiste(&s, "orlan_10");
    let wand = game2_core::kaserne::HAEUSER.iter().find(|h| h.art == "lagerhaus").map(|h| h.boden()).ok_or("kein Lagerhaus")?;
    hin(&mut s, 0.5 * (wand[0] + wand[2]), wand[3] + 0.45, 0.0);
    if nimm(&mut s, n) && s.kiste_abstellen(false) {
        lauf(&mut s, 30, &NICHTS);
        let i = wo(&s, n);
        c.check(i.pos.z > wand[3], || format!("die Kiste steht in der Wand: z {:.2}, die Wand bei {:.2}", i.pos.z, wand[3]));
    }
    Ok(())
}

fn laden(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, |a| a == Art::ManSv)?;
    let k = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::ManSv)).ok_or("kein Lkw")?;
    let f = s.gefecht.as_ref().and_then(|g| g.panzer[k].bau.ladeflaeche).ok_or("der Lkw nimmt keine Kisten")?;
    lauf(&mut s, 120, &NICHTS);
    let heck = |s: &Spiel| s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[k].lage(&s.sim).transform_point(Vec3::new(0.0, 0.0, f.von - 0.9)));
    let mut drin = Vec::new();
    for a in &ARTEN {
        let n = kiste(&s, a.art);
        let h = heck(&s);
        c.check(nimm(&mut s, n), || format!("{}: nicht genommen", a.art));
        hin(&mut s, h.x, h.z, 0.0);
        c.check(s.hinweis.as_ref().is_some_and(|h| h.text == "Kiste einladen"), || format!("{}: am Heck steht „{}“", a.art, s.hinweis.as_ref().map_or("", |h| &h.text)));
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        c.check(!s.traegt() && matches!(halt(&s, n), Halt::Anhaenger { k: w, gelenk: Some(_), .. } if w == k), || format!("{}: nicht eingeladen ({})", a.art, sagt(&s)));
        drin.push(n);
    }
    lauf(&mut s, 30, &NICHTS);
    let rel = |s: &Spiel, n: usize| s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[k].lage(&s.sim).inverse_transform_point(wo(s, n).pos));
    let vorher: Vec<Vec3> = drin.iter().map(|&n| rel(&s, n)).collect();
    let schwer = s.gefecht.as_ref().map_or(0.0, |g| g.panzer[k].beladen);
    let soll: f64 = drin.iter().map(|&n| s.gefecht.as_ref().map_or(0.0, |g| SORTEN[g.ladung.stuecke[n].sorte].masse)).sum();
    c.check((schwer - soll).abs() < 0.1, || format!("beladen mit {schwer} kg statt {soll}"));
    // ---- off with them, in curves and hard on the brakes
    s.benutzen(&format!("panzer:{k}"));
    c.check(s.modus == Modus::ImPanzer, || String::from("nicht eingestiegen"));
    for t in 0..60 * 14 {
        s.tick(&Eingabe { vor: if t % 300 < 240 { 1.0 } else { 0.0 }, bremse: t % 300 >= 240, seite: physics::math::sincos(t as f64 * 0.012).0, ..NICHTS });
    }
    lauf(&mut s, 120, &Eingabe { bremse: true, ..NICHTS });
    for (&n, v) in drin.iter().zip(&vorher) {
        let d = (rel(&s, n) - *v).length();
        c.check(d < 0.03 && matches!(halt(&s, n), Halt::Anhaenger { .. }), || format!("{n}: auf der Fahrt um {d:.3} m verrutscht"));
    }
    s.panzer_aussteigen();
    // ---- out again, each from the tail
    for z in 0..drin.len() {
        let h = heck(&s);
        hin(&mut s, h.x, h.z, 0.0);
        s.benutzen(&format!("kistenheck:{k}"));
        c.check(s.traegt(), || format!("die {}. kommt nicht heraus", z + 1));
        hin(&mut s, h.x + 4.0 + 2.0 * z as f64, h.z, 0.0);
        s.kiste_abstellen(true);
    }
    let rest = s.gefecht.as_ref().map_or(9, |g| g.ladung.stuecke.iter().filter(|x| drohne_in(x.sorte).is_some() && x.halt != Halt::Frei).count());
    c.check(rest == 0, || format!("{rest} Kisten sind noch auf dem Lkw"));
    Ok(())
}

/// the civilian cars in the barracks' west shelter: the gate opened first, boxes in until it is full, off with them, out again
fn klappe(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, Art::zivil)?;
    lauf(&mut s, 120, &NICHTS);
    let r = game2_core::kaserne::REIHEN[1];
    let wer: Vec<usize> = s.gefecht.as_ref().map_or(Vec::new(), |g| (0..g.panzer.len()).filter(|&k| g.panzer[k].bau.art.zivil()).collect());
    c.check(wer.len() >= 3 && wer.len() <= r.zahl, || format!("{} zivile Fahrzeuge auf {} Plätzen", wer.len(), r.zahl));
    for (nr, &k) in wer.iter().enumerate() {
        let p = |s: &Spiel| s.gefecht.as_ref().map_or((Vec3::ZERO, Vec3::ZERO, 0.0), |g| {
            let l = g.panzer[k].lage(&s.sim);
            (l.pos, l.rot.rotate(Vec3::Z), g.panzer[k].tor())
        });
        let Some((f, name)) = s.gefecht.as_ref().and_then(|g| Some((g.panzer[k].bau.ladeflaeche?, g.panzer[k].bau.art.name()))) else {
            c.check(false, || format!("das {}. zivile Fahrzeug hat keine Ladefläche", nr + 1));
            continue;
        };
        // ---- its place: level, in the middle of its rectangle, the front to the street in the north
        let (o, v, zu) = p(&s);
        let soll = [r.ort[0] + r.schritt * nr as f64, r.ort[1]];
        c.check((o.x - soll[0]).abs() < 0.15 && (o.z - soll[1]).abs() < 0.3 && v.z < -0.999 && zu == 0.0, || format!("{name}: steht bei {:.2}, {:.2} statt {soll:?}, schaut nach {v:?}, Klappe {zu:.2}", o.x, o.z));
        let heck = |s: &Spiel| s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[k].lage(&s.sim).transform_point(Vec3::new(0.0, 0.0, f.von - 1.0)));
        let sagt_er = |s: &Spiel| s.hinweis.as_ref().map_or(String::new(), |h| h.text.clone());
        let mut drin = Vec::new();
        for a in ["orlan_10", "rq_20_puma", "mavic_3", "desert_hawk_iii", "fpv_drohne"] {
            let n = kiste(&s, a);
            let h = heck(&s);
            c.check(nimm(&mut s, n), || format!("{name}, {a}: nicht genommen"));
            hin(&mut s, h.x, h.z, 0.0);
            if drin.is_empty() {
                c.check(sagt_er(&s) == "Klappe öffnen", || format!("{name}: am geschlossenen Heck steht „{}“", sagt_er(&s)));
                s.tick(&Eingabe { benutzen: true, ..NICHTS });
                c.check(s.traegt(), || format!("{name}: die Kiste ging durch die geschlossene Klappe"));
                lauf(&mut s, 180, &NICHTS);
                c.check(p(&s).2 >= 0.95, || format!("{name}: die Klappe steht auf {:.2}", p(&s).2));
            }
            c.check(sagt_er(&s) == "Kiste einladen", || format!("{name}: am offenen Heck steht „{}“", sagt_er(&s)));
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            if s.traegt() {
                // (full)
                hin(&mut s, h.x + 3.0, h.z + 4.0 + 1.5 * nr as f64, 0.0);
                s.kiste_abstellen(true);
                break;
            }
            drin.push(n);
        }
        c.check(drin.len() >= 2, || format!("{name}: nur {} Kisten passen hinein", drin.len()));
        lauf(&mut s, 30, &NICHTS);
        let rel = |s: &Spiel, n: usize| s.gefecht.as_ref().map_or(Vec3::ZERO, |g| g.panzer[k].lage(&s.sim).inverse_transform_point(wo(s, n).pos));
        let vorher: Vec<Vec3> = drin.iter().map(|&n| rel(&s, n)).collect();
        // ---- out of the shelter onto the street, round and hard on the brakes
        s.benutzen(&format!("panzer:{k}"));
        c.check(s.modus == Modus::ImPanzer, || format!("{name}: nicht eingestiegen"));
        for t in 0..60 * 7 {
            s.tick(&Eingabe { vor: if t < 150 { 0.6 } else { 0.0 }, seite: if (110..260).contains(&t) { 1.0 } else { 0.0 }, bremse: t > 300, ..NICHTS });
        }
        c.check((p(&s).0 - o).length() > 6.0 && p(&s).2 == 0.0, || format!("{name}: {:.1} m gefahren, die Klappe steht auf {:.2}", (p(&s).0 - o).length(), p(&s).2));
        for (&n, v) in drin.iter().zip(&vorher) {
            let d = (rel(&s, n) - *v).length();
            c.check(d < 0.03 && matches!(halt(&s, n), Halt::Anhaenger { .. }), || format!("{name}: Kiste {n} um {d:.3} m verrutscht"));
        }
        s.panzer_aussteigen();
        // ---- the gate again, all of them out, the gate shut by hand
        let am_heck = |s: &mut Spiel| {
            let h = heck(s);
            hin(s, h.x, h.z, 0.0);
            s.benutzen(&format!("kistenheck:{k}"));
        };
        am_heck(&mut s);
        lauf(&mut s, 180, &NICHTS);
        for z in 0..drin.len() {
            am_heck(&mut s);
            c.check(s.traegt(), || format!("{name}: die {}. kommt nicht heraus", z + 1));
            hin(&mut s, -30.0 + 2.0 * z as f64, 780.0 + 3.0 * nr as f64, 0.0);
            s.kiste_abstellen(true);
        }
        am_heck(&mut s);
        lauf(&mut s, 180, &NICHTS);
        c.check(!s.traegt() && p(&s).2 == 0.0, || format!("{name}: leer bleibt die Klappe auf {:.2}", p(&s).2));
    }
    Ok(())
}

/// the outline shown, set up with the button, until it stands there or not
fn hinstellen(s: &mut Spiel) -> Option<&'static str> {
    s.tick(&Eingabe { feuer: true, ..NICHTS });
    lauf(s, 3, &NICHTS);
    let warum = s.drohnen.vorschau.as_ref().and_then(|v| v.warum);
    s.tick(&Eingabe { feuer: true, ..NICHTS });
    lauf(s, (AUFBAU / DT) as u32 + 5, &NICHTS);
    warum
}

fn aufstellen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, |_| false)?;
    // ---- on the concrete each of them, there and solid; packed it is in his hands again and nothing is left
    for a in &ARTEN {
        let n = kiste(&s, a.art);
        hin(&mut s, 0.0, 790.0, 0.4);
        c.check(nimm(&mut s, n), || format!("{}: nicht genommen", a.art));
        let warum = hinstellen(&mut s);
        let Some(p) = s.drohnen.aufgestellt(n) else {
            c.check(false, || format!("{}: nicht aufgestellt ({warum:?})", a.art));
            s.kiste_abstellen(true);
            continue;
        };
        let (l, o) = (p.lage, p.offen);
        c.check(warum.is_none() && !s.traegt() && halt(&s, n) == Halt::Aufgebaut, || format!("{}: {warum:?}", a.art));
        let boden = s.karte.as_ref().map_or(0.0, |k| k.hoehe(l.pos.x, l.pos.z));
        c.check((l.pos.y - boden).abs() < 0.05 && (l.pos - s.figur.position).length() < 6.5 && (o.pos - l.pos).length() < 4.0, || format!("{}: der Platz bei {:?}, der Boden {boden:.2}, die Kiste bei {:?}", a.art, l.pos, o.pos));
        // (he does not stand in it, and does not walk through it)
        let fest = |s: &Spiel| s.sim.world().ray_cast(l.pos + Vec3::Y * 3.0, -Vec3::Y, 4.0, &physics::Filter::mask(game2_core::welt::EBENE_WELT)).map_or(0.0, |x| x.1.point.y - l.pos.y);
        let hoch = fest(&s);
        c.check(hoch > 0.25, || format!("{}: der Platz ist nicht fest ({hoch:.2} m)", a.art));
        s.benutzen(&format!("kistenplatz:{n}"));
        lauf(&mut s, (AUFBAU / DT) as u32 + 5, &NICHTS);
        c.check(s.traegt() && s.drohnen.plaetze.is_empty() && fest(&s) < 0.05, || format!("{}: nicht eingepackt, da ist noch etwas {:.2} m hoch", a.art, fest(&s)));
        hin(&mut s, 40.0 + 2.0 * (n % 20) as f64, 800.0, 0.0);
        s.kiste_abstellen(true);
    }
    // ---- a step ends the work; the right button takes the outline away
    let n = kiste(&s, "mavic_3");
    hin(&mut s, 0.0, 790.0, 0.4);
    let _ = nimm(&mut s, n);
    s.tick(&Eingabe { feuer: true, ..NICHTS });
    s.tick(&Eingabe { feuer: true, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    lauf(&mut s, 20, &Eingabe { vor: 1.0, ..NICHTS });
    lauf(&mut s, 200, &NICHTS);
    c.check(s.drohnen.plaetze.is_empty() && s.traegt(), || String::from("ein Schritt bricht das Aufstellen nicht ab"));
    s.tick(&Eingabe { mg: true, ..NICHTS });
    c.check(s.drohnen.vorschau.is_none(), || String::from("die rechte Taste nimmt den Umriss nicht weg"));
    // ---- on a slope not
    let steil = (0..4000).map(|k| ((k * 37 % 900) as f64 - 450.0, (k * 61 % 800) as f64 - 500.0)).find(|&(x, z)| {
        g.steil(x, z) > 0.24 && g.steil(x + 2.0, z) > 0.20 && g.steil(x, z - 3.0) > 0.20 && s.karte.as_ref().is_some_and(|k| k.wasser(x, z) <= 0.0)
    });
    match steil {
        Some((x, z)) => {
            hin(&mut s, x, z + 1.0, 0.0);
            let warum = hinstellen(&mut s);
            c.check(warum.is_some() && s.traegt() && s.drohnen.plaetze.is_empty(), || format!("am Hang ({x}, {z}) geht es: {warum:?}"));
        }
        None => {
            c.check(false, || String::from("kein Hang gefunden"));
        }
    }
    s.tick(&Eingabe { mg: true, ..NICHTS });
    // ---- where the shelf stands not
    hin(&mut s, REGAL[0], REGAL[1] + 1.6, 0.0);
    let warum = hinstellen(&mut s);
    c.check(warum == Some("Hier ist kein Platz.") && s.drohnen.plaetze.is_empty(), || format!("am Regal: {warum:?}"));
    Ok(())
}

/// what the window script kisten.uis does, by the same scenes: every hint is there where he looks, E and the left button do what they say
fn skript(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use crate::t_drohnen_bilder::stellen;
    let mut s = spiel(g, |a| a == Art::ManSv)?;
    let sagt = |s: &Spiel| s.hinweis.as_ref().map(|h| h.text.clone()).unwrap_or_default();
    let e = Eingabe { benutzen: true, ..NICHTS };
    let links = Eingabe { feuer: true, ..NICHTS };
    stellen(&mut s, 0)?;
    s.tick(&e);
    c.check(s.traegt(), || String::from("Skript: E hebt die Kiste der Puma nicht"));
    stellen(&mut s, 1)?;
    lauf(&mut s, 24, &NICHTS);
    for _ in 0..2 {
        s.tick(&links);
        lauf(&mut s, 24, &NICHTS);
    }
    c.check(s.drohnen.arbeit.is_some(), || format!("Skript: zweimal links stellt sie nicht auf ({})", sagt(&s)));
    lauf(&mut s, 200, &NICHTS);
    c.check(!s.traegt() && s.drohnen.arbeit.is_none(), || String::from("Skript: nach dem Aufbau noch nicht fertig"));
    stellen(&mut s, 6)?;
    s.tick(&e);
    lauf(&mut s, 200, &NICHTS);
    c.check(s.traegt() && sagt(&s) == "Kiste abstellen", || format!("Skript: E packt sie nicht ein ({})", sagt(&s)));
    stellen(&mut s, 2)?;
    lauf(&mut s, 24, &NICHTS);
    c.check(sagt(&s) == "Kiste einladen", || format!("Skript: hinter dem Lkw steht „{}“", sagt(&s)));
    s.tick(&e);
    lauf(&mut s, 36, &NICHTS);
    c.check(!s.traegt() && sagt(&s) == "Kiste ausladen", || format!("Skript: eingeladen steht „{}“", sagt(&s)));
    s.tick(&e);
    lauf(&mut s, 36, &NICHTS);
    c.check(s.traegt() && sagt(&s) == "Kiste einladen", || format!("Skript: ausgeladen steht „{}“", sagt(&s)));
    Ok(())
}

fn zurueck(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, |a| a == Art::Jeep)?;
    let k = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == Art::Jeep)).ok_or("kein Jeep")?;
    let (a, b) = (kiste(&s, "lancet_3"), kiste(&s, "orlan_10"));
    hin(&mut s, 0.0, 790.0, 0.4);
    let _ = nimm(&mut s, a);
    hinstellen(&mut s);
    c.check(s.drohnen.aufgestellt(a).is_some(), || String::from("die Lancet steht nicht"));
    // ---- into a vehicle with a box in the hands: it is put down
    let _ = nimm(&mut s, b);
    s.benutzen(&format!("panzer:{k}"));
    lauf(&mut s, 60, &NICHTS);
    c.check(s.modus == Modus::ImPanzer && !s.traegt() && halt(&s, b) == Halt::Frei, || format!("eingestiegen mit der Kiste: {:?}", halt(&s, b)));
    lauf(&mut s, 120, &NICHTS);
    let i = wo(&s, b);
    c.check(i.pos.y > LAGER_Y - 0.1 && i.pos.y < LAGER_Y + 2.5, || format!("die Kiste liegt bei {:?}", i.pos));
    s.panzer_aussteigen();
    // ---- a fight leaves them where they are, R puts all back
    s.tick(&Eingabe { gefecht: true, ..NICHTS });
    lauf(&mut s, 5, &NICHTS);
    c.check(s.drohnen.aufgestellt(a).is_some(), || String::from("ein Gefecht nimmt den Platz weg"));
    s.panzer_zuruecksetzen();
    lauf(&mut s, 90, &NICHTS);
    let r = regalplaetze()?;
    for (n, name) in [(a, "lancet_3"), (b, "orlan_10")] {
        let ort = r.iter().find(|x| ARTEN[x.0].art == name).map_or(Vec3::ZERO, |x| x.1);
        let d = (wo(&s, n).pos - Vec3::new(REGAL[0], LAGER_Y, REGAL[1]) - ort).length();
        c.check(d < 0.05 && halt(&s, n) == Halt::Frei, || format!("{name}: nach R {d:.2} m vom Regal"));
    }
    c.check(s.drohnen.plaetze.is_empty(), || String::from("nach R steht der Platz noch"));
    Ok(())
}

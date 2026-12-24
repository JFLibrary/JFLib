// speicher -- a saved game of game 2 as bytes (lib/game's save: header, sections, CRC-32): the story's state (lib/game,
// section "STRY") and the game's own (section "SPIE": the tick, on foot or in the car, the figure, the camera, the door, the
// car, the dialog that runs, the message).  The window writes the bytes to data://spielstand.sav (a script's run to mem://).
//
// (wave 5) The town's life adds a section for each of its parts (leben.rs) when it is on; a save without them leaves those
// parts as they run, a game without it leaves them unread.
//
// (wave 5) The workshop's bench adds the section "BANK" (reparatur.rs): the device on it with every part's place, the
// customers.  A player who sat at it stands beside it after loading.
//
// Loading lays the save over the running game: its static world stays (the window's cells, the furniture), the door's
// leaves and the car are put where the save has them.  A car is saved with its placement and velocities; its wheels'
// inner state (spin, springs) starts again from rest, so a car loaded in motion settles for a moment.  Everything else
// continues as it would have (spiel_t: save, load, continue gives the same checksum as continuing).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::save::{Reader, SaveBuilder, SaveError, SaveFile, Writer};
use game::story::dialog::Stmt;
use game::story::{DialogRunner, DialogStep, STATE_TAG, STATE_VERSION};
use physics::{CharacterState, Iso, Quat, Vec3, VehicleInput};

use crate::leben::Leben;
use crate::fahrten::Fahrten;
use crate::spiel::{auto_auf, fluegel_iso, gier_von_iso, Anzeige, Gespraech, Meldung, Modus, Spiel, AUTO_HOCH};

/// the app's tag in its saves and the version of its data
pub const APP: [u8; 4] = *b"SPL2";
pub const VERSION: u32 = 1;
const TAG: [u8; 4] = *b"SPIE";
/// (2: after wave 4, the camera over the shoulder: its shoulder, the feet's height it follows, the spring arm's ticks; a
/// save of version 1 starts them from the figure; 3: the town has hills (gelaende.rs): the places of an older save count over the flat
/// plan and are lifted onto the ground, here and in the sections of the chapters and the errands)
const TAG_VERSION: u16 = 3;
/// (wave 5) the workshop's bench (reparatur.rs), when the game has it; a save without it starts the bench anew
const BANK_TAG: [u8; 4] = *b"BANK";
const BANK_VERSION: u16 = 1;
/// (wave 5, the story) the chapters (kapitel.rs), when the game tells them; a save without it goes on from what was done
const KAPITEL_TAG: [u8; 4] = *b"KAPI";
const KAPITEL_VERSION: u16 = 1;
/// (wave 5, part 2) the errands and the taxi rides (fahrten.rs), when the game has them; a save without them starts them anew
const FAHR_TAG: [u8; 4] = *b"FAHR";
const FAHR_VERSION: u16 = 1;
/// (Munster) the containers and the lorries under them (aufsatz_speicher.rs), when there are some; a save without them leaves them as they are
use crate::aufsatz_speicher as aufs;

fn schreib_strs(w: &mut Writer, v: &[String]) {
    w.u32(v.len() as u32);
    for s in v {
        w.str(s);
    }
}

fn lies_strs(r: &mut Reader<'_>) -> Result<Vec<String>, SaveError> {
    let n = r.count(4)?;
    let mut v = Vec::with_capacity(n);
    for _ in 0..n {
        v.push(r.string()?);
    }
    Ok(v)
}

/// the game's own section
fn schreiben(s: &Spiel, w: &mut Writer) {
    w.u64(s.takt);
    w.u8(match s.modus {
        Modus::ZuFuss => 0,
        Modus::ImAuto => 1,
        // (Munster: the Tiger is not in a save; whoever sits in it stands beside it afterwards)
        Modus::ImPanzer => 0,
    });
    w.vec3(s.figur.position);
    w.vec3(s.figur.velocity);
    w.bool(s.figur.grounded);
    w.f64(s.gier);
    w.f64(s.kamera.yaw);
    w.f64(s.kamera.pitch);
    w.f64(s.kamera.distance);
    w.f64(s.kamera_abstand);
    w.f64(s.kamera_seite);
    w.f64(s.kamera_hoehe);
    w.u32(s.kamera_halten);
    w.u32(s.kamera_halten_seite);
    w.bool(s.kamera_nah);
    w.bool(s.tuer.offen);
    w.f64(s.tuer.auf);
    w.bool(s.tuer.aufgeschlossen);
    let l = s.auto_lage();
    w.vec3(l.pos);
    for q in [l.rot.x, l.rot.y, l.rot.z, l.rot.w] {
        w.f64(q);
    }
    let (lin, ang) = s.sim.velocity(s.wagen.koerper).unwrap_or((Vec3::ZERO, Vec3::ZERO));
    w.vec3(lin);
    w.vec3(ang);
    w.i64(s.wagen.gang as i64);
    w.u32(s.wagen.frei);
    match &s.meldung {
        Some(m) => {
            w.bool(true);
            w.str(&m.text);
            schreib_strs(w, &m.werte);
            w.u64(m.bis);
        }
        None => w.bool(false),
    }
    match &s.gespraech {
        Some(g) => {
            w.bool(true);
            w.u32(g.dialog as u32);
            g.laeufer.write(w);
            match &g.anzeige {
                Anzeige::Zeile { sprecher, text } => {
                    w.u8(0);
                    w.str(sprecher);
                    w.str(text);
                }
                Anzeige::Wahl(a) => {
                    w.u8(1);
                    schreib_strs(w, a);
                }
            }
        }
        None => w.bool(false),
    }
}

/// a save of the game
pub fn speichern(s: &Spiel) -> Vec<u8> {
    let mut b = SaveBuilder::new(APP, VERSION);
    b.section(STATE_TAG, STATE_VERSION, |w| s.story.write_state(w));
    b.section(TAG, TAG_VERSION, |w| schreiben(s, w));
    if let Some(l) = &s.leben {
        l.schreiben(&mut b);
    }
    if let Some(w) = &s.werkbank {
        b.section(BANK_TAG, BANK_VERSION, |o| w.schreiben(o));
    }
    if let Some(k) = &s.kapitel {
        b.section(KAPITEL_TAG, KAPITEL_VERSION, |o| k.schreiben(o));
    }
    if let Some(f) = &s.fahrten {
        b.section(FAHR_TAG, FAHR_VERSION, |o| f.schreiben(o));
    }
    if let Some(g) = s.gefecht.as_ref().filter(|g| !g.aufsaetze.alle.is_empty()) {
        b.section(aufs::TAG, aufs::VERSION, |o| aufs::schreiben(g, &s.sim, o));
    }
    b.finish()
}

/// what a save holds of the game's own state, read before anything changes
struct Gelesen {
    takt: u64,
    modus: Modus,
    figur: CharacterState,
    gier: f64,
    kamera: [f64; 4],
    /// (version 2) shoulder, height, the two spring ticks, near; None in a save of version 1
    schulter: Option<(f64, f64, u32, u32, bool)>,
    tuer: (bool, f64, bool),
    auto: (Iso, Vec3, Vec3, i32, u32),
    meldung: Option<Meldung>,
    gespraech: Option<Gespraech>,
}

fn lesen(r: &mut Reader<'_>, version: u16, dialoge: usize) -> Result<Gelesen, SaveError> {
    let takt = r.u64()?;
    let modus = match r.u8()? {
        0 => Modus::ZuFuss,
        1 => Modus::ImAuto,
        _ => return Err(r.malformed("modus")),
    };
    let position = r.vec3()?;
    let velocity = r.vec3()?;
    let grounded = r.bool()?;
    let mut figur = CharacterState::new(position);
    figur.velocity = velocity;
    figur.grounded = grounded;
    let gier = r.finite()?;
    let kamera = [r.finite()?, r.finite()?, r.finite()?, r.finite()?];
    let schulter = if version >= 2 { Some((r.finite()?, r.finite()?, r.u32()?, r.u32()?, r.bool()?)) } else { None };
    let tuer = (r.bool()?, r.finite()?, r.bool()?);
    let pos = r.vec3()?;
    let q = Quat::new(r.finite()?, r.finite()?, r.finite()?, r.finite()?);
    let lin = r.vec3()?;
    let ang = r.vec3()?;
    let gang = r.i64()?;
    if !(-1..=3).contains(&gang) {
        return Err(r.malformed("gang"));
    }
    let frei = r.u32()?;
    let meldung = if r.bool()? { Some(Meldung { text: r.string()?, werte: lies_strs(r)?, bis: r.u64()? }) } else { None };
    let gespraech = if r.bool()? {
        let dialog = r.u32()? as usize;
        if dialog >= dialoge {
            return Err(r.malformed("dialog"));
        }
        let laeufer = DialogRunner::read(r)?;
        let anzeige = match r.u8()? {
            0 => Anzeige::Zeile { sprecher: r.string()?, text: r.string()? },
            1 => Anzeige::Wahl(lies_strs(r)?),
            _ => return Err(r.malformed("anzeige")),
        };
        Some(Gespraech { dialog, laeufer, anzeige })
    } else {
        None
    };
    r.end()?;
    Ok(Gelesen { takt, modus, figur, gier, kamera, schulter, tuer: (tuer.0, tuer.1.clamp(0.0, 1.0), tuer.2), auto: (Iso::new(pos, q), lin, ang, gang as i32, frei), meldung, gespraech })
}

/// what a dialog that runs shows, from the dialog as the game has it now (not from the save): the line the runner showed
/// last (the statement before its place), or the answers its open choice offers on the loaded story.  A save of an older
/// version shows the texts of this one (S13: the great-uncle's name changed after wave 4).  None: the runner's place is no
/// line of this dialog (the save's own text stays)
fn anzeige_jetzt(s: &Spiel, g: &Gespraech) -> Option<Anzeige> {
    let d = &s.inhalt.dialoge.get(g.dialog)?.1;
    if g.laeufer.choosing.is_some() {
        let mut r = g.laeufer;
        let mut story = s.story.clone();
        return match r.next(d, &mut story) {
            DialogStep::Choose(a) => Some(Anzeige::Wahl(a.iter().map(|t| t.text.clone()).collect())),
            _ => None,
        };
    }
    let node = d.nodes.get(g.laeufer.node as usize)?;
    let (stmt, _) = node.stmts.get((g.laeufer.pc as usize).checked_sub(1)?)?;
    match stmt {
        Stmt::Line { speaker, text, .. } => {
            let name = d.speaker(speaker).and_then(|sp| sp.name.as_ref()).map_or_else(|| speaker.clone(), |n| n.text.clone());
            Some(Anzeige::Zeile { sprecher: name, text: text.text.clone() })
        }
        _ => None,
    }
}

/// a save laid over the game (see the module header) -> Err without a change when the bytes are not a save of this game
pub fn laden(s: &mut Spiel, bytes: &[u8]) -> Result<(), String> {
    let f = SaveFile::parse(bytes, APP).map_err(|e| format!("{e}"))?;
    if f.version > VERSION {
        return Err(format!("ein Spielstand einer neueren Version ({})", f.version));
    }
    let eigen = f.need(TAG).map_err(|e| format!("{e}"))?;
    if eigen.version > TAG_VERSION {
        return Err(format!("ein Spielstand einer neueren Version (Abschnitt {})", eigen.version));
    }
    let mut g = lesen(&mut eigen.reader(), eigen.version, s.inhalt.dialoge.len()).map_err(|e| format!("{e}"))?;
    let leben = if s.leben.is_some() { Some(Leben::lesen(&f)?) } else { None };
    let bank = match (&s.werkbank, f.section(BANK_TAG)) {
        (Some(w), Some(sec)) => {
            if sec.version > BANK_VERSION {
                return Err(format!("ein Spielstand einer neueren Version (Abschnitt {})", sec.version));
            }
            let mut r = sec.reader();
            let st = crate::reparatur::Werkbank::lesen(&mut r, &w.daten).map_err(|e| format!("{e}"))?;
            r.end().map_err(|e| format!("{e}"))?;
            Some(st)
        }
        _ => None,
    };
    let mut kapitel = match (&s.kapitel, f.section(KAPITEL_TAG)) {
        (Some(k), Some(sec)) => {
            if sec.version > KAPITEL_VERSION {
                return Err(format!("ein Spielstand einer neueren Version (Abschnitt {})", sec.version));
            }
            let mut r = sec.reader();
            let st = crate::kapitel::Kapitel::lesen(&mut r, &k.daten, sec.version).map_err(|e| format!("{e}"))?;
            r.end().map_err(|e| format!("{e}"))?;
            Some(st)
        }
        _ => None,
    };
    let mut fahrten = match (&s.fahrten, f.section(FAHR_TAG)) {
        (Some(fa), Some(sec)) => {
            if sec.version > FAHR_VERSION {
                return Err(format!("ein Spielstand einer neueren Version (Abschnitt {})", sec.version));
            }
            let mut r = sec.reader();
            let st = crate::fahrten::Fahrten::lesen(&mut r, &fa.daten).map_err(|e| format!("{e}"))?;
            r.end().map_err(|e| format!("{e}"))?;
            Some(st)
        }
        _ => None,
    };
    let aufsaetze = match (&s.gefecht, f.section(aufs::TAG)) {
        (Some(_), Some(sec)) => {
            if sec.version > aufs::VERSION {
                return Err(format!("ein Spielstand einer neueren Version (Abschnitt {})", sec.version));
            }
            let mut r = sec.reader();
            let st = aufs::Gelesen::lesen(&mut r).map_err(|e| format!("{e}"))?;
            r.end().map_err(|e| format!("{e}"))?;
            Some(st)
        }
        _ => None,
    };
    if eigen.version < 3 && s.gefecht.is_none() {
        let gel = &s.orte.gelaende;
        g.figur.position = gel.welt(g.figur.position);
        if let Some(q) = g.schulter.as_mut() {
            q.1 += gel.hoehe(g.figur.position.x, g.figur.position.z);
        }
        let a = g.auto.0;
        g.auto.0 = auto_auf(gel, a.pos.x, a.pos.z, gier_von_iso(&a), a.pos.y - AUTO_HOCH);
        if let Some(k) = kapitel.as_mut() {
            k.heben(gel);
        }
        if let Some(f) = fahrten.as_mut() {
            Fahrten::heben(f, gel);
        }
    }
    // the story first: a refused read leaves it as it was
    let st = f.need(STATE_TAG).map_err(|e| format!("{e}"))?;
    let mut story = s.story.clone();
    story.read_state(&mut st.reader(), st.version).map_err(|e| format!("{e}"))?;
    story.take_events();
    s.story = story;
    s.takt = g.takt;
    s.modus = g.modus;
    s.figur = g.figur;
    s.luft = 0;
    s.gier = g.gier;
    s.kamera.yaw = g.kamera[0];
    s.kamera.pitch = g.kamera[1];
    s.kamera.distance = g.kamera[2];
    s.kamera_abstand = g.kamera[3];
    let (seite, hoehe, halten, halten_seite, nah) = g.schulter.unwrap_or((crate::kamera::SEITE, g.figur.position.y, crate::kamera::HALTEN, crate::kamera::HALTEN, false));
    s.kamera_seite = seite;
    s.kamera_hoehe = hoehe;
    s.kamera_halten = halten;
    s.kamera_halten_seite = halten_seite;
    s.kamera_nah = nah;
    s.tuer.offen = g.tuer.0;
    s.tuer.auf = g.tuer.1;
    s.tuer.aufgeschlossen = g.tuer.2;
    for k in 0..2 {
        let iso = fluegel_iso(&s.orte, k, s.tuer.auf);
        s.sim.set_iso(s.tuer.koerper[k], iso);
        s.sim.set_velocity(s.tuer.koerper[k], Vec3::ZERO, Vec3::ZERO);
    }
    let (iso, lin, ang, gang, frei) = g.auto;
    s.sim.set_iso(s.wagen.koerper, iso);
    s.sim.set_velocity(s.wagen.koerper, lin, ang);
    s.wagen.gang = gang;
    s.wagen.frei = frei;
    s.sim.set_vehicle_input(s.wagen.fahrzeug, VehicleInput { throttle: 0.0, brake: 0.0, steer: 0.0, gear: gang, handbrake: if g.modus == Modus::ZuFuss { 1.0 } else { 0.0 } });
    if let Some(l) = leben {
        s.leben_uebernehmen(l);
    }
    if let Some(w) = s.werkbank.as_mut() {
        w.uebernehmen(bank, g.takt, &s.story);
    }
    s.kapitel_uebernehmen(kapitel);
    s.fahrten_uebernehmen(fahrten);
    if let (Some(a), Some(g)) = (aufsaetze, s.gefecht.as_mut()) {
        a.uebernehmen(g, &mut s.sim);
    }
    if let Some(h) = s.schloss.as_mut() {
        h.frisch();
    }
    s.meldung = g.meldung;
    s.gespraech = g.gespraech.map(|mut gs| {
        gs.anzeige = anzeige_jetzt(s, &gs).unwrap_or(gs.anzeige);
        gs
    });
    s.hinweis = None;
    s.ereignisse.clear();
    // the camera's limits as on foot or in the car, the pivot from the restored state
    let auto = s.modus == Modus::ImAuto;
    s.kamera.min_distance = if auto { 3.0 } else { crate::kamera::ARM_MIN };
    s.kamera.max_distance = if auto { 14.0 } else { crate::kamera::ARM_MAX };
    s.kamera.pitch_min = if auto { -1.1 } else { crate::kamera::NICK_MIN };
    s.kamera.pitch_max = if auto { 0.4 } else { crate::kamera::NICK_MAX };
    s.kamera.target = match s.modus {
        Modus::ZuFuss | Modus::ImPanzer => s.drehpunkt(s.kamera.yaw, s.kamera_seite),
        Modus::ImAuto => iso.pos + Vec3::new(0.0, crate::kamera::AUTO_DREHPUNKT, 0.0),
    };
    Ok(())
}

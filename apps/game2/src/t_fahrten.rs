// t_fahrten -- (wave 5, part 2) the group fahrten: the errands and the taxi rides, played from beginning to end through the core's
// input (Eingabe) in the whole baked town with its people, traffic and tram
//
//   daten      the notes of the board (fahrten_orte.jfs) and what is said (fahrten.txt) fit: every errand has its answer with its
//              pay, somebody who hands over and somebody who takes; the pays in their bounds; no note comes twice within a morning
//   orte       every place in the baked town: ground under it, room for the person and for the player before them, seen from there,
//              off the roadway; every kerb of the taxi: room for the car beside it, for its door, a free way to the shop's door
//   schicht    a shift on the tram (t_schicht.rs)
//   spielen    an errand on foot, one with the car, one over land, a ride: a player made of rules (Bot) reads the board, walks the
//              people's ways, drives the lanes; in the middle of each the game is saved, loaded, goes on the same
//
// Without the whole town's world only daten runs (SKIP).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::ablauf::Summe;
use game2_core::fahrten::{Daten, Fahrten, Wo};
use game2_core::inhalt::Inhalt;
use game2_core::netz::{Netz, Stueck};
use game2_core::orte::Orte;
use game2_core::spiel::{einschlag, gier_von_iso, Anzeige, Eingabe, Modus, Spiel, AUTO_HOCH};
use game2_core::taxi::{self, Phase};
use game2_core::umfeld::Art as Hinderart;
use game2_core::wege::Suche;
use game2_core::{speicher, wegweiser, welt};
use physics::math::{atan2, sincos, sqrt};
use physics::{CharacterState, Filter, Iso, Shape, Vec3, VehicleParams};

use crate::Ctx;

pub(crate) fn weit(a: Vec3, b: Vec3) -> f64 {
    let (dx, dz) = (a.x - b.x, a.z - b.z);
    sqrt(dx * dx + dz * dz)
}

/// a game in the whole baked town: every cell's collision, the furniture, the bounds, the life, the errands
pub fn stadt_spiel(w: &crate::welt::Welt, leben: bool) -> Result<Spiel, String> {
    let orte = Arc::new(Orte::eingebaut()?);
    let inhalt = Arc::new(Inhalt::eingebaut()?);
    let innen = crate::welt::Innen::aus(&w.werkstatt, &orte)?;
    let mut s = Spiel::neu(orte.clone(), inhalt, &innen.nutz);
    welt::statisch(&mut s.sim, &innen.pos, &innen.idx).ok_or("die Möbel der Werkstatt: kein gültiges Netz")?;
    let mut zk = welt::Zellkoerper::neu();
    for c in &w.koll.cells {
        let p = format!("{}/{}", w.ordner("koll"), game::cellfile::cell_path(c.id));
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let z = <game::cells::Cell as game::Asset>::decode(&b, &mut |_| None).map_err(|e| format!("{p}: {e}"))?;
        zk.zeigen(c.id, &z.bodies, &mut s.sim);
    }
    w.raender(&mut s.sim, &orte);
    if leben {
        s.beleben_mit(crate::bild_leute::zahlen());
    }
    s.fahrten_an(Arc::new(Daten::eingebaut(&orte.gelaende)?), Arc::new(Netz::eingebaut(&orte.gelaende)?));
    Ok(s)
}

pub fn run(c: &mut Ctx) {
    let r = daten(c);
    if let Err(e) = r {
        c.check(false, || e);
    }
    let w = match crate::welt::ordner().map(|d| crate::welt::Welt::laden(&d)) {
        Some(Ok(w)) => w,
        Some(Err(e)) => {
            c.check(false, || e);
            return;
        }
        None => return c.skip("keine gebackene Welt (python apps/game2/tools/welt.py --stadt)"),
    };
    let orte = match Orte::eingebaut() {
        Ok(o) => o,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    if !w.ganze_stadt(&orte) {
        return c.skip("nicht die ganze Stadt (--welt build/game2-stadt)");
    }
    let nur = crate::arg("--nur");
    let an = |n: &str| nur.as_ref().is_none_or(|x| x.split(',').any(|y| y == n));
    type Teil = fn(&mut Ctx, &crate::welt::Welt) -> Result<(), String>;
    let teile: [(&str, Teil); 8] = [("orte", plaetze), ("fuss", zu_fuss), ("wagen", mit_wagen), ("land", ueber_land), ("taxi", mitfahrt), ("schicht", crate::t_schicht::schicht), ("tag", crate::t_tag::tag), ("summe", crate::t_tag::summe)];
    for (name, f) in teile {
        if !an(name) {
            continue;
        }
        let t0 = plat::time_us();
        let r = f(c, &w);
        c.check(r.is_ok(), || format!("{name}: {}", r.err().unwrap_or_default()));
        c.note(&format!("{name}: {} ms", (plat::time_us() - t0) / 1000));
    }
}

fn daten(c: &mut Ctx) -> Result<(), String> {
    let gelaende = Arc::new(game2_core::gelaende::Gelaende::eingebaut()?);
    let d = Daten::eingebaut(&gelaende)?;
    let inhalt = Inhalt::eingebaut()?;
    let (_, dialog) = inhalt.dialog("fahrten").ok_or("der Dialog fahrten fehlt")?;
    let texte: Vec<String> = dialog.texts().iter().map(|t| t.text.clone()).collect();
    c.check(d.boten.len() >= 12, || format!("nur {} Botengänge", d.boten.len()));
    let frei = dialog.nodes.iter().find(|n| n.id == "frei").ok_or("fahrten.txt: der Knoten frei fehlt")?;
    for (i, b) in d.boten.iter().enumerate() {
        let (m, p) = (b.lohn / 100, b.lohn % 100);
        let soll = if p == 0 { format!(" {m} Mark.") } else { format!(" {m},{p:02} Mark.") };
        let ist = frei.stmts.iter().any(|(s, _)| matches!(s, game::story::dialog::Stmt::Answer(a) if a.text.text.ends_with(&soll) && format!("{:?}", a.effects).contains(&format!("\"bote.{}\"", b.name))));
        c.check(ist, || format!("die Tafel nennt für {} nicht „{soll}“", b.name));
        for w in ["holen", "bringen"] {
            let k = dialog.nodes.iter().find(|n| n.id == format!("{}_{w}", b.name));
            let ev = if w == "holen" { "\"bote.hand\"" } else { "\"bote.fertig\"" };
            c.check(k.is_some_and(|k| format!("{:?}", k.stmts).matches(ev).count() == 1), || format!("fahrten.txt: {}_{w} ohne {ev}", b.name));
            // (who speaks there is who stands there)
            let wer = &d.stellen[if w == "holen" { b.von } else { b.nach } as usize].name;
            let gut = k.is_some_and(|k| k.stmts.iter().all(|(s, _)| !matches!(s, game::story::dialog::Stmt::Line { speaker, .. } if speaker != wer)));
            c.check(gut, || format!("fahrten.txt: in {}_{w} spricht nicht nur {wer}", b.name));
            let _ = i;
        }
        let bereich = if d.ueber_land(i) { 800..=1500 } else { 300..=600 };
        c.check(bereich.contains(&b.lohn), || format!("{}: {} Pfennig", b.name, b.lohn));
        c.check(b.von != b.nach, || format!("{}: von und nach gleich", b.name));
    }
    let _ = texte;
    // ---- two hours of errands, each the first note of the board: how soon does one come again
    let mut s = crate::t_spiel::nachbau_spiel()?;
    s.fahrten_an(Arc::new(d.clone()), Arc::new(Netz::eingebaut(&gelaende)?));
    let mut letzte: Vec<u8> = Vec::new();
    let mut abstand = usize::MAX;
    for k in 0..60usize {
        let an = s.fahrten.as_ref().ok_or("keine Fahrten")?.zettel_an();
        c.check(an.len() == 3, || format!("es hängen {} Zettel", an.len()));
        let b = an[k % 3 % an.len().max(1)];
        if let Some(i) = letzte.iter().rposition(|x| *x == b) {
            abstand = abstand.min(letzte.len() - i);
        }
        letzte.push(b);
        s.benutzen("fahrten:tafel");
        s.gespraech = None;
        ereignis(&mut s, &format!("bote.{}", d.boten[b as usize].name));
        c.check(s.fahrten.as_ref().is_some_and(|f| f.lauf.is_some_and(|l| l.bote == b)), || String::from("der Zettel ist nicht genommen"));
        ereignis(&mut s, "bote.hand");
        ereignis(&mut s, "bote.fertig");
    }
    c.check(abstand >= 5, || format!("ein Botengang kommt nach {abstand} wieder"));
    c.note(&format!("{} Botengänge, {} Halte; 60 nacheinander: keiner vor {abstand} anderen wieder", d.boten.len(), d.halte.len()));
    Ok(())
}

/// a dialog's event as the story gives it
fn ereignis(s: &mut Spiel, name: &str) {
    let _ = s.story.apply(&game::story::Effects { list: alloc::vec![game::story::Effect::Event(String::from(name))] });
    s.tick(&Eingabe::default());
}

/// the height of the static ground under a point
fn grund(s: &Spiel, p: Vec3) -> Option<f64> {
    s.sim.world().ray_cast(p + Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0), 3.0, &Filter::mask(welt::EBENE_WELT)).map(|h| h.1.point.y)
}

/// what of the static world a standing person touches there
fn steht_in(s: &Spiel, p: Vec3, r: f64) -> bool {
    let mut im = Vec::new();
    s.sim.world().overlap(&Shape::capsule(0.88 - r, r), &Iso::at(p + Vec3::new(0.0, 0.95, 0.0)), &Filter::mask(welt::EBENE_WELT | welt::EBENE_TUER), &mut im);
    !im.is_empty()
}

fn plaetze(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let s = stadt_spiel(w, false)?;
    let g = s.orte.gelaende.clone();
    let d = Daten::eingebaut(&g)?;
    let n = Netz::eingebaut(&g)?;
    let bahn = game2_core::bahn::Linie::eingebaut(&g)?;
    // (the roadway: how near a lane's middle)
    let fahrbahn = |p: Vec3| n.spuren.iter().map(|sp| {
        let q = sp.weg.naechster([p.x, p.z]);
        q.abstand - (0.5 * sp.breite - sp.quer)
    }).fold(f64::INFINITY, f64::min);
    let gleis = |p: Vec3| bahn.weg.naechster([p.x, p.z]).abstand;
    // (the ways over the junctions and squares: a cab that cannot get past somebody standing there waits for ever)
    let quer = |p: Vec3| n.wege.iter().map(|w| w.weg.naechster([p.x, p.z]).abstand).fold(f64::INFINITY, f64::min);
    let mut zeilen = Vec::new();
    for st in &d.stellen {
        let mut f: Vec<String> = Vec::new();
        match grund(&s, st.ort) {
            Some(y) if (y - st.ort.y).abs() < 0.04 => {}
            y => f.push(format!("Boden {y:?} statt {}", st.ort.y)),
        }
        if steht_in(&s, st.ort, 0.28) {
            f.push(String::from("steht in etwas"));
        }
        // the player before them, 1.2 m off
        let (si, co) = sincos(st.gier);
        let da = [0.0, 0.6, -0.6].into_iter().any(|q: f64| {
            let v = Vec3::new(-si, 0.0, -co) * 1.2 + Vec3::new(co, 0.0, -si) * q;
            let p = st.ort + v;
            let Some(y) = grund(&s, p) else { return false };
            let auge = Vec3::new(p.x, y + 1.62, p.z);
            let kopf = st.ort + Vec3::new(0.0, 1.45, 0.0);
            (y - st.ort.y).abs() < 0.35 && !steht_in(&s, Vec3::new(p.x, y, p.z), 0.28) && s.sim.world().ray_cast(auge, kopf - auge, 1.0, &Filter::mask(welt::EBENE_WELT)).is_none()
        });
        if !da {
            f.push(String::from("kein Platz vor der Person"));
        }
        if !st.land && fahrbahn(st.ort) < 0.35 {
            f.push(format!("{:.2} m neben der Fahrbahn", fahrbahn(st.ort)));
        }
        if quer(st.ort) < 1.7 {
            f.push(format!("{:.2} m neben einem Weg über die Kreuzung", quer(st.ort)));
        }
        if gleis(st.ort) < 1.6 {
            f.push(format!("{:.2} m neben dem Gleis", gleis(st.ort)));
        }
        // (the taxi's passengers stand and walk elsewhere)
        for h in &d.halte {
            if weit(h.ort, st.ort) < 1.2 || weit(h.tuer, st.ort) < 0.8 {
                f.push(format!("beim Halt {}", h.schild));
            }
        }
        // (where it would stand well: the nearest place with room around it, for whoever moves the data)
        let mut statt = String::new();
        if !f.is_empty() {
            'suche: for r in 1..90 {
                for k in 0..24 {
                    let (si, co) = sincos(k as f64 * core::f64::consts::PI / 12.0);
                    let p = st.ort + Vec3::new(si, 0.0, co) * (r as f64 * 0.1);
                    if grund(&s, p).is_some_and(|y| (y - g.hoehe(p.x, p.z) - g.ueber(st.ort)).abs() < 0.04) && !steht_in(&s, p, 0.36) && fahrbahn(p) > 0.5 && quer(p) > 1.9 && gleis(p) > 1.9 {
                        statt = format!(" (frei: {:.2}, {:.2})", p.x, p.z);
                        break 'suche;
                    }
                }
            }
        }
        c.check(f.is_empty(), || format!("{}: {}{statt}", st.name, f.join("; ")));
        zeilen.push(format!("{} {:.2}", st.name, grund(&s, st.ort).unwrap_or(f64::NAN)));
    }
    // the board: something of the house's wall behind it
    let o = &s.orte.werkstatt;
    let t = o.welt(d.tafel);
    let hinein = o.welt(d.tafel + Vec3::new(0.0, 0.0, -0.4)) - t;
    c.note(&format!("die Tafel bei ({:.2}, {:.2}, {:.2}), die Wand dahinter {:?}", t.x, t.y, t.z, s.sim.world().ray_cast(t - hinein, hinein, 3.0, &Filter::mask(welt::EBENE_WELT)).map(|h| h.1.t * 0.4 - 0.4)));
    // ---- the kerbs
    for h in &d.halte {
        let mut f: Vec<String> = Vec::new();
        for (was, p) in [("die Kante", h.ort), ("die Stufe", h.tuer)] {
            match grund(&s, p) {
                Some(y) if (-0.03..0.5).contains(&(y - g.hoehe(p.x, p.z))) => {}
                y => f.push(format!("{was}: Boden {:.3} über dem Plan", y.map_or(f64::NAN, |y| y - g.hoehe(p.x, p.z)))),
            }
        }
        if steht_in(&s, g.welt(Vec3::new(h.ort.x, 0.02, h.ort.z)), 0.26) {
            f.push(String::from("an der Kante steht etwas"));
        }
        // the car beside them in its lane, its door's step
        let (sp, _) = wegweiser::spuren_bei(&n, h.ort);
        let nah = sp.iter().min_by(|a, b| n.weg(Stueck::Spur(a.spur)).naechster([h.ort.x, h.ort.z]).abstand.total_cmp(&n.weg(Stueck::Spur(b.spur)).naechster([h.ort.x, h.ort.z]).abstand)).ok_or("keine Spur")?;
        let (p, r) = n.weg(Stueck::Spur(nah.spur)).bei(nah.s);
        let gier = atan2(-r[0], -r[1]);
        let rechts = Vec3::new(-r[1], 0.0, r[0]);
        let seite = (h.ort - Vec3::new(p[0], 0.0, p[1])).dot(rechts);
        if seite < 1.0 {
            f.push(format!("der Gehweg liegt nicht rechts der Spur ({seite:.2} m)"));
        }
        let wagen = game2_core::spiel::auto_auf(&g, p[0], p[1], gier, -0.05);
        let mut im = Vec::new();
        s.sim.world().overlap(&Shape::cuboid(Vec3::new(0.85, 0.45, 2.3)), &wagen, &Filter::mask(welt::EBENE_WELT), &mut im);
        if !im.is_empty() {
            f.push(String::from("der Wagen steht dort in etwas"));
        }
        let tuer = wagen.transform_point(Vec3::new(1.26, 0.0, 0.6));
        if steht_in(&s, g.welt(Vec3::new(tuer.x, 0.02, tuer.z)), 0.24) {
            f.push(String::from("neben der Wagentür steht etwas"));
        }
        c.check(f.is_empty(), || format!("Halt {}: {}", h.schild, f.join("; ")));
    }
    Ok(())
}

// ---- a player made of rules

pub(crate) struct Bot<'a> {
    pub(crate) s: Spiel,
    netz: Arc<Netz>,
    pub(crate) c: &'a mut Ctx,
    /// what was read on the way
    spur: Vec<String>,
    /// (the day, t_tag.rs) watches everything around while the player does his work
    pub(crate) wache: Option<crate::t_tag::Wache>,
    /// (the checksum, t_tag.rs) everything that is told counts
    pub(crate) mit: Option<Summe>,
}

impl Bot<'_> {
    pub(crate) fn tick(&mut self, e: &Eingabe) {
        self.s.tick(e);
        if let Some(w) = &mut self.wache {
            w.sehen(&self.s);
        }
        if let Some(m) = &mut self.mit {
            m.v(self.s.figur.position);
            m.u(self.s.geld() as u64);
            if self.s.takt % 60 == 0 {
                if let Some(f) = &self.s.fahrten {
                    f.summe(m);
                }
            }
        }
    }

    pub(crate) fn warte(&mut self, n: u32) {
        for _ in 0..n {
            self.tick(&Eingabe::default());
        }
    }

    /// the state now laid over itself through a save: it goes on the same (compared after `n` ticks)
    pub(crate) fn speicherprobe(&mut self, wo: &str) -> Result<(), String> {
        let b = speicher::speichern(&self.s);
        let mut zwei = Vec::new();
        // (once as it is, once after a load: the car's springs start from rest, so what is compared are this part's numbers)
        for k in 0..2 {
            speicher::laden(&mut self.s, &b)?;
            if k == 0 {
                let b2 = speicher::speichern(&self.s);
                // (which section: its tag, four capitals or digits before the place)
                let wo_anders = b.iter().zip(&b2).position(|(x, y)| x != y).unwrap_or(0);
                let marke = (0..wo_anders.saturating_sub(3)).rev().find(|&i| b[i..i + 4].iter().all(|c| c.is_ascii_uppercase())).unwrap_or(0);
                // (the car's rotation is made to length 1 again when it is laid down: its last bit may change.  Its four numbers are
                // the bytes 157 to 189 of the section "SPIE" behind its head; the file's own checksum, its last four bytes, follows)
                let spie = b.windows(4).position(|w| w == b"SPIE").unwrap_or(0);
                let drehung = spie + 157..spie + 157 + 12 + 32;
                let gleich = b.len() == b2.len() && b.iter().zip(&b2).enumerate().all(|(i, (x, y))| x == y || self.s.modus == Modus::ImAuto && (drehung.contains(&i) || i + 4 >= b.len()));
                self.c.check(gleich, || format!("{wo}: speichern, laden, speichern gibt andere Bytes ({} und {}, ab {wo_anders}, {} nach {})", b.len(), b2.len(), wo_anders - marke, String::from_utf8_lossy(&b[marke..marke + 4])) + &format!("; alle Stellen: {:?}", b.iter().zip(&b2).enumerate().filter(|(_, (x, y))| x != y).map(|(i, _)| i as i64 - spie as i64).take(40).collect::<Vec<_>>()));
            }
            self.warte(240);
            let (mut f, mut l, mut p) = (Summe::default(), Summe::default(), Summe::default());
            if let Some(x) = &self.s.fahrten {
                // (how calm a ride is and where the car stands follow from its springs, see below)
                let mut x = x.clone();
                if self.s.modus != Modus::ZuFuss {
                    if let Some(m) = x.taxi.fahrt.as_mut() {
                        (m.unruhe, m.gier, m.ort) = (0.0, 0.0, Vec3::ZERO);
                    }
                    x.leute.iter_mut().for_each(|p| p.gier = 0.0);
                }
                x.summe(&mut f);
            }
            // (in the car its springs settle a little differently each time, and the traffic sees the car)
            if let (Some(x), Modus::ZuFuss) = (&self.s.leben, &self.s.modus) {
                x.summe(&mut l);
            }
            p.v(self.s.figur.position);
            p.u(self.s.geld() as u64);
            zwei.push([f.h, l.h, p.h]);
        }
        self.c.check(zwei[0] == zwei[1], || format!("{wo}: zweimal geladen geht es verschieden weiter (Fahrten, Leben, Figur: {:?})", [0, 1, 2].map(|k| zwei[0][k] == zwei[1][k])));
        speicher::laden(&mut self.s, &b)
    }

    /// on foot straight to a point
    pub(crate) fn gehe(&mut self, ziel: Vec3, nah: f64) -> Result<(), String> {
        let mut fest = 0u32;
        // (the nearest so far, since when it has not come nearer, how often it went round something)
        let (mut naechst, mut seit, mut herum) = (f64::MAX, 0u32, 0u32);
        for t in 0..40 * 60u32 {
            let p = self.s.ort();
            let l = weit(p, ziel);
            if l <= nah {
                return Ok(());
            }
            if l < naechst - 0.05 {
                (naechst, seit) = (l, t);
            } else if t - seit > 240 {
                (naechst, seit) = (l, t);
                herum += 1;
            }
            let d = self.um_den_wagen(p, ziel) - p;
            // (somebody in the way: a step aside; the board or a post: round it, the other way the next time)
            let quer = (if herum % 2 == 0 { 1.0 } else { -1.0 }) * if t - seit > 150 { 1.75 } else if fest > 40 { if fest / 90 % 2 == 0 { 1.1 } else { -1.1 } } else { 0.0 };
            let mut e = Eingabe { vor: if l < 0.6 { (l / 0.6).max(0.35) } else { 1.0 }, laufen: l > 3.0, ..Eingabe::default() };
            e.blick_x = -game::camera::wrap_angle(atan2(-d.x, -d.z) + quer - self.s.kamera.yaw);
            self.tick(&e);
            if weit(self.s.ort(), p) < 0.008 { fest += 1 } else if t % 3 == 0 { fest = fest.saturating_sub(1) }
        }
        let p = self.s.ort();
        let da: Vec<String> = self.s.leben.iter().flat_map(|l| l.sammlung.hindernisse.iter()).filter(|h| weit(h.ort, p) < 6.0).map(|h| format!("{:?} {} ({:.1}, {:.1})", h.art, h.nr, h.ort.x, h.ort.z)).collect();
        let mut im = Vec::new();
        self.s.sim.world().overlap(&Shape::capsule(0.6, 0.36), &Iso::at(p + Vec3::new(0.0, 0.98, 0.0)), &Filter::mask(u32::MAX), &mut im);
        Err(format!("zu Fuß bei ({:.1}, {:.2}, {:.1}) nicht bis ({:.1}, {:.1}); dort {da:?}, berührt {:?}, Gespräch {}, Tempo {:.2}", p.x, p.y, p.z, ziel.x, ziel.z, im.iter().map(|k| self.s.sim.iso(*k).map(|b| b.pos)).collect::<Vec<_>>(), self.s.gespraech.is_some(), self.s.tempo()))
    }

    /// where to walk to when the car stands between p and the place: round the corner of it that is the shorter way
    fn um_den_wagen(&self, p: Vec3, ziel: Vec3) -> Vec3 {
        if self.s.modus != Modus::ZuFuss {
            return ziel;
        }
        let l = self.s.auto_lage();
        let (a, b) = (l.inverse_transform_point(Vec3::new(p.x, l.pos.y, p.z)), l.inverse_transform_point(Vec3::new(ziel.x, l.pos.y, ziel.z)));
        let durch = |a: [f64; 2], b: [f64; 2]| {
            let (mut t0, mut t1) = (0.0f64, 1.0f64);
            for (u, v, h) in [(a[0], b[0], 1.25), (a[1], b[1], 2.35)] {
                let d = v - u;
                if d.abs() < 1e-9 {
                    if u.abs() >= h {
                        return false;
                    }
                    continue;
                }
                let (s, e) = ((-h - u) / d, (h - u) / d);
                (t0, t1) = (t0.max(s.min(e)), t1.min(s.max(e)));
            }
            t0 + 0.02 < t1
        };
        let (a, b) = ([a.x, a.z], [b.x, b.z]);
        // (a place at the car itself: straight to it)
        if b[0].abs() < 1.25 && b[1].abs() < 2.35 || !durch(a, b) {
            return ziel;
        }
        let weit = |u: [f64; 2], v: [f64; 2]| sqrt((u[0] - v[0]) * (u[0] - v[0]) + (u[1] - v[1]) * (u[1] - v[1]));
        [[1.5, 2.6], [1.5, -2.6], [-1.5, 2.6], [-1.5, -2.6]].into_iter().filter(|e| !durch(a, *e) && weit(a, *e) > 0.25).map(|e| (weit(a, e) + weit(e, b), e))
            .min_by(|x, y| x.0.total_cmp(&y.0)).map_or(ziel, |(_, e)| l.transform_point(Vec3::new(e[0], 0.0, e[1])))
    }

    /// on foot along the people's ways
    pub(crate) fn gehe_weit(&mut self, ziel: Vec3, nah: f64) -> Result<(), String> {
        for p in fussweg(&self.s, self.s.ort(), ziel).ok_or("kein Fußweg")? {
            if weit(p, ziel) < nah {
                break;
            }
            // (under the parked car: the next one)
            let q = self.s.auto_lage().inverse_transform_point(p);
            if q.x.abs() < 1.25 && q.z.abs() < 2.35 {
                continue;
            }
            self.gehe(p, 0.7)?;
        }
        self.gehe(ziel, nah)
    }

    /// looks at a point and presses "use" on what must be there
    pub(crate) fn benutze(&mut self, ziel: Vec3, soll: &str) -> Result<(), String> {
        for _ in 0..90 {
            let (gier, nick) = self.s.blick_auf(ziel);
            let e = Eingabe { blick_x: -game::camera::wrap_angle(gier - self.s.kamera.yaw), blick_y: -(nick - self.s.kamera.pitch), ..Eingabe::default() };
            self.tick(&e);
            if self.s.hinweis.as_ref().is_some_and(|h| h.text == soll) {
                self.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
                return Ok(());
            }
        }
        let p = self.s.ort();
        Err(format!("„{soll}“ erwartet, da ist {:?} (bei ({:.2}, {:.2}))", self.s.hinweis.as_ref().map(|h| h.text.clone()), p.x, p.z))
    }

    /// through a talk to its end; at a choice the answer that begins so
    pub(crate) fn rede(&mut self, antwort: &str) -> Result<(), String> {
        for _ in 0..200 {
            let e = match self.s.gespraech.as_ref().map(|g| &g.anzeige) {
                None => return Ok(()),
                Some(Anzeige::Zeile { .. }) => Eingabe { weiter: true, ..Eingabe::default() },
                Some(Anzeige::Wahl(a)) => {
                    let n = a.iter().position(|t| t.starts_with(antwort)).ok_or_else(|| format!("keine Antwort „{antwort}“ in {a:?}"))?;
                    Eingabe { antwort: Some(n as u8), ..Eingabe::default() }
                }
            };
            self.tick(&e);
            self.warte(3);
        }
        Err(String::from("das Gespräch endet nicht"))
    }

    /// drives along the lanes until the car stands before a place
    pub(crate) fn fahre(&mut self, ziel: Vec3, vorher: f64) -> Result<(), String> {
        let n = self.netz.clone();
        let mut steht = 0u32;
        let voll = VehicleParams::default().max_steer;
        let mut linie: Vec<[f64; 2]> = Vec::new();
        let mut tempo: Vec<f64> = Vec::new();
        let mut anfahrt = false;
        let mut hier = 0usize;
        // (how long under way, how long of it standing, how far)
        let mut zurueck = 0;
        let (von, mut stand, mut weg) = (self.s.auto_lage().pos, 0u32, 0.0f64);
        for t in 0..20 * 3600u32 {
            let l = self.s.auto_lage();
            let v = self.s.auto_tempo();
            stand += u32::from(v.abs() < 0.2);
            weg += v.abs() / 60.0;
            // (not on the last metres: a step past the place would be a way round the whole block)
            if t % 600 == 0 && linie.len() > hier + 12 || linie.is_empty() || anfahrt && t % 10 == 0 {
                match strecke(&n, &l, ziel) {
                    // (in the middle of a turning the lane found beside the car may be the one straight on: who is on the way stays on it)
                    Some(x) if !anfahrt && linie.get(hier).is_some_and(|p| x.0.len() > linie.len() - hier + 60 && weit(Vec3::new(p[0], 0.0, p[1]), Vec3::new(l.pos.x, 0.0, l.pos.z)) < 2.0) => {}
                    Some(x) => {
                        // (a turning missed: worth a line)
                        if !anfahrt && !linie.is_empty() && x.0.len() > linie.len() - hier + 60 {
                            self.c.note(&format!("Takt {}: bei ({:.1}, {:.1}) neu geplant: {} statt {} m", self.s.takt, l.pos.x, l.pos.z, x.0.len(), linie.len() - hier));
                        }
                        anfahrt = false;
                        (linie, tempo) = x;
                        hier = 0;
                    }
                    // (off the roads: straight to the nearest piece of them ahead)
                    None if linie.is_empty() || anfahrt => {
                        (linie, tempo) = auf_die_strasse(&n, &l).ok_or_else(|| format!("keine Straße nahe ({:.0}, {:.0})", l.pos.x, l.pos.z))?;
                        anfahrt = true;
                        hier = 0;
                    }
                    None => {}
                }
            }
            // where on it
            let q = [l.pos.x, l.pos.z];
            // (from where it was on: a way that comes past itself again is not shortened)
            let i = (hier..(hier + 12).min(linie.len())).min_by(|&a, &b| {
                let d = |k: usize| {
                    let (x, z) = (linie[k][0] - q[0], linie[k][1] - q[1]);
                    x * x + z * z
                };
                d(a).total_cmp(&d(b))
            }).unwrap_or(0);
            hier = i;
            let rest = (linie.len() - 1 - i) as f64;
            // (a line that does not end beside the place would be a fault of the way finding; the mill's door is 30 m from the road)
            let e = linie[linie.len() - 1];
            if !anfahrt && weit(Vec3::new(e[0], 0.0, e[1]), Vec3::new(ziel.x, 0.0, ziel.z)) > 36.0 {
                return Err(format!("der Weg von ({:.1}, {:.1}) nach ({:.1}, {:.1}) endet bei ({:.1}, {:.1})", l.pos.x, l.pos.z, ziel.x, ziel.z, e[0], e[1]));
            }
            if anfahrt {
                // (on the way to the road)
            } else if rest <= vorher + 0.5 && v.abs() < 0.2 || rest < 0.5 && v.abs() < 0.3 {
                // (at the place, not somewhere behind it: a car left standing at a lane's end is in everybody's way)
                let vorbei = weit(Vec3::new(e[0], 0.0, e[1]), Vec3::new(l.pos.x, 0.0, l.pos.z));
                self.c.check(vorbei < vorher + 3.0, || format!("der Wagen steht {vorbei:.1} m vom Ende seines Wegs bei ({:.1}, {:.1}), er steht bei ({:.1}, {:.1})", e[0], e[1], l.pos.x, l.pos.z));
                if t > 240 * 60 {
                    self.c.note(&format!("({:.0}, {:.0}) nach ({:.0}, {:.0}): {} s, {weg:.0} m, davon {} s im Stehen", von.x, von.z, ziel.x, ziel.z, t / 60, stand / 60));
                }
                return Ok(());
            }
            let voraus = 3.2 + 0.55 * v.max(0.0);
            let k = (i + voraus as usize + 1).min(linie.len() - 1);
            let p = l.inverse_transform_point(Vec3::new(linie[k][0], l.pos.y, linie[k][1]));
            let kr = 2.0 * p.x / (p.x * p.x + p.z * p.z).max(1.0);
            let seite = (atan2(2.9 * kr, 1.0) / (voll * einschlag(v))).clamp(-1.0, 1.0);
            // as fast as the bends ahead and the stop allow
            let mut soll: f64 = 8.0;
            for (j, tj) in tempo.iter().enumerate().skip(i).take(45) {
                soll = soll.min(sqrt(tj * tj + 2.0 * 1.6 * (j - i) as f64));
            }
            soll = soll.min(sqrt(2.0 * 1.3 * (rest - if anfahrt { -3.0 } else { vorher }).max(0.0)));
            // nobody is driven at
            if let Some(d) = self.vor_dem_wagen(&l, &linie[i..(i + 26).min(linie.len())]) {
                soll = soll.min(sqrt(2.0 * 2.0 * (d - 2.4).max(0.0)));
            }
            // (at the end of its way the foot stays on the brake: downhill the car would roll on past the place)
            let vor = if v > soll + 0.7 || soll < 0.15 && v >= 0.4 { -((v - soll) * 0.35).clamp(0.15, 1.0) } else if v < soll - 0.2 { ((soll - v) * 0.5).clamp(0.15, 0.8) } else { 0.0 };
            // (uphill more of it: what the slope takes)
            let vor = if vor > 0.0 { (vor + 7.0 * l.transform_vector(Vec3::new(0.0, 0.0, -1.0)).y).clamp(0.05, 1.0) } else { vor };
            let vor = if soll < 0.15 && v < 0.4 { 0.0 } else { vor };
            self.tick(&Eingabe { vor, seite, bremse: soll < 0.15 && v < 0.4, ..Eingabe::default() });
            steht = if v.abs() < 0.2 { steht + 1 } else { 0 };
            // (nose to nose with somebody at a junction: back a car's length when there is room behind, as anybody would, and let them go)
            if steht == 25 * 60 && zurueck < 4 {
                zurueck += 1;
                let l = self.s.auto_lage();
                let hs = crate::t_tag::alles(&self.s);
                // (what lies behind it, not only whose middle: a tram stands beside the car as long as it is)
                let frei = |r: f64| !hs.iter().filter(|h| h.art != Hinderart::Wagen || h.nr != 0).any(|h| {
                    (0..=(r / 0.5) as usize + 1).any(|i| [-0.8, 0.0, 0.8].iter().any(|x| {
                        let p = l.transform_point(Vec3::new(*x, 0.0, 2.3 + 0.5 * i as f64));
                        h.abstand(Vec3::new(p.x, h.ort.y, p.z)) < 0.3
                    }))
                });
                if let Some(r) = [4.5, 2.2].into_iter().find(|r| frei(*r)) {
                    self.c.note(&format!("Takt {}: setzt bei ({:.1}, {:.1}) zurück", self.s.takt, l.pos.x, l.pos.z));
                    for _ in 0..480 {
                        if weit(self.s.auto_lage().pos, l.pos) > r {
                            break;
                        }
                        self.tick(&Eingabe { vor: -0.4, ..Eingabe::default() });
                    }
                    // (until those before it have gone, at most a minute)
                    for t in 0..60 * 60 {
                        let l = self.s.auto_lage();
                        let da = crate::t_tag::alles(&self.s).iter().any(|h| {
                            let q = l.inverse_transform_point(h.ort);
                            h.art == Hinderart::Verkehr && q.x.abs() < 5.0 && q.z < 1.0 && q.z > -13.0
                        });
                        if t > 5 * 60 && !da {
                            break;
                        }
                        self.tick(&Eingabe { bremse: true, ..Eingabe::default() });
                    }
                }
            }
            if steht == 40 * 60 {
                self.c.note(&format!("Takt {}: der Wagen steht 40 s bei ({:.1}, {:.1}), soll {soll:.2}, vor ihm {:?}", self.s.takt, l.pos.x, l.pos.z, self.wer_vor_dem_wagen(&l)));
            }
            if steht > 100 * 60 {
                let wer: Vec<String> = self.s.leben.iter().flat_map(|x| x.passanten.leute.iter().enumerate()).filter(|(_, m)| m.nah && weit(m.ort, l.pos) < 6.0).map(|(i, m)| format!("{i} {:?} bei {:.2?}", m.tun, l.inverse_transform_point(m.ort))).collect();
                let hs = crate::t_tag::alles(&self.s);
                for x in self.s.leben.iter() {
                    for (k, w) in x.verkehr.wagen.iter().enumerate().filter(|(_, w)| weit(w.ort(), l.pos) < 25.0) {
                        let q = l.inverse_transform_point(w.ort());
                        self.c.note(&format!("{:?} {} bei ({:.1}, {:.1}) vom Wagen aus, wartet {}: {}", w.sorte, w.nr, q.x, q.z, w.gewartet, x.verkehr.steht_weil(k, &hs)));
                    }
                }
                let warum: Vec<String> = self.s.leben.iter().flat_map(|x| x.passanten.leute.iter().enumerate().filter(|(_, m)| m.nah && weit(m.ort, l.pos) < 3.6).map(|(i, _)| x.passanten.steht_weil(i, &x.sammlung.absichten))).collect();
                self.c.note(&format!("um den Wagen: {}; {}", wer.join(", "), warum.join(" | ")));
                return Err(format!("der Wagen steht seit 100 s bei ({:.1}, {:.1}), noch {rest:.0} m; vor ihm {:?}", l.pos.x, l.pos.z, self.vor_dem_wagen(&l, &linie[i..(i + 26).min(linie.len())])));
            }
        }
        Err(String::from("nicht angekommen"))
    }

    /// how far the way before the car is free of vehicles, the tram and people
    /// (for a message) what stands within six metres before the car
    fn wer_vor_dem_wagen(&self, l: &Iso) -> Vec<String> {
        let mut hs = self.s.leben.as_ref().map_or(Vec::new(), |x| x.sammlung.hindernisse.clone());
        if let Some(f) = &self.s.fahrten {
            f.hindernisse(&mut hs);
        }
        let hier = |h: &game2_core::umfeld::Hindernis| l.inverse_transform_point(h.ort);
        hs.iter().filter(|h| hier(h).z < 0.0 && hier(h).z > -9.0 && hier(h).x.abs() < 3.0).map(|h| format!("{:?} {} bei ({:.1}, {:.1})", h.art, h.nr, hier(h).x, hier(h).z)).collect()
    }

    fn vor_dem_wagen(&self, l: &Iso, linie: &[[f64; 2]]) -> Option<f64> {
        let mut hs = self.s.leben.as_ref().map_or(Vec::new(), |x| x.sammlung.hindernisse.clone());
        if let Some(f) = &self.s.fahrten {
            f.hindernisse(&mut hs);
        }
        let mut best: Option<f64> = None;
        for (k, p) in linie.iter().enumerate() {
            for h in hs.iter().filter(|h| h.art != Hinderart::Wagen || h.nr != 0) {
                // (whoever stands beside the car steps aside when it moves off)
                let hier = l.inverse_transform_point(h.ort);
                if weit(h.ort, l.pos) > 40.0 || h.art == Hinderart::Passant && hier.x.abs() < 2.0 && hier.z > -1.9 {
                    continue;
                }
                if h.abstand(Vec3::new(p[0], h.ort.y, p[1])) < 1.15 {
                    best = Some(best.map_or(k as f64, |b| b.min(k as f64)));
                }
            }
        }
        best
    }

    pub(crate) fn einsteigen(&mut self) -> Result<(), String> {
        let l = self.s.auto_lage();
        self.gehe_weit(l.transform_point(Vec3::new(1.7, 0.0, 0.0)), 0.6)?;
        self.benutze(l.pos, "Einsteigen")?;
        self.s.modus.eq(&Modus::ImAuto).then_some(()).ok_or_else(|| String::from("nicht im Wagen"))
    }

    pub(crate) fn aussteigen(&mut self) -> Result<(), String> {
        for _ in 0..300 {
            if self.s.auto_tempo().abs() < 0.3 {
                self.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
                self.warte(20);
                return (self.s.modus == Modus::ZuFuss).then_some(()).ok_or_else(|| format!("nicht ausgestiegen: {:?}", self.s.meldung));
            }
            self.tick(&Eingabe { bremse: true, ..Eingabe::default() });
        }
        Err(String::from("der Wagen hält nicht"))
    }

    /// the figure put somewhere (between two plays of the test)
    pub(crate) fn stelle(&mut self, p: Vec3) {
        self.s.figur = CharacterState::new(p);
        self.s.modus = Modus::ZuFuss;
        self.warte(30);
    }

    /// the car somewhere, at rest (`ort` over the flat plan)
    fn stelle_wagen(&mut self, ort: Vec3, gier: f64) {
        let k = self.s.wagen.koerper;
        self.s.sim.set_iso(k, game2_core::spiel::auto_auf(&self.s.orte.gelaende, ort.x, ort.z, gier, ort.y));
        self.s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
        self.warte(60);
    }

    pub(crate) fn fahrten(&self) -> Result<&Fahrten, String> {
        self.s.fahrten.as_ref().ok_or_else(|| String::from("keine Fahrten"))
    }

    /// the errand's note on the board, taken through the talk (put there first when others hang)
    pub(crate) fn zettel_nehmen(&mut self, name: &str) -> Result<usize, String> {
        let f = self.s.fahrten.as_mut().ok_or("keine Fahrten")?;
        let b = f.daten.boten.iter().position(|b| b.name == name).ok_or("den Botengang gibt es nicht")?;
        let i = f.folge.iter().position(|&x| x as usize == b).ok_or("nicht in der Folge")?;
        let x = f.folge.remove(i);
        f.folge.insert(0, x);
        let o = self.s.orte.werkstatt.clone();
        let t = self.fahrten()?.daten.tafel;
        self.gehe_weit(o.welt(Vec3::new(t.x, 0.0, 1.5)), 0.35)?;
        self.benutze(o.welt(t), "Die Tafel lesen")?;
        let text = {
            let g = self.s.gespraech.as_ref().ok_or("die Tafel sagt nichts")?;
            format!("{:?}", g.anzeige)
        };
        self.spur.push(text);
        // (the answer that takes it: the one whose event has its name)
        let (_, d) = self.s.inhalt.dialog("fahrten").ok_or("kein Dialog")?;
        let frei = d.nodes.iter().find(|n| n.id == "frei").ok_or("kein Knoten frei")?;
        let antwort = frei.stmts.iter().find_map(|(s, _)| match s {
            game::story::dialog::Stmt::Answer(a) if format!("{:?}", a.effects).contains(&format!("\"bote.{name}\"")) => Some(a.text.text.clone()),
            _ => None,
        }).ok_or("keine Antwort dafür")?;
        self.rede(&antwort)?;
        self.warte(2);
        (self.fahrten()?.lauf.is_some_and(|l| l.bote as usize == b)).then_some(b).ok_or_else(|| String::from("der Zettel ist nicht genommen"))
    }

    pub(crate) fn vor(&self, st: usize, m: f64) -> Result<(Vec3, Vec3), String> {
        let p = &self.fahrten()?.daten.stellen[st];
        let (si, co) = sincos(p.gier);
        Ok((p.ort + Vec3::new(-si, 0.0, -co) * m, p.ort + Vec3::new(0.0, 1.35, 0.0)))
    }
}

/// the way on foot along the people's ways (None: too far off them)
fn fussweg(s: &Spiel, von: Vec3, nach: Vec3) -> Option<Vec<Vec3>> {
    let n = &s.leben.as_ref()?.passanten.netz;
    let nah = |p: Vec3| (0..n.kanten.len() as u16).map(|k| {
        let e = &n.kanten[k as usize];
        let q = n.naechste(k, p, e.von, e.bis - e.von);
        (q.1, k, q.0)
    }).min_by(|a, b| a.0.total_cmp(&b.0));
    let (a, b) = (nah(von)?, nah(nach)?);
    let w = n.weg((a.1, a.2), (b.1, b.2), &mut Suche::default())?;
    let mut out = Vec::new();
    for (i, x) in w.iter().enumerate() {
        let l = n.kanten[x.kante as usize].laenge;
        let mut s0 = if i == 0 { a.2 } else if x.vor { 0.0 } else { l };
        let s1 = if i + 1 == w.len() { b.2 } else if x.vor { l } else { 0.0 };
        loop {
            out.push(n.lage(x.kante, s0).ort);
            if (s1 - s0).abs() < 1.6 {
                break;
            }
            s0 += if s1 > s0 { 1.5 } else { -1.5 };
        }
    }
    Some(out)
}

/// off the roads: a line to the nearest piece of them that lies ahead, turning into its direction
fn auf_die_strasse(n: &Netz, auto: &Iso) -> Option<(Vec<[f64; 2]>, Vec<f64>)> {
    let vorn = auto.transform_vector(Vec3::new(0.0, 0.0, -1.0));
    let mut best: Option<(f64, [f64; 2], [f64; 2])> = None;
    let alle = (0..n.spuren.len() as u16).map(Stueck::Spur).chain((0..n.wege.len() as u16).map(Stueck::Weg));
    for st in alle {
        let w = n.weg(st);
        for k in 0..(w.laenge() / 2.0) as usize {
            let (p, r) = w.bei(k as f64 * 2.0);
            let (dx, dz) = (p[0] - auto.pos.x, p[1] - auto.pos.z);
            let l = sqrt(dx * dx + dz * dz);
            if !(7.0..60.0).contains(&l) {
                continue;
            }
            let (hin, an) = ((dx * vorn.x + dz * vorn.z) / l, (dx * r[0] + dz * r[1]) / l);
            let wert = l + 25.0 * (1.0 - hin) + 12.0 * (1.0 - an);
            if hin > 0.2 && an > 0.2 && best.is_none_or(|b| wert < b.0) {
                best = Some((wert, p, r));
            }
        }
    }
    let (_, p, r) = best?;
    // (a curve from the car's nose into the piece's direction)
    let a = [auto.pos.x, auto.pos.z];
    let l = sqrt((p[0] - a[0]) * (p[0] - a[0]) + (p[1] - a[1]) * (p[1] - a[1]));
    let (b, c) = ([a[0] + vorn.x * l * 0.35, a[1] + vorn.z * l * 0.35], [p[0] - r[0] * l * 0.35, p[1] - r[1] * l * 0.35]);
    let m = l as usize + 2;
    let punkt = |t: f64, i: usize| {
        let u = 1.0 - t;
        u * u * u * a[i] + 3.0 * u * u * t * b[i] + 3.0 * u * t * t * c[i] + t * t * t * p[i]
    };
    let linie: Vec<[f64; 2]> = (0..=m).map(|k| k as f64 / m as f64).map(|t| [punkt(t, 0), punkt(t, 1)]).collect();
    Some((linie, alloc::vec![3.0; m + 1]))
}

/// the line of the lanes to a place, a point a metre, and how fast each may be driven
fn strecke(n: &Netz, auto: &Iso, ziel: Vec3) -> Option<(Vec<[f64; 2]>, Vec<f64>)> {
    let von = wegweiser::stueck_bei(n, auto.pos, gier_von_iso(auto), 9.0)?;
    // (to the lane beside the place, not the one across the road)
    let (alle, _) = wegweiser::spuren_bei(n, ziel);
    let seite = |p: &wegweiser::Platz| n.weg(Stueck::Spur(p.spur)).naechster([ziel.x, ziel.z]);
    let rechts: Vec<wegweiser::Platz> = alle.iter().copied().filter(|p| seite(p).rechts > 0.0).collect();
    let ziele = if rechts.is_empty() { alle } else { rechts };
    let st = wegweiser::strecke(n, von, &ziele).or_else(|| wegweiser::strecke(n, von, &wegweiser::spuren_bei(n, ziel).0))?;
    let mut p: Vec<[f64; 2]> = Vec::new();
    let mut v: Vec<f64> = Vec::new();
    let mut dazu = |s: Stueck, a: f64, b: f64| {
        let (w, tempo) = (n.weg(s), match s {
            Stueck::Spur(i) => n.spuren[i as usize].tempo,
            Stueck::Weg(_) => 6.0,
        });
        let mut x = a;
        while x < b {
            p.push(w.bei(x).0);
            v.push(tempo.min(1.35 * n.bogen(s, x)));
            x += 1.0;
        }
    };
    let mut hier = von;
    for &w in &st.wege {
        if hier.0 != Stueck::Weg(w) {
            dazu(hier.0, hier.1, n.laenge(hier.0));
            hier = (Stueck::Weg(w), 0.0);
        }
        dazu(hier.0, hier.1, n.laenge(hier.0));
        hier = (Stueck::Spur(n.wege[w as usize].nach), 0.0);
    }
    let Stueck::Spur(sp) = hier.0 else { return None };
    let s1 = ziele.iter().chain(wegweiser::spuren_bei(n, ziel).0.iter()).find(|z| z.spur == sp).map(|z| z.s)?;
    dazu(hier.0, hier.1, s1.max(hier.1 + 0.5));
    Some((p, v))
}

/// a player in the town as the window has it: the story told beside the errands (its events, its people)
pub(crate) fn bot<'a>(c: &'a mut Ctx, w: &crate::welt::Welt) -> Result<Bot<'a>, String> {
    bot_mit(c, w, true)
}

pub(crate) fn bot_mit<'a>(c: &'a mut Ctx, w: &crate::welt::Welt, geschichte: bool) -> Result<Bot<'a>, String> {
    let mut s = stadt_spiel(w, !crate::flag("--ohne-leben"))?;
    if geschichte {
        s.erzaehlen(Arc::new(game2_core::erzaehlung::Erzaehlung::eingebaut(&s.orte.gelaende)?));
        s.am_markt();
    }
    let _ = s.story.apply(&game::story::Effects { list: alloc::vec![game::story::Effect::Set(String::from("fahrten.frei"))] });
    let netz = Arc::new(Netz::eingebaut(&s.orte.gelaende)?);
    Ok(Bot { s, netz, c, spur: Vec::new(), wache: None, mit: None })
}

fn zu_fuss(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let mut b = bot(c, w)?;
    brot(&mut b)?;
    let (t, spur) = (b.s.takt, b.spur.join(" | "));
    b.c.note(&format!("das Brot in {} s zu Fuß; die Tafel: {spur}", t / 60));
    Ok(())
}

/// the bread from the Kirchgasse to the Hirsch: the board, the way, the person, the hands, the other person, the money
pub(crate) fn brot(b: &mut Bot<'_>) -> Result<(), String> {
    let geld = b.s.geld();
    let i = b.zettel_nehmen("brot")?;
    let (von, nach, lohn) = {
        let x = &b.fahrten()?.daten.boten[i];
        (x.von as usize, x.nach as usize, x.lohn)
    };
    let (p, kopf) = b.vor(von, 1.2)?;
    b.gehe_weit(p, 0.35)?;
    b.benutze(kopf, "Den Korb abholen")?;
    b.rede("")?;
    b.warte(2);
    let da = b.fahrten()?.lauf.is_some_and(|l| l.wo == Wo::Hand);
    b.c.check(da, || String::from("der Korb ist nicht in der Hand"));
    b.speicherprobe("mit dem Korb in der Hand")?;
    // (with the hands full nobody runs)
    let mut schnell: f64 = 0.0;
    for _ in 0..90 {
        b.tick(&Eingabe { vor: 1.0, laufen: true, ..Eingabe::default() });
        schnell = schnell.max(b.s.tempo());
    }
    b.c.check(schnell < 1.7, || format!("mit dem Korb {schnell:.1} m/s"));
    let (p, kopf) = b.vor(nach, 1.2)?;
    b.gehe_weit(p, 0.35)?;
    b.benutze(kopf, "Den Korb übergeben")?;
    b.rede("")?;
    b.warte(2);
    let (l, g, z) = (b.fahrten()?.lauf, b.s.geld(), zaehler(&b.s, "fahrten.zahl"));
    b.c.check(l.is_none() && g == geld + lohn && z == 1, || format!("nach dem Brot: {l:?}, {g} statt {} Pfennig, {z} Botengänge", geld + lohn));
    Ok(())
}

pub(crate) fn zaehler(s: &Spiel, n: &str) -> i64 {
    s.story.state.counters.get(n).copied().unwrap_or(0)
}

/// an errand with the car: to the place, the goods onto the back seat, there, off it, over
pub(crate) fn botengang_mit_wagen(b: &mut Bot<'_>, name: &str, worte: [&str; 4], mitte: bool) -> Result<(), String> {
    let geld = b.s.geld();
    let i = b.zettel_nehmen(name)?;
    let (von, nach, lohn) = {
        let x = &b.fahrten()?.daten.boten[i];
        (x.von as usize, x.nach as usize, x.lohn)
    };
    for (st, k) in [(von, 0), (nach, 1)] {
        let ort = b.fahrten()?.daten.stellen[st].ort;
        b.einsteigen()?;
        b.fahre(ort, 1.5)?;
        if k == 1 && mitte {
            // (goods lie in the car)
            b.speicherprobe("mit der Ware im Wagen")?;
        }
        b.aussteigen()?;
        let hinten = |b: &Bot<'_>| {
            let l = b.s.auto_lage();
            (l.transform_point(Vec3::new(1.75, -AUTO_HOCH, 1.0)), l.transform_point(Vec3::new(-0.28, 0.1, 1.17)))
        };
        if k == 1 {
            let (p, ziel) = hinten(b);
            b.gehe(p, 0.3)?;
            b.benutze(ziel, worte[3])?;
            b.warte(5);
        }
        let (p, kopf) = b.vor(st, 1.2)?;
        b.gehe_weit(p, 0.35)?;
        b.benutze(kopf, worte[k])?;
        b.rede("")?;
        b.warte(2);
        if k == 0 {
            let (p, ziel) = hinten(b);
            b.gehe_weit(p, 0.4)?;
            b.benutze(ziel, worte[2])?;
            b.warte(2);
            let wo = b.fahrten()?.lauf.map(|l| l.wo);
            b.c.check(wo == Some(Wo::Wagen), || format!("{name}: die Ware ist {wo:?} statt im Wagen"));
        }
    }
    let (l, g) = (b.fahrten()?.lauf, b.s.geld());
    b.c.check(l.is_none() && g == geld + lohn, || format!("{name}: {l:?}, {g} statt {} Pfennig", geld + lohn));
    Ok(())
}

fn mit_wagen(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let mut b = bot(c, w)?;
    botengang_mit_wagen(&mut b, "mehl", ["Den Sack abholen", "Den Sack übergeben", "Den Sack auf die Rückbank legen", "Den Sack vom Wagen nehmen"], true)?;
    let t = b.s.takt;
    b.c.note(&format!("das Mehl mit dem Wagen in {} s", t / 60));
    Ok(())
}

/// the medicine to Erlenried: over the country road beyond the net's lanes, into the village
fn ueber_land(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let mut b = bot(c, w)?;
    let i = b.zettel_nehmen("arznei")?;
    let (von, nach, lohn) = {
        let x = &b.fahrten()?.daten.boten[i];
        (x.von as usize, x.nach as usize, x.lohn)
    };
    // (fetched as the other groups do; here the way counts: the car at the town's edge, the box in it)
    let (p, kopf) = b.vor(von, 1.2)?;
    b.stelle(p + Vec3::new(0.0, 0.05, 0.0));
    b.benutze(kopf, "Den Korb abholen")?;
    b.rede("")?;
    b.stelle_wagen(Vec3::new(103.0, -0.1, -36.0), core::f64::consts::PI - 0.2);
    let l = b.s.auto_lage();
    b.stelle(l.transform_point(Vec3::new(1.75, -AUTO_HOCH + 0.1, 1.0)));
    b.benutze(l.transform_point(Vec3::new(-0.28, 0.1, 1.17)), "Den Korb auf die Rückbank stellen")?;
    b.warte(3);
    b.benutze(l.pos, "Einsteigen")?;
    let ort = b.fahrten()?.daten.stellen[nach].ort;
    let t0 = b.s.takt;
    b.fahre(ort, 0.0)?;
    let t1 = b.s.takt;
    b.speicherprobe("in Erlenried")?;
    b.aussteigen()?;
    let l = b.s.auto_lage();
    b.gehe(l.transform_point(Vec3::new(1.75, 0.0, 1.0)), 0.3)?;
    b.benutze(l.transform_point(Vec3::new(-0.28, 0.1, 1.17)), "Den Korb vom Wagen nehmen")?;
    b.warte(3);
    // (the car came back over the square and stands on the farm's side: along the pavement to whoever waits there)
    let (_, kopf) = b.vor(nach, 1.3)?;
    b.gehe(ort, 1.25)?;
    let geld = b.s.geld();
    b.benutze(kopf, "Den Korb übergeben")?;
    b.rede("")?;
    b.warte(3);
    let (g, da) = (b.s.geld(), b.s.story.state.flags.contains("fahrt.erlenried"));
    b.c.check(g == geld + lohn && da, || format!("in Erlenried {g} statt {}, die Marke {da}", geld + lohn));
    b.c.note(&format!("vom Stadtrand nach Erlenried in {} s", (t1 - t0) / 60));
    Ok(())
}

/// somebody waits, is driven, pays
fn mitfahrt(c: &mut Ctx, w: &crate::welt::Welt) -> Result<(), String> {
    let mut b = bot(c, w)?;
    b.einsteigen()?;
    let runden = if b.c.quick { 1 } else { 3 };
    fahrgaeste(&mut b, runden)?;
    Ok(())
}

/// so many rides one after the other, the player sits in the car; what they paid
pub(crate) fn fahrgaeste(b: &mut Bot<'_>, runden: i64) -> Result<i64, String> {
    let mut fahrten = 0;
    let geld = b.s.geld();
    let mut summe = 0;
    let (anfang, vorher) = (b.s.takt, zaehler(&b.s, "taxi.zahl"));
    let mut ziel = 0usize;
    while fahrten < runden {
        // about the town until somebody waves
        if b.s.takt - anfang > 40 * 3600 {
            return Err(format!("in 40 Minuten nur {fahrten} Fahrten"));
        }
        let wer = b.fahrten()?.taxi.fahrt;
        let Some(f) = wer else {
            let h = b.fahrten()?.daten.halte.clone();
            ziel = (ziel + 7) % h.len();
            b.fahre(h[ziel].ort, 0.0)?;
            continue;
        };
        let h = b.fahrten()?.daten.halte.clone();
        let von = h[f.von as usize].ort;
        b.fahre(von, 0.0)?;
        // (they do not wait for ever where nobody comes by)
        if b.fahrten()?.taxi.fahrt.map(|x| x.seit) != Some(f.seit) && b.fahrten()?.taxi.fahrt.is_none_or(|x| x.von != f.von) {
            continue;
        }
        let mut t = 0;
        while !b.fahrten()?.taxi.fahrt.is_some_and(|f| f.phase == Phase::Sitzt) {
            b.tick(&Eingabe { bremse: true, ..Eingabe::default() });
            t += 1;
            if t > 30 * 60 {
                let l = b.s.auto_lage();
                return Err(format!("steigt nicht ein: {:?}, der Wagen bei ({:.1}, {:.1})", b.fahrten()?.taxi.fahrt, l.pos.x, l.pos.z));
            }
        }
        let f = b.fahrten()?.taxi.fahrt.ok_or("weg")?;
        let nach = &h[f.nach as usize];
        let gesagt = b.fahrten()?.taxi.sagt.clone().map(|s| s.text);
        // (one who got in while the car still stood behind somebody has said it a while ago)
        b.c.check(gesagt.as_deref() == Some(&nach.wunsch) || b.s.takt > f.seit + 6 * 60, || format!("sagt {gesagt:?}"));
        if fahrten == 0 {
            b.speicherprobe("mit einem Fahrgast")?;
        }
        let t0 = b.s.takt;
        b.fahre(nach.ort, 0.0)?;
        let kasse = b.s.geld();
        let mut t = 0;
        while b.fahrten()?.taxi.fahrt.is_some_and(|f| f.phase == Phase::Sitzt || matches!(f.phase, Phase::Aussteigt(_))) {
            b.tick(&Eingabe { bremse: true, ..Eingabe::default() });
            t += 1;
            if t > 30 * 60 {
                return Err(format!("steigt nicht aus: {:?}", b.fahrten()?.taxi.fahrt));
            }
        }
        b.warte(3);
        let f = b.fahrten()?.taxi.fahrt.ok_or("beim Zahlen weg")?;
        let (tip, _) = taxi::trinkgeld(f.unruhe);
        let g = b.s.geld() - kasse;
        summe += g;
        b.c.check(g == f.lohn + tip && (150..=500).contains(&g), || format!("zahlt {g} statt {} + {tip}", f.lohn));
        fahrten += 1;
        let (t1, z) = (b.s.takt, zaehler(&b.s, "taxi.zahl"));
        b.c.check(z == vorher + fahrten, || format!("{z} Fahrten gezählt statt {}", vorher + fahrten));
        b.c.note(&format!("Fahrt {fahrten}: {} -> {} in {} s, {g} Pfennig, Unruhe {:.2}", h[f.von as usize].schild, nach.schild, (t1 - t0) / 60, f.unruhe));
        // they walk to the door and are gone
        let mut t = 0;
        while b.fahrten()?.taxi.fahrt.is_some() {
            b.warte(1);
            t += 1;
            if t > 60 * 60 {
                return Err(String::from("der Fahrgast geht nicht"));
            }
        }
        if t > 30 * 60 {
            b.c.note(&format!("bis zur Tür {} s", t / 60));
        }
    }
    let g = b.s.geld();
    b.c.check(g == geld + summe, || format!("{g} statt {} Pfennig", geld + summe));
    Ok(summe)
}

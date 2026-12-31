// t_arme -- (2026-12-29) game2 --test arme: the player's own hands on his weapons in first person (bild_arme.rs)
//
//   daten     armhaltung.jfs is there for all 58 weapons: the palms where the weapons' files want them, a place for the hand at each part a reload
//             moves, the fingers' bends in their range; broken copies are found
//   haende    every weapon at the hip, aimed, half drawn, in a reload at every fiftieth of its time, while he runs, turns and fires: both hands
//             within a millimetre of their places, on the part they carry while it moves, the wrists not bent too far, no jump between two
//             ticks, the shoulders out of the picture
//   netz      (where the soldier is baked) the same with his real sleeves and gloves, in all six uniforms: nothing before the sight's line at the
//             eye, no end of an arm in the picture at 4:3, 16:9 and 21:9, nothing at the lens; the field glasses on their way up
//   (2026-12-30) and nothing in a sight's opening: what the weapon leaves free about the sight's line and closes in all round, as the eye sees it
//             (the tube or the window of a red dot sight, a ring), stays free as a whole, at every sight that does not magnify

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::handwaffen::Handwaffe;
use game2_core::soldat::{Haltungen, SoldatDaten, WAFFEN};
use game2_core::spiel::{Eingabe, Spiel, DT};
use physics::math::{sin, sqrt};
use physics::{Iso, Quat, Vec3};

use crate::bild_arme::{glas_weg, schneiden, Armdaten, Armwerk, Stueck, ARMHALTUNG_JFS};
use crate::bild_handwaffe::{gruppen, Stand};
use crate::Ctx;

/// the widest picture (21:9 screens are 64:27)
const BREIT: f64 = 64.0 / 27.0;
/// nothing of the arms this near to the sight's line (m), from the eye on
const FREI: f64 = 0.010;
/// the picture an eye at a sight has, in cells about the sight's line: a cell's width (the tangent of its angle, about a pixel at 1280x720), how many
/// there are to each side of the line (17 degrees), how many to a row
const ZELLE: f64 = 0.0015;
const ZELLEN: usize = 200;
const REIHE: usize = 2 * ZELLEN + 1;
/// the uniforms (soldat.jfs nation=)
const NATIONEN: [&str; 6] = ["de", "us", "gb", "fr", "ua", "ru"];

pub fn run(c: &mut Ctx) {
    if let Err(e) = alle(c) {
        c.check(false, || e);
    }
}

fn alle(c: &mut Ctx) -> Result<(), String> {
    let waffen = Handwaffe::alle()?;
    daten(c, &waffen)?;
    let mut s = crate::t_arme_bilder::spiel()?;
    let sk = crate::t_soldat::skelett();
    let h = Haltungen::neu(&SoldatDaten::eingebaut()?, &sk)?;
    let mut w = Armwerk::neu(&sk, &h, &waffen)?;
    haende(c, &mut w, &waffen, &mut s)?;
    netz(c, &waffen, &mut s)
}

fn daten(c: &mut Ctx, waffen: &[Handwaffe]) -> Result<(), String> {
    let d = Armdaten::eingebaut(waffen)?;
    c.check(d.waffen.len() == WAFFEN.len() && d.achsen.iter().all(|a| (a.length() - 1.0).abs() < 1e-3), || String::from("armhaltung.jfs: nicht alle Waffen oder Achsen"));
    let mut weit = 0.0f64;
    for (g, name) in d.waffen.iter().zip(WAFFEN) {
        let Some(w) = waffen.iter().find(|w| w.datei == name) else { continue };
        let teil = |n: &str| w.gelenk(n).is_some();
        // (a place for the hand at each part it has to move)
        let soll = [("magazin", teil("magazin")), ("deckel", teil("deckel")), ("hebel", teil("ladehebel")), ("rohr", teil("rohr")), ("klappe", w.je_patrone > 0.0)];
        for (n, da) in soll {
            c.check(!da || g.stelle(n).is_some(), || format!("{name}: armhaltung.jfs hat keine Stelle {n}"));
        }
        c.check(!(w.magazin == 1 && !teil("rohr")) || g.stelle("kammer").is_some(), || format!("{name}: armhaltung.jfs hat keine Stelle kammer"));
        // (the left palm: 5.5 cm along the hand, 2.2 cm towards the palm, tools/soldat_posen.py)
        if let Some(h) = g.stelle("halt") {
            let an = h.an.and_then(|j| gruppen(w, &[]).get(j).map(|f| f.0)).unwrap_or(Iso::IDENTITY);
            let ab = (an.mul(&h.lage).transform_point(crate::bild_arme::HANDFLAECHE_L) - w.hand_l).length();
            weit = weit.max(ab);
            c.check(ab < 0.05, || format!("{name}: die linke Handfläche {:.0} mm von HAND_L", ab * 1000.0));
        }
        for s in &g.stellen {
            c.check(s.krumm.iter().all(|x| (-0.6..1.75).contains(x)), || format!("{name}.{}: ein Finger zu weit gebeugt", s.name));
        }
    }
    c.note(&format!("{} Waffen, {} Stellen, die linke Handfläche höchstens {:.0} mm von HAND_L", d.waffen.len(), d.waffen.iter().map(|g| g.stellen.len()).sum::<usize>(), weit * 1000.0));
    for (was, alt, neu) in [("ohne die Waffe G95", "  g95: {rechts", "  g95x: {rechts"), ("mit einem Gelenk, das es nicht gibt", "an: \"magazin\"", "an: \"magazine\""), ("mit einer dritten Hand", "hand: \"r\"", "hand: \"m\""), ("ohne halt", "      halt: {", "      hallt: {")] {
        c.check(ARMHALTUNG_JFS.contains(alt) && Armdaten::lesen(&ARMHALTUNG_JFS.replacen(alt, neu, 1), waffen).is_err(), || format!("armhaltung.jfs {was}: nicht bemerkt"));
    }
    Ok(())
}

/// what a weapon goes through, tick by tick: drawn, at the hip, running, turning, aimed, three shots, down again, a reload from empty (and one with a round
/// still in), put away
fn film(s: &mut Spiel, name: &str) -> Result<Vec<(&'static str, Stand)>, String> {
    s.bewaffnen(name, "")?;
    let ruhig = Eingabe::default();
    let mut out: Vec<(&'static str, Stand)> = Vec::new();
    let mut takt = 0.0;
    let mut dazu = |s: &mut Spiel, wort: &'static str, n: u32, e: &Eingabe, tempo: f64, dreh: f64| {
        for k in 0..n {
            if let Some(sch) = s.schuetze.as_mut() {
                sch.tick(&if k == 0 { *e } else { Eingabe { waffe: None, zuruecksetzen: false, nachladen: false, ..*e } }, true, None);
            }
            takt += 1.0;
            out.push((wort, Stand { ich: true, tempo, dreh: [dreh, 0.5 * dreh], takt, ..Stand::von(s) }));
        }
    };
    dazu(s, "ziehen", 90, &Eingabe { waffe: Some(0), ..ruhig }, 0.0, 0.0);
    dazu(s, "laufen", 90, &ruhig, 4.5, 0.0);
    dazu(s, "drehen", 20, &ruhig, 0.0, 6.0);
    dazu(s, "drehen", 20, &ruhig, 0.0, -6.0);
    dazu(s, "zielen", 60, &Eingabe { mg: true, ..ruhig }, 0.0, 0.0);
    for _ in 0..3 {
        dazu(s, "feuern", 8, &Eingabe { mg: true, feuer: true, halten: true, ..ruhig }, 0.0, 0.0);
        dazu(s, "feuern", 12, &Eingabe { mg: true, ..ruhig }, 0.0, 0.0);
    }
    dazu(s, "absetzen", 60, &ruhig, 0.0, 0.0);
    for leer in [true, false] {
        if let Some(f) = s.schuetze.as_mut().and_then(|x| x.faecher[0].as_mut()) {
            (f.magazin, f.lauf) = if leer { (0, false) } else { (f.magazin / 2, f.lauf) };
        }
        dazu(s, "nachladen", 1, &Eingabe { nachladen: true, zuruecksetzen: true, ..ruhig }, 0.0, 0.0);
        while s.schuetze.as_ref().is_some_and(|x| x.laden.is_some()) {
            dazu(s, "nachladen", 1, &ruhig, 0.0, 0.0);
        }
        dazu(s, "nachladen", 10, &ruhig, 0.0, 0.0);
    }
    dazu(s, "wegstecken", 80, &Eingabe { waffe: Some(2), ..ruhig }, 0.0, 0.0);
    Ok(out)
}

/// a point of the eye's frame (x left, y up, z ahead) is in the picture, `rand` (m) round it too
fn im_bild(p: Vec3, breit: f64, rand: f64) -> bool {
    let t = sin(0.5 * crate::szene::FELD) / physics::math::cos(0.5 * crate::szene::FELD);
    p.z + rand > 0.01 && p.y.abs() < t * p.z + rand * sqrt(1.0 + t * t) && p.x.abs() < t * breit * p.z + rand * sqrt(1.0 + t * t * breit * breit)
}

fn haende(c: &mut Ctx, w: &mut Armwerk, waffen: &[Handwaffe], s: &mut Spiel) -> Result<(), String> {
    let (mut ab, mut handgelenk, mut sprung, mut bilder) = (0.0f64, (0.0f64, String::new()), (0.0f64, String::new()), 0u32);
    for (k, waffe) in waffen.iter().enumerate() {
        let name = waffe.datei;
        let Some(g) = w.griffe(k).cloned() else { return Err(format!("{name}: keine Griffe")) };
        let (Some(halt), Some(griff)) = (g.stelle("halt"), g.stelle("griff")) else { return Err(format!("{name}: weder halt noch griff")) };
        let mut vorher: Option<([Iso; 2], bool)> = None;
        for (wort, st) in film(s, name)? {
            if st.waffe != Some(k) {
                vorher = None;
                continue;
            }
            bilder += 1;
            let lage = w.lage(k, waffe, &st);
            let Some(figur) = w.an_waffe(k, waffe, &st, &lage) else { return Err(format!("{name}: keine Pose")) };
            let haende = w.haende().map(|h| lage.inv_mul(&figur.mul(&h)));
            let frames = gruppen(waffe, &st.gelenke);
            let an = |s: &crate::bild_arme::Stelle| s.an.map_or(Iso::IDENTITY, |j| frames[j].0).mul(&s.lage);
            // ---- at their places: the right one at the grip, the left one where it holds, or on the part it carries
            let mut soll = Vec::new();
            match st.laden {
                None => soll.extend([(0, an(griff)), (1, an(halt))]),
                Some(p) => {
                    if !(0.55..0.98).contains(&p) {
                        soll.push((0, an(griff)));
                    }
                    let mit = |n: &str| g.stelle(n).filter(|m| m.links && st.gelenke[m.an.unwrap_or(0)] < if n == "rohr" { 0.14 } else { 0.2 });
                    match () {
                        _ if waffe.gelenk("deckel").is_some() => soll.extend(g.stelle("deckel").filter(|_| (0.795..0.815).contains(&p)).map(|m| (1, an(m)))),
                        _ if (0.09..0.30).contains(&p) || (0.46..0.67).contains(&p) => soll.extend(mit("magazin").map(|m| (1, an(m)))),
                        _ => {}
                    }
                    if (0.10..0.32).contains(&p) || (0.60..0.85).contains(&p) {
                        soll.extend(mit("rohr").map(|m| (1, an(m))));
                    }
                }
            }
            for (n, z) in soll {
                let d = (haende[n].pos - z.pos).length();
                ab = ab.max(d);
                c.check(d < 0.001, || format!("{name} {wort} {:?}: die {} Hand {:.0} mm neben ihrem Platz", st.laden, ["rechte", "linke"][n], d * 1000.0));
            }
            // ---- the wrists, no jump
            for (n, b) in w.beugung().into_iter().enumerate() {
                if b > handgelenk.0 {
                    handgelenk = (b, format!("{name} {wort} {:.2} {}", st.laden.unwrap_or(-1.0), ["rechts", "links"][n]));
                }
            }
            if let Some((v, true)) = vorher.filter(|_| st.laden.is_some()) {
                for n in 0..2 {
                    let d = (haende[n].pos - v[n].pos).length() / DT;
                    if d > sprung.0 {
                        sprung = (d, format!("{name} {:.3} {}", st.laden.unwrap_or(0.0), ["rechts", "links"][n]));
                    }
                }
            }
            vorher = Some((haende, st.laden.is_some()));
            // ---- the shoulders beside the picture (their sleeves: netz)
            for q in w.schultern().map(|q| figur.transform_point(q)) {
                c.check(!im_bild(q, BREIT, 0.0), || format!("{name} {wort} {:?}: eine Schulter ist im Bild ({:.2} {:.2} {:.2})", st.laden, q.x, q.y, q.z));
            }
        }
    }
    c.check(handgelenk.0 < 100.0, || format!("ein Handgelenk {:.0} Grad gebeugt: {}", handgelenk.0, handgelenk.1));
    c.check(sprung.0 < 6.0, || format!("eine Hand mit {:.1} m/s: {}", sprung.0, sprung.1));
    c.note(&format!("{bilder} Bilder: die Hände höchstens {:.2} mm neben ihrem Platz, das Handgelenk höchstens {:.0} Grad gebeugt ({}), höchstens {:.1} m/s ({})", ab * 1000.0, handgelenk.0, handgelenk.1, sprung.0, sprung.1));
    Ok(())
}

/// the arms' corners in the figure's frame, and which of them lie on a cut (the edge at the shoulder)
struct Haut {
    stuecke: Vec<Stueck>,
    schnitt: Vec<Vec<bool>>,
    knochen: Vec<usize>,
    ib: Vec<[f64; 16]>,
}

impl Haut {
    fn laden(ordner: &str) -> Result<(Haut, anim::Rig), String> {
        let mut doc = crate::welt::glb_wenn_da(ordner)?.ok_or_else(|| format!("{ordner}: kein Modell"))?;
        crate::mannschaft::verbinden(&mut doc);
        let rig = anim::Rig::from_skin(&doc, 0).map_err(|e| format!("{ordner}: {e:?}"))?;
        let stuecke = schneiden(&doc);
        // (the shoulder's edge: what hangs on the upper arm by the half and more, and lies on an open edge near its head)
        let oben: Vec<bool> = doc.skins[0].joints.iter().map(|&n| doc.nodes[n].name.starts_with("upperarm")).collect();
        let schnitt = stuecke
            .iter()
            .map(|s| {
                // (corners at the same place count as one: a seam of the texture is no edge)
                let ort = |i: u32| s.positionen[i as usize].map(f32::to_bits);
                let mut kanten: Vec<([[u32; 3]; 2], bool)> = Vec::new();
                for t in s.indizes.chunks_exact(3) {
                    for k in 0..3 {
                        let (a, b) = (ort(t[k]), ort(t[(k + 1) % 3]));
                        kanten.push(if a < b { ([a, b], true) } else { ([b, a], false) });
                    }
                }
                kanten.sort_unstable();
                let mut rand: Vec<[u32; 3]> = Vec::new();
                for g in kanten.chunk_by(|a, b| a.0 == b.0) {
                    if g.len() == 1 {
                        rand.extend(g[0].0);
                    }
                }
                rand.sort_unstable();
                (0..s.positionen.len())
                    .map(|i| rand.binary_search(&ort(i as u32)).is_ok() && (0..4).any(|k| s.gewichte[i][k] > 0.3 && oben.get(s.gelenke[i][k] as usize) == Some(&true)) && s.positionen[i][1] > 1.30)
                    .collect()
            })
            .collect();
        Ok((Haut { stuecke, schnitt, knochen: game_render3d::skin_bones(&rig, &doc.skins[0]), ib: doc.skins[0].inverse_bind.clone() }, rig))
    }

    /// every corner in the eye's frame, with whether it lies on the cut
    fn stellen(&self, w: &Armwerk, figur: &Iso, mut f: impl FnMut(Vec3, bool)) {
        let mut p = alloc::vec![[0.0f32; 12]; self.ib.len()];
        game_render3d::joint_palette(&w.model, &self.knochen, &self.ib, &mut p);
        for (s, schnitt) in self.stuecke.iter().zip(&self.schnitt) {
            for (i, q) in s.positionen.iter().enumerate() {
                let mut o = [0.0f64; 3];
                for k in 0..4 {
                    let (g, m) = (s.gewichte[i][k] as f64, &p[s.gelenke[i][k] as usize]);
                    if g > 0.0 {
                        for (a, x) in o.iter_mut().enumerate() {
                            *x += g * (m[4 * a] as f64 * q[0] as f64 + m[4 * a + 1] as f64 * q[1] as f64 + m[4 * a + 2] as f64 * q[2] as f64 + m[4 * a + 3] as f64);
                        }
                    }
                }
                f(figur.transform_point(Vec3::new(o[0], o[1], o[2])), schnitt[i]);
            }
        }
    }
}

/// each cell whose middle a triangle covers, seen from the origin along +z
fn rastern(t: [Vec3; 3], mut f: impl FnMut(usize)) {
    // (what is behind the eye or at it is cut off)
    const NAH: f64 = 0.02;
    let bild = |p: Vec3| [p.x / p.z / ZELLE + ZELLEN as f64, p.y / p.z / ZELLE + ZELLEN as f64];
    let (mut ecken, mut n) = ([[0.0f64; 2]; 4], 0);
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        if a.z >= NAH {
            ecken[n] = bild(a);
            n += 1;
        }
        if (a.z >= NAH) != (b.z >= NAH) {
            ecken[n] = bild(a.lerp(b, (NAH - a.z) / (b.z - a.z)));
            n += 1;
        }
    }
    for k in 2..n {
        let d = [ecken[0], ecken[k - 1], ecken[k]];
        let quer = |a: [f64; 2], b: [f64; 2], x: f64, y: f64| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
        let flaeche = quer(d[0], d[1], d[2][0], d[2][1]);
        if flaeche.abs() < 1e-9 {
            continue;
        }
        // (the first cell at or after the least corner, the one after the last)
        let von = |a: usize| {
            let x = physics::math::clamp(d.iter().map(|e| e[a]).fold(f64::INFINITY, f64::min), 0.0, REIHE as f64);
            x as usize + usize::from((x as usize as f64) < x)
        };
        let bis = |a: usize| {
            let x = d.iter().map(|e| e[a]).fold(f64::NEG_INFINITY, f64::max);
            if x < 0.0 { 0 } else { (x as usize + 1).min(REIHE) }
        };
        for y in von(1)..bis(1) {
            for x in von(0)..bis(0) {
                if (0..3).all(|i| quer(d[i], d[(i + 1) % 3], x as f64, y as f64) * flaeche >= 0.0) {
                    f(y * REIHE + x);
                }
            }
        }
    }
}

/// a sight's opening as the eye sees it: the cells the weapon leaves free next to the sight's line and closes in all round
struct Oeffnung {
    /// the weapon's frame in the sight's: the eye at the origin, the line along +z
    sicht: Iso,
    offen: Vec<bool>,
    zahl: usize,
}

impl Oeffnung {
    /// None: open (a notch), what is free reaches the picture's edge
    fn neu(auge: Vec3, ziel: Vec3, netz: &[[Vec3; 3]]) -> Option<Oeffnung> {
        let rot = Quat::from_rotation_arc((ziel - auge).normalize_or_zero(), Vec3::Z);
        let sicht = Iso::new(-rot.rotate(auge), rot);
        let mut voll = alloc::vec![false; REIHE * REIHE];
        for t in netz {
            rastern(t.map(|p| sicht.transform_point(p)), |k| voll[k] = true);
        }
        // (the front sight's tip may stand on the line: from the free cell nearest to it)
        let ab = |k: usize| (k % REIHE).abs_diff(ZELLEN).pow(2) + (k / REIHE).abs_diff(ZELLEN).pow(2);
        let anfang = (0..voll.len()).filter(|&k| !voll[k] && ab(k) <= 100).min_by_key(|&k| ab(k))?;
        let (mut offen, mut rand) = (alloc::vec![false; voll.len()], alloc::vec![anfang]);
        offen[anfang] = true;
        let mut zahl = 0;
        while let Some(k) = rand.pop() {
            zahl += 1;
            if [k % REIHE, k / REIHE].iter().any(|&x| x == 0 || x == REIHE - 1) {
                return None;
            }
            for m in [k - 1, k + 1, k - REIHE, k + REIHE] {
                if !voll[m] && !offen[m] {
                    offen[m] = true;
                    rand.push(m);
                }
            }
        }
        Some(Oeffnung { sicht, offen, zahl })
    }

    /// how many of its cells the arms cover, their corners given in the weapon's frame
    fn verdeckt(&self, haut: &Haut, ecken: &[Vec3], hoch: f64) -> usize {
        let p: Vec<Vec3> = ecken.iter().map(|p| self.sicht.transform_point(*p) + Vec3::new(0.0, hoch, 0.0)).collect();
        let (mut n, mut ab) = (0, 0);
        for s in &haut.stuecke {
            for t in s.indizes.chunks_exact(3) {
                rastern([p[ab + t[0] as usize], p[ab + t[1] as usize], p[ab + t[2] as usize]], |k| n += usize::from(self.offen[k]));
            }
            ab += s.positionen.len();
        }
        n
    }
}

/// a baked weapon's triangles in its frame, its parts where the joints' `werte` have them; without the panes, which are not drawn before the eye
fn waffennetz(welt: &str, w: &Handwaffe, werte: &[f64]) -> Result<Option<Vec<[Vec3; 3]>>, String> {
    let ordner = format!("{welt}/munster_waffe_{}", w.datei);
    let Some(f) = crate::fuhrpark::Lader::neu(alloc::vec![(ordner, Some(crate::bild_handwaffe::gruppierung(w)))]).naechstes()? else { return Ok(None) };
    let frames = gruppen(w, werte);
    let mut out = Vec::new();
    for (name, stoff, netz) in f.netze() {
        let (frame, da) = w.gelenke.iter().position(|g| g.name == name).map_or((Iso::IDENTITY, true), |k| frames[k]);
        if da && f.doc.materials.get(stoff).is_none_or(|m| m.alpha_mode != gltf::AlphaMode::Blend) {
            out.extend(netz.iter().map(|t| t.map(|p| frame.transform_point(Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)))));
        }
    }
    Ok(Some(out))
}

/// per weapon the openings of its sights that do not magnify (a magnifying one's picture covers all): the sight's number, the opening
fn oeffnungen(c: &mut Ctx, welt: &str, waffen: &[Handwaffe], filme: &[Vec<(&'static str, Stand)>]) -> Result<Vec<Vec<(usize, Oeffnung)>>, String> {
    let mut out = Vec::new();
    let (mut zu, mut offen, mut kleinste) = (0, Vec::new(), (usize::MAX, String::new()));
    for (w, film) in waffen.iter().zip(filme) {
        let mut je = Vec::new();
        // (the parts as they are at the eye: the HK69A1's leaf is up)
        let am_auge = film.iter().rfind(|x| x.0 == "zielen" && x.1.zielen >= 1.0).ok_or_else(|| format!("{}: nie am Auge", w.datei))?;
        if let Some(netz) = waffennetz(welt, w, &am_auge.1.gelenke)? {
            for (k, v) in w.visiere.iter().enumerate().filter(|(_, v)| v.vergroesserung <= 1.0) {
                let o = Oeffnung::neu(v.auge, v.ziel, &netz);
                // (a red dot sight has a tube or a window: not to find it would check nothing)
                c.check(v.name != "Rotpunkt" || o.as_ref().is_some_and(|o| o.zahl > 1000), || format!("{}: die Öffnung des Rotpunktvisiers ist nicht zu finden ({:?} Zellen)", w.datei, o.as_ref().map(|o| o.zahl)));
                match o {
                    Some(o) => {
                        zu += 1;
                        if o.zahl < kleinste.0 {
                            kleinste = (o.zahl, String::from(w.datei));
                        }
                        je.push((k, o));
                    }
                    None => offen.push(w.datei),
                }
            }
        } else {
            c.note(&format!("{}: nicht gebacken, die Öffnung seines Visiers ist nicht geprüft", w.datei));
        }
        out.push(je);
    }
    c.note(&format!("{zu} Visiere mit einer Öffnung (die kleinste {} Zellen: {}), offen: {}", kleinste.0, kleinste.1, offen.join(" ")));
    Ok(out)
}

fn netz(c: &mut Ctx, waffen: &[Handwaffe], s: &mut Spiel) -> Result<(), String> {
    let Some(welt) = crate::welt::munster() else {
        c.note("keine gebackene Welt: die Ärmel und Handschuhe selbst sind nicht geprüft");
        return Ok(());
    };
    let h = SoldatDaten::eingebaut()?;
    // (per weapon the film's pictures that differ: every sixth, all of the aim's last)
    let mut filme: Vec<Vec<(&'static str, Stand)>> = Vec::new();
    for (k, w) in waffen.iter().enumerate() {
        let f: Vec<(&'static str, Stand)> = film(s, w.datei)?.into_iter().enumerate().filter(|(i, x)| x.1.waffe == Some(k) && (i % 6 == 0 || x.0 == "feuern")).map(|x| x.1).collect();
        filme.push(f);
    }
    let visiere = oeffnungen(c, &welt, waffen, &filme)?;
    let mut probe = false;
    let (mut frei, mut linse, mut ecken) = ((f64::INFINITY, String::new()), (f64::INFINITY, String::new()), 0usize);
    let mut geprueft = 0u64;
    for (n, nation) in NATIONEN.iter().enumerate() {
        let ordner = format!("{welt}/munster_soldat_{nation}_schuetze");
        if plat::file_exists(&format!("{ordner}/model.glb")) != 1 {
            c.note(&format!("{nation}: nicht gebacken"));
            continue;
        }
        let (haut, rig) = Haut::laden(&ordner)?;
        ecken = ecken.max(haut.stuecke.iter().map(|s| s.positionen.len()).sum());
        c.check(haut.schnitt.iter().flatten().filter(|x| **x).count() > 12, || format!("{nation}: der Schnitt an der Schulter ist nicht zu finden"));
        let halt = Haltungen::neu(&h, &rig.skeleton)?;
        let mut w = Armwerk::neu(&rig.skeleton, &halt, waffen)?;
        for (k, waffe) in waffen.iter().enumerate() {
            // (the first uniform the whole film, the others at the hip and at the eye)
            let mut enden: Vec<String> = Vec::new();
            let mut verdeckt = (0usize, String::new());
            let mut punkte: Vec<Vec3> = Vec::new();
            for (_, (wort, st)) in filme[k].iter().enumerate().filter(|(i, x)| n == 0 || x.0 == "zielen" || x.0 == "feuern" || i % 8 == 0) {
                let lage = w.lage(k, waffe, st);
                let Some(figur) = w.an_waffe(k, waffe, st, &lage) else { continue };
                let v = &waffe.visiere[st.visier.min(waffe.visiere.len() - 1)];
                let auge = st.zielen >= 1.0;
                // (the sight's line, from the rear sight on; a magnifying sight's picture covers all)
                let (a, d) = (lage.transform_point(v.auge), lage.rot.rotate(v.ziel - v.auge).normalize_or_zero());
                let mut im = 0;
                punkte.clear();
                haut.stellen(&w, &figur, |p, schnitt| {
                    geprueft += 1;
                    if auge && !visiere[k].is_empty() {
                        punkte.push(lage.inverse_transform_point(p));
                    }
                    im += u32::from(schnitt && im_bild(p, BREIT, 0.0));
                    if auge && v.vergroesserung <= 1.0 {
                        let q = p - a;
                        let quer = (q - d * q.dot(d)).length();
                        if q.dot(d) > 0.0 && quer < frei.0 {
                            frei = (quer, format!("{} {nation} {wort}", waffe.datei));
                        }
                    }
                    if im_bild(p, BREIT, 0.0) && p.length() < linse.0 {
                        linse = (p.length(), format!("{} {nation} {wort} {:.2}", waffe.datei, st.laden.unwrap_or(-1.0)));
                    }
                });
                // (the hands lie on the weapon the same whichever sight he looks through)
                for (nr, o) in visiere[k].iter().filter(|_| auge) {
                    let z = o.verdeckt(&haut, &punkte, 0.0);
                    if z > verdeckt.0 {
                        verdeckt = (z, format!("{wort}, {} ({} Zellen)", waffe.visiere[*nr].name, o.zahl));
                    }
                    // (a hand that does reach into a tube is seen)
                    if waffe.datei == "m4a1" && !probe {
                        probe = true;
                        c.check(o.verdeckt(&haut, &punkte, 0.04) > 200, || String::from("m4a1: vier Zentimeter höher läge die Hand im Rohr, das wird nicht bemerkt"));
                    }
                }
                if im > 0 {
                    enden.push(format!("{wort} {:.2}: {im}", st.laden.unwrap_or(-1.0)));
                }
            }
            c.check(verdeckt.0 == 0, || format!("{} {nation}: Hand oder Ärmel verdeckt {} Zellen der Visieröffnung: {}", waffe.datei, verdeckt.0, verdeckt.1));
            c.check(enden.is_empty(), || format!("{} {nation}: das Ende eines Ärmels ist im Bild (Ecken: {})", waffe.datei, enden.join(", ")));
        }
        // ---- the glasses on their way up
        for i in 1..=30 {
            let glas = crate::bild_fernglas::Stand { da: true, auf: i as f64 / 31.0 * game2_core::fernglas::AM_AUGE, mal: 1.0, zu_fuss: true, tempo: 1.4, takt: 7.0 * i as f64, ..Default::default() };
            let Some(figur) = w.am_glas(glas_weg(glas.auf), &crate::bild_fernglas::im_auge(&glas)) else { return Err(String::from("das Fernglas: keine Pose")) };
            let mut im = 0;
            haut.stellen(&w, &figur, |p, schnitt| im += u32::from(schnitt && im_bild(p, BREIT, 0.0)));
            c.check(im == 0, || format!("Fernglas {nation} {:.2}: das Ende eines Ärmels ist im Bild ({im} Ecken)", glas.auf));
        }
    }
    c.check(frei.0 > FREI, || format!("{:.0} mm neben der Visierlinie liegt eine Hand: {}", frei.0 * 1000.0, frei.1));
    c.check(linse.0 > 0.05, || format!("{:.0} mm vor dem Auge liegt ein Arm: {}", linse.0 * 1000.0, linse.1));
    c.note(&format!("{} Ecken je Uniform, {:.1} Mio. geprüft: bis zur Visierlinie {:.0} mm frei ({}), vor dem Auge {:.0} mm ({})", ecken, geprueft as f64 / 1e6, frei.0 * 1000.0, frei.1, linse.0 * 1000.0, linse.1));
    Ok(())
}

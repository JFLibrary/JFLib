// bild_land/haeuser/truemmer -- a building that was hit, from near by: its own front cut where it broke (schnitt.rs), and all one sees there.
//
//   haus        its meshes into a Bauplatz: the front that is left, bricks under the plaster that fell, broken edges with their layers, bare rafters and laths,
//               joists and slabs that stick out or hang, windows without panes, soot; its rooms where one looks in (innen.rs)
//   Lage        what the picture has to know beyond the tiles
//
// All of it from the tiles and the building's number: the same each time.

use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::{self, Werk};
use game2_core::zerstoerung::{HausNr, Klasse, Schaden};
use landstrich::aufbau::{Bauart, Fuell, Rolle};
use landstrich::typen::Fassade;

use super::bruch::{self, Lage as _, Schicht};
use super::durchgang;
use super::farben::{self, raum as f, Fach};
use super::form::{einheit, kreuz, mal, plus, punkt, wuerfel, wurzel, Bauplatz, Muster, Rahmen, V};
use super::feuer;
use super::halt;
use super::innen::{self, Raumbild};
use super::schnitt::{self, schnittmenge, Blaetter, Blatt, Ebene, Feld, Hoehle, Riss, P2, SCHALE, WEG};
use super::stoffe::{self, BALKEN, BETON, BRETT, GLATT, PUTZ, SPUREN, ZIEGEL};
pub use super::schutt::{brocken, scholle};
use super::schutt::Haufen;
use super::{tueren, Stufe};
use crate::bild_land::{Stoff, Welt};

/// what the picture has to know of a building beyond its tiles
#[derive(Clone, Copy, Debug, Default)]
pub struct Lage {
    /// it burnt or burns: down to this height over its floor (m)
    pub brand: bool,
    pub bis: f32,
    /// its walls (feuer::russig)
    pub wand: Option<bool>,
    /// its rooms are seen
    pub innen: bool,
    /// edges brick by brick, splinters
    pub fein: bool,
    /// somebody goes in and out: its doors' leaves by themselves
    pub betreten: bool,
    /// (checks) its rooms without what stands in them
    pub leer: bool,
}

impl Lage {
    /// of a building with this damage.  `fein`: near enough for its rooms, for single bricks
    pub fn von(land: Land, nr: HausNr, s: &Schaden, fein: bool) -> Lage {
        let b = &land.0.orte[nr.0 as usize].bestand;
        let hoch = b.teile(&b.haeuser[nr.1 as usize]).iter().map(|t| t.first()).fold(0.0f32, f32::max);
        Lage { brand: feuer::verkohlt(s), wand: feuer::russig(nr, s), bis: feuer::front(s, hoch), innen: fein, fein, betreten: false, leer: false }
    }
}

/// where the zero of a building's frame (its place's middle, its floor) lies in a Bauplatz
pub fn null(w: &Welt, um: [f64; 2], o: usize, nr: usize) -> V {
    let ort = &w.l.orte[o];
    [(ort.x as f64 - um[0]) as f32, w.ortsbild[o].null[nr][0], (ort.z as f64 - um[1]) as f32]
}

/// scaffolds stand as long as no tile of the building broke, like their bodies (land_boden/hohl.rs)
fn faellt(werk: &Werk) -> Option<Vec<super::form::Geruest>> {
    werk.stand.iter().zip(&werk.a.fuell).any(|(s, f)| *f == Fuell::Stoff && *s >= WEG).then(Vec::new)
}

struct Bau<'a, 'b> {
    bp: &'b mut Bauplatz,
    bl: &'a Blaetter<'a>,
    r: Raumbild<'a>,
    lage: Lage,
    fassade: Vec<Fassade>,
    dachfarbe: Vec<(Stoff, Fach)>,
    salz: u32,
    innenraum: &'a durchgang::Innenraum,
}

/// near by.  If somebody goes in and out (Lage::betreten) its doors' leaves, where its lamps burn in the evening
pub fn haus(w: &Welt, bp: &mut Bauplatz, werk: &Werk, lage: Lage) -> (Vec<tueren::Fluegel>, Vec<V>) {
    let (o, nr) = (werk.nr.0 as usize, werk.nr.1 as usize);
    let (seit, um) = (halt::Anfang::von(bp), bp.um);
    let mut roh = Bauplatz::sparsam(bp.um, bp.klein);
    (roh.maserung, roh.koerper, roh.ohne_neu) = (bp.maserung, Some(Vec::new()), lage.innen);
    roh.gerueste = faellt(werk);
    super::haus(w, &mut roh, o, nr, Stufe::Nah);
    let gerueste = roh.gerueste.take().unwrap_or_default();
    let mut bl = Blaetter::neu(werk, null(w, bp.um, o, nr), None);
    (bl.brand, bl.unten) = (lage.brand, w.ortsbild[o].null[nr][1]);
    bl.umrisse(&roh.teile);
    let koerper = roh.koerper.take().unwrap_or_default();
    let innenraum = durchgang::Innenraum::von(&bl);
    let mut loecher = Vec::new();
    if lage.innen {
        (bl.tueren, bl.tuer_raus) = (tueren::stellen(&bl), lage.betreten);
        loecher = durchgang::loecher(&bl);
        bl.rundbogen(&w.l.orte[o].bestand, nr);
        let mut offen = loecher.clone();
        if lage.betreten {
            offen.extend(durchgang::tore(&bl));
        }
        durchgang::oeffnen(&mut roh.teile, &bl, &offen, &innenraum);
    }
    if crate::flag("--dachplan") {
        for (n, b) in bl.v.iter().enumerate().filter(|b| b.1.t.rolle == Rolle::Dach) {
            crate::out(&alloc::format!("    Dach {n}: Trakt {} o {:.2?} u {:.2?} v {:.2?} n {:.2?} l {:.2?} dick {:.2?}, Umriss {:.2?}\n", b.t.trakt, b.t.o, b.e.u, b.e.v, b.e.n, b.l, b.t.dick, b.umriss));
            let zeile = |v: &[f32]| v.iter().map(|v| alloc::format!("{v:.2} ")).collect::<alloc::string::String>();
            crate::out(&alloc::format!("      x {}\n      y {}\n      {:?}\n", zeile(&b.kern.x), zeile(&b.kern.y), b.kern.feld.iter().step_by(b.kern.nu).collect::<Vec<_>>()));
        }
        crate::out(&alloc::format!("{}", innenraum.zeigen()));
    }
    let mut e = schnitt::schneiden(&bl, core::mem::take(&mut roh.teile), &koerper);
    if let Some(russ) = lage.wand {
        verdrecken(&mut e.teile, russ);
    }
    let blaetter = core::mem::take(&mut e.tueren);
    anhaengen(bp, e.teile);
    let h = &w.l.orte[o].bestand.haeuser[nr];
    let dachfarbe = werk.trakte.iter().map(|t| (match super::dach::dachstoff(t) { stoffe::DACHZIEGEL => stoffe::BIBER, s => s }, farben::dach(t.dachfarbe, h.wurf))).collect();
    // (how many vertices what takes: t_truemmer.rs `--stoffliste`)
    let mut zahlen = [0usize; 8];
    let zahl = |bp: &Bauplatz| bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>();
    zahlen[0] = zahl(bp);
    let mut b = Bau { bp, bl: &bl, r: Raumbild::neu(&bl, lage.brand), lage, fassade: werk.trakte.iter().map(|t| t.fassade).collect(), dachfarbe, salz: h.wurf ^ 0x7E3A, innenraum: &innenraum };
    for (n, blatt) in bl.v.iter().enumerate() {
        let vorher = zahl(b.bp);
        match blatt.t.rolle {
            Rolle::Aussen => b.wand(n, blatt),
            Rolle::Innen => b.innenwand(n, blatt),
            Rolle::Decke => b.decke(n, blatt),
            Rolle::Dach => b.dach(n, blatt),
            Rolle::Kamin | Rolle::Stuetze => b.schacht(n, blatt),
        }
        zahlen[1 + blatt.t.rolle as usize % 6] += zahl(b.bp) - vorher;
    }
    let vorher = zahl(b.bp);
    for (n, q) in e.hoehlen.iter().enumerate() {
        b.fenster(n, q);
    }
    zahlen[7] = zahl(b.bp) - vorher;
    if crate::flag("--stoffliste") {
        crate::out(&alloc::format!("    Punkte: geschnitten {}, Außenwände {}, Innenwände {}, Decken {}, Dach {}, Kamin {}, Stützen {}, Fenster {} ({} Höhlen)\n", zahlen[0], zahlen[1], zahlen[2], zahlen[3], zahlen[4], zahlen[5], zahlen[6], zahlen[7], e.hoehlen.len()));
    }
    (b.r.brand_ab, b.r.alt) = (bl.null[1] + lage.bis, tueren::alt(h.art));
    innen::grund(b.bp, &mut b.r, lage.fein);
    if let Some(h) = Haufen::von(&bl, if lage.fein { 0.3 } else { 1.0 }) {
        // (a hundred things at most; the few buildings one stands before have bricks everywhere, those farther off a few)
        let m = h.menge().max(1.0);
        let (viele, korn) = if lage.fein { ((100.0 / m).min(1.0), (1600.0 / h.flaeche().max(1.0)).min(11.0)) } else { ((40.0 / m).min(0.35), 0.0) };
        h.bauen(b.bp, &|x, z| w.boden_jetzt(x, z), lage.brand, viele, korn);
    }
    kronen(b.bp, &bl, true);
    super::rohbau::gestuerzt(b.bp, &gerueste, &|x, z| w.boden_jetzt(um[0] + x as f64, um[1] + z as f64) as f32, lage.fein);
    if lage.innen {
        let Bau { bp, r, .. } = &mut b;
        innen::waende(bp, r, &loecher, &innenraum);
        for l in loecher.iter().filter(|l| l.tuer.is_some()) {
            let b = &bl.v[l.blatt];
            let m = 0.5 * (l.y[0] + l.y[1]);
            if !b.kern.weg(l.x[0] - 0.1, m) && !b.kern.weg(l.x[1] + 0.1, m) && !b.kern.weg(0.5 * (l.x[0] + l.x[1]), l.y[1] + 0.1) {
                tueren::zarge(bp, &b.e, l.x, l.y, r.alt, false);
            }
        }
        innen::decken(bp, r, &innenraum);
        // (a lookout's are in the front's own picture)
        if h.art != landstrich::typen::Hausart::Aussichtsturm {
            innen::treppen(bp, r);
        }
        tueren::stufen(w, bp, o, nr, Some(werk));
        if !lage.leer {
            super::moebel::moebel(bp, r, !bl.heil());
        }
        let mut lampen = innen::lampen(bp, r);
        let fluegel = tueren::fluegel(bp, r, blaetter, lage.betreten);
        for k in halt::absturz(bp, &seit, &bl, 0.16) {
            lampen.retain(|l| (0..3).any(|c| l[c] < k.0[c] - 0.1 || l[c] > k.1[c] + 0.1));
        }
        return (fluegel, lampen);
    }
    let Bau { bp, r, .. } = &mut b;
    innenseiten(bp, r, &bl, lage.brand);
    halt::absturz(bp, &seit, &bl, 0.16);
    Default::default()
}

/// (from 46 m on) what one sees of its inside through its holes: the walls' other sides, floors, ceilings, the slopes from below, stairs.  A face has one side only:
/// without these a wall seen from behind is not there, and what stands out from it hangs in the air
fn innenseiten(bp: &mut Bauplatz, r: &mut Raumbild, bl: &Blaetter, brand: bool) {
    let weg = |b: &Blatt| b.kern.feld.contains(&Feld::Weg);
    // (to see the check fail: t_schweben.rs)
    if !bl.v.iter().any(weg) || crate::flag("--ohne-innenseiten") {
        return;
    }
    let dach = bl.v.iter().filter(|b| b.t.rolle == Rolle::Dach).fold([0usize; 2], |a, b| [a[0] + b.kern.feld.len(), a[1] + b.kern.feld.iter().filter(|f| **f == Feld::Weg).count()]);
    let oben = 3 * dach[1] > dach[0];
    for b in &bl.v {
        let dick = b.t.dick[0] + b.t.dick[1];
        match b.t.rolle {
            Rolle::Aussen => innen::seite_grob(bp, r, b, &b.kern, dick, true, oben),
            Rolle::Innen => {
                innen::seite_grob(bp, r, b, &b.kern, 0.0, false, oben);
                innen::seite_grob(bp, r, b, &b.kern, dick, true, oben);
            }
            Rolle::Decke => decke_grob(bp, b, brand, oben),
            Rolle::Dach => innen::seite_grob(bp, r, b, &b.schale, 0.06, true, oben),
            _ => {}
        }
    }
    innen::treppen(bp, r);
}

/// the top of a wall no roof and no floor lies on any more: a wall is its two sides, from above one looked in between them.  `innen`: are the walls inside in the
/// picture (a top alone would hang in the air)
fn kronen(bp: &mut Bauplatz, bl: &Blaetter, innen: bool) {
    if bl.heil() || crate::flag("--ohne-innenseiten") {
        return;
    }
    for b in bl.v.iter().filter(|b| b.t.rolle == Rolle::Aussen || innen && b.t.rolle == Rolle::Innen) {
        let (r, dick) = (&b.kern, b.t.dick[0] + b.t.dick[1]);
        let oben = |x: f32| match &b.giebel { Some(g) => an_linie(g, x).map(|q| q[1]), None => Some(r.y[r.nv]) };
        // (column by column, those side by side in one piece)
        let mut zug: Option<[P2; 2]> = None;
        let mut fertig = |zug: &mut Option<[P2; 2]>| {
            let Some([a, e]) = zug.take() else { return };
            let d = [e[0] - a[0], e[1] - a[1]];
            let l = wurzel(d[0] * d[0] + d[1] * d[1]).max(1e-3);
            bp.wand(GLATT, Muster::Farbe(bruchfarbe(b.t.bauart)), &[b.e.p(a[0], a[1], 0.0), b.e.p(e[0], e[1], 0.0), b.e.p(e[0], e[1], -dick), b.e.p(a[0], a[1], -dick)], b.e.d(-d[1] / l, d[0] / l, 0.0), &[[0.0; 2]; 4]);
        };
        for i in 0..r.nu {
            let (x0, x1) = (r.x[i], r.x[i + 1]);
            let frei = oben(0.5 * (x0 + x1)).filter(|y| *y > 0.3).is_some_and(|y| {
                let j = (0..r.nv).rev().find(|j| r.y[*j] < y - 0.06).unwrap_or(0);
                // (a shed's open side has no wall that could end)
                let wand = bl.w.a.kachel(&b.t, 0.5 * (x0 + x1), 0.5 * (r.y[j] + r.y[j + 1])).is_some_and(|q| bl.w.a.fuell[b.t.nr(q.0, q.1)] != Fuell::Leer);
                wand && r.feld[j * r.nu + i] == Feld::Da && !bl.steht_bei(b.e.p(0.5 * (x0 + x1), y, -0.5 * dick), 0.5, &[Rolle::Dach, Rolle::Decke], usize::MAX)
            });
            let (Some(y0), Some(y1), true) = (oben(x0 + 0.01), oben(x1 - 0.01), frei) else {
                fertig(&mut zug);
                continue;
            };
            // (straight on, or round a gable's top)
            match &mut zug {
                Some([a, e]) if ((e[1] - a[1]) * (x1 - x0) - (y1 - y0) * (e[0] - a[0])).abs() < 0.02 * (x1 - x0) * (e[0] - a[0]) => *e = [x1, y1],
                _ => {
                    fertig(&mut zug);
                    zug = Some([[x0, y0], [x1, y1]]);
                }
            }
        }
        fertig(&mut zug);
    }
}

/// a floor from above and from below
fn decke_grob(bp: &mut Bauplatz, b: &Blatt, brand: bool, oben: bool) {
    let dick = b.t.dick[0] + b.t.dick[1];
    let mut v: Vec<Vec<P2>> = Vec::new();
    b.kern.stuecke(&|f| f == Feld::Da, &|_| 0, &mut |p, _| v.push(p.to_vec()));
    for p in v {
        for (h, d) in [(0.0f32, 1.0f32), (-dick, -1.0)] {
            let p: Vec<V> = p.iter().map(|q| b.e.p(q[0], q[1], h)).collect();
            let uv = farben::innen(if (d > 0.0) != (b.e.n[1] > 0.0) { f::GIPS } else if brand { f::RUSS } else if b.t.bauart == Bauart::Beton { f::BETON } else { f::DIELE }, if brand { 0.42 } else if oben { 0.62 } else { 0.4 });
            bp.flaeche(GLATT, &p, b.e.n.map(|v| v * d), &alloc::vec![uv; p.len()]);
        }
    }
}

/// farther off: what is left of a building in the mesh of its square
pub fn weit(w: &Welt, bp: &mut Bauplatz, nr: HausNr, s: &Schaden, stufe: Stufe) {
    if stufe == Stufe::Fern {
        return fern(w, bp, nr, s);
    }
    let werk = schnitt::geerdet(Werk::mit(Land(w.l), nr, Some(s)));
    mittel(w, bp, &werk, (feuer::verkohlt(s), feuer::russig(nr, s)), stufe);
}

/// its walls dusty or black with soot (feuer::russig)
fn verdrecken(teile: &mut [(Stoff, crate::bild_weite::Netz)], russ: bool) {
    use stoffe::{BOSSE, BRUCH, FALZ, HOHLZIEGEL, PLATTENBLECH, QUADER, SCHALUNG, SCHINDEL, WELLE, WERKSTEIN};
    const WAND: [Stoff; 15] = [GLATT, PUTZ, ZIEGEL, QUADER, BRUCH, BRETT, SCHINDEL, WELLE, BETON, BOSSE, WERKSTEIN, FALZ, PLATTENBLECH, SCHALUNG, HOHLZIEGEL];
    for (_, m) in teile.iter_mut().filter(|t| WAND.contains(&t.0)) {
        for uv in &mut m.2 {
            if let Some(q) = farben::verdreckt(*uv, russ) {
                *uv = q;
            }
        }
    }
}

/// the middle distance: the building's own mesh of that stage cut in steps of a metre, the thickness of its walls, what stands inside
fn mittel(w: &Welt, bp: &mut Bauplatz, werk: &Werk, (brand, wand): (bool, Option<bool>), stufe: Stufe) {
    let (o, nr) = (werk.nr.0 as usize, werk.nr.1 as usize);
    let seit = halt::Anfang::von(bp);
    let mut roh = Bauplatz::sparsam(bp.um, bp.klein);
    (roh.maserung, roh.koerper) = (bp.maserung, Some(Vec::new()));
    roh.gerueste = faellt(werk);
    super::haus(w, &mut roh, o, nr, stufe);
    let gerueste = roh.gerueste.take().unwrap_or_default();
    let nah = stufe == Stufe::Mittel;
    let mut bl = Blaetter::neu(werk, null(w, bp.um, o, nr), Some(if nah { 1.15 } else { 1.9 }));
    bl.brand = brand;
    bl.umrisse(&roh.teile);
    let koerper = roh.koerper.take().unwrap_or_default();
    let mut e = schnitt::schneiden(&bl, core::mem::take(&mut roh.teile), &koerper);
    if let Some(russ) = wand {
        verdrecken(&mut e.teile, russ);
        // (its storeys as pictures have whole windows and clean plaster: where it burnt the wall alone, its holes below)
        if let Some(t) = werk.trakte.first().filter(|_| brand) {
            let uv = farben::wand_ruine(t.fassade, t.farbe, russ);
            for (s, m) in e.teile.iter_mut().filter(|t| matches!(t.0.0, 5 | 6)) {
                *s = GLATT;
                m.2.iter_mut().zip(&m.0).for_each(|(q, p)| *q = uv.mitte(p[0] + p[2]));
            }
        }
    }
    anhaengen(bp, e.teile);
    let mut zahlen = [0usize; 7];
    let zahl = |bp: &Bauplatz| bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>();
    zahlen[6] = zahl(bp);
    // ---- can one look in, does the sky
    let (mut alle, mut fort, mut dach) = (0usize, 0usize, [0usize; 2]);
    for b in &bl.v {
        let n = b.kern.feld.iter().filter(|f| **f == Feld::Weg).count();
        match b.t.rolle {
            Rolle::Aussen => (alle, fort) = (alle + b.kern.feld.len(), fort + n),
            Rolle::Dach => dach = [dach[0] + b.kern.feld.len(), dach[1] + n],
            _ => {}
        }
    }
    let oben = 3 * dach[1] > dach[0];
    let offen = oben || 20 * (fort + dach[1]) > alle + dach[0];
    let r = Raumbild::neu(&bl, brand);
    // ---- the ground floor, seen from above
    if offen {
        for t in werk.trakte.iter().filter(|t| t.ab < 0.05 && t.geschosse > 0) {
            let e = [(-0.96f32, -0.96f32), (0.96, -0.96), (0.96, 0.96), (-0.96, 0.96)].map(|q| { let p = t.ecke(q.0, q.1); plus(bl.null, [p.0, 0.012, p.1]) });
            bp.wand(GLATT, Muster::Farbe(if brand { farben::RUSS } else { farben::BETON_DUNKEL }), &e, [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
        }
    }
    let salz = werk.nr.1.wrapping_mul(0x9E37_79B9);
    for (n, b) in bl.v.iter().enumerate() {
        let dick = b.t.dick[0] + b.t.dick[1];
        let salz = salz ^ (n as u32) << 6;
        let vorher = zahl(bp);
        match b.t.rolle {
            Rolle::Aussen => {
                if offen {
                    innen::seite_grob(bp, &r, b, &b.kern, dick, true, oben);
                }
                rand_grob(bp, b, &b.kern, &b.giebel, dick, bruchfarbe(b.t.bauart));
                // (farther off the holes are in the wall's colour)
                fenster_grob(bp, &bl, b, (brand && nah, brand && nah), salz);
            }
            Rolle::Innen if offen && nah => {
                innen::seite_grob(bp, &r, b, &b.kern, 0.0, false, oben);
                innen::seite_grob(bp, &r, b, &b.kern, dick, true, oben);
                rand_grob(bp, b, &b.kern, &None, dick, farben::KAMIN);
            }
            Rolle::Decke if offen => {
                decke_grob(bp, b, brand, oben);
                rand_grob(bp, b, &b.kern, &None, dick, if b.t.bauart == Bauart::Beton { farben::BETON_DUNKEL } else { farben::HOLZ_DUNKEL });
            }
            Rolle::Dach => {
                if offen {
                    innen::seite_grob(bp, &r, b, &b.schale, 0.06, true, oben);
                }
                sparren_grob(bp, &bl, b, brand, salz, if nah { 1.8 } else { 3.2 });
            }
            Rolle::Kamin if offen => schaft(bp, &bl, b, (GLATT, Muster::Farbe(farben::KAMIN)), salz),
            _ => {}
        }
        zahlen[b.t.rolle as usize % 6] += zahl(bp) - vorher;
    }
    kronen(bp, &bl, offen && nah);
    let um = bp.um;
    super::rohbau::gestuerzt(bp, &gerueste, &|x, z| w.boden_jetzt(um[0] + x as f64, um[1] + z as f64) as f32, false);
    if let Some(h) = Haufen::von(&bl, if nah { 1.3 } else { 2.6 }) {
        h.bauen(bp, &|x, z| w.boden_jetzt(x, z), brand, 0.0, 0.0);
        if nah {
            h.stuecke(bp, brand);
        }
    }
    halt::absturz(bp, &seit, &bl, if nah { 0.35 } else { 0.6 });
    if crate::flag("--stoffliste") {
        crate::out(&alloc::format!("    {stufe:?}: geschnitten {}, Außenwände {}, Innenwände {}, Decken {}, Dach {}, Kamin {}\n", zahlen[6], zahlen[0], zahlen[1], zahlen[2], zahlen[3], zahlen[4]));
    }
}

fn anhaengen(bp: &mut Bauplatz, teile: Vec<(Stoff, crate::bild_weite::Netz)>) {
    for (s, mut m) in teile {
        let z = bp.netz(s);
        let anf = z.0.len() as u32;
        z.0.append(&mut m.0);
        z.1.append(&mut m.1);
        z.2.append(&mut m.2);
        z.3.extend(m.3.iter().map(|i| i + anf));
    }
}

pub(super) fn bruchfarbe(b: Bauart) -> Fach {
    match b {
        Bauart::Ziegel => farben::ZIEGEL_STAUB,
        Bauart::Stein => farben::STEIN,
        Bauart::Fachwerk => farben::LEHM,
        Bauart::Beton => farben::BETON_DUNKEL,
        Bauart::Holz => farben::HOLZ_DUNKEL,
        Bauart::Leicht => farben::PUTZ_STAUB,
        Bauart::Blech | Bauart::Glasbau => farben::ROST,
    }
}

/// how thick what broke is
fn rand_grob(bp: &mut Bauplatz, b: &Blatt, riss: &Riss, umriss: &Option<Vec<P2>>, dick: f32, farbe: Fach) {
    for z in riss.zuege() {
        for z in kappen(&z, umriss) {
            for w in z.windows(2) {
                let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
                let l = wurzel(d[0] * d[0] + d[1] * d[1]).max(1e-3);
                bp.wand(GLATT, Muster::Farbe(farbe), &[b.e.p(w[0][0], w[0][1], 0.0), b.e.p(w[1][0], w[1][1], 0.0), b.e.p(w[1][0], w[1][1], -dick), b.e.p(w[0][0], w[0][1], -dick)], b.e.d(d[1] / l, -d[0] / l, 0.0), &[[0.0; 2]; 4]);
            }
        }
    }
}

/// dark holes where panes were, soot over them; bricks where the plaster is off
fn fenster_grob(bp: &mut Bauplatz, bl: &Blaetter, b: &Blatt, (russ, alle): (bool, bool), salz: u32) {
    if b.e.n[1].abs() > 0.3 {
        return;
    }
    let w = bl.w;
    for (n, (q, _)) in innen::oeffnungen(bl, &b.t).into_iter().enumerate() {
        let (lx, ly) = (w.a.linien_x(&b.t), w.a.linien_y(&b.t));
        let (x, y) = ([lx[q[0]], lx[q[2]]], [ly[q[1]], ly[q[3]]]);
        let kaputt = alle || (q[1]..q[3]).any(|j| (q[0]..q[2]).any(|i| w.stand[b.t.nr(i, j)] >= schnitt::RISS));
        let m = [0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1])];
        let hier = |x: f32, y: f32| b.kern.haltlos(x, y);
        if !kaputt || hier(m[0], m[1]) || hier(x[0] - 0.2, m[1]) && hier(x[1] + 0.2, m[1]) {
            continue;
        }
        let uv = [0.10f32, 0.10, 0.03, 0.03].map(|h| farben::innen(f::RUSS, h));
        let p = |x: f32, y: f32| b.e.p(x, y, 0.035);
        bp.flaeche(GLATT, &[p(x[0], y[0]), p(x[1], y[0]), p(x[1], y[1]), p(x[0], y[1])], b.e.n, &uv);
        if russ && !hier(m[0], y[1] + 0.8) {
            let rahmen = Rahmen { o: [b.e.o[0], 0.0, b.e.o[2]], u: (b.e.u[0], b.e.u[2]), v: (b.e.n[0], b.e.n[2]), a: b.l[0], b: 0.0 };
            super::zierde::russ(bp, &rahmen, [m[0], 0.5 * (x[1] - x[0])], [b.e.o[1] + y[1], b.e.o[1] + (y[1] + 1.6).min(b.l[1])], 0.045, salz ^ n as u32);
        }
    }
    // ---- plaster that is off in larger pieces
    if matches!(b.t.bauart, Bauart::Ziegel | Bauart::Fachwerk | Bauart::Leicht) {
        let r = &b.kern;
        let kahl: Vec<Feld> = (0..r.feld.len()).map(|k| {
            let (i, j) = (k % r.nu, k / r.nu);
            let (mut a, mut z) = (0u32, 0u32);
            for v in 0..3 {
                for u in 0..3 {
                    let (x, y) = (r.x[i] + (r.x[i + 1] - r.x[i]) * (u as f32 + 0.5) / 3.0, r.y[j] + (r.y[j + 1] - r.y[j]) * (v as f32 + 0.5) / 3.0);
                    if let Some(q) = w.a.kachel(&b.t, x, y) {
                        let k = b.t.nr(q.0, q.1);
                        if w.a.fuell[k] == Fuell::Stoff {
                            (a, z) = (a + 1, z + u32::from(w.stand[k] >= SCHALE));
                        }
                    }
                }
            }
            if r.feld[k] == Feld::Da && a > 2 && 5 * z > 3 * a { Feld::Da } else { Feld::Weg }
        }).collect();
        if !kahl.contains(&Feld::Da) {
            return;
        }
        let farbe = if b.t.bauart == Bauart::Fachwerk { farben::LEHM } else { farben::KAMIN };
        let mut v: Vec<Vec<P2>> = Vec::new();
        Riss::neu(&r.x, &r.y, kahl, 0.22, salz ^ 0x1D).stuecke(&|f| f == Feld::Da, &|_| 0, &mut |p, _| v.push(p.to_vec()));
        for p in v {
            let p = match &b.giebel { Some(g) => schnittmenge(&p, g), None => p };
            if p.len() > 2 {
                let e: Vec<V> = p.iter().map(|q| b.e.p(q[0], q[1], 0.018)).collect();
                bp.wand(GLATT, Muster::Farbe(farbe), &e, b.e.n, &alloc::vec![[0.0; 2]; e.len()]);
            }
        }
    }
}

/// bare rafters, one for two or three
fn sparren_grob(bp: &mut Bauplatz, bl: &Blaetter, b: &Blatt, brand: bool, salz: u32, je: f32) {
    let (Some(g), false, false) = (&b.umriss, b.schale.ganz, b.t.bauart == Bauart::Beton) else { return };
    let lo = g.iter().fold(f32::MAX, |a, p| a.min(p[0]));
    let hi = g.iter().fold(f32::MIN, |a, p| a.max(p[0]));
    let zahl = ((hi - lo) / je).max(1.0) as usize;
    let farbe = if brand { farben::VERKOHLT } else { farben::HOLZ_DUNKEL };
    for i in 0..zahl {
        let x = lo + (i as f32 + 0.5) * (hi - lo) / zahl as f32;
        let Some([y0, y1]) = an_linie(g, x) else { continue };
        if y1 - y0 < 0.8 || !b.schale.weg(x.clamp(0.01, b.l[0] - 0.01), 0.5 * (y0 + y1)) && !b.schale.weg(x.clamp(0.01, b.l[0] - 0.01), 0.2 * y0 + 0.8 * y1) {
            continue;
        }
        let w = |k: u32| wuerfel(salz ^ 0x5151, i as u32 * 16 + k);
        let weg = b.kern.weg(x.clamp(0.01, b.l[0] - 0.01), 0.5 * (y0 + y1));
        if weg && (w(0) > if brand { 0.30 } else { 0.12 } || !bl.steht_bei(b.e.p(x, y0.max(0.0) + 0.1, -0.5), 0.75, &[Rolle::Aussen, Rolle::Innen], usize::MAX)) {
            continue;
        }
        bp.rohr(GLATT, farbe, b.e.p(x, y0, -0.1), b.e.p(x, y1, -0.1), [0.10, 0.10], 3);
    }
}

/// from afar: a block whose top broke off, dark inside
fn fern(w: &Welt, bp: &mut Bauplatz, nr: HausNr, s: &Schaden) {
    let (o, n) = (nr.0 as usize, nr.1 as usize);
    if s.klasse < Klasse::DachWeg {
        return super::haus(w, bp, o, n, Stufe::Fern);
    }
    let ort = &w.l.orte[o];
    let h = &ort.bestand.haeuser[n];
    let teile = ort.bestand.teile(h);
    let null = w.ortsbild[o].null[n];
    let vorn = teile.first().map_or((0.0, 1.0), |t| t.hin);
    let platz = ((ort.x as f64 - bp.um[0]) as f32, (ort.z as f64 - bp.um[1]) as f32);
    for (i, t) in teile.iter().enumerate().filter(|t| t.1.geschosse > 0 && t.1.breit > 2.5 && t.1.tief > 2.5) {
        let r = Rahmen::von(t, platz);
        // (its corners and the middles of its sides, each as high as its quarter of the building still is)
        const E: [(f32, f32); 8] = [(1.0, 1.0), (1.0, 0.0), (1.0, -1.0), (0.0, -1.0), (-1.0, -1.0), (-1.0, 0.0), (-1.0, 1.0), (0.0, 1.0)];
        let hoch = E.map(|e| {
            let q = t.ecke(0.9 * e.0, 0.9 * e.1);
            let k = (e.0 * 3.0 + e.1 * 7.0 + 11.0) as u32;
            let voll = s.hoch[werk::viertel(vorn, q.0 - h.x, q.1 - h.z)].min(t.traufe());
            // (here a gable still, there down to a storey: no even row of boxes)
            let z = wuerfel(nr.1 ^ (i as u32) << 8, k);
            (voll * (0.34 + 0.74 * landstrich::math::sqrt(z))).clamp(0.4, t.traufe())
        });
        let p = |k: usize, y: f32| r.p(E[k % 8].0 * r.a, null[0] + y, E[k % 8].1 * r.b);
        let (kohle, russ) = (feuer::verkohlt(s), feuer::russig(nr, s) == Some(true));
        for q in 0..4 {
            let (a, m, e) = (2 * q, 2 * q + 1, 2 * q + 2);
            let nn = einheit(r.d(E[m].0, 0.0, E[m].1));
            let wand = Muster::Farbe(farben::wand_ruine(t.fassade, t.farbe, russ));
            bp.wand(GLATT, wand, &[p(a, null[1] - null[0]), p(e, null[1] - null[0]), p(e, hoch[e % 8]), p(m, hoch[m]), p(a, hoch[a])], nn, &[[0.0; 2]; 5]);
        }
        let tief = hoch.iter().fold(f32::MAX, |a, h| a.min(*h));
        let innen: Vec<V> = (0..8).map(|k| p(k, (0.35 * tief + 0.55 * hoch[k]).max(0.2))).collect();
        let mitte = r.p(0.0, null[0] + 0.45 * tief, 0.0);
        // (over that the walls' other sides)
        if !crate::flag("--ohne-innenseiten") {
            for q in 0..4 {
                let (a, m, e) = (2 * q, 2 * q + 1, (2 * q + 2) % 8);
                let nn = einheit(r.d(-E[m].0, 0.0, -E[m].1));
                bp.wand(GLATT, Muster::Farbe(if kohle { farben::VERKOHLT } else { farben::BETON_DUNKEL }), &[innen[m], innen[e], p(e, hoch[e]), p(m, hoch[m]), p(a, hoch[a]), innen[a]], nn, &[[0.0; 2]; 6]);
            }
        }
        for k in 0..8 {
            if k & 1 == 0 {
                bp.wand(GLATT, Muster::Farbe(match (kohle, wuerfel(nr.1 ^ 0x50_08, (i * 8 + k) as u32) < 0.3) { (true, false) => farben::VERKOHLT, (true, true) => farben::RUSS, (false, false) => farben::HOLZ_DUNKEL, (false, true) => farben::SCHUTT }), &[innen[k], innen[k + 1], innen[(k + 2) % 8], mitte], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
            }
        }
        // ---- what came down lies about it, light with dust: the more, the less of it still stands there
        let traufe = t.traufe();
        let aussen: Vec<(V, V)> = (0..8).map(|k| {
            let fehlt = 1.0 - (hoch[k] / traufe.max(0.5)).min(1.0);
            let (h, weit) = ((0.5 + 0.30 * traufe * fehlt).min(4.0), 1.6 + 4.2 * fehlt + 1.6 * wuerfel(nr.1 ^ 0x5C_17, (i * 8 + k) as u32));
            let q = r.p(E[k].0 * (r.a + weit), 0.0, E[k].1 * (r.b + weit));
            let y = w.boden_jetzt(q[0] as f64 + bp.um[0], q[2] as f64 + bp.um[1]) as f32;
            (p(k, h.min(hoch[k])), [q[0], y - 0.15, q[2]])
        }).collect();
        for k in 0..8 {
            let ((a, b), (c, d)) = (aussen[k], aussen[(k + 1) % 8]);
            let m = (k | 1) % 8;
            let n = einheit(plus(r.d(E[m].0, 0.0, E[m].1), [0.0, 1.6, 0.0]));
            bp.wand(GLATT, Muster::Farbe(if wuerfel(nr.1 ^ 0x5C_18, (i * 8 + k) as u32) < 0.7 { farben::SCHUTT_HELL } else { farben::SCHUTT }), &[a, b, d, c], n, &[[0.0; 2]; 4]);
        }
    }
}

/// a line's parts that lie in a convex outline
fn kappen(zug: &[P2], g: &Option<Vec<P2>>) -> Vec<Vec<P2>> {
    let Some(g) = g else { return alloc::vec![zug.to_vec()] };
    let mut aus: Vec<Vec<P2>> = Vec::new();
    let mut offen = false;
    for w in zug.windows(2) {
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        for k in 0..g.len() {
            let (a, b) = (g[k], g[(k + 1) % g.len()]);
            let e = [b[0] - a[0], b[1] - a[1]];
            let an = |p: P2| e[0] * (p[1] - a[1]) - e[1] * (p[0] - a[0]);
            let (u, v) = (an(w[0]), an(w[1]));
            if u < 0.0 && v < 0.0 {
                t1 = -1.0;
            } else if u < 0.0 {
                t0 = t0.max(u / (u - v));
            } else if v < 0.0 {
                t1 = t1.min(u / (u - v));
            }
        }
        if t1 - t0 < 1e-3 {
            offen = false;
            continue;
        }
        let p = |t: f32| [w[0][0] + d[0] * t, w[0][1] + d[1] * t];
        if !offen || t0 > 0.0 {
            aus.push(alloc::vec![p(t0)]);
        }
        if let Some(z) = aus.last_mut() {
            z.push(p(t1));
        }
        offen = t1 >= 1.0;
    }
    aus
}

/// a sheet moved back by so much
fn hinter(e: &Ebene, tief: f32) -> Ebene {
    Ebene { o: e.p(0.0, 0.0, -tief), ..*e }
}

impl Bau<'_, '_> {
    fn z(&self, n: usize, k: u32) -> f32 {
        wuerfel(self.salz ^ (n as u32).wrapping_mul(0x9E37_79B9), k)
    }

    /// a wall's layers, together as thick as its sheet
    fn schichten(&self, b: &Blatt) -> Vec<Schicht> {
        let mut v = bruch::schichten(self.fassade[b.t.trakt as usize], b.t.bauart);
        let soll = b.t.dick[0] + b.t.dick[1];
        let ist: f32 = v.iter().map(|s| s.tief).sum();
        if let Some(d) = v.iter_mut().max_by(|a, b| a.tief.total_cmp(&b.tief)) {
            d.tief = (d.tief + soll - ist).max(0.05);
        }
        v
    }

    /// the broken edge of a sheet: `sch` its layers from its outer face inwards
    fn kante(&mut self, e: &Ebene, zug: &[P2], sch: &[Schicht], salz: u32) {
        if self.lage.fein {
            bruch::kante(self.bp, e, zug, sch, salz);
        } else {
            // (from 46 m on: its core alone, in pieces of half a metre and more)
            let dick: f32 = sch.iter().map(|s| s.tief).sum();
            let kern = sch.iter().max_by(|a, b| a.tief.total_cmp(&b.tief)).map_or(sch[0], |s| Schicht { tief: dick, ..*s });
            kante_schlicht(self.bp, e, &begradigt(zug, 0.07), &[kern], salz);
        }
    }

    fn wand(&mut self, n: usize, b: &Blatt) {
        let sch = self.schichten(b);
        let haut = if sch[0].stoff == ZIEGEL { 0.055 } else { sch[0].tief.min(b.t.dick[0].max(0.028)) };
        let salz = self.salz ^ (n as u32) << 7;
        // ---- under the outer layer that came off: what carries
        if !b.schale.ganz {
            let e = hinter(&b.e, haut);
            let kern = &sch[(sch.len() - 1).min(1)];
            let (stoff, muster) = match b.t.bauart {
                Bauart::Beton => (BETON, Muster::Meter(farben::BETON_DUNKEL)),
                Bauart::Ziegel if sch[0].stoff == ZIEGEL => (ZIEGEL, Muster::Meter(farben::ZIEGEL_STAUB)),
                _ => (kern.stoff, kern.muster),
            };
            let nu = b.kern.nu;
            let nah = |i: usize, j: usize| (-1..=1).any(|q| (-1..=1).any(|p| b.schale.an(i as i32 + p, j as i32 + q) == Feld::Weg));
            let mut v: Vec<Vec<P2>> = Vec::new();
            b.kern.stuecke(&|f| f == Feld::Da, &|k| u32::from(nah(k % nu, k / nu)), &mut |p, (i, j)| if nah(i, j) && self.bl.w.a.fuell[b.t.nr(i, j)] != Fuell::Leer || b.giebel.is_some() && nah(i, j) { v.push(p.to_vec()) });
            for p in v {
                let p = match &b.giebel { Some(g) => schnittmenge(&p, g), None => p };
                if p.len() < 3 {
                    continue;
                }
                let o: Vec<V> = p.iter().map(|q| e.p(q[0], q[1], 0.0)).collect();
                let q: Vec<P2> = p.iter().map(|q| [q[0] + 8.0, q[1] + 60.0]).collect();
                self.bp.wand(stoff, muster, &o, e.n, &q);
            }
            // (the plaster's edge)
            // (bare bricks have none: there the outer half brick broke off, course by course)
            let stein = sch[0].stoff == ZIEGEL && self.lage.fein;
            for z in b.schale.zuege() {
                for z in kappen(&z, &b.giebel) {
                    if stein {
                        bruch::kante(self.bp, &b.e, &z, &[Schicht { tief: haut, ..sch[0] }], salz ^ 0x33);
                    } else {
                        putzrand(self.bp, &b.e, &z, haut, &sch[0], salz ^ 0x33);
                    }
                }
            }
            if b.t.bauart == Bauart::Beton && self.lage.fein {
                self.eisen(b, haut);
            }
        }
        // ---- where the wall itself is gone
        for z in b.kern.zuege() {
            for z in kappen(&z, &b.giebel) {
                // (with its plaster, without it: by what is left there)
                let kahl = |w: &[P2]| { let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]]; let l = wurzel(d[0] * d[0] + d[1] * d[1]).max(1e-3); b.schale.weg(0.5 * (w[0][0] + w[1][0]) - d[1] / l * 0.12, 0.5 * (w[0][1] + w[1][1]) + d[0] / l * 0.12) };
                let mut i = 0;
                while i + 1 < z.len() {
                    let k = kahl(&z[i..i + 2]);
                    let e = (i + 1..z.len() - 1).find(|m| kahl(&z[*m..*m + 2]) != k).unwrap_or(z.len() - 1);
                    if k && sch.len() > 1 {
                        self.kante(&hinter(&b.e, haut), &z[i..=e], &sch[1..], salz ^ i as u32);
                    } else {
                        self.kante(&b.e, &z[i..=e], &sch, salz ^ i as u32);
                    }
                    i = e;
                }
            }
        }
    }

    /// iron nets in concrete that lost its cover
    fn eisen(&mut self, b: &Blatt, tief: f32) {
        let r = &b.schale;
        for j in 0..r.nv {
            for i in 0..r.nu {
                if r.feld[j * r.nu + i] != Feld::Weg || b.kern.feld[j * r.nu + i] != Feld::Da {
                    continue;
                }
                let (x0, x1, y0, y1) = (r.x[i], r.x[i + 1], r.y[j], r.y[j + 1]);
                let w = self.z(j * r.nu + i, 5);
                let k = 0.5 * (x0 + x1) + (w - 0.5) * 0.2;
                self.bp.rohr(GLATT, farben::ROST, b.e.p(k, y0, 0.006 - tief), b.e.p(k, y1, 0.006 - tief), [0.008, 0.008], 3);
                self.bp.rohr(GLATT, farben::ROST, b.e.p(x0, 0.5 * (y0 + y1), 0.012 - tief), b.e.p(x1, 0.5 * (y0 + y1), 0.012 - tief), [0.008, 0.008], 3);
            }
        }
    }

    fn innenwand(&mut self, n: usize, b: &Blatt) {
        if b.kern.ganz {
            return;
        }
        let putz = |k: Fach| Schicht { tief: 0.015, stoff: PUTZ, muster: Muster::Meter(k) };
        let kern = (b.t.dick[0] + b.t.dick[1] - 0.03).max(0.04);
        let mitte = match b.t.bauart {
            Bauart::Beton => Schicht { tief: kern, stoff: BETON, muster: Muster::Meter(farben::BETON_DUNKEL) },
            Bauart::Holz | Bauart::Fachwerk => Schicht { tief: kern, stoff: PUTZ, muster: Muster::Meter(farben::LEHM) },
            _ => Schicht { tief: kern, stoff: ZIEGEL, muster: Muster::Meter(farben::KAMIN) },
        };
        let sch = [putz(farben::STOFF_HELL), mitte, putz(farben::BEIGE)];
        for z in b.kern.zuege() {
            self.kante(&b.e, &z, &sch, self.salz ^ (n as u32) << 7);
        }
    }

    /// a floor: its broken edge, its joists that stick out, slabs that hang on their iron
    fn decke(&mut self, n: usize, b: &Blatt) {
        self.gefallen(n, b);
        if b.kern.ganz {
            return;
        }
        let dick = b.t.dick[0] + b.t.dick[1];
        let oben = b.e.n[1] > 0.0;
        let salz = self.salz ^ (n as u32) << 7;
        let zuege = b.kern.zuege();
        if b.t.bauart == Bauart::Beton || b.t.bauart == Bauart::Stein {
            let sch = [Schicht { tief: 0.05, stoff: BETON, muster: Muster::Meter(farben::BETON) }, Schicht { tief: (dick - 0.05).max(0.08), stoff: BETON, muster: Muster::Meter(farben::BETON_DUNKEL) }];
            for (k, z) in zuege.iter().enumerate() {
                self.kante(&b.e, z, &sch, salz ^ k as u32);
                self.haengend(b, z, dick, salz ^ 0x91 ^ (k as u32) << 4, oben);
            }
            return;
        }
        // ---- boards that broke off here and there, the ceiling's plaster
        let dielen = [Schicht { tief: 0.03, stoff: BRETT, muster: Muster::Meter(if self.lage.brand { farben::RUSS } else { farben::HOLZ_GRAU }) }];
        let putz = [Schicht { tief: 0.025, stoff: PUTZ, muster: Muster::Meter(farben::STOFF_HELL) }];
        for (k, z) in zuege.iter().enumerate() {
            let (o, u) = if oben { (b.e, hinter(&b.e, dick - 0.025)) } else { (hinter(&b.e, dick - 0.03), b.e) };
            self.kante(&o, z, &dielen, salz ^ k as u32);
            kante_schlicht(self.bp, &u, z, &putz, salz ^ k as u32);
        }
        // ---- its joists, the short way
        let laengs = b.l[0] <= b.l[1];
        let (lang, quer) = if laengs { (b.l[0], b.l[1]) } else { (b.l[1], b.l[0]) };
        let zahl = (quer / 0.85) as usize;
        let tief = 0.5 * dick;
        let p = |a: f32, q: f32, h: f32| if laengs { b.e.p(a, q, -tief + h) } else { b.e.p(q, a, -tief + h) };
        for i in 0..zahl {
            let q = (i as f32 + 0.5) * quer / zahl as f32;
            let spannen = self.spannen(&b.kern, laengs, q, lang);
            for (k, s) in spannen.iter().copied().enumerate() {
                // (does the floor go on there, does a wall hold the joist's end)
                let neben = [k > 0 && spannen[k - 1].2 == Feld::Da, spannen.get(k + 1).is_some_and(|s| s.2 == Feld::Da)];
                let wand = |o: f32, r: f32| self.bl.steht_bei(p(o - 0.12 * r, q, 0.0), 0.3, &[Rolle::Aussen, Rolle::Innen], usize::MAX);
                let wurf = self.salz ^ ((n * 131 + i * 17 + k) as u32).wrapping_mul(0x9E37_79B9);
                let w = |m: u32| wuerfel(wurf, m);
                let farbe = if self.lage.brand && w(1) < 0.8 { farben::RUSS } else { farben::HOLZ_DUNKEL };
                let d = if self.lage.brand { 0.14 } else { 0.17 };
                match s {
                    // (one that lies in the wall at both ends may still be there when its boards are gone)
                    (a, e, Feld::Weg) if a < 0.02 && e > lang - 0.02 => {
                        // (none carries itself farther than that; what bears it is the wall under its ends)
                        if lang < 6.2 && w(2) < if self.lage.brand { 0.16 } else { 0.10 } && [a - 0.12, e + 0.12].iter().all(|o| [0.0, -0.55].iter().all(|h| self.bl.steht_bei(p(*o, q, *h), 0.15, &[Rolle::Aussen, Rolle::Innen], usize::MAX))) {
                            let h = 0.25 * (w(3) - 0.5);
                            self.balken(farbe, p(a - 0.1, q, 0.0), p(e + 0.1, q + h, 0.0), d);
                        } else {
                            // (stumps in their pockets)
                            for (o, r) in [(a, 1.0f32), (e, -1.0)] {
                                if w(4 + (r > 0.0) as u32) < 0.55 && self.bl.steht_bei(p(o - 0.12 * r, q, 0.0), 0.3, &[Rolle::Aussen, Rolle::Innen], usize::MAX) {
                                    let l = 0.12 + 1.3 * w(6 + (r > 0.0) as u32) * w(8);
                                    self.balken(farbe, p(o - 0.1 * r, q, 0.0), p(o + l * r, q, -0.12 * l * w(9)), d);
                                }
                            }
                        }
                    }
                    (a, e, Feld::Weg) => {
                        let l = e - a;
                        let haelt = [neben[0] || a < 0.02 && wand(a, 1.0), neben[1] || e > lang - 0.02 && wand(e, -1.0)];
                        if l < 2.4 && w(2) < 0.4 && haelt[0] && haelt[1] {
                            self.balken(farbe, p(a - 0.4, q, 0.0), p(e + 0.4, q, 0.0), d);
                            continue;
                        }
                        for (o, r, da) in [(a, 1.0f32, 0), (e, -1.0, 1)] {
                            if neben[da] || haelt[da] && w(5) < 0.5 {
                                let aus = (0.06 + 0.95 * w(10 + (r > 0.0) as u32) * w(12)).min(0.45 * l);
                                self.balken(farbe, p(o - 0.55 * r, q, 0.0), p(o + aus * r, q, -0.06 * w(13)), d);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// is the ceiling or the roof over a place gone
    fn offen_oben(&self, p: V) -> bool {
        self.bl.v.iter().any(|b| {
            if b.e.n[1].abs() < 0.3 {
                return false;
            }
            let h = punkt(super::form::minus(b.e.o, p), b.e.n) / b.e.n[1];
            let d = super::form::minus([p[0], p[1] + h, p[2]], b.e.o);
            let (x, y) = (punkt(d, b.e.u), punkt(d, b.e.v));
            h > 0.6 && x > 0.0 && y > 0.0 && x < b.l[0] && y < b.l[1] && b.kern.weg(x, y) && b.umriss.as_ref().is_none_or(|g| an_linie(g, x).is_some_and(|q| q[0] < y && y < q[1]))
        })
    }

    /// what fell onto a floor from above and lies there
    fn gefallen(&mut self, n: usize, b: &Blatt) {
        use game2_core::zerstoerung::auflage::Schuttart as A;
        let dick = if b.e.n[1] > 0.0 { 0.0 } else { -b.t.dick[0] - b.t.dick[1] };
        for k in (0..b.kern.feld.len()).filter(|k| b.kern.feld[*k] == Feld::Da) {
            let (i, j) = (k % b.kern.nu, k / b.kern.nu);
            let (dx, dy) = (b.kern.x[i + 1] - b.kern.x[i], b.kern.y[j + 1] - b.kern.y[j]);
            let salz = self.salz ^ ((n * 4099 + k) as u32).wrapping_mul(0x9E37_79B9);
            let w = |m: u32| wuerfel(salz, m);
            // (more of it here, less there)
            let viel = landstrich::aufbau::rauschen(b.kern.x[i], b.kern.y[j], 1.7, self.salz ^ n as u32);
            if dx * dy < 0.04 || w(60) > (if self.lage.fein { 1.1 } else { 0.12 }) * (viel - 0.25).max(0.0) {
                continue;
            }
            let (x, y) = (b.kern.x[i] + dx * w(61), b.kern.y[j] + dy * w(62));
            let o = b.e.p(x, y, dick);
            if self.offen_oben(plus(o, [0.0, 0.1, 0.0])) {
                // (rafters, laths; tiles of the roof; bricks)
                if w(63) < 0.24 {
                    self.holz_am_boden(b, [x, y], dick, salz);
                } else if w(63) < 0.80 {
                    let (stoff, farbe) = self.dachfarbe[b.t.trakt as usize];
                    let (s, c) = landstrich::math::sin_cos(6.3 * w(64));
                    let k = 0.35 * (w(65) - 0.5);
                    let (u, v) = ([c, k, s], [-s, 0.5 * k, c]);
                    self.bp.kasten_schraeg(stoff, farbe, plus(o, [0.0, 0.035, 0.0]), mal(u, 0.09 + 0.12 * w(66)), mal(v, 0.07 + 0.06 * w(67)), mal(einheit(kreuz(v, u)), 0.009));
                } else {
                    // (none so thin over the floor that a rafter's end would stick in it)
                    brocken(self.bp, plus(o, [0.0, 0.05, 0.0]), A::Ziegel, self.lage.brand, salz, 0.2);
                }
            }
        }
    }

    /// a rafter's end, a lath on a floor: it lies flat there, ends before the walls and where the floor does.  (Leaning in rubble it would come out of the
    /// ceiling below)
    fn holz_am_boden(&mut self, b: &Blatt, [x, y]: P2, hoch: f32, salz: u32) {
        if crate::flag("--holz-schief") {
            return brocken(self.bp, b.e.p(x, y, hoch), game2_core::zerstoerung::auflage::Schuttart::Holz, self.lage.brand, salz, 0.3);
        }
        let w = |m: u32| wuerfel(salz, 70 + m);
        let halb = if w(0) < 0.25 { 0.7 + 1.1 * w(1) } else { 0.3 + 0.7 * w(1) };
        let dick = 0.05 + 0.09 * w(2);
        let mut best = ([[x, y]; 2], 0.0f32);
        for k in 0..3 {
            let (s, c) = landstrich::math::sin_cos(core::f32::consts::TAU * w(3) + 1.05 * k as f32);
            let l = [1.0f32, -1.0].map(|r| self.platz_am_boden(b, [x, y], [c * r, s * r], hoch, halb));
            if l[0] + l[1] > best.1 + 0.3 {
                best = ([[x + c * l[0], y + s * l[0]], [x - c * l[1], y - s * l[1]]], l[0] + l[1]);
            }
        }
        if best.1 < 0.4 {
            return;
        }
        let farbe = if self.lage.brand { farben::RUSS } else if w(4) < 0.4 { farben::HOLZ_DUNKEL } else if w(4) < 0.7 { farben::TUER_BRAUN } else { farben::HOLZ_GRAU };
        let [p, q] = best.0.map(|p| b.e.p(p[0], p[1], hoch));
        self.bp.stab(if w(5) < 0.4 { BALKEN } else { GLATT }, farbe, plus(p, [0.0, 0.5 * dick, 0.0]), plus(q, [0.0, 0.5 * dick + 0.07 * w(6), 0.0]), dick);
    }

    /// how far (at most `weit`) one gets on a floor from a place of it along d before it ends or a wall stands there
    fn platz_am_boden(&self, b: &Blatt, o: P2, d: P2, hoch: f32, weit: f32) -> f32 {
        let mut l = 0.0f32;
        while l < weit {
            let p = [o[0] + d[0] * (l + 0.15), o[1] + d[1] * (l + 0.15)];
            if p[0] < 0.05 || p[1] < 0.05 || p[0] > b.l[0] - 0.05 || p[1] > b.l[1] - 0.05 || { let (i, j) = b.kern.kachel(p[0], p[1]); b.kern.an(i as i32, j as i32) != Feld::Da } {
                break;
            }
            l = (l + 0.15).min(weit);
        }
        let (p, r) = (plus(b.e.p(o[0], o[1], hoch), [0.0, 0.05, 0.0]), b.e.d(d[0], d[1], 0.0));
        for w in self.bl.v.iter().filter(|w| w.e.n[1].abs() < 0.3) {
            let nd = punkt(w.e.n, r);
            if nd.abs() < 0.02 {
                continue;
            }
            let t = punkt(super::form::minus(w.e.o, p), w.e.n) / nd;
            // (its front is its outer face: from behind one meets its other one first)
            let bis = if nd > 0.0 { t - (w.t.dick[0] + w.t.dick[1]) / nd } else { t };
            if t < 0.0 || bis > l {
                continue;
            }
            let q = super::form::minus(plus(p, mal(r, t)), w.e.o);
            let (x, y) = (punkt(q, w.e.u), punkt(q, w.e.v));
            if x > 0.0 && y > 0.0 && x < w.l[0] && y < w.l[1] && !w.kern.weg(x, y) {
                l = (bis - 0.03).max(0.0);
            }
        }
        l
    }

    /// along a line of a sheet: from, to, what is there (tiles that are open count as gone)
    fn spannen(&self, r: &Riss, laengs: bool, q: f32, lang: f32) -> Vec<(f32, f32, Feld)> {
        let mut v: Vec<(f32, f32, Feld)> = Vec::new();
        let (linie, andere) = if laengs { (&r.x, &r.y) } else { (&r.y, &r.x) };
        let k = (andere.partition_point(|a| *a <= q).max(1) - 1).min(andere.len() - 2);
        for i in 0..linie.len() - 1 {
            let f = if laengs { r.an(i as i32, k as i32) } else { r.an(k as i32, i as i32) };
            match v.last_mut() {
                Some(l) if l.2 == f => l.1 = linie[i + 1],
                _ => v.push((linie[i], linie[i + 1].min(lang), f)),
            }
        }
        v
    }

    fn balken(&mut self, farbe: Fach, a: V, b: V, dick: f32) {
        self.bp.stab(BALKEN, farbe, a, b, dick);
    }

    /// pieces of a slab that hang on their iron at its edge
    fn haengend(&mut self, b: &Blatt, zug: &[P2], dick: f32, salz: u32, oben: bool) {
        let w = |k: u32| wuerfel(salz, k);
        let auf = if oben { 1.0f32 } else { -1.0 };
        let mut weg = 0.0f32;
        for (i, z) in zug.windows(2).enumerate() {
            let d = [z[1][0] - z[0][0], z[1][1] - z[0][1]];
            let l = wurzel(d[0] * d[0] + d[1] * d[1]);
            weg += l;
            let k = 20 * i as u32;
            if l < 0.2 || weg < 2.6 || w(k) > 0.22 {
                continue;
            }
            weg = 0.0;
            // (out of the edge, then down)
            let raus = [d[1] / l, -d[0] / l];
            let m = [0.5 * (z[0][0] + z[1][0]) + 0.10 * raus[0], 0.5 * (z[0][1] + z[1][1]) + 0.10 * raus[1]];
            let (lang, halb) = (0.5 + 1.1 * w(k + 1), 0.30 + 0.45 * w(k + 2));
            let (s, c) = landstrich::math::sin_cos(0.6 + 0.9 * w(k + 3));
            let quer = einheit(b.e.d(d[0], d[1], 0.0));
            let hin = b.e.d(raus[0], raus[1], 0.0);
            let ab = einheit([hin[0] * c, -s, hin[2] * c]);
            let o = b.e.p(m[0], m[1], if oben { -0.5 * dick } else { -0.5 * dick });
            let kipp = 0.3 * (w(k + 4) - 0.5);
            let ab = einheit(plus(ab, mal(quer, kipp)));
            let n = einheit(kreuz(quer, ab));
            scholle(self.bp, plus(o, mal(ab, 0.12 + 0.5 * lang)), mal(quer, halb), mal(ab, 0.5 * lang), mal(n, 0.45 * dick), (BETON, farben::BETON, farben::BETON_DUNKEL), salz ^ k);
            for q in 0..3 {
                let a = plus(o, mal(quer, halb * (0.7 * q as f32 - 0.7)));
                let e = plus(a, mal(ab, 0.20));
                self.bp.rohr(GLATT, farben::ROST, plus(a, mal(hin, -0.12)), a, [0.010, 0.010], 4);
                self.bp.rohr(GLATT, farben::ROST, a, e, [0.010, 0.010], 4);
            }
            let _ = auf;
        }
    }

    /// a slope: its tiles' broken edge, rafters and laths where they are bare
    fn dach(&mut self, n: usize, b: &Blatt) {
        let w0 = self.z(n, 1);
        let salz = self.salz ^ (n as u32) << 7;
        let (stoff, farbe) = self.dachfarbe[b.t.trakt as usize];
        let dick = b.t.dick[0] + b.t.dick[1];
        if b.schale.ganz && !self.lage.innen {
            return;
        }
        if matches!(b.t.bauart, Bauart::Beton) {
            let sch = [Schicht { tief: 0.04, stoff: GLATT, muster: Muster::Farbe(farben::BITUMEN) }, Schicht { tief: (dick - 0.04).max(0.1), stoff: BETON, muster: Muster::Meter(farben::BETON_DUNKEL) }];
            for (k, z) in b.kern.zuege().iter().enumerate() {
                for z in kappen(z, &b.umriss) {
                    self.kante(&b.e, &z, &sch, salz ^ k as u32);
                    self.haengend(b, &z, dick, salz ^ 0x91 ^ (k as u32) << 4, true);
                }
            }
            return;
        }
        let blech = b.t.bauart == Bauart::Blech;
        // ---- tiles that end: their thickness, one that hangs out here and there
        let sch = if blech { [Schicht { tief: 0.02, stoff, muster: Muster::Meter(farbe) }, Schicht { tief: 0.05, stoff: GLATT, muster: Muster::Farbe(farben::DAEMMUNG) }] } else { [Schicht { tief: 0.025, stoff, muster: Muster::Meter(farbe) }, Schicht { tief: 0.025, stoff, muster: Muster::Meter(farbe) }] };
        for (k, z) in b.schale.zuege().iter().enumerate() {
            for z in kappen(z, &b.umriss) {
                self.kante(&b.e, &z, &sch, salz ^ k as u32);
            }
        }
        // ---- rafters from the eaves to the ridge
        let Some(g) = &b.umriss else { return };
        let lo = g.iter().fold(f32::MAX, |a, p| a.min(p[0]));
        let hi = g.iter().fold(f32::MIN, |a, p| a.max(p[0]));
        let je = if blech { 3.6 } else { 0.92 };
        let zahl = ((hi - lo - 0.3) / je).max(1.0) as usize;
        let holz = |s: &Self, k: u32| if blech { farben::STAHL } else if s.lage.brand && wuerfel(salz, k) < 0.85 { farben::RUSS } else if w0 < 0.45 { farben::HOLZ_GRAU } else { farben::TUER_BRAUN };
        let d = if self.lage.brand { 0.115 } else { 0.14 };
        let unter = 0.075 + 0.5 * d;
        let mut stehen: Vec<(f32, Vec<P2>)> = Vec::new();
        for i in 0..zahl {
            let x = lo + 0.15 + (i as f32 + 0.5) * (hi - lo - 0.3) / zahl as f32;
            let Some([y0, y1]) = an_linie(g, x) else { continue };
            if y1 - y0 < 0.4 {
                continue;
            }
            let mut teile: Vec<P2> = Vec::new();
            for (k, s) in self.spannen(&b.kern, false, x.clamp(0.0, b.l[0]), b.l[1]).into_iter().enumerate() {
                let w = |m: u32| wuerfel(salz ^ 0x5151, (i * 37 + k * 5) as u32 * 16 + m);
                let (a, e) = (if s.0 <= 0.0 { y0 } else { s.0.max(y0) }, if s.1 >= b.l[1] - 0.01 { y1 } else { s.1.min(y1) });
                if e - a < 0.05 {
                    continue;
                }
                if s.2 != Feld::Weg {
                    // (its broken ends stand out, each as far as it broke)
                    let v = |frei: bool, m: u32| if frei { 0.0 } else { 0.05 + 1.1 * w(m) * w(m + 1) - if w(m + 2) < 0.3 { 0.5 } else { 0.0 } };
                    let (a, e) = (a - v(a <= y0 + 0.01, 1), e + v(e >= y1 - 0.01, 4));
                    if e - a > 0.25 {
                        teile.push([a.max(y0), e.min(y1)]);
                    }
                } else {
                    let ganz = a <= y0 + 0.01 && e >= y1 - 0.01;
                    let bleibt = if ganz { if self.lage.brand { 0.22 } else { 0.06 } } else if e - a < 2.3 { 0.45 } else { 0.10 };
                    if w(8) < bleibt && self.traegt(b, x, y0) {
                        teile.push([a - 0.3, e + 0.3].map(|y: f32| y.clamp(y0, y1)));
                    } else if a <= y0 + 0.01 && w(9) < 0.45 && self.traegt(b, x, y0) {
                        // (a stump over the eaves)
                        teile.push([y0, y0 + 0.4 + 1.5 * w(10) * w(11)]);
                    }
                }
            }
            // (what goes on is one)
            let mut v: Vec<P2> = Vec::new();
            for t in teile {
                match v.last_mut() {
                    Some(l) if t[0] <= l[1] + 0.02 => l[1] = l[1].max(t[1]),
                    _ => v.push(t),
                }
            }
            v.retain(|t| self.haelt(b, x, t, [y0, y1]));
            // (none goes through another wing's rooms)
            let v = self.ausserhalb(b, x, unter, v);
            for (k, t) in v.iter().enumerate() {
                // (only what one sees: under whole tiles they are for the rooms below)
                let bar = !self.verdeckt(b, x, t);
                if bar || self.lage.innen {
                    // (whole eaves have their own soffit)
                    let t = if bar { *t } else { [t[0].max(0.16), t[1].min(b.l[1] - 0.05)] };
                    self.balken(holz(self, 900 + (i * 7 + k) as u32), b.e.p(x, t[0], -unter), b.e.p(x, t[1], -unter), d);
                }
            }
            stehen.push((x, v));
        }
        // ---- laths over the bare ones
        if blech {
            return;
        }
        let hoch = g.iter().fold(f32::MIN, |a, p| a.max(p[1]));
        let unten = g.iter().fold(f32::MAX, |a, p| a.min(p[1]));
        let reihen = ((hoch - unten) / 0.33) as usize;
        for j in 0..reihen {
            let y = unten + 0.1 + j as f32 * 0.33;
            for (i, q) in stehen.windows(2).enumerate() {
                let traegt = |s: &(f32, Vec<P2>)| s.1.iter().any(|t| t[0] <= y && t[1] >= y);
                let (l, r) = (traegt(&q[0]), traegt(&q[1]));
                let m = 0.5 * (q[0].0 + q[1].0);
                if !(l || r) || !b.schale.weg(q[0].0.clamp(0.01, b.l[0] - 0.01), y.clamp(0.01, b.l[1] - 0.01)) && !b.schale.weg(q[1].0.clamp(0.01, b.l[0] - 0.01), y.clamp(0.01, b.l[1] - 0.01)) && !b.schale.weg(m.clamp(0.01, b.l[0] - 0.01), y.clamp(0.01, b.l[1] - 0.01)) {
                    continue;
                }
                let w = |m: u32| wuerfel(salz ^ 0xAB, (j * 67 + i) as u32 * 8 + m);
                let fehlt = if self.lage.brand { 0.62 } else { 0.24 };
                if w(0) < fehlt {
                    continue;
                }
                let (mut a, mut e) = (q[0].0 - 0.06, q[1].0 + 0.06);
                if !l { a = e - 0.2 - 0.6 * w(1); }
                if !r { e = a + 0.2 + 0.6 * w(2); }
                let k = if self.lage.brand { farben::RUSS } else { farben::HOLZ_GRAU };
                let schief = if l && r { 0.0 } else { 0.12 * (w(3) - 0.5) };
                self.bp.stab(GLATT, k, b.e.p(a, y + if l { 0.0 } else { schief }, -0.055), b.e.p(e, y + if r { 0.0 } else { schief }, -0.055), 0.042);
            }
        }
    }

    /// what of a rafter's pieces lies in no other wing
    fn ausserhalb(&self, b: &Blatt, x: f32, unter: f32, v: Vec<P2>) -> Vec<P2> {
        if self.bl.w.trakte.len() < 2 {
            return v;
        }
        let mut aus: Vec<P2> = Vec::new();
        for t in v {
            let zahl = ((t[1] - t[0]) / 0.15) as usize + 1;
            let an = |k: usize| t[0] + (t[1] - t[0]) * k as f32 / zahl as f32;
            let mut frei = false;
            for k in 0..zahl {
                // (nor right under their floor: a cabin on a flat roof)
                let p = b.e.p(x, 0.5 * (an(k) + an(k + 1)), -unter);
                let da = ![0.0, 0.25].iter().any(|h| self.innenraum.drin(self.bl, b.t.trakt, [p[0], p[1] + h, p[2]]));
                match aus.last_mut() {
                    Some(l) if da && frei => l[1] = an(k + 1),
                    _ if da => aus.push([an(k), an(k + 1)]),
                    _ => {}
                }
                frei = da;
            }
        }
        aus.retain(|t| t[1] - t[0] > 0.2);
        aus
    }

    /// do its tiles hide a rafter
    fn verdeckt(&self, b: &Blatt, x: f32, t: &P2) -> bool {
        let zahl = ((t[1] - t[0]) / 0.4) as usize + 1;
        (0..=zahl).all(|k| { let y = t[0] + (t[1] - t[0]) * k as f32 / zahl as f32; !b.schale.weg(x.clamp(0.01, b.l[0] - 0.01), y.clamp(0.01, b.l[1] - 0.01)) })
    }

    /// does something bear a rafter from t.0 to t.1: under its middle or on both sides of it; a wall at its foot when it leans at the ridge
    fn haelt(&self, b: &Blatt, x: f32, t: &P2, [y0, y1]: P2) -> bool {
        let zahl = ((t[1] - t[0]) / 0.5) as usize + 1;
        let da: Vec<f32> = (0..=zahl).map(|k| t[0] + (t[1] - t[0]) * k as f32 / zahl as f32).filter(|y| self.bl.steht_bei(b.e.p(x, *y, -0.45), 0.55, &[Rolle::Aussen, Rolle::Innen], usize::MAX)).collect();
        let (Some(a), Some(e)) = (da.first(), da.last()) else { return false };
        let m = 0.5 * (t[0] + t[1]);
        *a - 0.35 < m && m < *e + 0.35 || t[1] > y1 - 0.1 && *a < y0 + 1.6
    }

    /// does the wall under the eaves stand there
    fn traegt(&self, b: &Blatt, x: f32, y0: f32) -> bool {
        self.bl.steht_bei(b.e.p(x, y0.max(0.0) + 0.1, -0.5), 0.75, &[Rolle::Aussen, Rolle::Innen], usize::MAX)
    }

    /// a chimney's shaft from where the picture of the roof does not have it, a post
    fn schacht(&mut self, n: usize, b: &Blatt) {
        let sch = if b.t.rolle == Rolle::Kamin { [Schicht { tief: b.t.dick[0] + b.t.dick[1], stoff: ZIEGEL, muster: Muster::Meter(farben::KAMIN) }] } else { [Schicht { tief: b.t.dick[0] + b.t.dick[1], stoff: BETON, muster: Muster::Meter(farben::BETON) }] };
        if self.lage.innen || !b.kern.ganz {
            let mut v: Vec<Vec<P2>> = Vec::new();
            b.kern.stuecke(&|f| f == Feld::Da, &|_| 0, &mut |p, _| v.push(p.to_vec()));
            // (a hair inside of what the roof's picture has of it)
            let e = hinter(&b.e, 0.012);
            for p in v {
                let o: Vec<V> = p.iter().map(|q| e.p(q[0], q[1], 0.0)).collect();
                let q: Vec<P2> = p.iter().map(|q| [q[0] + 8.0, q[1] + 60.0]).collect();
                self.bp.wand(sch[0].stoff, sch[0].muster, &o, e.n, &q);
            }
        }
        for z in b.kern.zuege() {
            kante_schlicht(self.bp, &b.e, &z, &sch, self.salz ^ (n as u32) << 7);
        }
        if b.t.rolle == Rolle::Kamin {
            schaft(self.bp, self.bl, b, (ZIEGEL, Muster::Meter(farben::KAMIN)), self.salz ^ (n as u32) << 9);
        }
    }

    /// a window without its panes, a door's hole
    fn fenster(&mut self, n: usize, q: &Hoehle) {
        let b = &self.bl.v[q.blatt];
        let dick = b.t.dick[0] + b.t.dick[1];
        let (x, y) = (q.x, q.y);
        let (bx, by) = (x[1] - x[0], y[1] - y[0]);
        // (its wall is gone, too: nothing is left of it)
        let (mx, my) = (0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1]));
        if b.kern.haltlos(mx, my) || b.kern.weg(x[0] - 0.05, my) && b.kern.weg(x[1] + 0.05, my) {
            return;
        }
        if !self.lage.innen {
            // (a dark room)
            let p = |x: f32, y: f32| b.e.p(x, y, -dick);
            let uv = [0.16f32, 0.16, 0.05, 0.05].map(|h| farben::innen(f::RUSS, h));
            self.bp.flaeche(GLATT, &[p(x[0], y[0]), p(x[1], y[0]), p(x[1], y[1]), p(x[0], y[1])], b.e.n, &uv);
            for (a, e, d) in [([x[0], y[0]], [x[0], y[1]], [1.0f32, 0.0]), ([x[1], y[0]], [x[1], y[1]], [-1.0, 0.0]), ([x[0], y[1]], [x[1], y[1]], [0.0, -1.0]), ([x[0], y[0]], [x[1], y[0]], [0.0, 1.0])] {
                if dick - q.tief > 0.03 {
                    let g = [0.55f32, 0.55, 0.22, 0.22].map(|h| farben::innen(f::GIPS, if self.lage.brand { 0.5 * h } else { h }));
                    self.bp.flaeche(GLATT, &[b.e.p(a[0], a[1], -q.tief), b.e.p(e[0], e[1], -q.tief), b.e.p(e[0], e[1], -dick), b.e.p(a[0], a[1], -dick)], b.e.d(d[0], d[1], 0.0), &g);
                }
            }
        }
        let wurf = self.salz ^ (n as u32 + 1000).wrapping_mul(0x9E37_79B9);
        let w = |k: u32| wuerfel(wurf, k);
        let farbe = if self.lage.brand { farben::RUSS } else if self.bl.w.nr.1 & 3 == 0 { farben::HOLZ } else { farben::WEISS };
        let tief = q.tief + 0.03;
        if !q.tuer && q.stand < WEG {
            let e = b.e;
            let leiste = |s: &mut Self, a: P2, c: P2| {
                if s.lage.fein {
                    return s.bp.stab(GLATT, farbe, e.p(a[0], a[1], -tief), e.p(c[0], c[1], -tief), 0.065);
                }
                // (from 46 m on its front does)
                let (d, h) = ([c[0] - a[0], c[1] - a[1]], 0.036);
                let l = wurzel(d[0] * d[0] + d[1] * d[1]).max(0.01);
                let q = [-d[1] / l * h, d[0] / l * h];
                s.bp.wand(GLATT, Muster::Farbe(farbe), &[e.p(a[0] - q[0], a[1] - q[1], -tief), e.p(c[0] - q[0], c[1] - q[1], -tief), e.p(c[0] + q[0], c[1] + q[1], -tief), e.p(a[0] + q[0], a[1] + q[1], -tief)], e.n, &[[0.0; 2]; 4]);
            };
            let h = 0.03;
            // (what of its frame still holds: a side where a wall is behind it, its end otherwise broken off)
            let wand = |x: f32, y: f32| x < 0.0 || y < 0.0 || x > b.l[0] || y > b.l[1] || !b.kern.weg(x, y);
            let mut seiten = [false; 4];
            for (k, (von, bis, aus)) in [
                ([x[0] + h, y[0]], [x[0] + h, y[1]], [-0.12f32, 0.0f32]), ([x[1] - h, y[0]], [x[1] - h, y[1]], [0.12, 0.0]),
                ([x[0], y[0] + h], [x[1], y[0] + h], [0.0, -0.12]), ([x[0], y[1] - h], [x[1], y[1] - h], [0.0, 0.12]),
            ].into_iter().enumerate() {
                let an = |t: f32| [von[0] + (bis[0] - von[0]) * t, von[1] + (bis[1] - von[1]) * t];
                let da = [0.12f32, 0.5, 0.88].map(|t| { let p = an(t); wand(p[0] + aus[0], p[1] + aus[1]) });
                if w(k as u32) > [0.92, 0.92, 0.95, 0.80][k] || !da.contains(&true) {
                    continue;
                }
                seiten[k] = da[1] || da[0] && da[2];
                let (a, c) = match da { [true, false, false] => (0.0, 0.32), [false, false, true] => (0.68, 1.0), [false, true, _] => (0.25, 1.0), [_, true, false] => (0.0, 0.75), _ => (0.0, 1.0) };
                leiste(self, an(a), an(c));
            }
            if bx > 0.75 && w(4) < 0.55 && seiten[2] {
                let m = 0.5 * (x[0] + x[1]);
                leiste(self, [m, y[0]], [m + 0.10 * (w(5) - 0.5), if w(6) < 0.5 && seiten[3] { y[1] } else { y[0] + (0.3 + 0.5 * w(7)) * by }]);
            }
            if by > 1.2 && w(8) < 0.5 && seiten[0] {
                let k = y[0] + 0.68 * by;
                leiste(self, [x[0], k], [if w(9) < 0.6 && seiten[1] { x[1] } else { x[0] + 0.5 * bx }, k + 0.08 * (w(10) - 0.5)]);
            }
            if q.stand <= SCHALE || self.lage.fein {
                // ---- splinters in the frame, small ones and now and then a long one
                let zahl = if q.stand <= SCHALE { 11 } else { 6 };
                for k in 0..zahl {
                    let w = |m: u32| wuerfel(wurf ^ 0x7777, 12 * k + m);
                    let (l, t) = (0.04 + 0.30 * w(1) * w(1) * w(5), w(2));
                    let seite = (k % 4) as usize;
                    if !seiten[seite] {
                        continue;
                    }
                    let (fuss, hin, laengs) = match seite {
                        0 => ([x[0] + 0.06, y[0] + by * t], [1.0f32, 0.0f32], [0.0f32, 1.0f32]),
                        1 => ([x[1] - 0.06, y[0] + by * t], [-1.0, 0.0], [0.0, 1.0]),
                        2 => ([x[0] + bx * t, y[0] + 0.06], [0.0, 1.0], [1.0, 0.0]),
                        _ => ([x[0] + bx * t, y[1] - 0.06], [0.0, -1.0], [1.0, 0.0]),
                    };
                    let (h, s) = (0.03 + 0.17 * w(3) * w(6), 0.8 * (w(4) - 0.5));
                    let g = |u: f32, r: f32| [(fuss[0] + laengs[0] * u + hin[0] * r).clamp(x[0], x[1]), (fuss[1] + laengs[1] * u + hin[1] * r).clamp(y[0], y[1])];
                    // (four corners: no two of them alike)
                    let l = l * (0.6 + 0.6 * bx.min(1.0));
                    let p: Vec<V> = [g(-h, 0.0), g(h, 0.0), g(h * (s + 0.25), l), g(h * (s - 0.35), l * (0.45 + 0.5 * w(7)))].iter().map(|q| e.p(q[0], q[1], -tief)).collect();
                    let c = if w(8) < 0.6 { farben::GLAS } else { farben::SCHERBE };
                    self.bp.wand(stoffe::LACK, Muster::Farbe(c), &p, e.n, &[[0.0; 2]; 4]);
                    self.bp.wand(stoffe::LACK, Muster::Farbe(c), &p, e.n.map(|v| -v), &[[0.0; 2]; 4]);
                }
            }
        }
        // ---- where it burnt the smoke came out of it
        if self.lage.brand && b.e.n[1].abs() < 0.1 && q.stand >= schnitt::RISS && b.e.o[1] + y[1] > self.bl.null[1] + self.lage.bis {
            let rahmen = Rahmen { o: [b.e.o[0], 0.0, b.e.o[2]], u: (b.e.u[0], b.e.u[2]), v: (b.e.n[0], b.e.n[2]), a: b.l[0], b: 0.0 };
            let vor = if self.fassade[b.t.trakt as usize] == Fassade::Fachwerk { super::tiefe::BALKEN_VOR + 0.004 } else { 0.012 };
            // (as far as the wall stands over it)
            let mitte = 0.5 * (x[0] + x[1]);
            let mut bis = y[1];
            while bis < y[1] + 2.6 && bis < b.l[1] && !b.schale.weg(mitte, bis + 0.1) && !b.schale.weg(x[0], bis + 0.1) && !b.schale.weg(x[1], bis + 0.1) {
                bis += 0.2;
            }
            super::zierde::russ(self.bp, &rahmen, [mitte, 0.5 * bx], [b.e.o[1] + y[1], b.e.o[1] + bis], vor, self.salz ^ (n as u32) << 9);
        }
        let _ = SPUREN;
    }
}

/// a line without the places that lie so near its straight way
fn begradigt(z: &[P2], ab: f32) -> Vec<P2> {
    let mut v: Vec<P2> = Vec::with_capacity(z.len());
    let mut i = 0;
    while i < z.len() {
        v.push(z[i]);
        let mut e = i + 1;
        while e + 1 < z.len() && e < i + 5 {
            let d = [z[e + 1][0] - z[i][0], z[e + 1][1] - z[i][1]];
            let l = wurzel(d[0] * d[0] + d[1] * d[1]);
            if l < 0.05 || (i + 1..=e).any(|k| (d[0] * (z[k][1] - z[i][1]) - d[1] * (z[k][0] - z[i][0])).abs() > ab * l) {
                break;
            }
            e += 1;
        }
        i = e;
    }
    v
}

/// a chimney under the roof: its shaft down to the ground.  It carries itself: where the house fell it stands a while by itself, its top broken off
fn schaft(bp: &mut Bauplatz, bl: &Blaetter, b: &Blatt, (stoff, muster): (Stoff, Muster), salz: u32) {
    // (whole roofs hide it)
    if !bl.v.iter().any(|q| q.t.trakt == b.t.trakt && matches!(q.t.rolle, Rolle::Dach | Rolle::Decke | Rolle::Aussen) && !q.kern.ganz) {
        return;
    }
    let dick = b.t.dick[0] + b.t.dick[1];
    let unten = bl.null[1] - b.e.o[1];
    let hoehe = bl.schaft(b);
    let (steht, oben) = (hoehe >= 0.0, if hoehe >= 0.0 { 0.04 } else { hoehe });
    if oben - unten < 0.8 {
        return;
    }
    let ecke = [(0.0f32, 0.0f32), (b.l[0], 0.0), (b.l[0], -dick), (0.0, -dick)];
    let hoch = |k: usize| if steht { oben } else { oben - 0.55 * wuerfel(salz, 2 + k as u32 % 4) };
    let t = &bl.w.trakte[b.t.trakt as usize];
    let nah = stoff != GLATT;
    for k in 0..4 {
        let (p, q) = (ecke[k], ecke[(k + 1) % 4]);
        let n = [(0.0f32, 1.0f32), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][k];
        let breit = (q.0 - p.0).abs() + (q.1 - p.1).abs();
        let teil = |bp: &mut Bauplatz, (stoff, muster): (Stoff, Muster), y0: f32, y1: [f32; 2], vor: f32| {
            let e = |c: (f32, f32), y: f32| b.e.p(c.0 + n.0 * vor, y, c.1 + n.1 * vor);
            bp.wand(stoff, muster, &[e(p, y0), e(q, y0), e(q, y1[1]), e(p, y1[0])], b.e.d(n.0, 0.0, n.1), &[[8.0, y0 - unten], [8.0 + breit, y0 - unten], [8.0 + breit, y1[1] - unten], [8.0, y1[0] - unten]]);
        };
        teil(bp, (stoff, muster), unten, [hoch(k), hoch(k + 1)], 0.0);
        // ---- in the rooms it was plastered as they are; bare where the floors ran, where it fell off
        for g in 0..t.geschosse as u32 {
            let (y0, y1) = (unten + g as f32 * t.hoch, (unten + (g + 1) as f32 * t.hoch - 0.36).min(oben - 0.7));
            let w = |i: u32| wuerfel(salz ^ (g << 4 | k as u32) << 12, i);
            if y1 - y0 < 0.8 || w(1) < 0.30 {
                continue;
            }
            let farbe = if bl.brand && w(2) < 0.6 { farben::RUSS } else { [farben::PUTZ_STAUB, farben::BEIGE, farben::STOFF_HELL, farben::BETON][(wuerfel(salz ^ g << 5, 3) * 4.0) as usize % 4] };
            let ab = y0 + if w(4) < 0.4 { (y1 - y0) * 0.6 * w(5) } else { 0.02 };
            let ende = [y1 - (y1 - ab) * 0.4 * w(6) * w(7), y1 - (y1 - ab) * 0.4 * w(8) * w(9)];
            teil(bp, (if nah { PUTZ } else { GLATT }, if nah { Muster::Meter(farbe) } else { Muster::Farbe(farbe) }), ab, ende, 0.018);
        }
    }
    if !steht {
        bp.wand(stoff, muster, &[0, 1, 2, 3].map(|k| b.e.p(ecke[k].0, hoch(k), ecke[k].1)), [0.0, 1.0, 0.0], &[[8.0, 0.0], [8.0 + b.l[0], 0.0], [8.0 + b.l[0], dick], [8.0, dick]]);
    }
}

/// where a line across a convex outline goes in and out
fn an_linie(g: &[P2], x: f32) -> Option<P2> {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for k in 0..g.len() {
        let (a, b) = (g[k], g[(k + 1) % g.len()]);
        if (a[0] <= x) != (b[0] <= x) {
            let y = a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]);
            (lo, hi) = (lo.min(y), hi.max(y));
        }
    }
    (hi > lo).then_some([lo, hi])
}

/// the edge of plaster that fell off: its thickness, a thin crumbling rim
fn putzrand(bp: &mut Bauplatz, e: &Ebene, zug: &[P2], tief: f32, s: &Schicht, salz: u32) {
    for (i, w) in zug.windows(2).enumerate() {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = wurzel(d[0] * d[0] + d[1] * d[1]);
        if l < 0.01 {
            continue;
        }
        let n = e.d(d[1] / l, -d[0] / l, 0.0);
        let q = [[0.0, 8.0], [l, 8.0], [l, 8.0 - tief], [0.0, 8.0 - tief]];
        let f = match s.muster { Muster::Meter(_) if s.stoff == PUTZ => Muster::Farbe(if wuerfel(salz, i as u32) < 0.5 { farben::STEIN } else { farben::SCHUTT }), m => m };
        bp.wand(if s.stoff == PUTZ { GLATT } else { s.stoff }, f, &[e.p(w[0][0], w[0][1], 0.0), e.p(w[1][0], w[1][1], 0.0), e.p(w[1][0], w[1][1], -tief), e.p(w[0][0], w[0][1], -tief)], n, &q);
    }
}

/// a broken edge as it is seen from thirty metres on: its layers, each out of line, no single brick
pub fn kante_schlicht(bp: &mut Bauplatz, s: &dyn bruch::Lage, zug: &[P2], sch: &[Schicht], salz: u32) {
    for (i, w) in zug.windows(2).enumerate() {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = wurzel(d[0] * d[0] + d[1] * d[1]);
        if l < 0.01 {
            continue;
        }
        let r = [d[1] / l, -d[0] / l];
        let mut b0 = 0.0f32;
        for (k, c) in sch.iter().enumerate() {
            let b1 = b0 - c.tief;
            // (it leans: the outer rim of a layer stands farther out than its inner one, or the other way)
            let a = |m: u32| 0.055 * wuerfel(salz ^ (i as u32) << 8, 4 * k as u32 + m).powi_2();
            let (v, h) = (a(0), a(1));
            let p = |q: P2, b: f32, o: f32| s.p(q[0] + r[0] * o, q[1] + r[1] * o, b);
            bp.wand(c.stoff, c.muster, &[p(w[0], b0, v), p(w[1], b0, v), p(w[1], b1, h), p(w[0], b1, h)], einheit(s.d(r[0], r[1], (h - v) / c.tief.max(0.02))), &[[0.0, 8.0 + b0], [l, 8.0 + b0], [l, 8.0 + b1], [0.0, 8.0 + b1]]);
            b0 = b1;
        }
    }
}

trait Quadrat {
    fn powi_2(self) -> Self;
}

impl Quadrat for f32 {
    fn powi_2(self) -> f32 {
        self * self
    }
}

// bild_land/haeuser/tueren -- the leaves of a building's doors, as they swing
//
//   Leiste       where the doors of the outer walls are: schnitt.rs takes what lies there in the front's own picture as the leaf (Ergebnis::tueren)
//   fluegel      each leaf by itself about its hinge: its outside is the very picture the front had, so that a door that is shut looks as before; its back and
//                its edges are new.  Doors between rooms have two sides alike
//   Fluegel      a leaf for the scene: kaputt.rs turns it as the game says
//   von_aussen   a door that only the plan has (a shed without one in its front): its frame, its leaf
//   stufen       the steps one walks up on: onto a loading ramp, before a door where the front's own picture has none or too few
//
// In a building nobody is in (a broken one) the leaves are part of its mesh and stand as the blast left them.

use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::Werk;
use landstrich::aufbau::{davor, Aufbau, Rolle, Tuer};
use landstrich::typen::{merkmal, Hausart};

use super::bruch::Lage as _;
use super::farben::{self, raum as f};
use super::form::{minus, plus, wuerfel, Bauplatz, Muster, V};
use super::innen::Raumbild;
use super::schnitt::{Blaetter, Blatt, Ebene, P2, RISS};
use super::stoffe::{BRETT, GLATT};
use super::zellen::Teil;
use crate::bild_land::{Stoff, Welt};
use crate::bild_weite::Netz;

/// a leaf that swings: its door (Aufbau::tueren), its hinge at the sill, its meshes about that
pub struct Fluegel {
    pub tuer: u16,
    pub angel: V,
    pub teile: Vec<Teil>,
    /// which way it turns when it opens inwards: +1 or -1 about the axis that points up
    pub sinn: f32,
    /// a gate goes up instead: so far
    pub hub: f32,
}

/// a door of the outer walls in its sheet
#[derive(Clone, Copy, Debug)]
pub struct Stelle {
    pub tuer: u16,
    pub blatt: usize,
    pub x: P2,
    pub y: P2,
    /// a gate: its picture lies on the wall, not in it
    pub tor: bool,
}

/// what the front shows of a leaf: how far back it lies, its faces
#[derive(Default)]
pub struct Bild {
    pub tuer: u16,
    pub tief: f32,
    /// boards, not a pane
    pub holz: bool,
    pub teile: Vec<(Stoff, Netz)>,
}

fn stelle(bl: &Blaetter, k: usize, t: &Tuer) -> Option<Stelle> {
    let b = bl.v.get(t.tafel as usize)?;
    let (x, y) = (bl.w.a.linien_x(&b.t), bl.w.a.linien_y(&b.t));
    let l = |v: &[f32], i: (u16, u16)| Some([*v.get(i.0 as usize)?, *v.get(i.1 as usize)?]);
    // (a leaf that is broken lies there)
    let heil = (t.j.0..t.j.1).all(|j| (t.i.0..t.i.1).all(|i| bl.w.stand[b.t.nr(i as usize, j as usize)] < RISS));
    heil.then_some(Stelle { tuer: k as u16, blatt: t.tafel as usize, x: l(x, t.i)?, y: l(y, t.j)?, tor: t.tor })
}

/// the doors that lead out
pub fn stellen(bl: &Blaetter) -> Vec<Stelle> {
    bl.w.a.tueren.iter().enumerate().filter_map(|(k, t)| stelle(bl, k, t)).filter(|s| bl.v[s.blatt].t.rolle == Rolle::Aussen).collect()
}

/// every leaf of a building.  `einzeln`: each by itself for the scene (else they go into the building's mesh, ajar)
pub fn fluegel(bp: &mut Bauplatz, r: &mut Raumbild, bilder: Vec<Bild>, einzeln: bool) -> Vec<Fluegel> {
    let bl = r.bl;
    let mut v = Vec::new();
    for (k, t) in bl.w.a.tueren.iter().enumerate() {
        let Some(s) = stelle(bl, k, t) else { continue };
        let b = &bl.v[s.blatt];
        let dick = b.t.dick[0] + b.t.dick[1];
        // (no wall left that holds it)
        if [s.x[0] - 0.06, s.x[1] + 0.06].iter().all(|x| b.kern.weg(*x, 0.5 * (s.y[0] + s.y[1]))) {
            continue;
        }
        let aussen = b.t.rolle == Rolle::Aussen;
        let bild = bilder.iter().find(|q| q.tuer == k as u16);
        if aussen && bild.is_none() && !t.neu {
            continue;
        }
        let glas = bild.is_some_and(|q| !q.holz);
        let tief = if t.neu { NEU_TIEF } else { bild.map_or(0.5 * dick - 0.022, |q| q.tief) };
        let hx = s.x[usize::from(t.am_ende)];
        let angel = b.e.p(hx, s.y[0], -tief);
        let mut p = Bauplatz::sparsam(bp.um, bp.klein);
        p.maserung = bp.maserung;
        if let Some(q) = bild.filter(|_| einzeln) {
            for (stoff, m) in &q.teile {
                let z = p.netz(*stoff);
                let o = z.0.len() as u32;
                z.0.extend_from_slice(&m.0);
                z.1.extend_from_slice(&m.1);
                z.2.extend_from_slice(&m.2);
                z.3.extend(m.3.iter().map(|i| i + o));
            }
        }
        if t.neu {
            aussenseite(&mut p, &b.e, [s.x[0] + 0.008, s.x[1] - 0.008], [s.y[0] + 0.012, s.y[1] - 0.006], -tief, r.alt);
        }
        if glas { rahmen(&mut p, r, b, &s, tief) } else { blatt(&mut p, r, b, &s, tief, !aussen, k as u32) }
        // (u turned a little about the axis that points up: does it go inwards)
        let n = b.e.n;
        let sinn = if (b.e.u[2] * n[0] - b.e.u[0] * n[2] > 0.0) == t.am_ende { 1.0f32 } else { -1.0 };
        let hub = if t.tor && s.x[1] - s.x[0] > 2.6 { 0.94 * (s.y[1] - s.y[0]) } else { 0.0 };
        if einzeln {
            for (_, m) in &mut p.teile {
                for q in &mut m.0 {
                    *q = minus(*q, angel);
                }
            }
            v.push(Fluegel { tuer: k as u16, angel, teile: super::zellen::fertig(p), sinn, hub });
            continue;
        }
        // ---- in a broken building: the outer ones shut (the front has them), those between rooms as they were left
        let w = |q: u32| wuerfel(r.salz ^ (k as u32 + 401).wrapping_mul(0x9E37_79B9), q);
        if !aussen && w(0) < 0.18 {
            continue;
        }
        let winkel = if aussen { 0.0 } else { sinn * if w(1) < 0.3 { 0.0 } else { 0.3 + 1.7 * w(2) } };
        hin(bp, &p.teile, angel, angel, winkel, 0.0);
    }
    v
}

/// meshes about `um` into a building's own, turned by `winkel`, their hinge at `angel`
fn hin(bp: &mut Bauplatz, teile: &[Teil], um: V, angel: V, winkel: f32, hub: f32) {
    let (si, co) = landstrich::math::sin_cos(winkel);
    let dreh = |d: V| [d[0] * co + d[2] * si, d[1], -d[0] * si + d[2] * co];
    for (stoff, m) in teile {
        let z = bp.netz(*stoff);
        let o = z.0.len() as u32;
        z.0.extend(m.0.iter().map(|q| plus(plus(angel, [0.0, hub, 0.0]), dreh(minus(*q, um)))));
        z.1.extend(m.1.iter().map(|n| dreh(*n)));
        z.2.extend_from_slice(&m.2);
        z.3.extend(m.3.iter().map(|i| i + o));
    }
}

/// how far behind the wall's face the leaf of a door lies that only the plan has
const NEU_TIEF: f32 = 0.09;

/// a door the front does not have: boards round it, from the wall's face to the leaf.  `zu`: its leaf, too, on the wall (nobody goes in, the wall is whole)
pub fn zarge(bp: &mut Bauplatz, e: &Ebene, x: P2, y: P2, alt: bool, zu: bool) {
    let farbe = if alt { farben::HOLZ_GRAU } else { farben::HOLZ_DUNKEL };
    let hinten = if zu { 0.0 } else { -NEU_TIEF };
    const BREIT: f32 = 0.10;
    const VOR: f32 = 0.035;
    let mut brett = |a: P2, b: P2| {
        // (its face, its four edges; what lies in the wall is not seen)
        let ecken = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]];
        let quer = b[0] - a[0] > b[1] - a[1];
        let uv = |p: P2| if quer { [p[1], p[0]] } else { p };
        bp.wand(BRETT, Muster::Meter(farbe), &ecken.map(|p| e.p(p[0], p[1], VOR)), e.n, &ecken.map(uv));
        for k in 0..4 {
            let (p, q) = (ecken[k], ecken[(k + 1) % 4]);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let l = dx.abs() + dy.abs();
            bp.wand(BRETT, Muster::Meter(farbe), &[e.p(p[0], p[1], hinten), e.p(q[0], q[1], hinten), e.p(q[0], q[1], VOR), e.p(p[0], p[1], VOR)], e.d(dy / l, -dx / l, 0.0), &[[0.0, 0.0], [0.0, l], [VOR - hinten, l], [VOR - hinten, 0.0]]);
        }
    };
    brett([x[0] - BREIT, y[0]], [x[0], y[1]]);
    brett([x[1], y[0]], [x[1] + BREIT, y[1]]);
    brett([x[0] - BREIT, y[1]], [x[1] + BREIT, y[1] + BREIT]);
    if zu {
        aussenseite(bp, e, x, y, 0.012, alt);
    }
}

/// such a door's leaf from outside: upright boards, two ledges over them, a latch
fn aussenseite(bp: &mut Bauplatz, e: &Ebene, x: P2, y: P2, h: f32, alt: bool) {
    let farbe = if alt { farben::HOLZ_GRAU } else { farben::HOLZ_DUNKEL };
    let mut feld = |x: P2, y: P2, h: f32, quer: bool| {
        let p = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
        bp.wand(BRETT, Muster::Meter(farbe), &p.map(|p| e.p(p[0], p[1], h)), e.n, &p.map(|p| if quer { [p[1] + 0.7, p[0]] } else { [p[0] + 0.3, p[1]] }));
    };
    feld(x, y, h, false);
    for t in [0.16f32, 0.80] {
        let m = y[0] + t * (y[1] - y[0]);
        feld([x[0] + 0.05, x[1] - 0.05], [m - 0.06, m + 0.06], h + 0.018, true);
    }
    let o = e.p(x[1] - 0.10, y[0] + 1.02, h + 0.03);
    bp.kasten_schraeg(GLATT, farben::STAHL, o, e.u.map(|v| 0.05 * v), e.v.map(|v| 0.012 * v), e.n.map(|v| 0.02 * v));
}

/// sheds and huts, those in the woods: doors of old boards
pub fn alt(a: Hausart) -> bool {
    matches!(a, Hausart::Schuppen | Hausart::Jagdhuette | Hausart::Forsthaus)
}

/// a small building without a door in its front: the one its plan has, shut.  (A plan costs time: only those it costs next to nothing.  The others get theirs
/// with their rooms)
pub fn von_aussen(w: &Welt, bp: &mut Bauplatz, o: usize, nr: usize) {
    let h = &w.l.orte[o].bestand.haeuser[nr];
    if bp.ohne_neu || !alt(h.art) {
        return;
    }
    let werk = Werk::neu(Land(w.l), (o as u16, nr as u32));
    if !werk.a.tueren.iter().any(|t| t.neu) {
        return;
    }
    let bl = Blaetter::neu(&werk, super::truemmer::null(w, bp.um, o, nr), None);
    for l in super::durchgang::loecher(&bl).iter().filter(|l| l.tuer.is_some()) {
        let e = &bl.v[l.blatt].e;
        // (one body with the wall behind it)
        bp.als_koerper(e.n, |bp| zarge(bp, e, l.x, l.y, true, true));
    }
    stufen(w, bp, o, nr, Some(&werk));
}

/// the steps one walks up on (landstrich::aufbau::davor): `werk` Some: those before its doors; None: those up onto its loading ramp, which need no plan.
/// The front's picture has steps of its own before the doors it knows: these are a finger's breadth smaller, so they show where those end or there are none
pub fn stufen(w: &Welt, bp: &mut Bauplatz, o: usize, nr: usize, werk: Option<&Werk>) {
    let ort = &w.l.orte[o];
    let land = Land(w.l);
    let boden = |x: f32, z: f32| game2_core::land_boden::fest(land, (ort.x + x) as f64, (ort.z + z) as f64) as f32;
    let leer = Aufbau::default();
    let rampen = if ort.bestand.teile(&ort.bestand.haeuser[nr]).iter().any(|t| t.hat(merkmal::RAMPE)) { davor::stufen(&ort.bestand, nr, &leer, &boden) } else { Vec::new() };
    let alle = match werk { Some(k) => { let mut v = davor::stufen(&ort.bestand, nr, &k.a, &boden); v.truncate(v.len().saturating_sub(rampen.len())); v }, None => rampen };
    let null = super::truemmer::null(w, bp.um, o, nr);
    let klein = if werk.is_some() { 0.012f32 } else { 0.0 };
    for k in alle {
        let zahl = ((k.lang - k.flach) / 0.30 + 0.5) as i32 + 1;
        for i in 0..zahl {
            // (each from under the one above it to its own edge, the last one into the ground)
            let (von, bis) = (if i == 0 { 0.0 } else { k.flach + 0.30 * (i - 1) as f32 - klein }, k.flach + 0.30 * i as f32 - klein);
            if bis - von < 0.03 {
                continue;
            }
            let oben = k.oben - 0.17 * i as f32 - klein;
            let unten = if i + 1 == zahl { oben - 0.55 } else { oben - 0.17 - 0.03 };
            let h = k.halb - klein;
            let p = |l: f32, q: f32, y: f32| { let e = k.ecke(l, q * h / k.halb); [null[0] + e.0, null[1] + y, null[2] + e.1] };
            let (aus, quer) = ([k.hin.0, 0.0, k.hin.1], [-k.hin.1, 0.0, k.hin.0]);
            let m = Muster::Farbe(farben::STEIN);
            let uv = [[0.0, 0.0], [2.0 * h, 0.0], [2.0 * h, 0.0], [0.0, 0.0]];
            bp.wand(GLATT, m, &[p(von, -1.0, oben), p(von, 1.0, oben), p(bis, 1.0, oben), p(bis, -1.0, oben)], [0.0, 1.0, 0.0], &uv);
            bp.wand(GLATT, m, &[p(bis, -1.0, unten), p(bis, 1.0, unten), p(bis, 1.0, oben), p(bis, -1.0, oben)], aus, &uv);
            // (its sides go down to the ground under all that is above them)
            let tief = k.fuss[0] - 0.55;
            for s in [-1.0f32, 1.0] {
                bp.wand(GLATT, m, &[p(von, s, tief), p(bis, s, tief), p(bis, s, oben), p(von, s, oben)], quer.map(|q| q * s), &[[0.0; 2]; 4]);
            }
        }
    }
}

/// (for pictures of a building by itself) its leaves so far open
pub fn einsetzen(bp: &mut Bauplatz, v: &[Fluegel], winkel: f32) {
    for f in v {
        let (w, hub) = if f.hub > 0.0 { (0.0, f.hub * (winkel / core::f32::consts::FRAC_PI_2).min(1.0)) } else { (f.sinn * winkel, 0.0) };
        hin(bp, &f.teile, [0.0; 3], f.angel, w, hub);
    }
}

/// a leaf of wood: its back with two panels and a handle, its edges; `beide`: its front, too
fn blatt(p: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, s: &Stelle, tief: f32, beide: bool, nr: u32) {
    let (x, y) = ([s.x[0] + 0.008, s.x[1] - 0.008], [s.y[0] + 0.012, s.y[1] - 0.006]);
    let dick = 0.044f32;
    let farbe = match (r.salz ^ nr / 64) % 4 { 0 => f::NUSS, 1 => f::BUCHE, 2 => f::GIPS, _ => f::CREME };
    let fuellung = if farbe == f::NUSS || farbe == f::BUCHE { f::DIELE } else { f::GIPS };
    let mut seite = |p: &mut Bauplatz, h: f32, hinten: bool| {
        let v = if hinten { -1.0f32 } else { 1.0 };
        let n = b.e.n.map(|q| q * v);
        let feld = |p: &mut Bauplatz, r: &mut Raumbild, x: P2, y: P2, vor: f32, c: u8| r.stueck(p, c, &[b.e.p(x[0], y[0], h + v * vor), b.e.p(x[1], y[0], h + v * vor), b.e.p(x[1], y[1], h + v * vor), b.e.p(x[0], y[1], h + v * vor)], n);
        feld(p, r, x, y, 0.0, farbe);
        // ---- two panels in their mouldings
        let (rand, mitte) = (0.13f32.min(0.2 * (x[1] - x[0])), y[0] + 0.42 * (y[1] - y[0]));
        for y in [[y[0] + 0.16, mitte - 0.05], [mitte + 0.05, y[1] - 0.13]] {
            let x = [x[0] + rand, x[1] - rand];
            feld(p, r, x, y, 0.004, f::BALKEN);
            feld(p, r, [x[0] + 0.014, x[1] - 0.014], [y[0] + 0.014, y[1] - 0.014], 0.007, fuellung);
        }
    };
    if beide {
        seite(p, -tief, false);
    }
    seite(p, -tief - dick, true);
    // ---- its edges
    for (a, e, n) in [([x[0], y[0]], [x[0], y[1]], [-1.0f32, 0.0]), ([x[1], y[0]], [x[1], y[1]], [1.0, 0.0]), ([x[0], y[1]], [x[1], y[1]], [0.0, 1.0])] {
        r.stueck(p, farbe, &[b.e.p(a[0], a[1], -tief), b.e.p(e[0], e[1], -tief), b.e.p(e[0], e[1], -tief - dick), b.e.p(a[0], a[1], -tief - dick)], b.e.d(n[0], n[1], 0.0));
    }
    // ---- a handle where it shuts
    let ende = r.bl.w.a.tueren.get(s.tuer as usize).is_some_and(|t| t.am_ende);
    let (gx, hin) = if ende { (x[0] + 0.07, 1.0f32) } else { (x[1] - 0.07, -1.0) };
    let gy = s.y[0] + 1.04;
    let (u, v, n) = (b.e.u, b.e.v, b.e.n);
    let m = |a: V, k: f32| a.map(|q| q * k);
    for t in [-tief - dick - 0.04, -tief + 0.04].iter().take(if beide { 2 } else { 1 }) {
        r.quader(p, f::STAHL, b.e.p(gx + 0.05 * hin, gy, *t), m(u, 0.06), m(v, 0.009), m(n, 0.009));
        r.quader(p, f::STAHL, b.e.p(gx, gy, 0.5 * (*t - tief - 0.5 * dick)), m(u, 0.009), m(v, 0.009), m(n, 0.5 * (*t + tief + 0.5 * dick).abs()));
    }
}

/// a leaf of glass from inside: its frame
fn rahmen(p: &mut Bauplatz, r: &mut Raumbild, b: &Blatt, s: &Stelle, tief: f32) {
    let (u, v, n) = (b.e.u, b.e.v, b.e.n);
    let m = |a: V, k: f32| a.map(|q| q * k);
    let (hx, hy) = (0.5 * (s.x[1] - s.x[0]), 0.5 * (s.y[1] - s.y[0]));
    let (cx, cy) = (s.x[0] + hx, s.y[0] + hy);
    for (x, y, a, c) in [(s.x[0] + 0.045, cy, 0.04, hy), (s.x[1] - 0.045, cy, 0.04, hy), (cx, s.y[0] + 0.10, hx, 0.09), (cx, s.y[1] - 0.045, hx, 0.04)] {
        r.quader(p, f::STAHL, b.e.p(x, y, -tief - 0.03), m(u, a), m(v, c), m(n, 0.022));
    }
}

/// which leaves a face of the front is part of (its corners in the sheet, how far before it): not the reveal, not what reaches farther
pub fn trifft<'a>(alle: &'a [Stelle], blatt: usize, lo: P2, hi: P2, z: [f32; 3]) -> Vec<&'a Stelle> {
    let tief = -(z[0] + z[1] + z[2]) / 3.0;
    if tief < -0.06 {
        return Vec::new();
    }
    // (a gate's picture covers its leaves; a wall between two gates only touches them)
    let deckt = |s: &Stelle| !s.tor || hi[0] > s.x[0] + 0.02 && lo[0] < s.x[1] - 0.02 && hi[1] > s.y[0] + 0.02 && lo[1] < s.y[1] - 0.02;
    let v: Vec<&Stelle> = alle.iter().filter(|s| s.blatt == blatt && (s.tor || tief > 0.015) && deckt(s) && hi[0] > s.x[0] - 0.005 && lo[0] < s.x[1] + 0.005 && hi[1] > s.y[0] - 0.005 && lo[1] < s.y[1] + 0.005).collect();
    let (x0, x1) = v.iter().fold((f32::MAX, f32::MIN), |q, s| (q.0.min(s.x[0]), q.1.max(s.x[1])));
    let (y0, y1) = v.iter().fold((f32::MAX, f32::MIN), |q, s| (q.0.min(s.y[0]), q.1.max(s.y[1])));
    let (cx, cy) = (0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]));
    let laibung = hi[0] - lo[0] < 0.012 && (cx - x0).abs().min((cx - x1).abs()) < 0.014 || hi[1] - lo[1] < 0.012 && (cy - y0).abs().min((cy - y1).abs()) < 0.014;
    if v.is_empty() || laibung || lo[0] < x0 - 0.03 || hi[0] > x1 + 0.03 || lo[1] < y0 - if v.iter().any(|s| s.tor) { 0.35 } else { 0.05 } || hi[1] > y1 + 0.03 { Vec::new() } else { v }
}

/// how a leaf stands: its turn about the axis that points up (a quaternion), so far up
pub fn lage(sinn: f32, hub: f32, winkel: f32) -> ([f32; 4], f64) {
    if hub > 0.0 {
        return ([0.0, 0.0, 0.0, 1.0], (hub * (winkel / core::f32::consts::FRAC_PI_2).clamp(0.0, 1.0)) as f64);
    }
    let (s, c) = landstrich::math::sin_cos(0.5 * sinn * winkel);
    ([0.0, s, 0.0, c], 0.0)
}

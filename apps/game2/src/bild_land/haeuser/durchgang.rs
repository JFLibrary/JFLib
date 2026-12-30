// bild_land/haeuser/durchgang -- a building's front where somebody goes in: what the plan has and the picture from outside does not
//
//   loecher      doors into wings that had none, ways through from one wing into the next: rectangles of a sheet
//   oeffnen      cuts them out of the front's faces, and what of one wing's front (a wall, a gutter, a pipe) stands inside of another one
//   Innenraum    the insides of a building's wings
//
// Only for a building whose rooms are there: the others stay as they are to the last bit.

use alloc::vec::Vec;

use landstrich::aufbau::{Fuell, Rolle};
use landstrich::typen::merkmal;

use super::bruch::Lage as _;
use super::form::{einheit, kreuz, minus, plus, punkt, V};
use super::schnitt::{Blaetter, Blatt, P2};
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

/// a rectangle of a sheet (m)
#[derive(Clone, Copy, Debug)]
pub struct Loch {
    pub blatt: usize,
    pub x: P2,
    pub y: P2,
    /// a door: its number (Aufbau::tueren)
    pub tuer: Option<u16>,
    /// a gate that opens: its picture (tueren.rs) stays, the wall behind it, a door and a lamp there go
    pub tor: bool,
}

/// the gates that open
pub fn tore(bl: &Blaetter) -> Vec<Loch> {
    bl.tueren.iter().filter(|s| s.tor).map(|s| Loch { blatt: s.blatt, x: s.x, y: [s.y[0] - 0.02, s.y[1]], tuer: Some(s.tuer), tor: true }).collect()
}

pub fn loecher(bl: &Blaetter) -> Vec<Loch> {
    let a = &bl.w.a;
    let mut v = Vec::new();
    for (k, t) in a.tueren.iter().enumerate().filter(|t| t.1.neu) {
        if let Some(b) = bl.v.get(t.tafel as usize) {
            let (x, y) = (a.linien_x(&b.t), a.linien_y(&b.t));
            v.push(Loch { blatt: t.tafel as usize, x: [x[t.i.0 as usize], x[t.i.1 as usize]], y: [y[t.j.0 as usize], y[t.j.1 as usize]], tuer: Some(k as u16), tor: false });
        }
    }
    // ---- ways through: a rectangle nothing is in, as large as a door, wall over it
    for (n, b) in bl.v.iter().enumerate().filter(|b| b.1.t.rolle == Rolle::Aussen && b.1.e.n[1].abs() < 0.3) {
        let (nu, nv) = (b.t.nu(), b.t.nv());
        let (x, y) = (a.linien_x(&b.t), a.linien_y(&b.t));
        let leer = |i: usize, j: usize| a.fuell[b.t.nr(i, j)] == Fuell::Leer;
        let mut da = alloc::vec![false; nu * nv];
        for s in 0..nu * nv {
            if da[s] || !leer(s % nu, s / nu) {
                continue;
            }
            let (mut stapel, mut zahl, mut q) = (alloc::vec![s], 0usize, [nu, nv, 0, 0]);
            da[s] = true;
            while let Some(k) = stapel.pop() {
                let (i, j) = (k % nu, k / nu);
                zahl += 1;
                q = [q[0].min(i), q[1].min(j), q[2].max(i + 1), q[3].max(j + 1)];
                for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (p, r) = (i as i32 + di, j as i32 + dj);
                    if p >= 0 && r >= 0 && (p as usize) < nu && (r as usize) < nv && !da[r as usize * nu + p as usize] && leer(p as usize, r as usize) {
                        da[r as usize * nu + p as usize] = true;
                        stapel.push(r as usize * nu + p as usize);
                    }
                }
            }
            let (b0, h0) = (x[q[2]] - x[q[0]], y[q[3]] - y[q[1]]);
            if zahl == (q[2] - q[0]) * (q[3] - q[1]) && q[3] < nv && b0 > 0.7 && b0 < 2.6 && h0 > 1.5 && h0 < 3.0 {
                v.push(Loch { blatt: n, x: [x[q[0]], x[q[2]]], y: [y[q[1]], y[q[3]]], tuer: None, tor: false });
            }
        }
    }
    v
}

/// the inside of a wing: its number, half its breadth, half its depth within its fronts, from .. to (over the building's floor); (a round
/// one, rooms in the roof) within which planes besides (picture: their normals outwards, how far)
struct Kiste {
    trakt: usize,
    a: f32,
    b: f32,
    von: f32,
    bis: f32,
    dach: Vec<(V, f32)>,
}

/// the insides of a building's wings
pub struct Innenraum(Vec<Kiste>);

impl Innenraum {
    pub fn von(bl: &Blaetter) -> Innenraum {
        let a = &bl.w.a;
        let voll = |(k, t): &(usize, &landstrich::typen::Trakt)| {
            // (one with rooms, with walls all round)
            t.geschosse > 0 && (a.raeume.iter().any(|r| r.trakt as usize == *k) || bl.v.iter().filter(|b| b.t.trakt as usize == *k && b.t.rolle == Rolle::Aussen && b.e.n[1].abs() < 0.3 && { let v = b.t.erste as usize; a.fuell[v..v + b.t.nu() * b.t.nv()].iter().any(|f| *f != Fuell::Leer) }).count() >= if t.hat(merkmal::RUND) { 1 } else { 3 })
        };
        let mut v = Vec::new();
        for (k, t) in bl.w.trakte.iter().enumerate().filter(voll) {
            let (halb, traufe) = ([0.5 * t.breit - 0.04, 0.5 * t.tief - 0.04], t.traufe() - 0.22);
            // (a round one: within its walls' planes)
            let waende = if t.hat(merkmal::RUND) { bl.v.iter().filter(|b| b.t.trakt as usize == k && b.t.rolle == Rolle::Aussen && b.e.n[1].abs() < 0.3).map(|b| (b.e.n, punkt(b.e.n, b.e.o) - 0.04)).collect() } else { Vec::new() };
            v.push(Kiste { trakt: k, a: halb[0], b: halb[1], von: t.ab + 0.02, bis: traufe, dach: waende });
            // (with rooms under its roof)
            let bis = a.raeume.iter().filter(|r| r.trakt as usize == k).fold(0.0f32, |h, r| h.max(r.oben));
            if bis > traufe + 0.8 && !t.hat(merkmal::RUND) {
                let dach: Vec<(V, f32)> = bl.v.iter().filter(|b| b.t.trakt as usize == k && b.t.rolle == Rolle::Dach && b.e.n[1] > 0.1).map(|b| (b.e.n, punkt(b.e.n, b.e.o) - b.t.dick[0] - b.t.dick[1] - 0.05)).collect();
                if !dach.is_empty() {
                    v.push(Kiste { trakt: k, a: halb[0], b: halb[1], von: traufe, bis, dach });
                }
            }
        }
        Innenraum(v)
    }

    /// (`--dachplan`)
    pub fn zeigen(&self) -> alloc::string::String {
        self.0.iter().map(|k| alloc::format!("    innen: Trakt {} halb {:.2} x {:.2}, {:.2} .. {:.2}, {} Ebenen\n", k.trakt, k.a, k.b, k.von, k.bis, k.dach.len())).collect()
    }

    /// is a place of the picture inside of a wing other than this one
    pub fn drin(&self, bl: &Blaetter, eigen: u8, p: V) -> bool {
        let q = minus(p, bl.null);
        self.0.iter().any(|k| {
            let t = &bl.w.trakte[k.trakt];
            let (u, v) = t.innen(q[0], q[2]);
            k.trakt != eigen as usize && q[1] > k.von && q[1] < k.bis + 0.2 && k.dach.iter().all(|d| punkt(d.0, p) < d.1) && if t.hat(merkmal::RUND) { let r = k.a.min(k.b); u * u + v * v < r * r } else { u.abs() < k.a && v.abs() < k.b }
        })
    }

    /// what of a flat piece of one wing lies in no other one
    pub fn ohne(&self, bl: &Blaetter, eigen: u8, p: &[V]) -> Vec<Vec<V>> {
        let mut v = alloc::vec![p.iter().map(|p| Ecke { p: *p, n: [0.0; 3], uv: [0.0; 2] }).collect::<Vec<_>>()];
        for k in self.0.iter().filter(|k| k.trakt != eigen as usize && (!k.dach.is_empty() || !bl.w.trakte[k.trakt].hat(merkmal::RUND))) {
            k.heraus(bl, &mut v, 0.0);
        }
        v.into_iter().map(|v| v.into_iter().map(|e| e.p).collect()).collect()
    }
}

impl Innenraum {
    /// a convex piece of a wall before which another wing may stand: what of it lies before no other wing's rooms, what does.  (The other
    /// one's own walls count as wall, as thick as they are)
    pub fn vor_der_wand(&self, bl: &Blaetter, b: &Blatt, p: &[P2]) -> (Vec<Vec<P2>>, Vec<Vec<P2>>) {
        // (they are looked for a hand's breadth before the wall)
        let vor = 0.25;
        let dick = b.t.dick[0] + b.t.dick[1] - 0.06;
        let mut frei = alloc::vec![p.iter().map(|p| Ecke { p: b.e.p(p[0], p[1], vor), n: [0.0; 3], uv: [0.0; 2] }).collect::<Vec<_>>()];
        let mut drin: Vec<Vec<Ecke>> = Vec::new();
        for k in self.0.iter().filter(|k| k.trakt != b.t.trakt as usize) {
            let t = &bl.w.trakte[k.trakt];
            let rund = t.hat(merkmal::RUND);
            if rund && k.dach.is_empty() {
                continue;
            }
            // (two that lie askew, an engine shed's halls: both walls end where their faces cross)
            let schraeg = !rund && { let c = (t.hin.0 * b.e.n[0] + t.hin.1 * b.e.n[2]).abs(); c > 0.06 && c < 0.998 };
            let weg = if schraeg { b.e.n.map(|v| -v * vor) } else { [0.0; 3] };
            // (its walls along this one do not matter: whether it ends right before it or a hand's breadth farther)
            let quer = |n: V| if punkt(n, b.e.n).abs() < 0.8 { dick } else if schraeg { 0.0 } else { -0.5 };
            let (na, nb) = (quer([-t.hin.1, 0.0, t.hin.0]), quer([t.hin.0, 0.0, t.hin.1]));
            let o = |p: V| { let d = minus(plus(p, weg), bl.null); let (u, v) = t.innen(d[0], d[2]); [u, v, d[1]] };
            let (a, c) = if rund { (k.a + 1.0, k.b + 1.0) } else { (k.a - na, k.b - nb) };
            let seiten: [&dyn Fn(V) -> f32; 6] = [&|p| o(p)[0] + a, &|p| a - o(p)[0], &|p| o(p)[1] + c, &|p| c - o(p)[1], &|p| o(p)[2] - k.von, &|p| k.bis - o(p)[2]];
            let dach: Vec<alloc::boxed::Box<dyn Fn(V) -> f32 + '_>> = k.dach.iter().map(|d| {
                let zu = if rund { quer(d.0) } else { 0.0 };
                alloc::boxed::Box::new(move |p: V| d.1 - zu - punkt(d.0, plus(p, weg))) as alloc::boxed::Box<dyn Fn(V) -> f32>
            }).collect();
            let mut alle: Vec<&dyn Fn(V) -> f32> = seiten.to_vec();
            alle.extend(dach.iter().map(|d| &**d));
            drin.append(&mut heraus_mit(&mut frei, &alle));
        }
        let flach = |v: Vec<Vec<Ecke>>| v.into_iter().map(|v| v.into_iter().map(|e| { let d = minus(e.p, b.e.o); [punkt(d, b.e.u), punkt(d, b.e.v)] }).collect()).collect();
        (flach(frei), flach(drin))
    }
}

impl Kiste {
    /// takes what lies in it (so far from its walls) out of the polygons
    fn heraus(&self, bl: &Blaetter, v: &mut Vec<Vec<Ecke>>, tief: f32) -> bool {
        let t = &bl.w.trakte[self.trakt];
        let o = |p: V| { let d = minus(p, bl.null); let (u, v) = t.innen(d[0], d[2]); [u, v, d[1]] };
        let (a, b) = (self.a - tief, self.b - tief);
        let seiten: [&dyn Fn(V) -> f32; 6] = [&|p| o(p)[0] + a, &|p| a - o(p)[0], &|p| o(p)[1] + b, &|p| b - o(p)[1], &|p| o(p)[2] - self.von, &|p| self.bis - o(p)[2]];
        let dach: Vec<alloc::boxed::Box<dyn Fn(V) -> f32 + '_>> = self.dach.iter().map(|d| alloc::boxed::Box::new(move |p: V| d.1 - punkt(d.0, p)) as alloc::boxed::Box<dyn Fn(V) -> f32>).collect();
        let mut alle: Vec<&dyn Fn(V) -> f32> = seiten.to_vec();
        alle.extend(dach.iter().map(|d| &**d));
        heraus(v, &alle)
    }
}

#[derive(Clone, Copy)]
struct Ecke {
    p: V,
    n: V,
    uv: P2,
}

/// a polygon parted by a plane: what lies where `d` is positive, the rest
fn teilen(v: &[Ecke], d: &dyn Fn(V) -> f32) -> (Vec<Ecke>, Vec<Ecke>) {
    let (mut a, mut b) = (Vec::with_capacity(v.len() + 1), Vec::with_capacity(v.len() + 1));
    for i in 0..v.len() {
        let (p, q) = (&v[i], &v[(i + 1) % v.len()]);
        let (u, w) = (d(p.p), d(q.p));
        if u >= 0.0 { a.push(*p) } else { b.push(*p) }
        if (u >= 0.0) != (w >= 0.0) {
            let t = u / (u - w);
            let m = |a: V, b: V| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
            let e = Ecke { p: m(p.p, q.p), n: m(p.n, q.n), uv: [p.uv[0] + (q.uv[0] - p.uv[0]) * t, p.uv[1] + (q.uv[1] - p.uv[1]) * t] };
            a.push(e);
            b.push(e);
        }
    }
    (a, b)
}

fn gross(v: &[Ecke]) -> bool {
    v.len() > 2 && (1..v.len() - 1).any(|k| { let n = kreuz(minus(v[k].p, v[0].p), minus(v[k + 1].p, v[0].p)); punkt(n, n) > 1e-9 })
}

/// takes what is on the inside of all these planes out of the polygons; did it find any
fn heraus(alle: &mut Vec<Vec<Ecke>>, ebenen: &[&dyn Fn(V) -> f32]) -> bool {
    !heraus_mit(alle, ebenen).is_empty()
}

/// the same -> what was taken
fn heraus_mit(alle: &mut Vec<Vec<Ecke>>, ebenen: &[&dyn Fn(V) -> f32]) -> Vec<Vec<Ecke>> {
    let mut neu = Vec::new();
    let mut weg = Vec::new();
    for v in alle.iter() {
        let (mut rest, mut aussen) = (v.clone(), Vec::new());
        for d in ebenen {
            let (a, b) = teilen(&rest, *d);
            if gross(&b) {
                aussen.push(b);
            }
            rest = a;
            if !gross(&rest) {
                rest.clear();
                break;
            }
        }
        if rest.is_empty() {
            neu.push(v.clone());
        } else {
            weg.push(rest);
            neu.append(&mut aussen);
        }
    }
    if !weg.is_empty() {
        *alle = neu;
    }
    weg
}

/// where the plan has no wall between two rooms though a wing's front has one there: a sheet, a convex piece of it
fn durchblicke(bl: &Blaetter) -> Vec<(usize, Vec<P2>)> {
    let w = bl.w;
    let raum = |p: V, ohne: Option<usize>| {
        let q = minus(p, bl.null);
        w.a.raeume.iter().any(|r| Some(r.trakt as usize) != ohne && { let (u, v) = w.trakte[r.trakt as usize].innen(q[0], q[2]); u > r.von.0 - 0.1 && u < r.bis.0 + 0.1 && v > r.von.1 - 0.1 && v < r.bis.1 + 0.1 && q[1] > r.unten - 0.05 && q[1] < r.oben + 0.05 })
            // (a round wing's room is a square of its plan)
            || w.trakte.iter().enumerate().any(|(k, t)| t.hat(merkmal::RUND) && Some(k) != ohne && { let (u, v) = t.innen(q[0], q[2]); let r = 0.5 * t.breit.min(t.tief) - 0.3; u * u + v * v < r * r && w.a.raeume.iter().any(|r| r.trakt as usize == k && q[1] > r.unten - 0.05 && q[1] < r.oben + 0.05) })
    };
    let mut aus = Vec::new();
    for (n, b) in bl.v.iter().enumerate().filter(|b| b.1.t.rolle == Rolle::Aussen && b.1.e.n[1].abs() < 0.3) {
        // (before a mill's wall that leans inwards is still the square its own room is counted as)
        let eigen = Some(b.t.trakt as usize).filter(|k| w.trakte[*k].hat(merkmal::RUND));
        let boegen: Vec<&Vec<P2>> = b.boegen.iter().filter(|g| g.durch).map(|g| &g.umriss).collect();
        aus.extend(boegen.iter().map(|g| (n, (*g).clone())));
        let (nu, nv) = (b.t.nu(), b.t.nv());
        let (x, y) = (w.a.linien_x(&b.t), w.a.linien_y(&b.t));
        let dick = b.t.dick[0] + b.t.dick[1];
        let spanne = |g: &[P2], c: usize| g.iter().fold((f32::MAX, f32::MIN), |q, p| (q.0.min(p[c]), q.1.max(p[c])));
        let mut frei: Vec<bool> = (0..nu * nv).map(|k| {
            let m = w.a.mitte(&b.t, k % nu, k / nu);
            w.a.fuell[b.t.nr(k % nu, k / nu)] == Fuell::Leer
                && !boegen.iter().any(|g| { let (a, h) = (spanne(g, 0), spanne(g, 1)); m[0] > a.0 && m[0] < a.1 && m[1] > h.0 && m[1] < h.1 })
                && raum(b.e.p(m[0], m[1], 0.40), eigen) && raum(b.e.p(m[0], m[1], -dick - 0.30), None)
        }).collect();
        for k in 0..nu * nv {
            if !frei[k] {
                continue;
            }
            let (i, j) = (k % nu, k / nu);
            let e = (i..nu).find(|q| !frei[j * nu + q]).unwrap_or(nu);
            let o = (j + 1..nv).find(|q| !(i..e).all(|m| frei[q * nu + m])).unwrap_or(nv);
            for q in j..o {
                frei[q * nu + i..q * nu + e].fill(false);
            }
            aus.push((n, alloc::vec![[x[i], y[j]], [x[e], y[j]], [x[e], y[o]], [x[i], y[o]]]));
        }
    }
    aus
}

/// where another wing's wall stands in the same place, a bay flush with the side of its house: which parts of this one are only a second time what that one
/// is (its face lies a little farther out, or it comes first)
pub fn doppelt(bl: &Blaetter, b: &Blatt) -> Vec<[f32; 4]> {
    if b.t.rolle != Rolle::Aussen || bl.w.trakte.len() < 2 {
        return Vec::new();
    }
    bl.v.iter().filter(|q| q.t.trakt != b.t.trakt && q.t.rolle == Rolle::Aussen && q.e.n[1].abs() < 0.3 && punkt(q.e.n, b.e.n) > 0.998).filter_map(|q| {
        let d = minus(q.e.o, b.e.o);
        let vor = punkt(d, b.e.n);
        if vor > 0.30 || vor < -0.004 || vor < 0.004 && q.t.erste > b.t.erste {
            return None;
        }
        let (x, y) = (punkt(d, b.e.u), punkt(d, b.e.v));
        let t = &bl.w.trakte[q.t.trakt as usize];
        let oben = q.l[1].min(t.traufe() + bl.null[1] - q.e.o[1]);
        let k = [x.max(0.0), (x + q.l[0]).min(b.l[0]), y.max(0.0), (y + oben).min(b.l[1])];
        (k[1] - k[0] > 0.3 && k[3] - k[2] > 0.3).then_some([if x < 0.05 { -1.0 } else { k[0] }, if x + q.l[0] > b.l[0] - 0.05 { b.l[0] + 1.0 } else { k[1] }, if y < 0.05 { -1.0 } else { k[2] }, k[3]])
    }).collect()
}

/// the front with its ways in: what is left of a face comes after all the others, the face itself has no size any more (its place in the list stays: Koerper)
pub fn oeffnen(teile: &mut [(Stoff, Netz)], bl: &Blaetter, loecher: &[Loch], innen: &Innenraum) {
    let frei: Vec<(usize, Vec<P2>, [f32; 4])> = durchblicke(bl).into_iter().map(|(n, g)| { let q = g.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |q, p| [q[0].min(p[0]), q[1].max(p[0]), q[2].min(p[1]), q[3].max(p[1])]); (n, g, q) }).collect();
    let zweimal: Vec<(usize, [f32; 4])> = bl.v.iter().enumerate().flat_map(|(n, b)| doppelt(bl, b).into_iter().map(move |k| (n, k))).collect();
    for (stoff, m) in teile {
        for i in (0..m.3.len()).step_by(3) {
            let e = [m.3[i] as usize, m.3[i + 1] as usize, m.3[i + 2] as usize];
            let p = e.map(|k| m.0[k]);
            let mut v = alloc::vec![[0, 1, 2].map(|k| Ecke { p: p[k], n: m.1[e[k]], uv: m.2[e[k]] }).to_vec()];
            let mut anders = false;
            for l in loecher {
                let b = &bl.v[l.blatt];
                let q = p.map(|p| { let d = minus(p, b.e.o); [punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n)] });
                let spanne = |c: usize| (q[0][c].min(q[1][c]).min(q[2][c]), q[0][c].max(q[1][c]).max(q[2][c]));
                let (x, y, z) = (spanne(0), spanne(1), spanne(2));
                // (its frame, its ledges stand a little before the wall)
                if l.tor && *stoff == super::stoffe::TAFEL && z.0 > 0.0 && z.1 < 0.06 {
                    continue;
                }
                if z.0 < -0.45 || z.1 > 0.22 || x.1 <= l.x[0] || x.0 >= l.x[1] || y.1 <= l.y[0] || y.0 >= l.y[1] {
                    continue;
                }
                let (u, w) = (|p: V| punkt(minus(p, b.e.o), b.e.u), |p: V| punkt(minus(p, b.e.o), b.e.v));
                anders |= heraus(&mut v, &[&|p| u(p) - l.x[0], &|p| l.x[1] - u(p), &|p| w(p) - l.y[0], &|p| l.y[1] - w(p)]);
            }
            // ---- one of two walls in the same place: the other one's windows would look at it
            if !zweimal.is_empty() {
                let mitte = [0, 1, 2].map(|c| (p[0][c] + p[1][c] + p[2][c]) / 3.0);
                let g = einheit(kreuz(minus(p[1], p[0]), minus(p[2], p[0])));
                let g = if punkt(g, m.1[e[0]]) < 0.0 { g.map(|v| -v) } else { g };
                for (n, k) in zweimal.iter().filter(|q| punkt(g, bl.v[q.0].e.n) > 0.9 && bl.zu(mitte, g) == Some(q.0)) {
                    let b = &bl.v[*n];
                    let (u, w) = (|p: V| punkt(minus(p, b.e.o), b.e.u), |p: V| punkt(minus(p, b.e.o), b.e.v));
                    anders |= heraus(&mut v, &[&|p| u(p) - k[0], &|p| k[1] - u(p), &|p| w(p) - k[2], &|p| k[3] - w(p)]);
                }
            }
            // ---- between two rooms
            for (n, g, s) in &frei {
                let b = &bl.v[*n];
                let q = p.map(|p| { let d = minus(p, b.e.o); [punkt(d, b.e.u), punkt(d, b.e.v), punkt(d, b.e.n)] });
                let spanne = |c: usize| (q[0][c].min(q[1][c]).min(q[2][c]), q[0][c].max(q[1][c]).max(q[2][c]));
                let (x, y, z) = (spanne(0), spanne(1), spanne(2));
                if z.0 < -0.45 || z.1 > 0.30 || x.1 <= s[0] || x.0 >= s[1] || y.1 <= s[2] || y.0 >= s[3] {
                    continue;
                }
                let kanten: Vec<alloc::boxed::Box<dyn Fn(V) -> f32 + '_>> = (0..g.len()).map(|k| {
                    let (a, e) = (g[k], g[(k + 1) % g.len()]);
                    let (dx, dy) = (e[0] - a[0], e[1] - a[1]);
                    let l = landstrich::math::sqrt(dx * dx + dy * dy).max(1e-4);
                    alloc::boxed::Box::new(move |p: V| { let d = minus(p, b.e.o); (dx * (punkt(d, b.e.v) - a[1]) - dy * (punkt(d, b.e.u) - a[0])) / l }) as alloc::boxed::Box<dyn Fn(V) -> f32>
                }).collect();
                let alle: Vec<&dyn Fn(V) -> f32> = kanten.iter().map(|k| &**k).collect();
                anders |= heraus(&mut v, &alle);
            }
            // ---- inside of another wing
            for k in &innen.0 {
                let t = &bl.w.trakte[k.trakt];
                if t.hat(merkmal::RUND) && k.dach.is_empty() {
                    continue;
                }
                let q = p.map(|p| { let d = minus(p, bl.null); let (u, v) = t.innen(d[0], d[2]); [u, v, d[1]] });
                let spanne = |c: usize| (q[0][c].min(q[1][c]).min(q[2][c]), q[0][c].max(q[1][c]).max(q[2][c]));
                let (x, z, y) = (spanne(0), spanne(1), spanne(2));
                if x.1 <= -k.a || x.0 >= k.a || z.1 <= -k.b || z.0 >= k.b || y.1 <= k.von || y.0 >= k.bis {
                    continue;
                }
                let mitte = [0, 1, 2].map(|c| (p[0][c] + p[1][c] + p[2][c]) / 3.0);
                let g = einheit(kreuz(minus(p[1], p[0]), minus(p[2], p[0])));
                let g = if punkt(g, m.1[e[0]]) < 0.0 { g.map(|v| -v) } else { g };
                let o = |p: V| { let d = minus(p, bl.null); let (u, v) = t.innen(d[0], d[2]); [u, v, d[1]] };
                // (panes, gutters, ledges are of no sheet: another wing's where they are deeper in it than its own walls)
                // (the underside of one that stands on this one: of no sheet, whichever is next to it)
                let fuss = g[1] < -0.9 && bl.w.trakte.iter().enumerate().any(|(n, q)| n != k.trakt && q.ab > 2.0 && { let d = minus(mitte, bl.null); let (u, v) = q.innen(d[0], d[2]); (d[1] - q.ab).abs() < 0.4 && u.abs() < 0.5 * q.breit + 0.5 && v.abs() < 0.5 * q.tief + 0.5 });
                let tief = match bl.zu(mitte, g).filter(|_| !fuss) { Some(n) if bl.v[n].t.trakt as usize == k.trakt || k.bis > t.traufe() && bl.v[n].t.rolle == Rolle::Kamin => continue, Some(_) => 0.0, None => 0.45 };
                let m = o(mitte);
                if tief > 0.0 && (m[0].abs() > k.a - tief || m[1].abs() > k.b - tief) {
                    continue;
                }
                anders |= k.heraus(bl, &mut v, tief);
            }
            if !anders {
                continue;
            }
            (m.3[i + 1], m.3[i + 2]) = (m.3[i], m.3[i]);
            for q in v {
                let o = m.0.len() as u32;
                for e in &q {
                    m.0.push(e.p);
                    m.1.push(e.n);
                    m.2.push(e.uv);
                }
                for c in 1..q.len() as u32 - 1 {
                    m.3.extend([o, o + c, o + c + 1]);
                }
            }
        }
    }
}

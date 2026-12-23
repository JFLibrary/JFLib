// bild_land/haeuser/flaechen -- the ground of a place: polygons of any shape cut into triangles, these along a grid, laid on the land
//
//   zerlegen   a polygon without holes, its corners in any turn, into triangles
//   Netzboden  the land's height at the grid's points: a face between them bends as the grid does, so that nothing gapes where two grounds meet
//   legen      a polygon as a mesh on it
//
// Two grids: a coarse one for the view from afar and from the air, a fine one for the ground itself near by.  A later ground lies over an
// earlier one by a finger's breadth (`Schichten`).

use alloc::vec;
use alloc::vec::Vec;

use landstrich::typen::{Bestand, Flaeche, Grund, P};
use landstrich::Landstrich;

use super::form::wurzel;
use super::stoffe;
use crate::bild_land::Stoff;
use crate::bild_weite::Netz;

fn kreuz(a: P, b: P, c: P) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// a polygon as triangles (its corners' numbers)
pub fn zerlegen(p: &[P]) -> Vec<[u16; 3]> {
    let mut v: Vec<u16> = Vec::with_capacity(p.len());
    for i in 0..p.len().min(u16::MAX as usize) {
        // (twice the same corner says nothing)
        if let Some(&l) = v.last() && (p[l as usize].0 - p[i].0).abs() + (p[l as usize].1 - p[i].1).abs() < 0.01 {
            continue;
        }
        v.push(i as u16);
    }
    while v.len() > 1 && (p[v[0] as usize].0 - p[v[v.len() - 1] as usize].0).abs() + (p[v[0] as usize].1 - p[v[v.len() - 1] as usize].1).abs() < 0.01 {
        v.pop();
    }
    let mut out = Vec::with_capacity(v.len().saturating_sub(2));
    if v.len() < 3 {
        return out;
    }
    let q = |i: u16| p[i as usize];
    let flaeche: f32 = (0..v.len()).map(|i| { let (a, b) = (q(v[i]), q(v[(i + 1) % v.len()])); a.0 * b.1 - b.0 * a.1 }).sum();
    if flaeche < 0.0 {
        v.reverse();
    }
    let mut i = 0;
    let mut ohne = 0;
    while v.len() > 3 {
        let n = v.len();
        i %= n;
        let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
        let k = kreuz(q(a), q(b), q(c));
        // (an ear: it bends inwards here and no other corner lies in it)
        let ohr = k > 1e-5 && !v.iter().any(|&w| w != a && w != b && w != c && { let w = q(w); kreuz(q(a), q(b), w) >= -1e-6 && kreuz(q(b), q(c), w) >= -1e-6 && kreuz(q(c), q(a), w) >= -1e-6 && w != q(a) && w != q(b) && w != q(c) });
        if ohr || (k.abs() <= 1e-5) || ohne > n {
            if ohr || ohne > n && k > 0.0 {
                out.push([a, b, c]);
            }
            v.remove(i);
            ohne = 0;
            // (go on two further: slivers do not gather at one corner)
            i += 1;
        } else {
            i += 1;
            ohne += 1;
        }
    }
    out.push([v[0], v[1], v[2]]);
    out
}

/// which of a place's grounds lies over which: 0 the lowest
pub fn schichten(b: &Bestand) -> Vec<u8> {
    let kasten: Vec<[f32; 4]> = b.flaechen.iter().map(|f| landstrich::geo::kasten(&f.ecken)).collect();
    let mut s = vec![0u8; b.flaechen.len()];
    // (an index of 60 m)
    const JE: f32 = 60.0;
    let mut korb: alloc::collections::BTreeMap<(i32, i32), Vec<u32>> = Default::default();
    let zelle = |v: f32| landstrich::noise::floor_i(v / JE);
    for (n, f) in b.flaechen.iter().enumerate() {
        let k = kasten[n];
        let m = landstrich::geo::mitte(&f.ecken);
        let mut hoch = 0;
        for z in zelle(k[1])..=zelle(k[3]) {
            for x in zelle(k[0])..=zelle(k[2]) {
                let v = korb.entry((x, z)).or_default();
                for &o in v.iter() {
                    let (g, l) = (&b.flaechen[o as usize], kasten[o as usize]);
                    if s[o as usize] < hoch || l[0] > k[2] || l[2] < k[0] || l[1] > k[3] || l[3] < k[1] {
                        continue;
                    }
                    // (they overlap: a corner of one or its middle in the other)
                    let drin = |p: &[P], q: P| landstrich::siedlung::geo::drin(p, q);
                    if drin(&g.ecken, m) || f.ecken.iter().any(|e| drin(&g.ecken, (e.0 + 0.05 * (m.0 - e.0), e.1 + 0.05 * (m.1 - e.1)))) || g.ecken.iter().any(|e| drin(&f.ecken, *e)) {
                        hoch = s[o as usize] + 1;
                    }
                }
                v.push(n as u32);
            }
        }
        s[n] = hoch.min(7);
    }
    s
}

/// heights on a grid about a square's corner, asked for once each
pub struct Netzboden<'a> {
    pub x0: f64,
    pub z0: f64,
    pub je: f32,
    n: usize,
    h: Vec<f32>,
    f: &'a dyn Fn(f64, f64) -> f32,
}

impl<'a> Netzboden<'a> {
    /// from (x0, z0) on, `seite` m wide; a rim of one more on every side
    pub fn neu(x0: f64, z0: f64, seite: f32, je: f32, f: &'a dyn Fn(f64, f64) -> f32) -> Netzboden<'a> {
        let n = (seite / je + 0.5) as usize + 3;
        Netzboden { x0, z0, je, n, h: vec![f32::NAN; n * n], f }
    }

    #[inline]
    pub fn an(&mut self, i: i32, k: i32) -> f32 {
        let (a, b) = ((i + 1).clamp(0, self.n as i32 - 1) as usize, (k + 1).clamp(0, self.n as i32 - 1) as usize);
        let v = self.h[b * self.n + a];
        if !v.is_nan() {
            return v;
        }
        let v = (self.f)(self.x0 + (a as f64 - 1.0) * self.je as f64, self.z0 + (b as f64 - 1.0) * self.je as f64);
        self.h[b * self.n + a] = v;
        v
    }

    /// (from the corner) within the block of `g` squares a side from (i, k) on, as its two triangles lie
    #[inline]
    pub fn hoehe(&mut self, i: i32, k: i32, g: i32, x: f32, z: f32) -> f32 {
        let je = self.je * g as f32;
        let (s, t) = (((x - i as f32 * self.je) / je).clamp(0.0, 1.0), ((z - k as f32 * self.je) / je).clamp(0.0, 1.0));
        let (a, b, c, d) = (self.an(i, k), self.an(i + g, k), self.an(i, k + g), self.an(i + g, k + g));
        if s + t <= 1.0 { a + (b - a) * s + (c - a) * t } else { d + (c - d) * (1.0 - s) + (b - d) * (1.0 - t) }
    }

    /// is a block so even that it may lie there as one: no point of the grid in it more than `um` beside its two triangles
    fn eben(&mut self, i: i32, k: i32, g: i32, um: f32) -> bool {
        (0..=g).all(|b| (0..=g).all(|a| { let h = self.hoehe(i, k, g, (i + a) as f32 * self.je, (k + b) as f32 * self.je); (h - self.an(i + a, k + b)).abs() < um }))
    }

    pub fn normale(&mut self, i: i32, k: i32, g: i32) -> [f32; 3] {
        if g > 1 {
            let (a, b, c, d) = (self.an(i, k), self.an(i + g, k), self.an(i, k + g), self.an(i + g, k + g));
            return super::form::einheit([0.5 * (a + c - b - d), self.je * g as f32, 0.5 * (a + b - c - d)]);
        }
        let (dx, dz) = (self.an(i - 1, k) - self.an(i + 1, k), self.an(i, k - 1) - self.an(i, k + 1));
        super::form::einheit([dx, 2.0 * self.je, dz])
    }
}

/// a convex piece cut at a line of the grid: what lies at or over (`z` > 0) or under it
fn schnitt(p: &[P], achse: usize, grenze: f32, z: f32, out: &mut Vec<P>) {
    out.clear();
    let v = |q: P| ((if achse == 0 { q.0 } else { q.1 }) - grenze) * z;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (v(a), v(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let t = da / (da - db);
            let mut m = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            if achse == 0 { m.0 = grenze } else { m.1 = grenze }
            out.push(m);
        }
    }
}

/// the same at a square's diagonal, x + z = `grenze`
fn schnitt_schraeg(p: &[P], grenze: f32, z: f32, out: &mut Vec<P>) {
    out.clear();
    let v = |q: P| (q.0 + q.1 - grenze) * z;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (v(a), v(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            let t = da / (da - db);
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
}

/// a ground's texture: from its place to the picture
#[derive(Clone, Copy)]
pub struct Lage {
    /// where it begins (from the square's corner), along which way, what a metre is
    pub o: P,
    pub u: P,
    pub mal: f32,
    /// the one place of the picture all of it has (a colour of farben.rs)
    pub fest: Option<[f32; 2]>,
}

/// a polygon (about the square's corner) as a mesh about `um` (the square's middle from its corner), `hub` over the grid, as far as it lies in
/// the square of `seite` m
#[allow(clippy::too_many_arguments)]
pub fn legen(m: &mut Netz, b: &mut Netzboden, p: &[P], hub: f32, lage: Lage, seite: f32, um: f32) {
    legen_wo(m, b, p, hub, lage, seite, um, &mut |_, _| true);
}

/// so many squares a side a block has at the most
const BLOCK: i32 = 4;

/// the same only in those of the grid's squares that `gut` lets through.  Where the ground is even the squares of a block lie there as one; that
/// depends on the ground alone, so that what lies over another lies over it everywhere
#[allow(clippy::too_many_arguments)]
pub fn legen_wo(m: &mut Netz, b: &mut Netzboden, p: &[P], hub: f32, lage: Lage, seite: f32, um: f32, gut: &mut dyn FnMut(i32, i32) -> bool) {
    let je = b.je;
    let n = (seite / je + 0.5) as i32;
    let ab = |v: f32| landstrich::noise::floor_i(v / (je * BLOCK as f32)).max(0) * BLOCK;
    let mut l = Leger { m, b, hub, lage, um, n, gut };
    let (mut a, mut c) = (Vec::with_capacity(12), Vec::with_capacity(12));
    // (a convex one as it is, most lots are; others in triangles)
    let stuecke: Vec<Vec<P>> = if konvex(p) { vec![p.to_vec()] } else { zerlegen(p).into_iter().map(|t| t.map(|i| p[i as usize]).to_vec()).collect() };
    for t in stuecke {
        let (x0, x1) = t.iter().fold((f32::MAX, f32::MIN), |(u, v), q| (u.min(q.0), v.max(q.0)));
        let mut i = ab(x0);
        while i < n && i as f32 * je <= x1 {
            schnitt(&t, 0, i as f32 * je, 1.0, &mut a);
            schnitt(&a, 0, (i + BLOCK).min(n) as f32 * je, -1.0, &mut c);
            if c.len() >= 3 {
                let (z0, z1) = c.iter().fold((f32::MAX, f32::MIN), |(u, v), q| (u.min(q.1), v.max(q.1)));
                let mut k = ab(z0);
                while k < n && k as f32 * je <= z1 {
                    l.block(&c, i, k, BLOCK);
                    k += BLOCK;
                }
            }
            i += BLOCK;
        }
    }
}

/// has it no corner that looks inwards (and none too many)
fn konvex(p: &[P]) -> bool {
    let n = p.len();
    if !(3..=10).contains(&n) {
        return false;
    }
    let (mut links, mut rechts, mut wende) = (false, false, 0);
    for i in 0..n {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        let k = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        links |= k > 1e-3;
        rechts |= k < -1e-3;
        // (once round, not twice)
        wende += ((b.0 >= a.0) != (c.0 >= b.0)) as i32;
    }
    links != rechts && wende <= 2
}

struct Leger<'a, 'b, 'c> {
    m: &'a mut Netz,
    b: &'a mut Netzboden<'b>,
    hub: f32,
    lage: Lage,
    um: f32,
    n: i32,
    gut: &'c mut dyn FnMut(i32, i32) -> bool,
}

impl Leger<'_, '_, '_> {
    /// what of a convex piece lies in a block
    fn block(&mut self, p: &[P], i: i32, k: i32, g: i32) {
        if i >= self.n || k >= self.n {
            return;
        }
        let je = self.b.je;
        let mut e: Vec<P> = Vec::with_capacity(12);
        {
            let (mut a, mut c, mut d) = (Vec::with_capacity(12), Vec::with_capacity(12), Vec::with_capacity(12));
            schnitt(p, 0, i as f32 * je, 1.0, &mut a);
            schnitt(&a, 0, (i + g).min(self.n) as f32 * je, -1.0, &mut c);
            schnitt(&c, 1, k as f32 * je, 1.0, &mut d);
            schnitt(&d, 1, (k + g).min(self.n) as f32 * je, -1.0, &mut e);
        }
        if e.len() < 3 {
            return;
        }
        // (near by 1 cm, from afar 3: all the layers have the same blocks, what lies over another keeps its distance)
        let genau = 1.2e-3 * je;
        if g > 1 && (i + g > self.n || k + g > self.n || !self.b.eben(i, k, g, genau) || !(0..g).all(|q| (0..g).all(|r| (self.gut)(i + r, k + q)))) {
            let h = g / 2;
            for (q, r) in [(0, 0), (h, 0), (0, h), (h, h)] {
                self.block(&e, i + q, k + r, h);
            }
            return;
        }
        if g == 1 && !(self.gut)(i, k) {
            return;
        }
        let nn = self.b.normale(i, k, g);
        // (it is bent: each of its two triangles by itself)
        let bogen = self.b.an(i, k) + self.b.an(i + g, k + g) - self.b.an(i + g, k) - self.b.an(i, k + g);
        if bogen.abs() > 5e-5 * je * je {
            let mut t = Vec::with_capacity(12);
            for z in [1.0, -1.0] {
                schnitt_schraeg(&e, (i + k + g) as f32 * je, z, &mut t);
                self.hin(&t, i, k, g, nn);
            }
        } else {
            self.hin(&e, i, k, g, nn);
        }
    }

    fn hin(&mut self, e: &[P], i: i32, k: i32, g: i32, nn: [f32; 3]) {
        if e.len() < 3 {
            return;
        }
        let (m, lage) = (&mut *self.m, &self.lage);
        let o = m.0.len() as u32;
        for q in e {
            m.0.push([q.0 - self.um, self.b.hoehe(i, k, g, q.0, q.1) + self.hub, q.1 - self.um]);
            m.1.push(nn);
            if let Some(f) = lage.fest {
                m.2.push(f);
                continue;
            }
            let (dx, dz) = (q.0 - lage.o.0, q.1 - lage.o.1);
            m.2.push([(dx * lage.u.0 + dz * lage.u.1) * lage.mal, (dz * lage.u.0 - dx * lage.u.1) * lage.mal]);
        }
        for j in 1..e.len() as u32 - 1 {
            m.3.extend([o, o + j, o + j + 1]);
        }
    }
}

/// the points of a grid (`je` m apart, `n` a side, half a step from its corner) that lie in a polygon
pub fn punkte(p: &[P], je: f32, n: usize, hin: &mut dyn FnMut(usize)) {
    let (z0, z1) = p.iter().fold((f32::MAX, f32::MIN), |(u, v), q| (u.min(q.1), v.max(q.1)));
    let ab = |v: f32| landstrich::noise::floor_i(v / je - 0.5) + 1;
    let mut x: Vec<f32> = Vec::with_capacity(8);
    for k in ab(z0).max(0)..ab(z1).min(n as i32) {
        let z = (k as f32 + 0.5) * je;
        x.clear();
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a.1 > z) != (b.1 > z) {
                x.push(a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1));
            }
        }
        x.sort_by(|a, b| a.total_cmp(b));
        for q in x.chunks_exact(2) {
            for i in ab(q[0]).max(0)..ab(q[1]).min(n as i32) {
                hin(k as usize * n + i as usize);
            }
        }
    }
}

/// what a ground is made of
pub fn belag(g: Grund) -> Stoff {
    match g {
        Grund::Rasen | Grund::Park | Grund::Spielplatz => stoffe::RASEN,
        Grund::Garten => stoffe::GARTEN,
        Grund::Nutzgarten => stoffe::NUTZGARTEN,
        Grund::Wiese | Grund::Obst | Grund::Brache => stoffe::WIESE,
        Grund::Sportplatz => stoffe::SPORT,
        Grund::Tennisplatz => stoffe::ASCHE,
        Grund::Friedhof => stoffe::FRIEDHOF,
        Grund::Pflaster => stoffe::PFLASTER,
        Grund::Asphalt | Grund::Parkplatz | Grund::Exerzierplatz => stoffe::ASPHALT,
        Grund::Hof | Grund::Lagerplatz => stoffe::ERDE,
        Grund::Kies => stoffe::KIES,
        Grund::Beton => stoffe::BETONPLATTE,
        Grund::Gleisschotter => stoffe::SCHOTTER,
        Grund::Teich => stoffe::WASSER,
        Grund::Becken => stoffe::BECKEN,
        Grund::Acker => stoffe::ACKER,
    }
}

/// near by it is the ground's own grass that shows
pub fn gruen(g: Grund) -> bool {
    matches!(g, Grund::Wiese | Grund::Obst | Grund::Brache)
}

/// the way of its longest side
pub fn richtung(p: &[P]) -> (P, P) {
    let mut best = (0.0f32, (0.0, 0.0), (1.0, 0.0));
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let d = (b.0 - a.0, b.1 - a.1);
        let l = wurzel(d.0 * d.0 + d.1 * d.1);
        if l > best.0 {
            best = (l, a, (d.0 / l, d.1 / l));
        }
    }
    (best.1, best.2)
}

/// does its picture lie along it (beds, rows, a pitch), or along the land
pub fn eigene_lage(g: Grund) -> bool {
    matches!(g, Grund::Nutzgarten | Grund::Acker | Grund::Sportplatz | Grund::Tennisplatz | Grund::Friedhof | Grund::Pflaster | Grund::Beton | Grund::Exerzierplatz | Grund::Becken)
}

/// what a place's ground is at (x, z) about its middle (the last one that lies there)
pub fn grund_an(l: &Landstrich, ort: usize, korb: &Flaechenkorb, x: f32, z: f32) -> Option<Grund> {
    let b = &l.orte[ort].bestand;
    korb.an(x, z).iter().rev().find(|&&n| landstrich::siedlung::geo::drin(&b.flaechen[n as usize].ecken, (x, z))).map(|&n| b.flaechen[n as usize].art)
}

/// a place's grounds by squares of 24 m
#[derive(Default)]
pub struct Flaechenkorb {
    x0: f32,
    z0: f32,
    nx: i32,
    nz: i32,
    ab: Vec<u32>,
    was: Vec<u32>,
}

const KORB: f32 = 24.0;

impl Flaechenkorb {
    pub fn neu(f: &[Flaeche]) -> Flaechenkorb {
        let mut k = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let kasten: Vec<[f32; 4]> = f.iter().map(|f| landstrich::geo::kasten(&f.ecken)).collect();
        for q in &kasten {
            k = [k[0].min(q[0]), k[1].min(q[1]), k[2].max(q[2]), k[3].max(q[3])];
        }
        if f.is_empty() {
            return Flaechenkorb::default();
        }
        let (nx, nz) = (((k[2] - k[0]) / KORB) as i32 + 1, ((k[3] - k[1]) / KORB) as i32 + 1);
        let i = |v: f32, o: f32, n: i32| (((v - o) / KORB) as i32).clamp(0, n - 1);
        let mut zahl = vec![0u32; (nx * nz) as usize + 1];
        let alle = |g: &mut dyn FnMut(usize, u32)| {
            for (n, q) in kasten.iter().enumerate() {
                for b in i(q[1], k[1], nz)..=i(q[3], k[1], nz) {
                    for a in i(q[0], k[0], nx)..=i(q[2], k[0], nx) {
                        g((b * nx + a) as usize, n as u32);
                    }
                }
            }
        };
        alle(&mut |k, _| zahl[k] += 1);
        let mut sum = 0;
        for z in &mut zahl {
            let n = *z;
            *z = sum;
            sum += n;
        }
        let ab = zahl.clone();
        let mut was = vec![0u32; sum as usize];
        alle(&mut |k, n| {
            was[zahl[k] as usize] = n;
            zahl[k] += 1;
        });
        Flaechenkorb { x0: k[0], z0: k[1], nx, nz, ab, was }
    }

    pub fn an(&self, x: f32, z: f32) -> &[u32] {
        let (a, b) = (landstrich::noise::floor_i((x - self.x0) / KORB), landstrich::noise::floor_i((z - self.z0) / KORB));
        if a < 0 || b < 0 || a >= self.nx || b >= self.nz {
            return &[];
        }
        let k = (b * self.nx + a) as usize;
        &self.was[self.ab[k] as usize..self.ab[k + 1] as usize]
    }
}

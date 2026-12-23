// bild_land/wege/belag -- surfaces: a line's own strip with its sides, the mouths where one ends on another, the paint where they meet
//
// Each twice: near by at its true height on the ground itself, from afar over the fields' sheets (Welt::fernlage says how much higher).

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::typen::Gassenart;
use physics::Vec3;

use super::linien::{links, plus, schneiden, weit, Art, Ecke, Linie, Muendung, Punkt, V2};
use super::stoffe::{self as st, lang, weite};
use crate::bild_land::haeuser::flaechen::zerlegen;
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

/// so far a street lies over the ground between the houses (wheels roll there: landstrich's GASSENHUB), a pavement over its street, a road's verge under it
pub const GASSENHUB: f64 = 0.10;
pub const BORDHOCH: f64 = 0.07;
const BANKETT_TIEF: f64 = 0.03;
/// paint over whatever lies there
const LACKHUB: f64 = 0.024;

/// what lays ways near by or for the view from afar
pub struct Leger<'a> {
    pub w: &'a Welt,
    pub wann: Wann,
}

/// a row of points across: where, how high, its place in the picture
pub type Reihe = Vec<(V2, f64, [f64; 2])>;

impl Leger<'_> {
    pub fn nah(&self) -> bool {
        self.wann == Wann::Nah
    }

    /// how high a point of a way lies (y NAN: on the ground)
    pub fn hoehe(&self, p: V2, y: f32, hub: f64) -> f64 {
        let h = if y.is_nan() { boden(self.w.l, p[0], p[1]) + GASSENHUB } else { y as f64 };
        h + hub + if self.nah() { 0.0 } else { self.w.fernlage(p[0], p[1]) }
    }

    /// rows of points as a sheet
    pub fn gitter(&self, b: &mut Bau, stoff: Stoff, r: &[Reihe]) {
        if r.len() < 2 {
            return;
        }
        let um = b.um;
        let n = r[0].len();
        let m = b.netz(stoff, self.wann);
        let o = m.0.len() as u32;
        let v = |i: usize, k: usize| { let q = &r[i][k]; Vec3::new(q.0[0] - um[0], q.1, q.0[1] - um[1]) };
        for i in 0..r.len() {
            for k in 0..n {
                let (a, c) = (v(i.saturating_sub(1), k), v((i + 1).min(r.len() - 1), k));
                let (d, e) = (v(i, k.saturating_sub(1)), v(i, (k + 1).min(n - 1)));
                let mut nn = (c - a).cross(e - d).normalize_or_zero();
                if nn.y < 0.0 {
                    nn = nn * -1.0;
                }
                if nn.y < 0.05 && nn.length() < 0.5 {
                    nn = Vec3::Y;
                }
                let p = v(i, k);
                m.0.push([p.x as f32, p.y as f32, p.z as f32]);
                m.1.push([nn.x as f32, nn.y as f32, nn.z as f32]);
                m.2.push([r[i][k].2[0] as f32, r[i][k].2[1] as f32]);
            }
        }
        let n = n as u32;
        for i in 0..r.len() as u32 - 1 {
            for k in 0..n - 1 {
                let q = o + i * n + k;
                m.3.extend([q, q + 1, q + n + 1, q, q + n + 1, q + n]);
            }
        }
    }

    /// a face that stands: along `p`, from `unten` to `oben` over each point's own height, looking to the left of the way (`links`) or the right
    pub fn wand(&self, b: &mut Bau, stoff: Stoff, p: &[Punkt], unten: f64, oben: f64, nach_links: bool, je: f64) {
        let mut s = 0.0;
        for i in 1..p.len() {
            let (a, c) = (p[i - 1], p[i]);
            let l = weit(a.p, c.p);
            if l < 1e-3 {
                continue;
            }
            let r = [(c.p[0] - a.p[0]) / l, (c.p[1] - a.p[1]) / l];
            let n = links(r);
            let k = if nach_links { 1.0 } else { -1.0 };
            let q = |p: Punkt, h: f64| Vec3::new(p.p[0], self.hoehe(p.p, p.y, h), p.p[1]);
            b.viereck(stoff, self.wann, [q(a, unten), q(c, unten), q(c, oben), q(a, oben)], Vec3::new(n[0] * k, 0.0, n[1] * k), [[0.0, s / je], [0.0, (s + l) / je], [1.0, (s + l) / je], [1.0, s / je]]);
            s += l;
        }
    }

    /// triangles between points, bent to the ground where they lie on it
    pub fn dreiecke(&self, b: &mut Bau, stoff: Stoff, p: &[Punkt], hub: f64) {
        if p.len() < 3 {
            return;
        }
        let o = p[0].p;
        let q: Vec<(f32, f32)> = p.iter().map(|q| ((q.p[0] - o[0]) as f32, (q.p[1] - o[1]) as f32)).collect();
        let mut punkte: Vec<Punkt> = p.to_vec();
        let mut drei: Vec<[u32; 3]> = zerlegen(&q).into_iter().map(|t| t.map(|i| i as u32)).collect();
        // (long edges halved: decided by the edge alone, so that both its sides do the same)
        let grenze = if self.nah() { 5.0 } else { 14.0 };
        for _ in 0..4 {
            let mut mitte: BTreeMap<(u32, u32), u32> = BTreeMap::new();
            let mut neu: Vec<[u32; 3]> = Vec::with_capacity(drei.len() * 2);
            let mut geteilt = false;
            for t in &drei {
                let mut m = [u32::MAX; 3];
                for e in 0..3 {
                    let (i, k) = (t[e], t[(e + 1) % 3]);
                    let (u, v) = (punkte[i as usize], punkte[k as usize]);
                    if weit(u.p, v.p) > grenze {
                        m[e] = *mitte.entry((i.min(k), i.max(k))).or_insert_with(|| { punkte.push(Punkt { p: [0.5 * (u.p[0] + v.p[0]), 0.5 * (u.p[1] + v.p[1])], y: 0.5 * (u.y + v.y) }); punkte.len() as u32 - 1 });
                        geteilt = true;
                    }
                }
                teilen(*t, m, &mut neu);
            }
            drei = neu;
            if !geteilt {
                break;
            }
        }
        let um = b.um;
        let je = weite(stoff);
        let v: Vec<Vec3> = punkte.iter().map(|p| Vec3::new(p.p[0] - um[0], self.hoehe(p.p, p.y, hub), p.p[1] - um[1])).collect();
        let mut n = vec![Vec3::ZERO; v.len()];
        for t in &drei {
            let [a, c, d] = t.map(|i| v[i as usize]);
            let mut k = (c - a).cross(d - a);
            if k.y < 0.0 {
                k = k * -1.0;
            }
            for i in t {
                n[*i as usize] = n[*i as usize] + k;
            }
        }
        let m = b.netz(stoff, self.wann);
        let k = m.0.len() as u32;
        for (p, n) in v.iter().zip(&n) {
            let n = { let n = n.normalize_or_zero(); if n.y < 0.05 { Vec3::Y } else { n } };
            m.0.push([p.x as f32, p.y as f32, p.z as f32]);
            m.1.push([n.x as f32, n.y as f32, n.z as f32]);
            m.2.push([(p.x / je) as f32, (p.z / je) as f32]);
        }
        m.3.extend(drei.iter().flatten().map(|i| i + k));
    }

    /// paint along points: `breit` wide, solid or in dashes (from a length on: how far the first point is along the way)
    pub fn lack(&self, b: &mut Bau, p: &[Punkt], breit: f64, strich: Option<[f64; 2]>, ab: f64) {
        let mut s = ab;
        for i in 1..p.len() {
            let (a, c) = (p[i - 1], p[i]);
            let l = weit(a.p, c.p);
            if l < 1e-3 {
                continue;
            }
            let e = links([(c.p[0] - a.p[0]) / l, (c.p[1] - a.p[1]) / l]);
            let mut malen = |u: f64, o: f64| {
                let z = |t: f64| Punkt { p: [a.p[0] + (c.p[0] - a.p[0]) * t, a.p[1] + (c.p[1] - a.p[1]) * t], y: a.y + (c.y - a.y) * t as f32 };
                let (x, y) = (z(u / l), z(o / l));
                let r = |q: Punkt| [-0.5, 0.5].map(|k| { let w = plus(q.p, e, k * breit); (w, self.hoehe(w, q.y, LACKHUB), [0.0, 0.0]) }).to_vec();
                self.gitter(b, st::WEISS, &[r(x), r(y)]);
            };
            match strich {
                None => malen(0.0, l),
                Some([an, aus]) => {
                    let je = an + aus;
                    let mut t = super::floor(s / je) * je - s;
                    while t < l {
                        if t + an > 0.02 {
                            malen(t.max(0.0), (t + an).min(l));
                        }
                        t += je;
                    }
                }
            }
            s += l;
        }
    }
}

/// a triangle whose edges have middles (u32::MAX: none) into two, three or four
pub fn teilen([a, b, c]: [u32; 3], m: [u32; 3], out: &mut Vec<[u32; 3]>) {
    const N: u32 = u32::MAX;
    match m {
        [N, N, N] => out.push([a, b, c]),
        [x, N, N] => out.extend([[a, x, c], [x, b, c]]),
        [N, y, N] => out.extend([[a, b, y], [a, y, c]]),
        [N, N, z] => out.extend([[a, b, z], [z, b, c]]),
        [x, y, N] => out.extend([[x, b, y], [a, x, y], [a, y, c]]),
        [N, y, z] => out.extend([[y, c, z], [a, b, y], [a, y, z]]),
        [x, N, z] => out.extend([[a, x, z], [x, b, c], [x, c, z]]),
        [x, y, z] => out.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]),
    }
}

/// the picture of a line's own strip; None: it lies over the land (stones)
fn bild(l: &Linie, li: u32, s: f32, nah: bool) -> Stoff {
    match l.art {
        Art::Autobahn => st::AUTOBAHN,
        // (no overtaking in bends and here and there before them)
        Art::Haupt => if eng(l, s) { st::HAUPT_DURCH } else { st::HAUPT },
        Art::Neben => if li % 5 < 3 { st::NEBEN_RAND } else { st::NEBEN_MITTE },
        Art::Rampe => st::RAMPE,
        Art::Weg => st::WEG,
        Art::Feldweg => if nah { st::SPUR } else { st::SPUR_FERN },
        Art::Waldweg => if nah { st::WALDWEG } else { st::WALDWEG_FERN },
        Art::Strich => st::STRICH,
        Art::Asphalt => st::ASPHALT,
        Art::Pflaster => st::PFLASTER,
        Art::Kopfstein => st::KOPFSTEIN,
        Art::Platten => st::PLATTEN,
        Art::Kies => st::KIES,
        Art::Erde => st::ERDE,
    }
}

/// does the road bend there so that one does not see far
fn eng(l: &Linie, s: f32) -> bool {
    let s = super::floor(s as f64 / 48.0) as f32 * 48.0 + 24.0;
    let (a, b) = (l.richtung(s - 60.0), l.richtung(s + 60.0));
    a[0] * b[0] + a[1] * b[1] < 0.955
}

/// what lies where roads of this kind meet
pub fn platz(a: Art) -> Stoff {
    match a {
        Art::Pflaster => st::PFLASTER,
        Art::Kopfstein => st::KOPFSTEIN,
        Art::Platten => st::PLATTEN,
        Art::Kies => st::KIES,
        Art::Feldweg | Art::Erde => st::ERDE,
        Art::Waldweg => st::KIES,
        _ => st::ASPHALT,
    }
}

fn streifen_ueber_land(a: Art) -> bool {
    matches!(a, Art::Asphalt | Art::Pflaster | Art::Kopfstein | Art::Platten | Art::Kies | Art::Erde)
}

/// the lines on a kind of road: at its edge [from it, width], in its middle [width, dash, gap]
fn striche(a: Art) -> (Option<[f64; 2]>, Option<[f64; 3]>) {
    match a {
        Art::Autobahn => (None, None),
        Art::Haupt => (Some([0.28, 0.13]), Some([0.13, 4.0, 8.0])),
        Art::Neben => (Some([0.22, 0.12]), None),
        Art::Rampe => (Some([0.35, 0.16]), None),
        Art::Strich => (None, Some([0.12, 3.0, 6.0])),
        _ => (None, None),
    }
}

/// how high a kind of way lies over the others: where they overlap the better one is seen
fn lage(l: &Linie) -> f64 {
    0.014 - 0.0009 * l.rang as f64
}

/// a line's piece q (from its point q - 1 to q): its surface, its sides, its paint
pub fn stueck(g: &Leger, b: &mut Bau, l: &Linie, li: u32, q: usize) {
    let (a, e) = (l.s[q - 1], l.s[q]);
    if e - a < 1e-3 {
        return;
    }
    let boden_je = if l.gasse.is_none() { if g.nah() { 12.0 } else { 40.0 } } else if g.nah() { 5.0 } else { 20.0 };
    // (a track is no slab: near by its ruts lie on the ground itself, which is a hand lower than a road's surface)
    let hub = lage(l) - if g.nah() && matches!(l.art, Art::Feldweg | Art::Waldweg) { 0.075 } else { 0.0 };
    let strasse = l.gasse.is_some();
    let mut eigen: Vec<[f32; 2]> = Vec::new();
    schneiden(a, e, &l.aus, false, &mut |u, o| eigen.push([u, o]));
    let mut frei: Vec<[f32; 2]> = Vec::new();
    for r in &eigen {
        schneiden(r[0], r[1], &l.hoch, false, &mut |u, o| frei.push([u, o]));
    }
    let punkt = |s: f32, ab: f64| Punkt { p: l.ort_in(q, ((s - a) / (e - a)).clamp(0.0, 1.0) as f64, ab), y: l.hoehe(s) };
    let schritte = |u: f32, o: f32| -> SchritteBox { let n = ((o - u) / boden_je) as usize + 1; alloc::boxed::Box::new((0..=n).map(move |i| u + (o - u) * i as f32 / n as f32)) };
    // ---- its own surface
    for r in &frei {
        let reihen = |b: &mut Bau, stoff: Stoff, u: f32, o: f32, land: bool| {
            let je = lang(stoff);
            let w = weite(stoff);
            let r: Vec<Reihe> = schritte(u, o).map(|s| {
                let h = l.breite(s)[0] as f64;
                let quer: &[f64] = if g.nah() && strasse && l.halb > 2.9 { &[-1.0, 0.0, 1.0] } else { &[-1.0, 1.0] };
                quer.iter().map(|k| {
                    let p = punkt(s, k * h);
                    let t = if land { [(p.p[0] - b.um[0]) / w, (p.p[1] - b.um[1]) / w] } else { [0.5 + 0.5 * k, s as f64 / je] };
                    (p.p, g.hoehe(p.p, p.y, hub), t)
                }).collect()
            }).collect();
            g.gitter(b, stoff, &r);
        };
        // (with its paint in the picture, and plain where others come in)
        let stoff = bild(l, li, 0.5 * (r[0] + r[1]), g.nah());
        if streifen_ueber_land(l.art) {
            reihen(b, stoff, r[0], r[1], true);
        } else if matches!(l.art, Art::Autobahn | Art::Weg | Art::Feldweg | Art::Waldweg) {
            reihen(b, stoff, r[0], r[1], false);
        } else {
            let mut teile: Vec<(f32, f32, bool)> = Vec::new();
            schneiden(r[0], r[1], &l.glatt, false, &mut |u, o| teile.push((u, o, false)));
            schneiden(r[0], r[1], &l.glatt, true, &mut |u, o| teile.push((u, o, true)));
            for (u, o, glatt) in teile {
                reihen(b, if glatt { st::ASPHALT } else { stoff }, u, o, glatt);
                if glatt {
                    bemalen(g, b, l, u, o, &punkt, &schritte);
                }
            }
        }
    }
    // ---- its sides.  (a lane without any: its edge goes down into what lies beside it, so that nobody looks under it)
    if l.seite < 0.05 {
        if !strasse {
            return;
        }
        let stoff = platz(l.art);
        let je = weite(stoff);
        for r in &frei {
            for (s, z) in [(0usize, -1.0f64), (1, 1.0)] {
                let mut teile: Vec<[f32; 2]> = Vec::new();
                schneiden(r[0], r[1], &l.offen[s], false, &mut |u, o| teile.push([u, o]));
                for t in teile {
                    let v: Vec<Reihe> = schritte(t[0], t[1]).map(|s| {
                        let h = l.breite(s)[0] as f64;
                        let mut q: Reihe = [(h - 0.02, 0.0), (h + 0.16, -0.17)].iter().map(|k| { let p = punkt(s, z * k.0); (p.p, g.hoehe(p.p, p.y, hub) + k.1, [(p.p[0] - b.um[0]) / je, (p.p[1] - b.um[1]) / je]) }).collect();
                        if z < 0.0 {
                            q.reverse();
                        }
                        q
                    }).collect();
                    g.gitter(b, stoff, &v);
                }
            }
        }
        return;
    }
    for r in &frei {
        for (s, z) in [(0usize, -1.0f64), (1, 1.0)] {
            let mut teile: Vec<[f32; 2]> = Vec::new();
            schneiden(r[0], r[1], &l.offen[s], false, &mut |u, o| teile.push([u, o]));
            for t in teile {
                let v: Vec<(f32, Punkt, Punkt)> = schritte(t[0], t[1]).map(|s| { let w = l.breite(s); (s, punkt(s, z * w[0] as f64), punkt(s, z * (w[0] + w[1]) as f64)) }).collect();
                seite(g, b, l.bord, l.gasse.is_some(), &v, z > 0.0);
            }
        }
    }
}

/// a way's side: a pavement with its kerb, or a verge.  `v`: how far along, at the way's edge, behind it; `linke`: it lies on the way's left
fn seite(g: &Leger, b: &mut Bau, bord: bool, am_boden: bool, v: &[(f32, Punkt, Punkt)], linke: bool) {
    let dreh = |r: Reihe| if linke { r } else { let mut r = r; r.reverse(); r };
    if bord {
        let hub = BORDHOCH + 0.004;
        let um = b.um;
        let w = weite(st::PLATTEN);
        let land = |p: V2| [(p[0] - um[0]) / w, (p[1] - um[1]) / w];
        let zwischen = |a: Punkt, c: Punkt, m: f64| { let l = weit(a.p, c.p).max(1e-6); let t = (m / l).min(1.0); Punkt { p: [a.p[0] + (c.p[0] - a.p[0]) * t, a.p[1] + (c.p[1] - a.p[1]) * t], y: a.y + (c.y - a.y) * t as f32 } };
        let r: Vec<Reihe> = v.iter().map(|(_, i, a)| {
            let i = if g.nah() { zwischen(*i, *a, 0.16) } else { *i };
            dreh([i, *a].iter().map(|p| (p.p, g.hoehe(p.p, p.y, hub), land(p.p))).collect())
        }).collect();
        g.gitter(b, st::PLATTEN, &r);
        if g.nah() {
            // (the kerb: its top, its face; behind it down to the ground)
            let r: Vec<Reihe> = v.iter().map(|(s, i, a)| {
                let k = zwischen(*i, *a, 0.16);
                dreh(vec![(i.p, g.hoehe(i.p, i.y, hub + 0.002), [0.0, *s as f64 / 4.0]), (k.p, g.hoehe(k.p, k.y, hub + 0.002), [1.0, *s as f64 / 4.0])])
            }).collect();
            g.gitter(b, st::BORD, &r);
            let innen: Vec<Punkt> = v.iter().map(|x| x.1).collect();
            let aussen: Vec<Punkt> = v.iter().map(|x| x.2).collect();
            g.wand(b, st::BORD, &innen, -0.05, hub + 0.002, !linke, 4.0);
            g.wand(b, st::BORD, &aussen, -0.22, hub, linke, 4.0);
            // (where grass lies behind it that comes up to its edge: no step, no bare strip)
            for t in v.windows(2) {
                let hinter = |x: &(f32, Punkt, Punkt), m: f64| plus(x.2.p, [x.2.p[0] - x.1.p[0], x.2.p[1] - x.1.p[1]], m / weit(x.2.p, x.1.p).max(0.1));
                let (q, r) = (hinter(&t[0], 0.5), hinter(&t[1], 0.5));
                use landstrich::typen::Grund as G;
                if !matches!(g.w.grund(0.5 * (q[0] + r[0]), 0.5 * (q[1] + r[1])), None | Some(G::Rasen | G::Wiese | G::Park | G::Garten | G::Brache | G::Obst | G::Friedhof | G::Spielplatz)) {
                    continue;
                }
                let r: Vec<Reihe> = t.iter().map(|x| {
                    let (a, k) = (x.2, hinter(x, 1.35));
                    let y = g.hoehe(a.p, a.y, hub - 0.015);
                    let uv = |p: V2| [(p[0] - um[0]) / 50.0, (p[1] - um[1]) / 50.0];
                    dreh(vec![(a.p, y, uv(a.p)), (k, boden(g.w.l, k[0], k[1]).min(y) + 0.03, uv(k))])
                }).collect();
                g.gitter(b, crate::bild_land::haeuser::stoffe::RASEN, &r);
            }
        }
        return;
    }
    // ---- a verge: down to where the land begins, from afar on under it
    let r: Vec<Reihe> = v.iter().map(|(s, i, a)| {
        let t = *s as f64 / 24.0;
        let mut r = vec![(i.p, g.hoehe(i.p, i.y, 0.002), [0.0, t]), (a.p, g.hoehe(a.p, a.y, if am_boden { -GASSENHUB + 0.02 } else { -0.12 + BANKETT_TIEF }), [1.0, t])];
        if !g.nah() {
            let k = plus(a.p, [a.p[0] - i.p[0], a.p[1] - i.p[1]], 1.1 / weit(a.p, i.p).max(0.1));
            r[1].2 = [0.55, t];
            r.push((k, r[1].1 - 0.85, [0.8, t]));
        }
        dreh(r)
    }).collect();
    g.gitter(b, st::BANKETT, &r);
}

/// the lines of a stretch where others come in
fn bemalen(g: &Leger, b: &mut Bau, l: &Linie, u: f32, o: f32, punkt: &dyn Fn(f32, f64) -> Punkt, schritte: &dyn Fn(f32, f32) -> SchritteBox) {
    let (rand, mitte) = striche(l.art);
    if let Some([w, an, aus]) = mitte {
        let p: Vec<Punkt> = schritte(u, o).map(|s| punkt(s, 0.0)).collect();
        g.lack(b, &p, w, Some([an, aus]), u as f64);
    }
    if let Some([d, w]) = rand {
        for (s, z) in [(0usize, -1.0f64), (1, 1.0)] {
            let linie = |s: f32| punkt(s, z * (l.breite(s)[0] as f64 - d - 0.5 * w));
            schneiden(u, o, &l.offen[s], false, &mut |x, y| { let p: Vec<Punkt> = schritte(x, y).map(linie).collect(); g.lack(b, &p, w, None, 0.0); });
            // (across a mouth it is broken)
            schneiden(u, o, &l.offen[s], true, &mut |x, y| { let p: Vec<Punkt> = schritte(x, y).map(linie).collect(); g.lack(b, &p, 2.0 * w, Some([1.0, 1.0]), x as f64); });
        }
    }
}

/// (a boxed iterator: closures cannot name theirs)
pub type SchritteBox = alloc::boxed::Box<dyn Iterator<Item = f32>>;

/// where a line ends on another: its surface with rounded corners, the pavements or verges round them, the line where one gives way
pub fn muendung(g: &Leger, b: &mut Bau, l: &Linie, haupt: &Linie, m: &Muendung, arm: &super::linien::Arm, nr: usize) {
    // (the better surface of both goes into the mouth where both are stones or both asphalt; a track ends in its own)
    g.dreiecke(b, platz(l.art), &m.rand, lage(l) - 0.001);
    for (s, e) in m.ecken.iter().enumerate() {
        let Some(Ecke { innen, aussen, bord }) = e else { continue };
        let mut lauf = 0.0;
        let v: Vec<(f32, Punkt, Punkt)> = innen.iter().zip(aussen).enumerate().map(|(i, (a, c))| {
            if i > 0 {
                lauf += weit(innen[i - 1].p, a.p);
            }
            (lauf as f32, *a, *c)
        }).collect();
        // (the curve runs from the way through outwards: on this line's left its outside is on the left)
        seite(g, b, *bord, l.gasse.is_some(), &v, s == 1);
    }
    let an = |t: f64, ab: f64| { let s = arm.s + arm.hin * t as f32; Punkt { p: l.ort(s, ab * arm.hin as f64), y: l.hoehe(s) } };
    let halb = l.breite(arm.s + arm.hin * m.ab)[0] as f64;
    // ---- the paint
    let (rand, mitte) = striche(l.art);
    if let Some([d, w]) = rand {
        for (s, k) in m.kanten.iter().enumerate() {
            // (the edge's line goes round the corner with it)
            let z = if s == 1 { -1.0 } else { 1.0 };
            let innen: Vec<Punkt> = (0..k.len()).map(|i| {
                let (a, c) = (k[i.saturating_sub(1)].p, k[(i + 1).min(k.len() - 1)].p);
                let r = weit(a, c).max(1e-6);
                let e = links([(c[0] - a[0]) / r, (c[1] - a[1]) / r]);
                Punkt { p: plus(k[i].p, e, z * (d + 0.5 * w)), y: k[i].y }
            }).collect();
            g.lack(b, &innen, w, None, 0.0);
        }
    }
    let schwelle = m.schwelle as f64;
    let raum = m.ab as f64 - schwelle;
    if haupt.rang < l.rang && matches!(l.art, Art::Haupt | Art::Neben | Art::Rampe | Art::Strich) && raum > 1.6 && l.art != Art::Rampe {
        // (whoever comes in waits here: a broken line over his half)
        let t = schwelle + 0.75;
        let mut x = 0.25;
        while x + 0.5 < halb - 0.3 {
            let r = |t: f64| [x, x + 0.5].map(|k| { let p = an(t, k); (p.p, g.hoehe(p.p, p.y, LACKHUB), [0.0, 0.0]) }).to_vec();
            g.gitter(b, st::WEISS, &[r(t), r(t + 0.5)]);
            x += 0.75;
        }
        if mitte.is_some() || l.art == Art::Neben {
            let p: Vec<Punkt> = [0.0, 0.5, 1.0].map(|k| an(schwelle + 1.1 + (m.ab as f64 - schwelle - 1.1) * k, 0.0)).to_vec();
            g.lack(b, &p, 0.12, None, 0.0);
        }
    }
    // ---- in a town: a crossing for those on foot, now and then
    let stadt = matches!(l.gasse, Some(Gassenart::Hauptstrasse | Gassenart::Allee | Gassenart::Strasse)) && l.halb > 3.5 && l.seite > 1.4;
    if stadt && arm.lang > m.ab + 9.0 && wurf(nr as i64, 7, 0x2E1) < 0.30 {
        let (t0, t1) = (m.ab as f64 + 0.3, m.ab as f64 + 3.3);
        let mut x = -halb + 0.35;
        while x + 0.5 < halb - 0.1 {
            let r = |t: f64| [x, x + 0.5].map(|k| { let p = an(t, k); (p.p, g.hoehe(p.p, p.y, LACKHUB + 0.004), [0.0, 0.0]) }).to_vec();
            g.gitter(b, st::WEISS, &[r(t0), r(t1)]);
            x += 1.0;
        }
    }
}

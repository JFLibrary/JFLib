// bild_land/wege/belag -- the surfaces of the ways as landstrich::wege says them: an edge's strip with its kerbs, pavements, green, verges; a
// junction's one carriageway with the pavement round its corners; the paint on both
//
// Near by, at its true height on the ground itself; from afar the land's map shows them (../karte)

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use landstrich::wege::{Art, Kante, Knotenart, BORD, HUB};
use physics::Vec3;

use super::linien::{links, plus, weit, welt, V2};
use super::stoffe::{self as st, lang, weite};
use crate::bild_land::haeuser::stoffe::RASEN;
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

/// a kerb stone is so broad
const STEIN: f64 = 0.16;
/// paint over whatever lies there
const LACKHUB: f64 = 0.018;
/// a row of long stones flush in the way, where one surface ends at another: how broad, how high over them
const LAEUFER: f32 = 0.18;
const REIHENHUB: f64 = 0.008;
/// a pavement's surface hangs so far over its street's edge outside: down into the ground
const SCHUERZE: f64 = 0.26;

/// a point of a way's surface
#[derive(Clone, Copy, Debug)]
pub struct Punkt {
    pub p: V2,
    /// f32::NAN: on the ground
    pub y: f32,
}

/// what lays ways (near by: from afar the land's map shows them)
pub struct Leger<'a> {
    pub w: &'a Welt,
}

/// a row of points across: where, how high, its place in the picture
pub type Reihe = Vec<(V2, f64, [f64; 2])>;

impl Leger<'_> {
    /// how high a point of a way lies (y NAN: on the ground)
    pub fn hoehe(&self, p: V2, y: f32, hub: f64) -> f64 {
        let h = if y.is_nan() { boden(self.w.l, p[0], p[1]) + HUB as f64 } else { y as f64 };
        h + hub
    }

    /// rows of points as a sheet
    pub fn gitter(&self, b: &mut Bau, stoff: Stoff, r: &[Reihe]) {
        if r.len() < 2 {
            return;
        }
        let um = b.um;
        let n = r[0].len();
        let m = b.netz(stoff, Wann::Nah);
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
    pub fn wand(&self, b: &mut Bau, stoff: Stoff, p: &[(Punkt, f64, f64)], nach_links: bool, je: f64) {
        let mut s = 0.0;
        for i in 1..p.len() {
            let (a, c) = (p[i - 1], p[i]);
            let l = weit(a.0.p, c.0.p);
            if l < 1e-3 {
                continue;
            }
            let r = [(c.0.p[0] - a.0.p[0]) / l, (c.0.p[1] - a.0.p[1]) / l];
            let n = links(r);
            let k = if nach_links { 1.0 } else { -1.0 };
            let q = |p: Punkt, h: f64| Vec3::new(p.p[0], self.hoehe(p.p, p.y, h), p.p[1]);
            b.viereck(stoff, Wann::Nah, [q(a.0, a.1), q(c.0, c.1), q(c.0, c.2), q(a.0, a.2)], Vec3::new(n[0] * k, 0.0, n[1] * k), [[0.0, s / je], [0.0, (s + l) / je], [1.0, (s + l) / je], [1.0, s / je]]);
            s += l;
        }
    }

    /// triangles between points, bent to the ground where they lie on it
    pub fn dreiecke(&self, b: &mut Bau, stoff: Stoff, p: &[Punkt], mut drei: Vec<[u32; 3]>, hub: f64) {
        let mut punkte: Vec<Punkt> = p.to_vec();
        // (long edges halved: decided by the edge alone, so that both its sides do the same)
        const GRENZE: f64 = 5.5;
        for _ in 0..4 {
            let mut mitte: BTreeMap<(u32, u32), u32> = BTreeMap::new();
            let mut neu: Vec<[u32; 3]> = Vec::with_capacity(drei.len() * 2);
            let mut geteilt = false;
            for t in &drei {
                let mut m = [u32::MAX; 3];
                for e in 0..3 {
                    let (i, k) = (t[e], t[(e + 1) % 3]);
                    let (u, v) = (punkte[i as usize], punkte[k as usize]);
                    if weit(u.p, v.p) > GRENZE {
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
        let m = b.netz(stoff, Wann::Nah);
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

    /// a painted face: four corners in turn
    pub fn fleck(&self, b: &mut Bau, e: [Punkt; 4]) {
        let r = |a: Punkt, c: Punkt| [a, c].map(|q| (q.p, self.hoehe(q.p, q.y, LACKHUB), [0.0, 0.0])).to_vec();
        self.gitter(b, st::WEISS, &[r(e[0], e[1]), r(e[3], e[2])]);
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

/// the stretch [a, b] without others, or (`innen`) what of it lies in them
pub fn schneiden(a: f32, b: f32, v: &[[f32; 2]], innen: bool, f: &mut dyn FnMut(f32, f32)) {
    let mut s = a;
    for x in v {
        if x[1] <= a || x[0] >= b {
            continue;
        }
        let (u, o) = (x[0].max(a), x[1].min(b));
        if innen {
            f(u, o);
        } else if u > s + 1e-3 {
            f(s, u);
        }
        s = s.max(o);
    }
    if !innen && b > s + 1e-3 {
        f(s, b);
    }
}

/// the picture of an edge's own strip that has its paint in it; None: it is laid over the land (stones, plain asphalt)
pub fn bild(k: &Kante, s: f32) -> Option<Stoff> {
    Some(match k.art {
        Art::Autobahn => st::AUTOBAHN,
        // (no overtaking in bends and here and there before them)
        Art::Haupt => if eng(k, s) { st::HAUPT_DURCH } else { st::HAUPT },
        Art::Neben => if k.nr % 5 < 3 { st::NEBEN_RAND } else { st::NEBEN_MITTE },
        Art::Rampe if k.breite(s)[0] > 0.98 * k.profil.halb => st::RAMPE,
        Art::Weg => st::WEG,
        Art::Feldweg => st::SPUR,
        Art::Waldweg => st::WALDWEG,
        Art::Strich if k.profil.mitte < 0.05 && k.profil.parken == [0.0; 2] => st::STRICH,
        _ => return None,
    })
}

/// does the road bend there so that one does not see far
fn eng(k: &Kante, s: f32) -> bool {
    let l = k.lang();
    let s = super::floor(s as f64 / 48.0) as f32 * 48.0 + 24.0;
    let (a, b) = (k.richtung((s - 60.0).clamp(0.0, l)), k.richtung((s + 60.0).clamp(0.0, l)));
    a.0 * b.0 + a.1 * b.1 < 0.955
}

/// what lies there without paint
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

/// a place at an edge
pub fn punkt(k: &Kante, s: f32, ab: f32) -> Punkt {
    Punkt { p: welt(k.um, k.ort(s, ab)), y: k.hoehe(s) }
}

/// lengths from u to o in steps of at most `je`, with those of `mehr` that lie between
fn schritte(u: f32, o: f32, je: f32, mehr: &[f32]) -> Vec<f32> {
    let n = ((o - u) / je) as usize + 1;
    let mut v: Vec<f32> = (0..=n).map(|i| u + (o - u) * i as f32 / n as f32).collect();
    v.extend(mehr.iter().copied().filter(|m| *m > u + 0.02 && *m < o - 0.02));
    v.sort_unstable_by(f32::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    v
}

/// a way's side: at each place along it the carriageway's edge, the back, how high the kerb is there
struct Saum {
    s: f32,
    innen: Punkt,
    aussen: Punkt,
    hoch: f64,
}

/// an edge's piece q (from its point q - 1 to q): its surface, its sides, its paint
pub fn stueck(g: &Leger, b: &mut Bau, k: &Kante, q: usize) {
    let (a, e) = (k.s[q - 1].max(k.ab[0]), k.s[q].min(k.lang() - k.ab[1]));
    if e - a < 1e-3 {
        return;
    }
    let stadt = k.gasse.is_some();
    let je = if stadt { 5.0 } else { 12.0 };
    // (a track is no slab: near by its ruts lie on the ground itself, which is a hand lower than a road's surface)
    let hub = if matches!(k.art, Art::Feldweg | Art::Waldweg) { -0.055 } else { 0.0 };
    // (a bridge of the region has a surface of its own, a street's goes on over its bridge)
    let mut frei: Vec<[f32; 2]> = Vec::new();
    let mut ohne: Vec<[f32; 2]> = if stadt { Vec::new() } else { k.hoch.clone() };
    ohne.extend(k.bahn.iter().map(|x| [x.von, x.bis]));
    ohne.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    schneiden(a, e, &ohne, false, &mut |u, o| frei.push([u, o]));
    for x in k.bahn.iter().filter(|x| x.s >= k.s[q - 1] && x.s < k.s[q]) {
        super::uebergang::flaeche(g, b, k, x);
    }
    let um = b.um;
    let land = |p: V2, w: f64| [(p[0] - um[0]) / w, (p[1] - um[1]) / w];
    for r in &frei {
        // ---- the carriageway: a picture with its paint across all of it, or strips over the land: lanes, parked cars
        let v = schritte(r[0], r[1], je, &[]);
        if let Some(stoff) = bild(k, 0.5 * (r[0] + r[1])) {
            let l = lang(stoff);
            let quer: &[f32] = if stadt { &[-1.0, 0.0, 1.0] } else { &[-1.0, 1.0] };
            let reihen: Vec<Reihe> = v.iter().map(|&s| {
                let h = k.breite(s)[0];
                quer.iter().map(|x| { let p = punkt(k, s, -x * h); (p.p, g.hoehe(p.p, p.y, hub), [0.5 + 0.5 * *x as f64, (k.anfang + s) as f64 / l]) }).collect()
            }).collect();
            g.gitter(b, stoff, &reihen);
        } else {
            let stoff = platz(k.art);
            let h = k.profil.halb;
            let [pr, pl] = k.profil.parken;
            // (parked cars stand on stones where the street is asphalt; right before a junction nobody parks: asphalt from kerb to kerb)
            let parkt = if stoff == st::ASPHALT { k.parkstreifen() } else { Vec::new() };
            let mut teile: Vec<([f32; 2], bool)> = Vec::new();
            schneiden(r[0], r[1], &parkt, false, &mut |u, o| teile.push(([u, o], false)));
            schneiden(r[0], r[1], &parkt, true, &mut |u, o| teile.push(([u, o], true)));
            let laengs = |v: &[f32], quer: &[f32], stoff: Stoff, hub: f64, uv: &dyn Fn(V2, usize, f32) -> [f64; 2]| -> (Stoff, Vec<Reihe>) {
                (stoff, v.iter().map(|&s| {
                    let mass = k.breite(s)[0] / h;
                    quer.iter().enumerate().map(|(i, x)| { let p = punkt(k, s, x * mass); (p.p, g.hoehe(p.p, p.y, hub), uv(p.p, i, s)) }).collect()
                }).collect())
            };
            for (t, da) in teile {
                let v = schritte(t[0], t[1], je, &[]);
                let mut quer = if h > 2.9 { vec![h, 0.0, -h] } else { vec![h, -h] };
                let mut lagen: Vec<(Stoff, Vec<f32>)> = Vec::new();
                if !parkt.is_empty() {
                    if pl > 0.1 { quer.insert(2, -h + pl); }
                    if pr > 0.1 { quer.insert(1, h - pr); }
                }
                if da {
                    if pr > 0.1 { lagen.push((st::PFLASTER, vec![h, h - pr])); }
                    if pl > 0.1 { lagen.push((st::PFLASTER, vec![-h + pl, -h])); }
                    quer.retain(|x| *x < h - pr + 0.01 && *x > -h + pl - 0.01);
                }
                lagen.push((stoff, quer));
                for (stoff, quer) in lagen {
                    let w = weite(stoff);
                    let (stoff, reihen) = laengs(&v, &quer, stoff, hub, &|p, _, _| land(p, w));
                    g.gitter(b, stoff, &reihen);
                }
                // (a row of long stones between both, at the lane's ends one across)
                for (breit, z) in [(pr, 1.0f32), (pl, -1.0)] {
                    if !da || breit < 0.1 {
                        continue;
                    }
                    let m = z * (h - breit);
                    let (stoff, reihen) = laengs(&v, &[m + 0.5 * LAEUFER, m - 0.5 * LAEUFER], st::BORD, REIHENHUB, &|_, i, s| [i as f64, s as f64 / 4.0]);
                    g.gitter(b, stoff, &reihen);
                    for e in parkt.iter().flatten().filter(|e| **e >= t[0] - 1e-3 && **e <= t[1] + 1e-3) {
                        // (a piece may be shorter than a stone is long: no clamp)
                        let s = e.max(t[0] + 0.5 * LAEUFER).min(t[1] - 0.5 * LAEUFER);
                        let (a, c) = (h.min(m.max(z * h)), m.min(z * h));
                        let (stoff, reihen) = laengs(&[s - 0.5 * LAEUFER, s + 0.5 * LAEUFER], &[a, c], st::BORD, REIHENHUB, &|_, i, q| [f64::from(u8::from(q > s)), i as f64 * breit as f64 / 4.0]);
                        g.gitter(b, stoff, &reihen);
                    }
                }
            }
            if k.art == Art::Strich {
                streifen_malen(g, b, k, &v);
            }
        }
        // ---- the green in its middle
        if k.profil.mitte > 0.05 {
            mittelstreifen(g, b, k, r[0], r[1], je);
        }
        // ---- its sides
        for rechts in [true, false] {
            let z = if rechts { 1.0f32 } else { -1.0 };
            let mut teile: Vec<[f32; 2]> = Vec::new();
            let mut offen = k.offen[usize::from(!rechts)].clone();
            offen.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
            schneiden(r[0], r[1], &offen, false, &mut |u, o| teile.push([u, o]));
            for t in teile {
                // (the kerb goes down and up again within a step)
                let mut mehr: Vec<f32> = Vec::new();
                if k.profil.bord {
                    for x in k.quert.iter().filter(|x| x.rechts == rechts) {
                        mehr.extend([x.s - x.halb - 1.2, x.s - x.halb - 0.3, x.s + x.halb + 0.3, x.s + x.halb + 1.2]);
                    }
                    for x in &k.zebra {
                        mehr.extend([x[0] - 0.9, x[0], x[1], x[1] + 0.9]);
                    }
                    for x in &k.bahn {
                        mehr.extend([x.von - 0.9, x.bis + 0.9]);
                    }
                }
                let v: Vec<Saum> = schritte(t[0], t[1], je, &mehr).into_iter().map(|s| { let w = k.breite(s); Saum { s, innen: punkt(k, s, z * w[0]), aussen: punkt(k, s, z * (w[0] + w[1])), hoch: k.bord_hoch(s, rechts) as f64 } }).collect();
                if k.profil.seite >= 0.05 && k.profil.bord {
                    seite(g, b, k.profil.gruen as f64, &v, rechts);
                } else if k.profil.seite >= 0.05 || stadt {
                    // (a verge is the ground itself: gravel, earth, grass on the land's map, as sharp as the meadow beside it)
                    kante(g, b, k.art, &v, rechts, hub);
                }
            }
        }
    }
    // ---- where those on foot cross
    for z in &k.zebra {
        let m = 0.5 * (z[0] + z[1]);
        if m >= a && m < e {
            zebra(g, b, k, *z);
        }
    }
}

/// a lane without a kerb: its edge goes down into what lies beside it, so that nobody looks under it
fn kante(g: &Leger, b: &mut Bau, art: Art, v: &[Saum], rechts: bool, hub: f64) {
    let stoff = platz(art);
    let (w, um) = (weite(stoff), b.um);
    let r: Vec<Reihe> = v.iter().map(|x| {
        let l = weit(x.innen.p, x.aussen.p);
        // (outwards: the back lies on the edge itself here)
        let aus = if l > 1e-3 { [(x.aussen.p[0] - x.innen.p[0]) / l, (x.aussen.p[1] - x.innen.p[1]) / l] } else { [0.0; 2] };
        let k = plus(x.innen.p, aus, 0.16);
        let y = g.hoehe(x.innen.p, x.innen.y, hub);
        let uv = |p: V2| [(p[0] - um[0]) / w, (p[1] - um[1]) / w];
        let mut r = vec![(x.innen.p, y, uv(x.innen.p)), (k, y - 0.17, uv(k))];
        if rechts {
            r.reverse();
        }
        r
    }).collect();
    g.gitter(b, stoff, &r);
}

/// a way's side: a kerb with a strip of green and a pavement behind it
fn seite(g: &Leger, b: &mut Bau, gruen: f64, v: &[Saum], rechts: bool) {
    // (a sheet's points lie from right to left)
    let dreh = |r: Reihe| if rechts { let mut r = r; r.reverse(); r } else { r };
    let um = b.um;
    let land = |p: V2, w: f64| [(p[0] - um[0]) / w, (p[1] - um[1]) / w];
    // (a place on the pavement: m from the kerb's face)
    let quer = |x: &Saum, m: f64| -> Punkt { let l = weit(x.innen.p, x.aussen.p).max(1e-6); let t = (m / l).min(1.0); Punkt { p: [x.innen.p[0] + (x.aussen.p[0] - x.innen.p[0]) * t, x.innen.p[1] + (x.aussen.p[1] - x.innen.p[1]) * t], y: x.innen.y + (x.aussen.y - x.innen.y) * t as f32 } };
    // (it rises from a low kerb to its height within its breadth)
    let hoch = |x: &Saum, m: f64| x.hoch + (BORD as f64 - x.hoch) * ((m - 0.4) / 1.1).clamp(0.0, 1.0);
    let breit = v.iter().map(|x| weit(x.innen.p, x.aussen.p)).fold(0.0, f64::max);
    // ---- the kerb: its face, its top
    g.wand(b, st::BORD, &v.iter().map(|x| (x.innen, -0.06, x.hoch)).collect::<Vec<_>>(), rechts, 4.0);
    let r: Vec<Reihe> = v.iter().map(|x| { let k = quer(x, STEIN); dreh(vec![(x.innen.p, g.hoehe(x.innen.p, x.innen.y, x.hoch), [0.0, x.s as f64 / 4.0]), (k.p, g.hoehe(k.p, k.y, hoch(x, STEIN)), [1.0, x.s as f64 / 4.0])]) }).collect();
    g.gitter(b, st::BORD, &r);
    // ---- behind it slabs, or first a strip of green (none where one drives or walks over)
    let legen = |b: &mut Bau, v: &[Saum], von: f64, bis: f64, stoff: Stoff, w: f64, hub: f64| {
        if bis - von < 0.05 || v.len() < 2 {
            return;
        }
        let stufen: Vec<f64> = if von < 1.4 && bis > 1.7 { vec![von, 1.5, bis] } else { vec![von, bis] };
        let r: Vec<Reihe> = v.iter().map(|x| dreh(stufen.iter().map(|m| { let p = quer(x, *m); (p.p, g.hoehe(p.p, p.y, hoch(x, *m) + hub), land(p.p, w)) }).collect())).collect();
        g.gitter(b, stoff, &r);
    };
    if gruen > 0.3 {
        let mut i = 0;
        while i + 1 < v.len() {
            let tief = v[i].hoch < 0.9 * BORD as f64 || v[i + 1].hoch < 0.9 * BORD as f64;
            let von = i;
            while i + 1 < v.len() && (v[i].hoch < 0.9 * BORD as f64 || v[i + 1].hoch < 0.9 * BORD as f64) == tief {
                i += 1;
            }
            if tief {
                legen(b, &v[von..=i], STEIN, gruen, st::PLATTEN, weite(st::PLATTEN), 0.0);
            } else {
                legen(b, &v[von..=i], STEIN, gruen, RASEN, 50.0, 0.015);
            }
        }
        legen(b, v, gruen, breit, st::PLATTEN, weite(st::PLATTEN), 0.0);
    } else {
        legen(b, v, STEIN, breit, st::PLATTEN, weite(st::PLATTEN), 0.0);
    }
    ruecken(g, b, v, rechts);
}

/// a pavement's back: its edge down into the ground, and where grass lies behind it that comes up to it no step, no bare strip
fn ruecken(g: &Leger, b: &mut Bau, v: &[Saum], rechts: bool) {
    let dreh = |r: Reihe| if rechts { let mut r = r; r.reverse(); r } else { r };
    let um = b.um;
    let hoch = BORD as f64;
    // (where a bridge's own wall stands at its edge there is no stone of its own)
    let mut teil: Vec<(Punkt, f64, f64)> = Vec::new();
    for x in v {
        if boden(g.w.l, x.aussen.p[0], x.aussen.p[1]) < g.hoehe(x.aussen.p, x.aussen.y, 0.0) - 1.6 {
            if teil.len() > 1 {
                g.wand(b, st::BORD, &teil, !rechts, 4.0);
            }
            teil.clear();
        } else {
            teil.push((x.aussen, hoch - SCHUERZE - 0.10, hoch));
        }
    }
    if teil.len() > 1 {
        g.wand(b, st::BORD, &teil, !rechts, 4.0);
    }
    for t in v.windows(2) {
        let hinter = |x: &Saum, m: f64| plus(x.aussen.p, [x.aussen.p[0] - x.innen.p[0], x.aussen.p[1] - x.innen.p[1]], m / weit(x.aussen.p, x.innen.p).max(0.1));
        if weit(t[0].aussen.p, t[1].aussen.p) < 0.05 {
            continue;
        }
        let (q, r) = (hinter(&t[0], 0.5), hinter(&t[1], 0.5));
        use landstrich::typen::Grund as G;
        if !matches!(g.w.grund(0.5 * (q[0] + r[0]), 0.5 * (q[1] + r[1])), None | Some(G::Rasen | G::Wiese | G::Park | G::Garten | G::Brache | G::Obst | G::Friedhof | G::Spielplatz)) {
            continue;
        }
        // (not where the land falls away: on a bridge, on a wall it would hang down as a curtain of grass)
        if t.iter().any(|x| { let k = hinter(x, 1.5); boden(g.w.l, k[0], k[1]) < g.hoehe(x.aussen.p, x.aussen.y, 0.0) - 0.85 }) {
            continue;
        }
        let r: Vec<Reihe> = t.iter().map(|x| {
            let (a, k) = (x.aussen, hinter(x, 0.9));
            let y = g.hoehe(a.p, a.y, hoch - 0.02);
            let uv = |p: V2| [(p[0] - um[0]) / 50.0, (p[1] - um[1]) / 50.0];
            dreh(vec![(a.p, y, uv(a.p)), (k, boden(g.w.l, k[0], k[1]).min(y) + 0.03, uv(k))])
        }).collect();
        g.gitter(b, RASEN, &r);
    }
}

/// green between two carriageways: raised, its ends round, some way before the junctions
fn mittelstreifen(g: &Leger, b: &mut Bau, k: &Kante, von: f32, bis: f32, je: f32) {
    let [a, e] = k.gruen();
    let (u, o) = (von.max(a), bis.min(e));
    if o - u < 0.05 || e - a < 6.0 {
        return;
    }
    let m = k.profil.mitte;
    // (half as wide as it is there: round at its ends)
    let halb = |s: f32| { let d = (s - a).min(e - s).min(m); let x = (1.0 - d / m).clamp(0.0, 1.0); m * landstrich::math::sqrt((1.0 - x * x).max(0.0)) };
    let mut mehr: Vec<f32> = Vec::new();
    for t in [0.02f32, 0.12, 0.35, 0.7, 1.0] {
        mehr.extend([a + t * m, e - t * m]);
    }
    let v = schritte(u, o, je, &mehr);
    let hoch = BORD as f64;
    let um = b.um;
    let r: Vec<Reihe> = v.iter().map(|&s| [halb(s) - STEIN as f32, -halb(s) + STEIN as f32].map(|x| { let x = if halb(s) < STEIN as f32 { 0.0 } else { x }; let p = punkt(k, s, x); (p.p, g.hoehe(p.p, p.y, hoch + 0.01), [(p.p[0] - um[0]) / 50.0, (p.p[1] - um[1]) / 50.0]) }).to_vec()).collect();
    g.gitter(b, RASEN, &r);
    for z in [1.0f32, -1.0] {
        let r: Vec<Reihe> = v.iter().map(|&s| {
            let h = halb(s);
            let mut r: Reihe = [h, (h - STEIN as f32).max(0.0)].map(|x| { let p = punkt(k, s, z * x); (p.p, g.hoehe(p.p, p.y, hoch), [f64::from(u8::from(x < h)), s as f64 / 4.0]) }).to_vec();
            if z < 0.0 {
                r.reverse();
            }
            r
        }).collect();
        g.gitter(b, st::BORD, &r);
        g.wand(b, st::BORD, &v.iter().map(|&s| (punkt(k, s, z * halb(s)), -0.06, hoch)).collect::<Vec<_>>(), z < 0.0, 4.0);
    }
}

/// a street's lines: between its lanes, at the green in its middle (along parked cars lies a row of stones: stueck)
fn streifen_malen(g: &Leger, b: &mut Bau, k: &Kante, v: &[f32]) {
    let p = &k.profil;
    let ab = (k.anfang + v[0]) as f64;
    let mut linie = |x: f32, w: f64, strich: Option<[f64; 2]>| { let l: Vec<Punkt> = v.iter().map(|&s| punkt(k, s, x * k.breite(s)[0] / p.halb)).collect(); g.lack(b, &l, w, strich, ab); };
    if k.art == Art::Strich {
        if p.mitte > 0.05 {
            // (two lanes each way: a broken line between them, a whole one at the green)
            for z in [1.0f32, -1.0] {
                linie(z * 0.5 * (p.mitte + 0.25 + p.halb - 0.2), 0.12, Some([3.0, 6.0]));
                linie(z * (p.mitte + 0.22), 0.12, None);
            }
        } else {
            linie(0.5 * (p.parken[1] - p.parken[0]), 0.12, Some([3.0, 6.0]));
        }
    }
}

/// broad bars over a street
fn zebra(g: &Leger, b: &mut Bau, k: &Kante, z: [f32; 2]) {
    let h = k.breite(z[0])[0].min(k.breite(z[1])[0]);
    let m = k.profil.mitte;
    let mut x = -h + 0.35;
    while x + 0.5 < h - 0.1 {
        let innen = m > 0.05 && x + 0.5 > -m && x < m && z[0] > k.gruen()[0] && z[1] < k.gruen()[1];
        if !innen {
            g.fleck(b, [punkt(k, z[0], x), punkt(k, z[0], x + 0.5), punkt(k, z[1], x + 0.5), punkt(k, z[1], x)]);
        }
        x += 1.0;
    }
}

/// a junction: one carriageway, the pavements or verges round its corners, its paint
pub fn knoten(g: &Leger, b: &mut Bau, n: usize) {
    let w = &g.w.l.wege;
    let kn = &w.knoten[n];
    let f = w.form(n);
    if f.zahl() == 0 {
        return;
    }
    let um = welt(kn.um, kn.p);
    let hier = |p: &[f32; 3]| Punkt { p: [um[0] + p[0] as f64, um[1] + p[1] as f64], y: p[2] };
    // (as the street that goes through; whoever comes in with stones, or to stones with asphalt, ends at a row of long ones square across his way)
    let art = w.belag(n);
    for a in kn.arme.iter().filter(|a| a.mit) {
        let x = w.arm(a);
        let t = x.k.ab[usize::from(a.hinten)];
        if x.k.art.gepflastert() == art.gepflastert() || x.k.art.lose() || art.lose() || x.k.lang() < t + 1.0 {
            continue;
        }
        let r: Vec<Reihe> = [0.0f32, 0.30].iter().map(|q| {
            let h = x.breite(t + q)[0];
            [h, 0.0, -h].iter().map(|c| { let p = Punkt { p: welt(x.k.um, x.ort(t + q, *c)), y: x.y(t + q) }; (p.p, g.hoehe(p.p, p.y, REIHENHUB), [(*q / 0.30) as f64, *c as f64 / 4.0]) }).collect()
        }).collect();
        g.gitter(b, st::BORD, &r);
    }
    let (p, d) = f.dreiecke();
    let hub = if matches!(art, Art::Feldweg | Art::Waldweg) { -0.055 } else { 0.0 };
    g.dreiecke(b, platz(art), &p.iter().map(hier).collect::<Vec<_>>(), d.iter().map(|t| t.map(|i| i as u32)).collect(), hub);
    let stadt = kn.arme.iter().filter(|a| a.mit).all(|a| w.kanten[a.kante as usize].gasse.is_some());
    for e in f.ecken() {
        let mut s = 0.0f64;
        let v: Vec<Saum> = e.innen.iter().zip(e.aussen).enumerate().map(|(i, (a, c))| {
            let (innen, aussen) = (hier(a), hier(c));
            if i > 0 {
                s += weit(hier(&e.innen[i - 1]).p, innen.p);
            }
            Saum { s: s as f32, innen, aussen, hoch: BORD as f64 }
        }).collect();
        // (out along an arm its corner is on the right, seen from here inwards then outwards: the pavement lies to the left of the way of its points)
        if e.bord {
            seite(g, b, 0.0, &v, false);
        } else if stadt || v.iter().any(|x| weit(x.innen.p, x.aussen.p) > 0.1) {
            kante(g, b, art, &v, false, hub);
        }
    }
    if kn.insel > 0.0 {
        insel(g, b, n);
    } else if kn.art != Knotenart::Wende {
        bemalen(g, b, n);
    }
}

/// a roundabout's middle: a ring of stones long vehicles roll over, a kerb, grass; before it a broken line on every arm
fn insel(g: &Leger, b: &mut Bau, n: usize) {
    let w = &g.w.l.wege;
    let kn = &w.knoten[n];
    let m = welt(kn.um, kn.p);
    let r = kn.insel as f64;
    let hoch = BORD as f64;
    let zahl = 28;
    let ort = |i: usize, r: f64| { let (s, c) = physics::math::sincos(i as f64 * core::f64::consts::TAU / zahl as f64); [m[0] + r * c, m[1] + r * s] };
    let um = b.um;
    let ring = |b: &mut Bau, stoff: Stoff, je: f64, a: (f64, f64), c: (f64, f64)| {
        // (its points from right to left: inwards)
        let v: Vec<Reihe> = (0..=zahl).map(|i| [a, c].iter().map(|q| { let p = ort(i, q.0); (p, g.hoehe(p, kn.y, q.1), [(p[0] - um[0]) / je, (p[1] - um[1]) / je]) }).collect()).collect();
        g.gitter(b, stoff, &v);
    };
    ring(b, st::PFLASTER, weite(st::PFLASTER), (r + 1.5, 0.012), (r, 0.020));
    let y = |r: f64| hoch + 0.45 * (1.0 - (r / kn.insel as f64) * (r / kn.insel as f64));
    ring(b, st::BORD, 4.0, (r, hoch), (r - STEIN, hoch));
    let kante: Vec<(Punkt, f64, f64)> = (0..=zahl).map(|i| (Punkt { p: ort(i, r), y: kn.y }, -0.06, hoch)).collect();
    // (it is walked with growing angles: outside lies to the left)
    g.wand(b, st::BORD, &kante, true, 4.0);
    // (a low mound)
    let mut a = r - STEIN;
    for q in [0.62, 0.30, 0.0] {
        let c = q * r;
        ring(b, RASEN, 50.0, (a, if a > 0.95 * r { hoch } else { y(a) }), (c, y(c)));
        a = c;
    }
    for i in 0..kn.arme.len() {
        let x = w.arm(&kn.arme[i]);
        let t = landstrich::wege::form::KREISEL[0] + 0.7;
        if x.k.lang() < t + 8.0 {
            continue;
        }
        let auf = |t: f32, ab: f32| Punkt { p: welt(x.k.um, x.ort(t, ab)), y: x.y(t) };
        let mut q = -0.2f32;
        while q - 0.5 > -(x.breite(t)[0] - 0.3) {
            g.fleck(b, [auf(t, q - 0.5), auf(t, q), auf(t + 0.45, q), auf(t + 0.45, q - 0.5)]);
            q -= 0.8;
        }
    }
}

/// the lines on a kind of road: at its edge [from it, width], in its middle [width, dash, gap]
fn striche(a: Art) -> (Option<[f64; 2]>, Option<[f64; 3]>) {
    match a {
        Art::Haupt => (Some([0.28, 0.13]), Some([0.13, 4.0, 8.0])),
        Art::Neben => (Some([0.22, 0.12]), None),
        Art::Rampe => (Some([0.35, 0.16]), None),
        _ => (None, None),
    }
}

/// a junction's paint: who goes through keeps his lines, whoever comes in waits at one
fn bemalen(g: &Leger, b: &mut Bau, n: usize) {
    let w = &g.w.l.wege;
    let kn = &w.knoten[n];
    let arme: Vec<usize> = (0..kn.arme.len()).filter(|&i| kn.arme[i].mit).collect();
    let Some((da, db)) = w.durch(n) else { return };
    let auf = |i: usize, t: f32, ab: f32| { let a = w.arm(&kn.arme[i]); Punkt { p: welt(a.k.um, a.ort(t, ab)), y: a.y(t) } };
    let ab = |i: usize| { let a = &kn.arme[i]; w.kanten[a.kante as usize].ab[usize::from(a.hinten)] };
    let (a, c) = (w.arm(&kn.arme[da]), w.arm(&kn.arme[db]));
    let (rand, mitte) = striche(a.k.art.max(c.k.art));
    // ---- along the way through, from one arm's strip to the other's: its middle, its edges (whole where nobody comes in, else in short bars)
    let (ta, tb) = (ab(da), ab(db));
    let zug = |x: f32| -> Vec<Punkt> {
        let (na, nb) = ((ta / 4.0) as usize + 1, (tb / 4.0) as usize + 1);
        let mut v: Vec<Punkt> = (0..na).map(|i| auf(da, ta * (1.0 - i as f32 / na as f32), -x)).collect();
        // (round the bend in its middle)
        v.extend((0..=nb).map(|i| auf(db, tb * i as f32 / nb as f32, x)));
        v
    };
    if let Some([br, an, aus]) = mitte {
        g.lack(b, &zug(0.0), br, Some([an, aus]), 0.0);
    }
    if let Some([d, br]) = rand {
        for z in [1.0f32, -1.0] {
            // (is there an arm on that side)
            let q = |i: usize| { let r = w.arm(&kn.arme[i]).weg(); let u = c.weg(); (r.1 * u.0 - r.0 * u.1) * z > 0.0 };
            let offen = arme.iter().any(|&i| i != da && i != db && q(i));
            let h = a.breite(ta)[0].min(c.breite(tb)[0]);
            g.lack(b, &zug(z * (h - (d + 0.5 * br) as f32)), if offen { 2.0 * br } else { br }, offen.then_some([1.0, 1.0]), 0.0);
        }
    }
    // ---- whoever comes in
    for &i in &arme {
        let x = w.arm(&kn.arme[i]);
        let k = x.k;
        let durch = i == da || i == db;
        let t = ab(i);
        let h = x.breite(t)[0];
        let m = k.profil.mitte;
        let zebra = if kn.arme[i].hinten { k.zebra.iter().any(|z| z[1] > k.lang() - t - 4.5) } else { k.zebra.iter().any(|z| z[0] < t + 4.5) };
        if x.k.lang() < t + 7.0 {
            continue;
        }
        let vor = if zebra { t + 4.4 } else { t + 0.4 };
        // (who drives to the junction keeps to his right: seen from it the left half, between the middle of the lanes and the parked cars)
        let (links, rechts) = if kn.arme[i].hinten { (k.profil.parken[0], k.profil.parken[1]) } else { (k.profil.parken[1], k.profil.parken[0]) };
        // (a lane of its own for those who turn left, where else green stands)
        let spur = k.spur[usize::from(kn.arme[i].hinten)];
        let (innen, aussen) = (if spur { m - 0.1 } else if m > 0.05 { -(m + 0.15) } else { 0.5 * (links - rechts) - 0.12 }, -(h - links - 0.2));
        if kn.ampel || zebra && k.gasse.is_some() {
            // a broad line to stop at, before it each lane's arrows
            g.fleck(b, [auf(i, vor, aussen), auf(i, vor, innen), auf(i, vor + 0.5, innen), auf(i, vor + 0.5, aussen)]);
            if spur {
                // (whole lines on both its sides, from where it begins)
                for x in [-(m + 0.1), m + 0.02] {
                    let l: Vec<Punkt> = (0..=8).map(|q| auf(i, vor + (t + landstrich::wege::SPUR - 3.0 - vor) * q as f32 / 8.0, x)).collect();
                    g.lack(b, &l, 0.14, None, 0.0);
                }
                pfeile(g, b, n, i, vor + 9.0, -(m + 0.15), aussen, false);
                pfeile(g, b, n, i, vor + 9.0, m, -m, true);
            } else if kn.ampel && k.art == Art::Strich && k.lang() > t + 45.0 {
                pfeile(g, b, n, i, vor + 9.0, innen, aussen, false);
            }
        } else if !durch && (k.gasse.is_none() && matches!(k.art, Art::Haupt | Art::Neben | Art::Rampe) || k.art == Art::Strich) {
            // a broken line: he gives way
            let mut q = innen - 0.1;
            while q - 0.5 > aussen {
                g.fleck(b, [auf(i, vor, q - 0.5), auf(i, vor, q), auf(i, vor + 0.5, q), auf(i, vor + 0.5, q - 0.5)]);
                q -= 0.75;
            }
        }
    }
}

/// arrows on the lanes before a junction: straight on, to the right, to the left, as there are arms (`nur_links`: the lane for those who turn left)
#[allow(clippy::too_many_arguments)]
fn pfeile(g: &Leger, b: &mut Bau, n: usize, i: usize, t: f32, innen: f32, aussen: f32, nur_links: bool) {
    let w = &g.w.l.wege;
    let kn = &w.knoten[n];
    let x = w.arm(&kn.arme[i]);
    // (his way: against the arm's)
    let r = { let r = x.weg(); (-r.0, -r.1) };
    let mut da = [false; 3];
    for (j, a) in kn.arme.iter().enumerate().filter(|a| a.0 != i && a.1.mit) {
        let _ = j;
        let q = w.arm(a).weg();
        let (c, s) = (r.0 * q.0 + r.1 * q.1, r.0 * q.1 - r.1 * q.0);
        da[if c > 0.6 { 1 } else if s > 0.0 { 2 } else { 0 }] = true;
    }
    let breit = (innen - aussen).abs();
    let spuren = if breit > 5.6 { 2 } else { 1 };
    for s in 0..spuren {
        let m = innen - breit * (s as f32 + 0.5) / spuren as f32;
        // (the lane at the middle turns left, the one at the kerb right)
        let zeigt = if nur_links { [true, false, false] } else if x.k.spur[usize::from(kn.arme[i].hinten)] { [false, da[1], da[2] && s + 1 == spuren] } else if spuren == 1 { da } else if s == 0 { [da[0], da[1] && !da[0] || da[1], false] } else { [false, da[1], da[2]] };
        for wdh in 0..2 {
            let t0 = t + 16.0 * wdh as f32;
            if t0 + 5.0 > x.k.lang() - x.k.ab[usize::from(!kn.arme[i].hinten)] - 3.0 {
                break;
            }
            // (its tip towards the junction; u: to his right is to the arm's left)
            let p = |vor: f32, quer: f32| { let s = x; Punkt { p: welt(s.k.um, s.ort(t0 + 4.0 - vor, m - quer)), y: s.y(t0 + 4.0 - vor) } };
            g.fleck(b, [p(0.0, -0.09), p(0.0, 0.09), p(2.4, 0.09), p(2.4, -0.09)]);
            if zeigt[1] || !zeigt[0] && !zeigt[2] {
                g.fleck(b, [p(2.4, -0.09), p(2.4, 0.09), p(3.0, 0.09), p(3.0, -0.09)]);
                g.fleck(b, [p(2.9, -0.32), p(2.9, 0.32), p(4.0, 0.0), p(4.0, 0.0)]);
            }
            for (ja, z) in [(zeigt[0], -1.0f32), (zeigt[2], 1.0)] {
                if ja {
                    g.fleck(b, [p(1.5, z * 0.05), p(1.9, z * 0.05), p(2.5, z * 0.55), p(2.2, z * 0.62)]);
                    g.fleck(b, [p(2.0, z * 0.78), p(2.62, z * 0.30), p(2.95, z * 1.0), p(2.95, z * 1.0)]);
                }
            }
        }
    }
}

/// the paved ground between a motorway and a slip road that parts from it, barred with paint
pub fn zwickel(g: &Leger, b: &mut Bau, v: &[[((f32, f32), f32); 2]]) {
    let (w, um) = (weite(st::ASPHALT), b.um);
    let p = |q: ((f32, f32), f32)| Punkt { p: [q.0 .0 as f64, q.0 .1 as f64], y: q.1 };
    let r: Vec<Reihe> = v.iter().map(|q| q.map(|q| { let q = p(q); (q.p, g.hoehe(q.p, q.y, -0.002), [(q.p[0] - um[0]) / w, (q.p[1] - um[1]) / w]) }).to_vec()).collect();
    g.gitter(b, st::ASPHALT, &r);
    for t in v.windows(2) {
        let (a, c) = (t[0].map(p), t[1].map(p));
        let breit = weit(a[0].p, a[1].p).max(weit(c[0].p, c[1].p));
        if breit < 0.5 {
            continue;
        }
        let zw = |u: f64, s: f64| { let m = |x: Punkt, y: Punkt, t: f64| Punkt { p: [x.p[0] + (y.p[0] - x.p[0]) * t, x.p[1] + (y.p[1] - x.p[1]) * t], y: x.y + (y.y - x.y) * t as f32 }; m(m(a[0], a[1], u), m(c[0], c[1], u), s) };
        for s in [0.1, 0.45, 0.8] {
            g.fleck(b, [zw(0.08, s), zw(0.92, s + 0.10), zw(0.92, s + 0.19), zw(0.08, s + 0.09)]);
        }
    }
}

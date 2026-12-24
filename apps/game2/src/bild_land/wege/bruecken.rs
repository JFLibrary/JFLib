// bild_land/wege/bruecken -- the bridges: each kind a structure of its own; its measures come from the crate (landstrich::bruecken), which gives the
// same ones to whatever drives against them
//
//   grob   what is seen from afar: decks, girders, arches, trusses, pylons, piers, bearings, what fell into the river
//   fein   near by: rails, reinforcement that sticks out of broken ends, barriers and boards before a gap

use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::bruecken::{Stuetze, BRUESTUNG, DECK};
use landstrich::typen::{Bruecke, Brueckenart, Klasse};
use physics::math::{max, min, sincos, sqrt};
use physics::Vec3;

use super::bau::{balken, deckel, haut, quader, saeule, stab, v3, zug, zug_hoch, Station};
use super::stoffe::{self as st, lang};
use crate::bild_land::feines::Zelle;
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

const I: Wann = Wann::Immer;

/// a bridge with its places along it
struct Sicht<'a> {
    b: &'a Bruecke,
    lang: f64,
    /// a street's bridge: its surface is the street's own (belag.rs)
    ort: bool,
    halb: f64,
    /// half the carriageway
    fahr: f64,
    dick: f64,
    zahl: i64,
}

impl Sicht<'_> {
    fn neu(b: &Bruecke, ort: bool) -> Sicht<'_> {
        let fahr = b.halb as f64 - if ort { 0.02 } else if b.klasse == Klasse::Bahn { 0.4 } else { 0.9 };
        let m = b.linie[0].0;
        Sicht { b, lang: b.lang() as f64, ort, halb: b.halb as f64, fahr: min(fahr, b.halb as f64 - 0.35), dick: DECK as f64, zahl: (m.0 * 8.0) as i64 ^ ((m.1 * 8.0) as i64) << 20 }
    }

    fn wurf(&self, n: i64) -> f64 {
        wurf(self.zahl, n, 0x3B1)
    }

    /// a place along it; before its beginning and after its end straight on
    fn an(&self, s: f64) -> Station {
        let t = s.clamp(0.0, self.lang);
        let (p, y, hin) = self.b.an(t as f32);
        let d = s - t;
        Station { p: Vec3::new(p.0 as f64 + hin.0 as f64 * d, y as f64, p.1 as f64 + hin.1 as f64 * d), links: Vec3::new(hin.1 as f64, 0.0, -hin.0 as f64), s }
    }

    fn vor(&self, s: f64) -> Vec3 {
        let l = self.an(s).links;
        Vec3::new(-l.z, 0.0, l.x)
    }

    /// stations from a to b: at the line's points and at least every `je` m
    fn stationen(&self, a: f64, b: f64, je: f64) -> Vec<Station> {
        let mut v = alloc::vec![a];
        let mut w = 0.0f64;
        for t in self.b.linie.windows(2) {
            let (dx, dz) = ((t[1].0 .0 - t[0].0 .0) as f64, (t[1].0 .1 - t[0].0 .1) as f64);
            w += sqrt(dx * dx + dz * dz);
            if w > a + 0.3 && w < b - 0.3 {
                v.push(w);
            }
        }
        v.push(b);
        // (where its walls have come up)
        for t in self.b.brustknicke(self.lang as f32).into_iter().map(|t| t as f64) {
            if t > a + 0.3 && t < b - 0.3 && v.iter().all(|s| (s - t).abs() > 0.3) {
                v.push(t);
            }
        }
        v.sort_unstable_by(f64::total_cmp);
        let mut out = Vec::new();
        for t in v.windows(2) {
            let n = ((t[1] - t[0]) / je) as usize + 1;
            out.extend((0..n).map(|i| self.an(t[0] + (t[1] - t[0]) * i as f64 / n as f64)));
        }
        out.push(self.an(b));
        // (in a bend its sides meet: across half way between two pieces)
        for i in 1..out.len().saturating_sub(1) {
            let (p, q) = (out[i - 1].p, out[i + 1].p);
            let d = Vec3::new(q.x - p.x, 0.0, q.z - p.z).normalize_or_zero();
            out[i].links = Vec3::new(d.z, 0.0, -d.x);
        }
        out
    }

    /// a wall's height there: it comes up behind the bridge's ends (`fuss`: what it stands on; `z` > 0: the left one)
    fn brust(&self, s: f64, y: f64, fuss: f64, z: f64) -> f64 {
        if y <= fuss { y } else { fuss + (y - fuss) * self.b.brust(s as f32, self.lang as f32, usize::from(z > 0.0)) as f64 }
    }

    /// what stands of it: all, or what the gap leaves
    fn teile(&self) -> Vec<(f64, f64)> {
        match self.b.luecke {
            Some([a, b]) => alloc::vec![(0.0, a as f64), (b as f64, self.lang)],
            None => alloc::vec![(0.0, self.lang)],
        }.into_iter().filter(|t| t.1 - t.0 > 0.3).collect()
    }

    fn wegbild(&self) -> Stoff {
        match self.b.klasse {
            // (a slip road)
            Klasse::Autobahn | Klasse::Haupt | Klasse::Neben if self.fahr < 3.2 => st::RAMPE,
            Klasse::Autobahn => st::AUTOBAHN,
            Klasse::Haupt => st::HAUPT_DURCH,
            Klasse::Neben => st::NEBEN_RAND,
            Klasse::Weg => st::WEG,
            _ if self.b.art == Brueckenart::Holz => st::BOHLEN,
            _ => st::KIES,
        }
    }
}

/// the ground, and the water where some stands
struct Grund<'a> {
    w: &'a Welt,
}

impl Grund<'_> {
    fn an(&self, p: Vec3) -> f64 {
        boden(self.w.l, p.x, p.z)
    }
    fn wasser(&self, p: Vec3) -> Option<f64> {
        self.w.l.wasser.spiegel(p.x as f32, p.z as f32).map(|y| y as f64)
    }
}

pub fn grob(w: &Welt, b: &mut Bau, br: &Bruecke, ort: bool) {
    let s = Sicht::neu(br, ort);
    if s.lang < 1.0 {
        return;
    }
    let g = Grund { w };
    let stuetzen = br.stuetzen(&|x, z| boden(w.l, x as f64, z as f64) as f32);
    fahrbahn(&s, b);
    match br.art {
        Brueckenart::Steinbogen => stein(&s, &g, b, &stuetzen),
        Brueckenart::Holz => holz(&s, &g, b, &stuetzen),
        _ => beton(&s, &g, b, &stuetzen),
    }
    match br.art {
        Brueckenart::Fachwerk => {
            for (a, e) in br.felder() {
                if br.luecke.is_none_or(|l| e < l[0] + 1.0 || a > l[1] - 1.0) {
                    let (a, e) = (a as f64, e as f64);
                    fachwerk(&s, b, e - a, &|t, ab, h| s.an(a + t).an(ab, h));
                }
            }
        }
        Brueckenart::Stahlbogen => {
            for (a, e) in br.felder() {
                if br.luecke.is_none_or(|l| e < l[0] + 1.0 || a > l[1] - 1.0) {
                    stahlbogen(&s, b, a as f64, e as f64);
                }
            }
        }
        Brueckenart::Schraegseil => seile(&s, b, &stuetzen),
        _ => {}
    }
    if br.luecke.is_some() {
        bruch(&s, &g, b);
    }
}

/// the way over it, its raised edges, its parapets where they are solid, joints at its ends
fn fahrbahn(s: &Sicht, b: &mut Bau) {
    let bahn = s.b.klasse == Klasse::Bahn;
    let stein = s.b.art == Brueckenart::Steinbogen;
    let seite = if stein { st::STEIN } else { st::BETON };
    let [bw, bh] = BRUESTUNG.map(|v| v as f64);
    for (a, e) in s.teile() {
        let v = s.stationen(a, e, 12.0);
        // ---- its surface
        if bahn {
            // (two tracks: each its half)
            let c = if s.fahr > 4.0 { super::schienen::ZWEI } else { 0.0 };
            let rand = if c > 0.0 { 2.0 * c } else { 2.55 };
            if c > 0.0 {
                streifen(b, st::GLEIS, &v, [-2.0 * c, 0.0], 0.0, lang(st::GLEIS));
                streifen(b, st::GLEIS, &v, [0.0, 2.0 * c], 0.0, lang(st::GLEIS));
            } else {
                streifen(b, st::GLEIS, &v, [-2.6, 2.6], 0.0, lang(st::GLEIS));
            }
            for z in [-1.0, 1.0] {
                zug(b, st::SCHOTTER, I, &v, &if z > 0.0 { [(rand, 0.0), (s.halb - 0.25, 0.0)] } else { [(-s.halb + 0.25, 0.0), (-rand, 0.0)] }, 3.0);
            }
        } else if !s.ort {
            streifen(b, s.wegbild(), &v, [-s.fahr, s.fahr], 0.012, if s.b.art == Brueckenart::Holz { 4.0 } else { lang(s.wegbild()) });
        }
        if s.b.art == Brueckenart::Holz {
            continue;
        }
        // ---- its edges: a kerb, the cap the rail stands on
        let kappe = if s.ort { 0.0 } else { 0.14 };
        if s.fahr < s.halb - 0.06 && !bahn {
            for z in [-1.0, 1.0] {
                let q = [(z * s.fahr, 0.0), (z * s.fahr, kappe), (z * (s.halb - bw), kappe)];
                zug(b, seite, I, &v, &if z < 0.0 { let mut q = q; q.reverse(); q } else { q }, 4.0);
            }
        }
        // ---- solid parapets: stone, and concrete on some
        if stein || massiv(s) && !bahn {
            let (hoch, mehr) = (bh, if stein { 0.07 } else { 0.0 });
            for z in [-1.0, 1.0] {
                let (i, a) = (z * (s.halb - bw), z * s.halb);
                let q = [(i, kappe), (i, hoch - 0.12), (i - z * mehr, hoch - 0.12), (i - z * mehr, hoch), (a + z * mehr, hoch), (a + z * mehr, hoch - 0.12), (a, hoch - 0.12), (a, -0.02)];
                let mut q = q.to_vec();
                if z < 0.0 {
                    q.reverse();
                }
                zug_hoch(b, seite, I, &v, &q, 4.0, &|t, y| s.brust(t, y, kappe, z));
                for (t, vor) in [(&v[0], -1.0), (&v[v.len() - 1], 1.0)] {
                    let hoch = s.brust(t.s, hoch, kappe, z);
                    deckel(b, seite, I, t, s.vor(t.s) * vor, &[(i, 0.0), (i, hoch), (a, hoch), (a, 0.0)], 4.0);
                }
            }
        } else if bahn {
            for z in [-1.0, 1.0] {
                let (i, a) = (z * (s.halb - 0.25), z * s.halb);
                let q = [(i, 0.0), (i, 0.22), (a, 0.22), (a, -0.02)];
                let mut q = q.to_vec();
                if z < 0.0 {
                    q.reverse();
                }
                zug(b, seite, I, &v, &q, 4.0);
            }
        } else {
            // (the cap's outer half under the rail)
            for z in [-1.0, 1.0] {
                let q = [(z * (s.halb - bw), kappe), (z * s.halb, kappe), (z * s.halb, -0.02)];
                zug(b, seite, I, &v, &if z < 0.0 { let mut q = q; q.reverse(); q } else { q }, 4.0);
            }
        }
        // ---- the joints: a comb of steel across the way
        if !bahn && !stein {
            for t in [a + 0.35, e - 0.35] {
                if s.b.luecke.is_some_and(|l| (t - l[0] as f64).abs() < 1.0 || (t - l[1] as f64).abs() < 1.0) {
                    continue;
                }
                let v = [s.an(t - 0.16), s.an(t + 0.16)];
                zug(b, st::STAHL, I, &v, &[(-s.halb + bw, 0.022), (s.halb - bw, 0.022)], 1.0);
            }
        }
    }
}

/// a strip with a road's picture
fn streifen(b: &mut Bau, stoff: Stoff, v: &[Station], [r, l]: [f64; 2], hub: f64, je: f64) {
    for w in v.windows(2) {
        let e = [w[0].an(r, hub), w[0].an(l, hub), w[1].an(l, hub), w[1].an(r, hub)];
        b.viereck(stoff, I, e, Vec3::Y, [[0.0, w[0].s / je], [1.0, w[0].s / je], [1.0, w[1].s / je], [0.0, w[1].s / je]]);
    }
}

/// has it walls of concrete at its sides, or rails
fn massiv(s: &Sicht) -> bool {
    match s.b.art {
        Brueckenart::Platte => s.wurf(3) < 0.45,
        Brueckenart::Balken => s.b.klasse == Klasse::Autobahn || s.wurf(3) < 0.25,
        _ => false,
    }
}

/// slabs, girders, boxes of concrete; the piers and bearings of all that is not stone or wood
fn beton(s: &Sicht, g: &Grund, b: &mut Bau, stuetzen: &[Stuetze]) {
    let h = s.halb;
    let tief = s.b.bauhoehe() as f64;
    let traeger = match s.b.art {
        Brueckenart::Platte | Brueckenart::Durchlass => 0,
        Brueckenart::Fachwerk | Brueckenart::Stahlbogen => 2,
        _ => 1,
    };
    let stahl = matches!(s.b.art, Brueckenart::Fachwerk | Brueckenart::Stahlbogen);
    let farbe = anstrich(s);
    for (a, e) in s.teile() {
        let v = s.stationen(a, e, 14.0);
        let platte = if traeger == 0 { s.dick } else { 0.42 };
        // ---- the slab
        zug(b, st::BETON, I, &v, &[(h, -0.02), (h, -platte), (-h, -platte), (-h, -0.02)], 6.0);
        match traeger {
            // (a box, or webs side by side under it)
            1 if h > 8.0 || s.b.art == Brueckenart::Schraegseil => {
                let boxen: &[f64] = if h > 8.0 { &[-0.5, 0.5] } else { &[0.0] };
                let (o, u) = if h > 8.0 { (0.36 * h, 0.24 * h) } else { (0.74 * h, 0.46 * h) };
                for m in boxen {
                    let m = m * h * 0.98;
                    zug(b, st::BETON, I, &v, &[(m + o, -platte), (m + u, -tief), (m - u, -tief), (m - o, -platte)], 6.0);
                    for (t, z) in [(&v[0], -1.0), (&v[v.len() - 1], 1.0)] {
                        deckel(b, st::BETON, I, t, s.vor(t.s) * z, &[(m + o, -platte), (m + u, -tief), (m - u, -tief), (m - o, -platte)], 6.0);
                    }
                }
            }
            1 => {
                let n = max((2.0 * h / 2.4) as i32 as f64, 2.0) as i32;
                for i in 0..n {
                    let m = -h + 2.0 * h * (i as f64 + 0.5) / n as f64;
                    let (o, u) = (0.17, 0.32);
                    zug(b, st::BETON, I, &v, &[(m + o, -platte), (m + o, -tief + 0.34), (m + u, -tief + 0.22), (m + u, -tief), (m - u, -tief), (m - u, -tief + 0.22), (m - o, -tief + 0.34), (m - o, -platte)], 6.0);
                }
            }
            2 => {
                // (steel: a girder at each side, beams across between them)
                for z in [-1.0, 1.0] {
                    let m = z * (h - 0.18);
                    zug(b, farbe, I, &v, &[(m + 0.16, -platte), (m + 0.16, -tief), (m - 0.16, -tief), (m - 0.16, -platte)], 4.0);
                }
                let mut t = a + 1.5;
                while t < e - 0.5 {
                    let q = s.an(t);
                    balken(b, farbe, I, q.an(-h + 0.2, -0.5 * (platte + tief) + 0.1), q.an(h - 0.2, -0.5 * (platte + tief) + 0.1), 0.24, tief - platte - 0.3, Vec3::Y, 4.0);
                    t += 3.0;
                }
            }
            _ => {}
        }
    }
    // ---- the piers
    for t in stuetzen {
        let o = Vec3::new(t.ort.0 as f64, 0.0, t.ort.1 as f64);
        let (hin, quer) = (Vec3::new(t.hin.0 as f64, 0.0, t.hin.1 as f64), Vec3::new(-t.hin.1 as f64, 0.0, t.hin.0 as f64));
        let (unten, oben) = (t.unten as f64, t.oben as f64);
        let nass = g.wasser(o);
        if t.pylon {
            // (a broad foot in the water; what stands on it: `seile`)
            wandpfeiler(b, st::BETON, o, hin, quer, [unten, oben], [t.fuss[0] as f64, t.fuss[1] as f64], [t.halb[0] as f64, t.halb[1] as f64], nass, 1.4);
            continue;
        }
        let kopf = if stahl { 0.0 } else { 0.95 };
        let hoch = oben - unten;
        if s.halb > 8.0 && hoch < 16.0 && nass.is_none() {
            // (a motorway's: posts in a row, a beam on them)
            for i in 0..4 {
                let q = o + quer * (t.halb[1] as f64 * (-0.93 + 0.62 * i as f64));
                saeule(b, st::BETON, I, Vec3::new(q.x, unten, q.z), oben - kopf, [0.62, 0.62], 10, 6.0);
            }
        } else if hoch > 14.0 {
            // (slender and high: two shafts under a motorway, else one; hollow ones are as broad as the wind asks for)
            let shafts: &[f64] = if s.halb > 8.0 { &[-0.62, 0.62] } else { &[0.0] };
            for m in shafts {
                let (f, k) = if s.halb > 8.0 { (0.34, 0.27) } else { (0.62, 0.52) };
                wandpfeiler(b, st::BETON, o + quer * (m * t.halb[1] as f64), hin, quer, [unten, oben - kopf], [t.fuss[0] as f64 * 1.15, t.fuss[1] as f64 * f], [t.halb[0] as f64, t.halb[1] as f64 * k], nass, 0.9);
            }
        } else {
            wandpfeiler(b, st::BETON, o, hin, quer, [unten, oben - kopf], [t.fuss[0] as f64, t.fuss[1] as f64 * 0.9], [t.halb[0] as f64, t.halb[1] as f64 * 0.9], nass, 0.7);
        }
        if kopf > 0.0 {
            // (its head: wider than the shaft, its under side slants)
            let v = [Station { p: o - hin * (t.halb[0] as f64 + 0.12), links: quer * -1.0, s: 0.0 }, Station { p: o + hin * (t.halb[0] as f64 + 0.12), links: quer * -1.0, s: 1.8 }];
            let k = min(t.halb[1] as f64 + 0.7, s.halb - 0.3);
            let q = [(k, oben - 0.08), (k, oben - 0.45), (0.86 * t.halb[1] as f64, oben - kopf), (-0.86 * t.halb[1] as f64, oben - kopf), (-k, oben - 0.45), (-k, oben - 0.08), (k, oben - 0.08)];
            zug(b, st::BETON, I, &v, &q, 6.0);
            for (i, z) in [(0, -1.0), (1, 1.0)] {
                deckel(b, st::BETON, I, &v[i], hin * z, &q[..6], 6.0);
            }
        }
    }
    widerlager(s, g, b, st::BETON);
}

/// a pier as a wall with rounded ends, from its foot to its top; in water a collar with pointed ends round its foot
#[allow(clippy::too_many_arguments)]
fn wandpfeiler(b: &mut Bau, stoff: Stoff, o: Vec3, hin: Vec3, quer: Vec3, [unten, oben]: [f64; 2], fuss: [f64; 2], halb: [f64; 2], nass: Option<f64>, kragen: f64) {
    let ring = |h: [f64; 2], y: f64, spitz: bool| -> [Vec3; 8] {
        // (across: straight sides, ends of three faces)
        let r = min(h[0], h[1] * 0.9);
        let e = |a: f64, q: f64| o + hin * a + quer * q + Vec3::new(0.0, y, 0.0);
        let g = h[1] - r * if spitz { 1.4 } else { 0.7 };
        [e(h[0], -g), e(h[0], g), e(0.45 * h[0], h[1]), e(-0.45 * h[0], h[1]), e(-h[0], g), e(-h[0], -g), e(-0.45 * h[0], -h[1]), e(0.45 * h[0], -h[1])]
    };
    let mut mantel = |a: [Vec3; 8], c: [Vec3; 8], je: f64| {
        let mut u = 0.0;
        for i in 0..8 {
            let k = (i + 1) % 8;
            let l = (a[k] - a[i]).length();
            let m = (a[i] + a[k]) * 0.5 - o;
            let d = a[k] - a[i];
            let n = Vec3::new(d.z, 0.0, -d.x).normalize_or_zero();
            let n = if n.dot(Vec3::new(m.x, 0.0, m.z)) < 0.0 { n * -1.0 } else { n };
            let h = c[i].y - a[i].y;
            b.viereck(stoff, I, [a[i], a[k], c[k], c[i]], n, [[u / je, 0.0], [(u + l) / je, 0.0], [(u + l) / je, h / je], [u / je, h / je]]);
            u += l;
        }
    };
    mantel(ring(fuss, unten, false), ring(halb, oben, false), 6.0);
    if let Some(y) = nass && y + kragen < oben {
        let k = [fuss[0] + 0.38, fuss[1] + 1.1];
        let top = ring(k, y + kragen, true);
        mantel(ring(k, unten, true), top, 6.0);
        let m = o + Vec3::new(0.0, y + kragen, 0.0);
        for i in 0..8 {
            b.viereck(stoff, I, [m, top[i], top[(i + 1) % 8], m], Vec3::Y, [[0.0; 2], [0.3, 0.0], [0.3, 0.3], [0.0; 2]]);
        }
    }
}

/// where it begins and ends: a wall under its deck, wings that hold the bank
fn widerlager(s: &Sicht, g: &Grund, b: &mut Bau, stoff: Stoff) {
    let h = s.halb + 0.02;
    for (t, z) in [(0.0, 1.0), (s.lang, -1.0)] {
        let q = s.an(t + 0.9 * z);
        let vor = s.vor(t) * z;
        let y = q.p.y;
        let tief = min(g.an(q.p + vor * 1.4), min(g.an(q.p + vor * 1.4 + q.links * h), g.an(q.p + vor * 1.4 - q.links * h))) - 0.7;
        let tief = min(tief, y - 1.3);
        // (its face towards the water, the seat of the girders)
        let e = [q.an(-h, tief - y), q.an(h, tief - y), q.an(h, -0.05), q.an(-h, -0.05)];
        b.viereck(stoff, I, e, vor, [[0.0, 0.0], [2.0 * h / 6.0, 0.0], [2.0 * h / 6.0, (y - tief) / 6.0], [0.0, (y - tief) / 6.0]]);
        // (the wings: back along the way, their lower edge up the bank)
        let lang = (1.3 * (y - tief)).clamp(2.0, 11.0);
        for k in [-1.0, 1.0] {
            let f = |d: f64, ab: f64, hoch: f64| q.p - vor * d + q.links * (k * (h + ab)) + Vec3::new(0.0, hoch, 0.0);
            let oben = 0.02;
            let (a, c) = ([f(0.0, 0.0, tief - y), f(lang, 0.0, -0.9)], [f(0.0, 0.0, oben), f(lang, 0.0, oben)]);
            haut(b, stoff, I, &a, &c, |_| q.links * k, 6.0);
            // (its thickness)
            haut(b, stoff, I, &c, &[f(0.0, -0.35, oben), f(lang, -0.35, oben)], |_| Vec3::Y, 6.0);
            b.viereck(stoff, I, [f(0.0, 0.0, tief - y), f(0.0, -0.5, tief - y), f(0.0, -0.5, oben), f(0.0, 0.0, oben)], vor, [[0.0; 2], [0.1, 0.0], [0.1, 0.5], [0.0, 0.5]]);
        }
    }
}

/// arches of stone between piers with cutwaters, a ring of dressed stones round each
fn stein(s: &Sicht, g: &Grund, b: &mut Bau, stuetzen: &[Stuetze]) {
    let h = s.halb;
    let felder: Vec<(f64, f64)> = s.b.felder().iter().map(|f| (f.0 as f64, f.1 as f64)).collect();
    let dick = |t: f64| stuetzen.iter().find(|q| (q.s as f64 - t).abs() < 0.5).map_or(0.95, |q| q.halb[0] as f64);
    let ausgefallen = |a: f64, e: f64| s.b.luecke.is_some_and(|l| a < l[1] as f64 - 0.8 && e > l[0] as f64 + 0.8);
    for &(a, e) in &felder {
        if ausgefallen(a, e) {
            // (what stands of the arch at its two springs)
            continue;
        }
        let (da, de) = (if a < 0.5 { 0.9 } else { dick(a) }, if e > s.lang - 0.5 { 0.9 } else { dick(e) });
        let (u, o) = (a + da, e - de);
        let weit = o - u;
        if weit < 1.5 {
            continue;
        }
        let m = s.an(0.5 * (u + o));
        let scheitel = m.p.y - 0.72;
        let grund = max(g.wasser(m.p).unwrap_or(f64::MIN) + 0.35, max(g.an(s.an(u).p), g.an(s.an(o).p)) - 0.6);
        let stich = min(0.5 * weit, max(scheitel - grund, 0.24 * weit)).min(max(scheitel - g.an(m.p) - 0.3, 0.8));
        let kaempfer = scheitel - stich;
        // (a part of a circle through its springs and its crown)
        let r = (0.25 * weit * weit + stich * stich) / (2.0 * stich);
        let n = ((weit / 1.1) as usize).clamp(8, 22);
        let punkte: Vec<(f64, f64)> = (0..=n).map(|i| {
            let w0 = physics::math::atan2(0.5 * weit, r - stich);
            let w = -w0 + 2.0 * w0 * i as f64 / n as f64;
            let (si, co) = sincos(w);
            (0.5 * (u + o) + r * si, scheitel - r + r * co)
        }).collect();
        let auf = |t: f64, ab: f64, y: f64| { let q = s.an(t); Vec3::new(q.p.x + q.links.x * ab, y, q.p.z + q.links.z * ab) };
        let mitte = auf(0.5 * (u + o), 0.0, scheitel - r);
        // ---- the vault from below
        let (l, re): (Vec<Vec3>, Vec<Vec3>) = (punkte.iter().map(|p| auf(p.0, h, p.1)).collect(), punkte.iter().map(|p| auf(p.0, -h, p.1)).collect());
        haut(b, st::STEIN, I, &l, &re, |q| { let d = mitte - q; let v = s.vor(0.5 * (u + o)); (v * d.dot(v) + Vec3::new(0.0, d.y, 0.0)).normalize_or_zero() }, 4.0);
        // ---- its walls: from the ring up to the way
        for z in [-1.0, 1.0] {
            let n = m.links * z;
            let ring = 0.55;
            let innen: Vec<Vec3> = punkte.iter().map(|p| auf(p.0, z * (h + 0.05), p.1)).collect();
            let aussen: Vec<Vec3> = punkte.iter().map(|p| { let (dx, dy) = (p.0 - 0.5 * (u + o), p.1 - (scheitel - r)); let k = (r + ring) / r; auf(0.5 * (u + o) + dx * k, z * (h + 0.05), scheitel - r + dy * k) }).collect();
            haut(b, st::STEINRING, I, &innen, &aussen, |_| n, 2.2);
            let oben: Vec<Vec3> = punkte.iter().map(|p| { let q = s.an(p.0); q.an(z * h, 0.0) }).collect();
            let unten: Vec<Vec3> = punkte.iter().map(|p| auf(p.0, z * h, p.1 + 0.1)).collect();
            wand(b, &unten, &oben, n);
        }
        // ---- the shoulders beside the arch: over the piers
        for (t0, t1, y0) in [(a, u, kaempfer), (o, e, kaempfer)] {
            for z in [-1.0, 1.0] {
                let q = [s.an(t0), s.an(t1)];
                let p = q.map(|q| Vec3::new(q.p.x + q.links.x * z * h, y0 - 0.4, q.p.z + q.links.z * z * h));
                wand(b, &p, &q.map(|q| q.an(z * h, 0.0)), q[0].links * z);
            }
        }
        // ---- the piers' own bodies up to the springs
        for (t, d) in [(a, da), (e, de)] {
            if let Some(q) = stuetzen.iter().find(|q| (q.s as f64 - t).abs() < 0.5) {
                let o = Vec3::new(q.ort.0 as f64, 0.0, q.ort.1 as f64);
                let (hin, quer) = (Vec3::new(q.hin.0 as f64, 0.0, q.hin.1 as f64), Vec3::new(-q.hin.1 as f64, 0.0, q.hin.0 as f64));
                steinpfeiler(b, o, hin, quer, q.unten as f64, kaempfer + 0.25, [d, h], [q.fuss[0] as f64 + 0.1, h + (q.fuss[1] - q.halb[1]) as f64], g.wasser(o));
            }
        }
    }
    // (broken arches: their stumps)
    if let Some([a, e]) = s.b.luecke {
        for (t, z) in [(a as f64, -1.0), (e as f64, 1.0)] {
            stumpf(s, g, b, t, z, stuetzen);
        }
    }
    // (a string course under the parapet)
    for (a, e) in s.teile() {
        let v = s.stationen(a, e, 12.0);
        for z in [-1.0, 1.0] {
            let q = [(z * (h + 0.10), 0.0), (z * (h + 0.10), -0.24), (z * h, -0.30)];
            let q = if z > 0.0 { q } else { [q[0], q[1], q[2]] };
            let mut q = q.to_vec();
            if z < 0.0 {
                q.reverse();
            }
            zug(b, st::STEIN, I, &v, &q, 4.0);
            let k = [(z * (h + 0.10), 0.0), (z * (h - 0.05), 0.0)];
            zug(b, st::STEIN, I, &v, &if z > 0.0 { [k[1], k[0]] } else { k }, 4.0);
        }
    }
    widerlager(s, g, b, st::STEIN);
}

/// a wall of courses: the picture lies level
fn wand(b: &mut Bau, unten: &[Vec3], oben: &[Vec3], n: Vec3) {
    let mut s = 0.0;
    for i in 1..unten.len() {
        let l = { let d = unten[i] - unten[i - 1]; sqrt(d.x * d.x + d.z * d.z) };
        let e = [unten[i - 1], unten[i], oben[i], oben[i - 1]];
        b.viereck(st::STEIN, I, e, n, [[s / 4.0, e[0].y / 4.0], [(s + l) / 4.0, e[1].y / 4.0], [(s + l) / 4.0, e[2].y / 4.0], [s / 4.0, e[3].y / 4.0]]);
        s += l;
    }
}

/// a pier of stone; in water a prow at both ends with a cap that slopes back to the wall
#[allow(clippy::too_many_arguments)]
fn steinpfeiler(b: &mut Bau, o: Vec3, hin: Vec3, quer: Vec3, unten: f64, oben: f64, halb: [f64; 2], fuss: [f64; 2], nass: Option<f64>) {
    let e = |a: f64, q: f64, y: f64| o + hin * a + quer * q + Vec3::new(0.0, y, 0.0);
    let seite = |b: &mut Bau, p: [Vec3; 4], n: Vec3| {
        let l = (p[1] - p[0]).length();
        b.viereck(st::STEIN, I, p, n, [[0.0, p[0].y / 4.0], [l / 4.0, p[1].y / 4.0], [l / 4.0, p[2].y / 4.0], [0.0, p[3].y / 4.0]]);
    };
    for z in [-1.0, 1.0] {
        seite(b, [e(z * fuss[0], -fuss[1], unten), e(z * fuss[0], fuss[1], unten), e(z * halb[0], halb[1], oben), e(z * halb[0], -halb[1], oben)], hin * z);
        seite(b, [e(-fuss[0], z * fuss[1], unten), e(fuss[0], z * fuss[1], unten), e(halb[0], z * halb[1], oben), e(-halb[0], z * halb[1], oben)], quer * z);
        if let Some(y) = nass {
            let k = min(y + 1.5, oben);
            let r = 1.25 * fuss[0];
            for a in [-1.0, 1.0] {
                let n = (quer * z * 0.8 + hin * a).normalize_or_zero();
                seite(b, [e(a * fuss[0], z * fuss[1], unten), e(0.0, z * (fuss[1] + r), unten), e(0.0, z * (fuss[1] + r), k), e(a * fuss[0], z * fuss[1], k)], n);
                let d = [e(a * fuss[0], z * fuss[1], k), e(0.0, z * (fuss[1] + r), k), e(0.0, z * halb[1], k + 0.9), e(0.0, z * halb[1], k + 0.9)];
                seite(b, d, (Vec3::Y * 1.3 + n).normalize_or_zero());
            }
        }
    }
}

/// where a vault broke off: a jagged piece of it hangs over its pier
fn stumpf(s: &Sicht, g: &Grund, b: &mut Bau, t: f64, z: f64, stuetzen: &[Stuetze]) {
    let h = s.halb;
    // (its pier behind it)
    if let Some(q) = stuetzen.iter().min_by(|a, c| (a.s as f64 - t).abs().total_cmp(&(c.s as f64 - t).abs())).filter(|q| (q.s as f64 - t).abs() < 3.0) {
        let o = Vec3::new(q.ort.0 as f64, 0.0, q.ort.1 as f64);
        let (hin, quer) = (Vec3::new(q.hin.0 as f64, 0.0, q.hin.1 as f64), Vec3::new(-q.hin.1 as f64, 0.0, q.hin.0 as f64));
        steinpfeiler(b, o, hin, quer, q.unten as f64, s.an(t).p.y - 0.75, [q.halb[0] as f64, h], [q.fuss[0] as f64 + 0.1, h], g.wasser(o));
        // (from the pier to the break)
        let (a, e) = if z < 0.0 { (q.s as f64 - 0.2, t) } else { (t, q.s as f64 + 0.2) };
        if e - a > 0.3 {
            let v = s.stationen(a, e, 3.0);
            zug(b, st::STEIN, I, &v, &[(h, 0.0), (h, -1.1), (-h, -1.1), (-h, 0.0)], 4.0);
        }
    }
}

/// logs from bank to bank, planks across them, trestles, a rail of round timber
fn holz(s: &Sicht, g: &Grund, b: &mut Bau, stuetzen: &[Stuetze]) {
    let h = s.halb;
    for (a, e) in s.teile() {
        let v = s.stationen(a, e, 12.0);
        zug(b, st::HOLZ, I, &v, &[(h, 0.012), (h, -0.14), (-h, -0.14), (-h, 0.012)], 2.0);
        let n = max((2.0 * h / 1.1) as i32 as f64, 3.0) as i32;
        for i in 0..n {
            let m = -h + 0.3 + (2.0 * h - 0.6) * i as f64 / (n - 1) as f64;
            for w in v.windows(2) {
                balken(b, st::HOLZ, I, w[0].an(m, -0.36), w[1].an(m, -0.36), 0.36, 0.42, Vec3::Y, 2.0);
            }
        }
        // (a baulk along each edge, posts and rails)
        for z in [-1.0, 1.0] {
            for w in v.windows(2) {
                balken(b, st::HOLZ, I, w[0].an(z * (h - 0.12), 0.12), w[1].an(z * (h - 0.12), 0.12), 0.2, 0.2, Vec3::Y, 2.0);
                balken(b, st::HOLZ, I, w[0].an(z * (h - 0.05), 0.98), w[1].an(z * (h - 0.05), 0.98), 0.13, 0.13, Vec3::Y, 2.0);
                balken(b, st::HOLZ, I, w[0].an(z * (h - 0.05), 0.55), w[1].an(z * (h - 0.05), 0.55), 0.10, 0.12, Vec3::Y, 2.0);
            }
            let mut t = a + 0.3;
            while t < e {
                let q = s.an(t);
                balken(b, st::HOLZ, I, q.an(z * (h - 0.05), -0.5), q.an(z * (h - 0.05), 1.05), 0.15, 0.15, s.vor(t), 2.0);
                balken(b, st::HOLZ, I, q.an(z * (h + 0.45), -0.32), q.an(z * (h - 0.02), 0.6), 0.09, 0.09, s.vor(t), 2.0);
                t += 2.1;
            }
        }
    }
    for t in stuetzen {
        let q = s.an(t.s as f64);
        for i in 0..3 {
            let m = (i as f64 - 1.0) * 0.8 * h;
            let f = q.p + q.links * (m * 1.15);
            saeule(b, st::HOLZ, I, Vec3::new(f.x, t.unten as f64, f.z), t.oben as f64, [0.17, 0.15], 7, 2.0);
        }
        balken(b, st::HOLZ, I, q.an(-0.95 * h, t.oben as f64 - q.p.y), q.an(0.95 * h, t.oben as f64 - q.p.y), 0.32, 0.34, Vec3::Y, 2.0);
    }
    widerlager(s, g, b, st::HOLZWAND);
}

/// what the steel of a bridge is painted with
fn anstrich(s: &Sicht) -> Stoff {
    if s.b.klasse == Klasse::Bahn { return if s.wurf(7) < 0.5 { st::STAHL_ROST } else { st::STAHL_GRUEN } }
    match (s.wurf(7) * 4.0) as i32 { 0 => st::STAHL_GRUEN, 1 => st::STAHL_GRAU, 2 => st::STAHL_BLAU, _ => st::STAHL_ROST }
}

/// two walls of steel bars with the way between them; `an(along, to the left, up)`: where that is
fn fachwerk(s: &Sicht, b: &mut Bau, l: f64, an: &dyn Fn(f64, f64, f64) -> Vec3) {
    let farbe = anstrich(s);
    let hoch = s.b.fachwerkhoehe() as f64;
    let zu = hoch > 5.5;
    let q = s.halb + 0.30;
    let n = 2 * max((l / (1.9 * min(hoch, 6.0)) + 0.5) as i32 as f64, 2.0) as usize;
    let je = l / n as f64;
    let (gurt, steg, dia) = if zu { (0.42, 0.26, 0.24) } else { (0.30, 0.18, 0.16) };
    let y0 = -0.35;
    let quer = (an(0.0, 1.0, 0.0) - an(0.0, 0.0, 0.0)).normalize_or_zero();
    for z in [-1.0, 1.0] {
        let p = |i: usize, h: f64| an(i as f64 * je, z * q, h);
        // (the chords, piece by piece; the upper one begins at the first knot)
        for i in 0..n {
            balken(b, farbe, I, p(i, y0), p(i + 1, y0), gurt, gurt, Vec3::Y, 4.0);
            if i > 0 && i + 1 < n {
                balken(b, farbe, I, p(i, hoch), p(i + 1, hoch), gurt, gurt, Vec3::Y, 4.0);
            }
        }
        balken(b, farbe, I, p(0, y0), p(1, hoch), gurt, 0.9 * gurt, quer, 4.0);
        balken(b, farbe, I, p(n, y0), p(n - 1, hoch), gurt, 0.9 * gurt, quer, 4.0);
        for i in 1..n {
            balken(b, farbe, I, p(i, y0), p(i, hoch), steg, steg, quer, 4.0);
            // (diagonals fall towards the middle)
            if i + 1 < n {
                let (u, o) = if i < n / 2 { (i + 1, i) } else { (i, i + 1) };
                balken(b, farbe, I, p(o, hoch), p(u, y0), dia, 0.7 * dia, quer, 4.0);
            }
            // (plates where they meet)
            if zu {
                for h in [y0, hoch] {
                    let m = p(i, h);
                    let v = (p(i, h) - p(i - 1, h)).normalize_or_zero();
                    quader(b, farbe, I, m, [v, Vec3::Y, quer], [0.52, 0.42, 0.5 * gurt + 0.02], 4.0);
                }
            }
        }
    }
    if zu {
        // ---- over the way: beams, crosses against the wind
        for i in 1..n {
            let (l, r) = (an(i as f64 * je, q, hoch), an(i as f64 * je, -q, hoch));
            balken(b, farbe, I, l, r, 0.24, 0.30, Vec3::Y, 4.0);
            if i + 1 < n {
                let (l1, r1) = (an((i + 1) as f64 * je, q, hoch), an((i + 1) as f64 * je, -q, hoch));
                balken(b, farbe, I, l, r1, 0.13, 0.10, Vec3::Y, 4.0);
                balken(b, farbe, I, r, l1, 0.13, 0.10, Vec3::Y, 4.0);
            }
        }
        // (the portals)
        for i in [1, n - 1] {
            let t = i as f64 * je;
            let u = hoch - 1.0;
            balken(b, farbe, I, an(t, q, u), an(t, -q, u), 0.16, 0.20, Vec3::Y, 4.0);
            for k in 0..4 {
                let (a, c) = (q - 2.0 * q * k as f64 / 4.0, q - 2.0 * q * (k as f64 + 1.0) / 4.0);
                balken(b, farbe, I, an(t, a, if k % 2 == 0 { hoch } else { u }), an(t, c, if k % 2 == 0 { u } else { hoch }), 0.10, 0.10, quer, 4.0);
            }
        }
    }
}

/// two arches over the way, which hangs from them
fn stahlbogen(s: &Sicht, b: &mut Bau, a: f64, e: f64) {
    let farbe = anstrich(s);
    let l = e - a;
    let hoch = (l / 5.4).clamp(5.0, 24.0);
    let q = s.halb + 0.36;
    let n = ((l / 4.0) as usize).clamp(10, 28);
    let h = |i: usize| { let t = 2.0 * i as f64 / n as f64 - 1.0; hoch * (1.0 - t * t) };
    let p = |i: usize, z: f64, h: f64| s.an(a + l * i as f64 / n as f64).an(z * q, h);
    let (br, di) = (0.55, 0.55 + 0.008 * l);
    for z in [-1.0, 1.0] {
        for i in 0..n {
            balken(b, farbe, I, p(i, z, h(i) - 0.2), p(i + 1, z, h(i + 1) - 0.2), br, di, Vec3::Y, 4.0);
        }
        for i in 1..n {
            if h(i) > 1.8 {
                stab(b, farbe, I, p(i, z, -0.4), p(i, z, h(i) - 0.3), 0.055);
            }
        }
    }
    // ---- struts between them, where a lorry goes under
    for i in 1..n {
        if h(i) > 6.2 && i % 2 == 0 {
            balken(b, farbe, I, p(i, -1.0, h(i) - 0.2), p(i, 1.0, h(i) - 0.2), 0.4, 0.45, Vec3::Y, 4.0);
            if i + 2 <= n && h(i + 2) > 6.2 {
                balken(b, farbe, I, p(i, -1.0, h(i) - 0.2), p(i + 1, 0.0, h(i + 1) - 0.2), 0.2, 0.2, Vec3::Y, 4.0);
                balken(b, farbe, I, p(i, 1.0, h(i) - 0.2), p(i + 1, 0.0, h(i + 1) - 0.2), 0.2, 0.2, Vec3::Y, 4.0);
            }
        }
    }
}

/// pylons, cables from them like a fan
fn seile(s: &Sicht, b: &mut Bau, stuetzen: &[Stuetze]) {
    let hoch = s.b.pylonhoehe() as f64;
    let q = s.halb + 0.55;
    let felder = s.b.felder();
    for (k, t) in stuetzen.iter().enumerate() {
        let m = t.s as f64;
        let st0 = s.an(m);
        let vor = s.vor(m);
        // ---- two legs that lean towards each other over the way, a beam under it and one high up
        let fuss = t.oben as f64 - st0.p.y - 0.2;
        for z in [-1.0, 1.0] {
            let punkte = [(fuss, q + 0.3, 1.25), (7.0, q, 1.0), (hoch, 0.62 * q, 0.75)];
            for w in punkte.windows(2) {
                let (a, e) = (st0.an(z * w[0].1, w[0].0), st0.an(z * w[1].1, w[1].0));
                let (ra, re) = ([w[0].2, 0.55], [w[1].2, 0.45]);
                for (n, u, v) in [(vor, 0, 1), (vor * -1.0, 0, 1), (st0.links * z, 1, 0), (st0.links * -z, 1, 0)] {
                    let _ = (u, v);
                    let ist_vor = n.dot(vor).abs() > 0.5;
                    let (na, ne) = if ist_vor { (n * ra[0], n * re[0]) } else { (n * ra[1], n * re[1]) };
                    let (qa, qe) = if ist_vor { (st0.links * ra[1], st0.links * re[1]) } else { (vor * ra[0], vor * re[0]) };
                    let h = e.y - a.y;
                    b.viereck(st::BETON, I, [a + na - qa, a + na + qa, e + ne + qe, e + ne - qe], n, [[0.0, 0.0], [0.3, 0.0], [0.3, h / 6.0], [0.0, h / 6.0]]);
                }
            }
        }
        balken(b, st::BETON, I, st0.an(-0.70 * q, 0.86 * hoch), st0.an(0.70 * q, 0.86 * hoch), 0.9, 1.1, Vec3::Y, 6.0);
        quader(b, st::BETON, I, st0.an(0.0, hoch + 0.15), [vor, Vec3::Y, st0.links], [0.85, 0.35, 0.62 * q + 0.5], 6.0);
        // ---- the cables: into both spans beside it as far as their middle (the outer ones to the bank)
        let feld = |i: usize| felder.get(i).map_or(0.0, |f| (f.1 - f.0) as f64);
        let index = s.b.pfeiler.iter().position(|p| (p - t.s).abs() < 0.5).unwrap_or(k);
        for (richtung, l, rand) in [(-1.0, feld(index), index == 0), (1.0, feld(index + 1), index + 2 == felder.len())] {
            let bis = l * if rand { 0.94 } else { 0.48 };
            let n = ((bis / 8.5) as usize).clamp(3, 14);
            for i in 1..=n {
                let d = bis * i as f64 / n as f64;
                let y = hoch * (0.62 + 0.34 * i as f64 / n as f64);
                let qy = q - 0.38 * q * ((y - 7.0) / (hoch - 7.0)).clamp(0.0, 1.0);
                for z in [-1.0, 1.0] {
                    stab(b, st::SEIL, I, st0.an(z * qy, y), s.an(m + richtung * d).an(z * (s.halb - 0.05), 0.15), 0.075);
                }
            }
        }
    }
}

/// where it was blown up: the broken faces of its ends, the span in the river, lumps
fn bruch(s: &Sicht, g: &Grund, b: &mut Bau) {
    let Some([a, e]) = s.b.luecke else { return };
    let h = s.halb;
    for (t, z, k) in [(a as f64, 1.0, 0i64), (e as f64, -1.0, 40)] {
        if t < 0.3 || t > s.lang - 0.3 {
            continue;
        }
        // ---- a torn edge: how far each place across it still reaches out over the gap (what carries ends at t)
        const N: usize = 11;
        let q = s.an(t);
        let vor = s.vor(t) * z;
        let y = |i: usize| -h + 2.0 * h * i as f64 / (N - 1) as f64;
        let weit = |i: usize, n: i64| s.wurf(100 + k + i as i64 * 3 + n);
        let schichten = [0.0, -0.22, -0.52, -(s.dick)];
        let aus = [0.10, 0.42, 0.55, 0.12];
        let p = |i: usize, c: usize| q.an(y(i), schichten[c] + if c == 0 { 0.012 } else { 0.0 }) + vor * (aus[c] * (0.25 + 1.1 * weit(i, c as i64)));
        for i in 1..N {
            // (the way's own ragged border)
            b.viereck(st::BRUCH, I, [q.an(y(i - 1), 0.012), q.an(y(i), 0.012), p(i, 0), p(i - 1, 0)], Vec3::Y, [[0.0, 0.0], [0.3, 0.0], [0.3, 0.1], [0.0, 0.1]]);
            for c in 1..4 {
                let f = [p(i - 1, c - 1), p(i, c - 1), p(i, c), p(i - 1, c)];
                let n = (f[1] - f[0]).cross(f[3] - f[0]).normalize_or_zero();
                let n = if n.dot(vor) < 0.0 { n * -1.0 } else { n };
                let u = [y(i - 1) / 2.0, y(i) / 2.0];
                b.viereck(st::BRUCH, I, f, n, [[u[0], schichten[c - 1]], [u[1], schichten[c - 1]], [u[1], schichten[c]], [u[0], schichten[c]]]);
            }
        }
    }
    // ---- what fell
    let schollen = s.b.schollen(&|x, z| boden(g.w.l, x as f64, z as f64) as f32);
    for (i, q) in schollen.iter().enumerate() {
        let (m, x) = (v3(q.mitte), q.achsen.map(v3));
        let hb = q.halb.map(|v| v as f64);
        let gross = i < 2 && hb[0] > 2.0;
        // (its upper face is the way it was; it is cracked and torn at its ends)
        if gross {
            let f = |a: f64, c: f64, o: f64| m + x[0] * (a * hb[0]) + x[2] * (c * hb[2]) + x[1] * (o * hb[1]);
            const N: usize = 8;
            let zack = |z: f64, i: usize| 0.75 * (s.wurf(300 + i as i64 + (z as i64) * 20 + 7 * q.mitte[0] as i64) - 0.35);
            let kante = |z: f64, i: usize, o: f64| f(z, -1.0 + 2.0 * i as f64 / (N - 1) as f64, o) + x[0] * (z * zack(z, i));
            let bild = if s.b.klasse == Klasse::Bahn { st::KIES } else if s.ort { st::ASPHALT } else { s.wegbild() };
            let seite = if s.b.art == Brueckenart::Steinbogen { st::STEIN } else { st::BRUCH };
            for i in 1..N {
                let (u, w) = ((i - 1) as f64 / (N - 1) as f64, i as f64 / (N - 1) as f64);
                b.viereck(bild, I, [kante(-1.0, i - 1, 1.0), kante(-1.0, i, 1.0), kante(1.0, i, 1.0), kante(1.0, i - 1, 1.0)], x[1], [[u, 0.0], [w, 0.0], [w, 2.0 * hb[0] / 24.0], [u, 2.0 * hb[0] / 24.0]]);
                b.viereck(st::BETON, I, [kante(-1.0, i - 1, -1.0), kante(-1.0, i, -1.0), kante(1.0, i, -1.0), kante(1.0, i - 1, -1.0)], x[1] * -1.0, [[u, 0.0], [w, 0.0], [w, 1.0], [u, 1.0]]);
                for z in [-1.0, 1.0] {
                    b.viereck(st::BRUCH, I, [kante(z, i - 1, -1.0), kante(z, i, -1.0), kante(z, i, 1.0), kante(z, i - 1, 1.0)], x[0] * z, [[u * 3.0, 0.0], [w * 3.0, 0.0], [w * 3.0, 0.5], [u * 3.0, 0.5]]);
                }
            }
            for (z, i) in [(-1.0, 0), (1.0, N - 1)] {
                b.viereck(seite, I, [kante(-1.0, i, -1.0), kante(1.0, i, -1.0), kante(1.0, i, 1.0), kante(-1.0, i, 1.0)], x[2] * z, [[0.0, 0.0], [hb[0] / 2.0, 0.0], [hb[0] / 2.0, 0.4], [0.0, 0.4]]);
            }
            // (its trusses came down with it)
            if s.b.art == Brueckenart::Fachwerk {
                fachwerk(s, b, 2.0 * hb[0], &|t, ab, o| m + x[0] * (t - hb[0]) + x[2] * (ab * (1.0 - 0.02 * o)) + x[1] * (hb[1] + o * 0.92));
            }
        } else {
            quader(b, if s.b.art == Brueckenart::Steinbogen { st::STEIN } else { st::BRUCH }, I, m, x, hb, 2.0);
        }
    }
}

/// near by: rails, what sticks out of broken ends, what keeps people from driving into a gap
pub fn fein(w: &Welt, b: &mut Bau, br: &Bruecke, ort: bool, z: &Zelle) {
    let hier = |p: Vec3| z.hat(p.x, p.z);
    let s = Sicht::neu(br, ort);
    let g = Grund { w };
    if s.lang < 1.0 {
        return;
    }
    let bahn = br.klasse == Klasse::Bahn;
    let [bw, bh] = BRUESTUNG.map(|v| v as f64);
    // ---- the rails
    if !matches!(br.art, Brueckenart::Steinbogen | Brueckenart::Holz) && !(massiv(&s) && !bahn) {
        let farbe = if bahn { st::STAHL_GRAU } else { match (s.wurf(9) * 3.0) as i32 { 0 => st::STAHL_GRUEN, 1 => st::STAHL_GRAU, _ => st::STAHL_BLAU } };
        for (a, e) in s.teile() {
            let v = s.stationen(a, e, 12.0);
            let (fuss, y) = (if bahn { 0.22 } else if ort { 0.0 } else { 0.14 }, bh + 0.05);
            for z in [-1.0, 1.0] {
                let q = z * (s.halb - 0.5 * if bahn { 0.25 } else { bw });
                for p in v.windows(2) {
                    if !hier((p[0].p + p[1].p) * 0.5) {
                        continue;
                    }
                    // (none where another way joins)
                    if !bahn && p.iter().all(|p| s.brust(p.s, 1.0, 0.0, z) < 0.05) {
                        continue;
                    }
                    let an = |k: usize, h: f64| p[k].an(q, if bahn { h } else { s.brust(p[k].s, h, fuss, z) });
                    balken(b, farbe, I, an(0, y), an(1, y), 0.09, 0.07, Vec3::Y, 1.0);
                    for h in [0.33, 0.62] {
                        let h = fuss + h * (y - fuss);
                        balken(b, farbe, I, an(0, h), an(1, h), 0.035, 0.05, Vec3::Y, 1.0);
                    }
                }
                let n = ((e - a) / 2.0) as usize + 1;
                for i in 0..=n {
                    let t = s.an(a + 0.1 + (e - a - 0.2) * i as f64 / n as f64);
                    if !hier(t.p) || !bahn && s.brust(t.s, 1.0, 0.0, z) < 0.05 {
                        continue;
                    }
                    balken(b, farbe, I, t.an(q, fuss - 0.02), t.an(q, if bahn { y } else { s.brust(t.s, y, fuss, z) }), 0.07, 0.07, s.vor(t.s), 1.0);
                }
            }
        }
    }
    let Some([a, e]) = br.luecke else { return };
    // ---- reinforcement
    let bewehrt = matches!(br.art, Brueckenart::Platte | Brueckenart::Balken | Brueckenart::Schraegseil | Brueckenart::Stahlbogen | Brueckenart::Fachwerk);
    for (t, z, k) in [(a as f64, 1.0, 500i64), (e as f64, -1.0, 700)] {
        if bewehrt && hier(s.an(t).p) && t > 0.3 && t < s.lang - 0.3 {
            let (q, vor) = (s.an(t), s.vor(t) * z);
            let n = (s.halb * 5.0) as i64;
            for i in 0..n {
                let r = |j: i64| s.wurf(k + 5 * i + j);
                let ab = -s.halb + 0.25 + (2.0 * s.halb - 0.5) * (i as f64 + r(0)) / n as f64;
                let y = if i % 2 == 0 { -0.14 } else { -(s.dick) + 0.16 };
                let l = 0.45 + 1.1 * r(1) * r(1);
                let mut p = q.an(ab, y) + vor * 0.1;
                let mut d = (vor + q.links * (0.5 * (r(2) - 0.5)) + Vec3::new(0.0, 0.15 - 0.5 * r(3), 0.0)).normalize_or_zero();
                for _ in 0..3 {
                    let o = p + d * (l / 3.0);
                    stab(b, st::ROST, I, p, o, 0.012);
                    p = o;
                    d = (d + Vec3::new(0.3 * (r(4) - 0.5), -0.45 * r(3), 0.0)).normalize_or_zero();
                }
            }
        }
        // ---- the barrier: before the gap, on the bank's side; two trestles across the way with boards
        if bahn {
            continue;
        }
        let ort0 = if z > 0.0 { (t - 7.0).min(t - 0.35 * (t - 0.0).max(0.0)).max(-6.0) } else { (t + 7.0).max(t + 0.35 * (s.lang - t)).min(s.lang + 6.0) };
        let q = s.an(ort0);
        if !hier(q.p) {
            continue;
        }
        let auf = |ab: f64, h: f64| { let p = q.an(ab, 0.0); let y = if ort0 < 0.0 || ort0 > s.lang { max(p.y, g.an(p) + 0.1) } else { p.y }; Vec3::new(p.x, y + h, p.z) };
        let vor = s.vor(ort0) * -z;
        let halb = s.fahr - 0.15;
        let boecke: &[(f64, f64)] = if halb > 3.6 { &[(-halb, -0.25), (0.25, halb)] } else { &[(-halb, halb)] };
        for (n, &(l, r)) in boecke.iter().enumerate() {
            let schief = 0.35 * (s.wurf(k + 90 + n as i64) - 0.5);
            let p = |ab: f64, h: f64| auf(ab, h) + vor * (schief * (ab - l));
            for h in [0.55, 1.0] {
                let f = [p(l, h - 0.11), p(r, h - 0.11), p(r, h + 0.11), p(l, h + 0.11)];
                let w = (r - l) / 1.25;
                for (n, o) in [(vor, 0.03), (vor * -1.0, -0.03)] {
                    b.viereck(st::ROTWEISS, I, f.map(|q| q + vor * o), n, [[0.0, 0.0], [w, 0.0], [w, 1.0], [0.0, 1.0]]);
                }
                balken(b, st::ROTWEISS, I, f[3], f[2], 0.06, 0.012, Vec3::Y, 1.0);
            }
            for ab in [l + 0.25, r - 0.25] {
                for v in [-1.0, 1.0] {
                    balken(b, st::STAHL_GRAU, I, p(ab, 0.0) + vor * (0.42 * v), p(ab, 1.12), 0.05, 0.05, vor, 1.0);
                }
                // (a lamp on it)
                quader(b, st::GELB, I, p(ab, 1.24), [q.links, Vec3::Y, vor], [0.10, 0.10, 0.05], 1.0);
            }
        }
        // (the boards beside it: no way through; danger)
        for (ab, zeichen, h) in [(-(s.halb + 0.55), 5usize, 2.1), (s.halb + 0.55, 6, 2.1)] {
            let p = auf(ab, 0.0);
            let p = Vec3::new(p.x, max(min(p.y, g.an(p) + 0.6), g.an(p)), p.z);
            super::zeichen::schild(b, p, vor, h, zeichen, 0.42);
        }
    }
}

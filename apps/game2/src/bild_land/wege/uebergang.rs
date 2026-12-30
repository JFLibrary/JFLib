// bild_land/wege/uebergang -- where a way crosses the railway on one level: its surface cut straight along the rails, slabs between and beside them over the
// whole breadth and a little more, a beam of concrete where the ballast ends, the line to stop at, the cross, the barrier
//
//   flaeche   what lies there (belag.rs leaves it out of the way itself)
//   daneben   what stands beside it (near by)

use alloc::vec::Vec;

use game2_core::munster::wurf;
use landstrich::wege::{Art, Bahnstelle, Kante, BORD, HUB, PLATTENRAND};
use physics::math::{max, min};
use physics::Vec3;

use super::bau::{balken, quader, saeule};
use super::belag::{platz, punkt, Leger, Punkt, Reihe};
use super::linien::{plus, V2};
use super::stoffe::{self as st, weite};
use super::zeichen::{self, schild};
use crate::bild_land::{boden, Bau, Stoff, Wann, Welt};

const N: Wann = Wann::Nah;
const I: Wann = Wann::Immer;
/// half the gauge between the rails' middles, half a rail's head, the groove for the wheels' flanges beside it
const SPUR: f64 = 0.753;
const KOPF: f64 = 0.036;
const RILLE: f64 = 0.055;
/// the slabs are so long, their edges broken so far
const PLATTE: f64 = 1.2;
const FASE: f64 = 0.018;

/// the crossing's own axes: along the rails (to the way's right), across them (along the way), the place where both middles meet
struct Achsen {
    o: V2,
    laengs: V2,
    vor: V2,
    y: f64,
    /// so much the rails climb along themselves: the slabs lie flush with them from end to end
    steigt: f64,
    /// two tracks: how far beside the middle each lies there
    neben: f64,
    /// from the middle to the slabs' outer edges, along the rails to their ends
    rand: f64,
    lang: f64,
}

impl Achsen {
    fn neu(w: &Welt, k: &Kante, x: &Bahnstelle) -> Achsen {
        let o = punkt(k, x.s, 0.0).p;
        let d = k.richtung(x.s);
        let (d, g) = ([d.0 as f64, d.1 as f64], [x.gleis.0 as f64, x.gleis.1 as f64]);
        let rechts = [-d[1], d[0]];
        let z = if g[0] * rechts[0] + g[1] * rechts[1] < 0.0 { -1.0 } else { 1.0 };
        let laengs = [g[0] * z, g[1] * z];
        let quer = [laengs[1], -laengs[0]];
        let z = if quer[0] * d[0] + quer[1] * d[1] < 0.0 { -1.0 } else { 1.0 };
        let vor = [quer[0] * z, quer[1] * z];
        let neben = w.schienen.neben_an(o).min(x.neben as f64);
        let (sinus, cot) = x.schraeg(k.richtung(x.s));
        let b = k.breite(x.s);
        // (a verge goes over the bed on earth, a pavement on slabs)
        let halb = b[0] as f64 + if k.profil.bord { b[1] as f64 } else { min(b[1] as f64, 0.5) };
        let rand = neben + PLATTENRAND as f64;
        let lang = (halb + 0.12) / sinus as f64 + rand * (cot as f64).abs() * sinus as f64 + 0.10;
        let kopf = |l: f64| w.schienen.kopf_an(w, plus(o, laengs, l));
        let (y, steigt) = match (kopf(-lang), kopf(lang)) {
            (Some(u), Some(v)) if (0.5 * (u + v) - x.y as f64).abs() < 0.12 && (v - u).abs() < 0.12 * lang => (0.5 * (u + v), (v - u) / (2.0 * lang)),
            _ => (x.y as f64, 0.0),
        };
        Achsen { o, laengs, vor, y, steigt, neben, rand, lang }
    }

    /// a place: so far along the rails, so far across them
    fn an(&self, l: f64, q: f64) -> V2 {
        plus(plus(self.o, self.laengs, l), self.vor, q)
    }

    fn v(&self, l: f64, q: f64, h: f64) -> Vec3 {
        let p = self.an(l, q);
        Vec3::new(p[0], self.y + self.steigt * l + h, p[1])
    }

    /// how high the slabs lie at a place
    fn hoehe(&self, p: V2) -> f64 {
        self.y + self.steigt * ((p[0] - self.o[0]) * self.laengs[0] + (p[1] - self.o[1]) * self.laengs[1])
    }

    /// where the line from a to c meets the slabs' edge on one side (-1: before the rails)
    fn schnitt(&self, a: V2, c: V2, seite: f64) -> V2 {
        let q = |p: V2| (p[0] - self.o[0]) * self.vor[0] + (p[1] - self.o[1]) * self.vor[1];
        let (u, v) = (q(a), q(c));
        let t = if (v - u).abs() < 1e-6 { 0.0 } else { ((seite * self.rand - u) / (v - u)).clamp(0.0, 1.0) };
        [a[0] + (c[0] - a[0]) * t, a[1] + (c[1] - a[1]) * t]
    }
}

pub fn flaeche(g: &Leger, b: &mut Bau, k: &Kante, x: &Bahnstelle) {
    let a = Achsen::neu(g.w, k, x);
    let um = b.um;
    let land = |p: V2, w: f64| [(p[0] - um[0]) / w, (p[1] - um[1]) / w];
    let [halb, seite] = k.breite(x.s);
    let stoff = platz(k.art);
    // ---- the way's own surface up to the slabs, on both sides
    for (s0, z) in [(x.von, -1.0f64), (x.bis, 1.0)] {
        let s1 = if z < 0.0 { x.bis } else { x.von };
        // (at a place across it: from its last row to the slabs, in three steps, as high as the way is there)
        let zug = |ab0: f32, ab1: f32, h0: f64, h1: f64| -> Vec<(V2, f64)> {
            let p = punkt(k, s0, ab0);
            let e = a.schnitt(p.p, punkt(k, s1, ab1).p, z);
            let h = g.hoehe(p.p, p.y, 0.0);
            let ay = a.hoehe(e);
            (0..=3).map(|i| {
                let t = i as f64 / 3.0;
                let s = s0 + (x.s - s0) * t as f32;
                let y = if t < 0.01 { h } else { let y = k.hoehe(s); if y.is_nan() { h + (ay - h) * t } else { y as f64 + (ay - y as f64) * t } };
                ([p.p[0] + (e[0] - p.p[0]) * t, p.p[1] + (e[1] - p.p[1]) * t], y + h0 + (h1 - h0) * t)
            }).collect()
        };
        // (strips from right to left: ab, how much higher than the way at the row and at the slabs)
        let bahn = |b: &mut Bau, stoff: Stoff, ab: &[(f32, f64, f64)]| {
            let w = weite(stoff);
            let v: Vec<Vec<(V2, f64)>> = ab.iter().map(|q| zug(q.0, q.0, q.1, q.2)).collect();
            let r: Vec<Reihe> = (0..=3).map(|i| v.iter().map(|q| (q[i].0, q[i].1, land(q[i].0, w))).collect()).collect();
            g.gitter(b, stoff, &r);
        };
        bahn(b, stoff, &[(halb, 0.0, 0.0), (0.33 * halb, 0.0, 0.0), (-0.33 * halb, 0.0, 0.0), (-halb, 0.0, 0.0)]);
        if seite > 0.05 {
            if k.profil.bord {
                bahn(b, st::PLATTEN, &[(halb + seite, 0.0, 0.0), (halb, 0.0, 0.0)]);
                bahn(b, st::PLATTEN, &[(-halb, 0.0, 0.0), (-halb - seite, 0.0, 0.0)]);
            } else {
                let tief = 0.03 - HUB as f64;
                let w = weite(st::KIES);
                for v in [1.0f32, -1.0] {
                    let (i, e) = (zug(v * halb, v * halb, 0.0, 0.0), zug(v * (halb + seite), v * (halb + seite), tief, -0.06));
                    let r: Vec<Reihe> = (0..=3).map(|j| {
                        let mut r: Reihe = alloc::vec![(e[j].0, e[j].1, land(e[j].0, w)), (i[j].0, i[j].1, land(i[j].0, w))];
                        if v < 0.0 {
                            r.reverse();
                        }
                        r
                    }).collect();
                    g.gitter(b, st::KIES, &r);
                }
            }
        }
        // (its flanks: down beside the bed)
        for v in [1.0f32, -1.0] {
            let r = zug(v * (halb + seite), v * (halb + seite), 0.0, 0.0);
            let aus = [a.laengs[0] * v as f64, a.laengs[1] * v as f64];
            for w in r.windows(2) {
                let q = |p: (V2, f64), h: f64| Vec3::new(p.0[0], p.1 + h, p.0[1]);
                b.viereck(st::BORD, N, [q(w[0], -0.45), q(w[1], -0.45), q(w[1], 0.0), q(w[0], 0.0)], Vec3::new(aus[0], 0.0, aus[1]), [[0.0, 0.0], [0.0, 0.3], [1.0, 0.3], [1.0, 0.0]]);
            }
        }
    }
    // ---- slabs: beside the rails, between them, between two tracks
    let innen = SPUR - KOPF - RILLE;
    let aussen = SPUR + KOPF + 0.008;
    let mut felder: Vec<[f64; 2]> = Vec::new();
    if a.neben > SPUR + 0.35 {
        felder.extend([[-a.rand, -a.neben - aussen], [-a.neben - innen, -a.neben + innen], [-a.neben + aussen, a.neben - aussen], [a.neben - innen, a.neben + innen], [a.neben + aussen, a.rand]]);
    } else {
        felder.extend([[-a.rand, -aussen], [-innen, innen], [aussen, a.rand]]);
    }
    let zahl = ((2.0 * a.lang / PLATTE) + 0.999) as usize;
    let je = 2.0 * a.lang / zahl as f64;
    for (f, q) in felder.iter().enumerate() {
        for i in 0..zahl {
            let (l0, l1) = (-a.lang + i as f64 * je + 0.004, -a.lang + (i + 1) as f64 * je - 0.004);
            // (no two lie quite level)
            let w = wurf((a.o[0] * 4.0) as i64 + i as i64, (a.o[1] * 4.0) as i64 + f as i64, 0x7D1);
            platte(b, &a, [l0, l1], *q, 0.004 * w, w);
        }
    }
    // (what one sees in the joints and in the grooves)
    let r = |l: f64| -> Reihe { [-a.rand, a.rand].iter().map(|q| { let p = a.an(l, *q); (p, a.hoehe(p) - 0.045, [0.0, 0.0]) }).collect() };
    g.gitter(b, st::SCHWARZ, &[r(-a.lang), r(a.lang)]);
    // ---- the ballast ends at a beam; beyond it sheets that push aside what hangs down
    let breit = a.neben + 2.35;
    for z in [-1.0, 1.0] {
        let x = [Vec3::new(a.laengs[0], 0.0, a.laengs[1]), Vec3::Y, Vec3::new(a.vor[0], 0.0, a.vor[1])];
        quader(b, st::BETON, N, a.v(z * (a.lang + 0.11), 0.0, -0.295), x, [0.10, 0.13, breit], 3.0);
        // (its top has gaps for the rails)
        let mut schienen: Vec<f64> = if a.neben > SPUR + 0.35 { alloc::vec![-a.neben - SPUR, -a.neben + SPUR, a.neben - SPUR, a.neben + SPUR] } else { alloc::vec![-SPUR, SPUR] };
        schienen.push(breit + 0.10);
        let mut von = -breit;
        for q in schienen {
            let bis = q - 0.10;
            if bis - von > 0.05 {
                quader(b, st::BETON, N, a.v(z * (a.lang + 0.11), 0.5 * (von + bis), -0.09), x, [0.10, 0.075, 0.5 * (bis - von)], 3.0);
            }
            von = q + 0.10;
        }
        for m in if a.neben > SPUR + 0.35 { &[-1.0, 1.0][..] } else { &[0.0][..] } {
            let q = m * a.neben;
            let e = [a.v(z * (a.lang + 0.21), q - innen, -0.02), a.v(z * (a.lang + 0.21), q + innen, -0.02), a.v(z * (a.lang + 0.75), q + innen, -0.13), a.v(z * (a.lang + 0.75), q - innen, -0.13)];
            b.viereck(st::STAHL_ROST, N, e, (x[1] + x[0] * (0.2 * z)).normalize_or_zero(), [[0.0, 0.0], [1.2, 0.0], [1.2, 0.5], [0.0, 0.5]]);
        }
    }
    // ---- the line to stop at, across the lane of whoever comes
    if haltlinie(k) && !x.folgt {
        let d = x.schranke(k.richtung(x.s), halb) + 1.2;
        let innen = if k.profil.mitte > 0.05 { k.profil.mitte + 0.15 } else { 0.10 };
        for v in [1.0f32, -1.0] {
            let s = x.s - v * (d + x.vor[usize::from(v < 0.0)]);
            if s < k.ab[0] + 1.0 || s > k.lang() - k.ab[1] - 1.0 || k.oben(s) || s > x.von && s < x.bis {
                continue;
            }
            let h = k.breite(s)[0] - k.profil.parken[usize::from(v < 0.0)] - 0.25;
            let auf = |s: f32, ab: f32| -> Punkt { punkt(k, s, v * ab) };
            g.fleck(b, [auf(s - 0.25, innen), auf(s - 0.25, h), auf(s + 0.25, h), auf(s + 0.25, innen)]);
        }
    }
}

fn haltlinie(k: &Kante) -> bool {
    matches!(k.art, Art::Haupt | Art::Neben | Art::Strich | Art::Asphalt) && k.profil.halb > 2.6
}

/// a slab with broken edges, its picture from another place than its neighbour's
fn platte(b: &mut Bau, a: &Achsen, l: [f64; 2], q: [f64; 2], hub: f64, w: f64) {
    let h = hub - 0.004;
    let oben = |l: f64, q: f64| a.v(l, q, h);
    let unten = |l: f64, q: f64| a.v(l, q, h - 0.045);
    let (l0, l1, q0, q1) = (l[0] + FASE, l[1] - FASE, q[0] + FASE, q[1] - FASE);
    let uv = |l: f64, q: f64| [l / 2.4 + 3.0 * w, q / 2.4 + 5.0 * w];
    b.viereck(st::BETON, N, [oben(l0, q0), oben(l1, q0), oben(l1, q1), oben(l0, q1)], Vec3::Y, [uv(l0, q0), uv(l1, q0), uv(l1, q1), uv(l0, q1)]);
    let (x, z) = (Vec3::new(a.laengs[0], 0.0, a.laengs[1]), Vec3::new(a.vor[0], 0.0, a.vor[1]));
    for (e, n) in [
        ([unten(l[0], q[0]), unten(l[1], q[0]), oben(l1, q0), oben(l0, q0)], z * -1.0),
        ([unten(l[0], q[1]), unten(l[1], q[1]), oben(l1, q1), oben(l0, q1)], z),
        ([unten(l[0], q[0]), unten(l[0], q[1]), oben(l0, q1), oben(l0, q0)], x * -1.0),
        ([unten(l[1], q[0]), unten(l[1], q[1]), oben(l1, q1), oben(l1, q0)], x),
    ] {
        b.viereck(st::BETON, N, e, (n * 0.8 + Vec3::Y * 0.6).normalize_or_zero(), [uv(l0, q0), uv(l1, q0), uv(l1, q0 + 0.03), uv(l0, q0 + 0.03)]);
    }
}

/// a cross on its post: two boards, white with red ends
pub fn kreuz(b: &mut Bau, ort: Vec3, nach: Vec3, zur_mitte: Vec3) {
    saeule(b, st::STAHL_GRAU, I, ort - Vec3::new(0.0, 0.3, 0.0), ort.y + 2.78, [0.045, 0.045], 6, 1.0);
    for k in [-1.0, 1.0] {
        let d = (zur_mitte * k + Vec3::new(0.0, 0.62, 0.0)).normalize_or_zero();
        let m = ort + Vec3::new(0.0, 2.45, 0.0) + nach * (0.062 + 0.012 * k);
        let n = d.cross(nach);
        quader(b, st::WEISS, I, m, [d, n, nach], [0.42, 0.085, 0.006], 1.0);
        for e in [-1.0, 1.0] {
            quader(b, st::ROT, I, m + d * (0.53 * e), [d, n, nach], [0.12, 0.085, 0.006], 1.0);
        }
    }
}

/// what stands beside it: cross, lamps, the barrier with its drive; a sign some way before it
pub fn daneben(w: &Welt, b: &mut Bau, k: &Kante, x: &Bahnstelle) {
    if x.folgt {
        return;
    }
    let hin = k.richtung(x.s);
    let halb = k.breite(x.s)[0];
    let d = x.schranke(hin, halb);
    for v in [1.0f32, -1.0] {
        // (as he comes: his right)
        let s = x.s - v * (d + x.vor[usize::from(v < 0.0)]);
        if s < 0.5 || s > k.lang() - 0.5 {
            continue;
        }
        let p = punkt(k, s, v * (halb + 0.9)).p;
        let r = k.richtung(s);
        let nach = Vec3::new((-r.0 * v) as f64, 0.0, (-r.1 * v) as f64);
        let zur_mitte = Vec3::new((r.1 * v) as f64, 0.0, (-r.0 * v) as f64);
        let y = if k.profil.bord { max(boden(w.l, p[0], p[1]), punkt(k, s, 0.0).y as f64 + BORD as f64) } else { max(boden(w.l, p[0], p[1]), x.y as f64 - 0.5) };
        let ort = Vec3::new(p[0], y, p[1]);
        if !k.strasse() || halb < 2.4 {
            kreuz(b, ort, nach, zur_mitte);
            continue;
        }
        let ort = ort + nach * 0.55;
        kreuz(b, ort, nach, zur_mitte);
        // (its lamps on a black board with a white edge)
        quader(b, st::WEISS, I, ort + Vec3::new(0.0, 1.72, 0.0) + nach * 0.075, [zur_mitte, Vec3::Y, nach], [0.20, 0.35, 0.012], 1.0);
        quader(b, st::SCHWARZ, I, ort + Vec3::new(0.0, 1.72, 0.0) + nach * 0.10, [zur_mitte, Vec3::Y, nach], [0.17, 0.32, 0.03], 1.0);
        for h in [0.14, -0.14] {
            // (dark; a hood over each)
            let m = ort + Vec3::new(0.0, 1.72 + h, 0.0) + nach * 0.135;
            quader(b, st::KERAMIK, I, m, [zur_mitte, Vec3::Y, nach], [0.075, 0.075, 0.012], 1.0);
            quader(b, st::SCHWARZ, I, m + Vec3::new(0.0, 0.088, 0.0) + nach * 0.06, [zur_mitte, Vec3::Y, nach], [0.09, 0.008, 0.07], 1.0);
        }
        // ---- the barrier: its foot, its drive, the boom upright, weights behind its axle
        let a = Vec3::new(p[0], y, p[1]);
        quader(b, st::BETON, I, a + Vec3::new(0.0, 0.03, 0.0), [zur_mitte, Vec3::Y, nach], [0.34, 0.12, 0.38], 1.0);
        quader(b, st::STAHL_GRAU, I, a + Vec3::new(0.0, 0.62, 0.0), [zur_mitte, Vec3::Y, nach], [0.20, 0.50, 0.26], 1.0);
        quader(b, st::STAHL_GRAU, I, a + Vec3::new(0.0, 1.14, 0.0), [zur_mitte, Vec3::Y, nach], [0.23, 0.025, 0.29], 1.0);
        for z in [-1.0, 1.0] {
            quader(b, st::ROTWEISS, I, a + Vec3::new(0.0, 0.62, 0.0) + nach * (0.264 * z), [zur_mitte, Vec3::Y, nach], [0.16, 0.10, 0.004], 1.0);
        }
        let wurzel = a + Vec3::new(0.0, 0.98, 0.0) - nach * 0.36;
        let lang = halb as f64 + 0.75;
        let (s, c) = physics::math::sincos(1.50);
        let dir = zur_mitte * c + Vec3::new(0.0, s, 0.0);
        let q = (Vec3::Y * c - zur_mitte * s).normalize_or_zero();
        balken(b, st::STAHL_GRAU, I, wurzel, wurzel + nach * 0.14, 0.12, 0.12, Vec3::Y, 1.0);
        // (its red and white by lengths; thinner towards its tip)
        let n = (lang / 0.6) as usize + 1;
        for i in 0..n {
            let (x0, x1) = (lang * i as f64 / n as f64, lang * (i as f64 + 1.0) / n as f64);
            let dick = 0.062 - 0.024 * (i as f64 / n as f64);
            quader(b, if i % 2 == 0 { st::ROT } else { st::WEISS }, I, wurzel + dir * (0.5 * (x0 + x1)), [dir, q, nach], [0.5 * (x1 - x0), dick, 0.032], 1.0);
        }
        balken(b, st::STAHL_GRAU, I, wurzel, wurzel - dir * 0.62, 0.09, 0.10, q, 1.0);
        quader(b, st::SCHWARZ, I, wurzel - dir * 0.62, [dir, q, nach], [0.17, 0.16, 0.07], 1.0);
        // ---- 90 m before it: the triangle with the gate
        let s = x.s - v * 90.0;
        if s > k.ab[0] + 4.0 && s < k.lang() - k.ab[1] - 4.0 && !k.oben(s) {
            let p = punkt(k, s, v * (k.breite(s)[0] + if k.profil.bord { 0.5 } else { 1.2 })).p;
            let r = k.richtung(s);
            schild(b, Vec3::new(p[0], boden(w.l, p[0], p[1]), p[1]), Vec3::new((-r.0 * v) as f64, 0.0, (-r.1 * v) as f64), 2.0, zeichen::BAHN, 0.42);
        }
    }
}

// bild_land/haeuser/technik -- what stands in works, yards, baths, ports, on car parks: each a mesh made once, as in dinge.rs (the foot at the origin, the
// front to +z), but of materials with a pattern in metres (stoffe.rs, stoffe_anlagen.rs), and large: a basin with its bridge, a bay of a switchyard
//
//   mod        the builder: boxes and rings with their pattern, water, railings, catwalks, pipes, insulators, ropes
//   klaer      basins, digesters, gas: a sewage works
//   strom      transformers, bays of a switchyard
//   bad        pools, a diving tower, a slide
//   haufen     heaps of sand and stone, with boxes and without; scrap
//   maschinen  a tractor, a trailer, an excavator, a forklift
//   hof        what lies in yards and by the quay, conveyors, masts of lamps
//   park       what belongs to a car park, a filling station, a pitch
//
// Which variant one is says the crate (Ding::wurf), not chance.

mod bad;
mod haufen;
pub(super) use haufen::lose;
mod hof;
mod klaer;
pub mod maschinen;
mod park;
mod strom;

use alloc::vec::Vec;

use landstrich::math::{cos, sin};
use landstrich::typen::Dingart;

use super::dinge::{Modell, W};
use super::farben::{self, Fach};
use super::form::{einheit, kreuz, minus, mitte, plus, punkt, wurzel, Muster, V};
use super::stoffe::{BETON, GLATT, LACK};
use super::stoffe_anlagen::{Schild, GITTERROST, LACKIERT, SCHILDER, VERZINKT};
use crate::bild_land::Stoff;

pub(super) const TAU: f32 = core::f32::consts::TAU;

/// how large, how it is told apart from afar: variants, is it seen from the air
struct Art(Dingart, u8, bool);

const ARTEN: [Art; 48] = {
    use Dingart as D;
    [
        Art(D::Rundbecken, 5, true), Art(D::Belebung, 3, true), Art(D::Absetzbecken, 3, true), Art(D::Sandfang, 1, true), Art(D::Faulturm, 2, true), Art(D::Gasblase, 1, true), Art(D::Rohrleitung, 2, true),
        Art(D::Umspanner, 2, true), Art(D::Schaltfeld, 3, true),
        Art(D::Schwimmbecken, 4, true), Art(D::Planschbecken, 1, true), Art(D::Sprungturm, 1, true), Art(D::Wasserrutsche, 1, true), Art(D::Fussbecken, 1, false), Art(D::Liegen, 2, false),
        Art(D::Haufen, 14, true), Art(D::Schuettbox, 7, true), Art(D::Schrotthaufen, 3, true),
        Art(D::Wagenbox, 1, true), Art(D::Parkschranke, 1, false), Art(D::Parkautomat, 1, false), Art(D::Tafel, 8, false), Art(D::Ladesaeule, 1, false),
        Art(D::Gitterboxen, 3, true), Art(D::Reifenstapel, 2, false), Art(D::Wrackstapel, 2, true), Art(D::Stahllager, 2, true), Art(D::Betonteile, 2, true), Art(D::Ballen, 3, true), Art(D::Kleintank, 2, true),
        Art(D::Buerocontainer, 3, true), Art(D::Foerderband, 2, true), Art(D::Siebanlage, 1, true), Art(D::Lichtmast, 2, true), Art(D::Containerstapel, 9, true), Art(D::Schiffspoller, 1, false),
        Art(D::Zapfinsel, 2, true), Art(D::Preistafel, 2, true), Art(D::Trainerbank, 1, true), Art(D::Spielstand, 1, true), Art(D::Bandbruecke, 1, true), Art(D::Pflanztisch, 3, true), Art(D::Folientunnel, 1, true),
        Art(D::Grab, 6, false), Art(D::Kuehlaggregat, 1, true), Art(D::Loeschteich, 1, true), Art(D::Uebungsturm, 1, true), Art(D::Auslauf, 1, false),
    ]
};

fn art(a: Dingart) -> Option<&'static Art> {
    ARTEN.iter().find(|x| x.0 == a)
}

/// variants of a kind (None: it is none of these)
pub fn zahl(a: Dingart) -> Option<usize> {
    art(a).map(|a| a.1 as usize)
}

/// (it comes with the town's middle stage)
pub fn gross(a: Dingart) -> bool {
    art(a).is_some_and(|a| a.2)
}

pub fn modell(a: Dingart, v: usize) -> Option<Modell> {
    use Dingart as D;
    art(a)?;
    Some(match a {
        D::Rundbecken | D::Belebung | D::Absetzbecken | D::Sandfang | D::Faulturm | D::Gasblase | D::Rohrleitung | D::Auslauf => klaer::modell(a, v),
        D::Umspanner | D::Schaltfeld => strom::modell(a, v),
        D::Schwimmbecken | D::Planschbecken | D::Sprungturm | D::Wasserrutsche | D::Fussbecken | D::Liegen | D::Loeschteich => bad::modell(a, v),
        D::Haufen | D::Schuettbox | D::Schrotthaufen => haufen::modell(a, v),
        D::Wagenbox | D::Parkschranke | D::Parkautomat | D::Tafel | D::Ladesaeule | D::Zapfinsel | D::Preistafel | D::Trainerbank | D::Spielstand | D::Grab => park::modell(a, v),
        _ => hof::modell(a, v),
    })
}

/// (for tests) every basin's water lies below the top of its walls, near by and from afar: which do not
pub fn becken_pruefen() -> Vec<alloc::string::String> {
    use super::stoffe_anlagen::{BADEWASSER, BELEBT, KACHEL, KACHEL_BLAU, KLAR, SCHLAMM};
    use Dingart as D;
    let mut falsch = Vec::new();
    for a in [D::Rundbecken, D::Belebung, D::Absetzbecken, D::Sandfang, D::Schwimmbecken, D::Planschbecken, D::Loeschteich] {
        for v in 0..zahl(a).unwrap_or(0) {
            let Some(m) = modell(a, v) else { continue };
            for (stufe, teile) in [("nah", &m.nah), ("fern", &m.fern)] {
                // (the rim: what is highest of concrete and tiles farther out than the water)
                let (mut w, mut weit) = (f32::MIN, [0.0f32; 2]);
                for p in teile.iter().filter(|t| [KLAR, BELEBT, SCHLAMM, BADEWASSER].contains(&t.0)).flat_map(|t| t.1.0.iter()) {
                    w = w.max(p[1]);
                    weit = [weit[0].max(p[0].abs()), weit[1].max(p[2].abs())];
                }
                let r = teile.iter().filter(|t| [BETON, KACHEL, KACHEL_BLAU].contains(&t.0)).flat_map(|t| t.1.0.iter()).filter(|p| p[0].abs() > weit[0] + 0.02 || p[2].abs() > weit[1] + 0.02).map(|p| p[1]).fold(f32::MIN, f32::max);
                if w == f32::MIN {
                    // (the fifth round one has a lid)
                    if (a, v) != (D::Rundbecken, 4) {
                        falsch.push(alloc::format!("{a:?} {v} {stufe}: kein Wasser"));
                    }
                    continue;
                }
                if w > r - 0.05 {
                    falsch.push(alloc::format!("{a:?} {v} {stufe}: Wasser {w:.2}, Rand {r:.2}"));
                }
            }
        }
    }
    falsch
}

/// two stages of one body
fn stufen(nah: W, fern: W, weg: f32, wechsel: f32) -> Modell {
    Modell { nah: nah.fertig(), fern: fern.fertig(), weg, wechsel }
}

fn eine(nah: W, weg: f32) -> Modell {
    Modell { nah: nah.fertig(), fern: Vec::new(), weg, wechsel: 0.0 }
}

/// about the vertical at (x, z) by w: across, along
fn um(x: f32, z: f32, w: f32) -> impl Fn(f32, f32, f32) -> V {
    let (s, c) = (sin(w), cos(w));
    move |a, y, b| [x + a * c + b * s, y, z - a * s + b * c]
}

impl W {
    /// a box with its material's pattern: its middle (x, z), its size, from y0 to y1
    fn quader(&mut self, s: Stoff, f: Fach, [x, z]: [f32; 2], [b, l]: [f32; 2], y: [f32; 2]) {
        self.quader_an(s, f, [x, z], [b, l], y, 0.0);
    }

    /// the same turned about the vertical (0: its length along z)
    fn quader_an(&mut self, s: Stoff, f: Fach, [x, z]: [f32; 2], [b, l]: [f32; 2], y: [f32; 2], w: f32) {
        let (sn, c) = (sin(w), cos(w));
        self.b.kasten(s, Muster::Meter(f), [x, 0.0, z], (c, -sn), (sn, c), [0.5 * b, 0.5 * l], y, y[0] > 0.4);
    }

    /// a face with its material's pattern: its first side along, its last side up
    pub(super) fn platte(&mut self, s: Stoff, f: Fach, p: &[V], n: V) {
        let u = einheit(minus(p[1], p[0]));
        let n = einheit(n);
        let v = kreuz(n, u);
        let v = if punkt(v, minus(p[p.len() - 1], p[0])) < 0.0 { [-v[0], -v[1], -v[2]] } else { v };
        let q: Vec<[f32; 2]> = p.iter().map(|e| { let d = minus(*e, p[0]); [punkt(d, u) + 0.31 * (p[0][0] + p[0][2]).abs(), punkt(d, v).max(0.0)] }).collect();
        self.b.wand(s, Muster::Meter(f), p, n, &q);
    }

    fn platte_beide(&mut self, s: Stoff, f: Fach, p: &[V], n: V) {
        self.platte(s, f, p, n);
        self.platte(s, f, p, [-n[0], -n[1], -n[2]]);
    }

    /// a level face of a material of its own (water, heaps, gratings): `je` m a repeat
    fn ebene(&mut self, s: Stoff, je: f32, p: &[V]) {
        let uv: Vec<[f32; 2]> = p.iter().map(|q| [q[0] / je, q[2] / je]).collect();
        self.b.flaeche(s, p, [0.0, 1.0, 0.0], &uv);
    }

    /// a level round
    fn scheibe(&mut self, s: Stoff, je: f32, m: V, r: f32, n: usize) {
        let e = |i: usize| { let w = i as f32 * TAU / n as f32; [m[0] + r * cos(w), m[1], m[2] + r * sin(w)] };
        for i in (0..n).step_by(3) {
            let p: Vec<V> = core::iter::once(m).chain((i..=(i + 3).min(n)).map(e)).collect();
            self.ebene(s, je, &p);
        }
    }

    /// a wall that runs round: its outline [radius, height] from outside below, over its top, down inside; from angle w[0] to w[1] in n pieces
    fn ring(&mut self, s: Stoff, f: Fach, [x, z]: [f32; 2], profil: &[[f32; 2]], n: usize, w: [f32; 2]) {
        let e = |i: usize, p: [f32; 2]| { let a = w[0] + (w[1] - w[0]) * i as f32 / n as f32; [x + p[0] * cos(a), p[1], z + p[0] * sin(a)] };
        for k in profil.windows(2) {
            let (dr, dy) = (k[1][0] - k[0][0], k[1][1] - k[0][1]);
            let l = wurzel(dr * dr + dy * dy).max(1e-4);
            let r = 0.5 * (k[0][0] + k[1][0]);
            for i in 0..n {
                let a = w[0] + (w[1] - w[0]) * (i as f32 + 0.5) / n as f32;
                let je = r * (w[1] - w[0]) / n as f32;
                let u = i as f32 * je;
                let nn = [cos(a) * dy / l, -dr / l, sin(a) * dy / l];
                self.b.wand(s, Muster::Meter(f), &[e(i, k[0]), e(i + 1, k[0]), e(i + 1, k[1]), e(i, k[1])], nn, &[[u, 0.0], [u + je, 0.0], [u + je, l], [u, l]]);
            }
        }
    }

    /// a smooth round body with its material's pattern
    pub(super) fn walze(&mut self, s: Stoff, f: Fach, m: V, profil: &[[f32; 2]], n: usize) {
        for k in profil.windows(2) {
            let (dr, dy) = (k[1][0] - k[0][0], k[1][1] - k[0][1]);
            let l = wurzel(dr * dr + dy * dy).max(1e-4);
            let netz = self.b.netz(s);
            let o = netz.0.len() as u32;
            let mut hoch = 0.0f32;
            let mut reihen = 0u32;
            // (higher than a colour's field: in pieces)
            while hoch < l - 1e-3 {
                let bis = (hoch + 4.0).min(l);
                for (t, v) in [(hoch, 0.0f32), (bis, bis - hoch)] {
                    let q = [k[0][0] + dr * t / l, k[0][1] + dy * t / l];
                    for i in 0..=n {
                        let a = i as f32 * TAU / n as f32;
                        netz.0.push([m[0] + q[0] * cos(a), m[1] + q[1], m[2] + q[0] * sin(a)]);
                        netz.1.push([cos(a) * dy / l, -dr / l, sin(a) * dy / l]);
                        netz.2.push(f.an(a * k[0][0].max(k[1][0]), v));
                    }
                }
                let e = n as u32 + 1;
                for i in 0..n as u32 {
                    let a = o + reihen * 2 * e + i;
                    netz.3.extend([a, a + e, a + 1, a + 1, a + e, a + e + 1]);
                }
                reihen += 1;
                hoch = bis;
            }
        }
    }

    /// a body turned about the axis from a to b: `profil` [how far along, radius], its outside to the left of the way it goes (a closed tube: 0,0; 0,r; l,r; l,0)
    fn achse(&mut self, s: Stoff, f: Fach, a: V, b: V, profil: &[[f32; 2]], n: usize) {
        let d = einheit(minus(b, a));
        let u = einheit(kreuz(d, if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let v = kreuz(d, u);
        for k in profil.windows(2) {
            let (dt, dr) = (k[1][0] - k[0][0], k[1][1] - k[0][1]);
            let l = wurzel(dt * dt + dr * dr).max(1e-4);
            let netz = self.b.netz(s);
            let o = netz.0.len() as u32;
            for (q, h) in [(k[0], 0.0f32), (k[1], l.min(4.4))] {
                for i in 0..=n {
                    let w = i as f32 * TAU / n as f32;
                    let r = [u[0] * cos(w) + v[0] * sin(w), u[1] * cos(w) + v[1] * sin(w), u[2] * cos(w) + v[2] * sin(w)];
                    netz.0.push([a[0] + d[0] * q[0] + r[0] * q[1], a[1] + d[1] * q[0] + r[1] * q[1], a[2] + d[2] * q[0] + r[2] * q[1]]);
                    netz.1.push(core::array::from_fn(|c| (r[c] * dt - d[c] * dr) / l));
                    netz.2.push(f.an(w * k[0][1].max(k[1][1]), h));
                }
            }
            let e = n as u32 + 1;
            for i in 0..n as u32 {
                let q = o + i;
                netz.3.extend([q, q + 1, q + e, q + 1, q + e + 1, q + e]);
            }
        }
    }

    /// a round bar, closed at both ends
    pub(super) fn rolle(&mut self, s: Stoff, f: Fach, a: V, b: V, r: f32, n: usize) {
        let l = { let d = minus(b, a); wurzel(punkt(d, d)) };
        self.achse(s, f, a, b, &[[0.0, 0.0], [0.0, r], [l, r], [l, 0.0]], n);
    }

    /// a box of a material of its own (scrap, a hedge), `je` m a repeat
    fn block(&mut self, s: Stoff, je: f32, [x, z]: [f32; 2], [b, l]: [f32; 2], y: [f32; 2], w: f32) {
        let p = um(x, z, w);
        let (a, c) = (0.5 * b, 0.5 * l);
        let o = x * 0.37 + z * 0.61 + y[0];
        for (e, n, breit) in [([p(-a, y[0], c), p(a, y[0], c), p(a, y[1], c), p(-a, y[1], c)], [sin(w), 0.0, cos(w)], b), ([p(a, y[0], -c), p(-a, y[0], -c), p(-a, y[1], -c), p(a, y[1], -c)], [-sin(w), 0.0, -cos(w)], b), ([p(a, y[0], c), p(a, y[0], -c), p(a, y[1], -c), p(a, y[1], c)], [cos(w), 0.0, -sin(w)], l), ([p(-a, y[0], -c), p(-a, y[0], c), p(-a, y[1], c), p(-a, y[1], -c)], [-cos(w), 0.0, sin(w)], l)] {
            let h = y[1] - y[0];
            self.b.flaeche(s, &e, n, &[[o, 0.0], [o + breit / je, 0.0], [o + breit / je, h / je], [o, h / je]]);
        }
        self.b.flaeche(s, &[p(-a, y[1], c), p(a, y[1], c), p(a, y[1], -c), p(-a, y[1], -c)], [0.0, 1.0, 0.0], &[[o, 0.0], [o + b / je, 0.0], [o + b / je, l / je], [o, l / je]]);
    }

    /// a pipe along points, a collar at every bend and at both ends
    fn leitung(&mut self, s: Stoff, f: Fach, p: &[V], r: f32, n: usize, kragen: bool) {
        for k in p.windows(2) {
            self.rolle(s, f, k[0], k[1], r, n);
        }
        for (i, q) in p.iter().enumerate() {
            if i > 0 && i + 1 < p.len() {
                self.b.dreh(s, f, [q[0], q[1] - r, q[2]], &[[0.0, 0.0], [0.75 * r, 0.25 * r], [r, r], [0.75 * r, 1.75 * r], [0.0, 2.0 * r]], n);
            }
        }
        if kragen {
            for k in p.windows(2) {
                let d = einheit(minus(k[1], k[0]));
                for (o, z) in [(k[0], 1.0f32), (k[1], -1.0)] {
                    let a = plus(o, [d[0] * z * 1.1 * r, d[1] * z * 1.1 * r, d[2] * z * 1.1 * r]);
                    self.rolle(s, f, a, plus(a, [d[0] * z * 0.06, d[1] * z * 0.06, d[2] * z * 0.06]), 1.45 * r, n);
                }
            }
        }
    }

    /// posts and two rails along points; `ring`: back to the first
    fn gelaender(&mut self, p: &[V], hoch: f32, je: f32, ring: bool) {
        let f = farben::ZINK;
        let mut alle = p.to_vec();
        if ring {
            alle.push(p[0]);
        }
        for k in alle.windows(2) {
            let l = { let d = minus(k[1], k[0]); wurzel(punkt(d, d)) };
            let n = ((l / je + 0.5) as usize).max(1);
            for i in 0..n {
                let q = mitte(k[0], k[1], i as f32 / n as f32);
                self.b.stab(VERZINKT, f, q, plus(q, [0.0, hoch, 0.0]), 0.045);
            }
            for h in [hoch, 0.52 * hoch] {
                self.b.stab(VERZINKT, f, plus(k[0], [0.0, h, 0.0]), plus(k[1], [0.0, h, 0.0]), if h == hoch { 0.05 } else { 0.035 });
            }
        }
        if !ring && let Some(q) = p.last() {
            self.b.stab(VERZINKT, f, *q, plus(*q, [0.0, hoch, 0.0]), 0.045);
        }
    }

    /// a way of gratings from a to b, `b` broad, on two beams, railings on both sides
    fn laufsteg(&mut self, a: V, e: V, breit: f32, rand: bool) {
        let d = einheit(minus(e, a));
        let q = einheit([d[2], 0.0, -d[0]]);
        let s = |o: V, k: f32, y: f32| [o[0] + q[0] * k, o[1] + y, o[2] + q[2] * k];
        let h = 0.5 * breit;
        self.ebene(GITTERROST, 1.0, &[s(a, -h, 0.0), s(e, -h, 0.0), s(e, h, 0.0), s(a, h, 0.0)]);
        for k in [-h, h] {
            // (a beam: its web, its flanges)
            let (o, u) = (0.02, -0.24);
            for (x0, x1, y0, y1) in [(k - 0.05, k + 0.05, o - 0.015, o), (k - 0.05, k + 0.05, u, u + 0.015), (k - 0.008, k + 0.008, u, o)] {
                self.balken_an(LACKIERT, farben::ZINK, a, e, q, [x0, x1], [y0, y1]);
            }
            if rand {
                self.gelaender(&[s(a, k, 0.02), s(e, k, 0.02)], 1.1, 1.8, false);
            }
        }
    }

    /// a bar with a rectangular section from a to e: q its way across, x from .. to, y from .. to
    #[allow(clippy::too_many_arguments)]
    fn balken_an(&mut self, s: Stoff, f: Fach, a: V, e: V, q: V, x: [f32; 2], y: [f32; 2]) {
        let p = |o: V, i: usize, k: usize| [o[0] + q[0] * x[i], o[1] + y[k], o[2] + q[2] * x[i]];
        self.platte(s, f, &[p(a, 0, 1), p(e, 0, 1), p(e, 1, 1), p(a, 1, 1)], [0.0, 1.0, 0.0]);
        self.platte(s, f, &[p(a, 0, 0), p(e, 0, 0), p(e, 1, 0), p(a, 1, 0)], [0.0, -1.0, 0.0]);
        self.platte(s, f, &[p(a, 0, 0), p(e, 0, 0), p(e, 0, 1), p(a, 0, 1)], [-q[0], 0.0, -q[2]]);
        self.platte(s, f, &[p(a, 1, 0), p(e, 1, 0), p(e, 1, 1), p(a, 1, 1)], [q[0], 0.0, q[2]]);
        let d = einheit(minus(e, a));
        self.platte(s, f, &[p(a, 0, 0), p(a, 1, 0), p(a, 1, 1), p(a, 0, 1)], [-d[0], -d[1], -d[2]]);
        self.platte(s, f, &[p(e, 0, 0), p(e, 1, 0), p(e, 1, 1), p(e, 0, 1)], d);
    }

    /// a ladder at (x, z) leaning on a wall to w, from y0 to y1
    fn leiter(&mut self, x: f32, z: f32, w: f32, y: [f32; 2]) {
        let p = um(x, z, w);
        for a in [-0.21f32, 0.21] {
            self.b.stab(VERZINKT, farben::ZINK, p(a, y[0], 0.0), p(a, y[1], 0.0), 0.045);
        }
        for i in 1..((y[1] - y[0]) / 0.30) as i32 {
            let h = y[0] + 0.30 * i as f32;
            self.b.stab(VERZINKT, farben::ZINK, p(-0.2, h, 0.0), p(0.2, h, 0.0), 0.028);
        }
    }

    /// stairs of gratings from (x, z) up to `hoch` towards w, with their railings
    fn treppe(&mut self, x: f32, z: f32, w: f32, breit: f32, hoch: f32, tief: f32) {
        let p = um(x, z, w);
        let n = ((hoch / 0.19 + 0.5) as i32).max(1);
        for i in 0..n {
            let (y, t) = (hoch * (i + 1) as f32 / n as f32, tief * i as f32 / n as f32);
            let e = tief / n as f32 + 0.03;
            let h = 0.5 * breit;
            self.ebene(GITTERROST, 1.0, &[p(-h, y, t), p(h, y, t), p(h, y, t + e), p(-h, y, t + e)]);
            self.platte(LACKIERT, farben::ZINK, &[p(-h, y - 0.04, t), p(h, y - 0.04, t), p(h, y, t), p(-h, y, t)], [-sin(w), 0.0, -cos(w)]);
        }
        for a in [-0.5 * breit, 0.5 * breit] {
            self.b.stab(LACKIERT, farben::ZINK, p(a, 0.0, -0.05), p(a, hoch, tief), 0.10);
            self.b.stab(VERZINKT, farben::ZINK, p(a, 1.0, 0.0), p(a, hoch + 1.0, tief), 0.045);
            for i in 0..=((tief / 1.2) as i32).max(1) {
                let t = i as f32 / ((tief / 1.2) as i32).max(1) as f32;
                self.b.stab(VERZINKT, farben::ZINK, p(a, hoch * t, tief * t), p(a, hoch * t + 1.0, tief * t), 0.04);
            }
        }
    }

    /// a post insulator or a bushing from a to b: a core with sheds, glazed
    fn isolator(&mut self, a: V, b: V, r: f32, n: usize) {
        self.schirme(farben::TUER_BRAUN, a, b, r, n);
    }

    fn schirme(&mut self, f: Fach, a: V, b: V, r: f32, n: usize) {
        self.b.rohr(LACK, f, a, b, [0.55 * r, 0.50 * r], 6);
        let d = einheit(minus(b, a));
        for i in 0..n {
            let q = mitte(a, b, (i as f32 + 0.5) / n as f32);
            let l = { let e = minus(b, a); wurzel(punkt(e, e)) } / n as f32;
            let o = [q[0] - d[0] * 0.22 * l, q[1] - d[1] * 0.22 * l, q[2] - d[2] * 0.22 * l];
            let e = [q[0] + d[0] * 0.18 * l, q[1] + d[1] * 0.18 * l, q[2] + d[2] * 0.18 * l];
            self.b.rohr(LACK, f, o, e, [r, 0.5 * r], 8);
            self.b.rohr(LACK, f, e, o, [0.5 * r, r], 8);
        }
    }

    /// a rope from a to b that hangs through by `tief`
    fn seil(&mut self, f: Fach, a: V, b: V, tief: f32, d: f32) {
        const N: usize = 6;
        let p = |i: usize| { let t = i as f32 / N as f32; let q = mitte(a, b, t); [q[0], q[1] - 4.0 * tief * t * (1.0 - t), q[2]] };
        for i in 0..N {
            self.b.stab(GLATT, f, p(i), p(i + 1), d);
        }
    }

    /// four legs or an arm of lattice from a to b, d0 thick there, d1 here
    fn gitter(&mut self, s: Stoff, f: Fach, a: V, b: V, d: [f32; 2], felder: usize, dick: f32) {
        let r = einheit(minus(b, a));
        let q = if r[1].abs() > 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = einheit(kreuz(r, q));
        let v = kreuz(r, u);
        let e = |t: f32, i: usize| -> V {
            let (p, q) = [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)][i % 4];
            let g = d[0] + (d[1] - d[0]) * t;
            core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t + g * (p * u[k] + q * v[k]))
        };
        for i in 0..4 {
            self.b.stab(s, f, e(0.0, i), e(1.0, i), dick);
            for k in 0..felder {
                let (o, p) = (k as f32 / felder as f32, (k + 1) as f32 / felder as f32);
                let (x, y) = if (k + i) % 2 == 0 { (i, i + 1) } else { (i + 1, i) };
                self.b.stab(s, f, e(o, x), e(p, y), 0.6 * dick);
                self.b.stab(s, f, e(p, i), e(p, i + 1), 0.6 * dick);
            }
        }
    }

    /// a sign: its middle, its size, looking to w; its back is sheet
    fn schild(&mut self, t: Schild, m: V, [b, h]: [f32; 2], w: f32) {
        let p = um(m[0], m[2], w);
        let e = |a: f32, y: f32, d: f32| p(a * 0.5 * b, m[1] + y * 0.5 * h, d);
        let n = [sin(w), 0.0, cos(w)];
        self.b.flaeche(SCHILDER, &[e(-1.0, -1.0, 0.012), e(1.0, -1.0, 0.012), e(1.0, 1.0, 0.012), e(-1.0, 1.0, 0.012)], n, &[t.an(0.0, 0.0), t.an(1.0, 0.0), t.an(1.0, 1.0), t.an(0.0, 1.0)]);
        self.platte(VERZINKT, farben::ZINK, &[e(-1.0, -1.0, -0.012), e(1.0, -1.0, -0.012), e(1.0, 1.0, -0.012), e(-1.0, 1.0, -0.012)], [-n[0], 0.0, -n[2]]);
    }

    /// a foundation block a little out of the ground
    fn fundament(&mut self, x: f32, z: f32, b: f32, l: f32) {
        self.quader(BETON, farben::BETON, [x, z], [b, l], [-0.4, 0.16]);
    }
}

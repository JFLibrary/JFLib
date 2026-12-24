// hoehenbau -- (the terrain wave, S38) the ground's grids made from the approved points and the plan (game2 --hoehenbau OUT --plan citymap.jfs
// --punkte hoehenpunkte.jfs [--bild DIR]; apps/game2/tools/gelaende.py calls it): content/stadt/gelaende_daten.jfs.  A tool, no part of the game
//
//   1. a smooth surface through the points: the thin plate over them (r² ln r), solved once
//   2. cut into it: the river's bed outside the town, the railway's cuttings and dams (its line rises by 1 % at most; where the ground is
//      too high over it, it runs in a tunnel)
//   3. what the ground gives way by, D, so that every street lies level across (its two pavements at one height) and what is flat is flat: the
//      least D (and the least bent) that does it, over every triangle of the grid whose middle lies in a street; conjugate gradients.
//      Then once more, each street now held to its own height of the first time, evened over 60 m along it: a road has no bumps
//   4. rounded to the grid's step, written as differences to what the neighbours say; read back by game2_core::gelaende and measured: grades, cross falls, plots
//
// Only + - * / and square roots, in fixed orders: the same file from the same input on every system.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use game2_core::daten::{Daten, Wert};
use game2_core::gelaende::Gelaende;
use geom::height::Heightfield;
use physics::math::sqrt;

use crate::{arg, out};

type P = [f64; 2];

fn zahl(w: &Wert, n: &str) -> Result<f64, String> {
    w.get(n).and_then(|v| v.zahl()).ok_or_else(|| format!("{n} fehlt"))
}

fn zwei(w: &Wert, n: &str) -> Result<P, String> {
    w.get(n).and_then(|v| v.zahlen::<2>()).ok_or_else(|| format!("{n}: zwei Zahlen erwartet"))
}

fn text<'a>(w: &'a Wert, n: &str) -> &'a str {
    w.get(n).and_then(|v| v.text()).unwrap_or("")
}

fn punkte(w: &Wert, n: &str) -> Vec<P> {
    w.get(n).and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|p| p.zahlen::<2>()).collect()
}

fn liste<'a>(d: &'a Daten, n: &str) -> &'a [Wert] {
    d.get(n).and_then(|w| w.liste()).unwrap_or(&[])
}

/// the natural logarithm of a positive number, by its exponent and the series of artanh
fn ln(x: f64) -> f64 {
    let b = x.to_bits();
    let mut e = ((b >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((b & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let f = (m - 1.0) / (m + 1.0);
    let q = f * f;
    let mut s = 0.0;
    for k in (0..13).rev() {
        s = s * q + 1.0 / (2 * k + 1) as f64;
    }
    e as f64 * core::f64::consts::LN_2 + 2.0 * f * s
}

fn weich(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

// ---------------------------------------------------------------- lines

/// the nearest place of a line: (distance, length along it, the segment, how far to the right)
fn naechste(p: &[P], q: P) -> (f64, f64, usize) {
    let (mut best, mut s) = ((f64::INFINITY, 0.0, 0), 0.0);
    for k in 1..p.len() {
        let (a, b) = (p[k - 1], p[k]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        let t = if l > 0.0 { (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / (l * l)).clamp(0.0, 1.0) } else { 0.0 };
        let (x, z) = (a[0] + d[0] * t - q[0], a[1] + d[1] * t - q[1]);
        let w = sqrt(x * x + z * z);
        if w < best.0 {
            best = (w, s + l * t, k - 1);
        }
        s += l;
    }
    best
}

fn laenge(p: &[P]) -> f64 {
    p.windows(2).map(|w| sqrt((w[1][0] - w[0][0]) * (w[1][0] - w[0][0]) + (w[1][1] - w[0][1]) * (w[1][1] - w[0][1]))).sum()
}

fn entlang(p: &[P], s: f64) -> (P, P) {
    let mut rest = s;
    for k in 1..p.len() {
        let d = [p[k][0] - p[k - 1][0], p[k][1] - p[k - 1][1]];
        let l = sqrt(d[0] * d[0] + d[1] * d[1]);
        if (rest <= l || k + 1 == p.len()) && l > 0.0 {
            let t = (rest / l).min(1.0);
            return ([p[k - 1][0] + d[0] * t, p[k - 1][1] + d[1] * t], [d[0] / l, d[1] / l]);
        }
        rest -= l;
    }
    (p[0], [1.0, 0.0])
}

fn drin(ring: &[P], q: P) -> bool {
    let mut innen = false;
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        if (a[1] <= q[1]) != (b[1] <= q[1]) && q[0] < a[0] + (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) {
            innen = !innen;
        }
    }
    innen
}

/// how far a point is from a ring's area (inside: 0)
fn vom_ring(ring: &[P], q: P) -> f64 {
    if drin(ring, q) {
        return 0.0;
    }
    let mut zu = ring.to_vec();
    zu.push(ring[0]);
    naechste(&zu, q).0
}

// ---------------------------------------------------------------- the plan

struct Strasse {
    name: String,
    /// where its height is given: [metre along it, height], even between them; before the first and behind the last as the ground lies
    profil: Vec<P>,
    /// half its width with the pavements
    halb: f64,
    punkte: Vec<P>,
    kasten: [f64; 4],
}

struct Eben {
    name: String,
    hoehe: f64,
    ring: Vec<P>,
}

struct Bahn {
    punkte: Vec<P>,
    /// every `SCHWELLE` metres: the height of its ground, whether it runs in a tunnel there
    hoehen: Vec<(f64, bool)>,
    halb: f64,
    boeschung: f64,
}

const SCHWELLE: f64 = 4.0;

struct Fluss {
    punkte: Vec<P>,
    breiten: Vec<f64>,
    z: P,
    spiegel: P,
    stadt: P,
    boeschung: f64,
    tiefe: f64,
}

impl Fluss {
    fn hoehe(&self, z: f64) -> f64 {
        self.spiegel[0] + (self.spiegel[1] - self.spiegel[0]) * ((z - self.z[0]) / (self.z[1] - self.z[0]))
    }
}

/// the height a street's profile gives at metre `s`; None: as the ground lies there
fn gegeben(profil: &[P], s: f64) -> Option<f64> {
    let k = profil.windows(2).position(|w| (w[0][0]..=w[1][0]).contains(&s))?;
    let (a, b) = (profil[k], profil[k + 1]);
    Some(a[1] + (b[1] - a[1]) * ((s - a[0]) / (b[0] - a[0])))
}

/// the smooth surface through the points: h(p) = sum w_i phi(|p - p_i|) + a + b x + c z
struct Flaeche {
    p: Vec<P>,
    w: Vec<f64>,
    a: [f64; 3],
}

fn phi(r2: f64) -> f64 {
    0.5 * r2 * ln(r2 + 1e-9)
}

impl Flaeche {
    fn neu(c: &[[f64; 3]]) -> Result<Flaeche, String> {
        // (in kilometres, and a trace of slack: points that contradict each other a little)
        let p: Vec<P> = c.iter().map(|q| [q[0] / 1000.0, q[1] / 1000.0]).collect();
        let n = p.len();
        let m = n + 3;
        let mut a = vec![0.0; m * (m + 1)];
        let breit = m + 1;
        for i in 0..n {
            for j in 0..n {
                let (x, z) = (p[i][0] - p[j][0], p[i][1] - p[j][1]);
                a[i * breit + j] = phi(x * x + z * z) + if i == j { 2e-5 } else { 0.0 };
            }
            for (k, v) in [1.0, p[i][0], p[i][1]].into_iter().enumerate() {
                a[i * breit + n + k] = v;
                a[(n + k) * breit + i] = v;
            }
            a[i * breit + m] = c[i][2];
        }
        for s in 0..m {
            let mut z = s;
            for r in s + 1..m {
                if a[r * breit + s].abs() > a[z * breit + s].abs() {
                    z = r;
                }
            }
            if a[z * breit + s].abs() < 1e-14 {
                return Err(String::from("die Höhenpunkte bestimmen keine Fläche (zwei am selben Ort?)"));
            }
            if z != s {
                for k in 0..breit {
                    a.swap(s * breit + k, z * breit + k);
                }
            }
            for r in s + 1..m {
                let f = a[r * breit + s] / a[s * breit + s];
                if f != 0.0 {
                    for k in s..breit {
                        a[r * breit + k] -= f * a[s * breit + k];
                    }
                }
            }
        }
        let mut x = vec![0.0; m];
        for s in (0..m).rev() {
            let mut v = a[s * breit + m];
            for k in s + 1..m {
                v -= a[s * breit + k] * x[k];
            }
            x[s] = v / a[s * breit + s];
        }
        Ok(Flaeche { p, a: [x[n], x[n + 1], x[n + 2]], w: x[..n].to_vec() })
    }

    fn hoehe(&self, q: P) -> f64 {
        let (x, z) = (q[0] / 1000.0, q[1] / 1000.0);
        let mut h = 0.0;
        for (p, w) in self.p.iter().zip(&self.w) {
            let (dx, dz) = (x - p[0], z - p[1]);
            h += phi(dx * dx + dz * dz) * w;
        }
        h + self.a[0] + self.a[1] * x + self.a[2] * z
    }
}

struct Werk {
    flaeche: Flaeche,
    strassen: Vec<Strasse>,
    eben: Vec<Eben>,
    bahnen: Vec<Bahn>,
    fluss: Fluss,
    parzellen: Vec<Vec<P>>,
    /// the houses' fronts: a, b, and how deep
    fronten: Vec<(P, P, f64)>,
    tram: Vec<P>,
}

fn kasten(p: &[P]) -> [f64; 4] {
    p.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |k, q| [k[0].min(q[0]), k[1].min(q[1]), k[2].max(q[0]), k[3].max(q[1])])
}

fn werk(plan: &Daten, pkt: &Daten) -> Result<Werk, String> {
    let mut strassen = Vec::new();
    for s in liste(plan, "streets") {
        let p = punkte(s, "points");
        strassen.push(Strasse { name: text(s, "name").to_string(), profil: Vec::new(), halb: 0.5 * zahl(s, "full_width")?, kasten: kasten(&p), punkte: p });
    }
    // ---- the points
    let mut c: Vec<[f64; 3]> = Vec::new();
    let m = pkt.get("markt").ok_or("markt fehlt")?;
    let achse = |n: &str| -> Vec<f64> { m.get(n).and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahl()).collect() };
    for x in achse("x") {
        for z in achse("z") {
            c.push([x, z, zahl(m, "hoehe")?]);
        }
    }
    c.extend(liste(pkt, "punkte").iter().filter_map(|p| p.zahlen::<3>()));
    let f = pkt.get("fluss").ok_or("fluss fehlt")?;
    let r = liste(plan, "rivers").first().ok_or("der Plan hat keinen Fluss")?;
    let teil = |n: &str| f.get(n).ok_or_else(|| format!("fluss.{n} fehlt"));
    let fluss = Fluss {
        punkte: punkte(r, "points"),
        breiten: r.get("widths").and_then(|v| v.liste()).unwrap_or(&[]).iter().filter_map(|v| v.zahl()).collect(),
        z: zwei(f, "z")?,
        spiegel: zwei(f, "spiegel")?,
        stadt: zwei(teil("stadt")?, "z")?,
        boeschung: zahl(f, "boeschung")?,
        tiefe: zahl(f, "tiefe")?,
    };
    if fluss.punkte.len() != fluss.breiten.len() || fluss.punkte.len() < 2 {
        return Err(String::from("der Fluss des Plans: so viele widths wie points erwartet"));
    }
    let (neben, schritt) = (zahl(f, "neben")?, zahl(f, "schritt")?);
    let (bz, bh) = (zwei(teil("bruecke")?, "z")?, zahl(teil("bruecke")?, "hoehe")?);
    let ganz = laenge(&fluss.punkte);
    let mut s = 0.0;
    while s < ganz {
        let q = entlang(&fluss.punkte, s).0;
        let stadt = q[1] > fluss.stadt[0] && q[1] < fluss.stadt[1];
        for (seite, vz) in [("west", -1.0), ("ost", 1.0)] {
            let h = if q[1] > bz[0] && q[1] < bz[1] { bh } else if stadt { zahl(teil("stadt")?, seite)? } else { fluss.hoehe(q[1]) + zahl(teil("frei")?, seite)? };
            c.push([q[0] + vz * neben, q[1], h]);
        }
        s += schritt;
    }
    for g in liste(pkt, "steigungen") {
        let s = strassen.iter_mut().find(|s| s.name == text(g, "name")).ok_or_else(|| format!("keine Straße {}", text(g, "name")))?;
        s.profil = punkte(g, "profil");
        let l = laenge(&s.punkte);
        // (points of the surface too, where asked for)
        let schritt = g.get("schritt").and_then(|v| v.zahl()).unwrap_or(0.0);
        let mut a = 0.0;
        while a < l && schritt > 0.0 {
            if let Some(h) = gegeben(&s.profil, a) {
                let q = entlang(&s.punkte, a).0;
                c.push([q[0], q[1], h]);
            }
            a += schritt;
        }
    }
    let flaeche = Flaeche::neu(&c)?;
    // ---- the railway: level at the station, then towards the ground by at most its grade
    let b = pkt.get("bahnlinie").ok_or("bahnlinie fehlt")?;
    let (bh, be, steigung, tunnel) = (zahl(b, "hoehe")?, zwei(b, "eben")?, zahl(b, "steigung")?, zahl(b, "tunnel")?);
    let mut bahnen = Vec::new();
    for l in liste(plan, "railways") {
        let p = punkte(l, "points");
        let n = (laenge(&p) / SCHWELLE) as usize + 1;
        let orte: Vec<P> = (0..=n).map(|k| entlang(&p, k as f64 * SCHWELLE).0).collect();
        let da = |k: usize| orte[k][1] >= be[0] && orte[k][1] <= be[1];
        let (Some(a), Some(e)) = ((0..=n).find(|&k| da(k)), (0..=n).rev().find(|&k| da(k))) else { continue };
        let mut hoehen = vec![(bh, false); n + 1];
        let weiter = |k: usize, vor: f64| {
            let g = flaeche.hoehe(orte[k]);
            let h = vor + (g - vor).clamp(-steigung * SCHWELLE, steigung * SCHWELLE);
            (h, g - h > tunnel)
        };
        for k in e + 1..=n {
            hoehen[k] = weiter(k, hoehen[k - 1].0);
        }
        for k in (0..a).rev() {
            hoehen[k] = weiter(k, hoehen[k + 1].0);
        }
        bahnen.push(Bahn { punkte: p, hoehen, halb: zahl(b, "halb")?, boeschung: zahl(b, "boeschung")? });
    }
    let eben = liste(pkt, "eben").iter().map(|e| Ok(Eben { name: text(e, "name").to_string(), hoehe: zahl(e, "hoehe")?, ring: punkte(e, "ring") })).collect::<Result<Vec<_>, String>>()?;
    let parzellen = liste(plan, "parcels").iter().map(|p| punkte(p, "ring")).filter(|r| r.len() > 2).collect();
    let mut fronten = Vec::new();
    for p in liste(plan, "parcels") {
        for l in p.get("lots").and_then(|l| l.liste()).unwrap_or(&[]) {
            if let (Ok(a), Ok(b)) = (zwei(l, "a"), zwei(l, "b")) {
                fronten.push((a, b, zahl(l, "depth").unwrap_or(10.0).min(12.0)));
            }
        }
    }
    let tram = liste(plan, "trams").first().map(|t| punkte(t, "points")).unwrap_or_default();
    Ok(Werk { flaeche, strassen, eben, bahnen, fluss, parzellen, fronten, tram })
}

impl Werk {
    /// the ground before the streets are laid in it: the smooth surface, the river's bed, the railway's cuttings and dams
    fn roh(&self, q: P) -> f64 {
        let mut h = self.flaeche.hoehe(q);
        let f = &self.fluss;
        let frei = weich((f.stadt[0] - q[1]).max(q[1] - f.stadt[1]) / 24.0);
        if frei > 0.0 {
            let (d, _, k) = naechste(&f.punkte, q);
            let (a, b) = (f.punkte[k], f.punkte[k + 1]);
            let t = ((q[1] - a[1]) / (b[1] - a[1])).clamp(0.0, 1.0);
            let halb = 0.5 * (f.breiten[k] + (f.breiten[k + 1] - f.breiten[k]) * t);
            let grund = f.hoehe(q[1]) + ((d - halb) * f.boeschung).max(-f.tiefe);
            h += frei * (h.min(grund) - h);
        }
        for b in &self.bahnen {
            let (d, s, _) = naechste(&b.punkte, q);
            if d > 60.0 {
                continue;
            }
            let k = ((s / SCHWELLE) as usize).min(b.hoehen.len() - 2);
            let (a, e) = (b.hoehen[k], b.hoehen[k + 1]);
            if a.1 || e.1 {
                continue;
            }
            let y = a.0 + (e.0 - a.0) * (s / SCHWELLE - k as f64).clamp(0.0, 1.0);
            let m = (d - b.halb).max(0.0) * b.boeschung;
            h = h.clamp(y - m, y + m);
        }
        h
    }
}

// ---------------------------------------------------------------- a grid

struct Gitter {
    name: String,
    x0: f64,
    z0: f64,
    s: f64,
    nx: usize,
    nz: usize,
    einheit: f64,
    /// in steps of `einheit`
    stufen: Vec<i64>,
}

impl Gitter {
    fn ort(&self, k: usize) -> P {
        [self.x0 + (k % self.nx) as f64 * self.s, self.z0 + (k / self.nx) as f64 * self.s]
    }

    /// the surface of its triangles
    fn hoehe(&self, q: P) -> f64 {
        let (u, v) = ((q[0] - self.x0) / self.s, (q[1] - self.z0) / self.s);
        let (i, j) = ((u.max(0.0) as usize).min(self.nx - 2), (v.max(0.0) as usize).min(self.nz - 2));
        let (t, w) = ((u - i as f64).clamp(0.0, 1.0), (v - j as f64).clamp(0.0, 1.0));
        let h = |i: usize, j: usize| self.stufen[j * self.nx + i] as f64 * self.einheit;
        let (a, d) = (h(i, j), h(i + 1, j + 1));
        if t >= w { let b = h(i + 1, j); a + (b - a) * t + (d - b) * w } else { let b = h(i, j + 1); a + (b - a) * w + (d - b) * t }
    }
}

/// a triangle of the grid whose ground must not fall along n: the three corners and their factors
struct Zwang {
    k: [u32; 3],
    c: [f64; 3],
}

/// a corner of the grid in a street, whose height the street's evened profile gives
struct Halt {
    k: usize,
    c: f64,
    h: f64,
}

/// how strongly D holds to 0, bends, gives way to the streets, and holds to their profiles; over how many metres to both sides one is evened
const EPS: f64 = 1.0;
const WEITE: f64 = 14.0;
const STRASSE: f64 = 3000.0;
const PROFIL: f64 = 60.0;
const GLATT: f64 = 30.0;

struct Aufgabe<'a> {
    nx: usize,
    nz: usize,
    mu: f64,
    zwang: &'a [Zwang],
    halt: &'a [Halt],
    fest: &'a [bool],
}

impl Aufgabe<'_> {
    /// y = A d
    fn mal(&self, d: &[f64], lap: &mut [f64], y: &mut [f64]) {
        let nx = self.nx;
        for (v, w) in y.iter_mut().zip(d) {
            *v = EPS * w;
        }
        lap.fill(0.0);
        for j in 1..self.nz - 1 {
            for i in 1..nx - 1 {
                let k = j * nx + i;
                lap[k] = d[k - 1] + d[k + 1] + d[k - nx] + d[k + nx] - 4.0 * d[k];
            }
        }
        for j in 1..self.nz - 1 {
            for i in 1..nx - 1 {
                let k = j * nx + i;
                let l = self.mu * lap[k];
                y[k - 1] += l;
                y[k + 1] += l;
                y[k - nx] += l;
                y[k + nx] += l;
                y[k] -= 4.0 * l;
            }
        }
        for z in self.zwang {
            let [a, b, c] = z.k.map(|k| k as usize);
            let g = z.c[0] * d[a] + z.c[1] * d[b] + z.c[2] * d[c];
            y[a] += z.c[0] * g;
            y[b] += z.c[1] * g;
            y[c] += z.c[2] * g;
        }
        for h in self.halt {
            y[h.k] += h.c * d[h.k];
        }
        for (v, f) in y.iter_mut().zip(self.fest) {
            if *f {
                *v = 0.0;
            }
        }
    }

    /// d (what is given stands in it) so that the ground roh + d is what is asked for -> how many rounds it took
    fn loesen(&self, roh: &[f64], d: &mut [f64]) -> usize {
        let n = d.len();
        let (mut lap, mut y) = (vec![0.0; n], vec![0.0; n]);
        self.mal(d, &mut lap, &mut y);
        let mut res = vec![0.0; n];
        // (preconditioned by the diagonal)
        let mut dia = vec![EPS + 20.0 * self.mu; n];
        for z in self.zwang {
            let q: f64 = (0..3).map(|k| z.c[k] * roh[z.k[k] as usize]).sum();
            for k in 0..3 {
                res[z.k[k] as usize] -= z.c[k] * q;
                dia[z.k[k] as usize] += z.c[k] * z.c[k];
            }
        }
        for h in self.halt {
            res[h.k] += h.c * (h.h - roh[h.k]);
            dia[h.k] += h.c;
        }
        for k in 0..n {
            res[k] = if self.fest[k] { 0.0 } else { res[k] - y[k] };
        }
        let mut zz: Vec<f64> = res.iter().zip(&dia).map(|(r, d)| r / d).collect();
        let mut p = zz.clone();
        let mut rz = skalar(&res, &zz);
        let ziel = rz * 1e-14;
        let mut runden = 0;
        while rz > ziel && rz > 0.0 && runden < 6000 {
            self.mal(&p, &mut lap, &mut y);
            let al = rz / skalar(&p, &y);
            for k in 0..n {
                d[k] += al * p[k];
                res[k] -= al * y[k];
                zz[k] = res[k] / dia[k];
            }
            let neu = skalar(&res, &zz);
            let be = neu / rz;
            rz = neu;
            for k in 0..n {
                p[k] = zz[k] + be * p[k];
            }
            runden += 1;
        }
        runden
    }
}

fn skalar(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn gitter(w: &Werk, r: &Wert, grob: Option<&Gitter>) -> Result<Gitter, String> {
    let mut g = Gitter {
        name: text(r, "name").to_string(),
        x0: zahl(r, "x0")?,
        z0: zahl(r, "z0")?,
        s: zahl(r, "schritt")?,
        nx: zahl(r, "nx")? as usize,
        nz: zahl(r, "nz")? as usize,
        einheit: zahl(r, "einheit")?,
        stufen: Vec::new(),
    };
    let (nx, nz, s) = (g.nx, g.nz, g.s);
    // (a multiple of the coarse step)
    let auf = |v: f64, s: f64| geom::math::floor(v / s) * s == v;
    if nx < 4 || nz < 4 || grob.is_some_and(|k| !auf(g.x0 - k.x0, k.s) || !auf(g.z0 - k.z0, k.s) || !auf((nx - 1) as f64 * s, k.s) || !auf((nz - 1) as f64 * s, k.s)) {
        return Err(format!("das Raster {} liegt nicht auf den Linien des gröbsten", g.name));
    }
    // ---- the ground as it is, row by row on every core
    let fertig = rt::sync::SpinLock::new(Vec::with_capacity(nz));
    let ganz = plat::parallel_for(nz, &|j, _| {
        let z: Vec<f64> = (0..nx).map(|i| w.roh(g.ort(j * nx + i))).collect();
        fertig.lock().push((j, z));
    });
    let mut zeilen = core::mem::take(&mut *fertig.lock());
    if ganz.is_err() || zeilen.len() != nz {
        return Err(String::from("die Zeilen des Rasters wurden nicht fertig"));
    }
    zeilen.sort_unstable_by_key(|z| z.0);
    let roh: Vec<f64> = zeilen.into_iter().flat_map(|z| z.1).collect();
    // ---- what is given: flat places, the border on the coarse grid
    let mut fest = vec![false; nx * nz];
    let mut d = vec![0.0; nx * nz];
    for k in 0..nx * nz {
        let q = g.ort(k);
        if let Some(e) = w.eben.iter().find(|e| vom_ring(&e.ring, q) <= 1.5 * s) {
            (fest[k], d[k]) = (true, e.hoehe - roh[k]);
        }
        let (i, j) = (k % nx, k / nx);
        if let Some(c) = grob.filter(|_| i == 0 || j == 0 || i == nx - 1 || j == nz - 1) {
            (fest[k], d[k]) = (true, c.hoehe(q) - roh[k]);
        }
    }
    // ---- the streets: level across, every triangle whose middle lies in one
    let mut zwang = Vec::new();
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let k = j * nx + i;
            let [x, z] = g.ort(k);
            for (oben, m) in [(true, [x + s * 2.0 / 3.0, z + s / 3.0]), (false, [x + s / 3.0, z + s * 2.0 / 3.0])] {
                for st in &w.strassen {
                    let weit = st.halb + 5.0;
                    let b = st.kasten;
                    if m[0] < b[0] - weit || m[1] < b[1] - weit || m[0] > b[2] + weit || m[1] > b[3] + weit {
                        continue;
                    }
                    let (ab, l, _) = naechste(&st.punkte, m);
                    let kraft = 1.0 - weich((ab - st.halb - 1.0) / 4.0);
                    if kraft <= 0.0 {
                        continue;
                    }
                    let r = entlang(&st.punkte, l).1;
                    let n = [-r[1], r[0]];
                    let f = sqrt(STRASSE * kraft);
                    // (the fall across a cell: n · (dh/dx, dh/dz) of this triangle)
                    let (a, b, c) = (k as u32, if oben { k + 1 } else { k + nx } as u32, (k + nx + 1) as u32);
                    let (erst, dann) = if oben { (n[0], n[1]) } else { (n[1], n[0]) };
                    zwang.push(Zwang { k: [a, b, c], c: [-erst * f, (erst - dann) * f, dann * f] });
                }
            }
        }
    }
    // ---- the least D, then the streets' profiles evened and once more
    let v = WEITE / s;
    let mu = v * v * v * v * EPS;
    let mut erst = d.clone();
    let mut runden = Aufgabe { nx, nz, mu, zwang: &zwang, halt: &[], fest: &fest }.loesen(&roh, &mut erst);
    let halt = profile(w, &g, &roh, &erst);
    runden += Aufgabe { nx, nz, mu, zwang: &zwang, halt: &halt, fest: &fest }.loesen(&roh, &mut d);
    let groesst = d.iter().zip(&fest).filter(|(_, f)| !**f).fold(0.0f64, |m, (v, _)| m.max(v.abs()));
    out(&format!("{}: {nx} x {nz} alle {s} m, {} Dreiecke in Straßen, {runden} Runden; der Boden weicht höchstens {groesst:.2} m\n", g.name, zwang.len()));
    g.stufen = roh.iter().zip(&d).map(|(h, d)| runde((h + d) / g.einheit)).collect();
    Ok(g)
}

/// the corners of a grid in the streets, each at its street's height there: the ground roh + d along the street's middle, evened
fn profile(w: &Werk, g: &Gitter, roh: &[f64], d: &[f64]) -> Vec<Halt> {
    let (x1, z1) = (g.x0 + (g.nx - 1) as f64 * g.s, g.z0 + (g.nz - 1) as f64 * g.s);
    let h = |q: P| {
        let (u, v) = (((q[0] - g.x0) / g.s).clamp(0.0, (g.nx - 1) as f64), ((q[1] - g.z0) / g.s).clamp(0.0, (g.nz - 1) as f64));
        let (i, j) = ((u as usize).min(g.nx - 2), (v as usize).min(g.nz - 2));
        let (t, w) = (u - i as f64, v - j as f64);
        let e = |i: usize, j: usize| roh[j * g.nx + i] + d[j * g.nx + i];
        (e(i, j) * (1.0 - t) + e(i + 1, j) * t) * (1.0 - w) + (e(i, j + 1) * (1.0 - t) + e(i + 1, j + 1) * t) * w
    };
    let mut aus = Vec::new();
    for st in &w.strassen {
        let b = st.kasten;
        if b[2] < g.x0 || b[0] > x1 || b[3] < g.z0 || b[1] > z1 {
            continue;
        }
        let l = laenge(&st.punkte);
        let n = (l / 2.0) as usize + 1;
        let roh_h: Vec<f64> = (0..=n)
            .map(|k| {
                let s = l * k as f64 / n as f64;
                gegeben(&st.profil, s).unwrap_or_else(|| h(entlang(&st.punkte, s).0))
            })
            .collect();
        // (evened: the mean over GLATT metres to both sides, fewer at the ends, so that a street begins where it began)
        let mut summe = vec![0.0; n + 2];
        for k in 0..=n {
            summe[k + 1] = summe[k] + roh_h[k];
        }
        let weit = (GLATT / 2.0) as usize;
        let eben: Vec<f64> = (0..=n)
            .map(|k| {
                let m = weit.min(k).min(n - k);
                (summe[k + m + 1] - summe[k - m]) / (2 * m + 1) as f64
            })
            .collect();
        let rand = st.halb + 3.0;
        for j in 0..g.nz {
            let z = g.z0 + j as f64 * g.s;
            if z < b[1] - rand || z > b[3] + rand {
                continue;
            }
            for i in 0..g.nx {
                let x = g.x0 + i as f64 * g.s;
                if x < b[0] - rand || x > b[2] + rand {
                    continue;
                }
                let (ab, s, _) = naechste(&st.punkte, [x, z]);
                let kraft = 1.0 - weich((ab - st.halb) / 3.0);
                if kraft > 0.0 {
                    let u = s / l * n as f64;
                    let k = (u as usize).min(n - 1);
                    aus.push(Halt { k: j * g.nx + i, c: PROFIL * kraft * if gegeben(&st.profil, s).is_some() { 20.0 } else { 1.0 }, h: eben[k] + (eben[k + 1] - eben[k]) * (u - k as f64) });
                }
            }
        }
    }
    aus
}

fn runde(v: f64) -> i64 {
    if v < 0.0 { -((-v + 0.5) as i64) } else { (v + 0.5) as i64 }
}

// ---------------------------------------------------------------- the file

fn schreiben(w: &Werk, alle: &[Gitter]) -> Result<String, String> {
    let mut t = String::from(
        "// Das Höhenraster von Gerbersheim (Spiel 2, die Welle „Gelände\", S38), gerechnet von apps/game2/tools/gelaende.py aus hoehenpunkte.jfs und dem\n\
         // Plan (citymap.jfs): nicht von Hand ändern.  Lesen: gelaende.jfs (die Skripte des Inhalts), game2_core/gelaende.rs (das Spiel).\n\
         // Die Zeilen laufen nach Osten, von Norden nach Süden.  Jede Zahl ist, um wie viele Stufen von unit Metern der Punkt höher liegt, als seine\n\
         // drei Vorgänger sagen (der links + der darüber - der links darüber; außerhalb 0).  Das feinste Raster zuerst, das letzte hält das ganze Tal\n\n",
    );
    let f = &w.fluss;
    t += &format!("// der Spiegel des Flusses (zwei Orte z, dazwischen gerade); von z bis z in der Stadt läuft er zwischen Ufermauern, sonst liegt sein Bett im Boden\nlet wasser = {{z: [{:.1}, {:.1}], spiegel: [{:.2}, {:.2}], stadt: [{:.1}, {:.1}]}}\n\n", f.z[0], f.z[1], f.spiegel[0], f.spiegel[1], f.stadt[0], f.stadt[1]);
    t += "// die Bahnlinie: [x, z, Höhe ihres Bodens] alle 16 m; wo sie im Tunnel liegt, von z bis z\nlet bahn = {punkte: [";
    let mut tunnel = String::new();
    for b in &w.bahnen {
        let mut seit: Option<f64> = None;
        for (k, h) in b.hoehen.iter().enumerate() {
            let q = entlang(&b.punkte, k as f64 * SCHWELLE).0;
            if k % 4 == 0 || k + 1 == b.hoehen.len() {
                t += &format!("[{:.2}, {:.2}, {:.3}], ", q[0], q[1], h.0);
            }
            match seit {
                None if h.1 => seit = Some(q[1]),
                Some(a) if !h.1 => {
                    tunnel += &format!("[{a:.1}, {:.1}], ", q[1]);
                    seit = None;
                }
                _ => {}
            }
        }
        if let Some(a) = seit {
            tunnel += &format!("[{a:.1}, {:.1}], ", b.punkte[b.punkte.len() - 1][1]);
        }
    }
    t += &format!("], tunnel: [{}]}}\n\nlet raster = [\n", tunnel.trim_end_matches(", "));
    t = t.replace(", ],", "],");
    for g in alle.iter().rev() {
        t += &format!("  {{name: \"{}\", x0: {:.1}, z0: {:.1}, step: {:.1}, nx: {}, nz: {}, unit: {}, rows: [\n", g.name, g.x0, g.z0, g.s, g.nx, g.nz, g.einheit);
        let mut f = Heightfield::new(g.nx, g.nz, g.s, [g.x0, g.z0], 0).map_err(|e| e.message().to_string())?;
        for (k, v) in g.stufen.iter().enumerate() {
            f.set(k % g.nx, k / g.nx, *v as f64 * g.einheit);
        }
        for z in f.to_steps(g.einheit).chunks(g.nx) {
            t += "[";
            for (i, v) in z.iter().enumerate() {
                if i > 0 {
                    t.push(',');
                }
                t += &v.to_string();
            }
            t += "],\n";
        }
        t += "  ]},\n";
    }
    t += "]\n";
    Ok(t)
}

// ---------------------------------------------------------------- what came of it

/// a line's steepest 12 m and the most its two edges differ
fn messen(g: &Gelaende, p: &[P], halb: f64) -> (f64, f64, f64) {
    let l = laenge(p);
    let h = |s: f64| {
        let q = entlang(p, s).0;
        g.hoehe(q[0], q[1])
    };
    let (mut steil, mut wo, mut quer) = (0.0f64, 0.0, 0.0f64);
    let n = (l / 2.0) as usize;
    for k in 0..=n {
        let s = k as f64 * 2.0;
        if s + 12.0 <= l {
            let v = (h(s + 12.0) - h(s)).abs() / 12.0;
            if v > steil {
                (steil, wo) = (v, s + 6.0);
            }
        }
        let (q, r) = entlang(p, s);
        quer = quer.max((g.hoehe(q[0] - r[1] * halb, q[1] + r[0] * halb) - g.hoehe(q[0] + r[1] * halb, q[1] - r[0] * halb)).abs());
    }
    (steil, wo, quer)
}

fn anteil(v: &mut [f64], a: f64) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    v.get(((v.len() as f64 - 1.0) * a) as usize).copied().unwrap_or(0.0)
}

fn bericht(w: &Werk, g: &Gelaende) -> bool {
    let mut gut = true;
    let (steil, wo, quer) = messen(g, &w.tram, 1.0);
    let ort = entlang(&w.tram, wo).0;
    out(&format!("Straßenbahn {:.0} m: steilste 12 m {:.2} % bei ({:.0}, {:.0}), quer höchstens {:.3} m auf 2 m\n", laenge(&w.tram), steil * 100.0, ort[0], ort[1], quer));
    gut &= steil <= 0.0585 && quer < 0.02;
    let mut z: Vec<(f64, String)> = Vec::new();
    for s in &w.strassen {
        let (steil, wo, quer) = messen(g, &s.punkte, s.halb);
        let ort = entlang(&s.punkte, wo).0;
        z.push((steil, format!("  {:4.1} % bei ({:.0}, {:.0}), quer {:.2} m auf {:4.1} m  {}\n", steil * 100.0, ort[0], ort[1], quer, 2.0 * s.halb, s.name)));
    }
    z.sort_by(|a, b| b.0.total_cmp(&a.0));
    out("Straßen, die steilsten 12 m und der größte Unterschied zwischen ihren Rändern:\n");
    for (_, t) in &z {
        out(t);
    }
    for e in &w.eben {
        let mut ab = 0.0f64;
        let k = kasten(&e.ring);
        let (mut x, mut n) = (k[0], 0);
        while x <= k[2] {
            let mut zz = k[1];
            while zz <= k[3] {
                if drin(&e.ring, [x, zz]) {
                    ab = ab.max((g.hoehe(x, zz) - e.hoehe).abs());
                    n += 1;
                }
                zz += 1.7;
            }
            x += 1.7;
        }
        gut &= ab < 1e-6;
        let m = [0.5 * (k[0] + k[2]), 0.5 * (k[1] + k[3])];
        out(&format!("eben: {} auf {:.1} m, {n} Orte, Abweichung {ab:.7} m (die Fläche der Punkte: {:.2} m in der Mitte)\n", e.name, e.hoehe, w.flaeche.hoehe(m)));
    }
    let fall = |r: &[P]| {
        let (a, b) = r.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(g.hoehe(q[0], q[1])), b.max(g.hoehe(q[0], q[1]))));
        b - a
    };
    let mut p: Vec<f64> = w.parzellen.iter().map(|r| fall(r)).collect();
    out(&format!("{} Parzellen: Gefälle im Median {:.2} m, 95 % unter {:.2} m, größtes {:.2} m\n", p.len(), anteil(&mut p, 0.5), anteil(&mut p, 0.95), anteil(&mut p, 1.0)));
    let mut vorn: Vec<f64> = w.fronten.iter().map(|(a, b, _)| fall(&[*a, *b])).collect();
    let mut haus: Vec<f64> = w
        .fronten
        .iter()
        .map(|(a, b, t)| {
            let l = laenge(&[*a, *b]).max(0.1);
            let n = [(b[1] - a[1]) / l * t, -(b[0] - a[0]) / l * t];
            fall(&[*a, *b, [a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]]])
        })
        .collect();
    out(&format!("{} Häuser: entlang der Front im Median {:.2} m, 95 % unter {:.2} m, größtes {:.2} m; über den Grundriss {:.2} / {:.2} / {:.2} m\n", vorn.len(),
                 anteil(&mut vorn, 0.5), anteil(&mut vorn, 0.95), anteil(&mut vorn, 1.0), anteil(&mut haus, 0.5), anteil(&mut haus, 0.95), anteil(&mut haus, 1.0)));
    // (the grids meet: on a fine one's border both say the same)
    let mut naht = 0.0f64;
    let tal = &g.raster[g.raster.len() - 1];
    for r in &g.raster[..g.raster.len() - 1] {
        let b = r.bereich;
        for k in 0..=1000 {
            let t = k as f64 / 1000.0;
            for (x, z) in [(b[0] + (b[2] - b[0]) * t, b[1]), (b[0] + (b[2] - b[0]) * t, b[3]), (b[0], b[1] + (b[3] - b[1]) * t), (b[2], b[1] + (b[3] - b[1]) * t)] {
                naht = naht.max((r.feld.surface(x, z).0 - tal.feld.surface(x, z).0).abs());
            }
        }
    }
    gut &= naht < 1e-5;
    out(&format!("Nähte der Raster: höchstens {naht:.6} m\n"));
    for (name, x, z) in [("Markt", -262.0, -20.0), ("Bahnhof", -720.0, -10.0), ("Alte Brücke", 32.0, -46.0), ("Schloßhof", 390.0, -280.0), ("Schloß", 415.0, -350.0), ("Gut Lindenhof", -870.0, -690.0), ("Erlenried", 600.0, 760.0)] {
        out(&format!("  {name}: {:+.2} m\n", g.hoehe(x, z)));
    }
    out(&format!("Fluss: Spiegel {:.2} m an der Brücke, der Boden daneben {:.2} und {:.2} m\n", g.wasser(-46.0), g.hoehe(8.0, -90.0), g.hoehe(56.0, -90.0)));
    for t in &g.tunnel {
        out(&format!("Tunnel der Bahn von z {:.0} bis {:.0}\n", t[0], t[1]));
    }
    gut
}

/// the map: hill shade, contours every 2 m, the streets, the houses' plots, the river, the railway
fn bild(w: &Werk, g: &Gelaende, dir: &str, name: &str, b: [f64; 4], m: f64) {
    let (bx, bz) = (((b[2] - b[0]) / m) as usize, ((b[3] - b[1]) / m) as usize);
    let mut img = vec![255u8; bx * bz * 4];
    let mal = |v: [f64; 3], c: [f64; 3], a: f64| [v[0] + (c[0] - v[0]) * a, v[1] + (c[1] - v[1]) * a, v[2] + (c[2] - v[2]) * a];
    let stufen = [(-10.0, [205.0, 224.0, 196.0]), (0.0, [238.0, 236.0, 208.0]), (8.0, [240.0, 226.0, 188.0]), (20.0, [226.0, 196.0, 152.0]), (50.0, [196.0, 164.0, 130.0]), (90.0, [168.0, 142.0, 120.0])];
    let zeile = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(bz, &|j, _| {
        let mut r = Vec::with_capacity(bx * 4);
        for i in 0..bx {
            let q = [b[0] + (i as f64 + 0.5) * m, b[1] + (j as f64 + 0.5) * m];
            let h = g.hoehe(q[0], q[1]);
            let mut c = stufen[0].1;
            for s in stufen.windows(2) {
                if h >= s[0].0 {
                    c = mal(s[0].1, s[1].1, ((h - s[0].0) / (s[1].0 - s[0].0)).min(1.0));
                }
            }
            let n = g.raster_bei(q[0], q[1]).feld.surface(q[0], q[1]).1;
            let licht = (1.0 + 2.2 * (-n.x * 0.7 - n.z * 0.7)).clamp(0.55, 1.12);
            c = c.map(|v| (v * licht).min(255.0));
            let l = |every: f64| {
                let f = |x: f64, z: f64| geom::math::floor(g.hoehe(x, z) / every);
                f(q[0], q[1]) != f(q[0] + m, q[1]) || f(q[0], q[1]) != f(q[0], q[1] + m)
            };
            if l(10.0) {
                c = mal(c, [70.0, 50.0, 30.0], 0.55);
            } else if l(1.0) {
                c = mal(c, [90.0, 70.0, 50.0], 0.22);
            }
            if w.parzellen.iter().any(|r| r.iter().any(|p| (p[0] - q[0]).abs() < 90.0 && (p[1] - q[1]).abs() < 90.0) && drin(r, q)) {
                c = mal(c, [170.0, 110.0, 80.0], 0.28);
            }
            for s in &w.strassen {
                let k = s.kasten;
                if q[0] > k[0] - s.halb && q[0] < k[2] + s.halb && q[1] > k[1] - s.halb && q[1] < k[3] + s.halb && naechste(&s.punkte, q).0 < s.halb {
                    c = mal(c, [255.0, 253.0, 246.0], 0.6);
                }
            }
            let f = &w.fluss;
            let (d, _, k) = naechste(&f.punkte, q);
            if d < 0.5 * f.breiten[k] {
                c = mal(c, [110.0, 160.0, 200.0], 0.8);
            }
            for l in &w.bahnen {
                if naechste(&l.punkte, q).0 < 2.0 {
                    c = [90.0, 40.0, 40.0];
                }
            }
            r.extend_from_slice(&[c[2] as u8, c[1] as u8, c[0] as u8, 255]);
        }
        zeile.lock().push((j, r));
    });
    for (j, r) in zeile.lock().iter() {
        img[j * bx * 4..(j + 1) * bx * 4].copy_from_slice(r);
    }
    let datei = format!("{dir}/{name}.png");
    plat::write_file(&datei, &img_png::encode(&img, bx, bz, bx * 4, false));
    out(&format!("  {datei}\n"));
}

fn bauen(ziel: &str) -> Result<bool, String> {
    let lies = |n: &str| -> Result<Daten, String> {
        let p = arg(n).ok_or_else(|| format!("{n} fehlt"))?;
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} lässt sich nicht lesen"))?;
        Daten::lesen(&String::from_utf8(b).map_err(|_| format!("{p}: kein UTF-8"))?).map_err(|e| format!("{p}: {e}"))
    };
    let (plan, pkt) = (lies("--plan")?, lies("--punkte")?);
    let w = werk(&plan, &pkt)?;
    let mut alle: Vec<Gitter> = Vec::new();
    for r in liste(&pkt, "raster") {
        let g = gitter(&w, r, alle.first())?;
        alle.push(g);
    }
    let t = schreiben(&w, &alle)?;
    let g = Gelaende::lesen(&t)?;
    let gut = bericht(&w, &g);
    if !plat::write_file(ziel, t.as_bytes()) {
        return Err(format!("{ziel} lässt sich nicht schreiben"));
    }
    out(&format!("{ziel}: {} KB\n", t.len() / 1024));
    if let Some(dir) = arg("--bild") {
        bild(&w, &g, &dir, "gelaende_tal", [-1536.0, -1536.0, 1536.0, 1536.0], 2.0);
        bild(&w, &g, &dir, "gelaende_stadt", [-960.0, -576.0, 576.0, 320.0], 1.0);
    }
    Ok(gut)
}

pub fn run(ziel: &str) -> i32 {
    match bauen(ziel) {
        Ok(true) => 0,
        Ok(false) => {
            out("game2 --hoehenbau: das Gelände hält den Höhenplan nicht ein (oben)\n");
            2
        }
        Err(e) => {
            out(&format!("game2 --hoehenbau: {e}\n"));
            1
        }
    }
}

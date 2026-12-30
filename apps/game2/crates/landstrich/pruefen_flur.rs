//! The fields and the woods' clearings in numbers, as one sees them: not what lies on paper but what is left of it beside roads, woods and houses.
//! Asked by tests and tools, never by the game.

use crate::baeume::{Alter, Bestaende};
use crate::math::sqrt;
use crate::noise::{sin_cos, sqrt_fast};
use crate::typen::*;
use crate::umriss::{flaeche, innen, ringe};
use crate::{lot, Landstrich, Werk, X0, X1, Z0, Z1};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// a field as it lies there
#[derive(Clone, Copy, Debug)]
pub struct Feldmass {
    pub nr: u32,
    pub frucht: Frucht,
    pub mitte: P,
    /// m2 that are seen; how long the narrowest rectangle about them is, how broad they are on the whole (area over length)
    pub flaeche: f32,
    pub lang: f32,
    pub breit: f32,
    /// how much of that rectangle it fills (a triangle: half)
    pub voll: f32,
    /// two of its sides meet at less than 50 degrees
    pub spitz: bool,
    /// a road or a track runs along it
    pub weg: bool,
    /// the share of it that lies apart from its greatest piece
    pub lose: f32,
}

/// is it ploughed (else grass, orchards, vines)
pub fn acker(f: Frucht) -> bool {
    use Frucht as F;
    !matches!(f, F::Wiese | F::Weide | F::Heu | F::Klee | F::Brache | F::Wein | F::Obstwiese | F::Heide | F::Moor | F::Hopfen)
}

/// an outline without the corners that are hardly any
fn schlicht(e: &[P]) -> Vec<P> {
    let mut p = e.to_vec();
    loop {
        let n = p.len();
        if n < 4 {
            return p;
        }
        // (the corner that cuts off least)
        let (i, t) = (0..n).map(|i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            (i, lot(b.0, b.1, a.0, a.1, c.0, c.1)[0])
        }).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        if t > 49.0 {
            return p;
        }
        p.remove(i);
    }
}

/// has it a corner of less than 50 degrees
fn spitz(e: &[P]) -> bool {
    let p = schlicht(e);
    let n = p.len();
    let dreh = if flaeche(&p) > 0.0 { 1.0 } else { -1.0 };
    (0..n).any(|i| {
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (u, v) = ((a.0 - b.0, a.1 - b.1), (c.0 - b.0, c.1 - b.1));
        let (l, m) = (sqrt_fast(u.0 * u.0 + u.1 * u.1), sqrt_fast(v.0 * v.0 + v.1 * v.1));
        l > 20.0 && m > 20.0 && (u.0 * v.0 + u.1 * v.1) > 0.643 * l * m && dreh * (v.0 * u.1 - v.1 * u.0) > 0.0
    })
}

fn messen(l: &Landstrich, nr: u32) -> Option<Feldmass> {
    let f = &l.fluren.felder[nr as usize];
    let e = l.fluren.ecken(f);
    if e.len() < 3 || matches!(f.frucht, Frucht::Heide | Frucht::Moor) {
        return None;
    }
    let k = crate::geo::kasten(e);
    let a = flaeche(e).abs();
    let s = (sqrt(a) / 26.0).clamp(2.0, 9.0);
    let (nx, nz) = (((k[2] - k[0]) / s) as usize + 1, ((k[3] - k[1]) / s) as usize + 1);
    if nx * nz > 400_000 {
        return None;
    }
    let mut da: Vec<u8> = Vec::with_capacity(nx * nz);
    for j in 0..nz {
        for i in 0..nx {
            let (x, z) = (k[0] + (i as f32 + 0.5) * s, k[1] + (j as f32 + 0.5) * s);
            let hier = innen(e, x, z) && matches!(l.fluren.decke(x, z), Decke::Feld | Decke::Wiese) && l.fluren.feld(x, z).is_some_and(|g| core::ptr::eq(g, f)) && l.netz.nah(x, z, 0.0) > 0.0 && l.fluren.pfad(x, z) > 0.0;
            da.push(u8::from(hier));
        }
    }
    let alle = da.iter().filter(|d| **d == 1).count();
    if alle < 4 {
        return None;
    }
    // ---- its greatest piece
    let mut beste: Vec<usize> = Vec::new();
    for n in 0..da.len() {
        if da[n] != 1 {
            continue;
        }
        let mut haufen = vec![n];
        da[n] = 2;
        let mut i = 0;
        while i < haufen.len() {
            let q = haufen[i];
            i += 1;
            let (x, z) = (q % nx, q / nx);
            for r in [(x > 0).then(|| q - 1), (x + 1 < nx).then(|| q + 1), (z > 0).then(|| q - nx), (z + 1 < nz).then(|| q + nx)].into_iter().flatten() {
                if da[r] == 1 {
                    da[r] = 2;
                    haufen.push(r);
                }
            }
        }
        if haufen.len() > beste.len() {
            beste = haufen;
        }
    }
    let p: Vec<P> = beste.iter().map(|q| ((*q % nx) as f32 * s, (*q / nx) as f32 * s)).collect();
    // ---- the narrowest rectangle about it
    let mut eng = (f32::MAX, 0.0f32);
    for w in 0..30 {
        let (sn, cs) = sin_cos(w as f32 * 0.052_36);
        let (mut u, mut v) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        for q in &p {
            let (a, b) = (q.0 * cs + q.1 * sn, q.1 * cs - q.0 * sn);
            u = (u.0.min(a), u.1.max(a));
            v = (v.0.min(b), v.1.max(b));
        }
        let (a, b) = (u.1 - u.0 + s, v.1 - v.0 + s);
        if a * b < eng.0 {
            eng = (a * b, a.max(b));
        }
    }
    let flaeche = beste.len() as f32 * s * s;
    // ---- does a way run along it
    let weg = (0..e.len()).any(|i| {
        let (a, b) = (e[i], e[(i + 1) % e.len()]);
        let lang = sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
        let n = (lang / 9.0) as usize + 1;
        (0..n).any(|j| {
            let t = (j as f32 + 0.5) / n as f32;
            let q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            l.fluren.pfad(q.0, q.1) < 5.9 || l.netz.korb.an(q.0, q.1).iter().any(|&m| {
                let t = &l.netz.stuecke[m as usize];
                !t.tunnel && !t.bruecke && !matches!(t.klasse, Klasse::Autobahn | Klasse::Bahn) && lot(q.0, q.1, t.a.0, t.a.1, t.b.0, t.b.1)[0] < (t.halb + 7.5) * (t.halb + 7.5)
            }) || l.wege.nah(q.0, q.1) < 6.0
        })
    });
    let m = p.iter().fold((0.0, 0.0), |m, q| (m.0 + q.0 / p.len() as f32, m.1 + q.1 / p.len() as f32));
    Some(Feldmass { nr, frucht: f.frucht, mitte: (k[0] + m.0, k[1] + m.1), flaeche, lang: eng.1, breit: flaeche / eng.1.max(1.0), voll: flaeche / eng.0.max(1.0), spitz: spitz(e), weg, lose: 1.0 - beste.len() as f32 / alle as f32 })
}

/// every `jeder`-th field of the land measured
pub fn felder(l: &Landstrich, werk: &Werk, jeder: usize) -> Vec<Feldmass> {
    let n = l.fluren.felder.len() / jeder.max(1);
    werk.alle(n, &|i| messen(l, (i * jeder.max(1)) as u32)).into_iter().flatten().collect()
}

/// the 10, 50, 90 hundredths of some numbers, each with its weight
pub fn dreimal(mut v: Vec<(f32, f32)>) -> [f32; 3] {
    v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let alle: f32 = v.iter().map(|q| q.1).sum();
    let mut out = [0.0f32; 3];
    let mut s = 0.0;
    let mut k = 0;
    for q in &v {
        s += q.1;
        while k < 3 && s >= [0.1, 0.5, 0.9][k] * alle {
            out[k] = q.0;
            k += 1;
        }
    }
    out
}

/// what the fields of a land are like
#[derive(Clone, Debug, Default)]
pub struct Flurbefund {
    pub zahl: usize,
    /// each as 10, 50, 90 hundredths of the ploughed fields: ha, m, long over broad
    pub gross: [f32; 3],
    pub breit: [f32; 3],
    pub lang: [f32; 3],
    /// the shares of the ploughed land that lie in pieces narrower than 40 m, smaller than half a hectare, with a corner under 50 degrees, without a way,
    /// longer than three times their breadth
    pub schmal: f32,
    pub winzig: f32,
    pub spitz: f32,
    pub ohne_weg: f32,
    pub streifen: f32,
    /// that fill less than two thirds of the rectangle about them
    pub keile: f32,
    /// of all fields' ground: what is ploughed; of the ploughed land: rape
    pub acker: f32,
    pub raps: f32,
}

impl Flurbefund {
    pub fn neu(v: &[Feldmass]) -> Flurbefund {
        let a: Vec<&Feldmass> = v.iter().filter(|f| acker(f.frucht)).collect();
        let summe: f32 = a.iter().map(|f| f.flaeche).sum::<f32>().max(1.0);
        let ganz: f32 = v.iter().map(|f| f.flaeche).sum::<f32>().max(1.0);
        let teil = |g: &dyn Fn(&Feldmass) -> bool| a.iter().filter(|f| g(f)).map(|f| f.flaeche).sum::<f32>() / summe;
        let drei = |g: &dyn Fn(&Feldmass) -> f32| dreimal(a.iter().map(|f| (g(f), 1.0)).collect());
        Flurbefund {
            zahl: v.len(),
            gross: drei(&|f| f.flaeche / 1.0e4),
            breit: drei(&|f| f.breit),
            lang: drei(&|f| f.lang / f.breit),
            schmal: teil(&|f| f.breit < 40.0),
            winzig: teil(&|f| f.flaeche < 5000.0),
            spitz: teil(&|f| f.spitz),
            ohne_weg: teil(&|f| !f.weg),
            streifen: teil(&|f| f.lang > 3.0 * f.breit),
            keile: teil(&|f| f.voll < 0.667),
            acker: summe / ganz,
            raps: teil(&|f| f.frucht == Frucht::Raps),
        }
    }

    pub fn zeile(&self) -> String {
        let d = |v: &[f32; 3], n: usize| format!("{:.n$}/{:.n$}/{:.n$}", v[0], v[1], v[2]);
        format!("{} Felder, Äcker {} ha, {} m breit, 1:{} lang; von der Ackerfläche unter 40 m breit {:.1} %, unter 0,5 ha {:.1} %, länger als 1:3 {:.1} %, Keile {:.1} %, spitz {:.1} %, ohne Weg {:.1} %, Raps {:.1} %; Acker {:.0} % der Flur",
            self.zahl, d(&self.gross, 1), d(&self.breit, 0), d(&self.lang, 1), 100.0 * self.schmal, 100.0 * self.winzig, 100.0 * self.streifen, 100.0 * self.keile, 100.0 * self.spitz, 100.0 * self.ohne_weg, 100.0 * self.raps, 100.0 * self.acker)
    }
}

/// an open place in a wood
#[derive(Clone, Copy, Debug)]
pub struct Offen {
    pub mitte: P,
    pub ha: f32,
    /// how many corners its outline has (to 8 m), the share of it that runs straight on for 45 m or more
    pub ecken: usize,
    pub gerade: f32,
}

/// the open places inside the woods up to 40 ha: grass, felled ground, trees a few years old.  How much wood there is (ha)
pub fn lichtungen(l: &Landstrich, werk: &Werk) -> (Vec<Offen>, f32) {
    const JE: f32 = 10.0;
    const T: usize = 100;
    let (tx, tz) = (((X1 - X0) / (JE * T as f32)) as usize, ((Z1 - Z0) / (JE * T as f32)) as usize);
    let (nx, nz) = (tx * T, tz * T);
    // (0: a wood; 1: open; 2: something else)
    let teile = werk.alle(tx * tz, &|t| {
        let (x0, z0) = (X0 + (t % tx * T) as f32 * JE, Z0 + (t / tx * T) as f32 * JE);
        let mut b = Bestaende::neu(l, [x0, z0, x0 + JE * T as f32, z0 + JE * T as f32]);
        (0..T * T).map(|i| {
            let (x, z) = (x0 + ((i % T) as f32 + 0.5) * JE, z0 + ((i / T) as f32 + 0.5) * JE);
            match l.fluren.decke(x, z) {
                d if d.wald() => { let (b, _) = b.an(l, x, z, d); u8::from(b.alter == Alter::Kultur) }
                Decke::Kahlschlag => 1,
                Decke::Wiese | Decke::Heide if l.fluren.feld(x, z).is_none_or(|f| f.zahl == 0) => 1,
                _ => 2,
            }
        }).collect::<Vec<u8>>()
    });
    let mut v = vec![0u8; nx * nz];
    for (t, d) in teile.iter().enumerate() {
        let (a, b) = (t % tx * T, t / tx * T);
        for j in 0..T {
            v[(b + j) * nx + a..(b + j) * nx + a + T].copy_from_slice(&d[j * T..(j + 1) * T]);
        }
    }
    let wald = v.iter().filter(|q| **q == 0).count() as f32 * JE * JE / 1.0e4;
    let mut out = Vec::new();
    for n in 0..v.len() {
        if v[n] != 1 {
            continue;
        }
        let mut haufen = vec![n];
        v[n] = 3;
        let mut frei = false;
        let (mut lo, mut hi) = ((n % nx, n / nx), (n % nx, n / nx));
        let mut i = 0;
        while i < haufen.len() {
            let q = haufen[i];
            i += 1;
            let (x, z) = (q % nx, q / nx);
            lo = (lo.0.min(x), lo.1.min(z));
            hi = (hi.0.max(x), hi.1.max(z));
            if x == 0 || z == 0 || x + 1 == nx || z + 1 == nz {
                frei = true;
                continue;
            }
            for r in [q - 1, q + 1, q - nx, q + nx] {
                match v[r] {
                    1 => { v[r] = 3; haufen.push(r); }
                    2 => frei = true,
                    _ => {}
                }
            }
        }
        let ha = haufen.len() as f32 * JE * JE / 1.0e4;
        if frei || !(0.08..40.0).contains(&ha) {
            continue;
        }
        // ---- its outline
        let (bx, bz) = (hi.0 - lo.0 + 5, hi.1 - lo.1 + 5);
        let mut r = vec![1.0f32; bx * bz];
        for q in &haufen {
            r[(q / nx - lo.1 + 2) * bx + (q % nx - lo.0 + 2)] = -1.0;
        }
        let Some(ring) = ringe(&r, bx, bz, JE, (0.0, 0.0)).into_iter().max_by(|a, b| flaeche(a).abs().total_cmp(&flaeche(b).abs())) else { continue };
        let e = crate::geo::ring_duenn(&ring, 8.0);
        let laenge = |a: P, b: P| sqrt_fast((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1));
        let seiten: Vec<f32> = (0..e.len()).map(|i| laenge(e[i], e[(i + 1) % e.len()])).collect();
        let gerade = seiten.iter().filter(|s| **s > 45.0).sum::<f32>() / seiten.iter().sum::<f32>().max(1.0);
        let m = haufen.iter().fold((0.0, 0.0), |m, q| (m.0 + (q % nx) as f32 / haufen.len() as f32, m.1 + (q / nx) as f32 / haufen.len() as f32));
        out.push(Offen { mitte: (X0 + (m.0 + 0.5) * JE, Z0 + (m.1 + 0.5) * JE), ha, ecken: e.len(), gerade });
    }
    (out, wald)
}

/// the clearings of a land in one line
pub fn zeile(v: &[Offen], wald: f32) -> String {
    let d = |g: &dyn Fn(&Offen) -> f32| dreimal(v.iter().map(|q| (g(q), 1.0)).collect());
    let (ha, e, g) = (d(&|q| q.ha), d(&|q| q.ecken as f32), d(&|q| q.gerade));
    let gross = v.iter().filter(|q| q.ha > 3.0).count();
    let eckig = v.iter().filter(|q| q.ha > 0.5 && q.gerade > 0.75).count();
    format!("{} Lichtungen auf {:.0} km2 Wald ({:.1} % davon), {:.1}/{:.1}/{:.1} ha, {gross} über 3 ha; Ecken {:.0}/{:.0}/{:.0}, gerade {:.2}/{:.2}/{:.2}, {eckig} eckig",
        v.len(), wald / 100.0, 100.0 * v.iter().map(|q| q.ha).sum::<f32>() / wald.max(1.0), ha[0], ha[1], ha[2], e[0], e[1], e[2], g[0], g[1], g[2])
}

/// how the ploughed fields part into beds (feldbau): how many there are, how many have headlands, how many come out wrong: a bed that is not convex or has
/// too many corners, beds that do not add up to their field
pub fn beete(l: &Landstrich, werk: &Werk) -> (usize, usize, Vec<P>) {
    let v = werk.alle(l.fluren.felder.len(), &|n| {
        let f = &l.fluren.felder[n];
        let e = l.fluren.ecken(f);
        if e.len() < 3 || !crate::feldbau::befahren(f.frucht) {
            return (0, 0, None);
        }
        let um = e[0];
        let p: Vec<P> = e.iter().map(|q| (q.0 - um.0, q.1 - um.1)).collect();
        let b = crate::feldbau::beete(&p, f.reihe, true);
        let mut summe = 0.0;
        let mut gut = true;
        for q in b.iter().flat_map(|b| crate::feldbau::konvex(&b.ecken, 16)) {
            let k = q.len();
            gut &= k <= 16 && (0..k).all(|i| { let (a, b, c) = (q[i], q[(i + 1) % k], q[(i + 2) % k]); (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) > -0.5 });
            summe += crate::umriss::flaeche(&q);
        }
        let ganz = crate::umriss::flaeche(&p).abs();
        gut &= (summe - ganz).abs() < 0.01 * ganz + 8.0;
        (1, usize::from(b.len() > 1), (!gut).then_some(um))
    });
    (v.iter().map(|t| t.0).sum(), v.iter().map(|t| t.1).sum(), v.into_iter().filter_map(|t| t.2).collect())
}

/// how the land between the places looks (what the test group asks): lines for who reads it, and what is wrong.  The bounds hold in every land
pub fn pruefen(l: &Landstrich, werk: &Werk) -> crate::pruefen::Befund {
    let mut b = crate::pruefen::Befund::default();
    let f = Flurbefund::neu(&felder(l, werk, 4));
    b.zahlen.push(f.zeile());
    let mut soll = |gut: bool, was: &str, wert: f32| if !gut { b.fehler.push(format!("{was}: {wert:.2}")) };
    // ---- blocks, not strips: some hectares each, twice as long as broad or less, a tractor gets to every one
    soll(f.gross[0] > 1.4 && f.gross[2] < 22.0, "Äcker: das kleinste Zehntel (ha)", f.gross[0]);
    soll((3.0..9.0).contains(&f.gross[1]), "Äcker: die mittlere Größe (ha)", f.gross[1]);
    soll(f.breit[0] > 75.0 && f.breit[2] < 380.0, "Äcker: die Breite des schmalsten Zehntels (m)", f.breit[0]);
    soll(f.lang[1] < 2.1 && f.lang[2] < 3.2, "Äcker: Länge durch Breite, das längste Zehntel", f.lang[2]);
    soll(f.schmal < 0.02, "Ackerfläche unter 40 m Breite", f.schmal);
    soll(f.winzig < 0.01, "Ackerfläche unter einem halben Hektar", f.winzig);
    soll(f.streifen < 0.10, "Ackerfläche länger als 1:3", f.streifen);
    soll(f.spitz < 0.015, "Ackerfläche mit einer Ecke unter 50 Grad", f.spitz);
    soll(f.keile < 0.22, "Ackerfläche in Keilen", f.keile);
    soll(f.ohne_weg < 0.02, "Ackerfläche ohne Weg", f.ohne_weg);
    soll(f.raps < 0.125, "Raps an der Ackerfläche", f.raps);
    soll((0.45..0.82).contains(&f.acker), "Acker an der Flur", f.acker);
    let (zahl, kopf, falsch) = beete(l, werk);
    b.zahlen.push(format!("{zahl} Äcker, {kopf} davon mit Vorgewende"));
    let mut soll = |gut: bool, was: String| if !gut { b.fehler.push(was) };
    soll(kopf * 100 > zahl * 95, format!("nur {kopf} von {zahl} Äckern haben ein Vorgewende"));
    soll(falsch.is_empty(), format!("{} Äcker gehen nicht in ihren Beeten auf, z. B. bei {:?}", falsch.len(), falsch.first()));
    // ---- the clearings: few, small, none with straight sides
    let (offen, wald) = lichtungen(l, werk);
    b.zahlen.push(zeile(&offen, wald));
    let mut ha: Vec<(f32, f32)> = l.fluren.lichtungen.iter().map(|q| (q.r * q.r * core::f32::consts::PI * 1.0e-4, 1.0)).collect();
    let groesste = ha.iter().map(|q| q.0).fold(0.0, f32::max);
    let drei = dreimal(core::mem::take(&mut ha));
    b.zahlen.push(format!("{} Lichtungen, {:.1}/{:.1}/{:.1} ha, die größte {groesste:.1}", l.fluren.lichtungen.len(), drei[0], drei[1], drei[2]));
    let mut soll = |gut: bool, was: String| if !gut { b.fehler.push(was) };
    let je = l.fluren.lichtungen.len() as f32 / (0.01 * wald).max(1.0);
    soll((0.3..1.3).contains(&je), format!("{je:.2} Lichtungen je km2 Wald"));
    soll(drei[1] < 0.8 && groesste < 3.2, format!("Lichtungen: die mittlere {:.2} ha, die größte {groesste:.2} ha", drei[1]));
    let (mut n, mut gerade) = (0, 0);
    for q in l.fluren.lichtungen.iter().filter(|q| q.r > 30.0) {
        // (how far its edge goes straight on: a corner every 45 m and less)
        let ring: Vec<P> = (0..72).map(|i| {
            let (s, c) = crate::noise::sin_cos(i as f32 * core::f32::consts::TAU / 72.0);
            let (mut a, mut e) = (0.0f32, q.weit() + 12.0);
            for _ in 0..12 {
                let m = 0.5 * (a + e);
                if q.tiefe(q.mitte.0 + m * c, q.mitte.1 + m * s) > 0.0 { a = m } else { e = m }
            }
            (q.mitte.0 + a * c, q.mitte.1 + a * s)
        }).collect();
        let r = crate::geo::ring_duenn(&ring, 3.0);
        n += 1;
        gerade += usize::from(r.len() < 6);
    }
    soll(gerade * 20 <= n, format!("{gerade} von {n} Lichtungen haben weniger als sechs Ecken"));
    b
}

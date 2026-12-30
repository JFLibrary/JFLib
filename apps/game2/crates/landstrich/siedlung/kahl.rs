//! Where a place is bare: paved ground, gravel, water without anything on it (asked by tests and tools).  A place is laid out in squares of 2 m, each knows
//! how far the nearest thing, tree, house, fence, street or other ground is.

use super::geo::*;
use crate::typen::*;
use alloc::vec;
use alloc::vec::Vec;

const JE: f32 = 2.0;
/// how far from anything a square of bare ground is (m)
const LEER: f32 = 7.0;

/// a bare piece: where it is widest, its ground, on what it lies, how large it is (m²), how far its middle is from anything (m)
#[derive(Clone, Copy, Debug)]
pub struct Kahl {
    pub m: P,
    pub grund: Grund,
    pub wo: Option<Anlagenart>,
    pub flaeche: f32,
    pub weit: f32,
}

/// paved, trodden, poured, wet: ground that is dead without something on it
pub fn tot(g: Grund) -> bool {
    use Grund::*;
    matches!(g, Pflaster | Asphalt | Parkplatz | Hof | Kies | Beton | Gleisschotter | Lagerplatz | Platten | Verbund | Badplatten | Ladezone | Vorfeld | Abraum | Teich | Becken | Klaerbecken | Exerzierplatz)
}

/// ground that is painted full of marks by itself: bays, a pitch, a track of a siding
fn gezeichnet(g: Grund) -> bool {
    matches!(g, Grund::Parkplatz | Grund::Becken | Grund::Klaerbecken | Grund::Ladezone | Grund::Exerzierplatz | Grund::Vorfeld)
}

/// about how far a thing reaches (m)
fn reicht(a: Dingart) -> f32 {
    use Dingart::*;
    match a {
        Gueterwagen | Kesselwagen | Flachwagen | Lokomotive | Lastwagen | Bus | Baukran => 5.0,
        Auto | Lieferwagen | Container | Bagger | Traktor | Anhaenger | Schuettgut | Marktstand | Brunnen | Kiosk | Wohnwagen | Strommast | Zelt | Baustoffe | Boot => 2.4,
        _ => 1.0,
    }
}

struct Blatt {
    n: usize,
    r: f32,
    /// the ground's kind + 1; 0: none; 255: something stands here
    art: Vec<u8>,
}

impl Blatt {
    fn ort(&self, i: usize) -> P {
        (((i % self.n) as f32 + 0.5) * JE - self.r, ((i / self.n) as f32 + 0.5) * JE - self.r)
    }

    fn zelle(&self, v: f32) -> usize {
        (((v + self.r) / JE).max(0.0) as usize).min(self.n - 1)
    }

    fn vieleck(&mut self, p: &[P], wert: u8) {
        let (mut z0, mut z1) = (f32::MAX, f32::MIN);
        for q in p {
            (z0, z1) = (z0.min(q.1), z1.max(q.1));
        }
        let mut x: Vec<f32> = Vec::new();
        for k in self.zelle(z0)..=self.zelle(z1) {
            let z = (k as f32 + 0.5) * JE - self.r;
            x.clear();
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if (a.1 > z) != (b.1 > z) {
                    x.push(a.0 + (b.0 - a.0) * (z - a.1) / (b.1 - a.1));
                }
            }
            x.sort_unstable_by(f32::total_cmp);
            for w in x.chunks_exact(2) {
                for i in self.zelle(w[0])..=self.zelle(w[1]) {
                    let q = (i as f32 + 0.5) * JE - self.r;
                    if q >= w[0] && q <= w[1] {
                        self.art[k * self.n + i] = wert;
                    }
                }
            }
        }
    }

    fn kreis(&mut self, m: P, r: f32) {
        for k in self.zelle(m.1 - r)..=self.zelle(m.1 + r) {
            for i in self.zelle(m.0 - r)..=self.zelle(m.0 + r) {
                if abstand(self.ort(k * self.n + i), m) <= r + 0.7 {
                    self.art[k * self.n + i] = 255;
                }
            }
        }
    }

    fn linie(&mut self, l: &[P], halb: f32) {
        for w in l.windows(2) {
            let n = (abstand(w[0], w[1]) / JE) as i32 + 1;
            for i in 0..=n {
                self.kreis(mi(w[0], w[1], i as f32 / n as f32), halb);
            }
        }
    }
}

/// every bare piece of a place that has room for a round of `ab` m about its middle, the largest first; `alle`: grounds that are painted full by themselves too
pub fn kahl(b: &Bestand, radius: f32, ab: f32, alle: bool) -> Vec<Kahl> {
    let r = 1.15 * radius + 40.0;
    let n = (2.0 * r / JE) as usize + 1;
    let mut t = Blatt { n, r, art: vec![0u8; n * n] };
    for f in b.flaechen.iter().filter(|f| f.ecken.len() > 2) {
        t.vieleck(&f.ecken, f.art as u8 + 1);
    }
    for g in &b.gassen {
        t.linie(&g.punkte, g.halb);
    }
    for x in &b.trakte {
        t.vieleck(&eckig((x.x, x.z), (-x.hin.1, x.hin.0), x.breit, x.tief), 255);
    }
    for z in &b.zaeune {
        t.linie(&z.punkte, 0.2);
    }
    for g in &b.gleise {
        t.linie(g, 1.4);
    }
    for d in &b.dinge {
        match super::technik::halb(d.art, d.wurf) {
            Some((x, z)) => t.vieleck(&eckig((d.x, d.z), innen(d.hin), 2.0 * x, 2.0 * z), 255),
            None => t.kreis((d.x, d.z), reicht(d.art)),
        }
    }
    for q in &b.baeume {
        t.kreis((q.x, q.z), 0.16 * q.hoch);
    }
    // ---- how far anything is: along rows and columns and aslant, there and back (thirds of a square)
    let mut weg = vec![u16::MAX / 2; n * n];
    for i in 0..n * n {
        let (x, y) = (i % n, i / n);
        let a = t.art[i];
        if a == 0 || a == 255 || x == 0 || y == 0 || x == n - 1 || y == n - 1 || [i - 1, i + 1, i - n, i + n].iter().any(|k| t.art[*k] != a) {
            weg[i] = 0;
        }
    }
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            let i = y * n + x;
            weg[i] = weg[i].min(weg[i - 1] + 3).min(weg[i - n] + 3).min(weg[i - n - 1] + 4).min(weg[i - n + 1] + 4);
        }
    }
    for y in (1..n - 1).rev() {
        for x in (1..n - 1).rev() {
            let i = y * n + x;
            weg[i] = weg[i].min(weg[i + 1] + 3).min(weg[i + n] + 3).min(weg[i + n + 1] + 4).min(weg[i + n - 1] + 4);
        }
    }
    let leer = (LEER / JE * 3.0) as u16;
    let mut aus: Vec<Kahl> = Vec::new();
    let mut stapel: Vec<usize> = Vec::new();
    for i in 0..n * n {
        if weg[i] < leer {
            continue;
        }
        let grund = GRUENDE[t.art[i] as usize - 1];
        if !tot(grund) || !alle && gezeichnet(grund) {
            continue;
        }
        let (mut zahl, mut rand, mut best) = (0usize, 0usize, (0u16, i));
        stapel.push(i);
        best.0 = weg[i];
        let da = |k: usize, stapel: &mut Vec<usize>, weg: &mut Vec<u16>| if weg[k] >= leer { stapel.push(k); true } else { weg[k] == 1 };
        let merk = weg[i];
        weg[i] = 1;
        let mut wert: Vec<(usize, u16)> = vec![(i, merk)];
        while let Some(k) = stapel.pop() {
            zahl += 1;
            for q in [k - 1, k + 1, k - n, k + n] {
                let v = weg[q];
                if da(q, &mut stapel, &mut weg) {
                    if v >= leer {
                        weg[q] = 1;
                        wert.push((q, v));
                    }
                } else {
                    rand += 1;
                }
            }
        }
        for (k, v) in wert {
            if v > best.0 {
                best = (v, k);
            }
        }
        let weit = best.0 as f32 / 3.0 * JE;
        if weit >= ab {
            let m = t.ort(best.1);
            aus.push(Kahl { m, grund, wo: b.anlagen.iter().rev().find(|a| drin(&a.ecken, m)).map(|a| a.art), flaeche: zahl as f32 * JE * JE + rand as f32 * JE * LEER + 3.14 * LEER * LEER, weit });
        }
    }
    aus.sort_by(|a, b| b.flaeche.total_cmp(&a.flaeche));
    aus
}

/// the kinds of ground by their numbers
pub const GRUENDE: [Grund; 32] = {
    use Grund::*;
    [Garten, Nutzgarten, Rasen, Wiese, Park, Obst, Sportplatz, Tennisplatz, Friedhof, Spielplatz, Pflaster, Asphalt, Parkplatz, Hof, Kies, Beton, Gleisschotter, Brache, Lagerplatz, Teich, Becken,
        Acker, Exerzierplatz, Startbahn, Landeplatz, Platten, Abraum, Klaerbecken, Verbund, Badplatten, Ladezone, Vorfeld]
};

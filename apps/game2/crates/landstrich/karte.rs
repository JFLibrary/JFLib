//! The map as a picture from above: ground by what grows on it, light from the north-west, water, roads, houses.

use crate::netz::Klasse;
use crate::noise::{floor_i, sqrt_fast};
use crate::orte::OrtArt;
use crate::typen::{Dachform, Decke, Fassade, Grund, FRUECHTE};
use crate::Landstrich;
use alloc::vec;
use alloc::vec::Vec;

/// the colours of the crops on the map; from the air (the middle colours of what the game draws near by)
const FRUCHT: [[f32; 3]; FRUECHTE] = [
    [226.0, 206.0, 142.0], [218.0, 204.0, 150.0], [210.0, 200.0, 146.0], [214.0, 208.0, 160.0], [128.0, 162.0, 82.0], [232.0, 220.0, 104.0], [112.0, 150.0, 78.0], [134.0, 158.0, 96.0], [226.0, 200.0, 84.0], [142.0, 180.0, 98.0],
    [166.0, 198.0, 118.0], [156.0, 188.0, 112.0], [190.0, 198.0, 132.0], [220.0, 202.0, 156.0], [168.0, 140.0, 108.0], [178.0, 178.0, 126.0],
    [152.0, 170.0, 104.0], [124.0, 156.0, 88.0], [158.0, 190.0, 112.0], [190.0, 178.0, 138.0], [138.0, 172.0, 120.0], [168.0, 146.0, 188.0],
    [172.0, 146.0, 150.0], [150.0, 152.0, 116.0],
];
pub const FRUCHT_NATUR: [[f32; 3]; FRUECHTE] = [
    [181.0, 160.0, 104.0], [176.0, 160.0, 112.0], [168.0, 154.0, 108.0], [170.0, 160.0, 118.0], [86.0, 108.0, 60.0], [186.0, 174.0, 66.0], [80.0, 106.0, 58.0], [90.0, 110.0, 66.0], [172.0, 148.0, 58.0], [98.0, 124.0, 68.0],
    [118.0, 136.0, 80.0], [110.0, 128.0, 76.0], [140.0, 146.0, 94.0], [170.0, 154.0, 116.0], [122.0, 102.0, 80.0], [128.0, 126.0, 88.0],
    [104.0, 116.0, 74.0], [84.0, 106.0, 62.0], [108.0, 128.0, 76.0], [140.0, 128.0, 98.0], [94.0, 118.0, 84.0], [122.0, 104.0, 138.0],
    [126.0, 106.0, 104.0], [108.0, 108.0, 80.0],
];

fn deckfarbe(d: Decke, natur: bool) -> [f32; 3] {
    match (d, natur) {
        (Decke::Laubwald, false) => [92.0, 128.0, 72.0],
        (Decke::Nadelwald, false) => [64.0, 96.0, 66.0],
        (Decke::Mischwald, false) => [78.0, 112.0, 68.0],
        (Decke::Kahlschlag, false) => [166.0, 170.0, 120.0],
        (Decke::Heide, false) => [172.0, 146.0, 150.0],
        (Decke::Moor, false) => [150.0, 152.0, 116.0],
        (Decke::Ort, false) => [190.0, 198.0, 156.0],
        (Decke::Wasser, false) => SEE,
        (Decke::Fels, false) => [196.0, 192.0, 184.0],
        (Decke::Feld | Decke::Wiese, false) => [172.0, 194.0, 128.0],
        (Decke::Laubwald, true) => [78.0, 98.0, 54.0],
        (Decke::Nadelwald, true) => [56.0, 76.0, 52.0],
        (Decke::Mischwald, true) => [66.0, 86.0, 52.0],
        (Decke::Kahlschlag, true) => [128.0, 122.0, 86.0],
        (Decke::Heide, true) => [126.0, 106.0, 104.0],
        (Decke::Moor, true) => [108.0, 108.0, 80.0],
        (Decke::Ort, true) => [122.0, 134.0, 90.0],
        (Decke::Wasser, true) => SEE_NATUR,
        (Decke::Fels, true) => [150.0, 146.0, 138.0],
        (Decke::Feld | Decke::Wiese, true) => [118.0, 134.0, 82.0],
    }
}

const SEE: [f32; 3] = [104.0, 146.0, 182.0];
const SEE_NATUR: [f32; 3] = [41.0, 55.0, 60.0];

fn grundfarbe(g: Grund, natur: bool) -> [f32; 3] {
    use Grund as G;
    match g {
        G::Garten | G::Nutzgarten => if natur { [116.0, 128.0, 84.0] } else { [178.0, 200.0, 138.0] },
        G::Rasen | G::Wiese | G::Park => if natur { [118.0, 136.0, 84.0] } else { [156.0, 194.0, 120.0] },
        G::Obst => [150.0, 178.0, 104.0],
        G::Sportplatz | G::Tennisplatz => if natur { [92.0, 138.0, 76.0] } else { [112.0, 178.0, 96.0] },
        G::Spielplatz => [200.0, 186.0, 140.0],
        G::Friedhof => [126.0, 146.0, 118.0],
        G::Pflaster | G::Platten | G::Hof | G::Kies | G::Verbund | G::Badplatten => if natur { [146.0, 138.0, 124.0] } else { [206.0, 198.0, 180.0] },
        G::Asphalt | G::Parkplatz | G::Beton | G::Ladezone | G::Vorfeld | G::Exerzierplatz | G::Startbahn | G::Landeplatz => if natur { [112.0, 112.0, 112.0] } else { [176.0, 176.0, 180.0] },
        G::Gleisschotter | G::Lagerplatz => [150.0, 142.0, 134.0],
        G::Abraum => [118.0, 112.0, 106.0],
        G::Brache => [160.0, 156.0, 116.0],
        G::Acker => [158.0, 130.0, 98.0],
        G::Teich | G::Becken | G::Klaerbecken => if natur { SEE_NATUR } else { [92.0, 136.0, 176.0] },
    }
}

pub struct Bild {
    pub b: usize,
    pub h: usize,
    /// RGBA
    pub px: Vec<u8>,
    k: [f32; 4],
}

impl Bild {
    fn setze(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x as usize >= self.b || y as usize >= self.h || a <= 0.0 {
            return;
        }
        let o = (y as usize * self.b + x as usize) * 4;
        for i in 0..3 {
            self.px[o + i] = (self.px[o + i] as f32 * (1.0 - a) + c[i] * a) as u8;
        }
    }

    fn punkt(&self, p: (f32, f32)) -> (f32, f32) {
        ((p.0 - self.k[0]) / (self.k[2] - self.k[0]) * self.b as f32, (p.1 - self.k[1]) / (self.k[3] - self.k[1]) * self.h as f32)
    }

    fn mass(&self) -> f32 {
        self.b as f32 / (self.k[2] - self.k[0])
    }

    /// a line `halb` pixels to each side
    fn linie(&mut self, a: (f32, f32), b: (f32, f32), halb: f32, c: [f32; 3]) {
        let (a, b) = (self.punkt(a), self.punkt(b));
        let r = halb + 1.0;
        if a.0.max(b.0) < -r || a.1.max(b.1) < -r || a.0.min(b.0) > self.b as f32 + r || a.1.min(b.1) > self.h as f32 + r {
            return;
        }
        for y in floor_i(a.1.min(b.1) - r)..=floor_i(a.1.max(b.1) + r) {
            for x in floor_i(a.0.min(b.0) - r)..=floor_i(a.0.max(b.0) + r) {
                let d = sqrt_fast(crate::lot(x as f32 + 0.5, y as f32 + 0.5, a.0, a.1, b.0, b.1)[0]);
                self.setze(x, y, c, (halb + 0.5 - d).clamp(0.0, 1.0));
            }
        }
    }

    /// any simple polygon
    fn vieleck(&mut self, q: &[(f32, f32)], c: [f32; 3]) {
        if let Ok(q) = <&[(f32, f32); 4]>::try_from(q) {
            // (four corners that bulge: the quick way)
            let k = |i: usize| { let (a, b, d) = (q[i], q[(i + 1) % 4], q[(i + 2) % 4]); (b.0 - a.0) * (d.1 - b.1) - (b.1 - a.1) * (d.0 - b.0) };
            if (0..4).all(|i| k(i) >= 0.0) || (0..4).all(|i| k(i) <= 0.0) {
                return self.eck(q, c);
            }
        }
        let p: Vec<(f32, f32)> = q.iter().map(|&p| self.punkt(p)).collect();
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |s, v| (s.0.min(v.1), s.1.max(v.1)));
        let mut schnitt: Vec<f32> = Vec::new();
        for y in floor_i(lo).max(0)..=floor_i(hi).min(self.h as i32 - 1) {
            let fy = y as f32 + 0.5;
            schnitt.clear();
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if (a.1 <= fy) != (b.1 <= fy) {
                    schnitt.push(a.0 + (b.0 - a.0) * (fy - a.1) / (b.1 - a.1));
                }
            }
            schnitt.sort_unstable_by(f32::total_cmp);
            for w in schnitt.chunks_exact(2) {
                for x in floor_i(w[0] + 0.5).max(0)..floor_i(w[1] + 0.5).min(self.b as i32) {
                    self.setze(x, y, c, 1.0);
                }
            }
        }
    }

    fn eck(&mut self, q: &[(f32, f32); 4], c: [f32; 3]) {
        let p = q.map(|p| self.punkt(p));
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for v in p {
            lo = (lo.0.min(v.0), lo.1.min(v.1));
            hi = (hi.0.max(v.0), hi.1.max(v.1));
        }
        if hi.0 < 0.0 || hi.1 < 0.0 || lo.0 > self.b as f32 || lo.1 > self.h as f32 {
            return;
        }
        if hi.0 - lo.0 < 1.5 && hi.1 - lo.1 < 1.5 {
            self.setze(floor_i((lo.0 + hi.0) * 0.5), floor_i((lo.1 + hi.1) * 0.5), c, ((hi.0 - lo.0) * (hi.1 - lo.1)).clamp(0.15, 1.0));
            return;
        }
        for y in floor_i(lo.1)..=floor_i(hi.1) {
            for x in floor_i(lo.0)..=floor_i(hi.0) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut s = 0.0f32;
                let mut drin = true;
                for i in 0..4 {
                    let (a, b) = (p[i], p[(i + 1) % 4]);
                    let k = (b.0 - a.0) * (fy - a.1) - (b.1 - a.1) * (fx - a.0);
                    if k * s < 0.0 {
                        drin = false;
                    }
                    if k != 0.0 {
                        s = k;
                    }
                }
                if drin {
                    self.setze(x, y, c, 1.0);
                }
            }
        }
    }
}

/// the box [x0, z0, x1, z1] as `b` pixels across
pub fn malen(l: &Landstrich, k: [f32; 4], b: usize) -> Bild {
    malen_so(l, k, b, false)
}

pub fn malen_so(l: &Landstrich, k: [f32; 4], b: usize, natur: bool) -> Bild {
    let h = (b as f32 * (k[3] - k[1]) / (k[2] - k[0])) as usize;
    let mut bild = Bild { b, h, px: vec![255; b * h * 4], k };
    let m = (k[2] - k[0]) / b as f32;
    let weit = m.max(12.0);
    for y in 0..h {
        for x in 0..b {
            let (wx, wz) = (k[0] + (x as f32 + 0.5) * m, k[1] + (y as f32 + 0.5) * m);
            let d = l.fluren.decke(wx, wz);
            let feld = if matches!(d, Decke::Feld | Decke::Wiese | Decke::Kahlschlag | Decke::Heide | Decke::Moor) { l.fluren.feld(wx, wz) } else { None };
            let mut c = match feld {
                Some(f) => (if natur { &FRUCHT_NATUR } else { &FRUCHT })[f.frucht as usize],
                None => deckfarbe(d, natur),
            };
            if natur {
                // (each field a little its own, woods in clumps)
                let w = feld.map_or(0.0, |f| crate::noise::rand01(f.erster as i32, 5, 77) - 0.5) + if d.wald() { 1.1 * crate::noise::grad(wx / 60.0, wz / 60.0, 78) } else { 0.3 * crate::noise::grad(wx / 90.0, wz / 90.0, 79) };
                let nass = l.wasser.see(wx, wz).is_some_and(|s| s.0 < 0.0);
                bild.setze(x as i32, y as i32, if nass { SEE_NATUR } else { c.map(|v| v * (1.0 + 0.14 * w)) }, 1.0);
                continue;
            }
            let hoehe = |x: f32, z: f32| if m < 6.0 { l.hoehe(x, z) } else { l.feld.spline(x, z) };
            let (dx, dz) = ((hoehe(wx + weit, wz) - hoehe(wx - weit, wz)) / (2.0 * weit), (hoehe(wx, wz + weit) - hoehe(wx, wz - weit)) / (2.0 * weit));
            // (light from the north west; level ground 1; the lowlands' small slopes stronger than they are)
            let (sx, sz) = (1.9 * dx / (1.0 + 1.2 * dx.abs()), 1.9 * dz / (1.0 + 1.2 * dz.abs()));
            let licht = ((1.0 + 0.72 * (sx + sz)) / crate::math::sqrt(1.0 + sx * sx + sz * sz) * 1.0).clamp(0.42, 1.5);
            let hoch = 1.0 - 0.00045 * (l.feld.spline(wx, wz) - 20.0).clamp(0.0, 400.0);
            for v in &mut c {
                *v = (*v * licht * hoch).clamp(0.0, 255.0);
            }
            if l.wasser.see(wx, wz).is_some_and(|s| s.0 < 0.0) {
                c = SEE;
            }
            bild.setze(x as i32, y as i32, c, 1.0);
        }
    }
    let mass = bild.mass();
    let blau = if natur { SEE_NATUR } else { SEE };
    for t in &l.wasser.laeufe {
        let r = 0.5 * (t.halb[0] + t.halb[1]);
        if r * mass > 0.08 {
            bild.linie(t.a, t.b, (r * mass).max(0.28), blau);
        }
    }
    // ---- the places
    for o in &l.orte {
        let p = |q: (f32, f32)| (q.0 + o.x, q.1 + o.z);
        if o.x + o.radius < k[0] || o.x - o.radius > k[2] || o.z + o.radius < k[1] || o.z - o.radius > k[3] {
            continue;
        }
        if mass > 0.05 {
            for f in &o.bestand.flaechen {
                let c = grundfarbe(f.art, natur);
                let q: Vec<(f32, f32)> = f.ecken.iter().map(|&q| p(q)).collect();
                bild.vieleck(&q, c);
            }
        }
    }
    strassen(&mut bild, l, k, natur);
    for o in &l.orte {
        let p = |q: (f32, f32)| (q.0 + o.x, q.1 + o.z);
        if o.x + o.radius < k[0] || o.x - o.radius > k[2] || o.z + o.radius < k[1] || o.z - o.radius > k[3] {
            continue;
        }
        for t in &o.bestand.trakte {
            let c = match (t.dach, natur) {
                (Dachform::Flach | Dachform::Shed | Dachform::Ohne, true) => [128.0, 126.0, 124.0],
                (_, true) => [138.0, 82.0, 66.0],
                (Dachform::Flach | Dachform::Shed | Dachform::Ohne, _) => [138.0, 138.0, 146.0],
                _ if t.fassade == Fassade::Blech => [120.0, 116.0, 122.0],
                _ => [170.0, 76.0, 58.0],
            };
            bild.eck(&[p(t.ecke(-1.0, -1.0)), p(t.ecke(1.0, -1.0)), p(t.ecke(1.0, 1.0)), p(t.ecke(-1.0, 1.0))], c);
        }
        if mass > 0.12 {
            for t in &o.bestand.baeume {
                let q = p((t.x, t.z));
                bild.linie(q, (q.0 + 0.1, q.1), 0.28 * t.hoch * mass, [78.0, 124.0, 66.0]);
            }
        }
    }
    // ---- the tracks that follow the ground
    if mass > 0.02 {
        for n in l.fluren.pfadkorb.kasten(k) {
            let (p, i) = l.fluren.pfadstuecke[n as usize];
            let p = &l.fluren.pfade[p as usize];
            let c = if natur { [146.0, 136.0, 108.0] } else if p.klasse == Klasse::Waldweg { [196.0, 186.0, 150.0] } else { [226.0, 212.0, 176.0] };
            bild.linie(p.punkte[i as usize - 1], p.punkte[i as usize], (p.klasse.halb() * mass).max(if natur { 0.05 } else { 0.18 }), c);
        }
    }
    // ---- the roads, the greater ones over the lesser
    if natur {
        for t in l.netz.stuecke.iter().filter(|t| !t.tunnel) {
            let c = match t.klasse { Klasse::Weg | Klasse::Feldweg | Klasse::Waldweg => [138.0, 130.0, 112.0], Klasse::Bahn => [120.0, 112.0, 104.0], _ => [104.0, 102.0, 98.0] };
            bild.linie(t.a, t.b, (t.halb * mass).max(0.1), c);
        }
        return bild;
    }
    for klasse in [Klasse::Feldweg, Klasse::Waldweg, Klasse::Weg, Klasse::Bahn, Klasse::Neben, Klasse::Haupt, Klasse::Autobahn] {
        for rand in [true, false] {
            for t in l.netz.stuecke.iter().filter(|t| t.klasse == klasse) {
                let (min, c) = strassenfarbe(klasse);
                let r = (t.halb * mass).max(min);
                // (a tunnel: dashes)
                if t.tunnel {
                    if !rand && floor_i((t.a.0 + t.a.1) / 90.0) & 1 == 0 {
                        bild.linie(t.a, t.b, 0.6 * r, c);
                    }
                    continue;
                }
                if rand {
                    if klasse <= Klasse::Haupt || mass > 0.1 {
                        bild.linie(t.a, t.b, r + 0.55, if t.bruecke { [40.0, 40.0, 44.0] } else { [118.0, 104.0, 92.0] });
                    }
                } else {
                    bild.linie(t.a, t.b, r, c);
                }
            }
        }
    }
    // ---- the airfields: their map's square, the runway
    for o in l.orte.iter().filter(|o| o.art == OrtArt::Platz) {
        let e = |x: f32, z: f32| (o.x + x, o.z + z);
        for (a, b) in [((-1280.0, -1280.0), (1280.0, -1280.0)), ((1280.0, -1280.0), (1280.0, 1280.0)), ((1280.0, 1280.0), (-1280.0, 1280.0)), ((-1280.0, 1280.0), (-1280.0, -1280.0))] {
            bild.linie(e(a.0, a.1), e(b.0, b.1), 0.8, [170.0, 40.0, 40.0]);
        }
        bild.linie(e(-1120.0, -1000.0), e(-1120.0, 800.0), (22.5 * mass).max(1.2), [60.0, 60.0, 66.0]);
    }
    bild
}

/// how a road is drawn: half as wide as this at least (pixels), its colour
fn strassenfarbe(k: Klasse) -> (f32, [f32; 3]) {
    match k {
        Klasse::Autobahn => (1.1, [226.0, 122.0, 84.0]),
        Klasse::Haupt => (0.75, [244.0, 204.0, 104.0]),
        Klasse::Neben => (0.45, [250.0, 246.0, 226.0]),
        Klasse::Weg => (0.28, [232.0, 226.0, 206.0]),
        Klasse::Feldweg => (0.16, [214.0, 198.0, 160.0]),
        Klasse::Waldweg => (0.18, [206.0, 188.0, 150.0]),
        Klasse::Bahn => (0.5, [58.0, 58.0, 62.0]),
    }
}

/// the streets of the places as the net has them (wege): near enough their pavements and junctions too
fn strassen(bild: &mut Bild, l: &Landstrich, k: [f32; 4], natur: bool) {
    let mass = bild.mass();
    let w = &l.wege;
    let (fahrbahn, gehweg) = if natur { ([116.0, 114.0, 110.0], [150.0, 147.0, 140.0]) } else { ([250.0, 248.0, 242.0], [206.0, 200.0, 190.0]) };
    let mut stuecke: Vec<(u32, u32)> = w.korb.kasten(k).into_iter().map(|n| w.stuecke[n as usize]).filter(|s| w.kanten[s.0 as usize].ort != crate::wege::KEINER).collect();
    stuecke.sort_unstable();
    let nah = mass > 0.22;
    for rand in [true, false] {
        if rand && !nah {
            continue;
        }
        for &(e, i) in &stuecke {
            let e = &w.kanten[e as usize];
            let p = |i: usize| (e.um.0 + e.punkte[i].0, e.um.1 + e.punkte[i].1);
            let r = e.profil.halb + if rand { e.profil.seite } else { 0.0 };
            bild.linie(p(i as usize - 1), p(i as usize), (r * mass).max(0.22), if rand { gehweg } else { fahrbahn });
        }
        // (the region's roads go on through the place as they came to it: none of them seems to end at the first houses)
        if !natur && !rand {
            for klasse in [Klasse::Weg, Klasse::Neben, Klasse::Haupt] {
                let (min, c) = strassenfarbe(klasse);
                for saum in [true, false] {
                    if saum && klasse > Klasse::Haupt {
                        continue;
                    }
                    for &(e, i) in stuecke.iter().filter(|s| w.kanten[s.0 as usize].durch == Some(klasse)) {
                        let e = &w.kanten[e as usize];
                        let p = |i: usize| (e.um.0 + e.punkte[i].0, e.um.1 + e.punkte[i].1);
                        let r = (klasse.halb() * mass).max(min);
                        bild.linie(p(i as usize - 1), p(i as usize), if saum { r + 0.55 } else { r }, if saum { [118.0, 104.0, 92.0] } else { c });
                    }
                }
            }
        }
        if !nah {
            continue;
        }
        for n in w.knotenkorb.kasten(k) {
            let kn = &w.knoten[n as usize];
            let m = (kn.um.0 + kn.p.0, kn.um.1 + kn.p.1);
            let f = w.form(n as usize);
            if rand {
                for q in f.ecken().filter(|q| q.bord) {
                    for i in 1..q.innen.len() {
                        bild.eck(&[q.innen[i - 1], q.innen[i], q.aussen[i], q.aussen[i - 1]].map(|p| (m.0 + p[0], m.1 + p[1])), gehweg);
                    }
                }
            } else if kn.arme.iter().any(|a| w.kanten[a.kante as usize].gasse.is_some()) {
                let p: Vec<(f32, f32)> = f.rand().iter().map(|p| (m.0 + p[0], m.1 + p[1])).collect();
                if p.len() > 2 {
                    let durch = kn.arme.iter().filter_map(|a| w.kanten[a.kante as usize].durch).min();
                    bild.vieleck(&p, durch.filter(|_| !natur).map_or(fahrbahn, |d| strassenfarbe(d).1));
                }
            }
        }
    }
}

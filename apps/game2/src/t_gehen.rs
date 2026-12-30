// t_gehen -- (the region) can one walk through a building taken apart (landstrich::aufbau): without physics, on a grid of cells, for every building of a land in a
// minute.  A man of 1.80 m and 56 cm stands on what is flat or slopes like stairs, steps up a hand and a half, goes where nothing stands in his way.
//
//   karte      where he can stand: Karte, its ways from one place to another
//   gehen      from its doors through all of it: which rooms he gets to
//   Gang       what came of it

use alloc::vec::Vec;

use landstrich::aufbau::{self, Aufbau, Fuell, Rolle};
use landstrich::math::sqrt;
use landstrich::typen::Trakt;

/// a cell's side (m), the man: half his breadth, his height, how high he steps
const ZELLE: f32 = 0.13;
const RADIUS: f32 = 0.27;
const GROSS: f32 = 1.80;
const STUFE: f32 = 0.32;

pub struct Gang {
    /// rooms: did he get there, how much of its floor was there to walk on, how much of that he got to (m²)
    pub raeume: Vec<(bool, f32, f32)>,
    /// doors and gates he began at
    pub tueren: usize,
    /// windows with an inner wall right behind them
    pub verbaut: usize,
    /// places of his ways, for a picture
    pub wege: Vec<[f32; 3]>,
}

struct Netz {
    o: [f32; 2],
    n: [usize; 2],
    /// half his breadth
    r: f32,
    /// what stands in the way of a man whose middle is in a cell: the cell (its lowest bit: it is solid right there, or a foot's breadth beside), from .. to
    weg: Vec<(u32, [f32; 2])>,
}

impl Netz {
    /// a rectangle on the plan (its middle, two directions, half its sides) with a height at each place of it: `y(a, b)` from .. to
    fn eintragen(&mut self, m: [f32; 2], u: [f32; 2], v: [f32; 2], halb: [f32; 2], y: &dyn Fn(f32, f32) -> [f32; 2]) {
        let r = self.r + ZELLE;
        let w = [0, 1].map(|k| u[k].abs() * halb[0] + v[k].abs() * halb[1] + r);
        let von = [0, 1].map(|k| (((m[k] - w[k] - self.o[k]) / ZELLE).max(0.0)) as usize);
        let bis = [0, 1].map(|k| (((m[k] + w[k] - self.o[k]) / ZELLE).max(0.0) as usize + 1).min(self.n[k]));
        for j in von[1]..bis[1] {
            for i in von[0]..bis[0] {
                let d = [self.o[0] + (i as f32 + 0.5) * ZELLE - m[0], self.o[1] + (j as f32 + 0.5) * ZELLE - m[1]];
                let (a, b) = (d[0] * u[0] + d[1] * u[1], d[0] * v[0] + d[1] * v[1]);
                let (p, q) = (a.clamp(-halb[0], halb[0]), b.clamp(-halb[1], halb[1]));
                let weit = (a - p) * (a - p) + (b - q) * (b - q);
                if weit < self.r * self.r {
                    self.weg.push((((j * self.n[0] + i) as u32) << 1 | u32::from(weit < 0.004), y(p, q)));
                }
            }
        }
    }
}

/// the heights a man can stand at, cell by cell
pub struct Karte {
    o: [f32; 2],
    n: [usize; 2],
    hoehen: Vec<f32>,
    pl: Vec<u32>,
}

impl core::ops::Index<usize> for Karte {
    type Output = [f32];
    fn index(&self, k: usize) -> &[f32] {
        &self.hoehen[self.pl[k] as usize..self.pl[k + 1] as usize]
    }
}

impl Karte {
    pub fn zelle(&self, p: [f32; 2]) -> Option<usize> {
        let i = [0, 1].map(|k| ((p[k] - self.o[k]) / ZELLE) as usize);
        (p[0] >= self.o[0] && p[1] >= self.o[1] && i[0] < self.n[0] && i[1] < self.n[1]).then(|| i[1] * self.n[0] + i[0])
    }

    pub fn mitte(&self, k: usize) -> [f32; 2] {
        [self.o[0] + ((k % self.n[0]) as f32 + 0.5) * ZELLE, self.o[1] + ((k / self.n[0]) as f32 + 0.5) * ZELLE]
    }

    /// the height nearest to that one at a place, no farther than `weit` from it: which of its cell's
    pub fn auf(&self, p: [f32; 3], weit: f32) -> Option<(usize, usize)> {
        let k = self.zelle([p[0], p[2]])?;
        self[k].iter().enumerate().take(64).filter(|(_, h)| (**h - p[1]).abs() < weit).min_by(|a, b| (a.1 - p[1]).abs().total_cmp(&(b.1 - p[1]).abs())).map(|(q, _)| (k, q))
    }

    /// the one nearest to a place, no farther than `r` on the plan
    pub fn nahe(&self, p: [f32; 3], r: f32) -> Option<(usize, usize)> {
        let n = (r / ZELLE) as i32;
        let mut best: Option<(f32, (usize, usize))> = None;
        for i in -n..=n {
            for j in -n..=n {
                let (dx, dz) = (i as f32 * ZELLE, j as f32 * ZELLE);
                let weit = dx * dx + dz * dz;
                if best.is_none_or(|b| weit < b.0) && let Some(k) = self.auf([p[0] + dx, p[1], p[2] + dz], 0.45) {
                    best = Some((weit, k));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// can he go straight from one place to another, his feet at the ground
    pub fn gerade(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let n = (sqrt(dx * dx + dz * dz) / 0.07) as usize + 1;
        let mut y = a[1];
        (1..=n).all(|i| {
            let t = i as f32 / n as f32;
            self.auf([a[0] + dx * t, y, a[2] + dz * t], STUFE).is_some_and(|(k, q)| { y = self[k][q]; true })
        }) && (y - b[1]).abs() < 0.2
    }

    /// the shortest way from a place to the first one that will do: the places on it.  Up stairs from their foot, not from their side, where that goes
    pub fn weg(&self, von: (usize, usize), gut: &dyn Fn([f32; 3]) -> bool) -> Option<Vec<[f32; 3]>> {
        self.weg_mit(von, gut, 0.17).or_else(|| self.weg_mit(von, gut, STUFE))
    }

    fn weg_mit(&self, von: (usize, usize), gut: &dyn Fn([f32; 3]) -> bool, stufe: f32) -> Option<Vec<[f32; 3]>> {
        let nr = |k: usize, q: usize| self.pl[k] as usize + q;
        let mut her: Vec<u32> = alloc::vec![u32::MAX; self.hoehen.len()];
        // (place, cell) in the order he gets to them
        let mut reihe: Vec<(u32, u32)> = alloc::vec![(nr(von.0, von.1) as u32, von.0 as u32)];
        her[nr(von.0, von.1)] = nr(von.0, von.1) as u32;
        let mut n = 0;
        let ort = |(p, k): (u32, u32)| { let m = self.mitte(k as usize); [m[0], self.hoehen[p as usize], m[1]] };
        let mut wo: Vec<u32> = alloc::vec![0];
        while n < reihe.len() {
            let hier = reihe[n];
            if gut(ort(hier)) {
                let mut v = alloc::vec![ort(hier)];
                let mut i = n;
                while wo[i] as usize != i {
                    i = wo[i] as usize;
                    v.push(ort(reihe[i]));
                }
                v.reverse();
                return Some(v);
            }
            let (y, k) = (self.hoehen[hier.0 as usize], hier.1 as usize);
            for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (a, b) = ((k % self.n[0]) as i32 + di, (k / self.n[0]) as i32 + dj);
                if a < 0 || b < 0 || a as usize >= self.n[0] || b as usize >= self.n[1] {
                    continue;
                }
                let m = b as usize * self.n[0] + a as usize;
                for (r, h) in self[m].iter().enumerate().take(64) {
                    if (h - y).abs() < stufe && her[nr(m, r)] == u32::MAX {
                        her[nr(m, r)] = hier.0;
                        reihe.push((nr(m, r) as u32, m as u32));
                        wo.push(n as u32);
                    }
                }
            }
            n += 1;
        }
        None
    }
}

/// where he can stand in a building.  `teile`: its wings; `moebel`: with its furniture; `rand`: so far the ground goes on outside of its walls
pub fn karte(a: &Aufbau, teile: &[Trakt], moebel: bool, rand: f32) -> Karte {
    karte_mit(a, teile, moebel, rand, RADIUS)
}

/// ... for a man of another breadth (half of it): one who keeps off the walls
pub fn karte_mit(a: &Aufbau, teile: &[Trakt], moebel: bool, rand: f32, radius: f32) -> Karte {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for t in teile {
        for e in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let p = t.ecke(e.0, e.1);
            (lo, hi) = ([lo[0].min(p.0), lo[1].min(p.1)], [hi[0].max(p.0), hi[1].max(p.1)]);
        }
    }
    let o = [lo[0] - 1.0, lo[1] - 1.0];
    let n = [0, 1].map(|k| ((hi[k] - lo[k] + 2.0) / ZELLE) as usize + 1);
    let mut z = Netz { o, n, r: radius, weg: Vec::with_capacity(8 * n[0] * n[1]) };
    // ---- the ground under all of it, a step around it
    for s in &a.sohlen {
        let t = &teile[s.trakt as usize];
        let raus = |p: f32, ende: f32| if (p.abs() - 0.5 * ende).abs() < 0.03 { p + rand * p.signum() } else { p };
        let (von, bis) = ((raus(s.von.0, t.breit), raus(s.von.1, t.tief)), (raus(s.bis.0, t.breit), raus(s.bis.1, t.tief)));
        let (u, v) = (0.5 * (von.0 + bis.0), 0.5 * (von.1 + bis.1));
        z.eintragen([t.x - t.hin.1 * u + t.hin.0 * v, t.z + t.hin.0 * u + t.hin.1 * v], [-t.hin.1, t.hin.0], [t.hin.0, t.hin.1], [0.5 * (bis.0 - von.0), 0.5 * (bis.1 - von.1)], &|_, _| [s.oben - 1.0, s.oben]);
    }
    for k in aufbau::kaesten(a, &[], &|_| false) {
        let t = &a.tafeln[k.tafel as usize];
        let nn = t.aussen();
        if nn[1].abs() > 0.03 && nn[1].abs() < 0.5 {
            // (a wall that leans: slices of it)
            let teile = (2.0 * k.halb[1] / 0.25) as usize + 1;
            let l = sqrt(nn[0] * nn[0] + nn[2] * nn[2]);
            for i in 0..teile {
                let a = k.halb[1] * ((2 * i + 1) as f32 / teile as f32 - 1.0);
                let h = k.halb[1] / teile as f32 * l;
                let m = [0, 1, 2].map(|q| k.mitte[q] + a * k.v[q]);
                z.eintragen([m[0], m[2]], [k.u[0], k.u[2]], [nn[0] / l, nn[2] / l], [k.halb[0], k.halb[2]], &|_, _| [m[1] - h, m[1] + h]);
            }
        } else if nn[1].abs() < 0.03 {
            z.eintragen([k.mitte[0], k.mitte[2]], [k.u[0], k.u[2]], [nn[0], nn[2]], [k.halb[0], k.halb[2]], &|_, _| [k.mitte[1] - k.halb[1], k.mitte[1] + k.halb[1]]);
        } else {
            // (flat or sloping: thick straight down)
            let l = sqrt(k.v[0] * k.v[0] + k.v[2] * k.v[2]).max(1e-3);
            let dick = k.halb[2] / nn[1].abs();
            z.eintragen([k.mitte[0], k.mitte[2]], [k.u[0], k.u[2]], [k.v[0] / l, k.v[2] / l], [k.halb[0], k.halb[1] * l], &|_, b| { let y = k.mitte[1] + b * k.v[1] / l; [y - dick, y + dick] });
        }
    }
    // ---- panes that begin at the floor: a shop's front (none within a foot of a door: the cells round up, a door in the corner of a building is narrow enough)
    for t in a.tafeln.iter().filter(|t| t.v[1] > 0.99) {
        let (lx, ly, nn) = (a.linien_x(t), a.linien_y(t), t.aussen());
        for j in 0..t.nv() {
            let tuer = |x: f32| (0..t.nu()).any(|i| matches!(a.fuell[t.nr(i, j)], Fuell::Tuer | Fuell::Tor) && x > lx[i] - 0.35 && x < lx[i + 1] + 0.35);
            for i in (0..t.nu()).filter(|i| a.fuell[t.nr(*i, j)] == Fuell::Scheibe && !tuer(lx[*i]) && !tuer(lx[*i + 1])) {
                let m = t.ort(0.5 * (lx[i] + lx[i + 1]), ly[j], 0.1);
                z.eintragen([m[0], m[2]], [t.u[0], t.u[2]], [nn[0], nn[2]], [0.5 * (lx[i + 1] - lx[i]), 0.05], &|_, _| [m[1], m[1] + ly[j + 1] - ly[j]]);
            }
        }
    }
    for t in &a.treppen {
        let (h, q) = ([t.hin.0, t.hin.1], [-t.hin.1, t.hin.0]);
        let m = [t.fuss[0] + 0.5 * t.lang * h[0], t.fuss[2] + 0.5 * t.lang * h[1]];
        z.eintragen(m, h, q, [0.5 * t.lang, 0.5 * t.breit], &|s, _| { let y = t.fuss[1] + t.hoch * (s / t.lang + 0.5); [y - 0.2, y] });
    }
    for t in aufbau::wangen(&a.treppen) {
        let [[von, unten], [bis, spitze], [_, oben]] = t.ecken;
        let (m, l) = (0.5 * (von + bis), bis - von);
        z.eintragen([t.fuss[0] + m * t.hin.0, t.fuss[2] + m * t.hin.1], [t.hin.0, t.hin.1], [-t.hin.1, t.hin.0], [0.5 * l, t.dick], &|s, _| { let k = s / l + 0.5; [unten + (spitze - unten) * k, oben + (spitze - oben) * k] });
    }
    if moebel {
        for m in &a.moebel {
            z.eintragen([m.ort[0], m.ort[2]], [-m.hin.1, m.hin.0], [m.hin.0, m.hin.1], [m.halb[0], m.halb[2]], &|_, _| [m.ort[1], m.ort[1] + 2.0 * m.halb[1]]);
        }
    }
    // ---- where he can stand
    // (cell by cell: the first of each one's in `ab`)
    let zellen = n[0] * n[1];
    let mut ab: Vec<u32> = alloc::vec![0; zellen + 1];
    for w in &z.weg {
        ab[(w.0 >> 1) as usize + 1] += 1;
    }
    for k in 0..zellen {
        ab[k + 1] += ab[k];
    }
    let mut hier = ab.clone();
    let mut weg = alloc::vec![(false, [0.0f32; 2]); z.weg.len()];
    for w in &z.weg {
        let k = (w.0 >> 1) as usize;
        weg[hier[k] as usize] = (w.0 & 1 == 1, w.1);
        hier[k] += 1;
    }
    let (mut hoehen, mut pl) = (Vec::with_capacity(2 * zellen), Vec::with_capacity(zellen + 1));
    pl.push(0u32);
    for k in 0..zellen {
        let w = &weg[ab[k] as usize..ab[k + 1] as usize];
        let von = hoehen.len();
        hoehen.extend(w.iter().filter(|f| f.0).map(|f| f.1[1]).filter(|y| !w.iter().any(|w| w.1[1] > y + STUFE + 0.02 && w.1[0] < y + GROSS)));
        hoehen[von..].sort_unstable_by(f32::total_cmp);
        let mut m = von;
        for i in von..hoehen.len() {
            if m == von || hoehen[i] - hoehen[m - 1] >= 0.05 {
                hoehen[m] = hoehen[i];
                m += 1;
            }
        }
        hoehen.truncate(m);
        pl.push(m as u32);
    }
    Karte { o, n, hoehen, pl }
}

/// `teile`: the building's wings.  `moebel`: with its furniture
pub fn gehen(a: &Aufbau, teile: &[Trakt], moebel: bool) -> Gang {
    let plaetze = karte(a, teile, moebel, 0.7);
    let (o, n) = (plaetze.o, plaetze.n);
    let mut da: Vec<u64> = alloc::vec![0; n[0] * n[1]];
    let mut offen: Vec<(usize, usize)> = Vec::new();
    let zelle = |p: [f32; 2]| plaetze.zelle(p);
    let mut tueren = 0;
    for t in &a.tueren {
        let s = &a.tafeln[t.tafel as usize];
        let (lx, ly) = (a.linien_x(s), a.linien_y(s));
        let (x, y) = (0.5 * (lx[t.i.0 as usize] + lx[t.i.1 as usize]), ly[t.j.0 as usize]);
        // (behind the leaf, in the opening: a leaf of two may be narrow, so its middle and the opening's edge)
        let mut geht = false;
        for x in [x, lx[t.i.0 as usize], lx[t.i.1 as usize]] {
            let p = s.ort(x, y, 0.5 * (s.dick[0] + s.dick[1]));
            let Some(k) = zelle([p[0], p[2]]) else { continue };
            for (q, h) in plaetze[k].iter().enumerate().take(64) {
                if (h - p[1]).abs() < 0.75 && da[k] >> q & 1 == 0 {
                    da[k] |= 1 << q;
                    offen.push((k, q));
                    geht = true;
                } else if (h - p[1]).abs() < 0.75 {
                    geht = true;
                }
            }
        }
        tueren += usize::from(geht);
    }
    // (an open tower: from the foot of its stairs)
    if let (true, Some(t)) = (a.tueren.is_empty(), a.treppen.first()) {
        if let Some(k) = zelle([t.fuss[0] + 0.3 * t.hin.0, t.fuss[2] + 0.3 * t.hin.1]) {
            if let Some(q) = plaetze[k].iter().position(|h| (h - t.fuss[1]).abs() < 0.8) {
                da[k] |= 1 << q;
                offen.push((k, q));
            }
        }
    }
    while let Some((k, q)) = offen.pop() {
        let y = plaetze[k][q];
        let (i, j) = (k % n[0], k / n[0]);
        for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (a, b) = (i as i32 + di, j as i32 + dj);
            if a < 0 || b < 0 || a as usize >= n[0] || b as usize >= n[1] {
                continue;
            }
            let m = b as usize * n[0] + a as usize;
            for (r, h) in plaetze[m].iter().enumerate().take(64) {
                if (h - y).abs() < STUFE && da[m] >> r & 1 == 0 {
                    da[m] |= 1 << r;
                    offen.push((m, r));
                }
            }
        }
    }
    // ---- the rooms
    let raeume = a.raeume.iter().map(|r| {
        let t = &teile[r.trakt as usize];
        let (mut platz, mut hin) = (0usize, 0usize);
        let (b, l) = (r.bis.0 - r.von.0, r.bis.1 - r.von.1);
        let (nb, nl) = ((b / 0.3) as usize + 1, (l / 0.3) as usize + 1);
        for i in 0..nb {
            for j in 0..nl {
                let p = (r.von.0 + b * (i as f32 + 0.5) / nb as f32, r.von.1 + l * (j as f32 + 0.5) / nl as f32);
                let w = [t.x - t.hin.1 * p.0 + t.hin.0 * p.1, t.z + t.hin.0 * p.0 + t.hin.1 * p.1];
                let Some(k) = zelle(w) else { continue };
                for (q, h) in plaetze[k].iter().enumerate().take(64) {
                    if (h - r.unten).abs() < 0.12 {
                        platz += 1;
                        hin += (da[k] >> q & 1) as usize;
                    }
                }
            }
        }
        let je = b * l / (nb * nl) as f32;
        (hin > 0, platz as f32 * je, hin as f32 * je)
    }).collect();
    // ---- windows with a wall behind them
    let innen: Vec<_> = a.tafeln.iter().filter(|t| t.rolle == Rolle::Innen).collect();
    let mut verbaut = 0;
    for t in a.tafeln.iter().filter(|t| t.rolle == Rolle::Aussen && t.v[1] > 0.99) {
        for j in 0..t.nv() {
            for i in 0..t.nu() {
                if a.fuell[t.nr(i, j)] != Fuell::Scheibe {
                    continue;
                }
                let m = a.mitte(t, i, j);
                let p = t.ort(m[0], m[1], t.dick[0] + t.dick[1] + 0.1);
                let da = innen.iter().any(|w| {
                    let q = w.darin(p);
                    q[0] > -0.02 && q[1] > 0.0 && q[2] > 0.0 && q[2] < w.dick[0] + w.dick[1] && q[0] < a.linien_x(w)[w.nu()] + 0.02 && q[1] < a.linien_y(w)[w.nv()]
                });
                verbaut += usize::from(da);
            }
        }
    }
    let wege = (0..da.len()).flat_map(|k| (0..plaetze[k].len().min(64)).filter(|q| da[k] >> q & 1 == 1).map(|q| [o[0] + ((k % n[0]) as f32 + 0.5) * ZELLE, plaetze[k][q], o[1] + ((k / n[0]) as f32 + 0.5) * ZELLE]).collect::<Vec<_>>()).collect();
    Gang { raeume, tueren, verbaut, wege }
}

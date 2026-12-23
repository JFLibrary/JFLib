// bild_land/wege -- everything one drives on: streets, roads, tracks, railways, bridges, tunnels
//
//   linien   every road and street as a line; where they meet, who goes through, how the corners are rounded
//   belag    their surfaces, kerbs, pavements, verges, paint
//   bruecken the bridges, each kind its own structure; bau: beams, blocks, swept sections
//   zubehoer what stands beside a road near by, its patches and puddles; zeichen: the signs
//   schienen the railway; tunnel: portals and tubes
//   stoffe   what they are made of

pub mod bau;
pub mod belag;
pub mod bruecken;
pub mod linien;
pub mod schienen;
pub mod stoffe;
pub mod tunnel;
pub mod zeichen;
pub mod zubehoer;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game2_core::munster::stufe;
use landstrich::Landstrich;
use physics::math::sqrt;
use physics::Vec3;

use super::feines::{self, Zelle};
use super::{auf_karte, band, boden, offen, Bau, Wann, Welt, HUB};
use belag::Leger;
pub use stoffe::stoffe;

/// where the far view's roads and sheets come down to their true height: bridges' ends, tunnels' mouths
pub fn bauwerke(l: &Landstrich) -> BTreeMap<(i32, i32), Vec<[f64; 2]>> {
    let mut m: BTreeMap<(i32, i32), Vec<[f64; 2]>> = BTreeMap::new();
    let mut hin = |p: (f32, f32)| m.entry(zelle(p.0 as f64, p.1 as f64)).or_default().push([p.0 as f64, p.1 as f64]);
    for b in &l.netz.bruecken {
        hin(b.linie[0].0);
        hin(b.linie[b.linie.len() - 1].0);
    }
    for t in &l.netz.tunnel {
        hin(t.linie[0].0);
        hin(t.linie[t.linie.len() - 1].0);
    }
    m
}

pub(super) fn floor(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

/// for each square of feines.rs the bridges that reach into it (one of the region's, or of a place's streets)
pub fn feinbruecken(l: &Landstrich, plan: &linien::Netzplan) -> BTreeMap<(i32, i32), Vec<(u32, bool)>> {
    let mut m: BTreeMap<(i32, i32), Vec<(u32, bool)>> = BTreeMap::new();
    for (ort, v) in [(false, &l.netz.bruecken), (true, &plan.ortsbruecken)] {
        for (n, b) in v.iter().enumerate() {
            let mut hin = |x: f64, z: f64| { let e = m.entry(feines::zelle(x, z)).or_default(); if !e.contains(&(n as u32, ort)) { e.push((n as u32, ort)); } };
            for p in &b.linie {
                hin(p.0 .0 as f64, p.0 .1 as f64);
            }
            // (what stands before it)
            for (a, c) in [(0, 1), (b.linie.len() - 1, b.linie.len() - 2)] {
                let (p, q) = (b.linie[a].0, b.linie[c].0);
                let (dx, dz) = ((p.0 - q.0) as f64, (p.1 - q.1) as f64);
                let e = sqrt(dx * dx + dz * dz).max(0.1);
                hin(p.0 as f64 + 7.0 * dx / e, p.1 as f64 + 7.0 * dz / e);
            }
        }
    }
    m
}

/// what stands in running water: the bridges' piers
pub fn im_strom(l: &Landstrich) -> Vec<super::wasser::Hindernis> {
    let mut v = Vec::new();
    for b in &l.netz.bruecken {
        for &s in &b.pfeiler {
            let mut w = 0.0;
            for t in b.linie.windows(2) {
                let (dx, dz) = ((t[1].0 .0 - t[0].0 .0) as f64, (t[1].0 .1 - t[0].0 .1) as f64);
                let e = sqrt(dx * dx + dz * dz);
                if s as f64 >= w && (s as f64) < w + e {
                    let k = (s as f64 - w) / e.max(1e-3);
                    let p = [t[0].0 .0 as f64 + dx * k, t[0].0 .1 as f64 + dz * k];
                    if l.wasser.fluss(p[0] as f32, p[1] as f32).is_some_and(|f| f[0] < 0.0) {
                        v.push(super::wasser::Hindernis { ort: p, halb: 1.0, weit: 16.0 });
                    }
                    break;
                }
                w += e;
            }
        }
    }
    v
}

fn zelle(x: f64, z: f64) -> (i32, i32) {
    (floor(x / 100.0) as i32, floor(z / 100.0) as i32)
}

impl Welt {
    /// how near the end of a bridge or a tunnel a place is: 1 within 30 m .. 0 from 90 m on
    pub fn am_bauwerk(&self, x: f64, z: f64) -> f64 {
        let (i, k) = zelle(x, z);
        let mut d = 90.0f64 * 90.0;
        for c in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, k + b))) {
            for p in self.bauwerke.get(&c).map_or(&[][..], |v| &v[..]) {
                d = d.min((p[0] - x) * (p[0] - x) + (p[1] - z) * (p[1] - z));
            }
        }
        stufe(90.0, 30.0, sqrt(d))
    }

    /// (what is seen from afar is put up HUB higher) so much higher than it is a way lies there: over the fields' sheets, but down to its true
    /// height at a bridge, and in a place, whose own ground lies as it is
    pub fn fernlage(&self, x: f64, z: f64) -> f64 {
        0.5 * (1.0 - self.am_bauwerk(x, z)) * (1.0 - 0.88 * self.im_ort(x, z)) - HUB * self.liegt_auf(x, z)
    }
}

pub fn bauen(w: &Welt, b: &mut Bau, i: i32, k: i32) {
    let l = w.l;
    let inh = w.an(i, k);
    // ---- the tracks that follow the ground
    for &(s, q) in &inh.pfade {
        let p = &l.fluren.pfade[s as usize];
        let q = q as usize;
        let h = [p.klasse.halb() as f64; 2];
        // (a road it comes to lies over it: it ends at its edge, goes on behind it)
        let (a, e) = (p.punkte[q - 1], p.punkte[q]);
        let auf = |t: f32| {
            let (x, z) = (a.0 + (e.0 - a.0) * t, a.1 + (e.1 - a.1) * t);
            l.netz.korb.an(x, z).iter().any(|&n| { let s = &l.netz.stuecke[n as usize]; let r = s.klasse.halb() + 0.5; !s.bruecke && !s.tunnel && landstrich::lot(x, z, s.a.0, s.a.1, s.b.0, s.b.1)[0] < r * r })
        };
        let lang = landstrich::math::sqrt((e.0 - a.0) * (e.0 - a.0) + (e.1 - a.1) * (e.1 - a.1));
        let n = ((lang / 2.5) as usize + 1).min(400);
        let zu: Vec<bool> = (0..=n).map(|i| auf(i as f32 / n as f32)).collect();
        let mut legen = |punkte: &[(f32, f32)], q: usize, v0: f64| {
            band(b, stoffe::SPUR_FERN, Wann::Fern, punkte, q, h, 30.0, v0, 16.0, &|x, z, _| offen(l, x, z) + 0.30);
            band(b, stoffe::SPUR, Wann::Nah, punkte, q, h, 5.0, v0, 16.0, &|x, z, _| boden(l, x, z) + 0.05);
        };
        if !zu.iter().any(|z| *z) {
            legen(&p.punkte, q, 0.0);
            continue;
        }
        let mut i = 0;
        while i <= n {
            let von = i;
            while i <= n && !zu[i] {
                i += 1;
            }
            if i > von + 1 {
                let o = |i: usize| { let t = i as f32 / n as f32; (a.0 + (e.0 - a.0) * t, a.1 + (e.1 - a.1) * t) };
                legen(&[o(von), o(i - 1)], 1, (lang * von as f32 / n as f32) as f64);
            }
            i += 1;
        }
    }
    // ---- roads and streets, where they meet
    for wann in [Wann::Nah, Wann::Fern] {
        let g = Leger { w, wann };
        for &(li, q) in &inh.wege {
            let l = &w.plan.linien[li as usize];
            let p = l.p[q as usize];
            if !auf_karte(p[0], p[1]) {
                belag::stueck(&g, b, l, li, q as usize);
            }
        }
        for &n in &inh.knoten {
            let kn = &w.plan.knoten[n as usize];
            if auf_karte(kn.ort[0], kn.ort[1]) {
                continue;
            }
            let haupt = &w.plan.linien[kn.arme[0].linie as usize];
            for m in 2..kn.arme.len() {
                if let Some(q) = w.plan.muendung(n as usize, m) {
                    belag::muendung(&g, b, &w.plan.linien[kn.arme[m].linie as usize], haupt, &q, &kn.arme[m], 8 * n as usize + m);
                }
            }
        }
    }
    schienen::grob(w, b, i, k);
    for &n in &inh.tunnel {
        tunnel::bauen(w, b, &l.netz.tunnel[n as usize]);
    }
    for &(o, n) in &inh.rampen {
        let ort = &l.orte[o as usize];
        rampe(w, b, (ort.x, ort.z), &ort.bestand.rampen[n as usize]);
    }
    // ---- bridges
    for &n in &inh.bruecken {
        bruecken::grob(w, b, &l.netz.bruecken[n as usize], false);
    }
    for &n in &inh.ortsbruecken {
        bruecken::grob(w, b, &w.plan.ortsbruecken[n as usize], true);
    }
}

/// a loading platform: concrete, its edge towards the track painted
fn rampe(w: &Welt, b: &mut Bau, o: (f32, f32), r: &landstrich::typen::Rampe) {
    let m = ((o.0 + r.x) as f64, (o.1 + r.z) as f64);
    let g = boden(w.l, m.0, m.1);
    let (hin, quer) = (Vec3::new(r.hin.0 as f64, 0.0, r.hin.1 as f64), Vec3::new(r.hin.1 as f64, 0.0, -r.hin.0 as f64));
    let (l, h, br) = (0.5 * r.lang as f64, r.hoch as f64, 0.5 * r.breit as f64);
    let an = |s: f64, y: f64| bau::Station { p: Vec3::new(m.0, g + y, m.1) + hin * s, links: quer, s };
    let mut v = alloc::vec![an(-l, h), an(l, h)];
    if r.auf[0] > 0.5 {
        v.insert(0, an(-l - r.auf[0] as f64, 0.02));
    }
    if r.auf[1] > 0.5 {
        v.push(an(l + r.auf[1] as f64, 0.02));
    }
    let i = Wann::Immer;
    for p in v.windows(2) {
        let e = [p[0].an(-br, 0.0), p[0].an(br, 0.0), p[1].an(br, 0.0), p[1].an(-br, 0.0)];
        let n = (e[3] - e[0]).cross(e[1] - e[0]).normalize_or_zero();
        b.viereck(stoffe::BETON, i, e, if n.y < 0.0 { n * -1.0 } else { n }, [[0.0, p[0].s / 6.0], [br / 3.0, p[0].s / 6.0], [br / 3.0, p[1].s / 6.0], [0.0, p[1].s / 6.0]]);
        for z in [-1.0, 1.0] {
            // (its sides down into the ground)
            let e = [p[0].an(z * br, -h - 1.0), p[1].an(z * br, -h - 1.0), p[1].an(z * br, 0.0), p[0].an(z * br, 0.0)];
            b.viereck(stoffe::BETON, i, e, quer * z, [[p[0].s / 6.0, 0.0], [p[1].s / 6.0, 0.0], [p[1].s / 6.0, 0.35], [p[0].s / 6.0, 0.35]]);
            let k = [p[0].an(z * br, 0.012), p[1].an(z * br, 0.012), p[1].an(z * (br - 0.16), 0.012), p[0].an(z * (br - 0.16), 0.012)];
            b.viereck(stoffe::WEISS, i, k, Vec3::Y, [[0.0; 2]; 4]);
        }
    }
    for (da, s, z) in [(r.auf[0] > 0.5, -l, -1.0), (r.auf[1] > 0.5, l, 1.0)] {
        if !da {
            let q = an(s, h);
            b.viereck(stoffe::BETON, i, [q.an(-br, -h - 1.0), q.an(br, -h - 1.0), q.an(br, 0.0), q.an(-br, 0.0)], hin * z, [[0.0, 0.0], [br / 3.0, 0.0], [br / 3.0, 0.35], [0.0, 0.35]]);
            // (timber against what rolls up to it)
            for k in [-0.8, 0.8] {
                bau::quader(b, stoffe::HOLZ, i, q.an(k, -0.25) + hin * (z * 0.16), [quer, Vec3::Y, hin], [0.32, 0.2, 0.16], 2.0);
            }
        }
    }
}

/// what of it is there only near by (feines.rs)
pub fn fein(w: &Welt, b: &mut Bau, z: &Zelle) {
    let (i, k) = z.kachel();
    let inh = w.an(i, k);
    zubehoer::in_zelle(w, z, &mut |li, q| {
        let p = w.plan.linien[li as usize].p[q];
        if !auf_karte(p[0], p[1]) {
            zubehoer::stueck(w, b, li, q);
        }
    });
    for &n in &inh.knoten {
        let o = w.plan.knoten[n as usize].ort;
        if z.hat(o[0], o[1]) && !auf_karte(o[0], o[1]) {
            zubehoer::knoten(w, b, n as usize);
        }
    }
    schienen::fein(w, b, z);
    for &(n, ort) in w.feinbruecken.get(&z.nr).map_or(&[][..], |v| &v[..]) {
        let br = if ort { &w.plan.ortsbruecken[n as usize] } else { &w.l.netz.bruecken[n as usize] };
        bruecken::fein(w, b, br, ort, z);
    }
}

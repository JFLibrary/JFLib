// bild_land/wege -- everything one drives on: streets, roads, tracks, railways, bridges, tunnels
//
//   (where every road and street lies, how wide it is, what a junction looks like: landstrich::wege; bodies and maps ask there too)
//   belag    their surfaces, kerbs, pavements, verges, paint
//   linien   plane vectors
//   bruecken the bridges, each kind its own structure; bau: beams, blocks, swept sections
//   zubehoer what stands beside a road near by, its patches and puddles; zeichen: the signs
//   schienen the railway; uebergang: where a way crosses it; tunnel: portals and tubes
//   stoffe   what they are made of

pub mod bau;
pub mod belag;
pub mod bruecken;
pub mod linien;
pub mod schienen;
pub mod stoffe;
pub mod tunnel;
pub mod uebergang;
pub mod tafeln;
pub mod zeichen;
pub mod zubehoer;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use landstrich::Landstrich;
use physics::math::sqrt;
use physics::Vec3;

use super::feines::{self, Zelle};
use super::{auf_karte, band, boden, Bau, Wann, Welt};
use belag::Leger;
pub use stoffe::stoffe;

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
            l.netz.korb.an(x, z).iter().any(|&n| { let s = &l.netz.stuecke[n as usize]; let r = s.halb + 0.5; !s.bruecke && !s.tunnel && landstrich::lot(x, z, s.a.0, s.a.1, s.b.0, s.b.1)[0] < r * r })
        };
        let lang = landstrich::math::sqrt((e.0 - a.0) * (e.0 - a.0) + (e.1 - a.1) * (e.1 - a.1));
        let n = ((lang / 2.5) as usize + 1).min(400);
        let zu: Vec<bool> = (0..=n).map(|i| auf(i as f32 / n as f32)).collect();
        let mut legen = |punkte: &[(f32, f32)], q: usize, v0: f64| {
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
    let g = Leger { w };
    for &(n, q) in &inh.wege {
        let k = &l.wege.kanten[n as usize];
        let p = linien::welt(k.um, k.punkte[q as usize]);
        if !auf_karte(p[0], p[1]) {
            belag::stueck(&g, b, k, q as usize);
        }
    }
    for &n in &inh.knoten {
        let k = &l.wege.knoten[n as usize];
        let p = linien::welt(k.um, k.p);
        if !auf_karte(p[0], p[1]) {
            belag::knoten(&g, b, n as usize);
        }
    }
    for &n in &inh.zwickel {
        belag::zwickel(&g, b, &l.wege.zwickel[n as usize]);
    }
    schienen::grob(w, b, i, k);
    for &n in &inh.tunnel {
        tunnel::bauen(w, b, n as usize);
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
    zubehoer::in_zelle(w, z, &mut |n, q| {
        let k = &w.l.wege.kanten[n as usize];
        let p = linien::welt(k.um, k.punkte[q]);
        if !auf_karte(p[0], p[1]) {
            zubehoer::stueck(w, b, k, n, q);
            for x in k.bahn.iter().filter(|x| x.s >= k.s[q - 1] && x.s < k.s[q]) {
                uebergang::daneben(w, b, k, x);
            }
        }
    });
    for &n in &inh.knoten {
        let k = &w.l.wege.knoten[n as usize];
        let o = linien::welt(k.um, k.p);
        if z.hat(o[0], o[1]) && !auf_karte(o[0], o[1]) {
            zubehoer::knoten(w, b, n as usize);
        }
    }
    tafeln::fein(w, b, z);
    schienen::fein(w, b, z);
    for &(n, ort) in w.feinbruecken.get(&z.nr).map_or(&[][..], |v| &v[..]) {
        let br = if ort { &w.plan.ortsbruecken[n as usize] } else { &w.l.netz.bruecken[n as usize] };
        bruecken::fein(w, b, br, ort, z);
    }
}

/// (for tests) all of a square's ways as one sees them from near by: meshes about [f64; 2]
pub fn proben(w: &Welt, i: i32, k: i32) -> Vec<([f64; 2], Vec<crate::bild_land::Teil>)> {
    let e = w.ecke(i, k);
    let mut b = Bau { um: [e[0] + 500.0, e[1] + 500.0], teile: Vec::new() };
    bauen(w, &mut b, i, k);
    b.teile.retain(|t| matches!(t.1, Wann::Nah | Wann::Immer));
    let mut out = alloc::vec![(b.um, b.teile)];
    let seite = crate::bild_land::feines::SEITE;
    let n = (1000.0 / seite + 0.5) as i32;
    for c in 0..n * n {
        let z = Zelle::neu((n * i + c % n, n * k + c / n));
        let mut b = Bau { um: [z.ecke[0] + 0.5 * seite, z.ecke[1] + 0.5 * seite], teile: Vec::new() };
        fein(w, &mut b, &z);
        out.push((b.um, b.teile));
    }
    out
}

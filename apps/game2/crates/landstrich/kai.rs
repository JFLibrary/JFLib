//! Quays: where a place has a wall along its water (Zaunart::Kaimauer) the ground behind the wall lies level with the land and does not slope down to
//! the water as the river's own bank does.  Built once all walls are what they are (wege::raeumen); Landstrich::hoehe asks here.

use crate::noise::{smooth, sqrt_fast};
use crate::siedlung::geo::*;
use crate::typen::{Zaunart, P};
use crate::{lot, Landstrich, Verzeichnis};
use alloc::vec::Vec;

/// so far behind the wall the ground is raised, from .. to it comes down to what it was
const TIEF: [f32; 2] = [10.0, 17.0];
/// over the last metres of a wall the ground comes down to the bank beside it
const ENDE: f32 = 3.5;
/// a quay is a broad block of stone about its line: so far to the land, so far out over the water (picture: bild_land/haeuser/zaun.rs, body:
/// game2_core land_boden.rs).  The ground steps down under it: its mesh has a point every 2 m, no slope of it may come out before the stone.
/// The water lies on the side of -innen(b - a) of each of its lines (siedlung/uferzone.rs)
pub const BLOCK: [f32; 2] = [0.45, 2.4];
const HALB: f32 = BLOCK[0];

#[derive(Clone, Copy, Debug)]
struct Stueck {
    a: P,
    b: P,
    /// the quay's height at both ends
    y: [f32; 2],
    /// how far along the wall it begins, how long the wall is
    s: f32,
    ganz: f32,
    /// 1: the land lies on the side of innen(b - a)
    land: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Kais {
    stuecke: Vec<Stueck>,
    korb: Verzeichnis,
}

crate::ablage::ablegbar!(Stueck { a, b, y, s, ganz, land });
crate::ablage::ablegbar!(Kais { stuecke, korb });

impl Kais {
    pub fn neu(l: &Landstrich) -> Kais {
        let mut stuecke = Vec::new();
        for o in &l.orte {
            for z in o.bestand.zaeune.iter().filter(|z| z.art == Zaunart::Kaimauer && z.punkte.len() > 1) {
                let p = gleichmaessig(&z.punkte.iter().map(|p| (o.x + p.0, o.z + p.1)).collect::<Vec<P>>(), 7.0);
                let ganz = bogenmass(&p);
                if ganz < 6.0 {
                    continue;
                }
                // ---- on which side the water lies
                let zum = |q: P| l.wasser.fluss(q.0, q.1).map_or(60.0, |f| f[0]).min(l.wasser.see(q.0, q.1).map_or(60.0, |f| f.0));
                let (m, d) = an_stelle(&p, 0.5 * ganz);
                let land = if zum(hin(m, innen(d), 3.0)) > zum(hin(m, innen(d), -3.0)) { 1.0f32 } else { -1.0 };
                // ---- how high the land is behind it, no higher than a wall is built, even along it
                let mut y: Vec<f32> = p.iter().enumerate().map(|(i, q)| {
                    let d = einheit(minus(p[(i + 1).min(p.len() - 1)], p[i.max(1) - 1]));
                    let auf = |t: f32| { let e = hin(*q, innen(d), land * t); l.hoehe(e.0, e.1) };
                    let w = hin(*q, innen(d), -land * 4.0);
                    let spiegel = l.wasser.spiegel(w.0, w.1).unwrap_or(auf(0.5) - 0.8);
                    auf(12.0).min(auf(16.0)).clamp(spiegel + 0.7, spiegel + 2.6)
                }).collect();
                for _ in 0..12 {
                    let alt = y.clone();
                    for i in 1..y.len() - 1 {
                        y[i] = 0.25 * alt[i - 1] + 0.5 * alt[i] + 0.25 * alt[i + 1];
                    }
                }
                let mut s = 0.0;
                for i in 1..p.len() {
                    stuecke.push(Stueck { a: p[i - 1], b: p[i], y: [y[i - 1], y[i]], s, ganz, land });
                    s += abstand(p[i - 1], p[i]);
                }
            }
        }
        let r = TIEF[1] + 1.0;
        let kaesten: Vec<[f32; 4]> = stuecke.iter().map(|t| [t.a.0.min(t.b.0) - r, t.a.1.min(t.b.1) - r, t.a.0.max(t.b.0) + r, t.a.1.max(t.b.1) + r]).collect();
        Kais { stuecke, korb: Verzeichnis::mit(125.0, &kaesten) }
    }

    /// is there a quay's stone within `r` m of a place (no reeds, no pebbles come out of it)
    pub fn stein(&self, x: f32, z: f32, r: f32) -> bool {
        self.korb.an(x, z).iter().any(|&n| {
            let t = &self.stuecke[n as usize];
            let q = lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
            let see = kreuz(minus(t.b, t.a), minus((x, z), t.a)) * t.land < 0.0;
            let bis = r + if see { BLOCK[1] } else { BLOCK[0] };
            q[0] < bis * bis
        })
    }

    /// the ground `h` at a place with the quay behind a wall near by
    #[inline]
    pub fn hoehe(&self, x: f32, z: f32, h: f32) -> f32 {
        let nahe = self.korb.an(x, z);
        if nahe.is_empty() {
            return h;
        }
        // (the nearest piece says on which side of the wall it is)
        let mut best = (TIEF[1] * TIEF[1], None);
        for &n in nahe {
            let t = &self.stuecke[n as usize];
            let q = lot(x, z, t.a.0, t.a.1, t.b.0, t.b.1);
            if q[0] < best.0 {
                best = (q[0], Some((t, q[1])));
            }
        }
        let (d2, Some((t, wo))) = best else { return h };
        let r = minus(t.b, t.a);
        let seite = kreuz(r, minus((x, z), t.a)) * t.land;
        let d = sqrt_fast(d2);
        let d = if seite > 0.0 { d } else { -d };
        if d < -HALB {
            return h;
        }
        let y = t.y[0] + (t.y[1] - t.y[0]) * wo;
        let s = t.s + wo * laenge(r);
        let f = smooth(TIEF[1], TIEF[0], d) * smooth(0.0, ENDE, s) * smooth(0.0, ENDE, t.ganz - s);
        if y > h { h + (y - h) * f } else { h }
    }
}

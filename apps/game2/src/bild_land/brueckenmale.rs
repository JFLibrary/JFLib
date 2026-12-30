// bild_land/brueckenmale -- what shells left on the bridges that still stand: a broken place in the deck with its iron, crumbs round it, soot far about.
// The map of the ground, whose craters the terrain shows, lies far below them (zerstoerung::Belag::Bruecke says which of the craters are such).
//
// All of a square of 256 m in one mesh, made anew when another one comes; they are few.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::{Belag, Krater};
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene, Transform};

use super::haeuser::farben;
use super::haeuser::form::{kreuz, minus, wuerfel, Bauplatz, Muster, V};
use super::haeuser::stoffe::{BETON, GLATT};
use super::haeuser::zellen::ab;
use super::schlange::Blick;
use super::{netz_hin, Welt};

const SEITE: f64 = 256.0;
/// so far off they are seen, so far they are kept
const WEIT: [f64; 2] = [900.0, 1100.0];
/// one lies so high over the deck (m)
const UEBER: f32 = 0.025;
const ECKEN: usize = 14;

struct Platz {
    zahl: usize,
    teile: Vec<(MeshId, InstanceId)>,
}

#[derive(Default)]
pub struct Male {
    /// up to which crater they were looked through
    bis: (usize, Option<Krater>),
    alle: BTreeMap<(i32, i32), Vec<Krater>>,
    da: BTreeMap<(i32, i32), Platz>,
}

/// one of them
fn eines(l: Land, bp: &mut Bauplatz, k: &Krater) {
    let w = |n: u32| wuerfel(k.nr ^ 0xB4C, n);
    let um = bp.um;
    let mitte = [(k.ort.x - um[0]) as f32, k.ort.y as f32, (k.ort.z - um[1]) as f32];
    // (the deck may slope)
    let punkt = |x: f32, z: f32, auf: f32| -> V {
        let y = l.0.wege.an((um[0] + x as f64) as f32, (um[1] + z as f64) as f32).map(|s| s.y).filter(|y| (y - mitte[1]).abs() < 1.2).unwrap_or(mitte[1]);
        [x, y + auf, z]
    };
    let ring = |r: f32, zacke: f32, auf: f32, salz: u32| -> Vec<V> {
        (0..ECKEN).map(|i| {
            let a = i as f32 * core::f32::consts::TAU / ECKEN as f32;
            let r = r * (1.0 - zacke * w(salz + i as u32));
            punkt(mitte[0] + r * landstrich::math::cos(a), mitte[2] + r * landstrich::math::sin(a), auf)
        }).collect()
    };
    let r = k.r;
    let (russ, rand, loch, grund) = (ring(2.3 * r, 0.55, 0.6 * UEBER, 0), ring(1.15 * r, 0.30, UEBER + 0.05, 20), ring(0.92 * r, 0.34, UEBER + 0.01, 40), punkt(mitte[0], mitte[2], UEBER));
    let dreieck = |bp: &mut Bauplatz, f: farben::Fach, s, p: [V; 3]| {
        let n = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
        let n = if n[1] < 0.0 { n.map(|v| -v) } else { n };
        let m = if s == BETON { Muster::Meter(f) } else { Muster::Farbe(f) };
        bp.wand(s, m, &p, super::haeuser::form::einheit(n), &p.map(|v| [v[0], v[2]]));
    };
    for i in 0..ECKEN {
        let e = (i + 1) % ECKEN;
        // ---- soot in streaks, the lifted rim, the broken bed
        if w(60 + i as u32) < 0.86 {
            dreieck(bp, farben::RUSS, GLATT, [grund, russ[i], russ[e]]);
        }
        for p in [[loch[i], rand[i], rand[e]], [loch[i], rand[e], loch[e]]] {
            dreieck(bp, farben::BETON, BETON, p);
        }
        dreieck(bp, farben::BETON_DUNKEL, GLATT, [grund, loch[i], loch[e]].map(|p| [p[0], p[1] + 0.006, p[2]]));
    }
    // ---- its iron, bent up; crumbs
    let n = (2.0 * r / 0.28) as i32;
    for q in 0..2 {
        for i in 1..n {
            let t = -r + 2.0 * r * i as f32 / n as f32;
            let halb = landstrich::math::sqrt((0.80 * r * r - t * t).max(0.0));
            if halb < 0.2 || w(80 + (q * 40 + i) as u32) < 0.25 {
                continue;
            }
            let p = |s: f32, auf: f32| if q == 0 { punkt(mitte[0] + s, mitte[2] + t, auf) } else { punkt(mitte[0] + t, mitte[2] + s, auf) };
            let auf = 0.05 + 0.16 * w(160 + (q * 40 + i) as u32);
            bp.rohr(GLATT, farben::ROST, p(-halb, UEBER + 0.02), p(halb * (0.2 + 0.8 * w(240 + (q * 40 + i) as u32)), UEBER + auf), [0.011, 0.011], 3);
        }
    }
    for i in 0..(9.0 * r) as u32 {
        let (a, d, g) = (core::f32::consts::TAU * w(400 + i), r * (0.8 + 1.5 * w(500 + i) * w(600 + i)), 0.03 + 0.09 * w(700 + i));
        let o = punkt(mitte[0] + d * landstrich::math::cos(a), mitte[2] + d * landstrich::math::sin(a), 0.0);
        let (u, v) = (landstrich::math::cos(5.0 * a) * g, landstrich::math::sin(5.0 * a) * g);
        let e = [[o[0] + u, o[1], o[2] + v], [o[0] - v, o[1], o[2] + u], [o[0] - u, o[1], o[2] - v], [o[0] + v, o[1], o[2] - u]];
        let spitze = [o[0], o[1] + 1.1 * g, o[2]];
        for k in 0..4 {
            let p = [e[k], e[(k + 1) % 4], spitze];
            let n = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
            let aussen = minus([0, 1, 2].map(|c| (p[0][c] + p[1][c] + p[2][c]) / 3.0), o);
            let n = if n[0] * aussen[0] + n[1] * aussen[1] + n[2] * aussen[2] < 0.0 { n.map(|v| -v) } else { n };
            bp.wand(BETON, Muster::Meter(farben::BETON), &p, super::haeuser::form::einheit(n), &p.map(|v| [v[0] + v[1], v[2]]));
        }
    }
}

/// (checks too) a square's meshes about its middle
pub fn bauen(l: Land, n: (i32, i32), v: &[Krater]) -> Bauplatz {
    let mut bp = Bauplatz::neu([(n.0 as f64 + 0.5) * SEITE, (n.1 as f64 + 0.5) * SEITE]);
    v.iter().for_each(|k| eines(l, &mut bp, k));
    bp
}

impl Male {
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Welt, material: &[Vec<MaterialId>], b: &Blick) -> gpu::Result<()> {
        let e = w.erde();
        let bis = (e.krater.len(), e.krater.last().copied());
        if bis != self.bis {
            // (another game, or only new ones)
            let ab_nr = if e.krater.len() > self.bis.0 && self.bis.0 > 0 && e.krater.get(self.bis.0 - 1) == self.bis.1.as_ref() { self.bis.0 } else { self.alle.clear(); 0 };
            for k in e.krater[ab_nr..].iter().filter(|k| k.belag == Belag::Bruecke) {
                self.alle.entry((ab(k.ort.x / SEITE), ab(k.ort.z / SEITE))).or_default().push(*k);
            }
            self.bis = bis;
        }
        let weg = |n: (i32, i32)| b.weg(n.0 as f64 * SEITE, n.1 as f64 * SEITE, SEITE);
        let fort: Vec<(i32, i32)> = self.da.iter().filter(|(n, _)| weg(**n) > WEIT[1] || !self.alle.contains_key(*n)).map(|q| *q.0).collect();
        for n in fort {
            self.fort(r, s, n)?;
        }
        // (one a picture)
        let Some((n, v)) = self.alle.iter().find(|(n, v)| weg(**n) < WEIT[0] && self.da.get(*n).is_none_or(|p| p.zahl != v.len())) else { return Ok(()) };
        let (n, zahl, bp) = (*n, v.len(), bauen(Land(w.l), *n, v));
        let um = bp.um;
        self.fort(r, s, n)?;
        let mut teile = Vec::new();
        for (stoff, m) in super::haeuser::zellen::fertig(bp) {
            let mesh = netz_hin(r, &m)?;
            teile.push((mesh, s.add(Instance { mesh, material: material[stoff.0 as usize][stoff.1 as usize], transform: Transform::at([um[0], 0.0, um[1]]) })?));
        }
        self.da.insert(n, Platz { zahl, teile });
        Ok(())
    }

    fn fort(&mut self, r: &mut Renderer, s: &mut Scene, n: (i32, i32)) -> gpu::Result<()> {
        for (mesh, id) in self.da.remove(&n).into_iter().flat_map(|p| p.teile) {
            s.remove(id)?;
            r.remove_mesh(mesh)?;
        }
        Ok(())
    }
}

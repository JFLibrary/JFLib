// bild_land/haeuser/fallen -- pieces of buildings on their way down (zerstoerung::Fallstueck): what broke out of a wall, a floor, a roof, tumbling, in the
// colour it had there, its core behind it, crumbs about it.  The game knows where each is at a moment; here is only what it looks like
//
//   Fallen::setzen   once a picture
//
// A few shapes for each kind of sheet of a building, turned and stretched to the piece: nothing is built for a single one.  When it comes down the dust
// (feuer.rs) hides that it goes.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game2_core::zerstoerung::{Fallstueck, HausNr};
use landstrich::aufbau::{self, Aufbau, Bauart, Rolle};
use physics::math::sqrt;
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, MaterialId, MeshId, Renderer, Scene, Transform};

use super::farben::{self, Fach};
use super::form::{wuerfel, Bauplatz, Muster, V};
use super::stoffe::{self, BALKEN, BETON, BRETT};
use super::schutt::scholle;
use super::kaputt::kurz;
use super::{bruch, zellen};
use crate::bild_land::{Stoff, Welt};

/// no farther than this (m)
const FERN: f64 = 700.0;
/// buildings whose sheets are read in one picture, how many are kept
const JE_BILD: usize = 2;
const MERKEN: usize = 24;
/// shapes that stay when nothing falls
const FORMEN: usize = 90;
/// different ones of a kind
const ARTEN: u32 = 3;
/// the piece a shape is built as: so broad and high, so thick (m)
const BREIT: f32 = 1.5;
const DICK: f32 = 0.3;

/// what a shape is made of: its face, its core
type Form = (Stoff, [u8; 2], u8, u8, u32);

/// a building's sheets, when it was last asked for
struct Plan {
    a: Aufbau,
    zuletzt: u64,
}

struct Eines {
    instanzen: Vec<InstanceId>,
    /// how it stood, how large it is against its shape
    stand: Quat,
    gross: [f32; 3],
}

#[derive(Default)]
pub struct Fallen {
    plaene: BTreeMap<HausNr, Plan>,
    formen: BTreeMap<Form, Vec<(MeshId, Stoff)>>,
    da: BTreeMap<u32, Eines>,
    bild: u64,
}

impl Fallen {
    /// `takt`: the moment, parts of a tick too
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Welt, material: &[Vec<MaterialId>], stuecke: &[Fallstueck], takt: f64, auge: Vec3) -> gpu::Result<()> {
        if stuecke.is_empty() && self.da.is_empty() {
            return Ok(());
        }
        self.bild += 1;
        let fort: Vec<u32> = self.da.keys().copied().filter(|n| !stuecke.iter().any(|q| q.nr == *n)).collect();
        for n in fort {
            for id in self.da.remove(&n).map_or(Vec::new(), |e| e.instanzen) {
                s.remove(id)?;
            }
        }
        let mut neu = JE_BILD;
        for q in stuecke {
            let lage = q.lage(takt);
            if !self.da.contains_key(&q.nr) {
                if (lage.pos - auge).length() > FERN {
                    continue;
                }
                if !self.plaene.contains_key(&q.haus) {
                    if neu == 0 {
                        continue;
                    }
                    neu -= 1;
                    let Some(o) = w.l.orte.get(q.haus.0 as usize) else { continue };
                    self.plaene.insert(q.haus, Plan { a: aufbau::aufbau(&o.bestand, q.haus.1 as usize), zuletzt: 0 });
                }
                let e = self.eines(r, s, w, material, q)?;
                self.da.insert(q.nr, e);
            }
            let Some(e) = self.da.get(&q.nr) else { continue };
            let rot = lage.rot.mul(e.stand);
            let t = Transform { pos: lage.pos.to_array(), rot: [rot.x as f32, rot.y as f32, rot.z as f32, rot.w as f32], scale: e.gross };
            for id in &e.instanzen {
                s.set_transform(*id, &t)?;
            }
        }
        // ---- what nobody needs any more
        while self.plaene.len() > MERKEN {
            let Some(alt) = self.plaene.iter().min_by_key(|p| p.1.zuletzt).map(|p| *p.0) else { break };
            self.plaene.remove(&alt);
        }
        if self.da.is_empty() && self.formen.len() > FORMEN {
            for (_, v) in core::mem::take(&mut self.formen) {
                for (mesh, _) in v {
                    r.remove_mesh(mesh)?;
                }
            }
        }
        Ok(())
    }

    fn eines(&mut self, r: &mut Renderer, s: &mut Scene, w: &Welt, material: &[Vec<MaterialId>], q: &Fallstueck) -> gpu::Result<Eines> {
        let leer = Eines { instanzen: Vec::new(), stand: Quat::new(0.0, 0.0, 0.0, 1.0), gross: [1.0; 3] };
        let Some(p) = self.plaene.get_mut(&q.haus) else { return Ok(leer) };
        p.zuletzt = self.bild;
        let Some(t) = p.a.tafeln.get(q.tafel as usize) else { return Ok(leer) };
        let b = &w.l.orte[q.haus.0 as usize].bestand;
        let h = &b.haeuser[q.haus.1 as usize];
        let Some(trakt) = b.teile(h).get(t.trakt as usize) else { return Ok(leer) };
        // ---- how large: the tiles it is of
        let (mut lo, mut hi) = ([8usize; 2], [0usize; 2]);
        for k in (0..64).filter(|k| q.maske >> k & 1 == 1) {
            for (n, v) in [k % 8, k / 8].into_iter().enumerate() {
                (lo[n], hi[n]) = (lo[n].min(v), hi[n].max(v + 1));
            }
        }
        let weite = |l: &[f32], ab: u16, n: usize| {
            let von = (ab as usize + lo[n]).min(l.len() - 1);
            l[(ab as usize + hi[n]).clamp(von, l.len() - 1)] - l[von]
        };
        let (a, c) = (weite(p.a.linien_x(t), q.i, 0).max(0.15), weite(p.a.linien_y(t), q.j, 1).max(0.15));
        // (not all of its rectangle broke out)
        let voll = landstrich::math::sqrt((q.flaeche / (a * c)).clamp(0.25, 1.0));
        let dick = (t.dick[0] + t.dick[1]).clamp(0.05, 0.6);
        let (u, v) = (t.u.map(f64::from), t.v.map(f64::from));
        let n = t.aussen().map(f64::from);
        let stand = drehung([u, v, n].map(|a| Vec3::new(a[0], a[1], a[2])));
        // ---- what it is of
        let (stoff, fach) = match t.rolle {
            Rolle::Dach => (super::dach::dachstoff(trakt), farben::dach(trakt.dachfarbe, h.wurf >> 5)),
            Rolle::Aussen => (stoffe::wandstoff(trakt.fassade), farben::wand(trakt.fassade, trakt.farbe & 15, h.wurf >> 3)),
            Rolle::Kamin => (stoffe::ZIEGEL, farben::KAMIN),
            _ if t.bauart == Bauart::Beton => (BETON, farben::BETON),
            Rolle::Decke => (BRETT, farben::HOLZ_DUNKEL),
            _ => (stoffe::PUTZ, farben::STOFF_HELL),
        };
        let form: Form = (stoff, [fach.0, fach.1], t.rolle as u8, t.bauart as u8, q.nr % ARTEN);
        if !self.formen.contains_key(&form) {
            let mut v = Vec::new();
            for (stoff, m) in bauen(form, t.rolle, t.bauart, trakt.fassade) {
                // (each material by itself: a piece is stretched, and a bundle's normals must keep their length)
                v.push((kurz((stoff, m), 0.0).1.hin(r)?.0, stoff));
            }
            self.formen.insert(form, v);
        }
        let gross = [a * voll / BREIT, c * voll / BREIT, dick / DICK];
        let lage = Transform { scale: gross, ..Transform::at(q.ort.to_array()) };
        let mut instanzen = Vec::new();
        for (mesh, stoff) in &self.formen[&form] {
            instanzen.push(s.add(Instance { mesh: *mesh, material: material[stoff.0 as usize][stoff.1 as usize], transform: lage })?);
        }
        Ok(Eines { instanzen, stand, gross })
    }
}

/// a shape: x along the sheet, y up it, z out of its outer face
fn bauen((stoff, fach, _, _, art): Form, rolle: Rolle, bauart: Bauart, fassade: landstrich::typen::Fassade) -> Vec<(Stoff, crate::bild_weite::Netz)> {
    let fach = Fach(fach[0], fach[1]);
    let mut bp = Bauplatz::sparsam([0.0; 2], zellen::KLEIN[0]);
    let salz = 0x5C_4D11 ^ art.wrapping_mul(0x9E37_79B9) ^ (rolle as u32) << 3;
    let z = |k: u32| wuerfel(salz, k);
    let halb = 0.5 * BREIT;
    // ---- how it broke: in one, in two, in three
    let teile: &[[f32; 4]] = match art {
        0 => &[[0.0, 0.0, 1.0, 1.0]],
        1 => &[[-0.52, 0.06, 0.46, 0.92], [0.50, -0.08, 0.47, 0.84]],
        _ => &[[-0.42, 0.36, 0.56, 0.60], [0.55, 0.30, 0.42, 0.66], [0.02, -0.58, 0.90, 0.38]],
    };
    let holz = rolle == Rolle::Dach || rolle == Rolle::Decke && bauart != Bauart::Beton;
    let kern = {
        let v = bruch::schichten(fassade, bauart);
        v.iter().max_by(|a, b| a.tief.total_cmp(&b.tief)).map_or((stoff, fach), |s| { let (Muster::Meter(f) | Muster::Farbe(f)) = s.muster; (s.stoff, f) })
    };
    for (k, [x, y, a, b]) in teile.iter().enumerate() {
        // (each a little askew against the others)
        let schief = |n: u32| 0.10 * (z(10 * k as u32 + n) - 0.5);
        let u: V = [a * halb, schief(0), schief(1)];
        let v: V = [schief(2), b * halb, schief(3)];
        let (mx, my) = (x * halb, y * halb);
        if holz {
            // (what it carries: boards, tiles; what carries it)
            scholle(&mut bp, [mx, my, 0.10], u, v, [0.0, 0.0, 0.025], (stoff, fach, if rolle == Rolle::Dach { farben::ZIEGEL_STAUB } else { farben::HOLZ }), salz ^ k as u32);
            continue;
        }
        let vorn = 0.03;
        scholle(&mut bp, [mx, my, 0.5 * DICK - vorn], u, v, [0.0, 0.0, vorn], (stoff, fach, farben::PUTZ_STAUB), salz ^ k as u32);
        scholle(&mut bp, [mx * 1.02, my * 1.02, -vorn], u.map(|q| 1.05 * q), v.map(|q| 1.05 * q), [0.0, 0.0, 0.5 * DICK - vorn], (kern.0, kern.1, super::truemmer::bruchfarbe(bauart)), salz ^ k as u32 ^ 0x2C);
    }
    if holz {
        for k in 0..3u32 {
            let x = (k as f32 - 1.0) * 0.62 + 0.16 * (z(60 + k) - 0.5);
            let y = 0.3 * (z(70 + k) - 0.5);
            scholle(&mut bp, [x, y, -0.03], [0.055, 0.0, 0.0], [0.05 * (z(80 + k) - 0.5), (0.75 + 0.35 * z(90 + k)) * halb, 0.0], [0.0, 0.0, 0.08], (BALKEN, farben::HOLZ_DUNKEL, farben::HOLZ), salz ^ 0x40 ^ k);
        }
    }
    // ---- a timbered front: its posts and rails come down with their panels
    if rolle == Rolle::Aussen && fassade == landstrich::typen::Fassade::Fachwerk {
        let vorn = 0.5 * DICK + 0.012;
        let schraeg = if art == 1 { 0.0 } else { 0.62 };
        let mut stab = |o: [f32; 2], hin: [f32; 2], lang: f32, k: u32| {
            let w = 0.10 * (z(110 + k) - 0.5);
            let (c, s) = (hin[0] - w * hin[1], hin[1] + w * hin[0]);
            scholle(&mut bp, [o[0], o[1], vorn - 0.06], [0.075 * s, -0.075 * c, 0.0], [lang * c, lang * s, 0.0], [0.0, 0.0, 0.085], (BALKEN, farben::HOLZ_DUNKEL, farben::HOLZ), salz ^ 0x140 ^ k);
        };
        stab([-0.86 * halb, 0.05], [0.0, 1.0], (0.95 + 0.30 * z(120)) * halb, 0);
        stab([0.80 * halb, -0.08], [0.0, 1.0], (0.85 + 0.35 * z(121)) * halb, 1);
        stab([0.04, 0.62 * halb], [1.0, 0.0], (1.0 + 0.25 * z(122)) * halb, 2);
        if schraeg > 0.0 {
            stab([0.05, -0.15], [schraeg, 0.785], 0.92 * halb, 3);
        }
    }
    // ---- crumbs about it
    for k in 0..9u32 {
        let r = |n: u32| z(200 + 8 * k + n) - 0.5;
        let g = 0.05 + 0.09 * (r(0) + 0.5) * (r(1) + 0.5);
        let o: V = [2.3 * halb * r(2), 2.3 * halb * r(3), 0.9 * r(4)];
        let (c, s) = (landstrich::math::cos(6.0 * r(5)), landstrich::math::sin(6.0 * r(5)));
        let (ks, kf) = if holz && k % 3 == 0 { (stoff, fach) } else if holz { (BALKEN, farben::HOLZ) } else { kern };
        scholle(&mut bp, o, [g * c, g * s, 0.0], [-0.6 * g * s, 0.6 * g * c, 0.3 * g], [0.0, 0.0, 0.45 * g], (ks, kf, super::truemmer::bruchfarbe(bauart)), salz ^ 0x80 ^ k);
    }
    stoffe::aufteilen(zellen::fertig(bp), 0)
}

/// a turn that takes the three axes there
fn drehung([x, y, z]: [Vec3; 3]) -> Quat {
    let t = x.x + y.y + z.z;
    let q = if t > 0.0 {
        let s = 2.0 * sqrt(t + 1.0);
        [(y.z - z.y) / s, (z.x - x.z) / s, (x.y - y.x) / s, 0.25 * s]
    } else if x.x > y.y && x.x > z.z {
        let s = 2.0 * sqrt(1.0 + x.x - y.y - z.z);
        [0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s]
    } else if y.y > z.z {
        let s = 2.0 * sqrt(1.0 + y.y - x.x - z.z);
        [(y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s]
    } else {
        let s = 2.0 * sqrt(1.0 + z.z - x.x - y.y);
        [(z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s]
    };
    Quat::new(q[0], q[1], q[2], q[3]).normalize()
}

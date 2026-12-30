// bild_land/autos/knautsch -- a car's meshes bent by what was done to it (game2_core autos::Delle): worked out on the processor, for the few that were
// touched.  Everything follows from the state and the car's number, so it looks the same however often it is made
//
//   feiner      its faces cut so small that a fold finds an edge
//   Formbar     one car's parts with the folds each of their points will take (they are its own; worked out once)
//   verformen   the parts one by one: doors swing, wheels fold under, the bonnet lifts, panes go; then every point comes down with the field it is over, goes
//               along with what drove over it, gives way to blows, folds; the light on it from its faces anew, hard where it is creased
//
// How a point comes down: the top of its field lies at h where it was at H.  What is low moves little, what is high all the way:
// y' = h (1 - e^(-k y / h)) / k, with the k for which the top comes to h and nothing moves at the ground.

use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{Delle, Mass, Wagenart, NX, NZ};
use landstrich::math::{cos, sin};
use rt::sync::SpinLock;

use super::laden::{dazu, Autonetz, Gruppe, Licht, Teil, LEER};
use super::stoffe::{self, Teilstoff};
use crate::bild_weite::Netz;

type V = [f32; 3];

fn wurzel(v: f32) -> f32 {
    physics::math::sqrt(v as f64) as f32
}
fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn kreuz(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn punkt(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn eins(a: V) -> V {
    let l = wurzel(punkt(a, a)).max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// a number 0 .. 1 of a place in space
fn wurf(x: i32, y: i32, z: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ (z as u32).wrapping_mul(0xCB1A_B31F) ^ s.wrapping_mul(0x9E37_79B9);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    ((h ^ h >> 15) >> 8) as f32 / 16_777_216.0
}

fn ab(v: f32) -> i32 {
    let i = v as i32;
    if (i as f32) > v { i - 1 } else { i }
}

/// noise in space, -1 .. 1, `m` metres from one to the next
fn rausch(p: V, m: f32, s: u32) -> f32 {
    let q = [p[0] / m, p[1] / m, p[2] / m];
    let i = q.map(ab);
    let w = [0, 1, 2].map(|k| { let t = q[k] - i[k] as f32; t * t * (3.0 - 2.0 * t) });
    let n = |a: i32, b: i32, c: i32| wurf(i[0] + a, i[1] + b, i[2] + c, s);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let e = |c: i32| l(l(n(0, 0, c), n(1, 0, c), w[0]), l(n(0, 1, c), n(1, 1, c), w[0]), w[1]);
    2.0 * l(e(0), e(1), w[2]) - 1.0
}

/// its faces cut at the middles of their longer edges until none is longer than `lang`: neighbours cut an edge at the same place
pub fn feiner(t: &Teil, lang: f32) -> Teil {
    let mut n = t.netz.clone();
    if matches!(t.gruppe, Gruppe::Rad(_)) {
        return Teil { gruppe: t.gruppe, stoff: t.stoff, netz: n };
    }
    for _ in 0..4 {
        let mut mitte: alloc::collections::BTreeMap<(u32, u32), u32> = alloc::collections::BTreeMap::new();
        let mut neu: Vec<u32> = Vec::with_capacity(n.3.len() * 2);
        let ix = core::mem::take(&mut n.3);
        let mut geteilt = false;
        for d in ix.chunks_exact(3) {
            let m = [(0, 1), (1, 2), (2, 0)].map(|(a, b)| {
                let (a, b) = (d[a], d[b]);
                let v = minus(n.0[a as usize], n.0[b as usize]);
                (punkt(v, v) > lang * lang).then(|| {
                    *mitte.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let (p, q) = (a as usize, b as usize);
                        let mi = |x: V, y: V| [0, 1, 2].map(|k| 0.5 * (x[k] + y[k]));
                        n.0.push(mi(n.0[p], n.0[q]));
                        n.1.push(eins(mi(n.1[p], n.1[q])));
                        n.2.push([0.5 * (n.2[p][0] + n.2[q][0]), 0.5 * (n.2[p][1] + n.2[q][1])]);
                        n.0.len() as u32 - 1
                    })
                })
            });
            geteilt |= m.iter().any(|x| x.is_some());
            let [a, b, c] = [d[0], d[1], d[2]];
            match m {
                [None, None, None] => neu.extend([a, b, c]),
                [Some(x), None, None] => neu.extend([a, x, c, x, b, c]),
                [None, Some(x), None] => neu.extend([a, b, x, a, x, c]),
                [None, None, Some(x)] => neu.extend([a, b, x, x, b, c]),
                [Some(x), Some(y), None] => neu.extend([x, b, y, a, x, y, a, y, c]),
                [None, Some(x), Some(y)] => neu.extend([y, x, c, a, b, x, a, x, y]),
                [Some(x), None, Some(y)] => neu.extend([a, x, y, x, b, c, x, c, y]),
                [Some(x), Some(y), Some(z)] => neu.extend([a, x, z, x, b, y, z, y, c, x, y, z]),
            }
        }
        n.3 = neu;
        if !geteilt {
            break;
        }
    }
    Teil { gruppe: t.gruppe, stoff: t.stoff, netz: n }
}

/// the fields as the points ask for them
struct Felder {
    /// h, k, how much of its height is gone (0 .. 1), what is gone on average round it
    f: [[[f32; 4]; NX]; NZ],
    weg: [[[f32; 2]; NX]; NZ],
    halb: [f32; 2],
    feld: [f32; 2],
}

impl Felder {
    fn neu(m: &Mass, a: &Autonetz, d: &Delle) -> Felder {
        let ganz = m.ganz();
        let mut f = [[[0.0f32; 4]; NX]; NZ];
        for z in 0..NZ {
            for x in 0..NX {
                // (the state's top against its own line, the picture's against the mesh)
                let hoch = a.dach[z][x].max(0.2);
                let anteil = (d.h[z][x] / ganz[z][x]).clamp(0.02, 1.0);
                let h = if anteil > 0.995 { hoch } else { (d.h[z][x] + 0.015).min(hoch * (anteil + 0.02)).min(hoch) };
                let r = hoch / h;
                let mut k = 0.0f32;
                if r > 1.004 {
                    k = 2.0 * (r - 1.0) / r;
                    for _ in 0..8 {
                        k = 1.0 - e_hoch(-k * r);
                    }
                }
                f[z][x] = [h, k, 1.0 - h / hoch, 0.0];
            }
        }
        for z in 0..NZ {
            for x in 0..NX {
                let (mut s, mut n) = (0.0, 0.0);
                for (a, b) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (i, k) = (x as i32 + a, z as i32 + b);
                    if (0..NX as i32).contains(&i) && (0..NZ as i32).contains(&k) {
                        s += f[k as usize][i as usize][2];
                        n += 1.0;
                    }
                }
                f[z][x][3] = s / n;
            }
        }
        let g = m.feld();
        Felder { f, weg: d.weg, halb: [m.halb[0] as f32, m.halb[2] as f32], feld: [g[0] as f32, g[1] as f32] }
    }

    fn an(&self, x: f32, z: f32) -> ([f32; 4], [f32; 2]) {
        let (u, v) = (((x + self.halb[0]) / self.feld[0] - 0.5).clamp(0.0, (NX - 1) as f32 - 0.001), ((z + self.halb[1]) / self.feld[1] - 0.5).clamp(0.0, (NZ - 1) as f32 - 0.001));
        let (i, k) = (u as usize, v as usize);
        let (a, b) = (u - i as f32, v - k as f32);
        let w = [(1.0 - a) * (1.0 - b), a * (1.0 - b), (1.0 - a) * b, a * b];
        let e = [(k, i), (k, i + 1), (k + 1, i), (k + 1, i + 1)];
        let (mut f, mut s) = ([0.0; 4], [0.0; 2]);
        for (w, (k, i)) in w.into_iter().zip(e) {
            for q in 0..4 {
                f[q] += w * self.f[k][i][q];
            }
            for q in 0..2 {
                s[q] += w * self.weg[k][i][q];
            }
        }
        (f, s)
    }
}

/// e^x for x in -40 .. 0
fn e_hoch(x: f32) -> f32 {
    let y = (1.0 + x.max(-40.0) / 256.0).max(0.0);
    let mut r = y;
    for _ in 0..8 {
        r *= r;
    }
    r
}

/// so many points are worked out in one go
const STUECK: usize = 1500;

/// f(0 .. n) beside each other -> their results in order
fn viele<T: Send>(n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    let v: Vec<SpinLock<Option<T>>> = (0..n).map(|_| SpinLock::new(None)).collect();
    if n > 1 {
        let _ = plat::parallel_for(n, &|i, _| {
            let t = f(i);
            *v[i].lock() = Some(t);
        });
    }
    v.iter().enumerate().map(|(i, t)| { let t = t.lock().take(); t.unwrap_or_else(|| f(i)) }).collect()
}

/// the parts of a stage and what noise each of their points has: broad, sharp, to the side, along, that of blows
pub struct Formbar {
    teile: Arc<Vec<Teil>>,
    rausch: Vec<Vec<[f32; 5]>>,
    /// pieces of that still to be worked out: whose, from where, the last first
    offen: Vec<(usize, usize)>,
    nr: u32,
    nah: bool,
}

impl Formbar {
    /// `teile`: a stage's parts (near by the finer ones), `nr`: the car's own number.  The noise is still to come (`weiter`)
    pub fn anfangen(teile: Arc<Vec<Teil>>, nr: u32, nah: bool) -> Formbar {
        let offen = teile.iter().enumerate().flat_map(|(t, q)| (0..q.netz.0.len()).step_by(STUECK).map(move |a| (t, a))).rev().collect();
        Formbar { rausch: teile.iter().map(|t| Vec::with_capacity(t.netz.0.len())).collect(), teile, offen, nr, nah }
    }

    /// are these its parts
    pub fn passt(&self, teile: &Arc<Vec<Teil>>) -> bool {
        Arc::ptr_eq(&self.teile, teile)
    }

    /// so many pieces more, beside each other
    pub fn weiter(&mut self, stuecke: usize) {
        if self.offen.is_empty() {
            return;
        }
        let jetzt = self.offen.split_off(self.offen.len().saturating_sub(stuecke));
        let (teile, nr) = (&self.teile, self.nr);
        let r = viele(jetzt.len(), &|i| {
            let (t, a) = jetzt[jetzt.len() - 1 - i];
            let p = &teile[t].netz.0;
            p[a..(a + STUECK).min(p.len())].iter().map(|&q| {
                let grat = rausch(q, 0.19, nr ^ 0x55);
                [rausch(q, 0.46, nr), 1.0 - 2.0 * grat.abs(), rausch(q, 0.27, nr ^ 0xA3), rausch(q, 0.31, nr ^ 0x1F), rausch(q, 0.21, nr ^ 9)]
            }).collect::<Vec<_>>()
        });
        for ((t, _), v) in jetzt.into_iter().rev().zip(r) {
            self.rausch[t].extend(v);
        }
    }
}

/// a car bent by what was done to it; `verbrannt`: it burnt out; `leer`: its parts are already those of a burnt one (no tyres, no glass)
pub fn verformen(a: &Autonetz, art: Wagenart, form: &Formbar, d: &Delle, verbrannt: bool, leer: bool) -> Vec<(Teilstoff, Netz)> {
    let (nr, nah) = (form.nr, form.nah);
    let m = art.mass();
    let (fertig, mitte) = einzeln(a, art, form, d, verbrannt, leer, false);
    // ---- one mesh per material, each with its room from the start
    let mut out: Vec<(Teilstoff, Netz)> = Vec::new();
    let mut platz: Vec<(Teilstoff, usize, usize)> = Vec::new();
    for (stoff, n) in fertig.iter().flatten() {
        match platz.iter_mut().find(|q| q.0 == *stoff) {
            Some(q) => (q.1, q.2) = (q.1 + n.0.len(), q.2 + n.3.len()),
            None => platz.push((*stoff, n.0.len(), n.3.len())),
        }
    }
    let mut hin = |s: Teilstoff, n: &Netz| {
        let i = out.iter().position(|o| o.0 == s).unwrap_or_else(|| {
            let (p, x) = platz.iter().find(|q| q.0 == s).map_or((n.0.len(), n.3.len()), |q| (q.1 + 4096, q.2 + 6144));
            out.push((s, (Vec::with_capacity(p), Vec::with_capacity(p), Vec::with_capacity(p), Vec::with_capacity(x))));
            out.len() - 1
        });
        dazu(&mut out[i].1, &n.0, &n.1, &n.2, &n.3);
    };
    for (stoff, n) in fertig.iter().flatten() {
        hin(*stoff, n);
    }
    if nah {
        hin(Teilstoff::Teile, &liegendes(m, d, nr, mitte));
    }
    out.retain(|t| !t.1.3.is_empty());
    out.sort_by_key(|t| t.0);
    if verbrannt {
        // (soot and rust lie over everything: the parts take the picture by their place too)
        for (_, n) in out.iter_mut() {
            for (u, p) in n.2.iter_mut().zip(&n.0) {
                *u = [0.63 * p[2] + 0.41 * p[0], 0.71 * p[1] - 0.37 * p[0]];
            }
        }
    }
    out
}

/// ... part by part, none for a pane that is gone; how much of it is flat.  `rollt`: somebody drives it, its wheels turn (fahren.rs)
pub fn einzeln(a: &Autonetz, art: Wagenart, form: &Formbar, d: &Delle, verbrannt: bool, leer: bool, rollt: bool) -> (Vec<Option<(Teilstoff, Netz)>>, f32) {
    let (nr, nah) = (form.nr, form.nah);
    let m = art.mass();
    let f = Felder::neu(m, a, d);
    // ---- how far a door stands open: the roof over it is down, or it was hit
    let halb = [m.halb[0] as f32, m.halb[1] as f32, m.halb[2] as f32];
    let mut auf = [0.0f32; 4];
    for (n, w) in auf.iter_mut().enumerate() {
        let (seite, z) = (if n % 2 == 0 { 1.0f32 } else { -1.0 }, if n < 2 { 0.16 * halb[2] } else { -0.26 * halb[2] });
        let (dach, rand) = (f.an(seite * 0.35 * halb[0], z).0[2], f.an(seite * 0.95 * halb[0], z).0[2]);
        let zufall = wurf(n as i32, 5, 1, nr);
        // (what lies under a track does not swing)
        let frei = (1.0 - 1.6 * rand).clamp(0.0, 1.0);
        *w = ((dach - 0.16) / 0.30).clamp(0.0, 1.0) * frei * if zufall < 0.72 { 0.20 + 0.95 * zufall } else { 0.0 };
    }
    let vorn = d.stoss[..d.stoesse as usize].iter().filter(|s| s.hin[2] < -0.5 && s.ort[2] > 0.7 * halb[2]).fold(0.0f32, |a, s| a.max(s.tief));
    let haube = (vorn * 0.75 + 0.5 * f.an(0.0, 0.86 * halb[2]).0[2] - 0.35 * f.an(0.0, 0.55 * halb[2]).0[2]).clamp(0.0, 0.34);
    let mitte = f.f.iter().flatten().map(|v| v[2]).sum::<f32>() / (NX * NZ) as f32;
    let gesamt = (d.stoss[..d.stoesse as usize].iter().fold(0.0f32, |a, s| a + s.tief) * 0.4 + 2.5 * mitte).min(1.0);
    let fertig = viele(form.teile.len(), &|teil| {
        let t = &form.teile[teil];
        if let Some(n) = t.gruppe.scheibe() {
            if t.stoff == Teilstoff::Glas && d.glas & 1 << n != 0 && (n != 0 || verbrannt) {
                return None;
            }
        }
        let mut p = t.netz.0.clone();
        // ---- what moves by itself first
        match t.gruppe {
            Gruppe::Tuer(n) | Gruppe::Scheibe(n) if n < 8 && (matches!(t.gruppe, Gruppe::Tuer(_)) || n > 3) && auf[n as usize & 3] > 0.01 => {
                // (its pane goes with it: round the door's own edge)
                let (n, tuer) = (n & 3, Gruppe::Tuer(n & 3));
                let (z, x) = form.teile.iter().filter(|q| q.gruppe == tuer).flat_map(|q| &q.netz.0).fold((f32::MIN, 0.0f32), |a, q| (a.0.max(q[2]), a.1.max(q[0].abs())));
                let s = if n % 2 == 0 { 1.0f32 } else { -1.0 };
                let (si, co) = (sin(auf[n as usize]), cos(auf[n as usize]));
                for q in &mut p {
                    let (u, v) = (q[0] - s * x, q[2] - z);
                    (q[0], q[2]) = (s * x + u * co - s * v * si, z + s * u * si + v * co);
                }
            }
            Gruppe::Haube if haube > 0.02 => {
                let (z, y) = p.iter().fold((f32::MAX, 0.0f32), |a, q| if q[2] < a.0 { (q[2], q[1]) } else { a });
                let (si, co) = (sin(haube), cos(haube));
                for q in &mut p {
                    let (u, v) = (q[1] - y, q[2] - z);
                    (q[1], q[2]) = (y + u * co + v * si, z + v * co - u * si);
                }
            }
            Gruppe::Rad(n) => {
                rad(&mut p, &f, m, n, d.reifen & 1 << n != 0 && !leer, nr, rollt);
                let mut n = (p, t.netz.1.clone(), t.netz.2.clone(), t.netz.3.clone());
                licht(&mut n, &t.netz.0, false);
                return Some((t.stoff, n));
            }
            _ => {}
        }
        // ---- every point comes down, goes along, folds
        let falten = if nah { 1.0 } else { 0.6 };
        let innen = matches!(t.gruppe, Gruppe::Innen | Gruppe::Lenkrad | Gruppe::Zeiger(_) | Gruppe::Licht(Licht::Tacho));
        // (a door's lining goes with its door until that is nearly flat)
        let futter = matches!(t.gruppe, Gruppe::Tuer(_)) && matches!(t.stoff, Teilstoff::Rau | Teilstoff::Polster);
        let tief = |gibt: f32| 1.0 - 0.62 * ((gibt - 0.34) / 0.34).clamp(0.0, 1.0);
        let stoesse = &d.stoss[..d.stoesse as usize];
        let weich = if verbrannt { 0.10 } else { 0.0 } + 0.10 * gesamt * falten;
        for (q, r) in p.iter_mut().zip(&form.rausch[teil]) {
            let ([h, k, gibt, rund], weg) = f.an(q[0], q[2]);
            let vorher = *q;
            if k > 1e-3 {
                q[1] = h * (1.0 - e_hoch(-k * q[1] / h)) / k;
            }
            let runter = vorher[1] - q[1];
            let hoch = (vorher[1] / halb[1]).clamp(0.0, 1.2);
            q[0] += weg[0] * hoch;
            q[2] += weg[1] * hoch;
            // (beside what is flat the metal is pulled up into a ridge)
            q[1] += ((rund - gibt).max(0.0) * 0.16 * hoch).min(0.10);
            // (what is squeezed bulges out)
            let seite = (vorher[0] / halb[0]).clamp(-1.1, 1.1);
            q[0] += seite * (0.16 * gibt * (1.0 - 0.6 * hoch)).min(0.14);
            for s in stoesse {
                let v = [vorher[0] - s.ort[0], (vorher[1] - s.ort[1]) * 0.8, vorher[2] - s.ort[2]];
                let g = 0.42 + 1.5 * s.tief;
                let e = punkt(v, v) / (g * g);
                if e < 1.0 {
                    let w = s.tief * (1.0 - e) * (1.0 - e);
                    (q[0], q[2]) = (q[0] + s.hin[0] * w, q[2] + s.hin[2] * w);
                    q[1] += 0.30 * w * r[4];
                    q[2] += 0.25 * w * r[1];
                }
            }
            // ---- folds: broad ones, sharp ones between them
            let stark = (runter * 0.9 + gibt * 0.12).min(0.42) + weich * hoch;
            if stark > 0.012 {
                let w = stark * 0.17 * falten;
                q[1] += w * (0.8 * r[0] + 0.75 * r[1]) * (0.35 + 0.65 * hoch);
                q[0] += w * 0.8 * r[2];
                q[2] += w * 0.8 * r[3];
            }
            if verbrannt {
                // (the roof sags where nothing holds it)
                q[1] -= 0.09 * hoch * hoch * (1.0 - seite * seite).max(0.0);
            }
            if innen {
                // (what is inside stays under the skin that came down on it)
                q[1] -= (0.03 + 0.30 * runter + 0.4 * stark).min(0.16) * hoch.min(1.0);
                // (nearly flat: its folds are deeper than the room below them, floor and lining would come through)
                q[1] *= tief(gibt);
                // (its walls stay behind the doors and the flanks: the nearer to them the farther in)
                let nach = (0.02 + 0.45 * stark).min(0.11);
                let v = vorher[2] / halb[2];
                q[0] -= seite.signum() * nach * ((seite.abs() - 0.70) * 5.0).clamp(0.0, 1.0);
                q[2] -= v.signum() * nach * ((v.abs() - 0.72) * 5.0).clamp(0.0, 1.0);
            }
            if futter {
                q[1] *= tief(gibt);
            }
            q[1] = q[1].max(if innen { 0.012 } else { 0.022 } + 0.03 * vorher[1].min(0.6));
        }
        let mut n = (p, t.netz.1.clone(), t.netz.2.clone(), t.netz.3.clone());
        licht(&mut n, &t.netz.0, !matches!(t.stoff, Teilstoff::Glas | Teilstoff::Klar));
        let sprung = matches!(t.gruppe, Gruppe::Scheibe(0)) && t.stoff == Teilstoff::Glas && d.glas & 1 != 0;
        if sprung {
            n.2 = super::stoffe::sprung_uv(&t.netz.0);
        }
        Some((if sprung { Teilstoff::Sprung } else { t.stoff }, n))
    });
    (fertig, mitte)
}

/// a wheel: flat on its rim, folded under where the car is flat
fn rad(p: &mut [V], f: &Felder, m: &Mass, n: u8, platt: bool, nr: u32, rollt: bool) {
    let s = if n % 2 == 0 { 1.0f32 } else { -1.0 };
    let r = m.rad as f32;
    let z = m.achsen[if n < 2 { 1 } else { 0 }] as f32;
    let x = p.iter().map(|q| q[0]).sum::<f32>() / p.len().max(1) as f32;
    let ([h, _, gibt, _], weg) = f.an(s * 0.82 * f.halb[0], z);
    if platt && rollt {
        // (no air, and it turns: all of the tyre lies on its rim)
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q[1]), a.1.max(q[1])));
        let (lz, hz) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q[2]), a.1.max(q[2])));
        let (my, mz, r) = (0.5 * (lo + hi), 0.5 * (lz + hz), 0.5 * (hi - lo));
        for q in p.iter_mut() {
            let (u, v) = (q[1] - my, q[2] - mz);
            let e = physics::math::sqrt((u * u + v * v) as f64) as f32;
            if e > 0.66 * r {
                let k = (0.66 * r + 0.42 * (e - 0.66 * r)) / e;
                (q[1], q[2]) = (my + u * k, mz + v * k);
                q[0] += (q[0] - x) * 0.25 * ((e / r - 0.66) / 0.34).clamp(0.0, 1.0);
            }
        }
    } else if platt {
        // (no air: the tyre stands on its rim, broader below)
        for q in p.iter_mut() {
            let u = (q[1] / (0.55 * r)).min(1.0);
            let ab = 0.16 * r;
            q[1] = (q[1] - ab).max(0.012 * (1.0 + u));
            q[0] += (q[0] - x) * 0.35 * (1.0 - u).max(0.0);
        }
    }
    let hoch = 2.0 * r;
    if h < 0.96 * hoch && gibt > 0.05 {
        // ---- it lies down, its upper edge outwards or inwards
        let hinaus = if wurf(n as i32, 9, 2, nr) < 0.7 { 1.0f32 } else { -1.0 };
        let c = ((h - 0.10) / hoch).clamp(0.10, 1.0);
        // (the angle whose cosine that is: near enough)
        let mut w = 0.0f32;
        for k in 0..6 {
            let d = 0.8 / (1 << k) as f32;
            if cos(w + d) > c {
                w += d;
            }
        }
        let (si, co) = (sin(w), cos(w));
        let dreh = 0.35 * (wurf(n as i32, 9, 3, nr) - 0.5) * w;
        for q in p.iter_mut() {
            let (u, v) = (q[0] - x, q[1]);
            let t = s * hinaus;
            q[0] = x + u * co + t * v * si + 0.4 * weg[0];
            q[1] = (v * co - t * u * si).max(0.012);
            q[2] += dreh * (q[0] - x) + 0.4 * weg[1];
        }
    }
}

/// the light on a bent mesh: where it did not move as it was, else from its faces, hard at a crease (those faces get corners of their own)
fn licht(n: &mut Netz, vorher: &[V], hart: bool) {
    let mut s = alloc::vec![[0.0f32; 3]; n.0.len()];
    let mut flach: Vec<V> = Vec::with_capacity(n.3.len() / 3);
    // (which way its faces look: a mesh whose faces are turned the other way keeps that)
    for d in n.3.chunks_exact(3) {
        let [a, b, c] = [d[0], d[1], d[2]].map(|i| n.0[i as usize]);
        let k = kreuz(minus(b, a), minus(c, a));
        flach.push(k);
        for &i in d {
            for q in 0..3 {
                s[i as usize][q] += k[q];
            }
        }
    }
    let bewegt = |i: usize| { let d = minus(n.0[i], vorher[i]); punkt(d, d) > 9e-6 };
    let ruhig: Vec<bool> = (0..n.0.len()).map(|i| !bewegt(i)).collect();
    for i in 0..n.0.len() {
        if !ruhig[i] && punkt(s[i], s[i]) > 1e-16 {
            n.1[i] = eins(s[i]);
        }
    }
    if !hart {
        return;
    }
    for (t, k) in flach.iter().enumerate() {
        let e = [n.3[3 * t], n.3[3 * t + 1], n.3[3 * t + 2]].map(|i| i as usize);
        if punkt(*k, *k) < 1e-16 || e.iter().all(|&i| ruhig[i]) {
            continue;
        }
        let k = eins(*k);
        for (q, i) in e.into_iter().enumerate() {
            if punkt(k, n.1[i]) < 0.90 {
                let w = n.1[i];
                n.0.push(n.0[i]);
                n.1.push(eins([k[0] * 0.8 + w[0] * 0.2, k[1] * 0.8 + w[1] * 0.2, k[2] * 0.8 + w[2] * 0.2]));
                n.2.push(n.2[i]);
                n.3[3 * t + q] = n.0.len() as u32 - 1;
            }
        }
    }
}

/// what lies about it: crumbs of its panes, pieces of plastic, a strip of metal
fn liegendes(m: &Mass, d: &Delle, nr: u32, platt: f32) -> Netz {
    let mut n = LEER;
    let halb = [m.halb[0] as f32, m.halb[2] as f32];
    let z = |i: i32, k: i32| wurf(i, k, 77, nr);
    let mut stueck = |o: V, g: [f32; 3], w: f32, feld: usize| {
        // (a box askew on the ground, its underside left out)
        let (si, co) = (sin(w), cos(w));
        let e = |a: f32, b: f32, c: f32| [o[0] + g[0] * a * co + g[2] * c * si, o[1] + g[1] * b, o[2] - g[0] * a * si + g[2] * c * co];
        let q = [e(-1.0, 0.0, -1.0), e(1.0, 0.0, -1.0), e(1.0, 0.0, 1.0), e(-1.0, 0.0, 1.0), e(-0.8, 1.0, -0.7), e(0.75, 0.8, -0.8), e(0.8, 1.1, 0.75), e(-0.7, 0.9, 0.8)];
        for f in [[4, 7, 6, 5], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]] {
            let v = f.map(|i: usize| q[i]);
            let nn = eins(kreuz(minus(v[1], v[0]), minus(v[2], v[0])));
            dazu(&mut n, &v, &[nn; 4], &[stoffe::feld(feld); 4], &[0, 1, 2, 0, 2, 3]);
        }
    };
    let kruemel = stoffe::nr("kruemel");
    for (b, (von, bis)) in [([-0.7f32, 0.45f32], [0.7f32, 0.75f32]), ([-0.6, -1.05], [0.6, -0.8]), ([0.9, -0.55], [1.35, 0.4]), ([-1.35, -0.55], [-0.9, 0.4])].into_iter().enumerate() {
        if d.glas & 1 << b == 0 {
            continue;
        }
        for i in 0..46 {
            let (u, v) = (z(i, 3 * b as i32), z(i, 3 * b as i32 + 1));
            // (thick under the pane, thinner farther off)
            let streut = (z(i, 40 + b as i32) - 0.5) * 0.5;
            let o = [(von[0] + (bis[0] - von[0]) * u + if b > 1 { streut } else { 0.0 }) * halb[0], 0.006, (von[1] + (bis[1] - von[1]) * v + if b < 2 { streut } else { 0.2 * streut }) * halb[1]];
            let g = 0.006 + 0.009 * z(i, 60 + b as i32);
            stueck(o, [g, g * 1.3, g], 6.0 * u, kruemel);
        }
    }
    let was = ["ziv_schwarz", "ziv_schwarz", "ziv_schwarzglanz", "ziv_rot", "ziv_innen", "ziv_schwarz", "ziv_stahl", "ziv_orange", "ziv_innen", "ziv_schwarz", "ziv_dunkel"];
    // (a plate, thin)
    if platt > 0.12 {
        stueck([0.4 * halb[0] * (z(1, 88) - 0.5), 0.004, halb[1] * if z(2, 88) < 0.5 { 1.16 } else { -1.18 }], [0.26, 0.004, 0.055], 0.9 * (z(3, 88) - 0.5), stoffe::nr("ziv_schild"));
    }
    let zahl = ((platt * 26.0) as i32 + 2 * d.stoesse as i32).min(16);
    for i in 0..zahl {
        let w = 6.283 * z(i, 90);
        let r = 1.02 + 0.45 * z(i, 91);
        let o = [halb[0] * r * 1.1 * sin(w), 0.006, halb[1] * r * cos(w)];
        let g = 0.03 + 0.09 * z(i, 92);
        stueck(o, [g, 0.005 + 0.016 * z(i, 93) * z(i, 97), 0.25 * g + 0.06 * z(i, 94)], 6.0 * z(i, 95), stoffe::nr(was[(z(i, 96) * was.len() as f32) as usize % was.len()]));
    }
    n
}

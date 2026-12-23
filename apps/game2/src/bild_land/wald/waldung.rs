// bild_land/wald/waldung -- the single trees about the eye and the roof of crowns beyond them
//
//   Kachel     a square of 100 m with its trees: near by whole models (each falls back to its picture by its own size), then the pictures of all of
//              them, then of the tall ones alone
//   Dach       a square of 500 m of the roof: up where the trees are not there, sunk into their crowns where they are, unseen near the eye (it goes on
//              throwing the far shadows: under the crowns it is dark)
//   Fallen     what lies: it turns about its foot, then stays down
//
// What changes in a picture is counted: a square's trees come and go some hundred at a time, the nearest first.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::land_boden::Landfall;
use physics::math::{clamp, sqrt};
use physics::{Quat, Vec3};
use render3d::{Instance, InstanceId, Material, MaterialId, MeshId, MeshViews, Renderer, Sampling, Scene, TextureData, TextureRef, Transform};
use rt::sync::SpinLock;

use super::super::baeume::{Baeume, Fertig, Tafel, Vorrat, Wahl};
use super::super::{boden, netz_hin, Welt, X0, X1, Z0, Z1};
use super::dach::{self, Dachbau};
use super::strom::{Nr, Strom};

const SEITE: f64 = 100.0;
/// how far whole models, all the pictures, the tall ones' reach (m, from the eye to the square); beyond half as much again as the last they go
const NAH: f64 = 175.0;
const ALLE: f64 = 520.0;
const WEIT: f64 = 1450.0;
const FORT: f64 = 1750.0;
/// so tall a tree is seen from beyond ALLE (m)
const HOCH: f32 = 5.0;
/// instances put in and taken out in a picture
const JE_BILD: usize = 1400;
const DACH_WEIT: f64 = 9500.0;
const DACH_FORT: f64 = 10_900.0;
/// nearer than this the roof itself is not drawn
const DACH_NAH: f64 = 420.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stufe {
    Keine,
    Hohe,
    Alle,
    Nah,
}

struct Stelle {
    wahl: Wahl,
    ort: [f64; 3],
    /// its turn, a little out of the vertical
    rot: [f32; 4],
    hoch: f32,
}

#[derive(Default)]
struct Kachel {
    stellen: Vec<Stelle>,
    /// the ground's height in its middle
    y: f64,
    stufe: Option<Stufe>,
    ids: Vec<InstanceId>,
    /// (near) where each tree's instances begin
    ab: Vec<u32>,
}

struct Dach {
    teile: Vec<(MeshId, InstanceId)>,
    um: [f64; 2],
    /// how far it sinks, whether it is down, whether it is seen
    sinkt: f64,
    unten: bool,
    sichtbar: bool,
}

pub struct Waldung {
    pub baeume: Arc<Baeume>,
    dachstoffe: Vec<[MaterialId; dach::TOENE.len()]>,
    strom: Strom<Kachel>,
    kacheln: BTreeMap<Nr, Kachel>,
    dachstrom: Strom<Dachbau>,
    daecher: BTreeMap<Nr, Option<Dach>>,
    /// what lies, by its place (tenths of a metre); those that still fall
    liegt: BTreeMap<Nr, Landfall>,
    zahl_gefallen: usize,
    /// (for the measurements) the most a picture took (µs)
    pub laengste: u64,
}

fn stelle(x: f32, z: f32) -> Nr {
    (landstrich::noise::floor_i(x * 10.0 + 0.5), landstrich::noise::floor_i(z * 10.0 + 0.5))
}

/// how far over a tree has gone after `t` seconds (rad)
fn kippt(t: f64) -> f64 {
    let u = clamp(t / 1.5, 0.0, 1.0);
    let w = if t < 1.5 { 86.0 * u * u * u } else { 86.0 - 5.0 * physics::math::sin(clamp((t - 1.5) / 0.45, 0.0, 1.0) * core::f64::consts::PI) };
    w.to_radians()
}

fn rechnen(w: &Welt, tafel: &Tafel, (i, k): Nr) -> Kachel {
    let l = w.l;
    let (x, z) = (X0 + i as f64 * SEITE, Z0 + k as f64 * SEITE);
    let mut out = Kachel { y: boden(l, x + 0.5 * SEITE, z + 0.5 * SEITE), ..Kachel::default() };
    let mut roh = Vec::new();
    landstrich::baeume::im_kasten(l, [x as f32, z as f32, (x + SEITE) as f32, (z + SEITE) as f32], &mut |b| roh.push(b));
    for b in roh {
        let gier = (b.wurf & 0xFFF) as f32 / 4096.0 * core::f32::consts::TAU;
        let neigt = [((b.wurf >> 12 & 0xFF) as f32 / 255.0 - 0.5) * 0.050, ((b.wurf >> 20 & 0xFF) as f32 / 255.0 - 0.5) * 0.050];
        let (s, c) = (landstrich::math::sin(0.5 * gier), landstrich::math::cos(0.5 * gier));
        // (turned about its axis, then leaned a little)
        let rot = [neigt[0] * c + neigt[1] * s, s, neigt[1] * c - neigt[0] * s, c];
        let n = landstrich::math::sqrt(rot.iter().map(|v| v * v).sum::<f32>());
        out.stellen.push(Stelle { wahl: tafel.wahl(b.art, b.wuchs, b.hoch, b.wurf), ort: [b.x as f64, boden(l, b.x as f64, b.z as f64) - 0.04, b.z as f64], rot: rot.map(|v| v / n), hoch: b.hoch });
    }
    // (the tall ones first)
    out.stellen.sort_by(|a, b| b.hoch.total_cmp(&a.hoch));
    out
}

impl Waldung {
    pub fn neu(r: &mut Renderer, fertig: [Vec<Fertig>; 3]) -> gpu::Result<Waldung> {
        let t0 = plat::time_us();
        let bc7 = r.compressed_textures();
        // ---- the trees; what their roof looks like from above
        let (vorrat, bilder) = (SpinLock::new(None), SpinLock::new(Vec::new()));
        let (laub, laub_n) = dach::laub_klein(3);
        let _ = plat::parallel_for(1 + dach::KRONEN.len(), &|n, _| {
            if n == 0 {
                let v = Vorrat::neu(bc7);
                *vorrat.lock() = Some(v);
            } else {
                let b = super::super::baeume::von_oben(dach::KRONEN[n - 1], &laub, laub_n);
                bilder.lock().push((n - 1, b));
            }
        });
        let t1 = plat::time_us();
        let Some(vorrat) = vorrat.lock().take() else { return Err(gpu::GpuError::Invalid("Waldung: keine Bäume")) };
        let baeume = Arc::new(Baeume::neu(r, vorrat, fertig)?);
        let mut bilder = core::mem::take(&mut *bilder.lock());
        bilder.sort_unstable_by_key(|b| b.0);
        let mut dachstoffe = Vec::new();
        for (_, (f, n)) in &bilder {
            let mut bild = |p: &[u8], srgb: bool| -> gpu::Result<TextureRef> { Ok(TextureRef { texture: r.add_texture(&TextureData { width: dach::BILD_N as u32, height: dach::BILD_N as u32, rgba: p, srgb, nearest: false })?, sampling: Sampling::LINEAR }) };
            let (f, n) = (bild(f, true)?, bild(n, false)?);
            let mut v = [MaterialId(0); dach::TOENE.len()];
            for (k, t) in dach::TOENE.iter().enumerate() {
                let mut m = Material::textured(f);
                (m.normal_texture, m.roughness) = (Some(n), 1.0);
                m.base_color = [t[0], t[1], t[2], 1.0];
                v[k] = r.add_material(&m)?;
            }
            dachstoffe.push(v);
        }
        crate::out(&format!("  die Bäume: {} Dreiecke, {:.0} MB Texturen; {:.1} s gerechnet, {:.1} s zur Karte\n", baeume.dreiecke, baeume.bytes as f64 / 1e6, (t1 - t0) as f64 / 1e6, (plat::time_us() - t1) as f64 / 1e6));
        Ok(Waldung { baeume, dachstoffe, strom: Strom::default(), kacheln: BTreeMap::new(), dachstrom: Strom::default(), daecher: BTreeMap::new(), liegt: BTreeMap::new(), zahl_gefallen: 0, laengste: 0 })
    }

    pub fn wartet(&self) -> usize {
        self.strom.wartet() + self.dachstrom.wartet()
    }

    pub fn stand(&self) -> String {
        let z = |s: Stufe| self.kacheln.values().filter(|k| k.stufe == Some(s)).map(|k| k.ids.len()).sum::<usize>();
        format!("Bäume: {} nah, {} als Bild, {} nur hohe; {} Dachstücke; längstes Bild {:.1} ms", z(Stufe::Nah), z(Stufe::Alle), z(Stufe::Hohe), self.daecher.values().flatten().map(|d| d.teile.len()).sum::<usize>(), self.laengste as f64 / 1000.0)
    }

    /// how a tree of a square stands or lies
    fn lage(&self, st: &Stelle) -> Transform {
        let mut t = Transform { pos: st.ort, rot: st.rot, scale: [st.wahl.gross; 3] };
        if let Some(f) = self.liegt.get(&stelle(st.ort[0] as f32, st.ort[2] as f32)) {
            legen(&mut t, f);
        }
        t
    }

    /// a square's trees into the scene as `stufe` has them -> how many instances changed
    fn zeigen(&mut self, s: &mut Scene, nr: Nr, stufe: Stufe) -> gpu::Result<usize> {
        let Some(mut k) = self.kacheln.remove(&nr) else { return Ok(0) };
        let mut n = k.ids.len();
        for id in k.ids.drain(..) {
            s.remove(id)?;
        }
        k.ab.clear();
        for st in &k.stellen {
            if stufe == Stufe::Keine || stufe == Stufe::Hohe && st.hoch < HOCH {
                break;
            }
            let t = self.lage(st);
            if stufe == Stufe::Nah {
                k.ab.push(k.ids.len() as u32);
                self.baeume.nah(s, &st.wahl, &t, &mut k.ids)?;
            } else {
                self.baeume.fern(s, &st.wahl, &t, &mut k.ids)?;
            }
        }
        n += k.ids.len();
        k.stufe = Some(stufe);
        self.kacheln.insert(nr, k);
        Ok(n)
    }

    /// what fell since the last picture, what is falling
    fn fallen(&mut self, s: &mut Scene, liste: &[Landfall]) -> gpu::Result<()> {
        if liste.is_empty() && !self.liegt.is_empty() {
            // (a new game: they stand again)
            let da: Vec<Nr> = self.liegt.keys().map(|n| ((((n.0 as f64 * 0.1) - X0) / SEITE) as i32, (((n.1 as f64 * 0.1) - Z0) / SEITE) as i32)).collect();
            self.liegt.clear();
            for nr in da {
                if let Some(st) = self.kacheln.get(&nr).and_then(|k| k.stufe) {
                    self.zeigen(s, nr, st)?;
                }
            }
        }
        for f in liste {
            let ort = stelle(f.stamm.x, f.stamm.z);
            let neu = !self.liegt.contains_key(&ort);
            if !neu && f.seit > 3.0 {
                continue;
            }
            self.liegt.insert(ort, *f);
            let nr = (((f.stamm.x as f64 - X0) / SEITE) as i32, ((f.stamm.z as f64 - Z0) / SEITE) as i32);
            let Some(k) = self.kacheln.get(&nr) else { continue };
            if k.stufe != Some(Stufe::Nah) {
                continue;
            }
            let Some(n) = k.stellen.iter().position(|st| stelle(st.ort[0] as f32, st.ort[2] as f32) == ort) else { continue };
            let t = self.lage(&k.stellen[n]);
            let ende = k.ab.get(n + 1).map_or(k.ids.len(), |v| *v as usize);
            for &id in &k.ids[k.ab[n] as usize..ende] {
                s.set_transform(id, &t)?;
            }
        }
        self.zahl_gefallen = liste.len();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, w: &Arc<Welt>, auge: Vec3, hoch: f64, sofort: bool, gefallen: &[Landfall]) -> gpu::Result<()> {
        let t0 = plat::time_us();
        self.fallen(s, gefallen)?;
        let weg = |(i, k): Nr, seite: f64, y: Option<f64>| {
            let (x, z) = (X0 + i as f64 * seite, Z0 + k as f64 * seite);
            let (a, b) = ((x - auge.x).max(auge.x - x - seite).max(0.0), (z - auge.z).max(auge.z - z - seite).max(0.0));
            let c = (y.map_or(hoch, |y| (auge.y - y).abs()) - 28.0).max(0.0);
            sqrt(a * a + b * b + c * c)
        };
        let ringe = |weit: f64, seite: f64| {
            let n = (weit / seite) as i32 + 2;
            let (a, b) = (((auge.x - X0) / seite) as i32, ((auge.z - Z0) / seite) as i32);
            let (nx, nz) = (((X1 - X0) / seite) as i32, ((Z1 - Z0) / seite) as i32);
            ((b - n).max(0)..=(b + n).min(nz - 1)).flat_map(move |k| ((a - n).max(0)..=(a + n).min(nx - 1)).map(move |i| (i, k)))
        };
        // ---- the trees: what is too far goes, what is missing comes, each square in its step
        let mut frei = if sofort { usize::MAX } else { JE_BILD };
        let mut soll: Vec<(Nr, f64)> = Vec::new();
        if hoch < WEIT + 400.0 {
            soll.extend(ringe(WEIT, SEITE).filter(|n| !self.kacheln.contains_key(n)).map(|n| (n, weg(n, SEITE, None))).filter(|n| n.1 < WEIT + 60.0));
            soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        }
        let nummern: Vec<Nr> = soll.iter().map(|s| s.0).collect();
        {
            let (w, t) = (w.clone(), self.baeume.tafel.clone());
            self.strom.weiter(&nummern, 36, sofort, move |n| rechnen(&w, &t, n));
        }
        for (n, k) in self.strom.warten.drain(..) {
            self.kacheln.insert(n, k);
        }
        let mut wechsel: Vec<(f64, Nr, Stufe)> = Vec::new();
        let mut fort: Vec<Nr> = Vec::new();
        for (&n, k) in &self.kacheln {
            let d = weg(n, SEITE, Some(k.y));
            let ist = k.stufe.unwrap_or(Stufe::Keine);
            // (a little farther before it steps back)
            let grenze = |g: f64, st: Stufe| d < if ist >= st { 1.12 * g } else { g };
            let st = if grenze(NAH, Stufe::Nah) { Stufe::Nah } else if grenze(ALLE, Stufe::Alle) { Stufe::Alle } else if grenze(WEIT, Stufe::Hohe) { Stufe::Hohe } else { Stufe::Keine };
            if k.stufe != Some(st) {
                wechsel.push((if st > ist { d } else { d + 4000.0 }, n, st));
            }
            if d > FORT {
                fort.push(n);
            }
        }
        wechsel.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, n, st) in wechsel {
            if frei == 0 {
                break;
            }
            let z = self.zeigen(s, n, st)?;
            frei = frei.saturating_sub(z.max(1));
        }
        for n in fort {
            if self.kacheln.get(&n).is_some_and(|k| k.ids.is_empty()) {
                self.kacheln.remove(&n);
            }
        }
        // ---- the roof
        let mut soll: Vec<(Nr, f64)> = ringe(DACH_WEIT, dach::SEITE).filter(|n| !self.daecher.contains_key(n)).map(|n| (n, weg(n, dach::SEITE, Some(auge.y)))).filter(|n| n.1 < DACH_WEIT).collect();
        soll.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        let nummern: Vec<Nr> = soll.iter().map(|s| s.0).collect();
        {
            let w = w.clone();
            self.dachstrom.weiter(&nummern, 24, sofort, move |(i, k)| dach::bauen(&w, i, k));
        }
        for _ in 0..if sofort { usize::MAX } else { 2 } {
            let Some((n, b)) = self.dachstrom.warten.pop() else { break };
            let d = self.decken(r, s, b)?;
            self.daecher.insert(n, d);
        }
        let mut fort: Vec<Nr> = Vec::new();
        for (&n, d) in &mut self.daecher {
            let weit = weg(n, dach::SEITE, Some(auge.y));
            if weit > DACH_FORT {
                fort.push(n);
                continue;
            }
            let Some(d) = d else { continue };
            // (down where every tree over it stands)
            let unten = weit < WEIT && {
                let je = (dach::SEITE / SEITE) as i32;
                (0..je * je).all(|q| self.kacheln.get(&(n.0 * je + q % je, n.1 * je + q / je)).is_some_and(|k| k.stufe.is_some_and(|s| s > Stufe::Keine)))
            };
            let sichtbar = !(unten && weit.max(hoch - 60.0) < DACH_NAH);
            if unten != d.unten {
                d.unten = unten;
                for (_, id) in &d.teile {
                    s.set_transform(*id, &Transform::at([d.um[0], if unten { -d.sinkt } else { 0.0 }, d.um[1]]))?;
                }
            }
            if sichtbar != d.sichtbar {
                d.sichtbar = sichtbar;
                for (mesh, _) in &d.teile {
                    r.set_mesh_views(*mesh, MeshViews { camera: sichtbar, cascades: [false; 4] })?;
                }
            }
        }
        for n in fort {
            if let Some(Some(d)) = self.daecher.remove(&n) {
                for (mesh, id) in d.teile {
                    s.remove(id)?;
                    r.remove_mesh(mesh)?;
                }
            }
        }
        if !sofort {
            self.laengste = self.laengste.max(plat::time_us() - t0);
        }
        Ok(())
    }

    fn decken(&self, r: &mut Renderer, s: &mut Scene, b: Dachbau) -> gpu::Result<Option<Dach>> {
        if b.teile.is_empty() {
            return Ok(None);
        }
        let mut teile = Vec::new();
        for (kr, ton, m) in &b.teile {
            let mesh = netz_hin(r, m)?;
            r.set_far_caster(mesh, true)?;
            r.set_mesh_views(mesh, MeshViews { camera: true, cascades: [false; 4] })?;
            let stoff = self.dachstoffe[*kr as usize][*ton];
            teile.push((mesh, s.add(Instance { mesh, material: stoff, transform: Transform::at([b.um[0], 0.0, b.um[1]]) })?));
        }
        Ok(Some(Dach { teile, um: b.um, sinkt: b.sinkt, unten: false, sichtbar: true }))
    }
}

/// a tree on its way down, or down
fn legen(t: &mut Transform, f: &Landfall) {
    let w = kippt(f.seit);
    let achse = Vec3::Y.cross(Vec3::new(f.hin[0], 0.0, f.hin[1])).normalize_or_zero();
    let q = Quat::from_axis_angle(achse, w);
    let r = t.rot;
    let q = q.mul(Quat { x: r[0] as f64, y: r[1] as f64, z: r[2] as f64, w: r[3] as f64 });
    t.rot = [q.x as f32, q.y as f32, q.z as f32, q.w as f32];
    // (what lies rests on its trunk's side)
    t.pos[1] += 0.12 * clamp(w, 0.0, 1.0);
}

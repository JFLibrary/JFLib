// bild_wasser -- (water) how Munster's water is seen (render3d's Water, docs/RENDER3D.md "Wasser"): the river, the test ditch and the pool as one
// map of cells (where the water stands, how it runs, where it foams, how high the woods around it stand), and what stirs it in each picture:
// hulls, wheels and tracks, swimmers, shells, a rotor's wind.  Where water is and what it does to things: fluss.rs, wasser.rs, waten.rs

use alloc::vec;
use alloc::vec::Vec;

use game2_core::fluss;
use game2_core::gefecht::Was;
use game2_core::munster::{self, Gelaende, PFLANZEN, ZAUN};
use game2_core::spiel::Spiel;
use physics::Vec3;
use physics::math::{clamp, max, min, sincos, sqrt};
use game2_core::bauart::Bauart;
use game2_core::panzer::Stand as PanzerStand;
use render3d::effects::{Dose, Effects, Source};
use render3d::{GpuClass, Ripple, Scene, Water, WaterCell, WaterDetail, WaterLook};

/// a cell's edge (m), how far the map reaches (x0, z0, x1, z1): the river as far as the map's own ground and trees (flugplatz.rs FLUR_AB; beyond
/// it one sees it only from the air: bild_weite.rs)
const ZELLE: f64 = 2.0;
const FELD: [f64; 4] = [700.0, -1696.0, 1212.0, 1696.0];
/// the woods' heights around: a square's edge (m)
const KRONEN: f64 = 4.0;

/// how the river looks: greenish brown from the bog, one sees half a metre into it
pub fn aussehen() -> WaterLook {
    let mut l = WaterLook::new();
    l.absorb = [0.95, 0.78, 1.08];
    l.body = [0.047, 0.048, 0.031];
    l.around = [0.045, 0.062, 0.026];
    l
}

/// what stands in the current: where, how far its wake goes, half its width, how white it is
type Hindernis = ([f64; 2], f64, f64, f64);

/// how much it foams by itself: over the ford, at the bridge's piers, where the pipes under the dam let the ditch out
fn schaum(g: &Gelaende, hindernisse: &[Hindernis], x: f64, z: f64, tief: f64, v: f64) -> f64 {
    let mut s = 0.0f64;
    // fast and shallow: white water over the stones
    if v > 0.55 && tief > 0.0 {
        // (in patches: some stones lie higher than others)
        let stelle = munster::stufe(0.35, 0.75, munster::rausch(x, z, 6.0, 71));
        s = s.max((0.06 + 0.40 * stelle) * munster::stufe(1.5, 0.7, tief) * munster::stufe(0.55, 1.2, v));
    }
    for &(p, lang_um, breit, hell) in hindernisse {
        // (a wake of flecks behind each pier and stone, along the current)
        let f = g.stroemung(p[0], p[1]);
        let l = (f[0] * f[0] + f[1] * f[1]).max(1e-6);
        let k = sqrt(l);
        let (dx, dz) = (x - p[0], z - p[1]);
        let (lang, quer) = ((dx * f[0] + dz * f[1]) / k, (dx * f[1] - dz * f[0]) / k);
        if lang > -breit && lang < lang_um && quer.abs() < breit + 0.12 * lang.max(0.0) {
            s = s.max(hell * munster::stufe(lang_um, 0.06 * lang_um, lang));
        }
    }
    s
}

/// a plate of slabs, 4 m each, on the ground as it is (a ramp goes down), its edges down into it: the places, their turns in the texture, the
/// triangles, where it lies
#[allow(clippy::type_complexity)]
pub fn platte(g: &Gelaende, [x0, z0, x1, z1]: [f64; 4]) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, Vec3) {
    const TAFEL: f64 = 4.0;
    let ort = Vec3::new(0.5 * (x0 + x1), 0.0, 0.5 * (z0 + z1));
    let (mut p, mut uv, mut ix) = (Vec::new(), Vec::new(), Vec::new());
    let mut punkt = |x: f64, z: f64, tief: f64, u: f64, v: f64| {
        // (its height is the ground's just within the plate: beside it the bank falls away)
        let y = g.hoehe(clamp(x, x0, x1), clamp(z, z0, z1)) - tief;
        p.push([(x - ort.x) as f32, y as f32, (z - ort.z) as f32]);
        uv.push([u as f32, v as f32]);
    };
    let mut viereck = |o: u32| ix.extend([o, o + 2, o + 1, o, o + 3, o + 2]);
    let mut o = 0;
    let (nx, nz) = (((x1 - x0) / TAFEL + 0.999) as i64, ((z1 - z0) / TAFEL + 0.999) as i64);
    for k in 0..nz {
        for i in 0..nx {
            // (each turned or mirrored by its place: no crack comes back in rows)
            let wurf = (munster::rausch(x0 + i as f64 + 0.5, z0 + k as f64 + 0.5, 1.0, 77) * 4096.0) as u32;
            for (a, b) in [(0.0f64, 0.0f64), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                let (x, z) = (min(x0 + TAFEL * (i as f64 + a), x1), min(z0 + TAFEL * (k as f64 + b), z1));
                let (mut u, mut v) = ((x - x0) / TAFEL - i as f64, (z - z0) / TAFEL - k as f64);
                if wurf & 1 != 0 {
                    (u, v) = (v, u);
                }
                if wurf & 2 != 0 {
                    u = 1.0 - u;
                }
                if wurf & 4 != 0 {
                    v = 1.0 - v;
                }
                punkt(x, z, 0.0, u, v);
            }
            viereck(o);
            o += 4;
        }
    }
    // the edges: 30 cm down, a hand's breadth out
    let ecken = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
    for k in 0..4 {
        let (a, b) = (ecken[k], ecken[(k + 1) % 4]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let lang = sqrt(dx * dx + dz * dz);
        let aus = [0.06 * dz / lang, -0.06 * dx / lang];
        let n = (lang / TAFEL + 0.999) as i64;
        for i in 0..n {
            let (s, t) = (min(TAFEL * i as f64, lang), min(TAFEL * (i + 1) as f64, lang));
            for (w, unten) in [(t, false), (s, false), (s, true), (t, true)] {
                let (x, z) = (a[0] + dx * w / lang, a[1] + dz * w / lang);
                let (r, tief) = if unten { (1.0, 0.3) } else { (0.0, 0.0) };
                punkt(x + r * aus[0], z + r * aus[1], tief, 0.02 + 0.07 * r, w / TAFEL);
            }
            viereck(o);
            o += 4;
        }
    }
    (p, uv, ix, ort)
}

/// the map of Munster's water
pub fn karte(g: &Gelaende, klasse: GpuClass) -> Water {
    let [x0, z0, x1, z1] = FELD;
    let mut w = Water::new([x0, z0], ZELLE, [((x1 - x0) / ZELLE) as u32, ((z1 - z0) / ZELLE) as u32]);
    w.look = aussehen();
    w.detail = WaterDetail::for_class(klasse);
    // (the piers; the stones that lie in a current)
    let mut hindernisse: Vec<Hindernis> = fluss::PFEILER.iter().map(|&p| (p, 16.0, 1.6, 0.5)).collect();
    for b in g.bauten.iter().filter(|b| b.art.starts_with("flusssteine") && g.wasser(b.ort.x, b.ort.z) > 0.15) {
        let v = g.stroemung(b.ort.x, b.ort.z);
        let schnell = sqrt(v[0] * v[0] + v[1] * v[1]);
        if schnell > 0.25 {
            hindernisse.push(([b.ort.x, b.ort.z], 7.0, 1.3, 0.5 * munster::stufe(0.2, 0.9, schnell)));
        }
    }
    for i in 0..w.cells.len() {
        let [x, z] = w.middle(i);
        let Some(y) = g.spiegel(x, z) else { continue };
        // (wet at one of its corners or in the middle)
        let h = 0.5 * ZELLE;
        let tief = [[0.0, 0.0], [-h, -h], [h, -h], [-h, h], [h, h]].iter().map(|d| y - g.hoehe(x + d[0], z + d[1])).fold(f64::MIN, f64::max);
        if tief <= 0.0 {
            continue;
        }
        let v = g.stroemung(x, z);
        let schnell = sqrt(v[0] * v[0] + v[1] * v[1]);
        w.cells[i] = WaterCell { flow: v.map(|v| v as f32), foam: schaum(g, &hindernisse, x, z, tief, schnell) as f32, deep: max(y - g.hoehe(x, z), 0.0) as f32, ..WaterCell::at(y) };
    }
    // ---- the woods' tops
    let rand = 170.0;
    let (kx, kz) = (((x1 - x0 + 2.0 * rand) / KRONEN) as usize, ((z1 - z0 + 2.0 * rand) / KRONEN) as usize);
    let mut oben = vec![0.0f32; kx * kz];
    for b in g.baeume.iter().filter(|b| b.art != ZAUN) {
        let (i, k) = ((b.ort.x - x0 + rand) / KRONEN, (b.ort.z - z0 + rand) / KRONEN);
        if i >= 0.0 && k >= 0.0 && (i as usize) < kx && (k as usize) < kz {
            let t = &mut oben[k as usize * kx + i as usize];
            // (a crown's edge is lower than its tip)
            *t = t.max((0.88 * PFLANZEN[b.art as usize].2 * b.gross) as f32);
        }
    }
    let hoch = |x: f64, z: f64| {
        let (i, k) = ((x - x0 + rand) / KRONEN, (z - z0 + rand) / KRONEN);
        let wald = if i >= 0.0 && k >= 0.0 && (i as usize) < kx && (k as usize) < kz { oben[k as usize * kx + i as usize] as f64 } else { 0.0 };
        g.hoehe(x, z) + wald
    };
    w.look_around(&hoch, 160.0);
    w
}

// ---------------------------------------------------------------- what stirs it

/// what stirs the water in a tick
#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub stoesse: Vec<Ripple>,
    /// what fell into it: the incident's number, where, how big (Vorfall::mass, a blast's as strong as its shell)
    pub einschlaege: Vec<(u32, [f64; 2], f64)>,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let mut out = Stand::default();
        let Some(k) = &s.karte else { return out };
        let gel = &*k.gelaende;
        // ---- the player on foot
        let w = &s.schwimmer;
        if w.tiefe > 0.05 && s.modus == game2_core::spiel::Modus::ZuFuss {
            let (p, v) = (s.figur.position, s.figur.velocity);
            let lauf = sqrt(v.x * v.x + v.z * v.z);
            // (his strokes: a push with each)
            let zug = if w.an { 0.5 + 0.5 * sincos(core::f64::consts::TAU * w.zug).0 } else { 0.6 };
            if lauf > 0.15 {
                out.stoesse.push(Ripple::new([p.x, p.z], 0.55, (0.55 * min(lauf, 2.0) * zug) as f32).foaming((0.5 * min(lauf, 2.0) * zug) as f32));
            }
        }
        let Some(g) = &s.gefecht else { return out };
        for p in &g.panzer {
            let l = p.lage(&s.sim);
            // ---- a rotor's wind: many small pushes that wander about in a ring
            if let Some(f) = p.bau.luft.as_ref().filter(|f| f.rotor_r > 1.0) {
                if gel.spiegel(l.pos.x, l.pos.z).is_some_and(|y| l.pos.y - y < 24.0) {
                    let st = p.stand(&s.sim);
                    let k = clamp(1.0 - st.ueber / 20.0, 0.0, 1.0) * clamp((st.rotor[1] - 0.55) / 0.4, 0.0, 1.0);
                    if k > 0.02 {
                        for i in 0..14u32 {
                            let h = |j: u32| munster::wurf(s.takt as i64 / 5 * 16 + i as i64, j as i64, 0x3A5);
                            let (si, co) = sincos(core::f64::consts::TAU * h(0));
                            let r = f.rotor_r * (0.25 + 0.95 * sqrt(h(1)));
                            out.stoesse.push(Ripple::new([l.pos.x + co * r, l.pos.z + si * r], (0.5 + 0.7 * h(2)) as f32, (k * if i % 2 == 0 { 1.5 } else { -1.2 }) as f32).foaming((0.55 * k) as f32));
                        }
                    }
                }
            }
            // ---- a hull, wheels, tracks
            let (Some(y), Some(n)) = (p.wasser.spiegel, &p.wasser.nass) else { continue };
            let vorn = l.rot.rotate(Vec3::new(0.0, 0.0, -1.0));
            let quer = [-vorn.z, vorn.x];
            let v = n.fahrt.x * vorn.x + n.fahrt.z * vorn.z;
            let (halb, mitte) = (p.bau.halb, p.bau.mitte);
            // (how much of its height is in the water: wheels only .. the whole hull)
            let tief = clamp(p.wasser.tiefe / max(1.6 * halb.y, 0.5), 0.0, 1.0);
            let unter = p.wasser.tiefe > 2.6 * halb.y;
            let schnell = v.abs();
            if schnell > 0.25 && !unter {
                let hin = if v > 0.0 { 1.0 } else { -1.0 };
                let kraft = min(schnell, 6.0);
                for (weit, push, foam) in [(0.86, 0.9, 0.11), (-0.92, -0.75, 0.18)] {
                    for seite in [-0.5, 0.5] {
                        let a = hin * weit * halb.z - mitte.z;
                        let o = [l.pos.x + vorn.x * a + quer[0] * seite * halb.x, l.pos.z + vorn.z * a + quer[1] * seite * halb.x];
                        if gel.wasser(o[0], o[1]) > 0.05 {
                            out.stoesse.push(Ripple::new(o, (0.62 * halb.x) as f32, (push * kraft * (0.25 + 0.75 * tief)) as f32).foaming((foam * kraft) as f32));
                        }
                    }
                }
            }
            // (schwimmen.rs: the water its screws or jets drive back)
            for (o, k) in p.bau.wasser.punkte.iter().map(|o| (l.transform_point(*o - Vec3::new(0.0, 0.0, 0.9)), usize::from(o.x < -0.05))) {
                let g = p.schwimmen.schub[k];
                if g.abs() > 0.05 && gel.wasser(o.x, o.z) > 0.3 {
                    out.stoesse.push(Ripple::new([o.x, o.z], 0.75, (1.6 * g) as f32).foaming((2.6 * g.abs()) as f32));
                }
            }
            // it comes down on the water, goes under, or lies in it and rocks: up and down
            if n.fahrt.y.abs() > 0.12 && l.pos.y - mitte.y - halb.y < y {
                let push = clamp(-1.4 * n.fahrt.y, -5.0, 5.0);
                for a in [-0.5, 0.5] {
                    out.stoesse.push(Ripple::new([l.pos.x + vorn.x * a * halb.z, l.pos.z + vorn.z * a * halb.z], (0.9 * halb.x) as f32, push as f32).foaming((0.5 * n.fahrt.y.abs()) as f32));
                }
            }
            // (air that comes up out of a hull that floods, and out of one that has just gone under)
            if p.wasser.abgesoffen && p.wasser.rumpf.voll < 0.98 {
                let h = |j: i64| munster::wurf(s.takt as i64 / 9, j + 8 * p.nr as i64, 0x77) - 0.5;
                out.stoesse.push(Ripple::new([l.pos.x + 1.4 * halb.x * h(0), l.pos.z + 1.4 * halb.z * h(1)], 0.7, -2.2).foaming(2.5));
            }
        }
        for v in &g.vorfaelle {
            let klein = v.mass * 88.0 < game2_core::gefecht::GEWEHR;
            let Some(y) = gel.spiegel(v.ort.x, v.ort.z).filter(|y| (v.ort.y - y).abs() < 1.5 && y - gel.hoehe(v.ort.x, v.ort.z) > 0.1) else { continue };
            let _ = y;
            let gross = match v.was {
                Was::Wasser | Was::Einschlag => if klein { 0.1 } else { v.mass },
                Was::Sprengung => clamp(v.mass / 4.0, 0.6, 3.0),
                Was::Aufschlag => 2.0,
                _ => continue,
            };
            out.einschlaege.push((v.nr, [v.ort.x, v.ort.z], gross));
        }
        out
    }
}

/// a vehicle that swims (schwimmen.rs): the water its screws or jets throw back at the stern, the bilge pumps' jets to its sides
pub fn schwimmt(s: &mut Scene, fx: &mut Effects, gel: &Gelaende, b: &Bauart, st: &PanzerStand, [heck, lenz]: [&mut [Source; 2]; 2], dt: f64) -> gpu::Result<()> {
    let l = st.lage;
    for (o, q) in b.wasser.punkte.iter().zip(heck.iter_mut()) {
        let g = st.wasserschub[usize::from(o.x < -0.05)];
        let p = l.transform_point(*o - Vec3::new(0.0, 0.0, 0.35));
        let Some(y) = gel.spiegel(p.x, p.z).filter(|y| g.abs() > 0.05 && y - gel.hoehe(p.x, p.z) > 0.3 && p.y < y + 0.3) else { continue };
        let hin = l.rot.rotate(Vec3::new(0.0, 0.0, -g.signum()));
        let d = Dose::towards([p.x, y + 0.02, p.z], [hin.x, 0.42, hin.z]).over_ground(y).sized(0.62 + 0.35 * g.abs());
        fx.run(s, q, &d.strong(0.35 + 0.95 * g.abs()), dt)?;
    }
    if st.pumpt > 0.02 {
        for (o, q) in b.wasser.lenz.iter().zip(lenz.iter_mut()) {
            let hin = l.rot.rotate(Vec3::new(o.x.signum(), 0.10, 0.0));
            fx.run(s, q, &Dose::towards(l.transform_point(*o).to_array(), hin.to_array()).sized(0.34).strong(1.9 * st.pumpt), dt)?;
        }
    }
    Ok(())
}

/// what of it goes on from picture to picture
#[derive(Default)]
pub struct Teile {
    /// the last incident seen; the blows that still push: where, how big, how long yet (s)
    zuletzt: u32,
    schlaege: Vec<([f64; 2], f64, f64)>,
}

/// a blow pushes the water down so long (s)
const SCHLAG: f64 = 0.10;

impl Teile {
    pub fn setzen(&mut self, s: &mut Scene, st: &Stand, takt: u64, vorher: u64) -> gpu::Result<()> {
        if !s.has_water() {
            return Ok(());
        }
        let neu = st.einschlaege.iter().map(|e| e.0).max().unwrap_or(0);
        for e in st.einschlaege.iter().filter(|e| e.0 > self.zuletzt) {
            self.schlaege.push((e.1, e.2, SCHLAG));
        }
        self.zuletzt = max(self.zuletzt as f64, neu as f64) as u32;
        let dt = min(takt.saturating_sub(vorher) as f64, 6.0) * game2_core::spiel::DT;
        let mut v = st.stoesse.clone();
        for (ort, gross, _) in &self.schlaege {
            let g = *gross;
            v.push(Ripple::new(*ort, clamp(0.35 + 0.9 * sqrt(g), 0.3, 3.5) as f32, clamp(2.0 + 9.0 * g, 2.0, 14.0) as f32).foaming(clamp(3.0 + 14.0 * g, 3.0, 24.0) as f32));
        }
        for x in self.schlaege.iter_mut() {
            x.2 -= dt;
        }
        self.schlaege.retain(|x| x.2 > 0.0);
        s.set_ripples(&v)
    }
}

/// the dry inside of a vehicle that floats (WASSER.innen): the water's surface would else be drawn in its cabin, where it lies lower than the
/// river.  None where no water stands at it, where none is said, and once its roof is under
pub fn innen(gel: &Gelaende, b: &Bauart, l: &physics::Iso) -> Option<render3d::DryBox> {
    let [[hinten, ..], unten, oben] = b.wasser.innen?;
    let auf = |x: f64, y: f64, z: f64| l.rot.rotate(Vec3::new(x, y, z));
    // (how high it stands at the hull, in the vehicle's frame)
    let y = (gel.spiegel(l.pos.x, l.pos.z)? - l.pos.y) * auf(0.0, 1.0, 0.0).y;
    if !(0.3..b.dach).contains(&y) {
        return None;
    }
    let k = (y - unten[0]) / (oben[0] - unten[0]);
    let (breit, vorn) = (unten[1] + k * (oben[1] - unten[1]), unten[2] + k * (oben[2] - unten[2]));
    let mitte = l.transform_point(Vec3::new(0.0, y, 0.5 * (vorn + hinten)));
    Some(render3d::DryBox {
        center: mitte.to_array(),
        axes: [auf(1.0, 0.0, 0.0).to_array(), auf(0.0, 1.0, 0.0).to_array(), auf(0.0, 0.0, 1.0).to_array()],
        half: [breit.max(0.1), 1.0, (0.5 * (vorn - hinten)).max(0.1)],
    })
}

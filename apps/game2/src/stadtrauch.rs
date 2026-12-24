// stadtrauch -- (engine wave 1) what rises over Gerbersheim on a summer's day of 1912: thin smoke from some chimneys (breakfast in the
// morning, supper in the evening), a little dust behind cars and carts where a road has no paving, the splashes of the market's fountain.
// Calm and small (bild_rauch.rs, render3d's ready-made effects)
//
//   Stadtrauch     what of it is near the eye, once a frame
//   suchen         game2 --schornsteine FILE: where the chimneys' tops are, out of the baked town: content/stadt/schornsteine.txt, made once
//                  for a bake and checked in beside the sources (welt.txt does not know it: an old one only puts smoke where no chimney is)
//   ungepflastert.txt   the middle lines of the roads of gravel and earth: tools/ungepflastert.py takes them out of the town's plan

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cellfile::{cell_path, CellData};
use physics::math::clamp;
use physics::{Iso, Quat, Vec3};
use render3d::effects::{Dose, Effect, Source};
use render3d::Scene;

use crate::bild_rauch::Rauch;
use crate::bild_verkehr::WagenBild;
use crate::welt::Welt;

/// the chimneys' tops: x y z a line (game2 --schornsteine)
const SCHORNSTEINE: &str = include_str!("../content/stadt/schornsteine.txt");
/// the roads without paving: half the width, then x z of their points (tools/ungepflastert.py)
const UNGEPFLASTERT: &str = include_str!("../content/stadt/ungepflastert.txt");

/// room for the particles that live at once
const TEILCHEN: u32 = 4096;
/// one chimney in so many smokes; at most so many at once, the nearest; they begin and end between these distances (m)
const JEDER: u32 = 4;
const HOECHSTENS: usize = 16;
const WEIT: [f64; 2] = [210.0, 290.0];
/// a vehicle's dust is seen so far (m)
const STAUB_WEIT: f64 = 160.0;
/// the fountain on the market (content/stadt/citymap.jfs: Marktbrunnen; moebel.jfs: its four jets meet the water 1.45 m off its middle)
const BRUNNEN: [f64; 3] = [-262.0, 0.62, -30.0];
const BRUNNEN_WEIT: f64 = 45.0;

struct Kamin {
    ort: Vec3,
    /// how large its smoke is, how much there is
    gross: f64,
    stark: f64,
    quelle: Source,
    /// 0: out .. 1: smokes
    an: f64,
}

pub struct Stadtrauch {
    rauch: Rauch,
    kamine: Vec<Kamin>,
    /// the roads without paving
    wege: Vec<(f64, Vec<[f64; 2]>)>,
    /// per vehicle (its number) the dust of its two sides; the player's car: where it was
    staub: BTreeMap<u32, [Source; 2]>,
    auto: Option<Vec3>,
    brunnen: [Source; 4],
    /// where the eye was
    auge: Option<Vec3>,
    /// (wave 5, the story) the arrival's train, its engine's smoke and steam
    pub zug: Option<crate::bild_zug::ZugBild>,
    dampf: crate::bild_zug::Dampf,
}

/// a number of a place, the same in every run
fn zufall(p: Vec3, k: u32) -> u32 {
    let q = |v: f64| (v * 10.0) as i64 as u32;
    render3d::particles::hash(q(p.x) ^ render3d::particles::hash(q(p.z).wrapping_add(k)))
}

/// the lines of a file of numbers
fn zeilen(text: &'static str) -> impl Iterator<Item = Vec<f64>> {
    text.lines().filter(|z| !z.starts_with('#')).map(|z| z.split_whitespace().filter_map(|w| w.parse::<f64>().ok()).collect())
}

/// the tops of the chimneys that smoke
pub fn rauchende() -> Vec<Vec3> {
    zeilen(SCHORNSTEINE).filter(|z| z.len() == 3).map(|z| Vec3::new(z[0], z[1], z[2])).filter(|p| zufall(*p, 1) % JEDER == 0).collect()
}

/// the player's car among the vehicles
const MEIN_AUTO: u32 = u32::MAX;

impl Stadtrauch {
    pub fn neu(s: &mut Scene, fein: Option<&render3d::SmokeDetail>) -> gpu::Result<Stadtrauch> {
        let kamine = rauchende().into_iter().map(|ort| {
            let k = |n| (zufall(ort, n) >> 8) as f64 / (1u32 << 24) as f64;
            Kamin { ort, gross: 1.0 + 0.6 * k(2), stark: 0.75 + 0.25 * k(3), quelle: Source::new(Effect::Chimney), an: 0.0 }
        }).collect();
        let wege = zeilen(UNGEPFLASTERT).filter(|z| z.len() >= 5).map(|z| (z[0], z[1..].chunks_exact(2).map(|p| [p[0], p[1]]).collect())).collect();
        Ok(Stadtrauch { rauch: Rauch::neu(s, TEILCHEN, fein, &[Effect::Chimney, Effect::Dust, Effect::Spray, Effect::Steam])?, kamine, wege, staub: BTreeMap::new(), auto: None, brunnen: [Source::new(Effect::Spray); 4], auge: None, zug: None, dampf: crate::bild_zug::Dampf::neu() })
    }

    /// a frame: the game's time (ticks), the eye, the vehicles, the player's car
    pub fn setzen(&mut self, s: &mut Scene, takt: f64, auge: Vec3, wagen: &[WagenBild], auto: &Iso) -> gpu::Result<()> {
        // (what smokes when the picture begins, or when the eye jumps elsewhere, has smoked for a while)
        let neu = self.rauch.erstes();
        if neu {
            self.rauch.uhr = VORLAUF;
        }
        let (lang, dt) = self.rauch.weiter(s, takt);
        let springt = self.auge.is_some_and(|a| (a - auge).length() > 30.0);
        self.auge = Some(auge);
        self.schornsteine(s, auge, dt, neu || springt || lang > 1.0)?;
        self.strassen(s, auge, dt, wagen, auto)?;
        self.am_brunnen(s, auge, dt)?;
        self.dampf.setzen(s, &mut self.rauch.fx, self.zug.as_ref(), dt)?;
        self.rauch.lichter(s, lang, auge.to_array())
    }

    fn schornsteine(&mut self, s: &mut Scene, auge: Vec3, dt: f64, vorlauf: bool) -> gpu::Result<()> {
        let mut nah: Vec<(f64, usize)> = self.kamine.iter().enumerate().map(|(i, k)| ((k.ort - auge).length(), i)).filter(|x| x.0 < WEIT[1]).collect();
        nah.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        nah.truncate(HOECHSTENS);
        for k in self.kamine.iter_mut() {
            k.an = (k.an - 0.25 * dt).max(0.0);
        }
        for (weit, i) in nah {
            let k = &mut self.kamine[i];
            let soll = clamp((WEIT[1] - weit) / (WEIT[1] - WEIT[0]), 0.0, 1.0);
            // (far away, or behind a jump, nobody sees it begin)
            let sofort = k.an <= 0.0 && (vorlauf || weit > 0.5 * WEIT[0]);
            k.an = if sofort { soll } else { (k.an + 0.5 * dt).min(soll) };
            if k.an > 0.0 {
                let d = Dose::new(k.ort.to_array()).sized(k.gross).strong(k.stark * k.an);
                self.rauch.fx.run(s, &mut k.quelle, &d, if sofort { VORLAUF } else { dt })?;
            }
        }
        Ok(())
    }

    /// how far a place lies inside a road without paving: 0 outside .. 1 in its middle half
    fn lose(&self, p: Vec3) -> f64 {
        let mut best = 0.0f64;
        for (halb, w) in &self.wege {
            for q in w.windows(2) {
                let (a, b) = (Vec3::new(q[0][0], 0.0, q[0][1]), Vec3::new(q[1][0], 0.0, q[1][1]));
                let (r, o) = (b - a, Vec3::new(p.x, 0.0, p.z) - a);
                let t = clamp(o.dot(r) / r.dot(r).max(1e-9), 0.0, 1.0);
                best = best.max(clamp(2.0 * (1.0 - (o - r * t).length() / halb), 0.0, 1.0));
            }
        }
        best
    }

    /// dust behind what drives where there is no paving
    fn strassen(&mut self, s: &mut Scene, auge: Vec3, dt: f64, wagen: &[WagenBild], auto: &Iso) -> gpu::Result<()> {
        let schnell = match self.auto {
            Some(a) if dt > 0.0 => (auto.pos - a).length() / dt,
            _ => 0.0,
        };
        self.auto = Some(auto.pos);
        let alle = wagen.iter().map(|w| (w.nr, w.lage.wagen, w.v.abs())).chain([(MEIN_AUTO, *auto, if schnell < 40.0 { schnell } else { 0.0 })]);
        let mut gesehen: Vec<u32> = Vec::new();
        for (nr, lage, v) in alle {
            if v < 1.0 || (lage.pos - auge).length() > STAUB_WEIT {
                continue;
            }
            let lose = self.lose(lage.pos);
            if lose <= 0.0 {
                continue;
            }
            gesehen.push(nr);
            let q = self.staub.entry(nr).or_insert([Source::new(Effect::Dust); 2]);
            for (k, quelle) in q.iter_mut().enumerate() {
                let o = lage.transform_point(Vec3::new(if k == 0 { 0.62 } else { -0.62 }, 0.0, 0.0)) - lage.rot.rotate(Vec3::new(0.0, 0.0, if nr == MEIN_AUTO { -1.5 } else { 1.5 }));
                let unten = if nr == MEIN_AUTO { lage.pos.y - game2_core::spiel::AUTO_HOCH } else { lage.pos.y };
                let d = Dose::new([o.x, unten + 0.12, o.z]).sized(0.65).strong(0.8 * lose * clamp((v - 1.0) / 7.0, 0.1, 1.0)).over_ground(unten).tinted(STAUB);
                self.rauch.fx.run(s, quelle, &d, dt)?;
            }
        }
        self.staub.retain(|nr, _| gesehen.contains(nr));
        Ok(())
    }

    /// where the fountain's four jets meet the water
    fn am_brunnen(&mut self, s: &mut Scene, auge: Vec3, dt: f64) -> gpu::Result<()> {
        let m = Vec3::from(BRUNNEN);
        if (m - auge).length() > BRUNNEN_WEIT {
            return Ok(());
        }
        for (k, quelle) in self.brunnen.iter_mut().enumerate() {
            let (si, co) = physics::math::sincos((45.0 + 90.0 * k as f64).to_radians());
            let o = m + Vec3::new(1.45 * co, 0.02, 1.45 * si);
            self.rauch.fx.run(s, quelle, &Dose::new(o.to_array()).sized(0.4).strong(0.8), dt)?;
        }
        Ok(())
    }
}

/// so much smoke is in the air already when a chimney is first seen (s): a puff's longest life
const VORLAUF: f64 = 11.0;
/// the dust of a road of gravel, against the effect's dry sand
const STAUB: [f32; 3] = [1.05, 1.10, 1.22];

// ---------------------------------------------------------------- where the chimneys are

/// the cap of a chimney (content/stilprobe/haus_teile.jfs schornstein: 0.61 x 0.66 or 0.61 x 0.76 m, 8 cm high, its edges broken by 1 cm):
/// its height, the longest way across the two kinds (a house stands at any angle: its sides say nothing)
const DECKEL_HOCH: f64 = 0.08;
const DECKEL_DIAG: [f64; 2] = [0.8853, 0.9621];

/// the tops of the chimneys in the baked near cells: every separate piece of a mesh that is as large as a chimney's cap and lies above the
/// ground floor
fn finden(w: &Welt) -> Result<Vec<Vec3>, String> {
    let g = game2_core::gelaende::Gelaende::eingebaut()?;
    let mut v: Vec<Vec3> = Vec::new();
    for c in &w.nah.cells {
        let p = format!("{}/{}", w.ordner("nah"), cell_path(c.id));
        let d = CellData::decode(&plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?).map_err(|e| format!("{p}: {e:?}"))?;
        let stuecke: Vec<Vec<([f64; 3], [f64; 3], f64)>> = d.meshes.iter().map(|m| stuecke(&m.positions, &m.indices)).collect();
        let o = Vec3::from(d.origin());
        for i in &d.instances {
            let rot = Quat::new(i.rot[0] as f64, i.rot[1] as f64, i.rot[2] as f64, i.rot[3] as f64);
            for (lo, hi, diag) in stuecke.get(i.mesh as usize).map_or(&[][..], |s| s) {
                let hoch = (hi[1] - lo[1]) * i.scale[1] as f64;
                if (hoch - DECKEL_HOCH).abs() > 0.004 || !DECKEL_DIAG.iter().any(|x| (x - diag * i.scale[0] as f64).abs() < 0.012) {
                    continue;
                }
                let mitte = Vec3::new(0.5 * (lo[0] + hi[0]) * i.scale[0] as f64, hi[1] * i.scale[1] as f64, 0.5 * (lo[2] + hi[2]) * i.scale[2] as f64);
                let q = o + Vec3::from(i.pos) + rot.rotate(mitte);
                if g.ueber(q) > 4.0 && !v.iter().any(|a| (*a - q).length() < 0.3) {
                    v.push(q);
                }
            }
        }
    }
    v.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.z.total_cmp(&b.z)));
    Ok(v)
}

/// the separate pieces of a mesh: the box of each, the longest way across it seen from above
fn stuecke(ecken: &[[f32; 3]], ix: &[u32]) -> Vec<([f64; 3], [f64; 3], f64)> {
    // (corners of one place are one: a hard edge has several)
    let mut platz: BTreeMap<[i32; 3], usize> = BTreeMap::new();
    let id: Vec<usize> = ecken.iter().map(|p| { let n = platz.len(); *platz.entry(p.map(|v| (v * 2000.0 + if v < 0.0 { -0.5 } else { 0.5 }) as i32)).or_insert(n) }).collect();
    let mut eltern: Vec<usize> = (0..platz.len()).collect();
    fn wurzel(e: &mut [usize], mut i: usize) -> usize {
        while e[i] != i {
            e[i] = e[e[i]];
            i = e[i];
        }
        i
    }
    for t in ix.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|k| wurzel(&mut eltern, id[k as usize]));
        eltern[b] = a;
        let c = wurzel(&mut eltern, c);
        eltern[c] = wurzel(&mut eltern, a);
    }
    let mut teile: BTreeMap<usize, Vec<[f64; 3]>> = BTreeMap::new();
    for (p, &i) in ecken.iter().zip(&id) {
        teile.entry(wurzel(&mut eltern, i)).or_default().push(p.map(|v| v as f64));
    }
    teile.into_values().filter(|t| t.len() < 400).map(|t| {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in &t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let klein = hi[0] - lo[0] < 1.5 && hi[2] - lo[2] < 1.5;
        let mut diag = 0.0f64;
        if klein {
            for (k, a) in t.iter().enumerate() {
                for b in &t[k + 1..] {
                    let (x, z) = (a[0] - b[0], a[2] - b[2]);
                    diag = diag.max(x * x + z * z);
                }
            }
        }
        (lo, hi, physics::math::sqrt(diag))
    }).collect()
}

/// game2 --schornsteine FILE [--welt DIR]
pub fn suchen(datei: &str) -> i32 {
    let lauf = || -> Result<usize, String> {
        let w = Welt::laden(&crate::welt::ordner().ok_or("keine gebackene Welt")?)?;
        let v = finden(&w)?;
        let mut t = String::from("# the tops of the chimneys of the baked town (game2 --schornsteine FILE; src/stadtrauch.rs): x y z\n");
        for p in &v {
            t.push_str(&format!("{:.2} {:.2} {:.2}\n", p.x, p.y, p.z));
        }
        if plat::write_file(datei, t.as_bytes()) { Ok(v.len()) } else { Err(format!("{datei} lässt sich nicht schreiben")) }
    };
    match lauf() {
        Ok(n) => {
            crate::out(&format!("{n} Schornsteine in {datei}\n"));
            0
        }
        Err(e) => {
            crate::out(&format!("game2 --schornsteine: {e}\n"));
            1
        }
    }
}

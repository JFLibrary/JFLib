// messung -- game2 --bench: the frame's time offscreen at 1920 x 1080 (--res WxH), the GPU's Quality, morning, the baked world
// (after wave 4: S15, the slow frames).  Every frame is measured on its own: the CPU's parts (the game's tick, the streamer,
// the scene's prepare: cells, figures, render3d's prepare; the rest: record, submit and the wait for the GPU) and the GPU's
// passes from render3d's timestamps (Scene::set_stats: uploads, culling, the sun's cascades, the main pass, the occlusion
// test, the rest after them: ambient occlusion, HDR, bloom, FXAA), with the textures and cells put up in that frame.  An
// offscreen frame waits for the GPU, so CPU and GPU add up here; in the window they overlap.
//
//   laden        the quarter streamed in as in the window (lib/game's Streamer and the textures on threads, Loading::
//                Background), from nothing until every cell and texture is in, the view at the start: once with the
//                textures' budget of szene.rs (TEXTUR_BUDGET a frame, the arrays reserved first), once without (wave 4a)
//   ansichten    three views (the market behind the figure, the workshop, behind the car), 240 frames after 60 each
//   spiel        the scripted play (ablauf.rs) from the start to the end, a frame per tick: walking, the door, the workshop,
//                the car
//
// Each prints the median, the 95th and 99th percentile and the slowest frame of the whole frame, the CPU and the GPU, the
// passes' medians and 95th percentiles, and the slowest frames with what they did.  --bench-teil laden|ansichten|spiel: only
// one part.
//
//   stadt        (before wave 5, S22; --bench-teil stadt, not in the default run) a world of the whole town (game2 --welt
//                build/game2-stadt, welt.py --stadt) streamed as in the window (threads, the textures' and meshes' budgets),
//                the camera along a route at a walker's (1.5 m/s, 1.7 m up, 135 m), a car's (12 m/s, 2.2 m up, the whole
//                route) and a flight's pace (30 m/s, 60 m up), looking 30 m ahead: the frames as above, the cells shown and
//                hidden, the most memory the live cells held (Cell::memory_bytes) and their vertices and indices on the GPU.
//                The route: the tram line from the station across the market to the castle (citymap.jfs, line 240), or
//                --bench-weg "X,Z;X,Z;...".  (S31) Also the process's memory at most (private and working set: plat's
//                win_test_usage), the GPU's bytes (textures, the meshes' pools), the instances in the scene and those the GPU
//                found visible, an estimate of the instances and triangles in view (every 6th frame: the shown cells' spheres
//                against the view, each at the level render3d picks), and the worst frames that put cells into the scene and
//                that dropped cells
//
//   stufen       (S31; --bench-teil stufen, not in the default run) the walk of stadt in a world with levels of detail, every
//                second frame drawn with the levels and without (the levels' bias 1e6) in one scene at a fixed exposure: how
//                many pixels the levels change per place, and how much more the picture changes from one frame to the next
//                with the levels than without (a level that pops); --bench-bilder DIR: the three worst places.  (S32) Also the
//                places where a surface goes: edges that move change thin lines, a surface that vanishes a patch, so the
//                picture is looked at in squares of 12 x 12 pixels and the patches of squares at least half changed next to
//                each other are counted; the eight largest (one per 3 m of the way and place of the picture) with
//                --bench-bilder as flecken_K.png: with the levels above, without below, four times enlarged
//
//   verkehr      (wave 5; --bench-teil verkehr, not in the default run, the whole town) the market, the Bahnhofstraße and the Hohe Straße
//                with and without the tram and the traffic in the picture, the tick with and without them (bilder_verkehr.rs)
//   vergleich    (--bench-teil vergleich, not in the default run) the GPU's time of the scripted play's pictures (every
//                third tick, replayed) with the picture's settings of szene.rs and variants of them, the variants taking
//                turns in blocks of 30 frames over the same pictures (the machine's other load hits them alike): the cascades'
//                casters test off (as in wave 4a) and on (exact: the same picture), and, to weigh what costs, ambient
//                occlusion at full resolution (S19: szene.rs takes the half since before wave 5) and three cascades
//                instead of four (both change the picture); with
//                --bench-bilder DIR the same three pictures under each variant (the coachman's job on the market, the
//                workshop, the car in the lane) to see what they change

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::Loading;
use game2_core::ablauf::{self, Spieler};
use game2_core::gang::Gangwerk;
use physics::Vec3;
use render3d::FrameStats;

use crate::bilder::{aufloesung, device, Off, Studio};
use crate::szene::{Moment, Szene, Tageszeit};
use crate::welt::Welt;
use crate::out;

/// the GPU's passes of a frame (ms)
#[derive(Clone, Copy, Debug, Default)]
struct Gpu {
    gesamt: f64,
    hoch: f64,
    sicht: f64,
    schatten: f64,
    haupt: f64,
    verdeckung: f64,
    nach: f64,
    /// (S31) the instances the camera's culling found visible (FrameStats::visible)
    sichtbar: u64,
}

impl Gpu {
    fn von(f: &FrameStats) -> Option<Gpu> {
        let s = f.stamps?;
        let gesamt = s[3] - s[0];
        let hoch = s[1] - s[0];
        let sicht = s[2] - s[1];
        let schatten: f64 = f.cascades.iter().map(|c| c[0] + c[1]).sum();
        // (the HDR path of style 1, hdr.rs: phase 1's pass, then the pyramid and phase 2's culling, then phase 2's pass and
        // everything after it up to FXAA in the last stamp; FrameStats::draw holds phase 1's and that last part)
        let nach = f.occlusion[2];
        let haupt = f.draw - nach;
        let verdeckung = f.occlusion[0] + f.occlusion[1];
        Some(Gpu { gesamt, hoch, sicht, schatten, haupt, verdeckung, nach, sichtbar: f.visible })
    }
}

/// (S31) a shown cell for the estimate of the triangles in the camera's view (messung only): per instance its sphere in the
/// world (centre, radius: the mesh's box centre and its farthest corner, as the levels of modeltool --stufen measure it) and
/// its mesh; per mesh its triangles; the levels of the meshes that have them (the cell's .lod file beside it, if any)
struct Zellbild {
    kugeln: Vec<([f64; 3], f64, u32)>,
    dreiecke: Vec<u64>,
    stufen: alloc::collections::BTreeMap<u32, Vec<(Option<u32>, f32)>>,
}

impl Zellbild {
    fn von(c: &game::cells::Cell, ordner: &str) -> Zellbild {
        let o = c.data.origin();
        let mut kugeln = Vec::with_capacity(c.data.instances.len());
        for i in &c.data.instances {
            let Some(m) = c.data.meshes.get(i.mesh as usize) else { continue };
            let (lo, hi) = m.bounds();
            if lo[0] > hi[0] {
                continue;
            }
            let mitte = [0.5 * (lo[0] as f64 + hi[0] as f64), 0.5 * (lo[1] as f64 + hi[1] as f64), 0.5 * (lo[2] as f64 + hi[2] as f64)];
            let r2 = m.positions.iter().map(|p| (0..3).map(|k| (p[k] as f64 - mitte[k]) * (p[k] as f64 - mitte[k])).sum::<f64>()).fold(0.0, f64::max);
            let s = i.scale.iter().fold(0.0f64, |a, &x| a.max(x.abs() as f64));
            let q = physics::Quat::from_f32(i.rot);
            let w = q.rotate(Vec3::new(mitte[0] * i.scale[0] as f64, mitte[1] * i.scale[1] as f64, mitte[2] * i.scale[2] as f64));
            kugeln.push(([o[0] + i.pos[0] + w.x, o[1] + i.pos[1] + w.y, o[2] + i.pos[2] + w.z], physics::math::sqrt(r2) * s, i.mesh));
        }
        let dreiecke = c.data.meshes.iter().map(|m| m.triangles()).collect();
        let mut stufen = alloc::collections::BTreeMap::new();
        if let Some(l) = plat::read_file(&format!("{ordner}/{}", game_render3d::cells::CellLods::path(c.data.id))).and_then(|b| game_render3d::cells::CellLods::decode(&b).ok()) {
            for (m, v) in l.meshes {
                stufen.insert(m, v);
            }
        }
        Zellbild { kugeln, dreiecke, stufen }
    }

    /// the instances in the view (their spheres not wholly outside one of its four sides, not behind the eye) and their
    /// triangles at the level render3d picks (the size: the sphere's radius times fy over its distance)
    fn im_blick(&self, v: &game::camera::View, fov: f64, aspect: f64, bias: f64) -> (u64, u64) {
        let (s, c) = physics::math::sincos(0.5 * fov);
        let (ty, fy) = (s / c, c / s);
        let tx = ty * aspect;
        let (kx, ky) = (physics::math::sqrt(1.0 + tx * tx), physics::math::sqrt(1.0 + ty * ty));
        // (the view's up at right angles to where it looks, as render3d's camera has it)
        let f = v.forward;
        let r = f.cross(Vec3::Y).normalize_or_zero();
        let u = r.cross(f);
        let (mut n, mut t) = (0u64, 0u64);
        for &(m, rad, mesh) in &self.kugeln {
            let d = Vec3::new(m[0], m[1], m[2]) - v.eye;
            let z = d.dot(f);
            if z < -rad {
                continue;
            }
            let (x, y) = (d.dot(r), d.dot(u));
            if x.abs() - z * tx > rad * kx || y.abs() - z * ty > rad * ky {
                continue;
            }
            let mut welche = Some(mesh);
            if let Some(levels) = self.stufen.get(&mesh) {
                let size = rad * fy * bias / d.length().max(1e-30);
                for (lm, below) in levels {
                    if size >= *below as f64 {
                        break;
                    }
                    welche = *lm;
                }
            }
            if let Some(k) = welche {
                n += 1;
                t += self.dreiecke.get(k as usize).copied().unwrap_or(0);
            }
        }
        (n, t)
    }
}

/// (S31) the process's memory: (working set or resident bytes, private or anonymous bytes); (0, 0) where plat cannot tell
fn speicher() -> (u64, u64) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        let (_, ws, private) = plat::win_test_usage();
        (ws, private)
    }
    #[cfg(any(target_arch = "wasm32", target_os = "android"))]
    {
        (0, 0)
    }
}

/// one frame
#[derive(Clone, Debug, Default)]
struct Bild {
    /// the game's tick, the streamer, the scene's prepare, the rest (µs)
    takt: u64,
    strom: u64,
    vorb: u64,
    rest: u64,
    tex: u32,
    zellen: u32,
    ereignisse: u32,
    /// (S31) cells hidden in the frame's events; instances in the scene; the estimate of the instances and triangles in the
    /// camera's view (Zellbild::im_blick: every few frames, else 0)
    versteckt: u32,
    instanzen: u32,
    blick: Option<(u64, u64)>,
    gpu: Option<Gpu>,
    /// what the frame showed (a mark of the play, a view)
    was: String,
}

impl Bild {
    /// the whole frame (ms): CPU and the wait for the GPU, as offscreen they add up
    fn ms(&self) -> f64 {
        (self.takt + self.strom + self.vorb + self.rest) as f64 / 1000.0
    }
    fn cpu(&self) -> f64 {
        (self.takt + self.strom + self.vorb) as f64 / 1000.0
    }
}

/// the q-th share of sorted values (q 0 ..= 1)
fn anteil(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() as f64 * q) as usize).min(s.len() - 1)]
}

/// a part's summary and its slowest frames
fn bericht(name: &str, bilder: &[Bild], langsam: usize) {
    if bilder.is_empty() {
        out(&format!("  {name}: keine Bilder\n"));
        return;
    }
    let reihe = |f: &dyn Fn(&Bild) -> f64| -> (f64, f64, f64, f64) {
        let v: Vec<f64> = bilder.iter().map(f).collect();
        (anteil(&v, 0.5), anteil(&v, 0.95), anteil(&v, 0.99), v.iter().cloned().fold(0.0, f64::max))
    };
    let zeile = |was: &str, r: (f64, f64, f64, f64)| out(&format!("    {was:<26} {:7.2} {:7.2} {:7.2} {:7.2}\n", r.0, r.1, r.2, r.3));
    out(&format!("  {name}: {} Bilder (ms: Median, 95., 99. Perzentil, das langsamste)\n", bilder.len()));
    zeile("Bild (CPU + Warten)", reihe(&|b| b.ms()));
    zeile("CPU", reihe(&|b| b.cpu()));
    zeile("  Takt des Spiels", reihe(&|b| b.takt as f64 / 1000.0));
    zeile("  Streamer", reihe(&|b| b.strom as f64 / 1000.0));
    zeile("  Szene vorbereiten", reihe(&|b| b.vorb as f64 / 1000.0));
    zeile("Aufzeichnen und Warten", reihe(&|b| b.rest as f64 / 1000.0));
    let g: Vec<Gpu> = bilder.iter().filter_map(|b| b.gpu).collect();
    if !g.is_empty() {
        let gr = |f: &dyn Fn(&Gpu) -> f64| -> (f64, f64, f64, f64) {
            let v: Vec<f64> = g.iter().map(f).collect();
            (anteil(&v, 0.5), anteil(&v, 0.95), anteil(&v, 0.99), v.iter().cloned().fold(0.0, f64::max))
        };
        zeile("GPU", gr(&|x| x.gesamt));
        zeile("  Hochladen", gr(&|x| x.hoch));
        zeile("  Sichtbarkeit", gr(&|x| x.sicht));
        zeile("  Schatten (Kaskaden)", gr(&|x| x.schatten));
        zeile("  Hauptdurchgang (Phase 1)", gr(&|x| x.haupt));
        zeile("  Pyramide, Sicht Phase 2", gr(&|x| x.verdeckung));
        zeile("  Phase 2, AO, HDR, FXAA", gr(&|x| x.nach));
    }
    let tex: u32 = bilder.iter().map(|b| b.tex).sum();
    let zellen: u32 = bilder.iter().map(|b| b.zellen).sum();
    let ev: u32 = bilder.iter().map(|b| b.ereignisse).sum();
    out(&format!("    Texturen hoch {tex}, Zellen in die Szene {zellen}, Ereignisse des Streamers {ev}; Bilder über 6,94 ms (144/s): {}, über 16,7 ms: {}\n",
        bilder.iter().filter(|b| b.ms() > 6.944).count(), bilder.iter().filter(|b| b.ms() > 16.667).count()));
    // the GPU by what the frames showed (the play's marks, the views): where its slow frames are
    let mut teile: Vec<(String, Vec<f64>, Vec<f64>)> = Vec::new();
    for b in bilder {
        let Some(x) = b.gpu else { continue };
        let k = b.was.split(" nach ").nth(1).map_or(b.was.clone(), |r| String::from(r.split(',').next().unwrap_or(r)));
        match teile.iter_mut().find(|t| t.0 == k) {
            Some(t) => {
                t.1.push(x.gesamt);
                t.2.push(x.schatten);
            }
            None => teile.push((k, alloc::vec![x.gesamt], alloc::vec![x.schatten])),
        }
    }
    if teile.len() > 1 {
        for (k, v, s) in &teile {
            out(&format!("    GPU {k:<24} {:5} Bilder: Median {:5.2}, 95. Perzentil {:5.2} ms (Schatten {:5.2} / {:5.2}); über 6,94 ms: {}\n", v.len(), anteil(v, 0.5), anteil(v, 0.95), anteil(s, 0.5), anteil(s, 0.95), v.iter().filter(|x| **x > 6.944).count()));
        }
    }
    let mut idx: Vec<usize> = (0..bilder.len()).collect();
    idx.sort_by(|&a, &b| bilder[b].ms().total_cmp(&bilder[a].ms()));
    for &k in idx.iter().take(langsam) {
        let b = &bilder[k];
        let g = b.gpu.unwrap_or_default();
        out(&format!("    langsam: Bild {k:5} {:7.2} ms: Takt {:.2}, Streamer {:.2}, vorbereiten {:.2}, Rest {:.2}; GPU {:.2} (hoch {:.2}, Sicht {:.2}, Schatten {:.2}, Haupt {:.2}, Verdeckung {:.2}, danach {:.2}); Texturen {}, Zellen {}; {}\n",
            b.ms(), b.takt as f64 / 1000.0, b.strom as f64 / 1000.0, b.vorb as f64 / 1000.0, b.rest as f64 / 1000.0, g.gesamt, g.hoch, g.sicht, g.schatten, g.haupt, g.verdeckung, g.nach, b.tex, b.zellen, b.was));
    }
}

/// the GPU's stats of the frames since set_stats(true), in order, onto the frames (one each)
fn gpu_zuordnen(sz: &mut Szene, bilder: &mut [Bild]) {
    let Some(sc) = sz.scene_mut() else { return };
    sc.collect_stats();
    let st = sc.take_stats();
    sc.set_stats(false);
    let (l, m) = (bilder.len(), st.len());
    let n = l.min(m);
    // (the last n: a frame's stats come back when its slot comes round again or at collect_stats)
    for (b, f) in bilder[l - n..].iter_mut().zip(&st[m - n..]) {
        b.gpu = Gpu::von(f);
    }
}

/// the quarter streamed in as in the window, from nothing (see the module header)
fn laden(w: u32, h: u32, budget: bool) -> Result<Vec<Bild>, String> {
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py)")?;
    let welt = Arc::new(Welt::laden(&dir)?);
    let (s, _) = crate::t_spiel::welt_spiel(&welt)?;
    let mut sz = Szene::mit_laden(Some(welt.clone()), s.orte.clone(), None, Loading::Background)?;
    sz.budget = budget;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    let m = Moment::von(&s);
    sz.bild.setzen(&s, &m, &m, 1.0, Gangwerk::default(), &[]);
    sz.bild.zeit = Tageszeit::Morgen;
    if let Some(sc) = sz.scene_mut() {
        sc.set_stats(true);
        let _ = sc.take_stats();
    }
    let fokus = s.orte.start.ort;
    let mut bilder = Vec::new();
    let t0 = plat::time_us();
    let mut fertig = 0;
    while plat::time_us() - t0 < 120_000_000 && bilder.len() < 20_000 {
        let a = plat::time_us();
        let ev = sz.streamen(fokus).len() as u32;
        let strom = plat::time_us() - a;
        let (_, vorb, rest) = off.frame_zeiten(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
        bilder.push(Bild { strom, vorb, rest, tex: sz.stats.textures_up, zellen: sz.stats.cells_up, ereignisse: ev, was: format!("{} Zellen gezeigt, {} warten", sz.stats.cells, sz.stats.waiting), ..Bild::default() });
        // ((before wave 5, S22) every cell the streamer holds around the start: the quarter's four, or part of the town)
        if sz.alles_da(fokus) {
            // (a few frames more: the last textures' copies settle)
            fertig += 1;
            if fertig > 30 {
                break;
            }
        }
    }
    out(&format!("  laden {}: alles da nach {} Bildern, {:.1} s\n", if budget { "mit Budget" } else { "ohne Budget" }, bilder.len(), (plat::time_us() - t0) as f64 / 1e6));
    gpu_zuordnen(&mut sz, &mut bilder);
    Ok(bilder)
}

/// three views of the play, each 240 frames after 60
fn ansichten(st: &mut Studio) -> Vec<(String, Vec<Bild>)> {
    let schritte = ablauf::geschichte(&st.s.orte);
    let mut p = Spieler::neu(schritte);
    let mut gesehen = 0;
    let mut stellen: Vec<(&str, Moment)> = Vec::new();
    while !p.fertig() && st.s.takt < 6 * 3600 {
        let e = p.eingabe(&st.s);
        while gesehen < p.marken.len() {
            let m = p.marken[gesehen].0;
            gesehen += 1;
            if matches!(m, "auftrag" | "drinnen" | "gefahren") {
                stellen.push((m, Moment::von(&st.s)));
            }
        }
        if p.fertig() {
            break;
        }
        st.s.tick(&e);
    }
    let mut alle = Vec::new();
    for (name, m) in stellen {
        st.sz.bild.setzen(&st.s, &m, &m, 1.0, Gangwerk::default(), &[]);
        st.sz.bild.zeit = Tageszeit::Morgen;
        let mut bilder = Vec::new();
        for k in 0..300 {
            if k == 60 {
                if let Some(sc) = st.sz.scene_mut() {
                    sc.set_stats(true);
                    let _ = sc.take_stats();
                }
            }
            let Ok((_, vorb, rest)) = st.off.frame_zeiten(&st.dev, &mut st.sz, false) else { break };
            if k >= 60 {
                bilder.push(Bild { vorb, rest, was: String::from(name), ..Bild::default() });
            }
        }
        gpu_zuordnen(&mut st.sz, &mut bilder);
        alle.push((String::from(name), bilder));
    }
    alle
}

/// the scripted play, a frame per tick
fn spiel(st: &mut Studio) -> Vec<Bild> {
    let schritte = ablauf::geschichte(&st.s.orte);
    let mut p = Spieler::neu(schritte);
    let mut gesehen = 0;
    let mut marke = "start";
    if let Some(sc) = st.sz.scene_mut() {
        sc.set_stats(true);
        let _ = sc.take_stats();
    }
    let mut bilder = Vec::new();
    while !p.fertig() && st.s.takt < 6 * 3600 {
        let e = p.eingabe(&st.s);
        while gesehen < p.marken.len() {
            marke = p.marken[gesehen].0;
            gesehen += 1;
        }
        if p.fertig() {
            break;
        }
        let a = plat::time_us();
        st.s.tick(&e);
        let takt = plat::time_us() - a;
        let a = plat::time_us();
        let ev = st.sz.streamen(st.s.fokus()).len() as u32;
        let strom = plat::time_us() - a;
        st.bild(Tageszeit::Morgen);
        let Ok((_, vorb, rest)) = st.off.frame_zeiten(&st.dev, &mut st.sz, false) else { break };
        bilder.push(Bild { takt, strom, vorb, rest, tex: st.sz.stats.textures_up, zellen: st.sz.stats.cells_up, ereignisse: ev, was: format!("Takt {} nach „{marke}“, {:?}", st.s.takt, st.s.modus), ..Bild::default() });
    }
    gpu_zuordnen(&mut st.sz, &mut bilder);
    bilder
}

/// (before wave 5, S22) the town's route unless --bench-weg: the tram line 240 from the station across the market towards the
/// castle (citymap.jfs, every few of its points up to x = 300)
const WEG: &[[f64; 2]] = &[
    [-700.0, 7.5], [-453.63, 8.1], [-400.89, -1.12], [-363.95, -7.06], [-332.92, -10.16], [-319.0, -11.0], [-191.5, -21.0], [-144.19, -33.06],
    [-112.25, -39.62], [-78.0, -44.31], [-49.59, -45.87], [58.0, -46.0], [100.0, -45.0], [139.61, -56.06], [163.98, -66.98], [185.72, -81.31],
    [203.16, -98.69], [214.92, -118.5], [216.98, -133.5], [213.0, -148.5], [210.0, -168.19], [215.0, -187.38], [228.31, -203.88],
    [250.12, -216.38], [300.12, -237.25],
];

/// a route of points (x, z): the point at the distance s along it (clamped), the direction there
fn auf_weg(weg: &[[f64; 2]], s: f64) -> (Vec3, Vec3) {
    let mut rest = s.max(0.0);
    for w in weg.windows(2) {
        let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let l = physics::math::sqrt(dx * dx + dz * dz);
        if l <= 0.0 {
            continue;
        }
        if rest <= l {
            return (Vec3::new(w[0][0] + dx * rest / l, 0.0, w[0][1] + dz * rest / l), Vec3::new(dx / l, 0.0, dz / l));
        }
        rest -= l;
    }
    let n = weg.len();
    let (a, b) = (weg[n.saturating_sub(2)], weg[n - 1]);
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l = physics::math::sqrt(dx * dx + dz * dz).max(1e-9);
    (Vec3::new(b[0], 0.0, b[1]), Vec3::new(dx / l, 0.0, dz / l))
}

/// the route's length and the distance along it nearest to (x, z)
fn weg_laenge(weg: &[[f64; 2]], x: f64, z: f64) -> (f64, f64) {
    let (mut sum, mut best, mut at) = (0.0, f64::INFINITY, 0.0);
    for w in weg.windows(2) {
        let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let l = physics::math::sqrt(dx * dx + dz * dz);
        let t = if l > 0.0 { (((x - w[0][0]) * dx + (z - w[0][1]) * dz) / (l * l)).clamp(0.0, 1.0) } else { 0.0 };
        let (qx, qz) = (w[0][0] + dx * t - x, w[0][1] + dz * t - z);
        let d = qx * qx + qz * qz;
        if d < best {
            best = d;
            at = sum + t * l;
        }
        sum += l;
    }
    (sum, at)
}

/// (before wave 5, S22) the whole town along a route as in the window (see the module header) -> per part its name and frames
fn stadt(w: u32, h: u32) -> Result<Vec<(String, Vec<Bild>)>, String> {
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py --stadt, game2 --welt build/game2-stadt)")?;
    let welt = Arc::new(Welt::laden(&dir)?);
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    if !welt.ganze_stadt(&orte) {
        out("  stadt: diese Welt ist nur das Marktviertel (die ganze Stadt: welt.py --stadt, game2 --welt build/game2-stadt)\n");
    }
    let weg: Vec<[f64; 2]> = match crate::arg("--bench-weg") {
        Some(t) => t.split(';').filter_map(|p| {
            let v: Vec<f64> = p.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (v.len() == 2).then(|| [v[0], v[1]])
        }).collect(),
        None => WEG.to_vec(),
    };
    if weg.len() < 2 {
        return Err(String::from("--bench-weg: mindestens zwei Punkte X,Z;X,Z"));
    }
    // (the walk: the 135 m of the route up to the market's west side, -319, -11: from the cell west of it into the market's)
    let (len, markt) = weg_laenge(&weg, -319.0, -11.0);
    let teile = [("gehen", 1.5, 1.7, (markt - 135.0).max(0.0), markt), ("fahren", 12.0, 2.2, 0.0, len), ("fliegen", 30.0, 60.0, 0.0, len)];
    let dev = device()?;
    let mut alle = Vec::new();
    for (name, v, hoch, s0, s1) in teile {
        let mut sz = Szene::mit_laden(Some(welt.clone()), orte.clone(), None, Loading::Background)?;
        sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
        sz.bild.figur = None;
        sz.bild.zeit = Tageszeit::Morgen;
        let blick = |s: f64| -> game::camera::View {
            let (p, d) = auf_weg(&weg, s);
            let (q, _) = auf_weg(&weg, s + 30.0);
            let eye = p + Vec3::new(0.0, hoch, 0.0);
            let ziel = if (q - p).length() > 1.0 { q } else { p + d * 30.0 };
            let ziel = ziel + Vec3::new(0.0, if hoch > 10.0 { hoch * 0.55 } else { hoch * 0.8 }, 0.0);
            // ((S31) up at right angles to the view, as render3d wants it: with the world's up the flight's view 40 degrees
            // down was drawn nearly level, as bilder.rs found for its pictures)
            let forward = (ziel - eye).normalize_or_zero();
            let rechts = forward.cross(Vec3::Y).normalize_or_zero();
            game::camera::View { eye, forward, up: if rechts == Vec3::ZERO { Vec3::Y } else { rechts.cross(forward) } }
        };
        // the cells around the start first, not counted ((S31) each cell for the estimate of what is in view as it is shown,
        // before its meshes leave the CPU)
        let p0 = auf_weg(&weg, s0).0;
        sz.bild.ansicht = blick(s0);
        let t0 = plat::time_us();
        let mut fertig = 0;
        let mut zbild: alloc::collections::BTreeMap<game::cells::CellId, Zellbild> = alloc::collections::BTreeMap::new();
        let zordner = welt.zellen();
        while plat::time_us() - t0 < 180_000_000 {
            for e in sz.streamen(p0) {
                match e {
                    game::cells::CellEvent::Show(id) => {
                        if let Some(c) = sz.streamer.as_ref().and_then(|st| st.cell(id)) {
                            zbild.insert(id, Zellbild::von(c, &zordner));
                        }
                    }
                    game::cells::CellEvent::Hide(id) => {
                        zbild.remove(&id);
                    }
                    game::cells::CellEvent::Failed(..) => {}
                }
            }
            off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            if sz.bereit(p0, 250.0) && sz.stats.waiting == 0 {
                fertig += 1;
                if fertig > 30 {
                    break;
                }
            }
        }
        out(&format!("  stadt {name}: die Zellen um den Anfang in {:.1} s ({} gezeigt)\n", (plat::time_us() - t0) as f64 / 1e6, sz.stats.cells));
        if let Some(sc) = sz.scene_mut() {
            sc.set_stats(true);
            let _ = sc.take_stats();
        }
        let n = ((s1 - s0) / v * 60.0) as usize;
        let mut bilder = Vec::with_capacity(n);
        let (mut mem, mut gpu_b, mut live_max, mut gezeigt, mut versteckt, mut warten, mut fehl) = (0u64, 0u64, 0usize, 0u32, 0u32, 0u32, 0u32);
        // ((S31) the process's memory at most, the GPU's bytes at most: textures, the meshes' pools in use and their room; the
        // cells for the estimate of what is in view, made when they are shown)
        let (mut ram_ws, mut ram_priv, mut gpu_tex, mut gpu_mesh, mut gpu_raum) = (0u64, 0u64, 0u64, 0u64, 0u64);
        for k in 0..n {
            let s = s0 + v * k as f64 / 60.0;
            let p = auf_weg(&weg, s).0;
            sz.bild.ansicht = blick(s);
            let a = plat::time_us();
            let ev = sz.streamen(p);
            let strom = plat::time_us() - a;
            let mut hid = 0;
            for e in &ev {
                match e {
                    game::cells::CellEvent::Show(id) => {
                        gezeigt += 1;
                        if let Some(c) = sz.streamer.as_ref().and_then(|st| st.cell(*id)) {
                            zbild.insert(*id, Zellbild::von(c, &zordner));
                        }
                    }
                    game::cells::CellEvent::Hide(id) => {
                        versteckt += 1;
                        hid += 1;
                        zbild.remove(id);
                    }
                    game::cells::CellEvent::Failed(id, why) => {
                        fehl += 1;
                        out(&format!("  Zelle {id:?}: {why}\n"));
                    }
                }
            }
            let (_, vorb, rest) = off.frame_zeiten(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            // (the window holds its tick while a cell within 40 m of the figure is not shown: app.rs)
            if !sz.bereit(p, 40.0) {
                warten += 1;
            }
            // ((S31) every 6th frame what is in view, outside the frame's times)
            let im = (k % 6 == 0).then(|| {
                let (mut a, mut b) = (0u64, 0u64);
                for (id, z) in &zbild {
                    if sz.gezeigt(*id) {
                        let (x, y) = z.im_blick(&sz.bild.ansicht, sz.bild.fov, w as f64 / h as f64, crate::szene::stufen_faktor() as f64);
                        a += x;
                        b += y;
                    }
                }
                (a, b)
            });
            bilder.push(Bild { strom, vorb, rest, tex: sz.stats.textures_up, zellen: sz.stats.cells_up, ereignisse: ev.len() as u32, versteckt: hid, instanzen: sz.instanzen(), blick: im,
                               was: format!("{s:.0} m bei {:.0}, {:.0}, {} Zellen gezeigt, {} warten, nach {name}", p.x, p.z, sz.stats.cells, sz.stats.waiting), ..Bild::default() });
            if k % 30 == 0 || !ev.is_empty() {
                if let Some(st) = sz.streamer.as_ref() {
                    let live = st.live();
                    live_max = live_max.max(live.len());
                    let cells: Vec<&game::cells::Cell> = live.iter().filter_map(|id| st.cell(*id)).collect();
                    mem = mem.max(cells.iter().map(|c| c.memory_bytes() as u64).sum());
                }
                let (ws, pr) = speicher();
                ram_ws = ram_ws.max(ws);
                ram_priv = ram_priv.max(pr);
                let (t, m, r) = sz.gpu_speicher();
                gpu_tex = gpu_tex.max(t);
                gpu_mesh = gpu_mesh.max(m);
                gpu_raum = gpu_raum.max(r);
                gpu_b = gpu_mesh;
            }
        }
        gpu_zuordnen(&mut sz, &mut bilder);
        out(&format!("  stadt {name}: {:.0} m mit {v} m/s, {hoch} m hoch: {gezeigt} Zellen gezeigt, {versteckt} versteckt, {fehl} fehlgeschlagen; höchstens {live_max} Zellen geladen, ihr Speicher (Cell::memory_bytes) höchstens {:.0} MB, ihre Ecken und Indizes auf der GPU höchstens {:.0} MB; Bilder, in denen eine Zelle bis 40 m fehlte (das Fenster hielte den Takt an): {warten}\n",
            s1 - s0, mem as f64 / 1e6, gpu_b as f64 / 1e6));
        out(&format!("  stadt {name}: der Prozess höchstens {:.0} MB privat ({:.0} MB im Arbeitsspeicher); die GPU höchstens {:.0} MB Texturen, {:.0} MB Meshes ({:.0} MB Platz in den Pools)\n",
            ram_priv as f64 / 1e6, ram_ws as f64 / 1e6, gpu_tex as f64 / 1e6, gpu_mesh as f64 / 1e6, gpu_raum as f64 / 1e6));
        alle.push((format!("stadt {name}"), bilder));
    }
    Ok(alle)
}

/// (S31) a part's instances and triangles (in the scene, visible, in view) and its frames where cells came and went
fn bericht_stadt(name: &str, bilder: &[Bild]) {
    if bilder.is_empty() {
        return;
    }
    let z = |v: &mut Vec<f64>| -> (f64, f64, f64) {
        v.sort_by(|a, b| a.total_cmp(b));
        if v.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        (v[v.len() / 2], v[((v.len() as f64 * 0.99) as usize).min(v.len() - 1)], v[v.len() - 1])
    };
    let mut inst: Vec<f64> = bilder.iter().map(|b| b.instanzen as f64).collect();
    let mut sicht: Vec<f64> = bilder.iter().filter_map(|b| b.gpu.map(|g| g.sichtbar as f64)).collect();
    let mut bi: Vec<f64> = bilder.iter().filter_map(|b| b.blick.map(|x| x.0 as f64)).collect();
    let mut bt: Vec<f64> = bilder.iter().filter_map(|b| b.blick.map(|x| x.1 as f64)).collect();
    let (a, b, c, d) = (z(&mut inst), z(&mut sicht), z(&mut bi), z(&mut bt));
    out(&format!("    Instanzen in der Szene: Median {:.0}, 99 % {:.0}, höchstens {:.0}; sichtbar (GPU): {:.0} / {:.0} / {:.0}; im Blick (geschätzt): {:.0} / {:.0} / {:.0}; Dreiecke im Blick (geschätzt, mit Stufen): {:.0} / {:.0} / {:.0}\n",
        a.0, a.1, a.2, b.0, b.1, b.2, c.0, c.1, c.2, d.0, d.1, d.2));
    let teil = |f: &dyn Fn(&Bild) -> bool| -> (usize, f64, f64, f64, f64, usize) {
        let v: Vec<&Bild> = bilder.iter().filter(|b| f(b)).collect();
        let mx = |g: &dyn Fn(&Bild) -> f64| v.iter().map(|b| g(b)).fold(0.0, f64::max);
        (v.len(), mx(&|b| b.ms()), mx(&|b| b.strom as f64 / 1000.0), mx(&|b| b.vorb as f64 / 1000.0), mx(&|b| b.rest as f64 / 1000.0), v.iter().filter(|b| b.ms() > 33.333).count())
    };
    for (was, t) in [("mit Zellen in die Szene", teil(&|b| b.zellen > 0)), ("mit verworfenen Zellen", teil(&|b| b.versteckt > 0)), ("ohne beides", teil(&|b| b.zellen == 0 && b.versteckt == 0))] {
        out(&format!("    {name}, Bilder {was}: {}, höchstens {:.2} ms (Streamer {:.2}, vorbereiten {:.2}, Aufzeichnen und Warten {:.2}); über 33,3 ms: {}\n", t.0, t.1, t.2, t.3, t.4, t.5));
    }
}

/// (S32) the side of the squares the pop check looks at (pixels)
const FLECK: usize = 12;

/// (S32) the largest patch of squares (FLECK x FLECK pixels) that differ by more than 24 in at least half of their pixels,
/// squares side by side together -> (its squares, its box in pixels x0, y0, x1, y1)
fn fleck(a: &[u8], b: &[u8], w: usize, h: usize) -> (usize, [usize; 4]) {
    let (bw, bh) = (w / FLECK, h / FLECK);
    let mut zahl = alloc::vec![0u16; bw * bh];
    for (i, (p, q)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
        let (x, y) = ((i % w) / FLECK, (i / w) / FLECK);
        if x < bw && y < bh && (0..3).any(|c| (p[c] as i32 - q[c] as i32).abs() > 24) {
            zahl[y * bw + x] += 1;
        }
    }
    let voll = (FLECK * FLECK / 2) as u16;
    let mut best = (0usize, [0usize; 4]);
    let mut stapel: Vec<usize> = Vec::new();
    for k in 0..bw * bh {
        if zahl[k] < voll {
            continue;
        }
        let (mut n, mut box4) = (0usize, [usize::MAX, usize::MAX, 0, 0]);
        zahl[k] = 0;
        stapel.push(k);
        while let Some(j) = stapel.pop() {
            let (x, y) = (j % bw, j / bw);
            n += 1;
            box4 = [box4[0].min(x * FLECK), box4[1].min(y * FLECK), box4[2].max((x + 1) * FLECK), box4[3].max((y + 1) * FLECK)];
            let mut dazu = |m: usize, s: &mut Vec<usize>| {
                if zahl[m] >= voll {
                    zahl[m] = 0;
                    s.push(m);
                }
            };
            if x > 0 {
                dazu(j - 1, &mut stapel);
            }
            if x + 1 < bw {
                dazu(j + 1, &mut stapel);
            }
            if y > 0 {
                dazu(j - bw, &mut stapel);
            }
            if y + 1 < bh {
                dazu(j + bw, &mut stapel);
            }
        }
        if n > best.0 {
            best = (n, box4);
        }
    }
    best
}

/// (S32) a patch of two pictures: 240 x 120 pixels about the box, four times enlarged, `a` above `b`, a white line between
fn ausschnitt(a: &[u8], b: &[u8], w: usize, h: usize, kasten: [usize; 4]) -> (Vec<u8>, usize, usize) {
    let (cw, ch, f) = (240usize.min(w), 120usize.min(h), 4usize);
    let x0 = ((kasten[0] + kasten[2]) / 2).saturating_sub(cw / 2).min(w - cw);
    let y0 = ((kasten[1] + kasten[3]) / 2).saturating_sub(ch / 2).min(h - ch);
    let (ow, oh) = (cw * f, ch * f * 2 + 4);
    let mut o = alloc::vec![255u8; ow * oh * 4];
    for (k, img) in [a, b].iter().enumerate() {
        for y in 0..ch * f {
            for x in 0..ow {
                let s = ((y0 + y / f) * w + x0 + x / f) * 4;
                let d = ((k * (ch * f + 4) + y) * ow + x) * 4;
                o[d..d + 4].copy_from_slice(&img[s..s + 4]);
            }
        }
    }
    (o, ow, oh)
}

/// (S32) a patch found on the way: squares, metres along the way, its box, the two pictures (--bench-bilder)
type Fund = (usize, f64, [usize; 4], Option<(Vec<u8>, usize, usize)>);

/// (S31) the walk of the part stadt with the levels of detail and without them, frame by frame, in one scene (the levels'
/// bias set to 1 and to 1e6 in turn: then no level ever shows; a fixed exposure, so the two pictures of a place differ only
/// by the levels): per place how many pixels the levels change (by more than 8 and 24 of 255), and per step how much more the
/// picture changes from one frame to the next with the levels than without (a level that pops shows as a jump there); the
/// worst places' pictures into --bench-bilder DIR (stufen_K_mit.png, _ohne.png, _unterschied.png: red over 24)
fn stufen(w: u32, h: u32) -> Result<(), String> {
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt")?;
    let welt = Arc::new(Welt::laden(&dir)?);
    if !welt.stufen {
        return Err(String::from("diese Welt hat keine Detailstufen (welt.py backt sie)"));
    }
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let (len, markt) = weg_laenge(WEG, -319.0, -11.0);
    let _ = len;
    let (s0, s1) = ((markt - 135.0).max(0.0), markt);
    let dev = device()?;
    let mut sz = Szene::mit_laden(Some(welt.clone()), orte.clone(), None, Loading::Frames { budget_us: 40_000 })?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    sz.bild.figur = None;
    sz.bild.zeit = Tageszeit::Morgen;
    let blick = |s: f64| -> game::camera::View {
        let (p, d) = auf_weg(WEG, s);
        let (q, _) = auf_weg(WEG, s + 30.0);
        let eye = p + Vec3::new(0.0, 1.7, 0.0);
        let ziel = (if (q - p).length() > 1.0 { q } else { p + d * 30.0 }) + Vec3::new(0.0, 1.36, 0.0);
        let forward = (ziel - eye).normalize_or_zero();
        let rechts = forward.cross(Vec3::Y).normalize_or_zero();
        game::camera::View { eye, forward, up: rechts.cross(forward) }
    };
    // the cells around the start, every one in the scene
    sz.bild.ansicht = blick(s0);
    for _ in 0..3000 {
        sz.streamen(auf_weg(WEG, s0).0);
        off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
        if sz.alles_da(auf_weg(WEG, s0).0) {
            break;
        }
    }
    // a fixed exposure for both pictures of a place (the automatic one follows the frames)
    let bias = crate::szene::stufen_faktor();
    if let Some(sc) = sz.scene_mut() {
        sc.set_auto_exposure(None).map_err(|e| format!("{e}"))?;
        sc.set_exposure(1.2);
    }
    let bilder_dir = crate::arg("--bench-bilder");
    let schritt = 2usize;
    let n = ((s1 - s0) / 1.5 * 60.0) as usize / schritt;
    let px = (w * h) as f64;
    let zaehle = |a: &[u8], b: &[u8], grenze: i32| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| (0..3).any(|c| (p[c] as i32 - q[c] as i32).abs() > grenze)).count();
    let (mut vorher_mit, mut vorher_ohne): (Option<Vec<u8>>, Option<Vec<u8>>) = (None, None);
    let mut orte_diff: Vec<(f64, usize, usize, f64)> = Vec::new();
    let mut spruenge: Vec<(f64, i64)> = Vec::new();
    let mut schlimmste: Vec<(usize, f64, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut funde: Vec<Fund> = Vec::new();
    let mut mit_fleck = 0usize;
    for k in 0..n {
        let s = s0 + 1.5 * (k * schritt) as f64 / 60.0;
        let p = auf_weg(WEG, s).0;
        sz.bild.ansicht = blick(s);
        for _ in 0..schritt {
            sz.streamen(p);
        }
        let mut bild = |b: f32, sz: &mut Szene| -> Result<Vec<u8>, String> {
            if let Some(sc) = sz.scene_mut() {
                sc.set_lod_bias(b);
            }
            off.frame(&dev, sz, true).map_err(|e| format!("{e}"))?.ok_or_else(|| String::from("kein Bild"))
        };
        let mit = bild(bias, &mut sz)?;
        let ohne = bild(1.0e6, &mut sz)?;
        let (d8, d24) = (zaehle(&mit, &ohne, 8), zaehle(&mit, &ohne, 24));
        orte_diff.push((s, d8, d24, 0.0));
        if let (Some(a), Some(b)) = (&vorher_mit, &vorher_ohne) {
            spruenge.push((s, zaehle(a, &mit, 24) as i64 - zaehle(b, &ohne, 24) as i64));
        }
        // ((S32) the place's largest patch; of those that overlap within 3 m of the way the largest stays)
        let (n24, kasten) = fleck(&mit, &ohne, w as usize, h as usize);
        if n24 > 0 {
            mit_fleck += 1;
            let nah = |f: &Fund| (f.1 - s).abs() < 3.0 && f.2[0] < kasten[2] + 60 && kasten[0] < f.2[2] + 60 && f.2[1] < kasten[3] + 60 && kasten[1] < f.2[3] + 60;
            if !funde.iter().any(|f| nah(f) && f.0 >= n24) && (funde.len() < 8 || funde.iter().any(|f| f.0 < n24)) {
                funde.retain(|f| !nah(f));
                funde.push((n24, s, kasten, bilder_dir.is_some().then(|| ausschnitt(&mit, &ohne, w as usize, h as usize, kasten))));
                funde.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
                funde.truncate(8);
            }
        }
        if bilder_dir.is_some() {
            schlimmste.push((d24, s, mit.clone(), ohne.clone()));
            schlimmste.sort_by(|a, b| b.0.cmp(&a.0));
            schlimmste.truncate(3);
        }
        vorher_mit = Some(mit);
        vorher_ohne = Some(ohne);
    }
    let mut d8: Vec<f64> = orte_diff.iter().map(|x| x.1 as f64 / px * 100.0).collect();
    let mut d24: Vec<f64> = orte_diff.iter().map(|x| x.2 as f64 / px * 100.0).collect();
    d8.sort_by(|a, b| a.total_cmp(b));
    d24.sort_by(|a, b| a.total_cmp(b));
    let q = |v: &[f64], f: f64| v.get(((v.len() as f64 * f) as usize).min(v.len().saturating_sub(1))).copied().unwrap_or(0.0);
    out(&format!("  stufen: {} Orte der Strecke von {:.0} m (gehen), Faktor der Stufen {bias}; die Stufen ändern Pixel um mehr als 8: Median {:.3} %, 95 % {:.3} %, höchstens {:.3} %; um mehr als 24: {:.3} / {:.3} / {:.3} %\n",
        orte_diff.len(), s1 - s0, q(&d8, 0.5), q(&d8, 0.95), q(&d8, 1.0), q(&d24, 0.5), q(&d24, 0.95), q(&d24, 1.0)));
    let mut sp: Vec<i64> = spruenge.iter().map(|x| x.1).collect();
    sp.sort();
    let most = spruenge.iter().max_by_key(|x| x.1).copied().unwrap_or((0.0, 0));
    out(&format!("  stufen: von einem Bild zum nächsten ({} cm) ändern mit Stufen mehr Pixel um mehr als 24 als ohne: Median {}, 99 % {}, höchstens {} ({:.3} % des Bilds, bei {:.0} m)\n",
        (1.5 * schritt as f64 / 60.0 * 100.0) as i64, sp.get(sp.len() / 2).copied().unwrap_or(0), sp.get(sp.len() * 99 / 100).copied().unwrap_or(0), most.1, most.1 as f64 / px * 100.0, most.0));
    out(&format!("  stufen: Flecken (Quadrate von {FLECK} x {FLECK} Pixeln, mindestens zur Hälfte um mehr als 24 anders) an {mit_fleck} von {} Orten; die größten: {}\n", orte_diff.len(),
        if funde.is_empty() { String::from("keine") } else { funde.iter().map(|f| format!("{} Quadrate bei {:.0} m ({},{} bis {},{})", f.0, f.1, f.2[0], f.2[1], f.2[2], f.2[3])).collect::<Vec<_>>().join(", ") }));
    if let Some(d) = bilder_dir {
        let d = String::from(d.trim_end_matches(['/', '\\']));
        for (k, (n, s, _, bild)) in funde.iter().enumerate() {
            let Some((px, bw, bh)) = bild else { continue };
            let path = format!("{d}/flecken_{}.png", k + 1);
            let ok = plat::write_file(&path, &img_png::encode(px, *bw, *bh, bw * 4, false));
            out(&format!("  {} {path} ({s:.0} m, {n} Quadrate; oben mit Stufen, unten ohne)\n", if ok { "ok  " } else { "FEHLER" }));
        }
        for (k, (n24, s, mit, ohne)) in schlimmste.iter().enumerate() {
            let mut vis = ohne.clone();
            for (pv, (a, b)) in vis.chunks_exact_mut(4).zip(mit.chunks_exact(4).zip(ohne.chunks_exact(4))) {
                if (0..3).any(|c| (a[c] as i32 - b[c] as i32).abs() > 24) {
                    pv.copy_from_slice(&[255, 0, 0, 255]);
                }
            }
            for (name, img) in [("mit", mit), ("ohne", ohne), ("unterschied", &vis)] {
                let path = format!("{d}/stufen_{}_{name}.png", k + 1);
                let ok = plat::write_file(&path, &img_png::encode(img, w as usize, h as usize, w as usize * 4, false));
                out(&format!("  {} {path} ({s:.0} m, {n24} Pixel um mehr als 24)\n", if ok { "ok  " } else { "FEHLER" }));
            }
        }
    }
    Ok(())
}

/// a variant of the picture's settings for the comparison
type Variante = (&'static str, fn(&mut render3d::Scene, &render3d::Quality));

fn v_einstellungen(s: &mut render3d::Scene, q: &render3d::Quality) {
    let _ = crate::szene::einstellen(s, q, &crate::szene::licht(Tageszeit::Morgen));
}

fn v_ohne_werfer(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_einstellungen(s, q);
    s.set_shadow_casters(false);
}

fn v_ao_voll(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_einstellungen(s, q);
    let ao = q.ao.map(|mut a| {
        a.radius = 1.2;
        a.strength = 1.3;
        a.half = !crate::szene::ao_halb();
        a
    });
    let _ = s.set_ao(ao.as_ref());
}

fn v_drei_kaskaden(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_einstellungen(s, q);
    let base = q.shadows.unwrap_or(render3d::Shadows::for_level(gpu::Level::Voll));
    let _ = s.set_shadows(Some(&render3d::Shadows { cascades: 3, distance: 60.0, split: 0.75, reach: 120.0, ..base }));
}

/// the scripted play's pictures replayed under the variants (see the module header)
fn vergleich(st: &mut Studio) {
    let varianten: [Variante; 4] = [("wie Welle 4a: ohne Werfer-Test", v_ohne_werfer), ("szene.rs: mit Werfer-Test", v_einstellungen), (if crate::szene::ao_halb() { "AO in voller Auflösung (bis S19)" } else { "AO in halber Auflösung" }, v_ao_voll), ("drei Kaskaden statt vier", v_drei_kaskaden)];
    // the pictures: every third tick of the play
    let schritte = ablauf::geschichte(&st.s.orte);
    let mut p = Spieler::neu(schritte);
    let mut bilder: Vec<(Moment, Gangwerk)> = Vec::new();
    let g = st.sz.gang_takt().clone();
    let mut gang = Gangwerk::default();
    let mut marken: Vec<(&str, usize)> = Vec::new();
    let mut gesehen = 0;
    while !p.fertig() && st.s.takt < 6 * 3600 {
        let e = p.eingabe(&st.s);
        while gesehen < p.marken.len() {
            marken.push((p.marken[gesehen].0, bilder.len()));
            gesehen += 1;
        }
        if p.fertig() {
            break;
        }
        st.s.tick(&e);
        gang.step(&g, if st.s.modus == game2_core::spiel::Modus::ZuFuss { st.s.tempo() } else { 0.0 }, game2_core::spiel::DT);
        if st.s.takt % 3 == 0 {
            bilder.push((Moment::von(&st.s), gang));
        }
    }
    let mut zeiten: Vec<Vec<Gpu>> = alloc::vec![Vec::new(); varianten.len()];
    let q = st.sz.quality().unwrap_or(render3d::Quality::for_class(render3d::GpuClass::High, gpu::Level::Voll));
    for block in bilder.chunks(30) {
        for (k, (_, f)) in varianten.iter().enumerate() {
            if let Some(sc) = st.sz.scene_mut() {
                f(sc, &q);
            }
            // (two frames to settle a changed setting, not counted)
            for (m, gw) in block.iter().take(2) {
                st.sz.bild.setzen(&st.s, m, m, 1.0, *gw, &[]);
                let _ = st.off.frame(&st.dev, &mut st.sz, false);
            }
            if let Some(sc) = st.sz.scene_mut() {
                sc.set_stats(true);
                let _ = sc.take_stats();
            }
            let mut b = Vec::new();
            for (m, gw) in block {
                st.sz.bild.setzen(&st.s, m, m, 1.0, *gw, &[]);
                if st.off.frame(&st.dev, &mut st.sz, false).is_ok() {
                    b.push(Bild::default());
                }
            }
            gpu_zuordnen(&mut st.sz, &mut b);
            zeiten[k].extend(b.iter().filter_map(|x| x.gpu));
        }
    }
    // the pictures for the eye: each variant at three places of the play (12 frames each: the exposure settles)
    if let Some(dir) = crate::arg("--bench-bilder") {
        let dir = String::from(dir.trim_end_matches(['/', '\\']));
        let bei = |m: &str| marken.iter().find(|x| x.0 == m).map(|x| x.1);
        // (the lane: a third of the way from the creditor to the car's door before its end, walking into the lane)
        let gasse = bei("schulden").zip(bei("auto")).map(|(a, b)| (a + 2 * b) / 3);
        for (k, name) in [(bei("auftrag"), "markt"), (bei("drinnen"), "werkstatt"), (gasse, "gasse")] {
            let Some(k) = k else { continue };
            let Some((m, gw)) = bilder.get(k.min(bilder.len().saturating_sub(1))).copied() else { continue };
            for (v, (vname, f)) in varianten.iter().enumerate() {
                if let Some(sc) = st.sz.scene_mut() {
                    f(sc, &q);
                }
                st.sz.bild.setzen(&st.s, &m, &m, 1.0, gw, &[]);
                for _ in 0..12 {
                    let _ = st.off.frame(&st.dev, &mut st.sz, false);
                }
                if let Ok(Some(img)) = st.off.frame(&st.dev, &mut st.sz, true) {
                    let path = format!("{dir}/vergleich_{name}_{v}.png");
                    let ok = plat::write_file(&path, &img_png::encode(&img, st.off.w as usize, st.off.h as usize, st.off.w as usize * 4, false));
                    out(&format!("  {} {path} ({vname})\n", if ok { "ok  " } else { "FEHLER" }));
                }
            }
        }
    }
    if let Some(sc) = st.sz.scene_mut() {
        v_einstellungen(sc, &q);
    }
    out(&format!("  vergleich: {} Bilder des gespielten Skripts (jeder dritte Takt), die Varianten abwechselnd in Blöcken von 30 (ms der GPU: Median, 95. Perzentil; Schatten; über 6,94 ms)\n", bilder.len()));
    for ((name, _), z) in varianten.iter().zip(&zeiten) {
        let ges: Vec<f64> = z.iter().map(|x| x.gesamt).collect();
        let sch: Vec<f64> = z.iter().map(|x| x.schatten).collect();
        let nach: Vec<f64> = z.iter().map(|x| x.nach).collect();
        out(&format!("    {name:<34} {:5.2} {:5.2}   Schatten {:5.2} {:5.2}   Phase 2 bis FXAA {:5.2} {:5.2}   über 6,94 ms {:4} von {}\n",
            anteil(&ges, 0.5), anteil(&ges, 0.95), anteil(&sch, 0.5), anteil(&sch, 0.95), anteil(&nach, 0.5), anteil(&nach, 0.95), ges.iter().filter(|x| **x > 6.944).count(), ges.len()));
    }
}

pub fn bench() -> i32 {
    let (w, h) = aufloesung();
    let teil = crate::arg("--bench-teil").unwrap_or_default();
    let mit = |t: &str| teil.is_empty() || teil == t;
    out(&format!("  Messung: {w} x {h}, Morgen, je Bild bis die GPU fertig ist (CPU und GPU addiert)\n"));
    // ((S31) the levels of detail against none along the walk: only by name)
    if teil == "stufen" {
        return match stufen(w, h) {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("game2 --bench: {e}\n"));
                1
            }
        };
    }
    // ((wave 5) the tram and the traffic with and without: only by name)
    if teil == "verkehr" {
        return match crate::bilder_verkehr::messen() {
            Ok(()) => 0,
            Err(e) => {
                out(&format!("game2 --bench: {e}\n"));
                1
            }
        };
    }
    // ((before wave 5, S22) the whole town along a route: only by name)
    if teil == "stadt" {
        return match stadt(w, h) {
            Ok(teile) => {
                for (name, b) in teile {
                    bericht(&name, &b, 8);
                    bericht_stadt(&name, &b);
                }
                0
            }
            Err(e) => {
                out(&format!("game2 --bench: {e}\n"));
                1
            }
        };
    }
    if mit("laden") {
        for budget in [true, false] {
            match laden(w, h, budget) {
                Ok(b) => bericht(if budget { "laden mit Budget" } else { "laden ohne Budget (wie Welle 4a)" }, &b, 6),
                Err(e) => {
                    out(&format!("game2 --bench: {e}\n"));
                    return 1;
                }
            }
        }
    }
    if mit("ansichten") || mit("spiel") || teil == "vergleich" {
        let mut st = match Studio::neu(w, h) {
            Ok(s) => s,
            Err(e) => {
                out(&format!("game2 --bench: {e}\n"));
                return 1;
            }
        };
        if let Some(q) = st.sz.quality() {
            out(&format!("  Klasse {:?}, {} Instanzen\n", q.class, st.sz.instanzen()));
        }
        if mit("ansichten") {
            for (name, b) in ansichten(&mut st) {
                bericht(&format!("Ansicht {name}"), &b, 2);
            }
        }
        if teil == "vergleich" {
            vergleich(&mut st);
            return 0;
        }
        if mit("spiel") {
            // (a new game: the views' run played it to its end)
            let Some(welt) = st.sz.welt.clone() else { return 1 };
            match crate::t_spiel::welt_spiel(&welt) {
                Ok((s, _)) => {
                    st.s = s;
                    st.vorher = Moment::von(&st.s);
                    st.gang = Gangwerk::default();
                }
                Err(e) => {
                    out(&format!("game2 --bench: {e}\n"));
                    return 1;
                }
            }
            let b = spiel(&mut st);
            bericht("das gespielte Skript", &b, 10);
        }
    }
    0
}

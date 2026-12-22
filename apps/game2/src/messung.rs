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
//                build/game2-stadt, welt.py --stadt) streamed as in the window (threads, the textures' and meshes' budgets):
//                standing at the market and turning round once (10 s), then along a route at a walker's (1.5 m/s, 1.7 m up, 135 m)
//                and a car's pace (12 m/s, 2.2 m up, the whole route), looking 30 m ahead: the frames as above, what came and
//                went, the process's memory and the GPU's at most, the instances in the scene and those the GPU found visible, the
//                worst frames that put near pieces into the scene and that dropped some.  ((foundation round) in the whole town with
//                its life: people, traffic and the tram around the eye, a tick a frame; --ohne-leben without it.)  The route: the tram line from the
//                station across the market to the castle (citymap.jfs, line 240), or --bench-weg "X,Z;X,Z;...".  --nur stehen,
//                gehen,fahren: some of them
//
//   horizont     (foundation round, S35; --bench-teil horizont, not in the default run) what one sees when a near piece and its
//                stand-in change places: along the walk and the drive, every time some did so in view, the picture before and after
//                with nothing else changed (a fixed exposure): the pixels that differ by more than 8 and 24 of 255, the largest
//                patch of squares of 12 x 12 pixels at least half changed; --bench-bilder DIR: the worst places, before above,
//                after below, four times enlarged
//
//   verkehr      (wave 5; --bench-teil verkehr, not in the default run, the whole town) the market, the Bahnhofstraße and the Hohe Straße
//                with and without the tram and the traffic in the picture, the tick with and without them (bilder_verkehr.rs)
//   luft         (engine wave 1; --bench-teil luft, not in the default run) as vergleich: the air, without it, without its clouds, its
//                fog, the class Medium's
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
    /// (S35) of it, each cascade's culling and pass
    kaskaden: [f64; 4],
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
        let kaskaden = f.cascades.map(|c| c[0] + c[1]);
        let schatten: f64 = kaskaden.iter().sum();
        // (the HDR path of style 1, hdr.rs: phase 1's pass, then the pyramid and phase 2's culling, then phase 2's pass and
        // everything after it up to FXAA in the last stamp; FrameStats::draw holds phase 1's and that last part)
        let nach = f.occlusion[2];
        let haupt = f.draw - nach;
        let verdeckung = f.occlusion[0] + f.occlusion[1];
        Some(Gpu { gesamt, hoch, sicht, schatten, kaskaden, haupt, verdeckung, nach, sichtbar: f.visible })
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
    /// (S31) near pieces dropped in the frame's events; instances in the scene
    versteckt: u32,
    instanzen: u32,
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
        for k in 0..4 {
            zeile(&format!("    Kaskade {}", k + 1), gr(&|x| x.kaskaden[k]));
        }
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

/// (ledger.rs) the passes of the last frames, from the scene's stats
pub fn ein_bild(sz: &mut Szene) {
    ein_bild_von(sz, "ein Bild am Markt");
}

pub fn ein_bild_von(sz: &mut Szene, was: &str) {
    let Some(sc) = sz.scene_mut() else { return };
    sc.collect_stats();
    let g: Vec<Gpu> = sc.take_stats().iter().filter_map(Gpu::von).collect();
    sc.set_stats(false);
    let m = |f: &dyn Fn(&Gpu) -> f64| anteil(&g.iter().map(f).collect::<Vec<f64>>(), 0.5);
    out(&format!("  {was} (GPU, Median von {}): {:.2} ms: hochladen {:.2}, Sicht {:.2}, Schatten {:.2}, Hauptdurchgang {:.2}, Verdeckung {:.2}, danach {:.2}; {:.0} Instanzen sichtbar\n", g.len(), m(&|x| x.gesamt), m(&|x| x.hoch), m(&|x| x.sicht), m(&|x| x.schatten), m(&|x| x.haupt), m(&|x| x.verdeckung), m(&|x| x.nach), m(&|x| x.sichtbar as f64)));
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

/// what a part of the town's measurement is: name, metres a second, the eye's height, from and to along the route
type Teil = (&'static str, f64, f64, f64, f64);

/// the route and its parts (see the module header; standing: 0 m/s, the length is its seconds)
fn strecke() -> Result<(Vec<[f64; 2]>, Vec<Teil>), String> {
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
    // (the walk: the 135 m of the route up to the market's west side, -319, -11; standing: 60 m further, in the middle of the market)
    let (len, markt) = weg_laenge(&weg, -319.0, -11.0);
    let alle: Vec<Teil> = alloc::vec![("stehen", 0.0, 1.7, (markt + 60.0).min(len), 10.0), ("gehen", 1.5, 1.7, (markt - 135.0).max(0.0), markt), ("fahren", 12.0, 2.2, 0.0, len)];
    let nur = crate::arg("--nur");
    Ok((weg, alle.into_iter().filter(|t| nur.as_ref().is_none_or(|n| n.split(',').any(|x| x == t.0))).collect()))
}

/// where the camera is after t seconds of a part, and the ground below it
fn blick(g: &game2_core::gelaende::Gelaende, weg: &[[f64; 2]], teil: &Teil, t: f64) -> (Vec3, game::camera::View) {
    let (_, v, hoch, s0, s1) = *teil;
    let (p, d) = auf_weg(weg, if v > 0.0 { s0 + v * t } else { s0 });
    let p = g.welt(p);
    let eye = p + Vec3::new(0.0, hoch, 0.0);
    let ziel = if v > 0.0 {
        let q = g.welt(auf_weg(weg, s0 + v * t + 30.0).0);
        (if (q - p).length() > 1.0 { q } else { p + d * 30.0 }) + Vec3::new(0.0, hoch * 0.8, 0.0)
    } else {
        let (s, c) = physics::math::sincos(t / s1 * core::f64::consts::TAU);
        p + Vec3::new(d.x * c - d.z * s, 0.0, d.x * s + d.z * c) * 30.0 + Vec3::new(0.0, 3.0, 0.0)
    };
    // ((S31) up at right angles to the view, as render3d wants it)
    (p, crate::bilder::ansicht(eye, ziel))
}

/// the part's frames at 60 a second
fn bilder_von(teil: &Teil) -> usize {
    ((if teil.1 > 0.0 { (teil.4 - teil.3) / teil.1 } else { teil.4 }) * 60.0) as usize
}

/// the town loaded around a part's start as behind the loading screen -> the seconds it took
fn laden_um(sz: &mut Szene, dev: &gpu::Device, off: &mut Off, p: Vec3) -> Result<f64, String> {
    let t0 = plat::time_us();
    sz.schnell(true);
    let mut fertig = 0;
    while plat::time_us() - t0 < 180_000_000 && fertig < 30 {
        sz.streamen(p);
        off.frame(dev, sz, false).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        // (a run in frames calls itself loaded with the collision alone: here everything in reach is to be in the picture)
        if sz.bereit() && sz.alles_da(p) {
            fertig += 1;
        }
    }
    sz.schnell(false);
    if fertig < 30 {
        return Err(String::from("die Stadt kam nicht in drei Minuten"));
    }
    Ok((plat::time_us() - t0) as f64 / 1e6)
}

/// a tick of the town's life around the eye: the figure stands under it, beside the route
fn lebt(s: &mut game2_core::spiel::Spiel, p: Vec3) {
    s.figur = physics::CharacterState::new(s.orte.gelaende.welt(Vec3::new(p.x, 0.0, p.z + 5.0)));
    s.tick(&game2_core::spiel::Eingabe::default());
}

/// (before wave 5, S22) the whole town along a route as in the window (see the module header) -> per part its name and frames
fn stadt(w: u32, h: u32) -> Result<Vec<(String, Vec<Bild>)>, String> {
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt (python apps/game2/tools/welt.py --stadt, game2 --welt build/game2-stadt)")?;
    let welt = Arc::new(Welt::laden(&dir)?);
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    if !welt.ganze_stadt(&orte) {
        out("  stadt: diese Welt ist nur das Marktviertel (die ganze Stadt: welt.py --stadt, game2 --welt build/game2-stadt)\n");
    }
    let (weg, teile) = strecke()?;
    let dev = device()?;
    let mut alle = Vec::new();
    for teil in teile {
        let name = teil.0;
        let mut sz = Szene::mit_laden(Some(welt.clone()), orte.clone(), None, Loading::Background)?;
        sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
        sz.bild.figur = None;
        sz.bild.zeit = Tageszeit::Morgen;
        let (p0, v0) = blick(&orte.gelaende, &weg, &teil, 0.0);
        sz.bild.ansicht = v0;
        let (cpu0, _, _) = plat::win_test_usage();
        let dauer = laden_um(&mut sz, &dev, &mut off, p0)?;
        // (half a minute before the first frame: the streets are full by then)
        let mut leben = None;
        if welt.ganze_stadt(&orte) && !crate::flag("--ohne-leben") {
            let mut s = crate::t_spiel::nachbau_spiel()?;
            s.beleben_mit(crate::bild_leute::zahlen());
            // (part 2) the errands as in the window; --ohne-fahrten: without them, for the comparison
            if let (Some(n), false) = (s.leben.as_ref().map(|l| l.verkehr.netz.clone()), crate::flag("--ohne-fahrten")) {
                s.fahrten_an(Arc::new(game2_core::fahrten::Daten::eingebaut(&orte.gelaende)?), n);
            }
            // (wave 5, the story) with its people, as in the window (--ohne-geschichte: without, what they cost)
            if !crate::flag("--ohne-geschichte") {
                s.erzaehlen(Arc::new(game2_core::erzaehlung::Erzaehlung::eingebaut(&orte.gelaende)?));
                s.am_markt();
            }
            for _ in 0..1800 {
                lebt(&mut s, p0);
            }
            leben = Some(s);
        }
        out(&format!("  stadt {name}: geladen in {dauer:.1} s ({:.1} s CPU), {} Stücke nah, {} Blöcke fern\n", (plat::win_test_usage().0 - cpu0) as f64 / 1e6, sz.stats.cells, sz.stats.fern));
        // ((L1) --bench-detail: render3d's pass detail too, and the CPU's record apart: im_bild.rs)
        let detail = crate::flag("--bench-detail");
        let wechsel = crate::arg("--bench-kaskaden-wechsel").map(|_| crate::szene::kaskaden_takt_aus("--bench-kaskaden-wechsel"));
        let mut teile: Vec<crate::im_bild::Bildteile> = Vec::new();
        if let Some(sc) = sz.scene_mut() {
            sc.set_stats(true);
            let _ = sc.take_stats();
            sc.set_pass_detail(detail);
            let _ = sc.take_pass_detail();
            // ((L2) render3d's prepare by part)
            sc.set_cpu_clock(detail.then_some(plat::time_us as fn() -> u64));
        }
        let n = bilder_von(&teil);
        let mut bilder = Vec::with_capacity(n);
        let (mut gezeigt, mut versteckt, mut warten, mut fehl, mut live_max) = (0u32, 0u32, 0u32, 0u32, 0usize);
        let (mut gesehen, mut ungesehen) = (0u32, 0u32);
        // (S35) the nearest piece that was still only a stand-in, the frames where one was nearer than 55 m (it is due at 60)
        let (mut ersatz, mut spaet) = (f64::INFINITY, 0u32);
        // (at most: the process's working set and private bytes, the GPU's textures, meshes, the meshes' pools, what the device holds)
        let mut most = [0u64; 6];
        for k in 0..n {
            // ((L1 prototype) --bench-kaskaden-wechsel A,B,C,D: the cascades' rhythm of set_cascade_every and every cascade every frame by turns,
            // in blocks of 30 frames: the machine's other load hits both alike)
            if let (Some(t), true) = (&wechsel, k % 30 == 0) {
                if let Some(sc) = sz.scene_mut() {
                    sc.set_cascade_every(if (k / 30) % 2 == 1 { *t } else { [1; 4] });
                }
            }
            let (p, v) = blick(&orte.gelaende, &weg, &teil, k as f64 / 60.0);
            sz.bild.ansicht = v;
            let t0 = plat::time_us();
            if let Some(s) = &mut leben {
                lebt(s, p);
                sz.bild.leben = crate::szene::LebenBild::von(s);
                sz.bild.leben.leute.sehen(v.eye, v.forward);
            }
            let takt = plat::time_us() - t0;
            let vor = (sz.strom.as_ref().map_or((0, 0, 0), |s| { let x = s.nah.stats(); (x.shown, x.hidden, x.failures) }), plat::time_us());
            let ev = sz.streamen(p).len() as u32;
            let strom = plat::time_us() - vor.1;
            let nach = sz.strom.as_ref().map_or((0, 0, 0), |s| { let x = s.nah.stats(); (x.shown, x.hidden, x.failures) });
            let (kam, ging) = ((nach.0 - vor.0.0) as u32, (nach.1 - vor.0.1) as u32);
            (gezeigt, versteckt, fehl) = (gezeigt + kam, versteckt + ging, fehl + (nach.2 - vor.0.2) as u32);
            let (vorb, rest) = if detail {
                let [a, b, c] = off.frame_teile(&dev, &mut sz).map_err(|e| format!("{e}"))?;
                teile.push(crate::im_bild::Bildteile { gpu: None, vorb: a, r3d: sz.stats.r3d_us, r3d_warten: sz.stats.r3d_warten_us, r3d_teile: sz.stats.r3d_teile[..sz.stats.r3d_n].to_vec(), aufz: b, warten: c });
                (a, b + c)
            } else {
                let (_, vorb, rest) = off.frame_zeiten(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
                (vorb, rest)
            };
            // (the window's game stands still while the collision around the figure is not there)
            warten += !sz.bereit() as u32;
            let weit = sz.naechster_ersatz(p);
            (ersatz, spaet) = (ersatz.min(weit), spaet + (weit < 55.0) as u32);
            let h = sz.horizont();
            (gesehen, ungesehen) = (gesehen + h.seen, ungesehen + h.unseen);
            bilder.push(Bild { takt, strom, vorb, rest, tex: sz.stats.textures_up, zellen: sz.stats.cells_up, ereignisse: ev, versteckt: ging, instanzen: sz.instanzen(),
                               was: format!("{:.0} s bei {:.0}, {:.0}, {} Stücke, {} warten, nach {name}", k as f64 / 60.0, p.x, p.z, sz.stats.cells, sz.stats.waiting), ..Bild::default() });
            // ((L1) what the process holds while it goes: the cells the streamers keep, the posts waiting, the GPU's host memory)
            if k % 600 == 0 && crate::flag("--speicher-zeilen") {
                let (z, (on, of)) = sz.zellen_speicher();
                let (ws, pr) = speicher();
                let st = sz.strom.as_ref().map(|s| s.nah.stats()).unwrap_or_default();
                let (t, m, _) = sz.gpu_speicher();
                out(&format!("  # {name} {:.0} s: Zellen nah {} ({:.0} MB), fern {} ({:.0} MB), Kollision {} ({:.0} MB); nah lädt {}, bereit {}, live {}; offen {on}/{of}; GPU {:.0} MB, davon {:.0} MB für die CPU sichtbar, Texturen {:.0}, Netze {:.0}; der Prozess {:.0} MB im Arbeitsspeicher, {:.0} MB privat\n",
                    k as f64 / 60.0, z[0].0, z[0].1 as f64 / 1e6, z[1].0, z[1].1 as f64 / 1e6, z[2].0, z[2].1 as f64 / 1e6, st.loading, st.ready, st.live,
                    dev.memory_reserved() as f64 / 1e6, dev.memory_reserved_host() as f64 / 1e6, t as f64 / 1e6, m as f64 / 1e6, ws as f64 / 1e6, pr as f64 / 1e6));
                // ((L2) what rt's allocator holds: small blocks in use and their chunks, page runs in use and kept)
                let hs = rt::heap::stats();
                let kl: Vec<String> = hs.small_used.iter().enumerate().map(|(c, b)| format!("{}:{:.0}", 16 << c, *b as f64 / 1e6)).collect();
                out(&format!("  # {name} {:.0} s: Heap {:.0} MB vom System: kleine Blöcke {:.0} MB in Gebrauch ({}) in {:.0} MB Stücken, Seiten {:.0} MB in Gebrauch, {:.0} MB vorgehalten\n",
                    k as f64 / 60.0, hs.from_system() as f64 / 1e6, hs.small_in_use() as f64 / 1e6, kl.join(" "), hs.small_chunks as f64 / 1e6, hs.runs as f64 / 1e6, hs.runs_cached as f64 / 1e6));
                if let Some(c) = sz.stadt_texturdateien() {
                    out(&format!("  # {name} {:.0} s: Texturdateien nah {} Griffe, {:?}, {:.0} MB; fern {} Griffe, {:?}, {:.0} MB\n", k as f64 / 60.0, c[0].0, c[0].1, c[0].2 as f64 / 1e6, c[1].0, c[1].1, c[1].2 as f64 / 1e6));
                }
                let gr: Vec<String> = hs.runs_by_size.iter().enumerate().filter(|x| *x.1 > 0).map(|(c, n)| format!("{}K:{n}", 4u64 << c)).collect();
                out(&format!("  # {name} {:.0} s: Seiten nach Größe (bis): {}\n", k as f64 / 60.0, gr.join(" ")));
            }
            if k % 30 == 0 || kam + ging > 0 {
                live_max = live_max.max(sz.zellen_geladen() as usize);
                let (ws, pr) = speicher();
                let (t, m, r) = sz.gpu_speicher();
                for (a, b) in most.iter_mut().zip([ws, pr, t, m, r, dev.memory_reserved()]) {
                    *a = (*a).max(b);
                }
            }
        }
        if detail {
            if let Some(sc) = sz.scene_mut() {
                sc.collect_stats();
                let d = sc.take_pass_detail();
                sc.set_pass_detail(false);
                sc.set_cpu_clock(None);
                crate::im_bild::zuordnen(&mut teile, d);
            }
        }
        gpu_zuordnen(&mut sz, &mut bilder);
        if let Some(t) = wechsel {
            // (the first 6 frames of a block let the rhythm settle)
            for (an, was) in [(false, String::from("jede Kaskade jedes Bild")), (true, format!("Kaskaden im Takt {t:?}"))] {
                let g: Vec<Gpu> = bilder.iter().enumerate().filter(|(k, _)| ((k / 30) % 2 == 1) == an && k % 30 >= 6).filter_map(|(_, b)| b.gpu).collect();
                let m = |f: &dyn Fn(&Gpu) -> f64| { let v: Vec<f64> = g.iter().map(f).collect(); (anteil(&v, 0.1), anteil(&v, 0.5), anteil(&v, 0.95)) };
                let (a, b) = (m(&|x| x.gesamt), m(&|x| x.schatten));
                out(&format!("  stadt {name}, {was}: {} Bilder; GPU {:.2} / {:.2} / {:.2} ms (ruhigstes Zehntel, Median, 95.), Schatten {:.2} / {:.2} / {:.2} ms\n", g.len(), a.0, a.1, a.2, b.0, b.1, b.2));
            }
            if let Some(sc) = sz.scene_mut() {
                sc.set_cascade_every([1; 4]);
            }
        }
        if detail {
            crate::im_bild::bericht(&format!("stadt {name}, ganze Strecke"), &teile, &[]);
            crate::im_bild::hier(&format!("stadt {name}, am Ende still"), &dev, &mut off, &mut sz, 60)?;
        }
        let mb = most.map(|x| x as f64 / 1e6);
        out(&format!("  stadt {name}: {:.0} s: {gezeigt} Stücke kamen, {versteckt} gingen, {fehl} fehlgeschlagen; höchstens {live_max} geladen; mit ihrem Stellvertreter getauscht {ungesehen} ungesehen, {gesehen} im Blick; Bilder, in denen das Spiel gewartet hätte: {warten}; das nächste Stück, das noch sein Stellvertreter zeigte, in {ersatz:.0} m, näher als 55 m in {spaet} Bildern\n", n as f64 / 60.0));
        out(&format!("  stadt {name}: höchstens der Prozess {:.0} MB im Arbeitsspeicher, {:.0} MB privat; die GPU {:.0} MB im Ganzen, darin {:.0} MB Texturen, {:.0} MB Meshes ({:.0} MB Platz)\n", mb[0], mb[1], mb[5], mb[2], mb[3], mb[4]));
        alle.push((format!("stadt {name}"), bilder));
    }
    Ok(alle)
}

/// (S31) a part's instances (in the scene, visible) and its frames where near pieces came and went
fn bericht_stadt(name: &str, bilder: &[Bild]) {
    if bilder.is_empty() {
        return;
    }
    let z = |v: Vec<f64>| (anteil(&v, 0.5), anteil(&v, 0.99), anteil(&v, 1.0));
    let (a, b) = (z(bilder.iter().map(|b| b.instanzen as f64).collect()), z(bilder.iter().filter_map(|b| b.gpu.map(|g| g.sichtbar as f64)).collect()));
    out(&format!("    Instanzen in der Szene: Median {:.0}, 99 % {:.0}, höchstens {:.0}; sichtbar (GPU): {:.0} / {:.0} / {:.0}\n", a.0, a.1, a.2, b.0, b.1, b.2));
    for (was, f) in [("mit Stücken in die Szene", (|b: &Bild| b.zellen > 0) as fn(&Bild) -> bool), ("mit verworfenen Stücken", |b| b.versteckt > 0), ("ohne beides", |b| b.zellen == 0 && b.versteckt == 0)] {
        let v: Vec<&Bild> = bilder.iter().filter(|b| f(b)).collect();
        let mx = |g: &dyn Fn(&Bild) -> f64| v.iter().map(|b| g(b)).fold(0.0, f64::max);
        out(&format!("    {name}, Bilder {was}: {}, höchstens {:.2} ms (Streamer {:.2}, vorbereiten {:.2}, Aufzeichnen und Warten {:.2}); über 12 ms: {}, über 16,7 ms: {}\n",
            v.len(), mx(&|b| b.ms()), mx(&|b| b.strom as f64 / 1000.0), mx(&|b| b.vorb as f64 / 1000.0), mx(&|b| b.rest as f64 / 1000.0), v.iter().filter(|b| b.ms() > 12.0).count(), v.iter().filter(|b| b.ms() > 16.667).count()));
    }
}

/// (S35) what the exchange of near pieces and stand-ins changes in the picture (see the module header)
fn horizont(w: u32, h: u32) -> Result<(), String> {
    let dir = crate::welt::ordner().ok_or("keine gebackene Welt")?;
    let welt = Arc::new(Welt::laden(&dir)?);
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let (weg, teile) = strecke()?;
    let dev = device()?;
    let bilder_dir = crate::arg("--bench-bilder");
    for teil in teile.iter().filter(|t| t.1 > 0.0) {
        let mut sz = Szene::mit_laden(Some(welt.clone()), orte.clone(), None, Loading::Frames { budget_us: 20_000 })?;
        sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        sz.geduldig = true;
        let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
        sz.bild.figur = None;
        sz.bild.zeit = Tageszeit::Morgen;
        let (p0, v0) = blick(&orte.gelaende, &weg, teil, 0.0);
        sz.bild.ansicht = v0;
        laden_um(&mut sz, &dev, &mut off, p0)?;
        for _ in 0..30 {
            off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
        }
        if let Some(sc) = sz.scene_mut() {
            sc.set_auto_exposure(None).map_err(|e| format!("{e}"))?;
            sc.set_exposure(1.2);
        }
        // (every 10 cm of the walk, every 40 cm of the drive)
        let schritt = 4 * if teil.1 > 5.0 { 1 } else { 1 } as usize;
        let mut funde: Vec<Fund> = Vec::new();
        let (mut tausche, mut mal, mut d8, mut d24, mut flecken) = (0u32, 0u32, Vec::new(), Vec::new(), 0u32);
        for k in (0..bilder_von(teil)).step_by(schritt) {
            let t = k as f64 / 60.0;
            let (p, v) = blick(&orte.gelaende, &weg, teil, t);
            sz.bild.ansicht = v;
            for _ in 0..schritt {
                sz.streamen(p);
            }
            sz.halt = true;
            let vor = off.frame(&dev, &mut sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
            sz.halt = false;
            off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            let x = sz.horizont();
            if x.seen + x.back == 0 {
                continue;
            }
            sz.halt = true;
            let nach = off.frame(&dev, &mut sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
            sz.halt = false;
            (tausche, mal) = (tausche + x.seen + x.back, mal + 1);
            let (n8, n24, _, _) = crate::ansichten::unterschied(&vor, &nach);
            (d8.push(n8 as f64), d24.push(n24 as f64));
            let (n, kasten) = fleck(&vor, &nach, w as usize, h as usize);
            if n > 0 {
                flecken += 1;
                funde.push((n, t, kasten, bilder_dir.is_some().then(|| ausschnitt(&vor, &nach, w as usize, h as usize, kasten))));
                funde.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
                funde.truncate(8);
            }
        }
        let px = (w * h) as f64 / 100.0;
        out(&format!("  horizont {}: {tausche} Stücke im Blick getauscht, in {mal} Bildern; Pixel um mehr als 8 anders: Median {:.3} %, 95 % {:.3} %, höchstens {:.3} %; um mehr als 24: {:.3} / {:.3} / {:.3} %; mit Flecken (12 x 12 Pixel, zur Hälfte anders): {flecken}\n",
            teil.0, anteil(&d8, 0.5) / px, anteil(&d8, 0.95) / px, anteil(&d8, 1.0) / px, anteil(&d24, 0.5) / px, anteil(&d24, 0.95) / px, anteil(&d24, 1.0) / px));
        for (k, (n, t, kasten, bild)) in funde.iter().enumerate() {
            out(&format!("    {n} Quadrate bei {t:.1} s ({},{} bis {},{})\n", kasten[0], kasten[1], kasten[2], kasten[3]));
            if let (Some((px, bw, bh)), Some(d)) = (bild, &bilder_dir) {
                crate::bilder::speichern(d.trim_end_matches(['/', '\\']), &format!("tausch_{}_{}", teil.0, k + 1), px, *bw as u32, *bh as u32);
            }
        }
    }
    Ok(())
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

/// a variant of the picture's settings for the comparison
type Variante = (&'static str, fn(&mut render3d::Scene, &render3d::Quality));

fn v_einstellungen(s: &mut render3d::Scene, q: &render3d::Quality) {
    let _ = crate::szene::einstellen(s, q, &crate::szene::licht(crate::szene::Ort::Stadt, Tageszeit::Morgen, crate::szene::Wetter::Klar));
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

/// (engine wave 1, --bench-teil luft) without the air, and without parts of it
fn v_ohne_luft(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_einstellungen(s, q);
    let _ = s.set_air(None);
}

fn v_luft(s: &mut render3d::Scene, q: &render3d::Quality, f: fn(&mut render3d::Air)) {
    v_einstellungen(s, q);
    if let Some(mut a) = s.air() {
        f(&mut a);
        let _ = s.set_air(Some(&a));
    }
}

fn v_ohne_wolken(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_luft(s, q, |a| a.clouds = None);
}

fn v_ohne_nebel(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_luft(s, q, |a| a.fog = None);
}

fn v_nur_dunst(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_luft(s, q, |a| (a.fog, a.clouds) = (None, None));
}

fn v_mittel(s: &mut render3d::Scene, q: &render3d::Quality) {
    v_luft(s, q, |a| *a = a.for_class(render3d::GpuClass::Medium));
}

const LUFT: [Variante; 6] = [("mit der Luft des Morgens", v_einstellungen), ("ohne Luft", v_ohne_luft), ("ohne Wolken", v_ohne_wolken), ("ohne Nebel", v_ohne_nebel), ("nur Himmel und Dunst", v_nur_dunst), ("Luft der Klasse Medium", v_mittel)];

/// the scripted play's pictures replayed under the variants (see the module header)
fn vergleich(st: &mut Studio, luft: bool) {
    let welche: [Variante; 4] = [("wie Welle 4a: ohne Werfer-Test", v_ohne_werfer), ("szene.rs: mit Werfer-Test", v_einstellungen), (if crate::szene::ao_halb() { "AO in voller Auflösung (bis S19)" } else { "AO in halber Auflösung" }, v_ao_voll), ("drei Kaskaden statt vier", v_drei_kaskaden)];
    let varianten: &[Variante] = if luft { &LUFT } else { &welche };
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
    out(&format!("  vergleich: {} Bilder des gespielten Skripts (jeder dritte Takt), die Varianten abwechselnd in Blöcken von 30 (ms der GPU: das ruhigste Zehntel, Median, 95. Perzentil; Schatten; über 6,94 ms)\n", bilder.len()));
    for ((name, _), z) in varianten.iter().zip(&zeiten) {
        let ges: Vec<f64> = z.iter().map(|x| x.gesamt).collect();
        let sch: Vec<f64> = z.iter().map(|x| x.schatten).collect();
        let nach: Vec<f64> = z.iter().map(|x| x.nach).collect();
        let ruhig = anteil(&ges, 0.1);
        out(&format!("    {name:<34} {ruhig:5.2} {:5.2} {:5.2}   Schatten {:5.2} {:5.2}   Phase 2 bis FXAA {:5.2} {:5.2}   über 6,94 ms {:4} von {}\n",
            anteil(&ges, 0.5), anteil(&ges, 0.95), anteil(&sch, 0.5), anteil(&sch, 0.95), anteil(&nach, 0.5), anteil(&nach, 0.95), ges.iter().filter(|x| **x > 6.944).count(), ges.len()));
    }
}

pub fn bench() -> i32 {
    let (w, h) = aufloesung();
    let teil = crate::arg("--bench-teil").unwrap_or_default();
    let mit = |t: &str| teil.is_empty() || teil == t;
    out(&format!("  Messung: {w} x {h}, Morgen, je Bild bis die GPU fertig ist (CPU und GPU addiert)\n"));
    // ((S35) near pieces and stand-ins changing places: only by name)
    if teil == "horizont" {
        return match horizont(w, h) {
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
    if mit("ansichten") || mit("spiel") || teil == "vergleich" || teil == "luft" {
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
        if teil == "vergleich" || teil == "luft" {
            vergleich(&mut st, teil == "luft");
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

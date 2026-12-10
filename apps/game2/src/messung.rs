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
        Some(Gpu { gesamt, hoch, sicht, schatten, haupt, verdeckung, nach })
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
    let n = welt.pack.cells.len() as u32;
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
        if sz.stats.cells >= n && sz.stats.waiting == 0 && sz.bereit(fokus, 200.0) {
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

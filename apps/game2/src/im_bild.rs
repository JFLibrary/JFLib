// im_bild -- (engine performance research L1, docs/ENGINE_LEISTUNG.md "Im Bild") what a frame of the town and of the training area
// spends, pass by pass: render3d's pass detail (Scene::set_pass_detail: a GPU timestamp after every pass and after each kind of thing
// in the main ones, the triangles of the camera's and the cascades' draw records), the CPU's parts (the game's prepare and in it
// render3d's, record, submit and the wait), and with the occlusion test off for a few frames what lies in the view.
//
//   game2 --bench --bench-teil stadt --bench-detail [--nur stehen,gehen,fahren]   the whole town along its route (messung.rs)
//   game2 --munster-bilder DIR --nur zeichnen [--res WxH]                         the heath at the ground, the yard, from the air, a fight
//                                                                                 with smoke (t_munster.rs)
//
// Each prints per part of the frame the median and the 95th percentile over the frames and its share of the median frame.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use render3d::PassDetail;

use crate::bilder::{Off, Studio};
use crate::szene::Szene;
use crate::out;

/// one measured frame: the GPU's parts, the CPU's (µs: the game's prepare, of it render3d's, record, submit and wait)
#[derive(Clone, Debug, Default)]
pub struct Bildteile {
    pub gpu: Option<PassDetail>,
    pub vorb: u64,
    pub r3d: u64,
    /// (L2) of the game's prepare: render3d's wait for the GPU before its prepare (µs; r3d is without it)
    pub r3d_warten: u64,
    /// (L2) render3d's prepare by part (Scene::cpu_parts, µs)
    pub r3d_teile: Vec<(&'static str, u64)>,
    pub aufz: u64,
    pub warten: u64,
}

/// the q-th share of values (q 0 ..= 1)
pub fn anteil(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() as f64 * q) as usize).min(s.len() - 1)]
}

/// the detail on for the next frames (stats with it)
pub fn an(sz: &mut Szene) {
    if let Some(sc) = sz.scene_mut() {
        sc.set_stats(true);
        sc.set_pass_detail(true);
        // ((L2) render3d's prepare by part)
        sc.set_cpu_clock(Some(plat::time_us as fn() -> u64));
        let _ = sc.take_stats();
        let _ = sc.take_pass_detail();
    }
}

/// the detail of the frames since `an`, in order, and both off
pub fn aus(sz: &mut Szene) -> Vec<PassDetail> {
    let Some(sc) = sz.scene_mut() else { return Vec::new() };
    sc.collect_stats();
    let _ = sc.take_stats();
    let mut d = sc.take_pass_detail();
    sc.set_stats(false);
    sc.set_pass_detail(false);
    sc.set_cpu_clock(None);
    d.sort_by_key(|x| x.frame);
    d
}

/// a frame with its CPU's parts
pub fn bild(dev: &gpu::Device, off: &mut Off, sz: &mut Szene) -> Result<Bildteile, String> {
    let [vorb, aufz, warten] = off.frame_teile(dev, sz).map_err(|e| format!("{e}"))?;
    Ok(Bildteile { gpu: None, vorb, r3d: sz.stats.r3d_us, r3d_warten: sz.stats.r3d_warten_us, r3d_teile: sz.stats.r3d_teile[..sz.stats.r3d_n].to_vec(), aufz, warten })
}

/// the details onto the frames (the last of each)
pub fn zuordnen(bilder: &mut [Bildteile], d: Vec<PassDetail>) {
    let (l, m) = (bilder.len(), d.len());
    let n = l.min(m);
    for (b, x) in bilder[l - n..].iter_mut().zip(d.into_iter().skip(m - n)) {
        b.gpu = Some(x);
    }
}

/// the parts of the frames by name, in the order they first come
fn namen(d: &[&PassDetail]) -> Vec<&'static str> {
    let mut n: Vec<&'static str> = Vec::new();
    for x in d {
        for p in &x.parts {
            if !n.contains(&p.0) {
                n.push(p.0);
            }
        }
    }
    n
}

/// the report of a measured place: the GPU's parts, the triangles, the CPU; `offen`: the same view's frames without the
/// occlusion test (what is in the view)
pub fn bericht(name: &str, bilder: &[Bildteile], offen: &[Bildteile]) {
    let d: Vec<&PassDetail> = bilder.iter().filter_map(|b| b.gpu.as_ref()).collect();
    if d.is_empty() {
        out(&format!("  {name}: keine Zeiten der GPU\n"));
        return;
    }
    let ges: Vec<f64> = d.iter().map(|x| x.parts.iter().map(|p| p.1).sum::<f64>()).collect();
    let mitte = anteil(&ges, 0.5);
    out(&format!("  {name}: {} Bilder; GPU Median {:.2} ms, 95. Perzentil {:.2} ms (Teil: Median / 95. Perzentil / Anteil am Median)\n", d.len(), mitte, anteil(&ges, 0.95)));
    for n in namen(&d) {
        let v: Vec<f64> = d.iter().map(|x| x.parts.iter().filter(|p| p.0 == n).map(|p| p.1).sum()).collect();
        let m = anteil(&v, 0.5);
        out(&format!("    {n:<24} {m:6.3} {:6.3} {:5.1} %\n", anteil(&v, 0.95), 100.0 * m / mitte.max(1e-9)));
    }
    let med = |f: &dyn Fn(&PassDetail) -> u64| anteil(&d.iter().map(|x| f(x) as f64).collect::<Vec<f64>>(), 0.5);
    out(&format!(
        "    Dreiecke (Median, Tausend): Kamera Phase 1 {:.0}, Phase 2 {:.0}, Impostoren {:.0}; Kaskaden {:.0} / {:.0} / {:.0} / {:.0}\n",
        med(&|x| x.camera[1]) / 1e3,
        med(&|x| x.late[1]) / 1e3,
        med(&|x| x.impostors[1]) / 1e3,
        med(&|x| x.cascades[0][1]) / 1e3,
        med(&|x| x.cascades[1][1]) / 1e3,
        med(&|x| x.cascades[2][1]) / 1e3,
        med(&|x| x.cascades[3][1]) / 1e3
    ));
    out(&format!(
        "    Zeichenbefehle mit Instanzen (Median): Kamera {:.0} + {:.0}, Impostoren {:.0}; Kaskaden {:.0} / {:.0} / {:.0} / {:.0}\n",
        med(&|x| x.camera[0]),
        med(&|x| x.late[0]),
        med(&|x| x.impostors[0]),
        med(&|x| x.cascades[0][0]),
        med(&|x| x.cascades[1][0]),
        med(&|x| x.cascades[2][0]),
        med(&|x| x.cascades[3][0])
    ));
    let o: Vec<&PassDetail> = offen.iter().filter_map(|b| b.gpu.as_ref()).collect();
    if !o.is_empty() {
        let om = |f: &dyn Fn(&PassDetail) -> u64| anteil(&o.iter().map(|x| f(x) as f64).collect::<Vec<f64>>(), 0.5);
        let og: Vec<f64> = o.iter().map(|x| x.parts.iter().map(|p| p.1).sum::<f64>()).collect();
        out(&format!(
            "    ohne Verdeckung (im Sichtkegel): Dreiecke {:.0} Tausend (mit: {:.0}), Impostoren {:.0} Tausend, Zeichenbefehle {:.0}; GPU {:.2} ms, Hauptdurchgang {:.2} ms\n",
            om(&|x| x.camera[1] + x.late[1]) / 1e3,
            med(&|x| x.camera[1] + x.late[1]) / 1e3,
            om(&|x| x.impostors[1]) / 1e3,
            om(&|x| x.camera[0] + x.late[0]),
            anteil(&og, 0.5),
            anteil(&o.iter().map(|x| x.ms("p1_")).collect::<Vec<f64>>(), 0.5)
        ));
    }
    let c = |f: &dyn Fn(&Bildteile) -> u64| -> (f64, f64) {
        let v: Vec<f64> = bilder.iter().map(|b| f(b) as f64 / 1000.0).collect();
        (anteil(&v, 0.5), anteil(&v, 0.95))
    };
    let (a, b, k, w) = (c(&|x| x.vorb), c(&|x| x.r3d), c(&|x| x.aufz), c(&|x| x.warten));
    let g = c(&|x| x.r3d_warten);
    out(&format!(
        "    CPU (ms, Median / 95.): Szene vorbereiten {:.2} / {:.2}, darin render3d prepare {:.2} / {:.2} und davor das Warten auf die GPU {:.2} / {:.2}; aufzeichnen {:.2} / {:.2}; übergeben und warten {:.2} / {:.2}\n",
        a.0, a.1, b.0, b.1, g.0, g.1, k.0, k.1, w.0, w.1
    ));
    // ((L2) render3d's prepare by part, where the scene measured them)
    let mut namen: Vec<&'static str> = Vec::new();
    for b in bilder {
        for t in &b.r3d_teile {
            if !namen.contains(&t.0) {
                namen.push(t.0);
            }
        }
    }
    if !namen.is_empty() {
        let mut zeile = String::from("    render3d prepare nach Teilen (ms, Median / 95.):");
        for n in namen {
            let (m, p) = c(&|x| x.r3d_teile.iter().filter(|t| t.0 == n).map(|t| t.1).sum());
            zeile.push_str(&format!(" {n} {m:.2} / {p:.2};"));
        }
        zeile.push('\n');
        out(&zeile);
    }
}

/// a view of a Studio measured: `warm` frames, then `n` with the detail, then `m` without the occlusion test; `vor(st, k)` before
/// each frame (the camera, the game's tick)
pub fn messen(st: &mut Studio, warm: usize, n: usize, m: usize, vor: &mut dyn FnMut(&mut Studio, usize)) -> Result<(Vec<Bildteile>, Vec<Bildteile>), String> {
    for k in 0..warm {
        vor(st, k);
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
    }
    an(&mut st.sz);
    let mut bilder = Vec::with_capacity(n);
    for k in 0..n {
        vor(st, warm + k);
        bilder.push(bild(&st.dev, &mut st.off, &mut st.sz)?);
    }
    let d = aus(&mut st.sz);
    zuordnen(&mut bilder, d);
    let mut offen = Vec::new();
    if m > 0 {
        if let Some(sc) = st.sz.scene_mut() {
            sc.set_occlusion(false);
        }
        // (two frames to settle, then the measured ones)
        for k in 0..2 {
            vor(st, warm + n + k);
            st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
        }
        an(&mut st.sz);
        for k in 0..m {
            vor(st, warm + n + 2 + k);
            offen.push(bild(&st.dev, &mut st.off, &mut st.sz)?);
        }
        let d = aus(&mut st.sz);
        zuordnen(&mut offen, d);
        if let Some(sc) = st.sz.scene_mut() {
            sc.set_occlusion(true);
        }
    }
    Ok((bilder, offen))
}

/// the name of a measured place with what it showed
pub fn titel(name: &str, sz: &Szene) -> String {
    format!("{name} ({} Instanzen in der Szene)", sz.instanzen())
}

/// the camera as it is: `n` frames with the detail, then as many without the occlusion test, reported as `name`
pub fn hier(name: &str, dev: &gpu::Device, off: &mut Off, sz: &mut Szene, n: usize) -> Result<(), String> {
    let mut mit = Vec::with_capacity(n);
    an(sz);
    for _ in 0..n {
        mit.push(bild(dev, off, sz)?);
    }
    let d = aus(sz);
    zuordnen(&mut mit, d);
    if let Some(sc) = sz.scene_mut() {
        sc.set_occlusion(false);
    }
    for _ in 0..2 {
        off.frame(dev, sz, false).map_err(|e| format!("{e}"))?;
    }
    let mut ohne = Vec::with_capacity(n);
    an(sz);
    for _ in 0..n {
        ohne.push(bild(dev, off, sz)?);
    }
    let d = aus(sz);
    zuordnen(&mut ohne, d);
    if let Some(sc) = sz.scene_mut() {
        sc.set_occlusion(true);
    }
    bericht(&titel(name, sz), &mit, &ohne);
    Ok(())
}

/// (the prototype of the cascades' rhythm) every cascade every frame and render3d's set_cascade_every(`takt`) by turns in blocks of 30
/// frames over `n` frames (the machine's other load hits both alike; the first 6 of a block let the rhythm settle): the GPU's frame and
/// the cascades' time per variant (the quietest tenth, the median, the 95th percentile)
pub fn wechsel(st: &mut Studio, name: &str, takt: [u32; 4], n: usize, vor: &mut dyn FnMut(&mut Studio, usize)) -> Result<(), String> {
    for k in 0..30 {
        vor(st, k);
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
    }
    if let Some(sc) = st.sz.scene_mut() {
        sc.set_stats(true);
        let _ = sc.take_stats();
    }
    for k in 0..n {
        if k % 30 == 0 {
            if let Some(sc) = st.sz.scene_mut() {
                sc.set_cascade_every(if (k / 30) % 2 == 1 { takt } else { [1; 4] });
            }
        }
        vor(st, 30 + k);
        st.off.frame(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
    }
    let Some(sc) = st.sz.scene_mut() else { return Ok(()) };
    sc.collect_stats();
    let mut f = sc.take_stats();
    sc.set_stats(false);
    sc.set_cascade_every([1; 4]);
    f.sort_by_key(|x| x.frame);
    let f0 = f.first().map_or(0, |x| x.frame);
    for (an, was) in [(false, String::from("jede Kaskade jedes Bild")), (true, format!("Kaskaden im Takt {takt:?}"))] {
        let sel: Vec<&render3d::FrameStats> = f.iter().filter(|x| { let k = (x.frame - f0) as usize; ((k / 30) % 2 == 1) == an && k % 30 >= 6 }).collect();
        let ges: Vec<f64> = sel.iter().filter_map(|x| x.stamps.map(|s| s[3] - s[0])).collect();
        let sch: Vec<f64> = sel.iter().map(|x| x.cascades.iter().map(|c| c[0] + c[1]).sum::<f64>()).collect();
        out(&format!("  {name}, {was}: {} Bilder; GPU {:.2} / {:.2} / {:.2} ms (ruhigstes Zehntel, Median, 95.), Schatten {:.2} / {:.2} / {:.2} ms\n",
            ges.len(), anteil(&ges, 0.1), anteil(&ges, 0.5), anteil(&ges, 0.95), anteil(&sch, 0.1), anteil(&sch, 0.5), anteil(&sch, 0.95)));
    }
    Ok(())
}

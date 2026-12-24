// bilder_verkehr -- (wave 5) pictures of the tram and the traffic offscreen: game2 --verkehr-bilder DIR [--nur NAME,..] [--res WxH]
// [--welt build/game2-stadt], morning and evening, in the baked town on a bare plate at the road's height (nothing walks here, so
// the cells' collision is not needed).  The game runs until the tram or a vehicle is where a picture wants it.
// messen(): game2 --bench --bench-teil verkehr, what the tram and the traffic cost in three places, frames with and without them taking
// turns in blocks.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bahn::{Bahn, Phase};
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::verkehr::{Sorte, Verkehr};
use physics::Vec3;

use crate::bilder::{ansicht, aufloesung, device, speichern, Off};
use crate::out;
use crate::szene::{LebenBild, Moment, Szene, Tageszeit};
use crate::welt::Welt;

struct Studio {
    dev: gpu::Device,
    s: Spiel,
    sz: Szene,
    off: Off,
    dir: String,
    nur: Option<Vec<String>>,
    fehler: u32,
}

impl Studio {
    fn bahn(&mut self) -> &mut Bahn {
        &mut self.s.leben.as_mut().unwrap_or_else(|| unreachable!()).bahn
    }

    fn verkehr(&mut self) -> &mut Verkehr {
        &mut self.s.leben.as_mut().unwrap_or_else(|| unreachable!()).verkehr
    }

    fn will(&self, name: &str) -> bool {
        self.nur.as_ref().is_none_or(|n| n.iter().any(|x| name.starts_with(x.as_str())))
    }

    /// the figure out of the pictures, the focus (and with it the cells) at a place
    fn fokus(&mut self, p: Vec3) {
        self.s.figur = physics::CharacterState::new(self.s.orte.gelaende.welt(Vec3::new(p.x, -0.15, p.z)));
    }

    /// ticks until something holds
    fn bis(&mut self, max: u32, f: &dyn Fn(&Spiel) -> bool) -> bool {
        for _ in 0..max {
            if f(&self.s) {
                return true;
            }
            self.s.tick(&Eingabe::default());
        }
        false
    }

    /// the cells around a place in the scene
    fn laden(&mut self, p: Vec3) -> Result<(), String> {
        for _ in 0..6000 {
            self.sz.streamen(p);
            self.off.frame(&self.dev, &mut self.sz, false).map_err(|e| format!("{e}"))?;
            if self.sz.alles_da(p) {
                return Ok(());
            }
        }
        Err(String::from("die Zellen kommen nicht"))
    }

    /// a picture from an eye to a target (world), morning and evening
    fn schuss(&mut self, name: &str, eye: Vec3, ziel: Vec3, fov: f64) {
        if !self.will(name) {
            return;
        }
        if let Err(e) = self.laden(eye) {
            out(&format!("  {name}: {e}\n"));
            self.fehler += 1;
            return;
        }
        for zeit in [Tageszeit::Morgen, Tageszeit::Abend] {
            let m = Moment::von(&self.s);
            let gang = Default::default();
            self.sz.bild.setzen(&self.s, &m, &m, 1.0, gang, &[]);
            self.sz.bild.figur = None;
            self.sz.bild.faehrt = false;
            self.sz.bild.zeit = zeit;
            self.sz.bild.leben = LebenBild::von(&self.s);
            self.sz.bild.ansicht = ansicht(eye, ziel);
            self.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
            let mut img = None;
            for k in 0..14 {
                match self.off.frame(&self.dev, &mut self.sz, k == 13) {
                    Ok(i) => img = i,
                    Err(e) => out(&format!("  {name}: {e}\n")),
                }
            }
            let datei = format!("{name}_{}", if zeit == Tageszeit::Morgen { "morgen" } else { "abend" });
            let (w, h) = (self.off.w, self.off.h);
            if !img.is_some_and(|i| speichern(&self.dir, &datei, &i, w, h)) {
                self.fehler += 1;
            }
        }
    }

    /// a camera in the tram's frame (+z to the castle, +x left of it)
    fn am_wagen(&mut self, name: &str, eye: [f64; 3], ziel: [f64; 3], fov: f64) {
        let b = self.bahn();
        let l = b.lage(b.s_vor);
        self.schuss(name, l.transform_point(Vec3::new(eye[0], eye[1], eye[2])), l.transform_point(Vec3::new(ziel[0], ziel[1], ziel[2])), fov);
    }
}

/// the middle value and the 95th percentile
fn mitte(v: &mut [f64]) -> (f64, f64) {
    v.sort_by(|a, b| a.total_cmp(b));
    if v.is_empty() { (0.0, 0.0) } else { (v[v.len() / 2], v[v.len() * 95 / 100]) }
}

/// the measurement: ms of the tick (with the town's life and of a game without it), of the scene's prepare and of the GPU, with and
/// without the tram and the traffic in the picture
pub fn messen() -> Result<(), String> {
    let mut st = bauen("")?;
    let mut ohne = crate::t_verkehr::platte()?;
    ohne.leben = None;
    let (t, m, _) = st.sz.gpu_speicher();
    out(&format!("  verkehr: vor den Zellen {:.0} MB Texturen, {:.0} MB Meshes auf der GPU (Figur, Werkstatt, Wagen, Bahn und Verkehr)\n", t as f64 / 1e6, m as f64 / 1e6));
    for (name, eye, ziel) in [
        ("Markt", Vec3::new(-216.0, 2.6, 2.0), Vec3::new(-262.0, 0.4, -16.5)),
        ("Bahnhofstraße", Vec3::new(-556.0, 2.0, 14.2), Vec3::new(-620.0, 1.0, 6.0)),
        ("Hohe Straße", Vec3::new(-330.0, 2.1, -15.2), Vec3::new(-390.0, 0.9, -2.6)),
    ] {
        // (the places count over the flat plan)
        let (eye, ziel) = (st.s.orte.gelaende.welt(eye), st.s.orte.gelaende.welt(ziel));
        st.fokus(eye);
        ohne.figur = st.s.figur.clone();
        st.laden(eye)?;
        // (a minute for the traffic to spread, the tram on its way past)
        st.bis(3600, &|_| false);
        let b = st.bahn();
        let s = b.linie.weg.naechster([ziel.x, ziel.z]).s;
        (b.s, b.s_vor, b.v, b.phase, b.richtung) = (s - 60.0, s - 60.0, 0.0, Phase::Fahrt, 1);
        b.ziel = b.linie.halte.iter().position(|h| h.s > s - 60.0).unwrap_or(7);
        st.bis(600, &|_| false);
        st.sz.bild.ansicht = ansicht(eye, ziel);
        st.sz.bild.fov = 50.0 * core::f64::consts::PI / 180.0;
        st.sz.bild.zeit = Tageszeit::Morgen;
        let mut werte: [[Vec<f64>; 3]; 2] = Default::default();
        let mut takt = [Vec::new(), Vec::new()];
        let (mut gezeichnet, mut reihe) = (0, Vec::new());
        if let Some(sc) = st.sz.scene_mut() {
            sc.set_stats(true);
            let _ = sc.take_stats();
        }
        for k in 0..800usize {
            let mit = k / 40 % 2 == 0;
            let t0 = plat::time_us();
            st.s.tick(&Eingabe::default());
            let t1 = plat::time_us();
            ohne.tick(&Eingabe::default());
            takt[0].push((t1 - t0) as f64 / 1000.0);
            takt[1].push((plat::time_us() - t1) as f64 / 1000.0);
            st.sz.bild.leben = if mit { LebenBild::von(&st.s) } else { LebenBild::default() };
            let (_, vorb, _) = st.off.frame_zeiten(&st.dev, &mut st.sz, false).map_err(|e| format!("{e}"))?;
            // (the first frames of a block move everything in or out)
            let zaehlt = k % 40 >= 6;
            reihe.push((zaehlt, mit));
            if zaehlt {
                werte[usize::from(!mit)][0].push(vorb as f64 / 1000.0);
            }
            if mit {
                gezeichnet = gezeichnet.max(st.s.leben.as_ref().map_or(0, |l| l.verkehr.wagen.iter().filter(|w| (w.ort() - ziel).length() < 90.0).count()));
            }
        }
        if let Some(sc) = st.sz.scene_mut() {
            sc.collect_stats();
            let f = sc.take_stats();
            sc.set_stats(false);
            let n = f.len().min(reihe.len());
            for ((zaehlt, mit), f) in reihe[reihe.len() - n..].iter().zip(&f[f.len() - n..]) {
                if let (true, Some(s)) = (*zaehlt, f.stamps) {
                    let k = usize::from(!*mit);
                    werte[k][1].push(s[3] - s[0]);
                    werte[k][2].push(f.cascades.iter().map(|c| c[0] + c[1]).sum());
                }
            }
        }
        out(&format!("  verkehr {name}: {} Wagen unterwegs, bis {gezeichnet} auf 90 m, die Bahn fährt vorbei (ms: Median, 95. Perzentil)\n", st.verkehr().wagen.len()));
        let [a, b] = &mut werte;
        for (was, i) in [("Szene vorbereiten (CPU)", 0), ("GPU", 1), ("  davon Schatten", 2)] {
            let ((x, xs), (y, ys)) = (mitte(&mut a[i]), mitte(&mut b[i]));
            out(&format!("    {was:<26} mit {x:6.2} {xs:6.2}   ohne {y:6.2} {ys:6.2}   mehr {:5.2}\n", x - y));
        }
        let [x, y] = &mut takt;
        let ((x, xs), (y, ys)) = (mitte(x), mitte(y));
        out(&format!("    {:<26} mit {x:6.3} {xs:6.3}   ohne {y:6.3} {ys:6.3}\n", "Takt des Spiels"));
    }
    let (t, m, _) = st.sz.gpu_speicher();
    out(&format!("  verkehr: am Ende {:.0} MB Texturen, {:.0} MB Meshes auf der GPU mit den Zellen\n", t as f64 / 1e6, m as f64 / 1e6));
    Ok(())
}

pub fn run(dir: &str) -> i32 {
    match bauen(dir) {
        Ok(mut st) => {
            bahn(&mut st);
            wagen(&mut st);
            strassen(&mut st);
            am_hang(&mut st);
            out(&format!("game2 --verkehr-bilder: {} Fehler\n", st.fehler));
            i32::from(st.fehler > 0)
        }
        Err(e) => {
            out(&format!("game2 --verkehr-bilder: {e}\n"));
            1
        }
    }
}

/// (the group verkehr) the tram and each kind of vehicle drawn offscreen before the camera without the town's cells: the picture with
/// them is another one than without.  None: no baked world with the models, or no GPU
pub fn gezeichnet() -> Option<Result<Vec<(String, f64)>, String>> {
    let welt = Welt::laden(&crate::welt::ordner()?).ok()?;
    if !welt.hat_modell("bahn") || !welt.hat_modell("pferd") || device().is_err() {
        return None;
    }
    let lauf = || -> Result<Vec<(String, f64)>, String> {
        let e = |x: gpu::GpuError| format!("{x}");
        let mut st = bauen("")?;
        st.off = Off::new(&st.dev, 480, 270).map_err(e)?;
        let mut out = Vec::new();
        for art in [None, Some(Sorte::Tourer), Some(Sorte::Lieferwagen), Some(Sorte::Droschke), Some(Sorte::Karren)] {
            let l = match art {
                None => {
                    st.bis(400, &|_| false);
                    let b = st.bahn();
                    b.lage(b.s_vor)
                }
                Some(a) => {
                    st.verkehr().nur_einer(a, 0, 8.0);
                    st.bis(120, &|_| false);
                    let Some(w) = st.verkehr().wagen.first() else { return Err(format!("{a:?} ist nicht da")) };
                    w.lage_vor().wagen
                }
            };
            let m = Moment::von(&st.s);
            st.sz.bild.setzen(&st.s, &m, &m, 1.0, Default::default(), &[]);
            st.sz.bild.figur = None;
            st.sz.bild.zeit = Tageszeit::Morgen;
            st.sz.bild.ansicht = ansicht(l.transform_point(Vec3::new(-6.0, 1.8, 6.0)), l.transform_point(Vec3::new(0.0, 1.0, 0.8)));
            st.sz.bild.fov = 0.8;
            let mut bilder = Vec::new();
            for mit in [true, false] {
                st.sz.bild.leben = if mit { LebenBild::von(&st.s) } else { LebenBild::default() };
                for k in 0..3 {
                    if let Some(i) = st.off.frame(&st.dev, &mut st.sz, k == 2).map_err(e)? {
                        bilder.push(i);
                    }
                }
            }
            let anders = bilder[0].chunks_exact(4).zip(bilder[1].chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 12)).count();
            out.push((art.map_or(String::from("die Bahn"), |a| format!("{a:?}")), anders as f64 / (480.0 * 270.0)));
        }
        Ok(out)
    };
    Some(lauf())
}

fn bauen(dir: &str) -> Result<Studio, String> {
    let welt = Arc::new(Welt::laden(&crate::welt::ordner().ok_or("keine gebackene Welt")?)?);
    let s = crate::t_verkehr::platte()?;
    let mut sz = Szene::neu(Some(welt), s.orte.clone(), None)?;
    sz.fuhrpark = true;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let (w, h) = aufloesung();
    let off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    let nur = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    Ok(Studio { dev, s, sz, off, dir: String::from(dir.trim_end_matches(['/', '\\'])), nur, fehler: 0 })
}

/// the tram at the market, the station, in the curve, on the way up to the castle, inside
fn bahn(st: &mut Studio) {
    let offen = |s: &Spiel| s.leben.as_ref().is_some_and(|l| matches!(l.bahn.phase, Phase::Halt(_)) && (l.bahn.gitter[0] == 1.0 || l.bahn.gitter[1] == 1.0));
    let halt = |st: &mut Studio, k: usize, richtung: i8| {
        let b = st.bahn();
        let s = b.linie.halte[k].s - 20.0 * richtung as f64;
        (b.s, b.s_vor, b.v, b.a, b.ziel, b.phase, b.richtung) = (s, s, 0.0, 0.0, k, Phase::Fahrt, richtung);
        (b.platz, b.stange, b.gitter) = (richtung as f64, if richtung > 0 { 0.0 } else { 1.0 }, [0.0; 2]);
        let p = b.lage(b.linie.halte[k].s).pos;
        st.fokus(p + Vec3::new(0.0, 0.0, 9.0));
        st.bis(3600, &offen)
    };
    if ["bahn_markt", "bahn_innen", "bahn_fuehrer", "bahn_einstieg", "bahn_dach"].iter().any(|n| st.will(n)) {
        halt(st, 3, 1);
        st.am_wagen("bahn_markt", [-9.5, 1.75, 9.5], [0.2, 1.9, 0.4], 46.0);
        st.am_wagen("bahn_markt_rathaus", [-11.0, 1.9, -9.0], [1.0, 2.6, 1.5], 50.0);
        st.am_wagen("bahn_einstieg", [-3.4, 1.55, -1.2], [-0.7, 1.0, -3.0], 46.0);
        st.am_wagen("bahn_innen", [-0.1, 2.35, -2.05], [0.05, 1.55, 2.0], 66.0);
        st.am_wagen("bahn_fuehrer", [-1.9, 2.1, 5.6], [0.05, 1.65, 3.5], 40.0);
        st.am_wagen("bahn_fuehrer_hinten", [-0.75, 2.35, 2.5], [0.1, 1.45, 3.9], 60.0);
        st.am_wagen("bahn_dach", [-6.0, 5.6, -8.5], [0.0, 4.2, -1.0], 46.0);
    }
    if st.will("bahn_bahnhof") {
        halt(st, 0, -1);
        st.am_wagen("bahn_bahnhof", [-8.5, 1.8, 11.0], [0.0, 2.3, -2.0], 50.0);
        // the driver on his way to the other end, the pole swinging round
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|l| l.bahn.platz > 0.15));
        st.am_wagen("bahn_bahnhof_wechsel", [-7.5, 2.4, -8.5], [0.0, 2.6, 0.0], 52.0);
    }
    if st.will("bahn_ulmen") {
        halt(st, 1, 1);
        st.am_wagen("bahn_ulmenstrasse", [-5.6, 1.75, 12.5], [0.6, 2.0, 1.0], 42.0);
    }
    if st.will("bahn_bogen") || st.will("bahn_schloss") {
        halt(st, 6, 1);
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|l| l.bahn.s > 1012.0));
        st.am_wagen("bahn_bogen", [-7.0, 1.8, 13.0], [0.0, 1.9, 0.0], 44.0);
        st.am_wagen("bahn_bogen_oben", [10.0, 9.0, -12.0], [0.0, 1.0, 0.5], 46.0);
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|l| l.bahn.s > 1120.0));
        st.am_wagen("bahn_schlossstrasse", [-4.6, 1.7, -13.0], [0.4, 2.3, 4.0], 46.0);
    }
}

/// one vehicle alone, on its way over the market (in the sun there, no mast in front of it)
fn am_markt(st: &mut Studio, sorte: Sorte, farbe: u8, weit: f64) -> bool {
    let netz = st.verkehr().netz.clone();
    let Some(spur) = netz.spuren.iter().position(|s| s.strasse == "Hohe Straße" && s.weg.bei(0.0).1[0] > 0.0) else { return false };
    let von = netz.spuren[spur].weg.laenge() - 24.0;
    st.verkehr().nur_einer(sorte, spur as u16, von);
    st.verkehr().wagen[0].farbe = farbe;
    st.fokus(Vec3::new(-262.0, 0.0, 4.0));
    let b = st.bahn();
    (b.s, b.s_vor, b.v, b.ziel, b.phase) = (900.0, 900.0, 0.0, 6, Phase::Fahrt);
    st.bis(60 * 90, &|s| {
        s.leben.as_ref().is_some_and(|l| l.verkehr.wagen.first().is_none_or(|w| matches!(w.route[w.i], game2_core::netz::Stueck::Weg(_)) && w.s > weit))
    })
}

/// each vehicle near, under way over the market
fn wagen(st: &mut Studio) {
    // [name, kind, colour, the views: name, eye and target in the vehicle's frame (+z ahead, +x to its left), field of view]
    type Sicht = (&'static str, [f64; 3], [f64; 3], f64);
    const AUTO: [Sicht; 3] = [("vorn", [-3.4, 1.75, 4.2], [0.0, 0.9, 0.0], 40.0), ("seite", [-5.4, 1.5, -0.6], [0.0, 1.0, 0.0], 42.0), ("fahrer", [-1.9, 1.95, 1.7], [-0.2, 1.35, 0.1], 38.0)];
    const GESPANN: [Sicht; 4] = [("vorn", [-4.6, 1.8, 6.6], [0.0, 1.0, 1.5], 40.0), ("seite", [-7.0, 1.6, 1.2], [0.0, 1.05, 1.2], 42.0), ("kutscher", [-2.3, 2.1, 2.6], [0.0, 1.5, 0.6], 40.0), ("hinten", [-3.6, 2.2, -4.4], [0.0, 1.0, 0.6], 42.0)];
    let liste: [(&str, Sorte, u8, &[Sicht]); 8] = [
        ("wagen_tourer_blau", Sorte::Tourer, 0, &AUTO),
        ("wagen_tourer_rot", Sorte::Tourer, 1, &AUTO[..1]),
        ("wagen_lieferwagen", Sorte::Lieferwagen, 0, &AUTO),
        ("wagen_lieferwagen_gruen", Sorte::Lieferwagen, 1, &AUTO[..1]),
        ("wagen_droschke", Sorte::Droschke, 0, &GESPANN),
        ("wagen_droschke_rot", Sorte::Droschke, 1, &GESPANN[..1]),
        ("wagen_karren_faesser", Sorte::Karren, 0, &GESPANN),
        ("wagen_karren_saecke", Sorte::Karren, 1, &GESPANN[1..3]),
    ];
    for (name, sorte, farbe, sichten) in liste {
        if !st.will(name) {
            continue;
        }
        am_markt(st, sorte, farbe, 14.0);
        let Some(l) = st.verkehr().wagen.first().map(|w| w.lage_vor().wagen) else { continue };
        for (sn, eye, ziel, fov) in sichten {
            st.schuss(&format!("{name}_{sn}"), l.transform_point(Vec3::new(eye[0], eye[1], eye[2])), l.transform_point(Vec3::new(ziel[0], ziel[1], ziel[2])), *fov);
        }
    }
    // the gaits: eight pictures of a round, the walk and the trot
    for (name, sorte) in [("gang_schritt", Sorte::Karren), ("gang_trab", Sorte::Droschke)] {
        if !st.will(name) {
            continue;
        }
        am_markt(st, sorte, 0, 12.0);
        for k in 0..8 {
            let Some(l) = st.verkehr().wagen.first().map(|w| w.lage_vor().pferd) else { break };
            st.schuss(&format!("{name}_{k}"), l.transform_point(Vec3::new(-6.0, 1.35, 0.1)), l.transform_point(Vec3::new(0.0, 0.95, 0.1)), 26.0);
            for _ in 0..7 {
                st.s.tick(&Eingabe::default());
            }
        }
    }
}

/// (terrain wave) the town's steepest street: each kind of vehicle uphill and downhill, the tram on its steepest piece, from the side and
/// from the pavement
fn am_hang(st: &mut Studio) {
    let netz = st.verkehr().netz.clone();
    let g = netz.gelaende.clone();
    let steil = crate::t_gelaende::steile(&netz, 6);
    for (name, sorte) in [("hang_tourer", Sorte::Tourer), ("hang_lieferwagen", Sorte::Lieferwagen), ("hang_droschke", Sorte::Droschke), ("hang_karren", Sorte::Karren)] {
        if !st.will(name) {
            continue;
        }
        for (was, auf) in [("auf", true), ("ab", false)] {
            let Some(x) = steil.iter().find(|x| x.auf == auf && x.s > 34.0) else { continue };
            st.verkehr().nur_einer(sorte, x.spur as u16, x.s - 20.0);
            st.fokus(Vec3::new(x.ort[0], 0.0, x.ort[1]));
            let b = st.bahn();
            (b.s, b.s_vor, b.v, b.ziel, b.phase) = (100.0, 100.0, 0.0, 1, Phase::Fahrt);
            let spur = x.spur as u16;
            let da = st.bis(60 * 60, &|s| s.leben.as_ref().is_some_and(|l| l.verkehr.wagen.first().is_none_or(|w| w.route.get(w.i) != Some(&game2_core::netz::Stueck::Spur(spur)) || w.s >= x.s)));
            let Some(w) = st.verkehr().wagen.first().filter(|_| da) else { continue };
            let l = w.lage_vor().wagen;
            let von = |p: [f64; 3]| {
                let q = l.transform_point(Vec3::new(p[0], 0.0, p[2]));
                Vec3::new(q.x, g.hoehe(q.x, q.z) + p[1], q.z)
            };
            out(&format!("  {name}_{was}: ({:.0}, {:.0}), {:.1} %, {:.1} m/s\n", x.ort[0], x.ort[1], x.hang * 100.0, w.v));
            st.schuss(&format!("{name}_{was}"), von([-5.5, 1.5, 0.8]), von([0.0, 0.9, 0.8]), 56.0);
        }
    }
    if st.will("hang_bahn") {
        let l = st.bahn().linie.clone();
        let mut s = 20.0;
        let mut am = (0.0, 0.0);
        while s < l.weg.laenge() - 20.0 {
            let k = l.steigung(s, 8.0).abs();
            if k > am.0 {
                am = (k, s);
            }
            s += 1.0;
        }
        let ende = l.halte.len() - 1;
        let b = st.bahn();
        let von = am.1 - 40.0;
        (b.s, b.s_vor, b.v, b.phase, b.richtung, b.platz, b.stange, b.gitter) = (von, von, 0.0, Phase::Fahrt, 1, 1.0, 0.0, [0.0; 2]);
        b.ziel = l.halte.iter().position(|h| h.s > am.1).unwrap_or(ende);
        let p = l.weg.bei(am.1).0;
        // (not on the rails: he would stand before it)
        st.fokus(Vec3::new(p[0], 0.0, p[1] + 12.0));
        st.bis(3600, &|s| s.leben.as_ref().is_some_and(|b| b.bahn.s >= am.1));
        let lage = st.bahn().lage(am.1);
        let ab = |p: [f64; 3]| {
            let q = lage.transform_point(Vec3::new(p[0], 0.0, p[2]));
            Vec3::new(q.x, g.hoehe(q.x, q.z) + p[1], q.z)
        };
        out(&format!("  hang_bahn: bei {:.0} m ({:.0}, {:.0}), {:.1} %\n", am.1, p[0], p[1], am.0 * 100.0));
        st.schuss("hang_bahn_seite", ab([-7.5, 1.6, 1.0]), ab([0.0, 1.9, 0.5]), 66.0);
        st.schuss("hang_bahn_raeder", ab([-3.6, 0.7, 0.0]), ab([0.0, 0.4, 0.0]), 70.0);
        st.schuss("hang_bahn_vorn", ab([-4.5, 1.7, 15.0]), ab([0.0, 2.4, 0.0]), 50.0);
        st.schuss("hang_bahn_dach", ab([-7.0, 6.5, -10.0]), ab([0.0, 4.2, -1.0]), 50.0);
    }
}

/// the streets with their traffic: the market, the Bahnhofstraße, the Hohe Straße
fn strassen(st: &mut Studio) {
    // [name, eye, target, field of view]
    let orte: [(&str, Vec3, Vec3, f64); 4] = [
        ("strasse_markt", Vec3::new(-236.0, 2.3, 4.5), Vec3::new(-268.0, 0.9, -14.0), 48.0),
        ("strasse_markt_ost", Vec3::new(-276.0, 2.2, 2.0), Vec3::new(-238.0, 0.9, -16.0), 48.0),
        ("strasse_bahnhofstrasse", Vec3::new(-556.0, 2.0, 14.2), Vec3::new(-620.0, 1.0, 6.0), 40.0),
        ("strasse_hohe_strasse", Vec3::new(-330.0, 2.1, -13.6), Vec3::new(-390.0, 0.9, -2.6), 42.0),
    ];
    for (name, eye, ziel, fov) in orte {
        if !st.will(name) {
            continue;
        }
        // (the town's whole traffic anew, and time until enough of it is in the picture, the tram counts as one)
        match crate::t_verkehr::platte() {
            Ok(s) => st.s = s,
            Err(_) => continue,
        }
        let (eye, ziel) = (st.s.orte.gelaende.welt(eye), st.s.orte.gelaende.welt(ziel));
        st.fokus(eye);
        let vorn = (ziel - eye).normalize_or_zero();
        let im_bild = move |p: Vec3| {
            let d = p + Vec3::new(0.0, 1.0, 0.0) - eye;
            let l = d.length();
            (7.0..42.0).contains(&l) && d.dot(vorn) > 0.955 * l
        };
        for n in [4, 3, 2, 1] {
            let da = st.bis(60 * 60 * 10, &|s| {
                s.takt > 600 && s.leben.as_ref().is_some_and(|l| l.verkehr.wagen.iter().filter(|w| im_bild(w.ort())).count() + usize::from(im_bild(l.bahn.lage(l.bahn.s).pos)) >= n)
            });
            if da {
                out(&format!("  {name}: {n} Fahrzeuge im Bild nach {:.0} s\n", st.s.takt as f64 / 60.0));
                break;
            }
        }
        st.schuss(name, eye, ziel, fov);
    }
}

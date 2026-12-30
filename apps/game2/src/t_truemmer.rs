// t_truemmer -- how buildings that were hit look
//
//   game2 --test landstrich --teil truemmerbild     their meshes: the same to the last bit where nothing happened, no face over a tile that is gone, no gap
//                                                   where one stands, how many points in each stage
//   --schaden N[xKG][b],..                          (t_hausbild.rs --schau) N shells of KG kilograms into the building (9 if not said), b: then it burns; 0: whole,
//                                                   with its rooms, its doors open so far (--offen 1.3); pX
//                                                   (0 .. 1): made up holes instead.  --tafelstand: what stands of each sheet
//   game2 --ruinen DIR --landstrich SEED            a sheet: ARTEN side by side, each after STUFEN (with --schau, --schaden, --seiten others)
//   game2 --landstrich-bilder DIR --landstrich SEED --truemmer [--anteil 0.3,0.8] [--weit 420] [--brennt 60] [--zeiten abend,nacht] [--messen] [--speicher] [--nur NAME,..]
//                                                   the middle of the largest city as it was, then with these shares of its houses in ruins; --einsturz: three
//                                                   houses there as they are hit and fall, moment by moment

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::zerstoerung::werk::Werk;
use game2_core::zerstoerung::{werk, HausNr, Klasse, Schaden, Zerstoerung};
use landstrich::aufbau::Fuell;
use landstrich::orte::OrtArt;
use physics::Vec3;

use crate::bild_land::haeuser::form::{wuerfel, Bauplatz};
use crate::bild_land::haeuser::schnitt::{self, Blaetter};
use crate::bild_land::haeuser::truemmer::{self, Lage};
use crate::bild_land::haeuser::{self, zellen, Stufe};
use crate::bild_land::Welt;
use crate::bilder::{ansicht, aufloesung, speichern, Studio};
use crate::luft::Tageszeit;
use crate::out;
use crate::t_jet_bilder::{zeit, Foto};

/// what the sheet has: kinds of buildings, what is fired at each
pub const ARTEN: &str = "stadthaus,wohnhaus,mehrfamilienhaus,plattenbau,buero,villa,bauernhaus,kirche,rathaus,schule,fabrik,halle";
pub const STUFEN: &str = "2,7,12b,30x25,70x60b";

/// what was fired at buildings as `was` says (the head of this file), after it came to rest
pub fn beschuss(land: Land, haeuser: &[HausNr], was: &str) -> Zerstoerung {
    let mut z = Zerstoerung::default();
    if let Some(p) = was.strip_prefix('p') {
        let wieviel = p.parse().unwrap_or(0.4);
        for &nr in haeuser.iter().filter(|h| werk::bricht(land, **h)) {
            let a = landstrich::aufbau::aufbau(&land.0.orte[nr.0 as usize].bestand, nr.1 as usize);
            let stand = landstrich::aufbau::probe_schaden(&a, nr.1 ^ 0x51, wieviel);
            z.setzen(nr, Schaden { stand: stand.into(), ..Schaden::default() });
        }
        return z;
    }
    let brennt = was.ends_with('b');
    let was = was.trim_end_matches('b');
    let (n, kg) = was.split_once('x').map_or((was.parse().unwrap_or(6), 9.0), |(n, k)| (n.parse().unwrap_or(6), k.parse().unwrap_or(9.0)));
    let mut takt = 0;
    for (m, &nr) in haeuser.iter().enumerate().filter(|h| werk::bricht(land, *h.1)) {
        let o = &land.0.orte[nr.0 as usize];
        let h = &o.bestand.haeuser[nr.1 as usize];
        let boden = werk::hausgrund(land, nr)[1];
        for k in 0..n {
            let w = |q: u32| wuerfel(nr.1 ^ (nr.0 as u32) << 16 ^ 0x2F1, k * 8 + q);
            let teile = o.bestand.teile(h);
            let t = &teile[(w(0) * teile.len() as f32) as usize % teile.len()];
            // (into a wall, mostly the front; every third one into the roof)
            let (halb, oben) = ([0.5 * t.breit, 0.5 * t.tief], t.traufe());
            let (u, v, y) = match k % 3 {
                0 => ((w(1) - 0.5) * 1.8 * halb[0], halb[1], (0.15 + 0.8 * w(2)) * oben),
                1 => ((w(1) - 0.5) * 1.6 * halb[0], (w(3) - 0.5) * 1.6 * halb[1], oben + 0.4 * t.dachhoch * w(2)),
                _ => (if w(4) < 0.5 { halb[0] } else { -halb[0] }, (w(1) - 0.5) * 1.8 * halb[1], (0.1 + 0.8 * w(2)) * oben),
            };
            let (x, zz) = (t.x - t.hin.1 * u + t.hin.0 * v, t.z + t.hin.0 * u + t.hin.1 * v);
            z.treffer(land, Vec3::new((o.x + x) as f64, boden + y as f64, (o.z + zz) as f64), -Vec3::Y, kg, 0.0, m as u32 * 100 + k + 1);
            for _ in 0..20 {
                takt += 1;
                z.tick(land, takt);
            }
        }
        if brennt {
            z.zuenden(land, nr, 7);
        }
    }
    z.abwarten(land, 60 * 60 * 30);
    z
}

/// a line about what became of a building
pub fn stand(z: &Zerstoerung, nr: HausNr) -> String {
    z.haus(nr).map_or_else(|| String::from("heil"), |s| alloc::format!("{:?}{}, {:.0} m³ gefallen", s.klasse, if s.brand.is_some() { ", brannte" } else { "" }, z.gefallen))
}

/// (t_hausbild.rs) a building with damage and its rubble into a Bauplatz, what that cost
/// `--neue-tueren`: how many buildings have a door that only their plan knows, what a plan costs
pub fn neue_tueren(land: Land) {
    let mut v: alloc::collections::BTreeMap<String, [f64; 3]> = alloc::collections::BTreeMap::new();
    for (o, ort) in land.0.orte.iter().enumerate().step_by(7) {
        for (k, h) in ort.bestand.haeuser.iter().enumerate().step_by(3) {
            let t = plat::time_us();
            let w = Werk::neu(land, (o as u16, k as u32));
            let e = v.entry(format!("{:?}", h.art)).or_default();
            *e = [e[0] + 1.0, e[1] + f64::from(u8::from(w.a.tueren.iter().any(|t| t.neu))), e[2] + (plat::time_us() - t) as f64];
        }
    }
    for (a, e) in &v {
        out(&format!("  {a}: {} Häuser, {:.1} % mit neuer Tür, {:.0} us je Plan\n", e[0], 100.0 * e[1] / e[0], e[2] / e[0]));
    }
}

/// `--plan`: a building's wings, rooms, outer sheets tile by tile (# wall, o pane, D door, T gate, . nothing)
fn plan(w: &Werk) {
    for (k, t) in w.trakte.iter().enumerate() {
        out(&format!("    Trakt {k}: {:.2} x {:.2} bei {:.2}, {:.2}, hin {:.2}, {:.2}, ab {:.2}, {} x {:.2}, {:?}, Merkmale {:x}\n", t.breit, t.tief, t.x, t.z, t.hin.0, t.hin.1, t.ab, t.geschosse, t.hoch, t.dach, t.merkmale));
    }
    for (k, q) in w.a.raeume.iter().enumerate() {
        out(&format!("    Raum {k:2} {:?}: Trakt {}, Stock {}, u {:.2} .. {:.2}, v {:.2} .. {:.2}, y {:.2} .. {:.2}\n", q.art, q.trakt, q.geschoss, q.von.0, q.bis.0, q.von.1, q.bis.1, q.unten, q.oben));
    }
    for s in &w.a.sohlen {
        out(&format!("    Sohle Trakt {}: u {:.2} .. {:.2}, v {:.2} .. {:.2}, oben {:.2}\n", s.trakt, s.von.0, s.bis.0, s.von.1, s.bis.1, s.oben));
    }
    for (k, t) in w.a.tafeln.iter().enumerate().filter(|t| matches!(t.1.rolle, landstrich::aufbau::Rolle::Aussen | landstrich::aufbau::Rolle::Innen)) {
        let (x, y) = (w.a.linien_x(t), w.a.linien_y(t));
        out(&format!("    Tafel {k} {:?} Trakt {} o {:.2?} u {:.2?} aussen {:.2?} dick {:.2?} {:.2} x {:.2}\n", t.rolle, t.trakt, t.o, t.u, t.aussen(), t.dick, x[x.len() - 1], y[y.len() - 1]));
        for j in (0..t.nv()).rev() {
            let zeile: String = (0..t.nu()).map(|i| match w.a.fuell[t.nr(i, j)] { Fuell::Stoff => '#', Fuell::Scheibe => 'o', Fuell::Tuer => 'D', Fuell::Tor => 'T', Fuell::Leer => '.' }).collect();
            out(&format!("      {:5.2} {zeile}\n", y[j]));
        }
    }
}

///
/// Returns the lamps that burn in it in the evening.
pub fn hinstellen(w: &Welt, bp: &mut Bauplatz, nr: HausNr, was: &str, stufe: Stufe) -> Vec<[f64; 3]> {
    let um = bp.um;
    let hin = |v: Vec<[f32; 3]>| v.into_iter().map(|l| [um[0] + l[0] as f64, l[1] as f64, um[1] + l[2] as f64]).collect();
    let mut brennt = Vec::new();
    let land = Land(w.l);
    if was == "0" {
        if crate::flag("--plan") {
            plan(&Werk::neu(land, nr));
        }
        // (whole, its doors open: what somebody sees who goes in)
        let (v, lampen) = truemmer::haus(w, bp, &Werk::neu(land, nr), Lage { innen: true, betreten: true, ..Lage::default() });
        haeuser::tueren::einsetzen(bp, &v, crate::arg("--offen").and_then(|w| w.parse().ok()).unwrap_or(1.3));
        out(&format!("  betreten: {} Türen, {} Lampen brennen abends, {} Punkte\n", v.len(), lampen.len(), bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>()));
        return hin(lampen);
    }
    let z = beschuss(land, &[nr], was);
    let zahl = |bp: &Bauplatz| bp.teile.iter().map(|t| t.1.0.len()).sum::<usize>();
    let t = plat::time_us();
    if let Some(s) = z.haus(nr) {
        if stufe == Stufe::Nah {
            let werk = schnitt::geerdet(Werk::mit(land, nr, Some(s)));
            if crate::flag("--tafelstand") {
                let vorher = Werk::mit(land, nr, Some(s));
                let um = bp.um;
                let bl = Blaetter::neu(&werk, truemmer::null(w, um, nr.0 as usize, nr.1 as usize), None);
                for (k, t) in werk.a.tafeln.iter().enumerate() {
                    for z in bl.v[k].kern.zuege() {
                        for (von, bis, l) in gerade(&z, bl.v[k].l) {
                            out(&format!("      gerade {l:.2} m: {:.2}, {:.2} bis {:.2}, {:.2}\n", von[0], von[1], bis[0], bis[1]));
                        }
                    }
                    let von = t.erste as usize;
                    let zahl = |w: &Werk, f: Fuell| (von..von + t.nu() * t.nv()).filter(|n| w.a.fuell[*n] == f && w.stand[*n] < schnitt::WEG).count();
                    out(&format!("    Tafel {k}: {:?} {:?} Trakt {} ab {:.1} m, {} x {}: Stoff {} (Kräfte {}), Scheiben {}\n", t.rolle, t.bauart, t.trakt, t.o[1], t.nu(), t.nv(), zahl(&werk, Fuell::Stoff), zahl(&vorher, Fuell::Stoff), zahl(&werk, Fuell::Scheibe)));
                }
            }
            let l = Lage::von(land, nr, s, !crate::flag("--grob"));
            brennt = truemmer::haus(w, bp, &werk, Lage { innen: l.innen && !crate::flag("--ohne-innen"), ..l }).1;
        } else {
            truemmer::weit(w, bp, nr, s, stufe);
        }
    } else {
        haeuser::haus(w, bp, nr.0 as usize, nr.1 as usize, stufe);
    }
    let (ms, punkte) = ((plat::time_us() - t) as f64 / 1e3, zahl(bp));
    schutt(w, bp, &z, nr, stufe);
    out(&format!("  Schaden {was}: {}; Bild {ms:.1} ms, {punkte} Punkte, mit Schutt {}\n", stand(&z, nr), zahl(bp)));
    if crate::flag("--stoffliste") {
        for (s, m) in &bp.teile {
            out(&format!("    {s:?}: {} Punkte, {} Dreiecke\n", m.0.len(), m.3.len() / 3));
        }
    }
    hin(brennt)
}

/// the rubble about a building
fn schutt(w: &Welt, bp: &mut Bauplatz, z: &Zerstoerung, nr: HausNr, stufe: Stufe) {
    let o = &w.l.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    let r = h.r as f64 + 6.0;
    let (x, y) = ((o.x + h.x) as f64, (o.z + h.z) as f64);
    let g = |v: f64| (v + 1e5) as i32 - 100_000;
    let brand = z.haus(nr).is_some_and(|s| s.brand.is_some());
    // (outside of the building: what lies in it is in its own picture)
    let teile = o.bestand.teile(h);
    let drin = |x: f64, y: f64| teile.iter().any(|t| t.ab < 0.05 && { let (u, v) = t.innen((x - o.x as f64) as f32, (y - o.z as f64) as f32); u.abs() < 0.5 * t.breit - 0.3 && v.abs() < 0.5 * t.tief - 0.3 });
    haeuser::schutt::decke(bp, &haeuser::schutt::Decke {
        von: [g(x - r), g(y - r)],
        bis: [g(x + r), g(y + r)],
        je: if stufe == Stufe::Nah { 0.5 } else { 1.0 },
        hoch: &|x, y| if drin(x, y) { -1.0 } else { z.auflage.an(x, y) as f32 },
        art: &|x, y| z.auflage.zelle(g(x), g(y)).art,
        boden: &|x, y| crate::bild_land::boden(w.l, x, y),
        brand,
        viele: if stufe == Stufe::Nah { 1.0 } else { 0.35 },
        korn: if stufe == Stufe::Nah { 5.0 } else { 0.0 },
        salz: nr.1,
    });
}

/// the largest city: its middle
pub fn stadtmitte(land: Land) -> [f64; 2] {
    let o = land.0.orte.iter().filter(|o| o.art == OrtArt::Grossstadt).max_by_key(|o| o.bestand.haeuser.len()).unwrap_or(&land.0.orte[0]);
    [o.x as f64, o.z as f64]
}

fn umkreis(land: Land, m: [f64; 2], weit: f64) -> Vec<HausNr> {
    let mut v = Vec::new();
    for (n, o) in land.0.orte.iter().enumerate().filter(|o| (o.1.x as f64 - m[0]).abs() < 6000.0 && (o.1.z as f64 - m[1]).abs() < 6000.0) {
        for (k, h) in o.bestand.haeuser.iter().enumerate() {
            let (x, y) = ((o.x + h.x) as f64 - m[0], (o.z + h.z) as f64 - m[1]);
            if x * x + y * y < weit * weit && werk::bricht(land, (n as u16, k as u32)) {
                v.push((n as u16, k as u32));
            }
        }
    }
    v
}

/// which share of buildings lost at least its roof, which was hit at all
fn anteil(z: &Zerstoerung, v: &[HausNr]) -> [f64; 2] {
    let n = v.len().max(1) as f64;
    [v.iter().filter(|h| z.haus(**h).is_some_and(|s| s.klasse >= Klasse::DachWeg)).count() as f64 / n, v.iter().filter(|h| z.haus(**h).is_some_and(|s| s.klasse != Klasse::Heil)).count() as f64 / n]
}

/// a town's damage that was worked out beside the game comes into it.  The game's clock goes on to that of the damage: its fires had only just begun otherwise
pub fn ins_spiel(s: &mut game2_core::spiel::Spiel, z: Zerstoerung) {
    s.takt = s.takt.max(z.uhr());
    if let Some(b) = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
        b.zerstoerung = z;
        b.nachholen(&mut s.sim);
    }
}

/// shells all over a city's middle until so many of its houses are ruins -> how many it took
pub fn beschuss_stadt(z: &mut Zerstoerung, land: Land, m: [f64; 2], weit: f64, soll: f64) -> u32 {
    let v = umkreis(land, m, weit);
    let mut n = 0u32;
    while anteil(z, &v)[0] < soll && n < 40_000 {
        for _ in 0..80 {
            n += 1;
            let w = |k: u32| wuerfel(0x5AD ^ n.wrapping_mul(0x9E37_79B9), k) as f64;
            // (they scatter about the middle: denser there)
            let (r, a) = (weit * physics::math::sqrt(w(0)) * (0.35 + 0.65 * w(1)), w(2) * core::f64::consts::TAU);
            let (s, c) = physics::math::sincos(a);
            let (x, y) = (m[0] + r * c, m[1] + r * s);
            let boden = crate::bild_land::boden(land.0, x, y);
            let hoch = z.dach(land, x as f32, y as f32) as f64;
            z.treffer(land, Vec3::new(x, boden + hoch * (0.3 + 0.7 * w(3)) + 0.2, y), -Vec3::Y, if n % 45 == 0 { 120.0 } else { 9.0 }, 0.0, n + 1);
            // (most burst among the houses, some on the ground)
            if n % 11 == 0 || n % 45 == 0 {
                crate::t_schutt::graben(z, land, x, y, if n % 45 == 0 { 120.0 } else { 9.0 }, n + 1);
            }
            let takt = z.takt();
            for k in 1..=5 {
                z.tick(land, takt + k);
            }
        }
        let takt = z.takt();
        for k in 1..=200 {
            z.tick(land, takt + k);
        }
    }
    // (--brennt SECONDS: photographed while it burns, else twenty minutes later)
    z.abwarten(land, 60 * crate::arg("--brennt").and_then(|s| s.parse().ok()).unwrap_or(60 * 20));
    let a = anteil(z, &v);
    out(&format!("  Beschuss: {n} Einschläge auf {} Häuser: {:.0} % ohne Dach oder schlimmer, {:.0} % getroffen\n", v.len(), 100.0 * a[0], 100.0 * a[1]));
    n
}

/// `--truemmer --einsturz`: a house hit by a large bomb, moment by moment: what flies, what falls, the dust
#[allow(clippy::type_complexity)]
fn einsturz(st: &mut Studio, f: &mut Foto, land: Land, i: usize, nr: HausNr, (o, hin, frei, tief, traufe): ([f64; 2], [f64; 2], f64, f64, f64)) -> Result<(), String> {
    let quer = [-hin[1], hin[0]];
    let ort = |v: f64, q: f64, h: f64| { let (x, y) = (o[0] + hin[0] * v + quer[0] * q, o[1] + hin[1] * v + quer[1] * q); Vec3::new(x, crate::bild_land::boden(land.0, x, y) + h, y) };
    let (auge, ziel) = (ort(tief + (0.8 * frei).min(26.0), 7.0, 2.2), ort(tief, 0.0, 0.5 * traufe));
    let mut bild = |st: &mut Studio, n: u32, name: Option<String>| -> Result<(), String> {
        st.bild(zeit());
        (st.sz.bild.im_panzer, st.sz.bild.ansicht, st.sz.bild.fov) = (false, ansicht(auge, ziel), 72.0 * core::f64::consts::PI / 180.0);
        match name {
            Some(name) => {
                let img = st.bild_lesen(n)?;
                f.fehler += u32::from(!speichern(f.dir, &name, &img, f.w, f.h));
                Ok(())
            }
            None => st.zeichnen(),
        }
    };
    bild(st, 30, Some(format!("einsturz{i}_000")))?;
    if let Some(b) = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
        for (n, (v, q, h, kg)) in [(tief - 0.8, -2.0, 2.0, 60.0f64), (tief - 2.5, 3.5, 5.0, 40.0)].into_iter().enumerate() {
            b.zerstoerung.treffer(land, ort(v, q, h), Vec3::new(-hin[0], 0.0, -hin[1]), kg, 0.0, 900 + 10 * i as u32 + n as u32);
        }
    }
    for t in 1..=420u32 {
        st.s.tick(&game2_core::spiel::Eingabe::default());
        let name = [3, 12, 24, 40, 60, 90, 140, 220, 420].contains(&t).then(|| format!("einsturz{i}_{t:03}"));
        if name.is_some() {
            if let Some(b) = st.s.karte.as_ref().and_then(|k| k.land_boden.as_ref()) {
                out(&format!("  Takt {t}: {} Stücke fallen, {} Wolken, {}\n", b.zerstoerung.stuecke.len(), b.zerstoerung.staub.len(), stand(&b.zerstoerung, nr)));
            }
        }
        bild(st, 0, name)?;
    }
    Ok(())
}

/// `--truemmer`: the middle of the largest city, whole and in ruins
pub fn stadt(dir: &str) -> Result<u32, String> {
    if crate::flag("--salve") {
        return crate::t_schutt::salve(dir);
    }
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let (w, h) = aufloesung();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::luft::wetter_arg();
    let land = st.s.karte.as_ref().and_then(|k| k.gelaende.land).ok_or("--landstrich fehlt")?;
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    let weit: f64 = crate::arg("--weit").and_then(|w| w.parse().ok()).unwrap_or(420.0);
    let m = stadtmitte(land);
    let boden = |x: f64, y: f64| crate::bild_land::boden(land.0, x, y);
    let hoch = |x: f64, y: f64, h: f64| Vec3::new(x, boden(x, y) + h, y);
    // ---- a street in it: before the house whose front has the most room before it
    let v = umkreis(land, m, 0.45 * weit);
    let vorn = |nr: HausNr| {
        let o = &land.0.orte[nr.0 as usize];
        let t = o.bestand.teile(&o.bestand.haeuser[nr.1 as usize])[0];
        let mut frei = 0.5 * t.tief;
        while frei < 40.0 && [-3.0f32, 0.0, 3.0].iter().all(|q| land.0.dach(o.x + t.x + t.hin.0 * (frei + 1.0) - t.hin.1 * q, o.z + t.z + t.hin.1 * (frei + 1.0) + t.hin.0 * q) == 0.0) {
            frei += 1.0;
        }
        ([(o.x + t.x) as f64, (o.z + t.z) as f64], [t.hin.0 as f64, t.hin.1 as f64], (frei - 0.5 * t.tief) as f64, 0.5 * t.tief as f64, t.traufe() as f64)
    };
    let mut gut: Vec<(f64, HausNr)> = v.iter().map(|n| (*n, vorn(*n))).filter(|q| q.1.2 > 9.0 && q.1.4 > 7.0).map(|(n, q)| { let d = [q.0[0] - m[0], q.0[1] - m[1]]; (d[0] * d[0] + d[1] * d[1], n) }).collect();
    gut.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let anteile: Vec<f64> = crate::arg("--anteil").unwrap_or_else(|| String::from("0.3,0.8")).split(',').filter_map(|a| a.parse().ok()).collect();
    if crate::flag("--einsturz") {
        for (i, nr) in gut.iter().map(|q| q.1).take(3).enumerate() {
            einsturz(&mut st, &mut f, land, i, nr, vorn(nr))?;
        }
        return Ok(f.fehler);
    }
    let mut z = Zerstoerung::default();
    for (k, soll) in core::iter::once(0.0).chain(anteile).enumerate() {
        if k == 0 && crate::flag("--nur-truemmer") {
            continue;
        }
        if soll > 0.0 {
            let t = plat::time_us();
            beschuss_stadt(&mut z, land, m, weit, soll);
            out(&format!("  gerechnet in {:.1} s: {}\n", (plat::time_us() - t) as f64 / 1e6, crate::t_schutt::stand(&z)));
            ins_spiel(&mut st.s, z.clone());
        }
        let p = (100.0 * soll) as u32;
        let mut bild = |st: &mut Studio, was: &str, von: Vec3, nach: Vec3, fov: f64| -> Result<(), String> {
            let name = format!("{was}_{p:02}");
            if !f.will(&name) {
                return Ok(());
            }
            if soll > 0.0 && was.starts_with("stadt") && crate::arg("--brennt").is_some() {
                // (its smoke in the wind)
                for _ in 0..240 {
                    st.s.tick(&game2_core::spiel::Eingabe::default());
                    st.bild(zeit());
                    (st.sz.bild.im_panzer, st.sz.bild.ansicht, st.sz.bild.fov) = (false, ansicht(von, nach), fov * core::f64::consts::PI / 180.0);
                    st.zeichnen()?;
                }
            }
            f.von(st, &name, von, nach, fov)?;
            crate::t_landstrich::messen(st, &name)?;
            // (--zeiten abend,nacht: the same again then)
            for t in crate::arg("--zeiten").iter().flat_map(|z| z.split(',')) {
                let Some(zeit) = Tageszeit::aus(t) else { continue };
                st.bild(zeit);
                let alt = st.sz.bild.fov;
                (st.sz.bild.im_panzer, st.sz.bild.ansicht, st.sz.bild.fov) = (false, ansicht(von, nach), fov * core::f64::consts::PI / 180.0);
                let img = st.bild_lesen(14)?;
                f.fehler += u32::from(!speichern(dir, &format!("{name}_{t}"), &img, w, h));
                st.sz.bild.fov = alt;
            }
            Ok(())
        };
        bild(&mut st, "stadt_9000", hoch(m[0] - 8500.0, m[1] + 2900.0, 520.0), hoch(m[0], m[1], 60.0), 14.0)?;
        bild(&mut st, "stadt_3000", hoch(m[0] - 2700.0, m[1] + 1300.0, 900.0), hoch(m[0], m[1], 0.0), 24.0)?;
        bild(&mut st, "stadt_800", hoch(m[0] - 640.0, m[1] + 480.0, 230.0), hoch(m[0], m[1], 0.0), 55.0)?;
        bild(&mut st, "stadt_300", hoch(m[0] - 230.0, m[1] + 150.0, 110.0), hoch(m[0], m[1], 0.0), 60.0)?;
        // (houses that show something: the first ones of each class)
        let mut wahl: Vec<HausNr> = Vec::new();
        for c in [Klasse::Loecher, Klasse::DachWeg, Klasse::Ausgebrannt] {
            wahl.extend(gut.iter().map(|q| q.1).filter(|n| !wahl.contains(n) && z.haus(*n).is_some_and(|s| s.klasse == c)).take(2).collect::<Vec<_>>());
        }
        if k == 0 {
            wahl.extend(gut.iter().map(|q| q.1).take(3));
        }
        for (i, nr) in wahl.iter().enumerate() {
            out(&format!("  haus{i}: {}/{}, {}\n", nr.0, nr.1, stand(&z, *nr)));
            let (o, hin, frei, tief, traufe) = vorn(*nr);
            let quer = [-hin[1], hin[0]];
            let ort = |v: f64, q: f64, h: f64| hoch(o[0] + hin[0] * v + quer[0] * q, o[1] + hin[1] * v + quer[1] * q, h);
            // (in the street, not in the wall over there)
            let d = tief + (0.72 * frei).min(20.0);
            let leer = |v: f64, q: f64| [(0.0, 0.0), (1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)].iter().all(|e| land.0.dach((o[0] + hin[0] * (v + e.0) + quer[0] * (q + e.1)) as f32, (o[1] + hin[1] * (v + e.0) + quer[1] * (q + e.1)) as f32) == 0.0);
            let q = [9.0, -9.0, 6.0, -6.0, 3.0, -3.0].into_iter().find(|q| leer(d, *q) && leer(0.5 * (d + tief), 0.5 * q)).unwrap_or(0.0);
            bild(&mut st, &format!("haus{i}_30"), ort(d, q, 1.8), ort(tief, 0.0, 0.45 * traufe), 68.0)?;
            bild(&mut st, &format!("haus{i}_3"), ort(tief + 3.4, 2.2, 1.7), ort(tief - 0.5, -1.2, 2.6), 70.0)?;
            bild(&mut st, &format!("haus{i}_60"), ort(tief + 46.0, 27.0, 26.0), ort(tief - 2.0, 0.0, 0.3 * traufe), 52.0)?;
            bild(&mut st, &format!("haus{i}_150"), ort(tief + 105.0, 40.0, 75.0), ort(0.0, 0.0, 0.3 * traufe), 40.0)?;
        }
        // ---- holes in what is paved, heaps before the ruins (t_schutt.rs)
        if k > 0 {
            for (name, von, nach, fov) in crate::t_schutt::ansichten(land, &z, m, weit) {
                bild(&mut st, &name, von, nach, fov)?;
            }
        }
        out(&format!("  {}\n", st.sz.land_stand()));
        if crate::flag("--speicher") {
            crate::ledger::stand(&format!("Stadt zu {p} % zerstört"), &st.sz, &st.dev);
        }
    }
    Ok(f.fehler)
}

// ---- the checks

pub type Netze = Vec<(crate::bild_land::Stoff, crate::bild_weite::Netz)>;

/// where a ray first meets a mesh
fn strahl(netze: &[(crate::bild_land::Stoff, crate::bild_weite::Netz)], o: [f32; 3], d: [f32; 3], weit: f32) -> f32 {
    use crate::bild_land::haeuser::form::{kreuz, minus, punkt};
    let mut best = weit;
    for (_, m) in netze {
        for t in m.3.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
            let (e, f) = (minus(b, a), minus(c, a));
            let p = kreuz(d, f);
            let det = punkt(e, p);
            if det.abs() < 1e-9 {
                continue;
            }
            let s = minus(o, a);
            let u = punkt(s, p) / det;
            if !(-1e-4..=1.0001).contains(&u) {
                continue;
            }
            let q = kreuz(s, e);
            let v = punkt(d, q) / det;
            let w = punkt(f, q) / det;
            if v >= -1e-4 && u + v <= 1.0001 && w > 0.0 && w < best {
                best = w;
            }
        }
    }
    best
}

/// (a building somebody goes into) what of its outside stands in its rooms (railings, lamps, pillars are GLATT, BETON): room, stuff, a place of the colours' sheet, how much (m²), from where to
/// where it reaches in its wing's frame (across, up, along)
#[allow(clippy::type_complexity)]
fn fremdes(netze: &Netze, w: &Werk, null: [f32; 3]) -> Vec<(usize, crate::bild_land::Stoff, [f32; 2], f32, [[f32; 3]; 2])> {
    use crate::bild_land::haeuser::form::{kreuz, minus, punkt};
    use crate::bild_land::haeuser::stoffe;
    use landstrich::aufbau::Raumart;
    let mut v: Vec<(usize, crate::bild_land::Stoff, [f32; 2], f32, [[f32; 3]; 2])> = Vec::new();
    // (what a loggia takes of a room is outside: it has a glass wall)
    let loggien: Vec<(usize, [f32; 2], [f32; 3], f32)> = w.a.moebel.iter().filter(|m| m.art == landstrich::aufbau::moebel::LOGGIA).map(|m| { let (x, y) = w.trakte[w.a.raeume[m.raum as usize].trakt as usize].innen(m.ort[0], m.ort[2]); (m.raum as usize, [x, y], m.halb, m.ort[1]) }).collect();
    for (s, m) in netze.iter().filter(|m| ![stoffe::GLATT, stoffe::BETON, stoffe::RAUM, stoffe::RAUMBRETT, stoffe::RAUMFLIESE, stoffe::RAUMBETON].contains(&m.0)) {
        // (joists under a ceiling are the room's own; a pane may stand a hand's breadth or two before its wall)
        let (oben, rand) = (if *s == stoffe::BALKEN { 0.22 } else { 0.08 }, if *s == stoffe::FENSTER { 0.35 } else { 0.14 });
        for d in m.3.chunks_exact(3) {
            let [a, b, c] = [d[0], d[1], d[2]].map(|i| m.0[i as usize]);
            let n = kreuz(minus(b, a), minus(c, a));
            let f = 0.5 * landstrich::math::sqrt(punkt(n, n));
            // (its middle and the middles of its halves)
            let p = |x: f32, y: f32, z: f32| minus([0, 1, 2].map(|k| a[k] * x + b[k] * y + c[k] * z), null);
            let q = [p(0.34, 0.33, 0.33), p(0.7, 0.15, 0.15), p(0.15, 0.7, 0.15), p(0.15, 0.15, 0.7)];
            for (k, r) in w.a.raeume.iter().enumerate().filter(|r| r.1.art != Raumart::Dachboden) {
                let t = &w.trakte[r.trakt as usize];
                let aussen = |x: f32, y: f32, h: f32| loggien.iter().any(|l| l.0 == k && (x - l.1[0]).abs() < l.2[0] + 0.1 && (y - l.1[1]).abs() < l.2[2] + 0.1 && h > l.3 - 0.1 && h < l.3 + 2.0 * l.2[1] + 0.1);
                let drin = |p: &[f32; 3]| { let (x, y) = t.innen(p[0], p[2]); !aussen(x, y, p[1]) && x > r.von.0 + rand && x < r.bis.0 - rand && y > r.von.1 + rand && y < r.bis.1 - rand && p[1] > r.unten + 0.08 && p[1] < r.oben - oben };
                let zahl = q.iter().filter(|p| drin(p)).count();
                if zahl > 0 {
                    let f = f * 0.25 * zahl as f32;
                    let e = q.iter().filter(|p| drin(p)).fold([[f32::MAX; 3], [f32::MIN; 3]], |e, p| { let i = t.innen(p[0], p[2]); let p = [i.0, p[1], i.1]; [[0, 1, 2].map(|c| e[0][c].min(p[c])), [0, 1, 2].map(|c| e[1][c].max(p[c]))] });
                    match v.iter_mut().find(|e| e.0 == k && e.1 == *s) {
                        Some(a) => { a.3 += f; a.4 = [[0, 1, 2].map(|c| a.4[0][c].min(e[0][c])), [0, 1, 2].map(|c| a.4[1][c].max(e[1][c]))] }
                        None => v.push((k, *s, m.2[d[0] as usize], f, e)),
                    }
                }
            }
        }
    }
    v.sort_unstable_by(|a, b| b.3.total_cmp(&a.3));
    v
}

/// does a wall of the plan stand between two places
fn wand_dazwischen(w: &Werk, waende: &[&schnitt::Blatt], a: [f32; 3], b: [f32; 3]) -> bool {
    waende.iter().any(|q| {
        let tief = |p: [f32; 3]| (0..3).map(|k| (p[k] - q.e.o[k]) * q.e.n[k]).sum::<f32>();
        let (x, y) = (tief(a), tief(b));
        if (x > 0.0) == (y > 0.0) {
            return false;
        }
        let m = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * x / (x - y));
        let an = |r: [f32; 3]| (0..3).map(|k| (m[k] - q.e.o[k]) * r[k]).sum::<f32>();
        let (u, v) = (an(q.e.u), an(q.e.v));
        u >= 0.0 && v >= 0.0 && u <= q.l[0] && v <= q.l[1] && { let (i, j) = q.kern.kachel(u, v); w.a.fuell[q.t.nr(i, j)] != Fuell::Leer }
    })
}

/// ways from room to room between wings that something of the picture bars: (how many of how many tiles, where).  And, that this sees walls at all: how many
/// tiles of wall between rooms it is stopped by, of how many
fn zugemauert(netze: &Netze, w: &Werk, null: [f32; 3]) -> (usize, usize, String, [usize; 2]) {
    use crate::bild_land::haeuser::form::{kreuz, minus, plus, punkt, V};
    use crate::bild_land::haeuser::bruch::Lage as _;
    use landstrich::aufbau::Rolle;
    let bl = Blaetter::neu(w, [0.0; 3], None);
    let raum = |p: V| w.a.raeume.iter().position(|r| { let (u, v) = w.trakte[r.trakt as usize].innen(p[0], p[2]); u > r.von.0 && u < r.bis.0 && v > r.von.1 && v < r.bis.1 && p[1] > r.unten + 0.2 && p[1] < (r.unten + 1.9).min(r.oben) });
    let (mut zahl, mut zu, mut wo) = (0, 0, String::new());
    let mut wand = [0usize; 2];
    let waende: Vec<_> = bl.v.iter().filter(|b| matches!(b.t.rolle, Rolle::Aussen | Rolle::Innen) && b.e.n[1].abs() < 0.3).collect();
    for (n, b) in bl.v.iter().enumerate().filter(|b| b.1.t.rolle == Rolle::Aussen && b.1.e.n[1].abs() < 0.3) {
        let (nu, dick) = (b.t.nu(), b.t.dick[0] + b.t.dick[1]);
        for k in (0..nu * b.t.nv()).filter(|k| matches!(w.a.fuell[b.t.nr(k % nu, k / nu)], Fuell::Leer | Fuell::Stoff)) {
            let offen = w.a.fuell[b.t.nr(k % nu, k / nu)] == Fuell::Leer;
            let m = w.a.mitte(&b.t, k % nu, k / nu);
            let (von, bis) = (b.e.p(m[0], m[1], 0.25), b.e.p(m[0], m[1], -dick - 0.10));
            let (Some(x), Some(y)) = (raum(b.e.p(m[0], m[1], 0.6)), raum(b.e.p(m[0], m[1], -dick - 0.4))) else { continue };
            // (the other wing's own wall may stand there)
            if x == y || offen && wand_dazwischen(w, &waende, b.e.p(m[0], m[1], 0.6), b.e.p(m[0], m[1], -dick - 0.4)) {
                continue;
            }
            zahl += usize::from(offen);
            let weg = minus(bis, von);
            let trifft = netze.iter().any(|(_, m)| m.3.chunks_exact(3).any(|d| {
                let [a, e, c] = [d[0], d[1], d[2]].map(|i| m.0[i as usize]);
                let (p, q) = (minus(e, a), minus(c, a));
                let h = kreuz(weg, q);
                let det = punkt(p, h);
                if det.abs() < 1e-7 {
                    return false;
                }
                let s = minus(plus(von, null), a);
                let u = punkt(s, h) / det;
                let g = kreuz(s, p);
                let (v, t) = (punkt(weg, g) / det, punkt(q, g) / det);
                u > 0.0 && v > 0.0 && u + v < 1.0 && t > 0.0 && t < 1.0
            }));
            if !offen {
                wand = [wand[0] + usize::from(trifft), wand[1] + 1];
                continue;
            }
            if trifft {
                zu += 1;
                if wo.len() < 200 {
                    wo += &format!(" [Tafel {n} {}/{} {:.1} hoch, Räume {x} und {y}]", k % nu, k / nu, von[1]);
                }
            }
        }
    }
    (zu, zahl, wo, wand)
}

/// where a room ends without a wall and nothing goes on there (a part of its wing no plan reaches, deeper than a niche): how many metres, in which rooms
fn ins_leere(w: &Werk) -> (f32, String) {
    use landstrich::aufbau::{Raumart, Rolle};
    let bl = Blaetter::neu(w, [0.0; 3], None);
    let waende: Vec<_> = bl.v.iter().filter(|b| matches!(b.t.rolle, Rolle::Aussen | Rolle::Innen) && b.e.n[1].abs() < 0.3).collect();
    let zu = |a: [f32; 3], b: [f32; 3]| wand_dazwischen(w, &waende, a, b);
    let (mut weit, mut wo) = (0.0, String::new());
    for (n, r) in w.a.raeume.iter().enumerate().filter(|r| r.1.art != Raumart::Dachboden) {
        let t = &w.trakte[r.trakt as usize];
        if t.hat(landstrich::typen::merkmal::RUND) {
            continue;
        }
        let ort = |u: f32, v: f32| [t.x - t.hin.1 * u + t.hin.0 * v, r.unten + 1.2, t.z + t.hin.0 * u + t.hin.1 * v];
        let im_haus = |p: [f32; 3]| w.trakte.iter().enumerate().any(|(k, q)| k != r.trakt as usize && { let (a, b) = q.innen(p[0], p[2]); a.abs() < 0.5 * q.breit && b.abs() < 0.5 * q.tief && p[1] > q.ab && p[1] < q.traufe() });
        let im_raum = |p: [f32; 3]| w.a.raeume.iter().any(|q| { let (a, b) = w.trakte[q.trakt as usize].innen(p[0], p[2]); a > q.von.0 - 0.2 && a < q.bis.0 + 0.2 && b > q.von.1 - 0.2 && b < q.bis.1 + 0.2 && p[1] > q.unten - 0.3 && p[1] < q.oben + 0.3 });
        let mut hier = 0.0;
        for seite in 0..4 {
            let quer = seite & 1 == 0;
            let (lo, hi) = if quer { (r.von.0, r.bis.0) } else { (r.von.1, r.bis.1) };
            let rand = match seite { 0 => r.bis.1, 1 => r.bis.0, 2 => r.von.1, _ => r.von.0 };
            let s = if seite < 2 { 1.0f32 } else { -1.0 };
            for k in 0..((hi - lo) / 0.4) as usize {
                let a = lo + (k as f32 + 0.5) * 0.4;
                let p = |weg: f32| if quer { ort(a, rand + s * weg) } else { ort(rand + s * weg, a) };
                let (u, v) = t.innen(p(0.8)[0], p(0.8)[2]);
                if u.abs() < 0.5 * t.breit - 0.45 && v.abs() < 0.5 * t.tief - 0.45 && !im_raum(p(0.8)) && !im_haus(p(0.8)) && !zu(p(-0.15), p(1.4)) {
                    hier += 0.4;
                }
            }
        }
        if hier > 0.5 {
            weit += hier;
            wo += &format!(" [Raum {n} {:?}: {hier:.1} m]", r.art);
        }
    }
    (weit, wo)
}

/// windows a wall stands before inside: (how many, of how many, which)
fn verdeckt(netze: &Netze, w: &Werk, null: [f32; 3]) -> (usize, usize, String) {
    use crate::bild_land::haeuser::bruch::Lage as _;
    use crate::bild_land::haeuser::{innen, stoffe};
    let raum: Netze = netze.iter().filter(|m| m.0 == stoffe::RAUM).cloned().collect();
    let bl = Blaetter::neu(w, null, None);
    let (mut zu, mut alle, mut wo) = (0, 0, String::new());
    for (n, b) in bl.v.iter().enumerate().filter(|b| b.1.t.rolle == landstrich::aufbau::Rolle::Aussen && b.1.e.n[1].abs() < 0.2) {
        let dick = b.t.dick[0] + b.t.dick[1];
        // (what is near this sheet)
        let nah: Netze = raum.iter().map(|(s, m)| {
            let mut m = m.clone();
            let tief = |i: u32| { let p = m.0[i as usize]; (0..3).map(|k| (p[k] - b.e.o[k]) * b.e.n[k]).sum::<f32>() };
            let v: Vec<u32> = m.3.chunks_exact(3).filter(|t| t.iter().any(|i| tief(*i) > -dick - 0.12) && t.iter().any(|i| tief(*i) < 0.05)).flatten().copied().collect();
            m.3 = v;
            (*s, m)
        }).collect();
        for (q, _) in innen::oeffnungen(&bl, &b.t).into_iter().filter(|q| q.1 == Fuell::Scheibe) {
            // (beside its posts and bars: seven by five places of it)
            let (x, y) = ([b.kern.x[q[0]], b.kern.x[q[2]]], [b.kern.y[q[1]], b.kern.y[q[3]]]);
            let (mut da, mut hinter) = (0, 0);
            for k in 0..35 {
                let m = [x[0] + (x[1] - x[0]) * ((k % 7) as f32 + 0.62) / 7.24, y[0] + (y[1] - y[0]) * ((k / 7) as f32 + 0.62) / 5.24];
                let p = b.e.p(m[0], m[1], -dick - 0.10);
                // (a room is behind it)
                let o = [p[0] - null[0], p[1] - null[1], p[2] - null[2]];
                if w.a.raeume.iter().any(|r| { let (x, y) = w.trakte[r.trakt as usize].innen(o[0], o[2]); x > r.von.0 && x < r.bis.0 && y > r.von.1 && y < r.bis.1 && o[1] > r.unten && o[1] < r.oben }) {
                    da += 1;
                    hinter += usize::from(strahl(&nah, p, b.e.n, dick + 0.06) < dick + 0.05);
                }
            }
            if da < 12 {
                continue;
            }
            alle += 1;
            // (narrow panes between thick posts: four of seven)
            if hinter * 10 > da * 7 {
                zu += 1;
                if zu < 5 {
                    wo += &format!(" [Tafel {n}, Trakt {}, {:.1} m quer, {:.1} m hoch: {hinter} von {da}]", b.t.trakt, x[0], b.t.o[1] + y[0]);
                }
            }
        }
    }
    (zu, alle, wo)
}

/// what hangs in the air: pieces of a mesh that nothing joins to what stands on the ground (`boden`: its height).  Each: its box, its material, a place of the
/// colours' sheet.  Two faces join when they come within `je` or so
pub fn schwebend(netze: &Netze, boden: f32, je: f32) -> Vec<([f32; 3], [f32; 3], crate::bild_land::Stoff, [f32; 2])> {
    use alloc::collections::BTreeMap;
    fn wurzel(v: &mut [u32], mut i: u32) -> u32 {
        while v[i as usize] != i {
            v[i as usize] = v[v[i as usize] as usize];
            i = v[i as usize];
        }
        i
    }
    // (the cells each face goes through, sorted: a building has a million of them)
    let mut feld: Vec<(u64, u32)> = Vec::new();
    let mut eltern: Vec<u32> = Vec::new();
    let mut kasten: Vec<([f32; 3], [f32; 3], crate::bild_land::Stoff, [f32; 2])> = Vec::new();
    let schluessel = |z: [i32; 3]| (z[0] as u64) << 42 | (z[1] as u64) << 21 | z[2] as u64;
    for (stoff, m) in netze {
        for t in m.3.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.0[i as usize]);
            let nr = eltern.len() as u32;
            eltern.push(nr);
            kasten.push(([0, 1, 2].map(|k| a[k].min(b[k]).min(c[k])), [0, 1, 2].map(|k| a[k].max(b[k]).max(c[k])), *stoff, m.2[t[0] as usize]));
            let lang = |p: [f32; 3], q: [f32; 3]| landstrich::math::sqrt((0..3).map(|k| (p[k] - q[k]) * (p[k] - q[k])).sum::<f32>());
            let n = (lang(a, b).max(lang(b, c)).max(lang(c, a)) / je) as usize + 1;
            let mut vor = u64::MAX;
            for i in 0..=n {
                for j in 0..=n - i {
                    let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                    let z = schluessel([0, 1, 2].map(|k| ((a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v) / je + 100_000.0) as i32));
                    if z != vor {
                        vor = z;
                        feld.push((z, nr));
                    }
                }
            }
        }
    }
    feld.sort_unstable();
    feld.dedup();
    let mut eins = |a: u32, b: u32| {
        let (p, q) = (wurzel(&mut eltern, a), wurzel(&mut eltern, b));
        eltern[p.max(q) as usize] = p.min(q);
    };
    // (one of each cell, those beside it: half of the twenty-six are enough)
    for w in feld.windows(2).filter(|w| w[0].0 == w[1].0) {
        eins(w[0].1, w[1].1);
    }
    feld.dedup_by_key(|f| f.0);
    for &(z, nr) in &feld {
        let z = [(z >> 42) as i32, (z >> 21 & 0x1F_FFFF) as i32, (z & 0x1F_FFFF) as i32];
        for d in [[0, 0, 1], [0, 1, -1], [0, 1, 0], [0, 1, 1], [1, -1, -1], [1, -1, 0], [1, -1, 1], [1, 0, -1], [1, 0, 0], [1, 0, 1], [1, 1, -1], [1, 1, 0], [1, 1, 1]] {
            let q = schluessel([z[0] + d[0], z[1] + d[1], z[2] + d[2]]);
            if let Ok(k) = feld.binary_search_by_key(&q, |f| f.0) {
                eins(nr, feld[k].1);
            }
        }
    }
    let mut aus: BTreeMap<u32, ([f32; 3], [f32; 3], crate::bild_land::Stoff, [f32; 2])> = BTreeMap::new();
    for i in 0..eltern.len() {
        let w = wurzel(&mut eltern, i as u32);
        let k = kasten[i];
        let q = aus.entry(w).or_insert(k);
        for c in 0..3 {
            (q.0[c], q.1[c]) = (q.0[c].min(k.0[c]), q.1[c].max(k.1[c]));
        }
    }
    aus.into_values().filter(|k| k.0[1] > boden + 0.35).collect()
}

/// (one edge of a tile by itself may lie straight)
/// does a piece of a break run along the sheet's own edge
fn am_rand(von: [f32; 2], bis: [f32; 2], l: [f32; 2]) -> bool {
    (0..2).any(|k| [0.0, l[k]].iter().any(|r| (von[k] - r).abs() < 0.02 && (bis[k] - r).abs() < 0.02))
}

/// where a break runs straight along the grid for more than a metre: from, to, how long
fn gerade(z: &[[f32; 2]], l: [f32; 2]) -> Vec<([f32; 2], [f32; 2], f32)> {
    let mut aus = Vec::new();
    let (mut von, mut lang, mut achse) = ([0.0f32; 2], 0.0f32, 2usize);
    for i in 0..z.len() {
        let k = if i + 1 < z.len() {
            let d = [z[i + 1][0] - z[i][0], z[i + 1][1] - z[i][1]];
            let s = landstrich::math::sqrt(d[0] * d[0] + d[1] * d[1]);
            if s < 1e-4 {
                continue;
            }
            Some((s, if am_rand(z[i], z[i + 1], l) { 2 } else { (0..2).find(|k| d[1 - *k].abs() < 0.02 * s).unwrap_or(2) }))
        } else { None };
        if achse < 2 && k.is_none_or(|k| k.1 != achse) {
            if lang > 1.1 {
                aus.push((von, z[i], lang));
            }
            achse = 2;
        }
        if let Some((s, a)) = k.filter(|k| k.1 < 2) {
            if achse == 2 {
                (von, lang) = (z[i], 0.0);
            }
            (achse, lang) = (a, lang + s);
        }
    }
    aus
}

pub fn run(c: &mut crate::Ctx, land: Land) {
    use landstrich::aufbau::Rolle;
    let l = land.0;
    let t0 = plat::time_us();
    // (`--planvon 6/31,2/2`: only these buildings' rooms and sheets)
    if let Some(v) = crate::arg("--planvon") {
        // (a place by its number or its name)
        let ort = |a: &str| a.parse().ok().or_else(|| l.orte.iter().position(|o| o.name == a).map(|k| k as u16));
        for nr in v.split(',').filter_map(|a| a.split_once('/').and_then(|(a, b)| Some((ort(a)?, b.parse().ok()?)))) {
            out(&format!("  {}/{}\n", nr.0, nr.1));
            plan(&Werk::neu(land, nr));
        }
        return;
    }
    let w = Welt::neu(l);
    let m = stadtmitte(land);
    let mut haeuser: Vec<HausNr> = umkreis(land, m, 500.0);
    // (some of each kind there is, some of the city)
    let mut arten: Vec<(landstrich::typen::Hausart, u32)> = Vec::new();
    haeuser.sort_unstable_by_key(|h| (wuerfel(h.1, 9) * 1e6) as u32);
    haeuser.truncate(if c.quick { 6 } else { 16 });
    for (n, o) in l.orte.iter().enumerate() {
        for (k, h) in o.bestand.haeuser.iter().enumerate() {
            let zahl = arten.iter().find(|a| a.0 == h.art).map_or(0, |a| a.1);
            if zahl < if c.quick { 1 } else { 2 } && werk::bricht(land, (n as u16, k as u32)) {
                arten.retain(|a| a.0 != h.art);
                arten.push((h.art, zahl + 1));
                haeuser.push((n as u16, k as u32));
            }
        }
    }
    // (`--nur 6/31,2/2`: only these)
    if let Some(v) = crate::arg("--nur") {
        haeuser = v.split(',').filter_map(|a| a.split_once('/').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).collect();
    }
    let gleich = |a: &Netze, b: &Netze| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.0 == q.0 && p.1.3 == q.1.3 && p.1.0.len() == q.1.0.len() && p.1.0.iter().zip(&q.1.0).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)) && p.1.2.iter().zip(&q.1.2).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)));
    let ergebnis: rt::sync::SpinLock<Vec<(HausNr, [usize; 27], f64)>> = rt::sync::SpinLock::new(Vec::new());
    let hinweise: rt::sync::SpinLock<Vec<String>> = rt::sync::SpinLock::new(Vec::new());
    // (ways between wings: barred, all; walls between rooms: seen, all)
    let gaenge = rt::sync::SpinLock::new([0usize; 4]);
    let _ = plat::parallel_for(haeuser.len(), &|n, _| {
        let nr = haeuser[n];
        let (o, k) = (nr.0 as usize, nr.1 as usize);
        let um = { let ort = &l.orte[o]; let h = &ort.bestand.haeuser[k]; [(ort.x + h.x) as f64, (ort.z + h.z) as f64] };
        let mut q = [0usize; 27];
        // ---- nothing happened: the same to the last bit
        let ganz = Werk::neu(land, nr);
        let mut roh = Bauplatz::sparsam(um, zellen::KLEIN[0]);
        roh.koerper = Some(Vec::new());
        haeuser::haus(&w, &mut roh, o, k, Stufe::Nah);
        let vorher = roh.teile.clone();
        let bl = Blaetter::neu(&ganz, truemmer::null(&w, um, o, k), None);
        let e = schnitt::schneiden(&bl, core::mem::take(&mut roh.teile), roh.koerper.as_deref().unwrap_or(&[]));
        q[0] = usize::from(!gleich(&vorher, &e.teile));
        // ---- whole, somebody in it: nothing of its outside in its rooms, no wall before its windows
        {
            let mut p = Bauplatz::sparsam(um, zellen::KLEIN[0]);
            let _ = truemmer::haus(&w, &mut p, &ganz, Lage { innen: true, betreten: true, ..Lage::default() });
            let mut leer = Bauplatz::sparsam(um, zellen::KLEIN[0]);
            let _ = truemmer::haus(&w, &mut leer, &ganz, Lage { innen: true, betreten: true, leer: true, ..Lage::default() });
            let null = truemmer::null(&w, um, o, k);
            let art = l.orte[o].bestand.haeuser[k].art;
            let (leer_m, leer_wo) = ins_leere(&ganz);
            if leer_m > 0.0 {
                hinweise.lock().push(format!("Zimmer ohne Wand: {art:?} {}/{}: {leer_m:.1} m,{leer_wo}", nr.0, nr.1));
            }
            let (zu, wege, zu_wo, wand) = zugemauert(&leer.teile, &ganz, null);
            {
                let mut g = gaenge.lock();
                *g = [g[0] + zu, g[1] + wege, g[2] + wand[0], g[3] + wand[1]];
            }
            if zu > 0 {
                hinweise.lock().push(format!("Durchgang zugemauert: {art:?} {}/{}: {zu} von {wege} Kacheln,{zu_wo}", nr.0, nr.1));
            }
            // (a lookout is one picture, inside and out)
            let v = if art == landstrich::typen::Hausart::Aussichtsturm { Vec::new() } else { fremdes(&p.teile, &ganz, null) };
            q[21] = (100.0 * v.iter().map(|e| e.3).sum::<f32>()) as usize;
            if q[21] > 2 {
                let was = v.iter().take(4).map(|e| { let ([a, b], r) = (e.4, &ganz.a.raeume[e.0]); format!("[Raum {} {:?} ({:.1} {:.1} {:.1} bis {:.1} {:.1} {:.1}): {:.2} m² {:?} {:.3},{:.3} von {:.1} {:.1} {:.1} bis {:.1} {:.1} {:.1}]", e.0, r.art, r.von.0, r.unten, r.von.1, r.bis.0, r.oben, r.bis.1, e.3, (e.1 .0, e.1 .1), e.2[0], e.2[1], a[0], a[1], a[2], b[0], b[1], b[2]) }).collect::<Vec<_>>().join(" ");
                hinweise.lock().push(format!("Fremdes im Raum: {art:?} {}/{}: {:.2} m², {was}", nr.0, nr.1, q[21] as f32 / 100.0));
            }
            let (zu, alle, wo) = verdeckt(&leer.teile, &ganz, null);
            (q[22], q[23], q[24]) = (zu, alle, verdeckt(&p.teile, &ganz, null).0);
            // (its front is still there, but for its doors)
            use crate::bild_land::haeuser::bruch::Lage as _;
            let mut orte = String::new();
            for b in bl.v.iter().filter(|b| b.t.rolle == Rolle::Aussen && b.t.aussen()[1].abs() < 0.2) {
                let dick = b.t.dick[0] + b.t.dick[1];
                for k in (0..b.t.nu() * b.t.nv()).filter(|k| k % 3 == 0) {
                    let (i, j) = (k % b.t.nu(), k / b.t.nu());
                    let m = ganz.a.mitte(&b.t, i, j);
                    if ganz.a.fuell[b.t.nr(i, j)] != Fuell::Stoff || b.giebel.is_some() && m[1] > ganz.trakte[b.t.trakt as usize].traufe() - b.t.o[1] - 0.3 {
                        continue;
                    }
                    let (von, d) = (b.e.p(m[0], m[1], 0.5), b.e.n.map(|v| -v));
                    // (another wing's wall stands against it there, as thick as that is)
                    let q0 = { let p = b.e.p(m[0], m[1], 0.12); [p[0] - null[0], p[1] - null[1], p[2] - null[2]] };
                    if ganz.trakte.iter().enumerate().any(|(n, t)| n != b.t.trakt as usize && q0[1] > t.ab && q0[1] < t.first() && { let (u, v) = t.innen(q0[0], q0[2]); u.abs() < 0.5 * t.breit + 0.02 && v.abs() < 0.5 * t.tief + 0.02 }) {
                        continue;
                    }
                    // (its inner face is there as well: how far out)
                    let da = strahl(&vorher, von, d, 9.0);
                    if da < 0.5 + dick + 0.05 {
                        q[26] += 1;
                        let jetzt = strahl(&p.teile, von, d, 9.0);
                        if jetzt > da + 0.05 {
                            q[25] += 1;
                            if orte.len() < 200 {
                                orte += &format!(" [Trakt {}, {:.1} von {:.1} quer, {:.1} von {:.1} hoch: {:.2} statt {:.2} dahinter]", b.t.trakt, m[0], b.l[0], m[1], b.l[1], jetzt - 0.5, da - 0.5);
                            }
                        }
                    }
                }
            }
            if q[25] > 2 {
                hinweise.lock().push(format!("Fassade fehlt, wenn jemand da ist: {art:?} {}/{}: {} von {},{orte}", nr.0, nr.1, q[25], q[26]));
            }
            if zu > 0 {
                hinweise.lock().push(format!("Fenster hinter einer Wand: {art:?} {}/{}: {zu} von {alle},{wo}", nr.0, nr.1));
            }
        }
        // ---- shells
        let was = ["3", "9b", "26x25", "60x60"][n % 4];
        let z = beschuss(land, &[nr], was);
        let Some(s) = z.haus(nr).filter(|s| haeuser::kaputt::zaehlt(s, false)) else { return };
        let werk = schnitt::geerdet(Werk::mit(land, nr, Some(s)));
        let bauen = |lage: Lage| { let mut p = Bauplatz::sparsam(um, zellen::KLEIN[0]); truemmer::haus(&w, &mut p, &werk, lage); p.teile };
        let t = plat::time_us();
        let nah = bauen(Lage::von(land, nr, s, false));
        let ms = (plat::time_us() - t) as f64 / 1e3;
        let fein = bauen(Lage::von(land, nr, s, true));
        q[1] = usize::from(!gleich(&nah, &bauen(Lage::von(land, nr, s, false))));
        let zahl = |n: &Netze| n.iter().map(|m| m.1.0.len()).sum::<usize>();
        (q[2], q[3], q[4]) = (zahl(&vorher), zahl(&nah), zahl(&fein));
        for (i, stufe) in [Stufe::Mittel, Stufe::Weit, Stufe::Fern].into_iter().enumerate() {
            let mut p = Bauplatz::sparsam(um, zellen::KLEIN[1]);
            truemmer::weit(&w, &mut p, nr, s, stufe);
            q[5 + i] = zahl(&p.teile);
            let mut p = Bauplatz::sparsam(um, zellen::KLEIN[1]);
            haeuser::haus(&w, &mut p, o, k, stufe);
            q[12 + i] = zahl(&p.teile);
        }
        // ---- nothing hangs in the air
        let boden = truemmer::null(&w, um, o, k)[1];
        // (what was made that way: a lightning rod on its holders, a sign beside its wall)
        let vorher_luft = schwebend(&vorher, boden, 0.21);
        let gleich_da = |k: &([f32; 3], [f32; 3], crate::bild_land::Stoff, [f32; 2])| vorher_luft.iter().any(|v| (0..3).all(|c| (k.0[c] - v.0[c]).abs() < 0.02 && (k.1[c] - v.1[c]).abs() < 0.02));
        let luft: Vec<_> = schwebend(&fein, boden, 0.21).into_iter().filter(|k| !gleich_da(k)).collect();
        q[15] = luft.len();
        if q[15] > 0 {
            let v = luft.iter().take(5).map(|k| format!("[{:.1} m hoch, {:.2} x {:.2} x {:.2}, {:?} {:.3},{:.3}]", k.0[1] - boden, k.1[0] - k.0[0], k.1[1] - k.0[1], k.1[2] - k.0[2], (k.2 .0, k.2 .1), k.3[0], k.3[1])).collect::<Vec<_>>().join(" ");
            hinweise.lock().push(format!("in der Luft: {:?} {}/{} nach {was}: {} Stücke, {v}", l.orte[o].bestand.haeuser[k].art, nr.0, nr.1, q[15]));
        }
        // ---- nothing of its own front over a tile that is gone; a face behind every tile that stands
        let bl = Blaetter::neu(&werk, truemmer::null(&w, um, o, k), None);
        // ---- the rubble in it lies as high as what one walks on (cm: how far apart in the middle, how far too high; places)
        let haufen = haeuser::schutt::Haufen::von(&bl, 0.5);
        if let Some(h) = &haufen {
            let ort = &l.orte[o];
            for t in werk.trakte.iter().filter(|t| t.ab < 0.05 && t.geschosse > 0) {
                for (a, b) in (0..64).map(|k| ((k % 8) as f32 / 4.5 - 0.78, (k / 8) as f32 / 4.5 - 0.78)) {
                    let e = t.ecke(a, b);
                    let (x, y) = ((ort.x + ort.bestand.haeuser[k].x + e.0) as f64, (ort.z + ort.bestand.haeuser[k].z + e.1) as f64);
                    let d = h.an((x - um[0]) as f32, (y - um[1]) as f32).max(0.0) as f64 - z.auflage.an(x, y).max(0.0);
                    q[18] += (100.0 * d.abs()) as usize;
                    q[19] += (100.0 * d.max(0.0)) as usize;
                    q[20] += 1;
                }
            }
        }
        // (stones before a hole are no front: what lies there is left out, as are the places it reaches)
        let front: Netze = nah.iter().filter(|m| m.0 != haeuser::stoffe::TRUEMMER).cloned().collect();
        let mut orte = String::new();
        for (b, t) in bl.v.iter().zip(&werk.a.tafeln) {
            if t.rolle != Rolle::Aussen || t.aussen()[1].abs() > 0.2 {
                continue;
            }
            // ---- a break does not run along the grid of its tiles (all of it in mm; what is straight for a metre and more, off the sheet's own edges)
            for z in b.kern.zuege() {
                q[16] += gerade(&z, b.l).iter().map(|g| (1000.0 * g.2) as usize).sum::<usize>();
                q[17] += z.windows(2).filter(|k| !am_rand(k[0], k[1], b.l)).map(|k| { let d = [k[1][0] - k[0][0], k[1][1] - k[0][1]]; (1000.0 * landstrich::math::sqrt(d[0] * d[0] + d[1] * d[1])) as usize }).sum::<usize>();
            }
            for j in 0..t.nv() {
                for i in 0..t.nu() {
                    let nr = t.nr(i, j);
                    if (i * 7 + j * 3) % 4 != 0 || werk.a.fuell[nr] != Fuell::Stoff {
                        continue;
                    }
                    let nachbarn = |f: &dyn Fn(usize) -> bool| (-1i32..=1).all(|a| (-1i32..=1).all(|b| { let (x, y) = (i as i32 + a, j as i32 + b); x < 0 || y < 0 || x >= t.nu() as i32 || y >= t.nv() as i32 || f(t.nr(x as usize, y as usize)) }));
                    let m = werk.a.mitte(t, i, j);
                    if b.giebel.is_some() && m[1] > werk.trakte[t.trakt as usize].traufe() - t.o[1] - 0.3 {
                        continue;
                    }
                    let p = b.e.o;
                    let ort = |h: f32| [0, 1, 2].map(|k| p[k] + b.e.u[k] * m[0] + b.e.v[k] * m[1] + b.e.n[k] * h);
                    let d = b.e.n.map(|v| -v);
                    let dick = t.dick[0] + t.dick[1];
                    if werk.stand[nr] == schnitt::WEG && nachbarn(&|n| werk.stand[n] == schnitt::WEG) {
                        // (from a hand's breadth before it to its outer layer: there is nothing)
                        let p = ort(0.25);
                        if haufen.as_ref().is_some_and(|h| p[1] - boden < h.an(p[0], p[2]).max(h.an(p[0] - 0.6 * b.e.n[0], p[2] - 0.6 * b.e.n[2])) + 0.5) {
                            continue;
                        }
                        q[8] += 1;
                        let da = strahl(&front, ort(0.03), d, 1.0) < 0.055;
                        q[9] += usize::from(da);
                        if da && q[9] < 5 {
                            // (what it is)
                            let was = front.iter().find(|m| strahl(core::slice::from_ref(*m), ort(0.03), d, 0.055) < 0.055).map(|m| {
                                let p = ort(0.0);
                                let n = m.1.0.iter().enumerate().min_by(|a, b| { let w = |v: &[f32; 3]| (0..3).map(|k| (v[k] - p[k]) * (v[k] - p[k])).sum::<f32>(); w(a.1).total_cmp(&w(b.1)) }).map_or(0, |n| n.0);
                                ((m.0 .0, m.0 .1), m.1.2[n])
                            });
                            orte += &format!(" [Trakt {}, {:.1} von {:.1} quer, {:.1} von {:.1} hoch: {was:?}]", t.trakt, m[0], b.l[0], m[1], b.l[1]);
                        }
                    } else if werk.stand[nr] < schnitt::WEG && strahl(&vorher, ort(0.5), d, 9.0) < 0.5 + dick + 0.05 {
                        // (a wall that a neighbour hides was not there before either)
                        q[10] += 1;
                        // (its front or what is under it; from inside of its layers one sees it from behind)
                        q[11] += usize::from(strahl(&nah, ort(0.5), d, 9.0) > 0.5 + dick + 0.05);
                    }
                }
            }
        }
        if q[9] > 0 {
            hinweise.lock().push(format!("Fassade ohne Kachel: {:?} {}/{} nach {was}: {} von {},{orte}", l.orte[o].bestand.haeuser[k].art, nr.0, nr.1, q[9], q[8]));
        }
        ergebnis.lock().push((nr, q, ms));
    });
    let v = core::mem::take(&mut *ergebnis.lock());
    let summe = |k: usize| v.iter().map(|q| q.1[k]).sum::<usize>();
    let name = |nr: HausNr| format!("{:?} {}/{}", l.orte[nr.0 as usize].bestand.haeuser[nr.1 as usize].art, nr.0, nr.1);
    let wer = |k: usize| {
        let mut w: Vec<_> = v.iter().filter(|q| q.1[k] > 0).map(|q| (q.1[k], q.0)).collect();
        w.sort_unstable_by(|a, b| b.cmp(a));
        w.iter().take(if crate::flag("--alles") { 60 } else { 6 }).map(|q| format!("{} ({})", name(q.1), q.0)).collect::<Vec<_>>().join(", ")
    };
    c.check(v.len() * 10 > haeuser.len() * 8, || format!("nur {} von {} Häusern nahmen Schaden", v.len(), haeuser.len()));
    c.check(summe(0) == 0, || format!("ohne Schaden sind Netze nicht mehr bitgleich: {}", wer(0)));
    c.check(summe(1) == 0, || format!("zweimal geschnitten, zweierlei Netze: {}", wer(1)));
    c.check(summe(9) * 200 <= summe(8), || format!("von {} Stellen ohne Kachel ist noch an {} die Fassade zu sehen: {}", summe(8), summe(9), wer(9)));
    c.check(summe(11) * 200 <= summe(10), || format!("von {} Stellen, die stehen, sieht man durch {} hindurch: {}", summe(10), summe(11), wer(11)));
    c.note(&format!("Bruchlinien: {:.0} m, davon gerade am Raster entlang {:.1} m", summe(17) as f64 / 1e3, summe(16) as f64 / 1e3));
    c.check(summe(16) * 25 <= summe(17), || format!("Brüche laufen am Raster der Kacheln entlang: {:.1} von {:.1} m: {}", summe(16) as f64 / 1e3, summe(17) as f64 / 1e3, wer(16)));
    for h in hinweise.lock().iter().take(if crate::flag("--alles") { 400 } else { 12 }) {
        c.note(h);
    }
    let g = *gaenge.lock();
    c.note(&format!("in der Luft: {} Stücke in {} Häusern; Durchgänge zwischen Trakten: {} von {} Kacheln verstellt (Wände zwischen Zimmern: {} von {} gesehen)", summe(15), v.iter().filter(|q| q.1[15] > 0).count(), g[0], g[1], g[2], g[3]));
    c.check(g[0] * 100 <= g[1], || format!("{} von {} Kacheln der Durchgänge zwischen Trakten sind zugemauert", g[0], g[1]));
    c.check(g[2] * 10 >= g[3] * 9, || format!("nur {} von {} Wänden zwischen Zimmern stehen im Bild", g[2], g[3]));
    c.check(summe(15) <= v.len(), || format!("{} Stücke hängen in der Luft: {}", summe(15), wer(15)));
    c.note(&format!("von der Fassade im Raum: {:.1} m² in {} Häusern; hinter einer Wand: {} von {} Fenstern, hinter Möbeln {}", summe(21) as f64 / 100.0, v.iter().filter(|q| q.1[21] > 2).count(), summe(22), summe(23), summe(24).saturating_sub(summe(22))));
    c.check(summe(25) * 500 <= summe(26), || format!("sobald jemand da ist, fehlt an {} von {} Stellen die Fassade: {}", summe(25), summe(26), wer(25)));
    c.note(&format!("Fassade betretener Häuser: an {} von {} Stellen fort", summe(25), summe(26)));
    c.check(summe(22) * 200 <= summe(23), || format!("{} von {} Fenstern haben innen eine Wand vor sich: {}", summe(22), summe(23), wer(22)));
    c.check(summe(18) <= 15 * summe(20), || format!("der Schutt im Haus liegt {} cm neben der Schicht, auf der man geht", summe(18) / summe(20).max(1)));
    c.note(&format!("Schutt im Haus gegen die Schicht, auf der man geht: im Mittel {} cm auseinander, davon {} cm zu hoch", summe(18) / summe(20).max(1), summe(19) / summe(20).max(1)));
    let n = v.len().max(1);
    let hoechst = |k: usize| v.iter().map(|q| q.1[k]).max().unwrap_or(0);
    let ms = v.iter().map(|q| q.2).sum::<f64>() / n as f64;
    c.note(&format!("{n} Häuser; Punkte im Mittel (höchstens): heil {} ({}), nah {} ({}), mit Räumen {} ({}), Mitte {} ({}), weit {} ({}), fern {} ({}); ein nahes Netz {ms:.1} ms; {:.1} s", summe(2) / n, hoechst(2), summe(3) / n, hoechst(3), summe(4) / n, hoechst(4), summe(5) / n, hoechst(5), summe(6) / n, hoechst(6), summe(7) / n, hoechst(7), (plat::time_us() - t0) as f64 / 1e6));
    c.note(&format!("heil in den ferneren Stufen: Mitte {}, weit {}, fern {}", summe(12) / n, summe(13) / n, summe(14) / n));
    let klein: Vec<&(HausNr, [usize; 27], f64)> = v.iter().filter(|q| q.1[2] < 6000).collect();
    let k = klein.len().max(1);
    c.check(klein.iter().map(|q| q.1[3]).sum::<usize>() / k < 14_000, || format!("nahe Netze zu groß: im Mittel {}", klein.iter().map(|q| q.1[3]).sum::<usize>() / k));
}

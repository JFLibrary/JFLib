// bewegung -- (2026-12-23, the user: what moves is smeared and flickers, everywhere; a shot makes the whole picture wobble)
// game2 --bewegung DIR [--nur NAME,..] [--rate 55,82.5]: the picture while something moves, offscreen
//
//   What ruhe.rs asks (does a picture that goes on slowly flicker?) says nothing of a picture whose view turns, of legs that run, of a
//   tank that fires.  Here the game is driven as the window drives it (ruhe_fenster.rs' Fenster, app.rs' zwischenbild; the pictures begun
//   and shown when the window's Takt says) and every measured picture is held against a reference of its own: the same state of the game
//   drawn 36 times at parts of a pixel, nothing taken from the pictures before it.  What a picture shows beside its reference is
//
//     Schärfe    how much fine detail it has (what a blur of one pixel takes away), in percent of the reference's.  Less than 100: smeared
//     Fehler     how far it is from it in the mean (steps of 255)
//     Geister    how far it is from it where a blur of one pixel is taken of both: what is left of other pictures, softness does not count
//     Flimmern   the error's change from picture to picture |E(t-1) - 2 E(t) + E(t+1)| / 2, each point of the world followed on its way
//                (its depth and the camera's), after a blur of one pixel
//
//   over all of the picture and per part of it: the ground, what stands on it, the sky, what moves by itself.
//
//   DIR gets of each case: NAME_RATE.png, the picture in the middle with its reference under it; NAME_RATE_reihe.png, a part of eight
//   pictures one after the other, three times as large: the game's, the references.
//
//   --ort NAME | X,Z,X,Z   somewhere else than on the heath: where one stands, what one looks at.  With --landstrich [SEED] by name: feld (a field
//                          before a wood), heide (in the middle of one), dorf (a village's street), strasse (a main road), strom (the great river's bank)
//   --versuch "N:kanten=aus;N2:still=8,moving=4"   the same states drawn once more with other settings (kanten=aus|fxaa|zeitlich, or
//                          the names of --zeitlich), each measured like the game's

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::munster::{BAHN_X, BAHN_Z};
use game2_core::spiel::{Eingabe, Modus, DT};
use physics::{CharacterState, Vec3};
use render3d::Antialias;

use crate::bilder::{aufloesung, speichern, Studio};
use crate::out;
use crate::ruhe::{self, Tafel};
use crate::ruhe_fenster::{passt, Auge, Fenster};
use crate::ruhe_maus::{bildzeiten, Hand, Maus};
use crate::szene::Bild;

/// pictures before the measured ones (what is kept of the past has settled), the measured ones
const VORLAUF: usize = 40;
const REIHE: usize = 8;
const MITTE: usize = REIHE / 2;

/// what goes on in a case
#[derive(Clone, Copy, Debug)]
enum Was {
    /// the soldier at a place (x, z), the eye on a point; forward, to the side, running
    Fuss { ort: [f64; 2], ziel: [f64; 3], vor: f64, seite: f64, laufen: bool },
    /// with a weapon in his hands, on the range: at the eye, the trigger held
    Waffe { name: &'static str, zielt: bool, feuert: bool },
    /// in a vehicle over the heath: throttle, steering; its gun fired as often as it can
    Wagen { art: Art, vor: f64, seite: f64, feuert: bool },
}

struct Fall {
    name: &'static str,
    was: Was,
    /// the mouse
    hand: Hand,
}

const RUHIG: Hand = Hand { grad: 0.0, uneben: 0.0 };
const HEIDE: [f64; 2] = [-150.0, 430.0];
const WALD: [f64; 3] = [-400.0, 25.0, 100.0];

const FAELLE: [Fall; 12] = [
    Fall { name: "steht", was: Was::Fuss { ort: HEIDE, ziel: WALD, vor: 0.0, seite: 0.0, laufen: false }, hand: RUHIG },
    Fall { name: "schwenk", was: Was::Fuss { ort: HEIDE, ziel: WALD, vor: 0.0, seite: 0.0, laufen: false }, hand: Hand { grad: 60.0, uneben: 1.0 } },
    Fall { name: "schwenk_schnell", was: Was::Fuss { ort: HEIDE, ziel: WALD, vor: 0.0, seite: 0.0, laufen: false }, hand: Hand { grad: 180.0, uneben: 1.0 } },
    Fall { name: "geht", was: Was::Fuss { ort: HEIDE, ziel: WALD, vor: 1.0, seite: 0.0, laufen: false }, hand: RUHIG },
    Fall { name: "rennt", was: Was::Fuss { ort: HEIDE, ziel: WALD, vor: 1.0, seite: 0.0, laufen: true }, hand: Hand { grad: 20.0, uneben: 1.0 } },
    Fall { name: "seitwaerts", was: Was::Fuss { ort: HEIDE, ziel: WALD, vor: 0.0, seite: 1.0, laufen: true }, hand: RUHIG },
    Fall { name: "gewehr", was: Was::Waffe { name: "g36", zielt: false, feuert: true }, hand: RUHIG },
    Fall { name: "gewehr_zielt", was: Was::Waffe { name: "g36", zielt: true, feuert: true }, hand: RUHIG },
    Fall { name: "gewehr_schwenk", was: Was::Waffe { name: "g36", zielt: false, feuert: false }, hand: Hand { grad: 60.0, uneben: 1.0 } },
    Fall { name: "faehrt", was: Was::Wagen { art: Art::Leopard, vor: 1.0, seite: 0.0, feuert: false }, hand: RUHIG },
    Fall { name: "faehrt_kurve", was: Was::Wagen { art: Art::Leopard, vor: 1.0, seite: 0.6, feuert: false }, hand: Hand { grad: -40.0, uneben: 1.0 } },
    Fall { name: "kanone", was: Was::Wagen { art: Art::Leopard, vor: 0.0, seite: 0.0, feuert: true }, hand: RUHIG },
];

/// (--ort) where the player stands and what he looks at, there and in the window (mitschnitt.rs); None: on the heath
pub(crate) fn ort(gel: &game2_core::munster::Gelaende) -> Result<Option<([f64; 2], Vec3)>, String> {
    let Some(a) = crate::arg("--ort") else { return Ok(None) };
    let auf = |x: f64, z: f64, y: f64| Vec3::new(x, gel.hoehe(x, z) + y, z);
    let v: Vec<f64> = a.split(',').filter_map(|t| t.trim().parse().ok()).collect();
    if let [x, z, p, q] = v[..] {
        return Ok(Some(([x, z], auf(p, q, 3.0))));
    }
    let l = gel.land.ok_or("--ort mit einem Namen braucht --landstrich")?.0;
    use landstrich::orte::OrtArt;
    use landstrich::typen::{Decke, Klasse};
    let da = match a.as_str() {
        // (the first of a row of thrown places that is as it should be)
        "feld" => (0..400_000i64).map(|n| (-4000.0 + 96_000.0 * game2_core::munster::wurf(n, 40, 4711), -28_000.0 + 56_000.0 * game2_core::munster::wurf(n, 41, 4711))).find(|&(x, z)| {
            let d = |a: f64, b: f64| l.fluren.decke((x + a) as f32, (z + b) as f32);
            // (not on the training area itself)
            (x.abs() > 6000.0 || z.abs() > 6000.0) && matches!(d(0.0, 0.0), Decke::Feld | Decke::Wiese) && d(30.0, 0.0) == d(0.0, 0.0) && d(80.0, 0.0).wald() && d(120.0, 30.0).wald() && d(120.0, -30.0).wald()
        }).map(|(x, z)| ([x, z], auf(x + 80.0, z, 5.0))),
        // (in the middle of a heath)
        "heide" => (0..400_000i64).map(|n| (-4000.0 + 96_000.0 * game2_core::munster::wurf(n, 42, 4711), -28_000.0 + 56_000.0 * game2_core::munster::wurf(n, 43, 4711))).find(|&(x, z)| {
            (x.abs() > 6000.0 || z.abs() > 6000.0) && [(0.0, 0.0), (60.0, 0.0), (-60.0, 0.0), (0.0, 60.0), (0.0, -60.0), (150.0, 0.0)].iter().all(|q| l.fluren.decke((x + q.0) as f32, (z + q.1) as f32) == Decke::Heide)
        }).map(|(x, z)| ([x, z], auf(x + 80.0, z, 1.0))),
        "dorf" => l.orte.iter().filter(|o| o.art == OrtArt::Dorf).nth(40).map(|o| ([o.x as f64 - 190.0, o.z as f64 + 10.0], auf(o.x as f64, o.z as f64, 4.0))),
        "strasse" => l.netz.strassen.iter().filter(|s| s.klasse == Klasse::Haupt && s.punkte.len() > 60).nth(4).map(|s| ([s.punkte[30].0 as f64, s.punkte[30].1 as f64], auf(s.punkte[34].0 as f64, s.punkte[34].1 as f64, 1.0))),
        "strom" => l.wasser.stroeme.first().map(|s| s.punkte[s.punkte.len() / 2]).map(|p| ([p.0 as f64 - 110.0, p.1 as f64], auf(p.0 as f64 + 60.0, p.1 as f64 - 200.0, 0.0))),
        _ => return Err(format!("--ort {a}: feld, heide, dorf, strasse, strom oder vier Zahlen")),
    };
    let (o, z) = da.ok_or_else(|| format!("--ort {a}: das gibt es in diesem Land nicht"))?;
    out(&format!("  Ort {a}: {:.0}, {:.0}\n", o[0], o[1]));
    Ok(Some((o, z)))
}

fn g(e: gpu::GpuError) -> String {
    format!("{e}")
}

/// what a picture was drawn from
struct Stand {
    bild: Bild,
}

struct Lauf {
    staende: Vec<Stand>,
    /// the measured pictures as the game drew them
    bilder: Vec<Vec<u8>>,
    /// where the camera was turned to and stood in every picture (for the report)
    weg: Vec<(Vec3, Vec3)>,
}

/// the case's beginning: the player where he has to be -> what he does
fn hinstellen(st: &mut Studio, w: &Was) -> Result<Eingabe, String> {
    let ruhig = Eingabe::default();
    let gel = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let woanders = ort(&gel)?;
    let s = &mut st.s;
    s.modus = Modus::ZuFuss;
    let hin = |s: &mut game2_core::spiel::Spiel, x: f64, z: f64, ziel: Vec3| {
        s.figur = CharacterState::new(gel.ort(x, z) + Vec3::new(0.0, 0.05, 0.0));
        s.kamera_setzen();
        let (gier, nick) = s.blick_auf(ziel);
        (s.kamera.yaw, s.kamera.pitch, s.gier) = (gier, nick, gier);
        s.kamera_setzen();
    };
    let e = match *w {
        Was::Fuss { ort, ziel, vor, seite, laufen } => {
            s.tick(&Eingabe { waffe: Some(2), ..ruhig });
            let (ort, ziel) = woanders.unwrap_or((ort, Vec3::new(ziel[0], ziel[1], ziel[2])));
            hin(s, ort[0], ort[1], ziel);
            Eingabe { vor, seite, laufen, ..ruhig }
        }
        Was::Waffe { name, zielt, feuert } => {
            let (ort, ziel) = woanders.unwrap_or(([BAHN_X, BAHN_Z], Vec3::new(BAHN_X, 14.0, BAHN_Z - 150.0)));
            hin(s, ort[0], ort[1], ziel);
            s.bewaffnen(name, "")?;
            s.tick(&Eingabe { waffe: Some(0), ..ruhig });
            Eingabe { mg: zielt, halten: feuert, feuer: false, ..ruhig }
        }
        Was::Wagen { art, vor, seite, feuert } => {
            let (ort, ziel) = woanders.unwrap_or((HEIDE, Vec3::new(WALD[0], WALD[1], WALD[2])));
            hin(s, ort[0], ort[1], ziel);
            let i = s.auf_die_bahn(art, 6.0).ok_or("kein Fahrzeug")?;
            for _ in 0..60 {
                s.tick(&ruhig);
            }
            s.benutzen(&format!("panzer:{i}"));
            if s.modus != Modus::ImPanzer {
                return Err(format!("kommt nicht in den {}", art.name()));
            }
            // (from the gunner's seat it fires, from the commander's one sees the vehicle)
            s.tick(&Eingabe { platz: Some(if feuert { 1 } else { 2 }), ..ruhig });
            Eingabe { vor, seite, halten: feuert, feuer: feuert, ..ruhig }
        }
    };
    for _ in 0..if matches!(w, Was::Wagen { .. }) { 240 } else { 60 } {
        st.s.tick(&Eingabe { halten: false, feuer: false, ..e });
    }
    Ok(e)
}

fn laufen(st: &mut Studio, f: &Fall, rate: f64) -> Result<Lauf, String> {
    let e = hinstellen(st, &f.was)?;
    if crate::flag("--ort") {
        // (what stands there comes in)
        st.bild(crate::szene::Tageszeit::Morgen);
        for _ in 0..60 {
            st.zeichnen()?;
        }
    }
    let n = VORLAUF + REIHE;
    let zeiten = bildzeiten(rate, 1000.0, n);
    let mut maus = Maus::neu(f.hand, 1000.0);
    let mut fenster = Fenster::neu(&st.s);
    let mut lauf = Lauf { staende: Vec::new(), bilder: Vec::new(), weg: Vec::new() };
    let rauch = st.sz.quality().and_then(|q| q.smoke);
    st.sz.rauch_fein(rauch).map_err(g)?;
    for (j, z) in zeiten.iter().enumerate() {
        let dt = if j == 0 { 0.0 } else { z.zeigt - zeiten[j - 1].zeigt };
        let m = if f.hand.grad != 0.0 { maus.bis(z.beginn) } else { (0.0, 0.0) };
        fenster.bild(st, dt, m, &e);
        if j == 0 {
            st.zeichnen()?;
            st.sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
        }
        lauf.weg.push((st.sz.bild.ansicht.eye, st.sz.bild.ansicht.forward));
        lauf.staende.push(Stand { bild: st.sz.bild.clone() });
        if j < VORLAUF {
            st.zeichnen()?;
        } else {
            lauf.bilder.push(st.bild_lesen(0)?);
        }
    }
    Ok(lauf)
}

/// how a picture is drawn again
#[derive(Clone)]
struct Weise {
    name: String,
    aa: Antialias,
    werte: render3d::Temporal,
}

fn weisen() -> Vec<Weise> {
    let mut v = Vec::new();
    for t in crate::arg("--versuch").unwrap_or_default().split(';') {
        let Some((name, was)) = t.split_once(':') else { continue };
        let aa = match was.split(',').find_map(|p| p.trim().strip_prefix("kanten=")) {
            Some("aus") => Antialias::None,
            Some("fxaa") => Antialias::Fxaa,
            _ => Antialias::Temporal,
        };
        v.push(Weise { name: String::from(name.trim()), aa, werte: crate::szene::zeitlich_aus(was) });
    }
    v
}

/// the run's pictures once more, the smoke left out (it cannot be drawn twice)
fn nochmal(st: &mut Studio, lauf: &Lauf, w: &Weise) -> Result<Vec<Vec<u8>>, String> {
    st.sz.rauch_fein(None).map_err(g)?;
    let s = st.sz.scene_mut().ok_or("keine Szene")?;
    let (aa, werte) = (s.antialias(), s.temporal());
    s.set_antialias(w.aa);
    s.set_temporal(&w.werte).map_err(g)?;
    let mut bilder = Vec::new();
    for (j, z) in lauf.staende.iter().enumerate() {
        st.sz.bild = z.bild.clone();
        if j == 0 {
            st.zeichnen()?;
            st.sz.scene_mut().ok_or("keine Szene")?.set_temporal_cut();
        }
        if j < VORLAUF {
            if w.aa == Antialias::Temporal {
                st.zeichnen()?;
            }
        } else {
            bilder.push(st.bild_lesen(0)?);
        }
    }
    let s = st.sz.scene_mut().ok_or("keine Szene")?;
    s.set_antialias(aa);
    s.set_temporal(&werte).map_err(g)?;
    Ok(bilder)
}

/// the measured pictures' references and their depths
fn referenz(st: &mut Studio, t: &Tafel, lauf: &Lauf) -> Result<(Vec<Vec<u8>>, Vec<Vec<f32>>), String> {
    let n = crate::arg("--proben").and_then(|p| p.parse().ok()).unwrap_or(6u32).clamp(1, 16);
    st.sz.rauch_fein(None).map_err(g)?;
    let s = st.sz.scene_mut().ok_or("keine Szene")?;
    let aa = s.antialias();
    s.set_antialias(Antialias::None);
    let mut tiefe = crate::tiefe::Tiefe::new(&st.dev, st.off.w, st.off.h).map_err(g)?;
    let (mut bilder, mut tiefen) = (Vec::new(), Vec::new());
    for z in &lauf.staende[VORLAUF..] {
        st.sz.bild = z.bild.clone();
        st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(None);
        tiefen.push(tiefe.lesen(&st.dev, &mut st.sz).map_err(g)?);
        let mut sum: Vec<[f32; 3]> = vec![[0.0; 3]; (st.off.w * st.off.h) as usize];
        for i in 0..n * n {
            let p = [((i % n) as f64 + 0.5) / n as f64 - 0.5, ((i / n) as f64 + 0.5) / n as f64 - 0.5];
            st.sz.scene_mut().ok_or("keine Szene")?.set_subpixel(Some(p));
            let img = st.bild_lesen(0)?;
            for (s, p) in sum.iter_mut().zip(img.chunks_exact(4)) {
                for c in 0..3 {
                    s[c] += t.lin[p[c] as usize];
                }
            }
        }
        let f = 1.0 / (n * n) as f32;
        bilder.push(sum.iter().flat_map(|s| [(t.code(s[0] * f) + 0.5) as u8, (t.code(s[1] * f) + 0.5) as u8, (t.code(s[2] * f) + 0.5) as u8, 255]).collect());
    }
    let s = st.sz.scene_mut().ok_or("keine Szene")?;
    s.set_subpixel(None);
    s.set_antialias(aa);
    Ok((bilder, tiefen))
}

/// the parts of a picture
const TEILE: [&str; 5] = ["alles", "Boden", "Dinge", "Himmel", "Bewegtes"];

#[derive(Clone, Copy, Default)]
struct Zahl {
    n: f64,
    fein: [f64; 2],
    fehler: f64,
    geister: f64,
    flimmern: f64,
    nf: f64,
}

/// which part each pixel of the measured pictures belongs to (1 ..= 4), and where its point was in the picture before and will be in the next
struct Karte {
    teil: Vec<Vec<u8>>,
    vor: Vec<Vec<[f32; 2]>>,
    nach: Vec<Vec<[f32; 2]>>,
}

fn karte(st: &Studio, lauf: &Lauf, tiefen: &[Vec<f32>], (w, h): (usize, usize)) -> Karte {
    let staende = &lauf.staende[VORLAUF..];
    let augen: Vec<Auge> = staende.iter().map(|z| Auge::von(&z.bild, w, h)).collect();
    let gel = st.s.karte.as_ref().map(|k| k.gelaende.clone());
    let mut k = Karte { teil: Vec::new(), vor: Vec::new(), nach: Vec::new() };
    for j in 0..REIHE {
        let b = &staende[j].bild;
        // (what moves by itself: a ball round the figure, a box round the vehicle)
        let figur = b.figur.as_ref().map(|f| f.ort);
        let wagen = b.leben.gefecht.meiner().filter(|_| b.im_panzer).map(|p| p.lage);
        let mut teil = vec![0u8; w * h];
        let mut wege = [vec![[-1.0f32; 2]; w * h], vec![[-1.0f32; 2]; w * h]];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let d = tiefen[j][i];
                let p = augen[j].punkt(x, y, d, w, h);
                // (nearer than 40 cm: the weapon before the eye; its depth is by a lens of its own)
                teil[i] = if d <= 0.0 {
                    3
                } else if d > 0.5 {
                    4
                } else if figur.is_some_and(|f| (p.x - f.x).abs() < 0.8 && (p.z - f.z).abs() < 0.8 && p.y > f.y + 0.15 && p.y < f.y + 2.2)
                    || wagen.is_some_and(|l| { let q = l.inverse_transform_point(p); q.x.abs() < 2.4 && q.z.abs() < 7.5 && q.y > 0.3 && q.y < 4.0 }) {
                    4
                } else if gel.as_ref().is_some_and(|g| p.y < g.hoehe(p.x, p.z) + 0.35) {
                    1
                } else {
                    2
                };
                if teil[i] == 4 {
                    continue;
                }
                for (s, o) in [(0, j.checked_sub(1)), (1, (j + 1 < REIHE).then_some(j + 1))] {
                    let Some(o) = o else { continue };
                    if let Some((a, b, _)) = augen[o].bei(p, w, h).filter(|&(a, b, z)| passt(&tiefen[o], &augen[o], a, b, z, w, h, d <= 0.0)) {
                        wege[s][i] = [a, b];
                    }
                }
            }
        }
        k.teil.push(teil);
        let [v, n] = wege;
        k.vor.push(v);
        k.nach.push(n);
    }
    k
}

fn messen(a: &[Vec<u8>], r: &[Vec<u8>], k: &Karte, (w, h): (usize, usize)) -> [Zahl; 5] {
    let grau = |v: &[Vec<u8>]| -> Vec<Vec<f32>> { v.iter().map(|b| ruhe::grau_bild(b)).collect() };
    let (a, r) = (grau(a), grau(r));
    let wa: Vec<Vec<f32>> = a.iter().map(|b| ruhe::weich(b, w, h, ruhe::WEICH)).collect();
    let wr: Vec<Vec<f32>> = r.iter().map(|b| ruhe::weich(b, w, h, ruhe::WEICH)).collect();
    let e: Vec<Vec<f32>> = wa.iter().zip(&wr).map(|(a, r)| a.iter().zip(r).map(|(a, r)| a - r).collect()).collect();
    let kern: Vec<[f32; 6]> = (0..=ruhe::KERN).map(|i| ruhe::lanczos(i as f32 / ruhe::KERN as f32)).collect();
    let mut z = [Zahl::default(); 5];
    for j in 1..REIHE - 1 {
        for y in 4..h - 4 {
            for x in 4..w - 4 {
                let i = y * w + x;
                let fl = if (x + 2 * y) % 5 == 0 && k.vor[j][i][0] >= 0.0 && k.nach[j][i][0] >= 0.0 {
                    let (v, n) = (k.vor[j][i], k.nach[j][i]);
                    ruhe::zwischen(&kern, &e[j - 1], w, h, v[0], v[1]).zip(ruhe::zwischen(&kern, &e[j + 1], w, h, n[0], n[1])).map(|(a, b)| (a - 2.0 * e[j][i] + b).abs() as f64 * 0.5)
                } else {
                    None
                };
                for t in [0, k.teil[j][i] as usize] {
                    let q = &mut z[t];
                    q.n += 1.0;
                    q.fein[0] += (a[j][i] - wa[j][i]).abs() as f64;
                    q.fein[1] += (r[j][i] - wr[j][i]).abs() as f64;
                    q.fehler += (a[j][i] - r[j][i]).abs() as f64;
                    q.geister += e[j][i].abs() as f64;
                    if let Some(f) = fl {
                        q.flimmern += f;
                        q.nf += 1.0;
                    }
                }
            }
        }
    }
    z
}

fn sagen(name: &str, z: &[Zahl; 5]) {
    let mut t = format!("    {name:<12}");
    for (n, q) in TEILE.iter().zip(z) {
        if q.n < 2000.0 {
            continue;
        }
        t += &format!(" | {n} S {:.0} F {:.2} G {:.2} f {:.2}", q.fein[0] / q.fein[1].max(1e-9) * 100.0, q.fehler / q.n, q.geister / q.n, q.flimmern / q.nf.max(1.0));
    }
    out(&format!("{t}\n"));
}

/// two pictures one under the other
fn unter(bilder: &[&[u8]]) -> Vec<u8> {
    bilder.concat()
}

/// eight parts of `rows` of pictures side by side, three times as large (sw x sh pixels around (mx, my))
fn reihe(rows: &[&[Vec<u8>]], (w, h): (usize, usize), (mx, my): (usize, usize)) -> (Vec<u8>, u32, u32) {
    const F: usize = 3;
    let (sw, sh) = (150usize, 150usize);
    let (x0, y0) = (mx.saturating_sub(sw / 2).min(w - sw), my.saturating_sub(sh / 2).min(h - sh));
    let n = 5;
    let (bw, bh) = ((sw * F + 4) * n, (sh * F + 4) * rows.len());
    let mut o = vec![255u8; bw * bh * 4];
    for (r, b) in rows.iter().enumerate() {
        for k in 0..n {
            let Some(b) = b.get(k + 1) else { continue };
            for y in 0..sh * F {
                for x in 0..sw * F {
                    let von = ((y0 + y / F) * w + x0 + x / F) * 4;
                    let nach = ((r * (sh * F + 4) + y) * bw + k * (sw * F + 4) + x) * 4;
                    o[nach..nach + 4].copy_from_slice(&b[von..von + 4]);
                }
            }
        }
    }
    (o, bw as u32, bh as u32)
}

pub fn run(dir: &str) -> i32 {
    match alle(dir.trim_end_matches(['/', '\\'])) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --bewegung: {e}\n"));
            1
        }
    }
}

fn alle(dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let wh = (w as usize, h as usize);
    let t = Tafel::neu();
    let mut st = Studio::munster(w, h)?;
    st.bild(crate::szene::Tageszeit::Morgen);
    for _ in 0..30 {
        st.zeichnen()?;
    }
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let raten: Vec<f64> = crate::arg("--rate").unwrap_or_else(|| String::from("55")).split(',').filter_map(|r| r.trim().parse().ok()).filter(|r| *r >= 20.0 && *r <= 400.0).collect();
    out("  S Schärfe (Prozent), F Fehler, G Geister, f Flimmern (Stufen von 255)\n");
    for f in FAELLE.iter().filter(|f| nur.as_ref().is_none_or(|n| n.iter().any(|x| x == f.name))) {
        for &rate in &raten {
            let name = format!("{}_{}", f.name, rate as u32);
            let lauf = laufen(&mut st, f, rate)?;
            let (a, b) = (lauf.weg[VORLAUF + MITTE - 1], lauf.weg[VORLAUF + MITTE]);
            let grad = physics::math::atan2(a.1.cross(b.1).length(), a.1.dot(b.1)).to_degrees();
            out(&format!("  {name}: je Bild {:.1} cm, {:.2} Grad\n", (b.0 - a.0).length() * 100.0, grad));
            let (r, tiefen) = referenz(&mut st, &t, &lauf)?;
            let k = karte(&st, &lauf, &tiefen, wh);
            sagen("Spiel", &messen(&lauf.bilder, &r, &k, wh));
            speichern(dir, &name, &unter(&[&lauf.bilder[MITTE], &r[MITTE]]), w, 2 * h);
            let mut rows: Vec<Vec<Vec<u8>>> = vec![lauf.bilder.clone()];
            for v in weisen() {
                let b = nochmal(&mut st, &lauf, &v)?;
                sagen(&v.name, &messen(&b, &r, &k, wh));
                speichern(dir, &format!("{name}_{}", v.name), &b[MITTE], w, h);
                rows.push(b);
            }
            rows.push(r);
            let rr: Vec<&[Vec<u8>]> = rows.iter().map(|x| &x[..]).collect();
            // (the picture's middle, a little below it: ground, wood and the figure)
            let (o, ow, oh) = reihe(&rr, wh, (wh.0 * 42 / 100, wh.1 * 52 / 100));
            speichern(dir, &format!("{name}_reihe"), &o, ow, oh);
            let _ = DT;
        }
    }
    Ok(())
}

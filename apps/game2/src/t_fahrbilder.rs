// t_fahrbilder -- (the region) game2 --landstrich-bilder DIR --nur gefahren_..: the civil cars somebody drives (game2_core gefahren.rs), in the land, with the
// game's display over them
//
//   gefahren_ein         beside a parked car in a town's street: the hint; getting in; the seat
//   gefahren_stadt_ART   along a town's street, from outside and from the seat; gefahren_land_ART on a country road; .._nacht_ART the same by night
//   gefahren_acker_ART   over a field; gefahren_dellen_ART after two impacts (ART: a file's name without "ziv_"; --art A,B: which)
//   gefahren_halle_ART   up to a gate, half through it, in a garage, a workshop, a barn; gefahren_hof_ART across a farm's yard; gefahren_schutt_ART over
//                        the rubble in a shelled town

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;

use game::View;
use game2_core::autos::{Nr, Wagenart};
use game2_core::flugplatz::Land;
use game2_core::munster::Gelaende;
use game2_core::panzer::Platz;
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use landstrich::orte::OrtArt;
use landstrich::typen::Hausart;
use physics::math::sqrt;
use physics::{CharacterState, Iso, Quat, Vec3};
use ui::{App, AppDesc, Runtime, Ui};

use crate::bild_handwaffe::Stand as Hand;
use crate::bilder::{speichern, Studio};
use crate::ecken::{Ecken, Umfeld};
use crate::luft::Tageszeit;
use crate::spielerkarte::Spielerkarte;
use crate::t_gefahren::{name, schnell};
use crate::t_jet_bilder::Foto;
use crate::t_land_boden::{feld, gier, route};
use crate::welt::Welt;

const NICHTS: Eingabe = crate::t_jet::NICHTS;

// ---- the display over a picture

struct Innen {
    s: Spiel,
    bild: Rc<gfx::Surface>,
    ecken: Ecken,
    karte: Spielerkarte,
    sicht: View,
    fov: f64,
    hand: Hand,
    welt: Option<Arc<Welt>>,
}

struct Zeichner(Rc<RefCell<Innen>>);

impl App for Zeichner {
    fn frame(&mut self, ui: &mut Ui) {
        let mut da = self.0.borrow_mut();
        let Innen { s, bild, ecken, karte, sicht, fov, hand, welt } = &mut *da;
        let (w, h) = (bild.w, bild.h);
        ui.draw_image(bild, 1, 0, 0, w, h);
        let stand = s.panzer().filter(|_| s.modus == Modus::ImPanzer).map(|p| p.stand(&s.sim));
        let meldung = s.meldung.as_ref().map(|m| crate::texte::meldung(&m.text, &m.werte));
        ecken.zeichnen(ui, w, h, Umfeld { s, welt: welt.as_deref(), karte, sicht, fov: *fov, stand: stand.as_ref(), hand, meldung, pad: false, tab: false, warten: true });
    }
}

/// the display's own things from picture to picture
struct Anzeige {
    ecken: Ecken,
    karte: Spielerkarte,
    ersatz: Option<Spiel>,
    welt: Option<Arc<Welt>>,
}

impl Anzeige {
    /// the game's picture now with its display over it
    fn speichern(&mut self, st: &mut Studio, f: &mut Foto, name: &str) -> Result<(), String> {
        let img = st.bild_lesen(1)?;
        let (w, h) = (f.w, f.h);
        let mut bild = gfx::Surface::new(w as i32, h as i32, gfx::FMT_PARGB);
        let (zeile, breit) = (bild.stride as usize, w as usize * 4);
        for (z, q) in bild.px.chunks_mut(zeile).zip(img.chunks_exact(breit)) {
            for (b, p) in z.chunks_exact_mut(4).zip(q.chunks_exact(4)) {
                b.copy_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        let bild = Rc::new(bild);
        // (the display draws a game that belongs to it: this one is lent)
        let Some(e) = self.ersatz.take() else { return Err(String::from("kein Ersatz")) };
        let s = core::mem::replace(&mut st.s, e);
        let da = Rc::new(RefCell::new(Innen { s, bild, ecken: core::mem::take(&mut self.ecken), karte: core::mem::take(&mut self.karte), sicht: st.sz.bild.ansicht, fov: st.sz.bild.fov, hand: Hand::default(), welt: self.welt.clone() }));
        let desc: &'static AppDesc = alloc::boxed::Box::leak(alloc::boxed::Box::new(AppDesc { title: "hud", w: w as u16, h: h as u16, ..AppDesc::NONE }));
        let mut aus = Vec::new();
        {
            let mut rt = Runtime::new(desc, Zeichner(da.clone()), &style::STYLE).map_err(|e| format!("die Oberfläche: {e}"))?;
            for k in 1..4 {
                rt.command(0, 0);
                rt.step(16 * k, &[]);
            }
            let b = rt.frame();
            for z in b.px.chunks(b.stride as usize).take(h as usize) {
                aus.extend(z[..breit].chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 255]));
            }
        }
        let Ok(q) = Rc::try_unwrap(da) else { return Err(String::from("die Anzeige hält das Spiel fest")) };
        let q = q.into_inner();
        self.ersatz = Some(core::mem::replace(&mut st.s, q.s));
        (self.ecken, self.karte) = (q.ecken, q.karte);
        f.fehler += u32::from(!speichern(f.dir, name, &aus, w, h));
        Ok(())
    }
}

// ---- driving

fn fern(a: [f64; 2], b: [f64; 2]) -> f64 {
    sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]))
}

/// the player's car stands here, looking to there; he is in it
fn hinein(st: &mut Studio, g: &Gelaende, a: Wagenart, farbe: u8, ort: [f64; 2], nach: [f64; 2]) -> Result<Nr, String> {
    let h = a.mass().halb;
    let d = Quat::from_axis_angle(Vec3::Y, gier(Vec3::new(ort[0], 0.0, ort[1]), nach) + core::f64::consts::PI);
    let y = |z: f64| { let q = d.rotate(Vec3::new(0.0, 0.0, z)); g.hoehe(ort[0] + q.x, ort[1] + q.z) };
    let nick = physics::math::atan2(y(-0.6 * h[2]) - y(0.6 * h[2]), 1.2 * h[2]);
    let lage = Iso::new(Vec3::new(ort[0], y(0.0) + 0.02, ort[1]), d.mul(Quat::from_axis_angle(Vec3::X, nick)));
    if st.s.modus == Modus::ImPanzer {
        // (the one before is out of the way)
        let k = st.s.gefecht.as_ref().map(|g| (g.mein, g.panzer.len()));
        st.s.wagen_aussteigen(true);
        if let Some((k, n)) = k {
            let q = [ort[0] + 160.0 + 14.0 * n as f64, ort[1] + 160.0];
            st.s.versetzen(k, Vec3::new(q[0], g.hoehe(q[0], q[1]) + 0.2, q[1]), 0.0);
        }
    }
    let p = lage.transform_point(Vec3::new(h[0] + 1.0, 0.0, 0.0));
    st.s.figur = CharacterState::new(Vec3::new(p.x, g.hoehe(p.x, p.z) + 0.03, p.z));
    st.s.kamera_setzen();
    for _ in 0..20 {
        st.s.tick(&NICHTS);
    }
    let nr = st.s.autos.stellen(a, game2_core::autos::farbe_wie(a, farbe), lage);
    st.s.tick(&NICHTS);
    if !st.s.wagen_einsteigen(nr) {
        return Err(format!("{}: niemand steigt ein: {:?}", name(a), st.s.meldung.as_ref().map(|m| &m.text)));
    }
    Ok(nr)
}

/// so many seconds along the way, no faster than `tempo`; the last ticks are drawn
fn folgen(st: &mut Studio, weg: &[[f64; 2]], tempo: f64, sekunden: f64, zeit: Tageszeit) -> Result<(), String> {
    let takte = (sekunden / DT) as u32;
    let mut n = 0;
    for t in 0..takte {
        let Some((l, r)) = st.s.panzer().map(|p| (p.lage(&st.s.sim), p.richtung(&st.s.sim))) else { return Ok(()) };
        let v = schnell(&st.s);
        while n + 1 < weg.len() && (fern(weg[n], [l.pos.x, l.pos.z]) < 6.0 + 0.5 * v || t == 0 && fern(weg[n + 1], [l.pos.x, l.pos.z]) < fern(weg[n], [l.pos.x, l.pos.z])) {
            n += 1;
        }
        // (slower before a bend)
        let mut bis = tempo;
        for j in n..(n + 9).min(weg.len().saturating_sub(2)) {
            let k = |a: [f64; 2], b: [f64; 2]| gier(Vec3::new(a[0], 0.0, a[1]), b);
            let ab = game::camera::wrap_angle(k(weg[j + 1], weg[j + 2]) - k(weg[j], weg[j + 1])).abs();
            bis = bis.min(sqrt((2.6 * 0.5 * (fern(weg[j], weg[j + 1]) + fern(weg[j + 1], weg[j + 2])).max(6.0) / ab.max(1e-3)).max(12.0) + 3.4 * fern(weg[n], weg[j])));
        }
        let ab = game::camera::wrap_angle(gier(l.pos, weg[n]) - r);
        let e = Eingabe { vor: if v < bis { 1.0 } else if v > bis + 1.5 { -0.6 } else { 0.0 }, seite: (-2.6 * ab).clamp(-1.0, 1.0), ..NICHTS };
        if t + 12 >= takte { st.tick(&e, zeit)? } else { st.s.tick(&e) }
    }
    Ok(())
}

fn platz(st: &mut Studio, p: Platz) {
    let n = Platz::ALLE.iter().position(|q| *q == p).map(|n| n as u8);
    st.s.tick(&Eingabe { platz: n, vor: 0.5, ..NICHTS });
}

/// from outside, from its seat
fn beide(st: &mut Studio, f: &mut Foto, an: &mut Anzeige, name: &str, zeit: Tageszeit) -> Result<(), String> {
    for (p, wie) in [(Platz::Kommandant, "aussen"), (Platz::Fahrer, "sitz")] {
        platz(st, p);
        st.s.kamera_setzen();
        for _ in 0..4 {
            st.tick(&Eingabe { vor: 0.5, ..NICHTS }, zeit)?;
        }
        an.speichern(st, f, &format!("{name}_{wie}"))?;
        crate::t_landstrich::messen(st, &format!("{name}_{wie}"))?;
    }
    // (--messen: the same picture with nobody in the car, which is one of the parked ones then)
    if crate::flag("--messen") {
        platz(st, Platz::Kommandant);
        st.s.kamera_setzen();
        while schnell(&st.s) > 0.2 {
            st.s.tick(&Eingabe { bremse: true, ..NICHTS });
        }
        st.tick(&NICHTS, zeit)?;
        let auge = st.sz.bild.ansicht;
        for wie in ["steht", "leer"] {
            if wie == "leer" {
                st.s.wagen_aussteigen(true);
                for _ in 0..420 {
                    st.s.tick(&NICHTS);
                }
                st.tick(&NICHTS, zeit)?;
            }
            st.sz.bild.im_panzer = false;
            st.sz.bild.ansicht = auge;
            for _ in 0..20 {
                st.zeichnen()?;
            }
            crate::t_landstrich::messen(st, &format!("{name}_{wie}"))?;
            crate::ledger::stand(wie, &st.sz, &st.dev);
        }
    }
    Ok(())
}

pub fn lauf(st: &mut Studio, f: &mut Foto, g: &Gelaende, land: Land) -> Result<(), String> {
    let teile = ["ein", "stadt", "land", "nacht", "acker", "dellen", "halle", "schutt", "hof"].map(|t| f.will(&format!("gefahren_{t}")));
    if !teile.iter().any(|t| *t) || f.nur.is_none() {
        return Ok(());
    }
    let l = land.0;
    let kommt = crate::arg("--art").unwrap_or_else(|| String::from("kompakt"));
    let arten: Vec<Wagenart> = kommt.split(',').filter_map(|n| Wagenart::ALLE.into_iter().find(|a| name(*a) == n)).collect();
    let mut an = Anzeige { ecken: Ecken::default(), karte: Spielerkarte::default(), ersatz: Some(crate::t_panzer::ebene()?), welt: crate::welt::ordner().and_then(|d| Welt::laden(&d).ok()).map(Arc::new) };
    let zeit = crate::t_jet_bilder::zeit();
    let st_: Vec<[f64; 2]> = l.orte.iter().filter(|o| matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt)).map(|o| [o.x as f64, o.z as f64]).collect();
    let doerfer: Vec<[f64; 2]> = l.orte.iter().filter(|o| o.art == OrtArt::Dorf).map(|o| [o.x as f64, o.z as f64]).collect();
    let lang = |w: &[[f64; 2]]| -> f64 { w.windows(2).map(|w| fern(w[0], w[1])).sum() };
    let weg = st_.iter().flat_map(|a| doerfer.iter().map(move |b| (*a, *b))).filter(|(a, b)| (2500.0..5000.0).contains(&fern(*a, *b))).map(|(a, b)| route(land, &[a, b])).find(|w| (3000.0..7000.0).contains(&lang(w))).ok_or("keine Strecke")?;
    // (its first point outside: where no town is about)
    let draussen = (0..weg.len()).find(|&i| l.orte.iter().filter(|o| matches!(o.art, OrtArt::Stadt | OrtArt::Grossstadt | OrtArt::Dorf)).all(|o| fern(weg[i], [o.x as f64, o.z as f64]) > o.radius as f64 + 60.0)).unwrap_or(weg.len() / 2);
    let ab = |i: usize| -> &[[f64; 2]] { &weg[i.min(weg.len() - 3)..] };
    if teile[0] {
        // ---- a car in a street with a free door, the player before it
        let da = crate::t_autoland::strassenwagen(g, land);
        for (n, (ort, lage, a)) in da.into_iter().take(3).enumerate() {
            let p = lage.transform_point(Vec3::new(a.mass().halb[0] + 1.3, 0.0, 0.4));
            st.s.figur = CharacterState::new(Vec3::new(p.x, g.hoehe(p.x, p.z).max(ort.y) + 0.03, p.z));
            st.s.kamera.distance = 3.0;
            st.s.meldung = None;
            st.s.kamera_setzen();
            for _ in 0..16 {
                st.tick(&NICHTS, zeit)?;
            }
            (st.s.kamera.yaw, st.s.kamera.pitch) = st.s.blick_auf(ort + Vec3::new(0.0, 0.9, 0.0));
            st.s.gier = st.s.kamera.yaw;
            for _ in 0..24 {
                st.tick(&NICHTS, zeit)?;
            }
            an.speichern(st, f, &format!("gefahren_ein_{n}_hinweis"))?;
            st.tick(&Eingabe { benutzen: true, ..NICHTS }, zeit)?;
            for _ in 0..26 {
                st.tick(&NICHTS, zeit)?;
            }
            an.speichern(st, f, &format!("gefahren_ein_{n}_drin"))?;
            for _ in 0..60 {
                st.tick(&NICHTS, zeit)?;
            }
            platz(st, Platz::Fahrer);
            for _ in 0..6 {
                st.tick(&NICHTS, zeit)?;
            }
            an.speichern(st, f, &format!("gefahren_ein_{n}_sitz"))?;
            st.s.wagen_aussteigen(true);
        }
    }
    let mut schutt = None;
    for a in arten {
        let n = name(a);
        let schnell = |x: f64| x.min(0.8 * game2_core::gefahren::fahrart(a).vor);
        for (an_, was, von, tempo, sek, z) in [(teile[1], "stadt", 6, 11.0, 14.0, zeit), (teile[2], "land", draussen + 6, 21.0, 16.0, zeit), (teile[3], "nacht", 6, 11.0, 14.0, Tageszeit::Nacht), (teile[3], "nachtland", draussen + 6, 19.0, 14.0, Tageszeit::Nacht)] {
            if !an_ {
                continue;
            }
            st.s.gefahren.dunkel = matches!(z, Tageszeit::Nacht | Tageszeit::Daemmerung);
            let w = ab(von);
            hinein(st, g, a, 3, w[0], w[2])?;
            folgen(st, w, schnell(tempo), sek, z)?;
            beide(st, f, &mut an, &format!("gefahren_{was}_{n}"), z)?;
        }
        st.s.gefahren.dunkel = false;
        if teile[4] {
            if let Some([x, y]) = feld(g, land, 260.0, 24.0, 0.05, 2.5, 3) {
                hinein(st, g, a, 3, [x, y + 110.0], [x, y])?;
                let w: Vec<[f64; 2]> = (0..20).map(|k| [x + 5.0 * physics::math::sincos(0.5 * k as f64).0, y + 105.0 - 10.0 * k as f64]).collect();
                folgen(st, &w, schnell(12.0), 9.0, zeit)?;
                beide(st, f, &mut an, &format!("gefahren_acker_{n}"), zeit)?;
            }
        }
        // (a garage for cars, a workshop for lorries, a barn for what works on a farm)
        let haus = match a { Wagenart::Traktor | Wagenart::Maehdrescher => Hausart::Scheune, Wagenart::Feuerwehr => Hausart::Fahrzeughalle, _ if a.mass().masse > 2400.0 => Hausart::Werkstatt, _ => Hausart::Garage };
        if teile[6] {
            // ---- up to a gate, half through it, in
            let halb = crate::t_hallen::mass(a);
            // (what is parked in the yard may leave no room for a door: the next one then)
            let mut da = None;
            for (nr, t) in crate::t_hallen::passende(land, haus, halb).0.into_iter().filter(|(_, t)| crate::t_hallen::weg_leer(land, t.ort + t.aus, t.ort + t.aus * (2.0 * halb.z + 12.0), halb.x + 0.6)).take(12) {
                let von = t.ort + t.aus * (halb.z + 11.0);
                if hinein(st, g, a, 3, [von.x, von.z], [t.ort.x, t.ort.z]).is_ok() {
                    crate::out(&format!("  {n}: {haus:?} {}/{} bei {:.0} {:.0}\n", nr.0, nr.1, t.ort.x, t.ort.z));
                    da = Some(t);
                    break;
                }
            }
            let Some(t) = da else { continue };
            for (was, bis) in [("davor", -halb.z - 1.2), ("tor", 0.0), ("drin", (t.raum[0] - halb.z - 0.55).min(halb.z + 1.6))] {
                crate::t_hallen::gerade(&mut st.s, t.ort, t.aus * -1.0, bis, true, 1.8);
                // (its rooms, the leaves of its gate come in)
                for _ in 0..40 {
                    st.tick(&Eingabe { bremse: true, ..NICHTS }, zeit)?;
                }
                beide(st, f, &mut an, &format!("gefahren_halle_{n}_{was}"), zeit)?;
                if crate::flag("--spur") {
                    let da = st.s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).map(|b| b.betretene()).unwrap_or_default();
                    let vor = st.s.panzer().map(|p| (p.lage(&st.s.sim).pos - t.ort).dot(t.aus));
                    crate::out(&format!("    {was}: {vor:.1?} m vor dem Tor, offen: {da:?}\n"));
                }
            }
        }
        if teile[7] {
            // ---- along a street of a shelled town: before the highest of its rubble, on it, behind it
            if schutt.is_none() {
                schutt = Some(crate::t_land_fahren::schuttweg(land).ok_or("kein Weg über Schutt")?);
            }
            let Some((z, w, _)) = schutt.as_ref() else { continue };
            if st.s.modus == Modus::ImPanzer {
                st.s.wagen_aussteigen(true);
            }
            if let Some(b) = st.s.karte.as_mut().and_then(|k| k.land_boden.as_mut()) {
                b.zerstoerung = z.clone();
                b.nachholen(&mut st.s.sim);
            }
            let n0 = (0..w.len()).max_by(|a, b| z.auflage.an(w[*a][0], w[*a][1]).total_cmp(&z.auflage.an(w[*b][0], w[*b][1]))).unwrap_or(0);
            let n0 = n0.clamp(3, w.len() - 4);
            hinein(st, g, a, 3, w[0], w[2])?;
            for (was, bis) in [("davor", n0 - 2), ("drauf", n0), ("danach", n0 + 2)] {
                for _ in 0..12 {
                    let Some(l) = st.s.panzer().map(|p| p.lage(&st.s.sim)) else { break };
                    let ab = (0..w.len()).min_by(|a, b| fern(w[*a], [l.pos.x, l.pos.z]).total_cmp(&fern(w[*b], [l.pos.x, l.pos.z]))).unwrap_or(0);
                    if ab >= bis {
                        break;
                    }
                    folgen(st, &w[ab..], 6.0, 1.5, zeit)?;
                }
                beide(st, f, &mut an, &format!("gefahren_schutt_{n}_{was}"), zeit)?;
            }
        }
        if teile[8] {
            // ---- across a farm's yard, past its barn
            let halb = crate::t_hallen::mass(a);
            let quer_frei = |t: &crate::t_hallen::Tor| (-9..=9).all(|k| [6.0, 9.0, 12.0].iter().all(|w| { let p = t.ort + t.aus * *w + Vec3::new(t.aus.z, 0.0, -t.aus.x) * (2.0 * k as f64); game2_core::zerstoerung::treffer::haus_an(land, p.x, p.z, 0.2).is_none() && l.wege.an(p.x as f32, p.z as f32).is_none() }));
            let Some((_, t)) = crate::t_hallen::passende(land, Hausart::Scheune, Vec3::new(1.0, 1.5, 1.8)).0.into_iter().find(|(_, t)| {
                let (m, d) = (t.ort + t.aus * 9.0, Vec3::new(t.aus.z, 0.0, -t.aus.x));
                quer_frei(t) && crate::t_hallen::weg_leer(land, m - d * (14.0 + 2.0 * halb.z), m + d * (10.0 + halb.z), halb.x + 0.4)
            }) else { continue };
            let (m, d) = (t.ort + t.aus * 9.0, Vec3::new(t.aus.z, 0.0, -t.aus.x));
            let von = m - d * (13.0 + halb.z);
            hinein(st, g, a, 3, [von.x, von.z], [m.x, m.z])?;
            for (was, bis) in [("vor", -3.0), ("durch", 8.0)] {
                crate::t_hallen::gerade(&mut st.s, m, d, bis, true, 4.0);
                beide(st, f, &mut an, &format!("gefahren_hof_{n}_{was}"), zeit)?;
            }
        }
        if teile[5] {
            // ---- twice against a wall that nobody sees
            let w = ab(draussen + 6);
            let nr = hinein(st, g, a, 3, w[0], w[2])?;
            for (seite, v) in [(-0.35, 15.0), (0.5, 9.0)] {
                for _ in 0..70 {
                    st.s.tick(&NICHTS);
                }
                let Some(lage) = st.s.panzer().map(|p| p.lage(&st.s.sim)) else { break };
                let h = a.mass().halb;
                let kiste = physics::Shape::cuboid(Vec3::new(h[0], 1.5, 0.3));
                let wo = lage.mul(&Iso::new(Vec3::new(2.0 * seite * h[0], 1.4, h[2] + 4.0), Quat::from_axis_angle(Vec3::Y, 0.25 * f64::from(seite > 0.0))));
                let k = st.s.sim.add(physics::RigidBody::fixed(kiste, wo).with_layers(game2_core::welt::EBENE_WELT, u32::MAX)).ok();
                crate::t_gefahren::schub(&mut st.s, v);
                for t in 0..150 {
                    st.s.tick(&Eingabe { vor: if t < 40 { 0.3 } else { 0.0 }, ..NICHTS });
                }
                if let Some(k) = k {
                    st.s.sim.remove(k);
                }
            }
            for _ in 0..12 {
                st.tick(&NICHTS, zeit)?;
            }
            beide(st, f, &mut an, &format!("gefahren_dellen_{n}"), zeit)?;
            if let Some(w) = st.s.autos.wagen.get(&nr) {
                let (l, h) = (w.lage, a.mass().halb);
                f.von(st, &format!("gefahren_dellen_{n}_nah"), l.transform_point(Vec3::new(1.6, 1.7, h[2] + 2.8)), l.transform_point(Vec3::new(0.0, 0.6, h[2] - 0.6)), 55.0)?;
            }
        }
    }
    Ok(())
}

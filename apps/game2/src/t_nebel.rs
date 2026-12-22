// t_nebel -- (Munster, smoke 2026-12-22) game2 --test nebel: the smoke hides as it looks (game2_core nebel.rs against render3d's smoke.rs)
//
//   formeln     the way of the smoke by the game's rules against render3d's: the gusts and when they come to a place, a puff's way in the
//               wind, what stirs it.  The same clouds give the same balls, bit for bit
//   verwehung   a cloud goes with the wind; a wall tears open downwind while it burns; after its time nothing hides any more
//   salven      each vehicle's launchers close its front, whichever way the wind blows, and it is seen again half a minute later
//   wirbel      under a rotor the smoke opens, behind a vehicle it is torn apart, and comes together again
//   saeule      over a wreck that burns out nobody sees through the column; beside it, and after its time, everybody does
//   sicht       two crews on the plain: while a wall stands between them neither has the other for a target
//   aufwand     what the clouds of a large battle cost a tick
//   bild        (with a baked world and a GPU; SKIP without) a board of squares behind the smoke: how much of its contrast comes through in the
//               picture, against what the rules say about the same line at the same moment

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart};
use game2_core::nebel::{self, Fahne, Nebelbild, Nebelwolke, Ruehrt, Saeule, Wirbel, Wirbelfeld, BOEEN, DAUER, STEIGT, WIND, ZU};
use game2_core::panzer::{dreh, Ende, VORN};
use game2_core::spiel::{Eingabe, DT};
use physics::math::sqrt;
use physics::{Quat, Vec3};
use render3d::math::{exp, pow, tan};

use crate::t_panzer::{ebene, lauf, GRAD, X};
use crate::{out, Ctx};

pub fn run(c: &mut Ctx) {
    formeln(c);
    verwehung(c);
    wirbel(c);
    aufwand(c);
    let r = salven(c).and_then(|_| saeule(c)).and_then(|_| sicht(c)).and_then(|_| bild(c));
    if let Err(e) = r {
        c.check(false, || e);
    }
}

/// a number 0 ..< 1
fn zahl(n: &mut u64) -> f64 {
    *n = (*n ^ (*n >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x1234_5678_9ABC_DEF1);
    ((*n >> 40) as f64) / (1u64 << 24) as f64
}

/// a float of half precision
fn halb(v: f64) -> u32 {
    let b = (v as f32).to_bits();
    let (zeichen, e, m) = ((b >> 16) & 0x8000, (b >> 23) as i32 & 255, b & 0x7f_ffff);
    if e < 113 {
        return zeichen;
    }
    zeichen | (((e - 112) as u32) << 10 | m >> 13) + (m >> 12 & 1)
}

fn formeln(c: &mut Ctx) {
    let mut n = 1u64;
    let (mut b, mut v, mut z, mut w, mut weit) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..3000 {
        let (uhr, alt) = (10.0 + 7000.0 * zahl(&mut n), 18.0 * zahl(&mut n));
        let o = Vec3::new(1600.0 * zahl(&mut n) - 800.0, 30.0 * zahl(&mut n), 1600.0 * zahl(&mut n) - 800.0);
        let (g, r) = (nebel::boeen(uhr), render3d::smoke::gusts(uhr));
        b = b.max((g[0] - r[0]).abs()).max((g[1] - r[1]).abs());
        v = v.max((nebel::verzug(o) - render3d::smoke::gust_delay(WIND, o.to_array())).abs());
        // (a puff's record: smoke.rs)
        let f = if i % 2 == 0 { Fahne::NEBEL } else { Fahne::saeule(0.55 + 0.6 * zahl(&mut n)) };
        let mut rec = [0u32; 32];
        for (k, x) in [(0, o.x), (1, o.y), (2, o.z), (5, f.anfangs)] {
            rec[k] = (x as f32).to_bits();
        }
        let geboren = ((uhr - alt - render3d::smoke::gust_delay(WIND, o.to_array())) * 1e6) as i64 as u32;
        (rec[3], rec[31]) = (geboren & 0xFFFF, geboren & 0xFFFF_0000);
        rec[13] = halb(-f.auftrieb * f.zug) | halb(f.zug) << 16;
        rec[20] = halb(WIND[0] * f.anteil) | halb(WIND[1] * f.anteil) << 16;
        (rec[28], rec[29]) = (halb(STEIGT) << 16, halb(BOEEN) << 16);
        let q = Vec3::from(render3d::smoke::place(&rec, alt));
        let p = nebel::zieht(&f, o, alt, uhr);
        z = z.max((p - q).length());
        weit = weit.max((p - o).length());
        // (what stirs it)
        let mut y = Wirbel::neu(o + Vec3::new(8.0 * zahl(&mut n) - 4.0, -2.0 * zahl(&mut n), 8.0 * zahl(&mut n) - 4.0), 2.0 + 12.0 * zahl(&mut n));
        (y.dreh, y.hub, y.mit, y.stark) = (zahl(&mut n) - 0.5, 3.0 * zahl(&mut n), [2.0 * zahl(&mut n), -zahl(&mut n)], zahl(&mut n));
        w = w.max((y.treibt(o) - Vec3::from(crate::bild_rauch::stir(&y).drives(o.to_array()))).length());
    }
    c.note(&format!("die Regel gegen render3d: Böen {:.4} mm, ihre Ankunft {:.4} ms, der Weg des Rauchs {:.0} mm (auf bis zu {weit:.0} m), Wirbel {:.3} mm", b * 1e3, v * 1e3, z * 1e3, w * 1e3));
    c.check(b < 1e-5 && v < 1e-6, || format!("die Böen: {b} m, {v} s auseinander"));
    // (render3d keeps its numbers in half precision: a thousandth of the way)
    c.check(z < 0.15 && weit > 60.0, || format!("der Weg des Rauchs: {z:.3} m auseinander"));
    c.check(w < 0.005, || format!("die Wirbel: {w:.4} m auseinander"));
    let wolken = wand(Vec3::ZERO, 9.0);
    let q = [Saeule { ort: Vec3::new(20.0, 2.0, 4.0), seit: 50.0, gross: 1.0 }];
    let y = [Wirbel::neu(Vec3::new(5.0, 0.0, 2.0), 8.0)];
    c.check(Nebelbild::neu(&wolken, &q, 77.0, &y) == Nebelbild::neu(&wolken, &q, 77.0, &y), || String::from("zweimal dieselben Wolken: verschiedene Ballen"));
}

/// eight clouds in a row along x, 9 m from one to the next
fn wand(o: Vec3, seit: f64) -> Vec<Nebelwolke> {
    (0..8).map(|i| Nebelwolke { seit, ..Nebelwolke::neu(o + Vec3::new(9.0 * i as f64 - 31.5, 0.0, 2.0 * (i % 3) as f64)) }).collect()
}

/// where the smoke is on the whole
fn schwerpunkt(b: &Nebelbild) -> Vec3 {
    let (s, m) = b.ballen.iter().fold((Vec3::ZERO, 0.0), |a, x| { let g = x.dicht * x.r * x.r; (a.0 + x.ort * g, a.1 + g) });
    s * (1.0 / m.max(1e-9))
}

fn verwehung(c: &mut Ctx) {
    let wind = Vec3::new(WIND[0], 0.0, WIND[1]);
    let hin = wind.normalize_or_zero();
    let um = |seit: f64, uhr: f64| Nebelbild::neu(&[Nebelwolke { seit, ..Nebelwolke::neu(Vec3::ZERO) }], &[], uhr, &[]);
    let (frueh, spaet) = (schwerpunkt(&um(2.0, 102.0)), schwerpunkt(&um(12.0, 112.0)));
    let weg = spaet - frueh;
    c.note(&format!("eine Wolke zieht in zehn Sekunden {:.1} m mit dem Wind, {:.1} m quer dazu, {:.1} m hoch", weg.dot(hin), weg.dot(hin.cross(Vec3::Y)).abs(), weg.y));
    c.check(weg.dot(hin) > 6.0 && weg.dot(hin.cross(Vec3::Y)).abs() < 0.4 * weg.dot(hin), || format!("die Wolke zieht {weg:?}"));
    // ---- the wall, looked at across it: closed where it burns, open here and there downwind, gone in the end
    let (mut zu, mut alle, mut auf, mut frueh) = (0, 0, 0, 0);
    let linien: Vec<(Vec3, Vec3)> = (0..15).map(|i| { let x = 3.0 * i as f64 - 21.0; (Vec3::new(x, 2.2, 80.0), Vec3::new(x + 3.0, 1.8, -60.0)) }).collect();
    let mut war = alloc::vec![0u8; linien.len()];
    for k in 0..60 * 14 {
        let seit = 3.0 + k as f64 * DT;
        let b = Nebelbild::neu(&wand(Vec3::ZERO, seit), &[], 300.0 + seit, &[]);
        for (l, war) in linien.iter().zip(war.iter_mut()) {
            let v = b.verdeckt(l.0, l.1);
            alle += 1;
            zu += u32::from(v);
            // (0: not hidden yet, 1: hidden, 2: open again)
            match (*war, v) {
                (0, true) => *war = 1,
                // (while it still burns with all its strength: torn by the wind and the uneven source, not burnt down)
                (1, false) => (*war, auf, frueh) = (2, auf + 1, frueh + u32::from(seit < 13.0)),
                (2, true) => *war = 1,
                _ => {}
            }
        }
    }
    let anteil = zu as f64 / alle as f64;
    c.note(&format!("eine Wand aus acht Wolken verdeckt 14 s lang {:.0} % der Blicke; {auf}-mal reißt sie vor einem auf, {frueh}-mal davon, solange sie voll brennt", 100.0 * anteil));
    c.check(anteil > 0.80 && anteil < 0.995 && auf > 3 && frueh > 1, || format!("die Wand: {anteil:.2} verdeckt, {auf} auf, {frueh} davon früh"));
    let b = Nebelbild::neu(&wand(Vec3::ZERO, DAUER - 0.5), &[], 300.0, &[]);
    c.check(linien.iter().all(|l| !b.verdeckt(l.0, l.1)), || String::from("die Wand verdeckt nach ihrer Zeit noch"));
}

fn salven(c: &mut Ctx) -> Result<(), String> {
    let mut schlecht = (1.0f64, "");
    let mut n = 0;
    for b in Bauart::alle()? {
        let (links, rechts) = (b.nebel.iter().any(|r| r.1 > 0.0), b.nebel.iter().any(|r| r.1 < 0.0));
        if b.nebel.len() < 6 || b.luft.is_some() || b.art.jet().is_some() || !(links && rechts) {
            continue;
        }
        n += 1;
        let salve = nebel::salve(&b.nebel);
        let weit = salve.iter().map(|s| s.1.abs()).fold(0.0, f64::max).min(25.0 * GRAD);
        let (mut zu, mut alle) = (0, 0);
        for kurs in 0..8 {
            let q = Quat::from_axis_angle(Vec3::Y, kurs as f64 * 45.0 * GRAD);
            let wolken = |seit: f64| -> Vec<Nebelwolke> {
                salve.iter().enumerate().map(|(k, (o, gier))| {
                    let d = q.rotate(dreh([*gier, 0.0]).rotate(VORN));
                    let o = q.rotate(*o) + d * (26.0 + 5.0 * (k % 3) as f64);
                    Nebelwolke { seit, ..Nebelwolke::neu(Vec3::new(o.x, 0.0, o.z)) }
                }).collect()
            };
            for k in 0..10 {
                let seit = 3.5 + k as f64;
                let bild = Nebelbild::neu(&wolken(seit), &[], 40.0 * kurs as f64 + seit, &[]);
                for i in -2..=2 {
                    let auge = q.rotate(dreh([weit * i as f64 / 2.0, 0.0]).rotate(VORN)) * 220.0 + Vec3::new(0.0, 2.2, 0.0);
                    alle += 1;
                    zu += u32::from(bild.verdeckt(auge, Vec3::new(0.0, 1.6, 0.0)));
                }
            }
            let bild = Nebelbild::neu(&wolken(DAUER - 0.5), &[], 40.0 * kurs as f64, &[]);
            let auge = q.rotate(VORN) * 220.0 + Vec3::new(0.0, 2.2, 0.0);
            c.check(!bild.verdeckt(auge, Vec3::new(0.0, 1.6, 0.0)), || format!("{}: nach {DAUER:.0} s noch verdeckt", b.art.name()));
        }
        let anteil = zu as f64 / alle as f64;
        if anteil < schlecht.0 {
            schlecht = (anteil, b.art.name());
        }
        if crate::flag("--ausfuehrlich") {
            out(&format!("    {:<28} {} Wolken, {:.0} %\n", b.art.name(), salve.len(), 100.0 * anteil));
        }
        c.check(anteil > 0.90, || format!("{}: seine Nebelwand verdeckt ihn nur in {:.0} % der Blicke von vorn", b.art.name(), 100.0 * anteil));
    }
    c.note(&format!("{n} Fahrzeuge mit Werfern nach beiden Seiten; am schlechtesten verdeckt: {} ({:.0} % der Blicke von vorn)", schlecht.1, 100.0 * schlecht.0));
    c.check(n > 10, || format!("nur {n} Fahrzeuge mit Werfern"));
    Ok(())
}

fn wirbel(c: &mut Ctx) {
    // ---- a helicopter hovers over the middle of a wall
    let (a, b) = (Vec3::new(0.0, 2.2, 60.0), Vec3::new(0.0, 1.8, -40.0));
    let unter = |f: &Wirbelfeld| Nebelbild::neu(&wand(Vec3::ZERO, 8.0), &[], 200.0, &f.liste).dichte(a, b);
    let mut f = Wirbelfeld::default();
    let ruhig = unter(&f);
    let rotor = Ruehrt::rotor(3, Vec3::ZERO, 8.0, 7.3, 1.0, 1.0);
    for _ in 0..60 * 3 {
        f.tick(&[rotor]);
    }
    let offen = unter(&f);
    for _ in 0..60 * 14 {
        f.tick(&[]);
    }
    let danach = unter(&f);
    c.note(&format!("unter dem Rotor: optische Tiefe {ruhig:.1}, nach drei Sekunden {offen:.1}, vierzehn danach {danach:.1}"));
    c.check(ruhig > ZU && offen < 0.5 * ruhig && offen < ZU && danach > ZU, || format!("der Rotor: {ruhig:.2}, {offen:.2}, {danach:.2}"));
    // ---- a vehicle drives through it
    let mut f = Wirbelfeld::default();
    let v = Vec3::new(0.0, 0.0, 11.0);
    let mut meist = 0;
    for k in 0..60 * 5 {
        let ort = Vec3::new(0.0, 0.0, -44.0) + v * (k as f64 * DT);
        f.tick(&[Ruehrt::fahrzeug(1, ort, 3.7, v)]);
        meist = meist.max(f.liste.len());
    }
    let hinter = unter(&f);
    c.check(hinter < 0.85 * ruhig && (4..=nebel::WIRBEL).contains(&meist), || format!("hinter dem Fahrzeug {hinter:.2} statt {ruhig:.2}, {meist} Wirbel"));
    for _ in 0..60 * 20 {
        f.tick(&[]);
    }
    c.check(f.liste.is_empty(), || format!("{} Wirbel bleiben", f.liste.len()));
}

fn saeule(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), 0.0);
    s.panzer_dazu(Art::Leopard, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    let hier = Vec3::new(X, 0.0, 0.0);
    let q = Vec3::new(-WIND[1], 0.0, WIND[0]).normalize_or_zero();
    let hin = Vec3::new(WIND[0], 0.0, WIND[1]).normalize_or_zero();
    // (across the wind: through the column at a height, so far downwind of it)
    let blick = |hoch: f64, weit: f64| { let m = hier + hin * weit + Vec3::new(0.0, hoch, 0.0); (m - q * 90.0, m + q * 90.0) };
    let zu = |s: &game2_core::spiel::Spiel, hoch: f64, weit: f64| { let (a, b) = blick(hoch, weit); s.gefecht.as_ref().is_some_and(|g| g.nebelbild.verdeckt(a, b)) };
    c.check(!zu(&s, 6.0, 1.0), || String::from("eine Säule ohne Wrack"));
    if let Some(g) = s.gefecht.as_mut() {
        g.beenden(&mut s.sim, 0, Ende::Ausgebrannt, false);
    }
    lauf(&mut s, 60 * 30, &Eingabe::default());
    // (how high it stands, how far it leans)
    let (mut hoch, mut weit) = (0.0f64, 0.0f64);
    for b in s.gefecht.as_ref().map_or(&[][..], |g| &g.nebelbild.ballen) {
        if b.dicht > 0.4 {
            (hoch, weit) = (hoch.max(b.ort.y), weit.max((b.ort - hier).dot(hin)));
        }
    }
    c.note(&format!("die Säule über einem Wrack: {hoch:.0} m hoch, {weit:.0} m mit dem Wind"));
    c.check(hoch > 35.0 && weit > 25.0, || format!("die Säule: {hoch:.1} m hoch, {weit:.1} m weit"));
    let mut n = 0;
    for _ in 0..40 {
        lauf(&mut s, 15, &Eingabe::default());
        // (somewhere over the wreck within three metres to each side: it sways)
        n += u32::from((-2..=4).any(|i| zu(&s, 7.0, 1.5 * i as f64)));
        c.check(!zu(&s, 7.0, -14.0) && !zu(&s, 1.8, 40.0), || String::from("neben der Säule sieht niemand etwas"));
    }
    c.check(n >= 36, || format!("durch die Säule sieht man: nur {n} von 40 Blicken verdeckt"));
    lauf(&mut s, 60 * 240, &Eingabe::default());
    c.check(!(-2..=8).any(|i| zu(&s, 7.0, 1.5 * i as f64)), || String::from("die Säule steht noch nach viereinhalb Minuten"));
    Ok(())
}

fn sicht(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    let (oa, ob) = ((Vec3::new(X, 0.0, 0.0), 0.0), (Vec3::new(X + 12.0, 0.0, -260.0), core::f64::consts::PI));
    s.panzer_dazu(Art::Tiger, oa, oa);
    s.panzer_dazu(Art::Sherman, ob, ob);
    lauf(&mut s, 30, &Eingabe::default());
    s.tick(&Eingabe { gefecht: true, ..Eingabe::default() });
    // (the clouds come before the crews have found each other)
    let nebeln = |s: &mut game2_core::spiel::Spiel| {
        let Some(g) = s.gefecht.as_ref() else { return };
        let m = (g.panzer[0].lage(&s.sim).pos + g.panzer[1].lage(&s.sim).pos) * 0.5;
        if let Some(g) = s.gefecht.as_mut() {
            g.nebel.extend(wand(Vec3::new(m.x, 0.0, m.z), 0.0));
        }
    };
    nebeln(&mut s);
    let (mut verdeckt, mut falsch, mut gesehen, mut lange) = (0u32, 0u32, 0u32, [0.0f64; 2]);
    for k in 0..60 * 34 {
        s.tick(&Eingabe::default());
        // (a second salvo closes what tears open)
        if k == 60 * 7 {
            nebeln(&mut s);
        }
        let Some(g) = s.gefecht.as_ref() else { break };
        if g.panzer.iter().any(|p| p.zerstoert()) {
            break;
        }
        let z: Vec<_> = g.panzer.iter().map(|p| p.als_ziel(&s.sim)).collect();
        for i in 0..2 {
            let auge = g.panzer[i].lage(&s.sim).transform_point(g.panzer[i].bau.optik);
            let ziel = &z[1 - i];
            let zu = g.nebelbild.verdeckt(auge, ziel.turm_mitte()) && g.nebelbild.verdeckt(auge, ziel.wanne_mitte()) && g.nebelbild.verdeckt(auge, ziel.wanne_mitte() + Vec3::new(0.0, 0.8, 0.0));
            lange[i] = if zu { lange[i] + DT } else { 0.0 };
            let hat = g.ki.get(i).is_some_and(|k| k.ziel == Some(1 - i));
            // (a crew looks round a few times a second)
            if lange[i] > 1.2 {
                verdeckt += 1;
                falsch += u32::from(hat);
            }
            gesehen += u32::from(hat);
        }
    }
    c.note(&format!("zwei Besatzungen, eine Wand dazwischen: {:.0} s verdeckt, darin {falsch} Takte mit einem Ziel; sonst {:.0} s", verdeckt as f64 * DT, gesehen as f64 * DT));
    c.check(verdeckt > 600 && falsch == 0, || format!("verdeckt {verdeckt} Takte, in {falsch} davon hat eine Besatzung ihr Ziel"));
    c.check(gesehen > 60, || format!("ohne Nebel sehen sie sich nicht ({gesehen} Takte)"));
    Ok(())
}

fn aufwand(c: &mut Ctx) {
    let nebel: Vec<Nebelwolke> = (0..5).flat_map(|i| wand(Vec3::new(40.0 * i as f64, 0.0, 30.0 * (i % 2) as f64), 3.0 + 2.5 * i as f64)).collect();
    let saeulen: Vec<Saeule> = (0..24).map(|i| Saeule { ort: Vec3::new(35.0 * (i % 6) as f64, 2.0, 45.0 * (i / 6) as f64), seit: 40.0 + i as f64, gross: 1.0 }).collect();
    let y: Vec<Wirbel> = (0..nebel::WIRBEL).map(|i| Wirbel::neu(Vec3::new(9.0 * i as f64, 0.0, 5.0 * (i % 4) as f64), 6.0)).collect();
    let mut n = 5u64;
    let linien: Vec<(Vec3, Vec3)> = (0..1000).map(|_| (Vec3::new(400.0 * zahl(&mut n) - 100.0, 2.0, 400.0 * zahl(&mut n) - 100.0), Vec3::new(400.0 * zahl(&mut n) - 100.0, 2.0, 400.0 * zahl(&mut n) - 100.0))).collect();
    let (mut bauen, mut sehen, mut zu) = (f64::MAX, f64::MAX, 0);
    for _ in 0..12 {
        let t0 = plat::time_us();
        let mut b = Nebelbild::default();
        for k in 0..50 {
            b = Nebelbild::neu(&nebel, &saeulen, 100.0 + k as f64 * DT, &y);
        }
        let t1 = plat::time_us();
        zu = linien.iter().filter(|l| b.verdeckt(l.0, l.1)).count();
        bauen = bauen.min((t1 - t0) as f64 / 50.0);
        sehen = sehen.min((plat::time_us() - t1) as f64 / linien.len() as f64);
    }
    c.note(&format!("24 Säulen, 40 Nebelwolken, {} Wirbel: {bauen:.0} µs im Takt, ein Blick {sehen:.2} µs ({zu} von 1000 verdeckt)", y.len()));
    c.check(bauen < 6000.0 && sehen < 60.0 && zu > 50 && zu < 950, || format!("{bauen:.0} µs, {sehen:.2} µs, {zu} verdeckt"));
}

// ---------------------------------------------------------------- the picture

/// a board of dark and light squares that shine by themselves, across the view
struct Tafel {
    mitte: Vec3,
    rechts: Vec3,
    zelle: f64,
    n: [usize; 2],
}

impl Tafel {
    fn feld(&self, i: usize, j: usize) -> Vec3 {
        self.mitte + self.rechts * (self.zelle * (i as f64 + 0.5 - 0.5 * self.n[0] as f64)) + Vec3::Y * (self.zelle * (j as f64 + 0.5 - 0.5 * self.n[1] as f64))
    }

    fn hinstellen(&self, st: &mut crate::bilder::Studio) -> Result<Vec<render3d::InstanceId>, String> {
        let (r, s) = st.sz.an_gpu().ok_or("keine GPU")?;
        let e = |e: gpu::GpuError| format!("{e}");
        let (h, licht) = (0.5 * self.zelle, 1.0 / s.exposure());
        let mut da = Vec::new();
        for farbe in 0..2 {
            let (mut p, mut ix): (Vec<[f32; 3]>, Vec<u32>) = Default::default();
            for (i, j) in (0..self.n[0]).flat_map(|i| (0..self.n[1]).map(move |j| (i, j))).filter(|(i, j)| (i + j) % 2 == farbe) {
                let (m, o) = (self.feld(i, j) - self.mitte, p.len() as u32);
                p.extend([(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| (m + self.rechts * x + Vec3::Y * y).to_array().map(|v| v as f32)));
                ix.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|k| o + k));
            }
            let vorn = Vec3::Y.cross(self.rechts).to_array().map(|v| v as f32);
            let mesh = r.add_mesh(&render3d::MeshData { positions: &p, normals: &alloc::vec![vorn; p.len()], uvs: &alloc::vec![[0.0; 2]; p.len()], indices: &ix }).map_err(e)?;
            let mut m = render3d::Material::color(0.0, 0.0, 0.0);
            m.emissive = [[0.12, 0.45][farbe] * licht; 3];
            let material = r.add_material(&m).map_err(e)?;
            da.push(s.add(render3d::Instance { mesh, material, transform: render3d::Transform::at(self.mitte.to_array()) }).map_err(e)?);
        }
        Ok(da)
    }
}

/// a line of sight's share of light by the rules, in the picture
type Paar = (f64, f64);

struct Messung {
    tafel: Tafel,
    auge: Vec3,
    ziel: Vec3,
    fov: f64,
    /// each square's contrast with those round it, without smoke
    klar: Vec<f64>,
}

impl Messung {
    /// so many ticks of the game, a frame
    fn frame(&self, st: &mut crate::bilder::Studio, takte: u32, lesen: bool) -> Result<Option<Vec<u8>>, String> {
        lauf(&mut st.s, takte, &Eingabe::default());
        st.bild(crate::szene::Tageszeit::Morgen);
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = crate::bilder::ansicht(self.auge, self.ziel);
        st.sz.bild.fov = self.fov;
        st.off.frame(&st.dev, &mut st.sz, lesen).map_err(|e| format!("{e}"))
    }

    fn kontrast(&self, st: &crate::bilder::Studio, img: &[u8]) -> Vec<f64> {
        let (w, h) = (st.off.w as f64, st.off.h as f64);
        let v = crate::bilder::ansicht(self.auge, self.ziel);
        let rechts = v.forward.cross(v.up);
        let k = 0.5 * h / tan(0.5 * self.fov);
        let hell = |i: usize, j: usize| -> f64 {
            let d = self.tafel.feld(i, j) - self.auge;
            let z = d.dot(v.forward);
            let (x, y, r) = (0.5 * w + k * d.dot(rechts) / z, 0.5 * h - k * d.dot(v.up) / z, 0.25 * self.tafel.zelle * k / z);
            let (mut s, mut n) = (0.0, 0);
            for b in (y - r) as i64..=(y + r) as i64 {
                for a in (x - r) as i64..=(x + r) as i64 {
                    if a >= 0 && b >= 0 && a < w as i64 && b < h as i64 {
                        let o = (b as usize * st.off.w as usize + a as usize) * 4;
                        s += (0..3).map(|c| { let u = img[o + c] as f64 / 255.0; if u <= 0.04045 { u / 12.92 } else { pow((u + 0.055) / 1.055, 2.4) } }).sum::<f64>() / 3.0;
                        n += 1;
                    }
                }
            }
            if n > 0 { s / n as f64 } else { f64::NAN }
        };
        let [nx, ny] = self.tafel.n;
        let l: Vec<f64> = (0..ny).flat_map(|j| (0..nx).map(move |i| (i, j))).map(|(i, j)| hell(i, j)).collect();
        // (against the mean of its four neighbours: what gets brighter evenly across the picture falls out)
        (1..ny - 1).flat_map(|j| (1..nx - 1).map(move |i| (i, j))).map(|(i, j)| {
            let q = |i: usize, j: usize| l[j * nx + i];
            (q(i, j) - 0.25 * (q(i - 1, j) + q(i + 1, j) + q(i, j - 1) + q(i, j + 1))) * if (i + j) % 2 == 1 { 1.0 } else { -1.0 }
        }).collect()
    }

    fn vergleichen(&self, st: &crate::bilder::Studio, img: &[u8], paare: &mut Vec<Paar>) {
        let Some(g) = st.s.gefecht.as_ref() else { return };
        let [nx, ny] = self.tafel.n;
        // (--werte: what a fit of the rule's numbers needs)
        let werte = crate::flag("--werte");
        if werte {
            for w in &g.nebel {
                out(&format!("N {} {:?} {:?} {:?}\n", g.uhr as f64 * DT, w.ort.to_array(), w.seit, w.hang));
            }
            for (p, z) in g.panzer.iter().map(|p| (p, p.als_ziel(&st.s.sim))) {
                if let Some(q) = nebel::saeule(&p.bau, &z.lage, p.schaden.ende.as_ref()) {
                    out(&format!("S {} {:?} {:?} {:?}\n", g.uhr as f64 * DT, q.ort.to_array(), q.seit, q.gross));
                }
            }
        }
        for (k, (t, klar)) in self.kontrast(st, img).into_iter().zip(&self.klar).enumerate() {
            if klar.is_nan() || *klar < 0.06 {
                continue;
            }
            let (i, j) = (1 + k % (nx - 2), 1 + k / (nx - 2));
            debug_assert!(j < ny);
            let q = [(i, j, 0.5), (i - 1, j, 0.125), (i + 1, j, 0.125), (i, j - 1, 0.125), (i, j + 1, 0.125)];
            let regel = q.iter().map(|&(i, j, w)| w * exp(-g.nebelbild.dichte(self.auge, self.tafel.feld(i, j)))).sum::<f64>();
            paare.push((regel, (t / klar).clamp(0.0, 1.2)));
            if werte {
                out(&format!("T {} {:?} {:?} {:.4} {:.4}\n", g.uhr as f64 * DT, self.auge.to_array(), self.tafel.feld(i, j).to_array(), regel, t / klar));
            }
        }
    }
}

/// how well both agree: how much more light comes through by the rules than in the picture on the whole, their correlation, the share of what the
/// rules hide and the picture shows clearly, of what the rules show and the picture hides
fn auswerten(c: &mut Ctx, name: &str, p: &[Paar]) -> [f64; 4] {
    let n = p.len().max(1) as f64;
    let (mr, mb) = (p.iter().map(|x| x.0).sum::<f64>() / n, p.iter().map(|x| x.1).sum::<f64>() / n);
    let (mut rr, mut bb, mut rb) = (1e-12, 1e-12, 0.0);
    for &(r, b) in p {
        (rr, bb, rb) = (rr + (r - mr) * (r - mr), bb + (b - mb) * (b - mb), rb + (r - mr) * (b - mb));
    }
    let zu = exp(-ZU);
    let blind = p.iter().filter(|x| x.0 < zu && x.1 > 0.35).count() as f64 / p.iter().filter(|x| x.0 < zu).count().max(1) as f64;
    let sieht = p.iter().filter(|x| x.0 > 0.35 && x.1 < zu).count() as f64 / p.iter().filter(|x| x.0 > 0.35).count().max(1) as f64;
    let e = [mr - mb, rb / sqrt(rr * bb), blind, sieht];
    c.note(&format!("{name}: {} Blicke, im Mittel kommt nach der Regel {:.2} des Lichts durch, im Bild {:.2}; Korrelation {:.2}; verdeckt, aber im Bild klar {:.1} %, frei, aber im Bild zu {:.1} %", p.len(), mr, mb, e[1], 100.0 * blind, 100.0 * sieht));
    if crate::flag("--ausfuehrlich") {
        for k in 0..10 {
            let (a, b) = (k as f64 * 0.1, (k + 1) as f64 * 0.1);
            let mut v: Vec<f64> = p.iter().filter(|x| x.0 >= a && x.0 < b + f64::from(k == 9)).map(|x| x.1).collect();
            v.sort_by(f64::total_cmp);
            if !v.is_empty() {
                out(&format!("    Regel {a:.1} .. {b:.1}: {:>5} Blicke, im Bild {:.2} ({:.2} .. {:.2})\n", v.len(), v[v.len() / 2], v[v.len() / 10], v[v.len() * 9 / 10]));
            }
        }
    }
    e
}

fn bild(c: &mut Ctx) -> Result<(), String> {
    if crate::arg("--munster").is_none() {
        c.note("das Bild gegen die Regel: ausgelassen (ohne --munster WELT)");
        return Ok(());
    }
    let mut st = match crate::bilder::Studio::munster(960, 540) {
        Ok(st) => st,
        Err(e) => {
            c.note(&format!("das Bild gegen die Regel: ausgelassen ({e})"));
            return Ok(());
        }
    };
    let g = st.s.karte.as_ref().map(|k| k.gelaende.clone()).ok_or("kein Gelände")?;
    let hier = |x: f64, y: f64, z: f64| g.ort(-640.0 + x, 300.0 + z) + Vec3::new(0.0, y, 0.0);
    // ---- the wall of eight clouds
    let auge = hier(0.0, 2.4, 0.0);
    let mitte = hier(4.0, 6.0, -92.0);
    let rechts = (mitte - auge).cross(Vec3::Y).normalize_or_zero();
    let mut m = Messung { tafel: Tafel { mitte, rechts, zelle: 2.4, n: [26, 7] }, auge, ziel: mitte, fov: 34.0 * GRAD, klar: Vec::new() };
    let da = m.tafel.hinstellen(&mut st)?;
    for _ in 0..50 {
        m.frame(&mut st, 1, false)?;
    }
    let img = m.frame(&mut st, 1, true)?.ok_or("kein Bild")?;
    m.klar = m.kontrast(&st, &img);
    let gut = m.klar.iter().filter(|k| **k > 0.06).count();
    c.check(gut * 2 > m.klar.len(), || format!("die Tafel ist kaum zu sehen: {gut} von {} Feldern", m.klar.len()));
    if let Some(q) = st.s.gefecht.as_mut() {
        q.nebel.extend((0..8).map(|i| Nebelwolke::neu(hier(-34.0 + 9.0 * i as f64, 0.0, -56.0 - 2.0 * (i % 3) as f64))));
    }
    let mut paare = Vec::new();
    for k in 0..15 * 27 {
        let lesen = k % 10 == 5;
        if let Some(img) = m.frame(&mut st, 4, lesen)? {
            m.vergleichen(&st, &img, &mut paare);
            if let Some(dir) = crate::arg("--tafel") {
                crate::bilder::speichern(&dir, &format!("tafel_nebel_{:04}", k), &img, 960, 540);
            }
        }
    }
    let [mehr, korr, blind, sieht] = auswerten(c, "Nebel, Bild gegen Regel", &paare);
    c.check(paare.len() > 2000 && korr > 0.9 && mehr.abs() < 0.06, || format!("der Nebel im Bild ist nicht der der Regel: {mehr:.2} mehr Licht, Korrelation {korr:.2}"));
    c.check(blind < 0.05 && sieht < 0.05, || format!("der Nebel: {:.1} % verdeckt und doch klar, {:.1} % frei und doch zu", 100.0 * blind, 100.0 * sieht));
    // ---- a wreck's column
    if let Some((_, s)) = st.sz.an_gpu() {
        for i in da {
            s.remove(i).map_err(|e| format!("{e}"))?;
        }
    }
    let ort = hier(-10.0, 0.05, -60.0);
    let i = st.s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.flug.is_none() && p.bau.w.waffen.first().is_some_and(|w| w.kaliber > 100.0))).ok_or("kein Panzer")?;
    if let Some(q) = st.s.gefecht.as_mut() {
        let (k, mitte) = (q.panzer[i].koerper, q.panzer[i].bau.mitte);
        st.s.sim.set_iso(k, physics::Iso::new(ort + mitte, Quat::IDENTITY));
        st.s.sim.set_velocity(k, Vec3::ZERO, Vec3::ZERO);
    }
    let mitte = hier(6.0, 23.0, -100.0);
    let rechts = (mitte - auge).cross(Vec3::Y).normalize_or_zero();
    let mut m = Messung { tafel: Tafel { mitte, rechts, zelle: 3.2, n: [22, 14] }, auge, ziel: mitte, fov: 50.0 * GRAD, klar: Vec::new() };
    m.tafel.hinstellen(&mut st)?;
    for _ in 0..50 {
        m.frame(&mut st, 1, false)?;
    }
    let img = m.frame(&mut st, 1, true)?.ok_or("kein Bild")?;
    m.klar = m.kontrast(&st, &img);
    if let Some(q) = st.s.gefecht.as_mut() {
        q.beenden(&mut st.s.sim, i, Ende::Ausgebrannt, false);
    }
    let mut paare = Vec::new();
    for k in 0..15 * 34 {
        let lesen = k > 15 * 14 && k % 10 == 5;
        if let Some(img) = m.frame(&mut st, 4, lesen)? {
            m.vergleichen(&st, &img, &mut paare);
            if let Some(dir) = crate::arg("--tafel") {
                crate::bilder::speichern(&dir, &format!("tafel_saeule_{:04}", k), &img, 960, 540);
            }
        }
    }
    let [mehr, korr, blind, sieht] = auswerten(c, "Säule, Bild gegen Regel", &paare);
    c.check(paare.len() > 2000 && korr > 0.88 && mehr.abs() < 0.06, || format!("die Säule im Bild ist nicht die der Regel: {mehr:.2} mehr Licht, Korrelation {korr:.2}"));
    c.check(blind < 0.05 && sieht < 0.05, || format!("die Säule: {:.1} % verdeckt und doch klar, {:.1} % frei und doch zu", 100.0 * blind, 100.0 * sieht));
    Ok(())
}

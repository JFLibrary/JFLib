// t_panzer -- (Munster) game2 --test panzer: the vehicles on a plain far from the town, driven by the game's own input (Spiel::tick); t_gefecht.rs
// has the fight's tests, t_munster.rs the training area's and the pictures
//
//   arten       every kind's files can be read, its track fits, its numbers are sound
//   steht       it settles on its springs at the model's height, level, all its wheels on the ground, and stays where it is
//   fahren      full throttle: near its top speed, straight; the tracks run as fast as the hull; the brake stops it
//   wenden      standing: it turns about its middle where its tracks run against each other, about the inner track where that only
//               stops, not at all where it has a narrowest circle (Werte::kreis), which it then drives at a walking pace; in a bend
//               it turns the way the key says
//   lenken      on wheels: D steers right, forwards and backwards; its circle kerb to kerb is the one its maker gives
//   bordstein   over a kerb of 15 cm: its wheels climb it one after the other, the hull stays calm
//   hang        parked on a slope of 8 degrees it does not creep
//   mauer       a wall stops it
//   plaetze     F1, F2, F3: three eyes; the hatch is open only for the commander, whose looking round leaves the turret alone
//   turm        the turret turns 8.51 degrees a second while the gunner holds A or D, slower the finer the sight, and stops when he lets
//               go; W and S take the gun to its limits; his mouse does nothing, he does not drive
//   schuss      it fires (only the gunner does), the hull rocks, the shell meets what the sight's middle shows; the next round takes its time;
//               over 800 m it drops as far as the sight's mark says
//   gewehre     14 shots a second, a belt of 150, a new one after its time; the bow's ball follows the driver's eye to its stops (19 degrees
//               to each side); through its telescope it fires where that looks
//   kette       the links' way closed, as long as they are, each as far from the next as the pitch; the sprocket's teeth in the middle of
//               the links that lie on it; a torn one lies on the ground and in no wheel
//   einsteigen  in and out by the game's "use"; a save from inside puts the figure beside it

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Art, Bauart, Nutzen, Teil};
use game2_core::gefecht::Was;
use game2_core::panzer::{self, kettenweg, Panzer, Platz, ACHSEN};
use game2_core::spiel::{Eingabe, Modus, Spiel, DT};
use game2_core::welt;
use physics::{Iso, Quat, RigidBody, Shape, Vec3};

use crate::Ctx;

/// where the plain is: far beside the replica of the market
pub const X: f64 = 4000.0;
pub const GRAD: f64 = core::f64::consts::PI / 180.0;

pub fn ebene() -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 900.0, -1.0, -900.0), Vec3::new(X + 900.0, 0.0, 900.0));
    Ok(s)
}

/// a straight kilometre of slabs, 12 m wide and 16 m long, for what drives fast on wheels.  Over the plain, one box of 1.8 km, a hull that stands
/// 30 cm clear is taken for touching it now and then (the known error of lib/physics' GJK on large boxes, docs/GAME2.md wave 1b: below a gap of
/// about 1.5 % of the shape's reach), and from 80 km/h on such a push turned three light cars by 0.1 to 0.3 degrees; slabs of 40 x 120 m still
/// did it to one.  A hull that really scrapes does so on these too
fn strecke() -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    for k in 0..70 {
        let z = 96.0 - 16.0 * f64::from(k);
        welt::kiste(&mut s.sim, Vec3::new(X - 6.0, -1.0, z - 16.0), Vec3::new(X + 6.0, 0.0, z));
    }
    Ok(s)
}

pub fn p(s: &Spiel) -> &Panzer {
    s.panzer().unwrap_or_else(|| unreachable!())
}

pub fn lage(s: &Spiel) -> Iso {
    p(s).lage(&s.sim)
}

/// a Tiger on the plain facing -z with the player in it, settled
fn besetzt() -> Result<Spiel, String> {
    besetzt_mit(Art::Tiger)
}

pub(crate) fn besetzt_mit(art: Art) -> Result<Spiel, String> {
    besetzt_auf(ebene()?, art)
}

fn besetzt_auf(mut s: Spiel, art: Art) -> Result<Spiel, String> {
    let o = (Vec3::new(X, 0.0, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 60, &Eingabe::default());
    Ok(s)
}

pub fn lauf(s: &mut Spiel, n: u32, e: &Eingabe) {
    for _ in 0..n {
        s.tick(e);
    }
}

/// the lean against the vertical (degrees)
pub fn neigung(l: &Iso) -> f64 {
    let u = l.rot.rotate(Vec3::Y);
    physics::math::atan2(physics::math::sqrt(u.x * u.x + u.z * u.z), u.y) / GRAD
}

/// the yaw of the hull's front
pub fn gier(s: &Spiel) -> f64 {
    let v = lage(s).rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    physics::math::atan2(-v.x, -v.z)
}

pub fn run(c: &mut Ctx) {
    let bau = match Bauart::alle() {
        Ok(b) => b,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    // (--nur NAME,..: these kinds alone, how they drive; --alles: every failure instead of the first twelve)
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let dabei = |b: &Bauart| nur.as_ref().is_none_or(|n| n.iter().any(|x| b.art.datei() == x.as_str()));
    for b in bau.iter().filter(|b| dabei(b)) {
        if crate::flag("--alles") {
            c.shown = 0;
        }
        arten(c, b);
        if b.antrieb == Antrieb::Kette {
            kette(c, b);
        }
    }
    let mut alle = || -> Result<(), String> {
        // (the helicopters: t_flug.rs)
        // (what is pulled does not drive: t_anhaenger.rs)
        // (nor does a boat, on land: t_faltbruecke.rs)
        for b in bau.iter().filter(|b| b.antrieb != Antrieb::Luft && b.gezogen.is_none() && !b.art.boot() && dabei(b)) {
            if crate::flag("--alles") {
                c.shown = 0;
            }
            steht(c, b.art)?;
            fahren(c, b.art, b.antrieb == Antrieb::Rad)?;
            if b.gelenke.iter().any(|g| g.nutzen == Nutzen::Sporn) {
                sporn(c, b.art)?;
            }
            if b.antrieb == Antrieb::Kette {
                wenden(c, b.art)?;
            } else {
                lenken(c, b.art)?;
            }
        }
        if nur.is_some() {
            return Ok(());
        }
        bordstein(c)?;
        hang(c)?;
        mauer(c)?;
        plaetze(c)?;
        turm(c)?;
        schuss(c)?;
        gewehre(c)?;
        einsteigen(c)?;
        crate::t_gefecht::run(c)
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

/// a kind's numbers: the armour goes round the parts inside, the eyes are not in the armour behind them, the wheels do not touch
fn arten(c: &mut Ctx, b: &Bauart) {
    let n = b.art.name();
    let r = b.achsen.windows(2).map(|w| w[0] - w[1]).fold(f64::MAX, f64::min);
    // (wheels that stand nearer than they are thick are put into each other: two kinds of them by turns)
    let geschachtelt = b.rad.windows(2).all(|w| w[0] != w[1]);
    c.check(r > 1.94 * b.rolle_r || geschachtelt, || format!("{n}: die Laufräder stehen {r:.3} m auseinander, sind aber {:.3} dick", 2.0 * b.rolle_r));
    // (an aircraft has no turret, its missiles hang in places of their own: t_jet.rs)
    let jet = b.art.jet().is_some();
    for (g, wort) in [(game2_core::bauart::Gruppe::Wanne, "Wanne"), (game2_core::bauart::Gruppe::Turm, "Turm")] {
        c.check(jet || b.w.waffen.is_empty() && wort != "Wanne" || b.koerper.iter().any(|k| k.gruppe == g), || format!("{n}: {wort} ohne Panzerung"));
    }
    // every part in some body of its group (its corners a hand's breadth outside at most)
    for m in &b.module {
        let e = [m.lo, m.hi];
        let mut draussen = 0;
        for k in 0..8 {
            let q = Vec3::new(e[k & 1].x, e[k >> 1 & 1].y, e[k >> 2 & 1].z);
            let mitte = (m.lo + m.hi) * 0.5;
            let q = mitte + (q - mitte) * 0.8;
            if !b.koerper.iter().any(|x| x.gruppe == m.gruppe && x.drin(q)) {
                draussen += 1;
            }
        }
        let frei = matches!(m.teil, Teil::Geschuetz | Teil::Optik | Teil::Turmkranz);
        c.check(frei || draussen <= 2, || format!("{n}: {:?} bei {:?} liegt mit {draussen} Ecken außerhalb der Panzerung", m.teil, m.lo));
    }
    // (a trailer drives with nothing, its ammunition stands beside it)
    let gezogen = b.gezogen.is_some();
    for t in [Teil::Motor, Teil::Getriebe, Teil::Tank, Teil::Turmkranz, Teil::Geschuetz, Teil::Optik] {
        if t == Teil::Geschuetz && b.w.waffen.is_empty() { continue; }
        // (a vehicle without any weapon has no turret and no sight)
        if matches!(t, Teil::Turmkranz | Teil::Optik) && b.w.waffen.is_empty() && !jet { continue; }
        // (a bay of a floating bridge: nothing in it)
        c.check(b.module.iter().any(|m| m.teil == t) || b.antriebslos() || b.nachlaeufer() || gezogen && t == Teil::Getriebe || b.lastanhaenger() || b.gezogen.as_ref().is_some_and(|g| g.tragbar()) && matches!(t, Teil::Motor | Teil::Tank) || jet && matches!(t, Teil::Getriebe | Teil::Turmkranz), || format!("{n}: {t:?} fehlt"));
    }
    c.check(b.module.iter().any(|m| matches!(m.teil, Teil::Munition(_))) || gezogen || b.w.waffen.is_empty(), || format!("{n}: keine Munition"));
    let dick = b.koerper.iter().flat_map(|k| &k.platten).map(|p| p.1).fold(0.0, f64::max);
    c.note(&format!("{n}: {} Körper, {} Teile darin, die dickste Platte {dick:.0} mm, {} Glieder", b.koerper.len(), b.module.len(), b.glieder));
    // (glass counts as half a millimetre of steel, the open top of a car as nothing)
    let duenn = 0.1;
    c.check(dick > 1.0 && b.koerper.iter().flat_map(|k| &k.platten).all(|p| p.1 >= duenn && p.1 < 2000.0), || format!("{n}: eine Platte ohne sinnvolle Dicke"));
    c.check(b.muendungen.len() >= b.w.waffen.iter().filter(|w| w.rohrwaffe()).map(|w| w.muendung + w.rohre).max().unwrap_or(1), || format!("{n}: eine Waffe ohne Mündung"));
    c.check(jet || !b.raketen.is_empty() || !b.w.waffen.iter().any(|w| w.flug == game2_core::waffen::Flug::Lenk), || format!("{n}: Lenkflugkörper ohne Starter"));
    c.check(b.gelenke.len() <= panzer::GELENKE, || format!("{n}: {} Gelenke", b.gelenke.len()));
    if b.antrieb != Antrieb::Kette {
        return;
    }
    // the track's band round its wheels (a little more or less is the slack)
    let w = kettenweg(b, &[0.0; ACHSEN]);
    let soll = b.glieder as f64 * b.teilung;
    c.check((w.lang / soll - 1.0).abs() < 0.012, || format!("{n}: der Weg der Kette ist {:.3} m, ihre Glieder sind {soll:.3} m", w.lang));
}

/// the driver (0), the gunner (1), the commander (2)
fn auf_platz(s: &mut Spiel, n: u8) {
    s.tick(&Eingabe { platz: Some(n), ..Eingabe::default() });
}

/// the angle between two directions (degrees)
fn winkel(a: Vec3, b: Vec3) -> f64 {
    physics::math::atan2(a.cross(b).length(), a.dot(b)) / GRAD
}

/// wheels: it turns the way the key says, back the other way round as a car does, not on the spot; a flat tyre makes it lame
fn lenken(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = besetzt_mit(art)?;
    let o = lage(&s).pos;
    lauf(&mut s, 120, &Eingabe { seite: 1.0, ..Eingabe::default() });
    c.check((lage(&s).pos - o).length() < 0.2 && gier(&s).abs() < 0.02, || format!("{n}: es dreht im Stand"));
    lauf(&mut s, 150, &Eingabe { vor: 0.4, seite: 1.0, ..Eingabe::default() });
    let g = gier(&s);
    c.check(g < -0.25, || format!("{n}: D lenkt nicht nach rechts ({:.0} Grad)", g / GRAD));
    // the circle it needs at a walking pace: its middle's, and kerb to kerb the outer front wheel's outside (to the right: the left
    // wheel, +x)
    let b = &p(&s).bau;
    let (rad, langsam) = (Vec3::new(b.spur_je[0] + 0.5 * b.breite, 0.0, b.achsen[0]), Eingabe { vor: 2.5 / b.w.vor, seite: 1.0, ..Eingabe::default() });
    let [kreis, bordstein] = runde(&mut s, &langsam, [Vec3::ZERO, rad]);
    c.check(kreis > 5.0 && kreis < 32.0, || format!("{n}: der Wendekreis misst {kreis:.1} m"));
    if let Some(soll) = wendekreis(art) {
        c.check((bordstein / soll - 1.0).abs() < 0.06, || format!("{n}: von Bordstein zu Bordstein {bordstein:.1} m statt {soll:.1}"));
    }
    lauf(&mut s, 240, &Eingabe { bremse: true, ..Eingabe::default() });
    let g0 = gier(&s);
    lauf(&mut s, 150, &Eingabe { vor: -1.0, seite: 1.0, ..Eingabe::default() });
    let d = game::camera::wrap_angle(gier(&s) - g0);
    c.check(d > 0.1, || format!("{n}: rückwärts mit D dreht sich die Front nicht nach links ({:.0} Grad)", d / GRAD));
    // a bend at full speed: it does not fall over
    let mut s = besetzt_mit(art)?;
    lauf(&mut s, 60 * 12, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let mut schief = 0.0f64;
    for _ in 0..240 {
        s.tick(&Eingabe { vor: 1.0, seite: -1.0, ..Eingabe::default() });
        schief = schief.max(neigung(&lage(&s)));
    }
    c.check(schief < 16.0, || format!("{n}: in der schnellen Kurve neigt es sich {schief:.0} Grad"));
    c.note(&format!("{n}: Wendekreis {kreis:.1} m (von Bordstein zu Bordstein {bordstein:.1} m), {schief:.1} Grad Neigung in der schnellen Kurve"));
    Ok(())
}

/// a gun's spade: up without a crew, on the ground when the manned vehicle has stood for a while, up again on the way
fn sporn(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    // (the share of its way each of its joints has gone, the least and the most)
    let weg = |s: &Spiel| {
        let g = p(s);
        g.bau.gelenke.iter().zip(&g.gelenke).filter(|(g, _)| g.nutzen == Nutzen::Sporn)
            .map(|(g, w)| (w - g.ruhe) / (g.bis - g.ruhe)).fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x), a.1.max(x)))
    };
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60 * 10, &Eingabe::default());
    let leer = s.gefecht.as_ref().map(|g| {
        let v = &g.panzer[0];
        v.bau.gelenke.iter().zip(&v.gelenke).filter(|(g, _)| g.nutzen == Nutzen::Sporn).all(|(g, w)| *w == g.ruhe)
    });
    c.check(leer == Some(true), || format!("{n}: ohne Besatzung steht der Sporn nicht oben"));
    s.benutzen("panzer:0");
    lauf(&mut s, 60 * 8, &Eingabe::default());
    let unten = weg(&s);
    c.check(unten == (1.0, 1.0), || format!("{n}: im Stand ist der Sporn nicht am Boden: {unten:?}"));
    lauf(&mut s, 60 * 8, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let oben = weg(&s);
    c.check(oben == (0.0, 0.0), || format!("{n}: in der Fahrt hängt der Sporn herunter: {oben:?}"));
    Ok(())
}

/// once round with these keys after it has settled into the circle: how far across the ways of these points of it go
fn runde<const N: usize>(s: &mut Spiel, e: &Eingabe, punkte: [Vec3; N]) -> [f64; N] {
    lauf(s, 60 * 8, e);
    let mut kasten = [(Vec3::new(1e9, 0.0, 1e9), Vec3::new(-1e9, 0.0, -1e9)); N];
    let (mut g, mut summe) = (gier(s), 0.0f64);
    for _ in 0..60 * 60 {
        s.tick(e);
        let l = lage(s);
        for (k, q) in kasten.iter_mut().zip(punkte.map(|q| l.transform_point(q))) {
            *k = (Vec3::new(k.0.x.min(q.x), 0.0, k.0.z.min(q.z)), Vec3::new(k.1.x.max(q.x), 0.0, k.1.z.max(q.z)));
        }
        summe += game::camera::wrap_angle(gier(s) - g);
        g = gier(s);
        if summe.abs() > 2.0 * core::f64::consts::PI {
            break;
        }
    }
    kasten.map(|(lo, hi)| (hi.x - lo.x).max(hi.z - lo.z))
}

/// the turning circle its maker gives, or one estimated from its kin (m): on wheels kerb to kerb, on tracks its middle's
fn wendekreis(art: Art) -> Option<f64> {
    match art {
        // a controlled differential: 62 feet
        Art::Sherman => Some(18.9),
        // AM General: 25 feet radius
        Art::Hmmwv => Some(15.24),
        // (estimated from the G-Class)
        Art::Jeep => Some(11.5),
        // General Dynamics: 12 m
        Art::Foxhound => Some(12.0),
        // KNDS: the front two axles steer
        Art::Boxer | Art::Skyranger35 => Some(21.0),
        // (estimated from the HX 4x4 and the Zetros 6x6)
        Art::LkwHx => Some(21.5),
        _ => None,
    }
}

fn kette(c: &mut Ctx, bau: &Bauart) {
    // at rest, every wheel up, every wheel down, over a wave
    let mut welle = [0.0; ACHSEN];
    for (i, h) in welle.iter_mut().enumerate() {
        *h = 0.09 * physics::math::sin(i as f64 * 1.3);
    }
    let mut plaetze = Vec::new();
    let (glieder, teilung, trieb_r, n) = (bau.glieder, bau.teilung, bau.trieb_r(), bau.art.name());
    for hub in [[0.0; ACHSEN], [bau.ein; ACHSEN], [-bau.aus; ACHSEN], welle] {
        let w = kettenweg(bau, &hub);
        let (a, b) = (w.p[0], w.p[w.p.len() - 1]);
        c.check(a == b, || format!("kette {n}: der Weg ist offen: {a:?} {b:?}"));
        let t = w.lang / glieder as f64;
        c.check((t / teilung - 1.0).abs() < 0.045, || format!("kette {n}: {:.1} mm je Glied statt {:.0}", t * 1000.0, teilung * 1000.0));
        for lauf in [0.0, 0.037, 1.234, -5.6] {
            let zahn = w.glieder(lauf, 0.0, &mut plaetze);
            c.check(plaetze.len() == glieder, || format!("kette {n}: {} Glieder", plaetze.len()));
            let (mut kurz, mut lang, mut daneben, mut drauf) = (f64::MAX, 0.0f64, 0.0f64, 0);
            for i in 0..plaetze.len() {
                let (a, b) = (plaetze[i], plaetze[(i + 1) % plaetze.len()]);
                let l = physics::math::sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]));
                (kurz, lang) = (kurz.min(l), lang.max(l));
                // a link on the sprocket: its middle where a tooth is (they stand every 18 degrees, turned by -zahn)
                let m = [0.5 * (a[0] + b[0]) - bau.trieb[0], 0.5 * (a[1] + b[1]) - bau.trieb[1]];
                let r = physics::math::sqrt(m[0] * m[0] + m[1] * m[1]);
                if (m[0] > 0.05) == bau.trieb_vorn() && m[0].abs() > 0.05 && (r - trieb_r * physics::math::cos(core::f64::consts::PI / bau.zaehne)).abs() < 0.006 {
                    let teil = core::f64::consts::TAU / bau.zaehne;
                    let w = (physics::math::atan2(m[1], m[0]) + zahn) / teil;
                    let rest = (w - (w + if w < 0.0 { -0.5 } else { 0.5 }) as i64 as f64).abs() * teil * trieb_r;
                    daneben = daneben.max(rest);
                    drauf += 1;
                }
            }
            c.check(lang <= 1.05 * t.max(teilung) && kurz > 0.95 * t.min(teilung), || format!("kette {n}: Glieder von {:.1} bis {:.1} mm, Teilung {:.1}", kurz * 1000.0, lang * 1000.0, t * 1000.0));
            c.check(drauf >= 3 && daneben < 0.004, || format!("kette {n}: {drauf} Glieder auf dem Triebrad, ein Zahn {:.0} mm neben seinem Fenster", daneben * 1000.0));
        }
    }
    let b = bau;
    // ---- torn: no link hangs in the air before the wheel in front, none is under the ground
    let w = kettenweg(b, &[0.0; ACHSEN]);
    w.glieder(0.4, 1.0, &mut plaetze);
    let tief = plaetze.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let v = if b.trieb_vorn() { b.trieb } else { b.leit };
    let auf_rad = plaetze.iter().filter(|p| p[0] > v[0] && p[1] > v[1]).count();
    let boden = plaetze.iter().filter(|p| p[1] < b.bolzen_y + 0.05).count();
    c.check(plaetze.len() == glieder && tief > b.bolzen_y - 0.01 && auf_rad == 0 && boden as f64 * teilung > b.achsen[0] - b.achsen[b.n() - 1] + 0.8, || format!("kette {n}: gerissen liegen {boden} Glieder am Boden, {auf_rad} hängen am Rad vorn, das tiefste bei {tief:.3}"));
}

fn steht(c: &mut Ctx, art: Art) -> Result<(), String> {
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 0.0), 0.4);
    s.panzer_dazu(art, o, o);
    let n = art.name();
    lauf(&mut s, 240, &Eingabe::default());
    let l = lage(&s);
    c.check(l.pos.y.abs() < 0.012 && neigung(&l) < 0.4, || format!("{n} steht: {:.0} mm über dem Boden, {:.2} Grad schief", l.pos.y * 1000.0, neigung(&l)));
    let traegt = p(&s).ketten.iter().flat_map(|k| k.rollen).filter(|r| r.traegt && r.hub.abs() < 0.03).count();
    let alle = 2 * p(&s).bau.n();
    c.check(traegt == alle, || format!("{n} steht: {traegt} von {alle} Rollen tragen in Ruhelage"));
    lauf(&mut s, 900, &Eingabe::default());
    let weg = (lage(&s).pos - l.pos).length();
    c.check(weg < 0.002, || format!("{n} steht: in 15 s {:.1} mm gewandert", weg * 1000.0));
    Ok(())
}

fn fahren(c: &mut Ctx, art: Art, rad: bool) -> Result<(), String> {
    let mut s = besetzt_auf(if rad { strecke()? } else { ebene()? }, art)?;
    let (n, w) = (art.name(), p(&s).bau.w);
    let von = lage(&s).pos;
    let mut steil = 0.0f64;
    for t in 0..1080 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        steil = steil.max(neigung(&lage(&s)));
        if crate::flag("--alles") && (t < 20 || t % 60 == 0) {
            let l = lage(&s);
            c.note(&format!("SPUR {n} {t}: x {:.3e} gier {:.3e} rollt {:.3e} v {:.2} lenkt {:.2e} feder {:?}", l.pos.x - von.x, l.rot.rotate(Vec3::Z).x, l.rot.rotate(Vec3::X).y, p(&s).tempo(&s.sim), p(&s).lenk, p(&s).ketten.iter().flat_map(|k| k.rollen.iter().take(2)).map(|r| (r.hub * 1e6) as i64).collect::<Vec<_>>()));
        }
    }
    let (l, v) = (lage(&s), p(&s).tempo(&s.sim));
    let k = p(&s).ketten[0].tempo;
    c.note(&format!("{n}: nach 18 s {:.1} km/h, {:.0} m weit, {:.2} m zur Seite, die Wanne nickt höchstens {steil:.1} Grad", v * 3.6, (l.pos - von).length(), l.pos.x - von.x));
    // (what drives 100 km/h needs its time)
    c.check(v > 0.85 * w.vor.min(26.0), || format!("{n} fahren: nur {:.1} m/s", v));
    c.check((l.pos.x - von.x).abs() < 0.3 && l.pos.z < von.z - 40.0, || format!("{n} fahren: nicht geradeaus: {:?}", l.pos - von));
    c.check((k - v).abs() < 0.06 * v, || format!("{n} fahren: die Kette läuft {k:.2}, die Wanne {v:.2} m/s"));
    c.check(steil < 5.0, || format!("{n} fahren: {steil:.1} Grad genickt"));
    let z = l.pos.z;
    let mut takte = 0;
    while p(&s).tempo(&s.sim) > 0.1 && takte < 600 {
        s.tick(&Eingabe { bremse: true, ..Eingabe::default() });
        takte += 1;
    }
    let weg = (lage(&s).pos.z - z).abs();
    c.check(takte < 420 && weg < (v * v / 8.0 + 6.0).max(45.0), || format!("{n} fahren: der Bremsweg ist {weg:.1} m, {takte} Takte"));
    // back
    let z = lage(&s).pos.z;
    lauf(&mut s, 360, &Eingabe { vor: -1.0, ..Eingabe::default() });
    let v = p(&s).tempo(&s.sim);
    c.check(v < -0.8 * w.zurueck && lage(&s).pos.z > z + 5.0, || format!("{n} fahren: rückwärts {v:.1} m/s"));
    Ok(())
}

fn wenden(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    for (seite, wort) in [(-1.0, "links"), (1.0, "rechts")] {
        let mut s = besetzt_mit(art)?;
        let b = &p(&s).bau;
        // (the middle of the inner track: left is +x)
        let innen = Vec3::new(-seite * b.spur, 0.0, 0.5 * (b.achsen[0] + b.achsen[b.achsen.len() - 1]));
        let w = b.w;
        let von = lage(&s).pos;
        let kette = lage(&s).transform_point(innen);
        let mut g = gier(&s);
        let mut summe = 0.0;
        for _ in 0..360 {
            s.tick(&Eingabe { seite, ..Eingabe::default() });
            let h = gier(&s);
            summe += game::camera::wrap_angle(h - g);
            g = h;
        }
        let weg = (lage(&s).pos - von).length();
        let ab = (lage(&s).transform_point(innen) - kette).length();
        c.note(&format!("{n}: im Stand nach {wort}: {:.0} Grad in 6 s, die Mitte {weg:.2} m gewandert, die innere Kette {ab:.2} m", summe / GRAD));
        // (left is a growing yaw)
        if w.kreis > 0.0 {
            // a controlled differential: standing, it does not turn at all
            c.check(summe.abs() < 2.0 * GRAD && weg < 0.3, || format!("{n} wenden: dreht im Stand nach {wort} {:.0} Grad, {weg:.2} m", summe / GRAD));
        } else if w.gegenlauf {
            // the tracks run against each other: about its middle
            c.check(-summe * seite > 90.0 * GRAD && weg < 1.6, || format!("{n} wenden: nach {wort} {:.0} Grad, {weg:.2} m", summe / GRAD));
        } else {
            // the inner track stops: about that
            c.check(-summe * seite > 90.0 * GRAD && ab < 1.0, || format!("{n} wenden: nach {wort} {:.0} Grad, die innere Kette {ab:.2} m", summe / GRAD));
        }
        // in a bend
        let mut s = besetzt_mit(art)?;
        lauf(&mut s, 300, &Eingabe { vor: 1.0, ..Eingabe::default() });
        let g = gier(&s);
        lauf(&mut s, 180, &Eingabe { vor: 1.0, seite, ..Eingabe::default() });
        let d = game::camera::wrap_angle(gier(&s) - g);
        c.check(-d * seite > 25.0 * GRAD && neigung(&lage(&s)) < 6.0, || format!("{n} wenden: in Fahrt nach {wort} {:.0} Grad, {:.1} Grad schief", d / GRAD, neigung(&lage(&s))));
    }
    // the narrowest circle (Werte::kreis): at a walking pace and the steering held, its middle's is the one it is known for
    let w = art.werte();
    if let Some(soll) = wendekreis(art).filter(|_| w.kreis > 0.0) {
        let mut s = besetzt_mit(art)?;
        let [kreis] = runde(&mut s, &Eingabe { vor: 2.5 / w.vor, seite: 1.0, ..Eingabe::default() }, [Vec3::ZERO]);
        c.note(&format!("{n}: der engste Kreis der Mitte misst {kreis:.1} m (soll {soll:.1})"));
        c.check((kreis / soll - 1.0).abs() < 0.06, || format!("{n} wenden: der engste Kreis misst {kreis:.1} m statt {soll:.1}"));
    }
    Ok(())
}

fn bordstein(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 40.0, 0.0, -80.0), Vec3::new(X + 40.0, 0.15, -20.0));
    let (mut steil, mut ruck, mut hub) = (0.0f64, 0.0f64, 0.0f64);
    let mut vy = 0.0;
    for k in 0..900 {
        s.tick(&Eingabe { vor: if p(&s).tempo(&s.sim) < 5.0 { 1.0 } else { 0.0 }, ..Eingabe::default() });
        let y = s.sim.velocity(p(&s).koerper).map_or(0.0, |v| v.0.y);
        if k > 5 {
            ruck = ruck.max((y - vy).abs() / DT);
        }
        vy = y;
        steil = steil.max(neigung(&lage(&s)));
        hub = hub.max(p(&s).ketten[0].rollen.iter().map(|r| r.hub).fold(0.0, f64::max));
        if lage(&s).pos.z < -40.0 {
            break;
        }
    }
    let l = lage(&s);
    c.note(&format!("über den Bordstein: {steil:.1} Grad geneigt, eine Rolle {:.0} mm eingefedert, größte Beschleunigung {ruck:.1} m/s²", hub * 1000.0));
    c.check(l.pos.z < -40.0 && (l.pos.y - 0.15).abs() < 0.05, || format!("bordstein: steht bei {:?}", l.pos));
    c.check(steil < 6.0 && hub > 0.05 && ruck < 25.0, || format!("bordstein: {steil:.1} Grad, {:.0} mm, {ruck:.0} m/s²", hub * 1000.0));
    Ok(())
}

fn hang(c: &mut Ctx) -> Result<(), String> {
    let mut s = ebene()?;
    let q = Quat::from_axis_angle(Vec3::X, 8.0 * GRAD);
    let mitte = Vec3::new(X, 6.0, -300.0);
    s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(20.0, 0.5, 30.0)), Iso::new(mitte, q)).with_layers(welt::EBENE_WELT, u32::MAX)).map_err(|e| format!("{e:?}"))?;
    let oben = mitte + q.rotate(Vec3::new(0.0, 0.5, 0.0));
    s.panzer_aufstellen(oben + Vec3::new(0.0, 0.25, 0.0), 0.0);
    lauf(&mut s, 400, &Eingabe::default());
    let a = lage(&s).pos;
    lauf(&mut s, 1200, &Eingabe::default());
    let weg = (lage(&s).pos - a).length();
    c.check(weg < 0.005 && neigung(&lage(&s)) > 6.0, || format!("hang: in 20 s {:.0} mm gerutscht, {:.1} Grad geneigt", weg * 1000.0, neigung(&lage(&s))));
    Ok(())
}

fn mauer(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 40.0, 0.0, -32.0), Vec3::new(X + 40.0, 5.0, -30.0));
    lauf(&mut s, 900, &Eingabe { vor: 1.0, ..Eingabe::default() });
    let l = lage(&s);
    c.check(l.pos.z > -28.0 && l.pos.z < -24.0 && neigung(&l) < 5.0, || format!("mauer: steht bei z = {:.2}, {:.1} Grad geneigt", l.pos.z, neigung(&l)));
    Ok(())
}

fn plaetze(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    c.check(s.platz() == Some(Platz::Kommandant), || format!("plaetze: nach dem Einsteigen {:?}", s.platz()));
    // the commander looks round, the turret stays; he does not fire
    let (t, g) = (p(&s).turm, s.kamera.yaw);
    for k in 0..240 {
        s.tick(&Eingabe { blick_x: 0.01, feuer: k == 100, mg: true, ..Eingabe::default() });
    }
    c.check((p(&s).turm - t).abs() < 1e-9 && game::camera::wrap_angle(s.kamera.yaw - g).abs() > 2.0, || format!("plaetze: der Kommandant dreht den Turm um {:.2} Grad", (p(&s).turm - t) / GRAD));
    c.check(p(&s).schuss.is_none() && p(&s).kugeln.iter().all(|k| k.is_none()), || String::from("plaetze: der Kommandant schießt"));
    // the gunner's eye beside the gun, the driver's at the visor: ahead, level, in nobody's steel
    for (n, platz, ort) in [(1, Platz::Richtschuetze, Vec3::new(0.445, 2.26, 1.37)), (0, Platz::Fahrer, p(&s).bau.sehschlitz)] {
        auf_platz(&mut s, n);
        lauf(&mut s, 60, &Eingabe::default());
        let (l, v) = (lage(&s), s.ansicht());
        let q = l.inverse_transform_point(v.eye);
        c.check(s.platz() == Some(platz) && (q - ort).length() < 0.12, || format!("plaetze: {platz:?}: das Auge bei {q:?}"));
        c.check(winkel(v.forward, l.rot.rotate(Vec3::new(0.0, 0.0, 1.0))) < 3.0 && (v.up.dot(v.forward)).abs() < 1e-9, || format!("plaetze: {platz:?} blickt nach {:?}", v.forward));
        c.check(p(&s).luke == 0.0, || format!("plaetze: {platz:?}: die Luke ist offen"));
        // the driver drives, his eye goes with the tank; the gunner does not, his keys are the gun's, his mouse is nothing
        let (von, rohr) = (l.pos, p(&s).rohr);
        lauf(&mut s, 120, &Eingabe { vor: 1.0, ..Eingabe::default() });
        let weg = (lage(&s).pos - von).length();
        if platz == Platz::Fahrer {
            c.check(weg > 1.5 && (s.ansicht().eye - v.eye).length() > 1.5 && p(&s).rohr == rohr, || format!("plaetze: der Fahrer kommt {weg:.2} m weit"));
        } else {
            c.check(weg < 0.02 && p(&s).rohr > rohr + 5.0 * GRAD, || format!("plaetze: der Richtschütze fährt {weg:.2} m, das Rohr steht auf {:.1} Grad", p(&s).rohr / GRAD));
            lauf(&mut s, 30, &Eingabe::default());
            let (t, r) = (p(&s).turm, p(&s).rohr);
            lauf(&mut s, 60, &Eingabe { blick_x: 0.02, blick_y: 0.02, umsehen: true, ..Eingabe::default() });
            c.check(p(&s).turm == t && p(&s).rohr == r, || String::from("plaetze: die Maus bewegt die Kanone"));
        }
        lauf(&mut s, 120, &Eingabe { bremse: true, ..Eingabe::default() });
    }
    auf_platz(&mut s, 2);
    lauf(&mut s, 60, &Eingabe::default());
    c.check(s.platz() == Some(Platz::Kommandant) && p(&s).luke > 0.9, || String::from("plaetze: zurück in der Luke ist sie zu"));
    Ok(())
}

fn turm(c: &mut Ctx) -> Result<(), String> {
    // ---- the speed at each magnification, from its steady turn
    for n in 0..3 {
        let mut s = besetzt()?;
        let zoom = p(&s).bau.w.zoom[n];
        auf_platz(&mut s, 1);
        for _ in 0..n {
            s.tick(&Eingabe { zoom: 1.0, ..Eingabe::default() });
        }
        lauf(&mut s, 90, &Eingabe::default());
        let links = Eingabe { seite: -1.0, ..Eingabe::default() };
        lauf(&mut s, 60, &links);
        let t = p(&s).turm;
        lauf(&mut s, 120, &links);
        let tempo = (p(&s).turm - t) / 2.0 / GRAD;
        let soll = 8.51 * p(&s).bau.w.zoom_tempo[n];
        let feld = s.blickfeld(crate::szene::FELD) / GRAD;
        c.note(&format!("der Turm dreht bei {zoom}facher Vergrößerung {tempo:.2} Grad je Sekunde (eine Umdrehung in {:.0} s), das Bild ist {feld:.1} Grad hoch", 360.0 / tempo));
        c.check((tempo - soll).abs() < 0.02, || format!("turm: {tempo:.3} Grad/s bei {zoom}fach statt {soll:.3}"));
        // the key let go: it stops; a short press is a small step
        lauf(&mut s, 30, &Eingabe::default());
        let t = p(&s).turm;
        lauf(&mut s, 60, &Eingabe::default());
        c.check(p(&s).turm == t, || String::from("turm: er dreht ohne Taste weiter"));
        lauf(&mut s, 4, &links);
        lauf(&mut s, 30, &Eingabe::default());
        let schritt = (p(&s).turm - t) / GRAD;
        c.note(&format!("ein kurzer Druck bei {zoom}facher Vergrößerung: {schritt:.3} Grad ({:.0} cm auf 100 m)", schritt * GRAD * 10_000.0));
        c.check(schritt > 0.005 && schritt < 0.25, || format!("turm: ein kurzer Druck sind {schritt:.3} Grad"));
    }
    // ---- the gun up and down to its limits, the turret to the right
    let mut s = besetzt()?;
    auf_platz(&mut s, 1);
    lauf(&mut s, 300, &Eingabe { vor: 1.0, seite: 1.0, ..Eingabe::default() });
    c.check((p(&s).rohr - p(&s).bau.w.rohr[1]).abs() < 1e-9 && p(&s).turm < -35.0 * GRAD, || format!("turm: oben {:.2} Grad, rechts {:.2}", p(&s).rohr / GRAD, p(&s).turm / GRAD));
    lauf(&mut s, 400, &Eingabe { vor: -1.0, ..Eingabe::default() });
    c.check((p(&s).rohr - p(&s).bau.w.rohr[0]).abs() < 1e-9, || format!("turm: unten {:.2} Grad", p(&s).rohr / GRAD));
    // (over the engine deck it stays up)
    if let Some(q) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
        q.turm = 175.0 * GRAD;
    }
    lauf(&mut s, 60, &Eingabe { vor: -1.0, ..Eingabe::default() });
    c.check(p(&s).rohr > 0.4 * p(&s).bau.w.rohr[0] && p(&s).rohr < 0.0, || format!("turm: nach hinten gesenkt {:.2} Grad", p(&s).rohr / GRAD));
    if let Some(q) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
        q.turm = 0.0;
    }
    lauf(&mut s, 120, &Eingabe { vor: -1.0, ..Eingabe::default() });
    Ok(())
}

/// where the last shell met the town
fn einschlag(s: &Spiel) -> Option<Vec3> {
    s.gefecht.as_ref()?.vorfaelle.iter().rev().find(|v| v.was == Was::Einschlag).map(|v| v.ort)
}

fn schuss(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 40.0, 0.0, -62.0), Vec3::new(X + 40.0, 12.0, -60.0));
    auf_platz(&mut s, 1);
    lauf(&mut s, 120, &Eingabe::default());
    // what the sight's middle shows
    let v = s.ansicht();
    let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) else { return Err(String::from("schuss: die Optik sieht die Mauer nicht")) };
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let laut = s.laute.len();
    let Some(x) = p(&s).schuss else { return Err(String::from("schuss: nichts fiel")) };
    c.check(laut == 1, || format!("schuss: {laut} Laute im ersten Takt"));
    let mut knall = 0;
    let mut nick = 0.0f64;
    let mut zurueck = 0.0f64;
    let mut flug = 0;
    for k in 0..60 {
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        if flug == 0 && einschlag(&s).is_some() {
            flug = k + 2;
        }
        nick = nick.max(neigung(&lage(&s)));
        zurueck = zurueck.max(p(&s).stand(&s.sim).zurueck);
        knall += s.laute.iter().filter(|l| l.art == game2_core::umfeld::LautArt::Einschlag).count();
    }
    let daneben = einschlag(&s).map_or(f64::MAX, |q| (q - h.point).length());
    c.check(daneben < 0.10, || format!("schuss: traf {:?}, die Optik zeigt {:?}", einschlag(&s), h.point));
    c.check((flug as f64 * DT - 56.5 / p(&s).waffe().v0).abs() < 1.5 * DT, || format!("schuss: {flug} Takte unterwegs"));
    c.note(&format!("beim Schuss nickt die Wanne {nick:.1} Grad, das Rohr läuft {:.0} cm zurück", zurueck * 100.0));
    c.check(nick > 0.4 && nick < 6.0 && zurueck > 0.4, || format!("schuss: {nick:.2} Grad, {zurueck:.2} m"));
    c.check(p(&s).schuss.is_some_and(|y| y.nr == x.nr), || String::from("schuss: ein zweiter, bevor geladen war"));
    let laden = p(&s).ladezeit();
    lauf(&mut s, (laden / DT) as u32, &Eingabe::default());
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(p(&s).schuss.is_some_and(|y| y.nr == x.nr + 1), || String::from("schuss: kein zweiter nach dem Laden"));
    c.check(knall == 1 && p(&s).granaten() == p(&s).waffe().vorrat - 2, || format!("schuss: {knall} Einschläge, noch {} Granaten", p(&s).granaten()));
    // ---- far away: the drop is the mark's
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 60.0, 0.0, -806.0), Vec3::new(X + 60.0, 60.0, -804.0));
    auf_platz(&mut s, 1);
    // (up a little, so that the shell reaches the wall)
    lauf(&mut s, 12, &Eingabe { vor: 1.0, ..Eingabe::default() });
    lauf(&mut s, 60, &Eingabe::default());
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    let Some(x) = p(&s).schuss else { return Err(String::from("schuss: nichts fiel")) };
    let mut flug = 0.0;
    while einschlag(&s).is_none() && flug < 4.0 {
        s.tick(&Eingabe::default());
        flug += DT;
    }
    let Some(q) = einschlag(&s) else { return Err(String::from("schuss: die ferne Mauer verfehlt")) };
    let d = q - x.muendung;
    let gefallen = winkel(x.richtung, d) * GRAD;
    let marke = panzer::fall(p(&s).waffe().v0, d.length());
    c.note(&format!("auf {:.0} m ist die Granate {:.1} m gefallen, {:.2} s unterwegs", d.length(), gefallen * d.length(), flug));
    c.check((gefallen / marke - 1.0).abs() < 0.03, || format!("schuss: {gefallen:.5} gefallen, die Marke sagt {marke:.5}"));
    Ok(())
}

fn gewehre(c: &mut Ctx) -> Result<(), String> {
    // ---- the gunner's, on a wall
    let mut s = besetzt()?;
    welt::kiste(&mut s.sim, Vec3::new(X - 200.0, 0.0, -102.0), Vec3::new(X + 200.0, 60.0, -100.0));
    let w = p(&s).bau.w;
    auf_platz(&mut s, 1);
    lauf(&mut s, 60, &Eingabe::default());
    let v = s.ansicht();
    let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) else { return Err(String::from("gewehre: keine Mauer")) };
    let (mut letzte, mut weit, mut zahl, mut leucht) = (0, 0.0f64, 0, 0);
    let mut zeit = 0;
    let mut gurt = 0;
    while p(&s).mg[0].laedt == 0.0 && zeit < 1200 {
        s.tick(&Eingabe { mg: true, ..Eingabe::default() });
        gurt += s.laute.iter().filter(|l| l.art == game2_core::umfeld::LautArt::Gurt).count();
        zeit += 1;
        for k in p(&s).kugeln.iter().flatten().filter(|k| k.nr > letzte).copied().collect::<Vec<_>>() {
            letzte = letzte.max(k.nr);
            zahl += 1;
            leucht += u32::from(k.leucht);
            c.check(!k.bug, || String::from("gewehre: das Bug-MG schießt beim Richtschützen"));
            if let Some((q, _)) = k.treffer {
                weit = weit.max((q - h.point).length());
            }
        }
    }
    let rate = zahl as f64 / (zeit as f64 * DT);
    c.note(&format!("ein Gurt: {zahl} Schuss in {:.1} s ({rate:.1} je Sekunde, {leucht} mit Leuchtspur), auf 100 m höchstens {:.0} cm neben der Mitte", zeit as f64 * DT, weit * 100.0));
    c.check(zahl == w.gurt && (rate - w.mg_tempo).abs() < 0.4 && weit < 0.45 && gurt == 1, || format!("gewehre: {zahl} Schuss, {rate:.2} je Sekunde, {weit:.2} m, {gurt} Gurte"));
    lauf(&mut s, (panzer::GURTZEIT / DT) as u32 + 2, &Eingabe::default());
    c.check(p(&s).mg[0].gurt == w.gurt && p(&s).mg[0].vorrat == w.mg_vorrat - w.gurt, || format!("gewehre: nach dem Laden {:?}", p(&s).mg[0]));
    // ---- the driver's: where he looks (his head stops at the slit's edge, the ball goes further)
    for (seite, hoch) in [(9.0, 4.0), (-9.5, -2.0), (25.0, 1.0), (0.0, 11.0)] {
        let mut s = besetzt()?;
        welt::kiste(&mut s.sim, Vec3::new(X - 200.0, 0.0, -102.0), Vec3::new(X + 200.0, 60.0, -100.0));
        auf_platz(&mut s, 0);
        s.tick(&Eingabe { blick_x: -seite * GRAD, blick_y: -hoch * GRAD, ..Eingabe::default() });
        lauf(&mut s, 90, &Eingabe::default());
        let v = s.ansicht();
        let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) else { return Err(String::from("gewehre: keine Mauer vor dem Fahrer")) };
        let (q, im) = p(&s).bug_ziel(&s.sim, &[]);
        let d = (q - h.point).length();
        c.check(p(&s).kopf[0].abs() <= 10.0 * GRAD + 1e-9 && p(&s).kopf[1].abs() <= 5.0 * GRAD + 1e-9, || format!("gewehre: der Kopf steht auf {:?}", p(&s).kopf));
        c.check(im && d < 0.1, || format!("gewehre: Blick {seite} {hoch}: das Bug-MG zeigt {d:.2} m daneben, im Bereich: {im}"));
        c.check(p(&s).bug[0].abs() <= panzer::BUG_SEITE + 1e-9, || format!("gewehre: die Kugel steht auf {:.1} Grad", p(&s).bug[0] / GRAD));
        lauf(&mut s, 30, &Eingabe { mg: true, ..Eingabe::default() });
        // ---- the same through its telescope: its middle is where the bullets go, within the ball's reach
        s.tick(&Eingabe { zoom: 1.0, ..Eingabe::default() });
        lauf(&mut s, 60, &Eingabe::default());
        let v = s.ansicht();
        let feld = s.blickfeld(crate::szene::FELD);
        c.check(p(&s).kzf && (feld - panzer::KZF_FELD).abs() < 1e-9, || format!("gewehre: das Zielfernrohr zeigt {:.1} Grad", feld / GRAD));
        if let Some((_, h)) = s.sim.world().ray_cast(v.eye, v.forward, 500.0, &physics::Filter::mask(welt::EBENE_WELT)) {
            let d = winkel(p(&s).bug_ziel(&s.sim, &[]).0 - v.eye, h.point - v.eye);
            c.check(d < 0.15, || format!("gewehre: durch das Zielfernrohr {d:.2} Grad daneben"));
        }
        s.tick(&Eingabe { blick_x: -90.0 * GRAD, ..Eingabe::default() });
        lauf(&mut s, 60, &Eingabe::default());
        c.check((p(&s).bug[0] - 19.0 * GRAD).abs() < 1e-6, || format!("gewehre: ganz links steht die Kugel auf {:.2} Grad", p(&s).bug[0] / GRAD));
        s.tick(&Eingabe { zoom: -1.0, ..Eingabe::default() });
        c.check(!p(&s).kzf, || String::from("gewehre: zurück am Sehschlitz"));
        c.check(p(&s).kugeln.iter().flatten().all(|k| k.bug) && p(&s).mg[1].gurt < w.gurt, || String::from("gewehre: das Bug-MG schweigt"));
    }
    Ok(())
}

fn einsteigen(c: &mut Ctx) -> Result<(), String> {
    let mut s = besetzt()?;
    c.check(s.modus == Modus::ImPanzer && p(&s).luke > 0.9, || format!("einsteigen: {:?}, die Luke {:.1}", s.modus, p(&s).luke));
    // a save from inside
    let b = game2_core::speicher::speichern(&s);
    let mut t = ebene()?;
    t.panzer_aufstellen(Vec3::new(X, 0.0, 0.0), 0.0);
    game2_core::speicher::laden(&mut t, &b).map_err(|e| format!("{e:?}"))?;
    let d = t.figur.position - lage(&t).pos;
    c.check(t.modus == Modus::ZuFuss && physics::math::sqrt(d.x * d.x + d.z * d.z) > 2.0, || format!("einsteigen: nach dem Laden {:?} bei {d:?}", t.modus));
    s.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
    let d = s.figur.position - lage(&s).pos;
    c.check(s.modus == Modus::ZuFuss && physics::math::sqrt(d.x * d.x + d.z * d.z) > 2.0 && s.figur.position.y.abs() < 0.1, || format!("einsteigen: nach dem Aussteigen {:?} bei {d:?}", s.modus));
    lauf(&mut s, 120, &Eingabe::default());
    c.check(p(&s).luke == 0.0, || String::from("einsteigen: die Luke bleibt offen"));
    Ok(())
}

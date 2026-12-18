// t_kamera -- the group kamera: the camera over the shoulder (game2_core, kamera.rs; S14) in the replica of the market, driven
// by synthetic input (Eingabe) tick by tick, never by the system's mouse or keys
//
//   framing     the figure a little left of the picture's middle (its head 6 to 20 degrees left of the view's axis), the eye
//               right of and above the head, ARM behind the pivot
//   free look   turning the view while standing does not turn the figure; letting go leaves the view where it is (no
//               swing back on foot, two seconds); starting to walk forward turns the figure into the view (within half a
//               second) and it walks along it
//   walls       through the shop's corridor into the workshop, along the walls of the room, and in the lane beside the
//               corner house with the view across it: at every tick nothing lies between the head and the eye (a ray) and
//               the eye is in no wall (a sphere of the near plane); the arm pulled in at once and eased out again (never
//               more than RAUS a tick plus 8 %, after HALTEN ticks), few reversals of the arm (no jitter)
//   figure      while the figure is shown the eye is never nearer than NAH_KOPF to its head or NAH_KOERPER to its body;
//               in a corner (walls behind and to the right) the camera hides it or stays off it
//   steps       walking up the shop's two steps the pivot rises smoothly (at most a fifth of the step a tick)
//   car         behind the car after getting in; the view held (umsehen) stays where it was put for three seconds;
//               let go, it swings back behind the car within three seconds; in the lane its eye is in no wall either
//   save        a save in the middle of an eased-out arm continues with the same camera (the shoulder, the height)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::camera::wrap_angle;
use game2_core::ablauf::{Schritt, Spieler};
use game2_core::kamera::{ARM, HALTEN, NAH_KOERPER, NAH_KOPF, RAUS, SEITE};
use game2_core::spiel::{gier_von_iso, Eingabe, Modus, Spiel, DT, KOPF};
use game2_core::{speicher, welt};
use physics::{Filter, Iso, Shape, Vec3};

use crate::t_spiel::nachbau_spiel;
use crate::Ctx;

/// the head of the figure
fn kopf(s: &Spiel) -> Vec3 {
    s.ort() + Vec3::new(0.0, KOPF, 0.0)
}

/// the distance of p from the segment a b
fn zur_strecke(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

/// what must hold at every tick: nothing between the head (or the car's pivot) and the eye, the eye in no wall, the
/// visible figure not cut by the eye -> the problem, if any
fn eine(s: &Spiel) -> Option<String> {
    let v = s.ansicht();
    let w = s.sim.world();
    let f = Filter::mask(welt::EBENE_WELT | welt::EBENE_TUER);
    let von = match s.modus {
        Modus::ZuFuss => kopf(s),
        Modus::ImAuto | Modus::ImPanzer => s.kamera.target,
    };
    let d = v.eye - von;
    let l = d.length();
    if l > 1e-6 {
        if let Some((_, h)) = w.ray_cast(von, d / l, l, &f) {
            return Some(format!("between the head and the eye a wall at {:.3} of {l:.3} m ({:?})", h.t, h.point));
        }
    }
    let mut im = Vec::new();
    w.overlap(&Shape::sphere(0.06), &Iso::at(v.eye), &f, &mut im);
    if !im.is_empty() {
        return Some(format!("the eye {:?} in a wall", v.eye));
    }
    if s.modus == Modus::ZuFuss && !s.kamera_nah {
        let k = (v.eye - kopf(s)).length();
        let p = s.ort();
        let b = zur_strecke(v.eye, p + Vec3::new(0.0, 0.3, 0.0), p + Vec3::new(0.0, 1.45, 0.0));
        if k < NAH_KOPF - 1e-9 || b < NAH_KOERPER - 1e-9 {
            return Some(format!("the figure shown with the eye {k:.3} m from its head, {b:.3} m from its body"));
        }
    }
    None
}

/// a walk of steps on a game, every tick checked (eine) -> the first problem, the arm's lengths
fn gang(s: &mut Spiel, schritte: Vec<Schritt>, mut extra: impl FnMut(&Spiel, &mut Eingabe)) -> (Option<String>, Vec<f64>, Option<String>) {
    let mut p = Spieler::neu(schritte);
    let mut arm = Vec::new();
    let mut fehler = None;
    let t0 = s.takt;
    while !p.fertig() && s.takt < t0 + 180 * 60 {
        let mut e = p.eingabe(s);
        extra(s, &mut e);
        if p.fertig() {
            break;
        }
        s.tick(&e);
        arm.push(s.kamera_abstand);
        if fehler.is_none() {
            fehler = eine(s).map(|x| format!("tick {}: {x}", s.takt));
        }
    }
    let pf = p.fehler.clone().or_else(|| (!p.fertig()).then(|| format!("not done after {} ticks (step {})", s.takt - t0, p.i)));
    (fehler, arm, pf)
}

/// how the arm changed: (the largest step out, how often it turned from in to out or back by more than a millimetre)
fn arm_lauf(arm: &[f64]) -> (f64, u32) {
    let mut raus: f64 = 0.0;
    let mut wenden = 0;
    let mut vorher = 0.0f64;
    for w in arm.windows(2) {
        let d = w[1] - w[0];
        raus = raus.max(d / w[0].max(0.1));
        if d.abs() > 0.001 {
            if vorher != 0.0 && d.signum() != vorher.signum() {
                wenden += 1;
            }
            vorher = d;
        }
    }
    (raus, wenden)
}

pub fn run(c: &mut Ctx) {
    let Ok(mut s) = nachbau_spiel() else {
        c.check(false, || String::from("no game"));
        return;
    };
    // ---- framing at the start (one tick to settle the casts)
    s.tick(&Eingabe::default());
    let v = s.ansicht();
    let r = v.right();
    let h = kopf(&s) - v.eye;
    let quer = h.dot(r);
    let vor = h.dot(v.forward);
    let winkel = physics::math::atan2(quer, vor).to_degrees();
    c.check(vor > 1.5 && quer < 0.0 && (6.0..=20.0).contains(&-winkel), || format!("the head {:.1} degrees left of the middle, {vor:.2} m ahead", -winkel));
    let e = v.eye - kopf(&s);
    c.check(e.dot(r) > 0.3 && e.y > 0.0 && e.y < 0.6, || format!("the eye from the head: right {:.2}, up {:.2}", e.dot(r), e.y));
    c.check((s.kamera_abstand - ARM).abs() < 1e-9 && (s.kamera_seite - SEITE).abs() < 1e-9 && !s.kamera_nah, || format!("the arm {:.3}, the shoulder {:.3} on the open square", s.kamera_abstand, s.kamera_seite));
    c.note(&format!("Schulterkamera: der Kopf {:.1} Grad links der Bildmitte, das Auge {:.2} m rechts und {:.2} m über dem Kopf, {:.2} m dahinter", -winkel, e.dot(r), e.y, -e.dot(v.forward)));
    // ---- free look: standing, the figure does not turn; let go, the view stays; walking forward turns the figure into it
    let gier0 = s.gier;
    let yaw0 = s.kamera.yaw;
    for _ in 0..30 {
        s.tick(&Eingabe { blick_x: -0.04, umsehen: true, ..Eingabe::default() });
    }
    let gedreht = wrap_angle(s.kamera.yaw - yaw0);
    c.check((gedreht - 1.2).abs() < 1e-9 && wrap_angle(s.gier - gier0).abs() < 1e-12, || format!("free look: the view turned {gedreht:.4} (1.2), the figure {:.4}", wrap_angle(s.gier - gier0)));
    for _ in 0..120 {
        s.tick(&Eingabe::default());
    }
    c.check((wrap_angle(s.kamera.yaw - yaw0) - 1.2).abs() < 1e-9, || format!("let go: the view swung to {:.4}", wrap_angle(s.kamera.yaw - yaw0)));
    let mut gedreht_nach = None;
    for k in 0..60 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        if gedreht_nach.is_none() && wrap_angle(s.gier - s.kamera.yaw).abs() < 0.05 {
            gedreht_nach = Some(k + 1);
        }
    }
    let v = s.figur.velocity;
    let (fw, _, _) = game::camera::basis(s.kamera.yaw, 0.0);
    let laengs = (v.x * fw.x + v.z * fw.z) / physics::math::sqrt(v.x * v.x + v.z * v.z).max(1e-9);
    c.check(gedreht_nach.is_some_and(|k| k <= 30) && laengs > 0.99, || format!("walking: the figure faced the view after {gedreht_nach:?} ticks, walks {laengs:.3} along it"));
    // ---- through the shop's corridor into the workshop and along its walls, the camera behind; every tick checked
    let Ok(mut s) = nachbau_spiel() else { return };
    let o = s.orte.clone();
    let w = &o.werkstatt;
    s.tuer.aufgeschlossen = true;
    s.tuer.offen = true;
    // (round the room between the furniture: the desk and the counter on the left, the bench and the drawers on the right)
    let hin = alloc::vec![
        Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.0, 1.6)), laufen: false, nah: 0.2 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.25, -0.5)), laufen: false, nah: 0.2 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.28, -2.3)), laufen: false, nah: 0.2 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(3.4, 0.28, -4.0)), laufen: false, nah: 0.25 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(2.2, 0.28, -6.45)), laufen: false, nah: 0.25 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(5.2, 0.28, -6.45)), laufen: false, nah: 0.25 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(6.2, 0.28, -5.6)), laufen: false, nah: 0.25 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(5.5, 0.28, -2.6)), laufen: false, nah: 0.25 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.28, -2.0)), laufen: false, nah: 0.25 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.25, -0.3)), laufen: false, nah: 0.2 },
        Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.0, 2.0)), laufen: false, nah: 0.2 },
    ];
    let (f, arm, pf) = gang(&mut s, hin, |_, _| {});
    c.check(pf.is_none(), || format!("the walk through the workshop: {}", pf.clone().unwrap_or_default()));
    c.check(f.is_none(), || format!("the workshop: {}", f.clone().unwrap_or_default()));
    let (raus, wenden) = arm_lauf(&arm);
    let kurz = arm.iter().cloned().fold(f64::INFINITY, f64::min);
    c.check(kurz < 1.5, || format!("the room's walls never pulled the arm in (shortest {kurz:.2} m)"));
    c.check(raus <= RAUS * DT / 0.1 + 0.08 + 1e-9 && wenden <= 12, || format!("the arm in the workshop: out by up to {:.1} % a tick, {wenden} reversals", raus * 100.0));
    c.note(&format!("Werkstatt: der Arm zwischen {kurz:.2} und {:.2} m, {wenden} Umkehrungen in {} Takten", arm.iter().cloned().fold(0.0, f64::max), arm.len()));
    // ---- the lane beside the corner house, the view across it (90 degrees to the right of the way): the wall pulls the arm in
    let Ok(mut s) = nachbau_spiel() else { return };
    let a = o.auto;
    let (sn, cs) = physics::math::sincos(a.gier);
    let rechts = Vec3::new(cs, 0.0, -sn);
    let vorn = Vec3::new(-sn, 0.0, -cs);
    // (the car out of the way: this walk is about the walls)
    let weg = physics::Iso::at(Vec3::new(o.grenze[0] + 5.0, -20.0, o.grenze[1] + 5.0));
    s.sim.set_iso(s.wagen.koerper, weg);
    // (along the far side of the lane, 0.5 m from the houses across it, the view across to the corner house: the far side's
    // wall behind the eye; walking sideways down the lane, 12 m, every tick checked)
    let p0 = a.ort - rechts * 1.4 + vorn * 4.0;
    s.figur = physics::CharacterState::new(p0);
    s.kamera.yaw = physics::math::atan2(-rechts.x, -rechts.z);
    s.kamera.pitch = -0.1;
    s.gier = s.kamera.yaw;
    s.kamera_setzen();
    let mut arm = Vec::new();
    let mut f = None;
    for _ in 0..480 {
        s.tick(&Eingabe { seite: 1.0, ..Eingabe::default() });
        arm.push(s.kamera_abstand);
        f = f.or_else(|| eine(&s).map(|x| format!("tick {}: {x}", s.takt)));
    }
    let gegangen = Vec3::new(s.ort().x - p0.x, 0.0, s.ort().z - p0.z).length();
    let pf = (gegangen < 10.0).then(|| format!("only {gegangen:.2} m down the lane"));
    c.check(pf.is_none(), || format!("the walk in the lane: {}", pf.clone().unwrap_or_default()));
    c.check(f.is_none(), || format!("the lane: {}", f.clone().unwrap_or_default()));
    let kurz = arm.iter().cloned().fold(f64::INFINITY, f64::min);
    let (_, wenden) = arm_lauf(&arm);
    c.check(kurz < 1.6 && wenden <= 8, || format!("the lane: the arm down to {kurz:.2} m, {wenden} reversals"));
    c.note(&format!("Hafnergasse (Nachbau), Blick quer: der Arm bis {kurz:.2} m, {wenden} Umkehrungen"));
    // ---- the arm eases out: from a wall behind into the open, not at once, never faster than its rate
    let Ok(mut s) = nachbau_spiel() else { return };
    // (0.7 m in front of the shop's front wall, the view away from it to the square: the wall behind pulls the arm in)
    let vor_wand = w.welt(Vec3::new(1.5, 0.0, 0.7));
    s.figur = physics::CharacterState::new(vor_wand);
    s.kamera.yaw = gier_von_iso(&Iso::new(Vec3::ZERO, w.drehung())) + core::f64::consts::PI;
    s.kamera.pitch = 0.0;
    s.kamera_setzen();
    s.tick(&Eingabe::default());
    let an_der_wand = s.kamera_abstand;
    let mut laengen = alloc::vec![an_der_wand];
    // walk away from the wall (towards the square: the view's forward)
    for _ in 0..150 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        laengen.push(s.kamera_abstand);
    }
    let erstes_raus = laengen.windows(2).position(|w| w[1] > w[0] + 1e-9);
    let schritt_max = laengen.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
    c.check(an_der_wand < 1.0 && erstes_raus.is_some_and(|k| k as u32 >= HALTEN - 1) && schritt_max <= (RAUS * DT).max(0.08 * ARM) + 1e-9 && (laengen[laengen.len() - 1] - ARM).abs() < 1e-9,
        || format!("easing out: at the wall {an_der_wand:.3}, out from tick {erstes_raus:?}, the largest step {schritt_max:.4}, at the end {:.3}", laengen[laengen.len() - 1]));
    // ---- a corner: walls behind and to the right (the room's corner by the counter's end): the figure hidden or the eye off it
    let Ok(mut s) = nachbau_spiel() else { return };
    s.tuer.aufgeschlossen = true;
    s.tuer.offen = true;
    let ecke = w.welt(Vec3::new(7.15, 0.28, -1.35));
    s.figur = physics::CharacterState::new(ecke);
    // the view into the house (its -z): the front wall 0.35 m behind, the side wall 0.43 m to the right
    let dreh = gier_von_iso(&Iso::new(Vec3::ZERO, w.drehung()));
    s.kamera.yaw = dreh;
    s.kamera.pitch = -0.1;
    s.gier = s.kamera.yaw;
    s.kamera_setzen();
    let mut nah = 0;
    let mut wechsel = 0;
    let mut problem = None;
    for k in 0..40 {
        let war = s.kamera_nah;
        s.tick(&Eingabe { blick_x: if k < 20 { 0.03 } else { 0.0 }, umsehen: k < 20, ..Eingabe::default() });
        if s.kamera_nah {
            nah += 1;
        }
        if s.kamera_nah != war {
            wechsel += 1;
        }
        if problem.is_none() {
            problem = eine(&s);
        }
    }
    c.check(problem.is_none() && wechsel <= 2, || format!("the corner: {} ({wechsel} times shown or hidden)", problem.clone().unwrap_or_default()));
    c.note(&format!("Ecke der Werkstatt: der Arm {:.2} m, die Schulter {:.2} m, die Figur in {nah} von 40 Takten verborgen", s.kamera_abstand, s.kamera_seite));
    // ---- the shop's steps: the pivot rises smoothly
    let Ok(mut s) = nachbau_spiel() else { return };
    s.tuer.aufgeschlossen = true;
    s.tuer.offen = true;
    let mut sprung: f64 = 0.0;
    let mut fuss: f64 = 0.0;
    let mut vorher = s.kamera_hoehe;
    let mut fvorher = s.ort().y;
    let mut p = Spieler::neu(alloc::vec![Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.0, 1.6)), laufen: false, nah: 0.2 }, Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.25, -0.4)), laufen: false, nah: 0.2 }]);
    while !p.fertig() && s.takt < 60 * 40 {
        let e = p.eingabe(&s);
        if p.fertig() {
            break;
        }
        s.tick(&e);
        sprung = sprung.max((s.kamera_hoehe - vorher).abs());
        fuss = fuss.max((s.ort().y - fvorher).abs());
        vorher = s.kamera_hoehe;
        fvorher = s.ort().y;
    }
    c.check(p.fehler.is_none() && fuss > 0.03 && sprung <= 0.5 * fuss, || format!("the steps: the feet up to {fuss:.3} m a tick, the pivot {sprung:.3} m"));
    c.note(&format!("Stufen: die Füße bis {:.0} mm je Takt, der Drehpunkt bis {:.0} mm", fuss * 1000.0, sprung * 1000.0));
    // ---- the car: behind it, the view held stays, let go it swings back; in the lane no wall between
    let Ok(mut s) = nachbau_spiel() else { return };
    s.benutzen("auto");
    for _ in 0..90 {
        s.tick(&Eingabe::default());
    }
    let hinter = |s: &Spiel| wrap_angle(gier_von_iso(&s.auto_lage()) - s.kamera.yaw).abs();
    c.check(s.modus == Modus::ImAuto && hinter(&s) < 0.02, || format!("in the car: the view {:.3} rad from behind it", hinter(&s)));
    for _ in 0..20 {
        s.tick(&Eingabe { blick_x: 0.06, umsehen: true, ..Eingabe::default() });
    }
    let frei = s.kamera.yaw;
    let mut problem = None;
    for _ in 0..180 {
        s.tick(&Eingabe { umsehen: true, ..Eingabe::default() });
        problem = problem.or_else(|| eine(&s));
    }
    c.check((s.kamera.yaw - frei).abs() < 1e-12, || format!("the view held in the car moved by {:.4}", s.kamera.yaw - frei));
    let mut zurueck = None;
    for k in 0..240 {
        s.tick(&Eingabe::default());
        problem = problem.or_else(|| eine(&s));
        if zurueck.is_none() && hinter(&s) < 0.02 {
            zurueck = Some(k + 1);
        }
    }
    c.check(zurueck.is_some_and(|k| k <= 180), || format!("let go: behind the car after {zurueck:?} ticks"));
    c.check(problem.is_none(), || format!("the car's camera: {}", problem.clone().unwrap_or_default()));
    // ---- a save while the arm eases out: loaded, the same camera on
    let Ok(mut s) = nachbau_spiel() else { return };
    s.figur = physics::CharacterState::new(vor_wand);
    s.kamera.yaw = gier_von_iso(&Iso::new(Vec3::ZERO, w.drehung())) + core::f64::consts::PI;
    s.kamera_setzen();
    for _ in 0..20 {
        s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
    }
    let b = speicher::speichern(&s);
    if let Ok(mut n) = nachbau_spiel() {
        let ok = speicher::laden(&mut n, &b).is_ok();
        for _ in 0..40 {
            s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
            n.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
        }
        c.check(ok && n.kamera_abstand.to_bits() == s.kamera_abstand.to_bits() && n.kamera_seite.to_bits() == s.kamera_seite.to_bits() && n.kamera_hoehe.to_bits() == s.kamera_hoehe.to_bits(), || format!("saved while easing out: {} / {} against {} / {}", n.kamera_abstand, n.kamera_seite, s.kamera_abstand, s.kamera_seite));
    }
}


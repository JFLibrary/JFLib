// t_abwurf -- (Munster) game2 --test abwurf: loads dropped out of the transport planes, by the game's own input, on a wide plain and over the training area
//
//   heck        the ramp in the air: only slow and high enough, level and no further, the side doors and the nose stay shut; it shuts by itself
//   einer       every vehicle a plane carries, dropped from 300 m: free of the plane, upright, 6 to 8 m/s, undamaged, near the place foretold; it drives
//   mehrere     three one after another with the key held: they touch neither each other nor the plane, which gets lighter and does not jerk
//   nicht       ramp shut or on its way, too fast, an empty hold, banked: nothing leaves, and it is said why
//   anzeige     what the pilot reads: the ramp, the speed and the height with what is allowed, what is still in the hold, the next one first
//   tief        too low for the canopies: it hits hard and is damaged
//   gleich      the same run twice: the same sums
//   platz       over the training area: on its ground, the place foretold, nothing beyond the edge

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart, Nutzen};
use game2_core::fallschirm::{hoechstens, sinkt, Phase, Wer, SICHER};
use game2_core::fracht::{self, Laderaum};
use game2_core::jet::Jet;
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::welt;
use physics::math::sincos;
use physics::{Iso, Quat, Vec3};

use crate::t_panzer::{lauf, neigung, p, GRAD};
use crate::Ctx;

/// where the plain is, half its side
const XA: f64 = 60_000.0;
const WEIT: f64 = 12_000.0;

pub fn run(c: &mut Ctx) {
    let mut alle = || -> Result<(), String> {
        for art in Art::ALLE.into_iter().filter(|a| a.jet().is_some() && wirft_ab(*a) && crate::arg("--art").is_none_or(|n| n == a.datei())) {
            heck(c, art)?;
            einer(c, art)?;
            zu_hoch(c, art)?;
            mehrere(c, art)?;
            nicht(c, art)?;
            anzeige(c, art)?;
            tief(c, art)?;
            gleich(c, art)?;
            platz(c, art)?;
        }
        Ok(())
    };
    if let Err(e) = alle() {
        c.check(false, || e);
    }
}

fn j(s: &Spiel) -> &Jet {
    p(s).jet().unwrap_or_else(|| unreachable!())
}

fn mit(s: &mut Spiel, f: impl FnOnce(&mut Jet)) {
    if let Some(j) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(g.mein)).and_then(|p| p.flug.as_mut()).and_then(|f| f.jet.as_mut()) {
        f(j);
    }
}

/// the vehicles a plane carries and drops, the lightest first
pub fn ladungen(art: Art) -> Vec<Art> {
    let Some(raum) = art.laderaum() else { return Vec::new() };
    let mut v: Vec<Art> = Art::ALLE.into_iter().filter(|a| game2_core::bauart::Bauart::lesen(*a).is_ok_and(|b| raum.passt(&b) && raum.faellt_frei(&b))).collect();
    v.sort_by(|a, b| a.werte().masse.total_cmp(&b.werte().masse));
    v
}

/// does anything go into it that could leave again in the air (the An-26's hold is lower than every vehicle there is, the forklift too)
pub fn wirft_ab(art: Art) -> bool {
    !ladungen(art).is_empty()
}

/// so many of them behind one another in its hold: where each stands (z), the first at the bulkhead
fn reihe(art: Art, was: &[Art]) -> Result<Vec<(Art, f64)>, String> {
    let raum = art.laderaum().ok_or("kein Laderaum")?;
    let mut z = raum.schott - 0.1;
    let mut aus = Vec::new();
    for a in was {
        let h = game2_core::bauart::Bauart::lesen(*a)?.halb.z;
        aus.push((*a, z - h));
        z -= 2.0 * h + 0.25;
    }
    if z < raum.heck {
        return Err(format!("{}: {was:?} passen nicht hintereinander", art.name()));
    }
    Ok(aus)
}

/// a plane flies north over `o`, the vehicles tied down in it, the player at its controls; who is there already is taken, the others are
/// added -> its number, theirs
pub fn beladen(s: &mut Spiel, art: Art, was: &[Art], o: Vec3, tempo: f64) -> Result<(usize, Vec<usize>), String> {
    let mut wer: Vec<usize> = Vec::new();
    for (i, a) in core::iter::once(&art).chain(was).enumerate() {
        let da = s.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == *a && !p.zerstoert() && !wer.contains(&p.nr) && !g.schirme.haelt(p.koerper)));
        wer.push(match da {
            Some(k) => k,
            None => {
                let q = (Vec3::new(o.x + 60.0 * i as f64, 0.0, o.z), 0.0);
                s.panzer_dazu(*a, q, q);
                s.gefecht.as_ref().map_or(0, |g| g.panzer.len() - 1)
            }
        });
    }
    let (nr, wer) = (wer[0], wer[1..].to_vec());
    let steht = reihe(art, was)?;
    if s.gefecht.as_ref().is_none_or(|g| g.mein != nr) || s.platz().is_none() {
        s.benutzen(&format!("panzer:{nr}"));
    }
    let g = s.gefecht.as_mut().ok_or("kein Gefecht")?;
    for (i, (_, z)) in wer.iter().zip(&steht) {
        g.verzurren(&mut s.sim, *i, nr, *z);
    }
    in_der_luft(s, nr, o, tempo)?;
    Ok((nr, wer))
}

/// plane `nr`, the player at its controls, flies north over `o` from now on
pub fn in_der_luft(s: &mut Spiel, nr: usize, o: Vec3, tempo: f64) -> Result<(), String> {
    let rot = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI);
    let t = &mut s.gefecht.as_mut().ok_or("kein Gefecht")?.panzer[nr];
    s.sim.set_iso(t.koerper, Iso::new(o + rot.rotate(t.bau.mitte), rot));
    s.sim.set_velocity(t.koerper, Vec3::new(0.0, 0.0, -tempo), Vec3::ZERO);
    if let Some(f) = t.flug.as_mut() {
        (f.luft, f.dreht) = (true, 1.0);
        if let Some(j) = f.jet.as_mut() {
            (j.hebel, j.fahrwerk, j.unten, j.boden, j.heck) = (0.5, 0.0, false, false, false);
            j.gas = [0.5; 2];
        }
    }
    kurs(s, 0.0, 0.0);
    s.tick(&Eingabe::default());
    Ok(())
}

/// the mark: so many degrees to the right of north, up
fn kurs(s: &mut Spiel, rechts: f64, hoch: f64) {
    let ((s1, c1), (sh, ch)) = (sincos(rechts * GRAD), sincos(hoch * GRAD));
    mit(s, |j| {
        j.ziel = Vec3::new(s1 * ch, sh, -c1 * ch);
        j.oben = Vec3::Y;
    });
}

pub fn ueber(art: Art, was: &[Art], h: f64, tempo: f64) -> Result<Spiel, String> {
    let mut s = crate::t_spiel::nachbau_spiel()?;
    welt::kiste(&mut s.sim, Vec3::new(XA - WEIT, -1.0, -WEIT), Vec3::new(XA + WEIT, 0.0, WEIT));
    beladen(&mut s, art, was, Vec3::new(XA, h, 6000.0), tempo)?;
    Ok(s)
}

/// how fast one flies to drop something: a little under what is allowed
pub fn reise(art: Art) -> f64 {
    art.jet().map_or(90.0, |w| 1.25 * w.anflug)
}

/// the throttle for that speed
pub fn halten(s: &Spiel, tempo: f64) -> f64 {
    ((tempo - j(s).tempo) * 0.4).clamp(-1.0, 1.0)
}

/// the longest a tail takes (s): the C-5's doors swing up first, then its ramp comes down
const DAUERT: u32 = 14;

/// the key, then until the ramp is level
pub fn auf(s: &mut Spiel) -> bool {
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    for _ in 0..60 * DAUERT {
        if p(s).heck_offen().is_some_and(|a| a >= 0.999) {
            return true;
        }
        let vor = halten(s, reise(p(s).bau.art));
        s.tick(&Eingabe { vor, ..Eingabe::default() });
    }
    false
}

fn heck(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut s = ueber(art, &[Art::Jeep], 300.0, reise(art))?;
    let darf = hoechstens(j(&s));
    c.check((darf * 0.36 - (darf * 0.36 + 0.5) as i64 as f64).abs() < 1e-9 && darf > 1.3 * j(&s).w.anflug && darf < 1.45 * j(&s).w.anflug, || format!("{n}: Rampe bis {:.1} km/h", darf * 3.6));
    let vorher = lage0(&s).pos.y;
    c.check(auf(&mut s), || format!("{n}: die Rampe geht in der Luft nicht auf: {:?}", s.meldung));
    let raum = art.laderaum().ok_or("kein Laderaum")?;
    let bau = p(&s).bau.clone();
    let (ende, oben) = oeffnung(&bau, &raum);
    c.check(ende < raum.im_flug().1 && dach(oben, ende) > raum.boden + 1.5, || format!("{n}: die Öffnung endet bei {ende:.2}, ihr Dach dort {:.2}", dach(oben, ende)));
    c.check(bau.koerper.iter().any(|b| b.hi.z < ende + 0.1), || format!("{n}: hinter der Öffnung ({ende:.2}) steht kein Heck"));
    for (k, g) in bau.gelenke.iter().enumerate().filter(|(_, g)| g.nutzen == Nutzen::Auf) {
        let w = p(&s).gelenke[k];
        let soll = match g.name.as_str() {
            "rampe" | "heckrampe" => raum.im_flug().0 * g.bis,
            n if n.starts_with("heck") => g.bis,
            _ => g.ruhe,
        };
        c.check((w - soll).abs() < 0.01, || format!("{n}: {} steht im Flug auf {w:.1} statt {soll:.1}", g.name));
    }
    lauf(&mut s, 60 * 5, &Eingabe::default());
    c.check((lage0(&s).pos.y - vorher).abs() < 25.0 && !p(&s).offen, || format!("{n}: mit offener Rampe von {vorher:.0} auf {:.0} m", lage0(&s).pos.y));
    // shut again by the key, and by itself: too fast, too low
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    lauf(&mut s, 60 * DAUERT, &Eingabe::default());
    c.check(p(&s).heck_offen() == Some(0.0) || p(&s).heck_offen().is_some_and(|a| a < 0.01), || format!("{n}: die Rampe geht nicht zu: {:?}", p(&s).heck_offen()));
    let mut s = ueber(art, &[Art::Jeep], 300.0, reise(art))?;
    auf(&mut s);
    let schnell = 1.2 * darf;
    s.sim.set_velocity(p(&s).koerper, Vec3::new(0.0, 0.0, -schnell), Vec3::ZERO);
    lauf(&mut s, 30, &Eingabe::default());
    c.check(!j(&s).heck, || format!("{n}: bei {:.0} km/h bleibt die Rampe offen", schnell * 3.6));
    let mut s = ueber(art, &[Art::Jeep], 60.0, reise(art))?;
    auf(&mut s);
    let i = s.sim.iso(p(&s).koerper).ok_or("weg")?;
    s.sim.set_iso(p(&s).koerper, Iso::new(Vec3::new(i.pos.x, i.pos.y - lage0(&s).pos.y + 11.0, i.pos.z), i.rot));
    lauf(&mut s, 12, &Eingabe::default());
    c.check(!j(&s).heck && gesagt(&s, "Zu tief: Die Rampe"), || format!("{n}: in {:.0} m bleibt die Rampe offen: {:?}", lage0(&s).pos.y, s.meldung));
    for (h, tempo, was) in [(300.0, 1.1 * darf, "zu schnell"), (25.0, reise(art), "zu tief")] {
        let mut s = ueber(art, &[Art::Jeep], h, tempo)?;
        s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
        c.check(!j(&s).heck && gesagt(&s, "für die Rampe"), || format!("{n}: {was}, und die Rampe geht auf ({:?})", s.meldung));
    }
    Ok(())
}

/// what was said last
pub fn gesagt(s: &Spiel, was: &str) -> bool {
    s.meldung.as_ref().is_some_and(|m| m.text.contains(was))
}

fn lage0(s: &Spiel) -> Iso {
    p(s).lage(&s.sim)
}

/// what it carries but is too tall or too wide to leave in the air stays in there, and one reads why
fn zu_hoch(c: &mut Ctx, art: Art) -> Result<(), String> {
    let raum = art.laderaum().ok_or("kein Laderaum")?;
    let mut n = 0;
    for w in Art::ALLE {
        let b = game2_core::bauart::Bauart::lesen(w)?;
        if !raum.passt(&b) || raum.faellt_frei(&b) {
            continue;
        }
        n += 1;
        let mut s = ueber(art, &[w], 300.0, reise(art))?;
        c.check(auf(&mut s), || format!("{}: Rampe", art.name()));
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        c.check(s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.is_empty()), || format!("{}: {} fällt, obwohl es zu groß ist", art.name(), w.name()));
        c.check(gesagt(&s, "Zu groß zum Abwerfen: Es streift das Heck. Landen und ausladen."), || format!("{}, {}: {:?}", art.name(), w.name(), s.meldung));
    }
    c.check((n > 0) == matches!(art, Art::A400M | Art::C5 | Art::Il76 | Art::C160 | Art::C130J), || format!("{}: {n} Arten sind zu groß zum Abwerfen", art.name()));
    Ok(())
}

/// the nearest a load's box and the plane's tail came (the plane's own frame): the load's highest point over the open tail
fn einer(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut zeile = Vec::new();
    let alle = ladungen(art);
    c.check(alle.len() >= hintereinander(art), || format!("{n}: nur {} Fahrzeuge passen hinein", alle.len()));
    for (nr, was) in alle.iter().enumerate() {
        if c.quick && nr > 0 && nr + 1 < alle.len() {
            continue;
        }
        let mut s = ueber(art, &[*was], 300.0, reise(art))?;
        if !auf(&mut s) {
            c.check(false, || format!("{n}: Rampe"));
            continue;
        }
        let w = was.name();
        let raum = art.laderaum().ok_or("kein Laderaum")?;
        let vor = halten(&s, reise(art));
        s.tick(&Eingabe { vor, ..Eingabe::default() });
        let Some(v0) = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau) else {
            c.check(false, || format!("{n}: keine Vorhersage"));
            continue;
        };
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        c.check(s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.len() == 1), || format!("{n}, {w}: es löst sich nicht: {:?}", s.meldung));
        let kisten = s.gefecht.as_ref().map_or([(Vec3::ZERO, Vec3::ZERO); 2], |g| kisten(&g.panzer[1].bau));
        let (mut k, mut schief, mut tempo, mut ruck, mut frei) = (0, 0.0f64, -1.0, 0.0f64, f64::MAX);
        let (mut alt, mut vorher, mut kante, mut konus) = (None, None, 0.0f64, f64::MAX);
        while k < 60 * 120 && tempo < 0.0 {
            let vor = halten(&s, reise(art));
            s.tick(&Eingabe { vor, ..Eingabe::default() });
            k += 1;
            let g = s.gefecht.as_ref().ok_or("weg")?;
            let a = &g.schirme.abwuerfe[0];
            let (l, t) = (s.sim.iso(a.ladung.koerper).ok_or("kein Körper")?, g.panzer[0].lage(&s.sim));
            // (the corners of its hull and of its turret against the hold)
            for (m, halb) in kisten {
                for i in 0..8 {
                    let e = Vec3::new(if i & 1 == 0 { halb.x } else { -halb.x }, if i & 2 == 0 { halb.y } else { -halb.y }, if i & 4 == 0 { halb.z } else { -halb.z });
                    let q = t.inverse_transform_point(l.transform_point(m + e));
                    if q.z > raum.heck {
                        frei = frei.min(raum.breite - q.x.abs()).min(raum.decke - q.y).min(q.y - raum.boden + 0.12);
                    }
                }
            }
            // (how fast it goes aft past the plane until its middle is over the ramp's edge; points all over it against what is behind the hold)
            let q = t.inverse_transform_point(l.pos);
            if let Some(z) = vorher.filter(|z| *z > raum.im_flug().1) {
                kante = kante.max((z - q.z) / DT);
            }
            vorher = Some(q.z);
            if q.z > raum.heck - 40.0 {
                konus = konus.min(luft_dahinter(&g.panzer[0].bau, &raum, &t.inv_mul(&l), &kisten));
            }
            let v = s.sim.velocity(a.ladung.koerper).map_or(Vec3::ZERO, |v| v.0);
            if a.phase == Phase::Faellt {
                if let Some(alt) = alt {
                    ruck = ruck.max((v - alt).length() / DT / 9.81);
                }
                alt = Some(v);
            }
            if a.frei > 9.0 {
                schief = schief.max(neigung(&l));
            }
            if a.phase == Phase::Liegt {
                tempo = a.tempo;
            }
        }
        c.check(gesagt(&s, "Die Last ist gelandet."), || format!("{n}, {w}: die Landung wird nicht gemeldet: {:?}", s.meldung));
        lauf(&mut s, 60 * 3, &Eingabe::default());
        let g = s.gefecht.as_ref().ok_or("weg")?;
        let f = &g.panzer[1];
        let l = f.lage(&s.sim);
        let weg = Vec3::new(l.pos.x - v0.ort.x, 0.0, l.pos.z - v0.ort.z).length();
        c.check(tempo > 5.8 && tempo < 8.2 && (tempo - sinkt(f.bau.w.masse)).abs() < 0.8, || format!("{n}, {w}: es setzt mit {tempo:.1} m/s auf"));
        c.check(neigung(&l) < 4.0 && l.pos.y.abs() < 0.25, || format!("{n}, {w}: nach der Landung {:.1} Grad schief, {:.2} m", neigung(&l), l.pos.y));
        c.check(f.schaden.struktur > 0.999 && !f.zerstoert(), || format!("{n}, {w}: beschädigt, {:.2}", f.schaden.struktur));
        c.check(weg < 15.0, || format!("{n}, {w}: {weg:.1} m neben der Vorhersage"));
        c.check(schief < 14.0, || format!("{n}, {w}: es pendelt {schief:.1} Grad"));
        c.check(ruck < 3.6, || format!("{n}, {w}: {ruck:.1} g beim Öffnen"));
        c.check(frei > 0.0, || format!("{n}, {w}: es streift das Flugzeug, {frei:.2} m"));
        c.check(kante > 1.0 && kante <= raum.rollt + 0.2, || format!("{n}, {w}: mit {kante:.2} m/s über die Kante der Rampe"));
        // (`faellt_frei` keeps 15 cm; the way it rolls and tips adds or takes a centimetre)
        c.check(konus > 0.13 && konus < 50.0, || format!("{n}, {w}: {konus:.2} m unter dem Heck hindurch"));
        c.check(g.panzer[0].zuladung == 0.0 && g.panzer[0].schaden.struktur > 0.999, || format!("{n}, {w}: danach noch {:.0} kg im Flugzeug", g.panzer[0].zuladung));
        zeile.push(format!("{w} {tempo:.1} m/s {weg:.0} m {schief:.0} Grad {ruck:.1} g frei {frei:.2}, Kante {kante:.1} m/s, Heck {konus:.2} ({:.0} s)", k as f64 * DT));
        // and it drives (what is only pulled stands where it is, and one can step up to it)
        s.benutzen("panzer:1");
        c.check(p(&s).bau.art == *was, || format!("{n}, {w}: man kann nach der Landung nicht einsteigen"));
        lauf(&mut s, 60, &Eingabe::default());
        let o = lage0(&s).pos;
        lauf(&mut s, 60 * 6, &Eingabe { vor: 1.0, ..Eingabe::default() });
        let fuhr = (lage0(&s).pos - o).length();
        let gezogen = p(&s).bau.gezogen.is_some();
        c.check(if gezogen { fuhr < 0.05 } else { fuhr > 8.0 }, || format!("{n}, {w}: in 6 s fährt es {fuhr:.1} m"));
    }
    c.note(&format!("{n}, aus 300 m: {}", zeile.join("; ")));
    Ok(())
}

/// a vehicle's hull and its turret as boxes in its body's frame: their middle, half their size
pub fn kisten(b: &Bauart) -> [(Vec3, Vec3); 2] {
    [(Vec3::ZERO, b.halb), (Vec3::new(b.turm_x, b.dach, b.turm_z) + b.turm_mitte - b.mitte, b.turm_halb)]
}

/// behind the hold, the tail's door up: where the opening ends (z), its roof as a line down aft: from here (z), this high there (y), so steep
fn oeffnung(plane: &Bauart, raum: &Laderaum) -> (f64, [f64; 3]) {
    if *raum == fracht::C160 {
        // (its door turns on arms about an axis behind the opening and hangs lower the further aft: measured at the model)
        return (-14.40, [-9.88, 4.33, 0.166]);
    }
    if *raum == fracht::C130J {
        return (-11.50, [-7.88, 4.30, 0.168]);
    }
    if *raum == fracht::IL_76MD {
        // (its upper door turns up about an axis at the opening's end: its lower edge)
        return (-19.20, [-8.90, 5.70, 0.137]);
    }
    if *raum == fracht::C5 {
        // (its two doors hang along the opening's sides and swing up beside it; the roof falls a little to its end: its frames' lower edge,
        // measured at the model.  The lamps, 4 cm lower, are 1.25 m aside: only what has half a metre of air goes under those)
        return (-31.42, [-16.0, 6.69, 0.052]);
    }
    // (the door hangs on the opening's end and lies level under the roof)
    let tor = plane.gelenke.iter().filter(|g| g.nutzen == Nutzen::Auf && g.name.starts_with("heck") && g.name != "heckrampe").map(|g| g.ort.z).fold(raum.im_flug().1, f64::min);
    (tor, [raum.heck, raum.decke, 0.0])
}

/// how high that roof is at a place
fn dach(d: [f64; 3], z: f64) -> f64 {
    d[1] - d[2] * (d[0] - z).max(0.0)
}

/// how much air is over a load behind the hold: under the roof of the opening, behind its end under the tail cone and the tailplane
pub fn luft_dahinter(plane: &Bauart, raum: &Laderaum, rel: &Iso, kisten: &[(Vec3, Vec3)]) -> f64 {
    let (ende, oben) = oeffnung(plane, raum);
    let mut weit = f64::MAX;
    for (m, halb) in kisten {
        for i in 0..5 * 5 * 13 {
            let u = Vec3::new((i % 5) as f64 / 2.0 - 1.0, (i / 5 % 5) as f64 / 2.0 - 1.0, (i / 25) as f64 / 6.0 - 1.0);
            let q = rel.transform_point(*m + Vec3::new(u.x * halb.x, u.y * halb.y, u.z * halb.z));
            if q.z > ende && q.z < raum.heck {
                weit = weit.min(dach(oben, q.z) - q.y);
            } else if q.z <= ende {
                for b in plane.koerper.iter().filter(|b| b.hi.z < ende + 0.1) {
                    weit = weit.min(b.strahl(q, Vec3::Y).map_or(f64::MAX, |d| d.ein));
                }
            }
        }
    }
    weit
}

/// how many vehicles go into its hold one behind the other: the C-160 and the C-130J take the two light ones
fn hintereinander(art: Art) -> usize {
    if matches!(art, Art::C160 | Art::C130J) { 2 } else { 3 }
}

/// the light ones that go in one behind the other
fn drei(art: Art) -> Vec<Art> {
    let alle = ladungen(art);
    let mut v = Vec::new();
    for n in (1..=3).rev() {
        v = alle.iter().copied().cycle().take(n).collect();
        if reihe(art, &v).is_ok() {
            break;
        }
        v = alloc::vec![alle[0]; n];
        if reihe(art, &v).is_ok() {
            break;
        }
    }
    v
}

fn mehrere(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let was = drei(art);
    c.check(was.len() == hintereinander(art), || format!("{n}: {was:?} hintereinander"));
    let mut s = ueber(art, &was, 400.0, reise(art))?;
    c.check(auf(&mut s), || format!("{n}: Rampe"));
    let voll = p(&s).zuladung;
    let (mut nah, mut ruck, mut nick, mut zuletzt) = (f64::MAX, 0.0f64, 0.0f64, Vec::new());
    let mut alt = s.sim.velocity(p(&s).koerper).ok_or("weg")?;
    let h0 = lage0(&s).pos.y;
    let mut hoch = h0;
    for k in 0..60 * 75 {
        let vor = halten(&s, reise(art));
        s.tick(&Eingabe { vor, feuer: k == 0, halten: k < 60 * 6, ..Eingabe::default() });
        let g = s.gefecht.as_ref().ok_or("weg")?;
        let v = s.sim.velocity(g.panzer[0].koerper).ok_or("weg")?;
        ruck = ruck.max((v.0 - alt.0).length() / DT / 9.81);
        nick = nick.max((v.1 - alt.1).length() / DT);
        alt = v;
        hoch = hoch.max(lage0(&s).pos.y);
        let a = &g.schirme.abwuerfe;
        if zuletzt.len() < a.len() {
            zuletzt.push((k as f64 * DT, a[a.len() - 1].wer));
        }
        // (those in the air against each other: their middles less their greatest radius)
        for (i, x) in a.iter().enumerate().filter(|(_, x)| x.phase == Phase::Faellt) {
            for y in a.iter().take(i).filter(|y| y.phase != Phase::Rollt) {
                nah = nah.min((x.lage.pos - y.lage.pos).length() - x.ladung.halb.length() - y.ladung.halb.length());
            }
        }
    }
    let g = s.gefecht.as_ref().ok_or("weg")?;
    let wer: Vec<Wer> = zuletzt.iter().map(|z| z.1).collect();
    c.check(wer == (1..=was.len()).rev().map(Wer::Fahrzeug).collect::<Vec<_>>(), || format!("{n}: hinaus in der Folge {wer:?}"));
    let abstand: Vec<f64> = zuletzt.windows(2).map(|w| w[1].0 - w[0].0).collect();
    c.check(abstand.iter().all(|a| (0.9..1.6).contains(a)), || format!("{n}: Abstände {abstand:?}"));
    c.check(nah > 1.0, || format!("{n}: die Lasten kommen sich auf {nah:.1} m nahe"));
    c.check(g.panzer.iter().all(|p| p.schaden.struktur > 0.999 && neigung(&p.lage(&s.sim)) < 12.0), || format!("{n}: Schäden {:?}", g.panzer.iter().map(|p| p.schaden.struktur).collect::<Vec<_>>()));
    c.check(g.panzer[0].zuladung == 0.0 && voll > 0.0, || format!("{n}: es trägt noch {:.0} kg", g.panzer[0].zuladung));
    c.check(ruck < 0.6 && nick < 0.35, || format!("{n}: das Flugzeug ruckt: {ruck:.2} g, {nick:.2} rad/s²"));
    c.note(&format!("{n}: {was:?} im Abstand {abstand:.1?} s, nächster Abstand {nah:.0} m, das Flugzeug {ruck:.2} g, {nick:.2} rad/s², steigt {:.1} m", hoch - h0));
    Ok(())
}

fn nicht(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let weg = |s: &Spiel| s.gefecht.as_ref().map_or(0, |g| g.schirme.abwuerfe.len());
    let darf = |s: &Spiel| hoechstens(j(s));
    // shut; on its way
    let mut s = ueber(art, &[Art::Jeep], 300.0, reise(art))?;
    s.tick(&Eingabe { feuer: true, halten: true, ..Eingabe::default() });
    c.check(weg(&s) == 0 && gesagt(&s, "Taste V"), || format!("{n}: durch die geschlossene Rampe: {:?}", s.meldung));
    s.tick(&Eingabe { kuppeln: true, ..Eingabe::default() });
    lauf(&mut s, 30, &Eingabe::default());
    s.tick(&Eingabe { feuer: true, halten: true, ..Eingabe::default() });
    c.check(weg(&s) == 0 && gesagt(&s, "noch nicht unten"), || format!("{n}: durch die halb offene Rampe: {:?}", s.meldung));
    // too fast with the ramp still open
    let mut s = ueber(art, &[Art::Jeep], 300.0, reise(art))?;
    auf(&mut s);
    let t = 1.06 * darf(&s);
    s.sim.set_velocity(p(&s).koerper, Vec3::new(0.0, 0.0, -t), Vec3::ZERO);
    s.tick(&Eingabe::default());
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(weg(&s) == 0 && gesagt(&s, "Zu schnell zum Abwerfen"), || format!("{n}: bei {:.0} km/h: {:?}", t * 3.6, s.meldung));
    // banked
    let mut s = ueber(art, &[Art::Jeep], 300.0, reise(art))?;
    auf(&mut s);
    let i = s.sim.iso(p(&s).koerper).ok_or("weg")?;
    s.sim.set_iso(p(&s).koerper, Iso::new(i.pos, i.rot.mul(Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), 40.0 * GRAD))));
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(weg(&s) == 0 && gesagt(&s, "gerade"), || format!("{n}: in Schräglage: {:?}", s.meldung));
    // empty
    let mut s = ueber(art, &[], 300.0, reise(art))?;
    auf(&mut s);
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(weg(&s) == 0 && gesagt(&s, "leer"), || format!("{n}: aus dem leeren Laderaum: {:?}", s.meldung));
    Ok(())
}

/// the rows beside the picture (abwurf_hud.rs): shut, open, one gone, on the ground
fn anzeige(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let was = drei(art);
    let mut s = ueber(art, &was, 300.0, reise(art))?;
    let zeilen = |s: &Spiel| crate::abwurf_hud::zeilen(s, p(s));
    // (the last of them stands at the ramp)
    let soll = |v: &[Art]| -> Vec<(String, String)> {
        let t = crate::texte::t;
        v.iter().rev().enumerate().map(|(i, a)| (if i == 0 { crate::texte::fuell(&t("Als Nächstes: {}"), &[t(a.name())]) } else { t(a.name()) }, format!("{:.0} kg", a.werte().masse))).collect()
    };
    let ladung = |z: &[(String, String, f64, bool)]| -> Vec<(String, String)> { z.iter().skip(3).map(|z| (z.0.clone(), z.1.clone())).collect() };
    let z = zeilen(&s);
    let bis = format!("{:.0}", hoechstens(j(&s)) * 3.6);
    c.check(z.len() == 3 + was.len() && z[0].1 == crate::texte::t("zu") && z[0].2 == 0.0 && !z[0].3, || format!("{n}: die geschlossene Rampe: {z:?}"));
    c.check(z.len() > 3 && z[1].1.contains(&bis) && z[2].1.contains("300") && z[2].1.contains("40"), || format!("{n}: Tempo und Höhe: {z:?}"));
    c.check(ladung(&z) == soll(&was), || format!("{n}: der Laderaum: {z:?}"));
    auf(&mut s);
    let z = zeilen(&s);
    c.check(z.len() > 3 && z[0].1 == crate::texte::t("waagerecht") && z[0].3 && z[2].1.contains(&format!("{SICHER:.0}")), || format!("{n}: die offene Rampe: {z:?}"));
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    s.tick(&Eingabe::default());
    let z = zeilen(&s);
    c.check(ladung(&z) == soll(&was[..was.len() - 1]), || format!("{n}: nach dem ersten Abwurf: {z:?}"));
    let steht = crate::t_munster::spiel(&crate::app::munster_gelaende())?;
    c.check(steht.gefecht.iter().flat_map(|g| g.panzer.iter()).all(|p| crate::abwurf_hud::zeilen(&steht, p).is_empty()), || format!("{n}: am Boden steht etwas vom Abwurf da"));
    Ok(())
}

fn tief(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let mut zeile = Vec::new();
    let was = ladungen(art);
    for (h, heil) in [(45.0, false), (SICHER, true)] {
        for a in [was[0], was[was.len() - 1]] {
            let mut s = ueber(art, &[a], h, reise(art))?;
            c.check(auf(&mut s), || format!("{n}: Rampe in {h:.0} m"));
            let sicher = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau).is_some_and(|v| v.sicher());
            c.check(sicher == heil, || format!("{n}: aus {h:.0} m gilt als sicher: {sicher}"));
            s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
            let mut hart = false;
            for _ in 0..60 * 60 {
                s.tick(&Eingabe::default());
                hart |= gesagt(&s, "hart aufgeschlagen");
            }
            c.check(hart != heil, || format!("{n}: aus {h:.0} m hart gemeldet: {hart}"));
            let g = s.gefecht.as_ref().ok_or("weg")?;
            let f = &g.panzer[1];
            c.check((f.schaden.struktur > 0.999) == heil, || format!("{n}: {} aus {h:.0} m: heil {:.2}", a.name(), f.schaden.struktur));
            zeile.push(format!("{} aus {h:.0} m: {:.2}", a.name(), f.schaden.struktur));
        }
    }
    // the lowest height from which it is safe (in steps of ten metres): the pilot is told to stay over it
    let mut ab = 0.0;
    for h in (5..16).map(|k| 10.0 * k as f64) {
        let mut s = ueber(art, &[was[0]], h, reise(art))?;
        auf(&mut s);
        if s.gefecht.as_ref().and_then(|g| g.schirme.vorschau).is_some_and(|v| v.sicher()) {
            ab = h;
            break;
        }
    }
    c.check(ab > 50.0 && ab <= SICHER && ab > SICHER - 50.0, || format!("{n}: sicher ab {ab:.0} m, gesagt wird {SICHER:.0} m"));
    c.note(&format!("{n}: {}; sicher ab {ab:.0} m", zeile.join("; ")));
    Ok(())
}

fn gleich(c: &mut Ctx, art: Art) -> Result<(), String> {
    let mut summen = [0u64; 2];
    for x in summen.iter_mut() {
        let mut s = ueber(art, &drei(art), 250.0, reise(art))?;
        auf(&mut s);
        for k in 0..60 * 30 {
            s.tick(&Eingabe { feuer: k == 0, halten: k < 240, ..Eingabe::default() });
            for p in s.gefecht.iter().flat_map(|g| g.panzer.iter()) {
                let l = p.lage(&s.sim);
                for v in [l.pos.x, l.pos.y, l.pos.z, l.rot.x, l.rot.y, l.rot.z, l.rot.w] {
                    *x = (*x ^ v.to_bits()).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(17);
                }
            }
        }
    }
    c.check(summen[0] == summen[1] && summen[0] != 0, || format!("{}: zweimal derselbe Abwurf: {summen:x?}", art.name()));
    c.note(&format!("{}: Summe {:016x}", art.name(), summen[0]));
    Ok(())
}

/// over the training area: heath, the road, a wood; then towards its edge
fn platz(c: &mut Ctx, art: Art) -> Result<(), String> {
    let n = art.name();
    let g = crate::app::munster_gelaende();
    let was = ladungen(art);
    let mut zeile = Vec::new();
    for (i, [x, z]) in [[-300.0, 890.0], [350.0, 690.0], [-700.0, 290.0], [500.0, -10.0], [-150.0, -210.0]].into_iter().enumerate() {
        let mut s = crate::t_munster::spiel(&g)?;
        let boden = g.hoehe(x, z);
        // (the C-5's and the Il-76's tails take longer, and it is a long way aft through their holds: they begin further south)
        let vorher = match art { Art::C5 => 1300.0, Art::Il76 => 600.0, _ => 0.0 };
        let (_, wer) = beladen(&mut s, art, &[was[i % was.len()]], Vec3::new(x, boden + 260.0, z + vorher), reise(art))?;
        c.check(auf(&mut s), || format!("{n}: Rampe über dem Übungsplatz: {:?}", s.meldung));
        let v0 = s.gefecht.as_ref().and_then(|g| g.schirme.vorschau).ok_or("keine Vorhersage")?;
        s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
        for _ in 0..60 * 60 {
            let vor = halten(&s, reise(art));
            s.tick(&Eingabe { vor, ..Eingabe::default() });
        }
        let f = &s.gefecht.as_ref().ok_or("weg")?.panzer[wer[0]];
        let l = f.lage(&s.sim);
        let weg = Vec3::new(l.pos.x - v0.ort.x, 0.0, l.pos.z - v0.ort.z).length();
        let ueber = l.pos.y - g.hoehe(l.pos.x, l.pos.z);
        c.check(weg < 15.0, || format!("{n}: über [{x}, {z}] landet es {weg:.1} m neben der Vorhersage"));
        c.check(v0.drin && l.pos.y > g.hoehe(l.pos.x, l.pos.z) - 0.5, || format!("{n}: über [{x}, {z}] liegt es {ueber:.1} m über dem Boden"));
        zeile.push(format!("{} [{:.0}, {:.0}] {weg:.1} m, {:.0} Grad, {ueber:.1} m, heil {:.2}", was[i % was.len()].name(), l.pos.x, l.pos.z, neigung(&l), f.schaden.struktur));
    }
    c.note(&format!("{n}, über dem Übungsplatz: {}", zeile.join("; ")));
    // it flies on over the edge: nothing leaves
    let mut s = crate::t_munster::spiel(&g)?;
    beladen(&mut s, art, &[was[0]], Vec3::new(0.0, g.hoehe(0.0, -900.0) + 260.0, -700.0), reise(art))?;
    auf(&mut s);
    while lage0(&s).pos.z > -1150.0 {
        s.tick(&Eingabe::default());
    }
    s.tick(&Eingabe { feuer: true, ..Eingabe::default() });
    c.check(s.gefecht.as_ref().is_some_and(|g| g.schirme.abwuerfe.is_empty()) && gesagt(&s, "außerhalb"), || format!("{n}: am Rand: {:?}", s.meldung));
    Ok(())
}

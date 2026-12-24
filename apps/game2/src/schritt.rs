// schritt -- game2 --schritt [--nur fuss,leopard,gefecht] [--landstrich [SEED]]: what a tick of the training area costs, part by part, in about a
// minute (docs/LEISTUNG_PLAN.md, J2); game2 --schritt --summe [--nur gefecht,zuschauer,platz] [--sekunden S]: the same fight's checksum second by
// second, to hold one state of the program against another: as long as the lines agree, every tick made the same.
//
// The clocks are game2_core's (uhren.rs).  Half of the ticks run with them and half without: the times per tick come from those without, the parts
// from the others.  Beside them stands how long a fixed piece of arithmetic took all the while: on a computer that has other work it takes longer, and
// so does everything else here.  How often something was done does not depend on that.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use base::rng::Pcg32;
use game2_core::ablauf::Summe;
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::uhren::{self, Uhr};

use crate::{out, Ctx};

/// the measured places: their name, what happens there, seconds before the measurement
const LAGEN: [(&str, &str, usize); 3] = [("fuss", "zu Fuß, alles steht", 8), ("leopard", "im Leopard, er fährt", 8), ("gefecht", "Gefecht, 40 s nach seinem Beginn, im Leopard", 40)];
/// ticks measured at each
const TAKTE: usize = 600;
/// the clocks run in so many ticks one after the other, then not in as many (no multiple of what the game does every so many ticks)
const WECHSEL: usize = 7;

fn ns() -> u64 {
    plat::time_us() * 1000
}

/// a fixed piece of arithmetic (us): how fast this computer is just now
fn vergleich() -> f64 {
    let t = plat::time_us();
    let mut x = 1.000_000_1f64;
    for k in 0..60_000u32 {
        x = x * 1.000_000_3 + f64::from(k & 7) * 1e-9;
    }
    core::hint::black_box(x);
    (plat::time_us() - t) as f64
}

fn rang(sortiert: &[f64], anteil: f64) -> f64 {
    sortiert.get(((sortiert.len() as f64 - 1.0) * anteil + 0.5) as usize).copied().unwrap_or(0.0)
}

fn will(name: &str) -> bool {
    crate::arg("--nur").is_none_or(|n| n.split(',').any(|x| x == name))
}

pub fn run() -> i32 {
    let g = crate::app::munster_gelaende();
    let lauf = || if crate::flag("--summe") { summen(&g) } else { zeiten(&g) };
    match lauf() {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --schritt: {e}\n"));
            1
        }
    }
}

// ---------------------------------------------------------------- the times

fn zeiten(g: &Arc<Gelaende>) -> Result<(), String> {
    for (name, was, vorher) in LAGEN.into_iter().filter(|l| will(l.0)) {
        let mut s = crate::t_munster::spiel(g)?;
        let (faehrt, gefecht) = (name != "fuss", name == "gefecht");
        if faehrt {
            s.benutzen("panzer:0");
        }
        for k in 0..60 * vorher {
            s.tick(&Eingabe { gefecht: gefecht && k == 30, ..Eingabe::default() });
        }
        let e = Eingabe { vor: if faehrt { 1.0 } else { 0.0 }, ..Eingabe::default() };
        uhren::null();
        let (mut ohne, mut rechner) = (Vec::with_capacity(TAKTE), Vec::new());
        for k in 0..TAKTE {
            let mit = (k / WECHSEL) % 2 == 1;
            uhren::stellen(mit.then_some(ns as fn() -> u64));
            let t = plat::time_us();
            s.tick(&e);
            if !mit {
                ohne.push((plat::time_us() - t) as f64 * 1e-3);
            }
            uhren::stellen(None);
            if k % 20 == 0 {
                rechner.push(vergleich());
            }
        }
        ohne.sort_unstable_by(f64::total_cmp);
        rechner.sort_unstable_by(f64::total_cmp);
        let mut summe = Summe::default();
        if let Some(g) = &s.gefecht {
            g.summe(&s.sim, &mut summe, true);
        }
        let st = s.sim.stats();
        let (ganz, takte) = uhren::lesen(Uhr::Schritt);
        out(&format!("\n{was}: {:.2} ms je Schritt (Median), 95 % unter {:.2}, 99 % unter {:.2}, höchstens {:.2}\n", rang(&ohne, 0.5), rang(&ohne, 0.95), rang(&ohne, 0.99), rang(&ohne, 1.0)));
        out(&format!("  {} Fahrzeuge, {} Körper, davon {} wach, {} Berührungen; Vergleichsarbeit {:.0} us (schnellste {:.0}); Stand {:016x}\n", s.gefecht.as_ref().map_or(0, |g| g.panzer.len()), st.bodies, st.awake, st.manifolds, rang(&rechner, 0.5), rang(&rechner, 0.0), summe.h));
        let n = takte.max(1) as f64;
        out(&format!("  {:>8} {:>6} {:>9}\n", "ms", "%", "Aufrufe"));
        for &u in Uhr::ALLE {
            let ((tief, text), (zeit, zahl)) = (u.text(), uhren::lesen(u));
            if zahl == 0 {
                continue;
            }
            if zeit > 0 {
                out(&format!("  {:>8.3} {:>6.1} {:>9.1}  {}{text}\n", zeit as f64 * 1e-6 / n, 100.0 * zeit as f64 / ganz.max(1) as f64, zahl as f64 / n, "  ".repeat(tief)));
            } else {
                out(&format!("  {:>8} {:>6} {:>9.1}  {text}\n", "", "", zahl as f64 / n));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the checksums

/// what the player does in this tick of a run
fn haende(name: &str, k: u32) -> Eingabe {
    let e = Eingabe::default();
    match name {
        // (he drives, turns, fires, changes his seat and lays his gun)
        "gefecht" => {
            let t = k % 1200;
            let platz = match t { 1 => Some(2), 420 => Some(1), 900 => Some(0), _ => None };
            Eingabe { gefecht: k == 90, vor: if t < 400 { 1.0 } else if t > 900 { 0.6 } else { 0.0 }, seite: [0.0, 0.5, 0.0, -0.4][(k / 90 % 4) as usize], feuer: t > 420 && t.is_multiple_of(45), halten: t > 700 && t < 760, mg: t > 760 && t < 860, platz, ..e }
        }
        // (he stands and looks on)
        "zuschauer" => Eingabe { gefecht: k == 60, ..e },
        // (no fight: from one vehicle to the next, in each of them whatever the keys do: it runs into others, fires at them, opens, digs, tows)
        _ => {
            let (stelle, t) = (k / 150, k % 150);
            let mut w = Pcg32::derive(0x7363_6872, u64::from(k / 15));
            let mut halb = || if w.f64() < 0.5 { 1.0 } else { -1.0 };
            let (vor, seite) = (halb(), halb());
            let mut z = Pcg32::derive(0x7461_7374, u64::from(k));
            let mut mal = |p: f64| z.f64() < p;
            Eingabe { wechsel: i8::from(t == 1), vor, seite, bremse: mal(0.02), feuer: mal(0.04), halten: t > 100 && t < 120, mg: t > 120, platz: if mal(0.02) { Some((stelle % 4) as u8) } else { None }, auf: mal(0.012), arbeit: mal(0.012), kuppeln: mal(0.012), nebel: mal(0.006), hinlegen: mal(0.004), waffe: if mal(0.01) { Some((k % 3) as u8) } else { None }, sinken: stelle % 2 == 0 && mal(0.3), ..e }
        }
    }
}

/// a run's checksum: every tick what it can go apart in, every second everything; `melde`: the second, the sum up to there
pub fn verlauf(g: &Arc<Gelaende>, name: &str, sekunden: u32, mut melde: impl FnMut(u32, &Summe, &Spiel)) -> Result<Summe, String> {
    let mut s = crate::t_munster::spiel(g)?;
    if name != "zuschauer" {
        s.benutzen("panzer:0");
    }
    let mut summe = Summe::default();
    for k in 0..60 * sekunden {
        s.tick(&haende(name, k));
        let voll = k % 60 == 59;
        if let Some(g) = &s.gefecht {
            g.summe(&s.sim, &mut summe, voll);
        }
        summe.spiel(&s);
        if voll {
            melde(k / 60 + 1, &summe, &s);
        }
    }
    Ok(summe)
}

fn summen(g: &Arc<Gelaende>) -> Result<(), String> {
    let sekunden = crate::arg("--sekunden").and_then(|v| v.parse::<u32>().ok());
    for (name, lang) in [("gefecht", 90), ("zuschauer", 60), ("platz", 325)].into_iter().filter(|l| will(l.0)) {
        let summe = verlauf(g, name, sekunden.unwrap_or(lang), |t, x, s| {
            let (mut tot, mut schuesse) = (0, 0);
            for p in s.gefecht.iter().flat_map(|g| &g.panzer) {
                tot += u32::from(p.zerstoert());
                schuesse += p.schuss.map_or(0, |s| s.nr);
            }
            out(&format!("{name} {t:>4} s {:016x}  {tot} zerstört, {schuesse} Schüsse, {} wach\n", x.h, s.sim.stats().awake));
        })?;
        out(&format!("game2 schritt {name}={:016x} values={}\n", summe.h, summe.n));
    }
    Ok(())
}

// ---------------------------------------------------------------- the check (in the group munster)

/// the clocks change nothing and lose nothing
pub fn pruefen(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let sekunden = if c.quick { 3 } else { 6 };
    let ohne = verlauf(g, "gefecht", sekunden, |_, _, _| {})?;
    uhren::null();
    uhren::stellen(Some(ns));
    let mit = verlauf(g, "gefecht", sekunden, |_, _, _| {});
    uhren::stellen(None);
    let mit = mit?;
    c.check(mit == ohne, || format!("schritt: mit den Uhren {:016x}, ohne sie {:016x}", mit.h, ohne.h));
    let (ganz, takte) = uhren::lesen(Uhr::Schritt);
    c.check(takte == u64::from(60 * sekunden), || format!("schritt: {takte} Schritte gemessen"));
    // (what lies side by side in a tick is all of it but a few hundredths; what lies in a part is no more than that part)
    let teile: u64 = Uhr::ALLE.iter().filter(|u| u.text().0 == 1).map(|u| uhren::lesen(*u).0).sum();
    c.check(teile <= ganz + ganz / 50 && teile * 10 > ganz * 9, || format!("schritt: die Teile {} von {} us", teile / 1000, ganz / 1000));
    let drin: u64 = Uhr::ALLE.iter().skip_while(|u| **u != Uhr::Vorher).skip(1).take_while(|u| u.text().0 > 1).filter(|u| u.text().0 == 2).map(|u| uhren::lesen(*u).0).sum();
    let vorher = uhren::lesen(Uhr::Vorher).0;
    c.check(drin <= vorher + vorher / 20 && drin * 10 > vorher * 8, || format!("schritt: im Gefecht {} von {} us", drin / 1000, vorher / 1000));
    // (stopped they count nothing)
    uhren::null();
    verlauf(g, "gefecht", 1, |_, _, _| {})?;
    c.check(Uhr::ALLE.iter().all(|u| uhren::lesen(*u) == (0, 0)), || String::from("schritt: angehalten zählen die Uhren weiter"));
    Ok(())
}

// selftest_pflanzen -- (GAME2 wave 4b) the group pflanzen of modeltool's checks: game 2's plants (apps/game2/content/pflanzen,
// built in by pflanzen.rs).  Every model file builds, is closed and outward within its budget, and the fit check finds
// nothing in it (its rules are in baum.jfs and busch.jfs); the logic of a plant: its trunk stands on the ground (its lowest
// point at y = 0, nothing below), its branches start at the trunk and reach into the crown, the tree is as tall as
// pflanzen.jfs's masse() says; the same seed gives the same bits, another seed another tree; pflanze.jfs builds every kind.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::selftest::Ctx;

fn bauen(file: &str, src: &str, params: &[(String, String)]) -> crate::run::Run {
    let mut loader = crate::pflanzen::loader;
    crate::run::run_script(file, src, params, &mut loader)
}

fn erster(r: &crate::run::Run) -> String {
    r.problems.first().map_or(String::new(), |p| format!("{}:{}: {}", p.file, p.line, p.message))
}

/// the box around the parts whose names end in `suffix` (None: there are none)
fn box_of(r: &crate::run::Run, suffix: &str) -> Option<geom::Aabb> {
    let mut b: Option<geom::Aabb> = None;
    for p in r.model.parts.iter().filter(|p| p.name.ends_with(suffix)) {
        if let Some(x) = p.mesh.bounds() {
            b = Some(match b {
                Some(a) => a.union(x),
                None => x,
            });
        }
    }
    b
}

/// the checks of one built plant: the model's own (closed, outward, budget), the fit check, the logic
fn pruefen(c: &mut Ctx, was: &str, r: &crate::run::Run, hoehe: Option<f64>) {
    let a = crate::run::analyse(&r.model);
    c.check(a.ok() && a.within_budget == Some(true), || format!("{was}: {:?}, {} triangles, budget {:?}", crate::run::findings(&r.model, &a), a.whole.triangles, r.model.budget));
    let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
    c.check(o.findings.is_empty(), || format!("{was}: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    // nothing below the ground
    let all = box_of(r, "");
    c.check(all.is_some_and(|b| b.min.y > -1e-6), || format!("{was}: below the ground: {:?}", all.map(|b| b.min.y)));
    // the trunk on the ground, the branches from the trunk into the crown
    if let Some(st) = box_of(r, " stamm") {
        c.check(st.min.y.abs() < 1e-6, || format!("{was}: the trunk's lowest point at y = {}", st.min.y));
        if let (Some(a), Some(l)) = (box_of(r, " aeste"), box_of(r, " laub")) {
            c.check(a.min.y < st.max.y && a.max.y > l.min.y + 0.2,
                    || format!("{was}: branches from {:.2} to {:.2}, the trunk up to {:.2}, the crown from {:.2}", a.min.y, a.max.y, st.max.y, l.min.y));
        }
    }
    // (masse(): the mean over the seeds; a seed's height varies by 10 %, its clumps by 15 %)
    if let (Some(h), Some(b)) = (hoehe, all) {
        let got = b.max.y - b.min.y;
        c.check(got > 0.85 * h && got < 1.15 * h, || format!("{was}: {got:.2} m tall, masse() says {h:.2} m"));
    }
}

/// (follow-up of wave 4b) seeds that failed the fit check before the leaf cards stood on their clump's real surface
/// (wave 4c found them in the town): leaf cards floating off dented clumps, cards of low clumps in the trunk
const ALTE_FEHLER: &[(&str, u64)] =
    &[("platane", 3), ("apfel", 6), ("apfel", 13), ("apfel", 15), ("linde", 3829108726), ("kastanie", 2436572950), ("platane", 2917241871)];

/// the seeds of a sweep: 1 ..= small, then `large` ones spread over the whole range of u32 (a fixed stream: the same
/// seeds on every run and target)
pub fn samen_liste(small: u64, large: u64) -> Vec<u64> {
    let mut v: Vec<u64> = (1..=small).collect();
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    for _ in 0..large {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        v.push(x >> 32);
    }
    v
}

/// every kind of pflanze.jfs over the seeds: each plant fits and stands as pruefen() checks; the trees' heights against
/// masse()
fn sweep(c: &mut Ctx, small: u64, large: u64) {
    let (pn, ps) = crate::pflanzen::PFLANZE;
    let arten = ["linde", "kastanie", "platane", "apfel", "birne", "busch"];
    for art in arten {
        let h = hoehe_von(art);
        let mut seeds = samen_liste(small, large);
        seeds.extend(ALTE_FEHLER.iter().filter(|x| x.0 == art).map(|x| x.1));
        let (checks, failed) = (c.checks, c.failed);
        for s in seeds {
            let p = [(String::from("art"), String::from(art)), (String::from("samen"), format!("{s}"))];
            let r = bauen(pn, ps, &p);
            let was = format!("pflanze.jfs art={art} samen={s}");
            if !c.check(r.ok(), || format!("{was}: {}", erster(&r))) {
                continue;
            }
            pruefen(c, &was, &r, h);
        }
        crate::out(&format!("  pflanzen {art}: {small} kleine und {large} große Samen: {} Prüfungen, {} fehlgeschlagen\n", c.checks - checks, c.failed - failed));
    }
}

/// (follow-up of wave 4b) the group pflanzen_samen: the sweep of many seeds (64 small and 16 large per kind; minutes, not
/// in the suite's scripts: modeltool --test pflanzen_samen)
pub fn pflanzen_samen(c: &mut Ctx) {
    if c.quick {
        sweep(c, 8, 2);
    } else {
        sweep(c, 64, 16);
    }
}

/// pflanzen.jfs's masse(art).hoehe (None: the script failed)
fn hoehe_von(art: &str) -> Option<f64> {
    let src = format!("let pf = import(\"pflanzen.jfs\")\nprint(pf.masse(\"{art}\").hoehe)\n");
    // (the script adds nothing to its model, which is a problem of its own: the printed line counts)
    let r = bauen("apps/game2/content/pflanzen/masse_test.jfs", &src, &[]);
    r.output.lines().next().and_then(|l| l.trim().parse::<f64>().ok())
}

pub fn pflanzen(c: &mut Ctx) {
    // the model files and their kinds' heights (pflanzen.jfs: masse)
    let hoehen: Vec<Option<f64>> = ["linde", "kastanie", "platane", "apfel", "birne"].iter().map(|a| hoehe_von(a)).chain([None]).collect();
    c.check(hoehen.iter().take(5).all(|h| h.is_some_and(|x| x > 1.0)), || format!("masse(): {hoehen:?}"));
    let linde = hoehen[0];
    let n = if c.quick { 1 } else { crate::pflanzen::MODELLE.len() };
    for (k, &(name, src)) in crate::pflanzen::MODELLE.iter().enumerate().take(n) {
        let r = bauen(name, src, &[]);
        if !c.check(r.ok(), || format!("{name} does not run: {}", erster(&r))) {
            continue;
        }
        pruefen(c, name, &r, hoehen[k]);
    }
    if c.quick {
        let (name, src) = crate::pflanzen::MODELLE[5];
        let r = bauen(name, src, &[]);
        if c.check(r.ok(), || format!("{name} does not run: {}", erster(&r))) {
            pruefen(c, name, &r, None);
        }
    }
    // the same seed: the same bits; another seed: another tree (and it fits too)
    let (ln, ls) = crate::pflanzen::MODELLE[0];
    let samen = |s: &str| [(String::from("samen"), String::from(s))];
    let (a, b, d) = (bauen(ln, ls, &samen("2")), bauen(ln, ls, &samen("2")), bauen(ln, ls, &samen("3")));
    let bits = |r: &crate::run::Run| -> Vec<u64> {
        r.model.parts.iter().flat_map(|p| p.mesh.positions.iter().flat_map(|q| [q.x.to_bits(), q.y.to_bits(), q.z.to_bits()])).collect()
    };
    c.check(a.ok() && b.ok() && d.ok(), || format!("linde.jfs samen 2, 3: {} {}", erster(&a), erster(&d)));
    c.check(bits(&a) == bits(&b), || String::from("linde.jfs samen 2 built twice: other bits"));
    c.check(bits(&a) != bits(&d), || String::from("linde.jfs samen 2 and 3: the same tree"));
    if !c.quick && d.ok() {
        pruefen(c, "linde.jfs samen 3", &d, linde);
    }
    // many seeds of every kind (the share of the suite: 8 small and 2 large per kind and the seeds that once failed;
    // pflanzen_samen takes 64 small and 16 large per kind)
    if c.quick {
        sweep(c, 1, 0);
    } else {
        sweep(c, 8, 2);
    }
    // one plant by kind and seed
    let (pn, ps) = crate::pflanzen::PFLANZE;
    let arten: &[(&str, &str, Option<f64>)] = if c.quick {
        &[("gras", "4", None), ("hecke", "2", None)]
    } else {
        &[("gras", "4", None), ("hecke", "2", None), ("busch", "5", None), ("apfel", "3", hoehen[3]), ("kastanie", "2", hoehen[1])]
    };
    for &(art, s, h) in arten {
        let p = [(String::from("art"), String::from(art)), (String::from("samen"), String::from(s))];
        let r = bauen(pn, ps, &p);
        let was = format!("pflanze.jfs art={art} samen={s}");
        if !c.check(r.ok(), || format!("{was}: {}", erster(&r))) {
            continue;
        }
        c.check(!r.model.parts.is_empty(), || format!("{was}: no parts"));
        pruefen(c, &was, &r, h);
    }
}

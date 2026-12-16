// selftest_schrift -- (GAME2 lettering) the group schrift of modeltool's checks: lib/geom's Fill (regions with holes in
// triangles, the inset, the extruded solid) against exact areas and volumes; lib/text's flattened outlines against a fine
// flattening; geom.text through the script: every character the sign kinds set, in both fonts, as closed, outward solids
// whose holes stay open (the Euler characteristic of each glyph: 2 - 2 x its holes), the bevel kept, the measures of
// geom.text_size equal to the solid's, kerning; the sign kinds of apps/game2/content/stadt/schild.jfs: the sample of
// every kind (schilder.jfs) builds and fits with strict tolerances, its broken variant (fehler=1) is found for every kind,
// a text that does not fit stops the build with a message.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::fill::Fill;
use geom::region::FillRule;

use crate::selftest::Ctx;

fn bauen(src: &str, params: &[(String, String)]) -> crate::run::Run {
    let mut loader = crate::stadt::loader;
    crate::run::run_script("apps/game2/content/stadt/pruefung_schrift.jfs", src, params, &mut loader)
}

fn erster(r: &crate::run::Run) -> String {
    r.problems.first().map_or(String::new(), |p| format!("{}:{}: {}", p.file, p.line, p.message))
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// the area of a fill's triangles
fn area(f: &Fill, pts: &[[f64; 2]]) -> f64 {
    f.triangles.iter().fold(0.0, |s, t| {
        let (a, b, c) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
        s + 0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
    })
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    geom::math::abs(a - b) <= tol
}

pub fn schrift(c: &mut Ctx) {
    fill_tests(c);
    outline_tests(c);
    text_tests(c);
    kinds(c);
}

/// Fill: holes, overlaps, the inset, the solid
fn fill_tests(c: &mut Ctx) {
    // a square with a square hole (either direction), two holes, two overlapping squares (non-zero and even-odd)
    let cases: Vec<(&str, Vec<Vec<[f64; 2]>>, FillRule, f64, i64)> = vec![
        ("ring", vec![rect(0.0, 0.0, 1.0, 1.0), rect(0.25, 0.25, 0.75, 0.75).into_iter().rev().collect()], FillRule::NonZero, 0.75, 0),
        ("ring even-odd", vec![rect(0.0, 0.0, 1.0, 1.0), rect(0.25, 0.25, 0.75, 0.75)], FillRule::EvenOdd, 0.75, 0),
        ("two holes", vec![rect(0.0, 0.0, 2.0, 1.0), rect(0.2, 0.2, 0.8, 0.8), rect(1.2, 0.3, 1.7, 0.7)], FillRule::EvenOdd, 2.0 - 0.36 - 0.2, -2),
        ("overlap", vec![rect(0.0, 0.0, 1.0, 1.0), rect(0.5, 0.5, 1.5, 1.5)], FillRule::NonZero, 1.75, 2),
        ("hole touching nothing in a ring in a ring", vec![rect(0.0, 0.0, 3.0, 3.0), rect(0.5, 0.5, 2.5, 2.5), rect(1.0, 1.0, 2.0, 2.0)], FillRule::EvenOdd, 9.0 - 4.0 + 1.0, 2),
    ];
    for (what, contours, rule, want, euler) in cases {
        let f = match Fill::new(&contours, rule) {
            Ok(f) => f,
            Err(e) => {
                c.check(false, || format!("fill {what}: {}", e.message()));
                continue;
            }
        };
        let a = area(&f, &f.points);
        c.check(near(a, want, 1e-9), || format!("fill {what}: area {a}, expected {want}"));
        c.check(f.triangles.iter().all(|t| {
            let (p, q, r) = (f.points[t[0] as usize], f.points[t[1] as usize], f.points[t[2] as usize]);
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) > 0.0
        }), || format!("fill {what}: a triangle is not counter-clockwise"));
        for bevel in [0.0, 0.02] {
            match f.extrude(0.1, bevel, 30.0) {
                Ok(m) => {
                    let r = m.check();
                    c.check(r.ok(), || format!("fill {what} bevel {bevel}: {:?}", r));
                    c.check(r.euler == euler, || format!("fill {what} bevel {bevel}: Euler characteristic {}, expected {euler}", r.euler));
                    // the volume: the area times the depth, less the chamfer's wedge along the boundary (b^2 / 2 per metre of
                    // boundary; the corners change it by about b^3 each)
                    let v = r.volume;
                    let perimeter = f.boundary.iter().fold(0.0, |s, e| {
                        let (p, q) = (f.points[e[0] as usize], f.points[e[1] as usize]);
                        s + geom::math::sqrt((q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]))
                    });
                    let expected = want * 0.1 - 0.5 * bevel * bevel * perimeter;
                    let slack = 1e-9 + 2.0 * bevel * bevel * bevel * f.boundary.len() as f64;
                    c.check(near(v, expected, slack), || format!("fill {what} bevel {bevel}: volume {v}, expected {expected}"));
                }
                Err(e) => {
                    c.check(false, || format!("fill {what} bevel {bevel}: {}", e.message()));
                }
            }
        }
    }
    // the inset of a square: exact on axis-parallel edges; a strip narrower than twice the width does not fit
    let sq = Fill::new(&[rect(0.0, 0.0, 1.0, 1.0)], FillRule::NonZero).unwrap_or_default();
    match sq.inset(0.1) {
        Ok(p) => {
            let mut xs: Vec<[f64; 2]> = p.clone();
            xs.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
            c.check(xs == vec![[0.1, 0.1], [0.1, 0.9], [0.9, 0.1], [0.9, 0.9]], || format!("inset of a square: {:?}", xs));
        }
        Err(e) => {
            c.check(false, || format!("inset of a square: {}", e.message()));
        }
    }
    let strip = Fill::new(&[rect(0.0, 0.0, 1.0, 0.1)], FillRule::NonZero).unwrap_or_default();
    c.check(strip.inset(0.06).is_err(), || String::from("inset 6 cm of a strip 10 cm wide: no error"));
    c.check(strip.extrude(0.1, 0.06, 0.0).is_err(), || String::from("chamfer 6 cm on a strip 10 cm wide: no error"));
    // empty, not finite
    c.check(Fill::new(&[], FillRule::NonZero).map(|f| f.points.is_empty()).unwrap_or(false), || String::from("empty fill"));
    c.check(Fill::new(&[vec![[0.0, 0.0], [f64::NAN, 1.0], [1.0, 0.0]]], FillRule::NonZero).is_err(), || String::from("NaN accepted"));
}

/// text::outline::Outline::polygons against a fine flattening: the area within the tolerance times the perimeter
fn outline_tests(c: &mut Ctx) {
    for &(name, data) in crate::host::lettering_fonts() {
        let mut ol = text::outline::Outline::default();
        let Ok(tt) = text::ttf::TtFont::open(data.to_vec(), 0, &mut ol, 7) else {
            c.check(false, || format!("{name} does not open"));
            continue;
        };
        for ch in ['O', 'S', 'g', '&', '8', 'ß'] {
            let g = tt.glyph(ch as u32);
            c.check(g != 0 && tt.prep(g, &mut ol), || format!("{name} {ch}: no outline"));
            let fine = ol.polygons(0.01);
            let poly_area = |ps: &[Vec<[f64; 2]>]| ps.iter().fold(0.0, |s, p| s + geom::poly::area(p));
            let perim = fine.iter().fold(0.0, |s, p| {
                s + (0..p.len()).fold(0.0, |t, k| {
                    let (a, b) = (p[k], p[(k + 1) % p.len()]);
                    t + geom::math::sqrt((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]))
                })
            });
            for tol in [1.0, 4.0, 16.0] {
                let coarse = ol.polygons(tol);
                let d = geom::math::abs(poly_area(&coarse) - poly_area(&fine));
                c.check(coarse.len() == fine.len() && d <= tol * perim, || format!("{name} {ch} tolerance {tol}: area off by {d} (perimeter {perim})"));
                c.check(coarse.iter().all(|p| p.windows(2).all(|w| w[0] != w[1])), || format!("{name} {ch}: repeated points"));
            }
        }
    }
}

/// geom.text through the script
fn text_tests(c: &mut Ctx) {
    // every character of the sign kinds, both fonts, with and without a chamfer (the shop board's: 0.9 % of the cap
    // height): closed, outward, no slivers; the holes
    // open (Euler characteristic of the whole line against the count of its glyphs' holes)
    let src = r#"
let zeilen = ["ABCDEFGHIJKLMNOPQRSTUVWXYZ ÄÖÜ", "abcdefghijklmnopqrstuvwxyz äöüß", "0123456789 „Zitat“ & Punkt. Strich-"]
let k = 0
for f in ["DejaVu Serif Bold", "Inter SemiBold"] {
  for z in zeilen {
    let r = geom.text(z, f, 0.1, 0.008, {bevel: f == "DejaVu Serif Bold" ? 0.0009 : 0.0, tolerance: 0.1 / 300})
    model.add(r.m.move(0, k * 0.2, 0), "gelb", "z${k}")
    print("b ${k} ${r.bevel}")
    let s = geom.text_size(z, f, 0.1)
    let b = r.m.bounds()
    print("m ${k} ${math.abs(s.w - r.w) < 1e-12} ${math.abs(b.min.x - r.ink.x0) < 1e-12 && math.abs(b.max.x - r.ink.x1) < 1e-12 && math.abs(b.min.y - r.ink.y0) < 1e-12 && math.abs(b.max.y - r.ink.y1) < 1e-12}")
    k += 1
  }
}
for g in ["O", "B", "8", "e", "A", "Ä", "i", "%"] {
  let r = geom.text(g, "DejaVu Serif Bold", 0.1, 0.01)
  model.add(r.m.move(0, 2, k * 0.2), "gelb", "g ${g}")
  k += 1
}
let av = geom.text_size("AV", "DejaVu Serif Bold", 0.1)
let a = geom.text_size("A", "DejaVu Serif Bold", 0.1)
let v = geom.text_size("V", "DejaVu Serif Bold", 0.1)
print("kern ${av.w < a.w + v.w - 0.001}")
let t0 = geom.text_size("Markt", "Inter SemiBold", 0.1, 0)
let t1 = geom.text_size("Markt", "Inter SemiBold", 0.1, 50)
let t2 = geom.text_size("Markt", "Inter SemiBold", 0.1, 100)
print("track ${math.abs((t2.w - t0.w) - 2 * (t1.w - t0.w)) < 1e-12} ${t2.w > t0.w}")
"#;
    let r = bauen(src, &[]);
    if !c.check(r.ok(), || format!("text: {}", erster(&r))) {
        return;
    }
    for p in &r.model.parts {
        let rep = p.mesh.check();
        c.check(rep.ok(), || format!("text {}: {:?}", p.name, rep));
    }
    // the Euler characteristic of each glyph: O, e, A one hole, B and 8 two, Ä a hole and two dots, i a stem and a dot,
    // % two rings and a stroke
    for (g, euler) in [("O", 0), ("B", -2), ("8", -2), ("e", 0), ("A", 0), ("Ä", 4), ("i", 4), ("%", 2)] {
        let rep = r.model.parts.iter().find(|p| p.name == format!("g {g}")).map(|p| p.mesh.check());
        c.check(rep.as_ref().is_some_and(|x| x.euler == euler), || format!("glyph {g}: Euler characteristic {:?}, expected {euler}", rep.map(|x| x.euler)));
    }
    let lines: Vec<&str> = r.output.lines().collect();
    for k in 0..6 {
        let bev = lines.iter().find(|l| l.starts_with(&format!("b {k} "))).copied().unwrap_or("");
        let want = if k < 3 { "0.0009" } else { "0" };
        c.check(bev.ends_with(want), || format!("text line {k}: bevel taken {bev}, expected {want}"));
        let m = lines.iter().find(|l| l.starts_with(&format!("m {k} "))).copied().unwrap_or("");
        c.check(m.ends_with("true true"), || format!("text line {k}: geom.text_size and the solid differ: {m}"));
    }
    c.check(r.output.contains("kern true"), || String::from("no kerning between A and V"));
    c.check(r.output.contains("track true true"), || String::from("tracking does not widen the line"));
    // a character the font does not have, a line break, a font it does not know
    for (src, want) in [
        ("geom.text(\"x\u{1F600}\", \"Inter SemiBold\", 0.1, 0.01)", "gibt es in dieser Schrift nicht"),
        ("geom.text(\"a\\nb\", \"Inter SemiBold\", 0.1, 0.01)", "Steuerzeichen"),
        ("geom.text(\"a\", \"Arial\", 0.1, 0.01)", "font muss eine dieser Schriften sein"),
        ("geom.text(\"a\", \"Inter SemiBold\", 0.1, 0.01, {bevel: 0.02})", "bevel"),
    ] {
        let r = bauen(src, &[]);
        c.check(r.problems.first().is_some_and(|p| p.message.contains(want)), || format!("{src}: {}", erster(&r)));
    }
}

/// the sign kinds (schild.jfs) and their sample (schilder.jfs)
fn kinds(c: &mut Ctx) {
    let (_, src) = crate::stadt::SCHILDER;
    let r = bauen(src, &[]);
    if !c.check(r.ok(), || format!("schilder.jfs: {}", erster(&r))) {
        return;
    }
    let a = crate::run::analyse(&r.model);
    c.check(a.ok(), || format!("schilder.jfs: {:?}", crate::run::findings(&r.model, &a)));
    let o = crate::fitrun::check(&r.model, &crate::fit::Rules::default());
    c.check(o.findings.is_empty(), || format!("schilder.jfs: fit: {}", crate::fitrun::console(&r.model, &o, 5)));
    // the rules applied: one line, tracking, smaller, two lines
    for want in [
        "laden: [\"Kolonialwaren Seidel\"]",
        "laden: [\"Manufakturwaren\", \"und Weißwaren Frank\"]",
        "Stufe des Satzes 3",
        "Stufe des Satzes 2",
        "uhrmacher: [\"Uhrmacher\", \"Reparaturen\"]",
        "strasse: [\"Schloßstraße\"]",
        "nummer: [\"14\"]",
    ] {
        c.check(r.output.contains(want), || format!("schilder.jfs: no line with {want}"));
    }
    // the broken variant: letters 4 mm in front of their board float, 3 mm in it go too deep (or lie hidden in it)
    let rf = bauen(src, &[(String::from("fehler"), String::from("1"))]);
    if c.check(rf.ok(), || format!("schilder.jfs fehler=1: {}", erster(&rf))) {
        let o = crate::fitrun::check(&rf.model, &crate::fit::Rules::default());
        let kinds: Vec<crate::fit::Kind> = o.findings.iter().filter(|f| rf.model.parts[f.a as usize].name == "schrift" || f.b.is_some_and(|b| rf.model.parts[b as usize].name == "schrift")).map(|f| f.kind).collect();
        for k in [crate::fit::Kind::Floats, crate::fit::Kind::Penetrates, crate::fit::Kind::Hidden] {
            c.check(kinds.contains(&k), || format!("schilder.jfs fehler=1: no finding {:?} ({} findings)", k, o.findings.len()));
        }
        // every sign with a defect: the boards of the shop, the workshop, the clock maker, a street sign, a number, the stop
        let at: Vec<(f64, f64)> = o.findings.iter().map(|f| (f.at.x, f.at.y)).collect();
        for (what, x0, x1, y0, y1) in [("laden", 0.0, 3.8, 2.6, 3.1), ("werkstatt", 4.2, 6.6, 2.64, 3.06), ("uhrmacher", 0.0, 7.4, 1.75, 2.11), ("strasse", 8.0, 8.9, 1.95, 2.12), ("nummer", 9.6, 9.85, 1.58, 1.74), ("haltestelle", 17.0, 18.2, 2.0, 2.7)] {
            c.check(at.iter().any(|&(x, y)| x >= x0 && x <= x1 && y >= y0 && y <= y1), || format!("schilder.jfs fehler=1: no finding at the {what}: {:?}", at));
        }
    }
    // a text that does not fit: one line only (a street sign narrower than its name allows), and two lines too long
    for (src, want) in [
        ("let s = import(\"schild.jfs\")\ns.bauen(\"strasse\", \"Großherzogliche Hofbuchhandlung\", {max_w: 0.6})\n", "passt nicht"),
        ("let s = import(\"schild.jfs\")\ns.bauen(\"laden\", \"Großherzogliche Hofbuchhandlung und Papierwaren\", {w: 1.2, h: 0.5})\n", "auch auf zwei Zeilen nicht"),
        ("let s = import(\"schild.jfs\")\ns.bauen(\"schild\", \"x\")\n", "gibt es nicht"),
    ] {
        let r = bauen(src, &[]);
        c.check(r.problems.first().is_some_and(|p| p.message.contains(want)), || format!("{src}: {}", erster(&r)));
    }
}

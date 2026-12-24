// selftest_gemeinsam -- (L3, B1) the checks of materials that share their relief and their roughness (gemeinsam.rs, group gemeinsam)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::gemeinsam::{REGELN, teilen};
use crate::selftest::Ctx;
use crate::texgen::{TexCache, TexMaps, TexSpec, generate, maps, vorab};

const N: usize = 128;

/// a few demands a script makes of a kind
fn demands(kind: &str) -> Vec<TexSpec> {
    let t = |seed: u64, wear: f64, tile: f64, relief: f64, roughness: Option<f64>, color: [f64; 3]| TexSpec { color: Some(color), color2: Some([0.3, 0.2, 0.1]), seed, wear, tile: [tile; 2], relief, roughness, ..TexSpec::new(kind) };
    alloc::vec![
        t(3, 0.3, 0.6, 1.0, None, [0.72, 0.63, 0.48]),
        t(1106, 0.62, 2.6, 1.0, None, [0.2, 0.3, 0.2]),
        t(41, 0.97, 0.12, 1.0, Some(0.42), [0.5, 0.1, 0.1]),
        t(8, 0.0, 1.8, 0.4, Some(0.9), [0.9, 0.9, 0.9]),
    ]
}

/// the slopes of a normal map's texels, times k
fn steigung(m: &TexMaps, k: f64) -> Vec<[f64; 2]> {
    m.normal.chunks_exact(4).map(|p| [0, 1].map(|i| (p[i] as f64 / 127.5 - 1.0) / (p[2] as f64 / 127.5 - 1.0) * k)).collect()
}

fn anteil(it: impl Iterator<Item = f64>) -> (f64, f64) {
    let (mut s, mut g, mut n) = (0.0, 0.0f64, 0.0);
    for x in it {
        s += x;
        g = g.max(x);
        n += 1.0;
    }
    (s / n, g)
}

/// (L3, B14) textures made beside each other are those made one after the other, under the same keys; what is there already stays
fn nebeneinander(c: &mut Ctx) {
    let alle: Vec<TexSpec> = ["paint", "burnt", "rubber"].iter().flat_map(|k| demands(k)).collect();
    let (mut a, mut b) = (TexCache::new(), TexCache::new());
    for t in &alle {
        maps(&mut a, t, N);
    }
    maps(&mut b, &alle[5], N);
    vorab(&mut b, alle.iter().chain(&alle[..3]).cloned().collect(), N);
    c.check(a.len() == alle.len() && a == b, || format!("vorab: {} statt {} Texturen, oder andere", b.len(), a.len()));
}

/// a scorched plate between a burnt-out and a whole one, in one plane: at both cuts less of the line shows than before, nothing but the texture's
/// place changes, by sixteenths of a tile, and what has no such neighbour stays
fn naht(c: &mut Ctx) {
    let src = "model.material(\"an\", {color: \"#b9a27c\", texture: \"burnt\", seed: 72, wear: 0.54, tile: 3.2})\nmodel.material(\"aus\", {color: \"#806040\", texture: \"burnt\", seed: 61, wear: 1, tile: 2.4})\n\
        model.material(\"heil\", {color: \"#b9a27c\", texture: \"armor_paint\", seed: 71, wear: 0.5, tile: 3.2})\n\
        model.add(geom.box(3, 0.1, 2), \"an\", \"an\")\nmodel.add(geom.box(3, 0.1, 2).move(3, 0, 0), \"aus\", \"aus\")\n\
        model.add(geom.box(3, 0.1, 2).move(-3, 0, 0), \"heil\", \"heil\")\nmodel.add(geom.box(3, 0.1, 2).move(0, 5, 0), \"an\", \"allein\")\n";
    let r = crate::run::run_script("naht.jfs", src, &[], &mut |p| Err(String::from(p)));
    if !c.check(r.ok(), || format!("naht.jfs: {}", r.problems.first().map(|p| p.message.clone()).unwrap_or_default())) {
        return;
    }
    let v = crate::naht::verschieben(&r.model);
    let summe = |v: &crate::naht::Verschoben| [0, 1].map(|k| v.fremde[k] + v.unter_sich[k]);
    let [vor, nach] = summe(&v);
    c.check(v.lang > 7.9 && vor > 1.0 && nach < 0.75 * vor && v.unter_sich == [0.0; 2], || format!("Naht {:.2} m, zu sehen {:.2}, danach {:.2}, unter sich {:?}", v.lang, vor, nach, v.unter_sich));
    for (p, uv) in r.model.parts.iter().zip(&v.uvs) {
        c.check(uv.is_some() == (p.name == "an"), || format!("{}: verschoben {}", p.name, uv.is_some()));
        for (a, b) in uv.iter().flatten().zip(&p.mesh.uvs) {
            let d = [0, 1].map(|k| (a[k] - b[k]) * 16.0);
            if !c.check(d.iter().all(|d| (-1e-9..15.1).contains(d) && geom::math::abs(d - geom::math::floor(d + 0.5)) < 1e-9), || format!("{}: um {d:?} Sechzehntel", p.name)) {
                break;
            }
        }
    }
    // (done twice it finds nothing better)
    let mut m = r.model.clone();
    for (p, uv) in m.parts.iter_mut().zip(v.uvs) {
        p.mesh.uvs = uv.unwrap_or(core::mem::take(&mut p.mesh.uvs));
    }
    let [w_vor, w_nach] = summe(&crate::naht::verschieben(&m));
    c.check(geom::math::abs(w_vor - nach) < 1e-6 && geom::math::abs(w_nach - nach) < 1e-6, || format!("noch einmal: {w_vor:.4} und {w_nach:.4} statt {nach:.4}"));
    // two scorched plates beside each other, one of them at a burnt-out one: their pattern does not come apart for the sake of the other border
    let src = "model.material(\"an\", {color: \"#b9a27c\", texture: \"burnt\", seed: 72, wear: 0.54, tile: 3.2})\nmodel.material(\"aus\", {color: \"#806040\", texture: \"burnt\", seed: 61, wear: 1, tile: 2.4})\n\
        model.add(geom.box(3, 0.1, 2), \"an\", \"an\")\nmodel.add(geom.box(3, 0.1, 2).move(-3, 0, 0), \"an\", \"daneben\")\nmodel.add(geom.box(3, 0.1, 2).move(3, 0, 0), \"aus\", \"aus\")\n";
    let r = crate::run::run_script("naht2.jfs", src, &[], &mut |p| Err(String::from(p)));
    if !c.check(r.ok(), || format!("naht2.jfs: {}", r.problems.first().map(|p| p.message.clone()).unwrap_or_default())) {
        return;
    }
    let v = crate::naht::verschieben(&r.model);
    let [vor, nach] = summe(&v);
    c.check(nach < vor && v.unter_sich[1] < 0.6, || format!("zwei Platten: fremde {:?}, unter sich {:?}", v.fremde, v.unter_sich));
}

pub fn gemeinsam(c: &mut Ctx) {
    nebeneinander(c);
    naht(c);
    for r in REGELN {
        let kind = r.kind;
        // ---- one seed for all of it, said twice: the same bytes as never said
        for t in demands(kind) {
            let k = TexSpec { korn: Some(t.seed), ..t.clone() };
            c.check(generate(&k, N) == generate(&t, N), || format!("{kind}: korn = seed gibt ein anderes Bild"));
            c.check(TexSpec::parse(&k.key()).as_ref() == Some(&k) && TexSpec::parse(&t.key()).as_ref() == Some(&t) && k.key() != t.key(), || format!("{kind}: der Schlüssel liest sich nicht zurück"));
        }
        for t in demands(kind) {
            let was = || format!("{kind} seed {} wear {} tile {}", t.seed, t.wear, t.tile[0]);
            let Some(g) = teilen(&t) else {
                c.check(false, || format!("{}: teilt nicht", was()));
                continue;
            };
            let (farbe, relief, rau) = (generate(&g.farbe, N), generate(&g.relief, N), generate(&g.rau, N));
            // ---- the relief its colour was painted from is the shared one, only tilted less: the slopes agree to what eight bits say
            let (own, sh) = (steigung(&farbe, 1.0), steigung(&relief, g.normal_scale));
            let (_, worst) = anteil(own.iter().zip(&sh).flat_map(|(a, b)| [0, 1].map(|i| geom::math::abs(a[i] - b[i]))));
            let steil = anteil(own.iter().flatten().map(|x| geom::math::abs(*x))).1;
            // (the eighth of a step the wear may be off moves the edge of flaked plaster by a texel)
            c.check(worst < 0.012 + 0.08 * steil, || format!("{}: die Steigung ist um {worst:.4} anders (die größte {steil:.3})", was()));
            // (another seed's relief is not that one: the check sees it wherever there is a relief to speak of)
            let fremd = steigung(&generate(&TexSpec { seed: g.relief.seed + 64, ..g.relief.clone() }, N), g.normal_scale);
            let (_, falsch) = anteil(own.iter().zip(&fremd).flat_map(|(a, b)| [0, 1].map(|i| geom::math::abs(a[i] - b[i]))));
            c.check(steil < 0.05 || falsch > 0.012 + 0.08 * steil, || format!("{}: das Relief einer anderen Zufallszahl ist nur um {falsch:.4} anders (die größte {steil:.3})", was()));
            c.check(g.normal_scale > 0.0 && g.normal_scale <= 1.0 + 1e-9 && g.roughness > 0.0 && g.roughness <= 1.0, || format!("{}: Faktoren {} und {}", was(), g.normal_scale, g.roughness));
            // ---- so is the roughness: dust in steps of a quarter, the factor
            let d = |k: usize, f: f64| anteil(farbe.orm.chunks_exact(4).zip(rau.orm.chunks_exact(4)).map(|(a, b)| geom::math::abs(a[k] as f64 - b[k] as f64 * f) / 255.0));
            let (m, w) = d(1, g.roughness);
            c.check(m < 0.02 && w < 0.07, || format!("{}: die Rauheit ist im Mittel um {m:.3} anders, höchstens {w:.3}", was()));
            let (m, _) = d(2, 1.0);
            c.check(m < 0.03, || format!("{}: das Metall ist im Mittel um {m:.3} anders", was()));
            let (m, w) = d(0, 1.0);
            c.check(m < 0.03 && w < 0.35, || format!("{}: die Verdeckung ist im Mittel um {m:.3} anders, höchstens {w:.3}", was()));
            // ---- another colour asks for the same two pictures, another seed for one of a few
            let o = teilen(&TexSpec { color: Some([0.1, 0.2, 0.7]), color2: None, ..t.clone() });
            c.check(o.is_some_and(|o| o.relief == g.relief && o.rau == g.rau && o.farbe != g.farbe), || format!("{}: eine andere Farbe hat ein anderes Relief", was()));
            let mut keys: Vec<String> = (0..40).filter_map(|s| teilen(&TexSpec { seed: t.seed + s, ..t.clone() })).map(|g| g.relief.key()).collect();
            keys.sort_unstable();
            keys.dedup();
            c.check(keys.len() == r.samen as usize, || format!("{}: 40 Zufallszahlen geben {} Reliefs", was(), keys.len()));
        }
    }
    // ---- the same slopes from further away too: in the third level, made of the unit vectors as the encoder makes it
    for r in REGELN {
        let t = TexSpec { seed: 5, wear: 0.5, tile: [0.4; 2], ..TexSpec::new(r.kind) };
        let Some(g) = teilen(&t) else { continue };
        let weit = |s: &TexSpec, k: f64| {
            let mut v: Vec<[f64; 3]> = generate(s, 512).normal.chunks_exact(4).map(|p| [0, 1, 2].map(|i| p[i] as f64 / 127.5 - 1.0)).collect();
            let mut n = 512;
            while n > 128 {
                n /= 2;
                v = (0..n * n).map(|i| [0, 1, 2].map(|c| (0..4).map(|e| v[(2 * (i / n) + e / 2) * 2 * n + 2 * (i % n) + e % 2][c]).sum::<f64>() / 4.0)).collect();
            }
            let q = v.iter().map(|p| (p[0] * p[0] + p[1] * p[1]) / (p[2] * p[2])).sum::<f64>() / v.len() as f64;
            geom::math::sqrt(q) * k
        };
        let (a, b) = (weit(&g.farbe, 1.0), weit(&g.relief, g.normal_scale));
        // (0.006: what a flat map's own rounding to eight bits looks like)
        c.check(geom::math::abs(a - b) < 0.006 + 0.04 * a, || format!("{}: von weitem ist die Steigung {b:.4} statt {a:.4}", r.kind));
    }
    // ---- what a camouflage is stays where it was: its patches do not follow the grain
    let t = TexSpec { seed: 17, wear: 0.0, tile: [3.6; 2], color: Some([1.0, 0.0, 0.0]), color2: Some([0.0, 1.0, 0.0]), ..TexSpec::new("camo_nato") };
    if let Some(g) = teilen(&t) {
        let (a, b) = (generate(&t, N), generate(&g.farbe, N));
        // (its three colours lie far apart; the grain moves a texel by a few steps only)
        let anders = a.albedo.chunks_exact(4).zip(b.albedo.chunks_exact(4)).filter(|(x, y)| (0..3).any(|i| x[i].abs_diff(y[i]) > 64)).count();
        c.check(a != b && anders * 1000 < N * N, || format!("camo_nato: {anders} Texel haben eine andere Farbe des Tarnmusters"));
        // (the check sees a pattern that did move)
        let c2 = generate(&TexSpec { seed: 18, ..t.clone() }, N);
        let anders = a.albedo.chunks_exact(4).zip(c2.albedo.chunks_exact(4)).filter(|(x, y)| (0..3).any(|i| x[i].abs_diff(y[i]) > 64)).count();
        c.check(anders * 5 > N * N, || format!("camo_nato: ein anderes Tarnmuster ändert nur {anders} Texel"));
    }
    // ---- who keeps its own
    for t in [TexSpec::new("pinespray"), TexSpec::new("heath"), TexSpec::new("shuttered"), TexSpec::new("ribbed"), TexSpec::new("brick"), TexSpec { tile: [1.0, 2.0], ..TexSpec::new("paint") }, TexSpec { relief: 0.0, ..TexSpec::new("paint") }] {
        c.check(teilen(&t).is_none(), || format!("{} {:?}: teilt", t.kind, t.tile));
    }
    glb(c);
}

/// the glTF of a model with and without
fn glb(c: &mut Ctx) {
    let src = "model.material(\"a_lack\", {color: \"#204020\", texture: \"armor_paint\", seed: 3, wear: 0.3, tile: 2})\nmodel.material(\"b_lack\", {color: \"#806040\", texture: \"armor_paint\", seed: 7, wear: 0.35, tile: 1.8})\n\
        model.material(\"stein\", {color: \"#806040\", texture: \"boulder\", seed: 7})\n\
        model.add(geom.box(1, 1, 1), \"a_lack\", \"a\")\nmodel.add(geom.box(1, 1, 1).move(2, 0, 0), \"b_lack\", \"b\")\nmodel.add(geom.box(1, 1, 1).move(4, 0, 0), \"stein\", \"c\")\n";
    let r = crate::run::run_script("gemeinsam.jfs", src, &[], &mut |p| Err(String::from(p)));
    if !c.check(r.ok(), || format!("gemeinsam.jfs: {}", r.problems.first().map(|p| p.message.clone()).unwrap_or_default())) {
        return;
    }
    let doc = |an: bool| {
        let b = crate::export_rich::glb_mit(&r.model, &mut crate::texgen::TexCache::new(), 32, an).ok()?;
        gltf::load(&b, &mut |_| None, &gltf::Limits::default()).ok().map(|d| (d, b))
    };
    let (Some((aus, b)), Some((an, _))) = (doc(false), doc(true)) else {
        c.check(false, || String::from("das glTF lässt sich nicht lesen"));
        return;
    };
    c.check(crate::export_rich::glb(&r.model, &mut crate::texgen::TexCache::new(), 32).as_ref() == Ok(&b), || String::from("ohne den Schalter ein anderes glTF"));
    c.check(aus.images.len() == 9 && aus.materials.iter().all(|m| m.normal_scale == 1.0 && m.roughness_factor == 1.0), || format!("ohne den Schalter {} Bilder", aus.images.len()));
    // (two colours, one relief, one roughness; the stone its own three)
    c.check(an.images.len() == 7, || format!("mit dem Schalter {} Bilder statt 7", an.images.len()));
    let bild = |k: usize, f: fn(&gltf::Material) -> &Option<gltf::TextureRef>| f(&an.materials[k]).as_ref().and_then(|t| an.textures[t.texture].image);
    for f in [(|m| &m.normal_texture) as fn(&gltf::Material) -> &Option<gltf::TextureRef>, |m| &m.metallic_roughness_texture, |m| &m.occlusion_texture] {
        c.check(bild(0, f).is_some() && bild(0, f) == bild(1, f) && bild(0, f) != bild(2, f), || String::from("die beiden Lacke haben nicht dasselbe Relief und dieselbe Rauheit"));
    }
    c.check(bild(0, |m| &m.base_color_texture) != bild(1, |m| &m.base_color_texture), || String::from("die beiden Lacke haben dieselbe Farbe"));
    let s = |k: usize| an.materials[k].normal_scale as f64;
    c.check(geom::math::abs(s(0) / s(1) - 1.8 / 2.0) < 1e-6 && s(2) == 1.0, || format!("die Stärken der Normalen {} {} {}", s(0), s(1), s(2)));
}

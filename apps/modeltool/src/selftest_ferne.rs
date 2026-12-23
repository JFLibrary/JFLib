// selftest_ferne -- (GAME2 foundation round, S35) group "ferne": the far stand-ins and the collision of a streamed world (README, "Nah und
// fern")
//
//   strahlen   strahl::Baum against every triangle in turn: the first hit of a ray, the distance of a point; how many closed bodies a
//              point lies in
//   huelle     a house: its window openings closed, the frames and the sill on its wall and the box inside it gone, roof and chimney
//              kept; rows of tiles as one plate, a stack of logs as one box; the opening of a door that begins at the floor is
//              closed only where the measures say so
//   unsichtbar  the house's near piece without what nobody sees (verborgen.rs): an eighth of its triangles and more gone, the box inside
//              there; rays from outside meet the same faces at the same places as before, also through a window's glass, and none
//              meets a hole; what a game moves stays whole
//   raender    a chimney's cap, a fence's post and a sill that stand out by a few centimetres: rays from outside find them as before
//   kollision  the same house: a walk's ray through the door, none through the window, none through the ground; the parts of a kept
//              box out of it; nothing on the cells' borders
//   stueck     a scene in pieces of a cell: every triangle once, in the piece its part's middle lies in, the cell's own checks; a
//              scene of four cells cut to each of them: together the whole
//   belag      a square: a plate that is only walked on with two pavings that are only seen (GAME2 wave 5).  Near both in the piece of their
//              plate, the collision the plate alone, the stand-in with their colours and in the same piece
//   vorlagen   what lies before a wall as large as the wall itself: the surrounds of its windows as one plate go onto it, a timber frame that
//              stands 15 cm out stays; a gate's board 40 cm before the back of its archway stays, a thin pipe at the same distance does not
//   gelaende   (the terrain wave) the house 20 m up on a ground of that height: the same collision and the same stand-in as at 0, without the
//              ground's heights another; two blocks of one slope, each made on its own: no gap and no active edge between them; a plate
//              nobody sees with no paving on it is not in the stand-in
//   bild       the stand-in: twice the same bytes, as large as the house, an instance per piece at its corner, few triangles;
//              its atlas has the colours of the wall, the window and the roof where rays find them
//
// Not in the browser (threads, BC7).

use alloc::format;
use alloc::vec;
use alloc::string::String;
use alloc::vec::Vec;

use game::cellfile::ColliderShape;
use game::cells::{CellId, Grid};

use crate::cellbake::BakeOptions;
use crate::fern::{Ort, Texel};
use crate::geodatei::Geo;
use crate::grund::Grund;
use crate::huelle::{Grob, Teil, huelle, zerlegen};
use crate::selftest::{Ctx, Rng};
use crate::strahl::{Baum, Dreieck, P, add, eins, kreuz, laenge, mal, punkt, sub};

pub fn ferne(c: &mut Ctx) {
    strahlen(c);
    let Some(g) = haus(c) else { return };
    schale(c, &g);
    kollision(c, &g);
    unsichtbar(c, &g);
    raender(c);
    gelaende(c, &g);
    stueck(c, &g);
    belag(c);
    vorlagen(c);
    bild(c, &g);
}

/// a house of 8 x 8 m and 5 m up to the eaves at (12, 12) of the cell 0, 0: two windows in its front, a door, a box inside, a roof of rows of
/// tiles, a chimney, logs beside it, its ground
const HAUS: &str = r#"
for m in [["wand", [0.8, 0.7, 0.5]], ["rahmen", [0.05, 0.1, 0.6]], ["dach", [0.6, 0.1, 0.05]], ["boden", [0.3, 0.3, 0.3]], ["holz", [0.4, 0.25, 0.1]]] {
    model.material(m[0], {color: m[1]})
}
fn quader(a, b) {
    return geom.box(b[0] - a[0], b[1] - a[1], b[2] - a[2]).move((a[0] + b[0]) / 2.0, a[1], (a[2] + b[2]) / 2.0)
}
model.add(quader([0, -0.5, 0], [32, 0, 32]), "boden", "boden")
let wand = geom.difference(quader([8, 0, 8], [16, 5, 16]), quader([8.3, 0.1, 8.3], [15.7, 4.8, 15.7]))
wand = geom.difference(wand, quader([9, 1.5, 15], [10.2, 3, 17]))
wand = geom.difference(wand, quader([13, 1.5, 15], [14.2, 3, 17]))
wand = geom.difference(wand, quader([11, 0.1, 15], [12, 2.1, 17]))
model.add(wand, "wand", "wand")
for x in [9, 13] {
    model.add(quader([x, 1.5, 15.8], [x + 1.2, 3, 15.9]), "rahmen", "fenster")
    model.add(quader([x, 1.4, 16], [x + 1.2, 1.5, 16.1]), "holz", "bank")
}
model.add(quader([10, 0.2, 10], [12, 1.2, 12]), "holz", "kiste_innen")
model.add(quader([11.5, 4.5, 11.5], [12.1, 8, 12.1]), "wand", "schornstein")
for s in [0, 1] {
    let reihen = []
    for k in 0..20 {
        let u = k * 0.22
        reihen.push(quader([7.8, 0, u], [16.2, 0.04, u + 0.26]).rotate_x(-2))
    }
    let seite = geom.merge(reihen).rotate_x(-30)
    if s == 1 {
        seite = seite.rotate_y(180).move(24, 0, 0)
    }
    model.add(seite.move(0, 5.0, 8.0 + 8.0 * s), "dach", "dachseite")
}
let stapel = []
for i in 0..6 {
    for k in 0..6 {
        stapel.push(quader([18 + i * 0.16, k * 0.16, 9], [18.15 + i * 0.16, 0.15 + k * 0.16, 10]))
    }
}
model.add(geom.merge(stapel), "holz", "stapel")
"#;

fn haus(c: &mut Ctx) -> Option<Geo> {
    let r = crate::run::run_script("haus.jfs", HAUS, &[], &mut |p: &str| Err(format!("kein Modul {p}")));
    let ok = c.check(r.ok() && r.model.parts.len() == 11, || format!("das Haus: {} Teile, {:?}", r.model.parts.len(), r.problems.first().map(|p| p.message.clone())));
    ok.then(|| crate::geo::geo_of(&r.model))
}

fn zufall(rng: &mut Rng, um: f64) -> P {
    [rng.range(-um, um) as f32, rng.range(-um, um) as f32, rng.range(-um, um) as f32]
}

fn strahlen(c: &mut Ctx) {
    let mut rng = Rng::new(35);
    for runde in 0..c.n(6) {
        let n = [1, 2, 7, 40, 300, 1200][runde % 6];
        let d: Vec<Dreieck> = (0..n).map(|_| { let m = zufall(&mut rng, 5.0); [add(m, zufall(&mut rng, 0.8)), add(m, zufall(&mut rng, 0.8)), add(m, zufall(&mut rng, 0.8))] }).collect();
        let b = Baum::neu(&d);
        for _ in 0..200 {
            let (o, r) = (zufall(&mut rng, 6.0), eins(zufall(&mut rng, 1.0)));
            // (every triangle on its own: a tree of one)
            let mut nah: Option<(u32, f32)> = None;
            for (i, t) in d.iter().enumerate() {
                let n = kreuz(sub(t[1], t[0]), sub(t[2], t[0]));
                let k = punkt(n, r);
                if k == 0.0 {
                    continue;
                }
                let s = punkt(n, sub(t[0], o)) / k;
                let q = add(o, mal(r, s));
                let innen = (0..3).all(|e| punkt(kreuz(sub(t[(e + 1) % 3], t[e]), sub(q, t[e])), n) > 1e-4 * punkt(n, n));
                if s > 0.0 && innen && nah.is_none_or(|x| s < x.1) {
                    nah = Some((i as u32, s));
                }
            }
            let h = b.treffer(o, r, 0.0, 50.0, &|_| true);
            if let Some((i, s)) = nah {
                c.check(h.is_some_and(|h| h.t <= s + 1e-3), || format!("strahlen: {n} Dreiecke: {i} in {s} nicht getroffen: {:?}", h.map(|h| (h.nr, h.t))));
            }
            c.check(h.map_or(!b.verdeckt(o, r, 50.0), |h| b.verdeckt(o, r, h.t + 1e-3) && (h.t < 2e-3 || !b.verdeckt(o, r, h.t - 1e-3))), || format!("strahlen: verdeckt und getroffen: {:?}", h.map(|h| h.t)));
            if let Some(h) = h {
                let t = d[h.nr as usize];
                let q = add(o, mal(r, h.t));
                let p = add(add(mal(t[0], 1.0 - h.u - h.v), mal(t[1], h.u)), mal(t[2], h.v));
                c.check(laenge(sub(p, q)) < 2e-3, || format!("strahlen: ein Treffer {} mm neben dem Dreieck", laenge(sub(p, q)) * 1000.0));
                let hinten = punkt(kreuz(sub(t[1], t[0]), sub(t[2], t[0])), r) > 0.0;
                c.check(h.hinten == hinten, || String::from("strahlen: die falsche Seite"));
            }
            // the distance: never above that to a corner or to points on the triangles, and one there is within it
            let mut am = f32::INFINITY;
            for t in &d {
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.3, 0.3), (0.5, 0.5), (0.5, 0.0), (0.0, 0.5)] {
                    am = am.min(laenge(sub(o, add(add(mal(t[0], 1.0 - u - v), mal(t[1], u)), mal(t[2], v)))));
                }
            }
            let a = b.abstand(o, 100.0);
            c.check(a.is_some_and(|a| a <= am + 1e-4 && a + 0.9 >= am), || format!("strahlen: der Abstand {a:?}, eine Probe {am}"));
            c.check(b.abstand(o, am * 0.2).is_none_or(|x| x <= am * 0.2 + 1e-5), || String::from("strahlen: weiter als verlangt"));
        }
    }
    // closed bodies: one in the other, one beside them
    let wuerfel = |m: P, h: f32| -> Vec<Dreieck> {
        let e = |i: usize| [m[0] + if i & 1 == 0 { -h } else { h }, m[1] + if i & 2 == 0 { -h } else { h }, m[2] + if i & 4 == 0 { -h } else { h }];
        [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]].iter().map(|t: &[usize; 3]| t.map(e)).collect()
    };
    let b = Baum::neu(&[wuerfel([0.0; 3], 2.0), wuerfel([0.1, 0.2, 0.0], 1.0), wuerfel([6.0, 0.0, 0.0], 1.0)].concat());
    for (p, w) in [([0.1, 0.1, 0.2], 2), ([1.5, 0.3, 0.2], 1), ([3.5, 0.3, 0.2], 0), ([6.1, 0.1, 0.2], 1), ([0.0, 9.0, 0.0], 0)] {
        let n = b.windung(p, eins([0.13, 0.94, 0.31]));
        c.check(n == w, || format!("strahlen: {p:?} liegt in {n} Körpern, nicht in {w}"));
    }
}

fn teile(g: &Geo) -> Vec<Teil> {
    g.parts.iter().map(|p| Teil { p: p.positions.clone(), d: p.indices.clone(), grob: Grob::default() }).collect()
}

/// the shell's triangles of the parts with this name; whether it has a body that stands for many of it
fn davon(g: &Geo, h: &crate::huelle::Huelle, name: &str) -> (usize, bool) {
    let mein = |i: u32| g.parts[h.alle[i as usize].teil as usize].name == name;
    (h.huelle.iter().filter(|(i, _)| mein(*i)).map(|(_, k)| k.d.len()).sum(), h.huelle.iter().any(|(i, _)| mein(*i) && *i as usize >= h.alle.len() - h.ganze))
}

fn schale(c: &mut Ctx, g: &Geo) {
    let t = teile(g);
    c.check(zerlegen(&t).len() == 1 + 1 + 4 + 1 + 1 + 40 + 36, || format!("huelle: {} Körper", zerlegen(&t).len()));
    let h = huelle(&t, &crate::fern::MASSE, &Grund::default());
    let n: usize = h.huelle.iter().map(|(_, k)| k.d.len()).sum();
    c.check(h.ganze == 3 && n < 120, || format!("huelle: {n} Dreiecke, {} Körper stehen für viele", h.ganze));
    for (name, da, viele) in [("boden", true, false), ("wand", true, false), ("dachseite", true, true), ("stapel", true, true), ("schornstein", true, false), ("fenster", false, false), ("bank", false, false), ("kiste_innen", false, false)] {
        let (d, v) = davon(g, &h, name);
        c.check((d > 0) == da && v == viele, || format!("huelle: {name}: {d} Dreiecke, steht für viele: {v}"));
    }
    // the front wall: no opening any more, and nothing of the inside
    let d: Vec<Dreieck> = h.huelle.iter().flat_map(|(_, k)| (0..k.d.len()).map(|t| k.dreieck(t))).collect();
    let b = Baum::neu(&d);
    for x in [9.5, 11.5, 13.5] {
        let tr = b.treffer([x, 2.0, 20.0], [0.0, 0.0, -1.0], 0.0, 30.0, &|_| true);
        c.check(tr.is_some_and(|h| (h.t - 4.0).abs() < 0.05 && !h.hinten), || format!("huelle: bei x = {x} ist die Wand in {:?} m", tr.map(|h| h.t)));
    }
    // a foot's measures: the door stays open
    let h = huelle(&t, &crate::kollision::MASSE, &Grund::default());
    let d: Vec<Dreieck> = h.huelle.iter().flat_map(|(_, k)| (0..k.d.len()).map(|t| k.dreieck(t))).collect();
    let b = Baum::neu(&d);
    for (x, offen) in [(9.5, false), (11.5, true), (13.5, false)] {
        let tr = b.treffer([x, 1.8, 20.0], [0.0, 0.0, -1.0], 0.0, 30.0, &|_| true);
        c.check(tr.is_some_and(|h| (h.t > 4.5) == offen), || format!("huelle zum Gehen: bei x = {x}: {:?} m, offen {offen}", tr.map(|h| h.t)));
    }
}

fn kollision(c: &mut Ctx, g: &Geo) {
    let id = CellId::new(0, 0);
    let mut o = BakeOptions { cell: 32.0, ..BakeOptions::default() };
    o.open_borders = true;
    let mut merge = crate::zellkern::Merge::new(16.0);
    // (the logs are the game's)
    (merge.keep[0], merge.keep_n) = ([17.9, -0.1, 8.9, 19.2, 1.2, 10.2], 1);
    o.merge = Some(merge);
    let (d, r) = match crate::kollision::bauen(g, None, id, &o) {
        Ok(x) => x,
        Err(e) => {
            c.check(false, || format!("kollision: {e}"));
            return;
        }
    };
    c.check(r.nachher < r.vorher / 3, || format!("kollision: {} von {} Dreiecken", r.nachher, r.vorher));
    let Some(ColliderShape::Mesh { positions, indices, flags }) = d.colliders.first().map(|c| &c.shape) else {
        c.check(false, || String::from("kollision: kein Netz"));
        return;
    };
    c.check(r.zu_hoch.0 == 0 && r.zu_hoch.1 > 4000, || format!("kollision: ein Boden höher als zu sehen: {:?}", r.zu_hoch));
    c.check(flags.len() == indices.len() / 3 && d.meshes.is_empty(), || String::from("kollision: Kanten und Dreiecke"));
    let t: Vec<Dreieck> = indices.chunks_exact(3).map(|i| [i[0], i[1], i[2]].map(|k| positions[k as usize])).collect();
    let am_rand = t.iter().filter(|t| [0usize, 2].iter().any(|&a| [0.0f32, 32.0].iter().any(|&w| t.iter().all(|q| q[a] == w)))).count();
    c.check(am_rand == 0, || format!("kollision: {am_rand} Dreiecke auf den Grenzen der Zelle"));
    let b = Baum::neu(&t);
    for k in 0..64 {
        for i in 0..64 {
            let (x, z) = (0.25 + 0.5 * i as f32, 0.25 + 0.5 * k as f32);
            let h = b.treffer([x, 30.0, z], [0.0, -1.0, 0.0], 0.0, 60.0, &|_| true);
            c.check(h.is_some_and(|h| h.t < 30.01 && !h.hinten), || format!("kollision: kein Boden bei {x}, {z}: {:?}", h.map(|h| h.t)));
        }
    }
    let weg = |x: f32, y: f32, z: f32, d: P| b.treffer([x, y, z], d, 0.0, 10.0, &|_| true).map_or(10.0, |h| h.t);
    c.check(weg(11.5, 1.0, 18.0, [0.0, 0.0, -1.0]) > 2.5, || String::from("kollision: die Tür ist zu"));
    c.check((weg(9.6, 2.0, 18.0, [0.0, 0.0, -1.0]) - 2.0).abs() < 0.06, || String::from("kollision: das Fenster ist offen"));
    c.check(weg(18.4, 0.5, 12.0, [0.0, 0.0, -1.0]) > 5.0, || String::from("kollision: die Teile des ausgenommenen Kastens sind darin"));
}

/// a cell's triangles in the world's frame: the corners' bits, sorted
fn dreiecke(cells: &[(CellId, Vec<u8>)], size: f64) -> Vec<[[i64; 3]; 3]> {
    let mut v = Vec::new();
    let Some(grid) = Grid::new(size) else { return v };
    for (id, b) in cells {
        let Ok(d) = game::cellfile::CellData::decode(b) else { continue };
        let o = grid.origin(*id);
        for i in &d.instances {
            let m = &d.meshes[i.mesh as usize];
            for t in m.indices.chunks_exact(3) {
                // (to the tenth of a millimetre: a corner is relative to its mesh's own middle)
                let mut e = [t[0], t[1], t[2]].map(|k| {
                    let p = m.positions[k as usize];
                    [o.x + i.pos[0] + p[0] as f64, o.y + i.pos[1] + p[1] as f64, o.z + i.pos[2] + p[2] as f64].map(|x| geom::math::floor(x * 1000.0 + 0.5) as i64)
                });
                e.sort_unstable();
                v.push(e);
            }
        }
    }
    v.sort_unstable();
    v
}

fn unsichtbar(c: &mut Ctx, g: &Geo) {
    let netz = |g: &Geo, ohne: &str| -> Vec<Dreieck> {
        g.parts.iter().filter(|p| p.name != ohne).flat_map(|p| p.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| p.positions[i as usize])).collect::<Vec<_>>()).collect()
    };
    // (the windows' frames are glass here: what is behind them counts as seen)
    let durch: Vec<bool> = g.materials.iter().map(|m| m.name == "rahmen").collect();
    let voll = Baum::neu(&netz(g, ""));
    for (was, glas, fest) in [("zu", vec![false; durch.len()], true), ("Glas", durch, true), ("beweglich", vec![false; g.materials.len()], false)] {
        let mut h = g.clone();
        let stapel = |p: &[[f32; 3]]| !fest && p.iter().all(|q| q[0] > 17.5 && q[0] < 20.0);
        let (a, b) = crate::verborgen::weglassen(&mut h, &glas, &stapel);
        let von = |n: &str, g: &Geo| g.parts.iter().filter(|p| p.name == n).map(|p| p.indices.len() / 3).sum::<usize>();
        c.check(a == g.triangles() && b == h.triangles() && b * 8 < a * 7, || format!("unsichtbar, {was}: {b} von {a} Dreiecken bleiben"));
        c.check(von("kiste_innen", &h) > 0, || format!("unsichtbar, {was}: die Kiste innen hat {} Dreiecke", von("kiste_innen", &h)));
        c.check((von("stapel", &h) == von("stapel", g)) == !fest, || format!("unsichtbar, {was}: vom Stapel bleiben {} von {}", von("stapel", &h), von("stapel", g)));
        c.check(h.parts.iter().all(|p| p.positions.len() == p.normals.len() && p.positions.len() == p.uvs.len() && p.indices.iter().all(|&i| (i as usize) < p.positions.len())), || format!("unsichtbar, {was}: ein Teil mit falschen Ecken"));
        let leer = Baum::neu(&netz(&h, ""));
        let mut rng = Rng::new(7);
        let mut anders = 0;
        for _ in 0..4000 {
            // from a place on a dome around the house to a place in it
            let (w, y) = (rng.range(0.0, core::f64::consts::TAU), rng.range(0.1, 1.0));
            let (s, k) = (geom::math::sin(w), geom::math::cos(w));
            let o = [(16.0 + 24.0 * k) as f32, (25.0 * y) as f32, (12.0 + 24.0 * s) as f32];
            let z = [rng.range(7.0, 20.0) as f32, rng.range(0.0, 8.0) as f32, rng.range(7.0, 17.0) as f32];
            let d = eins(sub(z, o));
            let (x, y) = (voll.treffer(o, d, 0.0, 100.0, &|_| true), leer.treffer(o, d, 0.0, 100.0, &|_| true));
            anders += match (x, y) {
                (Some(x), Some(y)) => (x.t - y.t).abs() > 2e-3,
                (None, None) => false,
                _ => true,
            } as u32;
        }
        c.check(anders == 0, || format!("unsichtbar, {was}: {anders} von 4000 Strahlen von außen treffen etwas anderes"));
    }
}

/// what stands out by a few centimetres only: a chimney's cap over its brick, a fence's post over the boards, a sill over its wall
/// (the boards are one: between two that touch a ray of the test slips through now and then, and meets their sides, which do go)
const RAENDER: &str = r#"
model.material("stein", {color: [0.6, 0.3, 0.2]})
fn quader(a, b) {
    return geom.box(b[0] - a[0], b[1] - a[1], b[2] - a[2]).move((a[0] + b[0]) / 2.0, a[1], (a[2] + b[2]) / 2.0)
}
model.add(quader([-4, -0.5, -4], [8, 0, 4]), "stein", "boden")
model.add(quader([0, 0, 0], [0.6, 1.6, 0.5]), "stein", "schornstein")
model.add(quader([-0.03, 1.6, -0.03], [0.63, 1.68, 0.53]), "stein", "haube")
model.add(quader([2, 0.05, 0], [4, 1.2, 0.02]), "stein", "bretter")
model.add(quader([2.5, 0, 0.02], [2.62, 1.25, 0.14]), "stein", "pfosten")
model.add(quader([2.0, 0.9, 0.02], [4.0, 0.98, 0.06]), "stein", "riegel")
model.add(quader([5, 0, 0], [7, 2, 0.3]), "stein", "mauer")
model.add(quader([5.4, 1, -0.04], [6.6, 1.05, 0.2]), "stein", "bank")
"#;

fn raender(c: &mut Ctx) {
    let r = crate::run::run_script("raender.jfs", RAENDER, &[], &mut |p: &str| Err(format!("kein Modul {p}")));
    if !c.check(r.ok() && r.model.parts.len() == 8, || format!("raender: {} Teile, {:?}", r.model.parts.len(), r.problems.first().map(|p| p.message.clone()))) {
        return;
    }
    let g = crate::geo::geo_of(&r.model);
    let netz = |g: &Geo| -> Vec<Dreieck> { g.parts.iter().flat_map(|p| p.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| p.positions[i as usize])).collect::<Vec<_>>()).collect() };
    let mut h = g.clone();
    let (a, b) = crate::verborgen::weglassen(&mut h, &vec![false; g.materials.len()], &|_| false);
    c.check(b < a, || format!("raender: {b} von {a} Dreiecken bleiben"));
    let (voll, leer) = (Baum::neu(&netz(&g)), Baum::neu(&netz(&h)));
    let mut rng = Rng::new(11);
    for (was, von, bis) in [("Haube", [-0.04f32, 1.5, -0.04], [0.64f32, 1.7, 0.54]), ("Pfosten", [2.48, 1.15, 0.0], [2.64, 1.26, 0.15]), ("Bank", [5.38, 0.98, -0.05], [6.62, 1.07, 0.02])] {
        let (mut anders, mut wo) = (0, Vec::new());
        for _ in 0..6000 {
            let (w, y) = (rng.range(0.0, core::f64::consts::TAU), rng.range(0.2, 4.0));
            let z: P = core::array::from_fn(|k| rng.range(von[k] as f64, bis[k] as f64) as f32);
            let o = [z[0] + (3.0 * geom::math::cos(w)) as f32, y as f32, z[2] + (3.0 * geom::math::sin(w)) as f32];
            let d = eins(sub(z, o));
            let (x, y) = (voll.treffer(o, d, 0.0, 30.0, &|_| true), leer.treffer(o, d, 0.0, 30.0, &|_| true));
            let fehlt = match (&x, &y) {
                (Some(x), Some(y)) => (x.t - y.t).abs() > 2e-3,
                (None, None) => false,
                _ => true,
            };
            anders += fehlt as u32;
            if fehlt && wo.len() < 6 {
                wo.push(x.map(|h| add(o, mal(d, h.t))));
            }
        }
        c.check(anders == 0, || format!("raender, {was}: {anders} von 6000 Strahlen von außen treffen etwas anderes; es fehlt, was bei {wo:.3?} war"));
    }
}

fn stueck(c: &mut Ctx, g: &Geo) {
    let (Some(gross), Some(klein)) = (Grid::new(32.0), Grid::new(8.0)) else { return };
    let doc = crate::cellbake::script_doc("haus.jfs", HAUS, &[], &mut |p: &str| Err(format!("kein Modul {p}")), 16);
    let doc = match doc {
        Ok(d) => d,
        Err(e) => {
            c.check(false, || format!("stueck: {e}"));
            return;
        }
    };
    let ganz = BakeOptions { cell: 32.0, bc7: None, compact: None, ..BakeOptions::default() };
    let geteilt = BakeOptions { piece: Some(8.0), no_collision: true, ..ganz.clone() };
    match (crate::cellbake::bake_doc(&doc, &ganz), crate::cellbake::bake_doc(&doc, &geteilt)) {
        (Ok(a), Ok(b)) => {
            let (x, y) = (dreiecke(&a.cells, 32.0), dreiecke(&b.cells, 8.0));
            c.check(x == y && !x.is_empty(), || format!("stueck: {} Dreiecke in der Zelle, {} in ihren Stücken", x.len(), y.len()));
            c.check(b.pack.cell_size == 8.0 && b.cells.len() >= 3 && b.cells.iter().all(|(id, _)| (0..4).contains(&id.x) && (0..4).contains(&id.z)), || format!("stueck: Stücke {:?}", b.cells.iter().map(|c| c.0).collect::<Vec<_>>()));
            c.check(b.cells.iter().all(|(_, f)| game::cellfile::CellData::decode(f).is_ok_and(|d| d.colliders.is_empty())), || String::from("stueck: Kollision trotz --ohne-kollision"));
            // a part lies in the piece its middle lies in
            for p in &g.parts {
                let s = crate::zellkern::stueck_von(&p.positions, &gross, CellId::new(0, 0), 8.0) as i32;
                c.check(b.cells.iter().any(|(id, _)| id.x + 4 * id.z == s), || format!("stueck: {} gehört in das Stück {s}, das es nicht gibt", p.name));
            }
        }
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("stueck: {e}"));
        }
    }
    // cut to each of its cells of 8 m
    let mut zahl = 0;
    for z in 0..4 {
        for x in 0..4 {
            let mut t = g.clone();
            let rest = crate::zellkern::ausschnitt(&mut t, &klein, CellId::new(x, z));
            c.check(t.parts.len() + rest.parts.len() == g.parts.len() && t.materials == g.materials && rest.materials == g.materials, || String::from("stueck: der Ausschnitt und der Rest sind nicht das Ganze"));
            zahl += t.parts.len();
        }
    }
    c.check(zahl == g.parts.len(), || format!("stueck: {zahl} Teile in den Ausschnitten, {} im Ganzen", g.parts.len()));
}

fn vorlagen(c: &mut Ctx) {
    let kiste = |lo: P, hi: P| -> Teil {
        let mut t = Teil { p: (0..8).map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect(), ..Teil::default() };
        t.d = vec![0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5];
        t
    };
    let bleibt = |teile: &[Teil]| -> Vec<u32> {
        let h = huelle(teile, &crate::fern::MASSE, &Grund::default());
        let mut v: Vec<u32> = h.huelle.iter().map(|(i, _)| h.alle[*i as usize].teil).collect();
        v.sort_unstable();
        v
    };
    let wand = kiste([0.0, 0.0, -0.4], [10.0, 3.0, 0.0]);
    for (vor, erwartet) in [(0.08f32, vec![0u32]), (0.15, vec![0, 1])] {
        let v = bleibt(&[wand.clone(), kiste([0.2, 0.2, vor - 0.07], [9.8, 2.9, vor])]);
        c.check(v == erwartet, || format!("vorlagen: eine Platte {vor} m vor der Wand: es bleiben {v:?}"));
    }
    // a footbridge in one part: planks 2 m long between two beams 12 cm higher; one walks on the planks
    let mut steg = Teil::default();
    let mut dazu = |t: Teil| {
        let n = steg.p.len() as u32;
        steg.p.extend(t.p);
        steg.d.extend(t.d.iter().map(|i| n + i));
    };
    for i in 0..12 {
        dazu(kiste([0.0, -0.05, 0.25 * i as f32], [2.0, 0.0, 0.25 * i as f32 + 0.24]));
    }
    dazu(kiste([-0.1, -0.1, 0.0], [0.0, 0.12, 3.0]));
    dazu(kiste([2.0, -0.1, 0.0], [2.1, 0.12, 3.0]));
    let h = huelle(&[steg], &crate::kollision::MASSE, &Grund::default());
    let d: Vec<Dreieck> = h.huelle.iter().flat_map(|(_, k)| (0..k.d.len()).map(|t| k.dreieck(t))).collect();
    let boden = Baum::neu(&d).treffer([1.0, 5.0, 1.6], [0.0, -1.0, 0.0], 0.0, 9.0, &|_| true).map(|h| 5.0 - h.t);
    c.check(boden.is_some_and(|y| y.abs() < 0.01), || format!("vorlagen: auf den Bohlen eines Stegs liegt der Boden bei {boden:?}"));
    // the four rails of a tram, 24 m in one part, through a hollow 5 cm deep: no chord over it
    let mut gleis = Teil::default();
    let tief = |x: f32| -0.05 + 0.05 * (x / 12.0 - 1.0) * (x / 12.0 - 1.0);
    for z in [0.0f32, 0.12, 1.0, 1.12] {
        for i in 0..6 {
            let n = gleis.p.len() as u32;
            let k = kiste([4.0 * i as f32, -0.04, z], [4.0 * i as f32 + 4.0, 0.0, z + 0.06]);
            gleis.p.extend(k.p.iter().map(|q| [q[0], q[1] + tief(q[0]), q[2]]));
            gleis.d.extend(k.d.iter().map(|i| n + i));
        }
    }
    let schiene = Grob { fehler: 0.005, weit: 0.01, immer: true, boden: true, ..Grob::default() };
    let h = huelle(&[Teil { grob: schiene, ..gleis }], &crate::kollision::MASSE, &Grund::default());
    let d: Vec<Dreieck> = h.huelle.iter().flat_map(|(_, k)| (0..k.d.len()).map(|t| k.dreieck(t))).collect();
    let b = Baum::neu(&d);
    let neben = (0..=22).map(|i| 1.0 + i as f32).map(|x| b.treffer([x, 5.0, 0.03], [0.0, -1.0, 0.0], 0.0, 9.0, &|_| true).map_or(9.0, |h| (5.0 - h.t - tief(x)).abs())).fold(0.0, f32::max);
    c.check(neben < 0.018, || format!("vorlagen: Schienen durch eine Senke liegen bis zu {neben} m neben ihr"));
    // a yard cut along the grid of the heights under two beds with 10 cm between them, where no ray of its pieces begins: the yard is there
    let mut hof = Teil { grob: schiene, ..Teil::default() };
    for (i, k) in (0..8).flat_map(|i| (0..8).map(move |k| (i as f32, k as f32))) {
        let n = hof.p.len() as u32;
        hof.p.extend([[i, 0.0, k], [i, 0.0, k + 1.0], [i + 1.0, 0.0, k + 1.0], [i + 1.0, 0.0, k]]);
        hof.d.extend([0, 1, 2, 0, 2, 3].map(|q| n + q));
    }
    let h = huelle(&[hof, kiste([2.0, -0.02, 2.0], [3.42, 0.12, 6.0]), kiste([3.52, -0.02, 2.0], [5.0, 0.12, 6.0])], &crate::kollision::MASSE, &Grund::default());
    let d: Vec<Dreieck> = h.huelle.iter().flat_map(|(_, k)| (0..k.d.len()).map(|t| k.dreieck(t))).collect();
    let b = Baum::neu(&d);
    let leer = (0..1600).map(|i| [0.11 + 0.2 * (i % 40) as f32, 5.0, 0.107 + 0.2 * (i / 40) as f32]).filter(|&o| b.treffer(o, [0.0, -1.0, 0.0], 0.0, 9.0, &|_| true).is_none()).count();
    c.check(leer == 0 && h.huelle.len() == 3, || format!("vorlagen: der Hof zwischen zwei Beeten hat an {leer} von 1600 Stellen ein Loch ({} Körper)", h.huelle.len()));
    // a coping 12 cm high around a corner, in five pieces, one of them the bend: no floor inside it
    let mut kante = Teil::default();
    let mut dazu = |t: Teil| {
        let n = kante.p.len() as u32;
        kante.p.extend(t.p);
        kante.d.extend(t.d.iter().map(|i| n + i));
    };
    for i in 0..2 {
        dazu(kiste([8.0 + 4.0 * i as f32, -0.1, 0.0], [11.9 + 4.0 * i as f32, 0.12, 0.4]));
        dazu(kiste([0.0, -0.1, 8.0 + 4.0 * i as f32], [0.4, 0.12, 11.9 + 4.0 * i as f32]));
    }
    // (the bend: two arms with their corner, one body)
    let ring: [[f32; 2]; 6] = [[0.0, 0.0], [7.9, 0.0], [7.9, 0.4], [0.4, 0.4], [0.4, 7.9], [0.0, 7.9]];
    let mut bogen = Teil { p: ring.iter().map(|q| [q[0], 0.12, q[1]]).chain(ring.iter().map(|q| [q[0], -0.1, q[1]])).collect(), ..Teil::default() };
    for t in [[0u32, 2, 1], [0, 3, 2], [0, 4, 3], [0, 5, 4]] {
        bogen.d.extend([t[0], t[1], t[2], t[0] + 6, t[2] + 6, t[1] + 6]);
    }
    for a in 0..6u32 {
        let b = (a + 1) % 6;
        bogen.d.extend([a, b, b + 6, a, b + 6, a + 6]);
    }
    dazu(bogen);
    let h = huelle(&[kante], &crate::kollision::MASSE, &Grund::default());
    let d: Vec<Dreieck> = h.huelle.iter().flat_map(|(_, k)| (0..k.d.len()).map(|t| k.dreieck(t))).collect();
    let b = Baum::neu(&d);
    let hoehe = |x: f32, z: f32| b.treffer([x, 5.0, z], [0.0, -1.0, 0.0], 0.0, 9.0, &|_| true).map(|h| 5.0 - h.t);
    c.check(hoehe(3.0, 3.0).is_none() && hoehe(4.0, 0.2).is_some_and(|y| (y - 0.12).abs() < 0.01), || format!("vorlagen: innen im Bogen einer Uferkante liegt der Boden bei {:?}, auf ihr bei {:?}", hoehe(3.0, 3.0), hoehe(4.0, 0.2)));
    // a bank that bends inwards, ground without sides (what nobody sees of a plate is gone): simplified, it does not grow over the water
    // (large ground: in the mean over its triangles the edge hardly counts)
    let n = 24;
    let bucht = |i: usize| { let x = i as f64 / n as f64 * 2.0 - 1.0; [(x * 6.0) as f32, 0.0, (1.6 * x * x) as f32] };
    let mut ufer = crate::huelle::Koerper { p: (0..=n).map(bucht).chain((0..=n).map(|i| { let q = bucht(i); [q[0], 0.0, -90.0] })).collect(), ..Default::default() };
    let m = n as u32 + 1;
    ufer.d = (0..n as u32).flat_map(|i| [[i, i + 1, m + i], [i + 1, m + i + 1, m + i]]).collect();
    let neu = crate::huelle::vereinfachen(&ufer, 0.015, 0.03, 0.0, f64::INFINITY);
    let d: Vec<Dreieck> = (0..neu.d.len()).map(|t| neu.dreieck(t)).collect();
    let b = Baum::neu(&d);
    let ueber = (0..200).filter(|i| { let x = *i as f32 / 100.0 - 0.995; b.treffer([x * 6.0, 5.0, 1.6 * x * x + 0.1], [0.0, -1.0, 0.0], 0.0, 9.0, &|_| true).is_some() }).count();
    c.check(ueber == 0, || format!("vorlagen: an {ueber} von 200 Stellen liegt Boden 10 cm über dem Ufer ({} von {} Dreiecken)", neu.d.len(), ufer.d.len()));
    // an archway 50 cm deep (its back and its two sides), the board 4 cm behind its front; then a pipe in its place
    let nische = [kiste([0.0, 0.0, -0.9], [4.0, 4.0, -0.5]), kiste([0.0, 0.0, -0.5], [1.35, 4.0, 0.0]), kiste([2.65, 0.0, -0.5], [4.0, 4.0, 0.0])];
    for (was, erwartet) in [(kiste([1.35, 0.0, -0.08], [2.65, 2.2, -0.04]), true), (kiste([1.40, 0.0, -0.08], [1.44, 2.2, -0.04]), false)] {
        let mut t = nische.to_vec();
        t.push(was);
        let v = bleibt(&t);
        c.check(v.contains(&3) == erwartet, || format!("vorlagen: in der Einfahrt bleiben {v:?}, das Tor {erwartet}"));
    }
}

/// a ground of n x n samples 4 m apart from (0, 0) as a file (grund.rs), in centimetres; each number is by how much the sample lies above
/// what its three neighbours before it say (geom::height: set_steps)
fn feld(n: usize, h: impl Fn(f64, f64) -> f64) -> Grund {
    let mut t = format!("grund 1\nfeld 0 0 4 {n} {n} 0.001\n");
    let mm = |i: usize, k: usize| if i == 0 || k == 0 { 0 } else { geom::math::floor(h((i - 1) as f64 * 4.0, (k - 1) as f64 * 4.0) * 1000.0 + 0.5) as i64 };
    for k in 1..=n {
        t.push('h');
        for i in 1..=n {
            t.push_str(&format!(" {}", mm(i, k) - mm(i - 1, k) - mm(i, k - 1) + mm(i - 1, k - 1)));
        }
        t.push('\n');
    }
    Grund::lesen(&t).unwrap_or_default()
}

fn gelaende(c: &mut Ctx, g: &Geo) {
    use crate::geodatei::{GeoMaterial, GeoPart};
    for (t, was) in [("feld 0 0 4 2 2 1", "ohne Kopf"), ("grund 1\nfeld 0 0 4 2 2 1\nh 1 2\nh 3", "eine Höhe zu wenig"), ("grund 1\nfein 1 2 3", "drei Zahlen"), ("grund 1\nhang 1", "ein fremdes Wort")] {
        c.check(Grund::lesen(t).is_err(), || format!("gelaende: angenommen: {was}"));
    }
    // ---- the house 20 m up
    let mut hoch = g.clone();
    hoch.parts.iter_mut().flat_map(|p| p.positions.iter_mut()).for_each(|q| q[1] += 20.0);
    let zwanzig = feld(33, |_, _| 20.0);
    c.check((zwanzig.hoehe(50.0, 70.0) - 20.0).abs() < 1e-4 && (feld(33, |x, z| 3.0 + 0.1 * x - 0.05 * z).hoehe(33.0, 10.0) - 5.8).abs() < 0.01, || String::from("gelaende: die Höhen der Datei"));
    let id = CellId::new(0, 0);
    let o = BakeOptions { cell: 32.0, ..BakeOptions::default() };
    let zahl = |g: &Geo, grund: &Grund| crate::kollision::bauen_auf(g, None, id, &o, &[], grund).map(|(_, r)| (r.koerper, r.bleiben, r.nachher, r.zu_hoch.0));
    let (unten, oben, falsch) = (zahl(g, &Grund::default()), zahl(&hoch, &zwanzig), zahl(&hoch, &Grund::default()));
    // (at 20 m the coordinates have fewer bits: a triangle more or less)
    let gleich = matches!((&unten, &oben), (Ok(a), Ok(b)) if a.0 == b.0 && a.1 == b.1 && a.3 == b.3 && a.2.abs_diff(b.2) * 20 <= a.2);
    c.check(gleich && matches!((&oben, &falsch), (Ok(a), Ok(b)) if a.1 != b.1 && a.2.abs_diff(b.2) * 10 > a.2), || format!("gelaende: Kollision am Boden {unten:?}, 20 m höher auf dem Boden dort {oben:?}, ohne ihn {falsch:?}"));
    // a house's foundation goes far below its door on a slope: the door begins at the ground before it, not at the house's lowest point
    let mut tief = hoch.clone();
    tief.parts.iter_mut().filter(|p| p.name == "wand").flat_map(|p| p.positions.iter_mut()).filter(|q| q[1] < 20.05).for_each(|q| q[1] = 18.4);
    let offen = crate::kollision::bauen_auf(&tief, None, id, &o, &[], &zwanzig).map(|(d, _)| match d.colliders.first().map(|c| &c.shape) {
        Some(ColliderShape::Mesh { positions, indices, .. }) => {
            let t: Vec<Dreieck> = indices.chunks_exact(3).map(|i| [i[0], i[1], i[2]].map(|k| positions[k as usize])).collect();
            let b = Baum::neu(&t);
            [11.5f32, 9.6].map(|x| b.treffer([x, 21.0 + if x < 10.0 { 1.0 } else { 0.0 }, 18.0], [0.0, 0.0, -1.0], 0.0, 10.0, &|_| true).map_or(10.0, |h| h.t))
        }
        _ => [0.0; 2],
    });
    c.check(matches!(offen, Ok([tuer, fenster]) if tuer > 2.5 && (fenster - 2.0).abs() < 0.06), || format!("gelaende: ein Haus mit tiefem Fundament: durch die Tür, bis zum Fenster {offen:?} m"));
    let ort = || Ort { cell: 32.0, id, stueck: 8.0 };
    let tx = Texel { wand: 0.08, dach: 0.1, boden: 0.2 };
    let bild = |g: Geo, grund: &Grund| crate::fern::bauen(g, &[], ort(), &tx, img_dds::BCQ_NORMAL, true, grund).map(|f| (f.zelle.counts().instance_triangles, f.bild().map(|b| b.0)));
    let (unten, oben) = (bild(g.clone(), &Grund::default()), bild(hoch, &zwanzig));
    c.check(unten.is_ok() && unten == oben, || format!("gelaende: der Stellvertreter am Boden {unten:?}, 20 m höher {oben:?}"));
    // ---- a tree's low clump of leaves is no wall, a hedge is one, also up the hill
    let kasten = |name: &str, stoff: u32, lo: P, hi: P| {
        let mut p = GeoPart { name: String::from(name), material: stoff, ..GeoPart::default() };
        p.positions = (0..8).map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, 20.0 + if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect();
        (p.normals, p.uvs) = (vec![[0.0, 1.0, 0.0]; 8], vec![[0.0; 2]; 8]);
        p.indices = vec![0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5];
        p
    };
    let stoff = |name: &str, texture: &str| GeoMaterial { name: String::from(name), color: [0.5; 3], alpha: 1.0, metallic: 0.0, roughness: 0.8, texture: String::from(texture) };
    let garten = Geo {
        name: String::from("garten"),
        materials: vec![stoff("laub", "tex foliage color=#3e5d25"), stoff("rinde", "tex bark color=#3e3525"), stoff("hof", "")],
        parts: vec![kasten("hof", 2, [0.0, -0.2, 0.0], [32.0, 0.0, 32.0]), kasten("laub", 0, [4.0, 1.2, 4.0], [7.0, 3.5, 7.0]), kasten("stamm", 1, [5.3, 0.0, 5.3], [5.7, 1.4, 5.7]), kasten("hecke", 0, [14.0, 0.0, 4.0], [17.0, 1.5, 7.0])],
        skinned: 0,
    };
    let frei = crate::kollision::bauen_auf(&garten, None, id, &o, &[], &zwanzig).map(|(d, _)| match d.colliders.first().map(|c| &c.shape) {
        Some(ColliderShape::Mesh { positions, indices, .. }) => {
            let t: Vec<Dreieck> = indices.chunks_exact(3).map(|i| [i[0], i[1], i[2]].map(|k| positions[k as usize])).collect();
            let b = Baum::neu(&t);
            [[4.5f32, 1.4], [5.5, 0.8], [15.5, 1.4]].map(|[x, y]| b.treffer([x, 20.0 + y, 12.0], [0.0, 0.0, -1.0], 0.0, 10.0, &|_| true).map_or(10.0, |h| h.t))
        }
        _ => [0.0; 3],
    });
    c.check(matches!(frei, Ok([laub, stamm, hecke]) if laub == 10.0 && (stamm - 6.3).abs() < 0.1 && (hecke - 5.0).abs() < 0.2), || format!("gelaende: bis zum Laub eines Baums, zum Stamm, zur Hecke {frei:?} m"));
    // ---- a slope across the border of two blocks, each plate cut along the grid of the heights; the right one has a corner on the
    // border that the left one has not
    let hang = |krumm: f64| feld(33, move |x: f64, z: f64| 6.0 + 0.05 * x + krumm * (z - 14.0) * (z - 14.0));
    let platte = |name: &str, f: &Grund, x0: f32, z: &[f32]| {
        let mut p = GeoPart { name: String::from(name), ..GeoPart::default() };
        for i in 0..8 {
            for w in z.windows(2) {
                let n = p.positions.len() as u32;
                let (a, b) = (x0 + 4.0 * i as f32, x0 + 4.0 * i as f32 + 4.0);
                // (cut along the cell's diagonal too, as the surface runs)
                for q in [[a, w[0]], [a, w[1]], [b, w[1]], [b, w[0]]] {
                    p.positions.push([q[0], f.hoehe(q[0], q[1]), q[1]]);
                }
                p.normals.extend([[0.0, 1.0, 0.0]; 4]);
                p.uvs.extend([[0.0; 2]; 4]);
                p.indices.extend([0, 1, 2, 0, 2, 3].map(|k| n + k));
            }
        }
        Geo { name: String::from("hang"), materials: vec![GeoMaterial { name: String::from(name), color: [0.5; 3], alpha: 1.0, metallic: 0.0, roughness: 0.8, texture: String::new() }], parts: vec![p], skinned: 0 }
    };
    let raster: Vec<f32> = (0..=8).map(|k| 4.0 * k as f32).collect();
    let mut mehr = raster.clone();
    mehr.insert(3, 9.5);
    let o = BakeOptions { cell: 32.0, open_borders: true, ..BakeOptions::default() };
    // (what is walked on keeps to a centimetre, here on a hump that would lose 14 mm with every second corner; a terrace's stone only to three.  On the border both stay
    // where they are, also on a slope so gentle that a corner of it moves by 3 mm)
    for (name, krumm, neben) in [("gehweg", 0.0009, 0.012), ("terrasse", 0.0002, 0.05)] {
        let f = hang(krumm);
        let (links, rechts) = (platte(name, &f, 0.0, &raster), platte(name, &f, 32.0, &mehr));
        let mut alle: Vec<Dreieck> = Vec::new();
        for (g, u, i) in [(&links, &rechts, 0), (&rechts, &links, 1)] {
            match crate::kollision::bauen_auf(g, Some(u), CellId::new(i, 0), &o, &[], &f) {
                Ok((d, _)) => {
                    let Some(ColliderShape::Mesh { positions, indices, flags }) = d.colliders.first().map(|c| &c.shape) else {
                        c.check(false, || String::from("gelaende: der Hang hat keine Kollision"));
                        return;
                    };
                    let rand = if i == 0 { 32.0 } else { 0.0 };
                    let mut aktiv = Vec::new();
                    for (t, d) in indices.chunks_exact(3).enumerate() {
                        let p = [d[0], d[1], d[2]].map(|k| positions[k as usize]);
                        aktiv.extend((0..3).filter(|&e| p[e][0] == rand && p[(e + 1) % 3][0] == rand && flags[t] & (1 << e) != 0).map(|e| (p[e], p[(e + 1) % 3], p[(e + 2) % 3])));
                        alle.push(p.map(|q| [q[0] + 32.0 * i as f32, q[1], q[2]]));
                    }
                    c.check(aktiv.is_empty(), || format!("gelaende: Block {i}: aktive Kanten auf der Grenze: {aktiv:?}"));
                }
                Err(e) => {
                    c.check(false, || format!("gelaende: {e}"));
                }
            }
        }
        let b = Baum::neu(&alle);
        let schlimm = (0..300).flat_map(|k| [31.9995f32, 32.0005].map(|x| (x, 0.55 + 0.1 * k as f32))).map(|(x, z)| {
            (b.treffer([x, 40.0, z], [0.0, -1.0, 0.0], 0.0, 60.0, &|_| true).map_or(9.0, |h| (40.0 - h.t - f.hoehe(x, z)).abs()), x, z)
        }).fold((0.0f32, 0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        let innen = (0..1500).map(|k| (0.7 + 0.0417 * k as f32, 0.9037 + ((k * 731) % 3000) as f32 / 100.0)).map(|(x, z)| {
            (b.treffer([x, 40.0, z], [0.0, -1.0, 0.0], 0.0, 60.0, &|_| true).map_or(9.0, |h| (40.0 - h.t - f.hoehe(x, z)).abs()), x, z)
        }).fold((0.0f32, 0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
        c.check(innen.0 < neben, || format!("gelaende: {name} liegt bis zu {} m neben dem Boden (bei {}, {})", innen.0, innen.1, innen.2));
        c.check(schlimm.0 < 0.001, || format!("gelaende: an der Grenze zweier Blöcke liegt {name} bis zu {} m daneben (bei {}, {})", schlimm.0, schlimm.1, schlimm.2));
    }
    // ---- a plate for the feet alone is no picture
    let mut wiese = g.clone();
    let m = wiese.materials.len() as u32;
    wiese.materials.push(GeoMaterial { name: String::from(crate::zellkern::ONLY_COLLISION), color: [0.5; 3], alpha: 0.0, metallic: 0.0, roughness: 0.8, texture: String::new() });
    let mut p = platte("wiese", &hang(0.004), 0.0, &raster).parts.remove(0);
    p.material = m;
    wiese.parts.push(p);
    let mit = bild(wiese, &Grund::default());
    c.check(mit == unten, || format!("gelaende: mit einer Wiese nur für die Füße {mit:?}, ohne sie {unten:?}"));
}

fn belag(c: &mut Ctx) {
    use crate::geodatei::{GeoMaterial, GeoPart};
    let material = |name: &str, color: [f32; 3], alpha: f32| GeoMaterial { name: String::from(name), color, alpha, metallic: 0.0, roughness: 0.8, texture: String::new() };
    // a face of four corners, seen from the side its normal shows
    let flaeche = |p: &mut GeoPart, e: [P; 4]| {
        let n = eins(kreuz(sub(e[1], e[0]), sub(e[2], e[0])));
        let b = p.positions.len() as u32;
        p.positions.extend(e);
        p.normals.extend([n; 4]);
        p.uvs.extend([[0.0; 2]; 4]);
        p.indices.extend([0, 1, 2, 0, 2, 3].map(|i| b + i));
    };
    let teil = |name: &str, m: u32| GeoPart { name: String::from(name), material: m, ..GeoPart::default() };
    let (x0, x1, z0, z1) = (2.0f32, 26.0f32, 2.0f32, 26.0f32);
    let mut platte = teil("platz", 1);
    for e in [[[x0, 0.0, z1], [x1, 0.0, z1], [x1, 0.0, z0], [x0, 0.0, z0]], [[x0, -0.2, z0], [x1, -0.2, z0], [x1, -0.2, z1], [x0, -0.2, z1]], [[x0, -0.2, z1], [x1, -0.2, z1], [x1, 0.0, z1], [x0, 0.0, z1]],
              [[x1, -0.2, z0], [x0, -0.2, z0], [x0, 0.0, z0], [x1, 0.0, z0]], [[x1, -0.2, z1], [x1, -0.2, z0], [x1, 0.0, z0], [x1, 0.0, z1]], [[x0, -0.2, z0], [x0, -0.2, z1], [x0, 0.0, z1], [x0, 0.0, z0]]] {
        flaeche(&mut platte, e);
    }
    let blatt = |name: &str, m: u32, a: f32, b: f32| {
        let mut p = teil(name, m);
        flaeche(&mut p, [[a, 0.0005, z1], [b, 0.0005, z1], [b, 0.0005, z0], [a, 0.0005, z0]]);
        p
    };
    // (a strip at its edge: its own middle lies in another piece than the plate's)
    let teile = alloc::vec![platte, blatt("belag gleis", 2, x0, 6.0), blatt("belag platz", 3, 6.0, x1)];
    let g = Geo { name: String::from("platz"), materials: alloc::vec![material("boden", [0.3; 3], 1.0), material(crate::zellkern::ONLY_COLLISION, [0.5; 3], 0.0), material("blau", [0.05, 0.1, 0.6], 1.0), material("rot", [0.6, 0.1, 0.05], 1.0)], parts: teile, skinned: 0 };
    let id = CellId::new(0, 0);
    // ---- near
    let mut nah = g.clone();
    crate::zellstufe::platten_leeren(&mut nah);
    let vorher = nah.triangles();
    crate::verborgen::weglassen(&mut nah, &[false, true, false, false], &|_| false);
    c.check(vorher == 4 && nah.triangles() == 4 && nah.parts.len() == 3, || format!("belag: {} Teile mit {} Dreiecken", nah.parts.len(), nah.triangles()));
    let o = BakeOptions { cell: 32.0, bc7: None, compact: None, piece: Some(8.0), no_collision: true, one_cell: Some(id), ..BakeOptions::default() };
    match crate::zellstufe::document(nah, &[]).and_then(|(d, _)| crate::cellbake::bake_doc(&d, &o)) {
        Ok(b) => {
            c.check(b.cells.len() == 1 && b.cells[0].0 == CellId::new(1, 1), || format!("belag: in den Stücken {:?}", b.cells.iter().map(|c| c.0).collect::<Vec<_>>()));
            let d = game::cellfile::CellData::decode(&b.cells[0].1).ok();
            c.check(d.is_some_and(|d| d.counts().instance_triangles == 4 && d.instances.len() == 2 && d.colliders.is_empty()), || String::from("belag: nah liegt etwas anderes als die beiden Beläge"));
        }
        Err(e) => {
            c.check(false, || format!("belag: {e}"));
        }
    }
    // (cut to cells of 8 m: the paving goes with its plate)
    if let Some(klein) = Grid::new(8.0) {
        let mut t = g.clone();
        let rest = crate::zellkern::ausschnitt(&mut t, &klein, CellId::new(1, 1));
        c.check(t.parts.len() == 3 && rest.parts.is_empty(), || format!("belag: {} Teile bei ihrer Platte", t.parts.len()));
    }
    // ---- the collision: the plate, at its own height
    match crate::kollision::bauen(&g, None, id, &BakeOptions { cell: 32.0, ..BakeOptions::default() }) {
        Ok((d, _)) => {
            let t: Vec<Dreieck> = match d.colliders.first().map(|c| &c.shape) {
                Some(ColliderShape::Mesh { positions, indices, .. }) => indices.chunks_exact(3).map(|i| [i[0], i[1], i[2]].map(|k| positions[k as usize])).collect(),
                _ => Vec::new(),
            };
            let h = Baum::neu(&t).treffer([15.0, 10.0, 15.0], [0.0, -1.0, 0.0], 0.0, 30.0, &|_| true).map(|h| h.t);
            c.check(h.is_some_and(|h| (h - 10.0).abs() < 1e-4), || format!("belag: der Boden der Kollision {h:?} unter 10 m"));
        }
        Err(e) => {
            c.check(false, || format!("belag: {e}"));
        }
    }
    // ---- far: their colours on the plate's shape, in the plate's piece
    match crate::fern::bauen(g, &[], Ort { cell: 32.0, id, stueck: 8.0 }, &Texel { wand: 0.08, dach: 0.1, boden: 0.2 }, img_dds::BCQ_NORMAL, true, &Grund::default()) {
        Ok(f) => {
            c.check(f.zelle.instances.len() == 1 && f.zelle.instances[0].pos == [8.0, 0.0, 8.0], || format!("belag: der Stellvertreter in {:?}", f.zelle.instances.iter().map(|i| i.pos).collect::<Vec<_>>()));
            let (blau, rot) = (atlasfarbe(&f, [4.0, 10.0, 15.0], [0.0, -1.0, 0.0]), atlasfarbe(&f, [15.0, 10.0, 15.0], [0.0, -1.0, 0.0]));
            c.check(blau.is_some_and(|x| x[2] as i32 > x[0] as i32 + 40) && rot.is_some_and(|x| x[0] as i32 > x[2] as i32 + 40), || format!("belag: die Farben des Stellvertreters {blau:?} und {rot:?}"));
        }
        Err(e) => {
            c.check(false, || format!("belag: {e}"));
        }
    }
}

/// the colour a ray finds on a stand-in: through its triangles into its first page (red, green, blue)
fn atlasfarbe(a: &crate::fern::Ferne, o: P, r: P) -> Option<[u8; 3]> {
    let (s, px) = a.bild()?;
    let (mut d, mut uv, mut atlas) = (Vec::new(), Vec::new(), Vec::new());
    for i in &a.zelle.instances {
        let m = &a.zelle.meshes[i.mesh as usize];
        for t in m.indices.chunks_exact(3) {
            let e = [t[0], t[1], t[2]];
            d.push(e.map(|k| { let p = m.positions[k as usize]; [p[0] + i.pos[0] as f32, p[1], p[2] + i.pos[2] as f32] }));
            uv.push(e.map(|k| m.uvs[k as usize]));
            atlas.push(a.pack.materials[i.material as usize].base_color_texture.texture == 0);
        }
    }
    let h = Baum::neu(&d).treffer(o, r, 0.0, 60.0, &|_| true)?;
    let (k, w) = (h.nr as usize, [1.0 - h.u - h.v, h.u, h.v]);
    if !atlas[k] {
        return None;
    }
    let q = [0, 1].map(|a| (0..3).map(|e| uv[k][e][a] * w[e]).sum::<f32>());
    let (x, y) = ((q[0] * s as f32) as usize % s, (q[1] * s as f32) as usize % s);
    let p = (y * s + x) * 4;
    Some([px[p + 2], px[p + 1], px[p]])
}

fn bild(c: &mut Ctx, g: &Geo) {
    let ort = Ort { cell: 32.0, id: CellId::new(0, 0), stueck: 8.0 };
    let t = Texel { wand: 0.08, dach: 0.1, boden: 0.2 };
    let mach = || crate::fern::bauen(g.clone(), &[], ort, &t, img_dds::BCQ_NORMAL, true, &Grund::default());
    let (a, b) = match (mach(), mach()) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            c.check(false, || format!("bild: {e}"));
            return;
        }
    };
    c.check(a.zelle.encode() == b.zelle.encode() && a.pack.encode() == b.pack.encode() && a.dateien() == b.dateien(), || String::from("bild: zweimal gebacken, zwei Ergebnisse"));
    let n = a.zelle.counts().instance_triangles;
    c.check(n < 120 && a.zelle.colliders.is_empty(), || format!("bild: {n} Dreiecke"));
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for i in &a.zelle.instances {
        c.check(i.pos[1] == 0.0 && [i.pos[0], i.pos[2]].iter().all(|v| (0..4).any(|k| *v == 8.0 * k as f64)), || format!("bild: eine Instanz bei {:?}", i.pos));
        let (l, h) = a.zelle.meshes[i.mesh as usize].bounds();
        for k in 0..3 {
            lo[k] = lo[k].min(l[k] + i.pos[k] as f32);
            hi[k] = hi[k].max(h[k] + i.pos[k] as f32);
        }
    }
    c.check((lo[0]).abs() < 0.01 && (hi[0] - 32.0).abs() < 0.01 && (hi[1] - 8.0).abs() < 0.1, || format!("bild: von {lo:?} bis {hi:?}"));
    // the colours where one looks: through the stand-in's triangles into the atlas
    // (the picture's bytes are blue, green, red as img_png wants them; the largest channel and the least tell the materials apart)
    let vorn: P = [0.0, 0.0, -1.0];
    for (was, o, r, f) in [("die Wand", [8.5, 2.0, 25.0], vorn, (0, 2)), ("das Fenster", [9.6, 2.2, 25.0], vorn, (2, 0)), ("das andere", [13.6, 2.2, 25.0], vorn, (2, 0)), ("das Dach", [10.0, 20.0, 15.0], [0.0, -1.0, 0.0], (0, 2))] {
        let x = atlasfarbe(&a, o, r);
        c.check(x.is_some_and(|x| x[f.0] as i32 > x[f.1] as i32 + 25), || format!("bild: {was}: {x:?}"));
    }
}

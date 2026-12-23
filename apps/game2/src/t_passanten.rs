// t_passanten -- the group passanten: (wave 5) the people of the town (game2_core's wege.rs and passanten.rs)
//
//   wege        the file of the ways: they hang together, a way to a place costs what a search over everything finds; broken
//               files refused
//   kollision   the ways against the baked collision: every half metre the ground 2 cm exact, a person's capsule free in the
//               middle and at eight points as far out as the way says there is room; the straight lines to the places (only
//               with `--welt build/game2-stadt`, the whole town: the quarter alone has other houses beyond its market)
//   lauf        the people for some minutes (--ganz: 20) around the market: nobody in another, nobody stuck, everybody
//               arrives; the sounds; the same end after a save in the middle
//   spieler     a player who walks and runs through them, stands among them, is ringed in (on a square, a pavement, before a
//               shop; with walls around the workshop's door): gets out every time, is never moved
//   wagen       cars and a tram made here, across the market and along lanes: nobody who can step aside is hit
//   bahn        a tram made here stands at two stops in turns: who waits there gets in, gets out at the other
//   stand       a save of a game with the town's life in one without it and the other way round; a greeting

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::cellfile::{cell_path, CellData};
use game::cells::Cell;
use game2_core::ablauf::Summe;
use game2_core::leben::{Hand, Teil};
use game2_core::passanten::{Haltung, Passanten, Phase, Tun, QUETSCHE, ZAHL};
use game2_core::spiel::{figur_params, Eingabe, DT};
use game2_core::umfeld::{Art, Dauerlaut, Hindernis, Laut, Umfeld};
use game2_core::wege::{Netz, Schritt, Suche, Wegart, Ziel, Zielart, AUF_FAHRBAHN, LEIB, STUFE, WEGE_BIN};
use game2_core::welt::{EBENE_LEUTE, EBENE_WELT};
use physics::math::{sincos, sqrt};
use physics::{CharacterController, CharacterInput, CharacterState, Filter, Iso, RigidBody, Shape, Simulation, Vec3};

use crate::Ctx;

/// the people alone: their ticks with obstacles made here
pub struct Bude {
    pub p: Passanten,
    pub sim: Simulation,
    pub dinge: game::World,
    pub laute: Vec<Laut>,
    pub takt: u64,
    pub fokus: Vec3,
    /// the figure: its feet, its velocity
    pub figur: Option<(Vec3, Vec3)>,
    alt: Vec<Hindernis>,
}

impl Bude {
    pub fn neu(netz: &Arc<Netz>, zahl: usize, fokus: Vec3, phase: Phase) -> Bude {
        Bude { p: Passanten::mit_netz(netz.clone(), zahl, fokus, phase), sim: Simulation::new(), dinge: game::World::new(), laute: Vec::new(), takt: 0, fokus, figur: None, alt: Vec::new() }
    }

    pub fn tick(&mut self, andere: &[Hindernis]) {
        let mut h: Vec<Hindernis> = Vec::new();
        if let Some((ort, tempo)) = self.figur {
            h.push(Hindernis { art: Art::Figur, nr: 0, ort, gier: 0.0, halb: [0.28, 0.28], tempo });
        }
        h.extend_from_slice(andere);
        h.extend_from_slice(&self.alt);
        self.laute.clear();
        let u = Umfeld { takt: self.takt, fokus: self.fokus, figur: self.figur.map(|f| f.0), hindernisse: &h, absichten: &[] };
        self.p.tick(&u, &mut Hand { sim: &mut self.sim, dinge: &mut self.dinge, laute: &mut self.laute });
        self.alt.clear();
        self.p.hindernisse(&mut self.alt);
        self.takt += 1;
    }

    fn summe(&self) -> u64 {
        let mut s = Summe::default();
        self.p.summe(&mut s);
        s.h
    }
}

/// in the open air near the focus
fn draussen(m: &game2_core::passanten::Passant) -> bool {
    m.nah && !matches!(m.tun, Tun::Drin { .. } | Tun::Heraus { .. } | Tun::Hinein { .. })
}

/// the market's middle (beside the fountain)
pub const MARKT: Vec3 = Vec3::new(-252.0, 0.0, -16.0);

fn netz_eingebaut() -> Result<Netz, String> {
    Netz::eingebaut(&Arc::new(game2_core::gelaende::Gelaende::eingebaut()?))
}

pub fn run(c: &mut Ctx) {
    let netz = match netz_eingebaut() {
        Ok(n) => Arc::new(n),
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    wege(c, &netz);
    kollision(c, &netz);
    lauf(c, &netz);
    tempo(c, &netz);
    spieler(c, &netz);
    eingekreist(c, &netz);
    wagen(c, &netz);
    bahn(c, &netz);
    stand(c);
}

/// --sums: a minute of the market in the morning and in the evening with its people, two cars through it
pub fn sums() -> Result<(u64, u64), String> {
    let netz = Arc::new(netz_eingebaut()?);
    let mut s = Summe::default();
    for phase in [Phase::Morgen, Phase::Abend] {
        let mut b = Bude::neu(&netz, ZAHL, MARKT, phase);
        for t in 0..3600u32 {
            let x = -320.0 + (t % 1500) as f64 * 0.1;
            let h = Hindernis { art: Art::Verkehr, nr: 0, ort: Vec3::new(x, -0.15, -8.0), gier: -core::f64::consts::FRAC_PI_2, halb: [0.85, 2.1], tempo: Vec3::new(6.0, 0.0, 0.0) };
            b.tick(&[h]);
            if t % 300 == 299 {
                b.p.summe(&mut s);
            }
        }
    }
    Ok((s.h, s.n))
}

fn wege(c: &mut Ctx, n: &Netz) {
    c.note(&format!("{} Knoten, {} Wege, {} Ziele, {:.1} km", n.knoten.len(), n.kanten.len(), n.ziele.len(), n.kanten.iter().map(|k| k.laenge).sum::<f64>() / 1000.0));
    // the parts that hang together: the town and the hamlet
    let mut teil: Vec<usize> = vec![usize::MAX; n.knoten.len()];
    let mut teile = 0;
    for a in 0..n.knoten.len() {
        if teil[a] != usize::MAX {
            continue;
        }
        let mut stapel = vec![a];
        teil[a] = teile;
        while let Some(k) = stapel.pop() {
            for &(_, j) in n.von(k as u16) {
                if teil[j as usize] == usize::MAX {
                    teil[j as usize] = teile;
                    stapel.push(j as usize);
                }
            }
        }
        teile += 1;
    }
    c.check(teile == 2, || format!("die Wege zerfallen in {teile} Teile statt in Stadt und Weiler"));
    for (i, k) in n.kanten.iter().enumerate() {
        let (p, q) = (n.punkte[k.von as usize], n.punkte[k.bis as usize - 1]);
        c.check(p.ort == n.knoten[k.a as usize].ort && q.ort == n.knoten[k.b as usize].ort, || format!("Weg {i} beginnt oder endet nicht an seinen Knoten"));
        for w in k.von as usize..k.bis as usize - 1 {
            let (a, b) = (&n.punkte[w], &n.punkte[w + 1]);
            // (or slants down over a step's length: the verge of the country road)
            let d = b.ort - a.ort;
            let eben = d.y.abs() < (0.2 * sqrt(d.x * d.x + d.z * d.z)).max(0.035) || k.art == Wegart::Bruecke;
            c.check(eben || a.marken & STUFE != 0, || format!("Weg {i}, Punkt {w}: {:.2} auf {:.2} ohne Bordstein bei {:.1} {:.1}", a.ort.y, b.ort.y, a.ort.x, a.ort.z));
            if a.marken & AUF_FAHRBAHN != 0 {
                c.check(k.art == Wegart::Uebergang || n.strecke[w + 1] - n.strecke[w] < 1.5, || format!("Weg {i} ({:?}) auf der Fahrbahn bei {:.1} {:.1}", k.art, a.ort.x, a.ort.z));
            }
        }
    }
    // the shortest way against a search over everything (Bellman's rounds until nothing changes) from some places
    let mut q = Suche::default();
    let m = n.ziele.len();
    for k in 0..if c.quick { 2 } else { 6 } {
        let z = &n.ziele[(k * 7919 + 13) % m];
        let mut d = vec![f64::INFINITY; n.knoten.len()];
        let e = &n.kanten[z.kante as usize];
        let je = e.kosten / e.laenge;
        d[e.a as usize] = z.s * je;
        d[e.b as usize] = d[e.b as usize].min((e.laenge - z.s) * je);
        loop {
            let mut neu = false;
            for x in &n.kanten {
                for (a, b) in [(x.a, x.b), (x.b, x.a)] {
                    if d[a as usize] + x.kosten < d[b as usize] - 1e-9 {
                        d[b as usize] = d[a as usize] + x.kosten;
                        neu = true;
                    }
                }
            }
            if !neu {
                break;
            }
        }
        for (j, w) in n.ziele.iter().enumerate().skip(k).step_by(7) {
            let f = &n.kanten[w.kante as usize];
            let jf = f.kosten / f.laenge;
            let mut soll = (d[f.a as usize] + w.s * jf).min(d[f.b as usize] + (f.laenge - w.s) * jf);
            if w.kante == z.kante {
                soll = soll.min((w.s - z.s).abs() * jf);
            }
            match n.weg((z.kante, z.s), (w.kante, w.s), &mut q) {
                Some(r) => {
                    let ist = kosten(n, &r, z, w);
                    c.check(ist.is_some_and(|i| (i - soll).abs() < 1e-6 * soll.max(1.0)), || format!("der Weg zu Ziel {j} kostet {ist:?} statt {soll:.3}"));
                }
                None => {
                    c.check(soll == f64::INFINITY, || format!("kein Weg zu Ziel {j}, dabei kostet er {soll:.1}"));
                }
            }
        }
    }
    // broken files: cut off; a flipped byte never panics
    for k in 0..WEGE_BIN.len().min(400) {
        c.check(Netz::lesen(&WEGE_BIN[..k]).is_err(), || format!("{k} Bytes von wege.bin gelten"));
    }
    let mut b = WEGE_BIN.to_vec();
    for k in (0..b.len()).step_by(if c.quick { 2977 } else { 611 }) {
        b[k] ^= 0x91;
        if let Ok(n) = Netz::lesen(&b) {
            let z = n.ziele[k % n.ziele.len()];
            let _ = n.weg((z.kante, z.s), (n.ziele[0].kante, n.ziele[0].s), &mut Suche::default());
        }
        b[k] ^= 0x91;
    }
}

/// what a way costs from place z to place w: None when its pieces do not hang together
fn kosten(n: &Netz, r: &[Schritt], z: &Ziel, w: &Ziel) -> Option<f64> {
    let je = |k: u16| n.kanten[k as usize].kosten / n.kanten[k as usize].laenge;
    if r.first()?.kante != z.kante || r.last()?.kante != w.kante {
        return None;
    }
    if r.len() == 1 {
        return (r[0].vor == (w.s >= z.s)).then(|| (w.s - z.s).abs() * je(z.kante));
    }
    let mut summe = 0.0;
    let mut am: Option<u16> = None;
    for (i, s) in r.iter().enumerate() {
        let k = &n.kanten[s.kante as usize];
        let (a, b) = if s.vor { (k.a, k.b) } else { (k.b, k.a) };
        if am.is_some_and(|x| x != a) {
            return None;
        }
        am = Some(b);
        summe += if i == 0 {
            (if s.vor { k.laenge - z.s } else { z.s }) * je(s.kante)
        } else if i + 1 == r.len() {
            (if s.vor { w.s } else { k.laenge - w.s }) * je(s.kante)
        } else {
            k.kosten
        };
    }
    Some(summe)
}

fn kollision(c: &mut Ctx, n: &Netz) {
    let Some(dir) = crate::welt::ordner().filter(|d| plat::file_exists(&format!("{d}/stadt_zellen.txt")) == 1 || d.contains("stadt")) else {
        c.note("ohne die gebackene Stadt (--welt build/game2-stadt): die Wege nicht gegen ihre Kollision geprüft");
        return;
    };
    let w = match crate::welt::Welt::laden(&dir) {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    // the cells' collision, one after the other with what reaches into it from its neighbours
    let mut zellen: Vec<(i32, i32)> = w.koll.cells.iter().map(|z| (z.id.x, z.id.z)).collect();
    zellen.sort_unstable_by_key(|z| (z.1, z.0));
    let s = w.koll.cell_size;
    let welt = Filter::mask(EBENE_WELT);
    // (from over a kerb's height to the head: beside a kerb the feet stand next to it)
    let koerper = Shape::capsule(0.53, LEIB - 0.01);
    let mut im: Vec<physics::BodyId> = Vec::new();
    let (mut proben, mut meter, mut kanten) = (0u64, 0.0, 0u32);
    let schritt = if c.quick { 2.0 } else { 0.5 };
    let mut geladen: Vec<((i32, i32), Vec<physics::BodyId>)> = Vec::new();
    let mut sim = Simulation::new();
    for &(zx, zz) in &zellen {
        let nah = |q: &(i32, i32)| (q.0 - zx).abs() <= 1 && (q.1 - zz).abs() <= 1;
        geladen.retain(|g| {
            if nah(&g.0) {
                return true;
            }
            for b in &g.1 {
                sim.remove(*b);
            }
            false
        });
        for q in zellen.iter().filter(|q| nah(q)) {
            if geladen.iter().any(|g| g.0 == *q) {
                continue;
            }
            let p = format!("{}/{}", w.ordner("koll"), cell_path(game::cells::CellId::new(q.0, q.1)));
            let zelle = plat::read_file(&p).and_then(|b| {
                let l = b.len();
                let mut d = CellData::decode(&b).ok()?;
                d.meshes.clear();
                d.instances.clear();
                Cell::build(d, l).ok()
            });
            let Some(zelle) = zelle else {
                c.check(false, || format!("{p} lässt sich nicht lesen"));
                return;
            };
            let ids = zelle.bodies.iter().filter_map(|b| sim.add(RigidBody::fixed(b.shape.clone(), b.iso).with_layers(EBENE_WELT, u32::MAX)).ok()).collect();
            geladen.push((*q, ids));
        }
        let innen = |p: Vec3| anim::floor(p.x / s) as i32 == zx && anim::floor(p.z / s) as i32 == zz;
        let mut frei = |c: &mut Ctx, p: Vec3, was: &dyn Fn() -> String| {
            im.clear();
            sim.world().overlap(&koerper, &Iso::at(p + Vec3::new(0.0, 0.97, 0.0)), &welt, &mut im);
            c.check(im.is_empty(), || format!("{} bei {:.2} {:.2}: da steht etwas", was(), p.x, p.z));
        };
        let grund = |p: Vec3| sim.world().ray_cast(p + Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, -1.0, 0.0), 2.0, &welt).map(|h| h.1.point.y);
        for (i, k) in n.kanten.iter().enumerate() {
            let mut q = 0.0;
            while q <= k.laenge {
                let l = n.lage(i as u16, q);
                if innen(l.ort) {
                    proben += 1;
                    meter += schritt;
                    // the ground, not just at a kerb
                    if !(k.von..k.bis).any(|j| n.punkte[j as usize].marken & STUFE != 0 && (n.strecke[j as usize] - q).abs() < 0.3) {
                        let mut b = grund(l.ort);
                        let passt = |b: Option<f64>| b.is_some_and(|b| (b - l.ort.y).abs() <= 0.02);
                        // (where the way runs along right on a kerb's edge the ray may fall down beside it: the way's height 4 cm aside)
                        if !passt(b) && [(0.04, 0.0), (-0.04, 0.0), (0.0, 0.04), (0.0, -0.04)].iter().any(|d| passt(grund(l.ort + Vec3::new(d.0, 0.0, d.1)))) {
                            kanten += 1;
                            b = Some(l.ort.y);
                        }
                        c.check(passt(b), || format!("Weg {i}, {q:.1} m ({:.2} {:.2}): der Boden auf {b:?} statt {:.2}", l.ort.x, l.ort.z, l.ort.y));
                    }
                    frei(c, l.ort, &|| format!("Weg {i}, {q:.1} m"));
                    if l.frei > 0.05 {
                        for r in 0..8 {
                            let (a, b) = sincos(core::f64::consts::FRAC_PI_4 * r as f64);
                            // (beside the way the ground may rise with the hill)
                            frei(c, n.auf(l.ort.x + a * l.frei, l.ort.z + b * l.frei, l.hoch), &|| format!("Weg {i}, {q:.1} m, {:.2} m daneben", l.frei));
                        }
                    }
                }
                q += schritt;
            }
        }
        for (i, z) in n.ziele.iter().enumerate() {
            if !innen(z.ort) {
                continue;
            }
            let d = n.lage(z.kante, z.s).ort - z.ort;
            let m = (sqrt(d.x * d.x + d.z * d.z) / 0.25) as usize + 1;
            for t in 0..=m {
                frei(c, z.ort + d * (t as f64 / m as f64), &|| format!("Ziel {i} ({:?} {})", z.art, n.name(z)));
            }
            let b = grund(z.ort);
            c.check(b.is_some_and(|b| (b - z.ort.y).abs() <= 0.02), || format!("Ziel {i} ({:?}, {:.2} {:.2}): der Boden auf {b:?} statt {:.2}", z.art, z.ort.x, z.ort.z, z.ort.y));
        }
    }
    c.note(&format!("{} Zellen: {proben} Stellen der Wege ({:.1} km) frei und auf dem Boden, {kanten} davon genau auf einer Bordsteinkante", zellen.len(), meter / 1000.0));
}

/// the traffic of the long runs: a car along the market every 25 s, the tram every minute
fn verkehr(t: u64) -> Vec<Hindernis> {
    let mut v = Vec::new();
    for (jede, von, nach, tempo, halb, art) in [
        (1500u64, Vec3::new(-316.0, -0.15, -8.0), Vec3::new(-198.0, -0.15, -18.0), 6.0, [0.85, 2.1], Art::Verkehr),
        (3600, Vec3::new(-319.0, -0.15, -11.0), Vec3::new(-191.5, -0.15, -21.0), 5.0, [1.1, 4.5], Art::Bahn),
    ] {
        let l = (nach - von).length();
        let e = (nach - von) * (1.0 / l);
        let s = (t % jede) as f64 * DT * tempo - 12.0;
        if s < l {
            v.push(Hindernis { art, nr: 0, ort: von + e * s, gier: physics::math::atan2(-e.x, -e.z), halb, tempo: e * tempo });
        }
    }
    v
}

/// what is wrong with the people now: too near to each other, off their ground -> how near the nearest two are
fn pruefen(c: &mut Ctx, b: &Bude, wann: &str) -> f64 {
    let nah: Vec<(usize, Vec3)> = b.p.leute.iter().enumerate().filter(|(_, m)| draussen(m)).map(|(i, m)| (i, m.ort)).collect();
    let mut eng = f64::INFINITY;
    for (a, (i, p)) in nah.iter().enumerate() {
        for (j, q) in &nah[a + 1..] {
            let (dx, dz) = (q.x - p.x, q.z - p.z);
            let d2 = dx * dx + dz * dz;
            if d2 < eng * eng {
                eng = sqrt(d2);
            }
            // (who got nowhere for four seconds turns sideways past the other: QUETSCHE; `eng` says how near the nearest were)
            c.check(d2 > (QUETSCHE - 0.06) * (QUETSCHE - 0.06), || format!("{wann}: {i} und {j} {:.2} m voneinander bei {:.1} {:.1} ({:?}, {:?})", sqrt(d2), p.x, p.z, b.p.leute[*i].tun, b.p.leute[*j].tun));
        }
    }
    for &(i, p) in &nah {
        let m = &b.p.leute[i];
        c.check(b.p.luft(m) > -0.12, || format!("{wann}: {i} ist {:.2} m neben seinem Weg, bei {:.1} {:.1} ({:?})", -b.p.luft(m), p.x, p.z, m.tun));
    }
    for (i, m) in b.p.leute.iter().enumerate() {
        let y = b.p.netz.gelaende.as_ref().map_or(m.ort.y, |g| g.ueber(m.ort));
        c.check(m.ort.is_finite() && y > -0.2 && y < 0.7, || format!("{wann}: {i} bei {:?}", m.ort));
    }
    eng
}

fn lauf(c: &mut Ctx, netz: &Arc<Netz>) {
    let ganz = crate::flag("--ganz");
    let takte = if ganz { 20 * 3600 } else if c.quick { 1800 } else { 2 * 3600 };
    for (phase, name) in [(Phase::Morgen, "Morgen"), (Phase::Abend, "Abend")] {
        if phase == Phase::Abend && c.quick {
            break;
        }
        let mut b = Bude::neu(netz, ZAHL, MARKT, phase);
        let mut eng = f64::INFINITY;
        let mut zeiten: Vec<u64> = Vec::new();
        let mut an = vec![0u32; ZAHL];
        let mut war: Vec<Tun> = b.p.leute.iter().map(|m| m.tun).collect();
        let mut seit = vec![0u64; ZAHL];
        let mut lange = (0u64, 0usize);
        let (mut am_wagen, mut sprung) = (f64::INFINITY, 0.0f64);
        let (mut murmelt, mut gehoert) = (0u32, 0u32);
        let (mut ziel, mut los, mut soll) = (vec![u16::MAX; ZAHL], vec![0u64; ZAHL], vec![0.0f64; ZAHL]);
        let (mut anders, mut spaet) = (0u32, 0.0f64);
        // (where they turned around, in squares of three metres)
        let mut stellen: Vec<((i32, i32), u32)> = Vec::new();
        let mut stand: Option<Vec<u8>> = None;
        let mut mitte = 0;
        for t in 0..takte {
            let wagen = verkehr(t);
            let vorher: Vec<(bool, Vec3)> = b.p.leute.iter().map(|m| (draussen(m), m.ort)).collect();
            let t0 = plat::time_us();
            b.tick(&wagen);
            let d = plat::time_us() - t0;
            // (nobody jumps: at a run 4 m/s are 7 cm a tick)
            for (i, (m, v)) in b.p.leute.iter().zip(&vorher).enumerate().filter(|(_, (m, v))| v.0 && draussen(m)) {
                let weit = (m.ort - v.1).length();
                sprung = sprung.max(weit);
                c.check(weit < 0.2, || format!("{name}, Takt {t}: {i} springt {weit:.2} m, bei {:.1} {:.1} ({:?})", m.ort.x, m.ort.z, m.tun));
            }
            zeiten.push(d);
            for (i, m) in b.p.leute.iter().enumerate() {
                if matches!((war[i], m.tun), (Tun::Geht | Tun::An, Tun::Steht { .. } | Tun::Hinein { .. } | Tun::Drin { .. })) {
                    an[i] += 1;
                }
                // (how long its way takes at its own pace; with another place in mind it begins anew)
                if matches!(m.tun, Tun::Geht) && (!matches!(war[i], Tun::Geht) || ziel[i] != m.ziel) {
                    if matches!(war[i], Tun::Geht) && ziel[i] != u16::MAX {
                        anders += 1;
                        let q = (anim::floor(m.ort.x / 3.0) as i32, anim::floor(m.ort.z / 3.0) as i32);
                        match stellen.iter_mut().find(|s| s.0 == q) {
                            Some(s) => s.1 += 1,
                            None => stellen.push((q, 1)),
                        }
                    }
                    ziel[i] = m.ziel;
                    los[i] = t;
                    soll[i] = m.route.iter().map(|s| netz.kanten[s.kante as usize].laenge).sum::<f64>() / m.wer.tempo;
                }
                if matches!(m.tun, Tun::Geht) && t % 60 == 0 {
                    let s = (t - los[i]) as f64 / 60.0;
                    spaet = spaet.max(s - soll[i]);
                    c.check(s < soll[i] * 1.4 + 60.0, || format!("{name}, Takt {t}: {i} geht seit {s:.0} s einen Weg von {:.0} s, bei {:.1} {:.1} (Weg {} von {}, {:?} bei {:.1} m, Luft {:.2}, fest {}, wartet {})", soll[i], m.ort.x, m.ort.z, m.k, m.route.len(), m.route.get(m.k as usize), m.s, b.p.luft(m), m.fest, m.wartet));
                }
                if m.tun != war[i] {
                    seit[i] = t;
                    war[i] = m.tun;
                } else if matches!(m.tun, Tun::Geht | Tun::An | Tun::Los) && t - seit[i] > lange.0 {
                    lange = (t - seit[i], i);
                }
            }
            // (they appear out of nothing in the street to the west: who stood there has a moment)
            for h in wagen.iter().filter(|h| h.ort.x > -322.0) {
                for (i, m) in b.p.leute.iter().enumerate().filter(|(_, m)| draussen(m)) {
                    let a = h.abstand(m.ort);
                    am_wagen = am_wagen.min(a);
                    c.check(a >= LEIB - 0.1, || format!("{name}, Takt {t}: {i} im Wagen ({a:.2} m, {:?}, bei {:.1} {:.1})", m.tun, m.ort.x, m.ort.z));
                }
            }
            // (the town's first second: who begins somewhere is not asked who stands there)
            if t % 300 == 299 {
                let mut laute: Vec<Dauerlaut> = Vec::new();
                b.p.dauerlaute(&mut laute);
                gehoert += 1;
                murmelt += !laute.is_empty() as u32;
                c.check(laute.iter().all(|l| l.ort.is_finite()), || format!("{name}, Takt {t}: ein Laut im Nichts"));
                let mut ids: Vec<u64> = laute.iter().map(|l| l.id).collect();
                ids.sort_unstable();
                ids.dedup();
                c.check(ids.len() == laute.len(), || format!("{name}, Takt {t}: zwei Laute mit einer Nummer"));
            }
            if t % 30 == 0 && t >= 60 {
                eng = eng.min(pruefen(c, &b, &format!("{name}, Takt {t}")));
            }
            if t == takte / 2 {
                let mut w = game::save::SaveBuilder::new(*b"TEST", 1);
                w.section(Passanten::TAG, Passanten::VERSION, |w| b.p.schreiben(w));
                stand = Some(w.finish());
                mitte = t + 1;
            }
        }
        zeiten.sort_unstable();
        let zahl = |f: &dyn Fn(&game2_core::passanten::Passant) -> bool| b.p.leute.iter().filter(|m| f(m)).count();
        let markt = zahl(&|m| !matches!(m.tun, Tun::Drin { .. }) && (m.ort - MARKT).length() < 62.0);
        let (nah, stehen) = (zahl(&|m| draussen(m)), zahl(&|m| matches!(m.tun, Tun::Steht { .. })));
        let reden = zahl(&|m| matches!(m.tun, Tun::Steht { haltung: Haltung::Redet, .. }));
        let drin = zahl(&|m| matches!(m.tun, Tun::Drin { .. }));
        let angekommen: u32 = an.iter().sum();
        c.note(&format!("{name}, {} s: auf dem Markt {markt}, nah {nah}, stehen {stehen} (reden {reden}), in Häusern {drin}, {angekommen} Ankünfte, am längsten unterwegs {:.0} s, höchstens {spaet:.0} s später als ihr Weg lang ist, {anders} Mal umgekehrt, am nächsten {eng:.2} m, einem Wagen {am_wagen:.2} m, in einem Takt höchstens {:.0} cm weit; je Takt {} µs (Median; 99 von 100 unter {} µs)",
            takte / 60, lange.0 as f64 / 60.0, sprung * 100.0, zeiten[zeiten.len() / 2], zeiten[zeiten.len() * 99 / 100]));
        stellen.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        c.note(&format!("{name}: umgekehrt am häufigsten bei {}", stellen.iter().take(8).map(|s| format!("{} {} ({})", s.0.0 * 3 + 1, s.0.1 * 3 + 1, s.1)).collect::<Vec<_>>().join(", ")));
        // (the longest way through the town is 1.7 km: half an hour for nobody)
        c.check(lange.0 < 45 * 3600 / 2, || format!("{name}: {} ist seit {} s unterwegs", lange.1, lange.0 / 60));
        if ganz {
            let ohne = an.iter().filter(|a| **a == 0).count();
            // (some have the farthest ways, or sit at home all that time)
            c.check(ohne <= 9, || format!("{name}: {ohne} Leute kamen in 20 Minuten nirgends an"));
        }
        c.check(markt >= (if phase == Phase::Morgen { 45 } else { 15 }) * ZAHL / 900, || format!("{name}: nur {markt} Leute auf dem Markt"));
        c.check(markt <= 130, || format!("{name}: {markt} Leute auf dem Markt"));
        c.check(murmelt * 2 >= gehoert, || format!("{name}: nur {murmelt} von {gehoert} Mal murmelt jemand"));
        let summe = b.summe();
        c.note(&format!("passanten {name} checksum={summe:016x}"));
        // the save of the middle laid over a game that began otherwise and played on: the same end
        let Some(st) = stand else { continue };
        let mut d = Bude::neu(netz, ZAHL, MARKT, if phase == Phase::Morgen { Phase::Abend } else { Phase::Morgen });
        for _ in 0..100 {
            d.tick(&[]);
        }
        let gelesen = game::save::SaveFile::parse(&st, *b"TEST").ok().and_then(|f| {
            let s = f.section(Passanten::TAG)?;
            let mut r = s.reader();
            let g = Passanten::lesen(&mut r, s.version).ok()?;
            r.end().ok()?;
            Some(g)
        });
        c.check(gelesen.is_some(), || format!("{name}: der Stand lässt sich nicht lesen"));
        if let Some(g) = gelesen {
            d.p.uebernehmen(g, &mut Hand { sim: &mut d.sim, dinge: &mut d.dinge, laute: &mut d.laute });
            d.takt = mitte;
            while d.takt < takte {
                d.tick(&verkehr(d.takt));
            }
            let anders = || (0..b.p.leute.len()).find(|&i| b.p.leute[i] != d.p.leute[i]).map(|i| format!("{i}: {:?} / {:?}", b.p.leute[i], d.p.leute[i]));
            c.check(d.summe() == summe, || format!("{name}: aus dem Stand der Mitte weiter: {:016x} statt {summe:016x}, {:?}", d.summe(), anders()));
        }
    }
}

/// (g2fix) how fast the people get along their ways at every distance from the focus: per band (0-30, 30-80, 80-150 m, beyond)
/// the way gone along their routes and over the ground per tick, against what their own pace gives; ticks in which one waits
/// for the traffic or turns to another way do not count.  `still`: the share of ticks in which a walker does not get on (less
/// than a quarter of its pace), `sprung`: the longest tick against its pace
fn tempo(c: &mut Ctx, netz: &Arc<Netz>) {
    const BAENDER: [f64; 4] = [30.0, 80.0, 150.0, f64::INFINITY];
    let takte = if c.quick { 1800 } else { 3 * 3600 };
    let mut b = Bude::neu(netz, ZAHL, MARKT, Phase::Morgen);
    // per band: along the route, over the ground, the pace's, samples, still, the longest step against the pace
    let mut summe = [[0.0f64; 4]; 4];
    let (mut still, mut sprung) = ([0u64; 4], [0.0f64; 4]);
    let stelle = |m: &game2_core::passanten::Passant| -> f64 {
        let mut r = 0.0;
        for (j, st) in m.route.iter().enumerate().take(m.k as usize + 1) {
            let l = netz.kanten[st.kante as usize].laenge;
            r += if j < m.k as usize { l } else if st.vor { m.s } else { l - m.s };
        }
        r
    };
    let mut vorher: Vec<Option<(f64, Vec3, u16, usize)>> = vec![None; b.p.leute.len()];
    // (near the focus: how long each has not got on in all, where and why the last time)
    let mut fest: Vec<(u32, String)> = vec![(0, String::new()); b.p.leute.len()];
    for t in 0..takte {
        b.tick(&[]);
        for (i, m) in b.p.leute.iter().enumerate() {
            let jetzt = (m.tun == Tun::Geht).then(|| (stelle(m), m.ort, m.ziel, m.route.len()));
            if let (Some(a), Some(z)) = (vorher[i], jetzt) {
                if t > 600 && a.2 == z.2 && a.3 == z.3 && m.wartet == 0 {
                    let (dx, dz) = (m.ort.x - MARKT.x, m.ort.z - MARKT.z);
                    let d = sqrt(dx * dx + dz * dz);
                    let k = BAENDER.iter().position(|r| d < *r).unwrap_or(3);
                    let schritt = m.wer.tempo * DT;
                    let (gx, gz) = (z.1.x - a.1.x, z.1.z - a.1.z);
                    let grund = sqrt(gx * gx + gz * gz);
                    for (s, v) in summe[k].iter_mut().zip([z.0 - a.0, grund, schritt, 1.0]) {
                        *s += v;
                    }
                    still[k] += (grund < 0.25 * schritt) as u64;
                    if k == 0 && grund < 0.25 * schritt {
                        fest[i].0 += 1;
                        if fest[i].0 % 120 == 60 {
                            fest[i].1 = format!("{i} bei ({:.1}, {:.1}): {}", m.ort.x, m.ort.z, b.p.steht_weil(i, &[]));
                        }
                    }
                    sprung[k] = sprung[k].max(grund / schritt);
                }
            }
            vorher[i] = jetzt;
        }
    }
    let namen = ["0-30 m", "30-80 m", "80-150 m", "150 m und weiter"];
    let zeilen: Vec<String> = (0..4)
        .map(|k| {
            let s = &summe[k];
            format!("{}: entlang {:.3}, über Grund {:.3}, still {:.1} %, längster Schritt {:.1} ({:.0} Proben)", namen[k], s[0] / s[2].max(1e-9), s[1] / s[2].max(1e-9), 100.0 * still[k] as f64 / s[3].max(1.0), sprung[k], s[3])
        })
        .collect();
    c.note(&format!("Tempo der Gehenden gegen ihr eigenes, {} s am Markt: {}", takte / 60, zeilen.join("; ")));
    fest.sort_by_key(|f| core::cmp::Reverse(f.0));
    // (between the stalls they squeeze past each other or turn back after some seconds; nobody leans against a stall for a minute)
    c.check(fest[0].0 < 30 * 60, || format!("jemand kommt am Markt {:.0} s nicht weiter: {}", fest[0].0 as f64 * DT, fest[0].1));
    c.note(&format!("am Markt kommen am längsten nicht weiter: {}", fest.iter().take(4).map(|f| format!("{:.0} s {}", f.0 as f64 * DT, f.1)).collect::<Vec<_>>().join("; ")));
    // (as fast over the ground at every distance as near the focus; far away nobody stands still between its steps, nobody leaps)
    let grund = |k: usize| summe[k][1] / summe[k][2].max(1e-9);
    for k in 1..4 {
        c.check((grund(k) - grund(0)).abs() <= 0.02 * grund(0), || format!("Tempo {}: über Grund {:.3} gegen {:.3} nah", namen[k], grund(k), grund(0)));
    }
    c.check((still[3] as f64) < 0.002 * summe[3][3], || format!("Tempo {}: {:.1} % der Takte still", namen[3], 100.0 * still[3] as f64 / summe[3][3].max(1.0)));
    c.check(sprung[3] <= 1.001, || format!("Tempo {}: ein Schritt {:.2} mal so weit wie sein Tempo", namen[3], sprung[3]));
}

/// the player's capsule in the people's world, walked by lib/physics' controller as the game does
struct Laeufer {
    ctl: CharacterController,
    st: CharacterState,
}

impl Laeufer {
    fn neu(p: Vec3) -> Laeufer {
        Laeufer { ctl: CharacterController::new(figur_params()), st: CharacterState::new(p) }
    }
    fn tick(&mut self, b: &mut Bude, wish: Vec3, run: bool) {
        let (st, _) = self.ctl.step(&self.st, b.sim.world(), &Filter::mask(EBENE_WELT | EBENE_LEUTE), &CharacterInput { wish, run, jump: false, crouch: false }, DT);
        self.st = st;
        b.figur = Some((st.position, st.velocity));
        b.fokus = st.position;
        b.tick(&[]);
        b.sim.step(DT);
    }
}

/// the ground everywhere, `flach` over the flat plan
fn boden(b: &mut Bude, flach: f64) {
    if let Some(g) = b.p.netz.gelaende.clone() {
        game2_core::welt::gelaende_boden(&mut b.sim, &g, flach);
    }
}

fn spieler(c: &mut Ctx, netz: &Arc<Netz>) {
    // across the market and back, walking and running, through everybody
    for (run, soll) in [(false, 1.5), (true, 4.5)] {
        let mut b = Bude::neu(netz, ZAHL, MARKT, Phase::Morgen);
        boden(&mut b, -0.15);
        let mut l = Laeufer::neu(Vec3::new(-300.0, -0.15, -10.0));
        for _ in 0..600 {
            l.tick(&mut b, Vec3::ZERO, false);
        }
        let mut weg = 0.0;
        let (mut steht, mut laengst) = (0u32, 0u32);
        let takte = if run { 1800 } else { 4800 };
        for t in 0..takte {
            let hin = (t / (if run { 900 } else { 2400 })) % 2 == 0;
            // (a slalom, so that it meets many; the fountain and the monument are not there: only people can hold it)
            let z = -16.0 + 14.0 * sincos(t as f64 * 0.004).0;
            let w = Vec3::new(if hin { 1.0 } else { -1.0 }, 0.0, ((z - l.st.position.z) * 0.3).clamp(-1.0, 1.0)).normalize_or_zero();
            let vorher = l.st.position;
            l.tick(&mut b, w, run);
            let d = (l.st.position - vorher).length();
            weg += d;
            if d < 0.2 * soll * DT {
                steht += 1;
                laengst = laengst.max(steht);
            } else {
                steht = 0;
            }
        }
        let schnitt = weg / (takte as f64 * DT);
        c.note(&format!("der Spieler {} durch den Markt: {schnitt:.2} m/s im Mittel, am längsten {laengst} Takte aufgehalten", if run { "läuft" } else { "geht" }));
        c.check(schnitt > 0.8 * soll, || format!("der Spieler kommt nur mit {schnitt:.2} m/s durch die Leute"));
        c.check(laengst < 60, || format!("der Spieler steckte {laengst} Takte lang fest"));
    }
    // standing still: nobody moves the player, nobody stands in him
    let mut b = Bude::neu(netz, ZAHL, MARKT, Phase::Morgen);
    boden(&mut b, -0.15);
    let mut l = Laeufer::neu(Vec3::new(-255.0, -0.15, -22.0));
    for _ in 0..120 {
        l.tick(&mut b, Vec3::ZERO, false);
    }
    let (da, mut nah) = (l.st.position, f64::INFINITY);
    for _ in 0..if c.quick { 900 } else { 3600 } {
        l.tick(&mut b, Vec3::ZERO, false);
        for m in b.p.leute.iter().filter(|m| draussen(m)) {
            nah = nah.min((m.ort - l.st.position).length());
        }
    }
    c.check((l.st.position - da).length() < 0.02, || format!("die Leute schoben den Spieler um {:.3} m", (l.st.position - da).length()));
    c.check(nah > 0.5, || format!("jemand stand {nah:.2} m vom Spieler"));
    c.note(&format!("der Spieler steht eine Minute auf dem Markt: niemand näher als {nah:.2} m"));
    // a ring of people around the player, on a square, on a narrow pavement, in front of a shop door: out in eight directions
    // (nothing but people there: the ground is the ways' alone, so whom the ways leave no room cannot give way)
    for art in ["Platz", "Gehweg", "Tür"] {
        let mitte = match art {
            "Platz" => Some(Vec3::new(MARKT.x, -0.15, MARKT.z)),
            "Gehweg" => netz.kanten.iter().find(|k| k.art == Wegart::Gehweg && k.laenge > 5.0 && netz.punkte[k.von as usize].frei > 0.2 && netz.punkte[k.von as usize].frei < 0.6).map(|k| netz.punkte[k.von as usize].ort).map(|p| netz.auf(p.x, p.z, p.y)),
            _ => netz.ziele.iter().find(|z| z.art == Zielart::Ladentuer && (z.ort - MARKT).length() < 80.0).map(|z| z.ort),
        };
        let Some(mitte) = mitte else {
            c.check(false, || format!("kein Ort für den Ring: {art}"));
            continue;
        };
        for r in 0..8 {
            let mut b = Bude::neu(netz, 8, mitte, Phase::Morgen);
            boden(&mut b, netz.gelaende.as_ref().map_or(0.0, |g| g.ueber(mitte)));
            let (k, s) = naechster_weg(netz, mitte);
            for (i, m) in b.p.leute.iter_mut().enumerate() {
                let (a, q) = sincos(core::f64::consts::FRAC_PI_4 * (i as f64 + 0.5));
                m.ort = mitte + Vec3::new(a * 0.75, 0.0, q * 0.75);
                m.tun = Tun::Geht;
                m.route = vec![Schritt { kante: k, vor: true }];
                (m.k, m.s) = (0, s);
                m.ziel = netz.ziele.iter().position(|z| z.kante == k).unwrap_or(0) as u16;
            }
            let mut l = Laeufer::neu(mitte);
            let (a, q) = sincos(core::f64::consts::FRAC_PI_4 * r as f64);
            let mut raus = None;
            for t in 0..600 {
                l.tick(&mut b, Vec3::new(a, 0.0, q), false);
                if (l.st.position - mitte).length() > 2.5 {
                    raus = Some(t);
                    break;
                }
            }
            c.check(raus.is_some(), || format!("der Ring von Leuten hält den Spieler ({art}, Richtung {r}): nach 10 s {:.2} m weit", (l.st.position - mitte).length()));
        }
    }
}

/// the same with walls, in the game itself (the replica around the workshop): the player before the workshop's door, in its
/// opening and at the wall beside it, five people close around him; out along the pavement both ways and onto the market
fn eingekreist(c: &mut Ctx, netz: &Arc<Netz>) {
    for (wo, x, z) in [("vor der Tür", 4.15, 0.95), ("in der Tür", 4.15, 0.2), ("an der Wand", 6.6, 0.45)] {
        for (wohin, dx, dz) in [("zum Markt", 0.0, 1.0), ("nach links", -1.0, 0.35), ("nach rechts", 1.0, 0.35)] {
            let mut s = match crate::t_spiel::nachbau_spiel() {
                Ok(s) => s,
                Err(e) => {
                    c.check(false, || e);
                    return;
                }
            };
            s.tuer.aufgeschlossen = true;
            s.tuer.offen = true;
            s.beleben();
            for _ in 0..90 {
                s.tick(&Eingabe::default());
            }
            let w = s.orte.werkstatt;
            let hier = w.welt(Vec3::new(x, 0.3, z));
            s.figur = CharacterState::new(hier);
            for _ in 0..30 {
                s.tick(&Eingabe::default());
            }
            let hier = s.ort();
            let (k, weit) = naechster_weg(netz, hier);
            if let Some(l) = s.leben.as_mut() {
                for (i, m) in l.passanten.leute.iter_mut().take(5).enumerate() {
                    let (a, b) = sincos(core::f64::consts::PI * (i as f64 / 4.0 - 0.5) * 0.9);
                    let p = w.welt(w.haus(hier) + Vec3::new(a * 0.6, 0.0, b * 0.6));
                    m.ort = Vec3::new(p.x, 0.0, p.z);
                    m.tun = Tun::Geht;
                    m.route = vec![Schritt { kante: k, vor: true }];
                    (m.k, m.s, m.nah) = (0, weit, true);
                    m.ziel = netz.ziele.iter().position(|z| z.kante == k).unwrap_or(0) as u16;
                }
            }
            let d = w.welt(Vec3::new(dx, 0.0, dz)) - w.welt(Vec3::ZERO);
            s.kamera.yaw = physics::math::atan2(-d.x, -d.z);
            let mut raus = false;
            for _ in 0..420 {
                s.tick(&Eingabe { vor: 1.0, ..Eingabe::default() });
                let q = s.ort() - hier;
                if q.x * q.x + q.z * q.z > 3.0 * 3.0 {
                    raus = true;
                    break;
                }
            }
            c.check(raus, || format!("{wo} eingekreist, {wohin}: nach 7 s erst {:.2} m weit", (s.ort() - hier).length()));
        }
    }
}

/// the way nearest to a point (its middle line) and how far along it
fn naechster_weg(n: &Netz, p: Vec3) -> (u16, f64) {
    let mut best = (f64::INFINITY, 0u16, 0.0);
    for (i, k) in n.kanten.iter().enumerate() {
        let (s, d, _, _) = n.naechste(i as u16, p, k.von, k.bis);
        if d < best.0 {
            best = (d, i as u16, s);
        }
    }
    (best.1, best.2)
}

fn wagen(c: &mut Ctx, netz: &Arc<Netz>) {
    // cars on straight lines across the market and through lanes, a tram on the rails: one after the other, none brakes (the
    // traffic's own cars do; here the people have to do it)
    let linien: [(&str, Vec3, Vec3, f64, [f64; 2]); 6] = [
        ("Markt längs", Vec3::new(-316.0, -0.15, -8.0), Vec3::new(-198.0, -0.15, -18.0), 6.0, [0.85, 2.1]),
        ("Markt schnell", Vec3::new(-316.0, -0.15, -2.0), Vec3::new(-200.0, -0.15, -11.7), 11.0, [0.85, 2.1]),
        ("Markt quer", Vec3::new(-243.0, -0.15, 12.0), Vec3::new(-284.0, -0.15, -37.0), 5.0, [0.85, 2.1]),
        ("Bahn", Vec3::new(-319.0, -0.15, -11.0), Vec3::new(-191.5, -0.15, -21.0), 5.0, [1.1, 4.5]),
        ("Hafnergasse", Vec3::new(-302.0, 0.0, 11.0), Vec3::new(-311.0, 0.0, 43.0), 3.0, [0.8, 2.1]),
        ("Kirchgasse", Vec3::new(-203.5, 0.0, -38.0), Vec3::new(-195.0, 0.0, -78.0), 3.0, [0.8, 2.1]),
    ];
    for (name, von, nach, tempo, halb) in linien {
        let mut b = Bude::neu(netz, ZAHL, (von + nach) * 0.5, Phase::Morgen);
        for _ in 0..300 {
            b.tick(&[]);
        }
        let l = (nach - von).length();
        let e = (nach - von) * (1.0 / l);
        let gier = physics::math::atan2(-e.x, -e.z);
        let (mut treffer, mut nah, mut knapp) = (0u32, f64::INFINITY, 0u32);
        for _ in 0..if c.quick { 2 } else { 6 } {
            let mut s = -12.0;
            while s < l {
                s += tempo * DT;
                let h = Hindernis { art: if halb[1] > 3.0 { Art::Bahn } else { Art::Verkehr }, nr: 0, ort: b.p.netz.gelaende.as_ref().map_or(von + e * s, |g| g.welt(von + e * s)), gier, halb, tempo: e * tempo };
                b.tick(&[h]);
                // (it appears out of nothing: who stood there has a moment)
                if s < -6.0 {
                    continue;
                }
                for m in b.p.leute.iter().filter(|m| draussen(m)) {
                    let a = h.abstand(m.ort);
                    nah = nah.min(a);
                    if a < LEIB - 0.1 {
                        treffer += 1;
                    }
                    if a < 0.5 {
                        knapp += 1;
                    }
                }
            }
            for _ in 0..240 {
                b.tick(&[]);
            }
        }
        c.note(&format!("{name}: {tempo} m/s, am nächsten {nah:.2} m, {knapp} Takte näher als 0,5 m, {treffer} Berührungen"));
        c.check(treffer == 0, || format!("{name}: der Wagen berührt Leute ({treffer} Takte, {nah:.2} m)"));
    }
}

/// a tram that stops at the market and at the station in turns: people get in, others get out somewhere else
fn bahn(c: &mut Ctx, netz: &Arc<Netz>) {
    let halte = |name: &str| netz.ziele.iter().find(|z| z.art == Zielart::Haltestelle && netz.name(z) == name).map(|z| z.tuer);
    let (Some(a), Some(b)) = (halte("Markt"), halte("Bahnhof")) else {
        c.check(false, || String::from("die Haltestellen Markt und Bahnhof"));
        return;
    };
    // ((g2fix) the town of before, 900: with the 450 of now one or two wait at the market's stop in those two minutes, too few to see
    // the getting in and out)
    let mut s = Bude::neu(netz, 900, a, Phase::Morgen);
    let (mut ein, mut aus) = (0u32, 0u32);
    let mut war: Vec<Tun> = s.p.leute.iter().map(|m| m.tun).collect();
    for t in 0..if c.quick { 7200u32 } else { 14400 } {
        // (half a minute at each, then it is gone for a while)
        let (wo, weg) = if t / 1800 % 2 == 0 { (a, t % 1800 > 1200) } else { (b, t % 1800 > 1200) };
        let h = Hindernis { art: Art::Bahn, nr: 0, ort: wo, gier: 1.5, halb: [1.1, 5.0], tempo: if weg { Vec3::new(5.0, 0.0, 0.0) } else { Vec3::ZERO } };
        s.tick(&if weg { vec![] } else { vec![h] });
        for (i, m) in s.p.leute.iter().enumerate() {
            let am_halt = netz.ziele[m.ziel as usize].art == Zielart::Haltestelle;
            match (war[i], m.tun) {
                (Tun::Ein, Tun::Hinein { .. }) => ein += 1,
                (Tun::Drin { .. }, Tun::Heraus { .. }) if am_halt => aus += 1,
                _ => {}
            }
            war[i] = m.tun;
            // (it appears out of nothing: who crossed the rails there has a moment)
            if !weg && t % 1800 > 45 && draussen(m) {
                c.check(h.abstand(m.ort) > LEIB - 0.1, || format!("Takt {t}: {i} steckt in der Bahn ({:?})", m.tun));
            }
        }
        if t % 60 == 0 && t > 60 {
            pruefen(c, &s, &format!("Bahn, Takt {t}"));
        }
    }
    c.note(&format!("eine Bahn am Markt und am Bahnhof: {ein} steigen ein, {aus} aus"));
    c.check(ein >= 3, || format!("nur {ein} steigen ein"));
    c.check(c.quick || aus >= 1, || format!("{aus} steigen aus"));
}

fn stand(c: &mut Ctx) {
    // a save of a game with the town's life is read by one with it and by one without it
    let spiele = (crate::t_spiel::nachbau_spiel(), crate::t_spiel::nachbau_spiel());
    let (Ok(mut a), Ok(mut b)) = spiele else {
        c.check(false, || String::from("der Nachbau"));
        return;
    };
    a.beleben();
    for _ in 0..200 {
        a.tick(&Eingabe::default());
    }
    let bytes = game2_core::speicher::speichern(&a);
    c.check(game2_core::speicher::laden(&mut b, &bytes).is_ok(), || String::from("ein Spiel ohne Leben liest den Stand nicht"));
    b.beleben();
    c.check(game2_core::speicher::laden(&mut b, &bytes).is_ok(), || String::from("ein Spiel mit Leben liest den Stand nicht"));
    c.check(game2_core::speicher::speichern(&b) == bytes, || String::from("speichern, laden, speichern: andere Bytes"));
    // played on: the same state
    for t in 0..200 {
        a.tick(&Eingabe::default());
        b.tick(&Eingabe::default());
        let (Some(p), Some(q)) = (a.leben.as_ref(), b.leben.as_ref()) else { return };
        // (what of it is not the same first)
        if let Some(i) = (0..p.passanten.leute.len()).find(|&i| p.passanten.leute[i] != q.passanten.leute[i]) {
            c.check(false, || format!("aus dem Stand weiter, Takt {t}: {i} ist nicht derselbe: {:?} / {:?}", p.passanten.leute[i], q.passanten.leute[i]));
            break;
        }
    }
    // (the uncle's car settles on its springs: a save holds its place, not the solver's state, as since wave 4)
    let auto = match (a.sim.iso(a.wagen.koerper), b.sim.iso(b.wagen.koerper)) {
        (Some(p), Some(q)) => (p.pos - q.pos).length(),
        _ => f64::INFINITY,
    };
    c.check(auto < 1e-4 && a.figur == b.figur && a.takt == b.takt, || format!("aus dem Stand weiter: ein anderes Spiel (der Wagen {auto:e} m daneben, die Figur {:?} / {:?})", a.figur, b.figur));
    c.note(&format!("ein Stand mit Leuten: {} Bytes", bytes.len()));
    // a press of "use" on a passer-by: it turns, greets, says a line
    let Some(l) = a.leben.as_ref() else { return };
    let i = l.passanten.leute.iter().position(|m| m.nah && matches!(m.tun, Tun::Geht)).unwrap_or(0);
    a.benutzen(&format!("passant:{i}"));
    c.check(a.meldung.as_ref().is_some_and(|m| m.text.starts_with('„')), || format!("ein Gruß gibt {:?}", a.meldung));
    a.tick(&Eingabe::default());
    c.check(a.laute.iter().any(|l| l.art == game2_core::umfeld::LautArt::Gruss), || String::from("ein Gruß ist nicht zu hören"));
    // the two of the story stand where they stood
    c.check(a.leute.len() == 2 && a.leute.iter().zip(&a.orte.leute).all(|(l, o)| l.ort == o.ort.ort), || String::from("Lindner und Hagedorn sind nicht an ihrem Platz"));
}

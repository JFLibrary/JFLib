// t_boden -- (2026-12-15, the user fell through the market) game2 --test boden: there is a floor everywhere one can walk.
//
//   strahlen    a ray down every half metre over the quarter (orte.jfs: grenze): the first hit from above is never missing and
//               never lies deeper than the ground plate
//   stehen      the figure set down every 3 m where it has room: after a second it stands within 40 cm of where it was set (it
//               fell through a floor that rays from above still hit)
//   ladeschirm  the loading screen's way with a GPU offscreen: from nothing until Szene::geladen says the game may begin; its bar
//               never goes back, and it ends by itself
//   ueberall    (foundation round, S35) the whole world, wherever there is a block of it: a ray down every two metres and right
//               beside the blocks' borders; where the land in the blocks is the valley's (tal.rs), the valley carries
//   fenster     the same world as the window loads it (on threads): begun while nothing is in yet, while some blocks are, when all
//               are: once the game may tick, every block of the town has its collision, and it keeps it wherever one goes

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::cells::CellId;
use game2_core::inhalt::Inhalt;
use game2_core::orte::Orte;
use game2_core::spiel::Spiel;
use game2_core::tal;
use game2_core::welt::{Zellkoerper, EBENE_AUTO, EBENE_LEUTE, EBENE_TUER, EBENE_WELT};
use physics::{CharacterInput, CharacterState, Filter, Vec3};

use crate::szene::Szene;
use crate::Ctx;

/// the world of the tests (the quarter unless --welt says otherwise) and, where it is baked, the whole town: a fault that only the
/// town has reached the user once (15.12.2026)
pub fn run(c: &mut Ctx) {
    let mut orte: Vec<String> = crate::welt::ordner().into_iter().collect();
    if crate::arg("--welt").is_none() {
        orte.extend(crate::welt::stadt().filter(|s| !orte.contains(s)));
    }
    if orte.is_empty() {
        return c.skip("keine gebackene Welt (python apps/game2/tools/welt.py)");
    }
    for d in orte {
        match crate::welt::Welt::laden(&d) {
            Ok(w) => {
                c.note(&d);
                eine(c, Arc::new(w));
            }
            Err(e) => {
                c.check(false, || e);
            }
        }
    }
}

fn eine(c: &mut Ctx, welt: Arc<crate::welt::Welt>) {
    let s = match crate::t_spiel::welt_spiel(&welt) {
        Ok((s, _)) => s,
        Err(e) => {
            c.check(false, || e.clone());
            return;
        }
    };
    let [x0, z0, x1, z1] = s.orte.grenze;
    let f = Filter::mask(EBENE_WELT);
    let boden = |x: f64, z: f64| s.sim.world().ray_cast(Vec3::new(x, 60.0, z), Vec3::new(0.0, -1.0, 0.0), 200.0, &f).map(|(_, h)| h.point.y);
    let (mut n, mut ohne, mut tief) = (0u32, Vec::new(), Vec::new());
    let mut z = z0 + 0.25;
    while z < z1 {
        let mut x = x0 + 0.25;
        while x < x1 {
            n += 1;
            match boden(x, z) {
                None => ohne.push((x, z)),
                Some(y) if y - s.orte.gelaende.hoehe(x, z) < -0.35 => tief.push((x, z, y)),
                _ => {}
            }
            x += 0.5;
        }
        z += 0.5;
    }
    c.note(&format!("{n} Strahlen über {x0:.0}, {z0:.0} bis {x1:.0}, {z1:.0}: {} ohne Boden, {} zu tief", ohne.len(), tief.len()));
    c.check(ohne.is_empty(), || format!("kein Boden an {} Stellen, zuerst {:?}", ohne.len(), &ohne[..ohne.len().min(8)]));
    c.check(tief.is_empty(), || format!("Boden zu tief an {} Stellen, zuerst {:?}", tief.len(), &tief[..tief.len().min(8)]));
    // the figure set down
    let filter = Filter::mask(EBENE_WELT | EBENE_TUER | EBENE_LEUTE | EBENE_AUTO);
    let shape = s.ctl.capsule(false);
    let (mut gestellt, mut gefallen) = (0u32, Vec::new());
    let mut z = z0 + 1.0;
    while z < z1 {
        let mut x = x0 + 1.0;
        while x < x1 {
            // (from 2 m over the pavement: streets and squares, not the roofs)
            let von = s.orte.gelaende.welt(Vec3::new(x, 2.0, z));
            if let Some((_, h)) = s.sim.world().ray_cast(von, Vec3::new(0.0, -1.0, 0.0), 6.0, &f) {
                let fuss = h.point + Vec3::new(0.0, 0.02, 0.0);
                let mut st = CharacterState::new(fuss);
                let mut im = Vec::new();
                s.sim.world().overlap(&shape, &s.ctl.capsule_iso(&st), &filter, &mut im);
                if im.is_empty() {
                    gestellt += 1;
                    for _ in 0..60 {
                        st = s.ctl.step(&st, s.sim.world(), &filter, &CharacterInput { wish: Vec3::ZERO, run: false, jump: false, crouch: false }, 1.0 / 60.0).0;
                    }
                    if (st.position.y - fuss.y).abs() > 0.4 {
                        gefallen.push((x, z, st.position.y));
                    }
                }
            }
            x += 3.0;
        }
        z += 3.0;
    }
    c.note(&format!("{gestellt} mal hingestellt, {} mal gefallen", gefallen.len()));
    c.check(gefallen.is_empty(), || format!("gefallen an {} Stellen, zuerst {:?}", gefallen.len(), &gefallen[..gefallen.len().min(8)]));
    if let Err(e) = ueberall(c, &welt) {
        c.check(false, || e);
    }
    if let Err(e) = fenster(c, &welt) {
        c.check(false, || e);
    }
    if let Err(e) = ladeschirm(c, &welt) {
        if e.contains("GPU") || e.contains("adapter") || e.contains("Vulkan") {
            c.note(&format!("ohne GPU kein Ladebildschirm: {e}"));
        } else {
            c.check(false, || e);
        }
    }
}

fn fenster(c: &mut Ctx, welt: &Arc<crate::welt::Welt>) -> Result<(), String> {
    let orte = Arc::new(Orte::eingebaut()?);
    let inhalt = Arc::new(Inhalt::eingebaut()?);
    let innen = crate::welt::Innen::aus(&welt.werkstatt, &orte)?;
    let fokus = orte.start.ort;
    let alle = welt.koll.cells.len();
    for (name, erst) in [("sofort", 0usize), ("nach drei Blöcken", 3), ("wenn alles da ist", usize::MAX)] {
        let mut sz = Szene::mit_laden(Some(welt.clone()), orte.clone(), None, game::Loading::Background)?;
        let lebt = |sz: &Szene| sz.strom.as_ref().map_or_else(Vec::new, |st| st.koll.live());
        let t0 = plat::time_us();
        // the menu
        while lebt(&sz).len() < erst.min(alle) && plat::time_us() - t0 < 120_000_000 {
            sz.streamen(fokus);
            plat::sleep_ms(2);
        }
        // a new game
        let mut s = Spiel::neu(orte.clone(), inhalt.clone(), &innen.nutz);
        let mut zk = Zellkoerper::neu();
        crate::app::beginnen(&sz, &mut zk, &mut s.sim);
        let mut bereit = false;
        while !bereit && plat::time_us() - t0 < 120_000_000 {
            let ev = sz.streamen(fokus);
            crate::app::ereignisse(&ev, &sz, &mut zk, &mut s.sim);
            bereit = sz.bereit();
            plat::sleep_ms(2);
        }
        let fehlt: Vec<CellId> = welt.koll.cells.iter().map(|c| c.id).filter(|&id| !zk.hat(id)).collect();
        c.check(bereit && fehlt.is_empty(), || format!("{name}: das Spiel läuft los ({bereit}), aber den Blöcken {fehlt:?} fehlt die Kollision"));
        // (and wherever one goes: the far end of the town, the hamlet, and back)
        let a = welt.ausdehnung();
        for p in [Vec3::new(a[0], 0.0, a[1]), Vec3::new(a[2], 0.0, a[3]), fokus] {
            for _ in 0..5 {
                let ev = sz.streamen(p);
                crate::app::ereignisse(&ev, &sz, &mut zk, &mut s.sim);
            }
        }
        c.check(zk.zellen().len() == alle && sz.bereit(), || format!("{name}: nach einem Gang durch die Stadt haben {} von {alle} Blöcken ihre Kollision", zk.zellen().len()));
        c.note(&format!("{name}: {alle} Blöcke nach {:.2} s", (plat::time_us() - t0) as f64 / 1e6));
    }
    Ok(())
}

/// (foundation round, S35) the whole town, not only the quarter: a ray down every two metres over every block finds ground no deeper
/// than the river's bed, and nothing is missing between two blocks
fn ueberall(c: &mut Ctx, welt: &crate::welt::Welt) -> Result<(), String> {
    let orte = Orte::eingebaut()?;
    let gelaende = &orte.gelaende;
    // (the terrain wave: a meadow or a field in a block of the whole town is the valley's; --test tal looks at the ground there)
    let tal = if welt.ganze_stadt(&orte) { crate::bild_tal::das_tal() } else { None };
    let traegt = |x: f64, z: f64| {
        tal.as_ref().is_some_and(|t| {
            [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].iter().any(|d| matches!(t.werk.stadt(x + d.0, z + d.1), None | Some(tal::LAND | tal::FELD | tal::FLUSS)))
        })
    };
    // (the river's bed between its quay walls: up to 5 m under the town)
    let am_wasser = |x: f64, z: f64| tal.as_ref().is_some_and(|t| [(0.0, 0.0), (1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)].iter().any(|d| t.werk.stadt(x + d.0, z + d.1) == Some(tal::FLUSS)));
    let mut vom_tal = 0u32;
    // (what the plan has where there is none: [built, land, roadway, river, field, railway], places)
    let mut wo = [0u32; 6];
    let mut sim = physics::Simulation::new();
    let mut zk = Zellkoerper::neu();
    let (mut bytes, mut dreiecke) = (0usize, 0u64);
    for pc in &welt.koll.cells {
        let p = format!("{}/{}", welt.ordner("koll"), game::cellfile::cell_path(pc.id));
        let b = plat::read_file(&p).ok_or_else(|| format!("{p} fehlt"))?;
        let x = <game::Cell as game::Asset>::decode(&b, &mut |_| None)?;
        bytes += x.memory_bytes();
        dreiecke += pc.counts.collision_triangles;
        zk.zeigen(pc.id, &x.bodies, &mut sim);
    }
    let s = welt.koll.cell_size;
    let f = Filter::mask(EBENE_WELT);
    let (mut n, mut fehlt, mut zugedeckt) = (0u32, Vec::new(), Vec::new());
    for pc in &welt.koll.cells {
        let (ox, oz) = (pc.id.x as f64 * s, pc.id.z as f64 * s);
        for k in 0..64 {
            for i in 0..64 {
                // (off the grid's lines, and right beside them)
                let bei = |j: i32| match j { 0 => 0.004, 63 => s - 0.004, _ => 2.0 * j as f64 + 0.37 };
                let (x, z) = (ox + bei(i), oz + bei(k));
                n += 1;
                let y = sim.world().ray_cast(Vec3::new(x, 60.0, z), Vec3::new(0.0, -1.0, 0.0), 200.0, &f).map(|(_, h)| h.point.y);
                // (what the town has built lies on the valley's ground, nowhere under it)
                if let (Some(t), Some(y)) = (&tal, y) {
                    let (i, k) = ((x + 4096.0) as i64 - 4096, (z + 4096.0) as i64 - 4096);
                    if matches!(t.werk.stadt(x, z), Some(tal::GEBAUT | tal::FAHRBAHN | tal::BAHN)) && [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|d| t.bild(0, i + d.0, k + d.1).h as f64 > y + 0.05) {
                        zugedeckt.push((x, z, y));
                    }
                }
                // (over the tunnel the ballast lies deep below the ground)
                if y.is_none() && traegt(x, z) || tal.as_ref().is_some_and(|t| z < tal::PORTAL_Z[0].0 && (x - t.werk.gleis(z).0).abs() < 8.0) {
                    vom_tal += 1;
                } else if y.is_none_or(|y| y - gelaende.hoehe(x, z) < if am_wasser(x, z) { -6.0 } else { -4.0 }) {
                    fehlt.push((x, z, y));
                    if let Some(a) = tal.as_ref().and_then(|t| t.werk.stadt(x, z)) {
                        wo[a as usize] += 1;
                    }
                }
            }
        }
    }
    c.note(&format!("die ganze Welt: {} Blöcke, {dreiecke} Dreiecke, {:.0} MB Kollision; {n} Strahlen, {vom_tal} mal trägt das Tal, {} ohne Boden", welt.koll.cells.len(), bytes as f64 / 1e6, fehlt.len()));
    c.check(zugedeckt.is_empty(), || format!("das Tal liegt an {} Stellen über dem, was die Stadt gebaut hat, zuerst {:?}", zugedeckt.len(), &zugedeckt[..zugedeckt.len().min(8)]));
    c.check(fehlt.is_empty(), || format!("kein Boden an {} Stellen (gebaut, Land, Fahrbahn, Fluss, Feld, Bahn: {wo:?}), zuerst {:?}", fehlt.len(), &fehlt[..fehlt.len().min(8)]));
    Ok(())
}

fn ladeschirm(c: &mut Ctx, welt: &Arc<crate::welt::Welt>) -> Result<(), String> {
    let orte = Arc::new(Orte::eingebaut()?);
    let inhalt = Arc::new(Inhalt::eingebaut()?);
    let innen = crate::welt::Innen::aus(&welt.werkstatt, &orte)?;
    let fokus = orte.start.ort;
    let dev = crate::bilder::device()?;
    let mut off = crate::bilder::Off::new(&dev, 320, 180).map_err(|e| format!("GPU: {e}"))?;
    let mut sz = Szene::mit_laden(Some(welt.clone()), orte.clone(), None, game::Loading::Background)?;
    let t0 = plat::time_us();
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let t1 = plat::time_us();
    let mut s = Spiel::neu(orte, inhalt, &innen.nutz);
    let mut zk = Zellkoerper::neu();
    crate::app::beginnen(&sz, &mut zk, &mut s.sim);
    let (mut p, mut zurueck, mut bilder) = (0.0f64, 0u32, 0u32);
    while !sz.geladen(fokus) && plat::time_us() - t0 < 240_000_000 {
        sz.schnell(true);
        let ev = sz.streamen(fokus);
        crate::app::ereignisse(&ev, &sz, &mut zk, &mut s.sim);
        off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
        let q = sz.fortschritt(fokus);
        zurueck += (q + 1e-9 < p) as u32;
        p = q;
        bilder += 1;
    }
    c.note(&format!("der Ladebildschirm: {:.1} s für das Gerät, {:.1} s im Ganzen, {bilder} Bilder, {} Zellen, der Balken bei {:.0} %", (t1 - t0) as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6, sz.stats.cells, p * 100.0));
    c.check(sz.geladen(fokus), || format!("nach {:.0} s noch nicht geladen: {} Zellen gezeigt, {} warten", (plat::time_us() - t0) as f64 / 1e6, sz.stats.cells, sz.stats.waiting));
    c.check(zurueck == 0 && p > 0.95, || format!("der Balken ging {zurueck} mal zurück und endet bei {:.0} %", p * 100.0));
    Ok(())
}

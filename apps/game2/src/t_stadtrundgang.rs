// t_rundgang -- (terrain wave) game2 --test rundgang [--welt TOWN] [--wege FILE]: the figure runs along the 86 ways of the plan
// (tests/rundgang.txt, or FILE: a way per line, "NAME X Z X Z ..", metres) in the baked town with its valley (--welt, else the one
// beside the program; skipped without it).  Along each way: it arrives, its feet stay on the ground (the terrain's
// height, a roadway 15 cm lower, steps up to 60 cm), nothing throws it up or lets it fall.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::ablauf::{Schritt, Spieler};
use game2_core::gelaende::Gelaende;
use game2_core::inhalt::Inhalt;
use game2_core::orte::{Ort, Orte};
use game2_core::spiel::{Spiel, DT};
use game2_core::welt::Zellkoerper;
use physics::Vec3;

use crate::Ctx;

pub fn run(c: &mut Ctx) {
    if let Err(e) = laufen(c) {
        c.check(false, || format!("rundgang: {e}"));
    }
}

fn laufen(c: &mut Ctx) -> Result<(), String> {
    let Some(o) = crate::arg("--welt").or_else(crate::welt::stadt) else {
        c.skip("keine gebackene Stadt (--welt, game2-stadt neben dem Programm)");
        return Ok(());
    };
    let welt = crate::welt::Welt::laden(&o)?;
    if !welt.ganze_stadt(&Orte::eingebaut()?) {
        c.skip(&format!("{o} ist nicht die ganze Stadt"));
        return Ok(());
    }
    let t = match crate::arg("--wege") {
        Some(f) => String::from_utf8(plat::read_file(&f).ok_or("--wege: keine Datei")?).map_err(|_| "--wege: kein UTF-8")?,
        None => String::from(include_str!("../tests/rundgang.txt")),
    };
    let g = Gelaende::eingebaut()?;
    let boden = |x: f64, z: f64| g.hoehe(x, z);
    let mut sim: Option<Spiel> = None;
    for z in t.lines().filter(|z| !z.starts_with('#')) {
        let mut w = z.split_whitespace();
        let Some(name) = w.next() else { continue };
        let zahlen: Vec<f64> = w.filter_map(|x| x.parse().ok()).collect();
        let p: Vec<[f64; 2]> = zahlen.chunks_exact(2).map(|q| [q[0], q[1]]).collect();
        let ort = |q: [f64; 2]| Vec3::new(q[0], boden(q[0], q[1]) + 0.05, q[1]);
        if sim.is_none() {
            let mut o = Orte::eingebaut()?;
            o.start = Ort { ort: ort(p[0]), gier: 0.0 };
            let mut s = Spiel::neu(Arc::new(o), Arc::new(Inhalt::eingebaut()?), &[]);
            let mut zk = Zellkoerper::neu();
            for x in &welt.koll.cells {
                let q = format!("{}/{}", welt.ordner("koll"), game::cellfile::cell_path(x.id));
                let b = plat::read_file(&q).ok_or_else(|| format!("{q} fehlt"))?;
                let z = <game::cells::Cell as game::Asset>::decode(&b, &mut |_| None).map_err(|e| format!("{q}: {e}"))?;
                zk.zeigen(x.id, &z.bodies, &mut s.sim);
            }
            welt.raender(&mut s.sim, &s.orte);
            sim = Some(s);
        }
        let Some(s) = sim.as_mut() else { continue };
        s.figur.position = ort(p[0]);
        s.figur.velocity = Vec3::ZERO;
        let mut sp = Spieler::neu(p[1..].iter().map(|q| Schritt::Gehe { ziel: ort(*q), laufen: true, nah: 0.5 }).collect());
        let t0 = s.takt;
        // (the lowest and the highest place of the feet over the terrain, the largest step of a tick)
        let (mut tief, mut hoch, mut ruck, mut y) = ((0.0f64, [0.0; 2]), (0.0f64, [0.0; 2]), (0.0f64, [0.0; 2]), s.ort().y);
        while !sp.fertig() {
            let e = sp.eingabe(s);
            s.tick(&e);
            let q = s.ort();
            let (h, wo) = (q.y - boden(q.x, q.z), [q.x, q.z]);
            if h < tief.0 {
                tief = (h, wo);
            }
            if h > hoch.0 {
                hoch = (h, wo);
            }
            if (q.y - y).abs() > ruck.0 && s.takt > t0 + 30 {
                ruck = ((q.y - y).abs(), wo);
            }
            y = q.y;
        }
        c.check(sp.fehler.is_none(), || format!("{name}: {:?}", sp.fehler));
        c.check(tief.0 > -0.25 && hoch.0 < 0.6, || format!("{name}: die Füße {:.2} m unter dem Boden bei {:.1?}, {:.2} m über ihm bei {:.1?}", -tief.0, tief.1, hoch.0, hoch.1));
        c.note(&format!("{name}: {:.0} s, Füße {:.2} bis {:.2} m, Ruck {:.3} m bei {:.1?}", (s.takt - t0) as f64 * DT, tief.0, hoch.0, ruck.0, ruck.1));
    }
    Ok(())
}

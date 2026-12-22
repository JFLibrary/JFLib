// schloss_bilder -- (wave 5 part 2) game2 --schloss-bilder DIR --welt build/game2-schloss: castle Hohenkalm from fixed places as the game
// draws it, morning and evening, offscreen, 1920 x 1080 (--res WxH); --nur NAME[,NAME] only some, --zeiten morgen|abend one of the
// two.  --eye X,Y,Z --ziel X,Y,Z [--name NAME]: one place of one's own, in the castle's frame (y = 0 the inner court).  The world
// is the castle's own (tools/schloss_welt.py) or one with the town around it ("markt" and "bruecke" are only worth a look in that).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use physics::Vec3;

use crate::ansichten::hinstellen;
use crate::bilder::{aufloesung, device, speichern, Off};
use crate::out;
use crate::szene::{Szene, Tageszeit};
use crate::welt::Welt;

/// where the castle's frame lies in the town (content/stadt/schloss_masse.jfs: ORT, HOEHE; t_schloss.rs compares them)
pub const ORT: [f64; 3] = [410.0, 20.0, -345.0];

/// name, eye, target in the castle's frame
const ORTE: [(&str, [f64; 3], [f64; 3]); 12] = [
    ("haltestelle", [-50.0, -4.3, 79.0], [-10.0, 7.0, 10.0]),
    ("vorhof", [-16.0, -4.3, 78.0], [-8.0, 8.0, 8.0]),
    ("rampe", [6.0, -4.3, 60.0], [-6.0, 4.0, 20.0]),
    ("tor", [-9.5, 1.7, 29.8], [-11.5, 3.2, 14.0]),
    ("innenhof", [5.5, 1.7, 15.5], [-14.0, 6.5, -4.0]),
    ("innenhof_ost", [-16.5, 1.7, -5.5], [6.0, 5.5, 8.0]),
    ("innenhof_turm", [4.0, 1.7, -2.0], [-20.0, 13.0, 9.0]),
    ("park", [62.0, -3.5, -78.0], [0.0, 8.0, -10.0]),
    ("park_west", [-70.0, -3.0, -44.0], [-15.0, 10.0, 0.0]),
    ("oben", [-62.0, 52.0, 98.0], [-2.0, 2.0, 6.0]),
    // (in the town: the market's western side, where the houses across it stand lowest; the Alte Brücke)
    ("markt", [-710.0, -18.3, 325.0], [-20.0, 20.0, 10.0]),
    ("bruecke", [-398.0, -17.9, 299.5], [-20.0, 16.0, 10.0]),
];

fn punkt(name: &str) -> Option<[f64; 3]> {
    let s = crate::arg(name)?;
    let mut v = s.split(',').map(|x| x.trim().parse::<f64>().ok());
    Some([v.next()??, v.next()??, v.next()??])
}

fn laufen(dir: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let d = crate::welt::ordner().ok_or("keine gebackene Welt (--welt build/game2-schloss: tools/schloss_welt.py)")?;
    let welt = Arc::new(Welt::laden(&d)?);
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let mut sz = Szene::neu(Some(welt), orte, None)?;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    sz.bild.figur = None;
    let eigener = punkt("--eye").zip(punkt("--ziel"));
    let name = crate::arg("--name").unwrap_or_else(|| String::from("ansicht"));
    let liste: alloc::vec::Vec<(&str, [f64; 3], [f64; 3])> = match eigener {
        Some((e, z)) => alloc::vec![(name.as_str(), e, z)],
        None => ORTE.iter().filter(|o| crate::arg("--nur").is_none_or(|n| n.split(',').any(|x| x == o.0))).copied().collect(),
    };
    let zeiten = crate::arg("--zeiten");
    for (name, eye, ziel) in liste {
        let hin = |p: [f64; 3]| Vec3::new(p[0] + ORT[0], p[1] + ORT[1], p[2] + ORT[2]);
        for (zeit, z) in [(Tageszeit::Morgen, "morgen"), (Tageszeit::Abend, "abend")] {
            if zeiten.as_ref().is_some_and(|x| x != z) {
                continue;
            }
            sz.bild.zeit = zeit;
            let n = hinstellen(&mut sz, &dev, &mut off, hin(eye), hin(ziel))?;
            // (the exposure settles)
            for _ in 0..40 {
                off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            }
            let img = off.frame(&dev, &mut sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
            speichern(dir, &format!("{name}_{z}"), &img, w, h);
            out(&format!("    {n} Bilder bis alles da war\n"));
        }
    }
    Ok(())
}

pub fn run(dir: &str) -> i32 {
    match laufen(dir.trim_end_matches(['/', '\\'])) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --schloss-bilder: {e}\n"));
            1
        }
    }
}

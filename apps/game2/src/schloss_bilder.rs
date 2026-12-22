// schloss_bilder -- (wave 5 part 2) game2 --schloss-bilder DIR --welt build/game2-schloss: castle Hohenkalm from fixed places as the game
// draws it, morning and evening, offscreen, 1920 x 1080 (--res WxH); --nur NAME[,NAME] only some, --zeiten morgen|mittag|abend one of
// them.  --eye X,Y,Z --ziel X,Y,Z [--name NAME]: one place of one's own, in the castle's frame (y = 0 the inner court).  The world
// is the castle's own (tools/schloss_welt.py) or one with the town around it ("markt" and "bruecke" are only worth a look in that).
// --stand auf (as it is after the uncle was found: the gate and the hidden door open, the clock stands, the cloth lies), zu (all is
// shut), fest (the clock goes, the cloth is off).  --messen: what the GPU needs at each place (the median of 240 frames).  --gut: Gut Lindenhof instead (--welt build/game2-gut), in its frame.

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

/// where Gut Lindenhof's frame lies (content/stadt/gut.jfs: ORT, HOEHE)
pub const GUT: [f64; 3] = [-870.0, 23.0, -670.0];

const GUT_ORTE: [(&str, [f64; 3], [f64; 3]); 7] = [
    ("gut_einfahrt", [52.0, 1.7, 2.5], [0.0, 3.5, -6.0]),
    ("gut_hof", [24.0, 1.7, 18.0], [-8.0, 3.5, -30.0]),
    ("gut_haus", [6.0, 1.7, -14.0], [0.0, 5.0, -33.0]),
    ("gut_scheune", [-8.0, 1.7, 12.0], [-31.0, 3.5, -4.0]),
    ("gut_stall", [-6.0, 1.7, 10.0], [3.0, 2.5, 31.0]),
    ("gut_garten", [18.0, 1.7, -66.0], [0.0, 4.5, -46.0]),
    ("gut_oben", [66.0, 46.0, 62.0], [0.0, 0.0, -6.0]),
];

/// name, eye, target in the castle's frame
const ORTE: [(&str, [f64; 3], [f64; 3]); 22] = [
    ("haltestelle", [-50.0, -4.3, 79.0], [-10.0, 7.0, 10.0]),
    ("vorhof", [-16.0, -4.3, 78.0], [-8.0, 8.0, 8.0]),
    ("rampe", [6.0, -4.3, 60.0], [-6.0, 4.0, 20.0]),
    ("tor", [-9.5, 1.7, 29.8], [-11.5, 3.2, 14.0]),
    ("innenhof", [1.5, 1.7, 13.0], [-14.0, 6.5, -4.0]),
    ("innenhof_ost", [-16.5, 1.7, -5.5], [6.0, 5.5, 8.0]),
    ("innenhof_turm", [4.0, 1.7, -2.0], [-20.0, 13.0, 9.0]),
    ("park", [62.0, -3.5, -78.0], [0.0, 8.0, -10.0]),
    ("park_west", [-70.0, -3.0, -44.0], [-15.0, 10.0, 0.0]),
    ("oben", [-62.0, 52.0, 98.0], [-2.0, 2.0, 6.0]),
    ("innenhof_sued", [-6.0, 1.7, -4.5], [-10.5, 4.5, 16.0]),
    ("garten", [16.0, 1.7, -37.5], [-2.0, 7.0, -19.0]),
    // the rooms: the steward's, the stair's foot, the chair on the 90th step, the clock chamber, the wall with the hidden door, the
    // workshop from that door, from the chair, the figures' side
    ("zimmer", [-3.5, 1.78, 19.9], [-8.2, 1.0, 15.4]),
    ("treppe", [-26.4, 1.75, 17.2], [-19.4, 3.4, 16.4]),
    ("stufe_90", [-20.75, 17.75, 17.05], [-19.95, 16.5, 18.9]),
    ("uhrkammer", [-25.7, 21.65, 17.5], [-20.8, 21.3, 14.1]),
    ("uhrkammer_wand", [-22.3, 21.65, 17.6], [-23.2, 21.1, 11.9]),
    ("werkstatt", [-22.97, 21.65, 11.2], [-23.0, 20.9, 5.0]),
    ("werkstatt_stuhl", [-23.0, 21.25, 5.9], [-23.0, 21.2, 12.0]),
    ("werkstatt_figuren", [-24.6, 21.65, 8.8], [-20.0, 20.9, 4.4]),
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
    let gut = crate::flag("--gut");
    let stand = crate::arg("--stand").unwrap_or_else(|| String::from("auf"));
    if !gut {
        let offen = if stand == "zu" { 0.0 } else { 1.0 };
        let fest = stand == "fest";
        sz.bild.leben.schloss = crate::schloss_zeigen::Stand { da: true, auf: alloc::vec![offen; 3], pendel: 0.0, gang: fest.then_some(7.3), tuch: !fest };
    }
    let bezug = if gut { GUT } else { ORT };
    let eigener = punkt("--eye").zip(punkt("--ziel"));
    let name = crate::arg("--name").unwrap_or_else(|| String::from("ansicht"));
    let liste: alloc::vec::Vec<(&str, [f64; 3], [f64; 3])> = match eigener {
        Some((e, z)) => alloc::vec![(name.as_str(), e, z)],
        None => (if gut { &GUT_ORTE[..] } else { &ORTE[..] }).iter().filter(|o| crate::arg("--nur").is_none_or(|n| n.split(',').any(|x| x == o.0))).copied().collect(),
    };
    let zeiten = crate::arg("--zeiten");
    for (name, eye, ziel) in liste {
        let hin = |p: [f64; 3]| Vec3::new(p[0] + bezug[0], p[1] + bezug[1], p[2] + bezug[2]);
        for (zeit, z) in [(Tageszeit::Morgen, "morgen"), (Tageszeit::Mittag, "mittag"), (Tageszeit::Abend, "abend")] {
            // (noon only when it is asked for)
            if zeiten.as_ref().map_or(z == "mittag", |x| x.split(',').all(|x| x != z)) {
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
            if crate::flag("--messen") {
                if let Some(sc) = sz.scene_mut() {
                    sc.set_stats(true);
                    let _ = sc.take_stats();
                }
                for _ in 0..240 {
                    off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
                }
                crate::messung::ein_bild(&mut sz);
            }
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

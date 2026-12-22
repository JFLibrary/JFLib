// kapitel_bilder -- (wave 5, the story) the town from free places, to look a place of the story up:
//   game2 --kapitel-bilder DIR --blicke "NAME:ex,ey,ez,zx,zy,zz[,fov];.." [--res WxH]
// each a picture (morning) from the eye e to the point z, in metres; DIR has to exist

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;

use crate::ansichten::hinstellen;
use crate::bilder::{aufloesung, device, speichern, Off};
use crate::out;
use crate::szene::{Szene, Tageszeit};
use crate::welt::Welt;

/// the town from free places
fn blicke(dir: &str, liste: &str) -> Result<(), String> {
    let (w, h) = aufloesung();
    let d = crate::welt::ordner().ok_or("keine gebackene Welt")?;
    let welt = Arc::new(Welt::laden(&d)?);
    let orte = Arc::new(game2_core::orte::Orte::eingebaut()?);
    let mut sz = Szene::neu(Some(welt), orte, None)?;
    let dev = device()?;
    sz.attach_to(&dev).map_err(|e| format!("{e}: {}", sz.fehler.clone().unwrap_or_default()))?;
    let mut off = Off::new(&dev, w, h).map_err(|e| format!("{e}"))?;
    sz.bild.figur = None;
    sz.bild.zeit = Tageszeit::Morgen;
    for b in liste.split(';').filter(|b| !b.trim().is_empty()) {
        let (name, z) = b.trim().split_once(':').ok_or_else(|| format!("--blicke: NAME:ex,ey,ez,zx,zy,zz statt „{b}“"))?;
        let z: Vec<f64> = z.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if z.len() < 6 {
            return Err(format!("--blicke: sechs Zahlen statt „{b}“"));
        }
        sz.bild.fov = z.get(6).copied().unwrap_or(55.0) * core::f64::consts::PI / 180.0;
        hinstellen(&mut sz, &dev, &mut off, Vec3::new(z[0], z[1], z[2]), Vec3::new(z[3], z[4], z[5]))?;
        for _ in 0..30 {
            off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
        }
        let img = off.frame(&dev, &mut sz, true).map_err(|e| format!("{e}"))?.ok_or("kein Bild")?;
        speichern(dir, name, &img, w, h);
    }
    Ok(())
}

pub fn run(dir: &str) -> i32 {
    let dir = dir.trim_end_matches(['/', '\\']);
    let r = match crate::arg("--blicke") {
        Some(l) => blicke(dir, &l),
        None => Err(String::from("--blicke fehlt")),
    };
    match r {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("game2 --kapitel-bilder: {e}\n"));
            1
        }
    }
}

// kapitel_bilder -- (wave 5, the story) the town from free places, to look a place of the story up:
//   game2 --kapitel-bilder DIR --blicke "NAME:ex,ey,ez,zx,zy,zz[,fov];.." [--res WxH]
// each a picture from the eye e to the point z, in metres; DIR has to exist.  --zeit, --wetter as in the window (morning, clear); (the terrain
// wave) --messen N: what N more frames there took (--teile: pass by pass); --reihe N,dx,dy,dz: N pictures more, each after a step of so many metres and four frames

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::Vec3;

use crate::ansichten::hinstellen;
use crate::bilder::{aufloesung, device, speichern, Off};
use crate::out;
use crate::szene::{Szene, Tageszeit, Wetter};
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
    sz.bild.zeit = crate::arg("--zeit").and_then(|s| Tageszeit::aus(&s)).unwrap_or(Tageszeit::Morgen);
    sz.bild.wetter = crate::arg("--wetter").and_then(|s| Wetter::aus(&s)).unwrap_or(Wetter::Klar);
    let messen: usize = crate::arg("--messen").and_then(|s| s.parse().ok()).unwrap_or(0);
    let reihe: Vec<f64> = crate::arg("--reihe").map_or(Vec::new(), |s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect());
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
        if messen > 0 {
            if let Some(s) = sz.scene_mut() {
                s.set_stats(true);
                let _ = s.take_stats();
            }
            let t = plat::time_us();
            for _ in 0..messen {
                off.frame(&dev, &mut sz, false).map_err(|e| format!("{e}"))?;
            }
            let ms = (plat::time_us() - t) as f64 / 1000.0 / messen as f64;
            crate::messung::ein_bild_von(&mut sz, &format!("{name}: {ms:.2} ms ein Bild mit Warten;"));
            // (--teile: pass by pass)
            if crate::flag("--teile") {
                crate::im_bild::an(&mut sz);
                let mut v = Vec::new();
                for _ in 0..messen {
                    v.push(crate::im_bild::bild(&dev, &mut off, &mut sz)?);
                }
                let d = crate::im_bild::aus(&mut sz);
                crate::im_bild::zuordnen(&mut v, d);
                crate::im_bild::bericht(name, &v, &[]);
            }
        }
        if let [n, dx, dy, dz] = reihe[..] {
            for k in 1..=n as usize {
                for i in 1..=4 {
                    let t = (k - 1) as f64 + 0.25 * i as f64;
                    let d = Vec3::new(dx * t, dy * t, dz * t);
                    let auge = Vec3::new(z[0], z[1], z[2]) + d;
                    sz.bild.ansicht = crate::bilder::ansicht(auge, Vec3::new(z[3], z[4], z[5]) + d);
                    sz.streamen(auge);
                    let img = off.frame(&dev, &mut sz, i == 4).map_err(|e| format!("{e}"))?;
                    if let Some(img) = img {
                        speichern(dir, &format!("{name}_{k:03}"), &img, w, h);
                    }
                }
            }
        }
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

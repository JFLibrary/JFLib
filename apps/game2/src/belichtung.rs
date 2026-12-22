// belichtung -- (2026-12-22) game2 --ruhe DIR --ruhe-teil belichtung: the exposure the pictures get.  The game's is a number per place,
// time of day and weather (luft.rs, Licht::stufe); here is what the automatic one, which takes its number from the first picture it
// sees, would say to it: over a town of which nothing is loaded (the window's first picture until 2026-12-22, and so what the player
// had), over the loaded market, over the training area from where the game begins

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;

use game2_core::orte::Orte;
use gpu::{Access, BufferDesc, BufferUsage, Device, MemoryKind};
use render3d::AutoExposure;

use crate::bilder::{Off, Studio};
use crate::militaer::{Standort, Wahl};
use crate::out;
use crate::szene::{licht, Moment, Ort, Szene, Tageszeit, Wetter};
use crate::welt::Welt;

/// what the automatic exposure of this scene says to the picture as it is now, against the light alone (as Licht::stufe is): begun anew,
/// two pictures, its number read back
fn frisch(dev: &Device, off: &mut Off, sz: &mut Szene, ort: Ort) -> Result<f32, String> {
    let g = |e: gpu::GpuError| format!("{e}");
    off.frame(dev, sz, false).map_err(g)?;
    let l = licht(ort, sz.bild.zeit, sz.bild.wetter);
    // (it comes on top of the scene's, which has the number of the light in it)
    let mut a = AutoExposure::new(l.schluessel);
    [a.min, a.max] = l.spanne.map(|v| v / l.stufe);
    (a.speed_up, a.speed_down) = (0.0, 0.0);
    let s = sz.scene_mut().ok_or("keine Szene")?;
    s.set_auto_exposure(None).map_err(g)?;
    s.set_auto_exposure(Some(&a)).map_err(g)?;
    off.frame(dev, sz, false).map_err(g)?;
    off.frame(dev, sz, false).map_err(g)?;
    let e = lesen(dev, sz)? * l.stufe;
    sz.scene_mut().ok_or("keine Szene")?.set_auto_exposure(None).map_err(g)?;
    Ok(e)
}

/// the automatic exposure's number on the GPU
fn lesen(dev: &Device, sz: &mut Szene) -> Result<f32, String> {
    let g = |e: gpu::GpuError| format!("{e}");
    let s = sz.scene_mut().ok_or("keine Szene")?;
    let von = s.exposure_buffer().ok_or("keine Belichtung")?;
    let rb = dev.create_buffer(&BufferDesc { size: 16, usage: BufferUsage::NONE, memory: MemoryKind::Readback }).map_err(g)?;
    let mut e = dev.encoder().map_err(g)?;
    e.copy_buffer(von, 0, &rb, 0, 16);
    e.barrier(Access::COPY_WRITE, Access::HOST_READ);
    let id = dev.queue().submit([e.finish().map_err(g)?]).map_err(g)?;
    dev.wait(id, 20_000_000_000).map_err(g)?;
    let mut b = [0u8; 16];
    rb.read(0, &mut b).map_err(g)?;
    Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn run(st: &mut Studio) -> Result<(), String> {
    let g = |e: gpu::GpuError| format!("{e}");
    for zeit in Tageszeit::ALLE {
        for wetter in Wetter::ALLE {
            st.bild(zeit);
            st.sz.bild.wetter = wetter;
            let e = frisch(&st.dev, &mut st.off, &mut st.sz, Ort::Stadt)?;
            out(&format!("  Stadt, geladener Markt, {zeit:?} {wetter:?}: {e:.4}, im Spiel {:.3}\n", licht(Ort::Stadt, zeit, wetter).stufe));
        }
    }
    let welt = Arc::new(Welt::laden(&crate::welt::ordner().ok_or("keine gebackene Welt")?)?);
    for zeit in Tageszeit::ALLE {
        // the window: its first picture comes before anything is loaded
        let mut sz = Szene::neu(Some(welt.clone()), Arc::new(Orte::eingebaut()?), None)?;
        sz.attach_to(&st.dev).map_err(g)?;
        sz.bild.zeit = zeit;
        let mut off = Off::new(&st.dev, st.off.w, st.off.h).map_err(g)?;
        let e = frisch(&st.dev, &mut off, &mut sz, Ort::Stadt)?;
        out(&format!("  Stadt, das erste Bild des Fensters, {zeit:?}: {e:.4}, im Spiel {:.3}\n", licht(Ort::Stadt, zeit, Wetter::Klar).stufe));
    }
    Ok(())
}

/// (the same on the training area: game2 --ruhe DIR --ruhe-teil belichtung-munster [--munster build/game2-munster])
pub fn munster() -> Result<(), String> {
    let (w, h) = crate::bilder::aufloesung();
    let mut st = Studio::munster(w, h)?;
    // (the place the home screen offers first, then its others)
    for standort in [Standort::Hof, Standort::Flugplatz, Standort::Heliport, Standort::Waldrand, Standort::Fahrzeug, Standort::Gegenseite] {
        crate::militaer::aufstellen(&mut st.s, &Wahl { standort, ..Wahl::default() });
        st.vorher = Moment::von(&st.s);
        for zeit in Tageszeit::ALLE {
            for wetter in Wetter::ALLE {
                if standort != Standort::Hof && wetter == Wetter::Dunstig {
                    continue;
                }
                st.bild(zeit);
                st.sz.bild.wetter = wetter;
                let e = frisch(&st.dev, &mut st.off, &mut st.sz, Ort::Heide)?;
                out(&format!("  Munster, {standort:?}, {zeit:?} {wetter:?}: {e:.4}, im Spiel {:.3}\n", licht(Ort::Heide, zeit, wetter).stufe));
            }
        }
    }
    Ok(())
}

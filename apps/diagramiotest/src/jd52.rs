// jd52 -- (JD52) the files of the Visio counter-check of the gaps P1/P2 (RK-02 picture cells,
// SH-030 marketing fields, SH-G02 layers, RK-03 cross-functional flowchart)
//
//   diagramiotest --write-jd52-gegenprobe DIR
//     jd52-bildzellen.vsdx   a grey ramp (256 x 32 px, black to white) on a page of its own for
//                            each value of the picture cells (Brightness, Contrast, Gamma,
//                            Transparency): what Visio draws for them, measured from its PNGs

use alloc::format;
use alloc::vec::Vec;

use diagram_core::formula::Engine;
use diagram_core::{ops, DocKind, Owner, SheetRef, Unit, Value};
use diagram_io::vsdx::{self, Measure, WriteOptions};

use crate::out;

/// the picture cells' variants: page name, (cell, value, unit)
pub(crate) const VARIANTS: &[(&str, &[(&str, f64, Option<Unit>)])] = &[
    ("normal", &[]),
    ("hell-30", &[("Brightness", 0.3, Some(Unit::Percent))]),
    ("hell-40", &[("Brightness", 0.4, Some(Unit::Percent))]),
    ("hell-60", &[("Brightness", 0.6, Some(Unit::Percent))]),
    ("hell-70", &[("Brightness", 0.7, Some(Unit::Percent))]),
    ("hell-90", &[("Brightness", 0.9, Some(Unit::Percent))]),
    ("kontrast-10", &[("Contrast", 0.1, Some(Unit::Percent))]),
    ("kontrast-30", &[("Contrast", 0.3, Some(Unit::Percent))]),
    ("kontrast-70", &[("Contrast", 0.7, Some(Unit::Percent))]),
    ("kontrast-90", &[("Contrast", 0.9, Some(Unit::Percent))]),
    ("gamma-05", &[("Gamma", 0.5, None)]),
    ("gamma-20", &[("Gamma", 2.0, None)]),
    ("transparenz-50", &[("Transparency", 0.5, Some(Unit::Percent))]),
    ("hell-70-kontrast-70", &[("Brightness", 0.7, Some(Unit::Percent)), ("Contrast", 0.7, Some(Unit::Percent))]),
];

/// the grey ramp: 256 x 32 pixels, column x has grey x
pub(crate) fn ramp_png() -> Option<Vec<u8>> {
    let (w, h) = (256usize, 32usize);
    let mut px = Vec::with_capacity(w * h * 4);
    for _ in 0..h {
        for x in 0..w {
            let g = x as u32;
            px.extend_from_slice(&(0xFF00_0000u32 | g << 16 | g << 8 | g).to_le_bytes());
        }
    }
    let sf = gfx::Surface { px, w: w as i32, h: h as i32, stride: w as i32 * 4, fmt: gfx::FMT_ARGB, ..gfx::Surface::default() };
    diagram_view::export::raster::png(&sf, 96.0)
}

fn bildzellen(path: &str) -> bool {
    let Some(png) = ramp_png() else { return false };
    let mut doc = vsdx::new_document(DocKind::Drawing, Measure::Metric);
    let Some(first) = doc.pages().next() else { return false };
    let mut eng = Engine::new();
    let mut tx = doc.transaction("Bildzellen");
    let r = (|| {
        let mut page = first;
        for (k, (name, cells)) in VARIANTS.iter().enumerate() {
            if k > 0 {
                page = tx.add_page_like(first, name, name, false, None)?;
            } else {
                tx.rename_page(page, name, name)?;
            }
            let s = ops::new_picture(&mut tx, &mut eng, Owner::Page(page), &png, ops::PictureFormat::Png, [4.0, 4.0], [256.0 / 96.0, 32.0 / 96.0])?;
            for (cell, v, u) in cells.iter() {
                let a = tx.single(cell);
                tx.set_constant(SheetRef::Shape(s), &a, Value::Num(*v), *u)?;
            }
        }
        Ok::<(), diagram_core::EditError>(())
    })();
    if let Err(e) = r {
        out(&format!("error: {path}: {e:?}\n"));
        return false;
    }
    let _ = tx.commit();
    match vsdx::write(&doc, &WriteOptions::DEFAULT) {
        Ok(b) => {
            let ok = plat::write_file(path, &b);
            out(&format!("{} {path}\n", if ok { "wrote" } else { "error: cannot write" }));
            ok
        }
        Err(e) => {
            out(&format!("error: {path}: {e}\n"));
            false
        }
    }
}

/// diagramiotest --write-jd52-gegenprobe DIR
pub fn gegenprobe(dir: &str) -> i32 {
    let _ = plat::fs::mkdir_private(dir);
    let mut ok = true;
    ok &= bildzellen(&format!("{dir}/jd52-bildzellen.vsdx"));
    if ok { 0 } else { 1 }
}

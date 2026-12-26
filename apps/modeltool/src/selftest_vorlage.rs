// selftest_vorlage.rs: the group "vorlage" (a file of its own: a stage's sources must not name the self-tests, build.rs)
use crate::selftest::{Ctx, Rng};
use crate::texgen::{maps, vorab, TexCache, TexSpec};
use crate::vorlage::{bild, gruen, nur, runden, Bild, Haut, ART, ARTEN, BILD};
use alloc::{format, string::String, vec, vec::Vec};
use game::cellfile::CellMesh;

/// group "vorlage": what a figure made elsewhere brings along
///
///   haut      the bones' names and weights read back as written, four weights are 255 together; a file cut short or with a wrong byte is refused or
///             read as something with bones of its own, never a panic
///   gruen     a red cross on white on cloth: white on green, the cloth beside it as it was
///   nur       a triangle's texels stay, those far from it take one colour
///   bilder    a material's pictures reach its texture, asked for alone and beside others (the way beside each other painted them white once),
///             its relief from another figure's too
pub fn vorlage(c: &mut Ctx) {
    let mut w = Rng::new(4711);
    let als_text = |b: &[u8]| b.iter().map(|&x| x as char).collect::<String>();
    for fall in 0..c.n(40) {
        let knochen: Vec<String> = (0..w.int(1, 60)).map(|k| format!("knochen_{k}")).collect();
        let teile = (0..w.int(1, 5))
            .map(|k| {
                let orte = (0..w.int(1, 300))
                    .map(|_| {
                        let mut g = [0.0f32; 4].map(|_| w.range(0.0, 1.0) as f32);
                        let s: f32 = g.iter().sum::<f32>().max(1e-3);
                        g.iter_mut().for_each(|g| *g /= s);
                        g.sort_by(|a, b| b.total_cmp(a));
                        runden(&([0u16; 4].map(|_| w.int(0, knochen.len() - 1) as u16), g))
                    })
                    .collect();
                (format!("teil {k}"), orte)
            })
            .collect();
        let h = Haut { knochen, teile };
        c.check(h.teile.iter().flat_map(|t| &t.1).all(|v| v.1.iter().map(|&w| w as u32).sum::<u32>() == 255), || format!("Fall {fall}: Gewichte, die nicht 255 machen"));
        let b = h.encode();
        c.check(Haut::decode(&als_text(&b)).as_ref() == Ok(&h), || format!("Fall {fall}: kommt nicht zurück, wie sie geschrieben ist"));
        c.check(Haut::decode(&als_text(&b[..w.int(0, b.len() - 1)])).is_err(), || format!("Fall {fall}: eine abgeschnittene Datei"));
        let mut falsch = b.clone();
        let wo = w.int(0, b.len() - 1);
        falsch[wo] ^= 1 << w.int(0, 7);
        if let Ok(f) = Haut::decode(&als_text(&falsch)) {
            c.check(f.teile.iter().flat_map(|t| &t.1).all(|v| (0..4).all(|k| v.1[k] == 0 || (v.0[k] as usize) < f.knochen.len())), || format!("Fall {fall}: ein Knochen, den es nicht gibt"));
        }
    }
    let n = 64usize;
    let (tuch, weiss, rot) = ([90.0f32, 96.0, 70.0], [226.0f32, 224.0, 218.0], [172.0f32, 36.0, 32.0]);
    let feld = |i: usize| (16..48).contains(&(i % n)) && (16..48).contains(&(i / n));
    let kreuz = |i: usize| feld(i) && ((28..36).contains(&(i % n)) && (20..44).contains(&(i / n)) || (28..36).contains(&(i / n)) && (20..44).contains(&(i % n)));
    let mut b = Bild { n, px: (0..n * n).map(|i| if kreuz(i) { rot } else if feld(i) { weiss } else { tuch }).collect() };
    let gut = gruen(&mut b, [10, 10, 44, 44]).is_ok();
    c.check(gut && (0..n * n).all(|i| { let p = b.px[i]; if kreuz(i) { p.iter().all(|&x| x > 200.0) } else if feld(i) { p[1] > p[0] + 40.0 && p[1] > p[2] + 40.0 } else { p == tuch } }), || String::from("--gruen: kein weißes Kreuz auf Grün, oder das Tuch ist anders"));
    c.check(gruen(&mut b, [40, 40, 30, 10]).is_err(), || String::from("--gruen außerhalb des Bilds: nicht abgelehnt"));
    let mut b = Bild { n, px: (0..n * n).map(|i| [(i % n) as f32, (i / n) as f32, 0.0]).collect() };
    let netz = CellMesh { positions: vec![[0.0; 3]; 3], normals: vec![[0.0, 1.0, 0.0]; 3], uvs: vec![[0.1, 0.1], [0.4, 0.1], [0.1, 0.4]], indices: vec![0, 1, 2] };
    nur(&mut b, &[netz]);
    c.check(b.px[12 * n + 12] == [12.0, 12.0, 0.0] && b.px[60 * n + 60] == b.px[60 * n + 5] && b.px[60 * n + 60] != [60.0, 60.0, 0.0], || String::from("--nur: nicht die Texel des Dreiecks"));
    bilder(c);
}

fn bilder(c: &mut Ctx) {
    let Some(tmp) = plat::temp_dir() else { return };
    let dir = format!("{}/modeltool-vorlage-{}", tmp.replace('\\', "/").trim_end_matches('/'), plat::time_us());
    if !c.check(plat::mkdir(&dir), || format!("{dir}: nicht anzulegen")) {
        return;
    }
    let n = 32usize;
    // (two figures, each of one colour: a_farbe, a_normal, ...)
    for (name, rgb) in [("a", [150u8, 90, 40]), ("b", [128, 128, 250])] {
        let px: Vec<u8> = (0..n * n).flat_map(|_| [rgb[2], rgb[1], rgb[0], 255]).collect();
        let quelle = format!("{dir}/{name}.png");
        c.check(plat::write_file(&quelle, &img_png::encode(&px, n, n, 4 * n, false)), || format!("{quelle}: nicht zu schreiben"));
        for art in ARTEN {
            let r = bild(&quelle, &["--out", &format!("{dir}/{name}_{art}{BILD}"), "--art", art].map(String::from));
            c.check(r.is_ok(), || format!("--vorlage-bild {name} {art}: {r:?}"));
        }
    }
    let stoffe = [format!("{ART}1:{dir}/a"), format!("{ART}2:{dir}/a|{dir}/b")].map(|k| TexSpec::new(&k));
    let (mut einzeln, mut neben) = (TexCache::new(), TexCache::new());
    for t in &stoffe {
        maps(&mut einzeln, t, 64);
    }
    vorab(&mut neben, stoffe.to_vec(), 64);
    c.check(einzeln.len() == 2 && einzeln == neben, || String::from("die Bilder eines Stoffs: nebeneinander gemacht andere als einzeln"));
    let nah = |p: &[u8], soll: [u8; 3]| p.chunks_exact(4).all(|p| (0..3).all(|k| p[k].abs_diff(soll[k]) < 8));
    c.check(einzeln.values().all(|m| m.size == n && nah(&m.albedo, [150, 90, 40])), || String::from("die Bilder eines Stoffs: nicht ihre Farbe"));
    c.check(einzeln.values().filter(|m| nah(&m.orm, [128, 128, 250])).count() == 1, || String::from("[Farbe, Relief]: das Relief nicht aus der zweiten Vorlage"));
    crate::selftest_vorrat::weg(&dir);
}

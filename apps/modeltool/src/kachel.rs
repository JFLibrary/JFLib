// kachel -- (Munster) modeltool --kachel: a seamless tile of cloth out of a picture that was painted for one garment
//
//   modeltool --kachel ZIEL --farbe A.png [--normal B.png] [--orm C.png] --felder X,Y,B,H;X,Y,B,H.. [--n 1024] [--teile 8] [--ueber 64]
//             [--drehen] [--ton R,G,B] [--samen 1]
//   modeltool --kachel ZIEL --farbe A.png --ausschnitt X,Y,N,N [--kopf]
//
//        ZIEL_farbe.png, ZIEL_normal.png and ZIEL_orm.png, N x N texels, each of them the three pictures' texels from the same places.
//        --ausschnitt: ZIEL_farbe.png is that square of the picture as it is, with its holes (a twig out of a sheet of twigs); --kopf: upside
//        down (its stalk at the top).
//
// A uniform's picture is cut to that uniform's pattern pieces, with its seams, pockets and badges on it.  What another garment can use of it are
// the clean fields between them (--felder, in texels from the top left).  The tile is quilted from square pieces of those fields (Efros and
// Freeman, "Image Quilting for Texture Synthesis and Transfer", 2001): --teile x --teile pieces, each laid over its neighbours by --ueber
// texels, the piece taken that differs least there from what lies already, and cut along the path where the difference is smallest.  The last
// column and row lie over the first ones the same way, so the tile closes.  --drehen: a quarter turn against the clock (what points to the
// right in the picture points up in the tile), the normals with it.  The same arguments give the same bytes.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::geodatei::{arg, write_whole};
use crate::out;

/// (JDF_STRAIGHT of the image crates) the colours of a PNG with holes not times its alpha
const GERADE: u32 = 1;

struct Bild {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

fn lesen(pfad: &str, loecher: bool) -> Result<Bild, String> {
    let b = plat::read_file(pfad).ok_or_else(|| format!("kann {pfad} nicht lesen"))?;
    let mut sf = gfx::Surface::new(1, 1, gfx::FMT_ARGB);
    if img_png::decode_fl(&b, &mut sf, GERADE) != 0 {
        return Err(format!("{pfad}: kein PNG"));
    }
    let (w, h, stride) = (sf.w as usize, sf.h as usize, sf.stride as usize);
    if stride < w * 4 {
        return Err(format!("{pfad}: ein Graubild"));
    }
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for s in sf.px[y * stride..y * stride + w * 4].chunks_exact(4) {
            px.push([s[2], s[1], s[0], if loecher { s[3] } else { 255 }]);
        }
    }
    Ok(Bild { w, h, px })
}

/// what a tile is made of: the fields, its edge, the pieces a side, how far they lie over each other
pub struct Plan {
    pub felder: Vec<[usize; 4]>,
    pub n: usize,
    pub teile: usize,
    pub ueber: usize,
    pub samen: u64,
}

/// how different two colours are
fn anders(a: [u8; 4], b: [u8; 4]) -> u32 {
    (0..3).map(|k| (a[k] as i32 - b[k] as i32).pow(2) as u32).sum()
}

/// the path of least difference through a strip `lang` long and `breit` wide: where it crosses each row of its length
fn schnitt(lang: usize, breit: usize, e: impl Fn(usize, usize) -> u32) -> Vec<usize> {
    let mut summe: Vec<u32> = (0..breit).map(|q| e(0, q)).collect();
    let mut woher: Vec<Vec<usize>> = Vec::with_capacity(lang);
    for l in 1..lang {
        let mut neu = Vec::with_capacity(breit);
        let mut von = Vec::with_capacity(breit);
        for q in 0..breit {
            let k = (q.saturating_sub(1)..=(q + 1).min(breit - 1)).min_by_key(|&k| summe[k]).unwrap_or(q);
            neu.push(summe[k].saturating_add(e(l, q)));
            von.push(k);
        }
        summe = neu;
        woher.push(von);
    }
    let mut q = (0..breit).min_by_key(|&k| summe[k]).unwrap_or(0);
    let mut weg = vec![q; lang];
    for l in (1..lang).rev() {
        q = woher[l - 1][q];
        weg[l - 1] = q;
    }
    weg
}

/// the tile: for each of its texels the number of the picture's texel (row * width + column)
pub fn quilten(farbe: &[[u8; 4]], w: usize, h: usize, p: &Plan) -> Result<Vec<u32>, String> {
    let (n, k, o) = (p.n, p.teile, p.ueber);
    if k == 0 || !n.is_multiple_of(k) || o == 0 || o > n / k {
        return Err(format!("{n} Texel in {k} Teilen mit {o} Überlappung gehen nicht auf"));
    }
    let s = n / k;
    let b = s + o;
    let mut felder: Vec<([usize; 4], usize)> = Vec::new();
    for &[x, y, fw, fh] in &p.felder {
        if x + fw > w || y + fh > h {
            return Err(format!("das Feld {x},{y},{fw},{fh} liegt nicht im Bild ({w} x {h})"));
        }
        if fw >= b && fh >= b {
            felder.push(([x, y, fw - b + 1, fh - b + 1], (fw - b + 1) * (fh - b + 1)));
        }
    }
    let plaetze: usize = felder.iter().map(|f| f.1).sum();
    if plaetze == 0 {
        return Err(format!("kein Feld fasst ein Stück von {b} x {b}"));
    }
    let mut wurf = 0i64;
    let mut kachel = vec![u32::MAX; n * n];
    let mut schon: Vec<[usize; 2]> = Vec::new();
    for j in 0..k {
        for i in 0..k {
            let ort = |x: usize, y: usize| ((j * s + y) % n) * n + (i * s + x) % n;
            // ---- the piece that fits best to what lies there, those used already with reluctance
            let mut best: Option<(u64, [usize; 2])> = None;
            for _ in 0..if i == 0 && j == 0 { 1 } else { 260 } {
                wurf += 1;
                let mut z = (crate::texgen::rnd(wurf, 0x6b61, p.samen) * plaetze as f64) as usize;
                let mut q = [felder[0].0[0], felder[0].0[1]];
                for (f, zahl) in &felder {
                    if z < *zahl {
                        q = [f[0] + z % f[2], f[1] + z / f[2]];
                        break;
                    }
                    z -= zahl;
                }
                let (mut summe, mut zahl) = (0u64, 0u64);
                for y in (0..b).step_by(3) {
                    for x in (0..b).step_by(3) {
                        let da = kachel[ort(x, y)];
                        if da != u32::MAX {
                            summe += anders(farbe[da as usize], farbe[(q[1] + y) * w + q[0] + x]) as u64;
                            zahl += 1;
                        }
                    }
                }
                let oft = schon.iter().filter(|a| a[0].abs_diff(q[0]) < b / 2 && a[1].abs_diff(q[1]) < b / 2).count() as u64;
                let preis = summe * 100 / zahl.max(1) * (4 + oft) / 4;
                if best.is_none_or(|x| preis < x.0) {
                    best = Some((preis, q));
                }
            }
            let Some((_, q)) = best else { return Err(String::from("kein Stück")) };
            schon.push(q);
            // ---- cut along the least difference on each side where something lies
            let quelle = |x: usize, y: usize| (q[1] + y) * w + q[0] + x;
            let e = |x: usize, y: usize| match kachel[ort(x, y)] {
                u32::MAX => 0,
                da => anders(farbe[da as usize], farbe[quelle(x, y)]),
            };
            let links = (i > 0).then(|| schnitt(b, o, |y, x| e(x, y)));
            let rechts = (i + 1 == k && k > 1).then(|| schnitt(b, o, |y, x| e(s + x, y)));
            let oben = (j > 0).then(|| schnitt(b, o, |x, y| e(x, y)));
            let unten = (j + 1 == k && k > 1).then(|| schnitt(b, o, |x, y| e(x, s + y)));
            let mut neu: Vec<(usize, u32)> = Vec::with_capacity(b * b);
            for y in 0..b {
                for x in 0..b {
                    let drin = links.as_ref().is_none_or(|c| x >= c[y]) && rechts.as_ref().is_none_or(|c| x <= s + c[y]) && oben.as_ref().is_none_or(|c| y >= c[x]) && unten.as_ref().is_none_or(|c| y <= s + c[x]);
                    if drin || kachel[ort(x, y)] == u32::MAX {
                        neu.push((ort(x, y), quelle(x, y) as u32));
                    }
                }
            }
            for (a, v) in neu {
                kachel[a] = v;
            }
        }
    }
    Ok(kachel)
}

fn zahlen<const N: usize>(s: &str) -> Option<[f64; N]> {
    let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    v.try_into().ok()
}

fn machen(ziel: &str, args: &[String]) -> Result<(), String> {
    let nimm = |n: &str| arg(args, n).ok_or_else(|| format!("{n} fehlt"));
    if let Some(a) = arg(args, "--ausschnitt") {
        let [x, y, n, m] = zahlen::<4>(a).ok_or("--ausschnitt X,Y,N,N")?.map(|v| v as usize);
        let b = lesen(nimm("--farbe")?, true)?;
        if n == 0 || n != m || x + n > b.w || y + n > b.h {
            return Err(format!("der Ausschnitt {a} ist kein Quadrat im Bild ({} x {})", b.w, b.h));
        }
        let kopf = args.iter().any(|a| a == "--kopf");
        let px: Vec<u8> = (0..n).flat_map(|r| b.px[(y + if kopf { n - 1 - r } else { r }) * b.w + x..][..n].iter().flatten().copied()).collect();
        return write_whole(&format!("{ziel}_farbe.png"), &crate::bild::png_rgba(&px, n as u32, n as u32));
    }
    let mut bilder = vec![(lesen(nimm("--farbe")?, false)?, "farbe")];
    for name in ["normal", "orm"] {
        if let Some(p) = arg(args, &format!("--{name}")) {
            bilder.push((lesen(p, false)?, name));
        }
    }
    let (w, h) = (bilder[0].0.w, bilder[0].0.h);
    if bilder.iter().any(|(b, _)| (b.w, b.h) != (w, h)) {
        return Err(String::from("die Bilder sind verschieden groß"));
    }
    let felder: Option<Vec<[usize; 4]>> = nimm("--felder")?.split(';').map(|f| zahlen::<4>(f).map(|x| x.map(|v| v as usize))).collect();
    let z = |n: &str, d: usize| arg(args, n).map_or(Some(d), |v| v.parse().ok()).ok_or_else(|| format!("{n}: keine Zahl"));
    let plan = Plan { felder: felder.ok_or("--felder X,Y,B,H;..")?, n: z("--n", 1024)?, teile: z("--teile", 8)?, ueber: z("--ueber", 64)?, samen: z("--samen", 1)? as u64 };
    let ton = arg(args, "--ton").map_or(Some([1.0; 3]), zahlen::<3>).ok_or("--ton R,G,B")?;
    let dreh = args.iter().any(|a| a == "--drehen");
    let k = quilten(&bilder[0].0.px, w, h, &plan)?;
    let n = plan.n;
    for (b, name) in &bilder {
        let mut px = Vec::with_capacity(n * n * 4);
        for r in 0..n {
            for c in 0..n {
                let mut p = b.px[k[if dreh { c * n + n - 1 - r } else { r * n + c }] as usize];
                if *name == "farbe" {
                    for (v, t) in p.iter_mut().zip(ton) {
                        *v = (*v as f64 * t + 0.5).clamp(0.0, 255.0) as u8;
                    }
                }
                if *name == "normal" && dreh {
                    // (what leaned to the right leans up, what leaned up leans to the left)
                    p = [255 - p[1], p[0], p[2], 255];
                }
                px.extend(p);
            }
        }
        write_whole(&format!("{ziel}_{name}.png"), &crate::bild::png(&px, n as u32, n as u32))?;
    }
    Ok(())
}

/// modeltool --kachel ZIEL ...: 0, 2 what is wrong
pub fn command(ziel: &str, args: &[String]) -> i32 {
    match machen(ziel, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool --kachel {ziel}: {e}\n"));
            2
        }
    }
}

/// group "kachel": pictures made here (spots of four colours, a stripe of a fifth between the fields) quilted into tiles
///
///   felder    every texel of a tile comes out of a field, none out of the stripe; neighbours in the tile are mostly neighbours in the picture
///   schluss   across the tile's edge, where it repeats, it differs no more than inside it
///   gleich    the same plan gives the same tile, another seed another one
///   falsch    a field outside the picture, none large enough, pieces that do not come out: refused, never a panic
pub fn tests(c: &mut crate::selftest::Ctx) {
    let (w, h) = (300usize, 220usize);
    let mut w0 = crate::selftest::Rng::new(77);
    for fall in 0..c.n(20) {
        let punkte: Vec<([f64; 2], usize)> = (0..160).map(|_| ([w0.range(0.0, w as f64), w0.range(0.0, h as f64)], w0.int(0, 3))).collect();
        let farben = [[60, 70, 40, 255], [90, 60, 40, 255], [30, 30, 28, 255], [140, 130, 90, 255]];
        let bild: Vec<[u8; 4]> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f64, (i / w) as f64);
                if (140..160).contains(&(i % w)) {
                    return [255, 0, 0, 255];
                }
                let d = |p: &([f64; 2], usize)| (p.0[0] - x) * (p.0[0] - x) + (p.0[1] - y) * (p.0[1] - y);
                punkte.iter().min_by(|a, b| d(a).total_cmp(&d(b))).map_or([0; 4], |p| farben[p.1])
            })
            .collect();
        let p = Plan { felder: vec![[0, 0, 140, h], [160, 10, 140, h - 10]], n: 128, teile: [2, 4][fall % 2], ueber: 16, samen: fall as u64 + 1 };
        let k = match quilten(&bild, w, h, &p) {
            Ok(k) => k,
            Err(e) => {
                c.check(false, || format!("Fall {fall}: {e}"));
                continue;
            }
        };
        c.check(k.len() == p.n * p.n && k.iter().all(|&q| (q as usize) < w * h && bild[q as usize] != [255, 0, 0, 255]), || format!("Fall {fall}: ein Texel liegt in keinem Feld"));
        let an = |x: usize, y: usize| k[(y % p.n) * p.n + x % p.n] as usize;
        let nah = (0..p.n * p.n).filter(|i| an(i % p.n + 1, i / p.n) == an(i % p.n, i / p.n) + 1).count();
        c.check(nah * 10 > p.n * p.n * 8, || format!("Fall {fall}: nur {nah} von {} Nachbarn sind im Bild welche", p.n * p.n));
        // (the steps from one column to the next, from one row to the next: the one over the edge against all of them)
        for quer in [true, false] {
            let stufe = |i: usize| (0..p.n).map(|q| if quer { anders(bild[an(i, q)], bild[an(i + 1, q)]) } else { anders(bild[an(q, i)], bild[an(q, i + 1)]) } as u64).sum::<u64>();
            let (rand, groesste) = (stufe(p.n - 1), (0..p.n - 1).map(stufe).max().unwrap_or(0));
            c.check(rand <= groesste, || format!("Fall {fall}: über den Rand {rand}, innen höchstens {groesste}"));
        }
        c.check(quilten(&bild, w, h, &p).is_ok_and(|x| x == k), || format!("Fall {fall}: zweimal gelegt, zweierlei"));
        c.check(quilten(&bild, w, h, &Plan { samen: p.samen + 100, felder: p.felder.clone(), ..p }).is_ok_and(|x| x != k), || format!("Fall {fall}: ein anderer Samen, dieselbe Kachel"));
    }
    let bild = vec![[9u8; 4]; w * h];
    for (was, felder, n, teile, ueber) in [("ein Feld außerhalb", [200, 0, 200, 200], 128, 4, 16), ("ein Feld zu klein", [0, 0, 40, 200], 128, 4, 16), ("Teile gehen nicht auf", [0, 0, 200, 200], 128, 3, 16), ("zu breit übereinander", [0, 0, 200, 200], 128, 4, 40), ("keine Teile", [0, 0, 200, 200], 128, 0, 16)] {
        c.check(quilten(&bild, w, h, &Plan { felder: vec![felder], n, teile, ueber, samen: 1 }).is_err(), || format!("{was}: nicht abgelehnt"));
    }
}

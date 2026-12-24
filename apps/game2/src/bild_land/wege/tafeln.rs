// bild_land/wege/tafeln -- the boards with names on them (landstrich::wege::schilder): letters from the program's own font, each a small piece of one picture,
// so that a name stays sharp however near one drives by; drawn near by only (feines.rs)

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use gfx::{Dc, Surface, FMT_XRGB};
use landstrich::wege::schilder::{self, Richtung, Tafel, Tafelart, Zeile};
use landstrich::Landstrich;
use physics::Vec3;
use rt::sync::SpinLock;
use ui::Style;

use super::bau::saeule;
use super::stoffe as st;
use crate::bild_land::feines::{self, Zelle};
use crate::bild_land::{auf_karte, boden, Bau, Stoff, Stoffbild, Wann, Welt};

/// the picture: cells a side, texels a cell; its upper half black on yellow, its lower half white on blue
const N: usize = 16;
const T: usize = 64;
/// how large the letters are in a cell (texels), where they stand, how high a capital is
const PX: i32 = 50;
const FUSS: i32 = 47;
const GROSS: f64 = 0.70 * PX as f64;
/// a letter's cell begins so far before it
const VOR: i32 = 2;
/// after the letters: the three arrows, the bare ground
const PFEIL: usize = 104;
const GRUND: usize = 108;

const GELB: [u8; 3] = [240, 190, 32];
const BLAU: [u8; 3] = [16, 62, 140];

fn zelle(c: char) -> usize {
    match c {
        ' '..='~' => c as usize - 32,
        'Ä' => 96, 'Ö' => 97, 'Ü' => 98, 'ä' => 99, 'ö' => 100, 'ü' => 101, 'ß' => 102,
        _ => 0,
    }
}

const UMLAUTE: [char; 7] = ['Ä', 'Ö', 'Ü', 'ä', 'ö', 'ü', 'ß'];

struct Schrift {
    rgba: Vec<u8>,
    /// how far on the next letter begins (texels)
    breit: Vec<f64>,
}

fn malen() -> Schrift {
    let style = &style::STYLE;
    let mut text = text::Text::new(style.fonts(), style.font_names());
    text.set_font(text::FONT_BOLD, PX << 8);
    let w = N * T;
    let mut s = Schrift { rgba: alloc::vec![255u8; w * w * 4], breit: alloc::vec![0.0; 128] };
    for (halbe, (grund, tinte)) in [(GELB, [14u8, 14, 14]), (BLAU, [240, 240, 238])].into_iter().enumerate() {
        let mut sf = Surface::new(w as i32, (w / 2) as i32, FMT_XRGB);
        let mut dc = Dc::new(w as i32, (w / 2) as i32);
        dc.begin(&sf);
        let farbe = |c: [u8; 3]| 0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
        dc.set_color(farbe(grund));
        dc.fill(&mut sf, 0, 0, w as i32, (w / 2) as i32);
        dc.set_color(farbe(tinte));
        for c in (' '..='~').chain(UMLAUTE) {
            let nr = zelle(c);
            let z = String::from(c);
            s.breit[nr] = text.width(&z) as f64;
            text.draw(&mut dc, &mut sf, (nr % N * T) as i32 + VOR, (nr / N * T) as i32 + FUSS, z.as_bytes());
        }
        // ---- the arrows: straight on, to the left, to the right
        for (i, dreht) in [0usize, 1, 2].into_iter().enumerate() {
            let nr = PFEIL + i;
            s.breit[nr] = 46.0;
            for y in 0..T {
                for x in 0..T {
                    let (u, v) = (x as f64 + 0.5 - 24.0, y as f64 + 0.5 - 30.0);
                    // (along it, across it)
                    let (l, q) = match dreht { 0 => (-v, u), 1 => (-u, v), _ => (u, v) };
                    if (-18.0..2.0).contains(&l) && q.abs() < 4.6 || (0.0..19.0).contains(&l) && q.abs() < (19.0 - l) * 0.86 {
                        let at = (nr / N * T + y) * sf.stride as usize + 4 * (nr % N * T + x);
                        sf.px[at..at + 3].copy_from_slice(&[tinte[2], tinte[1], tinte[0]]);
                    }
                }
            }
        }
        for y in 0..w / 2 {
            for x in 0..w {
                let (von, nach) = (y * sf.stride as usize + 4 * x, ((halbe * w / 2 + y) * w + x) * 4);
                (s.rgba[nach], s.rgba[nach + 1], s.rgba[nach + 2]) = (sf.px[von + 2], sf.px[von + 1], sf.px[von]);
            }
        }
    }
    s
}

static BREIT: SpinLock<Vec<f64>> = SpinLock::new(Vec::new());

/// the letters' picture (in the list of stoffe.rs)
pub fn stoff() -> Stoffbild {
    let s = malen();
    *BREIT.lock() = s.breit;
    let mut b = Stoffbild::bild(N * T, s.rgba);
    b.rau = 0.45;
    b
}

fn breite(z: &[usize]) -> f64 {
    let mut b = BREIT.lock();
    if b.is_empty() {
        *b = malen().breit;
    }
    z.iter().map(|&c| b[c]).sum()
}

/// every board of a land, by the squares of feines.rs
#[derive(Default)]
pub struct Tafeln {
    pub alle: Vec<Tafel>,
    pub in_zelle: BTreeMap<(i32, i32), Vec<u32>>,
}

impl Tafeln {
    pub fn neu(l: &Landstrich) -> Tafeln {
        let alle = crate::app::mit_werk(&|_, _| {}, |werk| schilder::tafeln(l, werk));
        let mut in_zelle: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
        for (i, t) in alle.iter().enumerate() {
            in_zelle.entry(feines::zelle(t.p.0 as f64, t.p.1 as f64)).or_default().push(i as u32);
        }
        Tafeln { alle, in_zelle }
    }
}

/// a line of letters: where its first one stands, the way it runs, where it looks; `h`: how high a capital is
fn zeile(b: &mut Bau, an: Vec3, r: Vec3, nach: Vec3, h: f64, z: &[usize], blau: bool) {
    let m = h / GROSS;
    let mut x = 0.0;
    for &c in z {
        let w = breite(&[c]);
        if c != 0 {
            let (u, v) = (((c % N) * T) as f64, ((c / N) * T + if blau { N * T / 2 } else { 0 }) as f64);
            let e = |a: f64, y: f64| an + r * ((x + a - VOR as f64) * m) + Vec3::new(0.0, (FUSS as f64 - y) * m, 0.0);
            let t = |a: f64, y: f64| [(u + a) / (N * T) as f64, (v + y) / (N * T) as f64];
            let (a1, y0, y1) = ((w + 2.0 * VOR as f64).min(T as f64 - 1.0), 4.0, T as f64 - 3.0);
            b.viereck(st::SCHRIFT, Wann::Immer, [e(1.0, y1), e(a1, y1), e(a1, y0), e(1.0, y0)], nach, [t(1.0, y1), t(a1, y1), t(a1, y0), t(1.0, y0)]);
        }
        x += w;
    }
}

/// the ground of a board: from x0 to x1 along r, y0 to y1 over m
fn flaeche(b: &mut Bau, m: Vec3, r: Vec3, nach: Vec3, x: [f64; 2], y: [f64; 2], blau: bool) {
    let e = |a: f64, h: f64| m + r * a + Vec3::new(0.0, h, 0.0);
    let t = |a: f64, h: f64| [((GRUND % N) as f64 + 0.3 + 0.4 * a) / N as f64, ((GRUND / N) as f64 + if blau { N as f64 / 2.0 } else { 0.0 } + 0.3 + 0.4 * h) / N as f64];
    b.viereck(st::SCHRIFT, Wann::Immer, [e(x[0], y[0]), e(x[1], y[0]), e(x[1], y[1]), e(x[0], y[1])], nach, [t(0.0, 1.0), t(1.0, 1.0), t(1.0, 0.0), t(0.0, 0.0)]);
}

fn glatt(b: &mut Bau, stoff: Stoff, e: [Vec3; 4], nach: Vec3) {
    b.viereck(stoff, Wann::Immer, e, nach, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
}

/// a line's letters: an arrow, the words, the kilometres
fn buchstaben(z: &Zeile) -> (Option<usize>, Vec<usize>, Vec<usize>) {
    let pfeil = match z.hin { Richtung::Gerade => Some(PFEIL), Richtung::Links => Some(PFEIL + 1), Richtung::Rechts => Some(PFEIL + 2), Richtung::Keine => None };
    let km = if z.km > 0 { alloc::format!("{}", z.km).chars().map(zelle).collect() } else { Vec::new() };
    (pfeil, z.text.chars().map(zelle).collect(), km)
}

/// a board of lines on two posts
fn tafel(b: &mut Bau, o: Vec3, nach: Vec3, hoch: f64, zeilen: &[Zeile], h: f64, blau: bool) -> [f64; 2] {
    let r = Vec3::new(nach.z, 0.0, -nach.x);
    let m = h / GROSS;
    let teile: Vec<_> = zeilen.iter().map(buchstaben).collect();
    let pfeile = if teile.iter().any(|t| t.0.is_some()) { 56.0 * m } else { 0.0 };
    let zahlen = teile.iter().map(|t| breite(&t.2)).fold(0.0, f64::max) * m;
    let worte = teile.iter().map(|t| breite(&t.1)).fold(0.0, f64::max) * m;
    let rand = 0.75 * h;
    let halb = 0.5 * (pfeile + worte + zahlen + if zahlen > 0.0 { 1.2 * h } else { 0.0 }) + rand;
    let je = 1.85 * h;
    let ganz = je * zeilen.len() as f64 + 0.9 * h;
    let vorn = o + nach * 0.075;
    // ---- a dark edge, the board, its back
    let e = |a: f64, y: f64, z: f64| o + r * a + Vec3::new(0.0, y, 0.0) + nach * z;
    let s = 0.028;
    glatt(b, if blau { st::STAHL_GRAU } else { st::SCHWARZ }, [e(-halb - s, hoch - s, 0.070), e(halb + s, hoch - s, 0.070), e(halb + s, hoch + ganz + s, 0.070), e(-halb - s, hoch + ganz + s, 0.070)], nach);
    flaeche(b, vorn, r, nach, [-halb, halb], [hoch, hoch + ganz], blau);
    glatt(b, st::STAHL_GRAU, [e(halb + s, hoch - s, 0.05), e(-halb - s, hoch - s, 0.05), e(-halb - s, hoch + ganz + s, 0.05), e(halb + s, hoch + ganz + s, 0.05)], nach * -1.0);
    for (i, (pfeil, wort, zahl)) in teile.iter().enumerate() {
        let y = hoch + ganz - 0.45 * h - je * i as f64 - 1.35 * h;
        let an = |x: f64| vorn + r * x + Vec3::new(0.0, y, 0.0) + nach * 0.004;
        if let Some(p) = pfeil {
            zeile(b, an(-halb + rand), r, nach, h, &[*p], blau);
        }
        zeile(b, an(-halb + rand + pfeile), r, nach, h, wort, blau);
        if !zahl.is_empty() {
            zeile(b, an(halb - rand - breite(zahl) * m), r, nach, h, zahl, blau);
        }
    }
    for z in [-0.72, 0.72] {
        let p = o + r * (z * halb);
        saeule(b, st::STAHL_GRAU, Wann::Immer, p - Vec3::new(0.0, 0.5, 0.0), o.y + hoch + ganz, [0.045, 0.045], 6, 1.0);
    }
    [halb, ganz]
}

/// one of the boards
fn bauen(b: &mut Bau, l: &'static Landstrich, t: &Tafel) {
    let o = Vec3::new(t.p.0 as f64, boden(l, t.p.0 as f64, t.p.1 as f64), t.p.1 as f64);
    let nach = Vec3::new(t.nach.0 as f64, 0.0, t.nach.1 as f64);
    let hoch = t.hoch as f64;
    match t.art {
        Tafelart::Ort => {
            let h = 0.17;
            let [halb, ganz] = tafel(b, o, nach, hoch, &t.zeilen, h, false);
            // ---- from behind: the same, struck out in red
            let hin = nach * -1.0;
            let r = Vec3::new(hin.z, 0.0, -hin.x);
            let von = o - hin * 0.045;
            let vorn = von + hin * 0.004;
            flaeche(b, vorn, r, hin, [-halb, halb], [hoch, hoch + ganz], false);
            let wort = buchstaben(&t.zeilen[0]).1;
            zeile(b, vorn + r * (-0.5 * breite(&wort) * h / GROSS) + Vec3::new(0.0, hoch + 0.5 * ganz - 0.45 * h, 0.0) + hin * 0.004, r, hin, h, &wort, false);
            let q = |x: f64, y: f64| vorn + r * x + Vec3::new(0.0, hoch + y, 0.0) + hin * 0.009;
            let d = 0.045;
            glatt(b, st::ROT, [q(-halb + 0.03, 0.03), q(-halb + 0.03 + 2.0 * d, 0.03), q(halb - 0.03, ganz - 0.03), q(halb - 0.03 - 2.0 * d, ganz - 0.03)], hin);
        }
        Tafelart::Pfeil => {
            let h = 0.135;
            let m = h / GROSS;
            let mut z = buchstaben(&t.zeilen[0]);
            z.1.extend([0, 0]);
            z.1.append(&mut z.2);
            let lang = breite(&z.1) * m + 0.30;
            let (von, halb, spitz) = (0.10, 0.165, 0.20);
            for seite in [1.0, -1.0] {
                // (its face; to the right of who reads it lies its point, or its post)
                let n = Vec3::new(nach.z, 0.0, -nach.x) * seite;
                let r = Vec3::new(n.z, 0.0, -n.x);
                let e = |x: f64, y: f64, a: f64| o + nach * x + Vec3::new(0.0, hoch + halb + y, 0.0) + n * a;
                let (x0, x1) = (von, von + lang);
                let ecken = |s: f64, a: f64| if seite < 0.0 { ([e(x0 - s, -halb - s, a), e(x1, -halb - s, a), e(x1, halb + s, a), e(x0 - s, halb + s, a)], [e(x1, -halb - s, a), e(x1 + spitz + s, 0.0, a), e(x1 + spitz + s, 0.0, a), e(x1, halb + s, a)]) } else { ([e(x1, -halb - s, a), e(x0 - s, -halb - s, a), e(x0 - s, halb + s, a), e(x1, halb + s, a)], [e(x1 + spitz + s, 0.0, a), e(x1, -halb - s, a), e(x1, halb + s, a), e(x1 + spitz + s, 0.0, a)]) };
                let (rand, spitze) = ecken(0.022, 0.012);
                glatt(b, st::SCHWARZ, rand, n);
                glatt(b, st::SCHWARZ, spitze, n);
                let (grund, spitze) = ecken(0.0, 0.016);
                let k = [((GRUND % N) as f64 + 0.5) / N as f64, ((GRUND / N) as f64 + 0.5) / N as f64];
                b.viereck(st::SCHRIFT, Wann::Immer, grund, n, [k; 4]);
                b.viereck(st::SCHRIFT, Wann::Immer, spitze, n, [k; 4]);
                let links = if seite < 0.0 { x0 + 0.12 } else { x1 - 0.06 };
                zeile(b, e(links, -0.5 * h, 0.020), r, n, h, &z.1, false);
            }
            saeule(b, st::STAHL_GRAU, Wann::Immer, o - Vec3::new(0.0, 0.5, 0.0), o.y + hoch + 2.0 * halb + 0.05, [0.05, 0.05], 6, 1.0);
        }
        Tafelart::Vorweg => { tafel(b, o, nach, hoch, &t.zeilen, 0.21, false); }
        Tafelart::Ankuendigung => { tafel(b, o, nach, hoch, &t.zeilen, 0.36, true); }
        Tafelart::Entfernung => { tafel(b, o, nach, hoch, &t.zeilen, 0.34, true); }
        Tafelart::Ausfahrt => { tafel(b, o, nach, hoch, &t.zeilen, 0.30, true); }
    }
}

/// the boards of a square
pub fn fein(w: &Welt, b: &mut Bau, z: &Zelle) {
    let rand = w.rand();
    for &n in w.tafeln.in_zelle.get(&z.nr).map_or(&[][..], |v| &v[..]) {
        let t = &w.tafeln.alle[n as usize];
        if !auf_karte(t.p.0 as f64, t.p.1 as f64) {
            let o = Vec3::new(t.p.0 as f64, boden(w.l, t.p.0 as f64, t.p.1 as f64), t.p.1 as f64);
            super::zubehoer::oder_liegt(b, &rand, o, |b| bauen(b, w.l, t));
        }
    }
}

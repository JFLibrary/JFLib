// bild_land/baeume -- the trees of the region as models: made here from their measures (wuchs.rs) and painted twigs (blatt.rs), each with two coarser
// steps and its pictures from all sides (render3d's impostors); pines, birches and junipers are the training area's own (bild_munster.rs).  Woods,
// hedges, rows (wald/) and the gardens of the places (haeuser/) stand on the same ones
//
//   SORTEN     the models: what grows how, their measures
//   Baeume     them on the GPU, the kinds' colours; `wahl` a tree's model, `nah` and `fern` what of it goes into the scene
//   Vorrat     what of them can be worked out without the renderer (on many cores)

pub mod blatt;
pub mod wuchs;

use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::baeume::{voll, Wuchs};
use landstrich::typen::Baumart;
use render3d::impostor::{bake, ImpostorBake, ImpostorPart};
use render3d::{AlphaClass, Instance, InstanceId, Leaves, Lod, Material, MaterialDesc, MaterialId, MeshId, MeshViews, Renderer, Sampling, Scene, TexelFormat, TextureData, TextureId, TextureLevels, TextureRef, Transform};
use rt::sync::SpinLock;

use self::blatt::Rinde;
use self::wuchs::{Baumnetz, Laub, Nadel, STUFEN};
use super::netz_hin;
use crate::bild_weite::Netz;
use super::wald::dach::{kronenbild, Kronen, Muster};

/// (public to bild_munster.rs) a baked model: its parts
pub type Fertig = Vec<(MeshId, MaterialId)>;

/// a step in u darkens a card so much (render3d Leaves::step); how much of the sun goes through broad leaves, through needles
const STUFE: f32 = 0.105;
const DURCH: [f32; 2] = [0.62, 0.42];
/// the next step takes over where a card is so many times as far away as it is large; the picture where the tree's sphere is so small against the
/// height of what one sees (large ones, small ones); below WEG there is nothing
const AB: [f32; STUFEN - 1] = [22.0, 50.0];
const AB_BILD: [f32; 2] = [0.140, 0.080];
const WEG: f32 = 0.0030;
/// the pictures: directions a side, texels each
const BILDER: [u32; 2] = [8, 128];
const BILDER_KLEIN: [u32; 2] = [8, 64];

#[derive(Clone, Copy)]
enum Bauart {
    Laub(Laub),
    Nadel(Nadel),
    /// height, radius, clumps, cards in each, a card's size, the field
    Busch(f32, f32, i32, i32, f32, u8),
    /// height, radius, the trunk's
    Weide(f32, f32, f32),
    Tot(f32, f32, bool),
}

struct Sorte {
    bau: Bauart,
    varianten: u32,
    rinde: Rinde,
    /// the bark's colour (linear, times its picture)
    holz: [f32; 3],
    /// how it looks from afar must be known finely
    gross: bool,
}

/// the models' numbers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum S {
    FichteWald, FichteFrei, FichteJung, Tanne, Laerche,
    BucheWald, BucheFrei, LaubJung, EicheWald, EicheFrei, AhornWald, AhornFrei, LindeWald, LindeFrei, EscheWald, EscheFrei, Erle, Weide, Pappel, Apfel, Birne,
    Strauch, Hasel, Latsche, Eibe, TotNadel, TotLaub,
}
const ZAHL: usize = S::TotLaub as usize + 1;

fn sorte(n: usize) -> Sorte {
    use blatt::*;
    let laub = |hoch, ab, breit, wo, voll, stamm, gabel, zinken, klumpen, je, karte, dick, feld, steil, flach, haengt, krumm| Bauart::Laub(Laub { hoch, ab, breit, wo, voll, stamm, gabel, zinken, klumpen, je, karte, dick, feld, steil, flach, haengt, krumm });
    let nadel = |hoch, ab, breit, spitz, stamm, je, zahl, unten, oben, haengt, feld, vorhang, duerr| Bauart::Nadel(Nadel { hoch, ab, breit, spitz, stamm, je, zahl, unten, oben, haengt, feld, vorhang, duerr });
    let s = |bau, varianten, rinde, holz, gross| Sorte { bau, varianten, rinde, holz, gross };
    let buche = [1.0, 1.0, 1.0];
    let grau = [0.92, 0.92, 0.92];
    match n {
        //                                          high   from  wide  tip   trunk  whorl    low    top   hang
        n if n == S::FichteWald as usize => s(nadel(26.0, 11.5, 2.35, 0.80, 0.187, 0.62, 5, -0.30, 0.85, 0.62, F_FICHTE, true, 46), 3, Rinde::Fichte, [1.0, 1.0, 1.0], true),
        n if n == S::FichteFrei as usize => s(nadel(21.0, 0.5, 3.6, 0.92, 0.235, 0.66, 6, -0.22, 0.85, 0.66, F_FICHTE, true, 0), 2, Rinde::Fichte, [1.0, 1.0, 1.0], true),
        n if n == S::FichteJung as usize => s(nadel(4.5, 0.12, 1.25, 0.95, 0.030, 0.30, 5, 0.05, 1.1, 0.25, F_FICHTE, false, 0), 2, Rinde::Fichte, [0.9, 0.9, 0.9], false),
        n if n == S::Tanne as usize => s(nadel(27.0, 10.5, 2.7, 0.55, 0.195, 0.70, 5, -0.10, 0.50, 0.15, F_TANNE, false, 26), 2, Rinde::Buche, [0.80, 0.80, 0.78], true),
        n if n == S::Laerche as usize => s(nadel(25.0, 9.0, 2.7, 0.75, 0.200, 0.74, 4, -0.12, 0.70, 0.45, F_LAERCHE, false, 20), 2, Rinde::Fichte, [1.25, 1.12, 1.0], true),
        //                                          high   from  wide  at    full  trunk  parts into   clumps    card  clump leaf    steep level hang  crooked
        n if n == S::BucheWald as usize => s(laub(27.0, 14.0, 3.7, 0.52, 0.95, 0.256, 0.58, 3, 38, 11, 1.65, 1.05, F_BUCHE, 1.15, 0.55, 0.05, 0.10), 3, Rinde::Buche, buche, true),
        n if n == S::BucheFrei as usize => s(laub(22.0, 2.4, 7.0, 0.42, 1.0, 0.324, 0.22, 4, 78, 11, 2.0, 1.45, F_BUCHE, 0.75, 0.55, 0.12, 0.16), 2, Rinde::Buche, buche, true),
        n if n == S::LaubJung as usize => s(laub(4.0, 0.5, 1.25, 0.45, 0.8, 0.030, 0.55, 1, 17, 7, 0.90, 0.36, F_BUCHE, 0.55, 0.60, 0.0, 0.04), 2, Rinde::Buche, buche, false),
        n if n == S::EicheWald as usize => s(laub(23.0, 10.5, 4.3, 0.55, 1.0, 0.287, 0.50, 3, 36, 10, 1.70, 1.15, F_EICHE, 0.65, 0.10, 0.0, 0.26), 2, Rinde::Eiche, [1.0; 3], true),
        n if n == S::EicheFrei as usize => s(laub(18.0, 3.4, 8.2, 0.50, 1.0, 0.349, 0.24, 5, 80, 11, 2.05, 1.60, F_EICHE, 0.42, 0.10, 0.0, 0.42), 2, Rinde::Eiche, [1.0; 3], true),
        n if n == S::AhornWald as usize => s(laub(24.0, 11.5, 3.6, 0.50, 1.0, 0.228, 0.52, 2, 34, 11, 1.65, 1.10, F_AHORN, 1.0, 0.25, 0.05, 0.12), 1, Rinde::Esche, grau, true),
        n if n == S::AhornFrei as usize => s(laub(16.0, 3.0, 5.4, 0.48, 1.0, 0.236, 0.28, 4, 62, 11, 1.70, 1.25, F_AHORN, 0.85, 0.25, 0.05, 0.14), 2, Rinde::Esche, grau, true),
        n if n == S::LindeWald as usize => s(laub(23.0, 10.5, 3.5, 0.46, 0.92, 0.218, 0.60, 2, 34, 11, 1.60, 1.05, F_LINDE, 1.0, 0.35, 0.15, 0.10), 1, Rinde::Esche, [0.86, 0.86, 0.88], true),
        n if n == S::LindeFrei as usize => s(laub(17.0, 2.7, 5.3, 0.40, 0.88, 0.250, 0.26, 3, 68, 11, 1.70, 1.25, F_LINDE, 0.95, 0.30, 0.20, 0.12), 2, Rinde::Esche, [0.86, 0.86, 0.88], true),
        n if n == S::EscheWald as usize => s(laub(25.0, 13.0, 3.5, 0.55, 0.95, 0.238, 0.56, 3, 30, 10, 1.80, 1.10, F_ESCHE, 1.2, 0.0, 0.10, 0.14), 1, Rinde::Esche, [1.1, 1.1, 1.05], true),
        n if n == S::EscheFrei as usize => s(laub(17.0, 4.0, 5.0, 0.52, 0.95, 0.250, 0.32, 4, 52, 10, 1.90, 1.25, F_ESCHE, 1.0, 0.0, 0.10, 0.18), 1, Rinde::Esche, [1.1, 1.1, 1.05], true),
        n if n == S::Erle as usize => s(laub(17.0, 4.6, 2.8, 0.38, 0.62, 0.136, 0.80, 1, 40, 9, 1.35, 0.85, F_LINDE, 0.55, 0.20, 0.0, 0.10), 2, Rinde::Esche, [0.62, 0.60, 0.58], true),
        n if n == S::Weide as usize => s(Bauart::Weide(11.5, 5.2, 0.38), 2, Rinde::Eiche, [1.05, 1.02, 0.95], true),
        n if n == S::Pappel as usize => s(laub(25.0, 2.2, 1.9, 0.42, 0.72, 0.275, 0.86, 1, 60, 9, 1.35, 0.75, F_PAPPEL, 2.6, 0.0, -0.45, 0.06), 2, Rinde::Eiche, [1.1, 1.08, 1.0], true),
        n if n == S::Apfel as usize => s(laub(5.2, 1.5, 2.5, 0.50, 1.0, 0.099, 0.32, 4, 30, 9, 0.95, 0.55, F_APFEL, 0.55, 0.10, 0.10, 0.10), 2, Rinde::Esche, [0.80, 0.78, 0.74], false),
        n if n == S::Birne as usize => s(laub(7.0, 1.8, 2.1, 0.42, 0.85, 0.133, 0.42, 3, 32, 9, 1.0, 0.58, F_LINDE, 0.95, 0.10, 0.0, 0.08), 1, Rinde::Esche, [0.72, 0.68, 0.64], false),
        n if n == S::Strauch as usize => s(Bauart::Busch(2.3, 1.45, 21, 9, 0.85, F_BUSCH), 3, Rinde::Esche, [0.8, 0.74, 0.66], false),
        n if n == S::Hasel as usize => s(Bauart::Busch(4.4, 1.9, 24, 9, 1.05, F_LINDE), 2, Rinde::Buche, [0.72, 0.64, 0.52], false),
        n if n == S::Latsche as usize => s(Bauart::Busch(1.8, 1.9, 22, 8, 0.80, F_KIEFER), 2, Rinde::Fichte, [0.9, 0.85, 0.8], false),
        n if n == S::Eibe as usize => s(Bauart::Busch(6.0, 2.1, 34, 9, 1.10, F_TANNE), 1, Rinde::Fichte, [1.0, 0.8, 0.7], false),
        n if n == S::TotNadel as usize => s(Bauart::Tot(17.0, 0.145, true), 2, Rinde::Tot, [1.0; 3], false),
        _ => s(Bauart::Tot(13.0, 0.160, false), 2, Rinde::Tot, [1.0; 3], false),
    }
}

impl Sorte {
    /// how large its cards are (m)
    fn karte(&self) -> f32 {
        match self.bau { Bauart::Laub(l) => l.karte, Bauart::Nadel(n) => 0.75 * n.breit, Bauart::Busch(.., k, _) => k, Bauart::Weide(..) => 1.6, Bauart::Tot(..) => 1.2 }
    }

    fn hoch(&self) -> f32 {
        match self.bau { Bauart::Laub(l) => l.hoch, Bauart::Nadel(n) => n.hoch, Bauart::Busch(h, ..) | Bauart::Weide(h, ..) | Bauart::Tot(h, ..) => h }
    }

    fn netz(&self, salz: u32, grob: usize) -> Baumnetz {
        match self.bau {
            Bauart::Laub(l) => wuchs::laubbaum(&l, salz, grob),
            Bauart::Nadel(n) => wuchs::nadelbaum(&n, salz, grob),
            Bauart::Busch(h, b, k, je, karte, f) => wuchs::busch(h, b, k, je, karte, f, salz, grob),
            Bauart::Weide(h, b, s) => wuchs::weide(h, b, s, salz, grob),
            Bauart::Tot(h, s, nadel) => wuchs::tot(h, s, nadel, salz, grob),
        }
    }
}

/// the kinds' colours (linear, times the painted leaves)
fn ton(a: Baumart) -> [f32; 3] {
    use Baumart as B;
    match a {
        B::Fichte => [0.92, 0.98, 0.90],
        B::Tanne => [0.80, 0.94, 0.96],
        B::Laerche => [1.0, 1.0, 0.90],
        B::Buche => [0.98, 1.06, 0.92],
        B::Eiche => [1.0, 0.98, 0.90],
        B::Ahorn => [1.02, 1.04, 0.92],
        B::Linde => [0.98, 1.02, 0.92],
        B::Kastanie => [0.78, 0.86, 0.76],
        B::Esche => [0.92, 0.98, 0.94],
        B::Erle => [0.66, 0.78, 0.66],
        B::Birke => [1.10, 1.10, 0.90],
        B::Weide => [1.0, 1.0, 1.0],
        B::Pappel => [0.96, 1.0, 0.96],
        B::Apfel => [1.0, 1.0, 1.0],
        B::Birne => [0.84, 0.94, 0.80],
        B::Kirsche => [1.04, 0.96, 0.80],
        B::Kiefer => [0.9, 1.0, 0.95],
        B::Eibe => [0.66, 0.70, 0.62],
        B::Strauch => [1.0, 1.0, 0.96],
        B::Hasel => [1.06, 1.06, 0.92],
        B::Latsche => [0.86, 0.98, 0.76],
        B::Wacholder => [0.86, 0.96, 1.0],
    }
}
const ARTEN: usize = Baumart::Wacholder as usize + 1;
/// no two trees are of one green
const TOENE: [[f32; 3]; 4] = [[1.0, 1.0, 1.0], [0.84, 0.88, 0.90], [1.14, 1.09, 0.92], [0.93, 0.97, 0.82]];

/// which model a tree takes, which of its variants, how large against it
#[derive(Clone, Copy, Debug)]
pub struct Wahl {
    pub modell: u16,
    pub gross: f32,
    pub art: u8,
    pub ton: u8,
}

enum Teilstoff {
    Fest(MaterialId),
    Laub,
}

struct Modell {
    teile: Vec<(MeshId, Teilstoff)>,
    /// its pictures, the material they go with (None: the kind's leaves)
    bild: Option<(MeshId, Option<MaterialId>)>,
}

/// which models there are: who chooses one needs no more
#[derive(Clone, Debug)]
pub struct Tafel {
    /// where each kind's variants begin, how many there are; pines, birches, junipers behind them
    ab: [(u16, u16); ZAHL + 3],
    /// how high each model is
    hoch: Vec<f32>,
}

pub struct Baeume {
    modelle: Vec<Modell>,
    pub tafel: Arc<Tafel>,
    laub: Vec<[MaterialId; TOENE.len()]>,
    /// the twigs' picture for what grows on the ground (grund.rs)
    pub blaetter: MaterialId,
    /// the barks by themselves (Rinde's order)
    pub rinden: Vec<MaterialId>,
    pub dreiecke: usize,
    /// (for the measurements) bytes of its textures
    pub bytes: u64,
}

fn radius(p: &[[f32; 3]]) -> f32 {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in p {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
        }
    }
    let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    0.5 * landstrich::math::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
}

/// a texture's levels, as blocks where the GPU takes them
pub struct Bild {
    n: u32,
    srgb: bool,
    bc7: bool,
    stufen: Vec<Vec<u8>>,
}

impl Bild {
    pub fn neu(n: usize, srgb: bool, bc7: bool, stufen: Vec<Vec<u8>>, gut: u32) -> Bild {
        let stufen = if bc7 { stufen.iter().enumerate().map(|(k, p)| render3d::rgba_to_bc7(p, (n >> k).max(1) as u32, gut).unwrap_or_default()).collect() } else { stufen };
        Bild { n: n as u32, srgb, bc7, stufen }
    }

    pub fn mit<T>(&self, f: impl FnOnce(&TextureLevels) -> T) -> T {
        let l: Vec<&[u8]> = self.stufen.iter().map(|s| &s[..]).collect();
        f(&TextureLevels { size: self.n, format: if self.bc7 { TexelFormat::Bc7 } else { TexelFormat::Rgba8 }, srgb: self.srgb, levels: &l })
    }

    fn bytes(&self) -> u64 {
        self.stufen.iter().map(|s| s.len() as u64).sum()
    }
}

/// a variant worked out: its meshes, its pictures' texels
struct Gerechnet {
    netze: Vec<Baumnetz>,
    bild: Option<(ImpostorBake, f32, Bild, Bild)>,
    /// what throws its crown's shadow
    schatten: Netz,
}

/// what a renderer is not needed for
pub struct Vorrat {
    blaetter: Bild,
    rinden: Vec<(Bild, Bild)>,
    sorten: Vec<Vec<Gerechnet>>,
}

/// a crown's pictures from all sides
fn rechnen(s: &Sorte, n: &Baumnetz, laub: &[u8], laub_n: usize, bc7: bool) -> Option<(ImpostorBake, f32, Bild, Bild)> {
    let mut teile: Vec<ImpostorPart> = Vec::new();
    // (the leaves by how deep they hang)
    let mut tief: Vec<Vec<u32>> = alloc::vec![Vec::new(); 7];
    for t in n.laub.3.chunks_exact(3) {
        tief[(n.laub.2[t[0] as usize][0] as usize).min(6)].extend(t);
    }
    for (k, i) in tief.iter().enumerate().filter(|t| !t.1.is_empty()) {
        let h = 1.0 - STUFE * k as f32;
        teile.push(ImpostorPart { positions: &n.laub.0, normals: &n.laub.1, uvs: &n.laub.2, indices: i, base_color: [h, h, h, 1.0], texture: Some(TextureData { width: laub_n as u32, height: laub_n as u32, rgba: laub, srgb: true, nearest: true }), alpha_cutoff: Some(0.5) });
    }
    let m = match s.rinde { Rinde::Buche => [0.170, 0.168, 0.145], Rinde::Eiche => [0.165, 0.140, 0.105], Rinde::Fichte => [0.150, 0.118, 0.088], Rinde::Esche => [0.175, 0.165, 0.135], Rinde::Tot => [0.150, 0.138, 0.113] };
    if !n.holz.3.is_empty() {
        teile.push(ImpostorPart { positions: &n.holz.0, normals: &n.holz.1, uvs: &n.holz.2, indices: &n.holz.3, base_color: [m[0] * s.holz[0], m[1] * s.holz[1], m[2] * s.holz[2], 1.0], texture: None, alpha_cutoff: None });
    }
    let [f, g] = if s.gross { BILDER } else { BILDER_KLEIN };
    let mut b = bake(&teile, f, g)?;
    let breit = b.broad();
    let seite = b.atlas() as usize;
    let farbe = Bild::neu(seite, true, bc7, blatt::stufen(seite, f as usize, core::mem::take(&mut b.albedo)), 1);
    let normal = core::mem::take(&mut b.normal);
    let normal = Bild::neu(seite, false, bc7, render3d::mip_chain(&TextureData { width: seite as u32, height: seite as u32, rgba: &normal, srgb: false, nearest: false }), 1);
    Some((b, breit, farbe, normal))
}

impl Vorrat {
    pub fn neu(bc7: bool) -> Vorrat {
        let stufen = blatt::stufen(blatt::N, 4, blatt::blaetter());
        // (the pictures' texels are some decimetres: a level of about their size)
        let k = 3;
        let klein = stufen[k].clone();
        let fertig = SpinLock::new(Vec::new());
        let stoffe = SpinLock::new((None, Vec::new()));
        let liste: Vec<(usize, u32)> = (0..ZAHL).flat_map(|n| (0..sorte(n).varianten).map(move |v| (n, v))).collect();
        let _ = plat::parallel_for(liste.len() + 1 + blatt::RINDEN, &|i, _| {
            if i < liste.len() {
                let (n, v) = liste[i];
                let s = sorte(n);
                let netze: Vec<Baumnetz> = (0..STUFEN).map(|g| s.netz(n as u32 * 131 + v * 17 + 5, g)).collect();
                let bild = rechnen(&s, &netze[0], &klein, blatt::N >> k, bc7);
                let schatten = wuchs::schatten(&netze[1].laub);
                fertig.lock().push((i, Gerechnet { netze, bild, schatten }));
            } else if i == liste.len() {
                let b = Bild::neu(blatt::N, true, bc7, stufen.clone(), 2);
                stoffe.lock().0 = Some(b);
            } else {
                let n = i - liste.len() - 1;
                let r = [Rinde::Buche, Rinde::Eiche, Rinde::Fichte, Rinde::Esche, Rinde::Tot][n];
                let (f, q) = blatt::rinde(r);
                let m = blatt::RINDE_N;
                let l = |p: &[u8], srgb: bool| Bild::neu(m, srgb, bc7, render3d::mip_chain(&TextureData { width: m as u32, height: m as u32, rgba: p, srgb, nearest: false }), 2);
                let b = (l(&f, true), l(&q, false));
                stoffe.lock().1.push((n, b));
            }
        });
        let mut fertig = core::mem::take(&mut *fertig.lock());
        fertig.sort_unstable_by_key(|f| f.0);
        let mut sorten: Vec<Vec<Gerechnet>> = (0..ZAHL).map(|_| Vec::new()).collect();
        for (i, g) in fertig {
            sorten[liste[i].0].push(g);
        }
        let (blaetter, mut rinden) = core::mem::take(&mut *stoffe.lock());
        rinden.sort_unstable_by_key(|r| r.0);
        Vorrat { blaetter: blaetter.unwrap_or(Bild { n: 0, srgb: true, bc7, stufen: Vec::new() }), rinden: rinden.into_iter().map(|r| r.1).collect(), sorten }
    }
}

impl Baeume {
    /// `fertig`: the training area's pines, birches, junipers, each kind's variants (meshes of their own: here they throw other shadows)
    pub fn neu(r: &mut Renderer, v: Vorrat, fertig: [Vec<Fertig>; 3]) -> gpu::Result<Baeume> {
        let mut bytes = v.blaetter.bytes();
        let bild = |r: &mut Renderer, b: &Bild| -> gpu::Result<TextureRef> { let t: TextureId = b.mit(|l| r.add_texture_levels(l))?; Ok(TextureRef { texture: t, sampling: Sampling::LINEAR }) };
        let blaetter = bild(r, &v.blaetter)?;
        // ---- the kinds' leaves
        let arten = {
            use Baumart as B;
            [B::Linde, B::Kastanie, B::Ahorn, B::Eiche, B::Buche, B::Birke, B::Erle, B::Weide, B::Pappel, B::Esche, B::Apfel, B::Birne, B::Kirsche, B::Fichte, B::Tanne, B::Kiefer, B::Laerche, B::Eibe, B::Strauch, B::Hasel, B::Latsche, B::Wacholder]
        };
        let mut laub = Vec::with_capacity(ARTEN);
        for a in arten {
            let mut m = [MaterialId(0); TOENE.len()];
            for (k, t) in TOENE.iter().enumerate() {
                let f = ton(a);
                let mut s = Material::textured(blaetter);
                s.base_color = [f[0] * t[0], f[1] * t[1], f[2] * t[2], 1.0];
                (s.roughness, s.alpha_cutoff) = (0.9, Some(0.5));
                let mut d = MaterialDesc::new(s);
                (d.double_sided, d.leaves) = (true, Some(Leaves::new(DURCH[usize::from(a.nadel())], STUFE)));
                m[k] = r.add_material_desc(&d)?;
            }
            laub.push(m);
        }
        let mut rinden = Vec::new();
        for (f, n) in &v.rinden {
            bytes += f.bytes() + n.bytes();
            rinden.push((bild(r, f)?, bild(r, n)?));
        }
        let mut allein = Vec::new();
        for (f, n) in &rinden {
            let mut m = Material::textured(*f);
            (m.normal_texture, m.roughness) = (Some(*n), 0.92);
            allein.push(r.add_material(&m)?);
        }
        let mut tafel = Tafel { ab: [(0, 0); ZAHL + 3], hoch: Vec::new() };
        let mut m = Material::textured(blaetter);
        (m.roughness, m.alpha_cutoff) = (0.9, Some(0.5));
        let mut d = MaterialDesc::new(m);
        d.double_sided = true;
        let blaetter = r.add_material_desc(&d)?;
        let mut out = Baeume { modelle: Vec::new(), tafel: Arc::new(tafel.clone()), laub, blaetter, rinden: allein, dreiecke: 0, bytes };
        for (n, varianten) in v.sorten.into_iter().enumerate() {
            let s = sorte(n);
            let mut m = Material::color(s.holz[0], s.holz[1], s.holz[2]);
            let (f, q) = rinden[s.rinde as usize];
            (m.base_color_texture, m.normal_texture, m.roughness) = (Some(f), Some(q), 0.92);
            let holz = r.add_material(&m)?;
            tafel.ab[n] = (out.modelle.len() as u16, varianten.len() as u16);
            for g in varianten {
                let bild = match &g.bild {
                    Some((b, breit, f, q)) => {
                        out.bytes += f.bytes() + q.bytes();
                        Some(f.mit(|f| q.mit(|q| r.add_impostor_levels(b, *breit, f, q)))?)
                    }
                    None => None,
                };
                let ganz = g.bild.as_ref().map_or_else(|| radius(&g.netze[0].laub.0), |b| b.0.radius).max(1e-3);
                let mut teile = Vec::new();
                // (how small it is follows from the whole: its parts go together.  The wood a little later than the leaves: they overlap)
                for laub in [true, false] {
                    let netz = |k: usize| if laub { &g.netze[k].laub } else { &g.netze[k].holz };
                    if netz(0).3.is_empty() {
                        continue;
                    }
                    let mut ids = Vec::new();
                    for k in 0..STUFEN {
                        out.dreiecke += netz(k).3.len() / 3;
                        ids.push(if netz(k).3.is_empty() { None } else { Some(netz_hin(r, netz(k))?) });
                    }
                    let Some(erst) = ids[0] else { continue };
                    let bei = |k: usize| ganz * 1.732 / (AB[k] * s.karte());
                    let zum_bild = AB_BILD[usize::from(!s.gross)];
                    let mut l = alloc::vec![Lod { mesh: ids[1], below: bei(0) }, Lod { mesh: ids[2], below: bei(1) }];
                    l.retain(|l| l.below > 1.1 * zum_bild);
                    let traegt = laub || g.netze[0].laub.3.is_empty();
                    l.push(Lod { mesh: if traegt { bild } else { None }, below: zum_bild });
                    if traegt && bild.is_some() {
                        l.push(Lod { mesh: None, below: WEG });
                    }
                    r.set_lods(erst, &l)?;
                    // (the sphere that counts is the one round all of them)
                    let k = (r.cull_sphere(erst).map_or(1.0, |s| s.1) as f32 / ganz) * if traegt { 1.0 } else { 0.94 };
                    for x in &mut l {
                        x.below *= k;
                    }
                    r.set_lods(erst, &l)?;
                    teile.push((erst, if laub { Teilstoff::Laub } else { Teilstoff::Fest(holz) }));
                    // (a crown throws the shadow of plain faces, no texels to look at: what is finer than they are the sun's disc blurs from up there)
                    if laub && !g.schatten.3.is_empty() {
                        let schatten = netz_hin(r, &g.schatten)?;
                        r.set_mesh_views(erst, MeshViews { camera: true, cascades: [false; 4] })?;
                        r.set_mesh_views(schatten, MeshViews { camera: false, cascades: [true; 4] })?;
                        r.set_lods(schatten, &[Lod { mesh: None, below: 0.02 }])?;
                        teile.push((schatten, Teilstoff::Fest(holz)));
                    }
                }
                if let Some(b) = bild {
                    // (alone it stands too far away to throw a shadow into the cascades)
                    r.set_lods(b, &[Lod { mesh: None, below: WEG }])?;
                    r.set_mesh_views(b, MeshViews { camera: true, cascades: [false; 4] })?;
                }
                tafel.hoch.push(s.hoch());
                out.modelle.push(Modell { teile, bild: bild.map(|b| (b, None)) });
            }
        }
        // ---- the training area's: their pictures are the last step of their largest part
        for (n, (varianten, art)) in fertig.into_iter().zip([Baumart::Kiefer, Baumart::Birke, Baumart::Wacholder]).enumerate() {
            tafel.ab[ZAHL + n] = (out.modelle.len() as u16, varianten.len() as u16);
            for mut t in varianten {
                let bild = t.iter().find_map(|&(m, s)| r.lods(m).iter().filter_map(|l| l.mesh).find(|&l| r.is_impostor(l)).map(|b| (b, Some(s))));
                // (their twigs throw no shadow of their own, nor their picture: a pine has the lumps under its twigs for it, a birch its coarsest twigs)
                let mut schatten = Vec::new();
                let flaechen = |r: &Renderer, m: MeshId| r.mesh_info(m).map_or(0, |i| i.indices);
                let maske = |r: &Renderer, s: MaterialId| r.alpha_class(s) == AlphaClass::Mask;
                let wirft = t.iter().filter(|x| maske(r, x.1) == (art == Baumart::Birke)).max_by_key(|x| flaechen(r, x.0)).map(|x| x.0);
                for &(m, s) in &t {
                    let grob = r.lods(m).iter().filter_map(|l| l.mesh).filter(|&l| !r.is_impostor(l)).last();
                    if wirft == Some(m) && let Some(g) = grob {
                        r.set_mesh_views(m, MeshViews { camera: true, cascades: [false; 4] })?;
                        r.set_mesh_views(g, MeshViews { camera: false, cascades: [true; 4] })?;
                        r.set_lods(g, &[Lod { mesh: None, below: 0.02 }])?;
                        schatten.push((g, s));
                    } else if maske(r, s) {
                        r.set_mesh_views(m, MeshViews { camera: true, cascades: [false; 4] })?;
                    }
                }
                t.append(&mut schatten);
                let hoch = match art { Baumart::Kiefer => 16.0, Baumart::Birke => 12.0, _ => 3.2 };
                if let Some((b, _)) = bild {
                    r.set_lods(b, &[Lod { mesh: None, below: WEG }])?;
                    r.set_mesh_views(b, MeshViews { camera: true, cascades: [false; 4] })?;
                }
                tafel.hoch.push(hoch);
                out.modelle.push(Modell { teile: t.into_iter().map(|(m, s)| (m, Teilstoff::Fest(s))).collect(), bild });
            }
        }
        out.tafel = Arc::new(tafel);
        Ok(out)
    }

    fn stoff(&self, w: &Wahl) -> MaterialId {
        self.laub[w.art as usize][w.ton as usize]
    }

    /// how many instances `nah` makes of one
    pub fn zahl(&self, w: &Wahl) -> usize {
        self.modelle.get(w.modell as usize).map_or(0, |m| m.teile.len())
    }

    /// a tree with all its steps
    pub fn nah(&self, s: &mut Scene, w: &Wahl, t: &Transform, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        let Some(m) = self.modelle.get(w.modell as usize) else { return Ok(()) };
        for (mesh, stoff) in &m.teile {
            let material = match stoff { Teilstoff::Fest(m) => *m, Teilstoff::Laub => self.stoff(w) };
            ids.push(s.add(Instance { mesh: *mesh, material, transform: *t })?);
        }
        Ok(())
    }

    /// its picture alone (one that has none: all of it)
    pub fn fern(&self, s: &mut Scene, w: &Wahl, t: &Transform, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        let Some(m) = self.modelle.get(w.modell as usize) else { return Ok(()) };
        match m.bild {
            Some((mesh, stoff)) => ids.push(s.add(Instance { mesh, material: stoff.unwrap_or_else(|| self.stoff(w)), transform: *t })?),
            None => self.nah(s, w, t, ids)?,
        }
        Ok(())
    }
}

impl Tafel {
    pub fn wahl(&self, art: Baumart, wuchs: Wuchs, hoch: f32, wurf: u32) -> Wahl {
        use Baumart as B;
        let wald = wuchs == Wuchs::Bestand;
        let s = match art {
            B::Birke if wuchs == Wuchs::Tot => S::TotLaub as usize,
            B::Kiefer if wuchs == Wuchs::Tot => S::TotNadel as usize,
            B::Kiefer => ZAHL,
            B::Birke => ZAHL + 1,
            B::Wacholder => ZAHL + 2,
            _ if wuchs == Wuchs::Tot => if art.nadel() { S::TotNadel as usize } else { S::TotLaub as usize },
            B::Fichte | B::Tanne | B::Laerche if wuchs == Wuchs::Jung || hoch < 7.5 => if art == B::Laerche { S::Laerche as usize } else { S::FichteJung as usize },
            B::Fichte => if wald { S::FichteWald as usize } else { S::FichteFrei as usize },
            B::Tanne => if wald { S::Tanne as usize } else { S::FichteFrei as usize },
            B::Laerche => S::Laerche as usize,
            B::Strauch => S::Strauch as usize,
            B::Hasel => S::Hasel as usize,
            B::Latsche => S::Latsche as usize,
            B::Eibe => S::Eibe as usize,
            B::Apfel | B::Kirsche => S::Apfel as usize,
            B::Birne => S::Birne as usize,
            B::Weide => S::Weide as usize,
            B::Pappel => S::Pappel as usize,
            B::Erle => S::Erle as usize,
            _ if wuchs == Wuchs::Jung => S::LaubJung as usize,
            B::Buche => if wald { S::BucheWald as usize } else { S::BucheFrei as usize },
            B::Eiche => if wald { S::EicheWald as usize } else { S::EicheFrei as usize },
            B::Ahorn => if wald { S::AhornWald as usize } else { S::AhornFrei as usize },
            B::Linde | B::Kastanie => if wald { S::LindeWald as usize } else { S::LindeFrei as usize },
            B::Esche => if wald { S::EscheWald as usize } else { S::EscheFrei as usize },
        };
        let (ab, zahl) = self.ab[s];
        let modell = ab + (wurf >> 9) as u16 % zahl.max(1);
        let m = self.hoch.get(modell as usize).copied().unwrap_or_else(|| voll(art));
        Wahl { modell, gross: hoch / m, art: art as u8, ton: (wurf >> 3 & 3) as u8 }
    }
}

/// a kind's crowns from above, for the roof of a wood (../wald/dach.rs)
pub fn von_oben(k: Kronen, laub: &[u8], laub_n: usize) -> (Vec<u8>, Vec<u8>) {
    use Baumart as B;
    // (a pine is a model of the training area's: from above this one stands for it)
    let kiefer = Laub { hoch: 18.0, ab: 11.5, breit: 2.7, wo: 0.45, voll: 1.0, stamm: 0.17, gabel: 0.75, zinken: 3, klumpen: 22, je: 9, karte: 1.25, dick: 0.9, feld: blatt::F_KIEFER, steil: 0.4, flach: 0.3, haengt: -0.2, krumm: 0.2 };
    let n = |s: S, v: u32| sorte(s as usize).netz(s as u32 * 131 + v * 17 + 5, 1);
    let liste: Vec<(Baumnetz, f32, B, f32)> = match k {
        Kronen::Fichten => alloc::vec![(n(S::FichteWald, 0), 1.0, B::Fichte, 0.5), (n(S::FichteWald, 1), 1.0, B::Fichte, 0.46), (n(S::BucheWald, 0), 0.9, B::Buche, 0.04)],
        Kronen::Kiefern => alloc::vec![(wuchs::laubbaum(&kiefer, 3, 1), 1.0, B::Kiefer, 0.5), (wuchs::laubbaum(&kiefer, 4, 1), 1.0, B::Kiefer, 0.42), (n(S::Erle, 0), 0.9, B::Birke, 0.08)],
        Kronen::Buchen => alloc::vec![(n(S::BucheWald, 0), 1.0, B::Buche, 0.5), (n(S::BucheWald, 1), 1.0, B::Buche, 0.46), (n(S::EicheWald, 0), 1.0, B::Eiche, 0.04)],
        Kronen::Eichen => alloc::vec![(n(S::EicheWald, 0), 1.0, B::Eiche, 0.5), (n(S::AhornWald, 0), 0.95, B::Ahorn, 0.25), (n(S::LindeWald, 0), 0.95, B::Linde, 0.25)],
        Kronen::Misch => alloc::vec![(n(S::FichteWald, 0), 1.0, B::Fichte, 0.30), (n(S::FichteWald, 1), 1.0, B::Fichte, 0.22), (n(S::BucheWald, 0), 1.0, B::Buche, 0.28), (n(S::EicheWald, 0), 1.0, B::Eiche, 0.20)],
        Kronen::Jung => alloc::vec![(n(S::FichteJung, 0), 1.0, B::Fichte, 0.6), (n(S::LaubJung, 0), 1.0, B::Buche, 0.4)],
    };
    let muster: Vec<Muster> = liste.iter().map(|(n, g, a, t)| Muster { netz: n, gross: *g, ton: ton(*a), teil: *t }).collect();
    let (je, wirr) = match k { Kronen::Fichten => (4.3, 0.6), Kronen::Kiefern => (4.8, 0.7), Kronen::Buchen => (6.2, 0.8), Kronen::Eichen => (6.6, 0.8), Kronen::Misch => (5.0, 0.8), Kronen::Jung => (2.2, 0.6) };
    kronenbild(&muster, je, wirr, 40 + k as u32, laub, laub_n)
}

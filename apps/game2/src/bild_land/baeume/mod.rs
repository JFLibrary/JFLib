// bild_land/baeume -- the trees of the region as models: made here from their measures (wuchs.rs) and twigs grown in space (zweige.rs), each with its
// pictures from all sides (render3d's deep impostors).  Woods, hedges, rows (wald/) and the gardens of the places (haeuser/) stand on the same ones
//
//   SORTEN     the models: what grows how, their measures
//   Baeume     them on the GPU, the kinds' colours; `wahl` a tree's model, `nah` and `fern` what of it goes into the scene
//   Vorrat     what of them can be worked out without the renderer (on many cores)
//
// Nothing of a tree may step while one comes nearer.  Its cards thin out one by one and grow meanwhile (render3d's Leaves::cards); its levels only leave
// out what is gone already.  Far out its picture takes over, made of just the cards that are left there, over a third of the way; what is lit in it lies
// where the leaves are.  BILD_AB says from where, by the tree's size.  Among others a tree's picture ends where pieces of the wood as one picture (horste.rs)
// have come in, one that stands by itself or at a wood's edge much farther out: both fade over a third of the way (`fern`)

pub mod blatt;
pub mod horste;
pub mod wuchs;
pub mod zweige;

use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::baeume::{voll, Wuchs};
use landstrich::typen::Baumart;
use render3d::impostor::{bake_fine, ImpostorBake, ImpostorPart};
use render3d::{Instance, InstanceId, Leaves, Lod, Material, MaterialDesc, MaterialId, MeshId, MeshViews, Renderer, Sampling, Scene, TexelFormat, TextureData, TextureId, TextureLevels, TextureRef, Transform};
use rt::sync::SpinLock;

use self::blatt::Rinde;
use self::wuchs::{Baumnetz, Busch, Laub, Nadel};
use self::zweige::{Bogen, BOEGEN};
use super::netz_hin;
use crate::bild_weite::Netz;

/// a step in u darkens a card so much (render3d Leaves::step); how much of the sun goes through broad leaves, through needles
const STUFE: f32 = 0.105;
pub const DURCH: [f32; 2] = [0.62, 0.38];
/// the picture takes over so far away (m, a view of 60 degrees; small ones, large ones: of 1.5 and 11 m radius); it comes in over the last third of the way
const BILD_AB: [f32; 2] = [95.0, 165.0];
/// (sixteenths.  The largest tree's picture is alone from 1.4375 x 165 m on: before ../wald/waldung.rs NAH leaves its model away)
const BLENDE_BILD: f32 = 0.4375;
/// a picture goes over so much of its way
const BLENDE: f32 = 0.6;
/// 1 / tan(30 degrees)
const FY: f32 = 1.732;
/// the share of its cards a tree's picture is made of (what is left of them where it takes over)
const BILD_ANTEIL: f32 = Leaves::CARD_LEAST;
/// the turns the levels go up to: (cards below this turn; the share of cards from which on none above it is there)
pub const STUFEN: [(u32, f32); 2] = [(50, 0.70), (36, 0.505)];
/// a tree's picture is gone so far away (m, the model as large as it is made): among others, by itself; small ones earlier
pub const FERN_BIS: [f32; 2] = [1400.0, 5000.0];
/// (a tree with all its steps never comes that far)
const WEG: f32 = 0.0016;
/// the pictures: directions a side, texels each
const BILDER: [u32; 2] = [8, 128];
const BILDER_KLEIN: [u32; 2] = [8, 64];

#[derive(Clone, Copy)]
enum Bauart {
    Laub(Laub),
    Nadel(Nadel),
    Busch(Busch),
    /// height, where its crown begins, its radius, its trunk's, rounds of tufts, how crooked
    Kiefer(f32, f32, f32, f32, i32, f32),
    /// height, radius, the trunk's
    Kopfweide(f32, f32, f32),
    Tot(f32, f32, bool),
    /// a broad-leaved one that shells stripped: the same limbs, dry twigs where its leaves were
    Kahl(Laub),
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
pub enum S {
    FichteWald, FichteFrei, FichteJung, Tanne, Laerche, KieferWald, KieferFrei,
    BucheWald, BucheFrei, LaubJung, EicheWald, EicheFrei, AhornWald, AhornFrei, LindeWald, LindeFrei, Kastanie, EscheWald, EscheFrei, BirkeWald, BirkeFrei, Erle,
    Weide, Kopfweide, Pappel, Apfel, Birne, Strauch, Hasel, Latsche, Eibe, Wacholder, TotNadel, TotLaub,
    KahlHoch, KahlBreit, KahlKlein,
}
pub const ZAHL: usize = S::KahlKlein as usize + 1;

fn sorte(n: usize) -> Sorte {
    use Bogen as Z;
    let l = |hoch, ab, breit, wo, voll, stamm, gabel, zinken, lappen, dicht, gross, blatt, steil, flach, haengt, krumm, wild, efeu| Bauart::Laub(Laub { hoch, ab, breit, wo, voll, stamm, gabel, zinken, lappen, dicht, gross, blatt, steil, flach, haengt, krumm, wild, efeu });
    let nadel = |hoch, ab, breit, spitz, stamm, je, zahl, unten, oben, haengt, blatt, vorhang, duerr| Bauart::Nadel(Nadel { hoch, ab, breit, spitz, stamm, je, zahl, unten, oben, haengt, blatt, vorhang, duerr });
    let b = |hoch, breit, lappen, dicht, gross, blatt, schmal, karte| Bauart::Busch(Busch { hoch, breit, lappen, dicht, gross, blatt, schmal, karte });
    let s = |bau, varianten, rinde, holz, gross| Sorte { bau, varianten, rinde, holz, gross };
    let kahl = |b| match b { Bauart::Laub(l) => Bauart::Kahl(l), b => b };
    let eins = [1.0f32; 3];
    let grau = [0.92, 0.92, 0.92];
    match n {
        //                                          high   from  wide  tip   trunk  whorl    low    top   hang
        n if n == S::FichteWald as usize => s(nadel(26.0, 10.5, 2.7, 0.72, 0.187, 0.50, 6, -0.30, 0.85, 0.62, Z::Fichte, true, 34), 3, Rinde::Fichte, eins, true),
        n if n == S::FichteFrei as usize => s(nadel(21.0, 0.4, 4.0, 0.82, 0.235, 0.50, 7, -0.22, 0.85, 0.66, Z::Fichte, true, 0), 2, Rinde::Fichte, eins, true),
        n if n == S::FichteJung as usize => s(nadel(4.5, 0.10, 1.35, 0.88, 0.040, 0.27, 6, 0.05, 1.1, 0.25, Z::Fichte, false, 0), 2, Rinde::Fichte, [0.9; 3], false),
        n if n == S::Tanne as usize => s(nadel(27.0, 9.5, 3.0, 0.52, 0.195, 0.54, 6, -0.10, 0.50, 0.15, Z::Tanne, false, 22), 2, Rinde::Buche, [0.80, 0.80, 0.78], true),
        n if n == S::Laerche as usize => s(nadel(25.0, 8.5, 2.9, 0.70, 0.200, 0.54, 6, -0.12, 0.70, 0.45, Z::Laerche, false, 18), 2, Rinde::Fichte, [1.25, 1.12, 1.0], true),
        n if n == S::KieferWald as usize => s(Bauart::Kiefer(20.0, 13.2, 2.9, 0.170, 13, 0.35), 3, Rinde::Kiefer, eins, true),
        n if n == S::KieferFrei as usize => s(Bauart::Kiefer(14.0, 4.6, 4.2, 0.205, 20, 0.55), 2, Rinde::Kiefer, eins, true),
        //                                      high   from  wide  at    full  trunk  parts into rounds dense large leaf      steep level hang  crooked wild ivy
        n if n == S::BucheWald as usize => s(l(27.0, 13.5, 3.9, 0.52, 0.95, 0.256, 0.56, 3, 14, 26.0, 0.43, Z::Buche, 1.15, 0.40, 0.04, 0.12, 0.7, 0.0), 3, Rinde::Buche, eins, true),
        n if n == S::BucheFrei as usize => s(l(21.0, 1.9, 7.4, 0.40, 1.0, 0.340, 0.20, 5, 36, 19.0, 0.31, Z::Buche, 0.75, 0.45, 0.08, 0.20, 0.8, 0.0), 3, Rinde::Buche, eins, true),
        n if n == S::LaubJung as usize => s(l(4.0, 0.4, 1.35, 0.42, 0.75, 0.034, 0.55, 1, 9, 34.0, 0.42, Z::Buche, 0.55, 0.45, 0.0, 0.05, 0.6, 0.0), 2, Rinde::Buche, eins, false),
        n if n == S::EicheWald as usize => s(l(23.0, 10.0, 4.5, 0.55, 1.0, 0.287, 0.48, 3, 15, 20.0, 0.41, Z::Eiche, 0.65, 0.15, 0.0, 0.32, 0.9, 0.0), 3, Rinde::Eiche, eins, true),
        n if n == S::EicheFrei as usize => s(l(18.0, 2.9, 8.6, 0.48, 1.0, 0.390, 0.21, 5, 40, 15.0, 0.285, Z::Eiche, 0.42, 0.15, 0.0, 0.55, 1.0, 0.8), 3, Rinde::Eiche, eins, true),
        n if n == S::AhornWald as usize => s(l(24.0, 11.0, 3.8, 0.50, 1.0, 0.228, 0.52, 2, 14, 20.0, 0.43, Z::Ahorn, 1.0, 0.25, 0.04, 0.14, 0.7, 0.0), 2, Rinde::Esche, grau, true),
        n if n == S::AhornFrei as usize => s(l(16.0, 2.7, 5.6, 0.46, 1.0, 0.250, 0.26, 4, 32, 16.5, 0.31, Z::Ahorn, 0.85, 0.25, 0.04, 0.18, 0.7, 0.0), 2, Rinde::Esche, grau, true),
        n if n == S::LindeWald as usize => s(l(23.0, 10.0, 3.7, 0.46, 0.92, 0.218, 0.60, 2, 14, 24.0, 0.43, Z::Linde, 1.0, 0.30, 0.12, 0.12, 0.6, 0.0), 1, Rinde::Esche, [0.86, 0.86, 0.88], true),
        n if n == S::LindeFrei as usize => s(l(17.0, 2.3, 5.6, 0.38, 0.86, 0.270, 0.24, 4, 33, 19.0, 0.31, Z::Linde, 0.95, 0.28, 0.16, 0.14, 0.6, 0.0), 3, Rinde::Esche, [0.86, 0.86, 0.88], true),
        n if n == S::Kastanie as usize => s(l(17.0, 2.5, 6.2, 0.44, 1.0, 0.330, 0.22, 4, 28, 11.0, 0.34, Z::Kastanie, 0.80, 0.20, 0.10, 0.16, 0.4, 0.0), 2, Rinde::Fichte, [0.82, 0.80, 0.78], true),
        n if n == S::EscheWald as usize => s(l(25.0, 12.5, 3.7, 0.55, 0.95, 0.238, 0.54, 3, 13, 15.0, 0.41, Z::Esche, 1.2, 0.0, 0.08, 0.16, 0.9, 0.55), 2, Rinde::Esche, [1.1, 1.1, 1.05], true),
        n if n == S::EscheFrei as usize => s(l(18.0, 3.6, 5.3, 0.52, 0.95, 0.265, 0.30, 4, 26, 13.0, 0.32, Z::Esche, 1.0, 0.0, 0.08, 0.22, 0.9, 0.0), 2, Rinde::Esche, [1.1, 1.1, 1.05], true),
        n if n == S::BirkeWald as usize => s(l(18.0, 8.0, 2.4, 0.42, 0.72, 0.120, 0.86, 1, 17, 22.0, 0.42, Z::Birke, 1.5, 0.0, 0.42, 0.18, 0.9, 0.0), 2, Rinde::Birke, eins, true),
        n if n == S::BirkeFrei as usize => s(l(14.0, 2.4, 3.1, 0.38, 0.72, 0.125, 0.82, 1, 26, 20.0, 0.37, Z::Birke, 1.5, 0.0, 0.50, 0.20, 0.9, 0.0), 3, Rinde::Birke, eins, true),
        n if n == S::Erle as usize => s(l(17.0, 4.0, 3.0, 0.36, 0.55, 0.145, 0.82, 1, 22, 20.0, 0.40, Z::Linde, 0.55, 0.15, 0.0, 0.12, 0.7, 0.0), 2, Rinde::Esche, [0.62, 0.60, 0.58], true),
        n if n == S::Weide as usize => s(l(14.0, 1.7, 5.6, 0.50, 0.95, 0.360, 0.14, 4, 30, 15.5, 0.32, Z::Weide, 0.95, 0.0, 0.10, 0.45, 1.0, 0.0), 3, Rinde::Eiche, [1.05, 1.02, 0.95], true),
        n if n == S::Kopfweide as usize => s(Bauart::Kopfweide(6.4, 2.6, 0.36), 2, Rinde::Eiche, [1.0, 0.98, 0.92], true),
        n if n == S::Pappel as usize => s(l(25.0, 1.6, 2.1, 0.40, 0.70, 0.290, 0.88, 1, 36, 18.0, 0.46, Z::Pappel, 2.8, 0.0, -0.75, 0.10, 0.6, 0.0), 2, Rinde::Eiche, [1.1, 1.08, 1.0], true),
        n if n == S::Apfel as usize => s(l(5.2, 1.4, 2.7, 0.50, 1.0, 0.105, 0.30, 4, 15, 22.0, 0.40, Z::Apfel, 0.55, 0.10, 0.08, 0.16, 0.9, 0.0), 3, Rinde::Esche, [0.80, 0.78, 0.74], false),
        n if n == S::Birne as usize => s(l(7.0, 1.7, 2.2, 0.42, 0.80, 0.135, 0.40, 3, 14, 22.0, 0.42, Z::Apfel, 0.95, 0.05, 0.0, 0.10, 0.7, 0.0), 1, Rinde::Esche, [0.72, 0.68, 0.64], false),
        n if n == S::Strauch as usize => s(b(2.3, 1.6, 11, 26.0, 0.50, Z::Busch, false, 0.80), 3, Rinde::Esche, [0.8, 0.74, 0.66], false),
        n if n == S::Hasel as usize => s(b(4.4, 2.2, 13, 20.0, 0.48, Z::Linde, false, 0.95), 2, Rinde::Buche, [0.72, 0.64, 0.52], false),
        n if n == S::Latsche as usize => s(b(1.8, 2.0, 12, 22.0, 0.46, Z::Kiefer, false, 0.80), 2, Rinde::Fichte, [0.9, 0.85, 0.8], false),
        n if n == S::Eibe as usize => s(b(6.0, 2.2, 16, 14.0, 0.50, Z::Tanne, true, 1.30), 1, Rinde::Fichte, [1.0, 0.8, 0.7], false),
        n if n == S::Wacholder as usize => s(b(3.4, 0.62, 11, 60.0, 0.72, Z::Tanne, true, 0.70), 2, Rinde::Fichte, [0.9, 0.8, 0.7], false),
        n if n == S::TotNadel as usize => s(Bauart::Tot(17.0, 0.145, true), 2, Rinde::Tot, eins, false),
        n if n == S::TotLaub as usize => s(Bauart::Tot(13.0, 0.160, false), 2, Rinde::Tot, eins, false),
        // (as a wood's, as one by itself, as an apple tree; fewer and larger cards than leaves have: twigs)
        n if n == S::KahlHoch as usize => s(kahl(l(22.0, 9.5, 3.4, 0.52, 0.80, 0.215, 0.58, 2, 13, 8.0, 0.44, Z::Buche, 1.10, 0.30, 0.0, 0.18, 1.0, 0.0)), 1, Rinde::Esche, [0.74, 0.72, 0.70], true),
        n if n == S::KahlBreit as usize => s(kahl(l(15.0, 2.7, 5.4, 0.46, 0.85, 0.260, 0.25, 4, 28, 6.5, 0.36, Z::Ahorn, 0.80, 0.25, 0.0, 0.26, 1.0, 0.0)), 2, Rinde::Eiche, [0.86, 0.84, 0.82], true),
        _ => s(kahl(l(5.0, 1.4, 2.5, 0.50, 0.85, 0.100, 0.30, 4, 14, 8.0, 0.42, Z::Apfel, 0.55, 0.10, 0.0, 0.22, 1.0, 0.0)), 1, Rinde::Esche, [0.70, 0.68, 0.64], false),
    }
}

/// from how far on a tree of this radius is its picture alone (m, a view of 60 degrees)
pub fn bild_ab(radius: f32) -> f32 {
    BILD_AB[0] + (BILD_AB[1] - BILD_AB[0]) * ((radius - 1.5) / 9.5).clamp(0.0, 1.0)
}

/// (for the tests) a model's mesh
pub fn modellnetz(n: usize, variante: u32) -> Baumnetz {
    sorte(n).netz(n as u32 * 131 + variante * 17 + 5)
}

impl Sorte {
    fn hoch(&self) -> f32 {
        match self.bau { Bauart::Laub(l) | Bauart::Kahl(l) => l.hoch, Bauart::Nadel(n) => n.hoch, Bauart::Busch(b) => b.hoch, Bauart::Kiefer(h, ..) | Bauart::Kopfweide(h, ..) | Bauart::Tot(h, ..) => h }
    }

    fn bogen(&self) -> Bogen {
        match self.bau { Bauart::Laub(l) => l.blatt, Bauart::Nadel(n) => n.blatt, Bauart::Busch(b) => b.blatt, Bauart::Kiefer(..) => Bogen::Kiefer, Bauart::Kopfweide(..) => Bogen::Weide, Bauart::Tot(..) | Bauart::Kahl(..) => Bogen::Duerr }
    }

    fn netz(&self, salz: u32) -> Baumnetz {
        match self.bau {
            Bauart::Laub(l) | Bauart::Kahl(l) => wuchs::laubbaum(&l, salz),
            Bauart::Nadel(n) => wuchs::nadelbaum(&n, salz),
            Bauart::Busch(b) => wuchs::busch(&b, salz),
            Bauart::Kiefer(h, ab, b, s, r, k) => wuchs::kiefer(h, ab, b, s, r, k, salz),
            Bauart::Kopfweide(h, b, s) => wuchs::kopfweide(h, b, s, salz),
            Bauart::Tot(h, s, nadel) => wuchs::tot(h, s, nadel, salz),
        }
    }
}

/// the kinds' colours (linear, times the painted leaves: those are a little too pure a green)
fn ton(a: Baumart) -> [f32; 3] {
    use Baumart as B;
    match a {
        B::Fichte => [1.03, 0.96, 0.94],
        B::Tanne => [0.95, 0.94, 0.98],
        B::Laerche => [1.00, 1.00, 0.90],
        B::Buche => [0.98, 0.92, 1.24],
        B::Eiche => [0.98, 0.87, 1.21],
        B::Ahorn => [0.99, 0.91, 1.28],
        B::Linde => [0.96, 0.91, 1.28],
        B::Kastanie => [0.97, 0.95, 1.19],
        B::Esche => [0.95, 0.91, 1.32],
        B::Erle => [0.73, 0.78, 0.98],
        B::Birke => [1.09, 1.01, 1.21],
        B::Weide => [1.05, 0.97, 1.40],
        B::Pappel => [1.01, 0.97, 1.29],
        B::Apfel => [1.05, 0.97, 1.32],
        B::Birne => [0.90, 0.93, 1.11],
        B::Kirsche => [1.09, 0.93, 1.08],
        B::Kiefer => [0.98, 0.88, 1.25],
        B::Eibe => [0.77, 0.71, 0.65],
        B::Strauch => [0.88, 0.83, 1.16],
        B::Hasel => [0.95, 0.89, 1.14],
        B::Latsche => [0.97, 0.96, 0.78],
        B::Wacholder => [0.86, 0.82, 0.74],
    }
}
const ARTEN: usize = Baumart::Wacholder as usize + 1;
/// no two trees are of one green
const TOENE: [[f32; 3]; 6] = [[1.0, 1.0, 1.0], [0.84, 0.88, 0.92], [1.16, 1.10, 0.94], [1.02, 0.97, 0.80], [0.74, 0.43, 0.56], [0.47, 0.30, 0.42]];
/// from this one on: scorched leaves
const BRAUN: u8 = 4;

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
    /// its pictures; the same for a tree that stands far away, among others and by itself: nothing where it is so near that it does not matter
    bild: Option<MeshId>,
    fern: Option<[MeshId; 2]>,
    /// what throws the far shadow of one with all its steps that stands by itself: nobody sees it
    wurf: Option<MeshId>,
    /// the sheet its leaves are on
    bogen: Bogen,
}

/// which models there are: who chooses one needs no more
#[derive(Clone, Debug)]
pub struct Tafel {
    /// where each kind's variants begin, how many there are
    ab: [(u16, u16); ZAHL],
    /// how high each model is
    hoch: Vec<f32>,
}

pub struct Baeume {
    modelle: Vec<Modell>,
    pub tafel: Arc<Tafel>,
    /// by the kind: its leaves on each sheet its models have them on (a young tree is a beech's, whatever its colour)
    laub: Vec<Vec<(Bogen, [MaterialId; TOENE.len()])>>,
    tot: MaterialId,
    /// the twigs' picture for what grows on the ground (grund.rs)
    pub blaetter: MaterialId,
    /// the barks by themselves (Rinde's order)
    pub rinden: Vec<MaterialId>,
    /// pieces of a wood
    pub horste: horste::Horste,
    pub dreiecke: usize,
    /// (for the measurements) bytes of its textures
    pub bytes: u64,
}

/// a texture's levels, as blocks where the GPU takes them
#[derive(Clone)]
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
    netz: Baumnetz,
    bild: Option<(ImpostorBake, f32, Bild, Bild)>,
    /// what throws its crown's shadow
    schatten: Netz,
}

/// what a renderer is not needed for
pub struct Vorrat {
    blaetter: Bild,
    boegen: Vec<(Bild, Bild)>,
    rinden: Vec<(Bild, Bild)>,
    sorten: Vec<Vec<Gerechnet>>,
    horste: Vec<horste::Gebacken>,
}

/// the barks' mean colours (linear): what a picture of a tree has them in
fn rindenfarbe(r: Rinde) -> [f32; 3] {
    match r {
        Rinde::Buche => [0.170, 0.168, 0.145],
        Rinde::Eiche => [0.165, 0.140, 0.105],
        Rinde::Fichte => [0.150, 0.118, 0.088],
        Rinde::Esche => [0.175, 0.165, 0.135],
        Rinde::Tot => [0.150, 0.138, 0.113],
        Rinde::Kiefer => [0.215, 0.150, 0.100],
        Rinde::Birke => [0.480, 0.465, 0.430],
    }
}

/// needles are finer than a picture's texels: it would come out a little darker than they are
fn bildton(b: Bogen) -> f32 {
    if matches!(b, Bogen::Fichte | Bogen::Tanne | Bogen::Laerche | Bogen::Kiefer) { 1.12 } else { 1.0 }
}

/// a crown's pictures from all sides: of what is left of it where they take over
fn rechnen(s: &Sorte, n: &Baumnetz, laub: &[u8], laub_n: usize, bc7: bool) -> Option<(ImpostorBake, f32, Bild, Bild)> {
    let mut teile: Vec<ImpostorPart> = Vec::new();
    let karten = wuchs::anteil(&n.laub, BILD_ANTEIL, &Leaves::card_size);
    // (the leaves by how deep they hang)
    let mut tief: Vec<Vec<u32>> = alloc::vec![Vec::new(); 8];
    for t in karten.3.chunks_exact(3) {
        tief[(karten.2[t[0] as usize][0] as usize).min(7)].extend(t);
    }
    for (k, i) in tief.iter().enumerate().filter(|t| !t.1.is_empty()) {
        let h = (1.0 - STUFE * k as f32) * bildton(s.bogen());
        teile.push(ImpostorPart { positions: &karten.0, normals: &karten.1, uvs: &karten.2, indices: i, base_color: [h, h, h, 1.0], texture: Some(TextureData { width: laub_n as u32, height: laub_n as u32, rgba: laub, srgb: true, nearest: true }), alpha_cutoff: Some(0.5) });
    }
    let m = rindenfarbe(s.rinde);
    let holz = &n.holz[1];
    if !holz.3.is_empty() {
        teile.push(ImpostorPart { positions: &holz.0, normals: &holz.1, uvs: &holz.2, indices: &holz.3, base_color: [m[0] * s.holz[0], m[1] * s.holz[1], m[2] * s.holz[2], 1.0], texture: None, alpha_cutoff: None });
    }
    let [f, g] = if s.gross { BILDER } else { BILDER_KLEIN };
    let mut b = bake_fine(&teile, f, g, 3)?;
    let breit = b.broad();
    let seite = b.atlas() as usize;
    let farbe = Bild::neu(seite, true, bc7, blatt::stufen(seite, f as usize, core::mem::take(&mut b.albedo)), 1);
    let normal = core::mem::take(&mut b.normal);
    let normal = Bild::neu(seite, false, bc7, render3d::mip_chain(&TextureData { width: seite as u32, height: seite as u32, rgba: &normal, srgb: false, nearest: false }), 1);
    Some((b, breit, farbe, normal))
}

impl Vorrat {
    pub fn neu(bc7: bool) -> Vorrat {
        Vorrat::mit(bc7, &|_| true)
    }

    /// (for the workbench) some of the models alone (ZAHL: the pieces of woods)
    pub fn mit(bc7: bool, will: &(dyn Fn(usize) -> bool + Sync)) -> Vorrat {
        // ---- the sheets of twigs, the barks
        let liste: Vec<(usize, u32)> = (0..ZAHL).filter(|n| will(*n)).flat_map(|n| (0..sorte(n).varianten).map(move |v| (n, v))).collect();
        let boegen = SpinLock::new(Vec::new());
        let stoffe = SpinLock::new((None, Vec::new()));
        // (the pictures' texels are some centimetres: a level of about their size)
        const KLEIN: usize = 3;
        let _ = plat::parallel_for(BOEGEN.len() + 1 + blatt::RINDEN, &|i, _| {
            if i < BOEGEN.len() {
                let da = liste.iter().any(|l| sorte(l.0).bogen() == BOEGEN[i]);
                let n = if da { zweige::N } else { 128 };
                let (f, q) = if da { zweige::bogen(BOEGEN[i]) } else { (alloc::vec![255; n * n * 4], alloc::vec![128; n * n * 4]) };
                let f = blatt::stufen(n, zweige::FELDER, f);
                let klein = f[KLEIN].clone();
                let b = (Bild::neu(n, true, bc7, f, 2), Bild::neu(n, false, bc7, render3d::mip_chain(&TextureData { width: n as u32, height: n as u32, rgba: &q, srgb: false, nearest: false }), 1));
                boegen.lock().push((i, b, klein, n >> KLEIN));
            } else if i == BOEGEN.len() {
                let b = Bild::neu(blatt::N, true, bc7, blatt::stufen(blatt::N, 4, blatt::blaetter()), 2);
                stoffe.lock().0 = Some(b);
            } else {
                let n = i - BOEGEN.len() - 1;
                let (f, q) = blatt::rinde(blatt::ALLE_RINDEN[n]);
                let m = blatt::RINDE_N;
                let l = |p: &[u8], srgb: bool| Bild::neu(m, srgb, bc7, render3d::mip_chain(&TextureData { width: m as u32, height: m as u32, rgba: p, srgb, nearest: false }), 2);
                let b = (l(&f, true), l(&q, false));
                stoffe.lock().1.push((n, b));
            }
        });
        let mut boegen = core::mem::take(&mut *boegen.lock());
        boegen.sort_unstable_by_key(|b| b.0);
        // ---- the trees with their pictures
        let fertig = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(liste.len(), &|i, _| {
            let (n, v) = liste[i];
            let s = sorte(n);
            let netz = s.netz(n as u32 * 131 + v * 17 + 5);
            let (_, _, klein, klein_n) = &boegen[BOEGEN.iter().position(|b| *b == s.bogen()).unwrap_or(0)];
            let bild = rechnen(&s, &netz, klein, *klein_n, bc7);
            let schatten = wuchs::schatten(&wuchs::anteil(&netz.laub, Leaves::CARD_LEAST, &Leaves::card_size));
            fertig.lock().push((i, Gerechnet { netz, bild, schatten }));
        });
        let mut fertig = core::mem::take(&mut *fertig.lock());
        fertig.sort_unstable_by_key(|f| f.0);
        let mut sorten: Vec<Vec<Gerechnet>> = (0..ZAHL).map(|_| Vec::new()).collect();
        for (i, g) in fertig {
            sorten[liste[i].0].push(g);
        }
        // ---- pieces of woods, made of them
        let baum = |n: usize, v: usize| -> Option<horste::Baumteil> { let g = sorten.get(n)?; let g = g.get(v % g.len().max(1))?; let s = sorte(n); let (_, _, klein, kn) = &boegen[s.bogen() as usize]; Some(horste::Baumteil { netz: &g.netz, blatt: klein, blatt_n: *kn, hell: bildton(s.bogen()), holz: core::array::from_fn(|q| rindenfarbe(s.rinde)[q] * s.holz[q]), hoch: s.hoch() }) };
        let gebacken = SpinLock::new(Vec::new());
        if will(ZAHL) {
            let _ = plat::parallel_for(horste::ZAHL, &|i, _| {
                if let Some(b) = horste::backen(i, &baum, bc7) {
                    gebacken.lock().push((i, b));
                }
            });
        }
        let mut gebacken = core::mem::take(&mut *gebacken.lock());
        gebacken.sort_unstable_by_key(|g| g.0);
        let (blaetter, mut rinden) = core::mem::take(&mut *stoffe.lock());
        rinden.sort_unstable_by_key(|r| r.0);
        Vorrat { horste: gebacken.into_iter().map(|g| g.1).collect(), blaetter: blaetter.unwrap_or(Bild { n: 0, srgb: true, bc7, stufen: Vec::new() }), boegen: boegen.into_iter().map(|b| b.1).collect(), rinden: rinden.into_iter().map(|r| r.1).collect(), sorten }
    }
}

impl Baeume {
    pub fn neu(r: &mut Renderer, v: Vorrat) -> gpu::Result<Baeume> {
        let mut bytes = v.blaetter.bytes();
        let bild = |r: &mut Renderer, b: &Bild| -> gpu::Result<TextureRef> { let t: TextureId = b.mit(|l| r.add_texture_levels(l))?; Ok(TextureRef { texture: t, sampling: Sampling::LINEAR }) };
        let blaetter = bild(r, &v.blaetter)?;
        let mut boegen = Vec::new();
        for (f, n) in &v.boegen {
            bytes += f.bytes() + n.bytes();
            boegen.push((bild(r, f)?, bild(r, n)?));
        }
        // ---- the kinds' leaves
        let arten = {
            use Baumart as B;
            [B::Linde, B::Kastanie, B::Ahorn, B::Eiche, B::Buche, B::Birke, B::Erle, B::Weide, B::Pappel, B::Esche, B::Apfel, B::Birne, B::Kirsche, B::Fichte, B::Tanne, B::Kiefer, B::Laerche, B::Eibe, B::Strauch, B::Hasel, B::Latsche, B::Wacholder]
        };
        let laubstoff = |r: &mut Renderer, b: Bogen, f: [f32; 3], durch: f32| -> gpu::Result<MaterialId> {
            let (bild, relief) = boegen[b as usize];
            let mut s = Material::textured(bild);
            s.base_color = [f[0], f[1], f[2], 1.0];
            (s.normal_texture, s.normal_scale, s.roughness, s.alpha_cutoff) = (Some(relief), 0.85, 0.9, Some(0.5));
            let mut d = MaterialDesc::new(s);
            let mut l = Leaves::new(durch, STUFE);
            l.cards = true;
            (d.double_sided, d.leaves) = (true, Some(l));
            r.add_material_desc(&d)
        };
        let mut laub = Vec::with_capacity(ARTEN);
        for a in arten {
            let mut v = Vec::new();
            for b in [bogen_von(a), if a.nadel() { Bogen::Fichte } else { Bogen::Buche }] {
                if v.iter().any(|(c, _)| *c == b) {
                    continue;
                }
                let mut m = [MaterialId(0); TOENE.len()];
                for (k, t) in TOENE.iter().enumerate() {
                    let f = ton(a);
                    m[k] = laubstoff(r, b, core::array::from_fn(|q| f[q] * t[q]), DURCH[usize::from(a.nadel())])?;
                }
                v.push((b, m));
            }
            laub.push(v);
        }
        let tot = laubstoff(r, Bogen::Duerr, [1.0; 3], 0.0)?;
        let mut horststoffe = [MaterialId(0); horste::TOENE.len()];
        for (m, t) in horststoffe.iter_mut().zip(horste::TOENE) {
            *m = laubstoff(r, Bogen::Buche, t, 0.55)?;
        }
        let horste = horste::Horste::neu(r, v.horste, horststoffe, &mut bytes)?;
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
        let mut tafel = Tafel { ab: [(0, 0); ZAHL], hoch: Vec::new() };
        let mut m = Material::textured(blaetter);
        (m.roughness, m.alpha_cutoff) = (0.9, Some(0.5));
        let mut d = MaterialDesc::new(m);
        d.double_sided = true;
        let blaetter = r.add_material_desc(&d)?;
        let mut out = Baeume { modelle: Vec::new(), tafel: Arc::new(tafel.clone()), laub, tot, blaetter, rinden: allein, horste, dreiecke: 0, bytes };
        for (n, varianten) in v.sorten.into_iter().enumerate() {
            if varianten.is_empty() {
                continue;
            }
            let s = sorte(n);
            let mut m = Material::color(s.holz[0], s.holz[1], s.holz[2]);
            let (f, q) = rinden[s.rinde as usize];
            (m.base_color_texture, m.normal_texture, m.roughness) = (Some(f), Some(q), 0.92);
            let holz = r.add_material(&m)?;
            tafel.ab[n] = (out.modelle.len() as u16, varianten.len() as u16);
            for g in varianten {
                let m = out.modell(r, &s, &g, holz)?;
                tafel.hoch.push(s.hoch());
                out.modelle.push(m);
            }
        }
        out.tafel = Arc::new(tafel);
        Ok(out)
    }

    /// a variant's meshes with their levels
    fn modell(&mut self, r: &mut Renderer, s: &Sorte, g: &Gerechnet, holz: MaterialId) -> gpu::Result<Modell> {
        let bild = match &g.bild {
            Some((b, breit, f, q)) => {
                self.bytes += f.bytes() + q.bytes();
                Some(f.mit(|f| q.mit(|q| r.add_impostor_deep(b, *breit, f, q)))?)
            }
            None => None,
        };
        let ganz = g.bild.as_ref().map_or(1.0, |b| b.0.radius).max(1e-3);
        // (how small a tree is against the view where its picture takes over)
        let weit = bild_ab(ganz);
        let zum_bild = ganz * FY / weit;
        let mut teile = Vec::new();
        // ---- the leaves: the levels leave out the cards that are gone by then
        let l = &g.netz.laub;
        self.dreiecke += l.3.len() / 3 + g.netz.holz.iter().map(|h| h.3.len() / 3).sum::<usize>();
        if !l.3.is_empty() {
            let erst = netz_hin(r, l)?;
            let diagonale = wuchs::diagonale(l);
            let mut stufen = Vec::new();
            for (bis, share) in STUFEN {
                // (so far away that even the nearest and largest card has no more than that share left)
                let below = 1.0 / (Leaves::CARD_FULL * diagonale / (share * ganz) + 1.0 / 1.2);
                if below > 1.05 * zum_bild {
                    let i = wuchs::bis_reihe(l, bis);
                    stufen.push(Lod { mesh: Some(r.add_mesh_level(erst, &render3d::MeshData { positions: &l.0, normals: &l.1, uvs: &l.2, indices: &i })?), below });
                }
            }
            stufen.push(Lod { mesh: bild, below: zum_bild });
            if bild.is_some() {
                stufen.push(Lod { mesh: None, below: WEG });
            }
            r.set_lods(erst, &stufen)?;
            self.gleich(r, erst, &mut stufen, ganz)?;
            r.set_lod_band(erst, BLENDE_BILD)?;
            r.set_mesh_views(erst, MeshViews { camera: true, cascades: [false; 4] })?;
            teile.push((erst, Teilstoff::Laub));
        }
        // ---- the wood: first its twigs go (the leaves are before them), with the crown the rest
        let h = &g.netz.holz;
        if !h[0].3.is_empty() {
            let erst = netz_hin(r, &h[0])?;
            let traegt = l.3.is_empty();
            let mut stufen = Vec::new();
            for (k, m) in [(1usize, 38.0f32), (2, 95.0)] {
                let below = ganz * FY / m;
                if below > 1.05 * zum_bild && !h[k].3.is_empty() {
                    stufen.push(Lod { mesh: Some(netz_hin(r, &h[k])?), below });
                }
            }
            stufen.push(Lod { mesh: if traegt { bild } else { None }, below: zum_bild });
            if traegt && bild.is_some() {
                stufen.push(Lod { mesh: None, below: WEG });
            }
            r.set_lods(erst, &stufen)?;
            self.gleich(r, erst, &mut stufen, ganz)?;
            r.set_lod_band(erst, BLENDE_BILD)?;
            teile.push((erst, Teilstoff::Fest(holz)));
        }
        // ---- a crown throws the shadow of plain faces, no texels to look at: what is finer than they are the sun's disc blurs from up there
        if !g.schatten.3.is_empty() {
            let schatten = netz_hin(r, &g.schatten)?;
            r.set_mesh_views(schatten, MeshViews { camera: false, cascades: [true; 4] })?;
            r.set_lods(schatten, &[Lod { mesh: None, below: 0.02 }])?;
            teile.push((schatten, Teilstoff::Fest(holz)));
        }
        if let Some(b) = bild {
            // (alone it stands too far away to throw a shadow into the cascades)
            r.set_lods(b, &[Lod { mesh: None, below: WEG }])?;
            r.set_lod_band(b, BLENDE)?;
            r.set_mesh_views(b, MeshViews { camera: true, cascades: [false; 4] })?;
        }
        let fern = match (bild, &g.bild) {
            (Some(b), Some((bake, ..))) => {
                // (a bush is gone at two thirds of the way)
                let k = 0.62 + 0.38 * ((ganz - 1.5) / 7.0).clamp(0.0, 1.0);
                let mut m = [b; 2];
                for (m, bis) in m.iter_mut().zip(FERN_BIS) {
                    *m = stellvertreter(r, bake.center, &[Lod { mesh: Some(b), below: 1.0e6 }, Lod { mesh: None, below: ganz * FY / (k * bis) }])?;
                }
                // (one that stands by itself throws its shadow over the land as far as there are any; among others the woods' roof does, wald/dach.rs)
                r.set_far_caster(m[1], true)?;
                Some(m)
            }
            _ => None,
        };
        let wurf = match (bild, &g.bild) {
            (Some(b), Some((bake, ..))) => {
                let m = stellvertreter(r, bake.center, &[Lod { mesh: Some(b), below: 1.0e6 }])?;
                r.set_mesh_views(m, MeshViews { camera: false, cascades: [false; 4] })?;
                r.set_far_caster(m, true)?;
                Some(m)
            }
            _ => None,
        };
        Ok(Modell { teile, bild, fern, wurf, bogen: s.bogen() })
    }

    /// the sphere that counts is the one round all of a mesh's levels: the thresholds as if it were the tree's
    fn gleich(&self, r: &mut Renderer, m: MeshId, stufen: &mut [Lod], ganz: f32) -> gpu::Result<()> {
        let k = r.cull_sphere(m).map_or(1.0, |s| s.1) as f32 / ganz;
        for x in stufen.iter_mut() {
            x.below *= k;
        }
        r.set_lods(m, stufen)
    }

    fn stoff(&self, w: &Wahl, m: &Modell) -> MaterialId {
        if m.bogen == Bogen::Duerr {
            return self.tot;
        }
        let v = &self.laub[w.art as usize];
        v.iter().find(|v| v.0 == m.bogen).unwrap_or(&v[0]).1[w.ton as usize]
    }

    /// a kind of the airfields' own trees (game2_core munster.rs PFLANZEN: its name, how high it is meant): variants of it in two tones, each with all its
    /// steps, how large each is against that height.  Every one throws its far shadow: on the open heath one without it floats
    #[allow(clippy::type_complexity)]
    pub fn vom_platz(&self, name: &str, hoch: f32) -> Option<Vec<(Vec<(MeshId, MaterialId)>, f32)>> {
        let (sorten, art): (&[S], Baumart) = match name {
            "kiefer" => (&[S::KieferWald, S::KieferWald, S::KieferFrei], Baumart::Kiefer),
            "birke" => (&[S::BirkeWald, S::BirkeFrei], Baumart::Birke),
            "wacholder" => (&[S::Wacholder], Baumart::Wacholder),
            _ => return None,
        };
        let mut out = Vec::new();
        for ton in [0u8, 1, 3] {
            for s in sorten {
                for v in 0..self.tafel.ab[*s as usize].1 {
                    let w = self.tafel.modell(*s as usize, v, art, ton)?;
                    let m = self.modelle.get(w.modell as usize)?;
                    let mut n: Vec<(MeshId, MaterialId)> = m.teile.iter().map(|(mesh, stoff)| (*mesh, match stoff { Teilstoff::Fest(m) => *m, Teilstoff::Laub => self.stoff(&w, m) })).collect();
                    if let Some(wurf) = m.wurf {
                        n.push((wurf, self.stoff(&w, m)));
                    }
                    // (they differ a little in height among each other)
                    out.push((n, hoch / self.tafel.hoch[w.modell as usize] * [1.0, 1.10, 0.92][out.len() % 3]));
                }
            }
        }
        Some(out)
    }

    /// how many instances `nah` makes of one that stands by itself
    pub fn zahl(&self, w: &Wahl) -> usize {
        self.modelle.get(w.modell as usize).map_or(0, |m| m.teile.len() + usize::from(m.wurf.is_some()))
    }

    /// a tree with all its steps; `allein`: it stands by itself or at a wood's edge
    pub fn nah(&self, s: &mut Scene, w: &Wahl, allein: bool, t: &Transform, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        let Some(m) = self.modelle.get(w.modell as usize) else { return Ok(()) };
        for (mesh, stoff) in &m.teile {
            let material = match stoff { Teilstoff::Fest(m) => *m, Teilstoff::Laub => self.stoff(w, m) };
            ids.push(s.add(Instance { mesh: *mesh, material, transform: *t })?);
        }
        if let Some(mesh) = m.wurf.filter(|_| allein) {
            ids.push(s.add(Instance { mesh, material: self.stoff(w, m), transform: *t })?);
        }
        Ok(())
    }

    /// its picture alone (one that has none: all of it); `allein`: it stands by itself or at a wood's edge
    pub fn fern(&self, s: &mut Scene, w: &Wahl, allein: bool, t: &Transform, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        let Some(m) = self.modelle.get(w.modell as usize) else { return Ok(()) };
        match m.fern.map(|f| f[usize::from(allein)]) {
            Some(mesh) => ids.push(s.add(Instance { mesh, material: self.stoff(w, m), transform: *t })?),
            None => self.nah(s, w, allein, t, ids)?,
        }
        Ok(())
    }

    /// (for the tests) the meshes, the pictures
    pub fn netze(&self, w: &Wahl) -> (Vec<MeshId>, Option<MeshId>) {
        self.modelle.get(w.modell as usize).map_or((Vec::new(), None), |m| (m.teile.iter().map(|t| t.0).collect(), m.bild))
    }
}

/// a mesh of nothing about a place that stands for others from some distance on
pub fn stellvertreter(r: &mut Renderer, mitte: [f32; 3], stufen: &[Lod]) -> gpu::Result<MeshId> {
    let m = r.add_mesh(&render3d::MeshData { positions: &[mitte; 3], normals: &[[0.0, 1.0, 0.0]; 3], uvs: &[[0.0; 2]; 3], indices: &[0, 1, 2] })?;
    r.set_lods(m, stufen)?;
    r.set_lod_band(m, BLENDE)?;
    r.set_mesh_views(m, MeshViews { camera: true, cascades: [false; 4] })?;
    Ok(m)
}

/// the sheet a kind's leaves are on
fn bogen_von(a: Baumart) -> Bogen {
    use Baumart as B;
    match a {
        B::Linde | B::Erle | B::Hasel => Bogen::Linde,
        B::Kastanie => Bogen::Kastanie,
        B::Ahorn => Bogen::Ahorn,
        B::Eiche => Bogen::Eiche,
        B::Buche => Bogen::Buche,
        B::Birke => Bogen::Birke,
        B::Weide => Bogen::Weide,
        B::Pappel => Bogen::Pappel,
        B::Esche => Bogen::Esche,
        B::Apfel | B::Birne | B::Kirsche => Bogen::Apfel,
        B::Fichte => Bogen::Fichte,
        B::Tanne | B::Eibe | B::Wacholder => Bogen::Tanne,
        B::Kiefer | B::Latsche => Bogen::Kiefer,
        B::Laerche => Bogen::Laerche,
        B::Strauch => Bogen::Busch,
    }
}

/// a kind's bark, as Baeume::rinden has them
pub fn rinde_von(art: Baumart) -> usize {
    use Baumart as B;
    (match art {
        B::Buche | B::Tanne | B::Hasel => Rinde::Buche,
        B::Eiche | B::Weide | B::Pappel | B::Linde => Rinde::Eiche,
        B::Kiefer => Rinde::Kiefer,
        B::Birke => Rinde::Birke,
        a if a.nadel() || a == B::Kastanie => Rinde::Fichte,
        _ => Rinde::Esche,
    }) as usize
}

/// which model a tree is
fn sorte_fuer(art: Baumart, wuchs: Wuchs, hoch: f32, wurf: u32) -> S {
    use Baumart as B;
    let wald = wuchs == Wuchs::Bestand;
    match art {
        _ if wuchs == Wuchs::Tot => if art.nadel() { S::TotNadel } else { S::TotLaub },
        B::Kiefer => if wald { S::KieferWald } else { S::KieferFrei },
        B::Birke => if wald { S::BirkeWald } else { S::BirkeFrei },
        B::Wacholder => S::Wacholder,
        B::Fichte | B::Tanne | B::Laerche if wuchs == Wuchs::Jung || hoch < 7.5 => if art == B::Laerche { S::Laerche } else { S::FichteJung },
        B::Fichte => if wald { S::FichteWald } else { S::FichteFrei },
        B::Tanne => if wald { S::Tanne } else { S::FichteFrei },
        B::Laerche => S::Laerche,
        B::Strauch => S::Strauch,
        B::Hasel => S::Hasel,
        B::Latsche => S::Latsche,
        B::Eibe => S::Eibe,
        B::Apfel | B::Kirsche => S::Apfel,
        B::Birne => S::Birne,
        // (along a stream every third one is lopped every few years)
        B::Weide => if hoch < 9.5 && wurf >> 21 & 1 == 0 { S::Kopfweide } else { S::Weide },
        B::Pappel => S::Pappel,
        B::Erle => S::Erle,
        _ if wuchs == Wuchs::Jung => S::LaubJung,
        B::Buche => if wald { S::BucheWald } else { S::BucheFrei },
        B::Eiche => if wald { S::EicheWald } else { S::EicheFrei },
        B::Ahorn => if wald { S::AhornWald } else { S::AhornFrei },
        B::Linde => if wald { S::LindeWald } else { S::LindeFrei },
        B::Kastanie => S::Kastanie,
        B::Esche => if wald { S::EscheWald } else { S::EscheFrei },
    }
}

/// so far away a tree among others is gone (m; `Modell::fern`)
pub fn geht(art: Baumart, wuchs: Wuchs, hoch: f32) -> f32 {
    let m = sorte(sorte_fuer(art, wuchs, hoch, 0) as usize).hoch();
    // (a model's sphere is a little more than half as high as it)
    let k = 0.62 + 0.38 * ((0.55 * m - 1.5) / 7.0).clamp(0.0, 1.0);
    k * FERN_BIS[0] * hoch / m
}

impl Wahl {
    /// the same tree with scorched leaves
    pub fn versengt(self) -> Wahl {
        Wahl { ton: BRAUN + (self.ton & 1), ..self }
    }
}

impl Tafel {
    pub fn wahl(&self, art: Baumart, wuchs: Wuchs, hoch: f32, wurf: u32) -> Wahl {
        let s = sorte_fuer(art, wuchs, hoch, wurf) as usize;
        let (ab, zahl) = self.ab[s];
        let modell = ab + (wurf >> 9) as u16 % zahl.max(1);
        let m = self.hoch.get(modell as usize).copied().unwrap_or_else(|| voll(art));
        Wahl { modell, gross: hoch / m, art: art as u8, ton: (wurf >> 3 & 3) as u8 }
    }

    /// the tree `von` without its leaves, so high now
    pub fn kahl(&self, von: &Wahl, art: Baumart, hoch: f32, wurf: u32) -> Wahl {
        let da = |s: S| { let (ab, n) = self.ab[s as usize]; (ab..ab + n).contains(&von.modell) };
        let wald = [S::BucheWald, S::EicheWald, S::AhornWald, S::LindeWald, S::EscheWald, S::BirkeWald, S::BirkeFrei, S::Erle, S::Pappel].into_iter().any(da);
        let s = if art.nadel() { S::TotNadel } else if hoch < 6.5 { S::KahlKlein } else if wald { S::KahlHoch } else { S::KahlBreit };
        let (ab, zahl) = self.ab[s as usize];
        let modell = ab + (wurf >> 9) as u16 % zahl.max(1);
        Wahl { modell, gross: hoch / self.hoch.get(modell as usize).copied().unwrap_or(hoch), ..*von }
    }

    /// (for the tests) a model by its number
    pub fn modell(&self, s: usize, variante: u16, art: Baumart, ton: u8) -> Option<Wahl> {
        let (ab, zahl) = *self.ab.get(s)?;
        (variante < zahl).then_some(Wahl { modell: ab + variante, gross: 1.0, art: art as u8, ton })
    }
}

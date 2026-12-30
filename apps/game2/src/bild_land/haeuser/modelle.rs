// bild_land/haeuser/modelle -- the small things on the GPU: each once, with what stands for it from afar; where one stands is a `Stelle`.  The trees
// among them are the woods' (../baeume)

use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::Wagenart;
use landstrich::baeume::Wuchs;
use landstrich::typen::Dingart;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Lod, MaterialId, MeshId, Renderer, Scene, Transform};

use crate::fuhrpark::transform;
use rt::sync::SpinLock;

use super::{baeume, dinge, wrack};
use crate::bild_land::autos;
use crate::bild_land::baeume::{Baeume, Tafel, Wahl};
use crate::bild_land::{netz_hin, Stoff};
use crate::bild_weite::Netz;

pub const DINGE: [Dingart; ARTEN] = {
    use Dingart::*;
    [Laterne, Bank, Brunnen, Denkmal, Schild, Ortsschild, Haltestelle, Litfasssaeule, Telefonzelle, Muelleimer, Container, Fahnenmast, Auto, Lieferwagen, Traktor, Anhaenger, Bagger, Gabelstapler, Boot, Strohballen, Holzstapel, Palettenstapel, Fass, Rohre, Kabeltrommel, Muellcontainer, Strommast, Leitungsmast, Oberleitungsmast, Signal, Prellbock,
        Schranke, Gueterwagen, Kesselwagen, Flachwagen, Lokomotive, Marktstand, Sonnenschirm, Grabstein, Wegkreuz, Bildstock, Hochsitz, Futterkrippe, Picknicktisch, Wegweiser, Felsblock, Panzersperre, Sandsaecke, Wachhaus, Zielscheibe,
        Muelltonnen, Waescheleine, Waeschespinne, Gartenmoebel, Schaukel, Rutsche, Sandkasten, Klettergeruest, Trampolin, Tischtennis, Kompost, Gewaechshaus, Hochbeet, Teppichstange, Misthaufen, Schuettgut, Fahrraeder, Stromkasten, Briefkasten,
        Hydrant, Poller, Kiosk, Blumenkuebel, Zapfsaeule, Einkaufswagen, Schuttmulde, Baukran, Baustoffe, Wohnwagen, Zelt, Steg,
        Bauwagen, Toilettenhaus, Steinpalette, Baustahl, Schalholz, Sandhaufen, Erdhaufen, Bauschild,
        Rundbecken, Belebung, Absetzbecken, Sandfang, Faulturm, Gasblase, Rohrleitung, Umspanner, Schaltfeld, Schwimmbecken, Planschbecken, Sprungturm, Wasserrutsche, Fussbecken, Liegen, Haufen, Schuettbox, Schrotthaufen,
        Wagenbox, Parkschranke, Parkautomat, Tafel, Ladesaeule, Gitterboxen, Reifenstapel, Wrackstapel, Stahllager, Betonteile, Ballen, Kleintank, Buerocontainer, Foerderband, Siebanlage, Lichtmast, Containerstapel, Schiffspoller,
        Zapfinsel, Preistafel, Trainerbank, Spielstand, Bandbruecke, Pflanztisch, Folientunnel, Grab, Kuehlaggregat, Loeschteich, Uebungsturm, Auslauf]
};
const ARTEN: usize = 137;
/// the things' numbers come first, then the trees' kinds, then the cars' (../autos)
pub const BAUM: u8 = 160;
pub const AUTO: u8 = 190;
const _: () = assert!(ARTEN <= BAUM as usize && BAUM as usize + baeume::ARTEN.len() <= AUTO as usize && AUTO as usize + Wagenart::ZAHL <= 256, "things, trees and cars share one byte");

/// where one stands
#[derive(Clone, Copy, Debug)]
pub struct Stelle {
    /// a thing (its kind, its variant), a car (AUTO + its kind, its colour) or a tree (BAUM + its kind, 0)
    pub was: (u8, u8),
    /// about its square's middle
    pub ort: [f32; 3],
    /// its front
    pub hin: (f32, f32),
    /// (a car) how it stands on its ground, instead of `hin`
    pub dreh: Option<[f32; 4]>,
    pub gross: f32,
    /// which one it is: a tree by its place (`stelle` of zellen.rs), a thing by its place's and its own number
    pub nr: (i32, i32),
}

impl Stelle {
    pub fn ist_baum(&self) -> bool {
        (BAUM..AUTO).contains(&self.was.0)
    }
}

/// what happened to one: it stands; a tree lies this way, since when (s); a thing was run over
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zustand {
    Steht,
    Gefallen([f64; 2], f64),
    Platt,
    /// not there: something else stands for it (a tree without its crown: ../stuempfe.rs)
    Fort,
}

type Teile = Vec<(MeshId, Stoff)>;
/// a model's parts broken, what stands for each from afar
type Wrack = Vec<(Netz, Option<Netz>)>;

pub struct Modelle {
    dinge: Vec<Vec<Teile>>,
    /// what is left of them, part by part (wrack.rs; empty: nothing breaks it); how far they reach from their foot: across, along, up
    wracks: Vec<Vec<Vec<MeshId>>>,
    weit: Vec<Vec<[f32; 3]>>,
    pub autos: autos::Netze,
    /// (a kind of car that is not baked: the plain one of dinge.rs)
    ersatz: Vec<Teile>,
    /// (for the measurements) the coarser ones of dinge.rs' models
    stufen: Vec<(MeshId, Vec<Lod>)>,
    baeume: Arc<Baeume>,
    pub dreiecke: usize,
}

/// which of the woods' models stands for a tree of a place
pub fn baumwahl(tafel: &Tafel, art: landstrich::typen::Baumart, hoch: f32, nr: (i32, i32)) -> Wahl {
    tafel.wahl(art, Wuchs::Frei, hoch, landstrich::noise::hash2(nr.0, nr.1, 0x6E1))
}

/// a mesh with its coarser ones
fn stufen(r: &mut Renderer, m: MeshId, l: &[(Option<MeshId>, f32)]) -> gpu::Result<()> {
    let l: Vec<Lod> = l.iter().map(|&(mesh, below)| Lod { mesh, below }).collect();
    r.set_lods(m, &l)
}

impl Modelle {
    pub fn neu(r: &mut Renderer, waldbaeume: Arc<Baeume>) -> gpu::Result<Modelle> {
        // ---- all of them worked out beside each other
        let ding = SpinLock::new(Vec::new());
        let _ = plat::parallel_for(ARTEN, &|n, _| {
            let v: Vec<(dinge::Modell, Wrack)> = (0..dinge::zahl(DINGE[n])).map(|v| {
                let m = dinge::modell(DINGE[n], v);
                let w = if game2_core::land_boden::zerbricht(DINGE[n]) { wrack::brechen(&m.nah, (n as u32) << 8 ^ v as u32).into_iter().map(|w| { let g = (m.wechsel > 0.0).then(|| wrack::grob(&w.1)); (w.1, g) }).collect() } else { Vec::new() };
                (m, w)
            }).collect();
            ding.lock().push((n, v));
        });
        let mut ding = core::mem::take(&mut *ding.lock());
        ding.sort_unstable_by_key(|d| d.0);
        let ordner = crate::arg("--zivil").or_else(crate::welt::munster);
        let autos = autos::Netze::neu(r, ordner.as_deref())?;
        crate::out(&alloc::format!("  Autos: {}\n", autos.stand()));
        let mut out = Modelle { dinge: Vec::new(), wracks: Vec::new(), weit: Vec::new(), autos, ersatz: Vec::new(), stufen: Vec::new(), baeume: waldbaeume, dreiecke: 0 };
        for (_, varianten) in ding {
            let (mut v, mut wracks, mut weit) = (Vec::new(), Vec::new(), Vec::new());
            for (m, w) in varianten {
                let mut rest = Vec::new();
                for (netz, grob) in &w {
                    out.dreiecke += netz.3.len() / 3;
                    let mesh = netz_hin(r, netz)?;
                    let k = (radius(&netz.0) / w.iter().map(|w| radius(&w.0.0)).fold(1e-3, f32::max)).min(1.0);
                    let mut l = Vec::new();
                    if let Some(g) = grob.as_ref().filter(|g| !g.3.is_empty() && g.3.len() < netz.3.len()) {
                        l.push((Some(netz_hin(r, g)?), m.wechsel * k));
                    }
                    l.push((None, m.weg * k));
                    stufen(r, mesh, &l)?;
                    rest.push(mesh);
                }
                wracks.push(rest);
                weit.push(m.nah.iter().flat_map(|n| &n.1.0).fold([0.0f32; 3], |a, p| [a[0].max(p[0].abs()), a[1].max(p[2].abs()), a[2].max(p[1])]));
                let mut t = Teile::new();
                // (a coarse one has fewer parts: each belongs to one of the same material, the rest ends where it begins)
                let mut fern: Vec<(Stoff, Option<MeshId>)> = Vec::new();
                for (s, n) in &m.fern {
                    fern.push((*s, Some(netz_hin(r, n)?)));
                }
                // (how small it is follows from the whole: its parts go together)
                let ganz = m.nah.iter().map(|n| radius(&n.1.0)).fold(0.0f32, f32::max).max(1e-3);
                for (s, n) in &m.nah {
                    out.dreiecke += n.3.len() / 3;
                    let mesh = netz_hin(r, n)?;
                    let k = radius(&n.0) / ganz;
                    let mut l = Vec::new();
                    if m.wechsel > 0.0 {
                        let f = fern.iter_mut().find(|f| f.0 == *s && f.1.is_some()).and_then(|f| f.1.take());
                        l.push((f, m.wechsel * k));
                        if f.is_some() {
                            l.push((None, m.weg * k));
                        }
                    } else {
                        l.push((None, m.weg * k));
                    }
                    stufen(r, mesh, &l)?;
                    out.stufen.push((mesh, l.iter().map(|&(mesh, below)| Lod { mesh, below }).collect()));
                    t.push((mesh, *s));
                }
                v.push(t);
            }
            out.dinge.push(v);
            out.wracks.push(wracks);
            out.weit.push(weit);
        }
        for a in Wagenart::ALLE {
            use Wagenart::*;
            let (ding, v) = match a {
                Kleinwagen | Kompakt | Motorrad | Sportwagen | Oldtimer => (Dingart::Auto, 1),
                Limousine | Taxi => (Dingart::Auto, 0),
                Kombi | Gelaendewagen | Van | Pickup | Streifenwagen | Hochdach => (Dingart::Auto, 2),
                Lieferwagen | Kastenwagen | Koffer | Pritsche | Stadtbus | Reisebus => (Dingart::Lieferwagen, 0),
                Traktor => (Dingart::Traktor, 0),
                Bagger => (Dingart::Bagger, 0),
                Wohnwagen => (Dingart::Wohnwagen, 0),
                Anhaenger | Ladewagen | Pflug | Egge => (Dingart::Anhaenger, 0),
                Gabelstapler => (Dingart::Gabelstapler, 0),
                Radlader | Raupe | Walze | Radbagger | Maehdrescher => (Dingart::Bagger, 0),
                Kipper | Muellwagen | Fahrmischer | Tankwagen | Kuehlwagen | Feuerwehr | Rettungswagen | Autokran | Sattelzug | Wohnmobil => (Dingart::Lieferwagen, 0),
                Container => (Dingart::Container, 0),
                Mulde => (Dingart::Schuttmulde, 0),
                Fahrraeder => (Dingart::Fahrraeder, 0),
                Lok => (Dingart::Lokomotive, 0),
                Gueterwagen => (Dingart::Gueterwagen, 0),
                Offenwagen => (Dingart::Gueterwagen, 2),
                Kesselwagen => (Dingart::Kesselwagen, 0),
                Flachwagen => (Dingart::Flachwagen, 0),
                Ruderboot => (Dingart::Boot, 1),
                Motorboot | Segelboot | Kajuetboot => (Dingart::Boot, 0),
                Ausflugsschiff | Fischkutter | Hausboot | Frachtkahn | Faehre => (Dingart::Boot, 2),
            };
            let t = out.dinge[dingnummer(ding) as usize][v].clone();
            out.ersatz.push(t);
        }
        Ok(out)
    }

    /// (for the measurements: what the cars cost) all of them out of the picture (0), in it again (1), their coarser stages so many times earlier
    pub fn autos_zeigen(&self, r: &mut Renderer, wie: f32) -> gpu::Result<()> {
        let ihre = |m: &MeshId| self.ersatz.iter().flatten().any(|t| t.0 == *m);
        for (m, l) in self.autos.stufen.iter().chain(self.stufen.iter().filter(|s| ihre(&s.0))) {
            if wie <= 0.0 {
                r.set_lods(*m, &[Lod { mesh: None, below: 1e6 }])?;
            } else {
                r.set_lods(*m, &l.iter().map(|l| Lod { mesh: l.mesh, below: if l.mesh.is_some() { l.below * wie } else { l.below } }).collect::<Vec<_>>())?;
            }
        }
        Ok(())
    }

    fn teile(&self, st: &Stelle) -> &Teile {
        &self.dinge[st.was.0 as usize][st.was.1 as usize]
    }

    /// a tree: which of the woods' models stands for it
    fn baum(&self, st: &Stelle) -> Option<Wahl> {
        let art = *baeume::ARTEN.get((st.was.0 as usize).checked_sub(BAUM as usize)?)?;
        let hoch = st.gross * baeume::gestalt(art).hoch;
        Some(baumwahl(&self.baeume.tafel, art, hoch, st.nr))
    }

    /// how many instances one has
    pub fn zahl(&self, st: &Stelle) -> usize {
        if let Some(a) = auto(st) {
            return self.autos.arten[a].as_ref().map_or_else(|| self.ersatz[a].len(), |a| a.teile.len());
        }
        self.baum(st).map_or_else(|| self.teile(st).len(), |w| self.baeume.zahl(&w))
    }

    /// where one is: as it stands, or as it lies
    pub fn lage(&self, um: [f64; 2], st: &Stelle, z: Zustand) -> Transform {
        let mut st = *st;
        if let Some(w) = self.baum(&st) {
            st.gross = w.gross;
        }
        if let Some(w) = self.weit.get(st.was.0 as usize).and_then(|w| w.get(st.was.1 as usize)).filter(|_| st.dreh.is_none() && !st.ist_baum()) {
            match z {
                // (what is broad does not fall into the ground: it lies on its side.  A mast's arm bends)
                Zustand::Gefallen(hin, t) if w[2] < 3.4 => {
                    let (a, b) = ((hin[0] * st.hin.1 as f64 - hin[1] * st.hin.0 as f64).abs() as f32, (hin[0] * st.hin.0 as f64 + hin[1] * st.hin.1 as f64).abs() as f32);
                    st.ort[1] += st.gross * (a * w[0] + b * w[1]) * physics::math::clamp(t / 1.5, 0.0, 1.0) as f32;
                }
                // (its pieces lie another way each time)
                Zustand::Platt if self.wrack(&st).is_some() => {
                    let d = core::f32::consts::TAU * super::form::wuerfel(st.nr.0 as u32, st.nr.1 as u32 ^ 0x3A7) * if w[0].max(w[1]) > 1.6 { 0.06 } else { 1.0 };
                    let (s, c) = (landstrich::math::sin(d), landstrich::math::cos(d));
                    st.hin = (st.hin.0 * c - st.hin.1 * s, st.hin.0 * s + st.hin.1 * c);
                    return lage(um, &st, Zustand::Steht);
                }
                _ => {}
            }
        }
        lage(um, &st, z)
    }

    fn wrack(&self, st: &Stelle) -> Option<&Vec<MeshId>> {
        self.wracks.get(st.was.0 as usize)?.get(st.was.1 as usize).filter(|w| !w.is_empty())
    }

    /// which mesh its part `k` has then (None: always the same one)
    pub fn netz(&self, st: &Stelle, k: usize, z: Zustand) -> Option<MeshId> {
        let w = self.wrack(st)?;
        if z == Zustand::Platt { w.get(k).copied() } else { self.teile(st).get(k).map(|t| t.0) }
    }

    /// which of them are boats, the first instance of each
    pub fn boote(&self, st: &[Stelle]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut vor = 0;
        for (n, t) in st.iter().enumerate() {
            if auto(t).is_some_and(|a| game2_core::autos::Wagenart::ALLE[a].mass().tief > 0.0) {
                out.push((n, vor));
            }
            vor += self.zahl(t);
        }
        out
    }

    /// where a boat is just now
    pub fn schaukeln(&self, um: [f64; 2], st: &Stelle, t: f64) -> Transform {
        let ort = Vec3::new(um[0] + st.ort[0] as f64, st.ort[1] as f64, um[1] + st.ort[2] as f64);
        let lang = auto(st).map_or(4.0, |a| game2_core::autos::Wagenart::ALLE[a].mass().halb[2]);
        let (p, q) = autos::taue::schaukeln(ort, Quat::from_f32(st.dreh.unwrap_or([0.0, 0.0, 0.0, 1.0])), lang, t);
        transform(&Iso::new(p, q), [st.gross; 3])
    }

    pub fn setzen(&self, s: &mut Scene, stoffe: &[Vec<MaterialId>], um: [f64; 2], st: &Stelle, z: Zustand, ids: &mut Vec<InstanceId>) -> gpu::Result<()> {
        let transform = self.lage(um, st, z);
        if let Some(a) = auto(st) {
            match &self.autos.arten[a] {
                Some(a) => for &(mesh, was) in &a.teile {
                    let stoff = autos::stoffe::stoff(was, st.was.1, false, false);
                    ids.push(s.add(Instance { mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform })?);
                },
                None => for &(mesh, stoff) in &self.ersatz[a] {
                    ids.push(s.add(Instance { mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform })?);
                },
            }
            return Ok(());
        }
        if let Some(w) = self.baum(st) {
            return self.baeume.nah(s, &w, true, &transform, ids);
        }
        for (k, &(mesh, stoff)) in self.teile(st).iter().enumerate() {
            let mesh = self.netz(st, k, z).unwrap_or(mesh);
            ids.push(s.add(Instance { mesh, material: stoffe[stoff.0 as usize][stoff.1 as usize], transform })?);
        }
        Ok(())
    }
}

/// which kind of car one is
fn auto(st: &Stelle) -> Option<usize> {
    st.was.0.checked_sub(AUTO).map(|n| n as usize)
}

pub fn lage(um: [f64; 2], st: &Stelle, z: Zustand) -> Transform {
    if z == Zustand::Fort {
        return autos::FORT;
    }
    let ort = Vec3::new(um[0] + st.ort[0] as f64, st.ort[1] as f64, um[1] + st.ort[2] as f64);
    if let Some(q) = st.dreh {
        // (one that was touched is no longer here: ../autos has it)
        return if z == Zustand::Platt { autos::FORT } else { transform(&Iso::new(ort, Quat::from_f32(q)), [st.gross; 3]) };
    }
    // (+z to its front)
    let steht = Quat::from_axis_angle(Vec3::Y, physics::math::atan2(st.hin.0 as f64, st.hin.1 as f64));
    match z {
        Zustand::Steht => transform(&Iso::new(ort, steht), [st.gross; 3]),
        // (over its foot, faster and faster, a little rebound: as the trees of the training area, bild_munster.rs)
        Zustand::Gefallen(hin, t) => {
            let u = physics::math::clamp(t / 1.5, 0.0, 1.0);
            let w = if t < 1.5 { 86.0 * u * u * u } else { 86.0 - 5.0 * physics::math::sin(physics::math::clamp((t - 1.5) / 0.45, 0.0, 1.0) * core::f64::consts::PI) };
            let achse = Vec3::Y.cross(Vec3::new(hin[0], 0.0, hin[1])).normalize_or_zero();
            transform(&Iso::new(ort + Vec3::new(0.0, 0.12 * u, 0.0), Quat::from_axis_angle(achse, w * core::f64::consts::PI / 180.0).mul(steht)), [st.gross; 3])
        }
        // (pressed flat, a little broader)
        Zustand::Platt => transform(&Iso::new(ort, steht), [1.08 * st.gross, 0.24 * st.gross, 1.04 * st.gross]),
        Zustand::Fort => autos::FORT,
    }
}

fn radius(p: &[[f32; 3]]) -> f32 {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in p {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
        }
    }
    let d = super::form::minus(hi, lo);
    0.5 * super::form::wurzel(super::form::punkt(d, d))
}

pub fn dingnummer(a: Dingart) -> u8 {
    DINGE.iter().position(|d| *d == a).unwrap_or(0) as u8
}

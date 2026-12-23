// aufsatz_speicher -- (Munster) the containers and flat racks in a saved game (section "AUFS", only when there are some): each one's place, what
// holds it, its feet, doors, what is in it; the loads on the racks; the vehicles that carry one or lift one, with their arms, and how far their
// work is.  The other vehicles of the training area are not in a save (speicher.rs), so they are where they are; whatever holds a container is.
//
//   schreiben, Gelesen::lesen, Gelesen::uebernehmen
//
// A save is read whole before anything changes.  A vehicle that is another one now (another game's order) is left alone: what it carried stands
// on the ground where it was.

use alloc::string::String;
use alloc::vec::Vec;

use game::save::{Reader, SaveError, Writer};
use physics::{Iso, Quat, Simulation, Vec3};

use crate::containerheber::Heber;
use crate::container::{Aufsatz, Halt, INHALTE, SORTEN};
use crate::gefecht::Gefecht;
use crate::hakenlader::Ablauf;

pub const TAG: [u8; 4] = *b"AUFS";
pub const VERSION: u16 = 1;

pub(crate) fn iso(w: &mut Writer, i: &Iso) {
    w.vec3(i.pos);
    for x in [i.rot.x, i.rot.y, i.rot.z, i.rot.w] {
        w.f64(x);
    }
}

pub(crate) fn lies_iso(r: &mut Reader<'_>) -> Result<Iso, SaveError> {
    let pos = Vec3::new(r.finite()?, r.finite()?, r.finite()?);
    let q = Quat::new(r.finite()?, r.finite()?, r.finite()?, r.finite()?);
    let l = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    if (l - 1.0).abs() > 1e-3 { Err(r.malformed("eine Drehung")) } else { Ok(Iso::new(pos, q)) }
}

pub(crate) fn zahlen<const N: usize>(r: &mut Reader<'_>) -> Result<[f64; N], SaveError> {
    let mut v = [0.0; N];
    for x in &mut v {
        *x = r.finite()?;
    }
    Ok(v)
}

fn halt(w: &mut Writer, h: Halt) {
    let (art, k, rel) = match h {
        Halt::Steht { auf: None } => (0, 0, None),
        Halt::Steht { auf: Some(m) } => (1, m, None),
        Halt::Fahrzeug { k } => (2, k, None),
        Halt::Haken { k } => (3, k, None),
        Halt::Rahmen { k, rel } => (4, k, Some(rel)),
        Halt::Flugzeug { k, rel } => (5, k, Some(rel)),
        Halt::Frei => (6, 0, None),
    };
    w.u8(art);
    w.u32(k as u32);
    iso(w, &rel.unwrap_or(Iso::IDENTITY));
}

fn lies_halt(r: &mut Reader<'_>) -> Result<Halt, SaveError> {
    let (art, k, rel) = (r.u8()?, r.u32()? as usize, lies_iso(r)?);
    Ok(match art {
        0 => Halt::Steht { auf: None },
        1 => Halt::Steht { auf: Some(k) },
        2 => Halt::Fahrzeug { k },
        3 => Halt::Haken { k },
        4 => Halt::Rahmen { k, rel },
        5 => Halt::Flugzeug { k, rel },
        6 => Halt::Frei,
        _ => return Err(r.malformed("was einen Container hält")),
    })
}

/// a vehicle that has to do with one
struct Wagen {
    k: usize,
    datei: String,
    koerper: Iso,
    v: [Vec3; 2],
    gelenke: Vec<f64>,
}

/// a load on a rack: which, of what kind, tied down on which one, where
struct Last {
    i: usize,
    sorte: usize,
    auf: Option<usize>,
    lage: Iso,
}

/// what a save says
pub(crate) struct Gelesen {
    alle: Vec<(Aufsatz, [Vec3; 2])>,
    wagen: Vec<Wagen>,
    haken: Vec<Ablauf>,
    heber: Vec<Heber>,
    lasten: Vec<Last>,
}

pub(crate) fn schreiben(g: &Gefecht, sim: &Simulation, w: &mut Writer) {
    let a = &g.aufsaetze;
    w.u32(a.alle.len() as u32);
    for x in &a.alle {
        w.u8(x.sorte as u8);
        w.str(INHALTE[x.inhalt].name);
        x.schreiben(w);
        halt(w, x.halt);
        let v = Some(()).filter(|()| x.halt == Halt::Frei).and_then(|()| x.koerper_eins()).and_then(|k| sim.velocity(k)).unwrap_or_default();
        w.vec3(v.0);
        w.vec3(v.1);
    }
    // ---- the vehicles
    let traegt = |k: usize| a.alle.iter().any(|x| matches!(x.halt, Halt::Fahrzeug { k: m } | Halt::Haken { k: m } | Halt::Rahmen { k: m, .. } | Halt::Flugzeug { k: m, .. } if m == k) || x.stuetze().is_some_and(|s| s == k));
    let dran: Vec<usize> = (0..g.panzer.len()).filter(|&k| g.panzer[k].bau.auflage.is_some() || g.panzer[k].bau.greifer.is_some() || traegt(k)).filter(|&k| !g.panzer[k].zerstoert()).collect();
    w.u32(dran.len() as u32);
    for k in dran {
        let p = &g.panzer[k];
        w.u32(k as u32);
        w.str(p.bau.art.datei());
        iso(w, &sim.iso(p.koerper).unwrap_or(Iso::IDENTITY));
        let v = sim.velocity(p.koerper).unwrap_or_default();
        w.vec3(v.0);
        w.vec3(v.1);
        w.u32(p.gelenke.len() as u32);
        for x in &p.gelenke {
            w.f64(*x);
        }
    }
    w.u32(a.haken.len() as u32);
    for h in &a.haken {
        h.schreiben(w);
    }
    w.u32(a.heber.len() as u32);
    for h in &a.heber {
        h.schreiben(w);
    }
    // ---- what is on the racks
    let lasten = g.auf_pritschen(sim);
    w.u32(lasten.len() as u32);
    for (i, sorte, auf, l) in lasten {
        w.u32(i as u32);
        w.str(crate::ladung::SORTEN[sorte].datei);
        w.u32(auf.map_or(u32::MAX, |n| n as u32));
        iso(w, &l);
    }
}

impl Gelesen {
    pub(crate) fn lesen(r: &mut Reader<'_>) -> Result<Gelesen, SaveError> {
        let n = r.count(64)?;
        let mut alle = Vec::with_capacity(n);
        for _ in 0..n {
            let sorte = r.u8()? as usize;
            if sorte >= SORTEN.len() {
                return Err(r.malformed("die Sorte eines Containers"));
            }
            // (a save of a newer game may name something this one does not know: it is empty then)
            let inhalt = crate::container::inhalt_nr(&r.string()?).unwrap_or(0);
            let mut a = Aufsatz::lesen(r, sorte, inhalt)?;
            a.halt = lies_halt(r)?;
            alle.push((a, [r.vec3()?, r.vec3()?]));
        }
        for (i, (a, _)) in alle.iter().enumerate() {
            if matches!(a.halt, Halt::Steht { auf: Some(m) } if m >= n || m == i) {
                return Err(r.malformed("worauf ein Container steht"));
            }
        }
        let mut wagen = Vec::new();
        for _ in 0..r.count(100)? {
            let (k, datei, koerper, v) = (r.u32()? as usize, r.string()?, lies_iso(r)?, [r.vec3()?, r.vec3()?]);
            let gelenke = (0..r.count(8)?).map(|_| r.finite()).collect::<Result<Vec<_>, _>>()?;
            wagen.push(Wagen { k, datei, koerper, v, gelenke });
        }
        let mut haken = Vec::new();
        for _ in 0..r.count(100)? {
            let h = Ablauf::lesen(r)?;
            if h.n >= n {
                return Err(r.malformed("was am Haken hängt"));
            }
            haken.push(h);
        }
        let mut heber = Vec::new();
        for _ in 0..r.count(60)? {
            let h = Heber::lesen(r)?;
            let (last, _, unter) = h.bezug();
            if last.is_some_and(|x| x >= n) || unter.is_some_and(|x| x >= n) {
                return Err(r.malformed("was am Rahmen hängt"));
            }
            heber.push(h);
        }
        let mut lasten = Vec::new();
        for _ in 0..r.count(60)? {
            let (i, sorte, auf, lage) = (r.u32()? as usize, r.string()?, r.u32()?, lies_iso(r)?);
            let auf = (auf != u32::MAX).then_some(auf as usize);
            if auf.is_some_and(|a| a >= n) {
                return Err(r.malformed("worauf eine Last steht"));
            }
            if let Some(sorte) = crate::ladung::sorte_nr(&sorte) {
                lasten.push(Last { i, sorte, auf, lage });
            }
        }
        Ok(Gelesen { alle, wagen, haken, heber, lasten })
    }

    /// laid over the running game
    pub(crate) fn uebernehmen(self, g: &mut Gefecht, sim: &mut Simulation) {
        let da = |g: &Gefecht, k: usize| self.wagen.iter().any(|w| w.k == k && g.panzer.get(k).is_some_and(|p| p.bau.art.datei() == w.datei && !p.zerstoert()));
        // ---- what is there now goes, the vehicles are bare
        for n in 0..g.aufsaetze.alle.len() {
            g.lasten_los(sim, n);
        }
        g.aufsaetze.leeren(sim);
        for k in 0..g.panzer.len() {
            g.panzer[k].belegt = false;
            if g.panzer[k].bau.auflage.is_some() {
                g.last_setzen(sim, k);
            }
        }
        for w in &self.wagen {
            if !da(g, w.k) {
                continue;
            }
            let p = &mut g.panzer[w.k];
            sim.set_iso(p.koerper, w.koerper);
            sim.set_velocity(p.koerper, w.v[0], w.v[1]);
            if p.gelenke.len() == w.gelenke.len() {
                p.gelenke.clone_from(&w.gelenke);
            }
        }
        // ---- all of them where they were, then what they stand on, hang on
        let gut: Vec<bool> = self.alle.iter().map(|(a, _)| !matches!(a.halt, Halt::Fahrzeug { k } | Halt::Haken { k } | Halt::Rahmen { k, .. } | Halt::Flugzeug { k, .. } if !da(g, k))).collect();
        let dabei: Vec<bool> = (0..g.panzer.len()).map(|k| da(g, k)).collect();
        for (i, (a, v)) in self.alle.into_iter().enumerate() {
            g.aufsaetze.wieder_da(sim, a, if gut[i] { None } else { Some(Halt::Frei) }, v);
        }
        for s in self.lasten {
            g.last_wieder_da(sim, s.i, s.sorte, s.auf, s.lage);
        }
        g.aufsaetze.haken.extend(self.haken.into_iter().filter(|h| gut[h.n] && g.panzer.get(h.k).is_some_and(|p| p.bau.hakenarm.is_some()) && matches!(g.aufsaetze.alle[h.n].halt, Halt::Steht { .. } | Halt::Haken { .. } | Halt::Fahrzeug { .. })));
        // (a lifter at work on a lorry that is another one now lets go)
        for h in self.heber {
            let gut = g.panzer.get(h.k).is_some_and(|p| p.bau.greifer.is_some()) && dabei[h.k] && h.bezug().1.is_none_or(|w| dabei.get(w) == Some(&true));
            if gut {
                g.heber_wieder_da(sim, h);
            }
        }
        // (one on a hook that does nothing any more falls)
        for n in 0..g.aufsaetze.alle.len() {
            if matches!(g.aufsaetze.alle[n].halt, Halt::Haken { .. }) && !g.aufsaetze.haken.iter().any(|h| h.n == n) && !g.aufsaetze.heber.iter().any(|h| h.bezug().0 == Some(n)) {
                g.lasten_los(sim, n);
                g.aufsaetze.fallen(sim, n, Vec3::ZERO, Vec3::ZERO, 0.0);
            }
        }
        for k in 0..g.panzer.len() {
            if g.aufsaetze.auf_fahrzeug(k).is_some() {
                g.last_setzen(sim, k);
            }
        }
        // (once more, to the last bit: another weight moved the middle they turn about)
        for w in &self.wagen {
            if da(g, w.k) {
                sim.set_iso(g.panzer[w.k].koerper, w.koerper);
                sim.set_velocity(g.panzer[w.k].koerper, w.v[0], w.v[1]);
            }
        }
    }
}

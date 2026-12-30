//! What stands in works, yards, baths, by the quay, on car parks: how large each is, so that the plans leave room for it, the picture draws it so
//! (game2 bild_land/haeuser/technik) and bodies fit (game2_core land_technik.rs).  Which variant one is stands in `Ding::wurf`.

use super::bau::{Bau, Kiste};
use super::geo::*;
use crate::typen::{Ding, Dingart, Grund, P};
use alloc::vec;
use alloc::vec::Vec;

/// a basin's wall (m thick), its crown over the ground
pub const WAND: f32 = 0.35;
pub const KRONE: f32 = 1.10;
/// round basins by their inner radius: final clarifiers of four sizes, a thickener with a roof
pub const RUND: [f32; 5] = [9.0, 12.0, 15.0, 19.0, 5.0];
/// aeration basins: how long, how broad; long basins side by side; the grit channel (broad, long)
pub const BELEBUNG: [f32; 3] = [24.0, 34.0, 46.0];
pub const BELEBUNG_BREIT: f32 = 13.0;
/// (the third: a waterworks' filter, its water clear)
pub const ABSETZ: [f32; 3] = [20.0, 30.0, 20.0];
pub const ABSETZ_BREIT: f32 = 10.0;
pub const SANDFANG: [f32; 2] = [3.4, 16.0];
/// a transformer's pan (broad, long); a bay of a switchyard: its breadth; how far behind a bay's middle its transformer stands
pub const WANNE: [f32; 2] = [8.4, 7.0];
pub const FELD: f32 = 9.0;
pub const UMSPANNER_AB: f32 = 16.5;
/// a bay from its middle to its back, to its front
pub const FELD_LANG: [f32; 2] = [13.4, 14.8];
/// a pool's rim over the ground; pools: swimmers' 50 and 25 m, for those who cannot, for divers (broad, long: lanes along)
pub const BECKENRAND: f32 = 0.36;
pub const BECKEN: [[f32; 2]; 4] = [[21.0, 50.0], [12.5, 25.0], [16.0, 25.0], [14.0, 12.0]];
pub const PLANSCH: f32 = 5.0;
pub const LOESCHTEICH: [f32; 2] = [14.0, 22.0];
/// heaps by their radius, a box for what is poured (broad, deep), a heap of scrap
pub const HAUFEN: [f32; 2] = [4.0, 7.5];
pub const SCHUETTBOX: [f32; 2] = [5.6, 7.0];
pub const SCHROTT: f32 = 4.2;
/// conveyors, a covered one on trestles, a tunnel of film (broad, long)
pub const BAND: [f32; 2] = [12.0, 20.0];
pub const BANDBRUECKE: f32 = 40.0;
pub const TUNNEL: [f32; 2] = [7.5, 15.0];

/// what lies in heaps: Ding::wurf of a Haufen is this, + 7 for the large one; of a Schuettbox this
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gut {
    Sand, Kies, Schotter, Kohle, Erde, Salz, Rinde,
}

/// signs (Ding::wurf of a Tafel)
pub const T_PARKEN: u16 = 0;
pub const T_ROLLSTUHL: u16 = 1;
pub const T_TARIF: u16 = 2;
pub const T_STROM: u16 = 3;
pub const T_VERBOTEN: u16 = 4;
pub const T_ORDNUNG: u16 = 5;
pub const T_LADEN: u16 = 6;
pub const T_SPERRE: u16 = 7;

/// half of what one takes of the ground: across, along its front's way (None: it is no more than a step, or none of these)
pub fn halb(a: Dingart, wurf: u16) -> Option<P> {
    use Dingart as D;
    let v = wurf as usize;
    let rund = |r: f32| (r, r);
    Some(match a {
        D::Rundbecken => { let r = RUND[v.min(4)]; if v >= 4 { rund(r + WAND + 0.8) } else { rund(r + WAND + 1.6) } }
        D::Belebung => (0.5 * BELEBUNG_BREIT + 1.4, 0.5 * BELEBUNG[v.min(2)] + 1.0),
        D::Absetzbecken => (0.5 * ABSETZ_BREIT + 1.0, 0.5 * ABSETZ[v.min(2)] + 1.0),
        D::Sandfang => (0.5 * SANDFANG[0] + 3.2, 0.5 * SANDFANG[1] + 1.2),
        D::Faulturm => if v == 0 { (9.0, 7.0) } else { (17.0, 7.5) },
        D::Gasblase => (11.5, 6.4),
        D::Rohrleitung => (0.7, 4.0),
        D::Umspanner => if v == 0 { (0.5 * WANNE[0] + 0.5, 0.5 * WANNE[1] + 0.4) } else { (0.5 * WANNE[0], 0.5 * WANNE[1]) },
        D::Schaltfeld => (0.5 * FELD, FELD_LANG[1]),
        D::Schwimmbecken => { let b = BECKEN[v.min(3)]; (0.5 * b[0] + 0.6, 0.5 * b[1] + 0.6) }
        D::Planschbecken => rund(PLANSCH + 0.6),
        D::Sprungturm => (4.0, 3.4),
        D::Wasserrutsche => (5.6, 7.6),
        D::Fussbecken => (1.4, 1.3),
        D::Liegen => (1.9, 1.1),
        D::Loeschteich => (0.5 * LOESCHTEICH[0], 0.5 * LOESCHTEICH[1]),
        D::Haufen => { let r = HAUFEN[(v / 7).min(1)]; (1.22 * r, 1.05 * r) }
        D::Schuettbox => (0.5 * SCHUETTBOX[0], 0.5 * SCHUETTBOX[1]),
        D::Schrotthaufen => (1.3 * SCHROTT, 1.1 * SCHROTT),
        D::Wagenbox => (1.4, 2.7),
        D::Gitterboxen => (1.35, 1.0),
        D::Reifenstapel => (1.3, 1.3),
        D::Wrackstapel => (2.0, 2.2),
        D::Stahllager => if v == 0 { (1.3, 3.1) } else { (2.3, 1.9) },
        D::Betonteile => if v == 0 { (2.4, 2.7) } else { (2.0, 1.3) },
        D::Ballen => if v == 0 { (1.4, 2.1) } else { (1.4, 1.4) },
        D::Kleintank => if v == 0 { (1.9, 4.2) } else { (1.4, 1.4) },
        D::Buerocontainer => if v == 1 { (2.3, 3.2) } else { (1.3, 3.1) },
        D::Foerderband => (1.1, 0.5 * BAND[v.min(1)] + 0.6),
        D::Siebanlage => (8.7, 9.2),
        D::Lichtmast => (0.7, 0.7),
        D::Containerstapel => match v { 2 => (2.55, 3.05), 3..=6 => (1.25, 6.1), _ => (1.25, 3.05) },
        D::Zapfinsel => (0.7, if v == 0 { 1.8 } else { 3.2 }),
        D::Preistafel => (1.1, 0.5),
        D::Trainerbank => (2.5, 1.0),
        D::Spielstand => (2.5, 0.4),
        D::Bandbruecke => (2.8, 0.5 * BANDBRUECKE + 1.0),
        D::Pflanztisch => (0.9, 3.1),
        D::Folientunnel => (0.5 * TUNNEL[0], 0.5 * TUNNEL[1]),
        D::Grab => if v == 1 || v == 4 { (0.95, 0.95) } else { (0.5, 0.95) },
        D::Kuehlaggregat => (1.3, 2.7),
        D::Uebungsturm => (3.4, 2.4),
        _ => return None,
    })
}

/// a basin, a pool, whatever is level and long: how much the ground may rise under it (m; it stands on its highest corner, its walls go down to 1.6, a pool's to 2.2)
fn gefaelle(a: Dingart) -> f32 {
    use Dingart as D;
    match a {
        D::Rundbecken | D::Belebung | D::Absetzbecken | D::Sandfang | D::Faulturm | D::Gasblase => 1.25,
        D::Schwimmbecken | D::Planschbecken | D::Loeschteich => 1.5,
        D::Umspanner => 0.8,
        D::Schaltfeld | D::Bandbruecke | D::Siebanlage => 0.9,
        D::Schuettbox | D::Containerstapel | D::Buerocontainer | D::Kleintank | D::Folientunnel | D::Stahllager => 0.6,
        _ => 1.0,
    }
}

/// is it a thing that stands on the highest of the ground it takes (else at its middle's height)
pub fn oben_auf(a: Dingart) -> bool {
    use Dingart as D;
    matches!(a, D::Rundbecken | D::Belebung | D::Absetzbecken | D::Sandfang | D::Faulturm | D::Gasblase | D::Schwimmbecken | D::Planschbecken | D::Loeschteich | D::Umspanner | D::Schaltfeld)
}

/// the places at which the ground under a thing is asked: its corners, its sides' middles, its middle
pub fn proben(m: P, h: P, a: Dingart, wurf: u16) -> impl Iterator<Item = P> {
    let (x, z) = halb(a, wurf).unwrap_or((0.0, 0.0));
    let v = innen(h);
    [(0.0f32, 0.0f32), (-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)].into_iter().map(move |(a, b)| hin(hin(m, v, 0.94 * a * x), h, 0.94 * b * z))
}

impl Bau<'_> {
    /// a thing with its variant, wherever: no more than a step large
    pub fn klein(&mut self, m: P, h: P, a: Dingart, wurf: u16) -> bool {
        if (self.a.wasser)(m.0, m.1) < 0.6 || self.im_haus(m, 0.3) {
            return false;
        }
        self.b.dinge.push(Ding { x: m.0, z: m.1, hin: h, art: a, wurf });
        true
    }

    /// one more in a row: where nothing large stands yet
    pub fn dazu(&mut self, m: P, h: P, a: Dingart, wurf: u16) -> bool {
        let Some((x, z)) = halb(a, wurf) else { return self.klein(m, h, a, wurf) };
        self.platz(&Kiste { m, u: innen(h), a: x - 0.25, b: z - 0.25, reihe: 0 }, 0.1, 0.0) && self.eben_hin(m, h, a, wurf)
    }

    /// is there room for it: inside of the polygon, `weg` from streets, `luft` from what stands there, on ground that is level enough
    pub fn passt(&self, p: &[P], m: P, h: P, a: Dingart, wurf: u16, weg: f32, luft: f32) -> bool {
        let Some((x, z)) = halb(a, wurf) else { return drin(p, m) && !self.im_haus(m, 0.4) };
        let v = innen(h);
        let ecken = eckig(m, v, 2.0 * x, 2.0 * z);
        if !ecken.iter().all(|e| drin(p, *e)) || !self.platz(&Kiste { m, u: v, a: x, b: z, reihe: 0 }, weg, luft) {
            return false;
        }
        let (lo, hi) = proben(m, h, a, wurf).map(|q| (self.a.hoehe)(q.0, q.1)).fold((f32::MAX, f32::MIN), |r, y| (r.0.min(y), r.1.max(y)));
        hi - lo < gefaelle(a)
    }

    /// it stands there, its ground is taken
    pub fn hinstellen(&mut self, m: P, h: P, a: Dingart, wurf: u16) {
        self.b.dinge.push(Ding { x: m.0, z: m.1, hin: h, art: a, wurf });
        if let Some((x, z)) = halb(a, wurf) {
            self.belegen(Kiste { m, u: innen(h), a: x, b: z, reihe: 0 });
        }
    }

    /// the same where the ground under it is level enough
    pub fn eben_hin(&mut self, m: P, h: P, a: Dingart, wurf: u16) -> bool {
        let (lo, hi) = proben(m, h, a, wurf).map(|q| (self.a.hoehe)(q.0, q.1)).fold((f32::MAX, f32::MIN), |r, y| (r.0.min(y), r.1.max(y)));
        let ja = hi - lo < gefaelle(a) && (self.a.wasser)(m.0, m.1) > 1.0;
        if ja {
            self.hinstellen(m, h, a, wurf);
        }
        ja
    }

    /// a large thing where there is room for it
    pub fn geraet(&mut self, p: &[P], m: P, h: P, a: Dingart, wurf: u16, weg: f32, luft: f32) -> bool {
        let ja = self.passt(p, m, h, a, wurf, weg, luft);
        if ja {
            self.hinstellen(m, h, a, wurf);
        }
        ja
    }

    /// the same, as near to `m` as there is room, up to `weit` from it (h: the way it faces; square to it or turned about where it fits no other way)
    #[allow(clippy::too_many_arguments)]
    pub fn geraet_nahe(&mut self, p: &[P], m: P, h: P, a: Dingart, wurf: u16, weg: f32, luft: f32, weit: f32) -> Option<P> {
        let v = innen(h);
        let n = (weit / 3.0) as i32;
        let mut orte: Vec<(i32, i32)> = (-n..=n).flat_map(|i| (-n..=n).map(move |k| (i, k))).filter(|q| q.0 * q.0 + q.1 * q.1 <= n * n).collect();
        orte.sort_by_key(|q| q.0 * q.0 + q.1 * q.1);
        for (i, k) in orte {
            let q = hin(hin(m, v, 3.0 * i as f32), h, 3.0 * k as f32);
            if self.geraet(p, q, h, a, wurf, weg, luft) {
                return Some(q);
            }
        }
        None
    }

    /// a round ground
    pub fn rund(&mut self, m: P, r: f32, art: Grund) {
        self.grund((0..24).map(|i| hin(m, richtung(i as f32 * core::f32::consts::TAU / 24.0), r)).collect(), art);
    }
}

/// lorries and buses that were put down later (abgestellt.rs) where a heap, a basin or a row of bays is: they go
pub fn raeumen(b: &mut crate::typen::Bestand) {
    let gross: Vec<(P, P, P)> = b.dinge.iter().filter_map(|d| { let h = if d.art == Dingart::Auto { (0.95, 2.2) } else { halb(d.art, d.wurf)? }; Some(((d.x, d.z), d.hin, h)) }).collect();
    let maerkte: Vec<&Vec<P>> = b.anlagen.iter().filter(|a| a.art == crate::typen::Anlagenart::Markt).map(|a| &a.ecken).collect();
    // (houses in squares of 40 m: nothing large reaches into one)
    let r = b.trakte.iter().fold(100.0f32, |r, t| r.max(t.x.abs()).max(t.z.abs())) + 50.0;
    let n = (2.0 * r / 40.0) as usize + 1;
    let mut korb: Vec<Vec<u32>> = vec![Vec::new(); n * n];
    let zelle = |v: f32| (((v + r) / 40.0).max(0.0) as usize).min(n - 1);
    for (i, t) in b.trakte.iter().enumerate().filter(|(_, t)| t.ab < 2.0) {
        let g = 0.5 * laenge((t.breit, t.tief)) + 8.0;
        for z in zelle(t.z - g)..=zelle(t.z + g) {
            for x in zelle(t.x - g)..=zelle(t.x + g) {
                korb[z * n + x].push(i as u32);
            }
        }
    }
    let trakte = &b.trakte;
    // (graves, loungers, foot baths are laid out in rows or at a pool's corners: where one lies in something larger, it goes)
    let rang = |a: Dingart| match a { Dingart::Grab | Dingart::Liegen => 0u8, Dingart::Fussbecken => 1, _ => 2 };
    let fremd: Vec<(P, P, P, u8)> = if b.dinge.iter().any(|d| rang(d.art) < 2) { b.dinge.iter().filter(|d| rang(d.art) > 0).filter_map(|d| halb(d.art, d.wurf).map(|h| ((d.x, d.z), d.hin, h, rang(d.art)))).collect() } else { Vec::new() };
    b.dinge.retain(|d| {
        let r = rang(d.art);
        if r < 2 && let Some(g) = halb(d.art, d.wurf) && fremd.iter().any(|(m, h, a, q)| { let w = a.0.max(a.1) + g.0.max(g.1); *q > r && abstand2(*m, (d.x, d.z)) < w * w * 2.0 && kisten((d.x, d.z), innen(d.hin), g.0, g.1, *m, innen(*h), a.0, a.1, 0.1) }) {
            return false;
        }
        if let Some(g) = halb(d.art, d.wurf) && korb[zelle(d.z) * n + zelle(d.x)].iter().any(|i| { let t = &trakte[*i as usize]; kisten((d.x, d.z), innen(d.hin), g.0, g.1, (t.x, t.z), innen(t.hin), 0.5 * t.breit, 0.5 * t.tief, 0.35) }) {
            return false;
        }
        // (nor a coach among the stalls)
        if matches!(d.art, Dingart::Lastwagen | Dingart::Bus) && maerkte.iter().any(|p| drin(p, (d.x, d.z))) {
            return false;
        }
        let a = match d.art { Dingart::Lastwagen => (1.35, 4.4), Dingart::Bus => (1.3, 6.1), _ => return true };
        !gross.iter().any(|(m, h, g)| abstand2(*m, (d.x, d.z)) < 900.0 && kisten((d.x, d.z), innen(d.hin), a.0, a.1, *m, innen(*h), g.0, g.1, 0.15))
    });
}

// land_kaserne -- (the region) the barracks: one at each airfield, a small one in every city and town; who holds them, how one takes one
//
//   Kaserne      where its flag stands, its places for vehicles, whose it is, who takes it just now
//   Kasernen     all of them (Karte::kasernen); `besitz` and `setzen`: what a round keeps when the player goes back to the home screen; `zahl`: how many
//                each side holds, `front`: the line between the two sides, `sieger`: who holds everything the other had
//   tick         whoever is at the mast for EINNEHMEN seconds, on foot or in a vehicle, with no opponent near, takes it: the old flag comes down, his
//                goes up; when he leaves it goes back
//   an_kaserne   a game begins at one: the player at its flag, his vehicle and a car on its places
//
// Where a town's barracks are says the region (landstrich::typen::Kaserne, Bestand::kaserne).  A town that has none yet gets a stand-in: a level dry
// place at its edge, near a road into it.  At the beginning the front runs down the middle of the region: all barracks west of it are blue's, all
// east of it red's; those of the great city on it are nobody's.  Each side has one main barracks (with the airfield), two lesser bases north and south of
// it, a barracks in each of its towns.  The flags are plain blue, red and white: no country's.

use alloc::string::String;
use alloc::vec::Vec;

use landstrich::orte::{Ort, OrtArt};
use landstrich::Landstrich;
use physics::math::{atan2, sincos, sqrt};
use physics::Vec3;

use crate::bauart::Art;
use crate::flugplatz::{Land, OST};
use crate::land_boden::{fest, im_land};
use crate::munster::LAGER_Y;
use crate::spiel::{Modus, Spiel, DT};

/// so long one stands at the mast (s), so near (m); so near no opponent may be
pub const EINNEHMEN: f64 = 30.0;
pub const NAH: f64 = 16.0;
pub const UMKREIS: f64 = 200.0;
/// the mast's height (that of the training area's: kaserne.rs k_mast)
pub const MAST: f64 = 9.6;
/// the mast on the parade ground of the airfields' barracks (x, z)
const HAUPTMAST: [f64; 2] = [8.5, 1031.4];

#[derive(Clone, Debug, PartialEq)]
pub struct Kaserne {
    pub name: String,
    /// its place among Landstrich::orte
    pub ort: usize,
    /// one of the two large ones
    pub haupt: bool,
    /// one of the four lesser bases
    pub lager: bool,
    /// it stands there only until the region has a real one
    pub attrappe: bool,
    /// the mast's foot
    pub fahne: Vec3,
    /// places for vehicles, the yaw there; a level place for a helicopter
    pub plaetze: Vec<(Vec3, f64)>,
    pub landeplatz: Vec3,
    /// whose it is: 0 blue, 1 red, None nobody's; who takes it now, for how long (s)
    pub seite: Option<u8>,
    pub nimmt: Option<u8>,
    pub uhr: f64,
}

impl Kaserne {
    /// the flag on its mast: whose (None: white), how high (0 .. 1)
    pub fn tuch(&self) -> (Option<u8>, f64) {
        let k = self.uhr / EINNEHMEN;
        if self.nimmt.is_none() || k <= 0.0 {
            (self.seite, 1.0)
        } else if k < 0.5 {
            (self.seite, 1.0 - 2.0 * k)
        } else {
            (self.nimmt, 2.0 * k - 1.0)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kasernen {
    pub liste: Vec<Kaserne>,
    /// who has won the round already (said once)
    gesagt: Option<u8>,
    /// the one the player is at, whether an opponent near by keeps him from taking it (the display's)
    pub hier: Option<(usize, bool)>,
}

impl Kasernen {
    pub fn neu(land: Land) -> Kasernen {
        let l = land.0;
        let mut liste = Vec::new();
        for (n, o) in l.orte.iter().enumerate() {
            let k = match o.art {
                OrtArt::Platz => haupt(land, n, o),
                OrtArt::Stuetzpunkt | OrtArt::Grossstadt | OrtArt::Stadt => match &o.bestand.kaserne {
                    Some(k) => echt(land, n, o, k),
                    None => match attrappe(land, n, o) {
                        Some(k) => k,
                        None => continue,
                    },
                },
                _ => continue,
            };
            liste.push(k);
        }
        // ---- the front at the beginning: the middle of the region; the city on it is nobody's
        let mitte = landstrich::MITTE as f64;
        let frei = landstrich::orte::mitte(&l.orte);
        for k in liste.iter_mut().filter(|k| !k.haupt) {
            k.seite = if Some(k.ort) == frei { None } else { Some(u8::from(k.fahne.x > mitte)) };
        }
        Kasernen { liste, gesagt: None, hier: None }
    }

    /// how many blue holds, how many red, how many nobody
    pub fn zahl(&self) -> [usize; 3] {
        let n = |s: Option<u8>| self.liste.iter().filter(|k| k.seite == s).count();
        [n(Some(0)), n(Some(1)), n(None)]
    }

    /// a side that holds all the other one had: no barracks, no base is the other's any more
    pub fn sieger(&self) -> Option<u8> {
        match self.zahl() {
            [a, 0, _] if a > 0 => Some(0),
            [0, b, _] if b > 0 => Some(1),
            _ => None,
        }
    }

    /// the line between the two sides: lines and rings, blue on their left (looking along them); smooth, half way between what the one holds and what the other
    pub fn front(&self) -> Vec<Vec<[f64; 2]>> {
        front(&self.liste.iter().filter_map(|k| k.seite.map(|s| ([k.fahne.x, k.fahne.z], s))).collect::<Vec<_>>())
    }

    /// who holds what, by their order
    pub fn besitz(&self) -> Vec<Option<u8>> {
        self.liste.iter().map(|k| k.seite).collect()
    }

    pub fn setzen(&mut self, besitz: &[Option<u8>]) {
        for (k, b) in self.liste.iter_mut().zip(besitz) {
            (k.seite, k.nimmt, k.uhr) = (*b, None, 0.0);
        }
        self.gesagt = self.sieger();
    }
}

/// the line on which a place is as near to what blue holds as to what red holds.  Near and far run into each other over some km: no corners
pub fn front(halten: &[([f64; 2], u8)]) -> Vec<Vec<[f64; 2]>> {
    const JE: f64 = 1000.0;
    // (the nearest counts most, the next ones a little: the fourth powers' mean)
    const WEICH: f64 = 1.0e8;
    let (x0, z0) = (landstrich::WELT[0] as f64, landstrich::Z0 as f64);
    let (nx, nz) = (((landstrich::WELT[1] - landstrich::WELT[0]) as f64 / JE + 1.5) as usize, ((landstrich::Z1 - landstrich::Z0) as f64 / JE + 1.5) as usize);
    if !halten.iter().any(|h| h.1 == 0) || !halten.iter().any(|h| h.1 != 0) {
        return Vec::new();
    }
    // (over 0: blue's)
    let feld: Vec<f64> = (0..nx * nz)
        .map(|k| {
            let (x, z) = (x0 + (k % nx) as f64 * JE, z0 + (k / nx) as f64 * JE);
            let weit = |seite: u8| {
                let d = halten.iter().filter(|h| (h.1 == 0) == (seite == 0)).map(|h| sqrt((h.0[0] - x) * (h.0[0] - x) + (h.0[1] - z) * (h.0[1] - z)));
                1.0 / sqrt(sqrt(d.map(|d| 1.0 / (d * d * d * d + WEICH)).sum::<f64>()))
            };
            weit(1) - weit(0)
        })
        .collect();
    // ---- where it crosses nought: from edge to edge of the squares, each step with blue on the left
    let an = |i: usize, k: usize| feld[k * nx + i];
    let punkt = |a: (usize, usize), b: (usize, usize)| {
        let (u, v) = (an(a.0, a.1), an(b.0, b.1));
        let t = (u / (u - v)).clamp(0.0, 1.0);
        [x0 + JE * (a.0 as f64 + (b.0 as f64 - a.0 as f64) * t), z0 + JE * (a.1 as f64 + (b.1 as f64 - a.1 as f64) * t)]
    };
    // (an edge's number: 2 k along x, 2 k + 1 along z)
    let mut weiter: alloc::collections::BTreeMap<usize, (usize, [f64; 2])> = Default::default();
    let mut orte: alloc::collections::BTreeMap<usize, [f64; 2]> = Default::default();
    for k in 0..nz - 1 {
        for i in 0..nx - 1 {
            let e = [(i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1)];
            let nr = [2 * (k * nx + i), 2 * (k * nx + i + 1) + 1, 2 * ((k + 1) * nx + i), 2 * (k * nx + i) + 1];
            let blau = e.map(|q| an(q.0, q.1) > 0.0);
            for q in 0..4 {
                // (round the square: out of blue's ground here, back into it at the next such edge)
                if blau[q] && !blau[(q + 1) & 3] {
                    if let Some(r) = (1..4).map(|w| (q + w) & 3).find(|&r| !blau[r] && blau[(r + 1) & 3]) {
                        orte.insert(nr[r], punkt(e[r], e[(r + 1) & 3]));
                        weiter.insert(nr[r], (nr[q], punkt(e[q], e[(q + 1) & 3])));
                    }
                }
            }
        }
    }
    let ziele: alloc::collections::BTreeSet<usize> = weiter.values().map(|w| w.0).collect();
    let mut out = Vec::new();
    // (first the lines that begin at the region's edge, then the rings)
    for ring in [false, true] {
        while let Some(&a) = weiter.keys().find(|k| ring || !ziele.contains(k)) {
            let mut linie = alloc::vec![orte[&a]];
            let mut k = a;
            while let Some((n, p)) = weiter.remove(&k) {
                linie.push(p);
                k = n;
            }
            for _ in 0..4 {
                let alt = linie.clone();
                for i in 1..linie.len().saturating_sub(1) {
                    linie[i] = [0.5 * alt[i][0] + 0.25 * (alt[i - 1][0] + alt[i + 1][0]), 0.5 * alt[i][1] + 0.25 * (alt[i - 1][1] + alt[i + 1][1])];
                }
            }
            out.push(linie);
        }
    }
    out
}

fn haupt(land: Land, n: usize, o: &Ort) -> Kaserne {
    let ost = if o.x > 0.5 * OST as f32 { OST } else { 0.0 };
    let _ = land;
    let p = |x: f64, z: f64| Vec3::new(ost + x, LAGER_Y + 0.02, z);
    Kaserne {
        name: o.name.clone(),
        ort: n,
        haupt: true,
        lager: false,
        attrappe: false,
        fahne: p(HAUPTMAST[0], HAUPTMAST[1]),
        plaetze: (0..6).map(|k| (p(-60.0 + 24.0 * k as f64, 848.0), 0.0)).collect(),
        landeplatz: p(crate::munster::PADS[0][0], crate::munster::PADS[0][1]),
        seite: Some(u8::from(ost > 0.0)),
        nimmt: None,
        uhr: 0.0,
    }
}

fn echt(land: Land, n: usize, o: &Ort, k: &landstrich::typen::Kaserne) -> Kaserne {
    let p = |q: (f32, f32)| {
        let (x, z) = ((o.x + q.0) as f64, (o.z + q.1) as f64);
        Vec3::new(x, fest(land, x, z), z)
    };
    // (front (x, z) -> the yaw: 0 looks to -z)
    let gier = |h: (f32, f32)| atan2(-h.0 as f64, -h.1 as f64);
    let mut plaetze: Vec<(Vec3, f64)> = k.plaetze.iter().map(|q| (p(q.0), gier(q.1))).collect();
    let fahne = p(k.fahne);
    if plaetze.is_empty() {
        plaetze = im_hof(land, fahne, gier(k.hinein));
    }
    // (those near the mast first: there the vehicles of who begins here stand)
    let weit = |o: Vec3| (o.x - fahne.x) * (o.x - fahne.x) + (o.z - fahne.z) * (o.z - fahne.z);
    plaetze.sort_by(|a, b| weit(a.0).total_cmp(&weit(b.0)));
    let landeplatz = if k.landeplatz.1 > 4.0 { p(k.landeplatz.0) } else { p((k.fahne.0 + 30.0, k.fahne.1)) };
    Kaserne { name: o.name.clone(), ort: n, haupt: false, lager: o.art == OrtArt::Stuetzpunkt, attrappe: false, fahne, plaetze, landeplatz, seite: None, nimmt: None, uhr: 0.0 }
}

/// six places in two rows beside a mast
fn im_hof(land: Land, m: Vec3, gier: f64) -> Vec<(Vec3, f64)> {
    let (s, c) = sincos(gier);
    (0..6)
        .map(|k| {
            let (a, b) = (-9.0 + 9.0 * (k % 3) as f64, 14.0 + 13.0 * (k / 3) as f64);
            let (x, z) = (m.x + c * a + s * b, m.z - s * a + c * b);
            (Vec3::new(x, fest(land, x, z), z), gier)
        })
        .collect()
}

/// a place at a town's edge for a barracks that is not there yet: level, dry, open, near a road into it
fn attrappe(land: Land, n: usize, o: &Ort) -> Option<Kaserne> {
    let l: &Landstrich = land.0;
    let mut best: Option<(f64, f64, f64)> = None;
    for ring in 0..9 {
        let r = (0.85 + 0.09 * ring as f64) * o.radius as f64;
        for w in 0..28 {
            let (s, c) = sincos((w as f64 + 0.5 * (ring % 2) as f64) * core::f64::consts::TAU / 28.0);
            let (x, z) = (o.x as f64 + r * c, o.z as f64 + r * s);
            if !im_land(x, z, 400.0) || crate::land_boden::auf_karte(x - 300.0, z) || crate::land_boden::auf_karte(x + 300.0, z) {
                continue;
            }
            // (45 m round it: the ground, what stands there)
            let (mut lo, mut hi, mut frei) = (f64::MAX, f64::MIN, true);
            for i in -3..=3 {
                for k in -3..=3 {
                    let (px, pz) = (x + 15.0 * i as f64, z + 15.0 * k as f64);
                    let (fx, fz) = (px as f32, pz as f32);
                    let h = fest(land, px, pz);
                    (lo, hi) = (lo.min(h), hi.max(h));
                    frei &= l.dach(fx, fz) == 0.0 && l.kronen(fx, fz) == 0.0 && !l.wasser.nass(fx, fz, 6.0) && l.netz.nah(fx, fz, 0.0) > 2.0;
                }
                if !frei {
                    break;
                }
            }
            if !frei {
                continue;
            }
            let strasse = o.einfahrten.iter().map(|e| { let (dx, dz) = ((o.x + e.0) as f64 - x, (o.z + e.1) as f64 - z); sqrt(dx * dx + dz * dz) }).fold(4000.0, f64::min);
            let wert = 30.0 * (hi - lo) + 0.25 * strasse + 0.05 * r;
            if best.is_none_or(|b| wert < b.0) {
                best = Some((wert, x, z));
            }
        }
    }
    let (_, x, z) = best?;
    let fahne = Vec3::new(x, fest(land, x, z), z);
    let gier = atan2(-(o.x as f64 - x), -(o.z as f64 - z));
    let (s, c) = sincos(gier);
    let (lx, lz) = (x + 30.0 * c, z - 30.0 * s);
    Some(Kaserne { name: o.name.clone(), ort: n, haupt: false, lager: false, attrappe: true, fahne, plaetze: im_hof(land, fahne, gier), landeplatz: Vec3::new(lx, fest(land, lx, lz), lz), seite: None, nimmt: None, uhr: 0.0 })
}

impl Spiel {
    /// a tick of the barracks: who stands at a mast
    pub(crate) fn kasernen_tick(&mut self) {
        let Some(mut k) = self.karte.as_mut().and_then(|k| k.kasernen.take()) else { return };
        let seite = self.gefecht.as_ref().map_or(0, |g| g.seite);
        // ---- where he is, if he can take one: on foot, or in a vehicle that stands or rolls on the ground
        let da = match self.modus {
            Modus::ZuFuss if self.schirm.is_none() => Some(self.figur.position),
            Modus::ImPanzer => self.panzer().filter(|p| !p.zerstoert() && !p.flug.as_ref().is_some_and(|f| f.luft)).map(|p| p.lage(&self.sim).pos),
            _ => None,
        };
        let hier = da.and_then(|o| k.liste.iter().position(|q| { let (x, z) = (q.fahne.x - o.x, q.fahne.z - o.z); x * x + z * z < NAH * NAH && (q.fahne.y - o.y).abs() < 6.0 }));
        // ---- an opponent with a crew near it
        let gegner = |f: Vec3| {
            self.gefecht.as_ref().is_some_and(|g| g.an && g.panzer.iter().any(|p| p.seite != seite && !p.zerstoert() && !p.wasser.verloren() && !p.ruht && !p.bau.art.wartet() && { let o = p.lage(&self.sim).pos; (o.x - f.x) * (o.x - f.x) + (o.z - f.z) * (o.z - f.z) < UMKREIS * UMKREIS }))
        };
        let streitig = hier.is_some_and(|n| gegner(k.liste[n].fahne));
        let mut genommen = None;
        for (n, q) in k.liste.iter_mut().enumerate() {
            if hier == Some(n) && q.seite != Some(seite) && !streitig {
                if q.nimmt != Some(seite) {
                    (q.nimmt, q.uhr) = (Some(seite), 0.0);
                }
                q.uhr += DT;
                if q.uhr >= EINNEHMEN {
                    (q.seite, q.nimmt, q.uhr) = (Some(seite), None, 0.0);
                    genommen = Some(q.name.clone());
                }
            } else if q.uhr > 0.0 && !(hier == Some(n) && streitig) {
                q.uhr -= 2.0 * DT;
                if q.uhr <= 0.0 {
                    (q.nimmt, q.uhr) = (None, 0.0);
                }
            }
        }
        k.hier = hier.map(|n| (n, streitig));
        // ---- all that was the other side's is this one's: it is said once
        let sieg = k.sieger().filter(|s| k.gesagt != Some(*s));
        k.gesagt = k.sieger();
        if let Some(q) = self.karte.as_mut() {
            q.kasernen = Some(k);
        }
        if let Some(name) = genommen {
            self.melde("Kaserne {} eingenommen: Ab jetzt können Sie hier beginnen.", alloc::vec![name]);
        }
        if let Some(s) = sieg {
            self.melde(if s == 0 { "Alle Kasernen von Rot sind eingenommen, auch das Hauptquartier: Blau hat den Landstrich." } else { "Alle Kasernen von Blau sind eingenommen, auch das Hauptquartier: Rot hat den Landstrich." }, Vec::new());
        }
    }

    /// a game begins at barracks `nr` of Karte::kasernen: the player at its flag; the first vehicle of the kind `art` there is, and a car, come to its
    /// places -> it is there
    pub fn an_kaserne(&mut self, nr: usize, art: Option<Art>) -> bool {
        let Some(q) = self.karte.as_ref().and_then(|k| k.kasernen.as_ref()).and_then(|k| k.liste.get(nr)).cloned() else { return false };
        let seite = self.gefecht.as_ref().map_or(0, |g| g.seite);
        let mut stehen = 0;
        let mut blick = q.fahne;
        for (k, a) in [art.filter(|a| a.jet().is_none() && !a.gezogen()), Some(Art::Jeep)].into_iter().enumerate() {
            let Some(a) = a.filter(|a| k == 0 || Some(*a) != art) else { continue };
            // (one of his own side; the jeep that stands behind a plane's ramp stays there as long as there is another)
            let Some(i) = self.gefecht.as_ref().and_then(|g| g.panzer.iter().position(|p| p.bau.art == a && p.seite == seite && !p.ruht).or_else(|| g.panzer.iter().position(|p| p.bau.art == a && !p.ruht))) else { continue };
            let (ort, gier) = if a.fliegt() { (q.landeplatz, 0.0) } else { q.plaetze.get(stehen).copied().unwrap_or((q.fahne + Vec3::new(8.0 + 6.0 * stehen as f64, 0.0, 10.0), 0.0)) };
            stehen += usize::from(!a.fliegt());
            self.versetzen(i, ort + Vec3::new(0.0, 0.05, 0.0), gier);
            if k == 0 {
                blick = ort;
            }
        }
        // (at the flag; where the vehicles stand far from it, on the way from it to them, twelve metres before the first)
        let weg = blick - q.fahne;
        let l = sqrt(weg.x * weg.x + weg.z * weg.z);
        let mut von = q.fahne + Vec3::new(2.5, 0.05, 2.5);
        if let Some(land) = self.karte.as_ref().and_then(|k| k.gelaende.land).filter(|_| l > 25.0) {
            let o = q.fahne + weg * ((l - 12.0) / l);
            if land.0.dach(o.x as f32, o.z as f32) == 0.0 {
                von = Vec3::new(o.x, fest(land, o.x, o.z) + 0.05, o.z);
            }
        }
        self.figur = physics::CharacterState::new(von);
        let d = blick - von;
        self.gier = atan2(-d.x, -d.z);
        self.kamera.yaw = self.gier;
        self.kamera_setzen();
        true
    }

    /// vehicle `i` somewhere else, at rest; there it stands again after R too
    pub fn versetzen(&mut self, i: usize, ort: Vec3, gier: f64) {
        let Some(g) = self.gefecht.as_mut() else { return };
        let Some(p) = g.panzer.get(i) else { return };
        let rot = physics::Quat::from_axis_angle(Vec3::Y, gier + core::f64::consts::PI);
        self.sim.set_iso(p.koerper, physics::Iso::new(ort + rot.rotate(p.bau.mitte), rot));
        self.sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        if let Some(a) = g.aufstellung.get_mut(i) {
            (a.1, a.2) = ((ort, gier), (ort, gier));
        }
    }
}

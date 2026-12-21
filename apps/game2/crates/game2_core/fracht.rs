// Munster: the A400M. The ramp and the floor belong to the same collision layer.
// Coordinates in the aircraft's model frame, as in a400m_laderaum.jfs.
use physics::{Iso, Quat, RigidBody, Shape, Simulation, Vec3};
use crate::bauart::{Art, Bauart};
use crate::gefecht::Gefecht;
use crate::panzer::{Panzer, VORN};
use crate::welt::{EBENE_AUTO, EBENE_DECK, EBENE_PANZER, EBENE_RUMPF, EBENE_SPERRE, EBENE_TUER, EBENE_WELT};

const BODEN: f64 = 1.50;
const HECK: f64 = -7.70;
const SCHOTT: f64 = 9.88;
const BREITE: f64 = 2.046; // half width of the ramp
const NUTZLAST: f64 = 37_000.0;

fn passt(b: &Bauart) -> bool {
    let hoch = (b.mitte.y + b.halb.y).max(b.dach + b.turm_mitte.y + b.turm_halb.y);
    b.luft.is_none() && b.gezogen.is_none() && b.w.masse <= NUTZLAST
        && b.halb.x < BREITE && 2.0 * b.halb.z < SCHOTT - HECK && hoch < 3.78
}

pub(crate) fn maske(b: &Bauart) -> u32 {
    let normal = EBENE_WELT | EBENE_TUER | EBENE_AUTO | EBENE_PANZER;
    if b.luft.is_some() { normal } else if passt(b) { normal | EBENE_DECK } else { normal | EBENE_DECK | EBENE_SPERRE }
}

impl Panzer {
    fn rampe(&self) -> f64 {
        self.bau.gelenke.iter().zip(&self.gelenke).find(|(g, _)| g.name == "rampe").map_or(0.0, |(g, w)| *w / g.bis)
    }

    fn steht(&self, sim: &Simulation) -> bool {
        !self.zerstoert() && self.jet().is_some_and(|j| j.boden)
            && sim.velocity(self.koerper).is_some_and(|v| v.0.length() < 0.6)
    }

    pub fn ladebereit(&self, sim: &Simulation) -> bool {
        self.bau.art == Art::A400M && self.offen && self.rampe() >= 0.999 && self.steht(sim)
    }

    /// The main body keeps the aircraft on the terrain. Separate shapes provide a hollow interior.
    pub(crate) fn frachtboden(&mut self, sim: &mut Simulation) {
        let auf = self.rampe();
        if auf <= 0.0 || !self.steht(sim) {
            if !self.deck.is_empty() {
                sim.set_layers(self.koerper, EBENE_PANZER, maske(&self.bau));
            }
            for id in self.deck.drain(..) { sim.remove(id); }
            return;
        }
        let l = self.lage(sim);
        sim.set_layers(self.koerper, EBENE_RUMPF, EBENE_WELT | EBENE_TUER | EBENE_AUTO);
        let mut i = 0;
        let mut teil = |ort: Vec3, halb: Vec3, rot: Quat, ebene: u32| {
            let at = l.mul(&Iso::new(ort, rot));
            if let Some(&id) = self.deck.get(i) {
                sim.set_iso(id, at);
                sim.set_layers(id, ebene, EBENE_PANZER);
            } else {
                let body = RigidBody::kinematic(Shape::cuboid(halb), at).with_layers(ebene, EBENE_PANZER);
                self.deck.push(sim.add(body).expect("A400M deck"));
            }
            i += 1;
        };
        let r = Quat::from_axis_angle(Vec3::X, (22.0 - 36.0 * auf).to_radians());
        let mitte = Vec3::new(0.0, BODEN, HECK) + r.rotate(Vec3::new(0.0, -0.07, -3.0));
        teil(mitte, Vec3::new(BREITE, 0.07, 3.0), r, EBENE_DECK);
        let q = Quat::IDENTITY;
        teil(Vec3::new(0.0, BODEN - 0.33, 1.15), Vec3::new(2.62, 0.33, 8.85), q, EBENE_DECK);
        teil(Vec3::new(0.0, 5.85, 1.15), Vec3::new(2.62, 0.49, 8.85), q, EBENE_DECK);
        teil(Vec3::new(0.0, 3.35, SCHOTT + 3.5), Vec3::new(2.4, 2.38, 3.5), q, EBENE_DECK);
        for x in [-2.38, 2.38] {
            teil(Vec3::new(x, 3.51, 2.12), Vec3::new(0.32, 2.30, 7.83), q, EBENE_DECK);
            teil(Vec3::new(x, 3.51, -7.4), Vec3::new(0.32, 2.30, 0.30), q, EBENE_DECK);
        }
        // Block the opening until the ramp is down. Afterwards only unsuitable vehicles meet this stop.
        teil(Vec3::new(0.0, 2.92, HECK), Vec3::new(BREITE, 2.20, 0.10), q, if auf >= 0.999 { EBENE_SPERRE } else { EBENE_DECK });
        teil(Vec3::new(0.0, 1.75, -13.6), Vec3::new(BREITE, 1.75, 0.14), q, EBENE_SPERRE);
    }
}

impl Gefecht {
    pub(crate) fn zugang(&self, sim: &Simulation, i: usize) -> bool {
        self.panzer[i].fracht.is_none_or(|(k, _)| self.panzer[k].ladebereit(sim))
    }

    /// A vehicle must stand entirely on the flat deck, including its rotated corners and muzzle.
    fn stellplatz(&self, sim: &Simulation, i: usize, k: usize) -> Option<Iso> {
        let (p, t) = (&self.panzer[i], &self.panzer[k]);
        let b = &p.bau;
        if !passt(b) || p.zerstoert() || !t.ladebereit(sim) || t.zuladung + b.w.masse > NUTZLAST
            || self.gespann(i).is_some() || self.seil.is_some_and(|(a, b)| a == i || b == i) { return None; }
        let (v, w) = sim.velocity(p.koerper)?;
        if v.length() > 0.65 || w.length() > 0.18 { return None; }
        let l = t.lage(sim);
        let rel = l.inv_mul(&sim.iso(p.koerper)?);
        if (rel.pos.y - b.mitte.y - BODEN).abs() > 0.2 || rel.rot.rotate(Vec3::Y).y < 0.99 { return None; }
        let innen = |a: Vec3| a.x.abs() < BREITE && a.z > HECK + 0.05 && a.z < SCHOTT - 0.05;
        for x in [-b.halb.x, b.halb.x] {
            for z in [-b.halb.z, b.halb.z] {
                if !innen(rel.transform_point(Vec3::new(x, 0.0, z))) { return None; }
            }
        }
        let m = l.inverse_transform_point(p.bohrung(sim).0);
        if !innen(m) || m.y > 5.32 { return None; }
        Some(rel)
    }

    /// The vehicle overlapping the ramp or still loose on the floor prevents departure.
    pub(crate) fn rampe_belegt(&self, sim: &Simulation, k: usize) -> bool {
        let t = &self.panzer[k];
        if t.bau.art != Art::A400M || t.rampe() == 0.0 || !t.steht(sim) { return false; }
        let lage = t.lage(sim);
        self.panzer.iter().any(|p| {
            if p.nr == k || p.fracht.is_some() { return false; }
            let Some(o) = sim.iso(p.koerper) else { return false };
            let rel = lage.inv_mul(&o);
            let d = rel.rot.rotate(VORN);
            let a = p.bau.halb;
            let z = d.z.abs() * a.z + d.x.abs() * a.x;
            let x = d.x.abs() * a.z + d.z.abs() * a.x;
            rel.pos.x.abs() < BREITE + x && rel.pos.z + z > -13.53 && rel.pos.z - z < SCHOTT && rel.pos.y.abs() < 5.5
        })
    }

    pub(crate) fn fracht_sichern(&mut self, sim: &mut Simulation, drin: bool) {
        for i in 0..self.panzer.len() {
            let Some((k, _)) = self.panzer[i].fracht else { continue };
            if self.panzer[k].zerstoert() || (drin && self.mein == i && self.zugang(sim, i)) {
                self.panzer[k].zuladung -= self.panzer[i].bau.w.masse;
                let p = &mut self.panzer[i];
                p.fracht = None;
                sim.set_layers(p.koerper, EBENE_PANZER, maske(&p.bau));
                sim.set_gravity_scale(p.koerper, 1.0);
            } else {
                let mask = if self.panzer[k].deck.is_empty() { 0 } else { EBENE_PANZER };
                sim.set_layers(self.panzer[i].koerper, EBENE_PANZER, mask);
            }
        }
        for k in 0..self.panzer.len() {
            if !self.panzer[k].ladebereit(sim) { continue; }
            for i in 0..self.panzer.len() {
                if self.panzer[i].fracht.is_some() || drin && self.mein == i { continue; }
                let Some(rel) = self.stellplatz(sim, i, k) else { continue };
                self.panzer[k].zuladung += self.panzer[i].bau.w.masse;
                let p = &mut self.panzer[i];
                p.fracht = Some((k, rel));
                p.fahrt = 0.0;
                p.drehzahl = 0.0;
                sim.set_gravity_scale(p.koerper, 0.0);
                sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
                sim.set_layers(p.koerper, EBENE_PANZER, EBENE_PANZER);
                self.ansage = Some("Fahrzeug in der A400M gesichert.");
            }
        }
    }

    pub(crate) fn fracht_folgen(&self, sim: &mut Simulation) {
        for p in &self.panzer {
            let Some((k, rel)) = p.fracht else { continue };
            let t = &self.panzer[k];
            // No suspension or independent movement while tied down.
            sim.set_iso(p.koerper, t.lage(sim).mul(&rel));
            sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        }
    }

    pub fn am_heck(&self, sim: &Simulation, ort: Vec3) -> Option<usize> {
        self.panzer.iter().position(|t| {
            if t.bau.art != Art::A400M || !t.steht(sim) { return false; }
            let a = t.lage(sim).inverse_transform_point(ort);
            a.x.abs() < 4.0 && (-19.0..-4.9).contains(&a.z) && a.y.abs() < 4.0
        })
    }

    pub fn im_laderaum(&self, sim: &Simulation) -> bool {
        let Some(p) = self.mein().filter(|p| p.flug.is_none()) else { return false };
        self.panzer.iter().any(|t| {
            if t.deck.is_empty() { return false; }
            let a = t.lage(sim).inverse_transform_point(p.lage(sim).pos);
            a.x.abs() < 3.0 && (-23.0..SCHOTT).contains(&a.z)
        })
    }

    pub fn ladewechsel(&self, sim: &Simulation) -> Option<usize> {
        let p = self.mein()?;
        if p.ladebereit(sim) {
            return self.panzer.iter().filter_map(|f| f.fracht.filter(|(k, _)| *k == p.nr).map(|(_, l)| (f.nr, l.pos.z)))
                .min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0);
        }
        (0..self.panzer.len()).find(|&k| self.stellplatz(sim, self.mein, k).is_some())
    }
}

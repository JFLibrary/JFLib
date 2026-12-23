// land_bahn -- (the region) vehicles go by train: from the loading yard of a main barracks to the ramp at any town's station, and back
//
//   Halt         a ramp where they drive on and off, whose barracks is there, where one stands when he has come off
//   Bahn         all of them (Karte::bahn); at which the player's vehicle stands now, where one gets to from there, how far that is along the tracks
//   bahn_fahren  the train goes: the picture dark, the vehicle at the other ramp, the picture back
//
// The train itself is not shown.  It takes what drives by itself and carries nothing: no trailer on the hook, no load on the bed, nothing that flies.
// It goes wherever no opponent holds the town (the two sides' trains do not run into each other's stations).

use alloc::string::String;
use alloc::vec::Vec;

use landstrich::orte::{Ort, OrtArt};
use landstrich::typen::Rampe;
use physics::math::{atan2, sqrt};
use physics::Vec3;

use crate::flugplatz::Land;
use crate::ladung::Halt as Last;
use crate::land_boden::fest;
use crate::land_kaserne::Kasernen;
use crate::spiel::{Modus, Spiel, DT};

/// so long the picture goes dark, stays so, comes back (s)
pub const DUNKEL: f64 = 0.9;
pub const FAHRT: f64 = 3.2;
pub const HELL: f64 = 1.1;
/// slower than this it stands (m/s); how near a ramp's middle line it must (m)
const STEHT: f64 = 0.6;
const NAH: f64 = 7.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Halt {
    pub name: String,
    /// the ramp from the foot of its one slope to that of the other, or to its wall
    pub von: Vec3,
    pub bis: Vec3,
    /// where a vehicle stands that came by train, its yaw
    pub platz: Vec3,
    pub gier: f64,
    /// the barracks it belongs to (Kasernen::liste)
    pub kaserne: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fahrt {
    pub nach: usize,
    pub km: f64,
    pub uhr: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bahn {
    pub halte: Vec<Halt>,
    /// the ramp the player's vehicle stands at
    pub hier: Option<usize>,
    /// where the tracks lead from there (Halt, km), the nearest first
    pub strecken: Vec<(usize, f64)>,
    pub fahrt: Option<Fahrt>,
}

impl Bahn {
    pub fn neu(land: Land, k: &Kasernen) -> Bahn {
        let mut halte = Vec::new();
        for (n, o) in land.0.orte.iter().enumerate() {
            let hof = o.art == OrtArt::Einzel && !o.bestand.rampen.is_empty();
            // (a loading yard is that of the main barracks it lies at)
            let nr = if hof {
                k.liste.iter().enumerate().filter(|q| q.1.haupt).min_by(|a, b| (a.1.fahne.x - o.x as f64).abs().total_cmp(&(b.1.fahne.x - o.x as f64).abs())).map(|q| q.0)
            } else {
                k.liste.iter().position(|q| q.ort == n)
            };
            let Some(nr) = nr else { continue };
            // (the longest: at a yard the platform beside the track)
            let Some(r) = o.bestand.rampen.iter().max_by(|a, b| a.lang.total_cmp(&b.lang)) else { continue };
            halte.push(halt(land, o, r, nr, if hof { k.liste[nr].name.clone() } else { o.name.clone() }));
        }
        Bahn { halte, ..Bahn::default() }
    }

    /// how dark the picture is (0 .. 1)
    pub fn dunkel(&self) -> f64 {
        self.fahrt.map_or(0.0, |f| (f.uhr / DUNKEL).min((DUNKEL + FAHRT + HELL - f.uhr) / HELL).clamp(0.0, 1.0))
    }
}

fn halt(land: Land, o: &Ort, r: &Rampe, kaserne: usize, name: String) -> Halt {
    let l = land.0;
    let (mx, mz) = ((o.x + r.x) as f64, (o.z + r.z) as f64);
    let h = [r.hin.0 as f64, r.hin.1 as f64];
    let an = |s: f64, quer: f64| { let (x, z) = (mx + h[0] * s - h[1] * quer, mz + h[1] * s + h[0] * quer); Vec3::new(x, fest(land, x, z), z) };
    let (a, b) = (0.5 * r.lang as f64 + r.auf[0] as f64, 0.5 * r.lang as f64 + r.auf[1] as f64);
    // ---- level, free ground before the foot of a slope, else beside it
    let frei = |p: Vec3| {
        (-2..=2).all(|i| (-2..=2).all(|k| {
            let q = an(0.0, 0.0) + (p - an(0.0, 0.0)) + Vec3::new(h[0] * 2.0 * i as f64 - h[1] * 1.2 * k as f64, 0.0, h[1] * 2.0 * i as f64 + h[0] * 1.2 * k as f64);
            let (x, z) = (q.x as f32, q.z as f32);
            l.dach(x, z) == 0.0 && !l.wasser.nass(x, z, 1.0) && (fest(land, q.x, q.z) - p.y).abs() < 0.7
        })) && !o.bestand.dinge.iter().any(|d| { let (x, z) = ((o.x + d.x) as f64 - p.x, (o.z + d.z) as f64 - p.z); x * x + z * z < 4.6 * 4.6 })
    };
    let mut wahl = None;
    'suche: for weit in [7.0, 9.0, 12.0, 15.0, 19.0, 24.0] {
        for quer in [0.0, 3.0, -3.0, 6.0, -6.0, 10.0, -10.0] {
            for (s, auf) in [(-1.0, r.auf[0]), (1.0, r.auf[1])] {
                if auf < 0.5 {
                    continue;
                }
                let p = an(s * (if s < 0.0 { a } else { b } + weit), quer);
                if frei(p) {
                    wahl = Some((p, s));
                    break 'suche;
                }
            }
        }
    }
    let (platz, s) = wahl.unwrap_or((an(-a - 8.0, 0.0), -1.0));
    // (its nose away from the ramp)
    Halt { name, von: an(-a, 0.0), bis: an(b, 0.0), platz, gier: atan2(-h[0] * s, -h[1] * s), kaserne }
}

impl Spiel {
    fn bahn_frei(&self, halt: &Halt) -> bool {
        let seite = self.gefecht.as_ref().map_or(0, |g| g.seite);
        self.karte.as_ref().and_then(|k| k.kasernen.as_ref()).and_then(|k| k.liste.get(halt.kaserne)).is_some_and(|k| k.seite.is_none_or(|s| s == seite))
    }

    /// why the player's vehicle cannot go by train (None: it can)
    pub fn bahn_grund(&self) -> Option<&'static str> {
        let g = self.gefecht.as_ref()?;
        let i = g.mein;
        if g.gespann(i).is_some() {
            return Some("Erst den Anhänger abhängen.");
        }
        let traegt = |h: &Last| matches!(h, Last::Gabel { wer, .. } | Last::Kran { wer } if *wer == i) || matches!(h, Last::Flugzeug { k, .. } | Last::Anhaenger { k, .. } if *k == i);
        if g.ladung.stuecke.iter().any(|s| traegt(&s.halt)) || g.panzer.iter().any(|p| p.fracht.is_some_and(|f| f.0 == i)) {
            return Some("Erst die Ladung absetzen.");
        }
        None
    }

    /// a tick of the railway: at which ramp the player's vehicle stands, the journey
    pub(crate) fn bahn_tick(&mut self) {
        let Some(mut b) = self.karte.as_mut().and_then(|k| k.bahn.take()) else { return };
        let mut wohin = None;
        if let Some(f) = b.fahrt.as_mut() {
            let vor = f.uhr;
            f.uhr += DT;
            if vor < DUNKEL && f.uhr >= DUNKEL {
                wohin = Some(f.nach);
            }
            if f.uhr >= DUNKEL + FAHRT + HELL {
                b.fahrt = None;
            }
        }
        // ---- where he stands
        let ort = (self.modus == Modus::ImPanzer && b.fahrt.is_none())
            .then(|| self.panzer())
            .flatten()
            .filter(|p| !p.zerstoert() && p.flug.is_none() && !p.bau.art.gezogen() && self.sim.velocity(p.koerper).is_some_and(|v| v.0.length() < STEHT))
            .map(|p| p.lage(&self.sim).pos);
        let hier = ort.and_then(|o| {
            b.halte.iter().position(|h| {
                let (d, p) = (h.bis - h.von, o - h.von);
                let t = ((p.x * d.x + p.z * d.z) / (d.x * d.x + d.z * d.z).max(1e-6)).clamp(-0.12, 1.12);
                let (x, z) = (p.x - d.x * t, p.z - d.z * t);
                sqrt(x * x + z * z) < NAH && (o.y - h.von.y).abs() < 6.0
            })
        });
        let hier = hier.filter(|&n| self.bahn_frei(&b.halte[n]));
        if hier != b.hier && hier.is_some() {
            // (how far it is to the others: asked once, on arrival)
            if let (Some(n), Some(land)) = (hier, self.karte.as_ref().and_then(|k| k.gelaende.land)) {
                let p = |h: &Halt| (h.platz.x as f32, h.platz.z as f32);
                let alle: Vec<(f32, f32)> = b.halte.iter().map(p).collect();
                let wege = land.0.bahnwege(alle[n], &alle);
                b.strecken = wege.iter().enumerate().filter(|(i, _)| *i != n).filter_map(|(i, w)| w.map(|w| (i, w as f64 / 1000.0))).collect();
                b.strecken.sort_by(|a, b| a.1.total_cmp(&b.1));
            }
        }
        b.hier = hier;
        let halt = wohin.and_then(|n| b.halte.get(n).cloned());
        if let Some(k) = self.karte.as_mut() {
            k.bahn = Some(b);
        }
        // ---- off at the other end
        if let (Some(h), Some(i)) = (halt, self.gefecht.as_ref().map(|g| g.mein)) {
            self.versetzen(i, h.platz + Vec3::new(0.0, 0.05, 0.0), h.gier);
            self.kamera.yaw = h.gier;
            self.kamera_setzen();
            self.melde("Abgeladen in {}.", alloc::vec![h.name]);
        }
    }

    /// where the train takes the player's vehicle from the ramp it stands at: (Halt, km), the nearest first
    pub fn bahn_ziele(&self) -> Vec<(usize, f64)> {
        let Some(b) = self.karte.as_ref().and_then(|k| k.bahn.as_ref()).filter(|b| b.hier.is_some()) else { return Vec::new() };
        b.strecken.iter().copied().filter(|z| self.bahn_frei(&b.halte[z.0])).collect()
    }

    /// off to another ramp -> the train goes
    pub fn bahn_fahren(&mut self, nach: usize) -> bool {
        let Some(z) = self.bahn_ziele().into_iter().find(|z| z.0 == nach) else { return false };
        if let Some(g) = self.bahn_grund() {
            self.melde(g, Vec::new());
            return false;
        }
        if let Some(b) = self.karte.as_mut().and_then(|k| k.bahn.as_mut()) {
            b.fahrt = Some(Fahrt { nach, km: z.1, uhr: 0.0 });
            b.hier = None;
        }
        true
    }
}

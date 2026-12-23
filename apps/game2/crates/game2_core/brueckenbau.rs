// brueckenbau -- (Munster, water) the computer's crews build a floating bridge and take it down again (schwimmbruecke.rs has the links)
//
//   Bauplan     where the bridge lies, who takes which place in it, whether it goes up or down
//   Schritt     how far a link's crew is: over land to the ramp, into the water, to its place, coupled; and back
//   bauen       the order: the line over the river, how many links it takes, who goes
//   abbauen     the other one
//   bauleiten   a tick: every crew does its next step
//   auftrag     what a crew does with wheels and jets in this tick (gefecht.rs passes it on)
//
// They come one after the other: from their places along the lane to the ramp, down it, in the water their floats fold out.  The first goes to
// the near bank and lays its ramps, each of the others comes from downstream, its bow against the current, and couples to the one before it, the last
// lays its ramps on the far bank.  Back it goes the other way round, and every link stands where it stood before.
//
// The player can sit in any of them and watch; as soon as he drives himself his link is his.

use alloc::vec::Vec;

use physics::math::{clamp, max, min, sqrt};
use physics::{Filter, Simulation, Vec3};

use crate::fluss;
use crate::gefecht::Gefecht;
use crate::panzer::{im_rumpf, Auftrag};
use crate::schwimmbruecke::{Rampe, voraus, wickel};
use crate::spiel::DT;
use crate::welt::EBENE_WELT;

/// how far a link's crew is
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Schritt {
    /// it has no orders
    #[default]
    Nichts,
    /// over land, to this point of its way
    Land(u8),
    /// down the ramp until it floats
    Hinein,
    /// to the lane downstream of its place, its floats fold out; it waits there for the one before it
    Hin,
    Warten,
    /// to its place, coupled there
    Platz,
    Liegt,
    /// back: let go, down the lane to the ramp, its floats fold in; up it; over land home
    Weg,
    Hinaus,
    Heim(u8),
}

impl Schritt {
    /// its crew drives it
    pub fn an(self) -> bool {
        !matches!(self, Schritt::Nichts | Schritt::Liegt)
    }
}

/// a bridge the crews build
#[derive(Clone, Debug)]
pub struct Bauplan {
    /// from the near bank to the far one: the way (a unit vector), the yaw the links have
    pub hin: Vec3,
    pub gier: f64,
    /// each link's place (x, z of the vehicle's middle), who takes it, where that one stood
    pub plaetze: Vec<[f64; 2]>,
    pub wer: Vec<usize>,
    pub heim: Vec<([f64; 2], f64)>,
    /// the bank it begins at: the ramp they use (fluss::RAMPEN), the lane's shift downstream
    pub rampe: usize,
    pub abbau: bool,
    pub fertig: bool,
}

/// the roads they take: which ramp, where the bridge lies (z of the line's beginning), the lane before the row, the way round behind it (x)
struct Baustelle {
    rampe: usize,
    z: f64,
    gasse: f64,
    hinten: f64,
    /// the lane before the row at the water
    vorn: f64,
    /// the row's end they turn round at (z)
    ecke: f64,
}

/// on the west bank: the paved place's third ramp, the river's wide place upstream of it (behind the row: clear of the sign at x = 803)
const WEST: Baustelle = Baustelle { rampe: 2, z: 655.0, gasse: 846.0, hinten: 810.5, vorn: 882.0, ecke: 715.0 };

/// the first place in the row at the water, between those that swim (and clear of the ramps' heads)
const VORN: usize = fluss::UFER_REIHE;
/// what stands on the bank: the kind, its places (platz); as many as reach over the river
pub const STEHEN: [(crate::arten::Art, &[usize]); 3] = [
    (crate::arten::Art::AmphibieM3, &[13, 12, 11, 10, 9, 8, 7, 6, 5, 4]),
    (crate::arten::Art::Efa, &[3, 2, 1, 0]),
    (crate::arten::Art::Pmm2m, &[VORN + 15, VORN + 12, VORN + 11, VORN + 10, VORN + 6, VORN + 5, VORN + 4]),
];

/// a place for them and the yaw there: the second row of the paved bank, then the first one
pub fn platz(k: usize) -> (Vec3, f64) {
    fluss::uferplatz((fluss::UFER_REIHE + k) % (2 * fluss::UFER_REIHE))
}

/// how fast they drive over land, down a ramp, swim, come alongside (m/s)
const LAND: f64 = 6.0;
const RAMPE: f64 = 2.6;
const SCHWIMMT: f64 = 2.6;
const LANGSAM: f64 = 0.55;
/// the lane lies so far downstream of the bridge's line
const GASSE: f64 = 34.0;
/// so many of them wait in the water at most
const WARTEN: usize = 3;
/// they stay so far apart
const ABSTAND: f64 = 17.0;
/// those that lie across the stream are twice as long: so many of them wait, so far from the ramp's foot along the bridge the first one's middle
/// is, the next one's so much further, so far off the ramp's line both are; where they turn round before they go up it
const LANG_WARTEN: usize = 2;
const LANG_PLATZ: [f64; 2] = [18.0, 25.0];
const LANG_DANEBEN: [f64; 2] = [2.0, 13.0];
const LANG_WENDET: f64 = 34.0;

impl Gefecht {
    fn boden(sim: &Simulation, x: f64, z: f64) -> f64 {
        sim.world().ray_cast(Vec3::new(x, 60.0, z), -Vec3::Y, 90.0, &Filter::mask(EBENE_WELT)).map_or(0.0, |(_, h)| h.point.y)
    }

    /// the order: those of the player's kind that stand on their places build a bridge over the river
    pub(crate) fn bauen(&mut self, sim: &Simulation, i: usize) -> &'static str {
        if let Some(b) = &self.schwimm.plan {
            if !b.abbau && !b.fertig {
                // (who took his link into his own hands gives it back)
                let b = b.clone();
                if b.wer.contains(&i) {
                    if let Some(q) = self.panzer[i].ponton.as_mut().filter(|q| q.schritt == Schritt::Nichts) {
                        q.schritt = if q.schwimmt { Schritt::Hin } else { Schritt::Land(0) };
                        return "Die Besatzung macht weiter.";
                    }
                }
                return "Die Brücke wird schon gebaut.";
            }
            if b.fertig && !b.abbau {
                return "Die Brücke liegt schon.";
            }
            if b.abbau {
                return "Erst wird die alte Brücke abgebaut.";
            }
        }
        let Some(a) = self.panzer[i].bau.ponton.clone() else { return "" };
        let s = &WEST;
        // ---- the line over the river: from one bank square over it to the other
        let mitte = fluss::ufer(fluss::RAMPEN[s.rampe].0[0] + 60.0, s.z, 80.0);
        let Some(u) = mitte else { return "Hier fließt kein Fluss." };
        let hin = Vec3::new(u.hin[1], 0.0, -u.hin[0]);
        let von = Vec3::new(fluss::RAMPEN[s.rampe].0[0] - 6.0, 0.0, s.z);
        // (where the ground goes under the level, and comes up again; where a float has water under it)
        let (mut ufer, mut tief) = ([None, None], [None, None]);
        let mut d = 0.0;
        while d < 140.0 {
            let q = von + hin * d;
            let y = fluss::SPIEGEL - Self::boden(sim, q.x, q.z);
            if y > 0.0 {
                ufer[0] = ufer[0].or(Some(d));
                ufer[1] = Some(d);
            }
            if y > 1.05 {
                tief[0] = tief[0].or(Some(d));
                tief[1] = Some(d);
            }
            d += 0.5;
        }
        let ([Some(u0), Some(u1)], [Some(t0), Some(t1)]) = (ufer, tief) else { return "Hier fließt kein Fluss." };
        // ---- as few links as reach with their ramps from bank to bank
        let ragt = a.scharnier + a.lang - 0.5 * a.teilung;
        let n = ((max(u1 - u0 + 1.6 - 2.0 * ragt, a.teilung) / a.teilung) + 0.999) as usize;
        let lang = n as f64 * a.teilung;
        let anfang = clamp(0.5 * (u0 + u1) - 0.5 * lang, min(t0, 0.5 * (t0 + t1 - lang)), max(t1 - lang, 0.5 * (t0 + t1 - lang)));
        // ---- who goes: those afloat, then those nearest to the ramp; the player's own only where there is none too many (he rides along)
        let rampe = fluss::RAMPEN[s.rampe].0;
        let schwimmt = |k: usize| self.panzer[k].ponton.as_ref().is_some_and(|q| q.schwimmt);
        let mut frei: Vec<(f64, usize)> = (0..self.panzer.len())
            .filter(|&k| self.panzer[k].bau.art == self.panzer[i].bau.art && self.panzer[k].faehrt() && self.panzer[k].fracht.is_none())
            // (on land; or one the player has afloat already, free and empty)
            .filter(|&k| self.panzer[k].ponton.as_ref().is_some_and(|q| q.schritt == Schritt::Nichts && if q.schwimmt { q.last < 300.0 && q.rampen.iter().all(Rampe::weg) } else { !q.offen }))
            .filter(|&k| !schwimmt(k) || self.reihe(k).len() == 1)
            .map(|k| {
                let o = self.panzer[k].lage(sim).pos;
                ((o.z - rampe[1]).abs() + 0.2 * (o.x - s.gasse).abs(), k)
            })
            .filter(|x| x.0 < 260.0)
            .collect();
        frei.sort_by(|a, b| schwimmt(b.1).cmp(&schwimmt(a.1)).then(a.0.total_cmp(&b.0)));
        if frei.len() > n {
            frei.retain(|x| x.1 != i || schwimmt(i));
        }
        if frei.len() < n {
            return "Dafür stehen zu wenige Brückenfahrzeuge am Ufer.";
        }
        let wer: Vec<usize> = frei[..n].iter().map(|x| x.1).collect();
        // (bow against the current; one whose road runs along it lies across it)
        let strom = Vec3::new(u.hin[0], 0.0, u.hin[1]);
        let vorn = if a.quer { -strom } else { hin };
        let gier = physics::math::atan2(-vorn.x, -vorn.z);
        let plaetze = (0..n).map(|k| von + hin * (anfang + (k as f64 + 0.5) * a.teilung) - vorn * if a.quer { a.mitte } else { 0.0 }).map(|q| [q.x, q.z]).collect();
        // (one that is afloat goes to its place on the bank afterwards)
        let heim = wer.iter().map(|&k| {
            let (l, platz) = (self.panzer[k].lage(sim).pos, self.aufstellung[k].1);
            if schwimmt(k) { ([platz.0.x, platz.0.z], platz.1) } else { ([l.x, l.z], self.panzer[k].richtung(sim)) }
        }).collect();
        for &k in &wer {
            if let Some(q) = self.panzer[k].ponton.as_mut() {
                q.schritt = if q.schwimmt { Schritt::Hin } else { Schritt::Land(0) };
            }
        }
        self.schwimm.plan = Some(Bauplan { hin, gier, plaetze, wer, heim, rampe: s.rampe, abbau: false, fertig: false });
        "Die Brückenfahrzeuge fahren los."
    }

    /// the other order: from the far bank home
    pub(crate) fn abbauen(&mut self) -> &'static str {
        let Some(b) = self.schwimm.plan.as_mut() else { return "Hier liegt keine Brücke der Pioniere." };
        if b.abbau {
            return "Die Brücke wird schon abgebaut.";
        }
        (b.abbau, b.fertig) = (true, false);
        "Die Brücke wird abgebaut."
    }

    /// the player drives it himself from now on
    pub(crate) fn uebernehmen(&mut self, i: usize) {
        if let Some(q) = self.panzer[i].ponton.as_mut().filter(|q| q.schritt.an()) {
            (q.schritt, q.fahrt) = (Schritt::Nichts, [0.0; 3]);
            self.ansage = Some("Du steuerst selbst. 1: Die Besatzung macht weiter.");
        }
    }

    /// what the crew of a link does with its wheels in this tick (None: it has no orders)
    pub(crate) fn bau_auftrag(&self, sim: &Simulation, i: usize) -> Option<Auftrag> {
        let p = &self.panzer[i];
        let schritt = p.ponton.as_ref()?.schritt;
        let b = self.schwimm.plan.as_ref()?;
        let k = b.wer.iter().position(|&w| w == i)?;
        let l = p.lage(sim);
        let steht = Auftrag { bremse: true, ..Auftrag::default() };
        let (r, sinn) = fluss::RAMPEN[b.rampe];
        let weg: Vec<([f64; 2], f64)> = match schritt {
            Schritt::Land(_) => self.bau_punkte(b, k, false),
            Schritt::Heim(_) => self.bau_punkte(b, k, true),
            Schritt::Hinein => alloc::vec![([r[0] + 60.0 * sinn, r[1]], RAMPE)],
            Schritt::Hinaus => alloc::vec![([r[0] - 6.0 * sinn, r[1]], RAMPE)],
            _ => return Some(steht),
        };
        let n = match schritt {
            Schritt::Land(n) | Schritt::Heim(n) => (n as usize).min(weg.len() - 1),
            _ => 0,
        };
        if self.im_weg(sim, i, k, schritt) {
            return Some(steht);
        }
        let ([x, z], tempo) = weg[n];
        let d = Vec3::new(x - l.pos.x, 0.0, z - l.pos.z);
        let w = im_rumpf(&l, d)[0];
        let v = p.tempo(sim);
        // (slower into a bend, slower towards the last point)
        let mut soll = tempo * clamp(1.25 - 1.1 * w.abs(), 0.30, 1.0);
        if n + 1 == weg.len() && !matches!(schritt, Schritt::Hinein | Schritt::Hinaus) {
            soll = min(soll, 0.5 + 0.45 * d.length());
        }
        // (its jets go by the speed they make at most)
        let vor = if p.ponton.as_ref().is_some_and(|q| q.schwimmt) { soll / p.bau.wasser.tempo[0] } else { soll / p.bau.w.vor + 0.10 * (soll - v) };
        Some(Auftrag { vor: clamp(vor, 0.0, 1.0), seite: clamp(-2.4 * w, -1.0, 1.0), bremse: v > soll + 1.2, ..Auftrag::default() })
    }

    /// somebody stands or drives before it, or the one it follows is not far enough yet
    fn im_weg(&self, sim: &Simulation, i: usize, k: usize, schritt: Schritt) -> bool {
        let Some(b) = self.schwimm.plan.as_ref() else { return false };
        let l = self.panzer[i].lage(sim);
        let r = fluss::RAMPEN[b.rampe].0;
        // ---- in their order: into the lane, down the ramp
        if let (Schritt::Land(n), true) = (schritt, k > 0) {
            let q = &self.panzer[b.wer[k - 1]];
            let o = q.lage(sim).pos;
            match q.ponton.as_ref().map(|q| q.schritt) {
                Some(Schritt::Land(m)) => {
                    let weit = sqrt((o.x - l.pos.x) * (o.x - l.pos.x) + (o.z - l.pos.z) * (o.z - l.pos.z));
                    if m == 0 && n == 0 || weit < ABSTAND + 2.0 {
                        return true;
                    }
                }
                Some(Schritt::Hinein) if (l.pos.x - r[0]).abs() < 12.0 || (o.x - l.pos.x).abs() < ABSTAND => return true,
                // (it still lies before the ramp's foot)
                Some(Schritt::Hin | Schritt::Warten) if (l.pos.x - r[0]).abs() < 12.0 && (o.x - r[0]).abs() < fluss::RAMPE_L + 21.0 && (o.z - r[1]).abs() < 13.0 => return true,
                _ => {}
            }
        }
        // ---- whoever is there
        (0..self.panzer.len()).any(|j| {
            if j == i || self.panzer[j].fracht.is_some() {
                return false;
            }
            let q = &self.panzer[j];
            let [w, _] = im_rumpf(&l, q.lage(sim).pos - l.pos);
            let d = (q.lage(sim).pos - l.pos).length();
            d < self.panzer[i].bau.halb.z + q.bau.halb.z + 2.0 && w.abs() < 0.30 && (d < 9.0 || q.fahrt.abs() < 0.3 || q.lage(sim).rot.rotate(Vec3::new(0.0, 0.0, 1.0)).dot(l.rot.rotate(Vec3::new(0.0, 0.0, 1.0))) > 0.3)
        })
    }

    /// every crew's next step
    pub(crate) fn bauleiten(&mut self, sim: &mut Simulation) {
        let Some(b) = self.schwimm.plan.clone() else { return };
        if b.wer.iter().any(|&k| self.panzer[k].zerstoert() || self.panzer[k].wasser.verloren()) {
            // (what is left stays as it is, in the player's hands)
            for &k in &b.wer {
                if let Some(q) = self.panzer[k].ponton.as_mut() {
                    q.schritt = Schritt::Nichts;
                }
            }
            self.schwimm.plan = None;
            self.ansage = Some("Ein Glied ist verloren: Die Besatzungen brechen ab.");
            return;
        }
        let r = fluss::RAMPEN[b.rampe].0;
        let n = b.wer.len();
        let strom = -voraus(b.gier);
        // (one whose road runs along it lies across the stream)
        let laengs = (strom.x * b.hin.x + strom.z * b.hin.z).abs() > 0.7;
        let strom = if laengs { Vec3::new(-b.hin.z, 0.0, b.hin.x) } else { strom };
        // (downstream of the line, on the ramp's side)
        let gasse = |k: usize| {
            let q = b.plaetze[k];
            // (clear of the ramp's foot: they fold in there)
            let weit = (q[0] - r[0]) * b.hin.x + (q[1] - r[1]) * b.hin.z;
            let zu_nah = if laengs { fluss::RAMPE_L + LANG_WENDET - weit } else { max(fluss::RAMPE_L + 13.0 - weit, 0.0) };
            [q[0] + strom.x * GASSE + b.hin.x * zu_nah, q[1] + strom.z * GASSE + b.hin.z * zu_nah]
        };
        // (where they fold out and wait: three places off the ramp's foot, downstream of the way in)
        let platz = |k: usize| {
            let (d, s) = if laengs { (LANG_PLATZ[0] + LANG_PLATZ[1] * ((k + 1) % 2) as f64, LANG_DANEBEN[k % 2]) } else { (15.0 + 13.0 * (k % WARTEN) as f64, 15.0) };
            let d = fluss::RAMPE_L + d;
            [r[0] + b.hin.x * d + strom.x * s, r[1] + b.hin.z * d + strom.z * s]
        };
        let schritte: Vec<Schritt> = b.wer.iter().map(|&k| self.panzer[k].ponton.as_ref().map_or(Schritt::Nichts, |q| q.schritt)).collect();
        for (k, &i) in b.wer.iter().enumerate() {
            let l = self.panzer[i].lage(sim);
            let fahrt = sim.velocity(self.panzer[i].koerper).map_or(0.0, |v| v.0.length());
            let Some(q) = self.panzer[i].ponton.as_ref() else { continue };
            let (schwimmt, offen, liegt, schritt) = (q.schwimmt, q.offen, q.liegt(), q.schritt);
            // (it goes to its place once the one before it is about to lie)
            let davor = k == 0 || schritte[k - 1] == Schritt::Liegt || schritte[k - 1] == Schritt::Platz && {
                let v = b.wer[k - 1];
                self.nachbar(v, self.seite(v, &b, false)).is_some() || self.panzer[v].ponton.as_ref().is_some_and(|q| q.rampen.iter().any(|r| r.soll))
            };
            let ziel = b.plaetze[k];
            let weit = |z: [f64; 2]| sqrt((z[0] - l.pos.x) * (z[0] - l.pos.x) + (z[1] - l.pos.z) * (z[1] - l.pos.z));
            let neu = match schritt {
                Schritt::Nichts => continue,
                Schritt::Land(n) => {
                    let punkte = self.bau_punkte(&b, k, false);
                    let da = weit(punkte[(n as usize).min(punkte.len() - 1)].0) < if n as usize + 1 == punkte.len() { 3.0 } else { 6.5 };
                    // (as many in the water as there are places to wait at)
                    // (long ones: once the one before it has left its own)
                    let rein = if laengs { k < LANG_WARTEN || matches!(schritte[k - 1], Schritt::Platz | Schritt::Liegt) } else { k < WARTEN || matches!(schritte[k - WARTEN], Schritt::Platz | Schritt::Liegt) };
                    if da && n as usize + 1 == punkte.len() { if rein { Schritt::Hinein } else { schritt } } else if da { Schritt::Land(n + 1) } else { schritt }
                }
                // (on until it is off the ramp: its wheels would hold it there)
                Schritt::Hinein => if schwimmt && (l.pos.x - r[0]).abs() > fluss::RAMPE_L + 3.0 { Schritt::Hin } else { schritt },
                Schritt::Hin | Schritt::Warten => {
                    // (its floats fold out as soon as it is off the ramp)
                    let frei = (l.pos.x - r[0]).abs() > fluss::RAMPE_L + 2.0;
                    self.klappen(i, frei);
                    let z = platz(k);
                    let gier = if frei { b.gier } else { self.panzer[i].richtung(sim) };
                    // (along the lane, never through one that waits)
                    if !self.belegt(sim, &b, i, z) {
                        self.fuehren(i, [z[0], z[1], gier], SCHWIMMT);
                    } else {
                        self.fuehren_halt(i);
                    }
                    if weit(z) < 2.5 && offen && davor { Schritt::Platz } else if weit(z) < 2.5 { Schritt::Warten } else { Schritt::Hin }
                }
                Schritt::Platz => {
                    self.klappen(i, true);
                    if k == 0 {
                        self.fuehren(i, [ziel[0], ziel[1], b.gier], if weit(ziel) > 5.0 { SCHWIMMT } else { LANGSAM });
                        if weit(ziel) < 0.6 && fahrt < 0.25 {
                            self.rampe_legen(i, &b, false);
                            if n == 1 {
                                self.rampe_legen(i, &b, true);
                            }
                        }
                        if liegt { Schritt::Liegt } else { schritt }
                    } else {
                        let vorher = b.wer[k - 1];
                        let seite = self.seite(vorher, &b, true);
                        let meine = self.seite(i, &b, false);
                        if self.nachbar(i, meine) == Some(vorher) {
                            let fest = self.schwimm.kupplungen.iter().any(|q| q.gelenk.is_some() && [(q.a.0, q.b.0), (q.b.0, q.a.0)].contains(&(i, vorher)));
                            if fest && k + 1 == n {
                                self.rampe_legen(i, &b, true);
                            }
                            if fest && (k + 1 < n || liegt) { Schritt::Liegt } else { schritt }
                        } else {
                            // (alongside first, with a gap, then across)
                            if let Some(z) = self.platz_neben(sim, (vorher, seite), (i, meine)) {
                                let entlang = strom.x * (l.pos.x - z[0]) + strom.z * (l.pos.z - z[1]);
                                let daneben = b.hin.x * (l.pos.x - z[0]) + b.hin.z * (l.pos.z - z[1]);
                                let luecke = if entlang.abs() > 0.8 { 1.3 } else { 0.0 };
                                // (up past those that wait, along below the bridge, then up into its place)
                                let (quer, hoch) = if entlang > 31.0 { (daneben, 29.0) } else { (luecke, if entlang > 9.0 { clamp(3.0 * ((daneben - luecke).abs() - 0.5), 0.0, 16.0) } else { 0.0 }) };
                                let vor = if entlang.abs() > 7.0 { SCHWIMMT } else { LANGSAM * if entlang.abs() > 1.5 { 1.8 } else { 1.0 } };
                                self.fuehren(i, [z[0] + b.hin.x * quer + strom.x * hoch, z[1] + b.hin.z * quer + strom.z * hoch, z[2]], vor);
                                if weit([z[0], z[1]]) < 0.9 && wickel(z[2] - self.panzer[i].richtung(sim)).abs() < 0.12 && fahrt < 0.45 {
                                    self.koppeln((i, meine), (vorher, seite));
                                }
                            }
                            schritt
                        }
                    }
                }
                Schritt::Liegt => {
                    // ---- down again: the last first
                    let letzter = k + 1 == n || matches!(schritte[k + 1], Schritt::Weg | Schritt::Hinaus | Schritt::Heim(_) | Schritt::Nichts) && self.weit_weg(sim, b.wer[k + 1], i);
                    // (not more of them in the water than there is room for before the ramp)
                    let unterwegs = schritte.iter().filter(|s| matches!(s, Schritt::Weg | Schritt::Hinaus)).count();
                    // (a long one needs the river before the ramp for itself: it turns round there)
                    if !b.abbau || !letzter || unterwegs >= if laengs { 1 } else { WARTEN } {
                        continue;
                    }
                    let q = self.panzer[i].ponton.as_mut();
                    let (voll, rampe) = q.map_or((false, false), |q| {
                        let voll = q.last > 300.0;
                        if !voll {
                            q.einholen();
                        }
                        (voll, q.rampen.iter().any(|r| r.legt > 0.0))
                    });
                    let besetzt = self.panzer.iter().enumerate().any(|(j, p)| !b.wer.contains(&j) && !p.drueckt.is_empty() && self.auf_gliedern(j, &b.wer));
                    if voll || rampe || besetzt {
                        continue;
                    }
                    for e in 0..2 {
                        self.glied_loesen(sim, i, e);
                    }
                    Schritt::Weg
                }
                Schritt::Weg => {
                    let z = gasse(k);
                    let fuss = [r[0] + (fluss::RAMPE_L + 6.0) * fluss::RAMPEN[b.rampe].1, r[1]];
                    let raus = physics::math::atan2(fluss::RAMPEN[b.rampe].1, 0.0);
                    let auf_gasse = strom.x * (l.pos.x - b.plaetze[k][0]) + strom.z * (l.pos.z - b.plaetze[k][1]) > GASSE - 5.0;
                    if !auf_gasse {
                        // (first away from the neighbour, then down the stream)
                        let ab = strom.x * (l.pos.x - b.plaetze[k][0]) + strom.z * (l.pos.z - b.plaetze[k][1]);
                        let quer = b.hin.x * (l.pos.x - b.plaetze[k][0]) + b.hin.z * (l.pos.z - b.plaetze[k][1]);
                        let los = quer > 0.9 || ab > 12.0;
                        if laengs {
                            // (down the stream at once, its ends slide along the neighbour's; then away from the bank)
                            let o = if ab > 8.0 { z } else { [b.plaetze[k][0] + strom.x * GASSE, b.plaetze[k][1] + strom.z * GASSE] };
                            self.fuehren(i, [o[0], o[1], b.gier], if ab > 8.0 { SCHWIMMT } else { 1.6 * LANGSAM });
                            if let Some(q) = self.panzer[i].ponton.as_mut() {
                                q.schritt = schritt;
                            }
                            continue;
                        }
                        self.fuehren(i, [if los { z[0] } else { b.plaetze[k][0] } + b.hin.x * 1.4, if los { z[1] } else { b.plaetze[k][1] } + b.hin.z * 1.4, b.gier], if los { SCHWIMMT } else { LANGSAM });
                        schritt
                    } else {
                        self.klappen(i, false);
                        let zu = self.panzer[i].ponton.as_ref().is_some_and(|q| !q.aus) && self.eingeklappt(i);
                        // (it waits beside the ramp until the one before it is up)
                        let voll = b.wer.iter().any(|&w| w != i && matches!(self.panzer[w].ponton.as_ref().map(|q| q.schritt), Some(Schritt::Hinaus)));
                        let warte = [fuss[0] + 16.0 * fluss::RAMPEN[b.rampe].1, fuss[1]];
                        if self.belegt(sim, &b, i, fuss) {
                            self.fuehren_halt(i);
                        } else {
                            let o = if zu && !voll { fuss } else { warte };
                            self.fuehren(i, [o[0], o[1], raus], if zu { 0.7 * SCHWIMMT } else { SCHWIMMT });
                        }
                        if zu && !voll && weit(fuss) < 4.0 && wickel(self.panzer[i].richtung(sim) - raus).abs() < 0.12 { Schritt::Hinaus } else { schritt }
                    }
                }
                Schritt::Hinaus => if (l.pos.x - r[0]) * fluss::RAMPEN[b.rampe].1 < 0.0 { Schritt::Heim(0) } else { schritt },
                Schritt::Heim(n) => {
                    let punkte = self.bau_punkte(&b, k, true);
                    let letzter = n as usize + 1 >= punkte.len();
                    let ende = punkte[(n as usize).min(punkte.len() - 1)].0;
                    // (at its place, or just over it: it does not go round again for that)
                    let da = weit(ende) < if letzter { 0.8 } else { 6.0 } || letzter && l.pos.x > ende[0] && (l.pos.z - ende[1]).abs() < 1.5;
                    if da && letzter { Schritt::Nichts } else if da { Schritt::Heim(n + 1) } else { schritt }
                }
            };
            if let Some(q) = self.panzer[i].ponton.as_mut() {
                q.schritt = neu;
            }
        }
        // ---- done
        let alle = |s: Schritt| b.wer.iter().all(|&k| self.panzer[k].ponton.as_ref().is_some_and(|q| q.schritt == s));
        if !b.abbau && !b.fertig && alle(Schritt::Liegt) {
            self.ansage = Some("Die Brücke liegt.");
            if let Some(p) = self.schwimm.plan.as_mut() {
                p.fertig = true;
            }
        }
        if b.abbau && alle(Schritt::Nichts) {
            self.ansage = Some("Die Brücke ist abgebaut.");
            self.schwimm.plan = None;
        }
    }

    /// the points of a crew's way over land, how fast it drives to each: out of the row, along the lane, round to the ramp's head; home up
    /// from the ramp, round behind the row, into its place from there
    fn bau_punkte(&self, b: &Bauplan, k: usize, heim: bool) -> Vec<([f64; 2], f64)> {
        let s = &WEST;
        let (r, sinn) = fluss::RAMPEN[b.rampe];
        let [x, z] = b.heim[k].0;
        if x > s.gasse {
            // ---- the row at the water: out along the bank, home by the lane behind it
            let nach = if z < r[1] { 1.0 } else { -1.0 };
            if heim {
                let mut w = alloc::vec![([r[0] - 26.0 * sinn, r[1] - 2.0 * nach], 4.0)];
                if (z - r[1]).abs() > 24.0 {
                    w.push(([s.gasse + 6.0, r[1] - 12.0 * nach], 4.0));
                    w.push(([s.gasse + 4.0, z + 12.0 * nach], LAND));
                } else {
                    w.push(([s.gasse + 6.0, 0.5 * (z + r[1])], 3.0));
                }
                w.extend([([x - 11.0, z], 2.6), ([x + 1.0, z], 1.8)]);
                return w;
            }
            let mut w = alloc::vec![([s.vorn, z + 5.0 * nach], 2.6)];
            if (z - r[1]).abs() > 20.0 {
                w.push(([s.vorn, r[1] - 12.0 * nach], LAND));
            }
            w.push(([r[0] - 3.0 * sinn, r[1]], 2.6));
            return w;
        }
        if heim {
            let nach = if s.ecke > z { -1.0 } else { 1.0 };
            return alloc::vec![
                ([r[0] - 26.0 * sinn, r[1] - 2.0], 4.0),
                ([s.gasse - 4.0, s.ecke - 4.0], 4.0),
                ([s.hinten + 13.0, s.ecke], 4.0),
                ([s.hinten, s.ecke - 12.0], 3.5),
                // (room for the bend into its place)
                ([s.hinten - 5.0, z - 14.0 * nach], LAND),
                ([x - 7.0, z], 2.6),
                ([x + 1.0, z], 1.8),
            ];
        }
        let nach = if z < r[1] { 1.0 } else { -1.0 };
        let mut w = Vec::new();
        if (z - r[1]).abs() > 16.0 {
            w.push(([s.gasse - 6.0, z + 3.0 * nach], 3.5));
            w.push(([s.gasse, r[1] - 15.0 * nach], LAND));
        }
        w.push(([r[0] - 24.0 * sinn, r[1]], 4.0));
        w.push(([r[0] - 3.0 * sinn, r[1]], 4.0));
        w
    }

    /// which end of a link looks to the far bank (`weit`) or to the near one
    fn seite(&self, i: usize, b: &Bauplan, weit: bool) -> usize {
        let quer = self.panzer[i].bau.ponton.as_ref().is_some_and(|a| a.quer);
        // (its left at this yaw, or its front)
        let raus = if quer { voraus(b.gier + 0.5 * core::f64::consts::PI) } else { voraus(b.gier) };
        usize::from((raus.dot(b.hin) > 0.0) != weit)
    }

    fn klappen(&mut self, i: usize, aus: bool) {
        if let Some(q) = self.panzer[i].ponton.as_mut().filter(|q| q.schwimmt) {
            q.aus = aus;
        }
    }

    pub(crate) fn eingeklappt(&self, i: usize) -> bool {
        let p = &self.panzer[i];
        p.bau.ponton.as_ref().is_none_or(|a| a.schwimmer.iter().all(|&k| p.gelenke[k] == p.bau.gelenke[k].ruhe))
    }

    fn rampe_legen(&mut self, i: usize, b: &Bauplan, weit: bool) {
        let e = self.seite(i, b, weit);
        if let Some(q) = self.panzer[i].ponton.as_mut().filter(|q| !q.rampen[e].soll && q.rampen[e].legt <= 0.0) {
            q.rampen[e].soll = true;
        }
    }

    /// they are out of each other's way
    fn weit_weg(&self, sim: &Simulation, a: usize, b: usize) -> bool {
        (self.panzer[a].lage(sim).pos - self.panzer[b].lage(sim).pos).length() > ABSTAND + 3.0
    }

    /// a vehicle's wheels stand on one of those links
    fn auf_gliedern(&self, j: usize, wer: &[usize]) -> bool {
        self.panzer[j].drueckt.iter().any(|d| wer.iter().any(|&w| self.panzer[w].ponton.as_ref().is_some_and(|q| q.hat_platte(d.0))))
    }

    /// another link of the plan lies on the way to a place in the water
    fn belegt(&self, sim: &Simulation, b: &Bauplan, i: usize, ziel: [f64; 2]) -> bool {
        let l = self.panzer[i].lage(sim).pos;
        let d = Vec3::new(ziel[0] - l.x, 0.0, ziel[1] - l.z);
        let weit = d.length();
        if weit < 1.0 {
            return false;
        }
        let d = d * (1.0 / weit);
        // (only those that go before it: two would wait for each other)
        let n = b.wer.iter().position(|&w| w == i).unwrap_or(0);
        b.wer.iter().enumerate().any(|(k, &w)| {
            if w == i || (k < n) == b.abbau || !self.panzer[w].ponton.as_ref().is_some_and(|q| q.schwimmt && q.schritt != Schritt::Liegt) {
                return false;
            }
            let o = self.panzer[w].lage(sim).pos - l;
            let o = Vec3::new(o.x, 0.0, o.z);
            let vor = o.dot(d);
            vor > 0.0 && vor < min(ABSTAND, weit + 8.0) && (o - d * vor).length() < 9.5
        })
    }

    /// the place the jets hold a link at goes towards another, gently at both ends
    pub(crate) fn fuehren(&mut self, i: usize, ziel: [f64; 3], tempo: f64) {
        let Some(q) = self.panzer[i].ponton.as_mut() else { return };
        let Some(h) = q.halt else { return };
        let d = Vec3::new(ziel[0] - h[0], 0.0, ziel[1] - h[1]);
        let weit = d.length();
        let v = min(min(tempo, q.tempo_bau + 0.55 * DT), sqrt(2.0 * 0.35 * weit) + 0.02);
        q.tempo_bau = v;
        q.fahrt = [0.0; 3];
        let d = d * (min(v * DT, weit) / max(weit, 1e-6));
        q.rueckt([d.x, d.z, clamp(wickel(ziel[2] - h[2]), -0.22 * DT, 0.22 * DT)]);
    }

    /// it waits where it is
    pub(crate) fn fuehren_halt(&mut self, i: usize) {
        if let Some(q) = self.panzer[i].ponton.as_mut() {
            (q.tempo_bau, q.fahrt) = (0.0, [0.0; 3]);
        }
    }
}

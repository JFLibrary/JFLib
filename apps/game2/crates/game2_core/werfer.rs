// werfer -- (Munster, military wave 2) the player's launchers fire: the HK69A1's grenade, the Panzerfaust 3's rocket, the Stinger's missile
// (schuetze.rs carries, aims and fires them; their rounds fly with the fight's shells, gefecht.rs)
//
//   geschoss   a launcher's round by its file's calibre (waffen.rs: GRANATE_40, PANZERFAUST_3, STINGER) and its mass; None: a rifle's cartridge
//   hebung     how far a round's way is lifted above the sight's line to come down at a distance: the leaf sight's marks, the reticle's
//   Fang       the Stinger's seeker: the aircraft whose heat it sees in its cone and how long it has held it; held long enough it is locked
//   suchen     a tick of the seeker
//   Zielflug   an aircraft that flies a line over the range and back by itself: the target of the scripts (`cmd 26`) and the tests
//   auf_die_bahn  a vehicle put on the range before the player (the scripts' `cmd 27`)
//
// The grenade flies a high, slow arc and is lifted by the leaf sight's setting (the wheel at the eye moves its slider from mark to mark); it arms
// 20 m from the muzzle.  The Panzerfaust's rocket flies nearly flat: the player holds the reticle's mark for the distance on the target; its
// back blast leaves the tube's end.  The Stinger fires only with a lock: its seeker sees what flies within 2.5 degrees of the sight's middle
// and holds it after AUFSCHALTEN seconds within 6; the missile then follows that target as the fight's guided ones do, and a jet's flares
// may lure it.  What stands or drives gives the seeker no heat to lock on to.

use physics::math::{atan2, clamp, sqrt};
use physics::{Filter, Iso, Quat, Simulation, Vec3};

use crate::bauart::Art;
use crate::beschuss::Ziel;
use crate::gefecht::{schwere, Geschoss};
use crate::handwaffen::Handwaffe;
use crate::panzer::{im_rumpf, Auftrag, Panzer};
use crate::spiel::{Spiel, DT};
use crate::waffen::{Flug, Waffe, AT4, GRANATE_40, IGLA_S, JAVELIN, NLAW, PANZERFAUST_3, RGW_90, RPG_29, RPG_7, STARSTREAK_1, STINGER};
use crate::welt::{EBENE_TUER, EBENE_WELT};

/// once locked, the seeker holds its target within this cone (the cosine of 6 degrees)
pub const HALTEN: f64 = 0.994_522;

/// a launcher's round: what flies, its mass (kg)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rund {
    pub waffe: Waffe,
    pub masse: f64,
}

/// the round a launcher fires (None: a rifle's cartridge, schuetze::patrone)
pub fn geschoss(w: &Handwaffe) -> Option<Rund> {
    match w.kaliber.as_str() {
        "40 × 46 mm" => Some(Rund { waffe: GRANATE_40, masse: 0.23 }),
        "110 mm (Gefechtskopf)" => Some(Rund { waffe: PANZERFAUST_3, masse: 3.9 }),
        "70 mm (Flugkörper)" => Some(Rund { waffe: STINGER, masse: 10.1 }),
        // (the model list)
        "90 mm (Gefechtskopf)" => Some(Rund { waffe: RGW_90, masse: 2.4 }),
        "105 mm (Gefechtskopf)" => Some(Rund { waffe: RPG_29, masse: 4.5 }),
        "72 mm (Flugkörper)" => Some(Rund { waffe: IGLA_S, masse: 11.7 }),
        "40 mm WOG-25" => Some(Rund { waffe: GRANATE_40, masse: 0.25 }),
        "84 mm (Gefechtskopf)" => Some(Rund { waffe: AT4, masse: 1.8 }),
        "85 mm (Gefechtskopf)" => Some(Rund { waffe: RPG_7, masse: 2.6 }),
        "127 mm (Flugkörper)" => Some(Rund { waffe: JAVELIN, masse: 11.8 }),
        "150 mm (Gefechtskopf)" => Some(Rund { waffe: NLAW, masse: 6.0 }),
        "130 mm (Flugkörper)" => Some(Rund { waffe: STARSTREAK_1, masse: 14.0 }),
        _ => None,
    }
}

/// the angle (rad) by which a round leaving at `v0` must go above the line to its target to come down there `weit` metres off on level
/// ground (the lower of the two ways); None: it does not reach so far
pub fn hebung(w: &Waffe, v0: f64, weit: f64) -> Option<f64> {
    let x = schwere(w) * weit / (v0 * v0);
    (x <= 1.0).then(|| 0.5 * atan2(x, sqrt(1.0 - x * x)))
}

/// what the Stinger's seeker holds: its target (a number of Gefecht::panzer), for how long (s)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fang {
    pub ziel: usize,
    pub seit: f64,
}

impl Fang {
    /// held long enough: the trigger launches
    pub fn fest(&self, w: &Handwaffe) -> bool {
        self.seit >= w.aufschalten
    }
}

/// a tick of the seeker looking from `auge` along `blick`: what flies within its cone and reach, not behind the ground, a house or a tree; a
/// target it has locked on to it holds within HALTEN, one it is locking on to must stay in its own cone
pub fn suchen(sim: &Simulation, ziele: &[Ziel], auge: Vec3, blick: Vec3, w: &Handwaffe, alt: Option<Fang>) -> Option<Fang> {
    let sieht = |i: usize, kegel: f64| -> Option<f64> {
        let z = ziele.get(i).filter(|z| z.luft && !z.wrack)?;
        let m = z.wanne_mitte();
        let d = m - auge;
        let l = d.length();
        let c = blick.dot(d * (1.0 / l.max(1e-6)));
        if l > w.reichweite || c < kegel {
            return None;
        }
        let frei = sim.world().ray_cast(auge, d * (1.0 / l), (l - z.bau.halb.z).max(0.0), &Filter::mask(EBENE_WELT | EBENE_TUER)).is_none();
        frei.then_some(c)
    };
    if let Some(f) = alt.filter(|f| sieht(f.ziel, if f.fest(w) { HALTEN } else { STINGER.kegel }).is_some()) {
        return Some(Fang { seit: f.seit + DT, ..f });
    }
    (0..ziele.len()).filter_map(|i| sieht(i, STINGER.kegel).map(|c| (i, c))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| Fang { ziel: i, seit: DT })
}

/// an aircraft that flies to `a` and `b` by turns at its height and speed; a jet among them throws its flares while a guided missile comes for
/// it (`fackeln`)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zielflug {
    pub panzer: usize,
    pub a: Vec3,
    pub b: Vec3,
    pub nach_b: bool,
    pub tempo: f64,
    pub fackeln: bool,
}

/// within so many metres of an end it turns to the other (a helicopter, a jet)
const WENDE: [f64; 2] = [70.0, 450.0];

impl Zielflug {
    /// what it does in this tick (gefecht.rs gives it to the vehicle as its crew's).  A jet's flight control is told where to go
    pub fn auftrag(&mut self, p: &mut Panzer, sim: &Simulation, geschosse: &[Geschoss]) -> Auftrag {
        let l = p.lage(sim);
        let jet = p.jet().is_some();
        let ziel = if self.nach_b { self.b } else { self.a };
        let hin = Vec3::new(ziel.x - l.pos.x, 0.0, ziel.z - l.pos.z);
        if hin.length() < WENDE[usize::from(jet)] {
            self.nach_b = !self.nach_b;
        }
        let mut a = Auftrag::default();
        let kommt = geschosse.iter().any(|g| g.ziel == Some(self.panzer) && g.waffe.flug == Flug::Lenk && (g.ort - l.pos).length() < 1800.0);
        if let Some(j) = p.flug.as_mut().and_then(|f| f.jet.as_mut()) {
            // (the mark ahead along the line, a little up or down to its height; the throttle for its speed)
            let h = hin.normalize_or_zero();
            let steigt = clamp((ziel.y - l.pos.y) / 600.0, -0.12, 0.12);
            j.ziel = (h + Vec3::new(0.0, steigt, 0.0)).normalize_or_zero();
            a.vor = clamp((self.tempo - j.tempo) / 40.0, -1.0, 1.0);
            a.nebel = self.fackeln && kommt;
            return a;
        }
        // (a helicopter: round to the end it flies to, slower in the turn; up or down to its height, else it holds it)
        let kurs = im_rumpf(&l, hin)[0];
        a.seite = -clamp(1.6 * kurs, -1.0, 1.0);
        a.vor = (self.tempo / p.bau.w.vor.max(1.0)).min(1.0) * clamp(1.3 - 1.2 * kurs.abs(), 0.0, 1.0);
        a.hoch = if l.pos.y < ziel.y - 3.0 { 1 } else if l.pos.y > ziel.y + 3.0 { -1 } else { 0 };
        a
    }
}

impl Spiel {
    /// (the scripts' `cmd 26`, the tests) the first aircraft of a kind that is whole flies a line across the range and back: `weit` metres down
    /// range of the firing line, `hoch` over the ground there, from `breit` metres west of the range's middle to as far east, at `tempo` m/s;
    /// it begins at the western end in the air at its speed -> its number in Gefecht::panzer
    pub fn zielflug(&mut self, art: Art, weit: f64, hoch: f64, breit: f64, tempo: f64, fackeln: bool) -> Option<usize> {
        let boden = self.karte.as_ref()?.hoehe(crate::munster::BAHN_X, crate::munster::BAHN_Z - weit);
        let g = self.gefecht.as_mut()?;
        let i = g.panzer.iter().position(|p| p.bau.art == art && !p.zerstoert() && p.flug.is_some())?;
        let z = crate::munster::BAHN_Z - weit;
        let (a, b) = (Vec3::new(crate::munster::BAHN_X - breit, boden + hoch, z), Vec3::new(crate::munster::BAHN_X + breit, boden + hoch, z));
        let p = &mut g.panzer[i];
        // (its model's front is +z: half a turn from the yaw of -z)
        let d = (b - a).normalize_or_zero();
        let rot = Quat::from_axis_angle(Vec3::Y, atan2(-d.x, -d.z) + core::f64::consts::PI);
        self.sim.set_iso(p.koerper, Iso::new(a + rot.rotate(p.bau.mitte), rot));
        self.sim.set_velocity(p.koerper, d * tempo, Vec3::ZERO);
        self.sim.set_gravity_scale(p.koerper, 1.0);
        p.ruhig = 0;
        if let Some(f) = p.flug.as_mut() {
            f.in_der_luft();
            f.hoehe = Some(a.y);
            if let Some(j) = f.jet.as_mut() {
                (j.hebel, j.gas, j.fahrwerk, j.unten, j.boden, j.ziel, j.oben) = (0.7, [0.7; 2], 0.0, false, false, d, Vec3::Y);
            }
        }
        g.zielflug = Some(Zielflug { panzer: i, a, b, nach_b: true, tempo, fackeln });
        Some(i)
    }

    /// (the scripts' `cmd 27`) the first whole vehicle of a kind on the ground `weit` metres before the player, down the range, at rest, its
    /// front to the west (its side to him) -> its number
    pub fn auf_die_bahn(&mut self, art: Art, weit: f64) -> Option<usize> {
        let f = self.figur.position;
        let ort = self.karte.as_ref()?.gelaende.ort(f.x, f.z - weit);
        let g = self.gefecht.as_mut()?;
        let i = g.panzer.iter().position(|p| p.bau.art == art && !p.zerstoert())?;
        let p = &mut g.panzer[i];
        let l = crate::panzer::lage_von(ort + Vec3::new(0.0, 0.05, 0.0), core::f64::consts::FRAC_PI_2);
        self.sim.set_iso(p.koerper, Iso::new(l.transform_point(p.bau.mitte), l.rot));
        self.sim.set_velocity(p.koerper, Vec3::ZERO, Vec3::ZERO);
        self.sim.set_gravity_scale(p.koerper, 1.0);
        p.ruhig = 0;
        Some(i)
    }
}

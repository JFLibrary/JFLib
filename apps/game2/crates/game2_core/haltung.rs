// haltung -- (military wave 2) how the soldier holds himself on the training area: standing, crouching, lying.  Part of the
// tick, deterministic like the rest; the town knows none of it (Spiel::gehen walks there as before, bit for bit).
//
//   keys        Ctrl held crouches (Eingabe::ducken), Z lies down and gets up again (hinlegen), Space gets up too, Shift runs as in the town
//               (the window maps them on the training area only; the rules ignore ducken and hinlegen without it).  Crouching
//               is held, not toggled, as running is: a crouch is mostly short (behind a wall, under a branch, a look over cover),
//               and let go under something low the figure stays down until there is room.  Lying is a place one stays in: a toggle
//   Stand       the stance the rules go by (its collision), where a change comes from and how far it is (wechsel 0 .. 1: the
//               picture's transition and the camera's height), whether the player wants to lie, the body's slope when lying
//   shapes      standing and crouching are lib/physics' controller with its crouch (1.8 and 1.35 m: kneeling); lying another controller
//               (an upright capsule of LIEGE_HOCH about the hips) and the body along the ground (LEIB: a capsule from the boots to
//               the head) that keeps head and boots out of walls, trees and vehicles: a crawl or a turn that would put it into
//               anything but the ground does not happen
//   up          only where there is room: from lying the capsule of the stance wanted must fit where the hips are; from
//               crouching the controller stands up as soon as there is room.  Without room a hint says so
//   moving      while lying down or getting up nothing walks; crawling the body turns towards the view (DREHEN_LIEGEN) and moves
//               along it, slower to the side and back, and slower while it still turns
//   slope       lying, the body follows the ground under its head and boots and under its sides (neigung: pitch and roll)
//   jump        only standing, not in a change

use physics::math::{atan2, clamp, sincos};
use physics::{CharacterInput, CharacterParams, CharacterState, Filter, Iso, Quat, Shape, Vec3};

use crate::spiel::{figur_params, Eingabe, Spiel, DT, KOPF};
use crate::welt::EBENE_WELT;

/// how the figure holds itself
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Haltung {
    #[default]
    Stehen,
    Hocken,
    Liegen,
}

impl Haltung {
    pub const ALLE: [Haltung; 3] = [Haltung::Stehen, Haltung::Hocken, Haltung::Liegen];

    pub fn nr(self) -> usize {
        self as usize
    }
}

/// the head over the feet per stance (the camera's pivot, the reach of "use"): standing as in the town
pub const KOEPFE: [f64; 3] = [KOPF, 1.2, 0.34];
/// the top of the body's axis over the feet (the camera hides the figure near it); lying the body is along the ground (LEIB)
pub const RUMPF: [f64; 3] = [1.45, 1.05, 0.2];
/// the capsule of lying: upright about the hips, so the controller keeps it on the ground
pub const LIEGE_HOCH: f64 = 0.5;
pub const LIEGE_RADIUS: f64 = 0.25;
/// crawling (m/s): forward, to the side and back
pub const KRIECHEN: f64 = 0.45;
pub const KRIECHEN_SEITE: f64 = 0.3;
/// how fast a lying body turns towards the view (rad/s); standing it is spiel::DREHEN
pub const DREHEN_LIEGEN: f64 = 1.4;
/// the body lying along the ground: from the hips to the top of the head and to the tips of the boots (m), its radius, its axis
/// over the ground
pub const LEIB_VORN: f64 = 0.85;
pub const LEIB_HINTEN: f64 = 0.95;
pub const LEIB_RADIUS: f64 = 0.16;
pub const LEIB_HOCH: f64 = 0.2;
/// the body's slope lying follows the ground under it by this share a tick; at most so steep (rad)
const NEIGUNG_FEDER: f64 = 0.25;
const NEIGUNG_MAX: f64 = 0.6;

/// how long a change takes (s), from one stance (row) to another (column)
pub const WECHSEL: [[f64; 3]; 3] = [[0.0, 0.3, 1.0], [0.3, 0.0, 0.75], [1.15, 0.8, 0.0]];

/// the controller of lying: the town's figure with a low capsule about the hips that crawls
pub fn liege_params() -> CharacterParams {
    CharacterParams {
        radius: LIEGE_RADIUS,
        height: LIEGE_HOCH,
        crouch_height: LIEGE_HOCH,
        walk_speed: KRIECHEN,
        run_speed: KRIECHEN,
        crouch_speed: KRIECHEN,
        accel: 6.0,
        friction: 10.0,
        stop_speed: 0.5,
        // (no ledge a lying man climbs higher than a kerb)
        step_height: 0.2,
        ..figur_params()
    }
}

/// the stance as the rules keep it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// the stance the collision has
    pub haltung: Haltung,
    /// where the last change came from, and how far it is (0 .. 1; 1: done)
    pub von: Haltung,
    pub wechsel: f64,
    /// the player wants to lie (Z)
    pub liegen: bool,
    /// lying: the body's pitch (rad, positive: the head higher than the boots) and roll (positive: the left side higher)
    pub neigung: [f64; 2],
    /// how fast a lying body turned in the last tick (rad/s: the picture crawls on the spot)
    pub dreht: f64,
    /// the hint that there is no room to stand up was given for the crouch under way
    eng: bool,
}

impl Default for Stand {
    fn default() -> Self {
        Stand { haltung: Haltung::Stehen, von: Haltung::Stehen, wechsel: 1.0, liegen: false, neigung: [0.0; 2], dreht: 0.0, eng: false }
    }
}

/// a soft start and end of a change
pub fn weich(t: f64) -> f64 {
    let t = clamp(t, 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Stand {
    /// a stance at rest, no change under way (the pictures, the tests)
    pub fn in_haltung(h: Haltung) -> Stand {
        Stand { haltung: h, von: h, liegen: h == Haltung::Liegen, ..Stand::default() }
    }

    /// standing and no change under way: everything as in the town
    pub fn steht(&self) -> bool {
        self.haltung == Haltung::Stehen && self.wechsel >= 1.0
    }

    /// a change to or from lying under way: nothing walks
    pub fn legt_sich(&self) -> bool {
        self.wechsel < 1.0 && (self.haltung == Haltung::Liegen || self.von == Haltung::Liegen)
    }

    /// a value per stance now, between the two of a change
    pub fn zwischen(&self, w: &[f64; 3]) -> f64 {
        if self.wechsel >= 1.0 {
            return w[self.haltung.nr()];
        }
        let (a, b) = (w[self.von.nr()], w[self.haltung.nr()]);
        a + (b - a) * weich(self.wechsel)
    }

    /// the head over the feet now
    pub fn kopf(&self) -> f64 {
        if self.steht() { KOPF } else { self.zwischen(&KOEPFE) }
    }

    /// the top of the body's axis over the feet now
    pub fn rumpf(&self) -> f64 {
        if self.steht() { RUMPF[0] } else { self.zwischen(&RUMPF) }
    }

    fn wechseln(&mut self, neu: Haltung) {
        if neu != self.haltung {
            // (a change back before the last one is done starts where that one is)
            let rest = if neu == self.von && self.wechsel < 1.0 { 1.0 - self.wechsel } else { 0.0 };
            self.von = self.haltung;
            self.haltung = neu;
            self.wechsel = rest;
        }
    }
}

/// the layers a figure on foot collides with (a transport's hold and ramp too)
pub(crate) fn masse() -> u32 {
    crate::panzer::IM_WEG
}

impl Spiel {
    /// (military wave 2) how the figure holds itself: the one place the rest of the game asks (spread and sway of a weapon, the
    /// picture, the sounds); standing in the town and in a vehicle
    pub fn haltung(&self) -> Haltung {
        self.haltung.haltung
    }

    /// the height of the collision's capsule now
    pub fn kapsel(&self) -> f64 {
        if self.haltung.haltung == Haltung::Liegen { self.ctl_liegen.height(false) } else { self.ctl.height(self.figur.crouched) }
    }

    /// the head over the feet now (the camera, the reach of "use")
    pub fn kopf(&self) -> f64 {
        self.haltung.kopf()
    }

    /// what the figure stands on and what is around it, without the ground of the training area (a body along it, a room
    /// above it: the ground is what it lies on)
    fn ohne_boden(&self) -> Filter {
        let f = Filter::mask(masse());
        match self.karte.as_ref().and_then(|k| k.boden) {
            Some(b) => f.excluding(b),
            None => f,
        }
    }

    /// the body lying along the ground at a place with a yaw and a slope: the capsule and where it is
    pub fn leib(ort: Vec3, gier: f64, neigung: [f64; 2]) -> (Shape, Iso) {
        let (s, c) = sincos(gier);
        let vorn = Vec3::new(-s, 0.0, -c);
        let (sp, cp) = sincos(neigung[0]);
        let achse = Vec3::new(vorn.x * cp, sp, vorn.z * cp);
        let mitte = 0.5 * (LEIB_VORN - LEIB_HINTEN);
        let senk = Vec3::Y * LEIB_HOCH;
        let lang = 0.5 * (LEIB_VORN + LEIB_HINTEN) - LEIB_RADIUS;
        (Shape::capsule(lang, LEIB_RADIUS), Iso::new(ort + senk + achse * mitte, Quat::from_rotation_arc(Vec3::Y, achse)))
    }

    /// does the lying body fit at a place with a yaw (against everything but the ground)
    fn leib_frei(&self, ort: Vec3, gier: f64, neigung: [f64; 2]) -> bool {
        let (form, iso) = Spiel::leib(ort, gier, neigung);
        let mut im = alloc::vec::Vec::new();
        self.sim.world().overlap(&form, &iso, &self.ohne_boden(), &mut im);
        im.is_empty()
    }

    /// is there room to crouch (true) or stand where the figure lies
    fn platz_fuer(&self, hocken: bool) -> bool {
        let st = CharacterState { crouched: hocken, ..CharacterState::new(self.figur.position + Vec3::new(0.0, 0.02, 0.0)) };
        let mut im = alloc::vec::Vec::new();
        self.sim.world().overlap(&self.ctl.capsule(hocken), &self.ctl.capsule_iso(&st), &self.ohne_boden(), &mut im);
        im.is_empty()
    }

    /// the ground's height under a point (a ray down from a metre above the feet; the feet's own where nothing is)
    fn boden_unter(&self, x: f64, z: f64) -> f64 {
        let y = self.figur.position.y;
        match self.sim.world().ray_cast(Vec3::new(x, y + 1.0, z), Vec3::new(0.0, -1.0, 0.0), 2.5, &Filter::mask(EBENE_WELT)) {
            Some((_, h)) => h.point.y,
            None => y,
        }
    }

    /// the slope of the ground under a lying body: pitch from boots to head, roll from right to left
    fn neigung_hier(&self, gier: f64) -> [f64; 2] {
        let p = self.figur.position;
        let (s, c) = sincos(gier);
        let (vx, vz) = (-s, -c);
        // (left of a figure facing -z is -x: its right is (cos, -sin) turned)
        let (lx, lz) = (-c, s);
        let vorn = self.boden_unter(p.x + vx * LEIB_VORN * 0.9, p.z + vz * LEIB_VORN * 0.9);
        let hinten = self.boden_unter(p.x - vx * LEIB_HINTEN * 0.9, p.z - vz * LEIB_HINTEN * 0.9);
        let links = self.boden_unter(p.x + lx * 0.25, p.z + lz * 0.25);
        let rechts = self.boden_unter(p.x - lx * 0.25, p.z - lz * 0.25);
        let nick = atan2(vorn - hinten, 0.9 * (LEIB_VORN + LEIB_HINTEN));
        let roll = atan2(links - rechts, 0.5);
        [clamp(nick, -NEIGUNG_MAX, NEIGUNG_MAX), clamp(roll, -NEIGUNG_MAX, NEIGUNG_MAX)]
    }


    /// back to standing (into a vehicle, a new place)
    pub fn haltung_zuruecksetzen(&mut self) {
        self.haltung = Stand::default();
        self.figur.crouched = false;
    }

    /// on foot on the training area: the stance, then the walk in it
    pub(crate) fn soldat_gehen(&mut self, e: &Eingabe) {
        // (Munster, water) he swims where he cannot stand (waten.rs); in the water nobody lies down, it holds him back
        let bremst = self.waten();
        if self.schwimmen(e) {
            return;
        }
        if self.schwimmer.tiefe > 0.3 {
            self.haltung.liegen = false;
        }
        let h = self.haltung.haltung;
        let am_boden = self.figur.grounded;
        // ---- what the player wants: Z lies down or gets up, Space gets up; Ctrl held crouches
        if e.hinlegen && am_boden && !self.haltung.legt_sich() {
            self.haltung.liegen = !self.haltung.liegen;
        }
        if e.springen && h == Haltung::Liegen && !self.haltung.legt_sich() {
            self.haltung.liegen = false;
        }
        if self.haltung.wechsel < 1.0 {
            let dauer = WECHSEL[self.haltung.von.nr()][h.nr()].max(DT);
            self.haltung.wechsel = (self.haltung.wechsel + DT / dauer).min(1.0);
        }
        // ---- down onto the ground, or up from it where there is room
        if self.haltung.liegen && h != Haltung::Liegen && am_boden && self.haltung.wechsel >= 1.0 {
            let n = self.neigung_hier(self.gier);
            if self.leib_frei(self.figur.position, self.gier, n) {
                self.figur.crouched = false;
                self.figur.velocity = Vec3::ZERO;
                self.haltung.wechseln(Haltung::Liegen);
                self.haltung.neigung = n;
            } else {
                self.haltung.liegen = false;
                self.melde("Hier ist kein Platz zum Hinlegen.", alloc::vec::Vec::new());
            }
        } else if !self.haltung.liegen && h == Haltung::Liegen && self.haltung.wechsel >= 1.0 {
            let hocken = e.ducken;
            if self.platz_fuer(hocken) {
                self.figur.crouched = hocken;
                self.figur.velocity = Vec3::ZERO;
                self.haltung.wechseln(if hocken { Haltung::Hocken } else { Haltung::Stehen });
            } else {
                self.haltung.liegen = true;
                self.melde("Hier ist kein Platz zum Aufstehen.", alloc::vec::Vec::new());
            }
        }
        let h = self.haltung.haltung;
        let still = self.haltung.legt_sich();
        let wish = game::camera::walk_dir(self.kamera.yaw, clamp(e.vor, -1.0, 1.0), clamp(e.seite, -1.0, 1.0)) * bremst;
        let filter = Filter::mask(masse());
        if h == Haltung::Liegen {
            // ---- crawling: the body turns towards the view, then moves along it
            let zieht = !still && (e.vor != 0.0 || e.seite != 0.0);
            let mut gier = self.gier;
            if zieht {
                let d = game::camera::wrap_angle(self.kamera.yaw - self.gier);
                let max = DREHEN_LIEGEN * DT;
                let neu = game::camera::wrap_angle(self.gier + clamp(d, -max, max));
                if self.leib_frei(self.figur.position, neu, self.haltung.neigung) {
                    gier = neu;
                }
            }
            // (forward full speed, to the side and back slower, and while it still turns less)
            let rest = game::camera::wrap_angle(self.kamera.yaw - gier);
            let (_, c) = sincos(rest);
            let vor = clamp(e.vor, -1.0, 1.0);
            let teil = if vor > 0.0 && e.seite == 0.0 { 1.0 } else { KRIECHEN_SEITE / KRIECHEN };
            let wish = if zieht { wish * (teil * c.max(0.0) * c.max(0.0)) } else { Vec3::ZERO };
            let input = CharacterInput { wish, run: false, jump: false, crouch: false };
            let vorher = self.figur;
            let (st, _) = self.ctl_liegen.step(&self.figur, self.sim.world(), &filter, &input, DT);
            self.figur = st;
            self.haltung.dreht = game::camera::wrap_angle(gier - self.gier) / DT;
            self.gier = gier;
            let n = self.neigung_hier(gier);
            if !self.leib_frei(st.position, gier, n) {
                // (head or boots against something: the crawl stops there)
                self.figur = CharacterState { velocity: Vec3::ZERO, ..vorher };
            }
            let n = self.neigung_hier(self.gier);
            for k in 0..2 {
                self.haltung.neigung[k] += (n[k] - self.haltung.neigung[k]) * NEIGUNG_FEDER;
            }
            self.luft = if self.figur.grounded { 0 } else { self.luft + 1 };
            return;
        }
        // ---- standing and crouching: the controller with its crouch; running and jumping only standing
        let steht = h == Haltung::Stehen && self.haltung.wechsel >= 1.0;
        let input = CharacterInput {
            wish: if still { Vec3::ZERO } else { wish },
            run: e.laufen && steht && !e.ducken,
            jump: e.springen && self.luft == 0 && steht && !e.ducken,
            crouch: e.ducken,
        };
        let (st, ev) = self.ctl.step(&self.figur, self.sim.world(), &filter, &input, DT);
        self.figur = st;
        // (let go under something low: once a hint, and down until there is room)
        if ev.stand_blocked && !self.haltung.eng {
            self.melde("Hier ist kein Platz zum Aufstehen.", alloc::vec::Vec::new());
        }
        self.haltung.eng = ev.stand_blocked;
        self.haltung.wechseln(if st.crouched { Haltung::Hocken } else { Haltung::Stehen });
        self.luft = if st.grounded { 0 } else { self.luft + 1 };
        if ev.turned != 0.0 {
            self.gier = game::camera::wrap_angle(self.gier + ev.turned);
            self.kamera.yaw = game::camera::wrap_angle(self.kamera.yaw + ev.turned);
        }
        let v = self.figur.velocity;
        if v.x * v.x + v.z * v.z > 0.04 {
            let ziel = atan2(-v.x, -v.z);
            let d = game::camera::wrap_angle(ziel - self.gier);
            let max = crate::spiel::DREHEN * DT;
            self.gier = game::camera::wrap_angle(self.gier + clamp(d, -max, max));
        }
    }
}

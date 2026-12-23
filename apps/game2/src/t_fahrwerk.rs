// t_fahrwerk -- (Munster) game2 --test fahrwerk: how every vehicle on wheels drives, measured on a plain of its own with nothing but the
// physics (no game round it, no window).  The keyboard's steering, all or nothing, is the hard case: that is what is held here
//
//   kurve       the steering held full and half at a walking pace, 30, 60, 90 km/h and as fast as it goes: how far it leans, how far its tail
//               slides, how wide it goes round; then the keys let go: it straightens by itself
//   slalom      the keys from one side to the other, again and again, at the time the hull likes least
//   bremsen     the brake in a bend, and on a straight: how far until it stands
//   anfahren    full throttle with the steering held
//   rueckwaerts backing up with the steering held, from standing and at full speed, from side to side, out of the drive ahead: it comes round as
//               a car does, it does not spin
//   hang        across a slope: it neither falls nor slides on a gentle one; on a steep one it may
//   grund       over a kerb, roots, a ditch, a crater's rim
//   lenkung     no jerk from one tick to the next
//   gegenlenken rear wheels steered against the front ones (the smaller cranes) stand straight as soon as it drives faster than a walk
//   heide       across the training area itself, full throttle and the keys at random as an impatient hand presses them
//
// Red where one of them falls over or breaks away on even ground by steering or braking alone.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Art, Bauart};
use game2_core::munster::{Gelaende, Kollision};
use game2_core::panzer::{Befehl, Hand, Panzer};
use game2_core::spiel::DT;
use game2_core::welt;
use physics::math::{atan2, sin, sqrt};
use physics::{Iso, Quat, RigidBody, Shape, Simulation, Vec3};

use crate::Ctx;

const GRAD: f64 = core::f64::consts::PI / 180.0;
/// slower than this a tail's slide counts by how fast it goes sideways, against this speed (m/s: 13 km/h)
const SCHRITT: f64 = 3.6;

/// the plain, 8 km wide, for the wheels alone.  A hull over so large a box is taken for touching it now and then though it is 40 cm above (the
/// known error of lib/physics' GJK on very large boxes, docs/GAME2.md wave 1b; from 60 km/h on it looks that far ahead), and the push threw
/// light vehicles: no ground of the game is one box of that size, so here the hull leaves it out
fn flaeche(sim: &mut Simulation) {
    let r = RigidBody::fixed(Shape::cuboid(Vec3::new(4000.0, 0.5, 4000.0)), Iso::at(Vec3::new(0.0, -0.5, 0.0)));
    let _ = sim.add(r.with_layers(welt::EBENE_WELT, u32::MAX & !welt::EBENE_PANZER));
}

/// a vehicle alone on a plain
pub struct Wagen {
    pub sim: Simulation,
    dinge: game::World,
    pub p: Panzer,
}

/// the worst of a while
#[derive(Clone, Copy, Debug, Default)]
pub struct Mess {
    /// the hull's roll, its tail's slide against the way it points (degrees)
    pub wank: f64,
    pub quer: f64,
    /// ticks with no wheel of one side on the ground; it lies on its side
    pub frei: u32,
    pub liegt: bool,
    /// the sideways pull (m/s²) and the radius at the end
    pub zug: f64,
    pub radius: f64,
}

impl Mess {
    fn und(self, x: Mess) -> Mess {
        Mess { wank: self.wank.max(x.wank), quer: self.quer.max(x.quer), frei: self.frei + x.frei, liegt: self.liegt || x.liegt, ..x }
    }
}

impl Wagen {
    /// standing `anlauf` metres before the middle of the plain, pointing at it
    pub fn neu(bau: &Arc<Bauart>, anlauf: f64, grund: impl FnOnce(&mut Simulation)) -> Wagen {
        let mut sim = Simulation::new();
        grund(&mut sim);
        let mut dinge = game::World::new();
        let p = Panzer::neu(&mut sim, &mut dinge, bau, 0, Vec3::new(0.0, 0.02, anlauf), 0.0);
        let mut w = Wagen { sim, dinge, p };
        for _ in 0..90 {
            w.tick(&Befehl { bremse: true, ..Befehl::default() });
        }
        w
    }

    pub fn eben(bau: &Arc<Bauart>) -> Wagen {
        Wagen::neu(bau, 0.0, flaeche)
    }

    pub fn tick(&mut self, b: &Befehl) {
        self.p.vor_schritt(&mut self.sim, &[], Hand::Spieler(b));
        self.sim.step(DT);
        self.p.nach_schritt(&self.sim, &mut self.dinge, true, true);
    }

    pub fn lage(&self) -> Iso {
        self.p.lage(&self.sim)
    }

    pub fn tempo(&self) -> f64 {
        self.p.tempo(&self.sim)
    }

    /// the roll (degrees, + the left side up), the slide of the rear axle (degrees), the turn (rad/s)
    pub fn stand(&self) -> (f64, f64, f64) {
        let l = self.lage();
        let links = l.rot.rotate(Vec3::X);
        let wank = atan2(links.y, l.rot.rotate(Vec3::Y).y) / GRAD;
        let b = &self.p.bau;
        // (between the axles that are not steered: there it turns about)
        let hinten = l.transform_point(Vec3::new(0.0, 0.0, b.achsen[0] - b.radstand()));
        let v = self.sim.velocity_at(self.p.koerper, hinten).unwrap_or(Vec3::ZERO);
        let (vor, seit) = (v.dot(l.rot.rotate(Vec3::new(0.0, 0.0, 1.0))), v.dot(links));
        // (rear wheels that are steered roll their own way: against that)
        // (at a walk the angle alone says nothing: with the brake on, a vehicle on four axles turns about the one its weight is on, and the
        // middle between the rear ones creeps sideways.  There it counts how fast its tail goes sideways, against SCHRITT)
        let quer = if vor * vor + seit * seit < 4.0 {
            0.0
        } else {
            let rollt = b.rad_lenkt(b.n() - 1, self.p.lenk, self.p.lenk_gegen);
            let schraeg = atan2(if vor < 0.0 { -seit } else { seit }, vor.abs()) - rollt;
            let v = sqrt(vor * vor + seit * seit);
            if v < SCHRITT && schraeg.abs() < 90.0 * GRAD { atan2(v * sin(schraeg), SCHRITT) / GRAD } else { schraeg / GRAD }
        };
        (wank, quer, self.sim.velocity(self.p.koerper).map_or(0.0, |v| v.1.y))
    }

    /// `n` ticks of these keys at this speed (held by the throttle where `soll` says one)
    pub fn fahren(&mut self, n: u32, soll: Option<f64>, b: &Befehl) -> Mess {
        let mut m = Mess::default();
        for _ in 0..n {
            // (the throttle says how fast, not how hard)
            let vor = soll.map_or(b.vor, |s| (s / self.p.bau.w.vor).clamp(0.0, 1.0));
            self.tick(&Befehl { vor, ..*b });
            let (wank, quer, dreht) = self.stand();
            (m.wank, m.quer) = (m.wank.max(wank.abs()), m.quer.max(quer.abs()));
            let n = self.p.bau.n();
            m.frei += u32::from(self.p.ketten.iter().any(|k| k.rollen[..n].iter().all(|r| !r.traegt)));
            m.liegt |= wank.abs() > 55.0;
            let v = self.tempo();
            (m.zug, m.radius) = (0.9 * m.zug + 0.1 * (v * dreht).abs(), if dreht.abs() > 1e-3 { v.abs() / dreht.abs() } else { 0.0 });
        }
        m
    }

    /// straight on at this speed until all that lies on the way is behind it (or a minute is over)
    pub fn hinueber(&mut self, v: f64) -> Mess {
        let mut m = Mess::default();
        let mut n = 0;
        while self.lage().pos.z > -230.0 && n < 7200 && !m.liegt {
            m = m.und(self.fahren(1, Some(v), &Befehl::default()));
            n += 1;
        }
        m
    }

    /// up to a speed on a straight -> whether it got there
    pub fn auf(&mut self, soll: f64) -> bool {
        let mut n = 0;
        while self.tempo() < soll - 0.3 && n < 60 * 60 {
            self.tick(&Befehl { vor: 1.0, ..Befehl::default() });
            n += 1;
        }
        self.fahren(30, Some(soll), &Befehl::default());
        self.tempo() > 0.95 * soll - 0.4
    }
}

/// those that drive on wheels by themselves
pub fn auf_raedern(bau: &[Arc<Bauart>]) -> Vec<Arc<Bauart>> {
    bau.iter().filter(|b| b.antrieb == Antrieb::Rad && b.gezogen.is_none() && !b.art.boot()).cloned().collect()
}

pub fn tempi(b: &Bauart) -> Vec<f64> {
    let mut v: Vec<f64> = [6.0, 30.0, 60.0, 90.0].into_iter().map(|k| k / 3.6).filter(|k| *k < b.w.vor - 0.8).collect();
    v.push(b.w.vor - 0.5);
    v
}

pub fn tabelle(bau: &[Arc<Bauart>], nur: Option<Art>, aus: &mut dyn FnMut(String)) {
    for b in auf_raedern(bau).iter().filter(|b| nur.is_none_or(|a| a == b.art)) {
        let g = b.w.vor;
        aus(format!("## {} ({:.2} t, Spur {:.2} m, Radstand {:.2} m, höchstens {:.0} km/h)", b.art.name(), b.w.masse / 1000.0, 2.0 * b.spur_je[0], b.radstand(), g * 3.6));
        aus(String::from("| Lauf | km/h | Wanken ° | Schräglauf hinten ° | Querzug m/s² | Radius m | Seite in der Luft s | kippt | danach: Schräglauf °, Drehung °/s |"));
        for v in tempi(b) {
            for (name, seite) in [("voll", 1.0), ("halb", 0.5)] {
                let mut w = Wagen::eben(b);
                let da = w.auf(v);
                let m = w.fahren(240, Some(v), &Befehl { seite, ..Befehl::default() });
                let ende = w.tempo();
                w.fahren(90, Some(v), &Befehl::default());
                let (_, q, d) = w.stand();
                aus(format!("| Kurve {name}{} | {:.0} ({:.0}) | {:.1} | {:.1} | {:.1} | {:.1} | {:.2} | {} | {:.1}, {:.1} |", if da { "" } else { "!" }, v * 3.6, ende * 3.6, m.wank, m.quer, m.zug, m.radius, m.frei as f64 * DT, if m.liegt { "JA" } else { "nein" }, q, d / GRAD));
            }
            for takt in [36, 60] {
                let mut w = Wagen::eben(b);
                w.auf(v);
                let mut m = Mess::default();
                for k in 0..8 {
                    let x = w.fahren(takt, Some(v), &Befehl { seite: if k % 2 == 0 { 1.0 } else { -1.0 }, ..Befehl::default() });
                    m = m.und(x);
                }
                let ende = w.tempo();
                w.fahren(90, Some(v), &Befehl::default());
                let (_, q, d) = w.stand();
                aus(format!("| Slalom {:.1} s | {:.0} ({:.0}) | {:.1} | {:.1} | | | {:.2} | {} | {:.1}, {:.1} |", takt as f64 * DT, v * 3.6, ende * 3.6, m.wank, m.quer, m.frei as f64 * DT, if m.liegt { "JA" } else { "nein" }, q, d / GRAD));
            }
            for (name, hand) in [("Bremse in der Kurve", false), ("Handbremse in der Kurve", true), ("Bremse geradeaus", false)] {
                let mut w = Wagen::eben(b);
                w.auf(v);
                let seite = if name == "Bremse geradeaus" { 0.0 } else { 1.0 };
                w.fahren(60, Some(v), &Befehl { seite, ..Befehl::default() });
                let von = w.lage().pos;
                let mut m = Mess::default();
                let mut n = 0;
                while w.tempo() > 0.2 && n < 900 && !m.liegt {
                    let x = w.fahren(1, None, &Befehl { seite, vor: if hand { 0.0 } else { -1.0 }, bremse: hand, ..Befehl::default() });
                    m = m.und(x);
                    n += 1;
                }
                aus(format!("| {name} | {:.0} | {:.1} | {:.1} | | Weg {:.1} | {:.2} | {} | {:.1} s |", v * 3.6, m.wank, m.quer, (w.lage().pos - von).length(), m.frei as f64 * DT, if m.liegt { "JA" } else { "nein" }, n as f64 * DT));
            }
        }
        for v in tempi(b).into_iter().filter(|v| *v > 8.0) {
            let mut w = Wagen::eben(b);
            w.auf(v);
            let m = w.fahren(36, None, &Befehl { seite: 1.0, bremse: true, ..Befehl::default() });
            let n = w.fahren(150, Some(w.tempo().max(3.0)), &Befehl::default());
            let (_, q, d) = w.stand();
            aus(format!("| Handbremse kurz, dann losgelassen | {:.0} ({:.0}) | {:.1} | {:.1} | | | {:.2} | {} | {:.1}, {:.1} |", v * 3.6, w.tempo() * 3.6, m.wank.max(n.wank), m.quer.max(n.quer), (m.frei + n.frei) as f64 * DT, if m.liegt || n.liegt { "JA" } else { "nein" }, q, d / GRAD));
        }
        let mut w = Wagen::eben(b);
        let m = w.fahren(480, None, &Befehl { vor: 1.0, seite: 1.0, ..Befehl::default() });
        aus(format!("| Anfahren voll eingeschlagen | {:.0} | {:.1} | {:.1} | {:.1} | {:.1} | {:.2} | {} | |", w.tempo() * 3.6, m.wank, m.quer, m.zug, m.radius, m.frei as f64 * DT, if m.liegt { "JA" } else { "nein" }));
        for grad in [12.0, 20.0, 28.0, 36.0] {
            let mut w = am_hang(b, grad);
            let von = w.lage().pos;
            let m = w.fahren(300, Some(5.0), &Befehl::default());
            let l = w.lage().pos;
            aus(format!("| quer am Hang {grad:.0}° | {:.0} | {:.1} | {:.1} | | {:.1} m ab nach {:.0} m | {:.2} | {} | |", w.tempo() * 3.6, m.wank, m.quer, von.y - l.y, (l - von).length(), m.frei as f64 * DT, if m.liegt { "JA" } else { "nein" }));
        }
        for (name, art) in GRUND {
            for v in [6.0f64, 12.0, 20.0] {
                let mut w = Wagen::neu(b, 20.0 * v, |s| grund(s, art));
                w.auf(v.min(b.w.vor - 0.5));
                let m = w.hinueber(v.min(b.w.vor - 0.5));
                aus(format!("| {name} | {:.0} | {:.1} | {:.1} | | | {:.2} | {} | |", v * 3.6, m.wank, m.quer, m.frei as f64 * DT, if m.liegt { "JA" } else { "nein" }));
            }
        }
    }
}

/// a drive over the training area
#[derive(Clone, Copy, Debug, Default)]
pub struct Fahrt {
    pub m: Mess,
    /// ticks its tail slid more than 20 degrees; how fast it was at most (m/s); how far it came
    pub rutscht: u32,
    pub schnell: f64,
    pub weg: f64,
    pub ticks: u32,
    /// how fast it was in the last seconds (m/s)
    pub eben: f64,
}

/// the training area with its buildings, as the game has it, its trees left out
pub struct Heide {
    sim: Simulation,
    g: Arc<Gelaende>,
}

/// where the drives begin: the park's concrete, tracks, heath, the driving ground
pub const STARTS: [([f64; 2], f64); 8] = [([-150.0, 800.0], -1.2), ([60.0, 640.0], 0.0), ([-300.0, 420.0], 0.7), ([240.0, 300.0], -0.6), ([-80.0, 60.0], 2.2), ([420.0, -160.0], 0.4), ([-420.0, -380.0], -2.0), ([160.0, -640.0], 1.5)];

impl Heide {
    pub fn neu() -> Result<Heide, String> {
        let g = Arc::new(Gelaende::neu());
        let mut sim = Simulation::new();
        let _ = g.koerper(&mut sim, &Kollision::eingebaut()?);
        Ok(Heide { sim, g })
    }

    /// `sek` seconds from one of the STARTS with W held and the keys at random
    pub fn fahrt(&mut self, b: &Arc<Bauart>, k: usize, sek: f64, zu: &mut dyn FnMut(&Wagen, &Gelaende, &Fahrt)) -> Fahrt {
        let ([x, z], gier) = STARTS[k];
        let [x, z] = self.g.freier_platz(x, z);
        let mut dinge = game::World::new();
        let p = Panzer::neu(&mut self.sim, &mut dinge, b, 0, self.g.ort(x, z) + Vec3::new(0.0, 0.05, 0.0), gier);
        let koerper = p.koerper;
        let mut w = Wagen { sim: core::mem::take(&mut self.sim), dinge, p };
        w.fahren(60, None, &Befehl { bremse: true, ..Befehl::default() });
        let mut f = Fahrt::default();
        // (the hand: every third of a second to a second and a half another key)
        let mut wurf = 0x9e37_79b9_7f4a_7c15u64 ^ (k as u64 * 7919);
        let mut zahl = |n: u64| {
            wurf = wurf.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (wurf >> 33) % n
        };
        let (mut taste, mut noch) = (Befehl::default(), 0);
        while (f.ticks as f64) < sek * 60.0 {
            if noch == 0 {
                noch = 20 + zahl(70) as u32;
                taste = Befehl { vor: if zahl(8) == 0 { -1.0 } else { 1.0 }, seite: [-1.0, 0.0, 0.0, 1.0][zahl(4) as usize], ..Befehl::default() };
                if w.tempo() < 3.0 {
                    taste.vor = 1.0;
                }
            }
            noch -= 1;
            let von = w.lage().pos;
            // (away from the edge, no further where a building stands)
            if von.x.abs().max(von.z.abs()) > 1180.0 || self.g.bauten.iter().any(|b| (b.ort.x - von.x).abs() < 16.0 && (b.ort.z - von.z).abs() < 16.0) {
                break;
            }
            game2_core::fahrwerk::am_boden(&mut w.p, &self.g, von);
            let m = w.fahren(1, None, &taste);
            f.rutscht += u32::from(m.quer > 20.0);
            f.m = f.m.und(m);
            f.weg += (w.lage().pos - von).length();
            f.schnell = f.schnell.max(w.tempo());
            f.eben = w.tempo().abs().max(f.eben - 4.0 * DT);
            f.ticks += 1;
            zu(&w, &self.g, &f);
            if f.m.liegt {
                break;
            }
        }
        self.sim = w.sim;
        self.sim.remove(koerper);
        f
    }
}

/// --fahrwerk NAME|alle: the table and the heath of one of them, of all
pub fn messen(name: &str) -> i32 {
    let mut bau = match Bauart::alle() {
        Ok(b) => b,
        Err(e) => {
            crate::out(&format!("game2: {e}\n"));
            return 1;
        }
    };
    let nur = Art::ALLE.into_iter().find(|a| a.datei() == name);
    // (other data for it than those built in: to tune them without a build each time)
    if let (Some(datei), Some(art)) = (crate::arg("--masse"), nur) {
        let neu = plat::read_file(&datei).ok_or_else(|| format!("{datei} ist nicht zu lesen")).and_then(|b| Bauart::aus(art, &String::from_utf8_lossy(&b), art.texte()[1]));
        match neu {
            Ok(b) => bau.iter_mut().filter(|x| x.art == art).for_each(|x| *x = Arc::new(b.clone())),
            Err(e) => {
                crate::out(&format!("game2: {e}\n"));
                return 1;
            }
        }
    }
    if name != "alle" && !auf_raedern(&bau).iter().any(|b| Some(b.art) == nur) {
        crate::out(&format!("game2: {name}: kein Fahrzeug auf Rädern (alle oder {})\n", auf_raedern(&bau).iter().map(|b| b.art.datei()).collect::<Vec<_>>().join(", ")));
        return 2;
    }
    let mut zeile = |s: String| crate::out(&format!("{s}\n"));
    tabelle(&bau, nur, &mut zeile);
    match heide(&bau, nur, 45.0, &mut zeile) {
        Ok(()) => 0,
        Err(e) => {
            crate::out(&format!("game2: {e}\n"));
            1
        }
    }
}

pub fn heide(bau: &[Arc<Bauart>], nur: Option<Art>, sek: f64, aus: &mut dyn FnMut(String)) -> Result<(), String> {
    let mut h = Heide::neu()?;
    let name_zeigen = nur.is_some();
    aus(String::from("| Fahrzeug | Fahrten | km | höchstens km/h | umgekippt | Wanken ° | Schräglauf hinten ° | davon über 20° s | Seite in der Luft s |"));
    for b in auf_raedern(bau).iter().filter(|b| nur.is_none_or(|a| a == b.art)) {
        let mut alle = Fahrt::default();
        let (mut kippt, mut wo) = (0, String::new());
        for k in 0..STARTS.len() {
            // (where its tail slid the longest without a stop, how fast it was as it began)
            let (mut jetzt, mut lang) = ((0u32, Vec3::ZERO, 0.0f64), (0u32, Vec3::ZERO, 0.0f64));
            let (mut alt, mut tempo) = (0u32, 0.0f64);
            let f = h.fahrt(b, k, sek, &mut |w, _, f| {
                if f.rutscht == alt {
                    jetzt.0 = 0;
                } else if jetzt.0 == 0 {
                    jetzt = (1, w.lage().pos, tempo);
                } else {
                    jetzt.0 += 1;
                }
                if jetzt.0 > lang.0 {
                    lang = jetzt;
                }
                (alt, tempo) = (f.rutscht, w.tempo());
            });
            if name_zeigen {
                aus(format!("Fahrt {k}: hinten {:.1} von {:.0} s weggerutscht, am längsten {:.1} s ab ({:.0}, {:.0}) aus {:.0} km/h; bis {:.0} Grad geneigt", f.rutscht as f64 * DT, f.ticks as f64 * DT,
                    lang.0 as f64 * DT, lang.1.x, lang.1.z, lang.2 * 3.6, f.m.wank));
            }
            if f.m.liegt {
                kippt += 1;
                wo.push_str(&format!(" {k}@{:.0}s", f.ticks as f64 * DT));
            }
            alle = Fahrt { m: alle.m.und(f.m), rutscht: alle.rutscht + f.rutscht, schnell: alle.schnell.max(f.schnell), weg: alle.weg + f.weg, ticks: alle.ticks + f.ticks, eben: 0.0 };
        }
        aus(format!("| {} | {} | {:.1} | {:.0} | {kippt}{wo} | {:.1} | {:.1} | {:.1} | {:.1} |", b.art.name(), STARTS.len(), alle.weg / 1000.0, alle.schnell * 3.6, alle.m.wank, alle.m.quer, alle.rutscht as f64 * DT, alle.m.frei as f64 * DT));
    }
    Ok(())
}

pub const GRUND: [(&str, u8); 4] = [("Bordstein schräg", 0), ("Wurzeln", 1), ("Graben schräg", 2), ("Kraterrand einseitig", 3)];

/// a plain with something every few metres on the way (-z) from 60 m on
pub fn grund(sim: &mut Simulation, art: u8) {
    if art != 2 {
        flaeche(sim);
    }
    let klotz = |sim: &mut Simulation, half: Vec3, ort: Vec3, q: Quat| {
        let _ = sim.add(RigidBody::fixed(Shape::cuboid(half), Iso::new(ort, q)).with_layers(welt::EBENE_WELT, u32::MAX));
    };
    let schraeg = Quat::from_axis_angle(Vec3::Y, 30.0 * GRAD);
    match art {
        // (a kerb of 15 cm across the way, turned by 30 degrees, down again behind it)
        0 => {
            for k in 0..12 {
                klotz(sim, Vec3::new(60.0, 0.15, 3.0), Vec3::new(0.0, 0.0, -90.0 - 25.0 * k as f64), schraeg);
            }
        }
        // (roots of 10 cm: rounded, now on one side, now on the other)
        1 => {
            for k in 0..60 {
                let x = if k % 2 == 0 { 1.3 } else { -1.3 };
                let r = RigidBody::fixed(Shape::capsule(1.3, 0.10), Iso::new(Vec3::new(x, 0.0, -70.0 - 3.1 * k as f64), Quat::from_axis_angle(Vec3::Z, 90.0 * GRAD)));
                let _ = sim.add(r.with_layers(welt::EBENE_WELT, u32::MAX));
            }
        }
        // (a ditch 1.2 m wide and 35 cm deep with sloping sides, across the way at 30 degrees)
        2 => {
            klotz(sim, Vec3::new(4000.0, 0.5, 4000.0), Vec3::new(0.0, -0.85, 0.0), Quat::IDENTITY);
            let n = schraeg.rotate(Vec3::new(0.0, 0.0, 1.0));
            // (the land before and behind it; its edges break at 40 degrees)
            klotz(sim, Vec3::new(3000.0, 0.175, 2000.0), n * (2000.0 - 90.0 + 0.6) + Vec3::new(0.0, -0.175, 0.0), schraeg);
            klotz(sim, Vec3::new(3000.0, 0.175, 2000.0), n * (-2000.0 - 90.0 - 0.6) + Vec3::new(0.0, -0.175, 0.0), schraeg);
            for v in [1.0, -1.0] {
                let q = schraeg.mul(Quat::from_axis_angle(Vec3::X, v * 40.0 * GRAD));
                klotz(sim, Vec3::new(3000.0, 0.10, 0.45), n * (-90.0 + v * 0.50) + Vec3::new(0.0, -0.30, 0.0), q);
            }
        }
        // (rims of 30 cm under the wheels of one side, gentle ramps to both ends)
        _ => {
            for k in 0..10 {
                let z = -90.0 - 28.0 * k as f64;
                let x = if k % 2 == 0 { 1.2 } else { -1.2 };
                for v in [1.0, -1.0] {
                    klotz(sim, Vec3::new(1.0, 0.15, 1.2), Vec3::new(x, -0.135, z + v * 1.1), Quat::from_axis_angle(Vec3::X, v * 14.0 * GRAD));
                }
            }
        }
    }
}

/// across a slope of so many degrees, settled at its height
fn am_hang(b: &Arc<Bauart>, grad: f64) -> Wagen {
    let q = Quat::from_axis_angle(Vec3::Z, grad * GRAD);
    let mut sim = Simulation::new();
    let _ = sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(400.0, 1.0, 400.0)), Iso::new(q.rotate(Vec3::new(0.0, -1.0, 0.0)), q)).with_layers(welt::EBENE_WELT, u32::MAX));
    let mut dinge = game::World::new();
    let p = Panzer::neu(&mut sim, &mut dinge, b, 0, Vec3::ZERO, 0.0);
    let l = Iso::new(Vec3::ZERO, q.mul(game2_core::panzer::lage_von(Vec3::ZERO, 0.0).rot));
    sim.set_iso(p.koerper, Iso::new(l.transform_point(b.mitte), l.rot));
    let mut w = Wagen { sim, dinge, p };
    w.fahren(60, None, &Befehl { bremse: true, ..Befehl::default() });
    w
}

// ---- the test

/// what no key does to one of them on even ground: how far it leans, how far its tail slides
const WANKT: f64 = 5.0;
const SCHLEUDERT: f64 = 9.0;

/// rear wheels that steer against the front ones only at a walk: there they do, fast they stand straight, and back at a walk they do again
fn gegenlenken(c: &mut Ctx, b: &Arc<Bauart>) {
    let mut w = Wagen::eben(b);
    let hinten = |w: &Wagen| b.rad_lenkt(b.n() - 1, w.p.lenk, w.p.lenk_gegen) / GRAD;
    let n = b.art.name();
    for (was, v, gerade) in [("im Schritt", 1.6, false), ("mit 45 km/h", 12.5, true), ("wieder im Schritt", 1.6, false)] {
        w.fahren(60 * 8, Some(v), &Befehl { vor: 1.0, ..Befehl::default() });
        w.fahren(60 * 2, Some(v), &Befehl { vor: 1.0, seite: -1.0, ..Befehl::default() });
        let (vorn, hinten) = (w.p.lenk / GRAD, hinten(&w));
        c.check(vorn > 1.0 && if gerade { hinten.abs() < 0.01 } else { hinten < -5.0 }, || format!("{n} {was}: vorn {vorn:.1} Grad, hinten {hinten:.1}"));
    }
}

/// it neither fell nor lifted a side, nor did its tail come round
fn ruhig(c: &mut Ctx, was: &dyn Fn() -> String, m: &Mess) {
    c.check(!m.liegt, || format!("{}: kippt um", was()));
    c.check(m.frei == 0, || format!("{}: eine Seite {:.2} s in der Luft", was(), m.frei as f64 * DT));
    c.check(m.wank < WANKT, || format!("{}: wankt {:.1} Grad", was(), m.wank));
    c.check(m.quer < SCHLEUDERT, || format!("{}: hinten {:.1} Grad weggerutscht", was(), m.quer));
}

pub fn run(c: &mut Ctx) {
    let bau = match Bauart::alle() {
        Ok(b) => b,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    let alle = auf_raedern(&bau);
    c.check(alle.len() >= 11, || format!("nur {} Radfahrzeuge", alle.len()));
    for b in &alle {
        ebene(c, b);
        grund_und_hang(c, b);
    }
    let gegen = alle.iter().filter(|b| b.gegen_bis.is_some());
    c.check(gegen.clone().count() >= 2, || format!("nur {} mit GEGEN_BIS", gegen.clone().count()));
    for b in gegen {
        gegenlenken(c, b);
    }
    let quick = c.quick;
    let mut feld = || -> Result<(), String> {
        let mut h = Heide::neu()?;
        for b in alle.iter().filter(|b| !quick || b.art == Art::Jeep) {
            let mut f = Fahrt::default();
            let mut kippt = 0;
            for k in 0..STARTS.len() {
                let x = h.fahrt(b, k, if b.art == Art::Jeep { 45.0 } else { 30.0 }, &mut |_, _, _| {});
                // (at more than 80 km/h through a shell crater it may be thrown over, once in these drives; slower never)
                c.check(!x.m.liegt || x.eben > 80.0 / 3.6, || format!("{}: kippt auf der Heide mit {:.0} km/h um (Fahrt {k}, nach {:.0} s)", b.art.name(), x.eben * 3.6, x.ticks as f64 * DT));
                kippt += u32::from(x.m.liegt);
                f = Fahrt { m: f.m.und(x.m), rutscht: f.rutscht + x.rutscht, schnell: f.schnell.max(x.schnell), weg: f.weg + x.weg, ticks: f.ticks + x.ticks, eben: 0.0 };
            }
            c.check(kippt <= 1, || format!("{}: kippt auf der Heide in {kippt} von {} Fahrten um", b.art.name(), STARTS.len()));
            // (over banks and craters with the throttle down it may slide now and then)
            c.check((f.rutscht as f64) < 0.02 * f.ticks as f64, || format!("{}: rutscht auf der Heide {:.1} von {:.0} s", b.art.name(), f.rutscht as f64 * DT, f.ticks as f64 * DT));
            c.note(&format!("{} auf der Heide: {:.1} km, bis {:.0} km/h, {:.0} Grad geneigt, hinten {:.1} s weggerutscht", b.art.name(), f.weg / 1000.0, f.schnell * 3.6, f.m.wank, f.rutscht as f64 * DT));
        }
        Ok(())
    };
    if let Err(e) = feld() {
        c.check(false, || e);
    }
}

/// bends, slalom, braking, starting off with the steering held
fn ebene(c: &mut Ctx, b: &Arc<Bauart>) {
    let name = b.art.name();
    let mut schlimm = Mess::default();
    for v in tempi(b) {
        let km = v * 3.6;
        for (art, seite) in [("voll", 1.0), ("halb", 0.5)] {
            let mut w = Wagen::eben(b);
            c.check(w.auf(v), || format!("{name}: kommt nicht auf {km:.0} km/h"));
            let m = w.fahren(240, Some(v), &Befehl { seite, ..Befehl::default() });
            ruhig(c, &|| format!("{name}, {art} eingeschlagen bei {km:.0} km/h"), &m);
            // (the keys let go it runs straight on by itself)
            w.fahren(90, Some(v), &Befehl::default());
            let (_, quer, dreht) = w.stand();
            c.check(quer.abs() < 1.0 && (dreht / GRAD).abs() < 1.5, || format!("{name}: fängt sich nach der Kurve bei {km:.0} km/h nicht: {quer:.1} Grad quer, {:.1} Grad/s", dreht / GRAD));
            schlimm = schlimm.und(m);
        }
        for takt in [36, 60] {
            let mut w = Wagen::eben(b);
            w.auf(v);
            let mut m = Mess::default();
            for k in 0..8 {
                m = m.und(w.fahren(takt, Some(v), &Befehl { seite: if k % 2 == 0 { 1.0 } else { -1.0 }, ..Befehl::default() }));
            }
            ruhig(c, &|| format!("{name}, Slalom alle {:.1} s bei {km:.0} km/h", takt as f64 * DT), &m);
            schlimm = schlimm.und(m);
        }
        // (the brake in a bend; the handbrake may bring its tail round, over it does not fall)
        for hand in [false, true] {
            let mut w = Wagen::eben(b);
            w.auf(v);
            w.fahren(60, Some(v), &Befehl { seite: 1.0, ..Befehl::default() });
            let (von, vv) = (w.lage().pos, w.tempo());
            let mut m = Mess::default();
            let mut n = 0;
            while w.tempo().abs() > 0.2 && n < 900 {
                m = m.und(w.fahren(1, None, &Befehl { seite: 1.0, vor: if hand { 0.0 } else { -1.0 }, bremse: hand, ..Befehl::default() }));
                n += 1;
            }
            if hand {
                c.check(!m.liegt && m.frei == 0, || format!("{name}: mit der Handbremse in der Kurve bei {km:.0} km/h: Seite {:.2} s in der Luft", m.frei as f64 * DT));
                if b.art == Art::Jeep && v > 12.0 {
                    c.check(m.quer > 25.0, || format!("{name}: mit Absicht rutscht er nicht: {:.1} Grad bei {km:.0} km/h", m.quer));
                }
            } else {
                ruhig(c, &|| format!("{name}, Bremse in der Kurve bei {km:.0} km/h"), &m);
                let (weg, darf) = ((w.lage().pos - von).length(), vv * vv / if b.gabel.is_some() { 6.0 } else { 11.0 } + 0.4 * vv + 0.5);
                c.check(weg < darf, || format!("{name}: bremst aus {km:.0} km/h in {weg:.1} m, höchstens {darf:.1}"));
            }
        }
    }
    let mut w = Wagen::eben(b);
    let m = w.fahren(480, None, &Befehl { vor: 1.0, seite: 1.0, ..Befehl::default() });
    ruhig(c, &|| format!("{name}, Anfahren mit vollem Einschlag"), &m);
    rueckwaerts(c, b);
    // the steering: from one tick to the next never a jerk, full not before a quarter of a second
    let mut w = Wagen::eben(b);
    let v = 0.7 * b.w.vor;
    w.auf(v);
    let (mut alt, mut sprung, mut bis) = (w.p.lenk, 0.0f64, 0);
    let ganz = {
        let mut x = Wagen::eben(b);
        x.auf(v);
        x.fahren(120, Some(v), &Befehl { seite: 1.0, ..Befehl::default() });
        x.p.lenk
    };
    for k in 0..120 {
        w.fahren(1, Some(v), &Befehl { seite: 1.0, ..Befehl::default() });
        sprung = sprung.max((w.p.lenk - alt).abs());
        alt = w.p.lenk;
        if bis == 0 && (alt / ganz) > 0.9 {
            bis = k;
        }
    }
    c.check(sprung < 0.08 * ganz.abs() && bis >= 16, || format!("{name}: die Lenkung zuckt: {:.0} % in einem Tick, voll nach {:.2} s", 100.0 * sprung / ganz.abs(), bis as f64 * DT));
    c.note(&format!("{name} auf der Ebene: höchstens {:.1} Grad gewankt, {:.1} Grad quer", schlimm.wank, schlimm.quer));
}

/// backing up: the steered wheels run behind there, and what runs behind and gives way first comes round
fn rueckwaerts(c: &mut Ctx, b: &Arc<Bauart>) {
    let name = b.art.name();
    let zurueck = |seite: f64| Befehl { vor: -1.0, seite, ..Befehl::default() };
    for (was, voraus, takt) in [("aus dem Stand", 0u32, 240u32), ("bei vollem Tempo", 240, 240), ("hin und her", 240, 48)] {
        let mut w = Wagen::eben(b);
        w.fahren(voraus, None, &zurueck(0.0));
        let g0 = w.lage().rot.rotate(Vec3::Z);
        let (mut m, mut dreht) = (Mess::default(), 0.0f64);
        for k in 0..240 {
            m = m.und(w.fahren(1, None, &zurueck(if k / takt % 2 == 0 { 1.0 } else { -1.0 })));
            dreht = dreht.max(w.stand().2.abs() / GRAD);
        }
        ruhig(c, &|| format!("{name}, rückwärts {was} mit vollem Einschlag"), &m);
        c.check(dreht < 75.0, || format!("{name}, rückwärts {was}: dreht sich mit {dreht:.0} Grad/s"));
        // (D backing up: its front comes round to the left, +x)
        if takt == 240 {
            let g = w.lage().rot.rotate(Vec3::Z);
            c.check(atan2(g0.cross(g).y, g0.dot(g)) > 30.0 * GRAD, || format!("{name}, rückwärts {was}: die Front kommt nicht nach links herum"));
        }
    }
    // (out of the drive ahead into backing up, the steering held all the way)
    let mut w = Wagen::eben(b);
    w.auf(8.0f64.min(b.w.vor - 0.5));
    let m = w.fahren(420, None, &zurueck(1.0));
    ruhig(c, &|| format!("{name}, aus der Fahrt in den Rückwärtsgang mit vollem Einschlag"), &m);
}

/// a kerb, roots, a ditch, a crater's rim; across slopes: a gentle one holds it, off a very steep one it falls
fn grund_und_hang(c: &mut Ctx, b: &Arc<Bauart>) {
    let name = b.art.name();
    for (was, art) in GRUND {
        for v in [6.0f64, 12.0, 20.0] {
            let v = v.min(b.w.vor - 0.5);
            let mut w = Wagen::neu(b, 20.0 * v, |s| grund(s, art));
            w.auf(v);
            let m = w.hinueber(v);
            c.check(!m.liegt && m.quer < 15.0 && w.lage().pos.z < -200.0, || format!("{name}, {was} mit {:.0} km/h: {:.1} Grad geneigt, {:.1} Grad quer, bis {:.0} m", v * 3.6, m.wank, m.quer, -w.lage().pos.z));
        }
    }
    let mut w = am_hang(b, 20.0);
    let von = w.lage().pos.y;
    let m = w.fahren(300, Some(5.0), &Befehl::default());
    c.check(!m.liegt && (w.lage().pos.y - von).abs() < 1.0, || format!("{name}: quer an 20 Grad {:.1} m ab, {:.0} Grad geneigt", von - w.lage().pos.y, m.wank));
    let mut w = am_hang(b, 55.0);
    let m = w.fahren(240, None, &Befehl { bremse: true, ..Befehl::default() });
    c.check(m.liegt, || format!("{name}: an 55 Grad fällt er nicht um ({:.0} Grad)", m.wank));
}

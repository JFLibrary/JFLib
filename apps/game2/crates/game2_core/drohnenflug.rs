// drohnenflug -- (Munster) the small drones fly: a game rule of its own, plain on purpose (no wing, no propeller is worked out).  The player
// stands at the stand with its hand control, sees what its camera sees, and can be found there; E gives the control back.
//
//   ARTEN      the ten kinds: the eight that come in a box (drohnenkiste.rs, in the same order), LUNA and TB2 on the airfield
//   Modell     what a drone's own data say (content/fahrzeuge/NAME_masse.jfs): where it rests on its stand, its joints, its lens
//   Geraet     one drone with its stand: how it stands or flies, its battery, its signal, its camera
//   Form       Schwebt  stands in the air, its camera's head turns and zooms; it stops before what is in its way
//              Wendig   (the FPV drone) fast, it flies where its camera looks; it stops before nothing: what it runs into goes up
//              Flaeche  circles by itself about a place; the player leads the camera and sets the place anew (the left button)
//              Bahn     the same, from the runway and back to it
//   impl Spiel drohnen_einrichten, drohnen_tick (before the figure walks: its keys), drohnen_danach (after the shells: who was hit, what its
//              camera made out), drohne_benutzen (E at a stand)
//
// Two of them carry a warhead (`Flugart::spreng`): the FPV drone and the Lancet-3 are kamikaze drones.  Where one meets something, on the ground,
// on a vehicle, on a wall or on a tree, it goes off (Gefecht::sprengen, like a shell's blast: what stands near by is hurt, the earth gets its crater)
// and is gone.  The FPV drone dives where the camera looks; the Lancet circles, and the left button sends it down onto the place in its picture.
// A plane that is still on its way home lands without a blast (it is no longer diving; `Zustand::Landet`).  The Bayraktar TB2 is the bomber
// (`Flugart::bomben`): four bombs hang under its wings (content/fahrzeuge/bayraktar_tb2_fluegel.jfs `lasten`), the right button (pad: LB) lets one go,
// it falls from under the wing as the drone was flying (drohnenkiste.rs `Drohnen::bomben`) and goes off where it meets the ground or a vehicle.
//
// All of them look: what a camera makes out is on the map, as with the field glasses (fernglas.rs) and Pegasus (aufklaerung.rs).  They come home when
// they are told to (R), when their battery runs low and when their signal breaks: what hovers comes down onto its stand, a plane beside it, where
// one fetches it.  One that crashed or was shot down is gone: its box is empty then and is changed for a full one at the shelf, on the airfield a new
// one is put on the stand.  Everything is worked out in the fixed tick with
// physics::math: the same on every system, and nothing runs while no drone flies (a bomb that falls still falls without a drone in the air).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::camera::wrap_angle;
use game::interact::Usable;
use game::{Entity, Pose, Transform, View};
use physics::math::{atan2, clamp, cos, sin, sincos, sqrt};
use physics::{BodyId, Filter, Iso, Quat, RigidBody, Shape, Vec3};

use crate::beschuss::strahl;
use crate::daten::{Daten, Wert};
use crate::drohnenkiste::Arbeit;
use crate::flugplatz::{BAHN_X, BAHN_Z, PLATZ_Y, ROLLWEG_X, SCHWER_QUER};
use crate::gefecht::{Luftziel, ZU_FUSS};
use crate::haltung::Haltung;
use crate::munster::{Karte, HALB};
use crate::spiel::{Eingabe, Modus, Spiel, DT};
use crate::waffen::{Waffe, DROHNENBOMBE, FPV_SPRENGKOPF, LANCET_SPRENGKOPF};
use crate::welt::EBENE_LEUTE;

const GRAD: f64 = core::f64::consts::PI / 180.0;
const G: f64 = 9.81;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Schwebt,
    Wendig,
    Flaeche,
    Bahn,
}

/// how a kind flies: the game's numbers
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flugart {
    pub name: &'static str,
    /// its stand's name in masse.jfs, its model (munster_BAU)
    pub bau: &'static str,
    masse: &'static str,
    pub form: Form,
    /// m/s: the slowest, the usual, the fastest; how fast it climbs
    pub tempo: [f64; 3],
    pub steigt: f64,
    /// how far it leans in a turn (degrees), its circle's radius (m)
    pub kurve: f64,
    pub kreis: f64,
    /// its warhead (the FPV drone, the Lancet-3: a kamikaze drone): it goes off where it meets something; None: it carries none
    pub spreng: Option<Waffe>,
    /// how many bombs hang under it (the TB2: four)
    pub bomben: u8,
    /// how high it goes at first and at most (m over its stand)
    pub hoehe: [f64; 2],
    /// how long it flies (s), how far the hand control reaches (m)
    pub akku: f64,
    pub funk: f64,
    pub zoom: f64,
    /// from how near a crew notices it (m), how large it is for a shell (m)
    pub laut: f64,
    pub halb: f64,
}

impl Flugart {
    /// it stands in the air by itself, its nose goes with its camera
    pub fn schwebt(&self) -> bool {
        matches!(self.form, Form::Schwebt | Form::Wendig)
    }

    pub fn flaeche(&self) -> bool {
        matches!(self.form, Form::Flaeche | Form::Bahn)
    }
}

macro_rules! masse {
    ($n:literal) => {
        include_str!(concat!("../../content/fahrzeuge/", $n, "_masse.jfs"))
    };
}

const FLAECHE: Flugart = Flugart {
    name: "", bau: "", masse: "", form: Form::Flaeche, tempo: [12.0, 16.0, 22.0], steigt: 3.0, kurve: 32.0, kreis: 80.0, spreng: None, bomben: 0, hoehe: [90.0, 420.0], akku: 1200.0, funk: 3000.0, zoom: 12.0,
    laut: 260.0, halb: 0.7,
};

pub const ARTEN: [Flugart; 10] = [
    Flugart { name: "Mavic 3", bau: "drohne_mavic", masse: masse!("mavic_3"), form: Form::Schwebt, tempo: [0.0, 10.0, 16.0], steigt: 6.0, kurve: 22.0, kreis: 0.0, hoehe: [12.0, 400.0], akku: 900.0, funk: 2600.0, laut: 130.0, halb: 0.30, ..FLAECHE },
    Flugart { name: "FPV-Drohne", bau: "drohne_fpv", masse: masse!("fpv_drohne"), form: Form::Wendig, tempo: [0.0, 14.0, 32.0], steigt: 9.0, kurve: 38.0, kreis: 0.0, spreng: Some(FPV_SPRENGKOPF), hoehe: [12.0, 250.0], akku: 480.0, funk: 2200.0, zoom: 1.0, laut: 170.0, halb: 0.25, ..FLAECHE },
    Flugart { name: "Desert Hawk III", bau: "drohne_desert_hawk", masse: masse!("desert_hawk_iii"), kreis: 75.0, akku: 1000.0, funk: 2600.0, zoom: 10.0, laut: 200.0, halb: 0.6, ..FLAECHE },
    Flugart { name: "Leleka-100", bau: "drohne_leleka", masse: masse!("leleka_100"), tempo: [14.0, 18.0, 27.0], kreis: 95.0, hoehe: [110.0, 480.0], akku: 1500.0, funk: 3600.0, ..FLAECHE },
    Flugart { name: "RQ-20 Puma", bau: "drohne_puma", masse: masse!("rq_20_puma"), tempo: [11.0, 14.0, 21.0], kreis: 75.0, hoehe: [100.0, 420.0], akku: 1500.0, funk: 3400.0, halb: 0.9, ..FLAECHE },
    Flugart { name: "Lancet-3", bau: "drohne_lancet", masse: masse!("lancet_3"), tempo: [15.0, 19.0, 28.0], kreis: 90.0, spreng: Some(LANCET_SPRENGKOPF), hoehe: [110.0, 450.0], akku: 1200.0, funk: 3400.0, zoom: 10.0, laut: 240.0, ..FLAECHE },
    Flugart { name: "Orlan-10", bau: "drohne", masse: masse!("orlan_10"), tempo: [22.0, 27.0, 38.0], steigt: 4.0, kurve: 35.0, kreis: 150.0, hoehe: [150.0, 700.0], akku: 2400.0, funk: 5000.0, zoom: 16.0, laut: 420.0, halb: 1.0, ..FLAECHE },
    Flugart { name: "Spy'Ranger 330", bau: "drohne_spy_ranger", masse: masse!("spy_ranger_330"), tempo: [15.0, 20.0, 29.0], steigt: 3.5, kreis: 110.0, hoehe: [130.0, 550.0], akku: 1800.0, funk: 4200.0, zoom: 16.0, laut: 300.0, halb: 1.0, ..FLAECHE },
    Flugart { name: "LUNA", bau: "drohne_luna", masse: masse!("luna"), tempo: [19.0, 23.0, 32.0], steigt: 4.0, kurve: 35.0, kreis: 130.0, hoehe: [150.0, 700.0], akku: 2400.0, funk: 5000.0, zoom: 16.0, laut: 450.0, halb: 1.2, ..FLAECHE },
    Flugart { name: "Bayraktar TB2", bau: "drohne_tb2", masse: masse!("bayraktar_tb2"), form: Form::Bahn, tempo: [30.0, 38.0, 58.0], steigt: 6.0, kurve: 35.0, kreis: 330.0, bomben: 4, hoehe: [320.0, 1200.0], akku: 3600.0, funk: 9000.0, zoom: 24.0, laut: 900.0, halb: 2.6, ..FLAECHE },
];
pub const TB2: usize = 9;
/// the TB2's bomb pylons in its own frame (m): the four stores of its model, in the order they are let go (the outer ones last)
const TB2_LASTEN: [[f64; 2]; 4] = [[1.42, 0.0], [-1.42, 0.0], [2.02, 0.0], [-2.02, 0.0]];
/// how low under the wing a bomb sits (m)
const TB2_LAST_TIEFE: f64 = 0.80;
/// what others run into of it: its body, its wings, its tail (its own frame, m; the ground station beside it: content/munster/masse.jfs)
const TB2_KAESTEN: [[[f64; 3]; 2]; 3] = [[[-0.45, 0.0, -1.27], [0.45, 1.53, 3.04]], [[-6.0, 1.02, -0.5], [6.0, 1.46, 0.42]], [[-1.02, 0.85, -3.46], [1.02, 2.2, -1.27]]];

/// a joint of a drone's data
#[derive(Clone, Debug, PartialEq)]
pub struct Gelenk {
    pub name: String,
    /// what it sits on: the drone itself, its stand, or another joint
    pub an: An,
    pub ort: Vec3,
    pub achse: Vec3,
    pub von: f64,
    pub bis: f64,
    /// how it stands in the baked model (degrees)
    pub ruhe: f64,
    pub tempo: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum An {
    Rumpf,
    Start,
    Gelenk(usize),
}

/// a drone as its data say: the drone on its stand (the stand's frame, the nose along z), its joints, where its camera looks from (its own frame)
#[derive(Clone, Debug, PartialEq)]
pub struct Modell {
    pub ruht: Iso,
    pub gelenke: Vec<Gelenk>,
    pub linse: Vec3,
    /// how many loads it has of its own in the baked model, each its own piece (the TB2's four bombs: bild_drohnen.rs `wohin`)
    pub lasten: usize,
}

impl Modell {
    /// the joints that move in the air (the rest is drawn with the drone, or with its stand)
    pub fn bewegte(&self) -> impl Iterator<Item = usize> + '_ {
        const WAS: [&str; 6] = ["propeller", "kamera ", "querruder ", "rad ", "bugrad", "landeklappe "];
        self.gelenke.iter().enumerate().filter(|(_, g)| g.an != An::Start && WAS.iter().any(|w| g.name.starts_with(w))).map(|(i, _)| i)
    }

    pub fn alle() -> Result<Vec<Modell>, String> {
        (0..ARTEN.len()).map(Modell::lesen).collect()
    }

    pub fn lesen(art: usize) -> Result<Modell, String> {
        let a = &ARTEN[art];
        let d = Daten::lesen(a.masse).map_err(|e| format!("{}: {e}", a.name))?;
        let fehlt = |n: &str| format!("{}: {n} fehlt", a.name);
        let v3 = |v: [f64; 3]| Vec3::new(v[0], v[1], v[2]);
        let start = d.get("START").and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| fehlt("START"))?;
        let neigung = d.get("START_NEIGUNG").and_then(|v| v.zahl()).ok_or_else(|| fehlt("START_NEIGUNG"))?;
        let mut gelenke: Vec<Gelenk> = Vec::new();
        for g in d.get("GELENKE").and_then(|v| v.liste()).ok_or_else(|| fehlt("GELENKE"))? {
            let text = |n: &str| g.get(n).and_then(Wert::text).map(String::from).ok_or_else(|| fehlt(n));
            let zahl = |n: &str| g.get(n).and_then(Wert::zahl).ok_or_else(|| fehlt(n));
            let punkt = |n: &str| g.get(n).and_then(|v| v.zahlen::<3>()).map(v3).ok_or_else(|| fehlt(n));
            let an = match text("an")?.as_str() {
                "rumpf" => An::Rumpf,
                "start" => An::Start,
                n => An::Gelenk(gelenke.iter().position(|x| x.name == n).ok_or_else(|| fehlt(n))?),
            };
            gelenke.push(Gelenk { name: text("name")?, an, ort: punkt("ort")?, achse: punkt("achse")?.normalize_or_zero(), von: zahl("von")?, bis: zahl("bis")?, ruhe: zahl("ruhe")?, tempo: zahl("tempo")? });
        }
        // (the lens: the last joint of the camera, a little before it)
        let mut k = gelenke.iter().position(|g| g.name == "kamera neigung").ok_or_else(|| fehlt("kamera neigung"))?;
        let mut linse = gelenke[k].ort;
        while let An::Gelenk(n) = gelenke[k].an {
            linse = linse + gelenke[n].ort;
            k = n;
        }
        Ok(Modell { ruht: Iso::new(start, Quat::from_axis_angle(Vec3::X, -neigung * GRAD)), gelenke, linse, lasten: a.bomben as usize })
    }

    /// where a load `k` of the baked model is when it falls at `ort` with the way `v`: the piece's place, as `Geraet::teile` gives the
    /// drone's (the bomb piece of bayraktar_tb2_fluegel.jfs `lasten`, built in the drone's frame at rest)
    pub fn last_lage(&self, k: usize, ort: Vec3, v: Vec3) -> Iso {
        let [x, z] = TB2_LASTEN.get(k).copied().unwrap_or([0.0, 0.0]);
        let c = Vec3::new(x, TB2_LAST_TIEFE, z);
        let r = Quat::from_rotation_arc(Vec3::Z, v.normalize_or_zero());
        Iso::new(ort, r).mul(&Iso::at(-c)).mul(&umgekehrt(&self.ruht))
    }
}

/// a bomb the TB2 has dropped: it falls from under the wing as the drone was flying (no motor, no fins) and goes off where it lands
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bombe {
    pub ort: Vec3,
    pub v: Vec3,
    /// how long since it was let go (s); which of the wings' loads it was (0 .. 3: its piece in the model)
    pub seit: f64,
    pub platz: u8,
}

/// what a drone does
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zustand {
    /// on its stand, ready
    Da,
    /// (TB2) rolls along its way to the runway, by its next corner; back from it
    Rollt(usize),
    RolltHeim(usize),
    /// it leaves the stand or the ground
    Start,
    Fliegt,
    /// it goes home by itself; it comes down
    Heim,
    Landet,
    /// a plane on the ground beside its stand: somebody has to fetch it
    Liegt,
    /// (a kamikaze plane) down onto the place the player picked in its picture; what it meets goes up
    Angriff,
    /// hit, or its battery is empty
    Stuerzt,
    /// lost: broken on the ground, or gone altogether
    Wrack,
    Weg,
}

/// whose stand it is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platzart {
    /// one of the airfield's (its number among munster.rs' DROHNEN)
    Fest(usize),
    /// one that was set up out of box n (ladung.rs)
    Kiste(usize),
}

#[derive(Debug)]
pub struct Geraet {
    pub nr: u32,
    pub art: usize,
    pub platz: Platzart,
    pub stand: Iso,
    pub zustand: Zustand,
    /// seconds in this state
    pub zeit: f64,
    /// where it is, where its nose points (about y from +z), its nose up, its right wing down (radians), its way (m/s)
    pub ort: Vec3,
    pub kurs: f64,
    pub nick: f64,
    pub roll: f64,
    pub v: Vec3,
    /// seconds of battery left; how good the signal is (0 .. 1), how long it has been gone (s)
    pub akku: f64,
    pub signal: f64,
    funkloch: f64,
    /// the place it circles about, how wide, whether it turns to the left; the height it holds (over the sea)
    pub kreis: Option<([f64; 2], f64, bool)>,
    pub soll_hoehe: f64,
    /// the camera: where it looks (about y from +z, up), the place it holds, how long the hand has let it rest, how many times nearer
    pub blick: [f64; 2],
    haelt: Option<Vec3>,
    ruhig: f64,
    pub zoom: f64,
    /// what it makes out (whose vehicle, how long it looked: fernglas.rs), how far it is to what lies under the cross
    pub sieht: Vec<(usize, f64)>,
    pub weite: Option<f64>,
    /// its propellers: how fast 0 .. 1, how far round (degrees); (TB2) how far its wheels rolled (m)
    pub dreht: f64,
    pub phase: f64,
    rollt: f64,
    /// (it was turned by hand just now: which way)
    hand: Option<bool>,
    landeplatz: Option<Vec3>,
    /// (a kamikaze plane) the place it dives onto; (a bomber) how many bombs still hang under it, whether the drop key was held last tick,
    /// whether its warhead has gone off already
    angriff: Option<Vec3>,
    pub bomben: u8,
    mg_war: bool,
    gesprengt: bool,
    /// (TB2) what others run into while it is on the ground: each box and its middle
    koerper: Vec<(BodyId, Vec3)>,
    ding: Entity,
}

impl Geraet {
    pub fn art(&self) -> &'static Flugart {
        &ARTEN[self.art]
    }

    pub fn in_der_luft(&self) -> bool {
        !matches!(self.zustand, Zustand::Da | Zustand::Liegt | Zustand::Wrack | Zustand::Weg)
    }

    pub fn vorn(&self) -> Vec3 {
        let ((s, c), (sn, cn)) = (sincos(self.kurs), sincos(self.nick));
        Vec3::new(s * cn, sn, c * cn)
    }

    pub fn lage(&self) -> Iso {
        let r = Quat::from_axis_angle(Vec3::Y, self.kurs).mul(Quat::from_axis_angle(Vec3::X, -self.nick)).mul(Quat::from_axis_angle(Vec3::Z, self.roll));
        Iso::new(self.ort, r)
    }

    /// how a joint stands now (degrees); `k`: where the camera looks, from the drone itself
    fn winkel(&self, m: &Modell, g: &Gelenk, k: Vec3) -> f64 {
        let quer = |x: f64, y: f64| sqrt(x * x + y * y);
        let soll = if g.name.starts_with("propeller") {
            return g.ruhe + self.phase;
        } else if g.name.starts_with("rad ") || g.name == "bugrad" {
            return g.ruhe + voll(self.rollt / 0.17 / GRAD);
        } else if g.name.starts_with("landeklappe") {
            if self.zustand == Zustand::Landet { 25.0 } else { 0.0 }
        } else if g.name == "kamera schwenk" || g.name == "kamera rollen" {
            // (a head that turns about its height, or a nose that rolls: then the tilt goes that way)
            if g.achse.z.abs() > 0.5 { atan2(k.x, -k.y) / GRAD } else { atan2(k.x, k.z) / GRAD }
        } else if g.name == "kamera neigung" {
            match g.an {
                An::Gelenk(n) if m.gelenke[n].achse.z.abs() > 0.5 => atan2(quer(k.x, k.y), k.z) / GRAD,
                // (about an axis to the left it goes down, about one to the right up)
                _ => atan2(-k.y, quer(k.x, k.z)) / GRAD * if g.achse.x < 0.0 { -1.0 } else { 1.0 },
            }
        } else if g.name.starts_with("querruder links") {
            -14.0 * clamp(self.roll, -1.0, 1.0)
        } else if g.name.starts_with("querruder rechts") {
            14.0 * clamp(self.roll, -1.0, 1.0)
        } else {
            return g.ruhe;
        };
        clamp(soll, g.von, g.bis)
    }

    /// where its model's parts are now, as moves of the model that was made with the drone on its stand: the drone itself, then the joints that
    /// move (`Modell::bewegte`); None: it is gone
    pub fn teile(&self, m: &Modell, out: &mut Vec<Option<Iso>>) {
        let bewegte = m.bewegte();
        if self.zustand == Zustand::Weg {
            out.extend(core::iter::repeat_n(None, 1 + bewegte.count() + m.lasten));
            return;
        }
        let l = self.lage();
        let ruht = umgekehrt(&m.ruht);
        out.push(Some(l.mul(&ruht)));
        let ((s, c), (sn, cn)) = (sincos(self.blick[0]), sincos(self.blick[1]));
        let k = l.rot.inverse_rotate(Vec3::new(s * cn, sn, c * cn));
        let steht = !self.in_der_luft();
        for i in bewegte {
            let (jetzt, gebaut) = (self.gelenk(m, i, &l, k, steht), self.gelenk(m, i, &m.ruht, k, true));
            out.push(Some(jetzt.mul(&umgekehrt(&gebaut))));
        }
        // (its loads stay with the wings: one that was let go is gone)
        let weg = m.lasten as u8 - self.bomben.min(m.lasten as u8);
        for k in 0..m.lasten {
            out.push((k as u8 >= weg).then_some(l.mul(&ruht)));
        }
    }

    /// a joint's frame when the drone is at `l` (`ruhe`: as the model was made)
    fn gelenk(&self, m: &Modell, i: usize, l: &Iso, k: Vec3, ruhe: bool) -> Iso {
        let g = &m.gelenke[i];
        let auf = match g.an {
            An::Gelenk(n) => self.gelenk(m, n, l, k, ruhe),
            _ => *l,
        };
        let w = if ruhe { g.ruhe } else { self.winkel(m, g, k) };
        auf.mul(&Iso::new(g.ort, Quat::from_axis_angle(g.achse, w * GRAD)))
    }

    /// what its camera sees
    pub fn ansicht(&self, m: &Modell) -> View {
        let ((s, c), (sn, cn)) = (sincos(self.blick[0]), sincos(self.blick[1]));
        let forward = Vec3::new(s * cn, sn, c * cn);
        let mut up = Vec3::new(-s * sn, cn, -c * sn);
        if self.art().form == Form::Wendig {
            // (its camera is fixed: the picture leans with it, a little less than it does)
            let (sr, cr) = sincos(0.45 * self.roll);
            up = up * cr + Vec3::new(-c, 0.0, s) * sr;
        }
        View { eye: self.lage().transform_point(m.linse) + forward * 0.10, forward, up }
    }

    /// the vehicles of the other side its camera has made out
    pub fn erkannt(&self) -> impl Iterator<Item = usize> + '_ {
        self.sieht.iter().filter(|x| x.1 >= crate::fernglas::ERKANNT).map(|x| x.0)
    }

    /// m/s, whichever way
    pub fn schnell(&self) -> f64 {
        self.v.length()
    }

    /// a circle's radius as it flies it now: fast it needs a wider one
    pub fn radius(&self, r: f64) -> f64 {
        let (s, c) = sincos(0.8 * self.art().kurve * GRAD);
        r.max((self.v.x * self.v.x + self.v.z * self.v.z) * c / (G * s))
    }

    /// how much of its battery is left (0 .. 1)
    pub fn ladung(&self) -> f64 {
        clamp(self.akku / self.art().akku, 0.0, 1.0)
    }

    fn zu(&mut self, z: Zustand) {
        (self.zustand, self.zeit) = (z, 0.0);
    }

    /// back on its stand, whole and charged
    fn auflegen(&mut self, m: &Modell) {
        let l = self.stand.mul(&m.ruht);
        let vorn = l.rot.rotate(Vec3::Z);
        self.zu(Zustand::Da);
        (self.ort, self.kurs, self.nick, self.roll, self.v) = (l.pos, atan2(vorn.x, vorn.z), asin(vorn.y), 0.0, Vec3::ZERO);
        (self.akku, self.signal, self.funkloch, self.dreht, self.zoom) = (self.art().akku, 1.0, 0.0, 0.0, 1.0);
        (self.kreis, self.haelt, self.weite, self.hand, self.landeplatz) = (None, None, None, None, None);
        (self.angriff, self.mg_war, self.gesprengt) = (None, false, false);
        self.bomben = self.art().bomben;
        // (one that flies where it looks begins level)
        self.blick = [self.kurs, if self.art().form == Form::Wendig { 0.0 } else { -12.0 * GRAD }];
        self.sieht.clear();
    }

    /// towards a way (m/s), no faster than `a` (m/s²) lets it
    fn hin(&mut self, soll: Vec3, a: f64) {
        let d = soll - self.v;
        let l = d.length();
        self.v = if l > a * DT { self.v + d * (a * DT / l) } else { soll };
    }
}

/// what the hand control says in a tick
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Griff {
    vor: f64,
    seite: f64,
    hoch: f64,
    /// the view's turn: to the right, down
    blick: [f64; 2],
    zoom: f64,
    feuer: bool,
    /// (a bomber) the drop key, pressed just now
    bombe: bool,
    heim: bool,
}

/// the TB2's way from its stand to the runway and back: the corners (x, z)
fn rollweg(stand: Vec3) -> [[f64; 2]; 4] {
    [[ROLLWEG_X, stand.z], [ROLLWEG_X, SCHWER_QUER], [BAHN_X, SCHWER_QUER], [BAHN_X, SCHWER_QUER - 60.0]]
}
/// it rolls so fast, straight on and round a corner (m/s); its wheels carry it no longer from here on
const ROLLT: [f64; 2] = [13.0, 4.0];
const HEBT_AB: f64 = 33.0;
/// where it wants to touch (z), the line down to it (its slope), where it turns onto that line
const AUFSETZEN: f64 = 640.0;
const ANFLUG: f64 = 0.085;
const ANFLUG_AB: f64 = 2250.0;
/// how far a camera's head tilts: down, up
const NEIGT: [f64; 2] = [-88.0 * GRAD, 18.0 * GRAD];
/// how fast the picture goes when the signal breaks for good (s)
const BILD_WEG: f64 = 1.1;

/// an angle without its whole turns (no `%` on floats: the library has no fmod)
fn voll(grad: f64) -> f64 {
    grad - (grad / 360.0) as i64 as f64 * 360.0
}

fn asin(x: f64) -> f64 {
    let x = clamp(x, -1.0, 1.0);
    atan2(x, sqrt(1.0 - x * x))
}

fn umgekehrt(l: &Iso) -> Iso {
    let r = Quat::new(-l.rot.x, -l.rot.y, -l.rot.z, l.rot.w);
    Iso::new(-r.rotate(l.pos), r)
}

/// the ground's height, beyond the map's edge too
fn grund(k: &Karte, x: f64, z: f64) -> f64 {
    if k.gelaende.land.is_some() || x.abs() < HALB - 1.0 && z.abs() < HALB - 1.0 { k.hoehe(x, z) } else { crate::munster::fern(None, x, z) }
}

/// so high something stands over the ground there: the crowns of a wood, a region's houses
fn darueber(k: &Karte, x: f64, z: f64) -> f64 {
    match k.gelaende.land.filter(|_| !crate::land_boden::auf_karte(x, z)) {
        Some(l) => l.0.kronen(x as f32, z as f32).max(k.land_boden.as_ref().map_or_else(|| l.0.dach(x as f32, z as f32), |b| b.dach(x as f32, z as f32))) as f64 * 1.2,
        None if crate::munster::wald(x, z) > 0.2 => 17.0,
        None => 0.0,
    }
}

impl Spiel {
    /// the airfield's drones (after drohnenkiste.rs)
    pub fn drohnen_einrichten(&mut self) -> Result<(), String> {
        let Some(k) = self.karte.as_ref() else { return Ok(()) };
        self.drohnen.modelle = Modell::alle()?;
        let mut feste: Vec<(usize, usize, Iso)> = Vec::new();
        for (n, &(bau, _)) in crate::munster::DROHNEN.iter().enumerate() {
            let art = ARTEN.iter().position(|a| a.bau == bau).ok_or_else(|| format!("{bau}: fliegt nicht"))?;
            if let Some(b) = k.gelaende.bauten.iter().find(|b| b.art == bau) {
                feste.push((n, art, Iso::new(b.ort, Quat::from_axis_angle(Vec3::Y, b.gier))));
            }
        }
        for (n, art, stand) in feste {
            self.drohne_dazu(art, Platzart::Fest(n), stand);
        }
        Ok(())
    }

    /// a drone on a stand
    pub(crate) fn drohne_dazu(&mut self, art: usize, platz: Platzart, stand: Iso) -> u32 {
        self.drohnen.nummer += 1;
        let nr = self.drohnen.nummer;
        // (a little round the stand itself: the first of its boxes; the box it came in lies beside it and has its own)
        let [x0, y0, z0, x1, y1, z1] = self.karte.as_ref().and_then(|k| k.masse.von(ARTEN[art].bau).first().copied()).unwrap_or([-0.4, 0.0, -0.4, 0.4, 0.9, 0.4]);
        let (m, h) = (Vec3::new(0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1)), Vec3::new(0.5 * (x1 - x0) + 0.12, 0.5 * (y1 - y0) + 0.25, 0.5 * (z1 - z0) + 0.12));
        let ding = self.dinge.spawn_with((Pose::new(Transform::new(stand.pos, stand.rot)), Usable::boxed(m, h, "Drohne starten", &format!("drohne:{nr}")).with_reach(2.8)));
        let mut g = Geraet {
            nr, art, platz, stand, zustand: Zustand::Da, zeit: 0.0, ort: stand.pos, kurs: 0.0, nick: 0.0, roll: 0.0, v: Vec3::ZERO, akku: 0.0, signal: 1.0, funkloch: 0.0, kreis: None, soll_hoehe: 0.0,
            blick: [0.0; 2], haelt: None, ruhig: 0.0, zoom: 1.0, sieht: Vec::new(), weite: None, dreht: 0.0, phase: 0.0, rollt: 0.0, hand: None, landeplatz: None, angriff: None, bomben: 0, mg_war: false, gesprengt: false, koerper: Vec::new(), ding,
        };
        if art == TB2 {
            for [a, b] in TB2_KAESTEN {
                let [a, b] = [a, b].map(|v| Vec3::new(v[0], v[1], v[2]));
                let (h, o) = ((b - a) * 0.5, (a + b) * 0.5);
                let k = RigidBody::kinematic(Shape::cuboid(h), stand.mul(&Iso::at(o))).with_layers(crate::welt::EBENE_AUTO, u32::MAX);
                g.koerper.extend(self.sim.add(k).ok().map(|k| (k, o)));
            }
        }
        g.auflegen(&self.drohnen.modelle[art]);
        self.drohnen.geraete.push(g);
        nr
    }

    /// its stand is packed: the drone goes with it.  false: it is still in the air
    pub(crate) fn drohne_weg(&mut self, platz: Platzart) -> bool {
        let Some(i) = self.drohnen.geraete.iter().position(|g| g.platz == platz) else { return true };
        if self.drohnen.geraete[i].in_der_luft() {
            return false;
        }
        let g = self.drohnen.geraete.remove(i);
        self.dinge.despawn(g.ding);
        true
    }

    /// all of them on their stands again
    pub(crate) fn drohnen_neu(&mut self) {
        self.drohne_loslassen();
        self.drohnen.leer.clear();
        self.drohnen.bomben.clear();
        let mut alle = core::mem::take(&mut self.drohnen.geraete);
        for g in alle.iter_mut() {
            g.auflegen(&self.drohnen.modelle[g.art]);
        }
        self.drohnen.geraete = alle;
    }

    /// the drone whose hand control the player holds
    pub fn gesteuerte(&self) -> Option<&Geraet> {
        let nr = self.drohnen.steuert?;
        self.drohnen.geraete.iter().find(|g| g.nr == nr)
    }

    /// what its camera shows him
    pub(crate) fn drohnen_ansicht(&self) -> Option<View> {
        let g = self.gesteuerte()?;
        Some(g.ansicht(self.drohnen.modelle.get(g.art)?))
    }

    /// the hand control down: the weapon comes back into the hands
    pub fn drohne_loslassen(&mut self) {
        if self.drohnen.steuert.take().is_some() {
            self.haende_frei();
        }
    }

    /// E at a stand
    pub(crate) fn drohne_benutzen(&mut self, nr: u32) {
        let Some(g) = self.drohnen.geraete.iter().find(|g| g.nr == nr) else { return };
        if self.traegt() || self.drohnen.arbeit.is_some() || self.drohnen.steuert.is_some() {
            return;
        }
        if self.haltung.haltung == Haltung::Liegen {
            return self.melde("Erst aufstehen.", Vec::new());
        }
        match g.zustand {
            Zustand::Liegt => self.drohnen.arbeit = Some((Arbeit::Auflegen(nr), crate::drohnenkiste::AUFBAU)),
            Zustand::Wrack | Zustand::Weg => match g.platz {
                Platzart::Fest(_) => self.drohnen.arbeit = Some((Arbeit::Auflegen(nr), crate::drohnenkiste::AUFBAU)),
                Platzart::Kiste(_) => self.melde("Diese Drohne ist verloren. Im Regal tauschen Sie die leere Kiste.", Vec::new()),
            },
            _ => self.drohne_steuern(nr),
        }
    }

    /// the hand control up: it starts, if it still stands there
    pub fn drohne_steuern(&mut self, nr: u32) {
        let Some(i) = self.drohnen.geraete.iter().position(|g| g.nr == nr) else { return };
        self.haende_leeren();
        self.drohnen.steuert = Some(nr);
        let g = &mut self.drohnen.geraete[i];
        if g.zustand == Zustand::Da {
            let a = g.art();
            g.zu(if a.form == Form::Bahn { Zustand::Rollt(0) } else { Zustand::Start });
            g.soll_hoehe = g.stand.pos.y + a.hoehe[0];
            self.melde("{} startet.", alloc::vec![String::from(a.name)]);
        } else if g.zustand == Zustand::Heim {
            g.zu(Zustand::Fliegt);
        }
    }

    /// (the tests) it is hit now
    pub fn drohne_abschiessen(&mut self, nr: u32) {
        if let Some(g) = self.gefecht.as_mut() {
            g.drohne_getroffen.push(nr);
        }
    }

    /// it is on its stand again (the work at it is done)
    pub(crate) fn drohne_aufgelegt(&mut self, nr: u32) {
        if let Some(g) = self.drohnen.geraete.iter_mut().find(|g| g.nr == nr) {
            g.auflegen(&self.drohnen.modelle[g.art]);
        }
    }

    /// (before the figure walks) every drone in the air a tick on -> the keys that are left for the rest
    pub(crate) fn drohnen_tick(&mut self, e: &Eingabe) -> Eingabe {
        // (a bomb that falls still falls without a drone in the air)
        self.bomben_tick();
        if self.drohnen.geraete.is_empty() {
            return *e;
        }
        let mut rest = *e;
        let mut griff = None;
        if let Some(nr) = self.drohnen.steuert {
            let da = self.drohnen.geraete.iter().find(|g| g.nr == nr).is_some_and(|g| g.in_der_luft() || matches!(g.zustand, Zustand::Wrack | Zustand::Weg) && g.zeit < BILD_WEG);
            if e.benutzen || !da || self.modus != Modus::ZuFuss || self.schirm.is_some() {
                self.drohne_loslassen();
            } else {
                // (the right button drops a bomb: one for each press, not a whole row while it is held)
                let war = self.drohnen.geraete.iter().find(|g| g.nr == nr).is_some_and(|g| g.mg_war);
                if let Some(g) = self.drohnen.geraete.iter_mut().find(|g| g.nr == nr) {
                    g.mg_war = e.mg;
                }
                griff = Some((nr, Griff {
                    vor: clamp(e.vor, -1.0, 1.0), seite: clamp(e.seite, -1.0, 1.0), hoch: f64::from(i8::from(e.bremse) - i8::from(e.sinken)),
                    blick: [e.blick_x, e.blick_y], zoom: e.zoom, feuer: e.feuer, bombe: e.mg && !war, heim: e.zuruecksetzen || e.nachladen,
                }));
            }
            // (he stands and looks at the picture)
            rest = Eingabe { ducken: e.ducken, ..Eingabe::default() };
        }
        let mut alle = core::mem::take(&mut self.drohnen.geraete);
        for g in alle.iter_mut() {
            g.zeit += DT;
            if g.in_der_luft() {
                self.drohne_fliegt(g, griff.filter(|x| x.0 == g.nr).map(|x| x.1));
            } else {
                g.dreht = 0.0;
            }
            g.rollt += DT * if g.ort.y < PLATZ_Y + 0.1 { g.v.dot(Vec3::new(sin(g.kurs), 0.0, cos(g.kurs))) } else { 0.0 };
            if !g.koerper.is_empty() {
                // (in the air nothing of it stands in anybody's way)
                let mut l = g.lage();
                if g.ort.y > PLATZ_Y + 0.3 {
                    l.pos.y = -300.0;
                }
                for &(k, o) in &g.koerper {
                    let nach = l.mul(&Iso::at(o));
                    if self.sim.iso(k).is_some_and(|i| (i.pos - nach.pos).length() < 1.0) {
                        self.sim.move_kinematic(k, nach, DT);
                    } else {
                        self.sim.set_iso(k, nach);
                    }
                }
            }
            g.phase = voll(g.phase + g.dreht * if g.art().flaeche() { 40.0 } else { 57.0 });
        }
        let seite = self.gefecht.as_ref().map_or(0, |g| g.seite);
        let ziele = alle.iter().filter(|g| g.in_der_luft() && !matches!(g.zustand, Zustand::Rollt(_) | Zustand::RolltHeim(_)))
            .map(|g| Luftziel { nr: g.nr, ort: g.ort, v: g.v, halb: g.art().halb, seite, laut: g.art().laut }).collect();
        self.drohnen.geraete = alle;
        if let Some(g) = self.gefecht.as_mut() {
            g.drohnen = ziele;
        }
        rest
    }

    /// (after the shells) who was hit; what the camera in the player's hands makes out
    pub(crate) fn drohnen_danach(&mut self) {
        let Some(b) = self.gefecht.as_mut() else { return };
        let getroffen = core::mem::take(&mut b.drohne_getroffen);
        for nr in getroffen {
            let Some(g) = self.drohnen.geraete.iter_mut().find(|g| g.nr == nr && g.in_der_luft() && g.zustand != Zustand::Stuerzt) else { continue };
            g.zu(Zustand::Stuerzt);
            let name = String::from(g.art().name);
            self.melde("{} ist getroffen.", alloc::vec![name]);
        }
        self.drohnen_dinge();
        if !self.takt.is_multiple_of(crate::fernglas::SUCHT) {
            return;
        }
        let Some(nr) = self.drohnen.steuert else { return };
        let Some(i) = self.drohnen.geraete.iter().position(|g| g.nr == nr) else { return };
        let g = &self.drohnen.geraete[i];
        if !g.in_der_luft() || g.signal <= 0.0 || g.zustand == Zustand::Stuerzt {
            let g = &mut self.drohnen.geraete[i];
            g.sieht.clear();
            g.weite = None;
            return;
        }
        let v = g.ansicht(&self.drohnen.modelle[g.art]);
        let (mal, alt) = (g.zoom, g.sieht.clone());
        let ziele = self.gefecht.as_ref().map_or_else(Vec::new, |g| g.ziele(&self.sim));
        let weite = strahl(&self.sim, &ziele, None, v.eye, v.forward, crate::fernglas::MISST).map(|h| h.t);
        let (sieht, gefunden) = self.absuchen(&v, mal, alt, None);
        let g = &mut self.drohnen.geraete[i];
        (g.sieht, g.weite) = (sieht, weite);
        if let Some((art, weit)) = gefunden {
            self.melde("Entdeckt und auf der Karte: {} in {} m.", alloc::vec![String::from(art.name()), format!("{}", crate::fernglas::rund(weit))]);
        }
    }

    /// the things to use at the stands: what E does there
    fn drohnen_dinge(&mut self) {
        let frei = self.modus == Modus::ZuFuss && self.drohnen.traegt.is_none() && self.drohnen.steuert.is_none();
        for g in &self.drohnen.geraete {
            let text = match (g.zustand, g.platz) {
                (Zustand::Da, _) => "Drohne starten",
                (Zustand::Liegt, _) => "Drohne holen und auflegen",
                (Zustand::Wrack | Zustand::Weg, Platzart::Fest(_)) => "Neue Drohne auflegen",
                (Zustand::Wrack | Zustand::Weg, _) | (Zustand::Stuerzt, _) => "",
                _ => "Drohne steuern",
            };
            if let Some(mut u) = self.dinge.get_mut::<Usable>(g.ding) {
                let da = frei && !text.is_empty();
                if u.enabled != da {
                    u.enabled = da;
                }
                if da && u.prompt != text {
                    u.prompt = String::from(text);
                }
            }
        }
    }

    /// something solid or a tree's crown between two places
    fn drohne_stoesst(&self, g: &Geraet, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        let l = d.length();
        if l < 1e-6 {
            return false;
        }
        let d = d * (1.0 / l);
        // (what hovers stops with its rotors clear of the wall)
        let rand = if g.art().flaeche() { 0.45 * g.art().halb } else { g.art().halb + 0.15 };
        let f = Filter::mask(crate::panzer::IM_WEG & !EBENE_LEUTE);
        self.sim.world().ray_cast(a, d, l + rand, &f).is_some_and(|(_, h)| h.t > 0.0) || self.karte.as_ref().is_some_and(|k| k.im_baum(b + d * rand))
    }

    /// how high the ground and what grows there is on its way in the next seconds
    fn drohne_grund(&self, g: &Geraet, sekunden: f64) -> f64 {
        let Some(k) = self.karte.as_ref() else { return g.stand.pos.y };
        (0..=5).map(|i| {
            let t = sekunden * i as f64 / 5.0;
            let (x, z) = (g.ort.x + g.v.x * t, g.ort.z + g.v.z * t);
            grund(k, x, z) + darueber(k, x, z)
        }).fold(f64::NEG_INFINITY, f64::max)
    }

    /// a tick of one that is off its stand
    fn drohne_fliegt(&mut self, g: &mut Geraet, griff: Option<Griff>) {
        let a = g.art();
        g.dreht = (g.dreht + DT / 0.35).min(1.0);
        // ---- its battery, its signal
        g.akku -= DT * if matches!(g.zustand, Zustand::Rollt(_) | Zustand::RolltHeim(_)) { 0.3 } else { 1.0 };
        if self.takt.is_multiple_of(12) || g.zeit < 0.1 {
            let hand = g.stand.pos + Vec3::Y * 3.0;
            let d = g.ort - hand;
            let weit = d.length().max(1.0);
            let frei = weit < 60.0 || self.sim.world().ray_cast(hand, d * (1.0 / weit), weit - 1.0, &Filter::mask(crate::welt::EBENE_WELT)).is_none();
            let k = weit / a.funk;
            g.signal = clamp((1.0 - k * k * k) * if frei { 1.0 } else { 0.62 } - if frei { 0.0 } else { 0.35 * k }, 0.0, 1.0);
        }
        g.funkloch = if g.signal < 0.06 { g.funkloch + DT } else { 0.0 };
        let mut griff = griff.filter(|_| g.signal >= 0.06);
        let fern = g.funkloch > 1.6;
        if g.akku <= 0.0 && !matches!(g.zustand, Zustand::Stuerzt | Zustand::Rollt(_) | Zustand::RolltHeim(_)) {
            g.zu(Zustand::Stuerzt);
            self.melde("{}: Der Akku ist leer.", alloc::vec![String::from(a.name)]);
        }
        if g.zustand == Zustand::Fliegt {
            // (the way home, and a twelfth of the battery besides)
            let d = g.ort - g.stand.pos;
            let heim = sqrt(d.x * d.x + d.z * d.z) / a.tempo[1] + d.y.max(0.0) / a.steigt + 0.08 * a.akku;
            let warum = if fern { Some("{}: Signal weg, sie kommt von selbst zurück.") } else if g.akku < heim { Some("{}: Der Akku reicht gerade noch für den Heimweg.") } else { None };
            if let Some(w) = warum {
                self.melde(w, alloc::vec![String::from(a.name)]);
                g.zu(Zustand::Heim);
            } else if griff.is_some_and(|b| b.heim) {
                self.melde("{} kommt zurück.", alloc::vec![String::from(a.name)]);
                g.zu(Zustand::Heim);
            }
        } else if g.zustand == Zustand::Heim && griff.is_some_and(|b| b.vor != 0.0 || b.seite != 0.0 || b.hoch != 0.0 || b.feuer) && g.ladung() > 0.12 {
            // (he takes it over again)
            g.zu(Zustand::Fliegt);
            g.kreis = None;
        }
        if let Some(b) = griff.as_mut() {
            self.drohne_schaut(g, b);
            if b.bombe && g.zustand == Zustand::Fliegt && a.bomben > 0 && g.bomben > 0 {
                self.bombe_abwerfen(g);
            }
        }
        self.drohne_haelt(g);
        let vorher = g.ort;
        match g.zustand {
            Zustand::Rollt(k) => self.tb2_rollt(g, k, false),
            Zustand::RolltHeim(k) => self.tb2_rollt(g, k, true),
            Zustand::Start => self.drohne_startet(g),
            Zustand::Stuerzt => {
                g.v = (g.v + Vec3::new(0.0, -G * DT, 0.0)) * (1.0 - 0.35 * DT);
                g.roll = wrap_angle(g.roll + 3.4 * DT);
                g.nick = clamp(g.nick - 0.7 * DT, -1.2, 1.2);
                g.dreht = (g.dreht - DT).max(0.0);
                g.ort = g.ort + g.v * DT;
            }
            Zustand::Landet => match a.form {
                Form::Bahn => self.tb2_landet(g),
                Form::Flaeche => self.flaeche_landet(g),
                _ => self.schwebt_landet(g),
            },
            Zustand::Fliegt | Zustand::Heim => match a.form {
                Form::Wendig if g.zustand == Zustand::Fliegt => self.wendig(g, griff),
                Form::Schwebt | Form::Wendig => self.schwebt(g, griff),
                _ => self.flaeche(g, griff),
            },
            Zustand::Angriff => self.sturz(g, griff),
            _ => {}
        }
        // ---- what it meets
        if !g.in_der_luft() || matches!(g.zustand, Zustand::Rollt(_) | Zustand::RolltHeim(_)) || (g.ort - g.stand.pos).length() < 3.0 && g.zustand != Zustand::Stuerzt {
            return;
        }
        let boden = self.karte.as_ref().map_or(0.0, |k| grund(k, g.ort.x, g.ort.z));
        let auf = g.ort.y < boden + 0.12;
        if auf || self.drohne_stoesst(g, vorher, g.ort) {
            // (what comes down or still rolls along the runway is meant to be there)
            if g.zustand == Zustand::Landet || g.zustand == Zustand::Start && a.form == Form::Bahn {
                return;
            }
            let ort = if auf { Vec3::new(g.ort.x, boden + 0.12, g.ort.z) } else { vorher };
            if let Some(w) = a.spreng {
                // (a kamikaze drone goes off where it meets something: what it hit, and what stands near by.  Its wreck lies under it)
                if !g.gesprengt {
                    g.gesprengt = true;
                    self.drohne_sprengt(g.nr, ort, &w);
                    self.melde("{} ist explodiert.", alloc::vec![String::from(a.name)]);
                }
                g.ort = Vec3::new(ort.x, boden + 0.12, ort.z);
                (g.v, g.nick, g.roll) = (Vec3::ZERO, 0.0, 0.0);
                self.drohne_verloren(g, Zustand::Wrack);
                return;
            }
            g.ort = ort;
            if g.zustand != Zustand::Stuerzt {
                self.melde("{} ist abgestürzt.", alloc::vec![String::from(a.name)]);
                // (it falls down from what it met)
                g.v = g.v * -0.12;
                g.zu(Zustand::Stuerzt);
                if !auf {
                    return;
                }
            } else if !auf {
                // (against a wall: down along it)
                g.v = Vec3::new(-0.2 * g.v.x, g.v.y.min(0.0), -0.2 * g.v.z);
                g.ort.y -= 0.02;
                return;
            }
            if let Some(b) = self.gefecht.as_mut() {
                b.melden(crate::gefecht::Was::Einschlag, g.ort, Vec3::Y, Vec3::new(0.0, -1.0, 0.0), None);
            }
            (g.v, g.nick) = (Vec3::ZERO, clamp(g.nick, -0.35, 0.10));
            g.roll = clamp(g.roll, -0.6, 0.6);
            self.drohne_verloren(g, Zustand::Wrack);
        }
    }

    fn drohne_verloren(&mut self, g: &mut Geraet, wie: Zustand) {
        g.zu(wie);
        g.sieht.clear();
        g.weite = None;
        if let Platzart::Kiste(n) = g.platz {
            self.drohnen.leer.push(n);
        }
    }

    /// (a kamikaze drone, a bomb) a blast at `ort`: what stands near by is hurt, the earth gets its crater (Gefecht::sprengen)
    fn drohne_sprengt(&mut self, nr: u32, ort: Vec3, w: &Waffe) {
        if let Some(b) = self.gefecht.as_mut() {
            b.sprengen(&mut self.sim, ort, w, ZU_FUSS, None, 0x4452_4F4E + nr, &mut self.laute);
        }
    }

    /// (the TB2) one bomb off the wing, where it hangs; it keeps the drone's way
    fn bombe_abwerfen(&mut self, g: &mut Geraet) {
        let a = g.art();
        let i = (a.bomben - g.bomben) as usize % TB2_LASTEN.len();
        let [x, z] = TB2_LASTEN[i];
        let ort = g.lage().transform_point(Vec3::new(x, TB2_LAST_TIEFE, z));
        g.bomben -= 1;
        let platz = (a.bomben - g.bomben - 1) as u8;
        self.drohnen.bomben.push(Bombe { ort, v: g.v, seit: 0.0, platz });
        self.laute.push(crate::umfeld::Laut { art: crate::umfeld::LautArt::Gurt, ort });
    }

    /// the bombs the TB2 has dropped: they fall, and where they meet the ground or a vehicle they go off
    fn bomben_tick(&mut self) {
        if self.drohnen.bomben.is_empty() {
            return;
        }
        let f = Filter::mask(crate::welt::EBENE_WELT | crate::welt::EBENE_TUER | crate::welt::EBENE_AUTO | crate::welt::EBENE_LADUNG);
        let mut alle = core::mem::take(&mut self.drohnen.bomben);
        let mut schlaege: Vec<Vec3> = Vec::new();
        let karte = self.karte.as_ref();
        alle.retain_mut(|b| {
            b.seit += DT;
            b.v.y -= G * DT;
            let schritt = b.v * DT;
            let l = schritt.length();
            let d = schritt * (1.0 / l.max(1e-9));
            // (what lies on its way: the ground, a roof, a vehicle, a load)
            let mut treffer = self.sim.world().ray_cast(b.ort, d, l, &f).map(|(_, h)| h.point);
            if let Some(k) = karte {
                let neu = b.ort + schritt;
                let boden = grund(k, neu.x, neu.z);
                if neu.y < boden && treffer.is_none_or(|p| p.y < boden) {
                    treffer = Some(Vec3::new(neu.x, boden, neu.z));
                }
            }
            match treffer {
                Some(p) => {
                    schlaege.push(p);
                    false
                }
                None => {
                    b.ort = b.ort + schritt;
                    b.seit < 120.0 && b.ort.y > -500.0
                }
            }
        });
        for p in schlaege {
            self.drohnen.bombennr = self.drohnen.bombennr.wrapping_add(1);
            let nr = self.drohnen.bombennr;
            let ort = p + Vec3::new(0.0, 0.08, 0.0);
            self.drohne_sprengt(0x424F_4D00 + nr, ort, &DROHNENBOMBE);
        }
        self.drohnen.bomben = alle;
    }

    /// the camera's head after the hand; the wheel zooms; the left button: a place to circle about
    fn drohne_schaut(&mut self, g: &mut Geraet, b: &mut Griff) {
        let a = g.art();
        if b.zoom != 0.0 && a.zoom > 1.0 {
            let mal = if b.zoom > 0.0 { 1.25 } else { 0.8 };
            for _ in 0..(b.zoom.abs() + 0.5) as u32 {
                g.zoom = clamp(g.zoom * mal, 1.0, a.zoom);
            }
        }
        let [x, y] = b.blick.map(|v| v / g.zoom);
        if x != 0.0 || y != 0.0 {
            let [tief, hoch] = NEIGT;
            g.blick = [wrap_angle(g.blick[0] - x), clamp(g.blick[1] - y, tief, hoch)];
            (g.haelt, g.ruhig) = (None, 0.0);
            if a.schwebt() {
                g.kurs = g.blick[0];
            }
        }
        if b.feuer && a.flaeche() && matches!(g.zustand, Zustand::Fliegt | Zustand::Start) {
            let v = g.ansicht(&self.drohnen.modelle[g.art]);
            match self.drohne_sieht(v.eye, v.forward) {
                Some(p) => {
                    if a.spreng.is_some() {
                        // (a kamikaze plane: down onto the place in its picture)
                        g.angriff = Some(p);
                        g.kreis = None;
                        g.haelt = Some(p);
                        g.zu(Zustand::Angriff);
                        self.melde("{} greift an.", alloc::vec![String::from(a.name)]);
                    } else {
                        g.kreis = Some(([p.x, p.z], a.kreis, true));
                        g.haelt = Some(p);
                    }
                }
                None => self.melde("Dort ist kein Boden im Bild.", Vec::new()),
            }
            b.feuer = false;
        }
    }

    /// the ground or what stands on it in the middle of its picture (a region's land too, where no body is the ground)
    fn drohne_sieht(&self, o: Vec3, d: Vec3) -> Option<Vec3> {
        let h = self.sim.world().ray_cast(o, d, 5000.0, &Filter::mask(crate::welt::EBENE_WELT)).map(|(_, h)| (h.t, h.point));
        let land = self.karte.as_ref().and_then(|k| k.land_boden.as_ref()).and_then(|b| b.strahl(o, d, h.map_or(5000.0, |h| 0.99 * h.0)));
        land.map(|x| o + d * x.0).or(h.map(|h| h.1))
    }

    /// the hand rests: the camera holds the place it looks at, however the drone flies
    fn drohne_haelt(&self, g: &mut Geraet) {
        if g.zustand == Zustand::Stuerzt {
            return;
        }
        g.ruhig += DT;
        if g.haelt.is_none() && g.ruhig > 0.12 && g.ruhig < 0.12 + 1.5 * DT && !matches!(g.zustand, Zustand::Rollt(_) | Zustand::RolltHeim(_) | Zustand::Start) && !g.art().schwebt() {
            let v = g.ansicht(&self.drohnen.modelle[g.art]);
            g.haelt = self.drohne_sieht(v.eye, v.forward);
        }
        if let Some(p) = g.haelt {
            let d = p - g.ort;
            let flach = sqrt(d.x * d.x + d.z * d.z);
            if flach > 0.5 {
                let [tief, hoch] = NEIGT;
                g.blick = [atan2(d.x, d.z), clamp(atan2(d.y, flach), tief, hoch)];
            }
        } else if matches!(g.zustand, Zustand::Rollt(_) | Zustand::RolltHeim(_) | Zustand::Start) && g.ruhig > 0.5 {
            // (rolling and starting it looks ahead)
            let d = wrap_angle(g.kurs - g.blick[0]);
            g.blick[0] = wrap_angle(g.blick[0] + clamp(d, -DT, DT));
        }
    }

    /// off the rail along it, up from the table
    fn drohne_startet(&mut self, g: &mut Geraet) {
        let a = g.art();
        match a.form {
            Form::Bahn => {
                // ---- along the runway until its wings carry it
                let (_, c) = sincos(g.kurs);
                let v = (sqrt(g.v.x * g.v.x + g.v.z * g.v.z) + 3.2 * DT).min(a.tempo[1]);
                let quer = g.ort.x - BAHN_X;
                let soll = core::f64::consts::PI + clamp(0.04 * quer, -0.12, 0.12);
                g.kurs = wrap_angle(g.kurs + clamp(wrap_angle(soll - g.kurs), -0.25 * DT, 0.25 * DT));
                let hebt = clamp((v - HEBT_AB) / 4.0, 0.0, 1.0);
                let vy = if hebt > 0.0 { (g.v.y + 2.0 * DT).min(a.steigt) } else { 0.0 };
                let (s, _) = sincos(g.kurs);
                g.v = Vec3::new(s * v, vy, c * v);
                g.nick += clamp(8.0 * GRAD * hebt - g.nick, -0.15 * DT, 0.15 * DT);
                g.ort = g.ort + g.v * DT;
                if g.ort.y > PLATZ_Y + 25.0 {
                    g.zu(Zustand::Fliegt);
                    // (about the airfield's middle at first)
                    g.kreis = Some(([-760.0, 200.0], a.kreis, false));
                }
            }
            Form::Flaeche => {
                if g.zeit < 0.40 {
                    let l = g.stand.mul(&self.drohnen.modelle[g.art].ruht);
                    let d = l.rot.rotate(Vec3::Z);
                    let b = a.tempo[1] / 0.40;
                    g.ort = l.pos + d * (0.5 * b * g.zeit * g.zeit);
                    g.v = d * (b * g.zeit);
                } else {
                    // (straight on and up at first)
                    self.fliege_flaeche(g, Some(g.kurs), None, a.tempo[1], g.soll_hoehe);
                    if g.ort.y > g.stand.pos.y + 22.0 || g.zeit > 9.0 {
                        g.zu(Zustand::Fliegt);
                        let p = g.stand.pos;
                        g.kreis = Some(([p.x, p.z], a.kreis, true));
                    }
                }
            }
            _ => {
                g.hin(Vec3::Y * if g.zeit < 0.4 { 0.0 } else { 2.6 }, 6.0);
                g.nick += clamp(-g.nick, -DT, DT);
                g.ort = g.ort + g.v * DT;
                if g.ort.y > g.stand.pos.y + 3.2 {
                    g.soll_hoehe = g.ort.y;
                    g.zu(Zustand::Fliegt);
                }
            }
        }
    }

    /// (hovers) after the hand; back home by itself
    fn schwebt(&mut self, g: &mut Geraet, griff: Option<Griff>) {
        let a = g.art();
        let boden = self.drohne_grund(g, 1.5);
        let soll = if g.zustand == Zustand::Heim {
            let d = g.stand.pos - g.ort;
            let weit = sqrt(d.x * d.x + d.z * d.z);
            if weit < 1.2 && g.v.length() < 2.0 {
                g.zu(Zustand::Landet);
            }
            // (first over everything, then there)
            let frei = g.ort.y > (boden + 12.0).max(g.stand.pos.y + 14.0) - 1.0 || weit < 8.0;
            let v = if frei { (0.8 * weit).min(a.tempo[1]) } else { 0.0 };
            let hoch = if weit < 8.0 { 0.0 } else { clamp((boden + 14.0).max(g.stand.pos.y + 16.0) - g.ort.y, -a.steigt, a.steigt) };
            if weit > 4.0 {
                let k = atan2(d.x, d.z);
                g.kurs = wrap_angle(g.kurs + clamp(wrap_angle(k - g.kurs), -1.6 * DT, 1.6 * DT));
                if griff.is_none() || g.ruhig > 1.0 {
                    g.blick[0] = g.kurs;
                }
            }
            Vec3::new(d.x, 0.0, d.z) * (v / weit.max(0.01)) + Vec3::Y * hoch
        } else {
            let b = griff.unwrap_or_default();
            let (s, c) = sincos(g.kurs);
            let (vorn, rechts) = (Vec3::new(s, 0.0, c), Vec3::new(-c, 0.0, s));
            let decke = g.stand.pos.y + a.hoehe[1];
            let hoch = if b.hoch > 0.0 && g.ort.y > decke { 0.0 } else { b.hoch };
            vorn * (b.vor * a.tempo[2]) + rechts * (0.75 * b.seite * a.tempo[1]) + Vec3::Y * (hoch * a.steigt * if hoch < 0.0 { 0.8 } else { 1.0 })
        };
        g.hin(soll, 7.0);
        // ---- it does not fly into anything: it stops before it; on its way home it goes up over it
        let voraus = g.v * 0.55;
        if voraus.length() > 0.05 && self.drohne_stoesst(g, g.ort, g.ort + voraus) {
            if g.zustand == Zustand::Heim {
                g.v = Vec3::Y * a.steigt;
            } else {
                for v in [Vec3::new(0.0, g.v.y, 0.0), Vec3::new(g.v.x, 0.0, g.v.z), Vec3::ZERO] {
                    if v.length() < 0.01 || !self.drohne_stoesst(g, g.ort, g.ort + v * 0.55) {
                        g.v = v;
                        break;
                    }
                }
            }
        }
        let unten = self.karte.as_ref().map_or(0.0, |k| grund(k, g.ort.x, g.ort.z)) + 0.9;
        g.ort = g.ort + g.v * DT;
        if g.ort.y < unten {
            g.ort.y += (unten - g.ort.y).min(3.0 * DT);
            g.v.y = g.v.y.max(0.0);
        }
        neigen(g, 1.5);
    }

    /// (the FPV drone) where its camera looks, up and down too; without a key, or without a hand, it stands in the air.  Nothing stops it before
    /// what is in its way
    fn wendig(&mut self, g: &mut Geraet, griff: Option<Griff>) {
        let a = g.art();
        let b = griff.unwrap_or_default();
        let ((s, c), (sn, cn)) = (sincos(g.blick[0]), sincos(g.blick[1]));
        let vor = b.vor * if b.vor < 0.0 { 0.6 * a.tempo[1] } else { a.tempo[2] };
        let mut soll = Vec3::new(s * cn, sn, c * cn) * vor + Vec3::new(-c, 0.0, s) * (b.seite * a.tempo[1]) + Vec3::Y * (b.hoch * a.steigt);
        if g.ort.y > g.stand.pos.y + a.hoehe[1] {
            soll.y = soll.y.min(0.0);
        }
        g.hin(soll, 16.0);
        g.ort = g.ort + g.v * DT;
        neigen(g, 3.0);
    }

    /// (hovers) down onto its stand
    fn schwebt_landet(&mut self, g: &mut Geraet) {
        let l = g.stand.mul(&self.drohnen.modelle[g.art].ruht);
        let vorn = l.rot.rotate(Vec3::Z);
        let d = l.pos - g.ort;
        let ueber = -d.y;
        let sinkt = clamp(0.7 * ueber, 0.25, 3.0);
        g.hin(Vec3::new(clamp(1.6 * d.x, -1.2, 1.2), -sinkt, clamp(1.6 * d.z, -1.2, 1.2)), 5.0);
        g.kurs = wrap_angle(g.kurs + clamp(wrap_angle(atan2(vorn.x, vorn.z) - g.kurs), -1.4 * DT, 1.4 * DT));
        g.blick[0] = g.kurs;
        (g.nick, g.roll) = (g.nick * 0.94, g.roll * 0.94);
        g.ort = g.ort + g.v * DT;
        if ueber < 0.03 || g.zeit > 60.0 {
            let (akku, blick, zoom) = (g.akku, g.blick, g.zoom);
            g.auflegen(&self.drohnen.modelle[g.art]);
            // (somebody puts a full battery in before the next start)
            let _ = (akku, blick, zoom);
            self.melde("{} ist gelandet.", alloc::vec![String::from(g.art().name)]);
        }
    }

    /// (a plane) the hand turns it, else it circles; back home by itself
    fn flaeche(&mut self, g: &mut Geraet, griff: Option<Griff>) {
        let a = g.art();
        let b = griff.unwrap_or_default();
        let decke = g.stand.pos.y + a.hoehe[1];
        if g.zustand == Zustand::Heim {
            if a.form == Form::Bahn {
                // ---- behind the southern end of the runway, on its line
                let d = [BAHN_X - g.ort.x, ANFLUG_AB - g.ort.z];
                if d[0] * d[0] + d[1] * d[1] < 260.0 * 260.0 {
                    g.zu(Zustand::Landet);
                }
                let h = PLATZ_Y + (ANFLUG_AB - AUFSETZEN) * ANFLUG;
                return self.fliege_flaeche(g, Some(atan2(d[0], d[1])), None, a.tempo[1], h);
            }
            let p = g.stand.pos;
            let d = [p.x - g.ort.x, p.z - g.ort.z];
            let weit = sqrt(d[0] * d[0] + d[1] * d[1]);
            let h = p.y + 45.0;
            if weit < 1.25 * a.kreis && g.ort.y < h + 12.0 {
                g.landeplatz = Some(self.drohnen_landeplatz(g));
                g.zu(Zustand::Landet);
                return;
            }
            g.kreis = Some(([p.x, p.z], a.kreis, true));
            let k = kreisen(g, [p.x, p.z], a.kreis, true);
            return self.fliege_flaeche(g, Some(k.0), Some(k.1), a.tempo[1], h);
        }
        g.soll_hoehe = clamp(g.soll_hoehe + b.hoch * 1.6 * a.steigt * DT, g.stand.pos.y + 25.0, decke);
        let v = if b.vor >= 0.0 { a.tempo[1] + b.vor * (a.tempo[2] - a.tempo[1]) } else { a.tempo[1] + b.vor * (a.tempo[1] - a.tempo[0]) };
        if b.seite != 0.0 {
            // ---- by hand
            (g.kreis, g.hand) = (None, Some(b.seite < 0.0));
            return self.fliege_mit(g, b.seite * a.kurve * GRAD, v);
        }
        let (mitte, r, links) = match g.kreis {
            Some(k) => k,
            None => {
                // (it goes on circling where it is, the way it turned last)
                let links = g.hand.take().unwrap_or(true);
                let (s, c) = sincos(g.kurs);
                let z = if links { 1.0 } else { -1.0 };
                let k = ([g.ort.x + c * a.kreis * z, g.ort.z - s * a.kreis * z], a.kreis, links);
                g.kreis = Some(k);
                k
            }
        };
        let (kurs, dreht) = kreisen(g, mitte, g.radius(r), links);
        self.fliege_flaeche(g, Some(kurs), Some(dreht), v, g.soll_hoehe);
    }

    /// (a kamikaze plane) down onto the place the player picked in its picture; R calls it back
    fn sturz(&mut self, g: &mut Geraet, griff: Option<Griff>) {
        let a = g.art();
        if griff.is_some_and(|b| b.heim) {
            g.angriff = None;
            g.zu(Zustand::Heim);
            self.melde("{} kommt zurück.", alloc::vec![String::from(a.name)]);
            return;
        }
        let Some(ziel) = g.angriff else {
            g.zu(Zustand::Fliegt);
            return;
        };
        let d = ziel - g.ort;
        let weit = d.length();
        let richtung = if weit > 0.05 { d * (1.0 / weit) } else { Vec3::new(0.0, -1.0, 0.0) };
        g.hin(richtung * a.tempo[2], 12.0);
        let v = g.v;
        let flach = sqrt(v.x * v.x + v.z * v.z);
        if flach > 0.5 {
            g.kurs = atan2(v.x, v.z);
        }
        let nick = atan2(v.y, flach.max(0.1));
        g.nick += clamp(nick - g.nick, -1.8 * DT, 1.8 * DT);
        g.roll += clamp(-g.roll, -1.6 * DT, 1.6 * DT);
        g.ort = g.ort + g.v * DT;
    }

    /// a plane towards a course (`dreht`: it turns that fast besides, rad/s), a speed and a height
    fn fliege_flaeche(&mut self, g: &mut Geraet, kurs: Option<f64>, dreht: Option<f64>, v: f64, h: f64) {
        let a = g.art();
        let fehler = kurs.map_or(0.0, |k| wrap_angle(k - g.kurs));
        let jetzt = sqrt(g.v.x * g.v.x + g.v.z * g.v.z).max(5.0);
        let soll = 0.9 * fehler + dreht.unwrap_or(0.0);
        g.soll_hoehe = if g.zustand == Zustand::Fliegt { g.soll_hoehe } else { h };
        let roll = clamp(atan2(-soll * jetzt, G), -a.kurve * GRAD, a.kurve * GRAD);
        self.fliege_mit_hoehe(g, roll, v, h);
    }

    fn fliege_mit(&mut self, g: &mut Geraet, roll: f64, v: f64) {
        let h = g.soll_hoehe;
        self.fliege_mit_hoehe(g, roll, v, h);
    }

    fn fliege_mit_hoehe(&mut self, g: &mut Geraet, roll: f64, v: f64, h: f64) {
        let a = g.art();
        g.roll += clamp(roll - g.roll, -1.1 * DT, 1.1 * DT);
        let jetzt = sqrt(g.v.x * g.v.x + g.v.z * g.v.z).max(5.0);
        let v = jetzt + clamp(v - jetzt, -2.5 * DT, 2.5 * DT);
        g.kurs = wrap_angle(g.kurs - G * sin(g.roll) / cos(g.roll).max(0.2) / v * DT);
        // (never lower than what is ahead)
        let h = if g.zustand == Zustand::Landet { h } else { h.max(self.drohne_grund(g, 7.0) + 22.0) };
        let vy = clamp(0.5 * (h - g.ort.y), -1.3 * a.steigt, a.steigt);
        let vy = g.v.y + clamp(vy - g.v.y, -4.0 * DT, 4.0 * DT);
        let (s, c) = sincos(g.kurs);
        g.v = Vec3::new(s * v, vy, c * v);
        let nick = atan2(vy, v) + 2.0 * GRAD;
        g.nick += clamp(nick - g.nick, -0.9 * DT, 0.9 * DT);
        g.ort = g.ort + g.v * DT;
    }

    /// a place on the ground beside the stand where a plane can come down
    fn drohnen_landeplatz(&self, g: &Geraet) -> Vec3 {
        let p = g.stand.pos;
        let Some(k) = self.karte.as_ref() else { return p };
        let weit = 1.6 + 1.6 * g.art().halb;
        let f = Filter::mask(crate::panzer::IM_WEG);
        for r in [7.0, 10.0, 14.0, 19.0, 25.0, 32.0, 40.0] {
            for i in 0..12 {
                let (s, c) = sincos(i as f64 * core::f64::consts::PI / 6.0);
                let (x, z) = (p.x + s * r, p.z + c * r);
                let y = grund(k, x, z);
                // (nothing over it, nothing beside it, no water, no tree)
                let oben = self.sim.world().ray_cast(Vec3::new(x, y + 40.0, z), -Vec3::Y, 60.0, &f).is_some_and(|(_, h)| (h.point.y - y).abs() < 0.35);
                if !oben || k.wasser(x, z) > 0.02 || crate::munster::wald(x, z) > 0.2 || k.gelaende.steil(x, z) > 0.25 {
                    continue;
                }
                let mut im = Vec::new();
                let f = match k.boden { Some(b) => f.excluding(b), None => f.clone() };
                self.sim.world().overlap(&Shape::cuboid(Vec3::new(weit, 0.9, weit)), &Iso::at(Vec3::new(x, y + 1.3, z)), &f, &mut im);
                if im.is_empty() {
                    return Vec3::new(x, y, z);
                }
            }
        }
        // (nowhere: right beside it)
        Vec3::new(p.x + 6.0, grund(k, p.x + 6.0, p.z), p.z)
    }

    /// (a plane) it stalls over its place and comes down nearly upright
    fn flaeche_landet(&mut self, g: &mut Geraet) {
        let p = g.landeplatz.unwrap_or(g.stand.pos);
        let d = p - g.ort;
        let weit = sqrt(d.x * d.x + d.z * d.z);
        // (there first, over everything, then down)
        let v = (0.55 * weit).min(g.art().tempo[0]);
        let vy = if weit > 9.0 { clamp(p.y + 28.0 - g.ort.y, -3.0, 3.0) } else { -clamp(0.6 * -d.y, 0.8, 4.2) };
        g.hin(Vec3::new(d.x, 0.0, d.z) * (v / weit.max(0.01)) + Vec3::Y * vy, 5.5);
        if weit > 4.0 {
            g.kurs = wrap_angle(g.kurs + clamp(wrap_angle(atan2(d.x, d.z) - g.kurs), -1.3 * DT, 1.3 * DT));
        }
        g.nick += clamp(6.0 * GRAD - g.nick, -0.5 * DT, 0.5 * DT);
        g.roll += clamp(-g.roll, -0.8 * DT, 0.8 * DT);
        g.dreht = (g.dreht - 1.4 * DT / 0.35).max(if weit > 9.0 { 0.6 } else { 0.0 });
        g.ort = g.ort + g.v * DT;
        let boden = p.y + 0.14;
        if g.ort.y <= boden && weit < 12.0 || g.zeit > 90.0 {
            g.ort = Vec3::new(g.ort.x, boden, g.ort.z);
            (g.v, g.nick, g.roll, g.dreht) = (Vec3::ZERO, 0.0, 0.0, 0.0);
            g.zu(Zustand::Liegt);
            self.melde("{} liegt neben ihrem Platz.", alloc::vec![String::from(g.art().name)]);
        }
    }

    /// the TB2 on its wheels: along its corners; it waits for whatever stands in its way
    fn tb2_rollt(&mut self, g: &mut Geraet, k: usize, heim: bool) {
        let ecken = rollweg(g.stand.pos);
        // (home: from the runway back; the last piece tail first, so that its nose looks to the runway again)
        let ende = if heim { [[ROLLWEG_X, SCHWER_QUER], [ROLLWEG_X, g.stand.pos.z - 9.0], [ROLLWEG_X - 9.0, g.stand.pos.z], [g.stand.pos.x, g.stand.pos.z]] } else { ecken };
        let Some(&[x, z]) = ende.get(k) else { return };
        let zurueck = heim && k == 3;
        let d = [x - g.ort.x, z - g.ort.z];
        let weit = sqrt(d[0] * d[0] + d[1] * d[1]);
        let kurs = if zurueck { atan2(-d[0], -d[1]) } else { atan2(d[0], d[1]) };
        let fehler = wrap_angle(kurs - g.kurs);
        let v = sqrt(g.v.x * g.v.x + g.v.z * g.v.z);
        let voraus = if zurueck { -Vec3::new(sin(g.kurs), 0.0, cos(g.kurs)) } else { Vec3::new(sin(g.kurs), 0.0, cos(g.kurs)) };
        let blockiert = {
            let f = Filter::mask(crate::panzer::IM_WEG);
            !zurueck && [0.0, -5.2, 5.2].iter().any(|&q| {
                let von = g.ort + Vec3::new(0.0, 1.1, 0.0) + voraus * 3.6 + Vec3::new(voraus.z, 0.0, -voraus.x) * q;
                self.sim.world().ray_cast(von, voraus, 4.0 + 0.9 * v, &f).is_some_and(|(_, h)| h.t > 0.0)
            })
        };
        let letzte = k + 1 == ende.len();
        let kurve = ROLLT[1] + (ROLLT[0] - ROLLT[1]) * clamp(1.0 - fehler.abs() / 0.35, 0.0, 1.0);
        let nah = if heim && letzte { 0.5 * weit + 0.2 } else { ROLLT[1] + 0.35 * weit };
        let soll = if blockiert { 0.0 } else { kurve.min(nah).min(if zurueck { 3.2 } else { ROLLT[0] }) };
        let v = v + clamp(soll - v, -3.5 * DT, 1.8 * DT);
        g.kurs = wrap_angle(g.kurs + clamp(fehler, -v / 5.5 * DT, v / 5.5 * DT));
        let (s, c) = sincos(g.kurs);
        let hin = if zurueck { -1.0 } else { 1.0 };
        g.v = Vec3::new(s * v * hin, 0.0, c * v * hin);
        g.ort = g.ort + g.v * DT;
        g.ort.y = self.karte.as_ref().map_or(PLATZ_Y, |k| if k.gelaende.land.is_some() { k.hoehe(g.ort.x, g.ort.z) } else { PLATZ_Y.max(k.hoehe(g.ort.x, g.ort.z)) });
        (g.nick, g.roll) = (0.0, 0.0);
        if weit < if heim && letzte { 0.25 } else { 2.5 } {
            let weiter = k + 1;
            if weiter < ende.len() {
                g.zustand = if heim { Zustand::RolltHeim(weiter) } else { Zustand::Rollt(weiter) };
            } else if heim {
                g.auflegen(&self.drohnen.modelle[g.art]);
                self.melde("{} steht wieder an ihrem Platz.", alloc::vec![String::from(g.art().name)]);
            } else {
                g.zu(Zustand::Start);
            }
        }
    }

    /// the TB2 down along the runway's line, then on its wheels until it is slow
    fn tb2_landet(&mut self, g: &mut Geraet) {
        let a = g.art();
        let quer = g.ort.x - BAHN_X;
        if g.ort.y > PLATZ_Y + 0.05 {
            let vor = g.ort.z - AUFSETZEN;
            let soll = core::f64::consts::PI + clamp(0.010 * quer, -0.75, 0.75);
            let h = PLATZ_Y + (vor * ANFLUG).max(-1.0);
            // (over the threshold it rounds out)
            let nah = g.ort.y - PLATZ_Y < 4.0;
            self.fliege_flaeche(g, Some(soll), None, if vor < 900.0 { a.tempo[0] } else { a.tempo[1] }, h);
            if nah {
                g.v.y = g.v.y.max(-0.6 - 0.35 * (g.ort.y - PLATZ_Y));
                g.roll = clamp(g.roll, -0.05, 0.05);
            }
            if g.ort.y <= PLATZ_Y + 0.05 {
                g.ort.y = PLATZ_Y;
            }
            // (it is beside the runway or too far: round once more)
            if vor < 0.0 && (quer.abs() > 14.0 || g.ort.z < BAHN_Z[0] + 700.0) {
                g.zu(Zustand::Heim);
            }
            return;
        }
        let v = (sqrt(g.v.x * g.v.x + g.v.z * g.v.z) - 3.4 * DT).max(ROLLT[1]);
        g.kurs = wrap_angle(g.kurs + clamp(wrap_angle(core::f64::consts::PI + clamp(0.05 * quer, -0.2, 0.2) - g.kurs), -0.3 * DT, 0.3 * DT));
        let (s, c) = sincos(g.kurs);
        g.v = Vec3::new(s * v, 0.0, c * v);
        g.ort = g.ort + g.v * DT;
        g.ort.y = PLATZ_Y;
        (g.nick, g.roll) = (g.nick * 0.96, 0.0);
        if v <= ROLLT[0] {
            // (to the way across, and home along it)
            if g.ort.z < SCHWER_QUER + 14.0 {
                g.zu(Zustand::RolltHeim(0));
            } else {
                let v = ROLLT[0];
                g.v = Vec3::new(s * v, 0.0, c * v);
            }
        }
    }
}

/// (what hovers) it leans the way it flies, so fast (rad/s)
fn neigen(g: &mut Geraet, tempo: f64) {
    let a = g.art();
    let (s, c) = sincos(g.kurs);
    let k = a.kurve * GRAD / a.tempo[2];
    let (nick, roll) = (-k * (g.v.x * s + g.v.z * c), k * (g.v.z * s - g.v.x * c));
    g.nick += clamp(nick - g.nick, -tempo * DT, tempo * DT);
    g.roll += clamp(roll - g.roll, -tempo * DT, tempo * DT);
}

/// the course round a circle and how fast it turns there: straight at it from afar, along it when it is there
fn kreisen(g: &Geraet, mitte: [f64; 2], r: f64, links: bool) -> (f64, f64) {
    let d = [mitte[0] - g.ort.x, mitte[1] - g.ort.z];
    let weit = sqrt(d[0] * d[0] + d[1] * d[1]).max(0.01);
    let zur_mitte = atan2(d[0], d[1]);
    let v = sqrt(g.v.x * g.v.x + g.v.z * g.v.z);
    let viertel = 0.5 * core::f64::consts::PI;
    let (neben, dreht) = if weit > r {
        let k = r / weit;
        (atan2(k, sqrt((1.0 - k * k).max(0.0))), v / r * clamp(1.0 - 3.0 * (weit - r) / r, 0.0, 1.0))
    } else {
        (viertel + viertel * 0.7 * (r - weit) / r, v / r)
    };
    if links { (zur_mitte - neben, dreht) } else { (zur_mitte + neben, -dreht) }
}

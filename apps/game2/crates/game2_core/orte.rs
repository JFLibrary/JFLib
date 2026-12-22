// orte -- the places of the game in the market quarter (apps/game2/content/spiel/orte.jfs): where it starts, the
// workshop (its frame in the town, the room, the corridor, the shop door with its two leaves), the lane beside it, the
// car's parking place, the people on the market, the quarter's bounds, the town's anchors it was read from.  Read once
// from the data file (daten.rs); everything else of the game that depends on the town comes from here, so moving the game
// onto another town changes that one file (content/spiel/lage.jfs checks it against the plan).
//
// The files give their places over the flat plan (y = 0: a pavement); here they are where the ground has them (gelaende.rs).
//
// Frames: the town's (x east, y up, z south, metres) and the workshop's house (the front at z = 0, x along the front,
// the house towards -z; Werkstatt::welt puts a point of it into the town).  A view direction [dx, dz] becomes a yaw in
// lib/game's and lib/physics' convention (yaw 0 looks along -Z, positive turns left): yaw = atan2(-dx, -dz).

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use physics::math::atan2;
use physics::{Iso, Quat, Vec3};

use crate::daten::{Daten, Wert};
use crate::gelaende::Gelaende;

/// the data file as built in
pub const ORTE_JFS: &str = include_str!("../../content/spiel/orte.jfs");

/// a place and where one looks from it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ort {
    pub ort: Vec3,
    /// the yaw (radians, lib/game's convention)
    pub gier: f64,
}

/// a leaf of the shop door in the house's frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fluegel {
    /// the hinge's axis through (x, z)
    pub angel: [f64; 2],
    /// the free edge's x
    pub frei: f64,
    /// +1: opens by turning about +y, -1: about -y
    pub auf: f64,
}

/// a box [lo, hi] in a frame placed in the town (`lage`): the shop door's leaves in the house's frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kasten {
    pub lage: Iso,
    pub lo: Vec3,
    pub hi: Vec3,
}

impl Kasten {
    /// is a point of the town inside (with `rand` metres of slack)
    pub fn innen(&self, p: Vec3, rand: f64) -> bool {
        let q = self.lage.inverse_transform_point(p);
        q.x >= self.lo.x - rand && q.x <= self.hi.x + rand && q.y >= self.lo.y - rand && q.y <= self.hi.y + rand && q.z >= self.lo.z - rand && q.z <= self.hi.z + rand
    }

    /// the box around it in the town (min, max)
    pub fn welt(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f64::INFINITY);
        let mut hi = Vec3::splat(f64::NEG_INFINITY);
        for i in 0..8 {
            let p = Vec3::new(if i & 1 == 0 { self.lo.x } else { self.hi.x }, if i & 2 == 0 { self.lo.y } else { self.hi.y }, if i & 4 == 0 { self.lo.z } else { self.hi.z });
            let w = self.lage.transform_point(p);
            lo = lo.min(w);
            hi = hi.max(w);
        }
        (lo, hi)
    }
}

/// the shop door of the workshop
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuer {
    pub fluegel: [Fluegel; 2],
    /// every part of the leaves lies in this box [x0, y0, z0, x1, y1, z1] (house frame)
    pub kasten: [f64; 6],
    /// the clear opening: width, height above the threshold
    pub licht: [f64; 2],
    pub schwelle: f64,
    /// where it is used (house frame)
    pub benutzen: [f64; 6],
}

/// the workshop: the house's frame in the market, the room behind the door
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Werkstatt {
    pub ursprung: Vec3,
    /// degrees about +y
    pub dreh: f64,
    pub raum: [f64; 6],
    pub flur: [f64; 6],
    pub tuer: Tuer,
    /// the lamps' light: colour, intensity (candela), range (m)
    pub licht_farbe: [f32; 3],
    pub licht_staerke: f32,
    pub licht_reichweite: f32,
}

impl Werkstatt {
    /// the rotation of the house's frame in the market
    pub fn drehung(&self) -> Quat {
        Quat::from_axis_angle(Vec3::Y, self.dreh * core::f64::consts::PI / 180.0)
    }

    /// the house's frame as a placement (rotate, then move)
    pub fn iso(&self) -> Iso {
        Iso::new(self.ursprung, self.drehung())
    }

    /// a point of the house in the market
    pub fn welt(&self, p: Vec3) -> Vec3 {
        self.ursprung + self.drehung().rotate(p)
    }

    /// a point of the market in the house
    pub fn haus(&self, p: Vec3) -> Vec3 {
        self.drehung().inverse_rotate(p - self.ursprung)
    }

    /// a box of the house [x0, y0, z0, x1, y1, z1] placed in the town
    pub fn kasten(&self, k: &[f64; 6]) -> Kasten {
        Kasten { lage: self.iso(), lo: Vec3::new(k[0], k[1], k[2]), hi: Vec3::new(k[3], k[4], k[5]) }
    }

    /// a box of the house [x0, y0, z0, x1, y1, z1] as the box around it in the town (min, max)
    pub fn kasten_welt(&self, k: &[f64; 6]) -> (Vec3, Vec3) {
        self.kasten(k).welt()
    }

    /// the box that holds every part of the shop door's leaves
    pub fn tuer_kasten(&self) -> Kasten {
        self.kasten(&self.tuer.kasten)
    }

    /// the floor of the room (y in the market)
    pub fn boden(&self) -> f64 {
        self.ursprung.y + self.raum[1]
    }

    /// the middle of the room on its floor (market)
    pub fn raum_mitte(&self) -> Vec3 {
        self.welt(Vec3::new(0.5 * (self.raum[0] + self.raum[3]), self.raum[1], 0.5 * (self.raum[2] + self.raum[5])))
    }

    /// is a point of the market inside the room (on its floor plan, between floor and ceiling)
    pub fn im_raum(&self, p: Vec3) -> bool {
        let h = self.haus(p);
        let r = &self.raum;
        h.x > r[0] && h.x < r[3] && h.z > r[2] && h.z < r[5] && h.y > r[1] - 0.1 && h.y < r[4]
    }
}

/// a person standing on the market
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub name: String,
    pub ort: Ort,
    /// the vest's colour (sRGB 0..1)
    pub weste: [f32; 3],
}

/// the lane beside the corner house of the style sample: in the workshop's house frame from x = ecke to ecke + breite,
/// from the front towards -z
#[derive(Clone, Debug, PartialEq)]
pub struct Gasse {
    pub name: String,
    pub ecke: f64,
    pub breite: f64,
}

/// every place of the game
#[derive(Clone, Debug, PartialEq)]
pub struct Orte {
    pub start: Ort,
    pub werkstatt: Werkstatt,
    pub gasse: Gasse,
    pub auto: Ort,
    pub leute: Vec<Person>,
    /// [x0, z0, x1, z1]
    pub grenze: [f64; 4],
    /// the town's anchors the file names (../stadt/README.md): points [x, y, z] and numbers (a yaw in degrees) by name
    pub anker: Vec<(String, Vec3)>,
    pub anker_zahlen: Vec<(String, f64)>,
    /// the town's ground: every height of the game's rules comes from it or from the baked collision
    pub gelaende: Arc<Gelaende>,
}

/// the yaw of a view direction [dx, dz]
pub fn gier_von(dx: f64, dz: f64) -> f64 {
    atan2(-dx, -dz)
}

fn hex(s: &str) -> Option<[f32; 3]> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0])
}

fn ort(w: &Wert, was: &str) -> Result<Ort, String> {
    let p = w.get("ort").and_then(|v| v.zahlen::<3>()).ok_or_else(|| format!("{was}: ort [x, y, z] fehlt"))?;
    let b = w.get("blick").and_then(|v| v.zahlen::<2>()).ok_or_else(|| format!("{was}: blick [dx, dz] fehlt"))?;
    if b[0] == 0.0 && b[1] == 0.0 {
        return Err(format!("{was}: ein Blick ohne Richtung"));
    }
    Ok(Ort { ort: Vec3::new(p[0], p[1], p[2]), gier: gier_von(b[0], b[1]) })
}

fn kasten(w: Option<&Wert>, was: &str) -> Result<[f64; 6], String> {
    let k = w.and_then(|v| v.zahlen::<6>()).ok_or_else(|| format!("{was}: [x0, y0, z0, x1, y1, z1] fehlt"))?;
    if !(k[0] < k[3] && k[1] < k[4] && k[2] < k[5]) {
        return Err(format!("{was}: die Ecken sind vertauscht"));
    }
    Ok(k)
}

impl Orte {
    /// the built-in file
    pub fn eingebaut() -> Result<Orte, String> {
        Orte::lesen(ORTE_JFS)
    }

    /// a data file's text -> the places (an error says what is missing or wrong)
    pub fn lesen(src: &str) -> Result<Orte, String> {
        let gelaende = Arc::new(Gelaende::eingebaut()?);
        let d = Daten::lesen(src).map_err(|e| format!("orte.jfs: {e}"))?;
        let get = |n: &str| d.get(n).ok_or_else(|| format!("orte.jfs: {n} fehlt"));
        let ort = |w: &Wert, was: &str| ort(w, was).map(|o| Ort { ort: gelaende.welt(o.ort), ..o });
        let start = ort(get("start")?, "start")?;
        let auto = ort(get("auto")?, "auto")?;
        let w = get("werkstatt")?;
        let u = w.get("ursprung").and_then(|v| v.zahlen::<3>()).ok_or("orte.jfs: werkstatt.ursprung fehlt")?;
        let dreh = w.get("dreh").and_then(|v| v.zahl()).ok_or("orte.jfs: werkstatt.dreh fehlt")?;
        let raum = kasten(w.get("raum"), "werkstatt.raum")?;
        let flur = kasten(w.get("flur"), "werkstatt.flur")?;
        let t = w.get("tuer").ok_or("orte.jfs: werkstatt.tuer fehlt")?;
        let fl = t.get("fluegel").and_then(|v| v.liste()).ok_or("orte.jfs: tuer.fluegel fehlt")?;
        if fl.len() != 2 {
            return Err(String::from("orte.jfs: tuer.fluegel: zwei Flügel"));
        }
        let mut fluegel = [Fluegel { angel: [0.0; 2], frei: 0.0, auf: 1.0 }; 2];
        for (k, f) in fl.iter().enumerate() {
            let a = f.get("angel").and_then(|v| v.zahlen::<2>()).ok_or("orte.jfs: fluegel.angel fehlt")?;
            let frei = f.get("frei").and_then(|v| v.zahl()).ok_or("orte.jfs: fluegel.frei fehlt")?;
            let auf = f.get("auf").and_then(|v| v.zahl()).ok_or("orte.jfs: fluegel.auf fehlt")?;
            fluegel[k] = Fluegel { angel: a, frei, auf: if auf < 0.0 { -1.0 } else { 1.0 } };
        }
        let licht = t.get("licht").and_then(|v| v.zahlen::<2>()).ok_or("orte.jfs: tuer.licht fehlt")?;
        let schwelle = t.get("schwelle").and_then(|v| v.zahl()).ok_or("orte.jfs: tuer.schwelle fehlt")?;
        let tuer = Tuer { fluegel, kasten: kasten(t.get("box"), "tuer.box")?, licht, schwelle, benutzen: kasten(t.get("benutzen"), "tuer.benutzen")? };
        let l = w.get("licht").ok_or("orte.jfs: werkstatt.licht fehlt")?;
        let farbe = l.get("farbe").and_then(|v| v.zahlen::<3>()).ok_or("orte.jfs: licht.farbe fehlt")?;
        let werkstatt = Werkstatt {
            ursprung: gelaende.welt(Vec3::new(u[0], u[1], u[2])),
            dreh,
            raum,
            flur,
            tuer,
            licht_farbe: [farbe[0] as f32, farbe[1] as f32, farbe[2] as f32],
            licht_staerke: l.get("staerke").and_then(|v| v.zahl()).ok_or("orte.jfs: licht.staerke fehlt")? as f32,
            licht_reichweite: l.get("reichweite").and_then(|v| v.zahl()).ok_or("orte.jfs: licht.reichweite fehlt")? as f32,
        };
        let mut leute = Vec::new();
        for p in get("leute")?.liste().ok_or("orte.jfs: leute ist keine Liste")? {
            let name = String::from(p.get("name").and_then(|v| v.text()).ok_or("orte.jfs: leute: name fehlt")?);
            let o = ort(p, &name)?;
            let weste = p.get("weste").and_then(|v| v.text()).and_then(hex).ok_or_else(|| format!("orte.jfs: {name}: weste \"#rrggbb\" fehlt"))?;
            leute.push(Person { name, ort: o, weste });
        }
        let grenze = get("grenze")?.zahlen::<4>().ok_or("orte.jfs: grenze [x0, z0, x1, z1] fehlt")?;
        let g = get("gasse")?;
        let gasse = Gasse {
            name: String::from(g.get("name").and_then(|v| v.text()).ok_or("orte.jfs: gasse.name fehlt")?),
            ecke: g.get("ecke").and_then(|v| v.zahl()).ok_or("orte.jfs: gasse.ecke fehlt")?,
            breite: g.get("breite").and_then(|v| v.zahl()).ok_or("orte.jfs: gasse.breite fehlt")?,
        };
        let (mut anker, mut anker_zahlen) = (Vec::new(), Vec::new());
        for (n, v) in get("anker")?.felder().ok_or("orte.jfs: anker ist kein Feld")? {
            if let Some(p) = v.zahlen::<3>() {
                anker.push((n.clone(), gelaende.welt(Vec3::new(p[0], p[1], p[2]))));
            } else if let Some(z) = v.zahl() {
                anker_zahlen.push((n.clone(), z));
            } else {
                return Err(format!("orte.jfs: anker.{n}: ein Punkt [x, y, z] oder eine Zahl"));
            }
        }
        Ok(Orte { start, werkstatt, gasse, auto, leute, grenze, anker, anker_zahlen, gelaende })
    }

    /// a named anchor of the town (a point)
    pub fn anker(&self, name: &str) -> Option<Vec3> {
        self.anker.iter().find(|(n, _)| n == name).map(|(_, p)| *p)
    }

    /// a named number of the anchors (a yaw in degrees)
    pub fn anker_zahl(&self, name: &str) -> Option<f64> {
        self.anker_zahlen.iter().find(|(n, _)| n == name).map(|(_, z)| *z)
    }
}

// bild_verkehr -- (wave 5) the traffic and the tram in the scene (szene.rs)
//
//   Stand    what a tick shows of them: taken from the game after each tick (von), between two ticks for a frame (zwischen)
//   Teile    their models on the GPU (fuhrpark.rs) and their instances; setzen puts them where a Stand says, once a frame
//
// Everything is shown one tick late, where it was when the tick began: the figure moves before the bodies do (spiel.rs, the order of a
// tick), so after a tick it stands on the tram as the tick found it; drawn with the tram's new place it would lag up to 12 cm
// behind the floor it stands on.

use alloc::string::String;

use game2_core::bahn::Bahn;
use game2_core::spiel::Spiel;
use physics::math::{atan2, clamp};
use physics::{Iso, Quat, Vec3};
use render3d::{Renderer, Scene};

use crate::fuhrpark::{um, Gefaehrt, Modell, Vorrat};
use crate::welt::Welt;

/// the tram as a tick shows it
#[derive(Clone, Copy, Debug)]
pub struct BahnBild {
    pub lage: Iso,
    /// the wheels' turn (radians)
    pub rad: f64,
    /// how far the gates are open, [left, right] on the way to the castle
    pub gitter: [f64; 2],
    /// the driver's way through the car (1: the platform towards the castle, -1: the other)
    pub platz: f64,
    /// the trolley pole's turn about its foot (0: trailing to the station, pi: to the castle) and how far it is pulled down
    pub stange: f64,
    pub gesenkt: f64,
    pub zum_schloss: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Stand {
    pub bahn: Option<BahnBild>,
}

fn bahn_bild(b: &Bahn) -> BahnBild {
    let m = &b.masse;
    let lage = b.lage(b.s_vor);
    // the pole: while the car runs its wheel lies on the wire over the rails behind it; at an end it is pulled down and swung round
    let pi = core::f64::consts::PI;
    let reich = physics::math::sqrt((m.stange[1] * m.stange[1] - (m.draht - m.stange[0]) * (m.draht - m.stange[0])).max(1.0));
    let am_draht = |zum_schloss: bool| {
        let (p, _) = b.linie.weg.bei(if zum_schloss { b.s_vor + reich } else { b.s_vor - reich });
        let q = lage.inverse_transform_point(Vec3::new(p[0], lage.pos.y, p[1]));
        // (the model's pole trails to -z: turned by g it points to (-sin g, -cos g))
        atan2(-q.x, -q.z)
    };
    let (stange, gesenkt) = if b.stange <= 0.0 {
        (am_draht(false), 0.0)
    } else if b.stange >= 1.0 {
        (am_draht(true), 0.0)
    } else {
        // (down in the first and up in the last tenth of the swing)
        let k = b.stange;
        (pi * k, 0.16 * (clamp(k / 0.1, 0.0, 1.0)).min(clamp((1.0 - k) / 0.1, 0.0, 1.0)))
    };
    BahnBild { lage, rad: b.s_vor / m.rad, gitter: b.gitter, platz: b.platz, stange, gesenkt, zum_schloss: b.richtung > 0 }
}

fn misch(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// two placements mixed (the second when they are far apart: a load, a vehicle gone and another come)
fn misch_iso(a: &Iso, b: &Iso, k: f64) -> Iso {
    if (a.pos - b.pos).length() > 3.0 { *b } else { Iso::new(a.pos.lerp(b.pos, k), game::nlerp(a.rot, b.rot, k)) }
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(l) = &s.leben else { return Stand::default() };
        Stand { bahn: Some(bahn_bild(&l.bahn)) }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let bahn = match (&a.bahn, &b.bahn) {
            (Some(x), Some(y)) if (x.lage.pos - y.lage.pos).length() < 3.0 => Some(BahnBild {
                lage: misch_iso(&x.lage, &y.lage, k),
                rad: misch(x.rad, y.rad, k),
                gitter: [misch(x.gitter[0], y.gitter[0], k), misch(x.gitter[1], y.gitter[1], k)],
                platz: misch(x.platz, y.platz, k),
                stange: x.stange + game::camera::wrap_angle(y.stange - x.stange) * k,
                gesenkt: misch(x.gesenkt, y.gesenkt, k),
                zum_schloss: y.zum_schloss,
            }),
            (_, y) => *y,
        };
        Stand { bahn }
    }
}

/// the tram's model: which part moves how
fn bahn_gruppe(name: &str) -> Option<&'static str> {
    const G: [&str; 9] = ["radsatz v", "radsatz h", "gitter vl", "gitter vr", "gitter hl", "gitter hr", "stange", "tafel schloss", "tafel bahnhof"];
    Some(G.iter().find(|g| name.starts_with(**g)).copied().unwrap_or("wagen"))
}

struct BahnTeile {
    modell: Modell,
    wagen: Gefaehrt,
    fahrer: Option<(Modell, Gefaehrt)>,
}

pub struct Teile {
    bahn: Option<BahnTeile>,
    masse: game2_core::bahn::Masse,
}

impl Teile {
    /// the vehicles of the traffic and the tram (the baked world only: the replica draws none).  A world baked before they were
    /// listed in modelle.txt has none of them: they are not drawn then
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Teile, String> {
        let e = |x: gpu::GpuError| alloc::format!("Verkehr: {x}");
        let mut v = Vorrat::default();
        let mut bahn = None;
        if let Some(doc) = welt.modell("bahn")? {
            let modell = Modell::neu(r, &mut v, &doc, &bahn_gruppe)?;
            let wagen = Gefaehrt::neu(s, &modell, &mut |k| v.stoff(r, &doc, k, [1.0; 3])).map_err(e)?;
            let mut fahrer = None;
            if let Some(d) = welt.modell("wagenfuehrer")? {
                let m = Modell::neu(r, &mut v, &d, &|_| Some("mann"))?;
                let g = Gefaehrt::neu(s, &m, &mut |k| v.stoff(r, &d, k, [1.0; 3])).map_err(e)?;
                fahrer = Some((m, g));
            }
            bahn = Some(BahnTeile { modell, wagen, fahrer });
        }
        // (the measurement and the pictures say what the models take)
        if crate::flag("--bench") || crate::flag("--verkehr-bilder") {
            crate::out(&alloc::format!("  Verkehr: {:.1} MB Texturen, {} Dreiecke in voller Feinheit\n", v.texel as f64 / 1e6, v.dreiecke));
        }
        Ok(Teile { bahn, masse: game2_core::bahn::Masse::eingebaut()? })
    }

    /// `takt`: the game's time in ticks, between two ticks a fraction (what moves by itself follows it: wheels, gaits)
    pub fn setzen(&mut self, _r: &mut Renderer, s: &mut Scene, st: &Stand, _takt: f64) -> gpu::Result<()> {
        if let Some(t) = &mut self.bahn {
            match &st.bahn {
                Some(b) => bahn_setzen(s, t, b, &self.masse)?,
                None => {
                    t.wagen.weg(s)?;
                    if let Some((_, g)) = &mut t.fahrer {
                        g.weg(s)?;
                    }
                }
            }
        }
        Ok(())
    }
}

fn bahn_setzen(s: &mut Scene, t: &mut BahnTeile, b: &BahnBild, m: &game2_core::bahn::Masse) -> gpu::Result<()> {
    let eins = [1.0f32; 3];
    let a = 0.5 * m.radstand;
    t.wagen.setzen(s, &t.modell, &mut |g| {
        let rad = |z: f64| b.lage.mul(&um(Vec3::new(0.0, m.rad, z), Quat::from_axis_angle(Vec3::X, b.rad)));
        // a gate folds towards the saloon: its scissors shrink along z about the post there
        let gitter = |auf: f64, vorn: bool| {
            let z = if vorn { m.einstieg[0] + 0.03 } else { -m.einstieg[0] - 0.03 };
            let k = 1.0 - 0.84 * auf;
            (b.lage.mul(&Iso::at(Vec3::new(0.0, 0.0, z * (1.0 - k)))), [1.0, 1.0, k as f32])
        };
        Some(match g {
            "radsatz v" => (rad(a), eins),
            "radsatz h" => (rad(-a), eins),
            "gitter vl" => gitter(b.gitter[0], true),
            "gitter hl" => gitter(b.gitter[0], false),
            "gitter vr" => gitter(b.gitter[1], true),
            "gitter hr" => gitter(b.gitter[1], false),
            "stange" => {
                let q = Quat::from_axis_angle(Vec3::Y, b.stange).mul(Quat::from_axis_angle(Vec3::X, -b.gesenkt));
                (b.lage.mul(&um(Vec3::new(0.0, m.stange[0], 0.0), q)), eins)
            }
            "tafel schloss" if !b.zum_schloss => return None,
            "tafel bahnhof" if b.zum_schloss => return None,
            _ => (b.lage, eins),
        })
    })?;
    // the driver: at the controls of the end he drives from; on his way through the car he walks from one to the other
    if let Some((fm, fg)) = &mut t.fahrer {
        let p = clamp(b.platz, -1.0, 1.0);
        let z = m.fahrer[1] * p;
        // (the saloon's floor is 26 cm higher)
        let hoch = clamp((m.kasten + 0.35 - z.abs()) / 0.35, 0.0, 1.0);
        let y = m.perron + (m.boden - m.perron) * hoch;
        // (he faces the way he drives, and the way he walks)
        let vorn = if p.abs() >= 1.0 { p > 0.0 } else { !b.zum_schloss };
        let dreh = Quat::from_axis_angle(Vec3::Y, if vorn { 0.0 } else { core::f64::consts::PI });
        let wo = b.lage.mul(&Iso::new(Vec3::new(m.fahrer[0] * p, y, z), dreh));
        fg.setzen(s, fm, &mut |_| Some((wo, eins)))?;
    }
    Ok(())
}

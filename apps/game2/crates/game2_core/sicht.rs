// sicht -- (Munster, military round 3) through what one looks at a vehicle's seat: the driver through a slit, periscopes or his cab's
// windscreen, the gunner through a telescope, over iron sights or at a screen
//
//   Fahrersicht   the driver's: how far his head turns, how wide he sees
//   Zielart       the gunner's
//   Bauart::fahrersicht, Bauart::zielart   which one a kind has: by what it is, or by its measures' FAHRERSICHT and ZIELART
//   Bauart::frei  how low and how high the gun may stand where the turret points, so that it stays out of its own vehicle's way
//
// The pictures' frames are src/visier.rs's.  A driver's slit and his periscopes are built into the hull: his head turns behind them, so the
// window moves over the picture the other way (visier.rs `fenster`).

use alloc::string::String;
use alloc::vec::Vec;

use physics::math::clamp;
use physics::Vec3;

use crate::bauart::{Antrieb, Art, Bauart};

const GRAD: f64 = core::f64::consts::PI / 180.0;

/// through what the driver looks
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fahrersicht {
    /// the visor's slit in thick steel
    Schlitz,
    /// a tracked vehicle's periscopes: one before him, one to each side
    Winkelspiegel,
    /// an armoured wheeled one's: larger, side by side
    Weit,
    /// an engineer vehicle whose blade stands before its periscopes: he drives with his head out of his hatch
    Luke,
    /// a cab or an open car: his own eyes, over the wheel through the windscreen, round about as he likes
    Kabine,
    /// an aircraft's cockpit
    Kanzel,
    /// beside a gun, in the open
    Freien,
}

/// how the gunner aims
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zielart {
    /// a telescope with its graticule: the marks say how far the shell drops
    Fernrohr,
    /// a sight that reckons by itself
    Rechner,
    /// an open machine gun: over its rear sight and its front sight
    Kimme,
    /// a weapon station on the roof: its camera's picture on a screen inside
    Station,
    /// the steady sight in an aircraft's nose
    Luft,
}

impl Fahrersicht {
    fn aus(n: &str) -> Option<Fahrersicht> {
        Some(match n {
            "schlitz" => Fahrersicht::Schlitz,
            "winkelspiegel" => Fahrersicht::Winkelspiegel,
            "weit" => Fahrersicht::Weit,
            "kabine" => Fahrersicht::Kabine,
            "luke" => Fahrersicht::Luke,
            _ => return None,
        })
    }

    /// how far his head turns: to each side, [down, up]
    pub fn kopf(self) -> (f64, [f64; 2]) {
        match self {
            Fahrersicht::Schlitz => (10.0 * GRAD, [-5.0 * GRAD, 5.0 * GRAD]),
            Fahrersicht::Winkelspiegel => (12.0 * GRAD, [-5.0 * GRAD, 5.0 * GRAD]),
            Fahrersicht::Weit => (28.0 * GRAD, [-7.0 * GRAD, 7.0 * GRAD]),
            Fahrersicht::Luke | Fahrersicht::Kabine | Fahrersicht::Kanzel | Fahrersicht::Freien => (115.0 * GRAD, [-62.0 * GRAD, 45.0 * GRAD]),
        }
    }

    /// the vertical field of view when the game's own is `feld`
    pub fn feld(self, feld: f64) -> f64 {
        match self {
            Fahrersicht::Schlitz | Fahrersicht::Winkelspiegel => 34.0 * GRAD,
            Fahrersicht::Weit => 42.0 * GRAD,
            _ => feld,
        }
    }

    /// nothing nearer than this is drawn (m): behind a periscope its own housing would stand before the eye (`fahrerauge`)
    pub fn ab(self) -> f64 {
        match self {
            Fahrersicht::Schlitz => 0.40,
            Fahrersicht::Winkelspiegel | Fahrersicht::Weit => 0.42,
            Fahrersicht::Kanzel | Fahrersicht::Luke => 0.10,
            Fahrersicht::Kabine | Fahrersicht::Freien => 0.05,
        }
    }

    /// what one sees through is built into the hull, the head turns behind it
    pub fn im_stahl(self) -> bool {
        matches!(self, Fahrersicht::Schlitz | Fahrersicht::Winkelspiegel | Fahrersicht::Weit)
    }
}

impl Zielart {
    fn aus(n: &str) -> Option<Zielart> {
        Some(match n {
            "fernrohr" => Zielart::Fernrohr,
            "rechner" => Zielart::Rechner,
            "kimme" => Zielart::Kimme,
            "station" => Zielart::Station,
            _ => return None,
        })
    }
}

/// what the measures say of the two (bauart.rs `Bauart::aus`)
pub fn lesen(fahrer: Option<&str>, ziel: Option<&str>) -> Result<(Option<Fahrersicht>, Option<Zielart>), String> {
    let f = fahrer.map(|n| Fahrersicht::aus(n).ok_or_else(|| alloc::format!("FAHRERSICHT: {n}"))).transpose()?;
    let z = ziel.map(|n| Zielart::aus(n).ok_or_else(|| alloc::format!("ZIELART: {n}"))).transpose()?;
    Ok((f, z))
}

impl Bauart {
    pub fn fahrersicht(&self) -> Fahrersicht {
        if let Some(f) = self.sichten.0 {
            return f;
        }
        match self.antrieb {
            Antrieb::Luft => Fahrersicht::Kanzel,
            _ if self.gezogen.is_some() => Fahrersicht::Freien,
            // (a civil one's cab has windows, on tracks too)
            _ if self.zivil.is_some() => Fahrersicht::Kabine,
            _ if self.art == Art::Tiger => Fahrersicht::Schlitz,
            Antrieb::Kette => Fahrersicht::Winkelspiegel,
            // (one looks into a car with seats; what is armoured all round has none in its measures)
            Antrieb::Rad if !self.insassen.is_empty() || self.gabel.is_some() => Fahrersicht::Kabine,
            Antrieb::Rad => Fahrersicht::Weit,
        }
    }

    pub fn zielart(&self) -> Zielart {
        if let Some(z) = self.sichten.1 {
            return z;
        }
        // (its first weapon a machine gun: on a mount one stands behind, or on a station with its camera beside it)
        let mg = self.w.waffen.first().is_some_and(|w| w.rohrwaffe() && w.kaliber < 14.0);
        if self.luft.is_some() {
            Zielart::Luft
        } else if mg {
            if self.optik.x.abs() < 0.04 { Zielart::Kimme } else { Zielart::Station }
        } else if self.w.rechner {
            Zielart::Rechner
        } else {
            Zielart::Fernrohr
        }
    }

    /// where the driver's eye is when his head is turned to the side by `gier`: a neck behind it.  Behind a periscope he sits inside the
    /// hull, a good hand's breadth behind its glass (SEHSCHLITZ is the glass)
    pub fn fahrerauge(&self, gier: f64) -> Vec3 {
        match self.fahrersicht() {
            Fahrersicht::Kabine | Fahrersicht::Luke => {}
            Fahrersicht::Winkelspiegel | Fahrersicht::Weit => return self.sehschlitz - Vec3::Z * 0.25,
            _ => return self.sehschlitz,
        }
        let (s, c) = physics::math::sincos(gier);
        self.sehschlitz + Vec3::new(0.09 * s, 0.0, 0.09 * (c - 1.0))
    }
}

// ---- where a gun may point ------------------------------------------------------------------------------------------------------------

/// what a gun's own vehicle leaves free: for every fifth degree of the turret's turn (0 ahead, to the left) the lowest and the highest the
/// gun may stand (radians); lowest above highest: nothing is free there.  Empty: free all round.  Reckoned from the baked models
/// (`game2 --schussfeld`, src/t_visiere.rs); its test says when the file is older than a model
pub fn schussfeld(datei: &str) -> Result<Vec<[f64; 2]>, String> {
    let text = include_str!("../../content/fahrzeuge/schussfeld.txt");
    let Some(zeile) = text.lines().find_map(|z| z.strip_prefix(datei).and_then(|r| r.strip_prefix(':'))) else { return Ok(Vec::new()) };
    let mut v = Vec::new();
    for w in zeile.split_whitespace() {
        let zahl = |s: &str| s.parse::<i32>().map(|k| f64::from(k) * GRAD);
        let paar = w.split_once('/').ok_or_else(|| alloc::format!("schussfeld.txt: {datei}: {w}"))?;
        v.push([zahl(paar.0), zahl(paar.1)].into_iter().collect::<Result<Vec<f64>, _>>().map_err(|e| alloc::format!("schussfeld.txt: {datei}: {w}: {e}"))?);
    }
    if v.len() != FELDER {
        return Err(alloc::format!("schussfeld.txt: {datei}: {} statt {FELDER}", v.len()));
    }
    Ok(v.into_iter().map(|p| [p[0], p[1]]).collect())
}

/// the table's places round the turret, the angle between two
pub const FELDER: usize = 72;
pub const FELD_JE: f64 = 5.0 * GRAD;

impl Bauart {
    /// the lowest and the highest the gun may stand with the turret there; None: no height is free
    pub fn frei(&self, turm: f64) -> Option<[f64; 2]> {
        let ganz = self.w.rohr;
        if self.schussfeld.len() != FELDER {
            return Some(ganz);
        }
        let x = turm / FELD_JE;
        // (rounded down)
        let k = x as i64 - i64::from(x < 0.0);
        let u = clamp(x - k as f64, 0.0, 1.0);
        let bei = |k: i64| self.schussfeld[k.rem_euclid(FELDER as i64) as usize];
        let (a, b) = (bei(k), bei(k + 1));
        // (a place holds for half a step to either side of it)
        let (a, b) = match (a[0] > a[1], b[0] > b[1]) {
            (false, false) => (a, b),
            (false, true) if u < 0.5 => (a, a),
            (true, false) if u >= 0.5 => (b, b),
            _ => return None,
        };
        let q = [(a[0] + (b[0] - a[0]) * u).max(ganz[0]), (a[1] + (b[1] - a[1]) * u).min(ganz[1])];
        (q[0] <= q[1]).then_some(q)
    }

    /// how far an aircraft's gun turns to the right (negative) and to the left: one that hangs beside the fuselage hardly towards it
    pub fn kanone_seiten(&self) -> [f64; 2] {
        let (w, innen) = (self.w.schwenk, (2.5 * GRAD).min(self.w.schwenk));
        [if self.turm_x > 0.5 { -innen } else { -w }, if self.turm_x < -0.5 { innen } else { w }]
    }
}

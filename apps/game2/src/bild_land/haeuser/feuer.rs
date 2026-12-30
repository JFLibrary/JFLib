// bild_land/haeuser/feuer -- buildings that burn: flames where the fire has got to (from the roof down: game2_core zerstoerung/feuer.rs), the column over them,
// thin smoke out of what glows afterwards.  At the dozen that are nearest; the scene's ready-made effects (bild_rauch.rs), nothing counts in the game
//
//   Feuerbild::setzen   once a picture
//   Feuerbild::staub    the dust where pieces of buildings come down
//   verkohlt, front     did it burn so far that its inside is black; down to which height over its floor

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::nebel::{self, Fahne};
use game2_core::spiel::{DT, TAKTE};
use game2_core::zerstoerung::auflage::Schuttart;
use game2_core::zerstoerung::{HausNr, Klasse, Schaden, Staub};
use physics::math::clamp;
use physics::Vec3;
use render3d::effects::{Dose, Effect, Source};
use render3d::Scene;

use super::kaputt::Karte;
use crate::bild_rauch::Rauch;

/// so many at once, no farther than this (m)
const VIELE: usize = 12;
const FERN: f64 = 10_500.0;
/// flames no farther than this
const FLAMMEN: f64 = 2_500.0;
/// how long it smokes after it burnt (s): less and less
const GLUT: f64 = 3_000.0;

/// did it burn so that one sees it
pub fn verkohlt(s: &Schaden) -> bool {
    s.klasse == Klasse::Ausgebrannt || s.brand.is_some_and(|b| b.weit >= 0.15)
}

/// what its walls look like from outside: None as they were, dusty, black with soot (two of three that burnt out)
pub fn russig(nr: HausNr, s: &Schaden) -> Option<bool> {
    let aus = s.klasse == Klasse::Ausgebrannt || s.brand.is_some_and(|b| b.weit >= 0.55);
    (s.klasse >= Klasse::DachWeg || verkohlt(s)).then(|| aus && super::form::wuerfel(nr.1 ^ 0x50_07, nr.0 as u32) < 0.65)
}

/// down to where it burnt, of a building so high (m over its floor)
pub fn front(s: &Schaden, hoch: f32) -> f32 {
    match s.brand {
        Some(b) if s.klasse < Klasse::Ausgebrannt || b.weit < 1.0 => hoch + 1.0 - (hoch + 2.6) * (b.weit * 1.05).min(1.0),
        _ => -1.6,
    }
}

struct Eines {
    /// flames in two places, its column (the lowest piece first), thin smoke
    flammen: [Source; 2],
    saeule: Saeule,
    glut: Source,
}

const STUFEN: usize = 5;

/// its pieces, how large the lowest was in the last picture (0: it was not there)
type Saeule = ([Source; STUFEN], f64);

/// the column over a fire; from afar (`fern`) pieces one over the other, each begins where the smoke of the one below has got to by half its life, larger,
/// greyer, thinner.  (Effect::Pyre grows wide by its size, tall only by its root: a single one as tall is a cloud)
fn saeule(s: &mut Scene, rauch: &mut Rauch, (quellen, vorher): &mut Saeule, fuss: Vec3, gross: f64, stark: f64, ton: f32, fern: f64, uhr: f64, seit: f64) -> gpu::Result<()> {
    // (it stands there already when one comes near, or looks from elsewhere all at once)
    let sofort = gross > 1.5 * *vorher;
    *vorher = gross;
    let mut unten = fuss;
    for (i, q) in quellen.iter_mut().enumerate() {
        let (g, k, hell) = [(1.0, 1.0, 1.0), (1.25, 0.70 * fern, 1.4), (1.55, 0.56 * fern, 1.9), (1.9, 0.45 * fern, 2.4), (2.3, 0.36 * fern, 3.0)][i];
        // (less of it are single balls)
        let k = if i > 0 && stark * k < 0.3 { 0.0 } else { k };
        if k > 0.0 {
            let dt = if sofort { rauch.dt.max(seit.min(19.0 * physics::math::sqrt(gross * g))) } else { rauch.dt };
            rauch.fx.run(s, q, &Dose::new(unten.to_array()).sized(gross * g).strong(stark * k).tinted([(ton * hell).min(4.5); 3]), dt)?;
        }
        let f = Fahne::saeule(gross * g);
        unten = nebel::zieht(&f, unten, 0.5 * f.leben, uhr);
    }
    Ok(())
}

#[derive(Default)]
pub struct Feuerbild {
    alle: BTreeMap<HausNr, Eines>,
    /// which burn or glow, for which state of the damage
    liste: Vec<HausNr>,
    lauf: u32,
    /// dust that rises: of which piece, since which tick
    wolken: Vec<(Staub, u64, Source)>,
    /// up to which piece it was seen (none: no picture yet)
    gesehen: Option<u32>,
    /// what comes down together: by squares of eight metres how much since its last cloud (m³), about where, since when, when that cloud was
    schwall: BTreeMap<(i32, i32), (f64, Vec3, u64)>,
}

/// so much (m³) makes one of the great clouds that hide a falling house, no sooner one after another (ticks) in a place
const SCHWALL: f64 = 1.8;
const ABSTAND: u64 = 9;

/// clouds of dust that rise at once, no farther than this (m), for how long (ticks)
const WOLKEN: usize = 22;
const STAUBFERN: f64 = 1_500.0;
const STEIGT: u64 = 48;

impl Feuerbild {
    /// what came down since the last picture: each gives off dust for a moment, of its own colour
    pub fn staub(&mut self, s: &mut Scene, rauch: &mut Rauch, liste: &[Staub], takt: u64, auge: Vec3) -> gpu::Result<()> {
        let neu = liste.last().map_or(0, |q| q.nr);
        // (the first picture of a town that fell long ago; a new game)
        let bis = self.gesehen.filter(|b| *b <= neu).unwrap_or(neu);
        self.gesehen = Some(neu);
        for q in liste.iter().filter(|q| q.nr > bis && q.menge > 0.05 && (q.ort - auge).length() < STAUBFERN) {
            let g = |v: f64| ((v + 1e6) / 8.0) as i32;
            let e = self.schwall.entry((g(q.ort.x), g(q.ort.z))).or_insert((0.0, q.ort, 0));
            e.0 += q.menge as f64;
            e.1 = e.1 + (q.ort - e.1) * (q.menge as f64 / e.0).min(1.0);
            // (many that fall in one place make one large cloud)
            if let Some(w) = self.wolken.iter_mut().find(|w| (w.0.ort - q.ort).length() < 2.5 && takt < w.1 + STEIGT / 2) {
                w.0.menge += q.menge;
                continue;
            }
            if self.wolken.len() >= WOLKEN {
                let Some(k) = (0..self.wolken.len()).min_by(|a, b| self.wolken[*a].0.menge.total_cmp(&self.wolken[*b].0.menge)).filter(|k| self.wolken[*k].0.menge < q.menge) else { continue };
                self.wolken.swap_remove(k);
            }
            self.wolken.push((*q, takt, Source::new(Effect::Wake)));
        }
        // ---- a wall, a roof, a whole house: its dust stands as high as it did, and drifts off in ten seconds
        for e in self.schwall.values_mut().filter(|e| e.0 >= SCHWALL && takt >= e.2 + ABSTAND) {
            let gross = clamp(0.62 + 0.11 * landstrich::math::sqrt(e.0 as f32) as f64, 0.8, 1.5);
            let mut d = Dose::new((e.1 + Vec3::new(0.0, 1.2, 0.0)).to_array()).sized(gross).strong(clamp(0.45 + 0.05 * e.0, 0.5, 1.1)).tinted([2.35, 2.30, 2.28]);
            d.ground = Some(e.1.y);
            rauch.fx.once(s, Effect::Pall, &d)?;
            (e.0, e.2) = (0.0, takt);
        }
        self.schwall.retain(|_, e| takt >= e.2 && (e.2 == 0 || takt < e.2 + 600));
        self.wolken.retain(|w| takt >= w.1 && takt < w.1 + STEIGT);
        for (q, seit, quelle) in &mut self.wolken {
            let k = 1.0 - (takt - *seit) as f64 / STEIGT as f64;
            let ton = match q.art {
                Schuttart::Ziegel => [1.12, 1.02, 0.98],
                Schuttart::Stein | Schuttart::Beton => [1.05, 1.16, 1.42],
                Schuttart::Holz => [0.80, 0.80, 0.84],
                Schuttart::Blech => [0.72, 0.78, 0.95],
                Schuttart::Erde => [0.85, 0.80, 0.75],
            };
            let gross = clamp(0.62 + 0.42 * landstrich::math::sqrt(q.menge) as f64, 0.6, 2.4);
            let stark = 1.6 * clamp(0.5 + 0.5 * q.menge as f64, 0.5, 2.6) * clamp(q.tempo as f64 / 8.0, 0.4, 1.3) * (0.35 + 0.65 * k);
            let ort = q.ort + Vec3::new(0.0, 0.4, 0.0);
            let mut d = Dose::new(ort.to_array()).sized(gross).strong(stark).tinted(ton);
            d.ground = Some(q.ort.y);
            rauch.fx.run(s, quelle, &d, rauch.dt)?;
        }
        Ok(())
    }

    pub fn setzen(&mut self, s: &mut Scene, rauch: &mut Rauch, land: Land, (lauf, karte): &(u32, alloc::sync::Arc<Karte>), takt: u64, auge: Vec3) -> gpu::Result<()> {
        if self.lauf != *lauf {
            self.lauf = *lauf;
            self.liste = karte.iter().filter(|h| h.1.brand.is_some()).map(|h| *h.0).collect();
        }
        if self.liste.is_empty() {
            self.alle.clear();
            return Ok(());
        }
        let mitte = |nr: &HausNr| {
            let o = &land.0.orte[nr.0 as usize];
            let h = &o.bestand.haeuser[nr.1 as usize];
            Vec3::new((o.x + h.x) as f64, o.bestand.lage.null(nr.1 as usize) as f64, (o.z + h.z) as f64)
        };
        let mut nah: Vec<(f64, HausNr)> = self.liste.iter().map(|n| ((mitte(n) - auge).length(), *n)).filter(|q| q.0 < FERN).collect();
        // (one that burns before one that only smokes any more: from afar the columns over a town are its fires)
        let brennt = |n: &HausNr| karte.get(n).and_then(|s| s.brand).is_some_and(|b| b.weit < 1.0);
        let v = |q: &(f64, HausNr)| if brennt(&q.1) { q.0 } else { 3.0 * q.0 + 60.0 } * if self.alle.contains_key(&q.1) { 0.85 } else { 1.0 };
        nah.sort_by_cached_key(|q| (v(q) * 100.0) as u64);
        // ---- the farther off, the farther apart they stand; one stands for the fires about it, so much larger
        let mut saeulen: Vec<(f64, HausNr, Vec3, f64)> = Vec::with_capacity(VIELE);
        for (weit, nr) in nah {
            let (ort, viele) = (mitte(&nr), saeulen.len() == VIELE);
            let bei = |q: &(f64, HausNr, Vec3, f64)| (q.2 - ort).length();
            let naechste = saeulen.iter_mut().min_by(|a, b| bei(a).total_cmp(&bei(b)));
            if let Some(q) = naechste.filter(|q| viele || bei(q) < clamp(0.035 * (weit - 500.0), 0.0, 330.0)) {
                // (over a town where nothing burns any more what glows adds up: hundreds of houses that burnt out smoke for an hour)
                q.3 += if brennt(&nr) { 1.0 } else if brennt(&q.1) { 0.0 } else { 0.2 };
            } else {
                saeulen.push((weit, nr, ort, 1.0));
            }
        }
        self.alle.retain(|n, _| saeulen.iter().any(|q| q.1 == *n));
        for (weit, nr, _, feuer) in saeulen {
            let Some((b, schaden)) = karte.get(&nr).and_then(|s| Some((s.brand?, s))) else { continue };
            let o = &land.0.orte[nr.0 as usize];
            let h = &o.bestand.haeuser[nr.1 as usize];
            let neu = !self.alle.contains_key(&nr);
            let e = self.alle.entry(nr).or_insert_with(|| Eines { flammen: [Source::new(Effect::Fire), Source::new(Effect::Fire)], saeule: (core::array::from_fn(|_| Source::new(Effect::Pyre)), 0.0), glut: Source::new(Effect::Smoke) });
            let fuss = mitte(&nr);
            let gross = clamp(h.r as f64 / 7.0, 0.8, 2.2);
            let seit = takt.saturating_sub(b.seit) as f64 / TAKTE as f64;
            // (many together carry each other up: from afar one tall dark cloud over the town)
            let fern = (1.5 * physics::math::sqrt(feuer)).min(clamp(1.0 + (weit - 600.0) / 700.0, 1.0, 9.0));
            // (that is mostly its height: `saeule`)
            let (fern, hoeher) = (1.0 + 0.40 * (fern - 1.0).max(0.0), clamp((weit - 700.0) / 1_800.0, 0.0, 1.0));
            let uhr = takt as f64 * DT;
            let hoechst = o.bestand.teile(h).iter().map(|t| t.first()).fold(0.0f32, f32::max);
            if b.weit < 1.0 {
                // ---- it catches, stands, goes down to the ground
                let k = clamp(seit / 40.0, 0.15, 1.0) * clamp(3.0 * (1.02 - b.weit as f64), 0.25, 1.0);
                let y = front(schaden, hoechst).max(0.6) as f64;
                let t = &o.bestand.teile(h)[0];
                // (never over what still stands there: by quarters, Schaden::hoch; what fell burns on the heap)
                let steht = |viertel: usize| if schaden.hoch.iter().all(|h| *h <= 0.0) && schaden.klasse < Klasse::DachWeg { y } else { y.min((schaden.hoch[viertel] as f64 - 0.4).max(0.7)) };
                let hoch = (0..4).map(steht).fold(0.0f64, f64::max);
                for i in 0..2 {
                    if weit < FLAMMEN {
                        // (it walks along the building)
                        let g = 0.55 * landstrich::math::sin(0.011 * seit as f32 + 2.4 * i as f32 + nr.1 as f32) as f64 + if i == 0 { -0.35 } else { 0.35 };
                        let (a, q) = (0.5 * t.breit as f64 * clamp(g, -0.85, 0.85), 0.22 * t.tief as f64 * if i == 0 { 1.0 } else { -1.0 });
                        let p = Vec3::new((o.x + t.x) as f64 + a * -t.hin.1 as f64 + q * t.hin.0 as f64, fuss.y + steht(if q > 0.0 { 0 } else { 2 } + usize::from(a < 0.0)), (o.z + t.z) as f64 + a * t.hin.0 as f64 + q * t.hin.1 as f64);
                        rauch.fx.run(s, &mut e.flammen[i], &Dose::new(p.to_array()).sized(2.4 * gross).strong(k), rauch.dt)?;
                    }
                }
                saeule(s, rauch, &mut e.saeule, fuss + Vec3::new(0.0, hoch + 1.5, 0.0), 1.25 * gross * fern, 0.35 + 0.65 * k, 1.0, hoeher, uhr, seit)?;
            } else {
                // ---- embers under what fell in
                let k = clamp(1.0 - (seit - 300.0) / GLUT, 0.0, 1.0);
                if k > 0.0 {
                    let y = clamp(0.25 * schaden.hoch.iter().fold(0.0f32, |a, h| a.max(*h)) as f64, 0.6, 3.0);
                    let (y, stark) = (fuss + Vec3::new(0.0, y, 0.0), 0.55 * k * k + 0.10);
                    let dt = if neu { rauch.dt.max(seit.min(10.0 * physics::math::sqrt(1.5 * gross))) } else { rauch.dt };
                    rauch.fx.run(s, &mut e.glut, &Dose::new(y.to_array()).sized(1.5 * gross).strong(stark).tinted([2.6; 3]), dt)?;
                    let (g, stark) = (1.1 * gross * fern, 1.3 * stark * hoeher);
                    if stark > 0.3 {
                        saeule(s, rauch, &mut e.saeule, y, g, stark, 2.2, hoeher, uhr, seit)?;
                    } else if !neu {
                        e.saeule.1 = g;
                    }
                }
            }
        }
        Ok(())
    }
}

// bild_rauch -- (engine wave 1) the game's smoke, dust and fire out of render3d's ready-made effects (effects.rs): what both parts share
//
//   Rauch      the effects of a scene, its clock (the game's time, going on only), the lights of what burns together with the scene's own
//   boden_staub  (Munster) the colour of the ground's dust and how much of it there is, by what grows there

use alloc::vec::Vec;

use game2_core::munster::Gelaende;
use game2_core::nebel::{self, Wirbel};
use game2_core::spiel::DT;
use physics::math::{clamp, sqrt};
use render3d::effects::{Effect, Effects};
use render3d::{Gusts, Light, Scene, Stir};

/// (Munster) the game's stirred air as render3d takes it
pub fn stir(w: &Wirbel) -> Stir {
    let mut x = Stir::new(w.ort.to_array(), (w.r * sqrt(w.stark)) as f32);
    (x.height, x.spin, x.lift, x.along) = (w.hoch as f32, (w.dreh * w.stark) as f32, (w.hub * w.stark) as f32, w.mit.map(|v| (v * w.stark) as f32));
    x
}

/// the most lights of smoke and fire at once
const LICHTER: usize = 10;

pub struct Rauch {
    pub fx: Effects,
    /// the scene's clock and the game's tick it last saw
    pub uhr: f64,
    takt: f64,
    /// for how much time this frame makes smoke (s)
    pub dt: f64,
    /// the scene's own lights (lamps): those of the fires join them
    lampen: Vec<Light>,
    leuchtet: bool,
    /// what else shines in this frame (a jet's burner, flares)
    pub eigene: Vec<Light>,
    /// (2026-12-22) the part of the scene's exposure that is the light's own number (luft.rs, Licht::stufe)
    pub stufe: f32,
}

impl Rauch {
    pub fn neu(s: &mut Scene, teilchen: u32, fein: Option<&render3d::SmokeDetail>, effekte: &[Effect]) -> gpu::Result<Rauch> {
        s.set_particles(teilchen)?;
        // ((2026-12-22) the wind comes in gusts and blows more strongly higher up)
        s.set_gusts(Some(&Gusts::new()))?;
        Ok(Rauch { fx: Effects::new(s, fein, effekte)?, uhr: 0.0, takt: f64::NAN, dt: 0.0, lampen: s.lights().to_vec(), leuchtet: false, eigene: Vec::new(), stufe: 1.0 })
    }

    /// the first picture of it is still to come
    pub fn erstes(&self) -> bool {
        !self.takt.is_finite()
    }

    /// the clock goes on to a tick of the game -> the seconds since the last picture (a script's run draws seldom: what was in the air
    /// then has gone meanwhile), at most a quarter of one to make smoke for
    pub fn weiter(&mut self, s: &mut Scene, takt: f64) -> (f64, f64) {
        let lang = if self.takt.is_finite() { clamp((takt - self.takt) * DT, 0.0, 60.0) } else { 0.0 };
        self.takt = takt;
        self.uhr += lang;
        s.set_time(self.uhr);
        self.dt = lang.min(0.25);
        (lang, self.dt)
    }

    /// (Munster) the gusts and what stirs the smoke as the game has them (nebel.rs): what the picture shows hides from the crews too
    pub fn wetter(&mut self, s: &mut Scene, uhr: f64, wirbel: &[Wirbel]) -> gpu::Result<()> {
        let mut g = Gusts::new();
        (g.strength, g.rise, g.clock) = (nebel::BOEEN as f32, nebel::STEIGT as f32, uhr - self.uhr);
        s.set_gusts(Some(&g))?;
        s.set_stirs(&wirbel.iter().map(stir).collect::<Vec<_>>())
    }

    /// the end of a frame's smoke: what flies on, the lights of what burns into the scene
    pub fn lichter(&mut self, s: &mut Scene, lang: f64, auge: [f64; 3]) -> gpu::Result<()> {
        let mut l = self.fx.frame(s, lang, auge, LICHTER)?;
        l.append(&mut self.eigene);
        // (at dusk the picture is exposed many times as long: a fire that lights its surroundings by day would wash them out)
        let k = 1.0 / (s.exposure() / self.stufe).max(1.0) as f64;
        let k = (sqrt(k) * sqrt(sqrt(k))) as f32;
        for x in &mut l {
            x.intensity *= k;
        }
        if !l.is_empty() || self.leuchtet {
            self.leuchtet = !l.is_empty();
            l.splice(0..0, self.lampen.iter().copied());
            s.set_lights(&l)?;
        }
        Ok(())
    }
}

/// (the region) is a place paved: a road's or a street's surface, a yard's.  Asked often for the same places: the last ones are kept
fn befestigt(l: &'static landstrich::Landstrich, x: f64, z: f64) -> bool {
    use landstrich::typen::Grund;
    use landstrich::wege::{Art, Streifen};
    static ZULETZT: rt::sync::SpinLock<alloc::collections::BTreeMap<(i32, i32), bool>> = rt::sync::SpinLock::new(alloc::collections::BTreeMap::new());
    let k = ((x * 0.5) as i32, (z * 0.5) as i32);
    if let Some(b) = ZULETZT.lock().get(&k) {
        return *b;
    }
    let (px, pz) = (x as f32, z as f32);
    let ist = match l.wege.an(px, pz) {
        Some(s) => s.was != Streifen::Gruen && s.was != Streifen::Mittelgruen && s.was != Streifen::Bankett && !matches!(s.art, Art::Feldweg | Art::Waldweg),
        None => l.ortskorb.an(px, pz).iter().filter_map(|&n| {
            let o = &l.orte[n as usize];
            let q = (px - o.x, pz - o.z);
            // (later ones lie over earlier ones)
            o.bestand.flaechen.iter().rev().find(|f| landstrich::siedlung::geo::drin(&f.ecken, q)).map(|f| matches!(f.art, Grund::Pflaster | Grund::Asphalt | Grund::Parkplatz | Grund::Beton | Grund::Vorfeld | Grund::Verbund | Grund::Platten | Grund::Ladezone | Grund::Landeplatz | Grund::Startbahn))
        }).any(|b| b),
    };
    let mut v = ZULETZT.lock();
    if v.len() > 4000 {
        v.clear();
    }
    v.insert(k, ist);
    ist
}

/// (Munster) the dust of the ground at a place: its colour against the effects' own (dry sand), how much of it there is (0 .. 1)
pub fn boden_staub(g: &Gelaende, x: f64, z: f64) -> ([f32; 3], f64) {
    if g.beton_da(x, z) {
        return ([0.95, 1.0, 1.15], 0.12);
    }
    if g.land.is_some_and(|l| befestigt(l.0, x, z)) {
        return ([0.86, 0.94, 1.12], 0.10);
    }
    let [heide, gras, sand, erde] = g.boden(x, z).map(|v| v as f64 / 255.0);
    let wie_viel = 0.42 * heide + 0.48 * gras + 1.0 * sand + 0.80 * erde;
    let k = (heide + gras + sand + erde).max(1e-3);
    let misch = |c: [f64; 4]| ((c[0] * heide + c[1] * gras + c[2] * sand + c[3] * erde) / k) as f32;
    ([misch([0.80, 0.88, 1.12, 0.62]), misch([0.76, 0.86, 1.08, 0.56]), misch([0.80, 0.78, 1.00, 0.50])], clamp(wie_viel, 0.0, 1.0))
}

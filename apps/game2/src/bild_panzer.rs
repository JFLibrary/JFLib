// bild_panzer -- (experiment) the Tiger in the scene (szene.rs): its model's groups (content/fahrzeuge/tiger.jfs teile=1, each in its own
// frame) put where game2_core's panzer.rs says, and what flies about it: the flash, the smoke, the dust
//
//   Teile     the groups' meshes on the GPU and their instances: the hull, the turret, the mantlet, the barrel (it runs back), the hatch,
//             the aerial, 16 road wheels on their arms, the sprockets, the idlers, 2 x 96 links
//   setzen    once a frame: every instance where a Stand says, the particles of what happened since the last frame
//
// The right side's wheels and arms are the left ones turned by 180 degrees (its arms lead, the left ones trail, as on the real one).
// The particles run by the scene's clock (Scene::set_time), which only goes on while there is a Tiger; szene.rs keeps the automatic
// exposure where its first picture put it, as it is without that clock.

use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::{self, kettenweg, rohr_iso, turm_iso, Stand, ACHSEN, GLIEDER};
use game2_core::spiel::DT;
use physics::math::{clamp, sqrt};
use physics::{Iso, Quat, Vec3};
use render3d::{Emitter, EmitterId, Instance, InstanceId, Light, ParticleBlend, ParticleShape, Renderer, Scene, Transform};

use crate::fuhrpark::{transform, Lader, Modell, Vorrat};
use crate::welt::Welt;

/// the model's name in content/modelle.txt
pub const NAME: &str = "tiger";

/// the groups by the beginning of their parts' names (the longer names first)
const GRUPPEN: [&str; 13] = ["wanne", "bugmg", "turm", "rohr", "laufrad a", "laufrad b", "lauf", "luke", "antenne", "treibrad", "leitrad", "kette", "schwinge"];

fn gruppe(name: &str) -> Option<&'static str> {
    GRUPPEN.iter().find(|g| name.starts_with(**g) && name[g.len()..].starts_with(' ')).copied()
}

/// room for the particles that live at once
const TEILCHEN: u32 = 4096;

/// the instances of one copy of a group (one per material)
type Stueck = Vec<InstanceId>;

struct Wolken {
    blitz: EmitterId,
    funken: EmitterId,
    pulver: EmitterId,
    boden: EmitterId,
    /// where a shell comes in
    wolke: EmitterId,
    brocken: EmitterId,
    auspuff: EmitterId,
    ketten: EmitterId,
    /// a machine gun's flash, its tracers by how long they fly (LEUCHTSPUR), the dust and the sparks of a bullet, the shell's own light
    mg: EmitterId,
    spuren: [EmitterId; 5],
    staub: EmitterId,
    splitter: EmitterId,
    granate: [EmitterId; 5],
}

/// the lives of tracers (s): the next shorter one of what a bullet flies (it must not come out behind the wall it meets)
const LEUCHTSPUR: [f32; 5] = [0.03, 0.08, 0.2, 0.5, 1.2];
/// the bullets' speed as they are seen, the shell's
const KUGEL_V: f64 = 620.0;

pub struct Teile {
    wanne: Stueck,
    bugmg: Stueck,
    turm: Stueck,
    rohr: Stueck,
    lauf: Stueck,
    luke: Stueck,
    antenne: Stueck,
    /// left, right
    rollen: [Vec<Stueck>; 2],
    arme: [Vec<Stueck>; 2],
    trieb: [Stueck; 2],
    leit: [Stueck; 2],
    glieder: [Vec<Stueck>; 2],
    plaetze: Vec<[f64; 3]>,
    weg: bool,
    wolken: Wolken,
    /// the scene's clock and the game's tick it last saw, the shot it last saw, what is left over of a puff
    uhr: f64,
    takt: f64,
    schuss: u32,
    /// that shot has arrived, the last bullet seen
    angekommen: bool,
    kugel: u32,
    rest: [f64; 2],
    /// the scene's own lights (the workshop's lamps): the flash joins them
    lampen: Vec<Light>,
    leuchtet: bool,
}

const UNTEN: Transform = Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

fn um_x(w: f64) -> Iso {
    Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::X, w))
}

fn wolken(s: &mut Scene) -> gpu::Result<Wolken> {
    let e = |seed: u32, f: &dyn Fn(&mut Emitter)| {
        let mut e = Emitter::new(seed);
        f(&mut e);
        e
    };
    let blitz = e(1, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.04, 0.09], [4.0, 42.0], 0.16, 0.10);
        (e.size, e.drag) = ([0.62, 1.35], 5.0);
        e.color = [[26.0, 13.0, 4.0, 1.0], [9.0, 2.6, 0.4, 0.0]];
    });
    let funken = e(2, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.014);
        (e.life, e.speed, e.spread, e.radius) = ([0.12, 0.55], [14.0, 58.0], 0.24, 0.05);
        (e.size, e.gravity, e.drag) = ([0.035, 0.02], 8.0, 2.4);
        e.color = [[24.0, 11.0, 3.0, 1.0], [5.0, 1.2, 0.1, 0.0]];
    });
    let pulver = e(3, &|e| {
        e.blend = ParticleBlend::Alpha;
        // (2026-12-17, the user: after a shot one sees next to nothing, true to life and no fun: thin, small and soon gone)
        (e.life, e.speed, e.spread, e.radius) = ([0.35, 0.95], [2.0, 17.0], 0.42, 0.12);
        (e.size, e.gravity, e.drag) = ([0.30, 1.35], -0.6, 2.6);
        e.color = [[0.62, 0.58, 0.50, 0.26], [0.52, 0.50, 0.47, 0.0]];
    });
    let boden = e(4, &|e| {
        e.blend = ParticleBlend::Alpha;
        // (low over the ground, away to the sides)
        (e.life, e.speed, e.spread, e.radius) = ([0.4, 1.0], [1.5, 7.0], 1.45, 0.8);
        (e.size, e.gravity, e.drag) = ([0.35, 1.3], 1.2, 2.6);
        e.color = [[0.46, 0.39, 0.28, 0.16], [0.46, 0.40, 0.31, 0.0]];
    });
    let wolke = e(11, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.4, 1.1], [1.0, 8.0], 1.0, 0.35);
        (e.size, e.gravity, e.drag) = ([0.45, 1.7], 0.2, 2.8);
        e.color = [[0.47, 0.42, 0.33, 0.30], [0.48, 0.44, 0.37, 0.0]];
    });
    let brocken = e(5, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.010);
        (e.life, e.speed, e.spread, e.radius) = ([0.5, 1.4], [5.0, 19.0], 0.85, 0.15);
        (e.size, e.gravity, e.drag) = ([0.10, 0.07], 9.8, 0.5);
        e.color = [[0.24, 0.19, 0.14, 1.0], [0.24, 0.19, 0.14, 0.9]];
    });
    let auspuff = e(6, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.7, 1.9], [0.7, 1.9], 0.28, 0.03);
        (e.size, e.gravity, e.drag) = ([0.12, 0.80], -0.55, 0.9);
        e.color = [[0.13, 0.125, 0.12, 0.34], [0.25, 0.24, 0.23, 0.0]];
    });
    let ketten = e(7, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.7, 2.0], [0.2, 1.5], 0.8, 0.22);
        (e.size, e.gravity, e.drag) = ([0.30, 1.3], -0.28, 1.2);
        e.color = [[0.40, 0.35, 0.27, 0.11], [0.40, 0.36, 0.29, 0.0]];
    });
    let mg = e(8, &|e| {
        (e.life, e.speed, e.spread, e.radius) = ([0.018, 0.035], [2.0, 9.0], 0.35, 0.02);
        (e.size, e.drag) = ([0.10, 0.26], 2.0);
        e.color = [[15.0, 8.0, 2.6, 1.0], [6.0, 2.0, 0.3, 0.0]];
    });
    let staub = e(9, &|e| {
        e.blend = ParticleBlend::Alpha;
        (e.life, e.speed, e.spread, e.radius) = ([0.35, 0.95], [0.6, 3.6], 0.7, 0.05);
        (e.size, e.gravity, e.drag) = ([0.12, 0.75], 0.3, 2.6);
        e.color = [[0.50, 0.45, 0.36, 0.42], [0.50, 0.46, 0.39, 0.0]];
    });
    let splitter = e(10, &|e| {
        (e.shape, e.stretch) = (ParticleShape::Streak, 0.010);
        (e.life, e.speed, e.spread, e.radius) = ([0.08, 0.30], [4.0, 16.0], 0.9, 0.02);
        (e.size, e.gravity, e.drag) = ([0.022, 0.012], 9.8, 1.0);
        e.color = [[14.0, 7.0, 2.2, 1.0], [4.0, 1.0, 0.1, 0.0]];
    });
    let mut spur = |seed: u32, leben: f32, v: f64, breit: f32, lang: f32, farbe: [f32; 3]| {
        let mut e = Emitter::new(seed);
        (e.shape, e.stretch) = (ParticleShape::Streak, lang);
        (e.life, e.speed) = ([leben, leben], [v as f32, v as f32]);
        (e.size, e.gravity) = ([breit, breit], 2.0);
        e.color = [[farbe[0], farbe[1], farbe[2], 1.0]; 2];
        s.add_emitter(&e)
    };
    let mut spuren = Vec::new();
    let mut granate = Vec::new();
    for (i, l) in LEUCHTSPUR.into_iter().enumerate() {
        spuren.push(spur(20 + i as u32, l, KUGEL_V, 0.045, 0.011, [9.0, 5.6, 1.6])?);
        granate.push(spur(30 + i as u32, l, panzer::V0, 0.16, 0.010, [16.0, 7.5, 2.0])?);
    }
    let fuenf = |v: Vec<EmitterId>| -> gpu::Result<[EmitterId; 5]> { v.try_into().map_err(|_| gpu::GpuError::Invalid("bild_panzer: fünf Leuchtspuren")) };
    let (spuren, granate) = (fuenf(spuren)?, fuenf(granate)?);
    s.set_particles(TEILCHEN)?;
    Ok(Wolken {
        blitz: s.add_emitter(&blitz)?,
        funken: s.add_emitter(&funken)?,
        pulver: s.add_emitter(&pulver)?,
        boden: s.add_emitter(&boden)?,
        wolke: s.add_emitter(&wolke)?,
        brocken: s.add_emitter(&brocken)?,
        auspuff: s.add_emitter(&auspuff)?,
        ketten: s.add_emitter(&ketten)?,
        mg: s.add_emitter(&mg)?,
        spuren,
        staub: s.add_emitter(&staub)?,
        splitter: s.add_emitter(&splitter)?,
        granate,
    })
}

impl Teile {
    /// None: a world baked without the model
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Option<Teile>, String> {
        if !welt.hat_modell(NAME) {
            return Ok(None);
        }
        let e = |x: gpu::GpuError| alloc::format!("Panzer: {x}");
        let mut v = Vorrat::default();
        let mut l = Lader::neu([(welt.modell_ordner(NAME), Some(gruppe as crate::fuhrpark::Gruppierung))].into_iter().collect());
        let Some(f) = l.naechstes()? else { return Ok(None) };
        let m = Modell::neu(r, &mut v, &f)?;
        let mut stueck = |name: &str, r: &mut Renderer, s: &mut Scene| -> Result<Stueck, String> {
            let g = m.gruppen.iter().find(|g| g.name == name).ok_or_else(|| alloc::format!("Panzer: die Gruppe {name} fehlt"))?;
            let mut out = Vec::new();
            for &(mesh, k) in &g.teile {
                let material = v.stoff(r, &f.doc.materials[k], [1.0; 3]).map_err(e)?;
                out.push(s.add(Instance { mesh, material, transform: UNTEN }).map_err(e)?);
            }
            Ok(out)
        };
        let mut eins = |name: &str| stueck(name, r, s);
        let bugmg = eins("bugmg")?;
        let (wanne, turm, rohr, lauf, luke, antenne) = (eins("wanne")?, eins("turm")?, eins("rohr")?, eins("lauf")?, eins("luke")?, eins("antenne")?);
        let mut rollen = [Vec::new(), Vec::new()];
        let mut arme = [Vec::new(), Vec::new()];
        let mut glieder = [Vec::new(), Vec::new()];
        for k in 0..2 {
            for i in 0..ACHSEN {
                rollen[k].push(eins(if i % 2 == 0 { "laufrad a" } else { "laufrad b" })?);
                arme[k].push(eins("schwinge")?);
            }
            for _ in 0..GLIEDER {
                glieder[k].push(eins("kette")?);
            }
        }
        let trieb = [eins("treibrad")?, eins("treibrad")?];
        let leit = [eins("leitrad")?, eins("leitrad")?];
        let wolken = wolken(s).map_err(e)?;
        if crate::flag("--panzer-bilder") {
            crate::out(&alloc::format!("  der Tiger: {} Dreiecke in den Gruppen, {:.1} MB Texturen\n", v.dreiecke, v.texel as f64 / 1e6));
        }
        Ok(Some(Teile {
            wanne,
            bugmg,
            turm,
            rohr,
            lauf,
            luke,
            antenne,
            rollen,
            arme,
            trieb,
            leit,
            glieder,
            plaetze: Vec::new(),
            weg: true,
            wolken,
            uhr: 0.0,
            takt: f64::NAN,
            schuss: 0,
            angekommen: true,
            kugel: 0,
            rest: [0.0; 2],
            lampen: s.lights().to_vec(),
            leuchtet: false,
        }))
    }

    /// `takt`: the game's time in ticks; `innen`: the picture is seen from the player's seat
    pub fn setzen(&mut self, s: &mut Scene, st: Option<&Stand>, takt: f64, innen: bool) -> gpu::Result<()> {
        let Some(st) = st else {
            if !self.weg {
                self.weg = true;
                let alle = [&self.wanne, &self.bugmg, &self.turm, &self.rohr, &self.lauf, &self.luke, &self.antenne].into_iter().chain(self.trieb.iter()).chain(self.leit.iter()).chain(self.rollen.iter().flatten()).chain(self.arme.iter().flatten()).chain(self.glieder.iter().flatten());
                for id in alle.flatten() {
                    s.set_transform(*id, &UNTEN)?;
                }
            }
            return Ok(());
        };
        self.weg = false;
        let leg = |s: &mut Scene, t: &Stueck, i: &Iso| -> gpu::Result<()> {
            let x = transform(i, [1.0; 3]);
            for &id in t {
                s.set_transform(id, &x)?;
            }
            Ok(())
        };
        let l = st.lage;
        leg(s, &self.wanne, &l)?;
        leg(s, &self.bugmg, &panzer::bug_iso(&l, st.bug))?;
        let turm = turm_iso(&l, st.turm);
        let rohr = turm.mul(&rohr_iso(st.rohr));
        leg(s, &self.turm, &turm)?;
        leg(s, &self.rohr, &rohr)?;
        // (through the sight the barrel beside it would stand as a dark wedge in the picture: it is left out there)
        let optik = innen && st.platz == panzer::Platz::Richtschuetze;
        leg(s, &self.lauf, &if optik { Iso::at(Vec3::new(0.0, -60.0, 0.0)) } else { rohr.mul(&Iso::at(Vec3::new(0.0, 0.0, -st.zurueck))) })?;
        // (the lid swings up over its hinge on the left)
        let u = st.luke * st.luke * (3.0 - 2.0 * st.luke);
        leg(s, &self.luke, &turm.mul(&Iso::new(Vec3::new(panzer::KUPPEL[0], panzer::KUPPEL_Y + 0.004, panzer::KUPPEL[1]), Quat::from_axis_angle(Vec3::Y, -0.5 * core::f64::consts::PI))).mul(&Iso::at(Vec3::new(0.0, 0.0, -0.385))).mul(&um_x(-u * 1.95)))?;
        let biegt = Quat::from_axis_angle(Vec3::X, st.antenne[1]).mul(Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), -st.antenne[0]));
        leg(s, &self.antenne, &l.mul(&Iso::new(Vec3::new(-1.30, panzer::DACH, -1.00), biegt)))?;
        // ---- the running gear
        let wende = Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI));
        let ruhe = (panzer::ROLLE_Y - panzer::ARM_Y) / panzer::ARM;
        let tief = panzer::ARM * sqrt(1.0 - ruhe * ruhe);
        for k in 0..2 {
            let seite = if k == 0 { 1.0 } else { -1.0 };
            let x = seite * panzer::SPUR;
            let dreh = |w: f64| if k == 0 { um_x(w) } else { um_x(w).mul(&wende) };
            for i in 0..ACHSEN {
                let (y, z) = (panzer::ROLLE_Y + st.hub[k][i], panzer::achse_z(i));
                // (each wheel has its own turn: they were not put on all alike)
                leg(s, &self.rollen[k][i], &l.mul(&Iso::at(Vec3::new(x, y, z))).mul(&dreh(st.weg[k] / panzer::ROLLE_R + 0.65 * i as f64)))?;
                let q = clamp((y - panzer::ARM_Y) / panzer::ARM, -0.98, 0.98);
                let w = physics::math::atan2(q, sqrt(1.0 - q * q));
                leg(s, &self.arme[k][i], &l.mul(&Iso::at(Vec3::new(seite * 1.020, panzer::ARM_Y, z + seite * tief))).mul(&dreh(seite * w)))?;
            }
            let weg = kettenweg(&st.hub[k]);
            let zahn = weg.glieder(st.weg[k], &mut self.plaetze);
            leg(s, &self.trieb[k], &l.mul(&Iso::at(Vec3::new(x, panzer::TRIEB[1], panzer::TRIEB[0]))).mul(&dreh(zahn)))?;
            leg(s, &self.leit[k], &l.mul(&Iso::at(Vec3::new(x, panzer::LEIT[1], panzer::LEIT[0]))).mul(&dreh(st.weg[k] / panzer::LEIT_R)))?;
            for (t, p) in self.glieder[k].iter().zip(&self.plaetze) {
                leg(s, t, &l.mul(&Iso::at(Vec3::new(x, p[1], p[0]))).mul(&um_x(-p[2])))?;
            }
        }
        self.wolken_setzen(s, st, takt, &rohr, optik)
    }

    /// `optik`: seen through the gunner's sight
    fn wolken_setzen(&mut self, s: &mut Scene, st: &Stand, takt: f64, rohr: &Iso, optik: bool) -> gpu::Result<()> {
        // (a script's run draws seldom: what was in the air then has gone meanwhile)
        let lang = if self.takt.is_finite() { clamp((takt - self.takt) * DT, 0.0, 60.0) } else { 0.0 };
        let dt = lang.min(0.25);
        if !self.takt.is_finite() {
            // (a shot of before this scene is not seen again)
            self.schuss = st.schuss.map_or(0, |x| x.nr);
            self.kugel = st.kugeln.iter().flatten().map(|k| k.nr).max().unwrap_or(0);
        }
        self.takt = takt;
        self.uhr += lang;
        s.set_time(self.uhr);
        let w = &self.wolken;
        let l = st.lage;
        // ---- a shot
        if let Some(x) = st.schuss.filter(|x| x.nr != self.schuss) {
            self.schuss = x.nr;
            let (m, r) = (x.muendung.to_array(), x.richtung);
            let quer = rohr.rot.rotate(Vec3::X);
            s.emit(w.blitz, m, r.to_array(), 26)?;
            s.emit(w.funken, m, r.to_array(), 44)?;
            // (through the sight, four metres behind the muzzle, none of it: one puff there covers all of the picture, and the gunner wants
            // to see where he hit)
            s.emit(w.pulver, m, r.to_array(), if optik { 0 } else { 16 })?;
            // (the brake throws a good part of it to the sides)
            for q in [quer, -quer] {
                let o = (x.muendung - r * 0.25 + q * 0.15).to_array();
                let d = (q - r * 0.35).to_array();
                s.emit(w.blitz, o, d, 8)?;
                s.emit(w.pulver, o, d, if optik { 0 } else { 7 })?;
            }
            let unten = Vec3::new(x.muendung.x, l.pos.y + 0.5, x.muendung.z);
            s.emit(w.boden, unten.to_array(), [0.0, 1.0, 0.0], if optik { 0 } else { 16 })?;
            // (its tracer, as long as it flies)
            if let Some(i) = LEUCHTSPUR.iter().rposition(|l| (*l as f64) < x.flug) {
                s.emit(w.granate[i], (x.muendung + r * 2.0).to_array(), r.to_array(), 1)?;
            }
            self.angekommen = false;
        }
        // ---- it arrives
        if let Some(x) = st.schuss.filter(|x| !self.angekommen && x.nr == self.schuss && st.seit >= x.flug) {
            self.angekommen = true;
            if let Some((p, n)) = x.treffer {
                let o = (p + n * 0.1).to_array();
                s.emit(w.blitz, o, n.to_array(), 10)?;
                s.emit(w.funken, o, n.to_array(), 30)?;
                s.emit(w.brocken, o, n.to_array(), 60)?;
                // (fewer puffs where it comes in close by: they are as large in the picture as the house)
                let weit = (p - x.muendung).length();
                s.emit(w.wolke, o, n.to_array(), clamp(0.6 * weit, 5.0, 26.0) as u32)?;
            }
        }
        // ---- the machine guns
        let mut neu: Vec<panzer::Kugel> = st.kugeln.iter().flatten().filter(|k| k.nr > self.kugel).copied().collect();
        neu.sort_by_key(|k| k.nr);
        for k in neu {
            self.kugel = k.nr;
            let (o, r) = (k.von.to_array(), k.richtung.to_array());
            s.emit(w.mg, o, r, 5)?;
            if k.leucht {
                if let Some(i) = LEUCHTSPUR.iter().rposition(|l| (*l as f64) < k.weit / KUGEL_V) {
                    s.emit(w.spuren[i], (k.von + k.richtung * 1.2).to_array(), r, 1)?;
                }
            }
            if let Some((p, n)) = k.treffer {
                let o = (p + n * 0.04).to_array();
                s.emit(w.staub, o, n.to_array(), 5)?;
                s.emit(w.splitter, o, n.to_array(), if k.leucht { 7 } else { 3 })?;
            }
        }
        // ---- the flash lights what is around
        let hell = st.schuss.is_some() && st.seit < 0.10;
        if hell || self.leuchtet {
            let mut v = self.lampen.clone();
            if hell {
                let k = (1.0 - st.seit / 0.10) as f32;
                let p = rohr.transform_point(Vec3::new(0.0, 0.0, panzer::MUENDUNG + 0.7));
                v.push(Light::point(p.to_array(), [1.0, 0.66, 0.32], 420.0 * k, Some(45.0)));
            }
            s.set_lights(&v)?;
            self.leuchtet = hell;
        }
        // ---- the exhaust and the dust behind the tracks
        if st.laeuft && dt > 0.0 {
            let mut n = |k: usize, rate: f64| {
                self.rest[k] += rate * dt;
                let n = self.rest[k] as u32;
                self.rest[k] -= n as f64;
                n
            };
            let (a, b) = (n(0, 9.0 + 24.0 * st.gas), n(1, 11.0 * (st.tempo[0].abs().max(st.tempo[1].abs()) - 0.6).clamp(0.0, 8.0)));
            let hinten = l.rot.rotate(Vec3::new(0.0, 0.75, -1.0)).to_array();
            for x in [-0.42, 0.42] {
                s.emit(w.auspuff, l.transform_point(Vec3::new(x, 1.86, -3.12)).to_array(), hinten, a)?;
            }
            for k in 0..2 {
                if st.tempo[k].abs() > 0.6 {
                    let (x, z) = (if k == 0 { panzer::SPUR } else { -panzer::SPUR }, if st.tempo[k] > 0.0 { -2.3 } else { 2.3 });
                    let d = l.rot.rotate(Vec3::new(0.0, 0.8, if st.tempo[k] > 0.0 { -1.0 } else { 1.0 }));
                    s.emit(w.ketten, l.transform_point(Vec3::new(x, 0.34, z)).to_array(), d.to_array(), b)?;
                }
            }
        }
        Ok(())
    }
}

/// where the figure stands in the hatch (its feet, its yaw); None while the lid is shut
pub fn kommandant(st: &Stand) -> Option<(Vec3, f64)> {
    if st.luke < 0.35 {
        return None;
    }
    let t = turm_iso(&st.lage, st.turm);
    // (it comes up once the lid is out of the way; the rim at its waist)
    let u = (st.luke - 0.35) / 0.65;
    let p = t.transform_point(Vec3::new(panzer::KUPPEL[0], panzer::KUPPEL_Y - 1.14 - 0.75 * (1.0 - u), panzer::KUPPEL[1] + 0.02));
    let r = t.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
    Some((p, physics::math::atan2(-r.x, -r.z)))
}

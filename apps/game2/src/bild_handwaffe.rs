// bild_handwaffe -- (Munster, military wave 2) the player's weapon in the picture: in first person as the scene's viewmodel (render3d's
// own lens, drawn in front of the world, so it never goes into a wall, and it throws no shadow), over the shoulder at the figure's right
// hand; its moving parts where game2_core's schuetze.rs puts them; the muzzle's flash and the empty cases that fly out of the ejection
// port, bounce and lie a while
//
//   Stand    what a picture needs of the weapons, mixed between two ticks
//   Teile    the nine models (munster_waffe_NAME: each group in its joint's frame, content/waffen/WAFFE.md) with their instances for both
//            views, the cases
//   im_auge  where the weapon sits in the eye's frame: at HALTEN from the hip, its sight's eye on the eye when aimed, lowered while it is
//            drawn or put away, tilted while it is reloaded, thrown back by a shot, swaying with the steps and lagging behind a turn
//
// The world's camera and the viewmodel's lens have the same field of view, so a point of the weapon lies in the world where the picture
// shows it (the flash, the cases); through a magnifying sight the world's view is narrower and the HUD's picture of the sight covers it.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::View;
use game2_core::handwaffen::{Bewegung, Handwaffe};
use game2_core::munster::{Gelaende, PLATTE};
use game2_core::gefecht::ZU_FUSS;
use game2_core::schuetze::{patrone, WEG};
use game2_core::spiel::{Modus, Spiel, DT};
use game2_core::waffen::Flug;
use game2_core::werfer::geschoss;
use physics::math::{clamp, sincos};
use physics::{Iso, Quat, Vec3};
use render3d::effects::{Dose, Effect, Effects};
use render3d::{Instance, InstanceId, Material, MaterialId, MeshData, MeshId, Renderer, Scene, Viewmodel};

use crate::fuhrpark::{transform, Lader, MipStrom, Modell, Vorrat};
use crate::szene::FELD;
use crate::welt::Welt;

/// what a picture needs of the player's weapons
#[derive(Clone, Debug, Default)]
pub struct Stand {
    /// the weapon in the hands (its number in Handwaffe::alle), how far it is up, at the eye, the sight
    pub waffe: Option<usize>,
    pub gezogen: f64,
    pub zielen: f64,
    pub visier: usize,
    /// its joints (Schuetze::gelenke), how far a reload is (0 .. 1)
    pub gelenke: Vec<f64>,
    pub laden: Option<f64>,
    /// ((2026-12-29) the hands, bild_arme.rs) how long that reload takes (s), whether the weapon was empty
    pub dauer: f64,
    pub leer: bool,
    /// the recoil and the sway [right, up] (rad), the seconds since the last shot, the shots in all
    pub rueck: [f64; 2],
    pub schwanken: [f64; 2],
    pub seit: f64,
    pub schuesse: u32,
    /// first person; the figure's speed; the camera's yaw and pitch, how fast they turn (rad/s)
    pub ich: bool,
    pub tempo: f64,
    pub blick: [f64; 2],
    pub dreh: [f64; 2],
    /// the game's time (ticks): the steps' bob
    pub takt: f64,
    /// ((military wave 2) the launchers) the last back blast (the shot's number, where, which way), the rounds of the weapons in the air
    /// whose model has them (the weapon's number, where, its speed).  The HK69A1's leaf sight stays on the eye's line whatever it is set to:
    /// the model's slider does not move, and the target must be seen through its notch
    pub rueckstrahl: Option<(u32, Vec3, Vec3)>,
    pub flieger: Vec<(usize, Vec3, Vec3)>,
    /// (military wave 3) his field glasses (bild_fernglas.rs), also at an observer's place
    pub glas: crate::bild_fernglas::Stand,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let Some(sch) = s.schuetze.as_ref().filter(|_| s.modus == Modus::ZuFuss) else { return Stand { glas: crate::bild_fernglas::Stand::von(s), ..Stand::default() } };
        let waffe = sch.fach().map(|f| f.waffe);
        Stand {
            waffe,
            gezogen: sch.gezogen,
            zielen: sch.zielen,
            visier: sch.visier,
            gelenke: sch.gelenke(),
            laden: sch.laden.map(|l| l.seit / l.dauer),
            dauer: sch.laden.map_or(0.0, |l| l.dauer),
            leer: sch.laden.is_some_and(|l| l.leer),
            rueck: sch.rueck,
            schwanken: sch.schwanken(s.takt as f64, s.ruhe(), s.tempo()),
            seit: sch.seit,
            schuesse: sch.schuesse,
            ich: s.ich_sicht(),
            tempo: s.tempo(),
            blick: [s.kamera.yaw, s.kamera.pitch],
            dreh: [0.0; 2],
            takt: s.takt as f64,
            rueckstrahl: sch.rueckstrahl,
            glas: crate::bild_fernglas::Stand::von(s),
            flieger: s.gefecht.as_ref().map_or(Vec::new(), |g| {
                g.geschosse.iter().filter(|x| x.von == ZU_FUSS).filter_map(|x| sch.waffen.iter().position(|w| geschoss(w).is_some_and(|r| r.waffe.name == x.waffe.name)).map(|k| (k, x.ort, x.v))).collect()
            }),
        }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        let glas = crate::bild_fernglas::Stand::zwischen(&a.glas, &b.glas, k);
        if a.waffe != b.waffe || a.gelenke.len() != b.gelenke.len() {
            return Stand { glas, ..b.clone() };
        }
        let m = |x: f64, y: f64| x + (y - x) * k;
        let m2 = |x: [f64; 2], y: [f64; 2]| [m(x[0], y[0]), m(x[1], y[1])];
        // (a part that is taken off or put back appears where it is, it does not slide there)
        let gelenke = a.gelenke.iter().zip(&b.gelenke).map(|(&x, &y)| if (x - y).abs() > 0.5 * WEG { y } else { m(x, y) }).collect();
        let dreh = [game::camera::wrap_angle(b.blick[0] - a.blick[0]) / DT, (b.blick[1] - a.blick[1]) / DT];
        Stand {
            gezogen: m(a.gezogen, b.gezogen),
            zielen: m(a.zielen, b.zielen),
            gelenke,
            laden: match (a.laden, b.laden) {
                (Some(x), Some(y)) => Some(m(x, y)),
                (_, y) => y,
            },
            rueck: m2(a.rueck, b.rueck),
            schwanken: m2(a.schwanken, b.schwanken),
            seit: if b.seit >= a.seit { m(a.seit, b.seit) } else { b.seit },
            tempo: m(a.tempo, b.tempo),
            dreh,
            takt: m(a.takt, b.takt),
            // (a round in the air back along its way to where it was at this moment)
            flieger: b.flieger.iter().map(|&(w, o, v)| (w, o - v * (DT * (1.0 - k)), v)).collect(),
            glas,
            ..b.clone()
        }
    }
}

pub(crate) fn glatt(x: f64) -> f64 {
    let x = clamp(x, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// a turn about an axis of the eye's frame (x left, y up, z ahead)
fn dreh(achse: Vec3, w: f64) -> Quat {
    Quat::from_axis_angle(achse, w)
}

/// at the share `p` of a reload the weapon is tilted towards the eye by this share
pub(crate) fn geneigt(p: f64) -> f64 {
    glatt(4.0 * p) * glatt(4.0 * (1.0 - p))
}

/// the weapon's frame in the eye's (x left, y up, z ahead)
pub fn im_auge(w: &Handwaffe, st: &Stand) -> Iso {
    let v = &w.visiere[st.visier.min(w.visiere.len() - 1)];
    let r = Quat::from_rotation_arc((v.ziel - v.auge).normalize_or_zero(), Vec3::Z);
    let k = glatt(st.zielen);
    let mut pos = w.halten.lerp(-r.rotate(v.auge), k);
    let mut rot = game::nlerp(Quat::IDENTITY, r, k);
    let frei = 1.0 - 0.8 * k;
    // ---- drawn or put away: down and turned away below the picture
    let u = 1.0 - glatt(st.gezogen);
    pos += Vec3::new(-0.04 * u, -0.30 * u, -0.10 * u);
    rot = dreh(Vec3::X, 0.9 * u).mul(dreh(Vec3::Z, -0.5 * u)).mul(rot);
    // ---- reloading: turned towards the eye, the magazine well in sight
    if let Some(p) = st.laden {
        let a = geneigt(p);
        pos += Vec3::new(0.05 * a, 0.03 * a, -0.04 * a);
        rot = dreh(Vec3::Z, 0.45 * a).mul(dreh(Vec3::X, -0.15 * a)).mul(rot);
    }
    // ---- the recoil: back and the muzzle up (the view goes up by about half of what it did until 2026-12-23, the weapon as far as ever)
    let stoss = 0.0060 / game2_core::schuetze::RUECK;
    pos += Vec3::new(0.0, 0.0, -3.5 * stoss * st.rueck[1]);
    rot = dreh(Vec3::X, -2.0 * stoss * st.rueck[1]).mul(dreh(Vec3::Y, -stoss * st.rueck[0])).mul(rot);
    // ---- from the hip the weapon sways beside the view (through the sight the view sways with it)
    let s = [st.schwanken[0] * (1.0 - st.zielen), st.schwanken[1] * (1.0 - st.zielen)];
    pos += Vec3::new(-3.0 * s[0], 3.0 * s[1], 0.0);
    rot = dreh(Vec3::Y, -s[0]).mul(dreh(Vec3::X, -s[1])).mul(rot);
    // ---- the steps (about 1.8 a second walking) and a turn: it lags behind
    let gang = clamp(st.tempo / 1.5, 0.0, 2.0);
    let (ps, _) = sincos(st.takt * DT * core::f64::consts::TAU * (0.9 + 0.35 * gang));
    let (ph, _) = sincos(st.takt * DT * core::f64::consts::TAU * (0.45 + 0.175 * gang));
    pos += Vec3::new(0.007 * gang * ph, 0.006 * gang * ps, 0.0) * frei;
    let lag = [clamp(st.dreh[0] * 0.012, -0.03, 0.03), clamp(st.dreh[1] * 0.010, -0.025, 0.025)];
    pos += Vec3::new(lag[0], -lag[1], 0.0) * frei;
    rot = dreh(Vec3::Y, clamp(-st.dreh[0] * 0.012, -0.05, 0.05) * frei).mul(rot);
    Iso::new(pos, rot)
}

/// the eye's frame into the viewmodel's (the camera's: x right, y up, -z ahead)
pub(crate) fn zur_kamera(i: &Iso) -> Iso {
    let c = Quat::from_axis_angle(Vec3::Y, core::f64::consts::PI);
    Iso::new(c.rotate(i.pos), c.mul(i.rot))
}

/// a point of the camera's frame in the world
fn in_welt(v: &View, p: Vec3) -> Vec3 {
    v.eye + v.right() * p.x + v.up * p.y - v.forward * p.z
}

/// each group's frame in the weapon's (its joint's chain), and whether it is on the weapon (beyond `bis` + WEG: taken off, out of sight)
pub fn gruppen(w: &Handwaffe, werte: &[f64]) -> Vec<(Iso, bool)> {
    let mut out: Vec<(Iso, bool)> = Vec::with_capacity(w.gelenke.len());
    for (k, g) in w.gelenke.iter().enumerate() {
        let (an, da) = w.gelenke.iter().position(|h| h.name == g.an).map_or((Iso::IDENTITY, true), |i| out[i]);
        let v = werte.get(k).copied().unwrap_or(0.0);
        let bewegt = match g.bewegung {
            Bewegung::Dreh => Iso::new(Vec3::ZERO, Quat::from_axis_angle(g.achse, v.to_radians())),
            Bewegung::Schub => Iso::at(g.achse * v),
        };
        out.push((an.mul(&Iso::at(g.ort)).mul(&bewegt), da && v <= g.bis + WEG));
    }
    out
}

/// a case in the air or on the ground
struct Huelse {
    inst: InstanceId,
    ort: Vec3,
    v: Vec3,
    rot: Quat,
    w: Vec3,
    masse: [f32; 3],
    seit: f64,
}

/// from how far at the eye a magnifying sight's picture is over all (handwaffe_hud.rs)
pub const OKULAR: f64 = 0.92;

/// how long a case lies, how many at most
const LIEGT: f64 = 25.0;
const HUELSEN: usize = 60;

/// a weapon on the GPU: its model and, per group, which joint it belongs to (None: the weapon itself)
struct Modellteile {
    modell: Modell,
    gelenk: Vec<Option<usize>>,
    /// each group's parts as they are drawn in the world
    stoffe: Vec<Vec<(MeshId, MaterialId)>>,
}

pub struct Teile {
    waffen: Arc<Vec<Handwaffe>>,
    /// their materials; per weapon its streamed textures there, where one of it lies in the armoury (strom)
    vorrat: Vorrat,
    mip: Vec<Vec<usize>>,
    lager: Vec<(usize, Vec3)>,
    modelle: Vec<Option<Modellteile>>,
    /// per weapon, per group, per part: the viewmodel's instances (None: a part of glass the viewmodel cannot blend) and the world's
    vorn: Vec<Vec<Vec<Option<InstanceId>>>>,
    welt: Vec<Vec<Vec<InstanceId>>>,
    /// one of each lies in the armoury's shelter
    ausgelegt: bool,
    /// which weapon is shown in which of them; the lens is set
    gezeigt: [Option<usize>; 2],
    linse: bool,
    huelse: (MeshId, MaterialId),
    huelsen: Vec<Huelse>,
    /// (military wave 3) his field glasses (None: a world baked without them)
    glas: Option<crate::bild_fernglas::Teil>,
    /// (2026-12-29) the player's own arms that hold them in first person (None: a world baked without the soldier)
    pub arme: Option<crate::bild_arme::Arme>,
    /// ((military wave 2) the launchers) the instances of a round in the air (two for each weapon whose model has one: the Panzerfaust's
    /// warhead, the Stinger's missile) with the weapon's number; the last back blast seen
    fluege: Vec<(usize, Vec<InstanceId>)>,
    strahl: Option<u32>,
    /// the last shot seen (None: none yet; a new game counts from 0 again), the dice of the cases, the game's time of the last picture (ticks)
    schuss: Option<u32>,
    wurf: u32,
    takt: f64,
}

/// out of sight
const UNTEN: render3d::Transform = render3d::Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

/// a case: a cylinder of radius 1 from z 0 to 1 (scaled to the cartridge's), closed at both ends
fn huelse_netz(r: &mut Renderer) -> gpu::Result<MeshId> {
    let n = 10;
    let (mut p, mut q, mut uv, mut ix): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..=n {
        let (s, c) = sincos(core::f64::consts::TAU * k as f64 / n as f64);
        let (s, c) = (s as f32, c as f32);
        for z in [0.0f32, 1.0] {
            p.push([c, s, z]);
            q.push([c, s, 0.0]);
            uv.push([k as f32 / n as f32, z]);
        }
    }
    for k in 0..n as u32 {
        let a = 2 * k;
        ix.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
    }
    for (z, nz) in [(0.0f32, -1.0f32), (1.0, 1.0)] {
        let mitte = p.len() as u32;
        p.push([0.0, 0.0, z]);
        q.push([0.0, 0.0, nz]);
        uv.push([0.5, 0.5]);
        for k in 0..=n {
            let (s, c) = sincos(core::f64::consts::TAU * k as f64 / n as f64);
            p.push([c as f32, s as f32, z]);
            q.push([0.0, 0.0, nz]);
            uv.push([0.5, 0.5]);
        }
        for k in 0..n as u32 {
            let (a, b) = (mitte + 1 + k, mitte + 2 + k);
            ix.extend(if nz > 0.0 { [mitte, a, b] } else { [mitte, b, a] });
        }
    }
    r.add_mesh(&MeshData { positions: &p, normals: &q, uvs: &uv, indices: &ix })
}

/// a weapon's model's groups: a part belongs to the one its name begins with ("magazin koerper")
pub fn gruppierung(w: &Handwaffe) -> crate::fuhrpark::Gruppierung {
    let mut namen: Vec<String> = w.gelenke.iter().map(|g| g.name.clone()).collect();
    namen.push(String::from("waffe"));
    Arc::new(move |n: &str| n.split_once(' ').map(|x| x.0).filter(|x| namen.iter().any(|m| m == x)).map(String::from))
}

impl Teile {
    /// the weapon's frame in the eye's: im_auge, with hands on it Armwerk::lage
    fn lage(&self, k: usize, st: &Stand) -> Iso {
        self.arme.as_ref().map_or_else(|| im_auge(&self.waffen[k], st), |a| a.werk.lage(k, &self.waffen[k], st))
    }

    /// the models from the training area's bake (a weapon that is not baked is not drawn).  Their textures go up small, larger what is in
    /// the hands or near (strom)
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Teile, String> {
        let waffen = Arc::new(Handwaffe::alle()?);
        let e = |x: gpu::GpuError| alloc::format!("{x}");
        let mut vorrat = Vorrat::default();
        vorrat.strom = Some(MipStrom::default());
        let auftraege: Vec<(String, Option<crate::fuhrpark::Gruppierung>)> = waffen
            .iter()
            .filter(|w| welt.hat_munster(&alloc::format!("munster_waffe_{}", w.datei)))
            .map(|w| (welt.munster_ordner(&alloc::format!("munster_waffe_{}", w.datei)), Some(gruppierung(w))))
            .collect();
        let mut lader = Lader::neu(auftraege);
        let mut modelle = Vec::new();
        let (mut vorn, mut weltinst, mut fluege) = (Vec::new(), Vec::new(), Vec::new());
        let mut mip: Vec<Vec<usize>> = alloc::vec![Vec::new(); waffen.len()];
        for w in waffen.iter() {
            if !welt.hat_munster(&alloc::format!("munster_waffe_{}", w.datei)) {
                modelle.push(None);
                vorn.push(Vec::new());
                weltinst.push(Vec::new());
                continue;
            }
            let f = lader.naechstes()?.ok_or("eine Waffe fehlt")?;
            crate::fuhrpark::platz(r, 1, 1).map_err(|x| alloc::format!("{x}"))?;
            let modell = Modell::neu(r, &mut vorrat, &f)?;
            let gelenk = modell.gruppen.iter().map(|g| w.gelenke.iter().position(|j| j.name == g.name)).collect();
            let mut v1 = Vec::new();
            let mut v2 = Vec::new();
            let mut stoffe = Vec::new();
            for g in &modell.gruppen {
                let mut a = Vec::new();
                let mut b = Vec::new();
                let mut c = Vec::new();
                for &(mesh, k) in &g.teile {
                    let m = &f.doc.materials[k];
                    let material = vorrat.stoff(r, m, [1.0; 3]).map_err(e)?;
                    // (the windows of the red dot sights are glass: the viewmodel blends nothing, there the frame is open)
                    a.push(if m.alpha_mode == gltf::AlphaMode::Blend { None } else { Some(s.add_viewmodel(Instance { mesh, material, transform: UNTEN }).map_err(e)?) });
                    b.push(s.add(Instance { mesh, material, transform: UNTEN }).map_err(e)?);
                    c.push((mesh, material));
                }
                for &(_, material) in &c {
                    mip[modelle.len()].extend(vorrat.eintraege_von(material));
                }
                stoffe.push(c);
                v1.push(a);
                v2.push(b);
            }
            // ((military wave 2) its round in the air, twice: a tube's warhead or missile, built in its joint's frame)
            for g in modell.gruppen.iter().filter(|g| g.name == "geschoss" || g.name == "rakete") {
                for _ in 0..2 {
                    let mut ids = Vec::new();
                    for &(mesh, k) in &g.teile {
                        let material = vorrat.stoff(r, &f.doc.materials[k], [1.0; 3]).map_err(e)?;
                        ids.push(s.add(Instance { mesh, material, transform: UNTEN }).map_err(e)?);
                    }
                    fluege.push((modelle.len(), ids));
                }
            }
            vorn.push(v1);
            weltinst.push(v2);
            modelle.push(Some(Modellteile { modell, gelenk, stoffe }));
        }
        let messing = r.add_material(&Material { metallic: 0.85, roughness: 0.38, ..Material::color(0.72, 0.52, 0.22) }).map_err(e)?;
        let huelse = (huelse_netz(r).map_err(e)?, messing);
        let glas = crate::bild_fernglas::Teil::neu(r, s, welt)?;
        for m in &mut mip {
            m.sort_unstable();
            m.dedup();
        }
        Ok(Teile { glas, arme: None, vorrat, mip, lager: Vec::new(), waffen, modelle, vorn, welt: weltinst, ausgelegt: false, gezeigt: [None; 2], linse: false, huelse, huelsen: Vec::new(), fluege, strahl: None, schuss: None, wurf: 0, takt: 0.0 })
    }

    /// the weapon `k`'s instances of one kind where its groups are (None: all of them out of sight)
    fn legen(&self, s: &mut Scene, k: usize, vorn: bool, lage: Option<(&Iso, &[f64])>) -> gpu::Result<()> {
        let Some(m) = self.modelle.get(k).and_then(|m| m.as_ref()) else { return Ok(()) };
        let w = &self.waffen[k];
        let frames = lage.map(|(_, werte)| gruppen(w, werte));
        for (i, g) in m.modell.gruppen.iter().enumerate() {
            let t = match (lage, &frames) {
                (Some((iso, _)), Some(f)) => match m.gelenk[i] {
                    Some(j) if !f[j].1 => UNTEN,
                    Some(j) => transform(&iso.mul(&f[j].0), [1.0; 3]),
                    None => transform(iso, [1.0; 3]),
                },
                _ => UNTEN,
            };
            for p in 0..g.teile.len() {
                let id = if vorn { self.vorn[k][i][p] } else { Some(self.welt[k][i][p]) };
                if let Some(id) = id {
                    s.set_transform(id, &t)?;
                }
            }
        }
        Ok(())
    }

    /// (once a frame) the weapons' textures as large as they are seen: whole on the one in the hands, by their distance on those that lie in the
    /// armoury; a small one's worth of the others stays.  `fy` the view's pixels per unit of tan(angle), `sofort`: up at once (a picture)
    pub fn strom(&mut self, r: &mut Renderer, st: &Stand, auge: Vec3, fy: f64, sofort: bool) -> gpu::Result<()> {
        let Some(m) = self.vorrat.strom.as_mut() else { return Ok(()) };
        m.sofort = sofort;
        for &e in st.waffe.iter().chain(st.flieger.iter().map(|f| &f.0)).flat_map(|&k| &self.mip[k]) {
            m.wunsch(e, 4096.0);
        }
        for &(k, ort) in &self.lager {
            let d = ((ort - auge).length() - 0.5).max(0.3);
            for &e in self.mip[k].iter().filter(|_| d < 60.0) {
                let dichte = m.eintraege[e].dichte as f64;
                m.wunsch(e, if dichte > 0.0 { 0.5 * fy / (d * dichte) } else { 0.0 });
            }
        }
        self.vorrat.stroemen(r)
    }

    /// (the measurement) bytes of the weapons' textures on the GPU now, and if each were whole
    pub fn strom_stand(&self) -> (u64, u64) {
        self.vorrat.strom.as_ref().map_or((0, 0), |m| (m.bytes(), m.voll_bytes()))
    }

    /// one of each in the armoury's two shelters (waffenausgabe.rs), its joints at rest
    fn auslegen(&mut self, s: &mut Scene, gel: &Gelaende) -> gpu::Result<()> {
        for (name, l) in game2_core::waffenausgabe::waffen(gel) {
            let Some(k) = self.waffen.iter().position(|w| w.datei == name) else { continue };
            let Some(m) = self.modelle[k].as_ref() else { continue };
            self.lager.push((k, l.pos));
            let f = gruppen(&self.waffen[k], &[]);
            for (i, teile) in m.stoffe.iter().enumerate() {
                let t = match m.gelenk[i] {
                    Some(j) if !f[j].1 => continue,
                    Some(j) => l.mul(&f[j].0),
                    None => l,
                };
                for &(mesh, material) in teile {
                    s.add(Instance { mesh, material, transform: transform(&t, [1.0; 3]) })?;
                }
            }
        }
        Ok(())
    }

    /// once a frame: the weapon where the player holds it, the flash and the cases of new shots.  `hand`: the figure's right hand in the
    /// world when it is in the picture over the shoulder
    /// `hand`: over the shoulder where the weapon is (true: the soldier's grip, its own placement; false: only the figure's right hand)
    pub fn setzen(&mut self, s: &mut Scene, mut fx: Option<&mut Effects>, gel: &Gelaende, st: &Stand, ansicht: &View, hand: Option<(Iso, bool)>) -> gpu::Result<()> {
        if !self.ausgelegt {
            self.ausgelegt = true;
            self.auslegen(s, gel)?;
        }
        // (through a magnifying sight the HUD's picture of it is all one sees: the weapon goes)
        let fernrohr = st.zielen > OKULAR && st.waffe.and_then(|k| self.waffen[k].visiere.get(st.visier)).is_some_and(|v| v.vergroesserung > 1.0);
        let vorn = st.waffe.filter(|_| st.ich && !fernrohr);
        let hinten = st.waffe.filter(|_| !st.ich && hand.is_some() && st.gezogen > 0.3);
        // ((military wave 3) his field glasses on their way to the eyes, or in his hands as he is seen from outside)
        let glas = match self.glas.as_mut() {
            Some(g) => g.setzen(s, &st.glas, hand.filter(|h| h.1).map(|h| h.0))?,
            None => false,
        };
        if self.linse != (vorn.is_some() || glas) {
            self.linse = vorn.is_some() || glas;
            s.set_viewmodel(if self.linse { Some(Viewmodel::new(FELD, 0.01, 6.0)) } else { None }.as_ref())?;
        }
        for (art, jetzt) in [(0usize, vorn), (1, hinten)] {
            if let Some(alt) = self.gezeigt[art].filter(|a| Some(*a) != jetzt) {
                self.legen(s, alt, art == 0, None)?;
            }
            self.gezeigt[art] = jetzt;
        }
        // (the weapon's frame in the camera's, in the world's)
        let mut lage: Option<(Iso, bool)> = None;
        if let Some(k) = vorn {
            let i = zur_kamera(&self.lage(k, st));
            self.legen(s, k, true, Some((&i, &st.gelenke)))?;
            lage = Some((i, true));
        }
        // ---- his arms: at the weapon, at the glasses on their way to the eyes (nothing of him is seen beside them)
        if let Some(a) = self.arme.as_mut() {
            let wo = match vorn {
                Some(k) => a.werk.an_waffe(k, &self.waffen[k], st, &a.werk.lage(k, &self.waffen[k], st)),
                None if glas => a.werk.am_glas(crate::bild_arme::glas_weg(st.glas.auf), &crate::bild_fernglas::im_auge(&st.glas)),
                None => None,
            };
            a.setzen(s, wo)?;
        }
        if let (Some(k), Some((h, fest))) = (hinten, hand) {
            // (the soldier holds it by its grip (soldat::waffe_iso); a figure without him: at the right hand, along where it looks)
            let i = if fest {
                h
            } else {
                let (fwd, _, _) = game::camera::basis(st.blick[0], st.blick[1]);
                Iso::new(h.pos, Quat::from_rotation_arc(Vec3::Z, fwd))
            };
            self.legen(s, k, false, Some((&i, &st.gelenke)))?;
            lage = Some((i, false));
        }
        // ---- new shots: the flash, a case
        if let (Some(k), Some((i, kamera))) = (st.waffe, lage) {
            let w = &self.waffen[k];
            let punkt = |p: Vec3| if kamera { in_welt(ansicht, i.transform_point(p)) } else { i.transform_point(p) };
            let richtung = |d: Vec3| if kamera { in_welt(ansicht, i.rot.rotate(d)) - ansicht.eye } else { i.rot.rotate(d) };
            let neu = self.schuss.is_some_and(|n| st.schuesse > n);
            let m = punkt(w.muendung);
            // (through a magnifying sight no smoke: it would cover the picture)
            let rauch = if st.zielen > 0.5 && w.visiere.get(st.visier).is_some_and(|v| v.vergroesserung > 1.0) { 0.0 } else { 0.3 };
            let vor = richtung(Vec3::Z).normalize_or_zero().to_array();
            // ((military wave 2) a launcher: a gun's flash, the grenade's dull and small, a tube's out of its mouth; no case flies (the
            // grenade's comes out when it is reloaded, a tube has none))
            if let (true, Some(r), Some(fx)) = (neu, geschoss(w), fx.as_deref_mut()) {
                fx.once(s, Effect::Muzzle, &Dose::towards(m.to_array(), vor).sized(if r.waffe.flug == Flug::Geschoss { 0.3 } else { 0.55 }).smoky(rauch + 0.2))?;
            }
            if neu && geschoss(w).is_none() {
                let (gross, huelse) = match patrone(w).map(|p| p.0.kaliber) {
                    // (the model list: a shotgun's plastic case, a pistol's short one)
                    _ if w.schrot > 0 => (0.75, [0.0103, 0.0103, 0.068]),
                    Some(x) if x > 8.0 => (0.4, [0.0049, 0.0049, 0.019]),
                    Some(x) if x > 7.0 => (0.7, [0.0062, 0.0062, 0.051]),
                    Some(x) if x > 5.0 => (0.55, [0.0048, 0.0048, 0.045]),
                    _ => (0.4, [0.0040, 0.0040, 0.030]),
                };
                if let Some(fx) = fx.as_deref_mut() {
                    fx.once(s, Effect::Shot, &Dose::towards(m.to_array(), vor).sized(if w.gedaempft { 0.08 } else { gross }).smoky(rauch))?;
                }
                // (out of the port, turning, a little different each time)
                self.wurf = self.wurf.wrapping_add(1);
                let mut z = base::rng::Pcg32::derive(0x6875_656C_7365, self.wurf as u64);
                let mut r = || z.f64() - 0.5;
                let hin = richtung(w.auswurf_richtung).normalize_or_zero();
                let v = hin * (2.6 + 1.2 * r()) + Vec3::new(0.4 * r(), 0.5 + 0.4 * r(), 0.4 * r());
                let achse = richtung(Vec3::X).normalize_or_zero();
                let rot = Quat::from_rotation_arc(Vec3::Z, achse);
                let w_dreh = Vec3::new(25.0 * r(), 30.0 + 20.0 * r(), 25.0 * r());
                let masse = huelse.map(|x| x as f32);
                if self.huelsen.len() >= HUELSEN {
                    let alt = self.huelsen.remove(0);
                    s.remove(alt.inst)?;
                }
                let inst = s.add(Instance { mesh: self.huelse.0, material: self.huelse.1, transform: UNTEN })?;
                self.huelsen.push(Huelse { inst, ort: punkt(w.auswurf), v, rot, w: w_dreh, masse, seit: 0.0 });
            }
        }
        self.schuss = Some(st.schuesse);
        // ---- ((military wave 2) a tube's back blast: fire and smoke out of its end, and the ground behind it blown off in a ring of dust)
        // (by the shot's number, as the flashes: what was before this picture began is not shown again)
        if let (Some((_, o, d)), Some(fx)) = (st.rueckstrahl.filter(|r| self.strahl.is_some_and(|n| r.0 > n)), fx.as_deref_mut()) {
            fx.once(s, Effect::Muzzle, &Dose::towards(o.to_array(), d.to_array()).sized(1.2).smoky(0.8))?;
            let (x, z) = (o.x + 3.5 * d.x, o.z + 3.5 * d.z);
            let (ton, _) = crate::bild_rauch::boden_staub(gel, x, z);
            let unten = gel.hoehe(x, z);
            fx.once(s, Effect::Blow, &Dose::new([x, unten + 0.1, z]).over_ground(unten).tinted(ton).sized(1.4))?;
            fx.once(s, Effect::Pall, &Dose::new([x, unten + 0.2, z]).over_ground(unten).tinted(ton.map(|v| 1.7 * v)).sized(0.75).strong(0.6))?;
        }
        self.strahl = Some(st.rueckstrahl.map_or(self.strahl.unwrap_or(0), |r| r.0));
        // ---- the rounds in the air: a tube's warhead or missile along its way (the grenade is too small and quick to see)
        let mut frei = alloc::vec![true; self.fluege.len()];
        for &(k, ort, v) in &st.flieger {
            if let Some(n) = (0..self.fluege.len()).find(|&n| frei[n] && self.fluege[n].0 == k) {
                frei[n] = false;
                let t = transform(&Iso::new(ort, Quat::from_rotation_arc(Vec3::Z, v.normalize_or_zero())), [1.0; 3]);
                for id in &self.fluege[n].1 {
                    s.set_transform(*id, &t)?;
                }
            }
        }
        for (f, _) in self.fluege.iter().zip(&frei).filter(|(_, x)| **x) {
            for id in &f.1 {
                s.set_transform(*id, &UNTEN)?;
            }
        }
        // ---- the cases fly, bounce, lie, go (by the game's time: they stand while it pauses)
        let dt = clamp((st.takt - self.takt) * DT, 0.0, 0.1);
        self.takt = st.takt;
        let mut weg = Vec::new();
        for (n, h) in self.huelsen.iter_mut().enumerate() {
            h.seit += dt;
            if h.seit > LIEGT {
                weg.push(n);
                continue;
            }
            let boden = gel.hoehe(h.ort.x, h.ort.z) + if gel.beton_da(h.ort.x, h.ort.z) { PLATTE } else { 0.0 } + h.masse[0] as f64;
            if h.ort.y > boden + 1e-3 || h.v.y > 0.0 {
                h.v.y -= 9.81 * dt;
                h.ort += h.v * dt;
                h.rot = Quat::from_scaled_axis(h.w * dt).mul(h.rot).normalize();
                if h.ort.y < boden {
                    // (it bounces a little and rolls out)
                    h.ort.y = boden;
                    h.v = Vec3::new(h.v.x * 0.45, (-h.v.y * 0.3).min(1.2), h.v.z * 0.45);
                    h.w = h.w * 0.5;
                    if h.v.y < 0.25 {
                        h.v = Vec3::ZERO;
                        // (it lies on its side)
                        let quer = h.rot.rotate(Vec3::Z);
                        h.rot = Quat::from_rotation_arc(quer, Vec3::new(quer.x, 0.0, quer.z).normalize_or_zero()).mul(h.rot);
                    }
                }
            }
            s.set_transform(h.inst, &transform(&Iso::new(h.ort, h.rot), h.masse))?;
        }
        for n in weg.into_iter().rev() {
            let h = self.huelsen.remove(n);
            s.remove(h.inst)?;
        }
        Ok(())
    }
}

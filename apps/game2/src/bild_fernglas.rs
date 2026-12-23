// bild_fernglas -- (Munster, military wave 3) the soldier's field glasses in the picture (game2_core's fernglas.rs): on their way to his eyes in
// front of the camera (the scene's viewmodel, as his weapons are: bild_handwaffe.rs, which calls this), seen from outside in his two hands.
// At the eyes the glasses themselves are gone: there fernglas_hud.rs draws what one sees through them
//
//   Stand    what a picture needs of them, mixed between two ticks
//   Teil     the model (munster_fernglas) with its instances for both views

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::fernglas::{Fernglas, AM_AUGE};
use game2_core::spiel::{Modus, Spiel};
use physics::math::{clamp, sin};
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Renderer, Scene};

use crate::fuhrpark::{transform, Lader, Modell, Vorrat};
use crate::welt::Welt;

/// the axis of its eyepieces over its lowest point, the end of their rubber behind its middle (content/geraet/fernglas.jfs)
const ACHSE: f64 = 0.0284;
const OKULAR: f64 = 0.080;
/// out of sight
const UNTEN: render3d::Transform = render3d::Transform { pos: [0.0, -60.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    /// they are in his hands; how far up; he is seen from outside
    pub da: bool,
    pub auf: f64,
    pub aussen: bool,
    /// the magnification of the picture now, which of the two it goes to
    pub mal: f64,
    pub stufe: usize,
    /// on foot (at an observer's place nobody is seen from outside); how fast he walks, the game's time (ticks)
    pub zu_fuss: bool,
    pub tempo: f64,
    pub takt: f64,
}

impl Stand {
    pub fn von(s: &Spiel) -> Stand {
        let g: &Fernglas = &s.glas;
        if !g.in_der_hand() {
            return Stand::default();
        }
        let zu_fuss = s.modus == Modus::ZuFuss;
        Stand { da: true, auf: g.auf, aussen: g.aussen, mal: g.vergroesserung(), stufe: g.stufe, zu_fuss, tempo: if zu_fuss { s.tempo() } else { 0.0 }, takt: s.takt as f64 }
    }

    /// between two ticks (k: 0 the first, 1 the second)
    pub fn zwischen(a: &Stand, b: &Stand, k: f64) -> Stand {
        if a.da != b.da || a.aussen != b.aussen {
            return *b;
        }
        let m = |x: f64, y: f64| x + (y - x) * k;
        Stand { auf: m(a.auf, b.auf), mal: m(a.mal, b.mal), tempo: m(a.tempo, b.tempo), takt: m(a.takt, b.takt), ..*b }
    }

    /// the picture is the one through them
    pub fn am_auge(&self) -> bool {
        self.da && !self.aussen && self.auf >= AM_AUGE
    }
}

/// the glasses' frame in the eye's (x left, y up, z ahead) on their way from the chest up
pub fn im_auge(st: &Stand) -> Iso {
    let k = clamp(st.auf / AM_AUGE, 0.0, 1.0);
    // (first up before his face, then up to the eyes: on a straight way they would only be in the picture when it is dark already)
    let (hoch, heran) = (1.0 - (1.0 - k) * (1.0 - k), k * k);
    let unten = Vec3::new(0.0, -0.32, 0.40);
    let oben = Vec3::new(0.0, -ACHSE, OKULAR + 0.035);
    // (his steps, the less the nearer they are to his face)
    let gang = clamp(st.tempo / 1.5, 0.0, 1.5) * (1.0 - 0.8 * k);
    let schritt = Vec3::new(0.005 * gang * sin(0.105 * st.takt), 0.005 * gang * sin(0.21 * st.takt), 0.0);
    let ort = Vec3::new(0.0, unten.y + (oben.y - unten.y) * hoch, unten.z + (oben.z - unten.z) * heran);
    Iso::new(ort + schritt, Quat::from_axis_angle(Vec3::X, 0.75 * (1.0 - hoch)))
}

pub struct Teil {
    /// the parts of the hand's glasses, for the viewmodel and in the world
    vorn: Vec<InstanceId>,
    welt: Vec<InstanceId>,
    gezeigt: [bool; 2],
}

impl Teil {
    /// the model from the training area's bake (None: a world baked without it; the glasses work, they are not seen)
    pub fn neu(r: &mut Renderer, s: &mut Scene, welt: &Welt) -> Result<Option<Teil>, String> {
        const NAME: &str = "munster_fernglas";
        if !welt.hat_munster(NAME) {
            return Ok(None);
        }
        let e = |x: gpu::GpuError| alloc::format!("{x}");
        let mut vorrat = Vorrat::default();
        // (all of it is one group)
        let g: crate::fuhrpark::Gruppierung = Arc::new(|_: &str| Some(String::from("glas")));
        let f = Lader::neu(alloc::vec![(welt.munster_ordner(NAME), Some(g))]).naechstes()?.ok_or("das Fernglas fehlt")?;
        let modell = Modell::neu(r, &mut vorrat, &f)?;
        let mut t = Teil { vorn: Vec::new(), welt: Vec::new(), gezeigt: [false; 2] };
        for &(mesh, k) in modell.gruppen.iter().flat_map(|g| &g.teile) {
            let material = vorrat.stoff(r, &f.doc.materials[k], [1.0; 3]).map_err(e)?;
            t.vorn.push(s.add_viewmodel(Instance { mesh, material, transform: UNTEN }).map_err(e)?);
            t.welt.push(s.add(Instance { mesh, material, transform: UNTEN }).map_err(e)?);
        }
        if t.welt.is_empty() {
            return Err(alloc::format!("{NAME}: das Modell hat keine Teile"));
        }
        Ok(Some(t))
    }

    /// once a frame -> they are drawn before the camera (its lens is needed).  `hand`: where the soldier holds them in the world
    pub fn setzen(&mut self, s: &mut Scene, st: &Stand, hand: Option<Iso>) -> gpu::Result<bool> {
        let vorn = (st.da && !st.aussen && st.auf > 0.0 && !st.am_auge()).then(|| crate::bild_handwaffe::zur_kamera(&im_auge(st)));
        let welt = hand.filter(|_| st.da && st.zu_fuss && st.aussen);
        for (art, (lage, ids)) in [(vorn, &self.vorn), (welt, &self.welt)].into_iter().enumerate() {
            if lage.is_some() || self.gezeigt[art] {
                let t = lage.map_or(UNTEN, |i| transform(&i, [1.0; 3]));
                for id in ids {
                    s.set_transform(*id, &t)?;
                }
            }
            self.gezeigt[art] = lage.is_some();
        }
        Ok(vorn.is_some())
    }
}

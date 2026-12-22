// schirme -- (Munster) the living screens in the cabin of the Pegasus: they show the real state of the reconnaissance (game2_core's
// aufklaerung.rs), at every desk the same five, on the leader's wall the map
//
//   Lage       what they show, taken of the game while somebody is in the Pegasus
//   Maler      the pictures: a dark ground, a calm blue and grey, amber for what is chosen; 0 the map with directions and finds, beside it
//              the find chosen; 1 the list; 2 the sound picture with the three names; 3 the moving band of signals; 4 the plane, the search
//   Teile      the textures and the quads a millimetre before the model's own dark screens.  Made dark when somebody comes near the first time;
//              then one picture every few frames, in turn, only while he is there: a thread paints and packs it (the map takes some
//              milliseconds), the frame only puts it up.  Before that they cost nothing
//
// Nothing of a vehicle that was not found is on them: what is drawn comes from Aufklaerung::funde alone.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::aufklaerung::{klangbild, Band, Fund, Kenntnis, Peilung, Signal, Suche, NENNEN_AB, REICHWEITE, TOENE, VIERTEL};
use game2_core::munster::Gelaende;
use game2_core::pegasus::{Bahn, Form, Schirm, Zentrale};
use game2_core::spiel::Spiel;
use gfx::{Dc, Surface, FMT_XRGB};
use physics::math::{atan2, sincos, sqrt};
use physics::{Iso, Vec3};
use render3d::{Instance, InstanceId, Light, Material, MaterialDesc, MeshData, MeshId, Renderer, Sampling, Scene, TexelFormat, TextureId, TextureLevels, TextureRef, Transform, Wrap};
use rt::sync::SpinLock;
use ui::Style;

use crate::fuhrpark::transform;
use crate::spielerkarte::{self, planquadrat, Grund};
use crate::texte::{fuell, t};

const GRAD: f64 = core::f64::consts::PI / 180.0;
const UNTEN: Transform = Transform { pos: [0.0, -900.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], scale: [0.01; 3] };

/// what the screens show
#[derive(Clone, Debug, PartialEq)]
pub struct Lage {
    /// the plane's number
    pub nr: usize,
    pub uhr: u64,
    pub ort: Vec3,
    /// 0 north, clockwise (radians); m/s; m above the ground
    pub kurs: f64,
    pub tempo: f64,
    pub ueber: f64,
    pub bahn: Bahn,
    pub kreist: bool,
    pub funde: Vec<Fund>,
    pub peilungen: Vec<Peilung>,
    pub signale: Vec<Signal>,
    pub suche: Suche,
    pub gewaehlt: Option<u32>,
    pub hoert: bool,
    pub an: bool,
    pub uebung: bool,
    /// one's own side's vehicles: where, whether whole
    pub eigene: Vec<([f64; 2], bool)>,
}

impl Lage {
    /// (None: nobody is in or beside a Pegasus: nobody would see it)
    pub fn von(s: &Spiel) -> Option<Lage> {
        let g = s.gefecht.as_ref()?;
        let p = g.panzer.iter().find(|p| p.pegasus().is_some() && !p.zerstoert())?;
        let l = p.lage(&s.sim);
        if (l.pos - s.fokus()).length() > 40.0 {
            return None;
        }
        let a = &g.aufklaerung;
        let v = s.sim.velocity(p.koerper).map_or(Vec3::ZERO, |v| v.0);
        let vorn = l.rot.rotate(Vec3::Z);
        Some(Lage {
            nr: p.nr,
            uhr: g.uhr,
            ort: l.pos,
            kurs: atan2(vorn.x, -vorn.z),
            tempo: v.length(),
            ueber: p.flug.as_ref().map_or(0.0, |f| f.ueber),
            bahn: p.pegasus().map(|k| k.1.bahn).unwrap_or_default(),
            kreist: p.kreist(),
            funde: a.funde.clone(),
            peilungen: a.peilungen.clone(),
            signale: a.signale.clone(),
            suche: a.suche,
            gewaehlt: a.gewaehlt,
            hoert: a.hoert,
            an: a.an,
            uebung: a.uebung,
            eigene: g.panzer.iter().filter(|q| q.seite == g.seite && q.nr != p.nr && q.jet().is_none()).map(|q| { let o = q.lage(&s.sim).pos; ([o.x, o.z], !q.zerstoert()) }).collect(),
        })
    }
}

// ---- the colours

const GRUND: u32 = 0xFF0C_141B;
const FELD: u32 = 0xFF13_1F29;
const RAND: u32 = 0xFF2B_3F4E;
const TEXT: u32 = 0xFFCF_DCE4;
const LEISE: u32 = 0xFF7D_94A3;
const BLAU: u32 = 0xFF6F_B4E0;
const AMBER: u32 = 0xFFFF_B347;
const ROT: u32 = 0xFFFF_6A4A;
const GRUEN: u32 = 0xFF8F_C880;

/// how long ago, as one reads it
pub fn alter(s: f64) -> String {
    if s < 3.0 {
        t("jetzt")
    } else if s < 60.0 {
        fuell(&t("vor {} s"), &[format!("{}", s as i64)])
    } else {
        fuell(&t("vor {} min"), &[format!("{}", (s / 60.0) as i64)])
    }
}

/// a picture to paint on
struct Tafel<'a> {
    sf: Surface,
    dc: Dc,
    text: &'a mut text::Text,
}

impl Tafel<'_> {
    fn neu(w: i32, h: i32, text: &mut text::Text) -> Tafel<'_> {
        let sf = Surface::new(w, h, FMT_XRGB);
        let mut dc = Dc::new(w, h);
        dc.begin(&sf);
        let mut t = Tafel { sf, dc, text };
        t.rect(0, 0, w, h, GRUND);
        t
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, farbe: u32) {
        self.dc.set_color(farbe);
        self.dc.fill(&mut self.sf, x, y, w, h);
    }

    fn rahmen(&mut self, x: i32, y: i32, w: i32, h: i32, farbe: u32) {
        self.dc.set_color(farbe);
        self.dc.frame(&mut self.sf, x, y, w, h);
    }

    /// `ax` 0 left, 1 centred, 2 right -> how wide it is
    fn schrift(&mut self, x: i32, y: i32, s: &str, px: i32, fett: bool, farbe: u32, ax: u8) -> i32 {
        self.text.set_font(if fett { text::FONT_BOLD } else { text::FONT_REG }, px << 8);
        let w = self.text.width(s);
        let x = match ax {
            0 => x,
            1 => x - w / 2,
            _ => x - w,
        };
        self.dc.set_color(farbe);
        self.text.draw(&mut self.dc, &mut self.sf, x, y, s.as_bytes());
        w
    }

    fn punkt(&mut self, x: i32, y: i32, farbe: u32, deckt: f64) {
        let k = self.dc.clip;
        if x < k[0].max(0) || y < k[1].max(0) || x >= k[2].min(self.sf.w) || y >= k[3].min(self.sf.h) || deckt <= 0.0 {
            return;
        }
        let i = (y * self.sf.stride + 4 * x) as usize;
        let d = deckt.min(1.0) * f64::from(farbe >> 24) / 255.0;
        if let Some(p) = self.sf.px.get_mut(i..i + 4) {
            for (b, k) in p.iter_mut().zip([0, 8, 16]) {
                let z = f64::from(farbe >> k & 255);
                *b = (f64::from(*b) + (z - f64::from(*b)) * d + 0.5) as u8;
            }
        }
    }

    fn linie(&mut self, a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32) {
        let halb = 0.5 * breit;
        let (d, l2) = ([b[0] - a[0], b[1] - a[1]], (b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        let (w, h) = (f64::from(self.sf.w), f64::from(self.sf.h));
        let (x0, x1) = ((a[0].min(b[0]) - halb - 1.0).clamp(0.0, w) as i32, (a[0].max(b[0]) + halb + 1.0).clamp(0.0, w) as i32);
        let (y0, y1) = ((a[1].min(b[1]) - halb - 1.0).clamp(0.0, h) as i32, (a[1].max(b[1]) + halb + 1.0).clamp(0.0, h) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = [f64::from(x) + 0.5 - a[0], f64::from(y) + 0.5 - a[1]];
                let u = if l2 > 0.0 { ((p[0] * d[0] + p[1] * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let (ex, ey) = (p[0] - d[0] * u, p[1] - d[1] * u);
                self.punkt(x, y, farbe, halb + 0.5 - sqrt(ex * ex + ey * ey));
            }
        }
    }

    fn zug(&mut self, p: &[[f64; 2]], zu: bool, breit: f64, farbe: u32) {
        for i in 0..p.len().saturating_sub(usize::from(!zu)) {
            self.linie(p[i], p[(i + 1) % p.len()], breit, farbe);
        }
    }

    /// a bar from 0 to 1
    fn balken(&mut self, r: [i32; 4], v: f64, farbe: u32) {
        self.rect(r[0], r[1], r[2], r[3], 0xFF1E_2E3A);
        self.rect(r[0], r[1], (f64::from(r[2]) * v.clamp(0.0, 1.0) + 0.5) as i32, r[3], farbe);
    }
}

/// a find's colour: what is chosen amber, what is known by name red, the rest paler; older ones fade
fn farbe(f: &Fund, gewaehlt: bool) -> u32 {
    let a = (255.0 * (1.0 - 0.62 * f.alter / game2_core::aufklaerung::VERGISST)) as u32;
    let c = if gewaehlt { AMBER } else if matches!(f.kenntnis(), Kenntnis::Art(_)) { ROT } else { 0xFFE8_A890 };
    a << 24 | c & 0x00FF_FFFF
}

pub fn sicher(w: f64) -> i64 {
    (100.0 * w + 0.5) as i64
}

/// paints the pictures, keeps the map's ground
pub struct Maler {
    text: text::Text,
    karte: Option<(Surface, Arc<Gelaende>)>,
}

/// the pictures: how large each is painted; the texture it lies in is the square of the width
const GROSS: [[i32; 2]; 5] = [[1024, 640], [512, 512], [512, 512], [512, 288], [512, 288]];
/// half the map's side (m): the plane circles round the area
const KARTE: f64 = 1900.0;

impl Maler {
    pub fn neu() -> Maler {
        let st = &style::STYLE;
        Maler { text: text::Text::new(st.fonts(), st.font_names()), karte: None }
    }

    /// the ground dark, once for a ground
    fn grund(&mut self, g: &Arc<Gelaende>) -> &Surface {
        if !self.karte.as_ref().is_some_and(|k| Arc::ptr_eq(&k.1, g)) {
            let n = GROSS[0][1];
            let m = 2.0 * KARTE / f64::from(n);
            let grund = Grund::neu(g);
            let fertig = rt::sync::SpinLock::new(Vec::new());
            let (gg, gr) = (&**g, &grund);
            const TEILE: usize = 8;
            let h = n as usize / TEILE;
            let _ = plat::parallel_for(TEILE, &|j, _| {
                let px = spielerkarte::malen(gg, gr, m, -KARTE, -KARTE + (j * h) as f64 * m, n as usize, h);
                fertig.lock().push((j, px));
            });
            let mut stuecke = core::mem::take(&mut *fertig.lock());
            stuecke.sort_unstable_by_key(|x| x.0);
            let mut sf = Surface::new(n, n, FMT_XRGB);
            let hell: Vec<u8> = stuecke.into_iter().flat_map(|x| x.1).collect();
            let halb = game2_core::munster::HALB + 60.0;
            for y in 0..n as usize {
                for x in 0..n as usize {
                    let i = 4 * (y * n as usize + x);
                    let (wx, wz) = (x as f64 * m - KARTE, y as f64 * m - KARTE);
                    let Some(q) = hell.get(i..i + 3) else { continue };
                    // (its light picture turned to night: dark, bluish, its lines still to be seen)
                    let l = (0.11 * f64::from(q[0]) + 0.59 * f64::from(q[1]) + 0.30 * f64::from(q[2])) / 255.0;
                    let k = 0.10 + 0.34 * l * l;
                    let aussen = if wx.abs() > halb || wz.abs() > halb { 0.45 } else { 1.0 };
                    let j = (y as i32 * sf.stride) as usize + 4 * x;
                    for (c, f) in [(0, 0.92), (1, 0.86), (2, 0.66)] {
                        sf.px[j + c] = ((f64::from(q[c]) * 0.16 + 255.0 * k * f * 0.62) * aussen).min(255.0) as u8;
                    }
                }
            }
            self.karte = Some((sf, g.clone()));
        }
        match &self.karte {
            Some(k) => &k.0,
            None => unreachable!(),
        }
    }

    /// picture number n
    pub fn malen(&mut self, n: usize, l: &Lage, g: Option<&Arc<Gelaende>>) -> Surface {
        let [w, h] = GROSS[n];
        let hinten = g.filter(|_| n == 0).map(|g| self.grund(g).px.clone());
        let mut z = Tafel::neu(w, h, &mut self.text);
        match n {
            0 => karte(&mut z, l, hinten),
            1 => liste(&mut z, l),
            2 => klang(&mut z, l),
            3 => band(&mut z, l),
            _ => stand(&mut z, l),
        }
        z.sf
    }
}

/// the map: the ground, the grid, the plane's way, the directions, the finds; beside it the find chosen
fn karte(z: &mut Tafel, l: &Lage, hinten: Option<Vec<u8>>) {
    let n = GROSS[0][1];
    if let Some(px) = hinten {
        for y in 0..n as usize {
            let (a, b) = (y * z.sf.stride as usize, y * 4 * n as usize);
            let r = 4 * n as usize;
            if let (Some(zu), Some(von)) = (z.sf.px.get_mut(a..a + r), px.get(b..b + r)) {
                zu.copy_from_slice(von);
            }
        }
    } else {
        z.rect(0, 0, n, n, FELD);
    }
    let m = 2.0 * KARTE / f64::from(n);
    let p = |o: [f64; 2]| [(o[0] + KARTE) / m, (o[1] + KARTE) / m];
    z.dc.clip_push(0, 0, n, n);
    // ---- the grid of the player's map: its squares have the same names
    let halb = game2_core::munster::HALB;
    for k in 0..=10 {
        let c = -halb + 256.0 * f64::from(k);
        z.linie(p([c, -halb]), p([c, halb]), 1.0, 0x38A8_C4D8);
        z.linie(p([-halb, c]), p([halb, c]), 1.0, 0x38A8_C4D8);
        if k < 10 {
            let q = p([c + 128.0, c + 128.0]);
            z.schrift(q[0] as i32, (p([0.0, -halb])[1] - 6.0) as i32, &format!("{}", (b'A' + k as u8) as char), 14, true, LEISE, 1);
            z.schrift((p([-halb, 0.0])[0] - 6.0) as i32, q[1] as i32 + 5, &format!("{}", k + 1), 14, true, LEISE, 2);
        }
    }
    // ---- where it is looked
    if let Some(v) = l.suche.viertel {
        let (x, y) = (if v == 0 || v == 3 { -halb } else { 0.0 }, if v < 2 { -halb } else { 0.0 });
        let e = [[x, y], [x + halb, y], [x + halb, y + halb], [x, y + halb]].map(p);
        z.zug(&e, true, 2.0, 0xA06F_B4E0);
    }
    // ---- the plane's way
    if l.bahn.an {
        let q: Vec<[f64; 2]> = l.bahn.linie(72).into_iter().map(p).collect();
        for k in (0..q.len()).step_by(2) {
            z.linie(q[k], q[(k + 1) % q.len()], 1.6, 0xB06F_B4E0);
        }
    }
    // ---- one's own
    for (o, ganz) in &l.eigene {
        let q = p(*o);
        z.rect(q[0] as i32 - 4, q[1] as i32 - 3, 8, 6, if *ganz { 0xFF4C_86B8 } else { 0xFF50_585E });
    }
    // ---- the directions, the newest strongest
    for b in &l.peilungen {
        let (s, c) = sincos(b.winkel);
        let a = (170.0 * (1.0 - b.seit / 9.0)) as u32;
        let f = if Some(b.fund) == l.gewaehlt { AMBER } else { BLAU };
        z.linie(p(b.von), p([b.von[0] + s * 5200.0, b.von[1] - c * 5200.0]), 1.4, a << 24 | f & 0x00FF_FFFF);
    }
    // ---- the finds: the ellipse, a cross, the number
    for f in &l.funde {
        let mein = Some(f.nr) == l.gewaehlt;
        let c = farbe(f, mein);
        let q: Vec<[f64; 2]> = rund(f, 40).into_iter().map(p).collect();
        z.zug(&q, true, if mein { 2.6 } else { 1.7 }, c);
        let m = p(f.ort);
        for (x, y) in [(5.0, 0.0), (0.0, 5.0)] {
            z.linie([m[0] - x, m[1] - y], [m[0] + x, m[1] + y], 1.8, c);
        }
        z.schrift(m[0] as i32 + 8, m[1] as i32 - 6, &format!("{}", f.nr), 15, true, c, 0);
    }
    // ---- the plane
    let (s, c) = sincos(l.kurs);
    let o = p([l.ort.x, l.ort.z]);
    let d = |a: f64, b: f64| [o[0] + a * c + b * s, o[1] + a * s - b * c];
    for (a, b) in [(d(0.0, 12.0), d(0.0, -9.0)), (d(-13.0, -1.0), d(0.0, 4.0)), (d(13.0, -1.0), d(0.0, 4.0)), (d(-5.0, -9.0), d(5.0, -9.0))] {
        z.linie(a, b, 5.4, 0xD008_1016);
    }
    for (a, b) in [(d(0.0, 12.0), d(0.0, -9.0)), (d(-13.0, -1.0), d(0.0, 4.0)), (d(13.0, -1.0), d(0.0, 4.0)), (d(-5.0, -9.0), d(5.0, -9.0))] {
        z.linie(a, b, 2.8, 0xFFF2_F6F8);
    }
    z.dc.clip_pop();
    // ---- beside it: the find chosen
    let (x, w) = (n + 18, GROSS[0][0] - n - 36);
    z.rect(n, 0, 2, n, RAND);
    z.schrift(x, 34, &t("Lage"), 24, true, TEXT, 0);
    let art = if !l.an { t("am Boden: kein Empfang") } else if l.uebung { t("Übung") } else { t("Gefecht") };
    z.schrift(x + w, 34, &art, 18, false, if l.an { GRUEN } else { LEISE }, 2);
    z.rect(x, 48, w, 1, RAND);
    let Some(f) = l.funde.iter().find(|f| Some(f.nr) == l.gewaehlt) else {
        z.schrift(x, 90, &t(if l.an { "Noch nichts gehört." } else { "Hier erscheinen die Funde." }), 19, false, LEISE, 0);
        if l.an {
            z.schrift(x, 118, &t("Die Antennen suchen."), 19, false, LEISE, 0);
        }
        return;
    };
    z.schrift(x, 88, &fuell(&t("Fund {}"), &[format!("{}", f.nr)]), 20, true, AMBER, 0);
    z.schrift(x, 122, &t(f.kenntnis().name()), 27, true, TEXT, 0);
    let ([a, b], _) = f.ellipse();
    let zeilen = [
        (t("Planquadrat"), planquadrat(f.ort[0], f.ort[1])),
        (t("Genauigkeit"), format!("{} × {} m", (a / 5.0 + 0.5) as i64 * 5, (b / 5.0 + 0.5) as i64 * 5)),
        (t("Peilungen"), format!("{}", f.peilungen)),
        (t("Quelle"), t(if f.band == Band::Radar { "Radar" } else { "Funk" })),
        (t("Bewegung"), t(if f.faehrt { "fährt" } else { "steht" })),
        (t("gehört"), alter(f.alter)),
    ];
    for (i, (n, v)) in zeilen.iter().enumerate() {
        let y = 164 + 32 * i as i32;
        z.schrift(x, y, n, 19, false, LEISE, 0);
        z.schrift(x + w, y, v, 20, true, TEXT, 2);
    }
    let y = 374;
    z.schrift(x, y, &t("Sicherheit"), 19, false, LEISE, 0);
    z.schrift(x + w, y, &format!("{} %", sicher(f.wissen)), 20, true, TEXT, 2);
    z.balken([x, y + 10, w, 12], f.wissen, if f.erkannt() { GRUEN } else { AMBER });
    z.schrift(x, y + 52, &t("Aufnahme"), 19, false, LEISE, 0);
    z.balken([x, y + 62, w, 12], f.aufnahme / 14.0, BLAU);
    if l.hoert {
        z.schrift(x + w, y + 52, &t("wird abgehört"), 18, true, AMBER, 2);
    }
    // ---- what the hands can do now
    let tun = if f.erkannt() { "" } else if f.wissen >= NENNEN_AB { "1 2 3: nach dem Klangbild benennen" } else { "linke Maustaste: länger zuhören" };
    let y = n - 88;
    z.rect(x, y, w, 1, RAND);
    if !tun.is_empty() {
        z.schrift(x, y + 30, &t(tun), 18, false, AMBER, 0);
    }
    z.schrift(x, y + 58, &t(if f.gemeldet { "steht auf der Karte" } else { "B: auf die Karte" }), 18, false, if f.gemeldet { GRUEN } else { TEXT }, 0);
}

/// a find's ellipse as points of the ground
pub fn rund(f: &Fund, n: usize) -> Vec<[f64; 2]> {
    let ([a, b], w) = f.ellipse();
    let (sw, cw) = sincos(w);
    (0..n)
        .map(|i| {
            let (s, c) = sincos(i as f64 * core::f64::consts::TAU / n as f64);
            [f.ort[0] + a * c * cw - b * s * sw, f.ort[1] + a * c * sw + b * s * cw]
        })
        .collect()
}

/// the finds one below the other
fn liste(z: &mut Tafel, l: &Lage) {
    z.schrift(20, 38, &t("Funde"), 26, true, TEXT, 0);
    z.schrift(492, 38, &t("W S: wählen"), 18, false, LEISE, 2);
    z.rect(20, 52, 472, 2, RAND);
    if l.funde.is_empty() {
        z.schrift(256, 260, &t("noch keine"), 22, false, LEISE, 1);
        return;
    }
    // (eight fit: the one chosen is always among them)
    let am = l.funde.iter().position(|f| Some(f.nr) == l.gewaehlt).unwrap_or(0);
    let von = am.saturating_sub(5).min(l.funde.len().saturating_sub(8));
    for (i, f) in l.funde.iter().enumerate().skip(von).take(8) {
        let y = 62 + 55 * (i - von) as i32;
        let mein = i == am;
        if mein {
            z.rect(12, y, 488, 51, 0xFF22_3645);
            z.rect(12, y, 5, 51, AMBER);
        }
        z.schrift(56, y + 24, &format!("{}", f.nr), 20, true, if mein { AMBER } else { LEISE }, 2);
        z.schrift(70, y + 24, &t(f.kenntnis().name()), 20, mein, if matches!(f.kenntnis(), Kenntnis::Signal) { LEISE } else { TEXT }, 0);
        z.schrift(488, y + 24, &planquadrat(f.ort[0], f.ort[1]), 20, true, TEXT, 2);
        z.balken([70, y + 34, 200, 6], f.wissen, if f.erkannt() { GRUEN } else { AMBER });
        z.schrift(488, y + 44, &alter(f.alter), 16, false, if f.alter < 5.0 { BLAU } else { LEISE }, 2);
        if f.gemeldet {
            z.schrift(284, y + 44, &t("auf der Karte"), 16, false, GRUEN, 0);
        }
    }
}

fn toene(z: &mut Tafel, r: [i32; 4], v: &[f64; TOENE], farbe: u32) {
    let b = r[2] / TOENE as i32;
    for (i, x) in v.iter().enumerate() {
        let h = (f64::from(r[3]) * x.clamp(0.02, 1.0)) as i32;
        z.rect(r[0] + i as i32 * b + 2, r[1] + r[3] - h, b - 4, h, farbe);
    }
}

/// the sound picture of the find chosen, under it the three names it could have with theirs
fn klang(z: &mut Tafel, l: &Lage) {
    z.schrift(20, 38, &t("Klangbild"), 26, true, TEXT, 0);
    let Some(f) = l.funde.iter().find(|f| Some(f.nr) == l.gewaehlt) else {
        z.rect(20, 52, 472, 2, RAND);
        return;
    };
    z.schrift(492, 38, &fuell(&t("Fund {}"), &[format!("{}", f.nr)]), 20, true, AMBER, 2);
    z.rect(20, 52, 472, 2, RAND);
    z.rect(20, 62, 472, 156, FELD);
    toene(z, [28, 68, 456, 146], &f.klang(l.uhr), if f.alter < 1.5 { AMBER } else { 0xFFB0_8A50 });
    if f.wissen < NENNEN_AB && !f.erkannt() {
        z.schrift(256, 300, &t("Noch zu undeutlich."), 22, false, LEISE, 1);
        z.schrift(256, 334, &t("linke Maustaste: länger zuhören"), 20, false, AMBER, 1);
        return;
    }
    let richtig = match f.kenntnis() {
        Kenntnis::Art(a) => Some(a),
        _ => None,
    };
    for (i, a) in f.namen().into_iter().enumerate() {
        let y = 232 + 92 * i as i32;
        let falsch = f.falsch >> i & 1 != 0;
        let c = if richtig == Some(a) { GRUEN } else if falsch || f.erkannt() { 0xFF4A_5A66 } else { TEXT };
        z.rahmen(20, y, 472, 84, if richtig == Some(a) { GRUEN } else { RAND });
        z.schrift(38, y + 50, &format!("{}", i + 1), 28, true, if falsch || f.erkannt() { 0xFF4A_5A66 } else { AMBER }, 0);
        z.schrift(70, y + 48, &t(a.name()), 20, true, c, 0);
        toene(z, [296, y + 8, 192, 68], &klangbild(a), if falsch { 0xFF33_434E } else if richtig == Some(a) { GRUEN } else { BLAU });
        if falsch {
            z.linie([70.0, f64::from(y) + 41.0], [280.0, f64::from(y) + 41.0], 2.0, 0xFF80_4A40);
        }
    }
}

/// the moving band: radio on the left, radar on the right, the newest at the top
fn band(z: &mut Tafel, l: &Lage) {
    z.schrift(14, 27, &t("Signale"), 20, true, TEXT, 0);
    let grenze = 344;
    let hell = |b: Band| l.suche.band.is_none_or(|x| x == b);
    z.schrift(180, 27, &t("Funk"), 18, true, if hell(Band::Funk) { BLAU } else { 0xFF3E_5060 }, 0);
    z.schrift(grenze + 14, 27, &t("Radar"), 18, true, if hell(Band::Radar) { BLAU } else { 0xFF3E_5060 }, 0);
    z.schrift(500, 27, "T", 18, true, AMBER, 2);
    let (oben, hoch) = (38, 244);
    z.rect(6, oben, 500, hoch, 0xFF08_1118);
    // (noise that runs down with the time)
    for k in 0..44u64 {
        let zeile = l.uhr / 10 + k;
        let mut w = base::rng::Pcg32::derive(0x6261_6E64, zeile);
        for _ in 0..7 {
            let (x, b) = (w.f64(), w.f64());
            let y = oben + hoch - 6 - ((k as i32) * 244) / 44;
            z.rect(8 + (x * 490.0) as i32, y, 3 + (6.0 * b) as i32, 2, 0xFF12_2632);
        }
    }
    z.rect(grenze, oben, 2, hoch, RAND);
    let y_von = |takt: u64| f64::from(oben) + (l.uhr.saturating_sub(takt)) as f64 / 60.0 / 30.0 * f64::from(hoch);
    for s in &l.signale {
        let y0 = y_von(s.bis.min(l.uhr));
        let y1 = y_von(s.von).min(f64::from(oben + hoch));
        if y0 >= f64::from(oben + hoch) {
            continue;
        }
        let mein = Some(s.fund) == l.gewaehlt;
        let x = 8.0 + s.ton * 488.0;
        let c = if mein { AMBER } else if hell(s.band) { BLAU } else { 0xFF3E_5060 };
        let a = 90 + (165.0 * s.staerke.min(1.0)) as u32;
        let br = if s.band == Band::Radar { 16.0 } else { 10.0 };
        let mut y = y0;
        while y < y1.max(y0 + 3.0) {
            // (a radar comes round and round, radio is one breath)
            if s.band == Band::Funk || ((y - y0) as i64 / 4) % 2 == 0 {
                z.rect((x - 0.5 * br) as i32, y as i32, br as i32, 2, a << 24 | c & 0x00FF_FFFF);
            }
            y += 2.0;
        }
        z.schrift((x + 0.5 * br) as i32 + 4, (y0 + 12.0).min(f64::from(oben + hoch) - 2.0) as i32, &format!("{}", s.fund), 13, true, c, 0);
    }
}

/// the plane and where it is looked
fn stand(z: &mut Tafel, l: &Lage) {
    z.schrift(14, 27, "Pegasus", 20, true, TEXT, 0);
    let was = if l.kreist { t(if l.bahn.form == Form::Kreis { "Autopilot: Kreis" } else { "Autopilot: Rennbahn" }) } else if l.ueber < 2.0 { t("am Boden") } else { t("von Hand") };
    z.schrift(500, 27, &was, 18, true, if l.kreist { GRUEN } else { AMBER }, 2);
    z.rect(14, 38, 486, 2, RAND);
    let grad = l.kurs / GRAD + if l.kurs < 0.0 { 360.0 } else { 0.0 };
    for (i, (n, v)) in [(t("Höhe"), format!("{} m", (l.ort.y / 10.0 + 0.5) as i64 * 10)), (t("Tempo"), fuell(&t("{} km/h"), &[format!("{}", (l.tempo * 3.6 + 0.5) as i64)])), (t("Kurs"), format!("{:03}°", (grad + 0.5) as i64 % 360))].into_iter().enumerate() {
        let x = 14 + 164 * i as i32;
        z.schrift(x, 68, &n, 16, false, LEISE, 0);
        z.schrift(x, 98, &v, 25, true, TEXT, 0);
    }
    // (how far it hears from this height)
    let k = (0.30 + l.ueber / 850.0).clamp(0.30, 1.0);
    z.schrift(14, 134, &t("hört Funk bis"), 17, false, LEISE, 0);
    z.schrift(256, 134, &if l.an { format!("{} km", format!("{:.1}", REICHWEITE[0] * k / 1000.0).replace('.', if ui::i18n::language_code() == "de" { "," } else { "." })) } else { String::from("–") }, 18, true, TEXT, 0);
    z.balken([330, 122, 170, 12], if l.an { k } else { 0.0 }, BLAU);
    z.rect(14, 150, 486, 1, RAND);
    z.schrift(14, 180, &t("Suche"), 17, false, LEISE, 0);
    let b = match l.suche.band {
        None => t("Funk und Radar"),
        Some(Band::Funk) => t("nur Funk"),
        Some(Band::Radar) => t("nur Radar"),
    };
    z.schrift(120, 180, &b, 19, true, TEXT, 0);
    z.schrift(120, 206, &t(l.suche.viertel.map_or("ganzer Platz", |v| VIERTEL[v as usize % 4])), 19, true, TEXT, 0);
    // (the four quarters)
    for (v, (x, y)) in [(0, (404, 164)), (1, (430, 164)), (2, (430, 190)), (3, (404, 190))] {
        z.rect(x, y, 24, 24, if l.suche.viertel.is_none_or(|q| q == v) { 0xFF3A_7096 } else { 0xFF1E_2E3A });
    }
    z.schrift(498, 182, "A D", 15, true, AMBER, 2);
    z.rect(14, 224, 486, 1, RAND);
    z.schrift(14, 256, &t("Funde"), 17, false, LEISE, 0);
    let namen = l.funde.iter().filter(|f| matches!(f.kenntnis(), Kenntnis::Art(_))).count();
    z.schrift(120, 257, &fuell(&t("{}, davon {} erkannt"), &[format!("{}", l.funde.len()), format!("{namen}")]), 19, true, TEXT, 0);
}

// ---- onto the GPU

/// a block of BC7 in its mode 6 (one line through the colours, 16 steps): quick, and enough for a screen's flat colours
fn block(px: &[[i32; 3]; 16]) -> [u8; 16] {
    let (mut lo, mut hi) = ([255i32; 3], [0i32; 3]);
    let mut mitte = [0i32; 3];
    for p in px {
        for c in 0..3 {
            (lo[c], hi[c]) = (lo[c].min(p[c]), hi[c].max(p[c]));
            mitte[c] += p[c];
        }
    }
    let mitte = mitte.map(|m| m / 16);
    // (the diagonal of their box the way they lie: against the channel that spreads widest)
    let weit = (0..3).max_by_key(|&c| hi[c] - lo[c]).unwrap_or(0);
    let (mut a, mut b) = (lo, hi);
    for c in 0..3 {
        let kov: i32 = px.iter().map(|p| (p[c] - mitte[c]) * (p[weit] - mitte[weit])).sum();
        if kov < 0 {
            core::mem::swap(&mut a[c], &mut b[c]);
        }
    }
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let mut ix = [0u64; 16];
    if l2 > 0 {
        for (i, p) in px.iter().enumerate() {
            let s = (p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2];
            ix[i] = ((s * 15 + l2 / 2) / l2).clamp(0, 15) as u64;
        }
    }
    // (the first index has three bits: the ends change places where it needs the fourth)
    if ix[0] > 7 {
        core::mem::swap(&mut a, &mut b);
        for i in &mut ix {
            *i = 15 - *i;
        }
    }
    let mut v: u128 = 1 << 6;
    let mut am = 7;
    let mut hinein = |x: u64, n: u32| {
        v |= u128::from(x) << am;
        am += n;
    };
    for c in 0..3 {
        hinein(a[c] as u64 >> 1, 7);
        hinein(b[c] as u64 >> 1, 7);
    }
    hinein(127, 7);
    hinein(127, 7);
    hinein(1, 1);
    hinein(1, 1);
    for (i, x) in ix.iter().enumerate() {
        hinein(*x, if i == 0 { 3 } else { 4 });
    }
    v.to_le_bytes()
}

/// a picture as a square texture of `n` texels with its levels, the rest under it dark
fn stufen(sf: &Surface, n: usize, bc7: bool, faeden: bool) -> Vec<Vec<u8>> {
    let mut rgb: Vec<[i32; 3]> = alloc::vec![[(GRUND >> 16 & 255) as i32, (GRUND >> 8 & 255) as i32, (GRUND & 255) as i32]; n * n];
    for y in 0..(sf.h as usize).min(n) {
        let r = y * sf.stride as usize;
        for (x, p) in sf.px[r..r + 4 * sf.w as usize].chunks_exact(4).take(n).enumerate() {
            rgb[y * n + x] = [i32::from(p[2]), i32::from(p[1]), i32::from(p[0])];
        }
    }
    let mut out = Vec::new();
    let mut k = n;
    loop {
        out.push(if bc7 {
            let b = k.div_ceil(4);
            let fertig = rt::sync::SpinLock::new(Vec::new());
            let quelle = &rgb[..];
            let reihe = |j: usize| -> Vec<u8> {
                let mut v = Vec::with_capacity(b * 16);
                for i in 0..b {
                    let mut px = [[0i32; 3]; 16];
                    for (q, p) in px.iter_mut().enumerate() {
                        *p = quelle[(4 * j + q / 4).min(k - 1) * k + (4 * i + q % 4).min(k - 1)];
                    }
                    v.extend(block(&px));
                }
                v
            };
            if b >= 64 && faeden {
                let teile = 8usize;
                let _ = plat::parallel_for(teile, &|t, _| {
                    let v: Vec<u8> = (t * b / teile..(t + 1) * b / teile).flat_map(reihe).collect();
                    fertig.lock().push((t, v));
                });
                let mut s = core::mem::take(&mut *fertig.lock());
                s.sort_unstable_by_key(|x| x.0);
                s.into_iter().flat_map(|x| x.1).collect()
            } else {
                (0..b).flat_map(reihe).collect()
            }
        } else {
            rgb.iter().flat_map(|p| [p[0] as u8, p[1] as u8, p[2] as u8, 255]).collect()
        });
        if k == 1 {
            return out;
        }
        let h = k / 2;
        rgb = (0..h * h)
            .map(|i| {
                let (x, y) = (2 * (i % h), 2 * (i / h));
                let q = [rgb[y * k + x], rgb[y * k + x + 1], rgb[(y + 1) * k + x], rgb[(y + 1) * k + x + 1]];
                core::array::from_fn(|c| (q[0][c] + q[1][c] + q[2][c] + q[3][c] + 2) / 4)
            })
            .collect();
        k = h;
    }
}

/// a screen in the cabin: its quad, where it is in the aircraft
struct Tafelstueck {
    inst: InstanceId,
    ort: Iso,
    gross: [f64; 2],
}

/// the picture a thread works at: the painter goes in and comes back, the picture's levels once they are done
#[derive(Default)]
struct Fach {
    maler: Option<Maler>,
    fertig: Option<Vec<Vec<u8>>>,
}

/// the pictures' thread: one picture at a time
#[derive(Default)]
pub struct Werk {
    maler: Option<Maler>,
    /// the picture under way: its number, the clock it shows
    laeuft: Option<(usize, u64, Arc<SpinLock<Fach>>)>,
}

impl Werk {
    pub fn frei(&self) -> bool {
        self.laeuft.is_none()
    }

    /// picture number n from now on, beside the main thread
    pub fn beginnen(&mut self, n: usize, lage: &Lage, g: Option<&Arc<Gelaende>>, bc7: bool) {
        let fach = Arc::new(SpinLock::new(Fach { maler: self.maler.take(), fertig: None }));
        self.laeuft = Some((n, lage.uhr, fach.clone()));
        let (lage, g) = (lage.clone(), g.cloned());
        let arbeit = move || {
            let mut m = fach.lock().maler.take().unwrap_or_else(Maler::neu);
            let sf = m.malen(n, &lage, g.as_ref());
            let v = stufen(&sf, sf.w as usize, bc7, false);
            *fach.lock() = Fach { maler: Some(m), fertig: Some(v) };
        };
        if plat::thread_spawn(2 << 20, Box::new(arbeit.clone())).is_none() {
            arbeit();
        }
    }

    /// the picture that is done: its number, the clock it shows, its levels
    pub fn holen(&mut self) -> Option<(usize, u64, Vec<Vec<u8>>)> {
        let (n, uhr, fach) = self.laeuft.take()?;
        let mut f = fach.lock();
        let Some(v) = f.fertig.take() else {
            drop(f);
            self.laeuft = Some((n, uhr, fach));
            return None;
        };
        self.maler = f.maler.take();
        Some((n, uhr, v))
    }

    /// picture number n at once, on all cores
    pub fn sofort(&mut self, n: usize, lage: &Lage, g: Option<&Arc<Gelaende>>, bc7: bool) -> Vec<Vec<u8>> {
        let sf = self.maler.get_or_insert_with(Maler::neu).malen(n, lage, g);
        stufen(&sf, sf.w as usize, bc7, true)
    }
}

/// the screens in the scene
pub struct Teile {
    werk: Werk,
    texturen: Vec<TextureId>,
    stuecke: Vec<Tafelstueck>,
    /// which picture comes next, the frame of the last one; the clock and the state they show
    naechstes: usize,
    bilder: u64,
    gezeigt: [Option<u64>; 5],
    da: bool,
}

/// which picture a desk's screens show, in the order of SCHIRME_PULT; the leader's
const AM_PULT: [usize; 5] = [0, 1, 2, 3, 4];
const AN_DER_LEITUNG: [usize; 3] = [0, 1, 3];
/// a new picture every so many frames
const JE_BILDER: u64 = 7;

impl Teile {
    fn neu(r: &mut Renderer, s: &mut Scene, z: &Zentrale) -> gpu::Result<Teile> {
        let bc7 = r.compressed_textures();
        let mut texturen = Vec::new();
        let mut stoffe = Vec::new();
        let mut netze: Vec<MeshId> = Vec::new();
        for gross in &GROSS {
            let id = hinauf(r, None, gross[0] as usize, bc7, &leer(gross[0] as usize, bc7))?;
            texturen.push(id);
            // (it shines by itself: a calm light, the picture's own colours; rough, so that no lamp is mirrored in it)
            let mut m = Material::color(0.02, 0.02, 0.02);
            (m.roughness, m.metallic, m.emissive) = (1.0, 0.0, [0.95; 3]);
            m.emissive_texture = Some(TextureRef { texture: id, sampling: Sampling { wrap_u: Wrap::Clamp, wrap_v: Wrap::Clamp, ..Sampling::LINEAR } });
            stoffe.push(r.add_material_desc(&MaterialDesc::new(m))?);
            // (a metre high and wide about its middle, seen from -z, +x at the viewer's left)
            let v = gross[1] as f32 / gross[0] as f32;
            netze.push(r.add_mesh(&MeshData { positions: &[[0.5, 0.5, 0.0], [-0.5, 0.5, 0.0], [-0.5, -0.5, 0.0], [0.5, -0.5, 0.0]], normals: &[[0.0, 0.0, -1.0]; 4], uvs: &[[0.0, 0.0], [1.0, 0.0], [1.0, v], [0.0, v]], indices: &[0, 2, 1, 0, 3, 2] })?);
        }
        let mut stuecke = Vec::new();
        for p in &z.pulte {
            let (schirme, was): (&[Schirm], &[usize]) = if p.leitung { (&z.schirme[1], &AN_DER_LEITUNG) } else { (&z.schirme[0], &AM_PULT) };
            for (c, &n) in schirme.iter().zip(was) {
                let inst = s.add(Instance { mesh: netze[n], material: stoffe[n], transform: UNTEN })?;
                // (as large as fits without stretching it)
                let form = f64::from(GROSS[n][1]) / f64::from(GROSS[n][0]);
                let b = c.breite.min(c.hoehe / form) * 0.985;
                stuecke.push(Tafelstueck { inst, ort: p.iso().mul(&c.iso()).mul(&Iso::at(Vec3::new(0.0, 0.0, -0.0025))), gross: [b, b * form] });
            }
        }
        Ok(Teile { werk: Werk::default(), texturen, stuecke, naechstes: 0, bilder: 0, gezeigt: [None; 5], da: false })
    }

    /// once a frame: the quads where the aircraft is, one picture anew (`alle`: every one at once, for a single still picture)
    pub fn setzen(teile: &mut Option<Teile>, r: &mut Renderer, s: &mut Scene, stand: Option<(&Iso, &Zentrale, &Lage)>, g: Option<&Arc<Gelaende>>, auge: Vec3, alle: bool) -> gpu::Result<()> {
        let nah = stand.filter(|(l, ..)| {
            let a = l.inverse_transform_point(auge);
            a.x.abs() < 9.0 && a.y > -1.0 && a.y < 7.0 && a.z > -9.0 && a.z < 19.0
        });
        let Some((l, z, lage)) = nah else {
            if let Some(t) = teile.as_mut().filter(|t| t.da) {
                t.da = false;
                for x in &t.stuecke {
                    s.set_transform(x.inst, &UNTEN)?;
                }
            }
            return Ok(());
        };
        if teile.is_none() {
            *teile = Some(Teile::neu(r, s, z)?);
        }
        let Some(t) = teile else { return Ok(()) };
        t.da = true;
        for x in &t.stuecke {
            s.set_transform(x.inst, &transform(&l.mul(&x.ort), [x.gross[0] as f32, x.gross[1] as f32, 1.0]))?;
        }
        let bc7 = r.compressed_textures();
        if alle {
            for n in 0..GROSS.len() {
                if t.gezeigt[n] != Some(lage.uhr) {
                    hinauf(r, Some(t.texturen[n]), GROSS[n][0] as usize, bc7, &t.werk.sofort(n, lage, g, bc7))?;
                    t.gezeigt[n] = Some(lage.uhr);
                }
            }
            return Ok(());
        }
        // ---- the picture that is done goes up
        if let Some((n, uhr, v)) = t.werk.holen() {
            hinauf(r, Some(t.texturen[n]), GROSS[n][0] as usize, bc7, &v)?;
            t.gezeigt[n] = Some(uhr);
        }
        // ---- the next one
        t.bilder += 1;
        if !t.werk.frei() || !t.bilder.is_multiple_of(JE_BILDER) {
            return Ok(());
        }
        let n = t.naechstes;
        t.naechstes = (n + 1) % GROSS.len();
        if t.gezeigt[n] != Some(lage.uhr) {
            t.werk.beginnen(n, lage, g, bc7);
        }
        Ok(())
    }
}

/// how strong one of the cabin's lamps is
const LAMPE: f64 = 1.2;

/// the lamps of the cabin: a calm light, bluish, along the aisle; only for an eye in it or on its way in (render3d's lights know no walls)
pub fn licht(l: &Iso, auge: Vec3) -> impl Iterator<Item = Light> {
    let a = l.inverse_transform_point(auge);
    let innen = a.y > 1.6 && a.y < 3.95 && a.z > -4.6 && a.z < 11.4;
    let k = if innen { (2.8 - a.x.abs()).clamp(0.0, 1.0) } else { 0.0 };
    let l = *l;
    [9.6, 6.6, 3.5, 0.3, -2.4].into_iter().filter(move |_| k > 0.0).map(move |z| Light::point(l.transform_point(Vec3::new(0.0, 3.22, z)).to_array(), [0.74, 0.87, 1.0], (LAMPE * k) as f32, Some(4.2)))
}

/// a screen that shows nothing yet: the levels of a dark texture
fn leer(n: usize, bc7: bool) -> Vec<Vec<u8>> {
    let c = [(GRUND >> 16 & 255) as i32, (GRUND >> 8 & 255) as i32, (GRUND & 255) as i32];
    let (b, h) = (block(&[c; 16]), [c[0] as u8, c[1] as u8, c[2] as u8, 255]);
    let mut v = Vec::new();
    let mut k = n;
    loop {
        v.push(if bc7 { b.repeat(k.div_ceil(4) * k.div_ceil(4)) } else { h.repeat(k * k) });
        if k == 1 {
            return v;
        }
        k /= 2;
    }
}

/// a picture's levels into a new texture or in the place of an old one
fn hinauf(r: &mut Renderer, alt: Option<TextureId>, n: usize, bc7: bool, v: &[Vec<u8>]) -> gpu::Result<TextureId> {
    let levels: Vec<&[u8]> = v.iter().map(|l| &l[..]).collect();
    let d = TextureLevels { size: n as u32, format: if bc7 { TexelFormat::Bc7 } else { TexelFormat::Rgba8 }, srgb: true, levels: &levels };
    match alt {
        Some(id) => r.replace_texture_levels(id, &d).map(|()| id),
        None => r.add_texture_levels(&d),
    }
}

/// (tests) what a picture takes the thread (ms): painted, packed
pub fn dauer(m: &mut Maler, n: usize, l: &Lage, g: Option<&Arc<Gelaende>>) -> [f64; 2] {
    let a = plat::time_us();
    let sf = m.malen(n, l, g);
    let b = plat::time_us();
    let v = stufen(&sf, sf.w as usize, true, false);
    let c = plat::time_us();
    assert!(!v.is_empty());
    [(b - a) as f64 / 1000.0, (c - b) as f64 / 1000.0]
}

/// (tests) the quick blocks read back: the largest error of a picture's colours, the error on average
pub fn probe(sf: &Surface) -> (i32, f64) {
    let n = sf.w as usize;
    let v = stufen(sf, n, true, true);
    let roh = stufen(sf, n, false, true);
    const GEWICHT: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    let (mut schlimm, mut alle) = (0, 0i64);
    for (k, q) in v[0].chunks_exact(16).enumerate() {
        let b = q.iter().rev().fold(0u128, |a, x| a << 8 | u128::from(*x));
        if b & 127 != 64 {
            return (255, 255.0);
        }
        let feld = |von: u32, n: u32| (b >> von) as i32 & ((1 << n) - 1);
        let ende = |c: u32, e: u32| feld(7 + 14 * c + 7 * e, 7) << 1 | feld(63 + e, 1);
        for i in 0..16u32 {
            let ix = if i == 0 { feld(65, 3) } else { feld(64 + 4 * i, 4) };
            let (x, y) = (4 * (k % (n / 4)) + i as usize % 4, 4 * (k / (n / 4)) + i as usize / 4);
            for c in 0..3 {
                let ist = ((64 - GEWICHT[ix as usize]) * ende(c, 0) + GEWICHT[ix as usize] * ende(c, 1) + 32) >> 6;
                let um = (ist - i32::from(roh[0][4 * (y * n + x) + c as usize])).abs();
                (schlimm, alle) = (schlimm.max(um), alle + i64::from(um));
            }
        }
    }
    (schlimm, alle as f64 / (3 * n * n) as f64)
}

// bild_land/autos/fahren -- a car somebody drives or drove (game2_core gefahren.rs), part by part: its wheels turn, steer and spring, its doors swing, its
// steering wheel, its gauges' hands, its lamps, an excavator's boom, a semi-trailer behind it
//
//   Glied       what moves as one: a wheel, a joint, a lamp; which of them a triangle of the model belongs to (`zuteilen`)
//   Fahrende    the cars that are drawn this way: near ones, each its own meshes; farther off they are instances of their kind again (mod.rs)
//   lichter     what its headlamps throw on the road, a little light in the cabin one sits in

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::autos::{Nr, Wagenart};
use game2_core::bauart::{Art, Bauart};
use game2_core::gefahren::{lampe, Haltung, Zivilbau, EINGESCHLAGEN, STAENDER};
use game2_core::panzer::gelenk_iso;
use physics::math::clamp;
use physics::{Iso, Quat, Vec3};
use render3d::{Instance, InstanceId, Light, LightKind, Lod, MaterialId, MeshId, Renderer, Scene};

use super::knautsch::{self, Formbar};
use super::laden::{Autonetz, Gruppe, Licht, Teil, GELENKE};
use super::stoffe::{self, Teilstoff};
use super::{nlerp, wuerfel, Lage, Netze};
use crate::bild_land::netz_hin;
use crate::bild_weite::Netz;
use crate::fuhrpark::transform;

/// on what something sits
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Auf {
    Wagen,
    Gelenk(u8),
    Auflieger,
    /// a motorcycle's fork with its wheel, its bars, its lamp
    Gabel,
}

/// what moves as one
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glied {
    Fest(Auf),
    /// the model's wheel of this number
    Rad(u8),
    Lenkrad(Auf),
    Zeiger(u8, Auf),
    Lampe(Licht, Auf),
    /// a pane one looks out through
    Glas(Auf),
}

/// a wheel of the model: its hub, its radius, on which side, which of the vehicle's axles, what carries it
#[derive(Clone, Copy, Debug)]
struct Rad {
    nabe: Vec3,
    r: f64,
    seite: usize,
    achse: Option<usize>,
    auf: Auf,
    /// about what it turns
    um: Vec3,
}

/// how a kind's model comes apart
pub struct Zerlegt {
    pub bau: Arc<Bauart>,
    raeder: [Option<Rad>; 10],
    /// of a car with a hatch: the pane that goes with it
    klappe: Option<u8>,
    /// where the needles of the model point (rad, from up, the way they turn): a lorry's was made to point anywhere
    nadeln: [Option<f64>; 2],
}

/// what the painted gauges go to (tafel.rs, tacho): km/h, turns a minute.  All cars have the same picture
const BEMALT: [f64; 2] = [240.0, 8000.0];

/// where a needle points that goes along `d`, in the plane that leans back by `neigung`
fn nadel(d: Vec3, neigung: f64) -> Option<f64> {
    let (s, c) = physics::math::sincos(neigung);
    let auf = d.y * c + d.z * s;
    (d.x * d.x + auf * auf > 0.004 * 0.004).then(|| physics::math::atan2(-d.x, auf))
}

/// a needle's end at its axis, its tip
fn nadelenden(teile: &[Teil], n: u8, achse: Vec3) -> Option<[Vec3; 2]> {
    let ecken = || teile.iter().filter(|t| t.gruppe == Gruppe::Zeiger(n)).flat_map(|t| &t.netz.0).map(|p| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64));
    let lang = ecken().fold(0.0f64, |a, p| a.max((p - achse).length()));
    let mitte = |von: f64, bis: f64| {
        let (summe, zahl) = ecken().filter(|p| (von * lang..=bis * lang).contains(&(*p - achse).length())).fold((Vec3::ZERO, 0usize), |(s, k), p| (s + p, k + 1));
        (zahl > 0).then(|| summe * (1.0 / zahl as f64))
    };
    Some([mitte(0.0, 0.5)?, mitte(0.75, 1.0)?])
}

impl Zerlegt {
    pub fn neu(a: Wagenart, teile: &[Teil]) -> Option<Zerlegt> {
        let bau = Arc::new(Bauart::lesen(Art::Zivil(a)).ok()?);
        let z = bau.zivil.as_ref()?;
        let mut raeder = [None; 10];
        for (n, rad) in raeder.iter_mut().enumerate() {
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for q in teile.iter().filter(|t| t.gruppe == Gruppe::Rad(n as u8)).flat_map(|t| &t.netz.0) {
                for k in 0..3 {
                    (lo[k], hi[k]) = (lo[k].min(q[k]), hi[k].max(q[k]));
                }
            }
            if lo[0] > hi[0] {
                continue;
            }
            let m = |k: usize| 0.5 * (lo[k] + hi[k]) as f64;
            let nabe = Vec3::new(m(0), m(1), m(2));
            let achse = (0..bau.n()).min_by(|a, b| (bau.achsen[*a] - nabe.z).abs().total_cmp(&(bau.achsen[*b] - nabe.z).abs())).filter(|&i| (bau.achsen[i] - nabe.z).abs() < 0.35);
            let auf = match (z.sattel, z.knick) {
                (Some(s), _) if nabe.z < s.z - 2.0 => Auf::Auflieger,
                (_, Some(k)) if nabe.z > bau.gelenke[k].ort.z => Auf::Gelenk(k as u8),
                _ if a == Wagenart::Motorrad && nabe.z > 0.0 => Auf::Gabel,
                _ => Auf::Wagen,
            };
            let um = if a == Wagenart::Motorrad { gebaut(auf == Auf::Gabel).rot.rotate(Vec3::X) } else { Vec3::X };
            *rad = Some(Rad { nabe, r: 0.5 * (hi[1] - lo[1]) as f64, seite: usize::from(nabe.x < 0.0), achse, auf, um });
        }
        let klappe = bau.gelenke.iter().position(|g| g.name == "klappe").map(|k| k as u8);
        let nadeln = [(0, z.zeiger.tacho), (1, z.zeiger.dreh)].map(|(n, o)| nadelenden(teile, n, o).and_then(|[a, b]| nadel(b - a, z.zeiger.neigung)).filter(|_| a != Wagenart::Motorrad));
        Some(Zerlegt { raeder, klappe, nadeln, bau })
    }

    /// (checks) what the needles show: km/h, turns a minute
    pub fn zeigt(&self, teile: &[Teil], h: &Haltung) -> [Option<f64>; 2] {
        [0, 1].map(|n| {
            let u = &self.zivil()?.zeiger;
            self.nadeln[n]?;
            let [a, b] = nadelenden(teile, n as u8, if n == 0 { u.tacho } else { u.dreh })?;
            let w = nadel(self.ort(&Iso::IDENTITY, h, Glied::Zeiger(n as u8, Auf::Wagen), false).rot.rotate(b - a), u.neigung)?;
            Some((w - u.von) / (u.bis - u.von) * BEMALT[n])
        })
    }

    /// how far the worst of the model's wheels is from where the vehicle has one (its axle, its radius: m)
    pub fn raeder_daneben(&self) -> f64 {
        self.raeder.iter().flatten().filter_map(|r| r.achse.filter(|_| r.auf != Auf::Auflieger).map(|i| (r.nabe.z - self.bau.achsen[i]).abs().max((r.nabe.y - r.r).abs()))).fold(0.0, f64::max)
    }

    fn zivil(&self) -> Option<&Zivilbau> {
        self.bau.zivil.as_ref()
    }

    fn gelenk(&self, name: &str) -> Option<Auf> {
        self.bau.gelenke.iter().position(|g| g.name == name).map(|k| Auf::Gelenk(k as u8))
    }

    /// what a triangle of this part with its middle there goes with
    fn zuteilen(&self, g: Gruppe, stoff: Teilstoff, m: [f32; 3]) -> Glied {
        let Some(z) = self.zivil() else { return Glied::Fest(Auf::Wagen) };
        let q = Vec3::new(m[0] as f64, m[1] as f64, m[2] as f64);
        // ---- what is not said to sit on a joint: behind the kingpin on the trailer, above the slewing ring on the upper carriage (a crane's lorry has a cab of
        // its own in front)
        let zweirad = z.art == Wagenart::Motorrad;
        let sonst = || {
            if zweirad {
                return if an_der_gabel(q) { Auf::Gabel } else { Auf::Wagen };
            }
            if z.sattel.is_some_and(|s| q.z < s.z - 1.5) {
                return Auf::Auflieger;
            }
            match self.bau.gelenke.iter().position(|g| g.name == "oberwagen") {
                Some(k) if q.y > self.bau.gelenke[k].ort.y - 0.08 && (z.oberwagen.is_some() || q.z < z.haus[0].z - z.haus[1].z - 0.25) => Auf::Gelenk(k as u8),
                _ => Auf::Wagen,
            }
        };
        let tuer = |n: u8| self.gelenk(["tuer vl", "tuer vr", "tuer hl", "tuer hr"][n as usize & 3]);
        match g {
            Gruppe::Rad(n) => Glied::Rad(n.min(9)),
            Gruppe::Lenkrad => Glied::Lenkrad(sonst()),
            Gruppe::Zeiger(n) => Glied::Zeiger(n, sonst()),
            Gruppe::Licht(l) if stoff == Teilstoff::Klar => { let _ = l; Glied::Fest(sonst()) }
            // (the brake lamp over a hatch's pane goes with it)
            Gruppe::Licht(l) => Glied::Lampe(l, match self.klappe { Some(k) if l == Licht::Brems && q.x.abs() < 0.35 && self.bau.gelenke[k as usize].ort.y > q.y => Auf::Gelenk(k), _ => sonst() }),
            Gruppe::Tuer(n) => Glied::Fest(tuer(n).unwrap_or_else(sonst)),
            Gruppe::Schiebetuer(n) => Glied::Fest(self.gelenk(if n == 0 { "schiebetuer l" } else { "schiebetuer r" }).unwrap_or_else(sonst)),
            Gruppe::Haube => Glied::Fest(self.gelenk("haube").unwrap_or_else(sonst)),
            Gruppe::Klappe => Glied::Fest(self.gelenk("klappe").unwrap_or_else(sonst)),
            Gruppe::Gelenk(n) => Glied::Fest(match GELENKE[n as usize] {
                "auflieger" | "stuetzen" if z.sattel.is_some() => Auf::Auflieger,
                name => self.gelenk(name).unwrap_or_else(sonst),
            }),
            Gruppe::Scheibe(n) => {
                let auf = if n > 3 { tuer(n - 4) } else if n == 1 { self.klappe.filter(|k| self.bau.gelenke[*k as usize].ort.y > q.y).map(Auf::Gelenk) } else { None };
                let auf = auf.unwrap_or_else(sonst);
                if stoff == Teilstoff::Glas { Glied::Glas(auf) } else { Glied::Fest(auf) }
            }
            Gruppe::Karosse | Gruppe::Innen | Gruppe::Motor => Glied::Fest(if g == Gruppe::Karosse && !zweirad { Auf::Wagen } else { sonst() }),
        }
    }

    /// the frame of what something sits on
    fn auf(&self, l: &Iso, h: &Haltung, auf: Auf) -> Iso {
        match auf {
            Auf::Wagen => *l,
            Auf::Gelenk(k) => {
                let null = [0.0; 24];
                let k = k as usize;
                let ruhe = gelenk_iso(&self.bau, &Iso::IDENTITY, 0.0, 0.0, &null[..self.bau.gelenke.len().min(24)], k);
                gelenk_iso(&self.bau, l, 0.0, 0.0, &h.gelenke, k).mul(&Iso::new(ruhe.inverse_transform_point(Vec3::ZERO), ruhe.rot.conjugate()))
            }
            Auf::Auflieger => h.auflieger.unwrap_or(*l),
            Auf::Gabel => {
                let g = gebaut(true);
                // (the same turned by what is missing from how it is built)
                let o = Vec3::new(0.0, 0.0, LENKKOPF);
                let q = Quat::from_axis_angle(Vec3::Y, self.bau.rad_lenkt(0, h.lenk, 0.0));
                let l0 = Quat::from_axis_angle(Vec3::Z, -STAENDER);
                let jetzt = Iso::new(l0.rotate(o - q.rotate(o)), l0.mul(q));
                l.mul(&jetzt.mul(&Iso::new(g.inverse_transform_point(Vec3::ZERO), g.rot.conjugate())))
            }
        }
    }

    /// where a part of the model goes
    fn ort(&self, l: &Iso, h: &Haltung, g: Glied, liegt: bool) -> Iso {
        let um = |f: Iso, o: Vec3, q: Quat| f.mul(&Iso::new(o - q.rotate(o), q));
        match (g, self.zivil()) {
            (Glied::Fest(a) | Glied::Lampe(_, a) | Glied::Glas(a), _) => self.auf(l, h, a),
            (Glied::Lenkrad(a), Some(z)) => {
                let (s, c) = physics::math::sincos(z.lenkrad.neigung);
                um(self.auf(l, h, a), z.lenkrad.ort, Quat::from_axis_angle(Vec3::new(0.0, s, -c), h.lenk * z.lenkrad.uebersetzung))
            }
            (Glied::Zeiger(n, a), Some(z)) => {
                let u = &z.zeiger;
                let (s, c) = physics::math::sincos(u.neigung);
                // (a motorcycle's are on its fork as that is built)
                let bau = if a == Auf::Gabel { gebaut(true) } else { Iso::IDENTITY };
                let (o, ruht) = (if n == 0 { u.tacho } else { u.dreh }, self.nadeln[n as usize & 1]);
                // (a motorcycle's have no figures)
                let ganz = if ruht.is_some() { BEMALT } else { [u.kmh, u.umdrehungen] };
                let wert = if n == 0 { h.tempo * 3.6 / ganz[0] } else { h.drehzahl / ganz[1] };
                um(self.auf(l, h, a), bau.transform_point(o), Quat::from_axis_angle(bau.rot.rotate(Vec3::new(0.0, -s, c)), u.von - ruht.unwrap_or(u.von) + (u.bis - u.von) * clamp(wert, 0.0, 1.0)))
            }
            (Glied::Rad(n), _) => {
                let Some(r) = self.raeder[n as usize] else { return *l };
                let f = self.auf(l, h, r.auf);
                if liegt {
                    return f;
                }
                let (hub, lenkt) = match r.achse {
                    Some(i) if r.auf != Auf::Auflieger => (h.hub[r.seite][i], if matches!(r.auf, Auf::Gelenk(_) | Auf::Gabel) { 0.0 } else { self.bau.rad_lenkt(i, h.lenk, 0.0) }),
                    _ => (0.0, 0.0),
                };
                let q = Quat::from_axis_angle(Vec3::Y, lenkt).mul(Quat::from_axis_angle(r.um, game::camera::wrap_angle(h.weg[r.seite] / r.r)));
                f.mul(&Iso::new(r.nabe + Vec3::new(0.0, hub, 0.0) - q.rotate(r.nabe), q))
            }
            _ => *l,
        }
    }
}

/// between two ticks
pub fn zwischen(a: &Arc<Haltung>, b: &Arc<Haltung>, k: f64) -> Arc<Haltung> {
    if Arc::ptr_eq(a, b) || a == b {
        return b.clone();
    }
    let m = |x: f64, y: f64| x + (y - x) * k;
    let mut h = (**b).clone();
    h.lenk = m(a.lenk, b.lenk);
    h.weg = [0, 1].map(|s| m(a.weg[s], b.weg[s]));
    for s in 0..2 {
        for (x, y) in h.hub[s].iter_mut().zip(&a.hub[s]) {
            *x = m(*y, *x);
        }
    }
    if a.gelenke.len() == h.gelenke.len() {
        for (x, y) in h.gelenke.iter_mut().zip(&a.gelenke) {
            // (one that turns round and round)
            *x = y + if (*x - y).abs() > 3.2 { *x - y } else { (*x - y) * k };
        }
    }
    (h.tempo, h.drehzahl, h.neigt) = (m(a.tempo, b.tempo), m(a.drehzahl, b.drehzahl), m(a.neigt, b.neigt));
    h.auflieger = match (a.auflieger, b.auflieger) {
        (Some(x), Some(y)) => Some(Iso::new(x.pos.lerp(y.pos, k), nlerp(x.rot, y.rot, k))),
        (_, y) => y,
    };
    Arc::new(h)
}

/// a part of one: its instance, its mesh, what it moves with, what it is made of
struct Stueck {
    id: InstanceId,
    netz: MeshId,
    glied: Glied,
    stoff: Teilstoff,
}

struct Eines {
    stuecke: Vec<Stueck>,
    art: Wagenart,
    farbe: u8,
    /// what it was made of: its dents' state, the stage, burnt
    nr: u32,
    stufe: usize,
    brand: bool,
    /// how it stood in the last picture
    lage: Iso,
    haltung: Arc<Haltung>,
    lampen: u16,
    innen: bool,
    dunkel: bool,
    form: Option<Formbar>,
}

#[derive(Default)]
pub struct Fahrende {
    da: BTreeMap<Nr, Eines>,
    arten: BTreeMap<u8, Option<Arc<Zerlegt>>>,
    /// it is night: the gauges are dimmed, no light comes into a cabin
    pub dunkel: bool,
    /// (measurements) µs the last one took to make, how many triangles it has, how many pieces
    pub gemacht: (u64, usize, usize),
}

/// nearer than this a car that was driven is drawn part by part; one that is, a little farther (m)
pub const NAH: [f64; 2] = [230.0, 260.0];

/// the frame it is drawn in: a motorcycle leans
fn lehnt(l: &Iso, a: Wagenart, h: &Haltung) -> Iso {
    // (its model leans on its stand already)
    if a == Wagenart::Motorrad { l.mul(&Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::Z, STAENDER - h.neigt))) } else { *l }
}

/// a motorcycle's steering head (m ahead), its front hub
const LENKKOPF: f64 = 0.52;
const VORDERRAD: [f64; 2] = [0.315, 0.74];

/// how a motorcycle's model stands that is built as it is parked: leaning on its stand; `gabel`: its fork, turned to the left
fn gebaut(gabel: bool) -> Iso {
    let q = Quat::from_axis_angle(Vec3::Y, if gabel { EINGESCHLAGEN } else { 0.0 });
    let o = Vec3::new(0.0, 0.0, LENKKOPF);
    let l = Quat::from_axis_angle(Vec3::Z, -STAENDER);
    Iso::new(l.rotate(o - q.rotate(o)), l.mul(q))
}

/// ... does a place of the model belong to its fork: the front wheel under its mudguard, the bars, what is before the steering head
fn an_der_gabel(q: Vec3) -> bool {
    let p = gebaut(false).inverse_transform_point(q);
    let (y, z) = (p.y - VORDERRAD[0], p.z - VORDERRAD[1]);
    p.y > 0.985 || y * y + z * z < 0.385 * 0.385 || p.z > 0.567 - 0.48 * (p.y - 0.58)
}

fn leuchtet(l: Licht, lampen: u16) -> bool {
    lampen & match l {
        Licht::Abblend | Licht::Tag => lampe::ABBLEND,
        Licht::Schluss => lampe::SCHLUSS | lampe::BREMS,
        Licht::Brems => lampe::BREMS,
        Licht::Rueckfahr => lampe::RUECKFAHR,
        Licht::BlinkLinks => lampe::LINKS,
        Licht::BlinkRechts => lampe::RECHTS,
        Licht::Tacho => lampe::TACHO,
        Licht::Dach => lampe::DACH,
    } != 0
}

/// `innen`: the player sits in it; `lackiert`: its cabin is bare painted metal inside (lackiert())
fn material(q: &Stueck, farbe: u8, kaputt: bool, brand: bool, lampen: u16, innen: bool, lackiert: bool, dunkel: bool) -> usize {
    let s = match q.glied {
        Glied::Lampe(Licht::Tacho, _) if leuchtet(Licht::Tacho, lampen) && dunkel && q.stoff == Teilstoff::Teile => stoffe::TACHO_NACHT,
        Glied::Lampe(l, _) if leuchtet(l, lampen) && q.stoff == Teilstoff::Teile => stoffe::LEUCHTET,
        Glied::Glas(_) if innen && q.stoff == Teilstoff::Glas => stoffe::GLAS_INNEN,
        _ => stoffe::stoff(q.stoff, farbe, kaputt, brand && !matches!(q.stoff, Teilstoff::Glas | Teilstoff::Klar)),
    };
    // (a car's cabin is lined: what one sees of its paint from inside, a door's frame, the bonnet, is outside in the daylight)
    let hell = innen && !dunkel && !brand && (lackiert || q.stoff != Teilstoff::Lack && !matches!(q.stoff, Teilstoff::Fest(_)));
    (if hell { stoffe::hell(s) } else { s }).1 as usize
}

/// lorries, buses, machines: no lining over the paint of their cabins
fn lackiert(a: Wagenart) -> bool {
    use Wagenart::*;
    a.mass().masse > 4_500.0 || matches!(a, Gabelstapler | Traktor)
}

impl Fahrende {
    pub fn weg(&mut self, r: &mut Renderer, s: &mut Scene, nr: &Nr) -> gpu::Result<()> {
        if let Some(e) = self.da.remove(nr) {
            fort(r, s, e)?;
        }
        Ok(())
    }

    /// those that are not among `st` any more go
    pub fn raeumen(&mut self, r: &mut Renderer, s: &mut Scene, st: &[Lage]) -> gpu::Result<()> {
        let v: Vec<Nr> = self.da.keys().copied().filter(|n| st.binary_search_by(|l| l.nr.cmp(n)).is_err()).collect();
        for n in v {
            self.weg(r, s, &n)?;
        }
        Ok(())
    }

    /// one that is or was driven, where it is now -> it is drawn (else as the others are)
    #[allow(clippy::too_many_arguments)]
    pub fn setzen(&mut self, r: &mut Renderer, s: &mut Scene, netze: &Netze, stoff: &[MaterialId], l: &Lage, h: &Arc<Haltung>, weit: f64, stufe: usize) -> gpu::Result<bool> {
        let Some(a) = netze.arten[l.art as usize].as_ref() else { return Ok(false) };
        if weit > NAH[usize::from(self.da.contains_key(&l.nr))] {
            self.weg(r, s, &l.nr)?;
            return Ok(false);
        }
        let brand = l.delle.brand > 0.55;
        // (the one he sits in as it is close by)
        let stufe = if h.besetzt { 0 } else { stufe };
        let dunkel = self.dunkel;
        let neu = self.da.get(&l.nr).is_none_or(|e| e.stufe != stufe || e.brand != brand || e.nr != l.delle.nr || e.farbe != l.farbe);
        if neu {
            let t0 = plat::time_us();
            let (teile, leer) = a.netz.biegen(stufe, brand);
            let z = self.arten.entry(l.art as u8).or_insert_with(|| Zerlegt::neu(l.art, &a.netz.biegen(0, false).0).map(Arc::new));
            let Some(z) = z.clone() else { return Ok(false) };
            let vorher = self.da.remove(&l.nr);
            let (mut form, alt) = match vorher { Some(mut e) => (e.form.take().filter(|f| f.passt(&teile)), Some(e)), None => (None, None) };
            let gebogen = if l.delle.heil() && !brand { None } else {
                let mut f = form.take().unwrap_or_else(|| Formbar::anfangen(teile.clone(), wuerfel(l.nr), stufe == 0));
                f.weiter(usize::MAX);
                let v = knautsch::einzeln(&a.netz, l.art, &f, &l.delle, brand, leer, true).0;
                form = Some(f);
                Some(v)
            };
            let netze = sammeln(&z, &teile, gebogen);
            let mut stuecke = Vec::with_capacity(netze.len());
            let mut n = 0;
            for (glied, was, netz) in &netze {
                n += netz.3.len() / 3;
                let m = netz_hin(r, netz)?;
                r.set_lods(m, &[Lod { mesh: None, below: 0.0016 }])?;
                let q = Stueck { id: s.add(Instance { mesh: m, material: stoff[0], transform: transform(&l.lage, [1.0; 3]) })?, netz: m, glied: *glied, stoff: *was };
                s.set_material(q.id, stoff[material(&q, l.farbe, !l.delle.heil(), brand, h.lampen, h.innen, lackiert(l.art), dunkel)])?;
                stuecke.push(q);
            }
            if let Some(e) = alt {
                fort(r, s, e)?;
            }
            // (anywhere else: it is put in its place below)
            self.gemacht = (plat::time_us() - t0, n, stuecke.len());
            self.da.insert(l.nr, Eines { stuecke, art: l.art, farbe: l.farbe, nr: l.delle.nr, stufe, brand, lage: Iso::at(Vec3::new(0.0, -9e3, 0.0)), haltung: h.clone(), lampen: h.lampen, innen: h.innen, dunkel, form });
        }
        let Some(e) = self.da.get_mut(&l.nr) else { return Ok(false) };
        let Some(z) = self.arten.get(&(e.art as u8)).cloned().flatten() else { return Ok(false) };
        if e.lampen != h.lampen || e.innen != h.innen || e.dunkel != dunkel {
            let alle = e.innen != h.innen || e.dunkel != dunkel;
            for q in e.stuecke.iter().filter(|q| alle || matches!(q.glied, Glied::Lampe(..))) {
                s.set_material(q.id, stoff[material(q, e.farbe, e.nr != 0, e.brand, h.lampen, h.innen, lackiert(e.art), dunkel)])?;
            }
            (e.lampen, e.innen, e.dunkel) = (h.lampen, h.innen, dunkel);
        }
        if e.lage != l.lage || e.haltung != *h {
            (e.lage, e.haltung) = (l.lage, h.clone());
            let im = lehnt(&l.lage, l.art, h);
            let liegt = l.delle.hoechste() < 0.66 * l.art.mass().halb[1];
            // (many pieces of the same: once worked out)
            let mut schon: Vec<(Glied, render3d::Transform)> = Vec::new();
            for q in &e.stuecke {
                let g = match q.glied { Glied::Lampe(_, a) | Glied::Glas(a) => Glied::Fest(a), g => g };
                let t = match schon.iter().find(|x| x.0 == g) {
                    Some(x) => x.1,
                    None => { let t = transform(&z.ort(&im, h, g, liegt), [1.0; 3]); schon.push((g, t)); t }
                };
                s.set_transform(q.id, &t)?;
            }
        }
        Ok(true)
    }

    pub fn stand(&self) -> String {
        alloc::format!("{} gefahrene Autos; das letzte: {} Dreiecke in {} Stücken, {} µs", self.da.len(), self.gemacht.1, self.gemacht.2, self.gemacht.0)
    }
}

fn fort(r: &mut Renderer, s: &mut Scene, e: Eines) -> gpu::Result<()> {
    for q in e.stuecke {
        s.remove(q.id)?;
        r.remove_mesh(q.netz)?;
    }
    Ok(())
}

/// the model's triangles by what they move with and what they are made of, one mesh each
fn sammeln(z: &Zerlegt, teile: &[Teil], gebogen: Option<Vec<Option<(Teilstoff, Netz)>>>) -> Vec<(Glied, Teilstoff, Netz)> {
    let mut out: Vec<(Glied, Teilstoff, Netz)> = Vec::new();
    let mut nr: Vec<u32> = Vec::new();
    for (i, t) in teile.iter().enumerate() {
        let (stoff, n) = match gebogen.as_ref() {
            Some(v) => match &v[i] { Some((s, n)) => (*s, n), None => continue },
            None => (t.stoff, &t.netz),
        };
        // ---- which corner went where, into which mesh
        let mut wohin = usize::MAX;
        nr.clear();
        nr.resize(n.0.len(), u32::MAX);
        for d in n.3.chunks_exact(3) {
            let p = [d[0], d[1], d[2]].map(|i| n.0[i as usize]);
            let g = z.zuteilen(t.gruppe, stoff, [0, 1, 2].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0));
            if out.get(wohin).is_none_or(|o| o.0 != g || o.1 != stoff) {
                wohin = out.iter().position(|o| o.0 == g && o.1 == stoff).unwrap_or_else(|| { out.push((g, stoff, (Vec::new(), Vec::new(), Vec::new(), Vec::new()))); out.len() - 1 });
                nr.fill(u32::MAX);
            }
            let o = &mut out[wohin].2;
            for &i in d {
                let i = i as usize;
                if nr[i] == u32::MAX {
                    nr[i] = o.0.len() as u32;
                    o.0.push(n.0[i]);
                    o.1.push(n.1[i]);
                    o.2.push(n.2[i]);
                }
                o.3.push(nr[i]);
            }
        }
    }
    out
}

/// how far its headlamps are drawn as light (m from the eye); how strong: each one's beam far ahead, the light of both just before it, its brake lamps
/// (candela), the glow of the gauges in the cabin
const LICHT_WEIT: f64 = 160.0;
const FERN: f32 = 12000.0;
const MITTE: f32 = 900.0;
const NAHLICHT: f32 = 160.0;
/// no more of it on what stands before them (lux): the road takes far more than a car's tail, a wall
const HELL: f32 = 12.0;
const BREMSLICHT: f32 = 2.2;
const GLIMMEN: f32 = 0.010;

/// what shines of those that are driven: `dunkel` 0 by day (nothing: the sun is stronger) .. 1 at night
pub fn lichter(st: &[Lage], arten: &Fahrende, auge: Vec3, dunkel: f32) -> Vec<Light> {
    let mut v = Vec::new();
    if dunkel <= 0.0 {
        return v;
    }
    let strahl = |o: Vec3, d: Vec3, farbe: [f32; 3], stark: f32, kegel: [f32; 2], weit: f32| Light { kind: LightKind::Spot { inner: kegel[0], outer: kegel[1] }, direction: d.to_array(), ..Light::point(o.to_array(), farbe, stark, Some(weit)) };
    for l in st {
        let Some(h) = l.haltung.as_ref().filter(|h| h.besetzt) else { continue };
        let Some(z) = arten.arten.get(&(l.art as u8)).and_then(|z| z.as_ref()) else { continue };
        let Some(b) = z.bau.zivil.as_ref() else { continue };
        if (l.lage.pos - auge).length() > LICHT_WEIT {
            continue;
        }
        let im = lehnt(&l.lage, l.art, h);
        if let Some(q) = b.lampen.abblend.first().filter(|_| h.lampen & lampe::ABBLEND != 0) {
            // (dipped: from each lamp a narrow strong beam along the road, below its height, and a wider one; a broad weak one before them: the road is about as bright from 5 m to 25)
            let weiss = [1.0, 0.92, 0.78];
            // (from its foremost point: what it carries before its lamps would be white in them.  What turns on its carriage shines where it looks)
            let von = b.oberwagen.map_or(im, |k| z.auf(&im, h, Auf::Gelenk(k as u8)));
            let vorn = q.z.max(if b.oberwagen.is_some() { 0.0 } else { l.art.mass().halb[2] }) + 0.10;
            // (from a man's height also where the lamp is lower: so flat a beam as a real one's would hardly show on a road)
            let (hoch, ab) = (q.y.min(2.2), 2.2);
            let stark = |i: f32| i.min(HELL * (h.frei.max(0.6) * h.frei.max(0.6)) as f32) * dunkel;
            // (a single lamp straight on; two a little to their own sides)
            for x in if q.x.abs() < 0.05 { &[0.0][..] } else { &[1.0, -1.0][..] } {
                let o = von.transform_point(Vec3::new(x * q.x.abs(), ab, vorn));
                v.push(strahl(o, von.rot.rotate(Vec3::new(0.035 * x, -0.085, 1.0)), weiss, stark(FERN), [0.01, 0.13], 120.0));
                v.push(strahl(o, von.rot.rotate(Vec3::new(0.12 * x, -0.20, 1.0)), weiss, stark(MITTE), [0.02, 0.38], 60.0));
            }
            let o = von.transform_point(Vec3::new(0.0, hoch, vorn));
            v.push(strahl(o, von.rot.rotate(Vec3::new(0.0, -0.11 - 0.05 * hoch, 1.0)), weiss, stark(NAHLICHT), [0.05, 1.2], 38.0));
        }
        if h.lampen & lampe::BREMS != 0 {
            if let Some(q) = b.lampen.brems.first().or(b.lampen.schluss.first()) {
                let o = im.transform_point(Vec3::new(0.0, q.y, q.z.min(-l.art.mass().halb[2] + 0.1) - 0.15));
                v.push(strahl(o, im.rot.rotate(Vec3::new(0.0, -0.35, -1.0)), [1.0, 0.04, 0.015], BREMSLICHT * dunkel, [0.3, 1.2], 9.0));
            }
        }
        if h.innen {
            let u = b.zeiger.tacho.lerp(b.zeiger.dreh, 0.5) + Vec3::new(0.0, 0.05, -0.22);
            let innen = if let Some(k) = b.oberwagen { z.auf(&im, h, Auf::Gelenk(k as u8)) } else { im };
            v.push(Light::point(innen.transform_point(u).to_array(), [0.75, 0.88, 1.0], GLIMMEN * dunkel, Some(1.2)));
        }
    }
    v
}

/// (for the notes) is a kind's model in pieces as it should be: what is missing of what somebody drives with
pub fn zerlegt(netz: &Autonetz, a: Wagenart) -> Option<(Arc<Zerlegt>, Vec<(Glied, Teilstoff, usize)>)> {
    let teile = netz.biegen(0, false).0;
    let z = Arc::new(Zerlegt::neu(a, &teile)?);
    let v = sammeln(&z, &teile, None).into_iter().map(|(g, s, n)| (g, s, n.3.len() / 3)).collect();
    Some((z, v))
}

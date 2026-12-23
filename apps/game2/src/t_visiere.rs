// t_visiere -- (Munster, military round 3) game2 --test visiere: what one sees from every seat of every vehicle, and where every weapon
// hits against what its sight shows; game2 --visiere FILE [--nur NAME,..] writes the same measurements as a table
//
//   Modellnetz   a kind's faces as the picture draws them (the baked world's), read without a GPU
//   sehen        a small picture of a vehicle's own parts from one of its eyes, reckoned on the CPU: which part covers which pixel, how far
//                it is, and where the first face on a ray is one's back (then the eye stands inside something solid)
//   Sicht        a seat's picture in numbers: how much of its window its own parts cover, what stands in the middle
//   schiessen    a weapon at a wall across its line of sight, near and far, the turret to all sides: how far beside the sight's middle it
//                meets it, whether its way leads through the vehicle's own parts
//   schussfeld   where a kind's own hull, crane or bridge stands before its gun (game2 --schussfeld FILE writes schussfeld.txt)
//   leeren       the trigger held: shots, their beat, the loading, how far the view jumps

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use game2_core::bauart::{Antrieb, Art, Bauart};
use game2_core::gefecht::Was;
use game2_core::panzer::{an_iso, bug_iso, fall, gelenk_iso, rohr_iso, turm_iso, Panzer, Platz, Stand};
use game2_core::sicht::{Fahrersicht, Zielart};
use game2_core::spiel::{Eingabe, Spiel, DT};
use game2_core::waffen::Flug;
use game2_core::welt::EBENE_WELT;
use game::View;
use physics::math::{atan2, clamp, sincos, sqrt};
use physics::{BodyId, Iso, Quat, RigidBody, Shape, Vec3};

use crate::t_panzer::{ebene, lauf, p, GRAD, X};
use crate::Ctx;

/// one mil (a 6400th of a turn)
const STRICH: f64 = core::f64::consts::TAU / 6400.0;
/// where a shot is tried: how far the wall is from the eye
const WEITEN: [f64; 5] = [14.0, 45.0, 150.0, 500.0, 1200.0];

/// the same for a kind: its nearest is a little before a long barrel's muzzle, an aircraft's weapons hang wide apart and meet from 30 m on
fn weiten(b: &Bauart) -> [f64; 5] {
    let mut w = WEITEN;
    w[0] = if b.luft.is_some() { 33.0 } else { w[0].max(b.muendung + 9.0) };
    w
}

// ---- the model ------------------------------------------------------------------------------------------------------------------------

struct Flaechen {
    name: String,
    glas: bool,
    doppelt: bool,
    netz: Vec<[Vec3; 3]>,
    /// the box round every JE_KISTE faces of it
    kisten: Vec<[Vec3; 2]>,
}

const JE_KISTE: usize = 24;

pub struct Modellnetz {
    teile: Vec<Flaechen>,
}

impl Modellnetz {
    /// None: no baked world, or the kind is not in it
    pub fn lesen(b: &Bauart) -> Option<Modellnetz> {
        let dir = crate::welt::munster()?;
        let mut l = crate::fuhrpark::Lader::neu(vec![(format!("{dir}/{}", b.art.datei()), Some(crate::bild_panzer::gruppierung(b)))]);
        let f = l.naechstes().ok()??;
        let v = |p: [f32; 3]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
        let teile = f.netze().into_iter().map(|(name, stoff, netz)| {
            let m = &f.doc.materials[stoff];
            let netz: Vec<[Vec3; 3]> = netz.into_iter().map(|t| t.map(v)).collect();
            let kisten = netz.chunks(JE_KISTE).map(|t| t.iter().flatten().fold([Vec3::new(f64::MAX, f64::MAX, f64::MAX), Vec3::new(f64::MIN, f64::MIN, f64::MIN)], |k, p| [k[0].min(*p), k[1].max(*p)])).collect();
            Flaechen { name, glas: m.alpha_mode == gltf::AlphaMode::Blend, doppelt: m.double_sided, netz, kisten }
        }).collect();
        Some(Modellnetz { teile })
    }
}

/// where the picture puts a part (bild_panzer.rs `Eins::setzen`); none: it is not there, or it does not matter to an eye or a gun
fn lagen(b: &Bauart, st: &Stand, name: &str) -> Vec<Iso> {
    let l = st.lage;
    let turm = turm_iso(b, &l, st.turm);
    let rohr = turm.mul(&rohr_iso(b, st.rohr));
    let um_x = |w: f64| Iso::new(Vec3::ZERO, Quat::from_axis_angle(Vec3::X, w));
    if let Some(g) = name.strip_prefix("gelenk ") {
        return b.gelenke.iter().position(|x| x.name == g).map(|k| gelenk_iso(b, &l, st.turm, st.rohr, &st.gelenke, k)).into_iter().collect();
    }
    match name {
        "wanne" | "rumpf" => vec![l],
        "bugmg" => vec![bug_iso(b, &l, st.bug)],
        "turm" => vec![turm],
        "rohr" => vec![rohr],
        "lauf" => vec![rohr.mul(&Iso::at(Vec3::new(0.0, 0.0, -st.zurueck)))],
        "luke" => {
            let (angel, gier, auf) = b.luke;
            let deckel = if b.luke_fest { turm_iso(b, &l, 0.0) } else { turm };
            vec![deckel.mul(&Iso::new(angel, Quat::from_axis_angle(Vec3::Y, gier))).mul(&um_x(-st.luke * auf))]
        }
        "rakete" => {
            let i = an_iso(b, &l, st.turm, st.rohr, &st.gelenke, b.raketen_an);
            let n = b.raketen.len();
            b.raketen.iter().enumerate().filter(|(k, _)| (n - k) as u32 <= st.raketen).map(|(_, q)| i.mul(&Iso::at(*q))).collect()
        }
        "laufrad a" | "laufrad b" if b.antrieb == Antrieb::Rad => {
            let art = u8::from(name.ends_with('b'));
            let mut v = Vec::new();
            for k in 0..2 {
                let seite = if k == 0 { 1.0 } else { -1.0 };
                for i in (0..b.raeder).filter(|&i| b.rad[i] == art) {
                    v.push(l.mul(&Iso::new(Vec3::new(seite * b.spur_je[i], b.rolle_y + st.hub[k][i], b.achsen[i]), Quat::from_axis_angle(Vec3::Y, b.rad_lenkt(i, st.lenk, st.lenk_gegen) + if k == 0 { 0.0 } else { core::f64::consts::PI }))));
                }
            }
            v
        }
        _ => Vec::new(),
    }
}

/// a ray meets a box within `weit`
fn trifft(k: &[Vec3; 2], o: Vec3, d: Vec3, weit: f64) -> bool {
    let (mut von, mut bis) = (0.0f64, weit);
    for (lo, hi, o, d) in [(k[0].x, k[1].x, o.x, d.x), (k[0].y, k[1].y, o.y, d.y), (k[0].z, k[1].z, o.z, d.z)] {
        if d.abs() < 1e-12 {
            if o < lo || o > hi {
                return false;
            }
            continue;
        }
        let (a, b) = ((lo - o) / d, (hi - o) / d);
        (von, bis) = (von.max(a.min(b)), bis.min(a.max(b)));
    }
    von <= bis + 1e-9
}

/// the first face of its own a ray meets within `weit`: how far, which part.  `ohne`: parts left out
fn eigen(m: &Modellnetz, b: &Bauart, st: &Stand, o: Vec3, d: Vec3, weit: f64, ohne: &[&str]) -> Option<(f64, String)> {
    let mut best: Option<(f64, String)> = None;
    for t in m.teile.iter().filter(|t| !ohne.contains(&t.name.as_str())) {
        for i in lagen(b, st, &t.name) {
            let (lo, ld) = (i.inverse_transform_point(o), i.rot.inverse_rotate(d));
            for f in t.netz.chunks(JE_KISTE).zip(&t.kisten).filter(|(_, k)| trifft(k, lo, ld, weit)).flat_map(|(f, _)| f) {
                let (e1, e2) = (f[1] - f[0], f[2] - f[0]);
                let h = ld.cross(e2);
                let det = e1.dot(h);
                if det < 1e-14 && !(t.doppelt && det < -1e-14) {
                    continue;
                }
                let w = lo - f[0];
                let u = w.dot(h) / det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = w.cross(e1);
                let x = ld.dot(q) / det;
                let s = e2.dot(q) / det;
                if x >= 0.0 && u + x <= 1.0 && s >= 0.0 && s <= weit && best.as_ref().is_none_or(|b| s < b.0) {
                    best = Some((s, t.name.clone()));
                }
            }
        }
    }
    best
}

// ---- what an eye sees of its own vehicle ----------------------------------------------------------------------------------------------

const BB: usize = 192;
const BH: usize = 108;

/// a pixel: the first face that is drawn (how far, which part), the first face of any kind and whether it is one's back
#[derive(Clone, Copy)]
struct Punkt {
    vorn: f64,
    teil: u16,
    erste: f64,
    hinten: bool,
}

pub struct Blickbild {
    punkte: Vec<Punkt>,
    namen: Vec<String>,
}

/// the vehicle's own parts from `v`, `feld` the vertical field of view, nothing nearer than `ab` drawn
fn sehen(m: &Modellnetz, b: &Bauart, st: &Stand, v: &View, feld: f64, ab: f64, ohne: &[&str]) -> Blickbild {
    let mut punkte = vec![Punkt { vorn: f64::INFINITY, teil: u16::MAX, erste: f64::INFINITY, hinten: false }; BB * BH];
    let (s, c) = sincos(0.5 * feld);
    let mal = 0.5 * BH as f64 * c / s;
    let rechts = v.right();
    let namen: Vec<String> = m.teile.iter().map(|t| t.name.clone()).collect();
    for (nr, t) in m.teile.iter().enumerate().filter(|(_, t)| !t.glas && !ohne.contains(&t.name.as_str())) {
        for i in lagen(b, st, &t.name) {
            let (o, x, y, z) = (i.inverse_transform_point(v.eye), i.rot.inverse_rotate(rechts), i.rot.inverse_rotate(v.up), i.rot.inverse_rotate(v.forward));
            for f in &t.netz {
                let q = f.map(|p| { let d = p - o; [d.dot(x), d.dot(y), d.dot(z)] });
                if q.iter().all(|q| q[2] < 0.004) {
                    continue;
                }
                let vorn = t.doppelt || (f[1] - f[0]).cross(f[2] - f[0]).dot(o - f[0]) > 0.0;
                // (cut off just before the eye)
                let mut e: Vec<[f64; 3]> = Vec::with_capacity(4);
                for k in 0..3 {
                    let (a, n) = (q[k], q[(k + 1) % 3]);
                    if a[2] >= 0.004 {
                        e.push(a);
                    }
                    if (a[2] >= 0.004) != (n[2] >= 0.004) {
                        let u = (0.004 - a[2]) / (n[2] - a[2]);
                        e.push([a[0] + (n[0] - a[0]) * u, a[1] + (n[1] - a[1]) * u, 0.004]);
                    }
                }
                let bild: Vec<[f64; 3]> = e.iter().map(|a| [0.5 * BB as f64 + a[0] / a[2] * mal, 0.5 * BH as f64 - a[1] / a[2] * mal, 1.0 / a[2]]).collect();
                for k in 1..bild.len().saturating_sub(1) {
                    dreieck(&mut punkte, [bild[0], bild[k], bild[k + 1]], nr as u16, vorn, ab);
                }
            }
        }
    }
    Blickbild { punkte, namen }
}

fn dreieck(punkte: &mut [Punkt], a: [[f64; 3]; 3], nr: u16, vorn: bool, ab: f64) {
    let g = (a[1][0] - a[0][0]) * (a[2][1] - a[0][1]) - (a[2][0] - a[0][0]) * (a[1][1] - a[0][1]);
    if g.abs() < 1e-12 {
        return;
    }
    let grenze = |k: usize, n: usize| {
        let lo = a.iter().map(|q| q[k]).fold(f64::INFINITY, f64::min);
        let hi = a.iter().map(|q| q[k]).fold(f64::NEG_INFINITY, f64::max);
        (clamp(lo - 0.5, 0.0, n as f64) as usize, clamp(hi + 0.5, 0.0, n as f64) as usize)
    };
    let ((x0, x1), (y0, y1)) = (grenze(0, BB), grenze(1, BH));
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let w = |i: usize, k: usize| ((a[k][0] - a[i][0]) * (py - a[i][1]) - (px - a[i][0]) * (a[k][1] - a[i][1])) / g;
            let (u, v, t) = (w(1, 2), w(2, 0), w(0, 1));
            if u < 0.0 || v < 0.0 || t < 0.0 {
                continue;
            }
            let weit = 1.0 / (u * a[0][2] + v * a[1][2] + t * a[2][2]);
            let q = &mut punkte[y * BB + x];
            if weit < q.erste {
                (q.erste, q.hinten) = (weit, !vorn);
            }
            if vorn && weit >= ab && weit < q.vorn {
                (q.vorn, q.teil) = (weit, nr);
            }
        }
    }
}

/// a seat's picture in numbers (shares of its window)
#[derive(Clone, Debug, Default)]
pub struct Sicht {
    pub feld: f64,
    /// covered by its own parts, by which most, the nearest of them (m)
    pub verdeckt: f64,
    pub womit: String,
    pub nah: f64,
    /// what stands in the middle: which part, how far
    pub mitte: Option<(String, f64)>,
    /// the first face on the ray is one's back, nearer than 4 m: the eye stands in something solid
    pub innen: f64,
    /// its own crane or bridge stands before the gun there: it holds its fire
    pub gesperrt: bool,
}

impl Blickbild {
    /// `drin`: whether a place of the picture (x, y from the middle, in halves of its height) is in the seat's window
    fn sicht(&self, feld: f64, drin: impl Fn(f64, f64) -> bool) -> Sicht {
        let mut s = Sicht { feld, nah: f64::INFINITY, ..Sicht::default() };
        let mut je = vec![0u32; self.namen.len()];
        let (mut n, mut zu, mut innen) = (0u32, 0u32, 0u32);
        for y in 0..BH {
            for x in 0..BB {
                let (hx, hy) = ((x as f64 + 0.5 - 0.5 * BB as f64) / (0.5 * BH as f64), (y as f64 + 0.5 - 0.5 * BH as f64) / (0.5 * BH as f64));
                if !drin(hx, hy) {
                    continue;
                }
                let q = &self.punkte[y * BB + x];
                n += 1;
                if q.teil != u16::MAX {
                    zu += 1;
                    je[q.teil as usize] += 1;
                    s.nah = s.nah.min(q.vorn);
                }
                innen += u32::from(q.hinten && q.erste < 4.0);
            }
        }
        let n = f64::from(n.max(1));
        (s.verdeckt, s.innen) = (f64::from(zu) / n, f64::from(innen) / n);
        s.womit = je.iter().enumerate().max_by_key(|x| *x.1).filter(|x| *x.1 > 0).map_or(String::new(), |x| self.namen[x.0].clone());
        for (x, y) in [(BB / 2, BH / 2), (BB / 2 - 1, BH / 2), (BB / 2, BH / 2 - 1), (BB / 2 - 1, BH / 2 - 1)] {
            let q = &self.punkte[y * BB + x];
            if q.teil != u16::MAX && s.mitte.as_ref().is_none_or(|m| q.vorn < m.1) {
                s.mitte = Some((self.namen[q.teil as usize].clone(), q.vorn));
            }
        }
        s
    }
}

// ---- in the game ----------------------------------------------------------------------------------------------------------------------

fn mein(s: &mut Spiel) -> Option<&mut Panzer> {
    s.gefecht.as_mut().and_then(|g| { let k = g.mein; g.panzer.get_mut(k) })
}

/// a vehicle on the plain, the player in it, ready to fire (a gun in its place, a helicopter in the air)
fn bereit(art: Art) -> Result<Spiel, String> {
    let mut s = ebene()?;
    let o = (Vec3::new(X, 0.0, 600.0), 0.0);
    s.panzer_dazu(art, o, o);
    lauf(&mut s, 60, &Eingabe::default());
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &Eingabe::default());
    if p(&s).bau.art.gezogen() && !p(&s).bereit() {
        s.tick(&Eingabe { auf: true, ..Eingabe::default() });
        lauf(&mut s, 60 * 25, &Eingabe::default());
    }
    if p(&s).flug.is_some() && p(&s).jet().is_none() {
        for _ in 0..60 * 40 {
            s.tick(&Eingabe { bremse: true, ..Eingabe::default() });
            if p(&s).lage(&s.sim).pos.y > 55.0 {
                break;
            }
        }
        lauf(&mut s, 60 * 5, &Eingabe::default());
    }
    Ok(s)
}

fn setz_dich(s: &mut Spiel, platz: Platz) -> bool {
    s.tick(&Eingabe { platz: Some(platz.nr() as u8), ..Eingabe::default() });
    lauf(s, 30, &Eingabe::default());
    p(s).platz == platz
}

/// the turret and the gun there at once, at rest
fn richten(s: &mut Spiel, seite: f64, hoch: f64) {
    if let Some(q) = mein(s) {
        let w = q.bau.w;
        q.turm = clamp(seite, -w.schwenk, w.schwenk);
        q.rohr = clamp(hoch, q.rohr_tief(), q.rohr_hoch());
        if let Some(f) = q.flug.as_mut() {
            f.richten([q.turm, q.rohr]);
        }
    }
    lauf(s, 3, &Eingabe::default());
}

/// a wall across a line of sight, `weit` from the eye
fn wand(s: &mut Spiel, v: &View, weit: f64) -> Option<BodyId> {
    let flach = Vec3::new(v.forward.x, 0.0, v.forward.z).normalize_or_zero();
    let i = Iso::new(v.eye + flach * (weit + 0.5), Quat::from_axis_angle(Vec3::Y, atan2(flach.x, flach.z)));
    s.sim.add(RigidBody::fixed(Shape::cuboid(Vec3::new(300.0, 260.0, 0.5)), i).with_layers(EBENE_WELT, u32::MAX)).ok()
}

/// a place against a line of sight: mils to the right, up
fn neben(v: &View, ort: Vec3) -> [f64; 2] {
    let d = ort - v.eye;
    let z = d.dot(v.forward);
    // (the view's up, square to where it looks: a rocket's mark lies elsewhere than the sight)
    let oben = (v.up - v.forward * v.forward.dot(v.up)).normalize_or_zero();
    [atan2(d.dot(v.forward.cross(oben)), z) / STRICH, atan2(d.dot(oben), z) / STRICH]
}

/// one shot
#[derive(Clone, Debug)]
pub struct Probe {
    pub waffe: String,
    /// the turret's side (degrees), the wall
    pub seite: f64,
    pub weit: f64,
    /// how far beside the sight's middle (mils right, up); None: it never came
    pub neben: Option<[f64; 2]>,
    /// the way of the shot against the barrel's (degrees)
    pub schief: f64,
    /// how far beside the sight its muzzle is (m)
    pub abseits: f64,
    /// its way leads through a part of its own: which, how far from the muzzle
    pub durch: Option<(String, f64)>,
    /// its own crane or bridge stands before the gun there: nothing may come out
    pub gesperrt: bool,
    /// an aircraft's gun that reaches where the sight looks
    pub muss: bool,
    /// a rocket, the sight further to the side than its pod gives: it goes to the display's mark
    pub am_anschlag: bool,
}

/// a shot of weapon k (None: the machine gun beside it, or the bow's) at a wall `weit` away
fn schiessen(s: &mut Spiel, m: Option<&Modellnetz>, k: Option<usize>, weit: f64) -> Option<Probe> {
    if let Some(q) = mein(s) {
        // (its own shells burst 17 m before it: a lorry's gun with a splinter in it no longer holds its line)
        while q.reparieren() {}
        q.auffuellen();
        q.nebel = q.nebel_voll();
    }
    s.tick(&Eingabe { waffe: k.map(|k| k as u8), ..Eingabe::default() });
    lauf(s, 2, &Eingabe::default());
    let v = p(s).ansicht(&s.sim)?;
    let v = if k.is_some_and(|k| p(s).bau.w.waffen[k].flug == Flug::Rakete) { View { forward: p(s).raketen_richtung(&p(s).lage(&s.sim), v.forward), ..v } } else { v };
    let w = wand(s, &v, weit)?;
    // (the gun comes to the point the sight shows now)
    lauf(s, 20, &Eingabe::default());
    let v = p(s).ansicht(&s.sim)?;
    let name = match k {
        Some(k) => String::from(p(s).bau.w.waffen.get(k)?.name),
        None => String::from(if p(s).platz == Platz::Fahrer { "Bug-MG" } else { "MG" }),
    };
    let seite = p(s).turm / GRAD;
    let mut pr = Probe { waffe: name, seite, weit, neben: None, schief: 0.0, durch: None, gesperrt: k.is_some() && (p(s).versperrt() || (p(s).waffe().flug == Flug::Lenk || p(s).flug.is_some()) && !p(s).reicht(&s.sim)), muss: false, abseits: 0.0, am_anschlag: false };
    // (an aircraft's gun has to fire wherever its mounting lets it look; near by it hangs too far beside the sight)
    if let Some(f) = p(s).flug.as_ref().filter(|_| k.is_some() && p(s).waffe().rohrwaffe() && weit > 40.0) {
        let (q, r) = (p(s).bau.kanone_seiten(), p(s).bau.w.rohr);
        pr.muss = f.visier[0] > q[0] && f.visier[0] < q[1] && f.visier[1] > r[0] && f.visier[1] < r[1];
    }
    let rakete = k.is_some_and(|k| p(s).bau.w.waffen[k].flug == Flug::Rakete);
    // (the display's mark says where the rockets go: the pods give only a little)
    let marke = |s: &Spiel, v: View| if rakete { View { forward: p(s).raketen_richtung(&p(s).lage(&s.sim), v.forward), ..v } } else { v };
    pr.am_anschlag = marke(s, v).forward.dot(v.forward) < 0.99999;
    let (vor_schuss, vorher) = (p(s).schuss.map_or(0, |x| x.nr), s.gefecht.as_ref().map_or(0, |g| g.vorfaelle.iter().map(|v| v.nr).max().unwrap_or(0)));
    let kugeln = p(s).kugeln.iter().flatten().map(|x| x.nr).max().unwrap_or(0);
    let mut auge = v;
    let warten = if pr.gesperrt { 40 } else { 240 };
    // (a lock takes a moment; a machine gun its first shot)
    for _ in 0..warten {
        auge = marke(s, p(s).ansicht(&s.sim).unwrap_or(v));
        s.tick(&Eingabe { feuer: k.is_some(), halten: k.is_some(), mg: k.is_none(), ..Eingabe::default() });
        if p(s).schuss.map_or(0, |x| x.nr) > vor_schuss && k.is_some() || k.is_none() && p(s).kugeln.iter().flatten().any(|x| x.nr > kugeln) {
            break;
        }
    }
    let st = p(s).stand(&s.sim);
    let bau = p(s).bau.clone();
    let laeuft = match k {
        Some(_) => p(s).schuss.filter(|x| x.nr > vor_schuss).map(|x| (x.muendung, x.richtung)),
        None => p(s).kugeln.iter().flatten().filter(|x| x.nr > kugeln).max_by_key(|x| x.nr).map(|x| (x.von, x.richtung)),
    };
    if let Some((o, d)) = laeuft {
        let achse = if k.is_none() && p(s).platz == Platz::Fahrer { game2_core::panzer::bug_rohr(&bau, &st.lage, st.bug).1 } else { p(s).bohrung(&s.sim).1 };
        pr.schief = atan2(d.cross(achse).length(), d.dot(achse)) / GRAD;
        pr.abseits = (o - auge.eye).cross(auge.forward).length();
        if let Some(m) = m {
            // (a missile leaves the tube it lies in first: from its own length on)
            let ab = if k.is_some_and(|k| bau.w.waffen[k].flug == Flug::Lenk) { 1.7 } else { 0.06 };
            pr.durch = eigen(m, &bau, &st, o + d * ab, d, (weit.min(25.0) - 0.5 - ab).max(1.0), &["lauf", "rakete", "bugmg"]).map(|x| (x.1, x.0 + ab));
        }
    }
    match k {
        None => pr.neben = p(s).kugeln.iter().flatten().filter(|x| x.nr > kugeln).max_by_key(|x| x.nr).and_then(|x| x.treffer).map(|t| neben(&auge, t.0)),
        Some(_) => {
            for _ in 0..60 * 9 {
                let ein = s.gefecht.as_ref().and_then(|g| g.vorfaelle.iter().find(|x| x.nr > vorher && matches!(x.was, Was::Einschlag | Was::Sprengung | Was::Abpraller | Was::Gestoppt | Was::Durchschlag)).copied());
                if let Some(x) = ein {
                    pr.neben = Some(neben(&auge, x.ort));
                    break;
                }
                if s.gefecht.as_ref().is_none_or(|g| g.geschosse.is_empty()) {
                    break;
                }
                s.tick(&Eingabe::default());
            }
        }
    }
    s.sim.remove(w);
    if let Some(g) = s.gefecht.as_mut() {
        g.geschosse.clear();
    }
    // (the hull comes to rest again)
    lauf(s, if k.is_some_and(|k| bau.w.waffen[k].rueckstoss > 0.0) { 90 } else { 5 }, &Eingabe::default());
    Some(pr)
}

/// the trigger held until the magazine is empty and the next one in
#[derive(Clone, Debug)]
pub struct Leeren {
    pub waffe: String,
    pub schuesse: u32,
    /// how many there have to be in the time
    pub soll: u32,
    /// how far the view turns within a tick at most (mils), how far the eye moves (mm)
    pub ruckt: f64,
    pub springt: f64,
}

fn leeren(s: &mut Spiel, k: Option<usize>) -> Option<Leeren> {
    if let Some(q) = mein(s) {
        q.auffuellen();
    }
    s.tick(&Eingabe { waffe: k.map(|k| k as u8), ..Eingabe::default() });
    lauf(s, 30, &Eingabe::default());
    let bau = p(s).bau.clone();
    let w = k.map(|k| bau.w.waffen[k]);
    let zaehlen = |s: &Spiel| if k.is_some() { p(s).schuss.map_or(0, |x| x.nr) } else { p(s).kugeln.iter().flatten().map(|x| x.nr).max().unwrap_or(0) };
    let anfang = zaehlen(s);
    let sekunden = w.map_or(6.0, |w| (if w.tempo > 0.0 { f64::from(w.magazin) / w.tempo } else { 0.0 } + w.nachladen + 1.0).min(14.0));
    let (mut ruckt, mut springt) = (0.0f64, 0.0f64);
    let mut alt = p(s).ansicht(&s.sim)?;
    let mut n = 0;
    while f64::from(n) * DT < sekunden {
        s.tick(&Eingabe { feuer: k.is_some() && n % 6 == 0, halten: k.is_some(), mg: k.is_none(), ..Eingabe::default() });
        n += 1;
        let v = p(s).ansicht(&s.sim)?;
        ruckt = ruckt.max((v.forward - alt.forward).length() / STRICH);
        springt = springt.max((v.eye - alt.eye).length() * 1000.0);
        alt = v;
    }
    let soll = match w {
        None => 40,
        Some(w) if w.tempo > 0.0 => (w.magazin as f64).min(0.8 * sekunden * w.tempo) as u32,
        Some(w) => u32::from(w.magazin).max(1).min(1 + (sekunden / w.nachladen.max(0.1)) as u32),
    };
    if let Some(g) = s.gefecht.as_mut() {
        g.geschosse.clear();
    }
    Some(Leeren { waffe: w.map_or(String::from("MG"), |w| String::from(w.name)), schuesse: zaehlen(s) - anfang, soll, ruckt, springt })
}

/// everything of one kind
pub struct Befund {
    /// the seat, the turret's side (degrees; 999: the gun as low as it goes, ahead), its picture
    pub sichten: Vec<(Platz, f64, Sicht)>,
    pub proben: Vec<Probe>,
    pub leeren: Vec<Leeren>,
    /// to which sides (degrees) the gun as low as it goes fires into its own vehicle, and what stands there
    pub hinein: Vec<(f64, String)>,
    /// at how many of these 24 sides it holds its fire
    pub gesperrt: u32,
    /// the driver: how far his head turns (degrees left, right, down, up), how far his eye is from the head of who sits there (m)
    pub kopf: [f64; 4],
    pub vom_sitz: Option<f64>,
    /// its muzzles: how far each is from the nearest corner of the model's barrels (m)
    pub rohre: Vec<(&'static str, f64)>,
    pub netz: bool,
}

/// the window of a seat as its frame leaves it (visier.rs), in halves of the picture's height
fn fenster(q: &Panzer, x: f64, y: f64) -> bool {
    match crate::visier::rahmen(&q.bau, q.platz, q.kzf) {
        Some(r) => crate::visier::abstand(r, x, y, q.kopf, q.bau.fahrersicht().feld(0.0)) < 0.0,
        None => crate::visier::offen(&q.bau, q.platz, q.kzf) || x * x + y * y < 0.88 * 0.88,
    }
}

fn blick(s: &Spiel, m: &Modellnetz) -> Option<Sicht> {
    let q = p(s);
    let v = q.ansicht(&s.sim)?;
    let feld = q.blickfeld(60.0 * GRAD);
    let ab = match q.platz {
        Platz::Fahrer if q.kzf => 0.25,
        Platz::Fahrer => q.bau.fahrersicht().ab(),
        _ => 0.05,
    };
    let ohne: &[&str] = match q.bau.zielart() {
        _ if q.platz != Platz::Richtschuetze => &[],
        Zielart::Kimme => &[],
        Zielart::Luft => &["lauf", "turm", "rohr"],
        _ => &["lauf"],
    };
    let gesperrt = q.platz == Platz::Richtschuetze && q.versperrt();
    Some(Sicht { gesperrt, ..sehen(m, &q.bau, &q.stand(&s.sim), &v, feld, ab, ohne).sicht(feld, |x, y| fenster(q, x, y)) })
}

/// how far each muzzle is from the nearest corner of its own model: at a barrel's end that is its rim
fn am_rohr(m: &Modellnetz, b: &Bauart, st: &Stand) -> Vec<(&'static str, f64)> {
    let l = turm_iso(b, &st.lage, st.turm).mul(&rohr_iso(b, st.rohr));
    let mut orte: Vec<(&'static str, Vec3)> = Vec::new();
    if b.w.waffen.iter().any(|w| w.rohrwaffe()) {
        orte.extend(b.muendungen.iter().map(|o| ("Rohr", l.transform_point(*o))));
    }
    if b.w.gurt > 0 {
        orte.push(("MG", l.transform_point(b.turm_mg)));
    }
    if b.bug_mg.is_some() {
        orte.push(("Bug-MG", game2_core::panzer::bug_rohr(b, &st.lage, st.bug).0));
    }
    let nah = |o: Vec3| m.teile.iter().flat_map(|t| lagen(b, st, &t.name).into_iter().map(move |i| (t, i.inverse_transform_point(o)))).flat_map(|(t, q)| t.netz.iter().flatten().map(move |p| (*p - q).length())).fold(f64::INFINITY, f64::min);
    orte.into_iter().map(|(n, o)| (n, nah(o))).collect()
}

pub fn messen(b: &Bauart) -> Result<Befund, String> {
    let m = Modellnetz::lesen(b);
    let mut f = Befund { sichten: Vec::new(), proben: Vec::new(), leeren: Vec::new(), hinein: Vec::new(), gesperrt: 0, kopf: [0.0; 4], vom_sitz: None, rohre: Vec::new(), netz: m.is_some() };
    let mut s = bereit(b.art)?;
    let jet = b.art.jet().is_some();
    if let Some(m) = m.as_ref().filter(|_| !jet) {
        f.rohre = am_rohr(m, b, &p(&s).stand(&s.sim));
    }
    // ---- the driver (a barrel's rest has lain down by then)
    if setz_dich(&mut s, Platz::Fahrer) {
        lauf(&mut s, 60 * 4, &Eingabe::default());
        if let Some(x) = m.as_ref().and_then(|m| blick(&s, m)) {
            f.sichten.push((Platz::Fahrer, 0.0, x));
        }
        for (i, (x, y)) in [(-0.2, 0.0), (0.2, 0.0), (0.0, 0.2), (0.0, -0.2)].into_iter().enumerate() {
            lauf(&mut s, 40, &Eingabe { blick_x: x, blick_y: y, ..Eingabe::default() });
            f.kopf[i] = p(&s).kopf[usize::from(i > 1)] / GRAD;
            if let Some(q) = mein(&mut s) {
                q.kopf = [0.0; 2];
            }
        }
        lauf(&mut s, 2, &Eingabe::default());
        // (the head of who sits there: 0.78 m over the hip)
        f.vom_sitz = b.insassen.first().map(|(o, _)| (*o + Vec3::new(0.0, 0.78, 0.0) - b.sehschlitz).length());
        if b.bug_mg.is_some() {
            for weit in weiten(b).into_iter().filter(|w| *w < 900.0) {
                f.proben.extend(schiessen(&mut s, m.as_ref(), None, weit));
            }
        }
    }
    if jet || b.w.waffen.is_empty() || !setz_dich(&mut s, Platz::Richtschuetze) {
        return Ok(f);
    }
    // ---- the gunner
    let ganz = b.w.schwenk;
    let seiten: Vec<f64> = if ganz > 3.0 { vec![0.0, 90.0, 180.0, -90.0] } else { vec![0.0, 0.95 * ganz / GRAD, -0.95 * ganz / GRAD] };
    let hoch = clamp(2.0 * GRAD, b.w.rohr[0], b.w.rohr[1]);
    let steil = b.w.rohr[0] > 0.6;
    for &w in &seiten {
        richten(&mut s, w * GRAD, hoch);
        if let Some(x) = m.as_ref().and_then(|m| blick(&s, m)) {
            f.sichten.push((Platz::Richtschuetze, w, x));
        }
        // (a mortar has no direct sight)
        if steil {
            continue;
        }
        for k in 0..b.w.waffen.len() {
            for weit in weiten(b) {
                richten(&mut s, w * GRAD, hoch);
                f.proben.extend(schiessen(&mut s, m.as_ref(), Some(k), weit));
            }
        }
        if b.w.gurt > 0 {
            for weit in weiten(b).into_iter().filter(|w| *w < 900.0) {
                richten(&mut s, w * GRAD, hoch);
                f.proben.extend(schiessen(&mut s, m.as_ref(), None, weit));
            }
        }
    }
    // ---- as low as it goes, all round
    if let Some(m) = m.as_ref() {
        richten(&mut s, 0.0, -1.5);
        if let Some(x) = blick(&s, m) {
            f.sichten.push((Platz::Richtschuetze, 999.0, x));
        }
        for i in -12..12 {
            let w = f64::from(i) * 15.0;
            if (w * GRAD).abs() > ganz + 1e-9 || b.luft.is_some() {
                continue;
            }
            // (twice: how low it goes depends on where the turret stands)
            richten(&mut s, w * GRAD, -1.5);
            richten(&mut s, w * GRAD, -1.5);
            if p(&s).versperrt() {
                f.gesperrt += 1;
                continue;
            }
            let st = p(&s).stand(&s.sim);
            let (o, r) = p(&s).bohrung(&s.sim);
            let l = turm_iso(b, &st.lage, st.turm).mul(&rohr_iso(b, st.rohr));
            // (a missile on its tripod leaves a tube that lies above the trunnions; it is as thick as it is)
            let mut wege = match dreibein(b) {
                Some(halb) => b.muendungen.iter().flat_map(|m| [(l.transform_point(*m) + r * 0.06, ""), (l.transform_point(*m - Vec3::Y * halb) + r * 0.06, "unten ")]).collect(),
                None => vec![(o + r * 0.06, "")],
            };
            if b.w.gurt > 0 {
                wege.push((l.transform_point(b.turm_mg) + r * 0.06, "MG "));
            }
            for (o, was) in wege {
                if let Some(x) = eigen(m, b, &st, o, r, 12.0, &EIGENE) {
                    f.hinein.push((w, format!("{was}{} {:.1} m, Rohr {:.1}, Weg {:.1} Grad", x.1, x.0, st.rohr / GRAD, atan2(r.y, sqrt(r.x * r.x + r.z * r.z)) / GRAD)));
                }
            }
        }
    }
    // ---- the trigger held
    richten(&mut s, 0.0, hoch);
    // (under its own bridge it holds its fire: to the first side that is free)
    for i in 1..24 {
        if !p(&s).versperrt() {
            break;
        }
        richten(&mut s, f64::from(i) * 15.0 * GRAD, hoch);
        richten(&mut s, f64::from(i) * 15.0 * GRAD, hoch);
    }
    for k in 0..b.w.waffen.len() {
        f.leeren.extend(leeren(&mut s, Some(k)));
        lauf(&mut s, 60, &Eingabe::default());
    }
    if b.w.gurt > 0 {
        f.leeren.extend(leeren(&mut s, None));
    }
    Ok(f)
}

fn prozent(x: f64) -> String {
    format!("{:.0} %", 100.0 * x)
}

// ---- the gun's free way ---------------------------------------------------------------------------------------------------------------

/// the parts a gun does not stand against
const EIGENE: [&str; 3] = ["lauf", "rakete", "rohr"];

/// a missile on a tripod of its own: half as thick as it is (m)
fn dreibein(b: &Bauart) -> Option<f64> {
    b.w.waffen.first().filter(|w| w.flug == Flug::Lenk && b.gezogen.as_ref().is_some_and(|g| g.tragbar())).map(|w| 0.0005 * w.kaliber)
}

/// schussfeld.txt's row of a kind: for every fifth degree the lowest and the highest (degrees) at which nothing of its own stands before
/// its guns; empty: free all round
fn schussfeld(b: &Bauart) -> Result<String, String> {
    let grad = |x: f64| (x / GRAD + 200.5) as i32 - 200;
    let (ganz, unten, oben) = (b.w.schwenk, grad(b.w.rohr[0]), grad(b.w.rohr[1]));
    // (a missile on its tripod too: its case with the screen stands beside it on the ground)
    let dreibein = dreibein(b);
    if dreibein.is_none() && (b.luft.is_some() || !b.w.waffen.first().is_some_and(|w| w.rohrwaffe()) || b.art.gezogen() || oben - unten > 100) {
        return Ok(String::new());
    }
    let Some(m) = Modellnetz::lesen(b) else { return Err(format!("{} ist nicht in der Welt", b.art.datei())) };
    let mut s = bereit(b.art)?;
    setz_dich(&mut s, Platz::Richtschuetze);
    lauf(&mut s, 60 * 4, &Eingabe::default());
    let mut st = p(&s).stand(&s.sim);
    let frei = |st: &Stand| {
        let l = turm_iso(b, &st.lage, st.turm).mul(&rohr_iso(b, st.rohr));
        let mut orte: Vec<Vec3> = b.muendungen.clone();
        // (over what stands on the ground beside it the whole missile goes)
        if let Some(halb) = dreibein {
            orte.extend(b.muendungen.iter().map(|m| *m - Vec3::Y * halb));
        }
        if b.w.gurt > 0 {
            orte.push(b.turm_mg);
        }
        // (nor before the sight: who fires sees where)
        if b.luft.is_none() {
            orte.push(b.optik);
        }
        // (its shots scatter a little)
        orte.iter().all(|o| [(0.0, 0.0), (0.012, -0.012), (-0.012, -0.012), (0.0, 0.012)].iter().all(|(x, y)| {
            let r = l.rot.rotate(Vec3::new(*x, *y, 1.0).normalize_or_zero());
            eigen(&m, b, st, l.transform_point(*o) + r * 0.06, r, 12.0, &EIGENE).is_none()
        }))
    };
    let n = game2_core::sicht::FELDER;
    // (between two of the table's places too)
    let mut tafel = vec![[0i32; 2]; 2 * n];
    for (i, t) in tafel.iter_mut().enumerate() {
        st.turm = game::camera::wrap_angle(i as f64 * 0.5 * game2_core::sicht::FELD_JE);
        if st.turm.abs() > ganz + 1e-6 {
            *t = [unten, oben];
            continue;
        }
        // the free heights beside the level one (two degrees up), or next to it
        let hoehen: Vec<bool> = (unten..=oben).map(|h| { st.rohr = f64::from(h) * GRAD; frei(&st) }).collect();
        let mut best: Option<(i32, [i32; 2])> = None;
        let mut a = 0;
        while a < hoehen.len() {
            let e = a + hoehen[a..].iter().take_while(|f| **f).count();
            if e > a {
                let (u, o) = (unten + a as i32, unten + e as i32 - 1);
                let weg = if u > 2 { u - 2 } else if o < 2 { 2 - o } else { 0 };
                // (over what is too high it would only shoot at the sky)
                if weg <= 16 && (o - u >= 4 || (u, o) == (unten, oben)) && best.is_none_or(|x| weg < x.0) {
                    best = Some((weg, [u, o]));
                }
            }
            a = e + 1;
        }
        *t = best.map_or([99, -99], |x| x.1);
    }
    let eng: Vec<[i32; 2]> = (0..n).map(|i| [2 * n - 1, 0, 1].iter().map(|k| tafel[(2 * i + k) % (2 * n)]).fold([unten, oben], |a, t| [a[0].max(t[0]), a[1].min(t[1])])).collect();
    // (a gap between two blocked places is none, but for the one straight ahead: that is the way between a folded bridge's halves)
    let zu = |i: usize| { let t = eng[i % n]; t[0] > t[1] };
    let eng: Vec<[i32; 2]> = (0..n).map(|i| if i != 0 && zu(i + n - 1) && zu(i + 1) { [99, -99] } else { eng[i] }).collect();
    if eng.iter().all(|t| *t == [unten, oben]) {
        return Ok(String::new());
    }
    Ok(eng.iter().map(|t| if t[0] > t[1] { String::from("99/-99") } else { format!("{}/{}", t[0], t[1]) }).collect::<Vec<_>>().join(" "))
}

/// game2 --schussfeld FILE: the table of all kinds
pub fn schussfelder(datei: &str) -> i32 {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let mut o = String::new();
    for b in Bauart::alle().unwrap_or_default().iter().filter(|b| !b.antriebslos() && nur.as_ref().is_none_or(|n| n.iter().any(|x| b.art.datei() == x.as_str()))) {
        match schussfeld(b) {
            Ok(z) if z.is_empty() => {}
            Ok(z) => o.push_str(&format!("{}: {z}\n", b.art.datei())),
            Err(e) => {
                crate::out(&format!("game2 --schussfeld: {e}\n"));
                return 1;
            }
        }
    }
    if plat::write_file(datei, o.as_bytes()) { 0 } else { 1 }
}

/// game2 --visiere FILE: the table
pub fn tabelle(datei: &str) -> i32 {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let bau = match Bauart::alle() {
        Ok(b) => b,
        Err(e) => {
            crate::out(&format!("game2 --visiere: {e}\n"));
            return 1;
        }
    };
    let mut o = String::new();
    for b in bau.iter().filter(|b| !b.nachlaeufer()).filter(|b| nur.as_ref().is_none_or(|n| n.iter().any(|x| b.art.datei().starts_with(x.as_str())))) {
        let t0 = plat::time_us();
        match messen(b) {
            Ok(f) => o.push_str(&bericht(b, &f)),
            Err(e) => o.push_str(&format!("## {}\n{e}\n", b.art.name())),
        }
        crate::out(&format!("  {} {:.1} s\n", b.art.datei(), (plat::time_us() - t0) as f64 / 1e6));
    }
    if plat::write_file(datei, o.as_bytes()) { 0 } else { 1 }
}

fn bericht(b: &Bauart, f: &Befund) -> String {
    let mut o = format!("## {} ({}){}\n", b.art.name(), b.art.datei(), if f.netz { "" } else { " OHNE MODELL" });
    o.push_str(&format!("Fahrer: Kopf links {:.0} rechts {:.0} tief {:.0} hoch {:.0} Grad", f.kopf[0], f.kopf[1], f.kopf[2], f.kopf[3]));
    if let Some(d) = f.vom_sitz {
        o.push_str(&format!(", Auge {d:.2} m vom Kopf des Fahrers"));
    }
    o.push('\n');
    for (pl, w, x) in &f.sichten {
        let platz = match pl { Platz::Fahrer => "Fahrer", Platz::Richtschuetze => "Richtschuetze", Platz::Kommandant => "Kommandant", Platz::Beobachter => "Beobachter" };
        let wo = if *w == 999.0 { String::from("ganz tief") } else { format!("{w:.0}") };
        let mitte = x.mitte.as_ref().map_or(String::from("frei"), |m| format!("ZU ({} {:.2} m)", m.0, m.1));
        o.push_str(&format!("- Sicht {platz} {wo}: Feld {:.0}, verdeckt {} ({} ab {:.2} m), Mitte {mitte}, innen {}\n", x.feld / GRAD, prozent(x.verdeckt), x.womit, x.nah, prozent(x.innen)));
    }
    if !f.rohre.is_empty() {
        o.push_str(&format!("- Mündungen am Rohr: {}\n", f.rohre.iter().map(|(n, d)| format!("{n} {d:.2} m")).collect::<Vec<_>>().join(", ")));
    }
    let mut namen: Vec<&str> = Vec::new();
    for x in &f.proben {
        if !namen.contains(&x.waffe.as_str()) {
            namen.push(&x.waffe);
        }
    }
    for n in namen {
        o.push_str(&format!("- Schuss {n}:"));
        let mut seite = f64::NAN;
        for x in f.proben.iter().filter(|x| x.waffe == n) {
            if x.seite != seite {
                seite = x.seite;
                o.push_str(&format!(" [{seite:.0}]"));
            }
            match x.neben {
                None if x.gesperrt => o.push_str(&format!(" {:.0}m:gesperrt", x.weit)),
                Some(q) => o.push_str(&format!(" {:.0}m:{:+.1}/{:+.1}", x.weit, q[0], q[1])),
                None => o.push_str(&format!(" {:.0}m:NIE", x.weit)),
            }
            if x.schief > 1.0 {
                o.push_str(&format!("(schief {:.1})", x.schief));
            }
            if let Some(d) = &x.durch {
                o.push_str(&format!("(DURCH {} {:.1} m)", d.0, d.1));
            }
        }
        o.push('\n');
    }
    if f.gesperrt > 0 {
        o.push_str(&format!("- das eigene Fahrzeug steht im Weg: bei {} von 24 Seiten schießt sie nicht\n", f.gesperrt));
    }
    if !f.hinein.is_empty() {
        o.push_str("- tief ins eigene Fahrzeug:");
        for (w, n) in &f.hinein {
            o.push_str(&format!(" {w:.0}:{n};"));
        }
        o.push('\n');
    }
    for l in &f.leeren {
        o.push_str(&format!("- Abzug {}: {} Schuss (mindestens {}){}, Blick ruckt {:.1} Strich, Auge {:.0} mm je Takt\n", l.waffe, l.schuesse, l.soll, if l.schuesse < l.soll { " ZU WENIG" } else { "" }, l.ruckt, l.springt));
    }
    o.push('\n');
    o
}

pub fn run(c: &mut Ctx) {
    let bau = match Bauart::alle() {
        Ok(b) => b,
        Err(e) => {
            c.check(false, || e);
            return;
        }
    };
    // (--nur NAME,..: these kinds; --alles: every failure instead of the group's first twelve)
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    // (nobody sits in a bay of a floating bridge)
    for b in bau.iter().filter(|b| !b.antriebslos() && !b.nachlaeufer() && nur.as_ref().is_none_or(|n| n.iter().any(|x| b.art.datei() == x.as_str()))) {
        if crate::flag("--alles") {
            c.shown = 0;
        }
        match messen(b) {
            Ok(f) => pruefen(c, b, &f),
            Err(e) => {
                c.check(false, || e);
            }
        }
    }
}

/// how much of a seat's window its own vehicle may cover: from inside a hull hardly anything, over a wheel and a dashboard much
fn darf_verdecken(b: &Bauart, platz: Platz, tief: bool) -> f64 {
    let raeumt = b.art.dienst();
    // (a folded bridge lies over the whole vehicle: what it leaves is what its crew sees)
    if b.bruecke.is_some() {
        return match platz {
            Platz::Fahrer if b.fahrersicht() == Fahrersicht::Kabine => 0.82,
            Platz::Fahrer => 0.50,
            _ => 0.88,
        };
    }
    match platz {
        // (a blade or a folded bridge stands before an engineer vehicle's driver; an aircraft's cockpit is its own matter)
        Platz::Fahrer => match b.fahrersicht() {
            Fahrersicht::Schlitz | Fahrersicht::Winkelspiegel | Fahrersicht::Weit => if raeumt { 0.35 } else { 0.12 },
            // (the panes of an armoured car are small)
            Fahrersicht::Kabine => 0.82,
            Fahrersicht::Luke => 0.55,
            Fahrersicht::Kanzel => 1.0,
            Fahrersicht::Freien => 0.35,
        },
        _ => match b.zielart() {
            // (between the wings of a shield)
            Zielart::Kimme => if tief { 0.75 } else { 0.60 },
            Zielart::Station => if tief || raeumt { 0.45 } else { 0.25 },
            // (to the side and down it looks along its own fuselage)
            Zielart::Luft => 0.50,
            // (a gun on a lorry's bed looks over its own cab)
            _ => if tief || b.w.haubitze && b.antrieb == Antrieb::Rad { 0.25 } else { 0.10 },
        },
    }
}

fn pruefen(c: &mut Ctx, b: &Bauart, f: &Befund) {
    let n = b.art.name();
    // ---- every weapon meets what its sight shows
    for x in &f.proben {
        if x.gesperrt {
            // (a crane, a bridge; an aircraft's gun beside its own fuselage, a missile that cannot see so far to the side)
            c.check(b.art.dienst() || b.luft.is_some(), || format!("{n}: {} Turm {:.0} Grad: sie schießt nicht", x.waffe, x.seite));
            c.check(!x.muss, || format!("{n}: {} auf {:.0} m, Turm {:.0} Grad: sie schießt nicht, obwohl sie dorthin reicht", x.waffe, x.weit, x.seite));
            c.check(x.neben.is_none(), || format!("{n}: {} Turm {:.0} Grad: sie schießt, obwohl das eigene Fahrzeug im Weg steht", x.waffe, x.seite));
            continue;
        }
        let w = b.w.waffen.iter().find(|w| w.name == x.waffe);
        let (raum, faellt) = match w {
            Some(_) if x.am_anschlag => (14.0 + 2.0 / x.weit / STRICH, 0.0),
            Some(w) if w.flug != Flug::Geschoss => (if x.weit < 40.0 { 45.0 } else { 14.0 }, 0.0),
            // (a telescope's graticule says how far a shell drops: the gunner holds over by it)
            Some(w) => (2.5 + 3.0 * w.streut / STRICH, if b.zielart() == Zielart::Fernrohr && !b.w.rechner { fall(w.v0, x.weit) / STRICH } else { 0.0 }),
            None => (4.0, 0.0),
        };
        c.check(x.neben.is_some_and(|q| sqrt(q[0] * q[0] + (q[1] + faellt) * (q[1] + faellt)) < raum), || format!("{n}: {} auf {:.0} m, Turm {:.0} Grad: {:.1?} Strich neben dem Visier (erlaubt {raum:.1})", x.waffe, x.weit, x.seite, x.neben));
        c.check(x.durch.is_none(), || format!("{n}: {} Turm {:.0} Grad: der Schuss geht durch {:?}", x.waffe, x.seite, x.durch));
        // (a missile is led to its target once it has left)
        // (near by the way from a barrel beside the sight to its middle is oblique: by so much, and hardly more)
        let quer = atan2(x.abseits, (x.weit - b.muendung).max(4.0)) / GRAD;
        // (a slow shell leaves above the line of sight, by its drop)
        let hebt = w.map_or(0.0, |w| fall(w.v0, x.weit) / GRAD);
        c.check(x.schief < quer + hebt + 1.5 || w.is_some_and(|w| w.flug != Flug::Geschoss), || format!("{n}: {} auf {:.0} m: der Schuss verlässt das Rohr um {:.1} Grad schief", x.waffe, x.weit, x.schief));
    }
    // ---- nothing of its own stands before the gun, however low it goes
    c.check(f.hinein.is_empty(), || format!("{n}: tief geschossen ins eigene Fahrzeug: {:?}", f.hinein));
    // (only an engineer vehicle's crane or bridge is too high to fire over)
    let zu = if b.bruecke.is_some() { 12 } else if b.art.dienst() { 9 } else { 0 };
    c.check(f.gesperrt <= zu, || format!("{n}: bei {} von 24 Seiten schießt sie nicht (höchstens {zu})", f.gesperrt));
    // ---- what one sees
    for (platz, w, s) in &f.sichten {
        let wo = if *w == 999.0 { String::from("ganz tief") } else { format!("{w:.0} Grad") };
        let darf = darf_verdecken(b, *platz, *w == 999.0 || w.abs() > 120.0);
        c.check(s.verdeckt <= darf || s.gesperrt, || format!("{n}: {platz:?} {wo}: {} seines Bildes verdeckt {} (erlaubt {})", prozent(s.verdeckt), s.womit, prozent(darf)));
        // (a forklift's driver looks through its mast)
        let mast = *platz == Platz::Fahrer && b.gabel.is_some();
        c.check(s.mitte.is_none() || s.gesperrt || mast, || format!("{n}: {platz:?} {wo}: in der Mitte steht {:?}", s.mitte));
        // (behind a periscope he does sit in the hull)
        let im_stahl = *platz == Platz::Fahrer && b.fahrersicht().im_stahl();
        c.check(im_stahl || s.innen < 0.10, || format!("{n}: {platz:?} {wo}: das Auge steht in etwas Festem ({})", prozent(s.innen)));
    }
    // ---- every muzzle is a barrel's end
    for (was, d) in &f.rohre {
        c.check(*d < 0.15, || format!("{n}: die Mündung ({was}) ist {d:.2} m vom Rohr entfernt"));
    }
    // ---- the driver's head
    let stahl = b.fahrersicht().im_stahl();
    let seite = f.kopf[0].abs().min(f.kopf[1].abs());
    if !b.lastanhaenger() {
        c.check(if stahl { seite <= if b.antrieb == Antrieb::Kette { 12.5 } else { 30.0 } } else { seite >= 100.0 }, || format!("{n}: der Fahrer dreht den Kopf um {seite:.0} Grad ({:?})", b.fahrersicht()));
    }
    if let (Fahrersicht::Kabine, Some(d)) = (b.fahrersicht(), f.vom_sitz) {
        c.check(d < 0.20, || format!("{n}: das Auge des Fahrers ist {d:.2} m von seinem Kopf"));
    }
    // ---- the trigger held: every weapon fires as often as it should, the picture does not jump
    for l in &f.leeren {
        c.check(l.schuesse >= l.soll, || format!("{n}: {}: {} Schuss, es müssten {} sein", l.waffe, l.schuesse, l.soll));
        c.check(l.ruckt < 15.0 && l.springt < 45.0, || format!("{n}: {}: der Blick springt um {:.0} Strich und {:.0} mm in einem Takt", l.waffe, l.ruckt, l.springt));
    }
}

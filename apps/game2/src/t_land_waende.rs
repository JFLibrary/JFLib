// t_land_waende -- (the region) game2 --test landstrich --teil waende: no wall one does not see, none one drives through
//
//   strassen  on every road and street of the region at 0.5, 1.2 and 2.5 m over it, across all of its carriageway and its pavements: is a body in
//             the way?  Does the ground come up through it?  Does a tree stand on it?
//   bilder    at places in cities, towns, villages, on the land, at bridges: rays all round, against the bodies and against the picture's own
//             meshes: a wall without a picture, a picture's wall without a body
//   gemalt    does the painted ground (bild_land/karte), which shows the roads from afar, have them where the net has them?

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::land_boden::{self, alle_formen, Korb, SEITE};
use game2_core::munster::{self, Gelaende};
use landstrich::orte::OrtArt;
use landstrich::wege;
use physics::math::sincos;
use physics::query::{ray, ray_all};
use physics::{Aabb, Iso, Shape, TriMesh, Vec3};
use rt::sync::SpinLock;

use crate::bild_land::{self, haeuser, Stoff};
use crate::bild_weite::Netz;
use crate::Ctx;

fn floor(v: f64) -> f64 {
    let i = v as i64 as f64;
    if i > v { i - 1.0 } else { i }
}

struct Kiste {
    um: Aabb,
    form: Shape,
    iso: Iso,
    was: u32,
}

/// a tile's solid things, the names of them
#[derive(Default)]
struct Kachel {
    v: Vec<Kiste>,
    namen: Vec<String>,
}

fn kachel(land: Land, korb: &Korb, i: i32, k: i32) -> Kachel {
    let mut q = Kachel::default();
    for (n, formen) in alle_formen(land, korb, i, k) {
        // (a bus stands at its stop: at the kerb of a broad street, there is room beside it: landstrich abgestellt.rs)
        if n.contains("Bus") {
            continue;
        }
        for (form, iso) in formen {
            q.v.push(Kiste { um: form.aabb(&iso), form, iso, was: q.namen.len() as u32 });
        }
        q.namen.push(n);
    }
    q
}

/// what a ray meets first there
pub(crate) fn wer(land: Land, korb: &Korb, o: Vec3, d: Vec3, weit: f64) -> String {
    let k = kachel(land, korb, nr(o.x), nr(o.z));
    k.strahl(o, d, weit).map_or_else(|| String::from("der Boden"), |t| k.namen[t.2 as usize].clone())
}

impl Kachel {
    /// the first of them a ray meets
    fn strahl(&self, o: Vec3, d: Vec3, weit: f64) -> Option<(f64, Vec3, u32)> {
        let e = o + d * weit;
        let (lo, hi) = (Vec3::new(o.x.min(e.x), o.y.min(e.y), o.z.min(e.z)), Vec3::new(o.x.max(e.x), o.y.max(e.y), o.z.max(e.z)));
        let mut best: Option<(f64, Vec3, u32)> = None;
        for q in &self.v {
            let (a, b) = (q.um.min, q.um.max);
            if a.x > hi.x || b.x < lo.x || a.y > hi.y || b.y < lo.y || a.z > hi.z || b.z < lo.z {
                continue;
            }
            if let Some(h) = ray(&q.form, &q.iso, o, d, best.map_or(weit, |b| b.0)) {
                best = Some((h.t, h.normal, q.was));
            }
        }
        best
    }
}

fn nr(v: f64) -> i32 {
    floor(v / SEITE) as i32
}

/// what was found: the kind -> how often, a few places
#[derive(Default)]
struct Funde(BTreeMap<String, (u32, Vec<[f64; 3]>)>);

impl Funde {
    fn dazu(&mut self, was: String, p: [f64; 3]) {
        let e = self.0.entry(was).or_default();
        e.0 += 1;
        if e.1.len() < 400 && e.1.last().is_none_or(|q| (q[0] - p[0]).abs() + (q[1] - p[1]).abs() > 12.0) {
            e.1.push(p);
        }
    }
    fn vereint(&mut self, o: Funde) {
        for (k, v) in o.0 {
            let e = self.0.entry(k).or_default();
            e.0 += v.0;
            e.1.extend(v.1);
        }
    }
    fn zeigen(&self, c: &mut Ctx, was: &str) {
        let mut v: Vec<_> = self.0.iter().collect();
        v.sort_by_key(|q| core::cmp::Reverse(q.1 .0));
        for (n, (zahl, orte)) in v.iter().take(40) {
            let je = (orte.len() / 4).max(1);
            let p: Vec<String> = orte.iter().step_by(je).take(5).map(|p| format!("{:.1},{:.1}({:.2})", p[0], p[1], p[2])).collect();
            c.note(&format!("  {was} {n}: {zahl}x, an {} Stellen, etwa {}", orte.len(), p.join("  ")));
        }
    }
    fn zahl(&self, f: impl Fn(&str) -> bool) -> u32 {
        self.0.iter().filter(|q| f(q.0)).map(|q| q.1 .0).sum()
    }
}

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let land = g.land.ok_or("kein Land")?;
    let korb = g.land_korb.clone().ok_or("kein Verzeichnis")?;
    let nur = crate::arg("--waende");
    if nur.as_deref().is_none_or(|n| n == "strassen") {
        strassen(c, land, &korb);
    }
    if nur.as_deref().is_none_or(|n| n == "bilder") {
        bilder(c, land, &korb);
    }
    if nur.as_deref().is_none_or(|n| n == "gemalt") {
        gemalt(c, land);
    }
    Ok(())
}

fn strassen(c: &mut Ctx, land: Land, korb: &Korb) {
    let l = land.0;
    let w = &l.wege;
    let t0 = plat::time_us();
    let alle: SpinLock<(Funde, u64, f64)> = SpinLock::new((Funde::default(), 0, 0.0));
    let je = 48;
    let zu: Vec<[f64; 2]> = l.orte.iter().filter(|o| landstrich::sperren::ist(o)).map(|o| [o.x as f64, o.z as f64]).collect();
    let _ = plat::parallel_for(w.kanten.len().div_ceil(je), &|t, _| {
        let mut f = Funde::default();
        let mut da: BTreeMap<(i32, i32), Kachel> = BTreeMap::new();
        let (mut strahlen, mut km) = (0u64, 0.0f64);
        for k in &w.kanten[t * je..((t + 1) * je).min(w.kanten.len())] {
            let name = || k.gasse.map_or(format!("{:?}", k.art), |g| format!("{g:?}"));
            let lang = k.lang();
            km += lang as f64 / 1000.0;
            let n = (lang / 3.0) as usize + 1;
            // ---- a step where its own surface ends and a junction's begins
            for (e, ab) in [(0usize, k.ab[0]), (1, k.ab[1])] {
                if !k.strasse() || k.knoten[e] == wege::KEINER || ab < 0.3 || w.knoten[k.knoten[e] as usize].arme.len() < 2 {
                    continue;
                }
                let y = |t: f32| { let s = if e == 0 { t } else { lang - t }; let p = k.ort(s, 0.3); (w.an(k.um.0 + p.0, k.um.1 + p.1).map_or(f32::NAN, |s| s.y), p) };
                let ((a, p), (b, _)) = (y(ab - 0.12), y(ab + 0.12));
                if (a - b).abs() > 0.12 {
                    f.dazu(format!("eine Stufe: {}", name()), [(k.um.0 + p.0) as f64, (k.um.1 + p.1) as f64, (a - b) as f64]);
                }
            }
            for i in 0..n {
                let (a, b) = (lang * i as f32 / n as f32, lang * (i + 1) as f32 / n as f32);
                let m = k.ort(0.5 * (a + b), 0.0);
                let m = [(k.um.0 + m.0) as f64, (k.um.1 + m.1) as f64];
                if land_boden::auf_karte(m[0], m[1]) || !land_boden::im_land(m[0], m[1], 5.0) {
                    continue;
                }
                // (a road that is closed before the land's edge: what stands on it closes it)
                if zu.iter().any(|z| (z[0] - m[0]).abs() < 60.0 && (z[1] - m[1]).abs() < 60.0) {
                    continue;
                }
                // (a drive, a path ends where a street's surface begins)
                if !k.strasse() && (a < k.ab[0] || b > lang - k.ab[1]) {
                    continue;
                }
                // (round a roundabout's island one drives beside this line)
                let insel = |e: usize| if k.knoten[e] == wege::KEINER { 0.0 } else { w.knoten[k.knoten[e] as usize].insel };
                if a < insel(0) + 1.0 && insel(0) > 0.0 || lang - b < insel(1) + 1.0 && insel(1) > 0.0 {
                    continue;
                }
                let r = k.breite(a).map(|v| v - 0.05);
                let oben = k.oben(a) || k.oben(b);
                // (the carriageway whole; of a pavement what lies more than a hand's breadth inside of it)
                let gehweg = if k.profil.bord && !oben && a > k.ab[0] && b < lang - k.ab[1] { r[1] - 0.35 } else { 0.0 };
                for q in -4i32..=4 {
                    let geh = q.abs() == 4;
                    if geh && gehweg < 0.3 {
                        continue;
                    }
                    // (its lanes: beside parked cars; on a motorway beside what stands between its two ways)
                    let auto = k.art == wege::Art::Autobahn;
                    let ab = if geh { q.signum() as f32 * (r[0] + gehweg) } else if auto { q.signum() as f32 * (2.0 + (r[0] - 2.0) * q.abs() as f32 / 3.0) } else { let p = k.profil.parken.map(|p| if p > 0.0 { p + 0.25 } else { 0.0 }); let (a, b) = (-r[0] + p[1], r[0] - p[0]); 0.5 * (a + b) + 0.5 * (b - a) * q as f32 / 3.0 };
                    let (p, e) = (k.ort(a, ab), k.ort(b, ab));
                    let p = [(k.um.0 + p.0) as f64, (k.um.1 + p.1) as f64];
                    let e = [(k.um.0 + e.0) as f64, (k.um.1 + e.1) as f64];
                    let boden = munster::fern(Some(land), p[0], p[1]);
                    let y = |s: f32, x: [f64; 2]| { let y = k.hoehe(s) as f64; if y.is_nan() { munster::fern(Some(land), x[0], x[1]) + wege::HUB as f64 } else { y } };
                    let (y0, y1) = (y(a, p), y(b, e));
                    // ---- the ground over it
                    if !oben && let Some(st) = w.an(p[0] as f32, p[1] as f32) && !st.y.is_nan() {
                        if boden > (st.y + st.hoch) as f64 + 0.01 {
                            f.dazu(format!("der Boden kommt durch: {}", name()), [p[0], p[1], boden - (st.y + st.hoch) as f64]);
                        }
                    }
                    let kn = (nr(m[0]), nr(m[1]));
                    let q = da.entry(kn).or_insert_with(|| kachel(land, korb, kn.0, kn.1));
                    if q.v.is_empty() {
                        continue;
                    }
                    for h in [0.5, 1.2, 2.5] {
                        let (o, z) = (Vec3::new(p[0], y0 + h, p[1]), Vec3::new(e[0], y1 + h, e[1]));
                        let d = z - o;
                        let weit = d.length();
                        if weit < 0.05 {
                            continue;
                        }
                        strahlen += 1;
                        if let Some((t, _, was)) = q.strahl(o, d * (1.0 / weit), weit) {
                            let p = o + d * (t / weit);
                            // (what hangs from a bridge that was blown up, and lies there, belongs there)
                            if q.namen[was as usize].starts_with("Brücke") && korb.bruecken.iter().filter(|b| b.luecke.is_some()).any(|b| b.linie.windows(2).any(|w| landstrich::lot(p.x as f32, p.z as f32, w[0].0 .0, w[0].0 .1, w[1].0 .0, w[1].0 .1)[0] < 80.0)) {
                                break;
                            }
                            f.dazu(format!("{} auf {}: {}{}", if geh { "Gehweg" } else { "Fahrbahn" }, if oben { "Brücke von" } else { "Straße" }, name(), format!(", {}{}", q.namen[was as usize], if oben { format!(" quer {:.1}", ab / r[0]) } else { String::new() })), [p.x, p.z, h]);
                            break;
                        }
                    }
                }
            }
            if da.len() > 60 {
                da.clear();
            }
        }
        let mut a = alle.lock();
        a.0.vereint(f);
        a.1 += strahlen;
        a.2 += km;
    });
    // ---- the trunks: all of the land's
    let kacheln: Vec<(i32, i32)> = { let mut v: Vec<(i32, i32)> = w.kanten.iter().flat_map(|k| k.punkte.iter().map(move |p| (nr((k.um.0 + p.0) as f64), nr((k.um.1 + p.1) as f64)))).collect(); v.sort_unstable(); v.dedup(); v };
    let baeume = SpinLock::new((Funde::default(), 0u64));
    let _ = plat::parallel_for(kacheln.len().div_ceil(32), &|t, _| {
        let mut f = Funde::default();
        let mut n = 0;
        for &(i, k) in kacheln.iter().skip(32 * t).take(32) {
            let s = SEITE as f32;
            for t in l.staemme([i as f32 * s, k as f32 * s, (i + 1) as f32 * s, (k + 1) as f32 * s]) {
                n += 1;
                // (a hand's breadth over the edge of a forest road is none)
                if !wege::raeumen::baum_steht(w, t.x, t.z) && w.nah(t.x, t.z) < -0.1 && !land_boden::auf_karte(t.x as f64, t.z as f64) {
                    f.dazu(format!("{:?}", t.art), [t.x as f64, t.z as f64, w.nah(t.x, t.z) as f64]);
                }
            }
        }
        let mut a = baeume.lock();
        a.0.vereint(f);
        a.1 += n;
    });
    let a = alle.lock();
    let b = baeume.lock();
    c.note(&format!("{:.0} km Straßen und Wege, {:.1} Mio. Strahlen, {} Bäume in {} Kacheln an Straßen in {:.1} s", a.2, a.1 as f64 / 1e6, b.1, kacheln.len(), (plat::time_us() - t0) as f64 / 1e6));
    a.0.zeigen(c, "im Weg:");
    b.0.zeigen(c, "Baum im Weg:");
    // (a handful of rays among twenty millions: a bridge's end in a junction beside it, a boulder at a drive; before the net was one there were 85 000)
    c.check(a.0.zahl(|n| n.starts_with("Fahrbahn")) as u64 <= a.1 / 180_000, || format!("an {} Stellen steht ein Körper auf einer Fahrbahn", a.0.zahl(|n| n.starts_with("Fahrbahn"))));
    // (the loading ramps of storehouses at a quay reach over the pavement, in the picture too)
    c.check(a.0.zahl(|n| n.starts_with("Gehweg") && !n.ends_with(", Hafenspeicher")) as u64 <= a.1 / 500_000, || format!("an {} Stellen steht ein Körper auf einem Gehweg", a.0.zahl(|n| n.starts_with("Gehweg"))));
    c.check(a.0.zahl(|n| n.starts_with("der Boden")) as u64 <= a.1 / 300_000, || format!("an {} Stellen kommt der Boden durch eine Straße", a.0.zahl(|n| n.starts_with("der Boden"))));
    c.check(a.0.zahl(|n| n.starts_with("eine Stufe")) as u64 <= a.1 / 800_000, || format!("an {} Stellen hat eine Straße eine Stufe", a.0.zahl(|n| n.starts_with("eine Stufe"))));
    c.check(b.0 .0.is_empty(), || format!("{} Bäume stehen auf Wegen", b.0.zahl(|_| true)));
}

/// the picture's triangles about a place, as a body; which material each of them has
fn bild_bei(teile: &[([f64; 2], Stoff, &Netz)], m: [f64; 2], r: f64) -> Option<(TriMesh, Vec<Stoff>)> {
    let (mut p, mut ix, mut stoff): (Vec<[f32; 3]>, Vec<u32>, Vec<Stoff>) = Default::default();
    for (um, s, n) in teile {
        let (dx, dz) = ((um[0] - m[0]) as f32, (um[1] - m[1]) as f32);
        let r = r as f32;
        for t in n.3.chunks_exact(3) {
            let v = [t[0], t[1], t[2]].map(|i| { let q = n.0[i as usize]; [q[0] + dx, q[1], q[2] + dz] });
            let drin = |k: usize| v.iter().any(|q| q[k] > -r) && v.iter().any(|q| q[k] < r);
            if drin(0) && drin(2) {
                let o = p.len() as u32;
                p.extend(v);
                ix.extend([o, o + 1, o + 2]);
                stoff.push(*s);
            }
        }
    }
    TriMesh::new(&p, &ix).ok().map(|m| (m, stoff))
}

fn bilder(c: &mut Ctx, land: Land, korb: &Korb) {
    let l = land.0;
    let t0 = plat::time_us();
    let w = bild_land::Welt::neu(l);
    const WEIT: f64 = 22.0;
    // ---- squares of a kilometre: about the middles of places of each kind, at bridges, anywhere
    let mut km: Vec<(i32, i32)> = Vec::new();
    let mut hin = |x: f64, z: f64| { let q = (floor((x - bild_land::X0) / 1000.0) as i32, floor((z - bild_land::Z0) / 1000.0) as i32); if q.0 >= 0 && q.1 >= 0 && q.0 < w.nx && q.1 < w.nz && !km.contains(&q) { km.push(q) } };
    for (art, n, ab) in [(OrtArt::Grossstadt, 6usize, 900.0), (OrtArt::Stadt, 6, 350.0), (OrtArt::Dorf, 8, 0.0), (OrtArt::Weiler, 2, 0.0)] {
        let o: Vec<_> = l.orte.iter().filter(|o| o.art == art).collect();
        for i in 0..n {
            let q = o[(i * o.len() / n + 1) % o.len()];
            let (s, k) = sincos(1.7 * i as f64);
            hin(q.x as f64 + ab * s * (i % 3) as f64 * 0.5, q.z as f64 + ab * k * (i % 3) as f64 * 0.5);
        }
    }
    let b = l.bruecken();
    for i in 0..4 {
        let q = b[(i * b.len() / 4 + 3) % b.len()].linie[0].0;
        hin(q.0 as f64, q.1 as f64);
    }
    let alle: SpinLock<(Funde, Funde, u64)> = SpinLock::new(Default::default());
    let _ = plat::parallel_for(km.len(), &|n, _| {
        let (i, k) = km[n];
        let wege_ = bild_land::wege::proben(&w, i, k);
        let mut haeuser_ = haeuser::zellen::proben(&w, i, k);
        for (a, b) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, k + b))).filter(|q| *q != (i, k) && q.0 >= 0 && q.1 >= 0 && q.0 < w.nx && q.1 < w.nz) {
            haeuser_.push(haeuser::zellen::zaeune_proben(&w, a, b));
        }
        let teile: Vec<([f64; 2], Stoff, &Netz)> = wege_.iter().flat_map(|(um, v)| v.iter().map(|t| (*um, t.0, &t.2))).chain(haeuser_.iter().flat_map(|(um, v)| v.iter().map(|t| (*um, t.0, &t.1)))).collect();
        let e = w.ecke(i, k);
        let (mut ohne_bild, mut ohne_koerper) = (Funde::default(), Funde::default());
        let mut strahlen = 0;
        let wurf = |a: i64, b: u64| munster::wurf(a, (i * 200 + k) as i64, 0x3A1 + b);
        for probe in 0..14i64 {
            // (on a way of this square, or anywhere)
            let inhalt = &w.an(i, k).wege;
            let mut m = [e[0] + 60.0 + 880.0 * wurf(probe, 1), e[1] + 60.0 + 880.0 * wurf(probe, 2)];
            if probe % 4 != 0 && !inhalt.is_empty() {
                let (kn, q) = inhalt[(wurf(probe, 3) * inhalt.len() as f64) as usize % inhalt.len()];
                let ka = &l.wege.kanten[kn as usize];
                let p = ka.punkte[q as usize];
                m = [(ka.um.0 + p.0) as f64, (ka.um.1 + p.1) as f64];
            }
            if (m[0] - e[0]).min(m[1] - e[1]).min(e[0] + 1000.0 - m[0]).min(e[1] + 1000.0 - m[1]) < 34.0 || land_boden::auf_karte(m[0], m[1]) {
                continue;
            }
            let Some((netz, stoff)) = bild_bei(&teile, m, WEIT + 12.0) else { continue };
            let bild = Shape::mesh(netz);
            let biso = Iso::at(Vec3::new(m[0], 0.0, m[1]));
            let kacheln: Vec<Kachel> = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))).map(|(a, b)| kachel(land, korb, nr(m[0]) + a, nr(m[1]) + b)).collect();
            for ort in 0..5 {
                let o = [m[0] + 14.0 * (wurf(probe, 10 + ort) - 0.5), m[1] + 14.0 * (wurf(probe, 20 + ort) - 0.5)];
                if l.dach(o[0] as f32, o[1] as f32) > 0.0 || l.wasser.nass(o[0] as f32, o[1] as f32, 0.0) {
                    continue;
                }
                let boden = land_boden::fest(land, o[0], o[1]);
                for r in 0..24 {
                    for h in [0.7, 1.7] {
                        let (s, co) = sincos((r as f64 + wurf(probe, 30 + ort)) * core::f64::consts::TAU / 24.0);
                        let (a, d) = (Vec3::new(o[0], boden + h, o[1]), Vec3::new(s, 0.0, co));
                        strahlen += 1;
                        let koerper = kacheln.iter().filter_map(|q| q.strahl(a, d, WEIT).map(|t| (t, q))).min_by(|x, y| x.0 .0.total_cmp(&y.0 .0));
                        let mut v = Vec::new();
                        ray_all(&bild, &biso, a, d, WEIT + 6.0, &mut v);
                        // (the ground may come up before it)
                        let unter = |t: f64| (1..=8).any(|i| { let p = a + d * (t * i as f64 / 8.0); land_boden::fest(land, p.x, p.z) > p.y - 0.12 });
                        if let Some(((t, n, was), q)) = koerper && t > 0.3 {
                            let tol = 0.55 / n.dot(d).abs().max(0.16);
                            if !v.iter().any(|h| (h.t - t).abs() < tol) && !unter(t) {
                                let p = a + d * t;
                                ohne_bild.dazu(q.namen[was as usize].clone(), [p.x, p.z, h]);
                            }
                        }
                        // (the first wall in the picture)
                        if let Some(q) = v.iter().find(|q| q.normal.y.abs() < 0.5) && q.t < WEIT - 2.0 && q.t > 0.3 {
                            let tol = 0.75 / q.normal.dot(d).abs().max(0.16);
                            let da = koerper.is_some_and(|k| k.0 .0 < q.t + tol);
                            if !da && !unter(q.t) {
                                let p = a + d * q.t;
                                ohne_koerper.dazu(format!("{:?}", stoff[q.triangle as usize]), [p.x, p.z, h]);
                            }
                        }
                    }
                }
            }
        }
        let mut a = alle.lock();
        a.0.vereint(ohne_bild);
        a.1.vereint(ohne_koerper);
        a.2 += strahlen;
    });
    let a = alle.lock();
    c.note(&format!("{} Quadrate, {} Strahlen gegen Körper und Bild in {:.1} s", km.len(), a.2, (plat::time_us() - t0) as f64 / 1e6));
    a.0.zeigen(c, "Wand ohne Bild:");
    a.1.zeigen(c, "Bild ohne Wand:");
    // (cars and other things are no part of these meshes: t_land_haus.rs holds their models against their bodies; a bridge's rail is bars, its body a
    // wall as high: most rays pass between them)
    // (lorries and buses are cars as well: ../autos, not in that list)
    let dinge: Vec<String> = haeuser::modelle::DINGE.iter().chain(&[landstrich::typen::Dingart::Lastwagen, landstrich::typen::Dingart::Bus]).map(|d| format!("{d:?}")).collect();
    let teil = a.0.zahl(|n| !dinge.iter().any(|d| d == n) && !n.starts_with("Brücke") && !n.ends_with("(Ruine)")) as f64 / (a.2 as f64).max(1.0);
    // (a ruin's walls are whole to its body, the holes of its windows too: counted by themselves)
    let ruinen = a.0.zahl(|n| n.ends_with("(Ruine)")) as f64 / (a.2 as f64).max(1.0);
    c.check(ruinen < 0.001, || format!("{:.2} % der Strahlen treffen eine Ruine, wo man keine Wand sieht", 100.0 * ruinen));
    c.check(teil < 0.001, || format!("{:.2} % der Strahlen treffen eine Wand, die man nicht sieht", 100.0 * teil));
}

/// tiles of the painted ground at roads and junctions by chance, texel by texel against the net
fn gemalt(c: &mut Ctx, land: Land) {
    use bild_land::karte::malen::{malen, S_ASPHALT, S_BETON, S_ERDE, S_KIES, S_PFLASTER, S_RASEN};
    use wege::Streifen;
    let l = land.0;
    let w = bild_land::Welt::neu(l);
    let toene = bild_land::karte::probe::toene();
    let t0 = plat::time_us();
    const JE: f64 = 0.25;
    let seite = render3d::GROUND_TILE as f64 * JE;
    const ZAHL: usize = 900;
    // (on a carriageway: how many, how many are painted as something else; beside every way: how many, how many are painted as a road)
    let summe = SpinLock::new([0u64; 4]);
    let orte: SpinLock<Vec<([f64; 2], &'static str, u32)>> = SpinLock::new(Vec::new());
    let _ = plat::parallel_for(ZAHL, &|n, _| {
        let wurf = |k: i32| landstrich::noise::hash2(n as i32, k, 0x6E3A) as usize;
        let m = if n % 2 == 0 {
            let k = &l.wege.knoten[wurf(0) % l.wege.knoten.len()];
            (k.um.0 + k.p.0, k.um.1 + k.p.1)
        } else {
            let k = &l.wege.kanten[wurf(1) % l.wege.kanten.len()];
            let p = k.punkte[wurf(2) % k.punkte.len()];
            (k.um.0 + p.0, k.um.1 + p.1)
        };
        if !land_boden::im_land(m.0 as f64, m.1 as f64, 200.0) || land_boden::auf_karte(m.0 as f64, m.1 as f64) {
            return;
        }
        let kachel = [floor(m.0 as f64 / seite) as i64, floor(m.1 as f64 / seite) as i64];
        let b = malen(&w, &toene, JE, kachel);
        let mut z = [0u64; 4];
        let seiten = render3d::GROUND_KINDS;
        let (mut wo, mut wo2) = ([0.0; 2], [0.0; 2]);
        for i in 0..seiten * seiten {
            let p = [kachel[0] as f64 * seite + ((i % seiten) as f64 * 2.0 + 1.5) * JE, kachel[1] as f64 * seite + ((i / seiten) as f64 * 2.0 + 1.5) * JE];
            let (x, y) = (p[0] as f32, p[1] as f32);
            let hart = matches!(b.was[i][0], S_ASPHALT | S_PFLASTER | S_BETON | S_KIES | S_ERDE);
            match l.wege.an(x, y) {
                Some(s) if matches!(s.was, Streifen::Fahrbahn | Streifen::Parken) && s.rand < -0.6 && s.hoch == 0.0 && s.art != wege::Art::Feldweg && s.art != wege::Art::Waldweg => {
                    z[0] += 1;
                    // (the green in its middle is grass)
                    if !hart && b.was[i][0] != S_RASEN {
                        z[1] += 1;
                        wo = p;
                    }
                }
                None if l.wege.nah(x, y) > 1.0 && b.was[i][0] == S_ASPHALT && !l.orte.iter().any(|o| { let (a, c) = (o.x - x, o.z - y); a * a + c * c < (o.radius + 300.0) * (o.radius + 300.0) }) => {
                    z[3] += 1;
                    wo2 = p;
                }
                None => z[2] += 1,
                _ => {}
            }
        }
        for (s, z) in summe.lock().iter_mut().zip(z) {
            *s += z;
        }
        if z[1] > 0 {
            orte.lock().push((wo, "Fahrbahn nicht gemalt", z[1] as u32));
        }
        if z[3] > 0 {
            orte.lock().push((wo2, "Straße gemalt, wo keine ist", z[3] as u32));
        }
    });
    let z = *summe.lock();
    let mut orte = core::mem::take(&mut *orte.lock());
    orte.sort_unstable_by_key(|o| core::cmp::Reverse(o.2));
    c.note(&format!("die gemalte Karte gegen das Netz: {} Texel auf Fahrbahnen, {} davon anders gemalt; {} daneben, {} davon als Straße, in {:.1} s", z[0], z[1], z[2], z[3], (plat::time_us() - t0) as f64 / 1e6));
    for o in orte.iter().take(12) {
        c.note(&format!("  {}: {} Texel bei {:.0}, {:.0}", o.1, o.2, o.0[0], o.0[1]));
    }
    c.check(z[0] > 100_000 && z[1] * 200 < z[0] && z[3] * 500 < z[2].max(1), || format!("die gemalte Karte und das Netz liegen nicht aufeinander: {z:?}"));
}

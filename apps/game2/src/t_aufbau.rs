// t_aufbau -- (the region) game2 --test landstrich --teil aufbau: its buildings taken apart into sheets (landstrich::aufbau)
//
//   run     every building of the land, by several threads: the same twice, within the bound of tiles, walls look out and floors up, a floor's and a roof's
//           edge lies on something, made up damage grows with what one asks for
//   bild    the sheets of some buildings of every kind against the picture's near mesh: where a tile of a wall or a roof is, the picture has a surface within
//           15 cm, where a pane is, the picture's wall is open or has its window right before it
//   raeume  a man walks through many of them (t_gehen): every room there is he gets to, every kind that is not solid has a door and a room
//   netze   (--teil netze alone) a sum over the picture's meshes of every building in all its stages, for a change that must not change them: `--summen FILE`
//           writes one for each building, or, where that file is there already, says which ones are others now

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use landstrich::aufbau::{self, Aufbau, Fuell, Rolle, Stand, ZUVIEL};
use landstrich::Landstrich;

use crate::Ctx;

/// what is wrong with one
fn falsch(b: &landstrich::typen::Bestand, nr: usize, a: &Aufbau) -> Option<String> {
    let h = &b.haeuser[nr];
    if a.fuell.len() > ZUVIEL {
        return Some(format!("{} Kacheln", a.fuell.len()));
    }
    if a.tafeln.windows(2).any(|w| w[0].erste as usize + w[0].nu() * w[0].nv() != w[1].erste as usize) {
        return Some(String::from("Lücken zwischen den Tafeln"));
    }
    for t in &a.tafeln {
        let n = t.aussen();
        let wing = &b.teile(h)[t.trakt as usize];
        let (lx, ly) = (a.linien_x(t), a.linien_y(t));
        if lx.windows(2).chain(ly.windows(2)).any(|w| w[1] - w[0] < 0.05) {
            return Some(format!("{:?}: eine Kachel ist schmaler als 5 cm", t.rolle));
        }
        let m = t.ort(0.5 * lx[lx.len() - 1], 0.5 * ly[ly.len() - 1], 0.0);
        let hin = match t.rolle {
            Rolle::Aussen => n[0] * (m[0] - wing.x) + n[2] * (m[2] - wing.z),
            // (an onion's lower half looks down a little: out, not in)
            Rolle::Decke | Rolle::Dach => n[1].max(n[0] * (m[0] - wing.x) + n[2] * (m[2] - wing.z)),
            _ => 1.0,
        };
        if hin <= 0.0 {
            return Some(format!("{:?} sieht nach innen", t.rolle));
        }
    }
    // (what no wall carries at all falls at the first hit)
    let haengt = a.tafeln.iter().filter(|t| matches!(t.rolle, Rolle::Decke | Rolle::Dach | Rolle::Kamin)).filter(|t| {
        let (von, bis) = (t.erste, t.erste + (t.nu() * t.nv()) as u32);
        (von..bis).any(|k| a.fuell[k as usize] != Fuell::Leer) && !a.stuetzen.iter().any(|s| (von..bis).contains(&s[0]))
    }).count();
    (haengt > 0).then(|| format!("{haengt} Decken oder Dächer liegen auf nichts"))
}

pub fn run(c: &mut Ctx, l: &'static Landstrich) {
    let zahl: Vec<AtomicU64> = (0..8).map(|_| AtomicU64::new(0)).collect();
    let orte: Vec<usize> = (0..l.orte.len()).filter(|o| !l.orte[*o].bestand.haeuser.is_empty()).collect();
    let funde = rt::sync::SpinLock::new(Vec::new());
    crate::app::mit_werk(&|_, _| {}, |werk| {
        (werk.viele)(orte.len(), &|n| {
            let ort = &l.orte[orte[n]];
            let b = &ort.bestand;
            for nr in 0..b.haeuser.len() {
                let a = aufbau::aufbau(b, nr);
                zahl[0].fetch_add(1, Relaxed);
                zahl[1].fetch_add(a.tafeln.len() as u64, Relaxed);
                zahl[2].fetch_add(a.fuell.len() as u64, Relaxed);
                zahl[3].fetch_max(a.fuell.len() as u64, Relaxed);
                zahl[4].fetch_add(a.fuell.iter().filter(|f| **f == Fuell::Scheibe).count() as u64, Relaxed);
                let mut was = falsch(b, nr, &a);
                if nr % 41 == 0 && was.is_none() {
                    let q = aufbau::aufbau(b, nr);
                    let weg = |w: f32| { let s = aufbau::probe_schaden(&a, 7, w); (0..a.fuell.len()).filter(|n| aufbau::lies(&s, *n) == Stand::Weg).count() };
                    // (the boxes cover the tiles that stand, to the last)
                    let stand = aufbau::probe_schaden(&a, 7, 0.4);
                    let voll: f32 = a.tafeln.iter().flat_map(|t| (0..t.nv()).flat_map(move |j| (0..t.nu()).map(move |i| (t, i, j)))).filter(|(t, i, j)| a.fuell[t.nr(*i, *j)] == Fuell::Stoff && aufbau::lies(&stand, t.nr(*i, *j)) != Stand::Weg).map(|(t, i, j)| a.flaeche(t, i, j)).sum();
                    let k = aufbau::kaesten(&a, &stand, &|_| false);
                    let flach: f32 = k.iter().map(|k| 4.0 * k.halb[0] * k.halb[1]).sum();
                    zahl[6].fetch_add(k.len() as u64, Relaxed);
                    zahl[7].fetch_add(1, Relaxed);
                    if (flach - voll).abs() > 0.002 * voll + 0.1 {
                        was = Some(format!("Kästen decken {flach:.1} von {voll:.1} m²"));
                    } else if q.fuell != a.fuell || q.linien != a.linien || q.stuetzen != a.stuetzen {
                        was = Some(String::from("zweimal nicht gleich"));
                    } else if weg(0.0) != 0 || weg(0.3) > weg(0.8) {
                        was = Some(format!("Probeschaden {} {} {}", weg(0.0), weg(0.3), weg(0.8)));
                    }
                }
                if let Some(w) = was {
                    zahl[5].fetch_add(1, Relaxed);
                    let h = &b.haeuser[nr];
                    let mut f = funde.lock();
                    if f.len() < 400 {
                        f.push(format!("{:?} in {} bei {:.0}, {:.0}: {w}", h.art, orte[n], ort.x + h.x, ort.z + h.z));
                    }
                }
            }
        });
    });
    let z = |i: usize| zahl[i].load(Relaxed);
    c.note(&format!("{} Häuser: {:.1} Tafeln, {:.0} Kacheln im Mittel, höchstens {}; {:.0} Scheiben; {:.0} Kästen je beschädigtem", z(0), z(1) as f64 / z(0) as f64, z(2) as f64 / z(0) as f64, z(3), z(4) as f64 / z(0) as f64, z(6) as f64 / z(7).max(1) as f64));
    let mut f = core::mem::take(&mut *funde.lock());
    f.sort();
    for s in f.iter().step_by(f.len() / 12 + 1) {
        c.note(&format!("  {s}"));
    }
    c.check(z(0) > 50_000 && z(5) == 0, || format!("{} von {} Häusern falsch zerlegt", z(5), z(0)));
}

/// triangles by the cells of a metre they reach into
struct Netz {
    p: Vec<[[f32; 3]; 3]>,
    zellen: BTreeMap<[i32; 3], Vec<u32>>,
}

impl Netz {
    fn neu(p: Vec<[[f32; 3]; 3]>) -> Netz {
        let mut zellen: BTreeMap<[i32; 3], Vec<u32>> = BTreeMap::new();
        for (n, d) in p.iter().enumerate() {
            let von = [0, 1, 2].map(|k| (d.iter().map(|q| q[k]).fold(f32::MAX, f32::min) - 0.3).floor_() as i32);
            let bis = [0, 1, 2].map(|k| (d.iter().map(|q| q[k]).fold(f32::MIN, f32::max) + 0.3).floor_() as i32);
            for x in von[0]..=bis[0] {
                for y in von[1]..=bis[1] {
                    for z in von[2]..=bis[2] {
                        zellen.entry([x, y, z]).or_default().push(n as u32);
                    }
                }
            }
        }
        Netz { p, zellen }
    }

    /// does a surface cut the line from p over d
    fn trifft(&self, p: [f32; 3], d: [f32; 3]) -> bool {
        let kreuz = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let punkt = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let minus = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let m = [0, 1, 2].map(|k| p[k] + 0.5 * d[k]);
        let hier = m.map(|x| x.floor_() as i32);
        self.zellen.get(&hier).is_some_and(|v| v.iter().any(|n| {
            let t = &self.p[*n as usize];
            let (e1, e2) = (minus(t[1], t[0]), minus(t[2], t[0]));
            let h = kreuz(d, e2);
            let a = punkt(e1, h);
            if a.abs() < 1e-7 {
                return false;
            }
            let s = minus(p, t[0]);
            let u = punkt(s, h) / a;
            let q = kreuz(s, e1);
            let (v, w) = (punkt(d, q) / a, punkt(e2, q) / a);
            u >= -1e-3 && v >= -1e-3 && u + v <= 1.001 && (0.0..=1.0).contains(&w)
        }))
    }
}

trait Boden {
    fn floor_(self) -> f32;
}
impl Boden for f32 {
    fn floor_(self) -> f32 {
        let i = self as i32 as f32;
        if i > self { i - 1.0 } else { i }
    }
}

/// so many buildings of a kind are held against their picture
const JE_ART: usize = 30;

pub fn bild(c: &mut Ctx, l: &'static Landstrich) {
    use crate::bild_land::haeuser::{self, form::Bauplatz, Stufe};
    use landstrich::aufbau::tafeln::{gestalt, Gestalt};
    let w = crate::bild_land::Welt::neu(l);
    // ---- both have the same floors (Bestand::lage, Ortsbild)
    let anders = l.orte.iter().zip(&w.ortsbild).flat_map(|(o, q)| (0..o.bestand.haeuser.len()).map(move |n| (o, q, n))).filter(|(o, q, n)| [o.bestand.lage.null(*n), o.bestand.lage.tief(*n)] != q.null[*n]).count();
    c.check(anders == 0, || format!("{anders} Häuser stehen im Aufbau auf einer anderen Höhe als im Bild"));
    // ---- some of every kind, over all of the land
    let mut arten: BTreeMap<landstrich::typen::Hausart, Vec<(usize, usize)>> = BTreeMap::new();
    for (o, ort) in l.orte.iter().enumerate() {
        for (n, h) in ort.bestand.haeuser.iter().enumerate() {
            arten.entry(h.art).or_default().push((o, n));
        }
    }
    let wahl: Vec<(usize, usize)> = arten.values().flat_map(|v| { let k = v.len().min(JE_ART); (0..k).map(move |i| v[(2 * i + 1) * v.len() / (2 * k)]) }).collect();
    // (a kind, what a wing is taken apart as, wall, pane or roof -> tiles, those the picture does not have, the worst building)
    type Werte = BTreeMap<String, (u32, u32, u32, String)>;
    let werte: rt::sync::SpinLock<Werte> = rt::sync::SpinLock::new(BTreeMap::new());
    let _ = plat::parallel_for(wahl.len(), &|k, _| {
        let (o, nr) = wahl[k];
        let ort = &l.orte[o];
        let (b, h) = (&ort.bestand, &ort.bestand.haeuser[nr]);
        let mut bp = Bauplatz::neu([(ort.x + h.x) as f64, (ort.z + h.z) as f64]);
        haeuser::haus(&w, &mut bp, o, nr, Stufe::Nah);
        let null = b.lage.null(nr);
        // (into the place's metres, over the floor)
        let um = [(bp.um[0] - ort.x as f64) as f32, (bp.um[1] - ort.z as f64) as f32];
        let mut p = Vec::new();
        for (_, m) in &bp.teile {
            for d in m.3.chunks_exact(3) {
                p.push([0, 1, 2].map(|i| { let q = m.0[d[i] as usize]; [q[0] + um[0], q[1] - null, q[2] + um[1]] }));
            }
        }
        let netz = Netz::neu(p);
        let a = aufbau::huelle(b, nr);
        let teile = b.teile(h);
        let mut hier: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        // (posts, a tower's floors nobody sees from outside)
        for t in a.tafeln.iter().filter(|t| matches!(t.rolle, Rolle::Aussen | Rolle::Dach | Rolle::Kamin)) {
            let n = t.aussen();
            let g = gestalt(h, teile, t.trakt as usize);
            for j in 0..t.nv() {
                for i in 0..t.nu() {
                    let f = a.fuell[t.nr(i, j)];
                    if f == Fuell::Leer {
                        continue;
                    }
                    let m = a.mitte(t, i, j);
                    let p = t.ort(m[0], m[1], -0.15);
                    // (what stands right before a wall hides it: the picture leaves it out)
                    if t.rolle == Rolle::Aussen && aufbau::lage::davor(b, nr, t.trakt as usize, p[0] + 0.13 * n[0], p[2] + 0.13 * n[2]) > null + p[1] - 0.3 {
                        continue;
                    }
                    // (a window lies up to 32 cm back, in a loggia over a metre)
                    let weit = match f { Fuell::Stoff => 0.30, Fuell::Scheibe => 1.4, _ => 0.60 };
                    let da = netz.trifft(p, n.map(|x| -x * weit));
                    let was = match (t.rolle, f) { (_, Fuell::Scheibe) => "Scheibe", (_, Fuell::Tuer | Fuell::Tor) => "Tür", (Rolle::Aussen, _) => "Wand", (Rolle::Dach, _) => "Dach", _ => "Rest" };
                    let g = if let Gestalt::Rohbau(_) = g { String::from("Rohbau") } else { format!("{g:?}") };
                    let e = hier.entry(format!("{:?} {g} {was}", h.art)).or_default();
                    e.0 += 1;
                    e.1 += u32::from(!da);
                }
            }
        }
        let mut w = werte.lock();
        for (k, (n, x)) in hier {
            let e = w.entry(k).or_default();
            (e.0, e.1) = (e.0 + n, e.1 + x);
            if x > e.2 {
                (e.2, e.3) = (x, format!("{o}/{nr}"));
            }
        }
    });
    let w = core::mem::take(&mut *werte.lock());
    let (alle, falsch) = w.values().fold((0u64, 0u64), |s, v| (s.0 + v.0 as u64, s.1 + v.1 as u64));
    c.note(&format!("{} Häuser gegen ihr Bild gehalten: {alle} Kacheln, {:.2} % ohne Fläche des Bildes in 15 cm", wahl.len(), 100.0 * falsch as f64 / alle.max(1) as f64));
    let mut v: Vec<_> = w.iter().filter(|(_, v)| v.1 as f32 > 0.02 * v.0 as f32 && v.1 > 8).collect();
    v.sort_by_key(|(_, v)| core::cmp::Reverse(v.1 as u64 * 1000 / v.0 as u64));
    for (k, v) in v.iter().take(crate::arg("--zeig").and_then(|s| s.parse().ok()).unwrap_or(14)) {
        c.note(&format!("  {k}: {} von {} ({:.0} %), am meisten bei {}", v.1, v.0, 100.0 * v.1 as f32 / v.0 as f32, v.3));
    }
    c.check(falsch * 100 < alle, || format!("{falsch} von {alle} Kacheln liegen nicht am Bild"));
}

/// so many of a kind are walked through
const GAENGE: usize = 120;

pub fn raeume(c: &mut Ctx, l: &'static Landstrich) {
    use landstrich::aufbau::raeume::{zweck, Zweck};
    use landstrich::aufbau::tafeln::Gestalt;
    let mut arten: BTreeMap<landstrich::typen::Hausart, Vec<(usize, usize)>> = BTreeMap::new();
    for (o, ort) in l.orte.iter().enumerate() {
        for (n, h) in ort.bestand.haeuser.iter().enumerate() {
            arten.entry(h.art).or_default().push((o, n));
        }
    }
    let wahl: Vec<(usize, usize)> = arten.values().flat_map(|v| { let k = v.len().min(GAENGE); (0..k).map(move |i| v[(2 * i + 1) * v.len() / (2 * k)]) }).collect();
    // (a kind -> buildings, without a way in, rooms, those he does not get to, those he hardly gets into, buildings with a window before an inner wall, those
    // with another building before every door, where)
    type Werte = BTreeMap<String, ([usize; 7], String)>;
    let werte: rt::sync::SpinLock<Werte> = rt::sync::SpinLock::new(BTreeMap::new());
    let _ = plat::parallel_for(wahl.len(), &|k, _| {
        let (o, nr) = wahl[k];
        let b = &l.orte[o].bestand;
        let h = &b.haeuser[nr];
        let a = aufbau::aufbau(b, nr);
        let g = crate::t_gehen::gehen(&a, b.teile(h), true);
        // (ruins, shells, what is open by itself, what is as narrow as a wall have no rooms)
        let fest = b.teile(h).iter().all(|t| t.breit.min(t.tief) < 1.9 || t.ab > 0.05) || (0..b.teile(h).len()).any(|i| matches!(aufbau::tafeln::gestalt(h, b.teile(h), i), Gestalt::Ruine | Gestalt::Rohbau(_)));
        let zu = !fest && !matches!(zweck(h.art), Zweck::Voll | Zweck::Offen) && (a.raeume.is_empty() || g.tueren == 0 && !a.tueren.is_empty());
        let null = b.lage.null(nr);
        let aussen: Vec<bool> = a.tueren.iter().filter_map(|t| {
            let s = &a.tafeln[t.tafel as usize];
            let (lx, ly) = (a.linien_x(s), a.linien_y(s));
            let (p, q) = (s.ort(0.5 * (lx[t.i.0 as usize] + lx[t.i.1 as usize]), ly[t.j.0 as usize], 0.0), s.aussen());
            (s.rolle == aufbau::Rolle::Aussen && s.v[1] > 0.99).then(|| [0.35f32, 0.7, 1.05].iter().all(|w| aufbau::lage::davor(b, nr, s.trakt as usize, p[0] + w * q[0], p[2] + w * q[2]) < null + p[1] + 0.6))
        }).collect();
        let hinten = !aussen.is_empty() && !aussen.contains(&true);
        let hier = [1, usize::from(zu), g.raeume.len(), g.raeume.iter().filter(|r| !r.0).count(), g.raeume.iter().filter(|r| r.0 && r.2 < 0.5 * r.1).count(), usize::from(g.verbaut > 0), usize::from(hinten)];
        let mut w = werte.lock();
        let e = w.entry(format!("{:?}", h.art)).or_default();
        for (a, b) in e.0.iter_mut().zip(hier) {
            *a += b;
        }
        if hier[1] + hier[3] + hier[6] > 0 {
            e.1 = format!("{o}/{nr}");
        }
    });
    let w = core::mem::take(&mut *werte.lock());
    let s = w.values().fold([0usize; 7], |mut s, v| { s.iter_mut().zip(v.0).for_each(|(a, b)| *a += b); s });
    c.note(&format!("durch {} Häuser gegangen: {} ohne Weg hinein; {} Räume, {} nicht erreicht, {} fast verstellt; {} mit einem Fenster vor einer Innenwand; bei {} steht vor jeder Tür ein anderes Haus", s[0], s[1], s[2], s[3], s[4], s[5], s[6]));
    for (k, v) in w.iter().filter(|(_, v)| v.0[1] + v.0[3] + v.0[6] > 0) {
        c.note(&format!("  {k}: {} von {} ohne Weg hinein, {} von {} Räumen nicht erreicht, {} verstellt, zuletzt {}", v.0[1], v.0[0], v.0[3], v.0[2], v.0[6], v.1));
    }
    c.check(s[6] * 200 < s[0], || format!("vor allen Türen von {} Häusern stehen andere", s[6]));
    c.check(s[1] * 200 < s[0] && s[3] * 1000 < s[2] && s[4] * 500 < s[2], || format!("{} Häuser ohne Weg hinein, {} Räume nicht erreicht, {} verstellt", s[1], s[3], s[4]));
}

/// the picture's meshes of every building as sums, the same before a change and after it
pub fn netze(c: &mut Ctx, l: &'static Landstrich) {
    use crate::bild_land::haeuser::{self, form::Bauplatz, zellen, Stufe};
    let w = crate::bild_land::Welt::neu(l);
    let summen: Vec<rt::sync::SpinLock<Vec<u64>>> = l.orte.iter().map(|_| rt::sync::SpinLock::new(Vec::new())).collect();
    let _ = plat::parallel_for(l.orte.len(), &|o, _| {
        let ort = &l.orte[o];
        *summen[o].lock() = (0..ort.bestand.haeuser.len()).map(|nr| {
            let h = &ort.bestand.haeuser[nr];
            let mut s = 0xcbf2_9ce4_8422_2325u64;
            let mut dazu = |v: u32| s = (s ^ v as u64).wrapping_mul(0x0100_0000_01b3);
            for (k, stufe) in [Stufe::Nah, Stufe::Mittel, Stufe::Weit, Stufe::Fern].into_iter().enumerate() {
                let mut bp = Bauplatz::sparsam([(ort.x + h.x) as f64, (ort.z + h.z) as f64], if k == 0 { zellen::KLEIN[0] } else { zellen::KLEIN[1] });
                haeuser::haus(&w, &mut bp, o, nr, stufe);
                for (stoff, m) in &bp.teile {
                    dazu((stoff.0 as u32) << 16 | stoff.1 as u32);
                    m.0.iter().chain(&m.1).flatten().chain(m.2.iter().flatten()).for_each(|v| dazu(v.to_bits()));
                    m.3.iter().for_each(|i| dazu(*i));
                }
            }
            s
        }).collect();
    });
    let alle: Vec<Vec<u64>> = summen.iter().map(|s| core::mem::take(&mut *s.lock())).collect();
    let summe = alle.iter().flatten().fold(0u64, |s, v| s.rotate_left(7) ^ *v);
    let zahl: usize = alle.iter().map(|v| v.len()).sum();
    c.note(&format!("{zahl} Häuser in vier Stufen, Summe ihrer Netze {summe:016x}"));
    let Some(datei) = crate::arg("--summen") else { return };
    let text: String = alle.iter().enumerate().flat_map(|(o, v)| v.iter().enumerate().map(move |(n, s)| format!("{o} {n} {s:016x}\n"))).collect();
    let Some(alt) = plat::read_file(&datei).and_then(|b| String::from_utf8(b).ok()) else {
        c.check(plat::write_file(&datei, text.as_bytes()), || format!("{datei} lässt sich nicht schreiben"));
        return;
    };
    let anders: Vec<&str> = text.lines().zip(alt.lines()).filter(|(a, b)| a != b).map(|q| q.0).collect();
    for z in anders.iter().take(12) {
        let mut q = z.split(' ').filter_map(|v| v.parse::<usize>().ok());
        if let (Some(o), Some(n)) = (q.next(), q.next()) {
            let (ort, h) = (&l.orte[o], &l.orte[o].bestand.haeuser[n]);
            c.note(&format!("  {:?} {o}/{n} bei {:.0}, {:.0} ist ein anderes", h.art, ort.x + h.x, ort.z + h.z));
        }
    }
    c.check(anders.is_empty() && text.len() == alt.len(), || format!("die Netze von {} der {zahl} Häuser sind andere als in {datei}", anders.len()));
}

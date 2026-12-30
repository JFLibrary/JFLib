// t_betreten -- (the region) into its buildings: game2 --test landstrich --teil betreten (all of it), or one part of it
//
//   hinein      a figure with its physics walks into three buildings of every kind: from outside through a door it opens, to every room on every storey, out
//               again; a few seconds later the building is a hull as before, no body is left over
//   taste       the player with his keys: the hint at a door, E, the camera in a low room, E again
//   zweihundert one building after another: no more bodies, no more buildings in work than at the beginning
//   hallen      vehicles in their halls (t_hallen.rs)
//   strassen    a run through the densest city's streets: what a tick costs with and without buildings that open up

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::betreten::{self, Gast};
use game2_core::flugplatz::Land;
use game2_core::land_boden::{auf_karte, fest, Bedarf, Korb, LandBoden};
use game2_core::munster::Gelaende;
use game2_core::panzer::IM_WEG;
use game2_core::spiel::{figur_params, DT, KOPF};
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::werk::hausgrund;
use game2_core::zerstoerung::HausNr;
use landstrich::aufbau::{self, Aufbau, Rolle};
use landstrich::typen::Hausart;
use physics::math::sqrt;
use physics::{CharacterController, CharacterInput, CharacterState, Filter, Simulation, Vec3};

use crate::t_gehen::{karte, karte_mit, Karte};
use crate::t_land_boden::stueck;
use crate::Ctx;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, teil: Option<&str>) {
    let (Some(land), Some(korb)) = (g.land, g.land_korb.clone()) else { return };
    let mut teil = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if stueck(teil, "betreten", n) {
            let t0 = plat::time_us();
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
            c.note(&format!("({n}: {:.1} s)", (plat::time_us() - t0) as f64 / 1e6));
        }
    };
    teil("hinein", &mut |c| hinein(c, land, &korb));
    teil("zweihundert", &mut |c| zweihundert(c, land, &korb));
    teil("taste", &mut |c| taste(c, g, land));
    teil("strassen", &mut |c| strassen(c, land, &korb));
    teil("tordecken", &mut |c| crate::t_hallen::decken(c, land));
    teil("hallen", &mut |c| crate::t_hallen::run(c, g, land));
}

/// a figure in a region with nothing else in it
pub struct Mann {
    pub b: LandBoden,
    pub sim: Simulation,
    pub ctl: CharacterController,
    pub f: CharacterState,
    pub takte: u32,
    /// (--haus) his last ticks: where he was, where he wanted to go, what he touched
    pub spur: Vec<String>,
}

impl Mann {
    pub fn neu(land: Land, korb: &Arc<Korb>, ort: Vec3) -> Mann {
        Mann { b: LandBoden::neu(land, korb.clone()), sim: Simulation::new(), ctl: CharacterController::new(figur_params()), f: CharacterState::new(ort), takte: 0, spur: Vec::new() }
    }

    pub fn tick(&mut self, wish: Vec3, rennt: bool) {
        let v = [Bedarf { ort: self.f.position, weg: self.f.velocity * 2.0, weit: 20.0, eng: 8.0 }];
        self.b.betreten.gaeste = alloc::vec![Gast { ort: self.f.position, v: self.f.velocity, halb: [0.28, 0.28], zu_fuss: true }];
        self.b.tick(&mut self.sim, &v);
        let ein = CharacterInput { wish, run: rennt, jump: false, crouch: false };
        let (f, ev) = self.ctl.step(&self.f, self.sim.world(), &Filter::mask(IM_WEG), &ein, DT);
        self.f = f;
        self.sim.step(DT);
        self.takte += 1;
        if crate::arg("--haus").is_some() {
            if self.spur.len() > 7 {
                self.spur.remove(0);
            }
            self.spur.push(format!("[{:.3} {:.3} {:.3}] will {:.2} {:.2}, v {:.2?}, steht {} auf {:.2?}, stößt an {:?}{}{}", f.position.x, f.position.y, f.position.z, wish.x, wish.z, f.velocity.to_array(), f.grounded, f.ground_normal.to_array(), ev.walls().map(|w| format!("{:.2?}@{:.2} {:?}", w.normal.to_array(), w.point.y - f.position.y, self.b.kloetze_bei(&self.sim, (0, 0), w.point, 0.03))).collect::<Vec<_>>(), if ev.hit_ceiling { ", den Kopf" } else { "" }, if ev.pushed_out > 0.0 { ", geschoben" } else { "" }));
        }
    }

    /// E, if a door before him is shut
    pub fn oeffnen(&mut self, hin: Vec3) -> bool {
        let kopf = self.f.position + Vec3::new(0.0, KOPF, 0.0);
        let zu = self.b.haustuer(&self.sim, kopf, hin, false).is_some_and(|t| t.0.ends_with("öffnen"));
        zu && self.b.haustuer(&self.sim, kopf, hin, true).is_some()
    }

    /// what of a building is close to him, on the way he wants to go
    fn um(&self, nr: HausNr, hin: Vec3) -> Vec<String> {
        let l = sqrt(hin.x * hin.x + hin.z * hin.z).max(1e-6);
        let p = self.f.position + Vec3::new(0.12 * hin.x / l, 0.0, 0.12 * hin.z / l);
        let mut v: Vec<String> = [0.2, 0.45, 1.0, 1.65].iter().flat_map(|y| self.b.kloetze_bei(&self.sim, nr, p + Vec3::new(0.0, *y, 0.0), 0.27)).collect();
        v.sort();
        v.dedup_by(|a, b| a.split(" bei").next() == b.split(" bei").next());
        v
    }

    /// straight to a place, doors opened on the way -> did he get there
    pub fn zu(&mut self, ziel: Vec3, nah: f64) -> bool {
        let mut best = f64::MAX;
        let mut steht = 0;
        for _ in 0..60 * 20 {
            let d = ziel - self.f.position;
            let l = sqrt(d.x * d.x + d.z * d.z);
            if l < nah {
                return true;
            }
            let w = Vec3::new(d.x / l, 0.0, d.z / l);
            // (round what stands there: half to the right, half to the left)
            let q = match steht / 30 { 0 => 0.0, 1 => 1.0, _ => -1.0 };
            self.tick(Vec3::new(w.x - q * w.z, 0.0, w.z + q * w.x) * (1.0 / sqrt(1.0 + q * q)), true);
            if l < best - 0.02 {
                (best, steht) = (l, 0);
            } else {
                steht += 1;
                if steht % 12 == 6 {
                    self.oeffnen(w);
                }
                if steht > 130 {
                    return false;
                }
            }
        }
        false
    }

    /// along a way on the building's grid
    fn folgen(&mut self, k: &Karte, weg: &[[f32; 3]], null: Vec3) -> bool {
        let mut i = 0;
        let mut steht = 0;
        while i + 1 < weg.len() {
            let p = self.f.position - null;
            let p = [p.x as f32, p.y as f32, p.z as f32];
            // (where he is on it: the nearest of the next places)
            let weit = |q: &[f32; 3]| { let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]]; d[0] * d[0] + d[2] * d[2] + 0.3 * d[1] * d[1] };
            let bis = (i + 14).min(weg.len());
            let nah = (i..bis).min_by(|a, b| weit(&weg[*a]).total_cmp(&weit(&weg[*b]))).unwrap_or(i);
            if nah > i {
                (i, steht) = (nah, 0);
            } else {
                steht += 1;
            }
            if i + 1 >= weg.len() || weit(&weg[weg.len() - 1]) < 0.02 {
                break;
            }
            // (pushed aside, fallen: another way from there)
            if weit(&weg[i]) > 0.5 {
                return false;
            }
            // (the farthest place he sees straight before him; pressed into a corner he goes for the next one)
            let vor = if steht > 25 { 2 } else { 9 };
            let ziel = (i + 1..(i + 1 + vor).min(weg.len())).rev().find(|j| k.gerade(p, weg[*j])).unwrap_or((i + 1).min(weg.len() - 1));
            // (caught at an edge, slipping off a flight's side: a little to the right, to the left; a stride back, then on)
            let ziel = if (56..68).contains(&(steht % 70)) { i.saturating_sub(5) } else { ziel };
            let z = null + Vec3::new(weg[ziel][0] as f64, weg[ziel][1] as f64, weg[ziel][2] as f64);
            let d = z - self.f.position;
            let l = sqrt(d.x * d.x + d.z * d.z).max(1e-6);
            if steht > 3 && crate::flag("--spur") {
                crate::out(&format!("    {i} von {}, steht {steht}: {p:.2?}, da {:.2?}, nach {ziel} {:.2?}; {:?}\n", weg.len(), weg[i], weg[ziel], self.b.haustuer(&self.sim, self.f.position + Vec3::new(0.0, 1.6, 0.0), d * (1.0 / l), false)));
            }
            let w = Vec3::new(d.x / l, 0.0, d.z / l);
            let q = match steht / 14 { 2 | 6 => 0.8, 3 | 7 => -0.8, _ => 0.0 };
            self.tick(Vec3::new(w.x - q * w.z, 0.0, w.z + q * w.x) * ((l / 0.12).min(1.0) / sqrt(1.0 + q * q)), true);
            if steht % 20 == 10 {
                self.oeffnen(w);
            }
            if steht > 130 {
                return false;
            }
        }
        true
    }
}

/// a building's outer doors and gates: the place in it, behind its leaf; which way it looks; its wing
fn eingaenge(a: &Aufbau) -> Vec<([f32; 3], [f32; 3], usize)> {
    a.tueren.iter().filter_map(|t| {
        let s = &a.tafeln[t.tafel as usize];
        if s.rolle != Rolle::Aussen || s.v[1] < 0.99 {
            return None;
        }
        let (lx, ly) = (a.linien_x(s), a.linien_y(s));
        Some((s.ort(0.5 * (lx[t.i.0 as usize] + lx[t.i.1 as usize]), ly[t.j.0 as usize], 0.5 * (s.dick[0] + s.dick[1])), s.aussen(), s.trakt as usize))
    // (an open tower: at the foot of its stairs)
    }).chain(a.treppen.first().filter(|_| a.tueren.is_empty()).map(|t| ([t.fuss[0], t.fuss[1], t.fuss[2]], [-t.hin.0, 0.0, -t.hin.1], t.trakt as usize))).collect()
}

/// what came of one visit
#[derive(Clone, Copy, Debug, Default)]
pub struct Besuch {
    /// doors he went in by; those no way leads to from outside (another building stands there), those he did not get through
    pub hinein: usize,
    pub verbaut: usize,
    pub zu: usize,
    pub raeume: usize,
    pub da: usize,
    pub hinaus: usize,
    pub bleibt: bool,
    pub takte: u32,
    pub kaesten: usize,
}

/// into a building, through its rooms, out again; by every door that leads to rooms he was not in yet
pub fn besuch(land: Land, korb: &Arc<Korb>, nr: HausNr, sagen: &mut dyn FnMut(String)) -> Besuch {
    let o = &land.0.orte[nr.0 as usize];
    let h = &o.bestand.haeuser[nr.1 as usize];
    let teile = o.bestand.teile(h);
    let a = aufbau::aufbau(&o.bestand, nr.1 as usize);
    let null = Vec3::new(o.x as f64, hausgrund(land, nr)[1], o.z as f64);
    let k = karte(&a, teile, true, 0.0);
    // (who got stuck at a corner keeps off the walls)
    let mut breit: Option<Karte> = None;
    let hinaus = |p: [f32; 3]| null + Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
    let hier = |m: &Mann| { let p = m.f.position - null; [p.x as f32, p.y as f32, p.z as f32] };
    let stufen = aufbau::davor::stufen(&o.bestand, nr.1 as usize, &a, &|x, z| fest(land, (o.x + x) as f64, (o.z + z) as f64) as f32);
    let drin = |r: usize, rand: f32| { let q = &a.raeume[r]; let t = &teile[q.trakt as usize]; move |p: [f32; 3]| { let (u, v) = t.innen(p[0], p[2]); (p[1] - q.unten).abs() < 0.12 && u > q.von.0 + rand && u < q.bis.0 - rand && v > q.von.1 + rand && v < q.bis.1 - rand } };
    let mut e = Besuch { raeume: 0, ..Besuch::default() };
    let mut war = alloc::vec![false; a.raeume.len()];
    let wohin: Vec<usize> = { let n = a.raeume.len(); let z = n.min(90); (0..z).map(|i| i * n / z).collect() };
    for (p, aus, trakt) in eingaenge(&a).into_iter().take(40) {
        let innen = [p[0] - aus[0] * 0.55, p[1], p[2] - aus[2] * 0.55];
        let Some(ab) = k.nahe([innen[0], innen[1] + 0.1, innen[2]], 0.5) else {
            sagen(format!("hinter der Tür bei {p:.1?} kann niemand stehen"));
            continue;
        };
        // (the rooms behind this one)
        let offen: Vec<usize> = wohin.iter().copied().filter(|r| !war[*r]).collect();
        if offen.is_empty() || k.weg(ab, &|p| offen.iter().any(|r| drin(*r, 0.0)(p))).is_none() {
            continue;
        }
        // ---- from outside: straight to it, or up the steps of its loading ramp
        let mut wege: Vec<Vec<Vec3>> = Vec::new();
        let boden = |x: f64, z: f64| Vec3::new(x, fest(land, x, z) + 0.05, z);
        if teile[trakt].hat(landstrich::typen::merkmal::RAMPE) && aus[0] * teile[trakt].hin.0 + aus[2] * teile[trakt].hin.1 > 0.9 {
            for s in stufen.iter().filter(|s| s.flach == 0.0) {
                let v = |weit: f32| { let q = s.ecke(weit, 0.0); (o.x as f64 + q.0 as f64, o.z as f64 + q.1 as f64) };
                let (x, y) = (v(s.lang + 0.7), v(-0.6));
                wege.push(alloc::vec![boden(x.0, x.1), Vec3::new(y.0, 0.0, y.1), hinaus([p[0] + aus[0] * 1.35, 0.0, p[2] + aus[2] * 1.35])]);
            }
        } else {
            wege.extend([6.0f32, 3.0, 1.4].iter().map(|weit| { let q = hinaus([p[0] + aus[0] * weit, 0.0, p[2] + aus[2] * weit]); alloc::vec![boden(q.x, q.z)] }));
        }
        // (into another wing of its own)
        let davor = hinaus([p[0] + aus[0] * 0.9, 0.0, p[2] + aus[2] * 0.9]);
        let drunter = |q: Vec3, rand: f32| teile.iter().enumerate().any(|(i, t)| {
            let (u, v) = t.innen(q.x as f32 - o.x, q.z as f32 - o.z);
            i != trakt && t.ab < 1.9 && if t.hat(landstrich::typen::merkmal::RUND) { u * u + v * v < (0.5 * t.breit + rand) * (0.5 * t.breit + rand) } else { u.abs() < 0.5 * t.breit + rand && v.abs() < 0.5 * t.tief + rand }
        });
        if drunter(davor, 0.0) {
            continue;
        }
        // (from the foot of its steps)
        if let Some(s) = stufen.iter().find(|s| { let (x, z) = (s.ort.0 - p[0], s.ort.1 - p[2]); x * x + z * z < 0.8 }) {
            let q = s.ecke(s.lang + 0.7, 0.0);
            wege.insert(0, alloc::vec![boden(o.x as f64 + q.0 as f64, o.z as f64 + q.1 as f64)]);
        }
        wege.retain(|w| !auf_karte(w[0].x, w[0].z) && !drunter(w[0], 0.35) && haus_an(land, w[0].x, w[0].z, 0.35).is_none_or(|h| h == nr));
        if wege.is_empty() {
            e.verbaut += 1;
            continue;
        }
        let mut m = None;
        for w in &wege {
            let mut x = Mann::neu(land, korb, w[0]);
            for _ in 0..90 {
                x.tick(Vec3::ZERO, false);
            }
            let da = w[1..].iter().all(|q| x.zu(*q, 0.3)) && x.zu(hinaus(innen), 0.25);
            // (an open tower: up its first steps)
            if da && (x.f.position.y - null.y - p[1] as f64).abs() < if a.tueren.is_empty() { 1.4 } else { 0.7 } {
                m = Some((x, w));
                break;
            }
            sagen(format!("durch die Tür bei {:.1} {:.1} {:.1} (nach {:.1} {:.1}) nicht: er steht bei {:.2?}, die Schwelle {:.2} über dem Boden davor; {:?}", p[0], p[1], p[2], aus[0], aus[2], (x.f.position - null).to_array(), null.y + p[1] as f64 - w[0].y, x.um(nr, -Vec3::new(aus[0] as f64, 0.0, aus[2] as f64))));
            if crate::arg("--haus").is_some() {
                x.spur.drain(..).for_each(&mut *sagen);
                let (kopf, hin) = (x.f.position + Vec3::new(0.0, KOPF, 0.0), Vec3::new(-aus[0] as f64, 0.0, -aus[2] as f64));
                let hier: Vec<String> = x.b.betreten.blaetter(nr).iter().map(|b| format!("{} {:?} {:?} offen {} kaputt {}", b.nr, b.im_blick(kopf, hin).map(|q| q.0), b.lage.inverse_transform_point(kopf).to_array(), b.offen, b.kaputt)).collect();
                sagen(format!("Türen {:?}, Blätter {hier:?}, hohl {}, vor ihm {:?}", x.b.haustuer(&x.sim, kopf, hin, false), x.b.betreten.ist(nr), x.sim.world().ray_cast(kopf, hin, 3.0, &Filter::mask(IM_WEG)).map(|h| (h.1.t, x.b.kloetze_bei(&x.sim, nr, h.1.point, 0.02)))));
            }
        }
        let Some((mut m, vor)) = m else { e.zu += 1; continue };
        e.hinein += 1;
        e.kaesten = e.kaesten.max(m.b.zahlen()[2]);
        // ---- every room, one after the other
        for r in offen {
            let mut geht = false;
            for versuch in 0..4 {
                let Some(wo) = k.nahe(hier(&m), 0.45) else {
                    sagen(format!("Raum {r}: er steht bei {:.2?}, da kann man nicht stehen; {:?}", hier(&m), m.um(nr, Vec3::ZERO)));
                    break;
                };
                // (well into it, where there is room)
                let mut mitte = None;
                if versuch > 0 {
                    let b = breit.get_or_insert_with(|| karte_mit(&a, teile, true, 0.0, 0.33));
                    mitte = b.nahe(hier(&m), 0.6).and_then(|q| b.weg(q, &drin(r, 0.4)).or_else(|| b.weg(q, &drin(r, 0.0))));
                }
                let mit = mitte.is_some();
                let Some(weg) = mitte.or_else(|| k.weg(wo, &drin(r, 0.6))).or_else(|| k.weg(wo, &drin(r, 0.0))) else { break };
                if versuch == 0 {
                    e.raeume += 1;
                }
                if m.folgen(breit.as_ref().filter(|_| mit).unwrap_or(&k), &weg, null) {
                    geht = true;
                    break;
                }
                if versuch == 3 {
                    let q = &a.raeume[r];
                    let p = hier(&m);
                    let nah = |q: &[f32; 3]| (q[0] - p[0]) * (q[0] - p[0]) + (q[2] - p[2]) * (q[2] - p[2]) + (q[1] - p[1]) * (q[1] - p[1]);
                    let i = (0..weg.len()).min_by(|a, b| nah(&weg[*a]).total_cmp(&nah(&weg[*b]))).unwrap_or(0);
                    let ziel = weg[(i + 4).min(weg.len() - 1)];
                    sagen(format!("Raum {r} ({:?}, Trakt {}, Geschoss {}): er bleibt bei {p:.2?} stecken, will nach {ziel:.2?}; {:?}", q.art, q.trakt, q.geschoss, m.um(nr, hinaus(ziel) - m.f.position)));
                    if let Some(z) = m.spur.last().cloned() {
                        sagen(z);
                        m.spur.clear();
                        // (what a step up would meet)
                        let (k, z) = (m.ctl.capsule(false), hinaus(ziel) - m.f.position);
                        let vor = Vec3::new(z.x, 0.0, z.z) * (0.1 / sqrt(z.x * z.x + z.z * z.z).max(1e-6));
                        let mut p = m.ctl.capsule_iso(&m.f);
                        let mut an = |w: Vec3| {
                            let h = m.sim.world().cast(&k, &p, w, &Filter::mask(IM_WEG));
                            let t = h.map_or(1.0, |h| h.1.fraction);
                            p.pos = p.pos + w * (t - 0.01).max(0.0);
                            format!("{:.3} {:?}", t * w.length(), h.map(|h| (h.1.normal.to_array().map(|v| (100.0 * v) as i32), h.1.point.y - m.f.position.y, m.b.kloetze_bei(&m.sim, nr, h.1.point, 0.02))))
                        };
                        let s = [an(Vec3::new(0.0, 0.4, 0.0)), an(vor), an(Vec3::new(0.0, -0.4, 0.0))];
                        sagen(format!("hinauf {}, vor {}, hinunter {}", s[0], s[1], s[2]));
                    }
                }
            }
            if geht {
                e.da += 1;
            }
            war[r] |= geht;
        }
        // ---- out by the same door
        let mut geht = false;
        for versuch in 0..4 {
            let da = |p: [f32; 3]| (p[0] - innen[0]).abs() < 0.3 && (p[2] - innen[2]).abs() < 0.3 && (p[1] - innen[1]).abs() < 0.7;
            let mut mitte = None;
            if versuch > 0 {
                let b = breit.get_or_insert_with(|| karte_mit(&a, teile, true, 0.0, 0.33));
                mitte = b.nahe(hier(&m), 0.6).and_then(|q| b.weg(q, &da));
            }
            let mit = mitte.is_some();
            let weg = mitte.or_else(|| k.nahe(hier(&m), 0.45).and_then(|q| k.weg(q, &da)));
            if weg.is_some_and(|w| m.folgen(breit.as_ref().filter(|_| mit).unwrap_or(&k), &w, null)) {
                geht = if vor.len() > 1 { vor.iter().rev().all(|q| m.zu(*q, 0.4)) } else { m.zu(davor + Vec3::new(aus[0] as f64 * 0.4, 0.0, aus[2] as f64 * 0.4), 0.35) };
                break;
            }
        }
        if !geht {
            sagen(format!("hinaus: er steht bei {:.2?}, {:?}", hier(&m), m.um(nr, Vec3::new(aus[0] as f64, 0.0, aus[2] as f64))));
        }
        e.hinaus += usize::from(geht);
        // ---- away: the building is a hull again
        let weg = vor[0] + Vec3::new(400.0, 0.0, 0.0);
        m.f = CharacterState::new(Vec3::new(weg.x, fest(land, weg.x, weg.z) + 0.05, weg.z));
        for _ in 0..60 * 14 {
            m.tick(Vec3::ZERO, false);
        }
        e.bleibt |= m.b.betreten.ist(nr);
        e.takte += m.takte;
    }
    e
}

fn hinein(c: &mut Ctx, land: Land, korb: &Arc<Korb>) -> Result<(), String> {
    let l = land.0;
    let mut arten: BTreeMap<Hausart, Vec<HausNr>> = BTreeMap::new();
    for (n, o) in l.orte.iter().enumerate() {
        for i in 0..o.bestand.haeuser.len() {
            let nr = (n as u16, i as u32);
            let h = &o.bestand.haeuser[i];
            // (a hide on stilts, a wall's stump: nobody goes into those)
            if !auf_karte((o.x + h.x) as f64, (o.z + h.z) as f64) && betreten::kann(land, nr) && o.bestand.teile(h).iter().any(|t| t.ab < 0.05 && t.breit.min(t.tief) > 1.9) {
                arten.entry(h.art).or_default().push(nr);
            }
        }
    }
    let nur = crate::arg("--haus").and_then(|s| { let (a, b) = s.split_once('/')?; Some((a.parse::<u16>().ok()?, b.parse::<u32>().ok()?)) });
    let je: usize = crate::arg("--je").and_then(|s| s.parse().ok()).unwrap_or(3);
    let art = crate::arg("--art");
    let wahl: Vec<HausNr> = match nur {
        Some(h) => alloc::vec![h],
        None => arten.iter().filter(|a| art.as_ref().is_none_or(|n| format!("{:?}", a.0) == *n)).flat_map(|(_, v)| { let k = v.len().min(je); (0..k).map(move |i| v[(2 * i + 1) * v.len() / (2 * k)]) }).collect(),
    };
    let alle: rt::sync::SpinLock<Vec<(HausNr, Besuch, Vec<String>)>> = rt::sync::SpinLock::new(Vec::new());
    let _ = plat::parallel_for(wahl.len(), &|i, _| {
        let mut v = Vec::new();
        let b = besuch(land, korb, wahl[i], &mut |t| v.push(t));
        alle.lock().push((wahl[i], b, v));
    });
    let mut alle = core::mem::take(&mut *alle.lock());
    alle.sort_by_key(|a| a.0);
    let mut s = [0usize; 8];
    let mut takte = 0u64;
    for (nr, b, v) in &alle {
        let art = l.orte[nr.0 as usize].bestand.haeuser[nr.1 as usize].art;
        let hier = [1, usize::from(b.hinein > 0), b.raeume, b.da, b.hinein, b.hinaus, usize::from(b.bleibt), usize::from(b.hinein == 0 && b.zu == 0)];
        s.iter_mut().zip(hier).for_each(|(a, b)| *a += b);
        takte += b.takte as u64;
        if b.hinein == 0 || b.zu > 0 || b.da < b.raeume || b.hinaus < b.hinein || b.bleibt || nur.is_some() {
            c.note(&format!("{art:?} {}/{}: durch {} Türen hinein, durch {} nicht, vor {} steht etwas; {} von {} Räumen, {} mal hinaus, {} Kästen{}", nr.0, nr.1, b.hinein, b.zu, b.verbaut, b.da, b.raeume, b.hinaus, b.kaesten, if b.bleibt { ", bleibt offen" } else { "" }));
            for t in v.iter().take(if nur.is_some() { 60 } else { 3 }) {
                c.note(&format!("    {t}"));
            }
        }
    }
    c.note(&format!("{} Häuser von {} Arten: {} betreten ({} sind zugestellt), {} von {} Räumen erreicht, durch {} Türen hinein und durch {} wieder hinaus, {:.1} Stunden gegangen", s[0], arten.len(), s[1], s[7], s[3], s[2], s[4], s[5], takte as f64 * DT / 3600.0));
    c.check((s[1] + s[7]) * 100 >= s[0] * 97 && s[7] * 20 <= s[0], || format!("in {} von {} Häusern kommt die Figur nicht hinein, {} sind zugestellt", s[0] - s[1], s[0], s[7]));
    c.check(s[3] * 1000 >= s[2] * 985, || format!("{} von {} Räumen erreicht sie nicht", s[2] - s[3], s[2]));
    c.check(s[5] * 100 >= s[4] * 97, || format!("durch {} Türen kommt sie nicht wieder heraus", s[4] - s[5]));
    c.check(s[6] == 0, || format!("{} Häuser bleiben offen, als sie fort ist", s[6]));
    Ok(())
}

/// the largest city's middle
fn innenstadt(land: Land) -> (usize, [f64; 2]) {
    let l = land.0;
    let n = (0..l.orte.len()).max_by_key(|n| l.orte[*n].bestand.haeuser.len()).unwrap_or(0);
    let o = &l.orte[n];
    // (where most buildings are within a hundred metres)
    let best = o.bestand.haeuser.iter().step_by(37).max_by_key(|h| o.bestand.haeuser.iter().filter(|q| (q.x - h.x).abs() < 100.0 && (q.z - h.z).abs() < 100.0).count());
    (n, best.map_or([o.x as f64, o.z as f64], |h| [(o.x + h.x) as f64, (o.z + h.z) as f64]))
}

fn zweihundert(c: &mut Ctx, land: Land, korb: &Arc<Korb>) -> Result<(), String> {
    let l = land.0;
    let (n, m) = innenstadt(land);
    let o = &l.orte[n];
    let mut v: Vec<u32> = (0..o.bestand.haeuser.len() as u32).filter(|i| betreten::kann(land, (n as u16, *i))).collect();
    let weit = |i: &u32| { let h = &o.bestand.haeuser[*i as usize]; let (x, z) = (h.x + o.x - m[0] as f32, h.z + o.z - m[1] as f32); x * x + z * z };
    v.sort_by(|a, b| weit(a).total_cmp(&weit(b)));
    v.truncate(if c.quick { 60 } else { 200 });
    let start = Vec3::new(m[0], fest(land, m[0], m[1]) + 40.0, m[1]);
    let mut x = Mann::neu(land, korb, start);
    let mut hoechstens = [0usize; 3];
    let mut hohl = 0;
    let mut langsam = (0u64, 0u32);
    for (i, h) in v.iter().enumerate() {
        let nr = (n as u16, *h);
        let q = &o.bestand.haeuser[*h as usize];
        let t = &o.bestand.teile(q)[0];
        let e = t.ecke(0.0, 1.0);
        let p = [(o.x + e.0 + 0.9 * t.hin.0) as f64, (o.z + e.1 + 0.9 * t.hin.1) as f64];
        x.f = CharacterState::new(Vec3::new(p[0], fest(land, p[0], p[1]) + 0.1, p[1]));
        for _ in 0..40 {
            let t0 = plat::time_us();
            x.tick(Vec3::ZERO, false);
            let us = plat::time_us() - t0;
            if us > langsam.0 && i > 3 {
                langsam = (us, *h);
            }
        }
        hohl += usize::from(x.b.betreten.ist(nr));
        hoechstens = [hoechstens[0].max(x.b.betreten.zahl()), hoechstens[1].max(x.b.zahlen()[2]), hoechstens[2].max(x.sim.world().len())];
    }
    // ---- away, and once more to the first one: as many bodies as a fresh game has there
    // (in the open: who is put into a wall is pushed out of it, to another side when that house is hollow already)
    let steht = |x: f64| o.bestand.trakte.iter().any(|t| { let (u, v) = t.innen(x as f32 - o.x, m[1] as f32 - o.z); u.abs() < 0.5 * t.breit + 2.0 && v.abs() < 0.5 * t.tief + 2.0 });
    let fort = [(0..100).map(|k| m[0] + 900.0 + 3.0 * k as f64).find(|x| !steht(*x)).unwrap_or(m[0] + 900.0), m[1]];
    let warten = |x: &mut Mann, p: [f64; 2]| {
        x.f = CharacterState::new(Vec3::new(p[0], fest(land, p[0], p[1]) + 0.1, p[1]));
        for _ in 0..60 * 25 {
            x.tick(Vec3::ZERO, false);
        }
        (x.sim.world().len(), x.b.betreten.zahl())
    };
    let nachher = warten(&mut x, fort);
    let mut frisch = Mann::neu(land, korb, start);
    let vorher = warten(&mut frisch, fort);
    c.note(&format!("{hohl} von {} Häusern nacheinander geöffnet, höchstens {} zugleich mit {} Kästen, {} Körper; danach {:?}, ein frisches Spiel hat dort {:?}; der längste Takt {:.1} ms (Haus {n}/{})", v.len(), hoechstens[0], hoechstens[1], hoechstens[2], nachher, vorher, langsam.0 as f64 / 1000.0, langsam.1));
    c.check(hohl * 100 >= v.len() * 97, || format!("nur {hohl} von {} Häusern gingen auf", v.len()));
    let offen = |x: &Mann| x.b.betretene().iter().map(|h| h.0).collect::<Vec<_>>();
    c.check(nachher == vorher, || format!("es bleiben Körper oder offene Häuser zurück: {nachher:?} statt {vorher:?}, offen {:?} statt {:?}", offen(&x), offen(&frisch)));
    Ok(())
}

fn strassen(c: &mut Ctx, land: Land, korb: &Arc<Korb>) -> Result<(), String> {
    let (_, m) = innenstadt(land);
    // ---- a way over the streets: straight on, round what stands there
    let lauf = |auf: bool| -> (Vec<u64>, usize, usize) {
        let mut x = Mann::neu(land, korb, Vec3::new(m[0], fest(land, m[0], m[1]) + 0.1, m[1]));
        // (outside of the houses)
        for r in 1..60 {
            let p = [m[0] + r as f64, m[1]];
            if haus_an(land, p[0], p[1], 1.0).is_none() {
                x.f = CharacterState::new(Vec3::new(p[0], fest(land, p[0], p[1]) + 0.1, p[1]));
                break;
            }
        }
        for _ in 0..200 {
            x.tick(Vec3::ZERO, false);
        }
        let (mut us, mut hoch, mut kaesten) = (Vec::new(), 0, 0);
        let mut w = Vec3::new(1.0, 0.0, 0.0);
        let mut letzte = x.f.position;
        for t in 0..60 * if c.quick { 30 } else { 120 } {
            if t % 30 == 29 {
                if (x.f.position - letzte).length() < 0.8 {
                    // (against a wall: a quarter turn, now and then the other way)
                    w = if t % 210 < 150 { Vec3::new(-w.z, 0.0, w.x) } else { Vec3::new(w.z, 0.0, -w.x) };
                }
                letzte = x.f.position;
            }
            let v = [Bedarf { ort: x.f.position, weg: x.f.velocity * 2.0, weit: 20.0, eng: 8.0 }];
            let t0 = plat::time_us();
            if auf {
                x.b.betreten.gaeste = alloc::vec![Gast { ort: x.f.position, v: x.f.velocity, halb: [0.28, 0.28], zu_fuss: true }];
            }
            x.b.tick(&mut x.sim, &v);
            let ein = CharacterInput { wish: w, run: true, jump: false, crouch: false };
            x.f = x.ctl.step(&x.f, x.sim.world(), &Filter::mask(IM_WEG), &ein, DT).0;
            x.sim.step(DT);
            us.push(plat::time_us() - t0);
            hoch = hoch.max(x.b.betreten.zahl());
            kaesten = kaesten.max(x.b.zahlen()[2]);
        }
        us.sort_unstable();
        (us, hoch, kaesten)
    };
    let zeigen = |v: &[u64]| format!("Mittel {:.2} ms, 99 % {:.2}, höchstens {:.2}", v.iter().sum::<u64>() as f64 / v.len() as f64 / 1000.0, v[v.len() * 99 / 100] as f64 / 1000.0, v[v.len() - 1] as f64 / 1000.0);
    let (ohne, _, k0) = lauf(false);
    let (mit, hoch, k1) = lauf(true);
    c.note(&format!("durch die dichteste Stadt gerannt, ein Takt des Landes und der Figur: Häuser zu: {} ({k0} Kästen); sie gehen auf: {}, höchstens {hoch} zugleich, {k1} Kästen", zeigen(&ohne), zeigen(&mit)));
    let mittel = |v: &[u64]| v.iter().sum::<u64>() / v.len() as u64;
    c.check(mittel(&mit) < mittel(&ohne) + 700, || format!("offene Häuser kosten {} µs im Takt", mittel(&mit) - mittel(&ohne)));
    Ok(())
}

/// the player himself, with his keys: the hint at a door, E, into the hall, the camera close behind him under a low ceiling, E again shuts it; what the picture
/// is told
fn taste(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    use crate::t_land_boden::{boden, gier, lauf, spiel};
    use game2_core::spiel::{Eingabe, Spiel};
    const NICHTS: Eingabe = crate::t_jet::NICHTS;
    let l = land.0;
    let mut s = spiel(g, &[])?;
    let (mut auf, mut eng, mut zu, mut bild, mut zahl) = (0, 0, 0, 0, 0);
    let dorf = l.orte.iter().position(|o| o.art == landstrich::orte::OrtArt::Dorf && o.bestand.haeuser.len() > 40).ok_or("kein Dorf")?;
    let o = &l.orte[dorf];
    for i in (0..o.bestand.haeuser.len()).filter(|i| matches!(o.bestand.haeuser[*i].art, Hausart::Wohnhaus | Hausart::Doppelhaus)) {
        let nr = (dorf as u16, i as u32);
        // (one the war was at before stands open anyway)
        if zahl >= 8 || !betreten::kann(land, nr) || boden(&mut s).zerstoerung.haus(nr).is_some() {
            continue;
        }
        let a = aufbau::aufbau(&o.bestand, i);
        let null = hausgrund(land, nr)[1];
        let Some((p, aus, _)) = eingaenge(&a).into_iter().next() else { continue };
        let ort = |weit: f32| [(o.x + p[0] + aus[0] * weit) as f64, (o.z + p[2] + aus[2] * weit) as f64];
        let vor = ort(2.4);
        if haus_an(land, vor[0], vor[1], 0.4).is_some() || null - fest(land, vor[0], vor[1]) > 0.9 {
            continue;
        }
        s.figur = CharacterState::new(Vec3::new(vor[0], fest(land, vor[0], vor[1]) + 0.05, vor[1]));
        let hin = ort(-3.0);
        s.kamera.yaw = gier(s.figur.position, hin);
        s.gier = s.kamera.yaw;
        s.kamera_setzen();
        lauf(&mut s, 45, &NICHTS);
        zahl += 1;
        let frage = |s: &Spiel| s.hinweis.as_ref().map(|h| h.text.clone()).unwrap_or_default();
        // (up to it)
        for _ in 0..60 * 2 {
            if frage(&s) == "Tür öffnen" {
                break;
            }
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        }
        if frage(&s) != "Tür öffnen" {
            c.note(&format!("  vor {nr:?}: Hinweis „{}“, {:.2} m vor der Tür", frage(&s), { let d = s.figur.position - Vec3::new(ort(0.0)[0], s.figur.position.y, ort(0.0)[1]); d.length() }));
            continue;
        }
        s.tick(&Eingabe { benutzen: true, ..NICHTS });
        lauf(&mut s, 20, &NICHTS);
        let b = boden(&mut s).betretene();
        bild += usize::from(b.iter().any(|b| b.0 == nr && b.1.iter().any(|t| t.1 > 0.2 && t.1 < 1.5)));
        lauf(&mut s, 60, &NICHTS);
        for _ in 0..60 * 3 {
            let d = s.figur.position - Vec3::new(ort(-1.6)[0], s.figur.position.y, ort(-1.6)[1]);
            if d.length() < 0.35 {
                break;
            }
            s.kamera.yaw = gier(s.figur.position, ort(-1.6));
            s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        }
        let d = s.figur.position - Vec3::new(ort(0.0)[0], s.figur.position.y, ort(0.0)[1]);
        let drin = d.x * aus[0] as f64 + d.z * aus[2] as f64;
        auf += usize::from(drin < -0.6);
        lauf(&mut s, 60, &NICHTS);
        let decke = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).and_then(|b| b.decke(&s.sim, s.figur.position));
        eng += usize::from(s.kamera_abstand <= 1.61 && decke.is_some_and(|h| h > 2.0 && h < 3.2));
        // ---- turned round: shut
        s.kamera.yaw = gier(s.figur.position, ort(1.0));
        lauf(&mut s, 5, &NICHTS);
        if frage(&s) == "Tür schließen" {
            s.tick(&Eingabe { benutzen: true, ..NICHTS });
            lauf(&mut s, 70, &NICHTS);
            zu += usize::from(boden(&mut s).betretene().iter().any(|b| b.0 == nr && b.1.is_empty()));
        } else {
            c.note(&format!("  in {nr:?}: Hinweis „{}“, {drin:.2} m vor der Tür", frage(&s)));
        }
    }
    c.note(&format!("mit den Tasten: vor {zahl} Häusern, {auf} mal mit E hinein, {bild} mal schwingt die Tür im Bild, {eng} mal bleibt die Kamera nah, {zu} mal wieder zugemacht"));
    c.check(zahl >= 6 && auf + 1 >= zahl && bild + 1 >= zahl && eng + 1 >= zahl && zu + 1 >= zahl, || format!("von {zahl} Türen gingen {auf} auf, {bild} im Bild, {zu} wieder zu; die Kamera blieb {eng} mal nah"));
    Ok(())
}

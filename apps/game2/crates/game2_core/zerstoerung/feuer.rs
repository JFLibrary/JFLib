// zerstoerung/feuer -- buildings burn out: from the roof down, its boards, beams and light walls go, the stone stays
//
//   vielleicht_feuer   a burst in a building of wooden floors or under a wooden roof: now and then it catches fire
//   zuenden            it burns, four to ten minutes; a building beside it may catch it, no more than HERD of them from one hit
//   brennen            the next stage of those whose turn it is; a stage is worked out some twenty times a fire
//
// Of a roof every fourth rafter stays here and there, of a timber front some stretches of its frame.  Afterwards it glows for an hour (Schaden::brand).

use alloc::vec::Vec;

use landstrich::aufbau::{rauschen, Fuell, Rolle};

use super::treffer::haeuser_um;
use super::werk::{bricht, stoff, Werk, RISS, SCHALE, WEG};
use super::{hash, wuerfel, Brand, HausNr, Klasse, Zerstoerung};
use crate::flugplatz::Land;
use crate::spiel::TAKTE;

const STUFEN: u8 = 20;
/// so many buildings burn from one hit at most, so likely it goes on to one that touches it
const HERD: u8 = 6;
const UEBERGANG: f32 = 0.16;
/// it glows so long (ticks)
const GLUT: u64 = 3600 * TAKTE as u64;
/// of what burns so much is left as ash and iron
const ASCHE: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Feuer {
    /// ticks between two stages, the last one done
    pub je: u32,
    pub stufe: u8,
    /// the hit it goes back to
    pub herd: u32,
}

/// how likely a charge (kg) sets a building on fire
fn wahrscheinlich(ladung: f32) -> f32 {
    if ladung >= 30.0 { 0.80 } else if ladung >= 5.0 { 0.35 } else if ladung >= 0.8 { 0.14 } else if ladung >= 0.1 { 0.02 } else { 0.0 }
}

impl Zerstoerung {
    pub(super) fn vielleicht_feuer(&mut self, l: Land, haus: HausNr, ladung: f32, nr: u32) {
        if wuerfel(nr, haus.1, 0xF1) < wahrscheinlich(ladung) {
            self.zuenden(l, haus, nr);
        }
    }

    /// a building catches fire (`herd`: what set it off)
    pub fn zuenden(&mut self, l: Land, haus: HausNr, herd: u32) {
        if self.brennt.contains_key(&haus) || self.haeuser.get(&haus).is_some_and(|s| s.klasse >= Klasse::Ausgebrannt || s.brand.is_some()) || !bricht(l, haus) {
            return;
        }
        let dauer = 60.0 * (4.0 + 6.0 * wuerfel(haus.1, haus.0 as u32, 0xF2));
        let je = (dauer * TAKTE as f32 / STUFEN as f32) as u32;
        self.brennt.insert(haus, Feuer { je, stufe: 0, herd });
        self.faellig.insert((self.takt + je as u64, haus));
        let s = self.haeuser.entry(haus).or_default();
        s.brand = Some(Brand { seit: self.takt, weit: 0.0 });
        self.lauf += 1;
        s.lauf = self.lauf;
        self.frisch.push(haus);
        *self.herde.entry(herd).or_insert(0) += 1;
    }

    /// `frei`: what the tick has left for it
    pub(super) fn brennen(&mut self, l: Land, frei: usize) {
        while self.schuld < frei && let Some(&(t, haus)) = self.faellig.first() {
            if t > self.takt {
                return;
            }
            self.faellig.pop_first();
            let Some(mut f) = self.brennt.remove(&haus) else {
                // (it has gone out by now)
                if let Some(s) = self.haeuser.get_mut(&haus) {
                    self.lauf += 1;
                    (s.brand, s.lauf) = (None, self.lauf);
                    self.frisch.push(haus);
                }
                continue;
            };
            f.stufe += 1;
            let takt = self.takt;
            let w = self.werk(l, haus);
            let n = w.stand.len();
            let asche = stufe(w, f.stufe);
            let null = w.null;
            self.schuld += n / 2;
            for (p, v) in asche {
                self.gefallen += v as f64;
                self.abladen(null.x + p[0] as f64, null.z + p[1] as f64, v * super::schutt::LOCKER, 1.6, super::auflage::Schuttart::Holz);
            }
            self.pruefen(haus, takt + 1);
            // ---- it goes on to the next ones
            if f.stufe == 7 {
                self.uebergehen(l, haus, f.herd);
            }
            let ende = f.stufe >= STUFEN;
            if let Some(s) = self.haeuser.get_mut(&haus) {
                if let Some(b) = &mut s.brand {
                    b.weit = f.stufe as f32 / STUFEN as f32;
                }
                if ende {
                    s.klasse = s.klasse.max(Klasse::Ausgebrannt);
                }
                self.lauf += 1;
                s.lauf = self.lauf;
                self.frisch.push(haus);
            }
            if ende {
                self.faellig.insert((takt + GLUT, haus));
            } else {
                self.brennt.insert(haus, f);
                self.faellig.insert((takt + f.je as u64, haus));
            }
        }
        if self.brennt.is_empty() {
            self.herde.clear();
        }
    }

    fn uebergehen(&mut self, l: Land, haus: HausNr, herd: u32) {
        let o = &l.0.orte[haus.0 as usize];
        let h = &o.bestand.haeuser[haus.1 as usize];
        let teile = o.bestand.teile(h);
        for (_, n) in haeuser_um(l, (o.x + h.x) as f64, (o.z + h.z) as f64, h.r + 2.0) {
            if n == haus || n.0 != haus.0 || self.herde.get(&herd).is_some_and(|z| *z >= HERD) || wuerfel(herd, n.1, 0xF3) >= UEBERGANG {
                continue;
            }
            // (its walls within a stride of this one's)
            let q = o.bestand.teile(&o.bestand.haeuser[n.1 as usize]);
            let nah = q.iter().any(|q| teile.iter().any(|t| {
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)].iter().any(|e| {
                    let (a, b) = (q.ecke(e.0, e.1), t.ecke(e.0, e.1));
                    super::werk::wand(t, a.0, a.1) > -1.6 || super::werk::wand(q, b.0, b.1) > -1.6
                })
            }));
            if nah {
                self.zuenden(l, n, herd);
            }
        }
    }
}

/// what burns in this stage: a band of heights, from the ridge down -> where ash falls (the building's frame), how much (m³ of what it was)
fn stufe(w: &mut Werk, n: u8) -> Vec<([f32; 2], f32)> {
    let oben = w.blatt.iter().map(|b| b.hi[1]).fold(0.0, f32::max) + 1.0;
    // (it eats through the roof first, then storey by storey)
    let front = |n: u8| { let k = n as f32 / (STUFEN - 1) as f32; oben - (oben + 1.6) * k.min(1.0) };
    let (von, bis) = (front(n - 1), front(n));
    let mut out = Vec::new();
    for k in 0..w.a.tafeln.len() {
        let t = w.a.tafeln[k];
        let b = w.blatt[k];
        if b.hi[1] < bis - 1.0 || b.lo[1] > von + 1.0 && n > 1 {
            continue;
        }
        let st = stoff(t.bauart);
        let salz = hash(w.nr.1, k as u32, 0xF4);
        let mut menge = 0.0;
        let mut mitte = [0.0f32; 2];
        for j in 0..t.nv() {
            for i in 0..t.nu() {
                let q = t.nr(i, j);
                if w.stand[q] == WEG || w.a.fuell[q] == Fuell::Leer {
                    continue;
                }
                let m = w.a.mitte(&t, i, j);
                let y = t.o[1] + t.v[1] * m[1];
                // (everything over the front that still stands, too: what fell in from above)
                if y + 1.8 * (rauschen(m[0], m[1], 3.2, salz) - 0.5) < bis {
                    continue;
                }
                if w.a.fuell[q] != Fuell::Stoff {
                    if w.stand[q] < RISS {
                        w.stand[q] = RISS;
                    }
                    continue;
                }
                if !st.brennt {
                    continue;
                }
                let bleibt = match t.rolle {
                    Rolle::Dach => { let x = m[0] / 0.95; (x - x as i32 as f32) < 0.42 && rauschen(m[0], 0.0, 5.0, salz) > 0.58 }
                    Rolle::Aussen | Rolle::Stuetze => rauschen(m[0], m[1], 4.0, salz) > 0.50,
                    _ => rauschen(m[0], m[1], 3.0, salz) > 0.80,
                };
                if bleibt {
                    w.stand[q] = w.stand[q].max(SCHALE);
                    continue;
                }
                w.stand[q] = WEG;
                let v = w.volumen(&t, i, j) * ASCHE;
                let p = t.ort(m[0], m[1], 0.0);
                menge += v;
                mitte = [mitte[0] + v * p[0], mitte[1] + v * p[2]];
            }
        }
        if menge > 0.0 {
            out.push((mitte.map(|m| m / menge), menge));
        }
    }
    w.neu = true;
    out
}

// zerstoerung/treffer -- what a burst, a shell, a bullet does to a building's tiles
//
//   sprengen    a burst: what is gone, what loses its outer layer, what is cracked; more in a closed room, more where it was hit before; its edge is
//               worn by smooth noise, never thrown tile by tile
//   scheiben    the panes far bursts broke (Schaden::fern) as states of tiles
//   einschlag   a shell without a charge, a bullet
//   Zerstoerung::treffer   all of it about a place: the building it went off at at once, the others in the next ticks, the farthest lose their panes
//   Zerstoerung::flug      a shell's way through a building: through holes and windows, through thin walls, under the roof when its fuse waits
//
// Panes, doors, gates: Schale = cracked, shards in the frame; Riss = out, the frame stands and still bears its lintel; Weg = with the frame.

use alloc::vec::Vec;

use landstrich::aufbau::{rauschen, Aufbau, Bauart, Fuell, Rolle};
use landstrich::math::sqrt;
use landstrich::typen::P;
use physics::Vec3;

use super::werk::{bricht, hausgrund, liegt, stoff, wand, Werk, GANZ, RISS, SCHALE, WEG};
use super::{HausNr, Treffer, Zerstoerung};
use crate::flugplatz::Land;
use crate::munster::kubikwurzel;

/// panes break so far away, are out so near (cube roots of the charge); doors
const SCHEIBE: [f32; 2] = [9.0, 6.0];
const TUER: f32 = 3.0;
/// no kind of wall feels a burst outside of it farther away than this (cube roots of the charge)
const FERN: f32 = 2.4;
/// so many places of far bursts a building keeps before they are worked into its tiles
pub(super) const FERNE: usize = 24;
/// bullets on one tile until light walls have a hole there
const KUGELN: u8 = 6;

/// from this bore on (mm) what flies is a shell: it makes its hole; below it is a bullet, one of many
pub const KANONE: f64 = 15.0;

/// (Treffer::art)
pub const VON_SPRENGUNG: u8 = 0;
pub const VON_KUGEL: u8 = 1;

/// a burst that waits for its building's turn
#[derive(Clone, Copy, Debug)]
pub struct Sprengung {
    pub haus: HausNr,
    pub ort: Vec3,
    /// kg, as TNT
    pub ladung: f32,
    pub nr: u32,
}

fn c_von(ladung: f64) -> f32 {
    kubikwurzel(ladung) as f32
}

/// tiles whose state worsened
pub(super) struct Folge {
    /// those that are gone now
    pub weg: Vec<u32>,
    pub geaendert: bool,
}

/// a tile's next state: so far from the burst (its noise in it), gone nearer than `r`, its outer layer gone nearer than `s`; what was hit before goes sooner
pub(super) fn stufe(z: u8, e: f32, r: f32, s: f32, ohne_schale: bool) -> u8 {
    let bis = s - r;
    match z {
        _ if e < r => WEG,
        GANZ if e < r + 0.30 * bis => RISS,
        GANZ if e < s && !ohne_schale => SCHALE,
        SCHALE if e < r + 0.25 * bis => WEG,
        SCHALE if e < s => RISS,
        RISS if e < r + 0.60 * bis => WEG,
        _ => z,
    }
}

pub(super) fn sprengen(w: &mut Werk, p: [f32; 3], ladung: f32, nr: u32, offen: bool) -> Folge {
    let c = c_von(ladung as f64);
    let innen = w.im_raum(p);
    let mut f = Folge { weg: Vec::new(), geaendert: false };
    let mut naechste: (f32, usize) = (1.1, usize::MAX);
    for n in 0..w.a.tafeln.len() {
        let t = w.a.tafeln[n];
        let b = &w.blatt[n];
        // (from its box: nothing of it is near enough)
        let ab: f32 = (0..3).map(|k| { let d = (b.lo[k] - p[k]).max(p[k] - b.hi[k]).max(0.0); d * d }).sum();
        if ab > SCHEIBE[0] * SCHEIBE[0] * c * c {
            continue;
        }
        let st = stoff(t.bauart);
        let dick = t.dick[0] + t.dick[1];
        let [pu, pv, tief] = t.darin(p);
        // (a room holds the blast; without a roof most of it goes up)
        let raum = if innen { 1.0 + (st.innen - 1.0) * if offen { 0.4 } else { 1.0 } } else { 1.0 };
        // (what stands behind another wall)
        let deckung = if innen || t.rolle == Rolle::Dach { 1.0 } else if t.rolle == Rolle::Aussen { if tief > 0.3 { 1.35 } else { 1.0 } } else { 1.2 };
        // (thicker than its kind is as a rule)
        let normal = t.bauart.dick();
        let stark = if dick > 1.2 * (normal[0] + normal[1]) { sqrt((normal[0] + normal[1]) / dick) } else { 1.0 };
        let r = (st.weg * c * raum * stark).max(0.1 * c * c / sqrt(dick.max(0.12)));
        let s = (st.schale * c * raum * stark).max(1.25 * r);
        let tueren = w.a.fuell[t.erste as usize..t.erste as usize + t.nu() * t.nv()].iter().any(|f| matches!(f, Fuell::Scheibe | Fuell::Tuer | Fuell::Tor));
        // (the noise makes it near again: 0.62 of the way)
        let weit = (if tueren { SCHEIBE[0] * c } else { 0.0 }).max(s / 0.62).max(1.1);
        let quer = weit * weit - tief * tief;
        if quer <= 0.0 {
            continue;
        }
        let quer = sqrt(quer);
        let (lx, ly) = (w.a.linien_x(&t), w.a.linien_y(&t));
        let bereich = |l: &[f32], m: f32| (l.partition_point(|v| *v <= m - quer).saturating_sub(1), l.partition_point(|v| *v < m + quer).min(l.len() - 1));
        let ((i0, i1), (j0, j1)) = (bereich(lx, pu), bereich(ly, pv));
        let salz = nr.wrapping_mul(0x9E37_79B9) ^ (n as u32).wrapping_mul(0x85EB_CA6B);
        for j in j0..j1 {
            let y = 0.5 * (ly[j] + ly[j + 1]);
            for i in i0..i1 {
                let q = t.erste as usize + j * t.nu() + i;
                let z = w.stand[q];
                if z == WEG || w.a.fuell[q] == Fuell::Leer {
                    continue;
                }
                let x = 0.5 * (lx[i] + lx[i + 1]);
                let e = sqrt((x - pu) * (x - pu) + (y - pv) * (y - pv) + tief * tief);
                if e > weit {
                    continue;
                }
                let e = e * deckung;
                let neu = match w.a.fuell[q] {
                    Fuell::Stoff => {
                        if e < naechste.0 {
                            naechste = (e, q);
                        }
                        if e > s / 0.62 {
                            continue;
                        }
                        let e = e * (0.62 + 0.76 * rauschen(x, y, 1.3, salz));
                        stufe(z, e, r, s, t.rolle == Rolle::Decke)
                    }
                    _ if e < r => WEG,
                    Fuell::Scheibe => if e < SCHEIBE[1] * c { RISS } else if e < SCHEIBE[0] * c { SCHALE.max(z) } else { z },
                    _ => if e < TUER * c { RISS } else { z },
                };
                if neu > z {
                    w.stand[q] = neu;
                    f.geaendert = true;
                    if neu == WEG && w.a.fuell[q] == Fuell::Stoff {
                        f.weg.push(q as u32);
                    }
                }
            }
        }
    }
    // (however small it is: the tile it went off at feels it)
    if let (_, q @ 0..) = naechste && q != usize::MAX && f.weg.is_empty() && ladung > 0.02 {
        weiter(w, q, &mut f);
    }
    w.neu |= f.geaendert;
    f
}

/// a tile's next state
fn weiter(w: &mut Werk, q: usize, f: &mut Folge) {
    if w.stand[q] != WEG {
        w.stand[q] += 1;
        f.geaendert = true;
        if w.stand[q] == WEG && w.a.fuell[q] == Fuell::Stoff {
            f.weg.push(q as u32);
        }
    }
}

/// where a far burst was, about a building's middle and its floor
pub fn fern(mitte: P, null: Vec3, ort: Vec3, ladung: f64) -> Treffer {
    let k = |v: f64| (v * 25.0).clamp(-32000.0, 32000.0) as i16;
    Treffer { ort: [k(ort.x - null.x - mitte.0 as f64), k(ort.y - null.y), k(ort.z - null.z - mitte.1 as f64)], art: VON_SPRENGUNG, mass: (c_von(ladung) * 16.0 + 0.5).clamp(1.0, 255.0) as u8 }
}

/// the panes broken from afar: `stand` a byte a tile (landstrich::aufbau::Stand as a number); `mitte`: Haus::x, z
pub fn scheiben(a: &Aufbau, mitte: P, fern: &[Treffer], stand: &mut [u8]) {
    for h in fern {
        let p = [mitte.0 + h.ort[0] as f32 * 0.04, h.ort[1] as f32 * 0.04, mitte.1 + h.ort[2] as f32 * 0.04];
        let c = h.mass as f32 / 16.0;
        let [weit, nah] = if h.art == VON_KUGEL { [0.45, 0.30] } else { SCHEIBE.map(|s| s * c) };
        for t in &a.tafeln {
            let [pu, pv, tief] = t.darin(p);
            let (lx, ly) = (a.linien_x(t), a.linien_y(t));
            let quer = weit * weit - tief * tief;
            if quer <= 0.0 || pu < -weit || pv < -weit || pu > lx[lx.len() - 1] + weit || pv > ly[ly.len() - 1] + weit {
                continue;
            }
            // (on the side away from it fewer)
            let deckung = if t.rolle == Rolle::Aussen && tief > 0.3 && h.art != VON_KUGEL { 1.35 } else { 1.0 };
            for j in 0..t.nv() {
                for i in 0..t.nu() {
                    let q = t.nr(i, j);
                    if a.fuell[q] != Fuell::Scheibe || stand[q] >= RISS {
                        continue;
                    }
                    let m = [0.5 * (lx[i] + lx[i + 1]) - pu, 0.5 * (ly[j] + ly[j + 1]) - pv];
                    let e = deckung * sqrt(m[0] * m[0] + m[1] * m[1] + tief * tief);
                    if e < nah {
                        stand[q] = RISS;
                    } else if e < weit {
                        stand[q] = stand[q].max(SCHALE);
                    }
                }
            }
        }
    }
}

/// the tile of a building nearest to a place (at most so far away)
pub(super) fn naechste(w: &Werk, p: [f32; 3], weit: f32) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for (t, b) in w.a.tafeln.iter().zip(&w.blatt) {
        if (0..3).any(|k| p[k] < b.lo[k] - weit || p[k] > b.hi[k] + weit) {
            continue;
        }
        let [x, y, tief] = t.darin(p);
        let dick = t.dick[0] + t.dick[1];
        let ab = (tief - 0.5 * dick).abs() - 0.5 * dick;
        if ab < weit && best.is_none_or(|b| ab < b.0) && let Some((i, j)) = w.a.kachel(t, x, y) {
            let q = t.nr(i, j);
            if w.stand[q] != WEG && w.a.fuell[q] != Fuell::Leer {
                best = Some((ab, q));
            }
        }
    }
    best.map(|b| b.1)
}

/// what a wall takes from a shell's way through steel (mm for each metre of it)
fn haelt(b: Bauart) -> f64 {
    match b {
        Bauart::Ziegel => 45.0,
        Bauart::Stein => 60.0,
        Bauart::Beton => 130.0,
        Bauart::Fachwerk | Bauart::Holz => 20.0,
        Bauart::Leicht => 18.0,
        Bauart::Blech | Bauart::Glasbau => 25.0,
    }
}

/// a shell as a building sees it
#[derive(Clone, Copy, Debug)]
pub struct Schuss {
    /// mm; what it goes through (mm of steel)
    pub kaliber: f64,
    pub durchschlag: f64,
    /// it bursts at what it meets; so far behind the first wall or roof it met (m)
    pub scharf: bool,
    pub verzug: f64,
}

/// how a shell's way through a building ends
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flugende {
    /// stopped, or its fuse went off: so far along its way, which way the surface looks there
    Halt { t: f64, normal: Vec3 },
    /// it came out again: so far along its way, what it still goes through
    Durch { t: f64, rest: f64 },
}

/// where a ray is inside a wing's box (its walls, up to its ridge)
fn kasten(t: &landstrich::typen::Trakt, o: [f32; 3], d: [f32; 3]) -> Option<[f32; 2]> {
    let (u, v) = t.innen(o[0], o[2]);
    let (du, dv) = (d[2] * t.hin.0 - d[0] * t.hin.1, d[0] * t.hin.0 + d[2] * t.hin.1);
    let (mut a, mut b) = (0.0f32, f32::MAX);
    for (p, r, lo, hi) in [(u, du, -0.5 * t.breit - 0.3, 0.5 * t.breit + 0.3), (v, dv, -0.5 * t.tief - 0.3, 0.5 * t.tief + 0.3), (o[1], d[1], t.ab - 0.2, t.first() + 1.2)] {
        if r.abs() < 1e-6 {
            if p < lo || p > hi {
                return None;
            }
            continue;
        }
        let (x, y) = ((lo - p) / r, (hi - p) / r);
        (a, b) = (a.max(x.min(y)), b.min(x.max(y)));
    }
    (a <= b).then_some([a, b])
}

/// the buildings about a place, the nearest first: how far their walls are away (0: over it)
pub(crate) fn haeuser_um(land: Land, x: f64, z: f64, r: f32) -> Vec<(f32, HausNr)> {
    let l = land.0;
    let (x, z) = (x as f32, z as f32);
    let mut out: Vec<(f32, HausNr)> = Vec::new();
    let mut hier: Vec<u32> = Vec::new();
    for n in l.ortskorb.kasten([x - r, z - r, x + r, z + r]) {
        let o = &l.orte[n as usize];
        hier.clear();
        let schritte = (2.0 * r / 50.0) as i32 + 1;
        let an = |i: i32| -r + 2.0 * r * i as f32 / schritte as f32;
        for i in 0..=schritte {
            for k in 0..=schritte {
                hier.extend_from_slice(o.haeuser_bei(x + an(i), z + an(k)));
            }
        }
        hier.sort_unstable();
        hier.dedup();
        for &h in &hier {
            let q = &o.bestand.haeuser[h as usize];
            let (dx, dz) = (x - o.x, z - o.z);
            let weit = r + q.r;
            if (q.x - dx) * (q.x - dx) + (q.z - dz) * (q.z - dz) > weit * weit {
                continue;
            }
            let ab = o.bestand.teile(q).iter().map(|t| {
                let (u, v) = t.innen(dx, dz);
                let (a, b) = ((u.abs() - 0.5 * t.breit).max(0.0), (v.abs() - 0.5 * t.tief).max(0.0));
                sqrt(a * a + b * b)
            }).fold(f32::MAX, f32::min);
            if ab < r {
                out.push((ab, (n as u16, h)));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out
}

/// the building whose walls are about a place
pub fn haus_an(land: Land, x: f64, z: f64, rand: f32) -> Option<HausNr> {
    let l = land.0;
    let (x, z) = (x as f32, z as f32);
    let mut best: Option<(f32, HausNr)> = None;
    for &n in l.ortskorb.an(x, z) {
        let o = &l.orte[n as usize];
        for &h in o.haeuser_bei(x, z) {
            let q = &o.bestand.haeuser[h as usize];
            let (dx, dz, weit) = (x - o.x - q.x, z - o.z - q.z, q.r + rand + 0.5);
            if dx * dx + dz * dz > weit * weit {
                continue;
            }
            for t in o.bestand.teile(q) {
                let w = wand(t, x - o.x, z - o.z);
                if w > -rand && best.is_none_or(|b| w > b.0) {
                    best = Some((w, (n as u16, h)));
                }
            }
        }
    }
    best.map(|b| b.1)
}

impl Zerstoerung {
    /// a burst at a place: its charge (kg TNT); a shell without one: its bore (m); `nr` seeds what chance decides
    pub fn treffer(&mut self, l: Land, ort: Vec3, _richtung: Vec3, ladung: f64, kaliber: f64, nr: u32) {
        if ladung <= 0.0 {
            return self.einschlag(l, ort, 1000.0 * kaliber);
        }
        let c = c_von(ladung);
        for (n, (ab, haus)) in haeuser_um(l, ort.x, ort.z, SCHEIBE[0] * c).into_iter().enumerate() {
            if !bricht(l, haus) {
                continue;
            }
            // (over it: how far it is from the roof counts)
            let o = &l.0.orte[haus.0 as usize];
            let h = &o.bestand.haeuser[haus.1 as usize];
            let null = hausgrund(l, haus)[1];
            let ueber = (ort.y - null) as f32 - o.bestand.teile(h).iter().map(|t| t.first()).fold(0.0, f32::max);
            let weit = sqrt(ab * ab + ueber.max(0.0) * ueber.max(0.0));
            if weit > SCHEIBE[0] * c {
                continue;
            }
            if weit < FERN * c + 0.3 {
                let s = Sprengung { haus, ort, ladung: ladung as f32, nr };
                // (the one it went off at: the shells of the next tick see the hole)
                if n == 0 { self.wirken(l, s) } else { self.offen.push_back(s) }
            } else {
                self.klirren(haus, fern((h.x, h.z), Vec3::new(o.x as f64, null, o.z as f64), ort, ladung));
            }
        }
    }

    /// panes of a building far from a burst, or under a bullet
    fn klirren(&mut self, haus: HausNr, h: Treffer) {
        if let Some(w) = self.arbeit.get_mut(&haus) {
            scheiben(&w.a, w.mitte, &[h], &mut w.stand);
        }
        let s = self.haeuser.entry(haus).or_default();
        // (the same place again and again breaks nothing new)
        if s.fern.iter().any(|f| f.art == h.art && f.mass >= h.mass && (0..3).all(|k| (f.ort[k] as i32 - h.ort[k] as i32).abs() < 25)) {
            return;
        }
        if s.fern.len() >= FERNE {
            // (worked into the tiles: Werk::mit does that whenever it is made)
            self.voll.push_back(haus);
            if s.fern.len() >= 2 * FERNE {
                return;
            }
        }
        s.fern.push(h);
        self.lauf += 1;
        s.lauf = self.lauf;
        self.frisch.push(haus);
    }

    /// a burst at one building, now
    pub(super) fn wirken(&mut self, l: Land, s: Sprengung) {
        let offen = self.haeuser.get(&s.haus).is_some_and(|h| h.klasse >= super::Klasse::DachWeg);
        let takt = self.takt;
        let w = self.werk(l, s.haus);
        let p = w.hinein(s.ort);
        let drin = w.im_raum(p);
        let f = sprengen(w, p, s.ladung, s.nr, offen);
        let n = w.stand.len();
        self.schuld += n / 5;
        let w = self.werk(l, s.haus);
        if !f.geaendert {
            return;
        }
        let holz = w.a.tafeln.iter().any(|t| liegt(t.rolle) && stoff(t.bauart).brennt);
        let dach = f.weg.iter().any(|q| liegt(w.a.tafeln[w.a.tafel_von(*q as usize)].rolle));
        if !f.weg.is_empty() {
            self.loesen(l, s.haus, &f.weg, Some((s.ort, s.ladung)), takt);
            self.pruefen(s.haus, takt + 2);
        }
        if offen && drin && s.ladung > 1.0 {
            let w = self.werk(l, s.haus);
            let v = super::tragwerk::wackeln(w, p, 1.5 * c_von(s.ladung as f64), s.nr);
            if !v.is_empty() {
                for q in &v {
                    w.stand[*q as usize] = WEG;
                }
                w.neu = true;
                self.loesen(l, s.haus, &v, None, takt);
                self.pruefen(s.haus, takt + 6);
            }
        }
        if holz && (drin || dach) {
            self.vielleicht_feuer(l, s.haus, s.ladung, s.nr);
        }
    }

    /// a shell without a charge, a bullet (mm)
    pub fn einschlag(&mut self, l: Land, ort: Vec3, kaliber: f64) {
        let Some(haus) = haus_an(l, ort.x, ort.z, 0.6).filter(|h| bricht(l, *h)) else { return };
        let o = &l.0.orte[haus.0 as usize];
        let h = &o.bestand.haeuser[haus.1 as usize];
        let leicht = o.bestand.teile(h).iter().any(|t| !stoff(landstrich::aufbau::bauart(t, h.art)).schwer);
        if kaliber < KANONE && !leicht {
            // (its panes alone; whether it met one is seen when its tiles are asked for)
            let null = hausgrund(l, haus)[1];
            let mut t = fern((h.x, h.z), Vec3::new(o.x as f64, null, o.z as f64), ort, 1.0);
            t.art = VON_KUGEL;
            return self.klirren(haus, t);
        }
        let takt = self.takt;
        let w = self.werk(l, haus);
        let p = w.hinein(ort);
        let Some(q) = naechste(w, p, 0.5) else { return };
        let mut f = Folge { weg: Vec::new(), geaendert: false };
        if w.a.fuell[q] == Fuell::Scheibe {
            if w.stand[q] < RISS {
                (w.stand[q], w.neu) = (RISS, true);
            }
        } else if kaliber < KANONE {
            if !stoff(w.a.tafeln[w.a.tafel_von(q)].bauart).schwer {
                let k = self.kugeln.entry((haus, q as u32)).or_insert(0);
                *k += 1;
                if *k >= KUGELN {
                    self.kugeln.remove(&(haus, q as u32));
                    let w = self.werk(l, haus);
                    (w.stand[q], w.neu) = (WEG, true);
                    f.weg.push(q as u32);
                }
                if self.kugeln.len() > 2000 {
                    self.kugeln.clear();
                }
            }
        } else {
            durchloechern(w, q, kaliber, &mut f);
        }
        if !f.weg.is_empty() {
            self.loesen(l, haus, &f.weg, Some((ort, 0.05)), takt);
            self.pruefen(haus, takt + 2);
        }
    }

    /// ... and on through the ones behind it, as they stand wall to wall in a street
    pub fn weg(&mut self, l: Land, o: Vec3, d: Vec3, grob: f64, s: &Schuss) -> Option<Flugende> {
        let mut s = *s;
        let mut ende = self.flug(l, o, d, grob, &s)?;
        for _ in 0..4 {
            let Flugende::Durch { t, rest } = ende else { break };
            s.durchschlag = rest;
            match self.flug(l, o, d, t, &s) {
                Some(Flugende::Durch { t: t2, .. }) if t2 <= t + 0.01 => break,
                Some(e) => ende = e,
                None => break,
            }
        }
        Some(ende)
    }

    /// a shell comes to a building at `grob` m of its way `d` from `o`: how it goes on in there (None: there is no building of tiles).  What it goes
    /// through has holes from now on
    pub fn flug(&mut self, l: Land, o: Vec3, d: Vec3, grob: f64, s: &Schuss) -> Option<Flugende> {
        let p = o + d * (grob + 0.25);
        let haus = haus_an(l, p.x, p.z, 0.9).filter(|h| bricht(l, *h))?;
        let takt = self.takt;
        let w = self.werk(l, haus);
        let (a, r) = (w.hinein(o), [d.x as f32, d.y as f32, d.z as f32]);
        if a[1] + grob as f32 * r[1] < -0.3 {
            // (the ground beside it, its foundation)
            return None;
        }
        let (ein, aus) = w.trakte.iter().filter_map(|t| kasten(t, a, r)).fold((f32::MAX, 0.0f32), |k, x| (k.0.min(x[0]), k.1.max(x[1])));
        if ein > aus || grob as f32 + 0.8 < ein {
            return None;
        }
        // ---- the sheets in its way, the nearest first; the floor on the ground
        let mut wege: Vec<(f32, usize, f32)> = Vec::new();
        for t in &w.a.tafeln {
            let n = t.aussen();
            let dn = -(r[0] * n[0] + r[1] * n[1] + r[2] * n[2]);
            if dn.abs() < 1e-4 {
                continue;
            }
            let [x, y, tief] = t.darin(a);
            let s = -tief / dn;
            if s < -0.05 || s > aus + 0.6 {
                continue;
            }
            let du = r[0] * t.u[0] + r[1] * t.u[1] + r[2] * t.u[2];
            let dv = r[0] * t.v[0] + r[1] * t.v[1] + r[2] * t.v[2];
            if let Some((i, j)) = w.a.kachel(t, x + du * s, y + dv * s) {
                let q = t.nr(i, j);
                if w.stand[q] != WEG && w.a.fuell[q] != Fuell::Leer {
                    wege.push((s, q, dn));
                }
            }
        }
        wege.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let boden = if r[1] < -1e-3 { (0.02 - a[1]) / r[1] } else { f32::MAX };
        let mut f = Folge { weg: Vec::new(), geaendert: false };
        let mut rest = s.durchschlag;
        let mut zuendet = f32::MAX;
        let mut ende = None;
        let mut waende = 0;
        for (t, q, dn) in wege {
            if t > zuendet.min(boden) {
                break;
            }
            let k = w.a.tafel_von(q);
            let b = w.a.tafeln[k];
            let n = b.aussen();
            let n = Vec3::new(n[0] as f64, n[1] as f64, n[2] as f64) * if dn > 0.0 { 1.0 } else { -1.0 };
            if w.a.fuell[q] == Fuell::Scheibe {
                if w.stand[q] < RISS {
                    (w.stand[q], f.geaendert) = (RISS, true);
                }
                continue;
            }
            if s.scharf && zuendet == f32::MAX {
                if s.verzug <= 0.0 {
                    ende = Some(Flugende::Halt { t: t as f64, normal: n });
                    break;
                }
                zuendet = t + s.verzug as f32;
            } else if !s.scharf {
                rest -= haelt(b.bauart) * (b.dick[0] + b.dick[1]) as f64 / (dn.abs() as f64).max(0.25) * if w.stand[q] >= RISS { 0.6 } else { 1.0 };
                waende += 1;
                if rest <= 0.0 || waende > 4 {
                    ende = Some(Flugende::Halt { t: t as f64, normal: n });
                    break;
                }
            }
            if s.kaliber >= KANONE {
                durchloechern(w, q, s.kaliber.max(if s.scharf { 60.0 } else { 0.0 }), &mut f);
            }
        }
        if ende.is_none() && zuendet.min(boden) < aus + 0.6 || ende.is_none() && zuendet < f32::MAX {
            ende = Some(Flugende::Halt { t: zuendet.min(boden) as f64, normal: Vec3::Y });
        }
        w.neu |= f.geaendert;
        if !f.weg.is_empty() {
            self.loesen(l, haus, &f.weg, None, takt);
            self.pruefen(haus, takt + 2);
        }
        Some(ende.unwrap_or(Flugende::Durch { t: aus as f64 + 0.05, rest }))
    }
}

/// a shell's hole: from a tank's bore on a tile is gone, an automatic cannon's takes a step
fn durchloechern(w: &mut Werk, q: usize, kaliber: f64, f: &mut Folge) {
    if w.a.fuell[q] == Fuell::Stoff && kaliber >= 60.0 {
        if w.stand[q] != WEG {
            w.stand[q] = WEG;
            f.weg.push(q as u32);
            f.geaendert = true;
        }
    } else {
        weiter(w, q, f);
    }
    w.neu |= f.geaendert;
}

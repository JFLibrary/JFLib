// wegweiser -- (wave 5, part 2) the way through the town's roads: from a place on a lane to the lanes beside a goal (netz.rs), and
// what a passenger would say on the way there ("Die nächste links")
//
// Nothing is kept: the way follows from where the car is and where it wants to go, so a save has nothing of it and a wrong turn needs
// no word.  A search looks at every lane once (some hundred); whoever asks does it twice a second.

use alloc::vec::Vec;

use physics::math::sincos;
use physics::Vec3;

use crate::netz::{Netz, Richtung, Stueck};

/// a turn costs so many metres more than it is long: a way with fewer of them is the better one to tell
const ECKE: f64 = 12.0;
/// turning round at a dead end, or on the road, is the last choice
const WENDE: f64 = 90.0;

/// a place on a lane
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Platz {
    pub spur: u16,
    pub s: f64,
}

/// the way to a goal
#[derive(Clone, Debug, PartialEq)]
pub struct Strecke {
    /// metres to drive
    pub laenge: f64,
    /// the ways through the junctions, in their order
    pub wege: Vec<u16>,
}

/// what comes next on the way
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weisung {
    /// metres to the goal
    pub rest: f64,
    /// the next junction: how far, which way through it (None: no junction before the goal)
    pub kreuzung: Option<(f64, u16)>,
    /// the first junction one does not go straight over: how far, which way through it
    pub abbiegen: Option<(f64, u16)>,
    /// the way leads in the other direction
    pub wenden: bool,
}

/// the piece of road under a car that looks along `gier`: the nearest lane or way it could be driving on
pub fn stueck_bei(n: &Netz, ort: Vec3, gier: f64, weit: f64) -> Option<(Stueck, f64)> {
    let (s, c) = sincos(gier);
    let q = [ort.x, ort.z];
    let mut best: Option<(f64, Stueck, f64)> = None;
    let spuren = (0..n.spuren.len()).map(|i| Stueck::Spur(i as u16));
    let wege = (0..n.wege.len()).map(|i| Stueck::Weg(i as u16));
    for st in spuren.chain(wege) {
        let w = n.weg(st);
        let nah = w.naechster(q);
        if nah.abstand > weit {
            continue;
        }
        let (_, d) = w.bei(nah.s);
        // (its direction [dx, dz]; the car's is [-sin, -cos])
        let gleich = -s * d[0] - c * d[1];
        if gleich < 0.3 {
            continue;
        }
        let wert = nah.abstand + 3.0 * (1.0 - gleich);
        if best.is_none_or(|b| wert < b.0) {
            best = Some((wert, st, nah.s));
        }
    }
    best.map(|b| (b.1, b.2))
}

/// the lanes one drives on to a place beside the road (both directions of its street), the place along them, and how far off it is
pub fn spuren_bei(n: &Netz, ort: Vec3) -> (Vec<Platz>, f64) {
    let q = [ort.x, ort.z];
    let alle: Vec<(f64, Platz)> = n.spuren.iter().enumerate().map(|(i, sp)| {
        let nah = sp.weg.naechster(q);
        (nah.abstand, Platz { spur: i as u16, s: nah.s })
    }).collect();
    let min = alle.iter().fold(f64::INFINITY, |a, x| a.min(x.0));
    (alle.into_iter().filter(|x| x.0 < min + 5.5).map(|x| x.1).collect(), min)
}

/// the shortest way over the net (None: there is none)
pub fn strecke(n: &Netz, von: (Stueck, f64), ziele: &[Platz]) -> Option<Strecke> {
    let zahl = n.spuren.len();
    // per lane: the way driven when one enters it, the way of the junction one came over
    let mut an = alloc::vec![f64::INFINITY; zahl];
    let mut ueber = alloc::vec![u16::MAX; zahl];
    let mut fertig = alloc::vec![false; zahl];
    // (the best goal so far: its cost, its lane, whether it lies ahead on the first lane)
    let mut best: Option<(f64, u16, bool)> = None;
    let mut erste: Option<u16> = None;
    let ecke = |w: u16| match n.wege[w as usize].art {
        Richtung::Gerade => 0.0,
        Richtung::Wende => WENDE,
        _ => ECKE,
    };
    let (start, s0) = match von.0 {
        Stueck::Spur(i) => (i, von.1),
        Stueck::Weg(w) => {
            erste = Some(w);
            (n.wege[w as usize].nach, von.1 - n.laenge(von.0))
        }
    };
    for z in ziele.iter().filter(|z| z.spur == start && z.s >= s0 - 2.0) {
        if best.is_none_or(|b| z.s - s0 < b.0) {
            best = Some(((z.s - s0).max(0.0), start, true));
        }
    }
    // the first lane's end
    let mut offen: Vec<(f64, u16)> = Vec::new();
    offen.push((n.laenge(Stueck::Spur(start)) - s0, start));
    while let Some(k) = (0..offen.len()).min_by(|&a, &b| offen[a].0.total_cmp(&offen[b].0)) {
        let (d, i) = offen.swap_remove(k);
        if best.is_some_and(|b| b.0 <= d) {
            break;
        }
        for w in n.weiter(i) {
            let nach = n.wege[w as usize].nach;
            let da = d + n.laenge(Stueck::Weg(w)) + ecke(w);
            if fertig[nach as usize] || da >= an[nach as usize] {
                continue;
            }
            an[nach as usize] = da;
            ueber[nach as usize] = w;
            offen.push((da + n.laenge(Stueck::Spur(nach)), nach));
            for z in ziele.iter().filter(|z| z.spur == nach) {
                if best.is_none_or(|b| da + z.s < b.0) {
                    best = Some((da + z.s, nach, false));
                }
            }
        }
        if i != start || an[i as usize].is_finite() {
            fertig[i as usize] = true;
        }
    }
    let (_, ziel, gleich) = best?;
    let mut wege = Vec::new();
    if !gleich {
        let mut i = ziel;
        loop {
            let w = ueber[i as usize];
            if w == u16::MAX || wege.len() > zahl {
                return None;
            }
            wege.push(w);
            i = n.wege[w as usize].von;
            if i == start {
                break;
            }
        }
        wege.reverse();
    }
    // (the metres without what the corners were weighed with)
    let s1 = ziele.iter().filter(|z| z.spur == ziel).map(|z| z.s).fold(f64::INFINITY, f64::min);
    let mut laenge = -s0;
    let mut hier = start;
    for &w in &wege {
        laenge += n.laenge(Stueck::Spur(hier)) + n.laenge(Stueck::Weg(w));
        hier = n.wege[w as usize].nach;
    }
    laenge += if s1.is_finite() { s1 } else { 0.0 };
    if let Some(w) = erste {
        wege.insert(0, w);
    }
    Some(Strecke { laenge: laenge.max(0.0), wege })
}

/// what comes next for a car on its way to a goal beside the road (None: it is on no road, or there is no way)
pub fn weisung(n: &Netz, ort: Vec3, gier: f64, ziel: Vec3) -> Option<Weisung> {
    let (ziele, neben) = spuren_bei(n, ziel);
    let vor = stueck_bei(n, ort, gier, 9.0).and_then(|v| strecke(n, v, &ziele).map(|s| (v, s)));
    let zurueck = stueck_bei(n, ort, gier + core::f64::consts::PI, 9.0).and_then(|v| strecke(n, v, &ziele).map(|s| (v, s)));
    let (v, s, wenden) = match (vor, zurueck) {
        (Some(a), Some(b)) if b.1.laenge + WENDE < a.1.laenge => (b.0, b.1, true),
        (Some(a), _) => (a.0, a.1, false),
        (None, Some(b)) => (b.0, b.1, true),
        (None, None) => return None,
    };
    let rest = s.laenge + if neben > 12.0 { neben } else { 0.0 };
    let mut w = Weisung { rest, kreuzung: None, abbiegen: None, wenden };
    // how far each junction is from here
    let (mut weit, mut hier) = match v.0 {
        Stueck::Spur(i) => (-v.1, Some(i)),
        Stueck::Weg(_) => (-v.1, None),
    };
    for (k, &x) in s.wege.iter().enumerate() {
        if let Some(i) = hier {
            weit += n.laenge(Stueck::Spur(i));
        }
        // (the junction the car is in: what comes after it counts)
        if !(k == 0 && matches!(v.0, Stueck::Weg(_))) {
            if w.kreuzung.is_none() {
                w.kreuzung = Some((weit, x));
            }
            if n.wege[x as usize].art != Richtung::Gerade {
                w.abbiegen = Some((weit, x));
                break;
            }
        }
        weit += n.laenge(Stueck::Weg(x));
        hier = Some(n.wege[x as usize].nach);
    }
    Some(w)
}

/// the street a way leads into
pub fn strasse_nach(n: &Netz, weg: u16) -> &str {
    &n.spuren[n.wege[weg as usize].nach as usize].strasse
}

// bild_land/haeuser/bogen -- walls with openings that are no rectangles: arches round and pointed, roses, their stepped surrounds, tracery; what runs
// round a building of any number of sides.  What is where is worked out in landstrich::kirchenbau; here it only becomes faces.
//
//   wand            a wall (or a gable: its top edge is a line of any shape) with holes in it
//   gewaende        the faces between two outlines of a hole: a surround before the wall, a splayed reveal, a portal's steps
//   scheibe         what fills it, a picture for each of its lights
//   masswerk        bars of stone: mullions, a small arch over each light, circles
//   umlauf          a moulding round a building, mitred at its corners
//   pfeiler, lisene, eckquader, rundbogenfries

use alloc::vec::Vec;

use landstrich::kirchenbau::{Form, Oeffnung};
use landstrich::math::{cos, sin};

use super::farben::Fach;
use super::form::{einheit, kreuz, minus, plus, wurzel, Bauplatz, Muster, Rahmen, V};
use super::stoffe::GLATT;
use super::wand::Bild;
use crate::bild_land::Stoff;

/// a material and how it takes its colour
pub type Kleid = (Stoff, Muster);

/// how many pieces an arch has
fn teile(o: &Oeffnung, nah: bool) -> usize {
    match o.form {
        Form::Gerade => 1,
        Form::Kreis if !nah => 10,
        _ if !nah => 4,
        Form::Kreis => 20,
        _ => if o.halb > 1.6 { 14 } else { 10 },
    }
}

/// its outline from the left foot over the arch to the right one, so much larger than it is (its foot stays); a circle all the way round
pub fn zug(o: &Oeffnung, mehr: f32, n: usize) -> Vec<[f32; 2]> {
    let h = o.halb + mehr;
    let bogen = |i: usize, n: usize| -> [f32; 2] {
        let t = i as f32 / n as f32;
        match o.form {
            Form::Gerade => [if i == 0 { -h } else { h }, o.kaempfer + mehr],
            Form::Kreis => { let w = core::f32::consts::PI * (1.0 - 2.0 * t); [h * cos(w), o.kaempfer + h * sin(w)] }
            Form::Rund => { let w = core::f32::consts::PI * (1.0 - t); [h * cos(w), o.kaempfer + h * sin(w).max(0.0)] }
            Form::Flach(k) | Form::Spitz(k) => {
                // (even steps along the arch: by its angle; both halves are arcs of a radius)
                let spitz = matches!(o.form, Form::Spitz(_));
                let r = if spitz { 2.0 * o.halb * k } else { 0.5 * o.halb * (1.0 + k * k) / k } + mehr;
                if spitz {
                    let c = r - h;
                    let ganz = landstrich::math::atan2(wurzel((r * r - c * c).max(0.0)), c);
                    let q = 1.0 - (2.0 * t - 1.0).abs();
                    let w = ganz * q;
                    let s = if t <= 0.5 { -1.0 } else { 1.0 };
                    [s * (r * cos(w) - c), o.kaempfer + r * sin(w)]
                } else {
                    let ganz = landstrich::math::atan2(h, wurzel((r * r - h * h).max(0.0)));
                    let w = ganz * (2.0 * t - 1.0);
                    [r * sin(w), o.kaempfer + r * cos(w) - wurzel((r * r - h * h).max(0.0))]
                }
            }
        }
    };
    let mut p = Vec::with_capacity(n + 3);
    if !matches!(o.form, Form::Kreis) {
        p.push([-h, o.unten]);
    }
    p.extend((0..=n).map(|i| bogen(i, n)));
    if !matches!(o.form, Form::Kreis) {
        p.push([h, o.unten]);
    }
    for q in &mut p {
        q[0] += o.x;
    }
    p
}

/// between which heights a line of points lies at x (it runs from the left to the right)
fn an_linie(p: &[[f32; 2]], x: f32) -> f32 {
    for w in p.windows(2) {
        if x >= w[0][0] - 1e-4 && x <= w[1][0] + 1e-4 {
            let l = w[1][0] - w[0][0];
            return if l < 1e-5 { w[0][1].max(w[1][1]) } else { w[0][1] + (w[1][1] - w[0][1]) * ((x - w[0][0]) / l).clamp(0.0, 1.0) };
        }
    }
    p.last().map_or(0.0, |q| q[1])
}

/// a wall from its foot to a line (from the left to the right), the heights over `null`; `mehr`: its holes are cut so much larger than the openings
#[allow(clippy::too_many_arguments)]
pub fn wand(bp: &mut Bauplatz, s: &Rahmen, null: f32, kleid: Kleid, unten: f32, oben: &[[f32; 2]], loecher: &[(Oeffnung, f32)], vor: f32) {
    wand_mit(bp, s, null, kleid, unten, oben, loecher, vor, true);
}

/// the same; `nah`: its arches as round as one sees them near by (farther off as few pieces as `gewaende` has there)
#[allow(clippy::too_many_arguments)]
pub fn wand_mit(bp: &mut Bauplatz, s: &Rahmen, null: f32, kleid: Kleid, unten: f32, oben: &[[f32; 2]], loecher: &[(Oeffnung, f32)], vor: f32, nah: bool) {
    if oben.len() < 2 {
        return;
    }
    let (x0, x1) = (oben[0][0], oben[oben.len() - 1][0]);
    if let (false, Muster::Farbe(f)) = (nah, kleid.1) && loecher.iter().all(|(o, mehr)| o.form == Form::Gerade && *mehr == 0.0) {
        return wand_in_lagen(bp, s, null, kleid.0, f, unten, oben, loecher, vor);
    }
    // ---- the holes' upper and lower edges
    struct Rand {
        x: [f32; 2],
        oben: Vec<[f32; 2]>,
        unten: Vec<[f32; 2]>,
    }
    let mut raender: Vec<Rand> = loecher.iter().map(|(o, mehr)| {
        let n = teile(o, nah);
        if o.form == Form::Kreis {
            let z = zug(o, *mehr, n);
            let h = n / 2;
            // (from the left over its top, then below back)
            let mut unten: Vec<[f32; 2]> = z[h..].to_vec();
            unten.reverse();
            return Rand { x: [z[0][0], z[h][0]], oben: z[..=h].to_vec(), unten };
        }
        let z = zug(o, *mehr, n);
        let a = z[0][0];
        let e = z[z.len() - 1][0];
        Rand { x: [a, e], oben: z[1..z.len() - 1].to_vec(), unten: alloc::vec![[a, o.unten], [e, o.unten]] }
    }).collect();
    raender.sort_by(|a, b| a.unten[0][1].total_cmp(&b.unten[0][1]));
    let mut x: Vec<f32> = oben.iter().map(|p| p[0]).collect();
    for r in &raender {
        x.extend(r.oben.iter().chain(&r.unten).map(|p| p[0]));
    }
    x.retain(|x| *x >= x0 && *x <= x1);
    x.sort_unstable_by(f32::total_cmp);
    x.dedup_by(|a, b| (*a - *b).abs() < 2e-3);
    for w in x.windows(2) {
        let (a, e) = (w[0], w[1]);
        let m = 0.5 * (a + e);
        let mut u = [unten; 2];
        let mut stueck = |u: [f32; 2], o: [f32; 2]| {
            if o[0] - u[0] < 3e-3 && o[1] - u[1] < 3e-3 {
                return;
            }
            let (st, mu) = kleid;
            let v = s.verband(st);
            let q = |x: f32, y: f32| [(x + v[1]) * v[0], y + 60.0];
            let p = |x: f32, y: f32| s.p(x, null + y, vor);
            let n = s.d(0.0, 0.0, 1.0);
            // (its neighbours end at other heights: a hair over theirs, or the light shines through the seam)
            let (a, e) = (if a > x0 + 0.01 { a - 1.5e-3 } else { a }, if e < x1 - 0.01 { e + 1.5e-3 } else { e });
            if o[0] - u[0] < 3e-3 {
                bp.wand(st, mu, &[p(a, u[0]), p(e, u[1]), p(e, o[1])], n, &[q(a, u[0]), q(e, u[1]), q(e, o[1])]);
            } else if o[1] - u[1] < 3e-3 {
                bp.wand(st, mu, &[p(a, u[0]), p(e, u[1]), p(a, o[0])], n, &[q(a, u[0]), q(e, u[1]), q(a, o[0])]);
            } else {
                bp.wand(st, mu, &[p(a, u[0]), p(e, u[1]), p(e, o[1]), p(a, o[0])], n, &[q(a, u[0]), q(e, u[1]), q(e, o[1]), q(a, o[0])]);
            }
        };
        for r in raender.iter().filter(|r| m > r.x[0] && m < r.x[1]) {
            let lo = [an_linie(&r.unten, a), an_linie(&r.unten, e)];
            if lo[0] > u[0] || lo[1] > u[1] {
                stueck(u, lo);
            }
            u = [an_linie(&r.oben, a), an_linie(&r.oben, e)];
        }
        // (at a step of its top edge the piece belongs to the side it lies on)
        let o = [an_linie(oben, a + 1e-3), an_linie(oben, e - 1e-3)];
        stueck(u, o);
    }
}

/// the sides of rectangular holes from farther off: whole planes through all that stand over or beside each other -- in between them they are within the
/// wall, where nobody sees them; `oben`: the wall's upper edge
pub fn laibungen_weit(bp: &mut Bauplatz, s: &Rahmen, null: f32, loecher: &[(Oeffnung, f32)], oben: &[[f32; 2]], tief: f32, f: Fach) {
    let m = Muster::Farbe(f);
    // (each: where its plane lies, from where to where it goes)
    let sammeln = |v: &mut Vec<([f32; 3], bool)>, ort: f32, von: f32, bis: f32, seite: bool, geht: &dyn Fn(f32, f32) -> bool| {
        match v.iter_mut().find(|q| q.1 == seite && (q.0[0] - ort).abs() < 0.02 && geht(q.0[2], von)) {
            Some(q) => (q.0[1], q.0[2]) = (q.0[1].min(von), q.0[2].max(bis)),
            None => v.push(([ort, von, bis], seite)),
        }
    };
    let steht = |a: f32, e: f32, h: f32| oben.iter().filter(|p| p[0] > a && p[0] < e).all(|p| p[1] > h) && an_linie(oben, a.min(e)).min(an_linie(oben, a.max(e))) > h;
    let (mut auf, mut quer) = (Vec::new(), Vec::new());
    let mut sortiert: Vec<&Oeffnung> = loecher.iter().map(|o| &o.0).collect();
    sortiert.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.unten.total_cmp(&b.unten)));
    for o in sortiert {
        let (u, h) = (o.unten, o.scheitel());
        for d in [false, true] {
            sammeln(&mut auf, o.x + if d { o.halb } else { -o.halb }, u, h, d, &|_, _| true);
        }
        // (their upper sides nobody sees from the ground or from the air)
        sammeln(&mut quer, u, o.x - o.halb, o.x + o.halb, false, &|a, e| steht(a, e, u + 0.05));
    }
    for ([x, u, h], rechts) in auf {
        bp.wand(GLATT, m, &[s.p(x, null + u, 0.0), s.p(x, null + h, 0.0), s.p(x, null + h, -tief), s.p(x, null + u, -tief)], s.d(if rechts { -1.0 } else { 1.0 }, 0.0, 0.0), &[[0.0; 2]; 4]);
    }
    for ([y, a, e], _) in quer {
        bp.wand(GLATT, m, &[s.p(a, null + y, 0.0), s.p(e, null + y, 0.0), s.p(e, null + y, -tief), s.p(a, null + y, -tief)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
    }
}

/// the top of a broken wall from farther off, its points shared
pub fn kante_weit(bp: &mut Bauplatz, s: &Rahmen, null: f32, oben: &[[f32; 2]], tief: f32, f: Fach) {
    let m = bp.netz(GLATT);
    let k = m.0.len() as u32;
    let richtung = |i: usize| { let (a, b) = (oben[i.min(oben.len() - 2)], oben[i.min(oben.len() - 2) + 1]); let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l = wurzel(dx * dx + dy * dy).max(1e-4); [-dy / l, dx / l] };
    for (i, p) in oben.iter().enumerate() {
        let (a, b) = (richtung(i.saturating_sub(1)), richtung(i));
        let n = einheit(s.d(a[0] + b[0], a[1] + b[1], 0.0));
        for t in [0.0, -tief] {
            m.0.push(s.p(p[0], null + p[1], t));
            m.1.push(n);
            m.2.push(f.mitte(p[0]));
        }
    }
    for i in 0..oben.len() as u32 - 1 {
        let (a, b) = (k + 2 * i, k + 2 * i + 2);
        m.3.extend([a, a + 1, b + 1, a, b + 1, b]);
    }
}

/// a wall whose holes are rectangles from farther off, in as few pieces as go: upright ones between its holes from the ground to the top, level ones over
/// and under them all along it.  They cross each other in one plane and one colour: nobody sees that
#[allow(clippy::too_many_arguments)]
fn wand_in_lagen(bp: &mut Bauplatz, s: &Rahmen, null: f32, st: Stoff, f: Fach, unten: f32, oben: &[[f32; 2]], loecher: &[(Oeffnung, f32)], vor: f32) {
    // (its upper edge without points on a straight line)
    let mut linie: Vec<[f32; 2]> = Vec::with_capacity(oben.len());
    for (i, p) in oben.iter().enumerate() {
        if i > 0 && i + 1 < oben.len() {
            let (a, b) = (linie[linie.len() - 1], oben[i + 1]);
            let l = b[0] - a[0];
            if l > 1e-3 && (a[1] + (b[1] - a[1]) * (p[0] - a[0]) / l - p[1]).abs() < 0.015 {
                continue;
            }
        }
        linie.push(*p);
    }
    let oben = &linie[..];
    let (x0, x1) = (oben[0][0], oben[oben.len() - 1][0]);
    let hoechstens = oben.iter().fold(unten, |a, p| a.max(p[1]));
    let n = s.d(0.0, 0.0, 1.0);
    let v = s.verband(st);
    let netz = bp.netz(st);
    let anf = netz.0.len();
    let links = { let (a, b, c) = (s.p(0.0, 0.0, 0.0), s.p(1.0, 0.0, 0.0), s.p(1.0, 1.0, 0.0)); let q = kreuz(minus(b, a), minus(c, a)); q[0] * n[0] + q[2] * n[2] < 0.0 };
    // (one plane, one light, the colour by the way along it: a corner is one point for all who meet there)
    let mut wo: Vec<[f32; 2]> = Vec::new();
    let mut stueck = |x: [f32; 2], u: f32, o: [f32; 2]| {
        let mut ecke = |x: f32, y: f32| -> u32 {
            if let Some(k) = wo.iter().rposition(|q| (q[0] - x).abs() + (q[1] - y).abs() < 2e-3) {
                return (anf + k) as u32;
            }
            wo.push([x, y]);
            netz.0.push(s.p(x, null + y, vor));
            netz.1.push(n);
            netz.2.push(f.mitte((x + v[1]) * v[0]));
            (anf + wo.len() - 1) as u32
        };
        let (l, r) = (o[0] - u > 3e-3, o[1] - u > 3e-3);
        if x[1] - x[0] < 2e-3 || !l && !r {
            return;
        }
        let (a, b) = (ecke(x[0], u), ecke(x[1], u));
        let mut drei = |a: u32, b: u32, c: u32| netz.3.extend(if links { [a, c, b] } else { [a, b, c] });
        match (l, r) {
            (true, true) => { let (c, d) = (ecke(x[1], o[1]), ecke(x[0], o[0])); drei(a, b, c); drei(a, c, d); }
            (true, false) => { let d = ecke(x[0], o[0]); drei(a, b, d); }
            _ => { let c = ecke(x[1], o[1]); drei(a, b, c); }
        }
    };
    // ---- where holes are along it
    let mut spalten: Vec<[f32; 2]> = loecher.iter().map(|(o, _)| [(o.x - o.halb).max(x0), (o.x + o.halb).min(x1)]).collect();
    spalten.sort_by(|a, b| a[0].total_cmp(&b[0]));
    spalten.dedup_by(|b, a| { let zusammen = b[0] <= a[1] + 0.02; if zusammen { a[1] = a[1].max(b[1]); } zusammen });
    // ---- the upright pieces between them
    let mut von = x0;
    for bis in spalten.iter().copied().chain([[x1; 2]]) {
        let mut x: Vec<f32> = oben.iter().map(|p| p[0]).filter(|x| *x > von + 2e-3 && *x < bis[0] - 2e-3).collect();
        x.insert(0, von);
        x.push(bis[0]);
        for w in x.windows(2) {
            stueck([w[0], w[1]], unten, [an_linie(oben, w[0] + 1e-3), an_linie(oben, w[1] - 1e-3)]);
        }
        von = bis[1];
    }
    if spalten.is_empty() {
        return;
    }
    // ---- the level ones
    let mut y: Vec<f32> = loecher.iter().flat_map(|(o, _)| [o.unten, o.scheitel()]).filter(|h| *h > unten + 0.01 && *h < hoechstens - 0.01).collect();
    y.extend([unten, hoechstens]);
    y.sort_unstable_by(f32::total_cmp);
    y.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    // (where its top edge crosses a layer's: a corner)
    let mut knicke: Vec<f32> = oben.iter().map(|p| p[0]).chain(spalten.iter().flatten().copied()).collect();
    for w in oben.windows(2) {
        for h in &y {
            let (a, b) = (w[0][1] - h, w[1][1] - h);
            if a * b < 0.0 {
                knicke.push(w[0][0] + (w[1][0] - w[0][0]) * a / (a - b));
            }
        }
    }
    for l in y.windows(2) {
        let m = 0.5 * (l[0] + l[1]);
        let hier: Vec<[f32; 2]> = loecher.iter().filter(|(o, _)| o.unten < m && o.scheitel() > m).map(|(o, _)| [o.x - o.halb, o.x + o.halb]).collect();
        let mut x: Vec<f32> = knicke.iter().copied().chain(hier.iter().flatten().copied()).filter(|q| *q >= spalten[0][0] - 1e-3 && *q <= spalten[spalten.len() - 1][1] + 1e-3).collect();
        x.sort_unstable_by(f32::total_cmp);
        x.dedup_by(|a, b| (*a - *b).abs() < 2e-3);
        // (from where a whole one goes, to where at least)
        let mut ganz: Option<[f32; 2]> = None;
        for w in x.windows(2) {
            let q = 0.5 * (w[0] + w[1]);
            let o = [an_linie(oben, w[0] + 1e-3).min(l[1]), an_linie(oben, w[1] - 1e-3).min(l[1])];
            let loch = hier.iter().any(|h| q > h[0] && q < h[1]);
            let spalte = spalten.iter().any(|h| q > h[0] && q < h[1]);
            if !loch && o[0].min(o[1]) > l[1] - 5e-3 {
                match &mut ganz {
                    Some(g) if spalte => g[1] = w[1],
                    None if spalte => ganz = Some([w[0], w[1]]),
                    _ => {}
                }
                continue;
            }
            if let Some(g) = ganz.take() {
                stueck(g, l[0], [l[1]; 2]);
            }
            if !loch && spalte {
                stueck([w[0], w[1]], l[0], o.map(|h| h.max(l[0])));
            }
        }
        if let Some(g) = ganz {
            stueck(g, l[0], [l[1]; 2]);
        }
    }
}

/// the faces between a hole's outlines, one after the other: (so much larger than it is, so far before the wall)
#[allow(clippy::too_many_arguments)]
pub fn gewaende(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, stufen: &[[f32; 2]], (st, m): Kleid, nah: bool) {
    let n = teile(o, nah);
    for w in stufen.windows(2) {
        let (a, b) = (zug(o, w[0][0], n), zug(o, w[1][0], n));
        let (dm, db) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let breit = wurzel(dm * dm + db * db).max(1e-4);
        let mut weg = 0.0f32;
        for i in 0..a.len() - 1 {
            let (dx, dy) = (a[i + 1][0] - a[i][0], a[i + 1][1] - a[i][1]);
            let l = wurzel(dx * dx + dy * dy);
            if l < 1e-4 {
                continue;
            }
            // (outwards: to the left of its way)
            let aus = [-dy / l, dx / l];
            let nn = [aus[0] * db / breit, aus[1] * db / breit, -dm / breit];
            let p = |q: [f32; 2], v: f32| s.p(q[0], null + q[1], v);
            bp.wand(st, m, &[p(a[i], w[0][1]), p(a[i + 1], w[0][1]), p(b[i + 1], w[1][1]), p(b[i], w[1][1])], s.d(nn[0], nn[1], nn[2]), &[[weg, 0.0], [weg + l, 0.0], [weg + l, breit], [weg, breit]]);
            weg += l;
        }
    }
}

/// a sill that falls outwards, from a hole's glass to before the wall
#[allow(clippy::too_many_arguments)]
pub fn sohle(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, mehr: f32, tief: f32, vor: f32, (st, m): Kleid) {
    let h = o.halb + mehr + 0.06;
    let (y, d) = (null + o.unten, 0.09f32);
    let f = 0.35 * (tief + vor);
    let q = [[0.0, 0.0], [2.0 * h, 0.0], [2.0 * h, tief + vor], [0.0, tief + vor]];
    bp.wand(st, m, &[s.p(o.x - h, y - f, vor), s.p(o.x + h, y - f, vor), s.p(o.x + h - 0.06, y, -tief), s.p(o.x - h + 0.06, y, -tief)], einheit(s.d(0.0, 1.0, 0.35)), &q);
    bp.wand(st, m, &[s.p(o.x - h, y - f - d, vor), s.p(o.x + h, y - f - d, vor), s.p(o.x + h, y - f, vor), s.p(o.x - h, y - f, vor)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * h, 0.0], [2.0 * h, d], [0.0, d]]);
    bp.wand(st, m, &[s.p(o.x - h, y - f - d, vor), s.p(o.x + h, y - f - d, vor), s.p(o.x + h, y - f - d - 0.03, 0.0), s.p(o.x - h, y - f - d - 0.03, 0.0)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
    for (x, r) in [(o.x - h, -1.0f32), (o.x + h, 1.0)] {
        bp.wand(st, m, &[s.p(x, y - f - d - 0.03, 0.0), s.p(x, y - f - d, vor), s.p(x, y - f, vor), s.p(x, y - 0.2 * f, 0.0)], s.d(r, 0.0, 0.0), &[[0.0; 2]; 4]);
    }
}

/// what fills a hole, `b` before the wall: a picture for each of its `lichter`
#[allow(clippy::too_many_arguments)]
pub fn scheibe(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, b: f32, bild: Bild, lichter: usize, nah: bool) {
    let je = 2.0 * o.halb / lichter.max(1) as f32;
    let y0 = if o.form == Form::Kreis { o.kaempfer - o.halb } else { o.unten };
    // (a light's picture is 1.5 x 5 m: as broad as it is, so high of it, that its circles stay round)
    scheiben(bp, s, null, o, b, bild, lichter, ((o.scheitel() - y0) / je * 0.30).min(1.0), nah);
}

/// one picture over all of it, from its lowest to its highest point
#[allow(clippy::too_many_arguments)]
pub fn scheibe_ganz(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, b: f32, bild: Bild, nah: bool) {
    scheiben(bp, s, null, o, b, bild, 1, 1.0, nah);
}

#[allow(clippy::too_many_arguments)]
fn scheiben(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, b: f32, bild: Bild, lichter: usize, bis: f32, nah: bool) {
    let je = 2.0 * o.halb / lichter.max(1) as f32;
    let (y0, y1) = (if o.form == Form::Kreis { o.kaempfer - o.halb } else { o.unten }, o.scheitel());
    let nn = bild.normale(s.d(0.0, 0.0, 1.0));
    streifen(o, 0.0, lichter, nah, &mut |a, e, u, h| {
        let licht = ((0.5 * (a + e) - o.x + o.halb) / je) as i32 as f32;
        let q = |x: f32, y: f32| bild.an(((x - o.x + o.halb) / je - licht).clamp(0.0, 1.0), ((y - y0) / (y1 - y0)).clamp(0.0, 1.0) * bis);
        bp.flaeche(bild.stoff(), &[s.p(a, null + u[0], b), s.p(e, null + u[1], b), s.p(e, null + h[1], b), s.p(a, null + h[0], b)], nn, &[q(a, u[0]), q(e, u[1]), q(e, h[1]), q(a, h[0])]);
    });
}

/// the same of one material: a niche's back, the dark behind louvres, a pane from afar; `mehr` larger than the opening
#[allow(clippy::too_many_arguments)]
pub fn fuellung(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, mehr: f32, b: f32, (st, m): Kleid, nah: bool) {
    let v = s.verband(st);
    // (from afar in one piece: every such outline is convex)
    let n = teile(o, nah);
    if !nah && n + if o.form == Form::Kreis { 0 } else { 3 } <= 12 && matches!(m, Muster::Farbe(_)) {
        let z = zug(o, mehr, n);
        let z = if o.form == Form::Kreis { &z[..n] } else { &z[..] };
        let p: Vec<V> = z.iter().map(|q| s.p(q[0], null + q[1], b)).collect();
        bp.wand(st, m, &p, s.d(0.0, 0.0, 1.0), &alloc::vec![[0.0; 2]; p.len()]);
        return;
    }
    streifen(o, mehr, 1, nah, &mut |a, e, u, h| {
        let q = |x: f32, y: f32| [(x + v[1]) * v[0], y + 60.0];
        bp.wand(st, m, &[s.p(a, null + u[0], b), s.p(e, null + u[1], b), s.p(e, null + h[1], b), s.p(a, null + h[0], b)], s.d(0.0, 0.0, 1.0), &[q(a, u[0]), q(e, u[1]), q(e, h[1]), q(a, h[0])]);
    });
}

/// a hole in upright strips: from x to x, its lower edge there and there, its upper one
fn streifen(o: &Oeffnung, mehr: f32, lichter: usize, nah: bool, f: &mut dyn FnMut(f32, f32, [f32; 2], [f32; 2])) {
    let n = teile(o, nah);
    let z = zug(o, mehr, n);
    let h = o.halb + mehr;
    let (rand, unten): (Vec<[f32; 2]>, Vec<[f32; 2]>) = if o.form == Form::Kreis {
        let mut u = z[n / 2..].to_vec();
        u.reverse();
        (z[..=n / 2].to_vec(), u)
    } else {
        (z[1..z.len() - 1].to_vec(), alloc::vec![[o.x - h, o.unten], [o.x + h, o.unten]])
    };
    let mut x: Vec<f32> = rand.iter().map(|p| p[0]).chain((0..=lichter).map(|i| o.x - h + 2.0 * h * i as f32 / lichter.max(1) as f32)).collect();
    x.sort_unstable_by(f32::total_cmp);
    x.dedup_by(|a, b| (*a - *b).abs() < 2e-3);
    for w in x.windows(2) {
        f(w[0], w[1], [an_linie(&unten, w[0]), an_linie(&unten, w[1])], [an_linie(&rand, w[0]), an_linie(&rand, w[1])]);
    }
}

/// a bar along a line of points before a wall: its face and its two sides
#[allow(clippy::too_many_arguments)]
pub fn stabzug(bp: &mut Bauplatz, s: &Rahmen, null: f32, p: &[[f32; 2]], halb: f32, [von, bis]: [f32; 2], (st, m): Kleid) {
    let mut weg = 0.0f32;
    let n = p.len();
    let nr = |i: usize, k: usize| -> [f32; 2] { let (dx, dy) = (p[k][0] - p[i][0], p[k][1] - p[i][1]); let l = wurzel(dx * dx + dy * dy).max(1e-5); [-dy / l, dx / l] };
    // (square to both its neighbours at each point)
    let quer: Vec<[f32; 2]> = (0..n).map(|i| {
        let (a, b) = (nr(i.max(1) - 1, i.max(1)), nr(i.min(n - 2), i.min(n - 2) + 1));
        let q = [a[0] + b[0], a[1] + b[1]];
        let l = (0.5 * (q[0] * q[0] + q[1] * q[1])).max(0.3);
        [q[0] / l, q[1] / l]
    }).collect();
    for i in 0..n - 1 {
        let l = wurzel((p[i + 1][0] - p[i][0]) * (p[i + 1][0] - p[i][0]) + (p[i + 1][1] - p[i][1]) * (p[i + 1][1] - p[i][1]));
        let e = |k: usize, t: f32, b: f32| s.p(p[k][0] + quer[k][0] * halb * t, null + p[k][1] + quer[k][1] * halb * t, b);
        // (its face is narrower than its back: a bevel on both sides)
        let q = [[weg, 0.0], [weg + l, 0.0], [weg + l, 2.0 * halb], [weg, 2.0 * halb]];
        bp.wand(st, m, &[e(i, -0.5, bis), e(i + 1, -0.5, bis), e(i + 1, 0.5, bis), e(i, 0.5, bis)], s.d(0.0, 0.0, 1.0), &q);
        for t in [-1.0f32, 1.0] {
            let c = nr(i, i + 1);
            bp.wand(st, m, &[e(i, 0.5 * t, bis), e(i + 1, 0.5 * t, bis), e(i + 1, t, von), e(i, t, von)], einheit(s.d(0.85 * c[0] * t, 0.85 * c[1] * t, 0.5)), &q);
        }
        weg += l;
    }
}

/// tracery in a pointed or round window: mullions, an arch over each light, a circle or three over them
#[allow(clippy::too_many_arguments)]
pub fn masswerk(bp: &mut Bauplatz, s: &Rahmen, null: f32, o: &Oeffnung, lichter: usize, b: f32, kleid: Kleid) {
    let dick = (0.052 * o.halb + 0.030).min(0.13);
    let (von, bis) = (b, b + 1.5 * dick + 0.05);
    // ---- a frame along the opening
    let n = teile(o, true);
    stabzug(bp, s, null, &zug(o, -0.8 * dick, n), dick, [von, bis], kleid);
    if o.form == Form::Kreis {
        // (a rose: spokes, a ring in its middle, an arc between two spokes)
        let zahl = lichter.max(6);
        let kreis = |r: f32, n: usize| -> Vec<[f32; 2]> { (0..=n).map(|i| { let w = i as f32 * core::f32::consts::TAU / n as f32; [o.x + r * cos(w), o.kaempfer + r * sin(w)] }).collect() };
        stabzug(bp, s, null, &kreis(0.28 * o.halb, 12), dick, [von, bis], kleid);
        for i in 0..zahl {
            let w = (i as f32 + 0.5) * core::f32::consts::TAU / zahl as f32;
            let an = |r: f32, w: f32| [o.x + r * cos(w), o.kaempfer + r * sin(w)];
            stabzug(bp, s, null, &[an(0.28 * o.halb, w), an(0.74 * o.halb, w)], 0.8 * dick, [von, bis - 0.01], kleid);
            let (a, e) = (w, w + core::f32::consts::TAU / zahl as f32);
            let p: Vec<[f32; 2]> = (0..=6).map(|k| { let t = k as f32 / 6.0; let q = 1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0); an(o.halb * (0.74 + 0.17 * q), a + (e - a) * t) }).collect();
            stabzug(bp, s, null, &p, 0.7 * dick, [von, bis - 0.02], kleid);
        }
        return;
    }
    if lichter < 2 {
        return;
    }
    let je = 2.0 * o.halb / lichter as f32;
    // (the lights end below the springing: the head has room for its circles)
    let spitze = Oeffnung { x: 0.0, halb: 0.5 * je - 0.5 * dick, unten: o.unten, kaempfer: o.kaempfer - 0.10 * o.halb, form: if matches!(o.form, Form::Rund) { Form::Rund } else { Form::Spitz(0.95) } };
    for i in 1..lichter {
        let x = o.x - o.halb + je * i as f32;
        stabzug(bp, s, null, &[[x, o.unten], [x, spitze.kaempfer]], dick, [von, bis], kleid);
    }
    let kopf = spitze.scheitel();
    for i in 0..lichter {
        let q = Oeffnung { x: o.x - o.halb + je * (i as f32 + 0.5), ..spitze };
        let z = zug(&q, 0.0, 8);
        stabzug(bp, s, null, &z[1..z.len() - 1], dick, [von, bis - 0.012], kleid);
    }
    // ---- the head: as large a circle as fits between the lights' arches and the great one, two smaller ones beside it over four lights
    let mut kreise: Vec<[f32; 3]> = Vec::new();
    let oben = o.scheitel();
    match lichter {
        2 => { let r = (0.36 * (oben - kopf + 0.35 * je)).min(0.46 * o.halb); kreise.push([o.x, oben - 1.55 * r - dick, r]); }
        3 => { let r = (0.36 * (oben - kopf)).min(0.33 * o.halb); kreise.push([o.x, oben - 1.7 * r - dick, r]); for t in [-1.0f32, 1.0] { kreise.push([o.x + t * 0.5 * je, kopf + 0.15 * r, 0.78 * r]); } }
        _ => { let r = (0.33 * (oben - kopf)).min(0.40 * o.halb); kreise.push([o.x, oben - 1.65 * r - dick, r]); for t in [-1.0f32, 1.0] { kreise.push([o.x + t * je, kopf + 0.30 * r, 0.70 * r]); } }
    }
    for [x, y, r] in kreise {
        if r < 0.12 {
            continue;
        }
        let n = if r > 0.4 { 16 } else { 12 };
        let p: Vec<[f32; 2]> = (0..=n).map(|i| { let w = i as f32 * core::f32::consts::TAU / n as f32; [x + r * cos(w), y + r * sin(w)] }).collect();
        stabzug(bp, s, null, &p, 0.85 * dick, [von, bis - 0.006], kleid);
        if r > 0.28 {
            // (four small arcs in it)
            for i in 0..4 {
                let w = (i as f32 + 0.5) * core::f32::consts::FRAC_PI_2;
                let (cx, cy, k) = (x + 0.44 * r * cos(w), y + 0.44 * r * sin(w), 0.44 * r);
                let p: Vec<[f32; 2]> = (0..=6).map(|i| { let q = w - 1.75 + 3.5 * i as f32 / 6.0; [cx + k * cos(q), cy + k * sin(q)] }).collect();
                stabzug(bp, s, null, &p, 0.55 * dick, [von, bis - 0.03], kleid);
            }
        }
    }
}

/// a moulding round a building: its corners in the frame r (a, b), seen from above against the clock as b runs away from a; `profil` from below, (out, up)
#[allow(clippy::too_many_arguments)]
pub fn umlauf(bp: &mut Bauplatz, r: &Rahmen, ecken: &[[f32; 2]], y: f32, profil: &[[f32; 2]], (st, m): Kleid, da: &dyn Fn(usize) -> bool) {
    let n = ecken.len();
    if n < 3 {
        return;
    }
    let mut flaeche = 0.0f32;
    for i in 0..n {
        let (p, q) = (ecken[i], ecken[(i + 1) % n]);
        flaeche += p[0] * q[1] - q[0] * p[1];
    }
    let dreh = if flaeche > 0.0 { 1.0f32 } else { -1.0 };
    let aus = |i: usize| -> [f32; 2] { let (p, q) = (ecken[i % n], ecken[(i + 1) % n]); let (dx, dy) = (q[0] - p[0], q[1] - p[1]); let l = wurzel(dx * dx + dy * dy).max(1e-5); [dreh * dy / l, -dreh * dx / l] };
    // (how a corner moves when its two sides move out by one)
    let ecke: Vec<[f32; 2]> = (0..n).map(|i| { let (a, b) = (aus(i + n - 1), aus(i)); let k = 1.0 + a[0] * b[0] + a[1] * b[1]; if k < 0.2 { b } else { [(a[0] + b[0]) / k, (a[1] + b[1]) / k] } }).collect();
    let mut weg = 0.0f32;
    for i in 0..n {
        let j = (i + 1) % n;
        let l = wurzel((ecken[j][0] - ecken[i][0]) * (ecken[j][0] - ecken[i][0]) + (ecken[j][1] - ecken[i][1]) * (ecken[j][1] - ecken[i][1]));
        if da(i) {
            let a = aus(i);
            let mut hoch = 0.0f32;
            for w in profil.windows(2) {
                let (dv, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
                let b = wurzel(dv * dv + dy * dy);
                if b < 1e-4 {
                    continue;
                }
                let p = |k: usize, q: [f32; 2]| r.p(ecken[k][0] + ecke[k][0] * q[0], y + q[1], ecken[k][1] + ecke[k][1] * q[0]);
                let nn = r.d(a[0] * dy / b, -dv / b, a[1] * dy / b);
                bp.wand(st, m, &[p(i, w[0]), p(j, w[0]), p(j, w[1]), p(i, w[1])], nn, &[[weg - w[0][0], hoch], [weg + l + w[0][0], hoch], [weg + l + w[1][0], hoch + b], [weg - w[1][0], hoch + b]]);
                hoch += b;
            }
        }
        weg += l;
    }
}

/// the corners of a building of n equal sides whose sides stand `a` from its middle; the first side looks to the frame's front
pub fn vieleck(a: f32, n: usize) -> Vec<[f32; 2]> {
    let r = a / cos(core::f32::consts::PI / n as f32);
    (0..n).map(|i| { let w = (i as f32 - 0.5) * core::f32::consts::TAU / n as f32; [r * sin(w), r * cos(w)] }).collect()
}

/// side i of a building between two of its corners as a wall's frame
pub fn seite(r: &Rahmen, ecken: &[[f32; 2]], i: usize) -> Rahmen {
    let (p, q) = (ecken[i], ecken[(i + 1) % ecken.len()]);
    let (e, f) = (r.p(p[0], 0.0, p[1]), r.p(q[0], 0.0, q[1]));
    let m = [0.5 * (e[0] + f[0]), 0.0, 0.5 * (e[2] + f[2])];
    let (dx, dz) = (f[0] - e[0], f[2] - e[2]);
    let l = wurzel(dx * dx + dz * dz).max(1e-5);
    let u = (dx / l, dz / l);
    // (outwards: away from the middle; a runs to the right as one looks at it: as Rahmen::seite has it)
    let v = (-u.1, u.0);
    let aussen = v.0 * (m[0] - r.o[0]) + v.1 * (m[2] - r.o[2]) >= 0.0;
    let (u, v) = if aussen { (u, v) } else { ((-u.0, -u.1), (-v.0, -v.1)) };
    Rahmen { o: m, u, v, a: 0.5 * l, b: 0.0 }
}

/// a strip of wall that stands out: its face goes on in the wall's pattern
#[allow(clippy::too_many_arguments)]
pub fn lisene(bp: &mut Bauplatz, s: &Rahmen, null: f32, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], vor: f32, (st, m): Kleid, oben: bool) {
    let v = s.verband(st);
    let q = |x: f32, y: f32| [(x + v[1]) * v[0], y + 60.0];
    let p = |x: f32, y: f32, b: f32| s.p(x, null + y, b);
    bp.wand(st, m, &[p(x0, y0, vor), p(x1, y0, vor), p(x1, y1, vor), p(x0, y1, vor)], s.d(0.0, 0.0, 1.0), &[q(x0, y0), q(x1, y0), q(x1, y1), q(x0, y1)]);
    for (x, d) in [(x0, -1.0f32), (x1, 1.0)] {
        bp.wand(st, m, &[p(x, y0, 0.0), p(x, y0, vor), p(x, y1, vor), p(x, y1, 0.0)], s.d(d, 0.0, 0.0), &[q(x, y0), q(x + vor, y0), q(x + vor, y1), q(x, y1)]);
    }
    if oben {
        bp.wand(st, m, &[p(x0, y1, vor), p(x1, y1, vor), p(x1, y1 + 0.4 * vor, 0.0), p(x0, y1 + 0.4 * vor, 0.0)], einheit(s.d(0.0, 1.0, 0.4)), &[[x0, 0.0], [x1, 0.0], [x1, vor], [x0, vor]]);
    }
}

/// a row of small round arches under a cornice, hung between two strips: from x0 to x1, its top at y
#[allow(clippy::too_many_arguments)]
pub fn rundbogenfries(bp: &mut Bauplatz, s: &Rahmen, null: f32, [x0, x1]: [f32; 2], y: f32, je: f32, vor: f32, kleid: Kleid) {
    let zahl = ((x1 - x0) / je + 0.5) as usize;
    if zahl == 0 {
        return;
    }
    let je = (x1 - x0) / zahl as f32;
    let (r, h) = (0.38 * je, 0.98 * je);
    let oben = [[x0, y], [x1, y]];
    let loecher: Vec<(Oeffnung, f32)> = (0..zahl).map(|i| (Oeffnung { x: x0 + je * (i as f32 + 0.5), halb: r, unten: y - h, kaempfer: y - h + 0.36 * je, form: Form::Rund }, 0.0)).collect();
    // (each arch: five pieces are enough)
    let (st, m) = kleid;
    let p = |x: f32, y: f32, b: f32| s.p(x, null + y, b);
    let v = s.verband(st);
    let q = |x: f32, y: f32| [(x + v[1]) * v[0], y + 60.0];
    for (o, _) in &loecher {
        let z = zug(o, 0.0, 5);
        let (a, e) = (o.x - 0.5 * je, o.x + 0.5 * je);
        for (l, r) in [(a, o.x - o.halb), (o.x + o.halb, e)] {
            bp.wand(st, m, &[p(l, o.unten, vor), p(r, o.unten, vor), p(r, y, vor), p(l, y, vor)], s.d(0.0, 0.0, 1.0), &[q(l, o.unten), q(r, o.unten), q(r, y), q(l, y)]);
            bp.wand(GLATT, match m { Muster::Farbe(f) | Muster::Meter(f) => Muster::Farbe(f) }, &[p(l, o.unten, vor), p(r, o.unten, vor), p(r, o.unten, 0.0), p(l, o.unten, 0.0)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
        }
        for w in z[1..z.len() - 1].windows(2) {
            bp.wand(st, m, &[p(w[0][0], w[0][1], vor), p(w[1][0], w[1][1], vor), p(w[1][0], y, vor), p(w[0][0], y, vor)], s.d(0.0, 0.0, 1.0), &[q(w[0][0], w[0][1]), q(w[1][0], w[1][1]), q(w[1][0], y), q(w[0][0], y)]);
        }
        for w in z.windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let l = wurzel(dx * dx + dy * dy).max(1e-4);
            bp.wand(GLATT, match m { Muster::Farbe(f) | Muster::Meter(f) => Muster::Farbe(f) }, &[p(w[0][0], w[0][1], vor), p(w[1][0], w[1][1], vor), p(w[1][0], w[1][1], 0.0), p(w[0][0], w[0][1], 0.0)], s.d(dy / l, -dx / l, 0.0), &[[0.0; 2]; 4]);
        }
    }
    let _ = oben;
}

/// the blocks of a corner, a long and a short one by turns, each with a bevel to its joints: the corner at the right end of the wall s, its other wall
/// runs away behind it
#[allow(clippy::too_many_arguments)]
pub fn eckquader(bp: &mut Bauplatz, s: &Rahmen, null: f32, [y0, y1]: [f32; 2], [lang, kurz]: [f32; 2], hoch: f32, (st, m): Kleid, salz: u32) {
    let zahl = ((y1 - y0) / hoch) as usize;
    if zahl == 0 {
        return;
    }
    let h = (y1 - y0) / zahl as f32;
    const V: f32 = 0.030;
    const F: f32 = 0.022;
    let x = s.a;
    for i in 0..zahl {
        let (u, o) = (null + y0 + i as f32 * h + 0.008, null + y0 + (i + 1) as f32 * h - 0.008);
        let w = |k: u32| super::form::wuerfel(salz.wrapping_add(i as u32 * 7), k);
        let (a, b) = if i & 1 == 0 { (lang, kurz) } else { (kurz, lang) };
        let (a, b) = (a * (0.92 + 0.16 * w(1)), b * (0.92 + 0.16 * w(2)));
        let z = [3.7 * i as f32 + 5.0 * w(3), 0.0];
        // (in the frame of s: along it, before it; the other wall's outside is +a)
        for n in 0..2 {
            let p = |l: f32, y: f32, t: f32| if n == 0 { s.p(x + V - l, y, t) } else { s.p(x + t, y, V - l) };
            let nn = |l: f32, y: f32, t: f32| if n == 0 { s.d(-l, y, t) } else { s.d(t, y, -l) };
            let l = if n == 0 { a } else { b };
            let q = |k: f32, y: f32| [z[0] + k, y - u];
            // (its face, its bevels above, below, at its end)
            bp.wand(st, m, &[p(0.0, u + F, V), p(l - F, u + F, V), p(l - F, o - F, V), p(0.0, o - F, V)], nn(0.0, 0.0, 1.0), &[q(0.0, u + F), q(l - F, u + F), q(l - F, o - F), q(0.0, o - F)]);
            let g = match m { Muster::Farbe(f) | Muster::Meter(f) => Muster::Farbe(f) };
            bp.wand(GLATT, g, &[p(0.0, o - F, V), p(l - F, o - F, V), p(l, o, 0.0), p(0.0, o, 0.0)], einheit(nn(0.0, 1.0, 1.0)), &[[0.0; 2]; 4]);
            bp.wand(GLATT, g, &[p(0.0, u + F, V), p(l - F, u + F, V), p(l, u, 0.0), p(0.0, u, 0.0)], einheit(nn(0.0, -1.0, 1.0)), &[[0.0; 2]; 4]);
            bp.wand(GLATT, g, &[p(l - F, u + F, V), p(l - F, o - F, V), p(l, o, 0.0), p(l, u, 0.0)], einheit(nn(1.0, 0.0, 1.0)), &[[0.0; 2]; 4]);
        }
    }
}

/// a buttress before a wall: in steps, each with a slope of dressed stone, its foot broader; its frame: a along the wall, b outwards
#[allow(clippy::too_many_arguments)]
pub fn pfeiler(bp: &mut Bauplatz, s: &Rahmen, null: f32, halb: f32, vor: f32, [unten, oben]: [f32; 2], stufen: usize, wand: Kleid, stein: Kleid, nah: bool) {
    let p = |a: f32, y: f32, b: f32| s.p(a, null + y, b);
    let (st, m) = wand;
    let n = stufen.max(1);
    let (mut u, mut v) = (unten, vor);
    for i in 0..n {
        let nach = if i + 1 == n { 0.0 } else { vor * (1.0 - 0.30 * (i + 1) as f32) };
        let steil = if i + 1 == n { 1.5 } else { 1.9 };
        // (the last slope ends at its height)
        let o = unten + (oben - unten) * match (n, i) { (2, 0) => 0.56, (3, 0) => 0.42, (3, 1) => 0.74, _ => 1.0 } - if i + 1 == n { (v - nach) * steil } else { 0.0 };
        let spitze = o + (v - nach) * steil;
        let q = |x: f32, y: f32| [x, y + 60.0];
        // (its face; its sides up to under the slope)
        bp.wand(st, m, &[p(-halb, u, v), p(halb, u, v), p(halb, o, v), p(-halb, o, v)], s.d(0.0, 0.0, 1.0), &[q(0.0, u), q(2.0 * halb, u), q(2.0 * halb, o), q(0.0, o)]);
        for d in [-1.0f32, 1.0] {
            bp.wand(st, m, &[p(d * halb, u, 0.0), p(d * halb, u, v), p(d * halb, o, v), p(d * halb, spitze, nach), p(d * halb, spitze, 0.0)], s.d(d, 0.0, 0.0), &[q(0.0, u), q(v, u), q(v, o), q(v - nach, spitze), q(0.0, spitze)]);
        }
        // ---- the slope: a slab that stands out a little on three sides
        let (w, t) = if nah { (0.05, 0.10) } else { (0.0, 0.0) };
        let l = wurzel((v - nach) * (v - nach) * (1.0 + steil * steil));
        let nn = einheit(s.d(0.0, 1.0, steil));
        let auf = |a: f32, y: f32, b: f32| plus(p(a, y, b), super::form::mal(nn, t));
        let (tu, bu) = (o - w * steil, v + w);
        bp.wand(stein.0, stein.1, &[auf(-halb - w, tu, bu), auf(halb + w, tu, bu), auf(halb + w, spitze, nach), auf(-halb - w, spitze, nach)], nn, &[[0.0, 0.0], [2.0 * (halb + w), 0.0], [2.0 * (halb + w), l], [0.0, l]]);
        if nah {
            bp.wand(stein.0, stein.1, &[p(-halb - w, tu, bu), p(halb + w, tu, bu), auf(halb + w, tu, bu), auf(-halb - w, tu, bu)], einheit(s.d(0.0, -steil, 1.0)), &[[0.0, 0.0], [2.0 * halb, 0.0], [2.0 * halb, t], [0.0, t]]);
            bp.wand(stein.0, stein.1, &[p(-halb - w, tu, bu), p(halb + w, tu, bu), p(halb + w, tu - 0.02, v), p(-halb - w, tu - 0.02, v)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            for d in [-1.0f32, 1.0] {
                bp.wand(stein.0, stein.1, &[p(d * (halb + w), tu, bu), p(d * (halb + w), spitze, nach), auf(d * (halb + w), spitze, nach), auf(d * (halb + w), tu, bu)], s.d(d, 0.0, 0.0), &[[0.0, 0.0], [l, 0.0], [l, t], [0.0, t]]);
            }
        }
        (u, v) = (o + 0.02, nach);
    }
}

/// a slender pyramid on a block, a knob on its tip: on buttresses, at the foot of a spire
#[allow(clippy::too_many_arguments)]
pub fn fiale(bp: &mut Bauplatz, o: V, u: (f32, f32), halb: f32, [block, helm]: [f32; 2], stein: Kleid, nah: bool) {
    let v = (-u.1, u.0);
    let (st, m) = stein;
    bp.kasten(st, m, o, u, v, [halb, halb], [0.0, block], false);
    let e = |a: f32, b: f32, h: f32| [o[0] + (u.0 * a + v.0 * b), o[1] + h, o[2] + (u.1 * a + v.1 * b)];
    let k = halb * 1.18;
    if nah {
        bp.kasten(st, m, [o[0], o[1] + block - 0.10, o[2]], u, v, [k, k], [0.0, 0.10], true);
    }
    let s = [o[0], o[1] + block + helm, o[2]];
    let ecken = [(-k, k), (k, k), (k, -k), (-k, -k)];
    for i in 0..4 {
        let (a, b) = (ecken[i], ecken[(i + 1) % 4]);
        let (p, q) = (e(a.0, a.1, block), e(b.0, b.1, block));
        let n = einheit(kreuz(minus(q, p), minus(s, p)));
        let n = if n[1] < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
        bp.wand(st, m, &[p, q, s], n, &[[0.0, 0.0], [2.0 * k, 0.0], [k, helm]]);
    }
    if nah {
        let f = match m { Muster::Farbe(f) | Muster::Meter(f) => f };
        bp.dreh(GLATT, f, [s[0], s[1] - 0.16, s[2]], &[[0.03, 0.0], [0.11, 0.08], [0.09, 0.17], [0.0, 0.24]], 6);
    }
}

/// a face of a roof between three or four points, laid in metres with its courses level
pub fn dachflaeche(bp: &mut Bauplatz, p: &[V], (st, m): Kleid) {
    let mut n = [0.0; 3];
    for i in 1..p.len() - 1 {
        n = plus(n, kreuz(minus(p[i], p[0]), minus(p[i + 1], p[0])));
    }
    let n = einheit(n);
    let n = if n[1] < 0.0 { [-n[0], -n[1], -n[2]] } else { n };
    let quer = if n[1] > 0.999 { [1.0, 0.0, 0.0] } else { einheit(kreuz([0.0, 1.0, 0.0], n)) };
    let auf = kreuz(n, quer);
    let auf = if auf[1] < 0.0 { [-auf[0], -auf[1], -auf[2]] } else { auf };
    let q: Vec<[f32; 2]> = p.iter().map(|v| { let d = minus(*v, p[0]); [super::form::punkt(d, quer) + 20.0, super::form::punkt(d, auf)] }).collect();
    bp.wand(st, m, p, n, &q);
}

/// only the colour of a material
pub fn farbe(k: Kleid) -> Fach {
    match k.1 { Muster::Farbe(f) | Muster::Meter(f) => f }
}

/// a shell over a plan that goes over from a square to a circle: rings from below, (radius, height over y, 0 square .. 1 round); `n` a multiple of 8
pub fn schale(bp: &mut Bauplatz, r: &Rahmen, y: f32, ringe: &[[f32; 3]], n: usize, (st, m): Kleid) {
    let strahl: Vec<[f32; 2]> = (0..=n).map(|i| landstrich::math::sin_cos(i as f32 * core::f32::consts::TAU / n as f32)).map(|q| [q.0, q.1]).collect();
    let ort = |g: &[f32; 3], i: usize| -> [f32; 3] {
        let d = strahl[i];
        let q = 1.0 / d[0].abs().max(d[1].abs()).max(1e-3);
        let w = g[0] * (q + (1.0 - q) * g[2]);
        [w * d[0], g[1], w * d[1]]
    };
    let gross = ringe.iter().fold(0.0f32, |a, g| a.max(g[0]));
    let f = match m { Muster::Farbe(f) | Muster::Meter(f) => f };
    let muster = matches!(m, Muster::Meter(_));
    let mut weg = 0.0f32;
    // ---- which way its profile goes at a ring: between its neighbours, but where it has an edge each side its own
    let richtung = |i: usize| -> [f32; 2] { let (a, b) = (&ringe[i], &ringe[i + 1]); let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])).max(1e-4); [(b[0] - a[0]) / l, (b[1] - a[1]) / l] };
    let an = |i: usize, neben: Option<usize>| -> [f32; 2] {
        let a = richtung(i);
        let Some(b) = neben.map(richtung) else { return a };
        if a[0] * b[0] + a[1] * b[1] < 0.45 { a } else { [a[0] + b[0], a[1] + b[1]] }
    };
    for (nr, w) in ringe.windows(2).enumerate() {
        let (a, b) = (&w[0], &w[1]);
        let (von, nach) = (an(nr, nr.checked_sub(1)), an(nr, (nr + 2 < ringe.len()).then_some(nr + 1)));
        let l = wurzel((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        if l < 1e-4 {
            continue;
        }
        // (no piece higher than a colour's field)
        let zahl = if muster { (l / 3.0) as usize + 1 } else { 1 };
        for k in 0..zahl {
            let mi = |t: f32| -> [f32; 3] { core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
            let (g, h) = (mi(k as f32 / zahl as f32), mi((k + 1) as f32 / zahl as f32));
            let je = l / zahl as f32;
            let kurz = weg - (weg / 1.2) as i32 as f32 * 1.2;
            let netz = bp.netz(st);
            let o = netz.0.len() as u32;
            for (t, g, wo) in [(0.0f32, &g, k as f32 / zahl as f32), (je, &h, (k + 1) as f32 / zahl as f32)] {
                let r0 = [von[0] + (nach[0] - von[0]) * wo, von[1] + (nach[1] - von[1]) * wo];
                for i in 0..=n {
                    let p = ort(g, i);
                    // (its normal: across its two directions)
                    let (vor, nach) = (ort(g, if i == 0 { n - 1 } else { i - 1 }), ort(g, if i == n { 1 } else { i + 1 }));
                    let auf = minus(ort(&[g[0] + 0.01 * r0[0], g[1] + 0.01 * r0[1], g[2]], i), p);
                    let nn = einheit(kreuz(auf, minus(nach, vor)));
                    let nn = if nn[0] * strahl[i][0] + nn[2] * strahl[i][1] + 0.3 * nn[1] < 0.0 { [-nn[0], -nn[1], -nn[2]] } else { nn };
                    netz.0.push(r.p(p[0], y + p[1], p[2]));
                    netz.1.push(r.d(nn[0], nn[1], nn[2]));
                    let u = i as f32 * core::f32::consts::TAU / n as f32 * gross;
                    netz.2.push(if muster { f.an(u, kurz + t) } else { f.mitte(u) });
                }
            }
            let z = n as u32 + 1;
            for i in 0..n as u32 {
                let b = o + i;
                netz.3.extend([b, b + 1, b + z + 1, b, b + z + 1, b + z]);
            }
            weg += je;
        }
    }
}

/// what stands on a tower's pole
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Krone {
    Kreuz,
    Hahn,
    /// a pennant of sheet that turns with the wind: whatever is no church
    Fahne,
}

/// what crowns a tower: a knob, a pole, on it a cross, a cock or a pennant
#[allow(clippy::too_many_arguments)]
pub fn spitze(bp: &mut Bauplatz, r: &Rahmen, y: f32, hoch: f32, was: Krone, gold: Fach, eisen: Fach, nah: bool) {
    let o = |y: f32| r.p(0.0, y, 0.0);
    let kugel = 0.115 * hoch;
    bp.rohr(GLATT, eisen, o(y - 0.35), o(y + hoch), [0.022 * hoch, 0.012 * hoch], if nah { 6 } else { 3 });
    let n = if nah { 12 } else { 6 };
    let p: Vec<[f32; 2]> = (0..=6).map(|i| { let w = core::f32::consts::PI * (i as f32 / 6.0 - 0.5); [kugel * cos(w).max(0.0), 0.16 * hoch + kugel * sin(w)] }).collect();
    bp.dreh(GLATT, gold, o(y), &p, n);
    if was != Krone::Kreuz {
        // ---- seen from both sides, flat
        let k = 0.36 * hoch;
        let m = 0.74 * hoch;
        let e = |a: f32, h: f32, b: f32| r.p(a * k, y + m + h * k, b);
        let teile: [&[[f32; 2]]; 5] = [&[[-0.55, 0.05], [-0.10, -0.30], [0.32, -0.12], [0.38, 0.22], [0.0, 0.16]], &[[0.14, 0.12], [0.38, 0.12], [0.62, 0.66], [0.44, 0.78], [0.30, 0.52]], &[[0.60, 0.70], [0.82, 0.60], [0.60, 0.56]], &[[-0.30, 0.02], [-0.62, 0.62], [-0.95, 0.56], [-0.86, 0.10]], &[[-0.04, -0.28], [0.04, -0.28], [0.03, -0.62], [-0.03, -0.62]]];
        let fahne: [&[[f32; 2]]; 3] = [&[[0.04, -0.30], [0.80, -0.22], [0.80, 0.14], [0.04, 0.22]], &[[0.80, -0.22], [1.30, -0.30], [1.05, -0.04], [0.80, -0.04]], &[[0.80, -0.04], [1.05, -0.04], [1.30, 0.22], [0.80, 0.14]]];
        for p in if was == Krone::Hahn { &teile[..] } else { &fahne[..] } {
            for d in [1.0f32, -1.0] {
                let v: Vec<V> = p.iter().map(|q| e(q[0], q[1], 0.02 * d)).collect();
                bp.wand(GLATT, Muster::Farbe(gold), &v, r.d(0.0, 0.0, d), &alloc::vec![[0.0; 2]; p.len()]);
            }
        }
    } else {
        let (d, q) = (0.022 * hoch, 0.17 * hoch);
        bp.kasten(GLATT, Muster::Farbe(gold), o(y), r.u, r.v, [d, d], [0.36 * hoch, hoch], true);
        bp.kasten(GLATT, Muster::Farbe(gold), o(y), r.u, r.v, [q, d], [0.74 * hoch, 0.74 * hoch + 2.0 * d], true);
    }
}

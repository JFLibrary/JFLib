// naht -- (L3, B1; docs/LEISTUNG_PLAN.md) where scorched steel meets another part in one plane (modeltool --gemeinsam)
//
// A wreck's wall is two parts: in front the paint is scorched (texture "burnt" with a wear below 0.85: here and there the old paint is left),
// behind it is burnt out (no paint), or the other way whole.  The cut between them is a straight line, and wherever the pattern has old paint
// at it on the burnt side, or rust on the whole one, one sees that line.  The pattern may lie anywhere on a surface, though: each island of the
// texture coordinates (the triangles that hang together in them) moves by sixteenths of a tile to where the least of its borders shows.  Two
// scorched pieces side by side count too: their patterns run into each other from the start, and must not come apart.  It costs no texture:
// the picture stays, only the coordinates of the vertices are others.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::host::Model;
use crate::texgen_munster::alter_lack;

/// the places tried along u and along v
const STUFEN: usize = 16;
/// a border is asked about every so many metres
const SCHRITT: f64 = 0.1;
/// so often every piece is asked again, the others having moved
const RUNDEN: usize = 4;

#[derive(Clone, Copy, PartialEq)]
enum Art {
    /// (its seed, its wear)
    Angebrannt(u64, f64),
    Ausgebrannt,
    Heil,
    Sonst,
}

fn art(m: &crate::host::MaterialDef) -> Art {
    let Some(t) = &m.texture else { return Art::Sonst };
    match t.kind.as_str() {
        "burnt" if t.wear >= 0.85 || t.color.is_some_and(|c| c[0].max(c[1]).max(c[2]) < 0.2) => Art::Ausgebrannt,
        "burnt" => crate::gemeinsam::teilen(t).map_or(Art::Sonst, |g| Art::Angebrannt(g.farbe.korn(), t.wear)),
        "paint" | "armor_paint" | "camo" | "camo_nato" => Art::Heil,
        _ => Art::Sonst,
    }
}

/// a piece of a border: its length, where it lies in the texture, how much old paint would not show there
struct Rand {
    lang: f64,
    uv: [f64; 2],
    soll: f64,
}

/// the border of two scorched pieces: the two of them, its pieces (length, where each lies in the texture)
struct Paar {
    inseln: [usize; 2],
    proben: Vec<(f64, [[f64; 2]; 2])>,
}

/// an island of the texture coordinates
struct Insel {
    korn: u64,
    wear: f64,
    fest: Vec<Rand>,
    /// its borders with other scorched pieces: which pair, which side of it
    paare: Vec<(usize, usize)>,
    weg: [f64; 2],
}

impl Insel {
    fn lack(&self, uv: [f64; 2], d: [f64; 2]) -> f64 {
        alter_lack(uv[0] + d[0], uv[1] + d[1], self.korn, self.wear)
    }
}

/// an edge of a scorched part as its place knows it: the island, the texture at both ends, the normal, the length
struct Kante {
    insel: usize,
    uv: [[f64; 2]; 2],
    n: geom::Vec3,
    lang: f64,
}

/// the texture coordinates of the parts that change (None: they stay), and over all borders the metres where one sees the line, before and after:
/// to parts of another kind, and between scorched pieces
pub struct Verschoben {
    pub uvs: Vec<Option<Vec<[f64; 2]>>>,
    pub lang: f64,
    pub fremde: [f64; 2],
    pub unter_sich: [f64; 2],
}

fn wurzel(par: &mut [u32], mut a: usize) -> usize {
    while par[a] as usize != a {
        par[a] = par[par[a] as usize];
        a = par[a] as usize;
    }
    a
}

fn teile(lang: f64) -> usize {
    ((lang / SCHRITT) as usize).clamp(1, 400)
}

fn zwischen(a: [f64; 2], b: [f64; 2], f: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
}

/// the metres where one sees a line at the borders to parts of another kind, the island moved by d
fn fremd(i: &Insel, d: [f64; 2]) -> f64 {
    i.fest.iter().map(|s| s.lang * geom::math::abs(i.lack(s.uv, d) - s.soll)).sum()
}

pub fn verschieben(model: &Model) -> Verschoben {
    let arten: Vec<Art> = model.materials.iter().map(art).collect();
    let mut aus = Verschoben { uvs: model.parts.iter().map(|_| None).collect(), lang: 0.0, fremde: [0.0; 2], unter_sich: [0.0; 2] };
    if !arten.iter().any(|a| matches!(a, Art::Angebrannt(..))) {
        return aus;
    }
    let r = |x: f64| geom::math::floor(x * 200.0 + 0.5) as i64;
    let ort = |p: &geom::Vec3| [r(p.x), r(p.y), r(p.z)];
    let eben = |a: &geom::Vec3, b: &geom::Vec3| a.x * b.x + a.y * b.y + a.z * b.z > 0.9;
    // what else stands at a place: burnt out or whole, its normal
    let mut nachbarn: BTreeMap<[i64; 3], Vec<(bool, geom::Vec3)>> = BTreeMap::new();
    for p in &model.parts {
        let a = arten[p.material];
        if a == Art::Ausgebrannt || a == Art::Heil {
            for (x, n) in p.mesh.positions.iter().zip(&p.mesh.normals) {
                nachbarn.entry(ort(x)).or_default().push((a == Art::Heil, *n));
            }
        }
    }
    let mut inseln: Vec<Insel> = Vec::new();
    // the island of each vertex, for the scorched parts
    let mut wessen: Vec<Vec<u32>> = model.parts.iter().map(|_| Vec::new()).collect();
    let mut kanten: BTreeMap<[[i64; 3]; 2], Vec<Kante>> = BTreeMap::new();
    for (nr, p) in model.parts.iter().enumerate() {
        let Art::Angebrannt(korn, wear) = arten[p.material] else { continue };
        let m = &p.mesh;
        let mut par: Vec<u32> = (0..m.positions.len() as u32).collect();
        let mut gleich: BTreeMap<([i64; 3], [i64; 2]), usize> = BTreeMap::new();
        for (k, (x, uv)) in m.positions.iter().zip(&m.uvs).enumerate() {
            let key = (ort(x), uv.map(|c| geom::math::floor(c * 4096.0 + 0.5) as i64));
            let a = *gleich.entry(key).or_insert(k);
            let (a, b) = (wurzel(&mut par, a), wurzel(&mut par, k));
            par[b] = a as u32;
        }
        for t in m.indices.chunks_exact(3) {
            for k in [1, 2] {
                let (a, b) = (wurzel(&mut par, t[0] as usize), wurzel(&mut par, t[k] as usize));
                par[b] = a as u32;
            }
        }
        let mut nummer: BTreeMap<usize, u32> = BTreeMap::new();
        for k in 0..par.len() {
            let w = wurzel(&mut par, k);
            let i = *nummer.entry(w).or_insert_with(|| {
                inseln.push(Insel { korn, wear, fest: Vec::new(), paare: Vec::new(), weg: [0.0; 2] });
                inseln.len() as u32 - 1
            });
            wessen[nr].push(i);
        }
        // the borders to others: edges both ends of which stand at the same neighbour, in its plane
        let an: Vec<[bool; 2]> = m.positions.iter().zip(&m.normals).map(|(x, n)| {
            let da = nachbarn.get(&ort(x)).map_or(&[][..], |v| v.as_slice());
            [false, true].map(|heil| da.iter().any(|(h, q)| *h == heil && eben(n, q)))
        }).collect();
        let mut schon: BTreeMap<[[i64; 3]; 2], ()> = BTreeMap::new();
        for t in m.indices.chunks_exact(3) {
            for (a, b) in [(t[0] as usize, t[1] as usize), (t[1] as usize, t[2] as usize), (t[2] as usize, t[0] as usize)] {
                let (x, y) = (ort(&m.positions[a]), ort(&m.positions[b]));
                if x == y {
                    continue;
                }
                let (a, b, key) = if x < y { (a, b, [x, y]) } else { (b, a, [y, x]) };
                let (p, q) = (m.positions[a], m.positions[b]);
                let lang = geom::math::sqrt((p.x - q.x) * (p.x - q.x) + (p.y - q.y) * (p.y - q.y) + (p.z - q.z) * (p.z - q.z));
                let i = wessen[nr][a] as usize;
                let da = kanten.entry(key).or_default();
                if !da.iter().any(|k| k.insel == i && eben(&k.n, &m.normals[a])) {
                    da.push(Kante { insel: i, uv: [m.uvs[a], m.uvs[b]], n: m.normals[a], lang });
                }
                let soll = match (an[a][0] && an[b][0], an[a][1] && an[b][1]) {
                    (true, _) => 0.0,
                    (_, true) => 1.0,
                    _ => continue,
                };
                if schon.insert(key, ()).is_none() {
                    let n = teile(lang);
                    for k in 0..n {
                        inseln[i].fest.push(Rand { lang: lang / n as f64, uv: zwischen(m.uvs[a], m.uvs[b], (k as f64 + 0.5) / n as f64), soll });
                    }
                }
            }
        }
    }
    // the borders of scorched pieces with each other
    let mut paare: BTreeMap<[usize; 2], Paar> = BTreeMap::new();
    for da in kanten.values() {
        for (k, a) in da.iter().enumerate() {
            for b in &da[k + 1..] {
                if a.insel == b.insel || !eben(&a.n, &b.n) {
                    continue;
                }
                let (a, b) = if a.insel < b.insel { (a, b) } else { (b, a) };
                let paar = paare.entry([a.insel, b.insel]).or_insert_with(|| Paar { inseln: [a.insel, b.insel], proben: Vec::new() });
                let n = teile(a.lang);
                for k in 0..n {
                    let f = (k as f64 + 0.5) / n as f64;
                    paar.proben.push((a.lang / n as f64, [zwischen(a.uv[0], a.uv[1], f), zwischen(b.uv[0], b.uv[1], f)]));
                }
            }
        }
    }
    let paare: Vec<Paar> = paare.into_values().collect();
    for (nr, p) in paare.iter().enumerate() {
        for seite in [0, 1] {
            inseln[p.inseln[seite]].paare.push((nr, seite));
        }
    }
    let unter_sich = |inseln: &[Insel]| -> f64 {
        paare.iter().map(|p| {
            let [a, b] = p.inseln.map(|i| &inseln[i]);
            p.proben.iter().map(|(l, uv)| l * geom::math::abs(a.lack(uv[0], a.weg) - b.lack(uv[1], b.weg))).sum::<f64>()
        }).sum()
    };
    aus.lang = inseln.iter().flat_map(|i| &i.fest).map(|s| s.lang).sum();
    aus.fremde[0] = inseln.iter().map(|i| fremd(i, [0.0; 2])).sum();
    aus.unter_sich[0] = unter_sich(&inseln);
    // each island to its best place (where it is, unless another is better), and again, until none moves any more: the sum only falls
    for _ in 0..RUNDEN {
        let mut bewegt = false;
        for i in 0..inseln.len() {
            // what stands on the other side of its borders now
            let gegen: Vec<(f64, [f64; 2], f64)> = inseln[i].paare.iter().flat_map(|&(nr, seite)| {
                let g = &inseln[paare[nr].inseln[1 - seite]];
                paare[nr].proben.iter().map(move |(l, uv)| (*l, uv[seite], g.lack(uv[1 - seite], g.weg)))
            }).collect();
            let insel = &inseln[i];
            let sieht = |d: [f64; 2]| fremd(insel, d) + gegen.iter().map(|&(l, uv, soll)| l * geom::math::abs(insel.lack(uv, d) - soll)).sum::<f64>();
            let hier = sieht(insel.weg);
            if hier <= 0.02 {
                continue;
            }
            let mut best = (hier, insel.weg);
            for k in 0..STUFEN * STUFEN {
                let d = [k % STUFEN, k / STUFEN].map(|x| x as f64 / STUFEN as f64);
                let s = sieht(d);
                if s < best.0 - 1e-6 {
                    best = (s, d);
                }
            }
            if best.1 != insel.weg {
                inseln[i].weg = best.1;
                bewegt = true;
            }
        }
        if !bewegt {
            break;
        }
    }
    aus.fremde[1] = inseln.iter().map(|i| fremd(i, i.weg)).sum();
    aus.unter_sich[1] = unter_sich(&inseln);
    for (nr, p) in model.parts.iter().enumerate() {
        if wessen[nr].iter().any(|&i| inseln[i as usize].weg != [0.0; 2]) {
            aus.uvs[nr] = Some(p.mesh.uvs.iter().zip(&wessen[nr]).map(|(uv, &i)| {
                let d = inseln[i as usize].weg;
                [uv[0] + d[0], uv[1] + d[1]]
            }).collect());
        }
    }
    aus
}

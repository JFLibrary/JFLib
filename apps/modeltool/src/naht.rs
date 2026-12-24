// naht -- (L3, B1; docs/LEISTUNG_PLAN.md) where scorched steel meets another part in one plane (modeltool --gemeinsam)
//
// A wreck's wall is two parts: in front the paint is scorched (texture "burnt" with a wear below 0.85: here and there the old paint is left),
// behind it is burnt out (no paint), or the other way whole.  The cut between them is a straight line, and wherever the pattern has old paint
// at it on the burnt side, or rust on the whole one, one sees that line.  The pattern may lie anywhere on a surface, though: each island of the
// texture coordinates (the triangles that hang together in them) moves by sixteenths of a tile to where the least of its borders shows.  It
// costs no texture: the picture stays, only the coordinates of the vertices are others.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::host::Model;
use crate::texgen_munster::alter_lack;

/// the places tried along u and along v
const STUFEN: usize = 16;
/// a border is asked about every so many metres
const SCHRITT: f64 = 0.1;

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

/// the texture coordinates of the parts that change (None: they stay), and over all borders the metres where one sees the line, before and after
pub struct Verschoben {
    pub uvs: Vec<Option<Vec<[f64; 2]>>>,
    pub lang: f64,
    pub vorher: f64,
    pub nachher: f64,
}

fn wurzel(par: &mut [u32], mut a: usize) -> usize {
    while par[a] as usize != a {
        par[a] = par[par[a] as usize];
        a = par[a] as usize;
    }
    a
}

pub fn verschieben(model: &Model) -> Verschoben {
    let arten: Vec<Art> = model.materials.iter().map(art).collect();
    let mut aus = Verschoben { uvs: model.parts.iter().map(|_| None).collect(), lang: 0.0, vorher: 0.0, nachher: 0.0 };
    if !arten.iter().any(|a| matches!(a, Art::Angebrannt(..))) {
        return aus;
    }
    let r = |x: f64| geom::math::floor(x * 200.0 + 0.5) as i64;
    let ort = |p: &geom::Vec3| [r(p.x), r(p.y), r(p.z)];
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
    for (nr, p) in model.parts.iter().enumerate() {
        let Art::Angebrannt(korn, wear) = arten[p.material] else { continue };
        let m = &p.mesh;
        // the islands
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
        // the borders: edges both ends of which stand at the same neighbour, in its plane
        let an: Vec<[bool; 2]> = m.positions.iter().zip(&m.normals).map(|(x, n)| {
            let da = nachbarn.get(&ort(x)).map_or(&[][..], |v| v.as_slice());
            [false, true].map(|heil| da.iter().any(|(h, q)| *h == heil && n.x * q.x + n.y * q.y + n.z * q.z > 0.9))
        }).collect();
        let mut raender: BTreeMap<usize, Vec<Rand>> = BTreeMap::new();
        let mut schon: BTreeMap<[[i64; 3]; 2], ()> = BTreeMap::new();
        for t in m.indices.chunks_exact(3) {
            for (a, b) in [(t[0] as usize, t[1] as usize), (t[1] as usize, t[2] as usize), (t[2] as usize, t[0] as usize)] {
                let soll = match (an[a][0] && an[b][0], an[a][1] && an[b][1]) {
                    (true, _) => 0.0,
                    (_, true) => 1.0,
                    _ => continue,
                };
                let (x, y) = (ort(&m.positions[a]), ort(&m.positions[b]));
                if x == y || schon.insert([x.min(y), x.max(y)], ()).is_some() {
                    continue;
                }
                let (p, q) = (m.positions[a], m.positions[b]);
                let lang = geom::math::sqrt((p.x - q.x) * (p.x - q.x) + (p.y - q.y) * (p.y - q.y) + (p.z - q.z) * (p.z - q.z));
                let n = ((lang / SCHRITT) as usize).clamp(1, 400);
                let v = raender.entry(wurzel(&mut par, a)).or_default();
                for k in 0..n {
                    let f = (k as f64 + 0.5) / n as f64;
                    v.push(Rand { lang: lang / n as f64, uv: [0, 1].map(|c| m.uvs[a][c] + (m.uvs[b][c] - m.uvs[a][c]) * f), soll });
                }
            }
        }
        // each island to its best place (where it is, unless another is better)
        let mut weg: BTreeMap<usize, [f64; 2]> = BTreeMap::new();
        for (insel, rand) in &raender {
            let sieht = |d: [f64; 2]| rand.iter().map(|s| s.lang * geom::math::abs(alter_lack(s.uv[0] + d[0], s.uv[1] + d[1], korn, wear) - s.soll)).sum::<f64>();
            let hier = sieht([0.0; 2]);
            let mut best = (hier, [0.0; 2]);
            if hier > 0.02 {
                for k in 1..STUFEN * STUFEN {
                    let d = [k % STUFEN, k / STUFEN].map(|x| x as f64 / STUFEN as f64);
                    let s = sieht(d);
                    if s < best.0 - 1e-6 {
                        best = (s, d);
                    }
                }
            }
            aus.lang += rand.iter().map(|s| s.lang).sum::<f64>();
            aus.vorher += hier;
            aus.nachher += best.0;
            if best.1 != [0.0; 2] {
                weg.insert(*insel, best.1);
            }
        }
        if !weg.is_empty() {
            aus.uvs[nr] = Some((0..m.uvs.len()).map(|k| {
                let d = weg.get(&wurzel(&mut par, k)).copied().unwrap_or([0.0; 2]);
                [m.uvs[k][0] + d[0], m.uvs[k][1] + d[1]]
            }).collect());
        }
    }
    aus
}

// umgebung -- (GAME2 before wave 5, S32) what stands around a mesh of a cell, for its levels of detail (gruppen.rs level_of,
// cellbake.rs cell_lods): a level may move a surface by less than a pixel and still change much of the picture, when the
// surface then goes behind another one or comes before it.  The town is full of surfaces that lie close before others: a
// plinth 4 cm before the wall, beams, frames, boards and letters 1 to 2 cm.
//
//   trennen(&mut cell, &u)    surfaces of two materials in one plane, facing the same way, a step apart: which one was seen
//                             was decided by how the corners' positions round (the plinth of a house whose side is flush with
//                             its neighbour's lies in the plane of the wall; a level's mesh is rounded in its own box, so the
//                             plinth came through without the levels and was gone with them).  The one with the smaller area
//                             in the plane goes HUB out of it (the plinth before its wall, a board before the wall behind);
//                             only where something can be seen of them (nothing within FREI before the plane); the collision is
//                             not touched
//   Umgebung::new(&cell)      the cell's triangles with their materials; nachziehen(&cell) after trennen moved some
//   u.kippt(p, n, q, own)     a point p of a face with the normal n lies at q in a level: does another material's surface that
//                             faces the same way lie between them, or near beyond q (twice as far: the other surface has
//                             levels too)?
//
// Everything in a fixed order, + - * / and the square root in f64: the same on every target.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering};

use game::cellfile::{CellData, CellInstance};
use geom::Vec3;
use geom::math::{abs, floor};

use rt::sync::SpinLock;

use crate::fitgeom::{Tri, boxes_meet, closest_on_triangle, segment_triangle, tri_box};

/// two surfaces at most this far apart (metres) lie in one plane: more than positions in f32 and 16 bits round, less than
/// anything the content sets before something else
pub const EBEN: f64 = 0.001;
/// how far the smaller one goes out of the plane (metres)
pub const HUB: f64 = 0.002;
/// smaller triangles (square metres) are not looked at for common planes
const KLEIN: f64 = 0.01;
/// triangles below this (square metres) are left out of what stands around a mesh
const WINZIG: f64 = 2e-4;
/// a plane with something nearer than this before it (metres) is not seen: the faces inside walls, under floors
const FREI: f64 = 0.4;

/// an instance that stands where its mesh's positions say (a cell's own parts and the merged ones)
fn steht(i: &CellInstance) -> bool {
    i.pos == [0.0; 3] && i.rot == [0.0, 0.0, 0.0, 1.0] && i.scale == [1.0; 3]
}

/// the points of a triangle's face on a grid at most `weit` wide: f(point, the area it stands for)
pub fn proben(t: &Tri, weit: f64, f: &mut dyn FnMut(Vec3, f64)) {
    let [a, b, c] = *t;
    let area = 0.5 * (b - a).cross(c - a).length();
    let long = (b - a).length().max((c - b).length()).max((a - c).length());
    let k = ((long / weit) as usize + 1).min(512);
    let part = area / (k * k) as f64;
    let at = |x: f64, y: f64| a + (b - a) * (x / k as f64) + (c - a) * (y / k as f64);
    for i in 0..k {
        for j in 0..k - i {
            f(at(i as f64 + 1.0 / 3.0, j as f64 + 1.0 / 3.0), part);
            if i + j + 2 <= k {
                f(at(i as f64 + 2.0 / 3.0, j as f64 + 2.0 / 3.0), part);
            }
        }
    }
}

/// f(0) .. f(n - 1) on every core, the results in their order: the same whatever the threads do
pub fn auf_allen_kernen<T: Send + 'static>(n: usize, f: impl Fn(usize) -> T + Send + Sync + 'static) -> Vec<T> {
    struct Arbeit<T, F> {
        f: F,
        next: AtomicUsize,
        out: SpinLock<Vec<Option<T>>>,
    }
    impl<T, F: Fn(usize) -> T> Arbeit<T, F> {
        fn run(&self, n: usize) {
            loop {
                let k = self.next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    return;
                }
                let r = (self.f)(k);
                self.out.lock()[k] = Some(r);
            }
        }
    }
    let a = Arc::new(Arbeit { f, next: AtomicUsize::new(0), out: SpinLock::new((0..n).map(|_| None).collect()) });
    let threads: Vec<plat::Thread> = (1..(plat::cpu_count() as usize).min(n)).filter_map(|_| {
        let a = a.clone();
        plat::thread_spawn(8 << 20, Box::new(move || a.run(n)))
    }).collect();
    a.run(n);
    for t in threads {
        t.join();
    }
    let out = core::mem::take(&mut *a.out.lock());
    out.into_iter().flatten().collect()
}

/// what trennen did
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Getrennt {
    /// pairs of pieces in one plane, the area they share (square metres), the faces that went out of their plane
    pub paare: usize,
    pub flaeche: f64,
    pub gehoben: usize,
}

/// a large triangle: its corners, normal, the piece it belongs to (a number of its own over the cell), its material
struct Gross {
    t: Tri,
    n: Vec3,
    stueck: u32,
    material: u32,
}

/// a face of a piece: the piece and the direction it looks (the normal in eighths)
type Seite = (u32, [i32; 3]);
/// two faces in one plane: the area they share, a point of it, the normal
type Paare = BTreeMap<(Seite, Seite), (f64, Vec3, Vec3)>;

fn richtung(n: Vec3) -> [i32; 3] {
    let r = |x: f64| floor(x * 8.0 + 0.5) as i32;
    [r(n.x), r(n.y), r(n.z)]
}

/// (S32) surfaces of two materials in one plane a step apart (see the header); only meshes of instances that stand where
/// their positions say
pub fn trennen(data: &mut CellData, u: &Arc<Umgebung>) -> Getrennt {
    let mut out = Getrennt::default();
    // ---- the meshes with their pieces
    let mut wo: Vec<(u32, u32, Vec<geom::simplify::Piece>, geom::Mesh)> = Vec::new();
    let mut gross: Vec<Gross> = Vec::new();
    let mut erste = 0u32;
    for i in data.instances.iter().filter(|i| steht(i)) {
        let Some(m) = data.meshes.get(i.mesh as usize).and_then(crate::stufenkern::cell_mesh) else { continue };
        let teile = geom::simplify::pieces(&m);
        for (k, p) in teile.iter().enumerate() {
            for &t in &p.triangles {
                let c = m.corners(t as usize);
                let n = (c[1] - c[0]).cross(c[2] - c[0]);
                let l = n.length();
                if l >= 2.0 * KLEIN {
                    gross.push(Gross { t: c, n: n / l, stueck: erste + k as u32, material: i.material });
                }
            }
        }
        let n = teile.len() as u32;
        wo.push((i.mesh, erste, teile, m));
        erste += n;
    }
    // ---- the large triangles by the cubes of half a metre they touch (by their points a quarter of a metre apart) and the way
    // they look, both in one number; the cubes and ways where triangles of two materials lie
    let wo_ist = move |p: Vec3, n: Vec3| -> u64 {
        let c = |x: f64| (floor(x * 2.0) as i64 + 4096) as u64 & 0x1fff;
        let [x, y, z] = richtung(n).map(|d| (d + 8) as u64);
        (((c(p.x) << 26 | c(p.y) << 13 | c(p.z)) << 5 | x) << 5 | y) << 5 | z
    };
    let mut drin: Vec<(u64, u32)> = Vec::new();
    let mut eigene: Vec<u64> = Vec::new();
    for (k, g) in gross.iter().enumerate() {
        eigene.clear();
        eigene.extend(g.t.iter().map(|&c| wo_ist(c, g.n)));
        proben(&g.t, 0.25, &mut |p, _| eigene.push(wo_ist(p, g.n)));
        eigene.sort_unstable();
        eigene.dedup();
        drin.extend(eigene.iter().map(|&w| (w, k as u32)));
    }
    drin.sort_unstable();
    let mut zwei: Vec<(u64, u32, u32)> = Vec::new();
    let mut from = 0;
    while from < drin.len() {
        let n = drin[from..].iter().take_while(|x| x.0 == drin[from].0).count();
        let m = gross[drin[from].1 as usize].material;
        if drin[from..from + n].iter().any(|x| gross[x.1 as usize].material != m) {
            zwei.push((drin[from].0, from as u32, n as u32));
        }
        from += n;
    }
    let mut dabei: Vec<u32> = zwei.iter().flat_map(|z| drin[z.1 as usize..(z.1 + z.2) as usize].iter().map(|x| x.1)).collect();
    dabei.sort_unstable();
    dabei.dedup();
    // ---- pairs of faces in one plane that can be seen: the area they share, a point of it (in lots of 2000 triangles on every
    // core, put together in their order)
    let gross = Arc::new(gross);
    let lose = {
        let (gross, u) = (gross.clone(), u.clone());
        const LOS: usize = 2000;
        auf_allen_kernen(dabei.len().div_ceil(LOS), move |los| {
            let mut paare: Paare = BTreeMap::new();
            for &k in &dabei[los * LOS..dabei.len().min((los + 1) * LOS)] {
                let g = &gross[k as usize];
                proben(&g.t, 0.25, &mut |p, area| {
                    let w = wo_ist(p, g.n);
                    let Ok(z) = zwei.binary_search_by(|x| x.0.cmp(&w)) else { return };
                    for &(_, j) in &drin[zwei[z].1 as usize..(zwei[z].1 + zwei[z].2) as usize] {
                        let h = &gross[j as usize];
                        if h.material == g.material || h.n.dot(g.n) < 0.9999 {
                            continue;
                        }
                        let d = (p - h.t[0]).dot(h.n);
                        if abs(d) > EBEN || closest_on_triangle(p, &h.t).1 > abs(d) + 1e-4 {
                            continue;
                        }
                        if u.trifft(p + g.n * 0.003, g.n, FREI, &|_| true) {
                            // (nothing of this place is seen, whatever lies in the plane)
                            return;
                        }
                        let (a, b) = ((g.stueck, richtung(g.n)), (h.stueck, richtung(h.n)));
                        // (each pair is seen from both sides: the area from the one with the lower number)
                        let e = paare.entry(if a < b { (a, b) } else { (b, a) }).or_insert((0.0, p, g.n));
                        if a < b {
                            e.0 += area;
                        }
                    }
                });
            }
            paare
        })
    };
    let mut paare: Paare = BTreeMap::new();
    for los in lose {
        for (k, v) in los {
            paare.entry(k).or_insert((0.0, v.1, v.2)).0 += v.0;
        }
    }
    // ---- which one goes out: the smaller area in that plane; above what it lies over
    let im = |s: Seite, p: Vec3, n: Vec3| -> f64 {
        // (gross is sorted by piece)
        let from = gross.partition_point(|g| g.stueck < s.0);
        gross[from..].iter().take_while(|g| g.stueck == s.0).filter(|g| g.n.dot(n) > 0.9999 && abs((g.t[0] - p).dot(n)) < 2.0 * EBEN).map(|g| 0.5 * (g.t[1] - g.t[0]).cross(g.t[2] - g.t[0]).length()).sum()
    };
    let mut ueber: BTreeMap<Seite, Vec<(Seite, Vec3, Vec3)>> = BTreeMap::new();
    for (&(a, b), &(area, p, n)) in &paare {
        // (the same plane only: two parallel faces of a piece look the same way)
        out.paare += 1;
        out.flaeche += area;
        let (fa, fb) = (im(a, p, n), im(b, p, n));
        let (vorn, hinten) = if fa < fb || (fa == fb && a > b) { (a, b) } else { (b, a) };
        ueber.entry(vorn).or_default().push((hinten, p, n));
    }
    // (a face above one that goes out itself goes further out: a few rounds, chains are short)
    let mut rang: BTreeMap<Seite, u32> = ueber.keys().map(|&s| (s, 1)).collect();
    for _ in 0..4 {
        for (s, unter) in &ueber {
            let r = 1 + unter.iter().map(|u| rang.get(&u.0).copied().unwrap_or(0)).max().unwrap_or(0);
            rang.insert(*s, r.min(5));
        }
    }
    // ---- the faces' points out of the plane
    let mut weg: BTreeMap<usize, BTreeMap<u32, Vec3>> = BTreeMap::new();
    for (s, unter) in &ueber {
        // (the last whose pieces begin at or before this one)
        let Some(w) = wo.partition_point(|x| x.1 <= s.0).checked_sub(1).filter(|&w| s.0 < wo[w].1 + wo[w].2.len() as u32) else { continue };
        let (_, erste, teile, m) = &wo[w];
        let hub = HUB * rang.get(s).copied().unwrap_or(1) as f64;
        // (each plane of the face once, each point of it once)
        let mut punkte: BTreeSet<u32> = BTreeSet::new();
        for &(_, p, n) in unter {
            for &t in &teile[(s.0 - erste) as usize].triangles {
                let c = m.corners(t as usize);
                let nt = (c[1] - c[0]).cross(c[2] - c[0]);
                if nt.dot(n) > 0.9999 * nt.length() && c.iter().all(|q| abs((*q - p).dot(n)) < 2.0 * EBEN) {
                    for v in m.triangle(t as usize) {
                        let pt = m.points[v as usize];
                        if punkte.insert(pt) {
                            let e = weg.entry(w).or_default().entry(pt).or_insert(Vec3::ZERO);
                            *e = *e + n * hub;
                        }
                    }
                }
            }
        }
        out.gehoben += (!punkte.is_empty()) as usize;
    }
    for (w, wege) in weg {
        let (mesh, _, _, m) = &wo[w];
        let ziel = &mut data.meshes[*mesh as usize];
        for (v, q) in ziel.positions.iter_mut().enumerate() {
            if let Some(d) = wege.get(&m.points[v]) {
                *q = [(q[0] as f64 + d.x) as f32, (q[1] as f64 + d.y) as f32, (q[2] as f64 + d.z) as f32];
            }
        }
    }
    out
}

/// (GAME2 foundation round, S35) the same for what a script built, before it is cut into pieces (a house's plinth may lie in another
/// piece than its wall): the parts' points move.  The parts `nicht` names stay (a door's leaves, which a game turns)
pub fn trennen_geo(geo: &mut crate::geodatei::Geo, nicht: &dyn Fn(&[[f32; 3]]) -> bool) -> Getrennt {
    let mut data = CellData::new(game::cells::CellId::new(0, 0), 1.0);
    let mut welche = Vec::new();
    for (k, p) in geo.parts.iter().enumerate().filter(|(_, p)| !p.indices.is_empty() && !nicht(&p.positions)) {
        welche.push(k);
        data.instances.push(CellInstance { mesh: data.meshes.len() as u32, material: p.material, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
        data.meshes.push(game::cellfile::CellMesh { positions: p.positions.clone(), normals: p.normals.clone(), uvs: p.uvs.clone(), indices: p.indices.clone() });
    }
    let u = Arc::new(Umgebung::new(&data));
    let g = trennen(&mut data, &u);
    if g.gehoben > 0 {
        for (k, m) in welche.into_iter().zip(data.meshes) {
            geo.parts[k].positions = m.positions;
        }
    }
    g
}

/// a node of Umgebung's tree: its box; a leaf's first entry in `order` and count, else count 0, the first child and the second
struct Knoten {
    lo: Vec3,
    hi: Vec3,
    first: u32,
    count: u32,
    right: u32,
}

/// a cell's triangles with their materials, in a tree of boxes (halved at the median of their middles along the longest side)
pub struct Umgebung {
    tris: Vec<Tri>,
    normalen: Vec<Vec3>,
    material: Vec<u32>,
    /// where each comes from: the instance, its triangle, the halvings that made it (3 bits each from the top: the edge halved,
    /// the second half)
    von: Vec<(u32, u32, u32)>,
    order: Vec<u32>,
    knoten: Vec<Knoten>,
}

/// a triangle halved at the middle of edge e: its first half, or its second
fn halbiert(t: Tri, e: u32, zweite: bool) -> Tri {
    let (p, q, r) = [(t[0], t[1], t[2]), (t[1], t[2], t[0]), (t[2], t[0], t[1])][e as usize];
    let m = (p + q) * 0.5;
    if zweite { [m, q, r] } else { [p, m, r] }
}

impl Umgebung {
    pub fn new(data: &CellData) -> Umgebung {
        let mut u = Umgebung { tris: Vec::new(), normalen: Vec::new(), material: Vec::new(), von: Vec::new(), order: Vec::new(), knoten: Vec::new() };
        for (k, i) in data.instances.iter().enumerate() {
            let Some(m) = data.meshes.get(i.mesh as usize) else { continue };
            let a = Platz::von(i);
            let pos: Vec<Vec3> = m.positions.iter().map(|p| a.punkt(Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64))).collect();
            for (n, t) in m.indices.chunks_exact(3).enumerate() {
                let t = [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]];
                // (nothing smaller than this hides a surface)
                if (t[1] - t[0]).cross(t[2] - t[0]).length() < 2.0 * WINZIG {
                    continue;
                }
                // (a wall's long triangles in pieces up to 1.5 m: the houses stand askew, and the box round a long one holds half
                // of the house)
                let mut j = u.tris.len();
                u.tris.push(t);
                u.von.push((k as u32, n as u32, 1));
                while j < u.tris.len() {
                    let t = u.tris[j];
                    let l = [(t[1] - t[0]).length_sq(), (t[2] - t[1]).length_sq(), (t[0] - t[2]).length_sq()];
                    let e = if l[0] >= l[1] && l[0] >= l[2] { 0 } else if l[1] >= l[2] { 1 } else { 2 };
                    let weg = u.von[j].2;
                    if l[e as usize] > 2.25 && weg < 1 << 27 {
                        u.tris[j] = halbiert(t, e, false);
                        u.von[j].2 = weg << 3 | e << 1;
                        u.tris.push(halbiert(t, e, true));
                        u.von.push((k as u32, n as u32, weg << 3 | e << 1 | 1));
                    } else {
                        j += 1;
                    }
                }
                u.material.resize(u.tris.len(), i.material);
            }
        }
        u.richten();
        // (the boxes a little larger: the faces trennen moves stay in them)
        let luft = Vec3::new(1.0, 1.0, 1.0) * (6.0 * HUB);
        let boxes: Vec<(Vec3, Vec3)> = u.tris.iter().map(|t| tri_box(t)).map(|(lo, hi)| (lo - luft, hi + luft)).collect();
        u.order = (0..u.tris.len() as u32).collect();
        if !u.tris.is_empty() {
            u.bauen(0, boxes.len(), &boxes);
        }
        u
    }

    fn richten(&mut self) {
        self.normalen = self.tris.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).try_normalize().unwrap_or(Vec3::ZERO)).collect();
    }

    fn bauen(&mut self, from: usize, to: usize, boxes: &[(Vec3, Vec3)]) -> u32 {
        let first = boxes[self.order[from] as usize];
        let (mut lo, mut hi) = first;
        let (mut mlo, mut mhi) = (first.0 + first.1, first.0 + first.1);
        for &i in &self.order[from..to] {
            let b = boxes[i as usize];
            (lo, hi) = (lo.min(b.0), hi.max(b.1));
            (mlo, mhi) = (mlo.min(b.0 + b.1), mhi.max(b.0 + b.1));
        }
        let me = self.knoten.len() as u32;
        self.knoten.push(Knoten { lo, hi, first: from as u32, count: (to - from) as u32, right: 0 });
        if to - from <= 4 {
            return me;
        }
        let s = mhi - mlo;
        let axis = if s.x >= s.y && s.x >= s.z { 0 } else if s.y >= s.z { 1 } else { 2 };
        let mid = (to - from) / 2;
        let mitte = |i: u32| boxes[i as usize].0[axis] + boxes[i as usize].1[axis];
        self.order[from..to].select_nth_unstable_by(mid, |&a, &b| mitte(a).total_cmp(&mitte(b)).then(a.cmp(&b)));
        let left = self.bauen(from, from + mid, boxes);
        let right = self.bauen(from + mid, to, boxes);
        let k = &mut self.knoten[me as usize];
        (k.first, k.count, k.right) = (left, 0, right);
        me
    }

    /// the same cell after trennen: the triangles where they are now (the tree's boxes hold them)
    pub fn nachziehen(&mut self, data: &CellData) {
        let mut at = (u32::MAX, u32::MAX);
        let mut ganz = [Vec3::ZERO; 3];
        let mut platz = None;
        for (t, &(k, n, weg)) in self.tris.iter_mut().zip(&self.von) {
            if at != (k, n) {
                let i = &data.instances[k as usize];
                if at.0 != k {
                    platz = Some(Platz::von(i));
                }
                at = (k, n);
                let m = &data.meshes[i.mesh as usize];
                if let Some(a) = &platz {
                    for (c, p) in ganz.iter_mut().enumerate() {
                        let q = m.positions[m.indices[3 * n as usize + c] as usize];
                        *p = a.punkt(Vec3::new(q[0] as f64, q[1] as f64, q[2] as f64));
                    }
                }
            }
            *t = ganz;
            let schritte = (31 - weg.leading_zeros()) / 3;
            for s in (0..schritte).rev() {
                let w = weg >> (3 * s) & 7;
                *t = halbiert(*t, w >> 1, w & 1 == 1);
            }
        }
        self.richten();
    }

    /// whether the way from p along d (a unit vector) up to `weit` meets a triangle that `nimmt` takes
    pub fn trifft(&self, p: Vec3, d: Vec3, weit: f64, nimmt: &dyn Fn(u32) -> bool) -> bool {
        if self.knoten.is_empty() {
            return false;
        }
        let seg = d * weit;
        let (lo, hi) = (p.min(p + seg), p.max(p + seg));
        let mut stapel: Vec<u32> = Vec::with_capacity(64);
        stapel.push(0);
        while let Some(i) = stapel.pop() {
            let n = &self.knoten[i as usize];
            if !boxes_meet(lo, hi, n.lo, n.hi) {
                continue;
            }
            if n.count > 0 {
                for &t in &self.order[n.first as usize..(n.first + n.count) as usize] {
                    if nimmt(t) && segment_triangle(p, seg, &self.tris[t as usize]).is_some_and(|r| r > 0.0) {
                        return true;
                    }
                }
            } else {
                stapel.push(n.right);
                stapel.push(n.first);
            }
        }
        false
    }

    /// whether a face's point p (normal n) that a level has at q changes places with another material's surface (see the
    /// header): one that faces the same way within twice the step, behind p when the level lies behind it, before p when it
    /// lies before it
    pub fn kippt(&self, p: Vec3, n: Vec3, q: Vec3, material: u32) -> bool {
        let back = (p - q).dot(n);
        if abs(back) < 0.0005 {
            return false;
        }
        let dir = if back > 0.0 { n * -1.0 } else { n };
        self.trifft(p, dir, 2.0 * abs(back) + 0.001, &|t| self.material[t as usize] != material && self.normalen[t as usize].dot(n) > 0.2)
    }
}

/// where an instance puts its mesh: rotation and scale, place
pub struct Platz {
    r: [Vec3; 3],
    t: Vec3,
    s: Vec3,
}

impl Platz {
    pub fn von(i: &CellInstance) -> Platz {
        let [x, y, z, w] = i.rot.map(|v| v as f64);
        let l = geom::math::sqrt(x * x + y * y + z * z + w * w).max(1e-12);
        let (x, y, z, w) = (x / l, y / l, z / l, w / l);
        Platz {
            r: [Vec3::new(1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)), Vec3::new(2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)),
                Vec3::new(2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y))],
            t: Vec3::new(i.pos[0], i.pos[1], i.pos[2]),
            s: Vec3::new(i.scale[0] as f64, i.scale[1] as f64, i.scale[2] as f64),
        }
    }

    pub fn punkt(&self, p: Vec3) -> Vec3 {
        self.r[0] * (p.x * self.s.x) + self.r[1] * (p.y * self.s.y) + self.r[2] * (p.z * self.s.z) + self.t
    }

    /// a face's normal there (a mirrored instance's turned round)
    pub fn normale(&self, n: Vec3) -> Vec3 {
        let inv = |v: f64| if v != 0.0 { 1.0 / v } else { 0.0 };
        let q = self.r[0] * (n.x * inv(self.s.x)) + self.r[1] * (n.y * inv(self.s.y)) + self.r[2] * (n.z * inv(self.s.z));
        q.try_normalize().unwrap_or(n)
    }
}

/// a mesh of the cell among what stands around it: its material, where its (first) instance puts it
pub struct Nachbarn<'a> {
    pub u: &'a Umgebung,
    pub material: u32,
    pub platz: Platz,
}

impl Nachbarn<'_> {
    /// the area of the triangles `welche` of `von` (square metres, by points `weit` apart) that changes places with another
    /// surface when `zu` is drawn for it; None: more than `hoechstens`
    pub fn kippt(&self, von: &geom::Mesh, welche: &[u32], zu: &geom::Mesh, weit: f64, hoechstens: f64) -> Option<f64> {
        // (a court or a street: at most some 20 000 points)
        let flaeche = |t: u32| {
            let c = von.corners(t as usize);
            0.5 * (c[1] - c[0]).cross(c[2] - c[0]).length()
        };
        let weit = weit.max(geom::math::sqrt(welche.iter().map(|&t| flaeche(t)).sum::<f64>() / 1.0e4));
        let mut pts: Vec<Vec3> = Vec::new();
        let mut of: Vec<(Vec3, f64)> = Vec::new();
        for &t in welche {
            let c = von.corners(t as usize);
            let Some(n) = (c[1] - c[0]).cross(c[2] - c[0]).try_normalize() else { continue };
            proben(&c, weit, &mut |p, area| {
                pts.push(p);
                of.push((n, area));
            });
        }
        let mut sum = 0.0;
        let hit = zu.closest_points(&pts);
        for ((q, p), (n, area)) in hit.iter().zip(&pts).zip(&of) {
            if self.u.kippt(self.platz.punkt(*p), self.platz.normale(*n), self.platz.punkt(q.0), self.material) {
                sum += area;
                if sum > hoechstens {
                    return None;
                }
            }
        }
        Some(sum)
    }
}

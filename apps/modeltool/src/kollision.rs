// kollision -- (GAME2 foundation round, S35) modeltool --kollteil: the collision of a block of the town on its own (docs/GAMECORE.md
// "Nah und fern"): what one walks and drives on and bumps into, so small that a game keeps the whole town's in memory and no ground
// is ever missing.
//
//   modeltool --kollteil ORDNER --geo DATEI [--geo-umgebung DATEI] --eine-zelle X,Z [--zelle 128] [--grenzen-offen]
//             [--einzeln X0,Y0,Z0,X1,Y1,Z1 ...] [--ausschnitt] [--arten] [--boden Y[,Y ..]] [--grund DATEI]
//        the shell of the block (huelle.rs) with the measures of a foot: the windows closed, what lies within 6 cm on a wall left
//        out, what nobody reaches left out, the rest simplified to 3 cm (higher than 2.3 m: 10 cm, the crowns of trees 12 cm).  Until
//        this round the collision was every triangle of the picture, three quarters of a cell's memory.  The parts wholly in a box
//        of --einzeln are not in it (the leaves of a door that the game turns itself: it has bodies of its own for them).  ORDNER
//        gets teil.pack, texturen.txt (empty), cells/X_Z.cell (one collider, no meshes), bericht.txt.
//        --boden: what is walked on lies not at 0 but on these heights (up to four, the ground outside first): a castle on its hill, a
//        chamber up in its tower.  The doors there stay open and nothing is made coarser for lying high.
//        --grund: (the terrain wave) the block's ground with its heights and floors (grund.rs); all heights here count from it.
//
// The active edges are those of the whole block with what --geo-umgebung built around it, as before (zellkern.rs).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cellfile::{CellCollider, CellData, ColliderShape, Pack, PackCell, cell_path};
use game::cells::{CellId, Grid};

use crate::geodatei::{Geo, arg, write_whole};
use crate::grund::Grund;
use crate::huelle::{Grob, Masse, Teil, huelle};
use crate::strahl::{Baum, Dreieck};
use crate::out;
use crate::zellkern::{BakeOptions, ausschnitt, flatten_t_junctions, in_grid_plane, only_picture, options, weld};

/// the shell one bumps into: windows closed (an opening that begins 60 cm above a body's foot; a door stays open), what stands out
/// no more than 6 cm is not felt nor what is smaller than 45 cm (a clamp of a pipe, a cabbage), a face is reached when 2 m are free
/// before it
pub const MASSE: Masse = Masse { auf: 0.06, kleinst: 0.45, loch: 7.0, schwelle: 0.6, boeden: [f32::INFINITY; 4], frei: 2.0, fehler: 0.015, weit: 0.03, seite: 0.0, fuge: 0.004 };
/// (GAME2, the terrain wave) what is walked and driven on, by its names in the town (content/stadt/boden.jfs, bahn.jfs): it keeps to a centimetre.
/// On the hills the usual 3 cm drew the bends of a street straight over 40 m, and a foot stood in the paving
const BODEN: [&str; 16] = ["fahrbahn", "platz", "gehweg", "gasse", "pfad", "hof", "gruen", "land", "gleisbett", "bankett", "bordstein", "schiene", "schloss pflaster", "schloss rasen", "ufermauer", "bruecke bohlen"];
const EBEN: Grob = Grob { ab: f32::INFINITY, kleinst: 0.0, auf: 0.0, fehler: 0.005, weit: 0.01, immer: true, boden: true };
/// nobody bumps into what begins higher than this unless it is large (a roof, a wall: the camera and rays still meet them); what
/// stands out less than 30 cm there (beams, shutters, gutters) is not there
const HOCH: f32 = 2.3;
/// the trees' wood that begins higher than this is not there
const KRONE: f32 = 2.3;
/// nor a clump of leaves that begins higher than this: one bends a low twig aside (an apple tree beside a pavement was a wall); a hedge
/// and a bush begin at the ground
const LAUB: f32 = 0.9;

/// what a run of it found
#[derive(Clone, Debug, Default)]
pub struct Bericht {
    pub vorher: usize,
    pub nachher: usize,
    pub koerper: usize,
    pub bleiben: usize,
    pub aktiv: usize,
    /// Huelle::zeiten
    pub zeiten: [f64; 2],
    /// per part's name: bodies kept, their triangles; the most triangles first
    pub arten: Vec<(String, usize, usize)>,
    /// places where one would stand higher than what one sees there (zu_hoch): how many of how many, the worst with its height
    pub zu_hoch: (usize, usize, Option<([f64; 2], f32, f32)>),
}

/// a floor that nobody sees: every half metre a ray from 2 m down, in the shell and in what it was made of; the shell more than `UM`
/// higher (a plate over the inside of a bend, a closed basin), there and 10 cm around (a kerb's edge may lie a little aside), is a fault.
/// Not where the ray begins inside something (a wall, a house) -> places, all of them, the worst (world x, z, its height, the seen
/// one's)
const UM: f32 = 0.07;

fn zu_hoch(teile: &[Teil], pos: &[[f32; 3]], idx: &[u32], zelle: f64, o: [f64; 3], grund: &dyn Fn(f32, f32) -> f32) -> (usize, usize, Option<([f64; 2], f32, f32)>) {
    let unten = |t: &Dreieck| t.iter().any(|q| q[1] < grund(q[0], q[2]) + 2.0) || t[0][1].min(t[1][1]).min(t[2][1]) < grund((t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][2] + t[1][2] + t[2][2]) / 3.0) + 2.0;
    let gesehen: Vec<Dreieck> = teile.iter().flat_map(|t| t.d.chunks_exact(3).map(|i| [i[0], i[1], i[2]].map(|k| t.p[k as usize]))).filter(unten).collect();
    let hier: Vec<Dreieck> = idx.chunks_exact(3).map(|i| [i[0], i[1], i[2]].map(|k| pos[k as usize])).filter(unten).collect();
    let (gesehen, hier) = (Baum::neu(&gesehen), Baum::neu(&hier));
    // (nothing below: far down; from inside a body: None)
    let boden = |b: &Baum, x: f32, z: f32| {
        let von = grund(x, z) + 2.0;
        match b.treffer([x, von, z], [0.0, -1.0, 0.0], 0.0, 12.0, &|_| true) {
            Some(h) if h.hinten => None,
            Some(h) => Some(von - h.t),
            None => Some(von - 12.0),
        }
    };
    let hoeher = |x: f32, z: f32| Some((boden(&hier, x, z)?, boden(&gesehen, x, z)?)).filter(|(h, s)| *h > s + UM);
    let (mut zahl, mut alle, mut schlimm) = (0, 0, None::<([f64; 2], f32, f32)>);
    for k in 0..(zelle * 2.0) as usize {
        for i in 0..(zelle * 2.0) as usize {
            let (x, z) = (0.5 * i as f32 + 0.23, 0.5 * k as f32 + 0.27);
            alle += 1;
            let Some((h, s)) = hoeher(x, z).filter(|_| [(0.1, 0.0), (-0.1, 0.0), (0.0, 0.1), (0.0, -0.1)].iter().all(|d| hoeher(x + d.0, z + d.1).is_some())) else { continue };
            zahl += 1;
            if schlimm.is_none_or(|w| h - s > w.1 - w.2) {
                schlimm = Some(([o[0] + x as f64, o[2] + z as f64], h, s));
            }
        }
    }
    (zahl, alle, schlimm)
}

/// the collision of what a script built
pub fn bauen(geo: &Geo, umgebung: Option<&Geo>, id: CellId, o: &BakeOptions) -> Result<(CellData, Bericht), String> {
    bauen_auf(geo, umgebung, id, o, &[], &Grund::default())
}

/// (GAME2 wave 5 part 2) the same for what is walked on at these heights, the ground outside first; none: at 0.  (The terrain wave) `gelaende`:
/// the ground's heights, everywhere the ones of this place
pub fn bauen_auf(geo: &Geo, umgebung: Option<&Geo>, id: CellId, o: &BakeOptions, boeden: &[f32], gelaende: &Grund) -> Result<(CellData, Bericht), String> {
    let grund = boeden.first().copied().unwrap_or(0.0);
    let mut masse = MASSE;
    for (a, b) in masse.boeden.iter_mut().zip(boeden) {
        *a = *b;
    }
    let grid = Grid::new(o.cell).ok_or("die Größe der Zellen")?;
    let o3 = grid.origin(id).to_array();
    let gelaende = gelaende.bei(o3);
    masse.seite = if o.open_borders { o.cell as f32 } else { 0.0 };
    let lokal = |q: &[f32; 3]| [(q[0] as f64 - o3[0]) as f32, (q[1] as f64 - o3[1]) as f32, (q[2] as f64 - o3[2]) as f32];
    let (mut teile, mut nummer) = (Vec::new(), Vec::new());
    for (i, p) in geo.parts.iter().enumerate() {
        let art = geo.materials[p.material as usize].texture.split(' ').nth(1).unwrap_or("");
        let baum = matches!(art, "bark" | "foliage" | "leaves");
        // (leaves are no wall; the parts of a kept box are the game's; a paving is only seen, the plate under it is here)
        let welt: Vec<[f64; 3]> = p.positions.iter().map(|q| q.map(|x| x as f64)).collect();
        if art == "leaves" || only_picture(p) || p.indices.is_empty() || o.merge.is_some_and(|m| m.kept(&welt)) {
            continue;
        }
        nummer.push(i);
        teile.push(Teil {
            p: p.positions.iter().map(lokal).collect(),
            d: p.indices.clone(),
            grob: if baum { Grob { ab: grund + if art == "foliage" { LAUB } else { KRONE }, kleinst: f32::INFINITY, auf: 0.0, fehler: 0.06, weit: 0.12, immer: art == "foliage", boden: false } } else if BODEN.contains(&p.name.as_str()) { EBEN } else if !boeden.is_empty() { Grob::default() } else { Grob { ab: HOCH, kleinst: 2.0, auf: 0.3, fehler: 0.05, weit: 0.1, immer: false, boden: false } },
        });
    }
    let h = huelle(&teile, &masse, &gelaende);
    // ---- one mesh, the triangles in the planes of the cells' grid left out, with the block's and its surroundings' edges
    let (mut pos, mut idx): (Vec<[f32; 3]>, Vec<u32>) = (Vec::new(), Vec::new());
    for (_, k) in &h.huelle {
        let base = pos.len() as u32;
        pos.extend_from_slice(&k.p);
        for d in &k.d {
            let t = d.map(|i| k.p[i as usize].map(|x| x as f64));
            if !(o.open_borders && in_grid_plane(t, o.cell)) {
                idx.extend(d.iter().map(|i| base + i));
            }
        }
    }
    let (pos, idx) = weld(&pos, &idx);
    // (two bodies in one place may leave the same triangle twice: an edge of four is a wall)
    let n = idx.len();
    let (mut alle_pos, mut alle_idx) = (pos.clone(), idx.clone());
    for p in umgebung.iter().flat_map(|u| &u.parts).filter(|p| !only_picture(p)) {
        let base = alle_pos.len() as u32;
        alle_pos.extend(p.positions.iter().map(lokal));
        for d in p.indices.chunks_exact(3) {
            let t = [d[0], d[1], d[2]].map(|i| lokal(&p.positions[i as usize]).map(|x| x as f64));
            if !(o.open_borders && in_grid_plane(t, o.cell)) {
                alle_idx.extend(d.iter().map(|i| base + i));
            }
        }
    }
    let mut flags = physics::active_edge_flags(&alle_pos, &alle_idx, physics::ACTIVE_EDGE_COS).map_err(|e| format!("die Kollision: {e:?}"))?;
    if o.open_borders {
        flatten_t_junctions(&alle_pos, &alle_idx, &mut flags, o.cell);
    }
    flags.truncate(n / 3);
    let mut arten: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (i, k) in &h.huelle {
        let e = arten.entry(&geo.parts[nummer[h.alle[*i as usize].teil as usize]].name).or_default();
        *e = (e.0 + 1, e.1 + k.d.len());
    }
    let mut arten: Vec<(String, usize, usize)> = arten.into_iter().map(|(n, e)| (String::from(n), e.0, e.1)).collect();
    arten.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let b = Bericht { zu_hoch: zu_hoch(&teile, &pos, &idx, o.cell, o3, &|x, z| if gelaende.da() { gelaende.hoehe(x, z) } else { grund }), vorher: geo.triangles(), nachher: n / 3, koerper: h.alle.len(), bleiben: h.huelle.len(), aktiv: flags.iter().map(|f| (f & 7).count_ones() as usize).sum(), zeiten: h.zeiten, arten };
    let mut data = CellData::new(id, o.cell);
    if !idx.is_empty() {
        data.colliders.push(CellCollider { pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0], layers: 1, shape: ColliderShape::Mesh { positions: pos, indices: idx, flags } });
    }
    Ok((data, b))
}

fn bake(dir: &str, args: &[String]) -> Result<(), String> {
    let t0 = plat::time_us();
    let geo = |f: &str| plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen")).and_then(|b| Geo::decode(&b).map_err(|e| format!("{f}: {e}")));
    let o = options(args)?;
    let id = o.one_cell.ok_or("--kollteil braucht --eine-zelle X,Z")?;
    let mut g = geo(arg(args, "--geo").ok_or("--geo DATEI fehlt")?)?;
    let mut u = match arg(args, "--geo-umgebung") {
        Some(f) => Some(geo(f)?),
        None => None,
    };
    if args.iter().any(|a| a == "--ausschnitt") {
        // (what the script built besides the block is what stands around it)
        u = Some(ausschnitt(&mut g, &Grid::new(o.cell).ok_or("die Größe der Zellen")?, id));
    }
    let boeden: Vec<f32> = arg(args, "--boden").map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
    if boeden.len() > 4 || arg(args, "--boden").is_some() && boeden.is_empty() {
        return Err(String::from("--boden Y[,Y ..]: ein bis vier Höhen in Metern, zuerst der Boden draußen"));
    }
    let (data, r) = bauen_auf(&g, u.as_ref(), id, &o, &boeden, &Grund::aus(args)?)?;
    let dir = dir.trim_end_matches(['/', '\\']);
    for sub in ["", "/cells"] {
        if !plat::mkdir(&format!("{dir}{sub}")) {
            return Err(format!("kann den Ordner {dir}{sub} nicht anlegen"));
        }
    }
    let bytes = data.encode_compact(&o.compact.unwrap_or_default());
    let mut pack = Pack::new(o.cell);
    pack.cells.push(PackCell { id, bytes: bytes.len() as u64, counts: data.counts(), bounds: data.bounds() });
    write_whole(&format!("{dir}/{}", cell_path(id)), &bytes)?;
    write_whole(&format!("{dir}/texturen.txt"), b"")?;
    let b = format!(
        "Kollision {} {}: {} Dreiecke von {}, {} von {} Körpern, {} aktive Kanten, {:.2} MB, {:.1} s ({:.1} und {:.1})\n",
        id.x, id.z, r.nachher, r.vorher, r.bleiben, r.koerper, r.aktiv, bytes.len() as f64 / 1e6, (plat::time_us() - t0) as f64 / 1e6, r.zeiten[0], r.zeiten[1]
    );
    let b = match r.zu_hoch {
        (0, n, _) => b + &format!("  der Boden an {n} Stellen nirgends höher als zu sehen\n"),
        (k, n, w) => b + &format!("  ACHTUNG: an {k} von {n} Stellen steht man höher, als man es sieht: {}\n", w.map_or(String::new(), |w| format!("am schlimmsten bei {:.1}, {:.1}: auf {:.2} statt {:.2} m", w.0[0], w.0[1], w.1, w.2))),
    };
    let b = r.arten.iter().take(if args.iter().any(|a| a == "--arten") { 40 } else { 0 }).fold(b, |b, (n, k, d)| b + &format!("    {n:<28} {k:>6} Körper {d:>7} Dreiecke\n"));
    write_whole(&format!("{dir}/bericht.txt"), b.as_bytes())?;
    write_whole(&format!("{dir}/teil.pack"), &pack.encode())?;
    out(&b);
    Ok(())
}

/// modeltool --kollteil ORDNER ...: 0, 2 what is wrong
pub fn command(dir: &str, args: &[String]) -> i32 {
    match bake(dir, args) {
        Ok(()) => 0,
        Err(e) => {
            out(&format!("modeltool: {e}\n"));
            2
        }
    }
}

// blocks -- the land between the streets: region's decomposition of [region, street area], every piece of land with
// what each boundary edge faces (back through the marks to the street piece), the face of the graph it lies in

use alloc::vec;
use alloc::vec::Vec;

use super::util::*;
use super::*;
use crate::Error;
use crate::region::{self, FillRule, Operand};

impl Streets {
    /// The blocks: every piece of land between the streets, inside `region` (closed contours, non-zero) or,
    /// without one, inside the bounded faces of the network.  A block's outer contour comes first; `outline`
    /// says it reaches the region's outline.  Land under Options::min_area is reported (Issue::TinyBlock),
    /// slivers of rounding (under 1e-4 m², or thinner than a millimetre on average) are dropped silently, and
    /// a bounded face without land is reported (Issue::CoveredFace).
    pub fn blocks(&self, net: &Network, region: Option<&[Vec<Pt>]>) -> Result<Blocks, Error> {
        // the street area as one operand; its contours numbered as (piece, contour)
        let mut flat: Vec<(u32, u32)> = Vec::new();
        let mut all: Vec<Vec<Pt>> = Vec::new();
        for (p, pc) in self.pieces.iter().enumerate() {
            for (c, cc) in pc.contours.iter().enumerate() {
                flat.push((p as u32, c as u32));
                all.push(cc.clone());
            }
        }
        let given = region.is_some();
        let reg: Vec<Vec<Pt>> = match region {
            Some(r) => r.to_vec(),
            None => {
                let b = bbox_of(&all);
                if !b[0].is_finite() {
                    return Ok(Blocks { blocks: Vec::new(), issues: Vec::new() });
                }
                let m = 10.0 + 0.1 * max(b[2] - b[0], b[3] - b[1]);
                vec![vec![[b[0] - m, b[1] - m], [b[2] + m, b[1] - m], [b[2] + m, b[3] + m], [b[0] - m, b[3] + m]]]
            }
        };
        let ops = [Operand::closed(reg), Operand::closed(all)];
        let pieces = region::decompose(&ops, FillRule::NonZero)?;
        let mut blocks = Vec::new();
        let mut issues = Vec::new();
        let mut has_land = vec![false; net.faces.len()];
        for pc in pieces {
            if pc.cover != [0] {
                continue;
            }
            let mut contours: Vec<Vec<Pt>> = Vec::with_capacity(pc.contours.len());
            let mut facing: Vec<Vec<Facing>> = Vec::with_capacity(pc.contours.len());
            let mut outline = false;
            for c in &pc.contours {
                let f: Vec<Facing> = c
                    .marks
                    .iter()
                    .map(|m| {
                        if m.operand == 0 {
                            outline = true;
                            Facing::Outline
                        } else {
                            let (p, k) = flat[m.contour as usize];
                            self.pieces[p as usize].facing[k as usize].get(m.edge as usize).copied().unwrap_or(Facing::Other)
                        }
                    })
                    .collect();
                let mut pts = c.points.clone();
                let mut f = f;
                unspike(&mut pts, Some(&mut f));
                if pts.len() < 3 {
                    continue;
                }
                contours.push(pts);
                facing.push(f);
            }
            if outline && !given {
                continue;
            }
            // the outer contour first
            if let Some(o) = (0..contours.len()).max_by(|&a, &b| ring_area(&contours[a]).total_cmp(&ring_area(&contours[b])).then(b.cmp(&a))) {
                contours.swap(0, o);
                facing.swap(0, o);
            }
            let a = area(&contours);
            let perimeter = contours.iter().fold(0.0, |s, c| s + ring_length(c));
            if a < 1e-4 || a < perimeter * 1e-3 {
                continue;
            }
            // the face: the side of an edge the block borders
            let face = facing.iter().flatten().find_map(|f| match *f {
                Facing::Side { edge, left, .. } => {
                    let h = 2 * edge as usize + (!left) as usize;
                    net.half_face.get(h).copied().filter(|&x| x != u32::MAX)
                }
                _ => None,
            });
            if let Some(f) = face {
                has_land[f as usize] = true;
            }
            if a < net.options.min_area {
                let at = interior_point(&contours).unwrap_or(contours[0][0]);
                issues.push(Issue::TinyBlock { at, area: a });
                continue;
            }
            blocks.push(Block { contours, facing, face, area: a, outline });
        }
        // a face without land, if it lies in the region
        for (f, &land) in has_land.iter().enumerate() {
            if land {
                continue;
            }
            if let Some(r) = region {
                let ring: Vec<Pt> = net.faces[f]
                    .boundary
                    .iter()
                    .flat_map(|&(e, fwd)| {
                        let p = &net.edges[e as usize].points;
                        let m = p.len();
                        (0..m - 1).map(move |k| if fwd { p[k] } else { p[m - 1 - k] })
                    })
                    .collect();
                if interior_point(&[ring]).is_none_or(|q| locate(r, q) != Location::Inside) {
                    continue;
                }
            }
            issues.push(Issue::CoveredFace { face: f as u32 });
        }
        Ok(Blocks { blocks, issues })
    }
}

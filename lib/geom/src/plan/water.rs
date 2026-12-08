// water -- where streets cross water: each edge's centre line clipped to each water body (its crossings with the
// water's boundary decided exactly, the pieces between them classified by their middle points), the span along
// the line, the points on the banks, and the deck: the edge's street piece over the water

use alloc::vec::Vec;

use super::area::Poly;
use super::util::*;
use super::*;
use crate::Error;
use crate::exact::orient2d;
use crate::region::{self, FillRule, Operand};

/// The bridges: for every water body (closed contours, filled non-zero; a river given as a line becomes one
/// through `Network::build(..).streets()?.outline()`) and every edge, each stretch of the edge's centre line over
/// the water.  In the order of the water bodies, then the edges, then along each edge.
pub fn bridges(net: &Network, streets: &Streets, water: &[Vec<Vec<Pt>>]) -> Result<Vec<Bridge>, Error> {
    let mut out = Vec::new();
    for (wi, w) in water.iter().enumerate() {
        if w.iter().any(|c| c.iter().any(|p| !(p[0].is_finite() && p[1].is_finite()))) {
            return Err(Error::Profile("Brücken: eine Koordinate des Wassers ist keine Zahl".into()));
        }
        let wb = bbox_of(w);
        for (e, ed) in net.edges.iter().enumerate() {
            if !boxes_meet(&bbox(ed.points.iter()), &wb, 0.0) {
                continue;
            }
            let poly = Poly::new(ed.points.clone(), &ed.widths);
            // the stretches over the water, in arc length along the edge
            let mut runs: Vec<(f64, f64)> = Vec::new();
            let mut open: Option<f64> = None;
            for k in 0..poly.segs() {
                let (a, b) = (poly.p[k], poly.p[k + 1]);
                let len = poly.cum[k + 1] - poly.cum[k];
                let mut ts: Vec<f64> = alloc::vec![0.0, 1.0];
                let r = sub(b, a);
                for c in w {
                    let n = c.len();
                    for i in 0..n {
                        let (p, q) = (c[i], c[(i + 1) % n]);
                        if !segments_meet(a, b, p, q) {
                            continue;
                        }
                        let s = sub(q, p);
                        let den = cross(r, s);
                        if den != 0.0 {
                            ts.push(max(0.0, min(1.0, cross(sub(p, a), s) / den)));
                        } else {
                            // collinear: the overlap's ends
                            let l2 = dot(r, r);
                            for x in [p, q] {
                                if orient2d(a, b, x) == 0 {
                                    ts.push(max(0.0, min(1.0, dot(sub(x, a), r) / l2)));
                                }
                            }
                        }
                    }
                }
                ts.sort_by(|x, y| x.total_cmp(y));
                ts.dedup();
                for win in ts.windows(2) {
                    let (t0, t1) = (win[0], win[1]);
                    if t1 - t0 <= 1e-12 {
                        continue;
                    }
                    let inside = locate(w, lerp(a, b, (t0 + t1) * 0.5)) == Location::Inside;
                    let s0 = poly.cum[k] + len * t0;
                    match (inside, open) {
                        (true, None) => open = Some(s0),
                        (false, Some(s)) => {
                            runs.push((s, s0));
                            open = None;
                        }
                        _ => {}
                    }
                }
            }
            if let Some(s) = open {
                runs.push((s, poly.len()));
            }
            runs.retain(|r| r.1 - r.0 > 1e-9);
            if runs.is_empty() {
                continue;
            }
            // the deck pieces: the edge's street piece over this water, each to the stretch it holds
            let mut decks: Vec<Vec<Vec<Pt>>> = alloc::vec![Vec::new(); runs.len()];
            if let Some(pi) = streets.piece_of(Owner::Edge(e as u32)) {
                let ops = [Operand::closed(streets.pieces[pi].contours.clone()), Operand::closed(w.clone())];
                for pc in region::decompose(&ops, FillRule::NonZero)? {
                    if pc.cover != [0, 1] {
                        continue;
                    }
                    let cs: Vec<Vec<Pt>> = pc.contours.into_iter().map(|c| c.points).collect();
                    let mids: Vec<Pt> = runs.iter().map(|r| poly.point((r.0 + r.1) * 0.5)).collect();
                    let hit = (0..runs.len()).find(|&i| locate(&cs, mids[i]) != Location::Outside).unwrap_or_else(|| {
                        let c = interior_point(&cs).unwrap_or(cs[0][0]);
                        (0..runs.len()).min_by(|&x, &y| dist(c, mids[x]).total_cmp(&dist(c, mids[y])).then(x.cmp(&y))).unwrap_or(0)
                    });
                    decks[hit].extend(cs);
                }
            }
            for (i, &(s0, s1)) in runs.iter().enumerate() {
                let (k, t) = poly.at((s0 + s1) * 0.5);
                let width = ed.widths[k] + (ed.widths[k + 1] - ed.widths[k]) * t;
                out.push(Bridge {
                    edge: e as u32,
                    line: ed.line,
                    water: wi as u32,
                    from: poly.point(s0),
                    to: poly.point(s1),
                    start: ed.start + s0,
                    end: ed.start + s1,
                    span: s1 - s0,
                    width,
                    deck: core::mem::take(&mut decks[i]),
                });
            }
        }
    }
    Ok(out)
}

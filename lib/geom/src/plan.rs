// plan -- plane geometry of maps and town plans (docs/GAMECAD.md, stage GC3): a network of centre lines with
// widths becomes street areas with clean crossings and junctions, the land between the streets blocks, a block
// its parcels along the street fronts, and where a street crosses water, a bridge.  Nothing in it knows a game
// or an editor: metres, x east, y north, any scale a CAD or a game uses.
//
//   Network::build(lines, options)    centre lines (Line: points, a width or one per point, a corner radius,
//                                      open or closed) noded into a planar graph: crossings, T-junctions and
//                                      ends that nearly touch (within Options::snap) found; Node (end, joint,
//                                      junction, crossing; its arms counter-clockwise), Edge (a piece of a
//                                      line between two nodes, its positions along the line), Face (the
//                                      bounded faces with their holes); Issue: what was left out or repaired
//   Network::streets()                Streets: the street area as Pieces that do not overlap, each owned by
//                                      an edge or a junction (Owner); every boundary edge says what it faces
//                                      (Facing: a street's side, a rounded corner, the seam to the next piece)
//   Streets::blocks(net, region)      Block: the land between the streets (a bounded face of the graph shrunk
//                                      to the street edges), with holes; inside a region also the land at its
//                                      outline; tiny and covered faces reported, not returned
//   parcels(block, options)           Parcel: a block cut along its street fronts, widths from a range and a
//                                      seed, cuts square to the front, a corner parcel on two streets, the
//                                      back in the middle between opposite fronts or at a depth (the land
//                                      behind left as yard); each parcel with its fronts and their streets
//   bridges(net, streets, water)      Bridge: where a street's centre line runs over water, the span along
//                                      it, the points on the banks, the deck (street area over the water)
//   queries                           locate (a point in contours, exact), area, polygon_distance, touches,
//                                      overlap_area; Network::nearest / distance / components / dead_ends /
//                                      line_length; Streets::locate / touching / outline / area / piece_of
//
// How the network is noded: the lines are cleaned (repeated points dropped; a line with a bad width, radius or
// coordinate or without length is left out with an Issue), then each open end within `snap` of another line
// moves onto it (a vertex or a crossing first, else the foot on the nearest segment), in the order of the lines.
// All segments go on region's integer grid (2^30 steps across the network's box) and through its snap rounding,
// so every crossing, every end on another line and every collinear overlap becomes a shared grid vertex, decided
// exactly, the same everywhere.  An end moved onto a segment is placed on a grid point whose pixel that segment
// passes, so the T is guaranteed.  Nodes are the vertices of degree other than 2 and those where the line
// changes; a closed line without a crossing gets one at its smallest vertex.  Arms are sorted by the exact angle
// of their first grid segment, faces traced as cycles (exact areas in i128), holes found by exact point tests.
//
// How the street area is built: each node of degree 3 or more gets a junction polygon: per arm its mouth across
// the street at distance s, between two neighbouring arms the corner (a circular fillet of the smaller of the two
// lines' radii, tangent to both street edges, on polyline arms found segment by segment; reduced when the arm is
// too short; a sharp corner; where the edges would meet at less than 60 degrees and no fillet of MIN_LAND_TIP / 2
// rounds them, a cut across where the land between them is MIN_LAND_TIP wide, so no needle of land is left; a
// step where the edges run parallel; a round join on a reflex side).  s is the larger of the two tangent
// distances on the arm and at least where the arm's strip leaves the other arms' strips, at most half the edge
// (the whole one towards an end; a dead end barely longer than the junction goes to it whole).  Nodes joined by
// an edge shorter than their widest half-widths together, or shorter than the reaches their junctions want along
// it (fillet tangents and needle cuts on the first segments), make one junction (two crossings a step apart, a
// staggered junction, crossings at shallow angles): its arms' polylines begin behind their nodes so that their
// sides reach across, sorted about the nodes' centre.  Each edge's strip (a quad per segment with the widths at
// its ends, a round join on the outer side of each bend, a round cap at a dead end when Options::round_ends) is
// cut straight across at the mouths: the part between them is the edge's piece, the parts from the nodes to the
// mouths go with the junction, and so do the whole strips of a cluster's short edges.  Piece of edge e = its part
// minus the parts of the edges before it; piece of junction n = its polygon with its arms' parts, minus the
// edges' pieces (an edge keeps its strip where a junction's corner reaches past a mouth) and the junctions before
// it (region's exact Boolean operations).  So junctions and edges meet edge to edge at the mouths, no two pieces
// overlap, together they are the union, and a bend through a joint (two lines meeting end to end) is a join, not
// a junction.  A hole in a piece smaller than Options::min_area that no other piece fills is filled, and the
// slits rounding can leave (a boundary out to a point and straight back) are removed from every contour.
//
// Blocks are region's decomposition of [region, street area]: every piece of land with its boundary marks,
// mapped back to the street piece and its Facing.  Parcels are laid out along the fronts of each block (see
// parcels.rs): rays square to the front, ending in the middle between opposite fronts, corners resolved like
// Vanegas' beta strips, overlaps and gaps resolved by one decomposition with the block, and at the end no parcel
// left with a sharp tip, a narrow place or too little area (cut off and given to a neighbour or to yard land).
//
// Deterministic like the rest of geom: + - * / and correctly rounded square roots in f64, sin / cos / atan2
// from the portable math, sorting with unique keys, no unordered containers, the topology on integers.
// Messages are German, like the crate's errors.

use alloc::string::String;
use alloc::vec::Vec;

mod area;
mod blocks;
mod net;
pub(crate) mod parcels;
pub(crate) mod util;
mod water;

pub use parcels::{PARCEL_MIN_ANGLE, parcels};
pub use util::{Location, area, locate, overlap_area, polygon_distance, touches};
pub use water::bridges;

/// a point in metres (x east, y north)
pub type Pt = [f64; 2];

/// the narrowest line width (metres); thinner lines are left out with an Issue
pub const MIN_WIDTH: f64 = 0.01;

/// the widest line (metres)
pub const MAX_WIDTH: f64 = 1000.0;

/// the most points of all lines together
pub const MAX_POINTS: usize = 1 << 20;

/// The narrowest tip of land (metres) a junction leaves between two streets meeting at less than 60 degrees: where
/// their edges would meet in a needle (or a fillet narrower than this rounds them), the junction cuts across where
/// the land between them is this wide.
pub const MIN_LAND_TIP: f64 = 4.0;

/// A centre line: a street, a lane, a path, a river.  `width` is the full width (both sides); `widths`, when not
/// empty, one per point instead (linear between them).  `radius`: the corners where this line meets another are
/// rounded by the smaller of the two radii.  `closed`: the last point joins the first (a ring road).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub points: Vec<Pt>,
    pub width: f64,
    pub widths: Vec<f64>,
    pub radius: f64,
    pub closed: bool,
}

impl Line {
    /// an open line of one width, sharp corners
    pub fn new(points: Vec<Pt>, width: f64) -> Line {
        Line { points, width, widths: Vec::new(), radius: 0.0, closed: false }
    }

    /// the same with a corner radius
    pub fn with_radius(mut self, radius: f64) -> Line {
        self.radius = radius;
        self
    }

    /// the same with a width per point
    pub fn with_widths(mut self, widths: Vec<f64>) -> Line {
        self.widths = widths;
        self
    }

    /// the same, closed
    pub fn ring(mut self) -> Line {
        self.closed = true;
        self
    }
}

/// How a network is noded and drawn.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Options {
    /// an open end this near another line (metres) moves onto it: a near miss becomes a junction, an end
    /// that overshoots a little is pulled back; 0: only exact contact counts
    pub snap: f64,
    /// how far an arc's chords may stray from it (metres): the fillets, joins and caps
    pub tolerance: f64,
    /// dead ends rounded (a half circle) instead of cut square
    pub round_ends: bool,
    /// land pieces smaller than this (square metres) are reported (Issue::TinyBlock), not returned as blocks
    pub min_area: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options { snap: 0.5, tolerance: 0.05, round_ends: false, min_area: 1.0 }
    }
}

/// What was wrong with a line that was left out.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Bad {
    /// the width is not a number in MIN_WIDTH..=MAX_WIDTH
    Width,
    /// `widths` is not empty and has not one width per point
    Widths,
    /// the radius is negative or not finite
    Radius,
    /// a coordinate is not finite
    Point,
}

/// What building a network, its street areas or its blocks repaired, reduced or left out.
#[derive(Clone, Debug, PartialEq)]
pub enum Issue {
    /// a line was left out
    BadLine { line: u32, why: Bad },
    /// a line without length (fewer than two distinct points) was left out
    ZeroLength { line: u32 },
    /// an end of a line (`end`: the last point, else the first) moved onto another line
    Snapped { line: u32, end: bool, from: Pt, to: Pt },
    /// two lines lie on each other along a stretch; the stretch belongs to the first
    Overlap { lines: [u32; 2], at: Pt },
    /// the corner radius at a node had to shrink for lack of room (the smallest radius used there)
    RadiusReduced { node: u32, radius: f64 },
    /// a piece of land smaller than Options::min_area
    TinyBlock { at: Pt, area: f64 },
    /// a bounded face of the graph without land: the streets cover it
    CoveredFace { face: u32 },
}

impl Issue {
    /// the issue in words (German)
    pub fn message(&self) -> String {
        use alloc::format;
        match self {
            Issue::BadLine { line, why } => {
                let w = match why {
                    Bad::Width => format!("die Breite liegt nicht zwischen {} und {} m", MIN_WIDTH, MAX_WIDTH),
                    Bad::Widths => "die Breiten passen nicht zu den Punkten (eine je Punkt)".into(),
                    Bad::Radius => "der Radius ist negativ oder keine Zahl".into(),
                    Bad::Point => "eine Koordinate ist keine Zahl".into(),
                };
                format!("Linie {}: ausgelassen, {}", line, w)
            }
            Issue::ZeroLength { line } => format!("Linie {}: ausgelassen, sie hat keine Länge", line),
            Issue::Snapped { line, end, to, .. } => format!(
                "Linie {}: das {} Ende auf die Linie daneben gezogen ({:.2} / {:.2})",
                line,
                if *end { "letzte" } else { "erste" },
                to[0],
                to[1]
            ),
            Issue::Overlap { lines, at } => {
                format!("die Linien {} und {} liegen aufeinander (bei {:.2} / {:.2})", lines[0], lines[1], at[0], at[1])
            }
            Issue::RadiusReduced { node, radius } => {
                format!("Knoten {}: der Eckradius auf {:.2} m verkleinert, für mehr fehlt der Platz", node, radius)
            }
            Issue::TinyBlock { at, area } => {
                format!("ein Stück Land von nur {:.2} m² bei {:.2} / {:.2}", area, at[0], at[1])
            }
            Issue::CoveredFace { face } => format!("Fläche {}: die Straßen decken sie ganz", face),
        }
    }
}

/// What a node is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// a dead end: one arm
    End,
    /// two arms: one line ends where another begins, or the node of a closed line without crossings
    Joint,
    /// three or more arms, at most one line passing through (a T, a Y, lines meeting at their ends)
    Junction,
    /// two or more lines passing through
    Crossing,
}

/// An arm of a node: the edge and whether it starts at the node (else it ends there).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Arm {
    pub edge: u32,
    pub out: bool,
}

/// A node of the network.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub point: Pt,
    pub kind: NodeKind,
    /// counter-clockwise by the direction the edges leave in, from east
    pub arms: Vec<Arm>,
    /// the lines with an arm here, rising
    pub lines: Vec<u32>,
}

/// An edge: the piece of a line between two nodes, in the line's direction.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub line: u32,
    pub from: u32,
    pub to: u32,
    pub points: Vec<Pt>,
    /// the full width at each point
    pub widths: Vec<f64>,
    /// where it starts and ends along its line (metres from the line's first point; on a closed line the end may
    /// pass the line's length)
    pub start: f64,
    pub end: f64,
    pub length: f64,
    pub radius: f64,
}

/// A bounded face of the planar graph: its boundary counter-clockwise as (edge, along the edge's direction), its
/// area (between the centre lines) and the outer boundaries of the parts of the network inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub boundary: Vec<(u32, bool)>,
    pub area: f64,
    pub holes: Vec<Vec<(u32, bool)>>,
}

/// The planar graph of a set of centre lines (Network::build).
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
    pub issues: Vec<Issue>,
    pub options: Options,
    /// the number of lines it was built from
    pub lines: u32,
    // per half-edge (2e along edge e, 2e + 1 against it) the face on its left (u32::MAX: unbounded)
    pub(crate) half_face: Vec<u32>,
    // the grid points of each edge (exact directions)
    pub(crate) grid: Vec<Vec<[i64; 2]>>,
}

/// What a street piece belongs to.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    Edge(u32),
    Node(u32),
}

/// What a boundary edge of a street piece or a block lies on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Facing {
    /// the side of a street: its line, the edge, left or right of the edge's direction
    Side { line: u32, edge: u32, left: bool },
    /// the square or round end of a street at a dead end
    End { line: u32, edge: u32 },
    /// the corner of a junction between two of its arms (the fillet)
    Corner { node: u32, lines: [u32; 2] },
    /// inside the street area: the seam to another piece (a junction's mouth)
    Seam(Owner),
    /// the outline of the region (blocks)
    Outline,
    /// something else
    Other,
}

impl Facing {
    /// the line of a street side or end
    pub fn line(&self) -> Option<u32> {
        match *self {
            Facing::Side { line, .. } | Facing::End { line, .. } => Some(line),
            _ => None,
        }
    }

    /// a street's side, end or corner: where a parcel has its front
    pub fn is_front(&self) -> bool {
        matches!(self, Facing::Side { .. } | Facing::End { .. } | Facing::Corner { .. })
    }
}

/// A piece of the street area: outer contours counter-clockwise, holes clockwise, and per contour what each edge
/// (from point i to point i + 1) faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub owner: Owner,
    pub contours: Vec<Vec<Pt>>,
    pub facing: Vec<Vec<Facing>>,
    pub area: f64,
}

/// The street area of a network (Network::streets): pieces that do not overlap.
#[derive(Clone, Debug, PartialEq)]
pub struct Streets {
    pub pieces: Vec<Piece>,
    pub issues: Vec<Issue>,
    // per edge and node its piece
    pub(crate) of_edge: Vec<Option<u32>>,
    pub(crate) of_node: Vec<Option<u32>>,
    pub(crate) boxes: Vec<[f64; 4]>,
}

/// A block: land between streets, outer contour counter-clockwise first, holes clockwise; per contour what each
/// edge faces.  `face`: the face of the graph it lies in; `outline`: it touches the region's outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub contours: Vec<Vec<Pt>>,
    pub facing: Vec<Vec<Facing>>,
    pub face: Option<u32>,
    pub area: f64,
    pub outline: bool,
}

/// The blocks of a network and what was too small for one.
#[derive(Clone, Debug, PartialEq)]
pub struct Blocks {
    pub blocks: Vec<Block>,
    pub issues: Vec<Issue>,
}

/// How a block is cut into parcels.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ParcelOptions {
    /// the range of front widths (metres)
    pub min_width: f64,
    pub max_width: f64,
    /// the deepest a parcel reaches from its front (metres; an old town's plots are 20 to 40 m deep); f64::INFINITY:
    /// always to the middle of the block (or to the outline of an open one)
    pub max_depth: f64,
    /// the widths are drawn from this seed (the same seed, the same parcels)
    pub seed: u64,
    /// a front that turns by more than this (degrees, towards the block) is a corner: a corner parcel takes it
    pub corner_turn: f64,
    /// with a finite depth, land left behind the parcels from this area on (square metres) stays yard land
    /// (Parcels::rest); smaller gaps join the parcel next to them.  (Every parcel also gets at least min(3 m,
    /// min_width / 2) between facing edges, convex corners of PARCEL_MIN_ANGLE and min_width² / 4 in area.)
    pub min_rest: f64,
}

impl Default for ParcelOptions {
    fn default() -> ParcelOptions {
        ParcelOptions { min_width: 6.0, max_width: 14.0, max_depth: 40.0, seed: 1, corner_turn: 45.0, min_rest: 20.0 }
    }
}

/// A stretch of a parcel's boundary on a street: what it faces, its points, its length.
#[derive(Clone, Debug, PartialEq)]
pub struct Front {
    pub facing: Facing,
    pub points: Vec<Pt>,
    pub length: f64,
}

/// A parcel: its contours (outer counter-clockwise first), its fronts in order along the block's boundary,
/// whether it takes a corner (fronts on two streets), whether a width had to leave the range, its area.
#[derive(Clone, Debug, PartialEq)]
pub struct Parcel {
    pub contours: Vec<Vec<Pt>>,
    pub fronts: Vec<Front>,
    pub corner: bool,
    /// its width along a street (a corner parcel: one of its two) lies outside the range: the run of front was
    /// too short for the range, or too long for a whole number of widths in it
    pub out_of_range: bool,
    pub area: f64,
}

impl Parcel {
    /// the length of its fronts along streets and corners
    pub fn front_length(&self) -> f64 {
        self.fronts.iter().fold(0.0, |s, f| s + f.length)
    }
}

/// The parcels of a block and the land behind them that no parcel takes (each an outer contour and holes).
#[derive(Clone, Debug, PartialEq)]
pub struct Parcels {
    pub parcels: Vec<Parcel>,
    pub rest: Vec<Vec<Vec<Pt>>>,
}

/// Where a street's centre line runs over water: the edge, its line, the water body (an index into the list
/// given), the points on the banks, their positions along the line, the span between them (metres along the
/// centre line), the street's width there and the deck (the street area over the water; a junction on the
/// water is not part of it).
#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    pub edge: u32,
    pub line: u32,
    pub water: u32,
    pub from: Pt,
    pub to: Pt,
    pub start: f64,
    pub end: f64,
    pub span: f64,
    pub width: f64,
    pub deck: Vec<Vec<Pt>>,
}

/// The point of a network nearest to a given one: the edge, its line, the point, the distance, and where it lies
/// along the line.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Nearest {
    pub edge: u32,
    pub line: u32,
    pub point: Pt,
    pub distance: f64,
    pub position: f64,
}

/// The connected parts of a network: their number, the part of each node and of each edge (0, 1, ... in the
/// order of their first node).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Components {
    pub count: u32,
    pub of_node: Vec<u32>,
    pub of_edge: Vec<u32>,
}

// Colour spaces (ISO 32000-1, 8.6) and functions (7.10) as drawing needs them: every colour
// becomes sRGB. DeviceGray and DeviceRGB are taken as they are, DeviceCMYK through the
// Neugebauer model of SWOP inks (cmyk_rgb); but a device space is first what the resources'
// DefaultGray / DefaultRGB / DefaultCMYK make it (8.6.5.6), else the profile of the output
// intent with its number of components (14.11.5, the page's first, PDF 2.0), as MuPDF and
// Acrobat do.  CalGray and CalRGB through their gamma and matrix, Lab through XYZ to sRGB,
// ICCBased through its profile into sRGB (img_core::icc_cms, LittleCMS's maths; the rendering
// intent of ri / RI / an image's /Intent, black point compensation as Acrobat, MuPDF and
// Poppler use it); a profile that is broken, not supported, larger than ICC_MAX or of another
// component count than /N gives /Alternate (8.6.5.5), else the device space of /N.  Indexed
// through its table, Separation and DeviceN through their tint transform (Separation /All as
// black, /None paints nothing), Pattern with its underlying space.  Pixels of images and
// shadings take a ColorGrid of the profile (at most ICC_GRIDS per document, then the exact
// transform).
// Functions: sampled (type 0, multilinear), exponential (2), stitching (3) and the PostScript
// calculator (4, compiled once).  A function and the functions in it are parsed once for each
// reference, hold at most MAX_SAMPLES samples and MAX_NODES functions together, and one call
// does at most PS_BUDGET steps through all of them (a stitching function may name the same
// sampled one 1024 times, and arrays of arrays of programs run for each pixel).

use super::super::object::{Dict, Object, Ref};
use super::super::Document;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell};
use img_core::icc_cms::{profile_info, ColorGrid, ColorTransform};
use img_core::icc_xform::{IccXform, ICF_BPC};

const MAX_DEPTH: u32 = 8;
/// the samples of a function and the functions inside it together
const MAX_SAMPLES: usize = 1 << 22;
/// the functions inside one function
const MAX_NODES: u32 = 4096;
const PS_STACK: usize = 100;
/// the steps of one call: PostScript operators, the corners of sampled functions, functions
const PS_BUDGET: u32 = 10_000;
const PS_MAX_OPS: usize = 1 << 16;

/// what parsing a function has seen: functions by reference, what is left
struct FuncParse<'a> {
    doc: &'a Document,
    seen: BTreeMap<Ref, Option<Rc<Func>>>,
    samples: usize,
    nodes: u32,
}

pub(super) fn floor(x: f64) -> f64 {
    if !(x.abs() < 4.0e18) {
        return x;
    }
    let t = x as i64 as f64;
    if t > x { t - 1.0 } else { t }
}

pub(super) fn ceil(x: f64) -> f64 {
    -floor(-x)
}

pub(super) fn sqrt(x: f64) -> f64 {
    if !(x > 0.0) {
        return 0.0;
    }
    rt::fx::sqrtd(x)
}

pub(super) fn pow(x: f64, y: f64) -> f64 {
    if x < 0.0 {
        if floor(y) == y {
            let r = rt::x87::pow(-x, y);
            return if (y as i64) & 1 == 1 { -r } else { r };
        }
        return 0.0;
    }
    if x == 0.0 {
        return if y > 0.0 { 0.0 } else if y == 0.0 { 1.0 } else { f64::INFINITY };
    }
    rt::x87::pow(x, y)
}

fn num(doc: &Document, o: &Object) -> Option<f64> {
    doc.resolve(o).as_f64().filter(|v| v.is_finite())
}

pub(super) fn nums(doc: &Document, o: &Object) -> Vec<f64> {
    match doc.resolve(o) {
        Object::Array(a) => a.iter().filter_map(|v| num(doc, v)).collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- functions

#[derive(Clone, Copy, Debug)]
pub(super) enum Ps {
    Num(f64),
    Bool(bool),
    Op(u8),
    /// jump forward by n when the popped value is false
    IfNot(u32),
    Jump(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum V {
    R(f64),
    I(i64),
    B(bool),
}

impl V {
    fn f(self) -> f64 {
        match self {
            V::R(v) => v,
            V::I(v) => v as f64,
            V::B(b) => b as u8 as f64,
        }
    }
}

static PS_OPS: [&[u8]; 40] = [
    b"abs", b"add", b"atan", b"ceiling", b"cos", b"cvi", b"cvr", b"div", b"exp", b"floor", b"idiv", b"ln", b"log", b"mod",
    b"mul", b"neg", b"round", b"sin", b"sqrt", b"sub", b"truncate", b"and", b"bitshift", b"eq", b"false", b"ge", b"gt",
    b"le", b"lt", b"ne", b"not", b"or", b"true", b"xor", b"copy", b"dup", b"exch", b"index", b"pop", b"roll",
];

pub(super) enum Func {
    Sampled { m: usize, n: usize, domain: Vec<f64>, range: Vec<f64>, size: Vec<usize>, encode: Vec<f64>, decode: Vec<f64>, samples: Vec<f32> },
    Exp { c0: Vec<f64>, c1: Vec<f64>, e: f64, domain: [f64; 2], range: Vec<f64> },
    Stitch { fns: Vec<Rc<Func>>, bounds: Vec<f64>, encode: Vec<f64>, domain: [f64; 2], n: usize },
    Calc { prog: Vec<Ps>, domain: Vec<f64>, range: Vec<f64> },
    /// an array of functions of one output each
    Many(Vec<Rc<Func>>),
}

fn clampd(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_nan() {
        lo
    } else if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn interp(x: f64, x0: f64, x1: f64, y0: f64, y1: f64) -> f64 {
    if (x1 - x0).abs() < 1e-30 { y0 } else { y0 + (x - x0) * (y1 - y0) / (x1 - x0) }
}

impl Func {
    pub fn parse(doc: &Document, o: &Object) -> Option<Rc<Func>> {
        let mut p = FuncParse { doc, seen: BTreeMap::new(), samples: 0, nodes: 0 };
        Func::parse_at(&mut p, o, 0)
    }

    fn parse_at(p: &mut FuncParse, o: &Object, depth: u32) -> Option<Rc<Func>> {
        if depth > MAX_DEPTH {
            return None;
        }
        if let Object::Ref(r) = o {
            if let Some(f) = p.seen.get(r) {
                return f.clone();
            }
        }
        p.nodes += 1;
        if p.nodes > MAX_NODES {
            return None;
        }
        let f = Func::parse_one(p, o, depth);
        if let Object::Ref(r) = o {
            p.seen.insert(*r, f.clone());
        }
        f
    }

    fn parse_one(p: &mut FuncParse, o: &Object, depth: u32) -> Option<Rc<Func>> {
        let doc = p.doc;
        let o = doc.resolve(o);
        if let Object::Array(a) = &o {
            let fns: Option<Vec<_>> = a.iter().take(32).map(|f| Func::parse_at(p, f, depth + 1)).collect();
            return Some(Rc::new(Func::Many(fns?)));
        }
        let (d, stream) = match &o {
            Object::Dict(d) => (d.clone(), None),
            Object::Stream(s) => (s.dict.clone(), Some(s.clone())),
            _ => return None,
        };
        let domain = nums(doc, d.get("Domain")?);
        let range = d.get("Range").map(|r| nums(doc, r)).unwrap_or_default();
        if domain.len() < 2 || domain.len() % 2 != 0 {
            return None;
        }
        match doc.key(&d, "FunctionType").as_int()? {
            0 => {
                let s = stream?;
                let m = domain.len() / 2;
                let n = range.len() / 2;
                if n == 0 || m > 8 {
                    return None;
                }
                let size: Vec<usize> = nums(doc, d.get("Size")?).iter().map(|&v| v.max(1.0).min(1e7) as usize).collect();
                if size.len() != m {
                    return None;
                }
                let total = size.iter().try_fold(n, |acc, &s| acc.checked_mul(s).filter(|&t| t <= MAX_SAMPLES))?;
                p.samples += total;
                if p.samples > MAX_SAMPLES {
                    return None;
                }
                let bps = doc.key(&d, "BitsPerSample").as_int()?;
                if ![1, 2, 4, 8, 12, 16, 24, 32].contains(&bps) {
                    return None;
                }
                let mut encode = d.get("Encode").map(|e| nums(doc, e)).unwrap_or_default();
                if encode.len() != 2 * m {
                    encode = size.iter().flat_map(|&s| [0.0, (s - 1) as f64]).collect();
                }
                let mut decode = d.get("Decode").map(|e| nums(doc, e)).unwrap_or_default();
                if decode.len() != 2 * n {
                    decode = range.clone();
                }
                let data = doc.decode(&s).ok()?;
                let mut samples = Vec::with_capacity(total);
                let max = ((1u64 << bps) - 1) as f64;
                let mut bit = 0usize;
                for _ in 0..total {
                    let mut v: u64 = 0;
                    for _ in 0..bps {
                        let byte = data.get(bit / 8).copied().unwrap_or(0);
                        v = v << 1 | ((byte >> (7 - bit % 8)) & 1) as u64;
                        bit += 1;
                    }
                    samples.push((v as f64 / max) as f32);
                }
                Some(Rc::new(Func::Sampled { m, n, domain, range, size, encode, decode, samples }))
            }
            2 => {
                let c0 = d.get("C0").map(|v| nums(doc, v)).unwrap_or_else(|| vec![0.0]);
                let c1 = d.get("C1").map(|v| nums(doc, v)).unwrap_or_else(|| vec![1.0]);
                if c0.len() != c1.len() || c0.is_empty() {
                    return None;
                }
                let e = doc.key(&d, "N").as_f64()?;
                Some(Rc::new(Func::Exp { c0, c1, e, domain: [domain[0], domain[1]], range }))
            }
            3 => {
                let fo = doc.key(&d, "Functions");
                let fa = fo.as_array()?;
                if fa.is_empty() || fa.len() > 1024 {
                    return None;
                }
                let fns: Option<Vec<_>> = fa.iter().map(|f| Func::parse_at(p, f, depth + 1)).collect();
                let fns = fns?;
                let bounds = nums(doc, d.get("Bounds")?);
                let encode = nums(doc, d.get("Encode")?);
                if bounds.len() + 1 != fns.len() || encode.len() < 2 * fns.len() {
                    return None;
                }
                let n = fns[0].outputs();
                Some(Rc::new(Func::Stitch { fns, bounds, encode, domain: [domain[0], domain[1]], n }))
            }
            4 => {
                let s = stream?;
                let data = doc.decode(&s).ok()?;
                let prog = compile(&data)?;
                Some(Rc::new(Func::Calc { prog, domain, range }))
            }
            _ => None,
        }
    }

    pub fn outputs(&self) -> usize {
        match self {
            Func::Sampled { n, .. } => *n,
            Func::Exp { c0, .. } => c0.len(),
            Func::Stitch { n, .. } => *n,
            Func::Calc { range, .. } => (range.len() / 2).max(1),
            Func::Many(f) => f.len(),
        }
    }

    /// the outputs for `input` into out (cleared first)
    pub fn eval(&self, input: &[f64], out: &mut Vec<f64>) {
        out.clear();
        let mut work = PS_BUDGET;
        self.eval_at(input, out, 0, &mut work);
    }

    fn eval_at(&self, input: &[f64], out: &mut Vec<f64>, depth: u32, work: &mut u32) {
        if depth > MAX_DEPTH || *work == 0 {
            return;
        }
        *work -= 1;
        match self {
            Func::Many(fs) => {
                let mut one = Vec::new();
                for f in fs {
                    one.clear();
                    f.eval_at(input, &mut one, depth + 1, work);
                    out.push(one.first().copied().unwrap_or(0.0));
                }
            }
            Func::Exp { c0, c1, e, domain, range } => {
                let x = clampd(input.first().copied().unwrap_or(0.0), domain[0], domain[1]);
                let xe = pow(x, *e);
                for i in 0..c0.len() {
                    let mut v = c0[i] + xe * (c1[i] - c0[i]);
                    if range.len() >= 2 * i + 2 {
                        v = clampd(v, range[2 * i], range[2 * i + 1]);
                    }
                    out.push(v);
                }
            }
            Func::Stitch { fns, bounds, encode, domain, .. } => {
                let x = clampd(input.first().copied().unwrap_or(0.0), domain[0], domain[1]);
                let mut k = bounds.iter().position(|&b| x < b).unwrap_or(bounds.len());
                k = k.min(fns.len() - 1);
                let lo = if k == 0 { domain[0] } else { bounds[k - 1] };
                let hi = if k == bounds.len() { domain[1] } else { bounds[k] };
                let t = interp(x, lo, hi, encode[2 * k], encode[2 * k + 1]);
                fns[k].eval_at(&[t], out, depth + 1, work);
            }
            Func::Sampled { m, n, domain, range, size, encode, decode, samples } => {
                *work = work.saturating_sub(((1u32 << *m) * *n as u32).max(1));
                // the position in the sample grid of each input, then multilinear
                let mut idx = [0usize; 8];
                let mut frac = [0f64; 8];
                for i in 0..*m {
                    let x = clampd(input.get(i).copied().unwrap_or(0.0), domain[2 * i], domain[2 * i + 1]);
                    let e = interp(x, domain[2 * i], domain[2 * i + 1], encode[2 * i], encode[2 * i + 1]);
                    let e = clampd(e, 0.0, (size[i] - 1) as f64);
                    let f = floor(e);
                    idx[i] = (f as usize).min(size[i] - 1);
                    frac[i] = if idx[i] + 1 < size[i] { e - f } else { 0.0 };
                }
                for j in 0..*n {
                    let mut acc = 0.0;
                    for corner in 0..(1usize << *m) {
                        let mut w = 1.0;
                        let mut off = 0usize;
                        let mut stride = 1usize;
                        for i in 0..*m {
                            let up = corner >> i & 1 == 1;
                            w *= if up { frac[i] } else { 1.0 - frac[i] };
                            let p = if up { (idx[i] + 1).min(size[i] - 1) } else { idx[i] };
                            off += p * stride;
                            stride *= size[i];
                        }
                        if w != 0.0 {
                            acc += w * samples.get(off * n + j).copied().unwrap_or(0.0) as f64;
                        }
                    }
                    let v = decode[2 * j] + acc * (decode[2 * j + 1] - decode[2 * j]);
                    out.push(clampd(v, range[2 * j], range[2 * j + 1]));
                }
            }
            Func::Calc { prog, domain, range } => {
                let mut st: Vec<V> = Vec::with_capacity(16);
                for i in 0..domain.len() / 2 {
                    st.push(V::R(clampd(input.get(i).copied().unwrap_or(0.0), domain[2 * i], domain[2 * i + 1])));
                }
                run(prog, &mut st, work);
                let n = range.len() / 2;
                let base = st.len().saturating_sub(n);
                for j in 0..n {
                    let v = st.get(base + j).map(|v| v.f()).unwrap_or(0.0);
                    out.push(clampd(v, range[2 * j], range[2 * j + 1]));
                }
            }
        }
    }
}

enum Item {
    P(Ps),
    Proc(Vec<Item>),
}

/// a PostScript calculator program: { ... } with nested { } if and { } { } ifelse, as one list
/// of instructions with forward jumps
fn compile(src: &[u8]) -> Option<Vec<Ps>> {
    use super::super::lex::Tok;
    let mut lx = super::super::lex::Lexer::new(src, 0);
    let mut stack: Vec<Vec<Item>> = Vec::new();
    let mut ops = 0usize;
    let top = loop {
        let t = lx.next();
        lx.reset_budget();
        ops += 1;
        if ops > PS_MAX_OPS || stack.len() > 100 {
            return None;
        }
        let item = match t {
            Tok::Eof => return None,
            Tok::BraceOpen => {
                stack.push(Vec::new());
                continue;
            }
            Tok::BraceClose => {
                let done = stack.pop()?;
                match stack.last_mut() {
                    Some(parent) => {
                        parent.push(Item::Proc(done));
                        continue;
                    }
                    None => break done,
                }
            }
            Tok::Int(v) => Ps::Num(v as f64),
            Tok::Real(v) => Ps::Num(v),
            Tok::Kw(b"true") => Ps::Bool(true),
            Tok::Kw(b"false") => Ps::Bool(false),
            Tok::Kw(b"if") => {
                let cur = stack.last_mut()?;
                let Some(Item::Proc(a)) = cur.pop() else { return None };
                cur.push(Item::Proc(vec![Item::Proc(a)]));
                continue;
            }
            Tok::Kw(b"ifelse") => {
                let cur = stack.last_mut()?;
                let Some(Item::Proc(b)) = cur.pop() else { return None };
                let Some(Item::Proc(a)) = cur.pop() else { return None };
                cur.push(Item::Proc(vec![Item::Proc(a), Item::Proc(b)]));
                continue;
            }
            Tok::Kw(k) => Ps::Op(PS_OPS.iter().position(|&o| o == k)? as u8),
            _ => return None,
        };
        stack.last_mut()?.push(Item::P(item));
    };
    let mut out = Vec::new();
    flatten(&top, &mut out, 0)?;
    Some(out)
}

/// a conditional is a Proc holding one (if) or two (ifelse) Procs; a Proc anywhere else is an error
fn flatten(items: &[Item], out: &mut Vec<Ps>, depth: u32) -> Option<()> {
    if depth > 100 {
        return None;
    }
    for it in items {
        match it {
            Item::P(p) => out.push(*p),
            Item::Proc(c) => match c.as_slice() {
                [Item::Proc(a)] => {
                    let at = out.len();
                    out.push(Ps::IfNot(0));
                    flatten(a, out, depth + 1)?;
                    out[at] = Ps::IfNot((out.len() - at - 1) as u32);
                }
                [Item::Proc(a), Item::Proc(b)] => {
                    let at = out.len();
                    out.push(Ps::IfNot(0));
                    flatten(a, out, depth + 1)?;
                    let j = out.len();
                    out.push(Ps::Jump(0));
                    out[at] = Ps::IfNot((out.len() - at - 1) as u32);
                    flatten(b, out, depth + 1)?;
                    out[j] = Ps::Jump((out.len() - j - 1) as u32);
                }
                _ => return None,
            },
        }
    }
    Some(())
}

/// a program on the stack; `budget` is the call's, shared with the functions around it
fn run(prog: &[Ps], st: &mut Vec<V>, budget: &mut u32) {
    let mut pc = 0usize;
    while pc < prog.len() {
        if *budget == 0 || st.len() > PS_STACK {
            return;
        }
        *budget -= 1;
        let p = prog[pc];
        pc += 1;
        match p {
            Ps::Num(v) => st.push(if floor(v) == v && v.abs() < 1e15 { V::I(v as i64) } else { V::R(v) }),
            Ps::Bool(b) => st.push(V::B(b)),
            Ps::Jump(n) => pc += n as usize,
            Ps::IfNot(n) => {
                let c = match st.pop() {
                    Some(V::B(b)) => b,
                    Some(v) => v.f() != 0.0,
                    None => return,
                };
                if !c {
                    pc += n as usize;
                }
            }
            Ps::Op(o) => {
                if !op(o, st) {
                    return;
                }
            }
        }
    }
}

fn op(o: u8, st: &mut Vec<V>) -> bool {
    let name = PS_OPS[o as usize];
    macro_rules! pop {
        () => {
            match st.pop() {
                Some(v) => v,
                None => return false,
            }
        };
    }
    match name {
        b"abs" | b"neg" | b"ceiling" | b"floor" | b"round" | b"truncate" | b"cvi" | b"cvr" | b"sqrt" | b"sin" | b"cos" | b"ln" | b"log" => {
            let v = pop!();
            let r = match (name, v) {
                (b"abs", V::I(i)) => V::I(i.wrapping_abs()),
                (b"neg", V::I(i)) => V::I(i.wrapping_neg()),
                (b"abs", v) => V::R(v.f().abs()),
                (b"neg", v) => V::R(-v.f()),
                (b"ceiling" | b"floor" | b"round" | b"truncate", V::I(i)) => V::I(i),
                (b"ceiling", v) => V::R(-floor(-v.f())),
                (b"floor", v) => V::R(floor(v.f())),
                (b"round", v) => V::R(floor(v.f() + 0.5)),
                (b"truncate", v) => V::R(if v.f() < 0.0 { -floor(-v.f()) } else { floor(v.f()) }),
                (b"cvi", v) => {
                    let f = v.f();
                    V::I(if f.abs() < 9.0e18 { f as i64 } else { 0 })
                }
                (b"cvr", v) => V::R(v.f()),
                (b"sqrt", v) => V::R(sqrt(v.f())),
                (b"sin", v) => V::R(rt::x87::sincos(v.f().to_radians()).1),
                (b"cos", v) => V::R(rt::x87::sincos(v.f().to_radians()).0),
                (b"ln", v) => V::R(if v.f() > 0.0 { rt::x87::rz_log2(v.f()) * core::f64::consts::LN_2 } else { 0.0 }),
                (_, v) => V::R(if v.f() > 0.0 { rt::x87::rz_log2(v.f()) * core::f64::consts::LOG10_2 } else { 0.0 }),
            };
            st.push(r);
        }
        b"add" | b"sub" | b"mul" | b"div" | b"idiv" | b"mod" | b"atan" | b"exp" => {
            let b = pop!();
            let a = pop!();
            let r = match (name, a, b) {
                (b"add", V::I(x), V::I(y)) => V::I(x.wrapping_add(y)),
                (b"sub", V::I(x), V::I(y)) => V::I(x.wrapping_sub(y)),
                (b"mul", V::I(x), V::I(y)) => match x.checked_mul(y) {
                    Some(v) => V::I(v),
                    None => V::R(x as f64 * y as f64),
                },
                (b"idiv", V::I(x), V::I(y)) => V::I(if y == 0 { 0 } else { x.wrapping_div(y) }),
                (b"mod", V::I(x), V::I(y)) => V::I(if y == 0 { 0 } else { x.wrapping_rem(y) }),
                (b"add", a, b) => V::R(a.f() + b.f()),
                (b"sub", a, b) => V::R(a.f() - b.f()),
                (b"mul", a, b) => V::R(a.f() * b.f()),
                (b"div", a, b) => V::R(if b.f() == 0.0 { 0.0 } else { a.f() / b.f() }),
                (b"atan", a, b) => {
                    let mut d = rt::x87::atan2(a.f(), b.f()).to_degrees();
                    if d < 0.0 {
                        d += 360.0;
                    }
                    V::R(d)
                }
                (b"exp", a, b) => V::R(pow(a.f(), b.f())),
                _ => V::I(0),
            };
            st.push(r);
        }
        b"and" | b"or" | b"xor" => {
            let b = pop!();
            let a = pop!();
            st.push(match (a, b) {
                (V::B(x), V::B(y)) => V::B(match name {
                    b"and" => x & y,
                    b"or" => x | y,
                    _ => x ^ y,
                }),
                (a, b) => {
                    let (x, y) = (a.f() as i64, b.f() as i64);
                    V::I(match name {
                        b"and" => x & y,
                        b"or" => x | y,
                        _ => x ^ y,
                    })
                }
            });
        }
        b"not" => {
            let a = pop!();
            st.push(match a {
                V::B(b) => V::B(!b),
                v => V::I(!(v.f() as i64)),
            });
        }
        b"bitshift" => {
            let s = pop!().f() as i64;
            let a = pop!().f() as i64;
            // (unsigned_abs: -s overflowed for i64::MIN, a shift of -inf)
            st.push(V::I(if s >= 0 { a.checked_shl(s.min(63) as u32).unwrap_or(0) } else { a >> s.unsigned_abs().min(63) }));
        }
        b"eq" | b"ne" | b"ge" | b"gt" | b"le" | b"lt" => {
            let b = pop!().f();
            let a = pop!().f();
            st.push(V::B(match name {
                b"eq" => a == b,
                b"ne" => a != b,
                b"ge" => a >= b,
                b"gt" => a > b,
                b"le" => a <= b,
                _ => a < b,
            }));
        }
        b"true" => st.push(V::B(true)),
        b"false" => st.push(V::B(false)),
        b"dup" => {
            let v = *st.last().unwrap_or(&V::I(0));
            if st.is_empty() {
                return false;
            }
            st.push(v);
        }
        b"pop" => {
            pop!();
        }
        b"exch" => {
            let b = pop!();
            let a = pop!();
            st.push(b);
            st.push(a);
        }
        b"copy" => {
            let n = pop!().f() as i64;
            if n < 0 || n as usize > st.len() || st.len() + n as usize > PS_STACK {
                return false;
            }
            let from = st.len() - n as usize;
            for i in 0..n as usize {
                let v = st[from + i];
                st.push(v);
            }
        }
        b"index" => {
            let n = pop!().f() as i64;
            if n < 0 || n as usize >= st.len() {
                return false;
            }
            let v = st[st.len() - 1 - n as usize];
            st.push(v);
        }
        b"roll" => {
            let j = pop!().f() as i64;
            let n = pop!().f() as i64;
            if n < 0 || n as usize > st.len() {
                return false;
            }
            if n > 0 {
                let from = st.len() - n as usize;
                let k = j.rem_euclid(n) as usize;
                st[from..].rotate_right(k);
            }
        }
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------- colour spaces

/// the largest ICC profile used (a larger one gives its /Alternate)
pub(super) const ICC_MAX: usize = 16 << 20;
/// the ColorGrids built for a document (each up to 1 MB and 83521 transforms; then pixels take
/// the exact transform)
pub(super) const ICC_GRIDS: usize = 16;

/// rendering intents (8.6.5.8) in ICC's numbering
pub(super) const RI_PERCEPTUAL: u8 = 0;
pub(super) const RI_RELATIVE: u8 = 1;

/// the intent of a name of 8.6.5.8 (an unknown one is RelativeColorimetric)
pub(super) fn intent_of(n: &[u8]) -> u8 {
    match n {
        b"Perceptual" => RI_PERCEPTUAL,
        b"Saturation" => 2,
        b"AbsoluteColorimetric" => 3,
        _ => RI_RELATIVE,
    }
}

/// an ICC profile of a document and its transforms into sRGB, made when an intent first needs
/// them
pub(super) struct Icc {
    data: Vec<u8>,
    /// the components of its data colour space
    pub n: usize,
    xf: [OnceCell<Option<ColorTransform>>; 4],
    grid: [OnceCell<Option<ColorGrid>>; 4],
    rows: [OnceCell<Option<IccXform>>; 4],
    /// the grids the document may still build
    grids: Rc<Cell<usize>>,
}

impl Icc {
    /// a profile of 1 to 15 components that converts into sRGB under the relative intent
    pub fn new(data: Vec<u8>, grids: Rc<Cell<usize>>) -> Option<Icc> {
        if data.len() > ICC_MAX {
            return None;
        }
        let info = profile_info(&data).ok()?;
        if !(1..=img_core::icc_cms::MAX_CHANNELS).contains(&info.channels) {
            return None;
        }
        let icc = Icc { data, n: info.channels, xf: Default::default(), grid: Default::default(), rows: Default::default(), grids };
        icc.xf(RI_RELATIVE)?;
        Some(icc)
    }

    pub fn xf(&self, intent: u8) -> Option<&ColorTransform> {
        let i = (intent & 3) as usize;
        self.xf[i].get_or_init(|| ColorTransform::new(&self.data, None, i as u32, ICF_BPC).ok()).as_ref()
    }

    /// the grid of an intent (1 to 4 components), while the document may build grids
    pub fn grid(&self, intent: u8) -> Option<&ColorGrid> {
        let i = (intent & 3) as usize;
        self.grid[i]
            .get_or_init(|| {
                let xf = self.xf(intent)?;
                if xf.inputs() > 4 || self.grids.get() == 0 {
                    return None;
                }
                self.grids.set(self.grids.get() - 1);
                ColorGrid::new(xf)
            })
            .as_ref()
    }

    /// 8-bit RGB rows through icc_xform (its vector path; sRGB-like profiles copy): only for a
    /// copy or its matrix path, and only when it gives what the exact transform gives on probe
    /// colours (icc_xform's BPC takes a source's black as it is, LittleCMS makes it neutral
    /// first: a LUT profile with a coloured black differs)
    pub fn rows(&self, intent: u8) -> Option<&IccXform> {
        let i = (intent & 3) as usize;
        self.rows[i]
            .get_or_init(|| {
                if self.n != 3 {
                    return None;
                }
                let x = IccXform::build(Some(&self.data), None, i as u32, ICF_BPC).ok()?;
                if !matches!(x.kind(), img_core::icc_xform::ICX_IDENTITY | img_core::icc_xform::ICX_MATRIX) {
                    return None;
                }
                let exact = self.xf(intent)?;
                const PROBE: [[u8; 3]; 14] = [
                    [0, 0, 0], [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255],
                    [255, 255, 255], [128, 128, 128], [16, 16, 16], [200, 50, 100], [30, 220, 90], [90, 10, 240], [250, 240, 230],
                ];
                let mut row: Vec<u8> = PROBE.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                x.row_in_place(&mut row);
                for (p, q) in PROBE.iter().zip(row.chunks_exact(4)) {
                    let mut o = [0f64; 3];
                    exact.eval(&[p[0] as f64 / 255.0, p[1] as f64 / 255.0, p[2] as f64 / 255.0], &mut o);
                    let e = o.map(|v| super::to8(v) as i32);
                    if (e[0] - q[2] as i32).abs() > 1 || (e[1] - q[1] as i32).abs() > 1 || (e[2] - q[0] as i32).abs() > 1 {
                        return None;
                    }
                }
                Some(x)
            })
            .as_ref()
    }
}

/// what the device spaces become without the resources' Default* (14.11.5): the output intent's
/// profile as an ICCBased space of 1, 3 or 4 components (gray, RGB, CMYK)
#[derive(Clone, Default)]
pub(super) struct Oi(pub [Option<Rc<Cs>>; 3]);

pub(super) enum Cs {
    Gray,
    Rgb,
    Cmyk,
    /// ICCBased: the profile, Range (two per component), the space of /Alternate (or of /N)
    Icc { icc: Rc<Icc>, range: Vec<f64>, alt: Rc<Cs> },
    CalGray { gamma: f64 },
    CalRgb { gamma: [f64; 3], matrix: [f64; 9], wp: [f64; 3] },
    Lab { wp: [f64; 3], range: [f64; 4] },
    Indexed { base: Rc<Cs>, hival: usize, lut: Vec<u8> },
    /// Separation and DeviceN: n tints through the function into the alternate space
    Tint { n: usize, alt: Rc<Cs>, f: Rc<Func>, all: bool, none: bool },
    Pattern { under: Option<Rc<Cs>> },
}

/// the sRGB colours of the 16 combinations of full inks in web offset printing (SWOP; index
/// c | m << 1 | y << 2 | k << 3): paper, the inks and their overprints as the common colour
/// references give them
const INKS: [[f64; 3]; 16] = [
    [1.0, 1.0, 1.0],
    [0.0, 0.6784, 0.9373],
    [0.9255, 0.0, 0.5490],
    [0.1804, 0.1922, 0.5725],
    [1.0, 0.9490, 0.0],
    [0.0, 0.6510, 0.3137],
    [0.9294, 0.1098, 0.1412],
    [0.2118, 0.2119, 0.2235],
    [0.1373, 0.1216, 0.1255],
    [0.0, 0.0588, 0.1412],
    [0.1412, 0.0, 0.0],
    [0.0, 0.0, 0.0078],
    [0.1098, 0.1020, 0.0],
    [0.0, 0.0745, 0.0],
    [0.1333, 0.0, 0.0],
    [0.0, 0.0, 0.0],
];

/// CMYK as RGB: the ink combinations weighted by how much of each ink there is (Demichel's
/// weights, the Neugebauer model of halftone printing)
pub(super) fn cmyk_rgb(c: f64, m: f64, y: f64, k: f64) -> [f64; 3] {
    let v = [clampd(c, 0.0, 1.0), clampd(m, 0.0, 1.0), clampd(y, 0.0, 1.0), clampd(k, 0.0, 1.0)];
    let mut out = [0.0; 3];
    for (i, ink) in INKS.iter().enumerate() {
        let mut w = 1.0;
        for (b, &x) in v.iter().enumerate() {
            w *= if i >> b & 1 == 1 { x } else { 1.0 - x };
        }
        if w != 0.0 {
            for c in 0..3 {
                out[c] += w * ink[c];
            }
        }
    }
    out
}

/// XYZ relative to a white point -> sRGB (Bradford adaptation to D65)
fn xyz_srgb(xyz: [f64; 3], wp: [f64; 3]) -> [f64; 3] {
    const BF: [[f64; 3]; 3] = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];
    const BFI: [[f64; 3]; 3] = [[0.9869929, -0.1470543, 0.1599627], [0.4323053, 0.5183603, 0.0492912], [-0.0085287, 0.0400428, 0.9684867]];
    let d65 = [0.95047, 1.0, 1.08883];
    let mv = |m: &[[f64; 3]; 3], v: [f64; 3]| {
        [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2], m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]]
    };
    let (s, d) = (mv(&BF, wp), mv(&BF, d65));
    let lms = mv(&BF, xyz);
    let adapted = [lms[0] * d[0] / s[0].max(1e-9), lms[1] * d[1] / s[1].max(1e-9), lms[2] * d[2] / s[2].max(1e-9)];
    let x = mv(&BFI, adapted);
    let r = 3.2406 * x[0] - 1.5372 * x[1] - 0.4986 * x[2];
    let g = -0.9689 * x[0] + 1.8758 * x[1] + 0.0415 * x[2];
    let b = 0.0557 * x[0] - 0.2040 * x[1] + 1.0570 * x[2];
    [srgb_gamma(r), srgb_gamma(g), srgb_gamma(b)]
}

fn srgb_gamma(v: f64) -> f64 {
    let v = clampd(v, 0.0, 1.0);
    if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * pow(v, 1.0 / 2.4) - 0.055 }
}

impl Cs {
    pub fn n(&self) -> usize {
        match self {
            Cs::Gray | Cs::CalGray { .. } | Cs::Indexed { .. } | Cs::Pattern { .. } => 1,
            Cs::Rgb | Cs::CalRgb { .. } | Cs::Lab { .. } => 3,
            Cs::Cmyk => 4,
            Cs::Icc { icc, .. } => icc.n,
            Cs::Tint { n, .. } => *n,
        }
    }

    /// the initial colour of the space (8.6.5)
    pub fn initial(&self) -> Vec<f64> {
        match self {
            Cs::Cmyk => vec![0.0, 0.0, 0.0, 1.0],
            Cs::Icc { range, .. } => range.chunks(2).map(|r| clampd(0.0, r[0], r[1])).collect(),
            Cs::Tint { n, .. } => vec![1.0; *n],
            Cs::Lab { range, .. } => vec![0.0, clampd(0.0, range[0], range[1]), clampd(0.0, range[2], range[3])],
            c => vec![0.0; c.n()],
        }
    }

    /// the default Decode of an image's samples (8.9.5.2)
    pub fn decode_default(&self, bpc: u32) -> Vec<f64> {
        match self {
            Cs::Indexed { .. } => vec![0.0, ((1u64 << bpc.min(16)) - 1) as f64],
            Cs::Lab { range, .. } => vec![0.0, 100.0, range[0], range[1], range[2], range[3]],
            Cs::Icc { range, .. } => range.clone(),
            c => (0..c.n()).flat_map(|_| [0.0, 1.0]).collect(),
        }
    }

    /// paints nothing (Separation /None)
    pub fn paints_nothing(&self) -> bool {
        matches!(self, Cs::Tint { none: true, .. })
    }

    /// the colour of a pixel of an image or a shading: through the profile's grid when there is
    /// one
    pub fn rgb_px(&self, c: &[f64], intent: u8) -> [f64; 3] {
        self.rgb_i(c, intent, true)
    }

    /// the work of one pixel's colour: 1, an ICC profile of more than 4 components (no grid) 16
    /// for each of the tetrahedra it interpolates (2^(n - 3): 4096 for 15 components, 80 us)
    pub fn px_cost(&self) -> u64 {
        match self {
            Cs::Icc { icc, .. } if icc.n > 4 => 16 << (icc.n - 3),
            Cs::Indexed { base, .. } => base.px_cost(),
            Cs::Tint { alt, .. } => alt.px_cost(),
            _ => 1,
        }
    }

    /// the components of an ICCBased colour as the profile's inputs 0..1 (by Range)
    pub fn icc_inputs(range: &[f64], c: &[f64], out: &mut [f64]) {
        for (i, o) in out.iter_mut().enumerate() {
            let (lo, hi) = (range.get(2 * i).copied().unwrap_or(0.0), range.get(2 * i + 1).copied().unwrap_or(1.0));
            let v = c.get(i).copied().unwrap_or(0.0);
            *o = if hi > lo { clampd((v - lo) / (hi - lo), 0.0, 1.0) } else { 0.0 };
        }
    }

    /// the colour as RGB 0..1 under an intent; px: a grid may stand for the exact transform
    pub fn rgb_i(&self, c: &[f64], intent: u8, px: bool) -> [f64; 3] {
        let g = |i: usize| c.get(i).copied().unwrap_or(0.0);
        match self {
            Cs::Icc { icc, range, alt } => {
                let mut u = [0f64; 16];
                let n = icc.n.min(15);
                Cs::icc_inputs(range, c, &mut u[..n]);
                if px {
                    if let Some(gr) = icc.grid(intent) {
                        let mut uf = [0f32; 4];
                        for i in 0..n.min(4) {
                            uf[i] = u[i] as f32;
                        }
                        let mut o = [0f32; 3];
                        gr.eval(&uf[..n.min(4)], &mut o);
                        return [o[0] as f64, o[1] as f64, o[2] as f64];
                    }
                }
                match icc.xf(intent) {
                    Some(xf) => {
                        let mut o = [0f64; 3];
                        xf.eval(&u[..n], &mut o);
                        o
                    }
                    None => alt.rgb_i(c, intent, px),
                }
            }
            Cs::Gray => {
                let v = clampd(g(0), 0.0, 1.0);
                [v, v, v]
            }
            Cs::Rgb => [clampd(g(0), 0.0, 1.0), clampd(g(1), 0.0, 1.0), clampd(g(2), 0.0, 1.0)],
            Cs::Cmyk => cmyk_rgb(g(0), g(1), g(2), g(3)),
            Cs::CalGray { gamma } => {
                let v = srgb_gamma(pow(clampd(g(0), 0.0, 1.0), *gamma));
                [v, v, v]
            }
            Cs::CalRgb { gamma, matrix: m, wp } => {
                let a = pow(clampd(g(0), 0.0, 1.0), gamma[0]);
                let b = pow(clampd(g(1), 0.0, 1.0), gamma[1]);
                let c = pow(clampd(g(2), 0.0, 1.0), gamma[2]);
                let xyz = [m[0] * a + m[3] * b + m[6] * c, m[1] * a + m[4] * b + m[7] * c, m[2] * a + m[5] * b + m[8] * c];
                xyz_srgb(xyz, *wp)
            }
            Cs::Lab { wp, range } => {
                let l = clampd(g(0), 0.0, 100.0);
                let a = clampd(g(1), range[0], range[1]);
                let b = clampd(g(2), range[2], range[3]);
                let m = (l + 16.0) / 116.0;
                let ll = m + a / 500.0;
                let nn = m - b / 200.0;
                let gf = |x: f64| if x >= 6.0 / 29.0 { x * x * x } else { 108.0 / 841.0 * (x - 4.0 / 29.0) };
                let (x, y, z) = (wp[0] * gf(ll), wp[1] * gf(m), wp[2] * gf(nn));
                // XYZ (D65-ish white of the space) to linear sRGB
                let r = 3.2406 * x - 1.5372 * y - 0.4986 * z;
                let gg = -0.9689 * x + 1.8758 * y + 0.0415 * z;
                let bb = 0.0557 * x - 0.2040 * y + 1.0570 * z;
                [srgb_gamma(r), srgb_gamma(gg), srgb_gamma(bb)]
            }
            Cs::Indexed { base, hival, lut } => {
                let i = clampd(floor(g(0) + 0.5), 0.0, *hival as f64) as usize;
                let n = base.n();
                let mut comp = [0f64; 32];
                for k in 0..n.min(32) {
                    comp[k] = lut.get(i * n + k).copied().unwrap_or(0) as f64 / 255.0;
                }
                // a Lab or ICC base takes its components from its range
                if let Cs::Lab { range, .. } = &**base {
                    comp[0] *= 100.0;
                    comp[1] = range[0] + comp[1] * (range[1] - range[0]);
                    comp[2] = range[2] + comp[2] * (range[3] - range[2]);
                }
                if let Cs::Icc { range, .. } = &**base {
                    for (k, r) in range.chunks(2).enumerate().take(n.min(32)) {
                        comp[k] = r[0] + comp[k] * (r[1] - r[0]);
                    }
                }
                base.rgb_i(&comp[..n.min(32)], intent, px)
            }
            Cs::Tint { n, alt, f, all, none } => {
                if *none {
                    return [1.0, 1.0, 1.0];
                }
                if *all {
                    let v = 1.0 - clampd(g(0), 0.0, 1.0);
                    return [v, v, v];
                }
                let mut out = Vec::new();
                f.eval(&c[..(*n).min(c.len())], &mut out);
                out.resize(alt.n(), 0.0);
                alt.rgb_i(&out, intent, px)
            }
            Cs::Pattern { .. } => [0.0; 3],
        }
    }

    /// the colour space o under the resources res; device spaces become res's Default* or the
    /// output intent's
    pub fn parse(doc: &Document, o: &Object, res: &Dict, oi: &Oi) -> Option<Rc<Cs>> {
        Cs::parse_at(&Ctx { doc, res, oi, remap: true }, o, 0)
    }

    /// device space k (0 grey, 1 RGB, 2 CMYK): the resources' DefaultGray / DefaultRGB /
    /// DefaultCMYK when it has k's components (8.6.5.6), else the output intent's profile
    /// (14.11.5), else the device space
    pub fn device(doc: &Document, res: &Dict, oi: &Oi, k: usize) -> Rc<Cs> {
        Cs::dev(&Ctx { doc, res, oi, remap: true }, k, 0)
    }

    fn dev(cx: &Ctx, k: usize, depth: u32) -> Rc<Cs> {
        let k = k.min(2);
        if cx.remap {
            const DEFAULT: [&str; 3] = ["DefaultGray", "DefaultRGB", "DefaultCMYK"];
            if let Some(v) = cx.res.get("ColorSpace").map(|c| cx.doc.dict(c)).and_then(|d| d.get(DEFAULT[k]).cloned()) {
                // a Default* space is read without this remapping (its own device spaces stay)
                let inner = Ctx { doc: cx.doc, res: cx.res, oi: cx.oi, remap: false };
                if let Some(c) = Cs::parse_at(&inner, &v, depth + 1) {
                    // a CIE-based, ICCBased or device space (8.6.5.6: not Lab, no special space)
                    if c.n() == [1, 3, 4][k] && !matches!(&*c, Cs::Pattern { .. } | Cs::Indexed { .. } | Cs::Lab { .. } | Cs::Tint { .. }) {
                        return c;
                    }
                }
            }
            if let Some(c) = &cx.oi.0[k] {
                return c.clone();
            }
        }
        Rc::new([Cs::Gray, Cs::Rgb, Cs::Cmyk].into_iter().nth(k).unwrap_or(Cs::Gray))
    }

    fn parse_at(cx: &Ctx, o: &Object, depth: u32) -> Option<Rc<Cs>> {
        if depth > MAX_DEPTH {
            return None;
        }
        let (doc, res) = (cx.doc, cx.res);
        let o = doc.resolve(o);
        let name_of = |n: &[u8]| -> Option<Rc<Cs>> {
            match n {
                b"DeviceGray" | b"G" => Some(Cs::dev(cx, 0, depth)),
                b"DeviceRGB" | b"RGB" => Some(Cs::dev(cx, 1, depth)),
                b"DeviceCMYK" | b"CMYK" => Some(Cs::dev(cx, 2, depth)),
                b"Pattern" => Some(Rc::new(Cs::Pattern { under: None })),
                _ => None,
            }
        };
        match &o {
            Object::Name(n) => {
                // a family name stands for itself; any other name is one of the resources'
                // ColorSpace dictionary (also DefaultGray and the others), and the abbreviations
                // of inline images (G, RGB, CMYK) only when the resources have no such name
                if matches!(n.0.as_slice(), b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" | b"Pattern") {
                    return name_of(&n.0);
                }
                let v = res.get("ColorSpace").map(|c| doc.dict(c)).and_then(|csd| csd.get_bytes(&n.0).cloned());
                match v {
                    Some(v) => Cs::parse_at(cx, &v, depth + 1),
                    None => name_of(&n.0),
                }
            }
            Object::Array(a) => {
                let fam = doc.resolve(a.first()?);
                let fam = fam.as_name()?;
                let arg = |i: usize| a.get(i).map(|v| doc.resolve(v)).unwrap_or(Object::Null);
                match fam {
                    b"DeviceGray" | b"G" | b"DeviceRGB" | b"RGB" | b"DeviceCMYK" | b"CMYK" => name_of(fam),
                    b"CalGray" | b"CalRGB" => {
                        let d = doc.dict(&arg(1));
                        let wp = d.get("WhitePoint").map(|w| nums(doc, w)).unwrap_or_default();
                        let wp = if wp.len() == 3 && wp[1] > 0.0 { [wp[0], wp[1], wp[2]] } else { [0.9505, 1.0, 1.089] };
                        if fam == b"CalGray" {
                            let gamma = doc.key(&d, "Gamma").as_f64().filter(|g| *g > 0.0 && g.is_finite()).unwrap_or(1.0);
                            return Some(Rc::new(Cs::CalGray { gamma }));
                        }
                        let gm = d.get("Gamma").map(|w| nums(doc, w)).unwrap_or_default();
                        let gamma = if gm.len() == 3 && gm.iter().all(|g| *g > 0.0) { [gm[0], gm[1], gm[2]] } else { [1.0; 3] };
                        let mt = d.get("Matrix").map(|w| nums(doc, w)).unwrap_or_default();
                        let matrix = if mt.len() == 9 { [mt[0], mt[1], mt[2], mt[3], mt[4], mt[5], mt[6], mt[7], mt[8]] } else { [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
                        Some(Rc::new(Cs::CalRgb { gamma, matrix, wp }))
                    }
                    b"Lab" => {
                        let d = doc.dict(&arg(1));
                        let wp = d.get("WhitePoint").map(|w| nums(doc, w)).unwrap_or_default();
                        let wp = if wp.len() == 3 && wp[1] > 0.0 { [wp[0], wp[1], wp[2]] } else { [0.9505, 1.0, 1.089] };
                        let r = d.get("Range").map(|w| nums(doc, w)).unwrap_or_default();
                        let range = if r.len() == 4 { [r[0], r[1], r[2], r[3]] } else { [-100.0, 100.0, -100.0, 100.0] };
                        Some(Rc::new(Cs::Lab { wp, range }))
                    }
                    b"ICCBased" => {
                        let s = arg(1);
                        let d = match &s {
                            Object::Stream(s) => s.dict.clone(),
                            Object::Dict(d) => d.clone(),
                            _ => Dict::new(),
                        };
                        let n = doc.key(&d, "N").as_int();
                        let alt = d.get("Alternate").and_then(|alt| Cs::parse_at(cx, alt, depth + 1)).unwrap_or_else(|| match n {
                            Some(1) => Cs::dev(cx, 0, depth),
                            Some(4) => Cs::dev(cx, 2, depth),
                            _ => Cs::dev(cx, 1, depth),
                        });
                        let icc = match &s {
                            Object::Stream(st) => Icc::of(doc, a.get(1).and_then(Object::as_ref), st),
                            _ => None,
                        };
                        // the profile must have /N components (8.6.5.5)
                        let Some(icc) = icc.filter(|i| n == Some(i.n as i64)) else { return Some(alt) };
                        Some(Rc::new(Cs::icc(icc, &nums(doc, &doc.key(&d, "Range")), alt)))
                    }
                    b"Indexed" | b"I" => {
                        let base = Cs::parse_at(cx, &arg(1), depth + 1)?;
                        let hival = arg(2).as_int()?.clamp(0, 255) as usize;
                        let lut = match arg(3) {
                            Object::String(s) => s,
                            Object::Stream(s) => doc.decode(&s).ok()?,
                            _ => return None,
                        };
                        Some(Rc::new(Cs::Indexed { base, hival, lut }))
                    }
                    b"Separation" | b"DeviceN" => {
                        let names: Vec<Vec<u8>> = match arg(1) {
                            Object::Name(n) => vec![n.0],
                            Object::Array(v) => v.iter().filter_map(|x| doc.resolve(x).as_name().map(<[u8]>::to_vec)).collect(),
                            _ => return None,
                        };
                        let n = names.len().clamp(1, 32);
                        let all = fam == b"Separation" && names.first().is_some_and(|x| x == b"All");
                        let none = names.iter().all(|x| x == b"None");
                        let alt = Cs::parse_at(cx, &arg(2), depth + 1).unwrap_or_else(|| Rc::new(Cs::Gray));
                        let f = match Func::parse(doc, &arg(3)) {
                            Some(f) => f,
                            None if all || none => Rc::new(Func::Many(Vec::new())),
                            None => return None,
                        };
                        Some(Rc::new(Cs::Tint { n, alt, f, all, none }))
                    }
                    b"Pattern" => {
                        let under = a.get(1).and_then(|u| Cs::parse_at(cx, u, depth + 1));
                        Some(Rc::new(Cs::Pattern { under }))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// an ICCBased space of a profile: Range (default 0..1 per component; a reversed or empty
    /// pair counts as 0..1) and the space for a profile that fails
    pub fn icc(icc: Rc<Icc>, range: &[f64], alt: Rc<Cs>) -> Cs {
        let n = icc.n;
        let mut r = Vec::with_capacity(2 * n);
        for i in 0..n {
            match (range.get(2 * i), range.get(2 * i + 1)) {
                (Some(&lo), Some(&hi)) if range.len() == 2 * n && hi > lo => r.extend_from_slice(&[lo, hi]),
                _ => r.extend_from_slice(&[0.0, 1.0]),
            }
        }
        Cs::Icc { icc, range: r, alt }
    }
}

/// what parsing a colour space needs besides the object: the resources, the output intent,
/// whether device spaces are remapped (not inside a Default* space)
struct Ctx<'a> {
    doc: &'a Document,
    res: &'a Dict,
    oi: &'a Oi,
    remap: bool,
}

/// the profiles held for a document
const ICC_CACHE: usize = 256;

impl Icc {
    /// the profile of stream s (by its reference r, once per document)
    pub fn of(doc: &Document, r: Option<Ref>, s: &super::super::object::Stream) -> Option<Rc<Icc>> {
        let cache = doc.render_cache();
        if let Some(r) = r {
            if let Some(i) = cache.icc.borrow().get(&r) {
                return i.clone();
            }
        }
        let i = doc.decode(s).ok().and_then(|d| Icc::new(d, cache.icc_grids())).map(Rc::new);
        if let Some(r) = r {
            let mut m = cache.icc.borrow_mut();
            if m.len() < ICC_CACHE {
                m.insert(r, i.clone());
            }
        }
        i
    }
}

/// the output intents of a page (its own, PDF 2.0, then the catalog's): for grey, RGB and CMYK
/// the first DestOutputProfile of that many components
pub(super) fn output_intents(doc: &Document, page: &Dict) -> Oi {
    let mut oi = Oi::default();
    for list in [doc.key(page, "OutputIntents"), doc.key(&doc.catalog(), "OutputIntents")] {
        let Object::Array(a) = list else { continue };
        for e in a.iter().take(64) {
            let d = doc.dict(e);
            let Some(p) = d.get("DestOutputProfile") else { continue };
            let Object::Stream(s) = doc.resolve(p) else { continue };
            let Some(icc) = Icc::of(doc, p.as_ref(), &s) else { continue };
            let k = match icc.n {
                1 => 0,
                3 => 1,
                4 => 2,
                _ => continue,
            };
            if oi.0[k].is_none() {
                let alt = Rc::new([Cs::Gray, Cs::Rgb, Cs::Cmyk].into_iter().nth(k).unwrap_or(Cs::Gray));
                oi.0[k] = Some(Rc::new(Cs::icc(icc, &[], alt)));
            }
        }
    }
    oi
}

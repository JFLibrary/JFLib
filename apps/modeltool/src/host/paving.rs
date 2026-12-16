// host/paving -- (GAME2 wave 5) geom.paving and m.uv_path: ground paved along its ways, kerbs and gutters along theirs
// (pflaster.rs does the work)

use alloc::format;
use alloc::vec::Vec;

use geom::fill::Fill;
use geom::region::FillRule;
use script::{Cx, Fail, Value};

use super::{ModelHost, arg, num, number_of, points2, shown, throw};
use crate::pflaster::{self, Repeat, Way};

/// a number of a map's field (`d` without it)
fn field(cx: &mut Cx, name: &str, m: Value, key: &str, d: f64) -> Result<f64, Fail> {
    match cx.map_get_str(m, key).unwrap_or(Value::Nil) {
        Value::Nil => Ok(d),
        v => match number_of(v) {
            Some(x) if x.is_finite() => Ok(x),
            _ => {
                let s = shown(cx, v);
                Err(throw(cx, name, &format!("{key} muss eine Zahl sein, nicht {s}")))
            }
        },
    }
}

fn truth(cx: &mut Cx, name: &str, m: Value, key: &str) -> Result<bool, Fail> {
    match cx.map_get_str(m, key).unwrap_or(Value::Nil) {
        Value::Nil => Ok(false),
        Value::Bool(b) => Ok(b),
        v => {
            let s = shown(cx, v);
            Err(throw(cx, name, &format!("{key} muss true oder false sein, nicht {s}")))
        }
    }
}

/// {tile, across, along, rows} of an options map
fn repeat(cx: &mut Cx, name: &str, m: Value) -> Result<Repeat, Fail> {
    let tile = field(cx, name, m, "tile", 1.0)?;
    let across = field(cx, name, m, "across", 1.0)?;
    let along = field(cx, name, m, "along", 1.0)?;
    if !(tile > 0.0 && across > 0.0 && along > 0.0) {
        return Err(throw(cx, name, "tile, across und along müssen größer 0 sein"));
    }
    Ok(Repeat { tile, across, along, rows: truth(cx, name, m, "rows")? })
}

/// a list of ways {points, half, on}
fn ways_of(cx: &mut Cx, name: &str, v: Value, what: &str) -> Result<Vec<Way>, Fail> {
    let Some(list) = cx.list(v).map(|l| l.to_vec()) else {
        let s = shown(cx, v);
        return Err(throw(cx, name, &format!("{what} muss eine Liste von Wegen {{points, half, on}} sein, nicht {s}")));
    };
    let mut ways = Vec::with_capacity(list.len());
    for (k, w) in list.iter().enumerate() {
        if !matches!(w, Value::Map(_)) {
            let s = shown(cx, *w);
            return Err(throw(cx, name, &format!("{what}[{k}] muss eine Map {{points, half, on}} sein, nicht {s}")));
        }
        let p = cx.map_get_str(*w, "points").unwrap_or(Value::Nil);
        let pts = points2(cx, name, p, &format!("{what}[{k}].points"))?;
        let half = field(cx, name, *w, "half", 0.0)?;
        if pts.len() < 2 || !(half > 0.0) {
            return Err(throw(cx, name, &format!("{what}[{k}] braucht mindestens zwei Punkte und half (die halbe Breite) größer 0")));
        }
        ways.push(Way { pts, half, on: truth(cx, name, *w, "on")? });
    }
    Ok(ways)
}

impl ModelHost<'_> {
    /// geom.paving(contours, ways, y, options)
    pub(super) fn paving_fn(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let items: Option<Vec<Value>> = cx.list(arg(args, 0)).map(|l| l.to_vec());
        let Some(items) = items.filter(|l| !l.is_empty()) else {
            let s = shown(cx, arg(args, 0));
            return Err(throw(cx, name, &format!("contours muss eine Liste von Umrissen [[[x, z], ...], ...] sein, nicht {s}")));
        };
        let mut contours = Vec::with_capacity(items.len());
        for (k, it) in items.iter().enumerate() {
            contours.push(points2(cx, name, *it, &format!("contours[{k}]"))?);
        }
        let ways = ways_of(cx, name, arg(args, 1), "ways")?;
        if ways.is_empty() {
            return Err(throw(cx, name, "ways braucht mindestens einen Weg {points, half, on}"));
        }
        let y = num(cx, name, args, 2, "y")?;
        let opts = arg(args, 3);
        if !matches!(opts, Value::Nil | Value::Map(_)) {
            let s = shown(cx, opts);
            return Err(throw(cx, name, &format!("options muss eine Map {{tile, rows, across, along}} sein, nicht {s}")));
        }
        let is_map = matches!(opts, Value::Map(_));
        let rep = if is_map { repeat(cx, name, opts)? } else { Repeat::METRES };
        let only = is_map && truth(cx, name, opts, "only")?;
        let without = match if is_map { cx.map_get_str(opts, "without") } else { None } {
            None | Some(Value::Nil) => Vec::new(),
            Some(v) => ways_of(cx, name, v, "without")?,
        };
        cx.spend(1 + contours.iter().map(|c| c.len() as u64).sum::<u64>() / 4 + ways.iter().map(|w| w.pts.len() as u64).sum::<u64>() / 4)?;
        let fill = match Fill::new(&contours, FillRule::EvenOdd) {
            Ok(f) => f,
            Err(e) => return Err(throw(cx, name, e.message())),
        };
        let tris: Vec<[[f64; 2]; 3]> = fill.triangles.iter().map(|t| t.map(|i| fill.points[i as usize])).collect();
        let m = pflaster::pave(&tris, &ways, y, rep, &without, only);
        self.handle_own(cx, name, m, true)
    }

    /// m.uv_path(path, options)
    pub(super) fn uv_path(&mut self, cx: &mut Cx, name: &str, id: usize, rest: &[Value]) -> Result<Value, Fail> {
        let path = points2(cx, name, arg(rest, 0), "path")?;
        if path.len() < 2 {
            return Err(throw(cx, name, "path braucht mindestens zwei Punkte [x, z]"));
        }
        let opts = arg(rest, 1);
        if !matches!(opts, Value::Nil | Value::Map(_)) {
            let s = shown(cx, opts);
            return Err(throw(cx, name, &format!("options muss eine Map {{tile, rows, across, along, turn}} sein, nicht {s}")));
        }
        let is_map = matches!(opts, Value::Map(_));
        let rep = if is_map { repeat(cx, name, opts)? } else { Repeat::METRES };
        let turn = if is_map { field(cx, name, opts, "turn", 0.0)? } else { 0.0 };
        cx.spend(1 + self.meshes[id].triangle_count() as u64 / 16)?;
        let m = pflaster::along(&self.meshes[id], &path, rep, turn);
        self.handle_own(cx, name, m, true)
    }
}

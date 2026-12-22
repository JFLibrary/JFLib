// host/terrain -- (GAME2, the terrain wave) geom.terrain: a ground of heights the script lays its models on
//
//   geom.terrain({x0, z0, step, nx, nz, unit, rows})    lib/geom's Heightfield from whole steps of `unit` (Heightfield::set_steps)
//   t.height(x, z)  t.slope(x, z)  t.range(points)     its surface, as the meshes laid on it have it
//   t.drape(m)      a model built on y = 0, cut along the grid and laid on the ground (streets, kerbs, rails)
//   t.raise(m)      the same without cuts (short things, wires between their masts)
//   t.cut(x0, z0, x1, z1)    the part under a box as data again, for another run (model.write_data)
//
// What lies outside the grid throws: the border's height would be a silent mistake there.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::height::Heightfield;
use script::{Cx, Fail, Value};

use super::{ModelHost, arg, map_of, num, number_of, points2, shown, throw};

/// a terrain and the step its data is written in
pub struct Ground {
    pub field: Heightfield,
    unit: f64,
}

impl Ground {
    /// [x0, z0, x1, z1]
    fn area(&self) -> [f64; 4] {
        let (o, s) = (self.field.origin(), self.field.spacing());
        [o[0], o[1], o[0] + s * (self.field.nx() - 1) as f64, o[1] + s * (self.field.nz() - 1) as f64]
    }

    /// what is wrong with a box outside it
    fn outside(&self, b: [f64; 4]) -> Option<String> {
        let a = self.area();
        // (a micrometre: a turned model's corner on the border)
        let on = 1e-6;
        (b[0] < a[0] - on || b[1] < a[1] - on || b[2] > a[2] + on || b[3] > a[3] + on).then(|| {
            format!("x {:.1} bis {:.1}, z {:.1} bis {:.1} liegt außerhalb des Geländes (x {:.1} bis {:.1}, z {:.1} bis {:.1})", b[0], b[2], b[1], b[3], a[0], a[2], a[1], a[3])
        })
    }
}

impl ModelHost<'_> {
    pub(super) fn terrain_fn(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let m = arg(args, 0);
        if !matches!(m, Value::Map(_)) {
            let s = shown(cx, m);
            return Err(throw(cx, name, &format!("data muss eine Map {{x0, z0, step, nx, nz, unit, rows}} sein, nicht {s}")));
        }
        let mut n = [0.0; 6];
        for (v, key) in n.iter_mut().zip(["x0", "z0", "step", "nx", "nz", "unit"]) {
            match cx.map_get_str(m, key).and_then(number_of) {
                Some(x) if x.is_finite() => *v = x,
                _ => return Err(throw(cx, name, &format!("data.{key} muss eine Zahl sein"))),
            }
        }
        let [x0, z0, step, nx, nz, unit] = n;
        // (at most a few million samples: a town, not the arena's limit)
        if !(nx >= 2.0 && nz >= 2.0 && nx * nz <= 4_000_000.0) {
            return Err(throw(cx, name, "nx und nz: mindestens 2, zusammen höchstens 4 Millionen Punkte"));
        }
        let (nx, nz) = (nx as usize, nz as usize);
        let rows = cx.map_get_str(m, "rows").unwrap_or(Value::Nil);
        let rows: Vec<Value> = cx.list(rows).map(|l| l.to_vec()).unwrap_or_default();
        let mut steps = Vec::with_capacity(nx * nz);
        for r in &rows {
            let row = cx.list(*r).unwrap_or(&[]);
            if row.len() != nx {
                break;
            }
            steps.extend(row.iter().map_while(|v| match v {
                Value::Int(i) => Some(*i),
                Value::Float(f) if *f == (*f as i64) as f64 => Some(*f as i64),
                _ => None,
            }));
        }
        if rows.len() != nz || steps.len() != nx * nz {
            return Err(throw(cx, name, &format!("data.rows muss {nz} Listen von je {nx} ganzen Zahlen haben")));
        }
        cx.spend(1 + steps.len() as u64 / 64)?;
        let made = Heightfield::new(nx, nz, step, [x0, z0], 0).and_then(|mut f| f.set_steps(unit, &steps).map(|()| f));
        match made {
            Ok(field) => {
                self.grounds.push(Ground { field, unit });
                cx.new_object("terrain", (self.grounds.len() - 1) as u64)
            }
            Err(e) => Err(throw(cx, name, e.message())),
        }
    }

    pub(super) fn terrain_get(&self, cx: &mut Cx, id: usize, name: &str) -> Result<Value, Fail> {
        let a = self.grounds[id].area();
        match ["x0", "z0", "x1", "z1"].iter().position(|n| *n == name) {
            Some(i) => Ok(Value::Float(a[i])),
            None => Err(self.no_member(cx, "terrain", name, false)),
        }
    }

    pub(super) fn terrain_method(&mut self, cx: &mut Cx, id: usize, f: &str, rest: &[Value]) -> Result<Value, Fail> {
        let name = format!("{f}()");
        let name = name.as_str();
        let g = &self.grounds[id];
        match f {
            "height" | "slope" => {
                let (x, z) = (num(cx, name, rest, 0, "x")?, num(cx, name, rest, 1, "z")?);
                if let Some(e) = g.outside([x, z, x, z]) {
                    return Err(throw(cx, name, &e));
                }
                if f == "height" {
                    return Ok(Value::Float(g.field.surface(x, z).0));
                }
                let s = g.field.slope(x, z);
                cx.new_list(alloc::vec![Value::Float(s[0]), Value::Float(s[1])])
            }
            "range" => {
                let p = points2(cx, name, arg(rest, 0), "points")?;
                let mut r = [f64::INFINITY, f64::NEG_INFINITY];
                for q in &p {
                    if let Some(e) = g.outside([q[0], q[1], q[0], q[1]]) {
                        return Err(throw(cx, name, &e));
                    }
                    let h = g.field.surface(q[0], q[1]).0;
                    r = [r[0].min(h), r[1].max(h)];
                }
                if p.is_empty() {
                    return Err(throw(cx, name, "points ist leer"));
                }
                cx.new_list(alloc::vec![Value::Float(r[0]), Value::Float(r[1])])
            }
            "drape" | "raise" => {
                let m = self.mesh_arg(cx, name, rest, 0, "das Mesh")?;
                if let Some(e) = self.meshes[m].bounds().and_then(|b| g.outside([b.min.x, b.min.z, b.max.x, b.max.z])) {
                    return Err(throw(cx, name, &e));
                }
                let own = self.own[m];
                let laid = if f == "raise" { Ok(g.field.raise(&self.meshes[m])) } else { g.field.drape(&self.meshes[m]) };
                match laid {
                    Ok(out) => self.handle_own(cx, name, out, own),
                    Err(e) => Err(throw(cx, name, e.message())),
                }
            }
            "cut" => {
                let mut b = [0.0; 4];
                for (i, (v, what)) in b.iter_mut().zip(["x0", "z0", "x1", "z1"]).enumerate() {
                    *v = num(cx, name, rest, i, what)?;
                }
                let (o, s) = (g.field.origin(), g.field.spacing());
                let low = |v: f64, o: f64| geom::math::floor((v - o) / s).max(0.0) as usize;
                let high = |v: f64, o: f64| (-geom::math::floor((o - v) / s)).max(0.0) as usize;
                let part = match g.field.cut(low(b[0], o[0]), low(b[1], o[1]), high(b[2], o[0]), high(b[3], o[1])) {
                    Ok(p) => p,
                    Err(e) => return Err(throw(cx, name, e.message())),
                };
                let unit = g.unit;
                cx.spend(1 + (part.nx() * part.nz()) as u64 / 64)?;
                let mut rows = Vec::with_capacity(part.nz());
                for r in part.to_steps(unit).chunks(part.nx()) {
                    rows.push(cx.new_list(r.iter().map(|v| Value::Int(*v)).collect())?);
                }
                let rows = cx.new_list(rows)?;
                let o = part.origin();
                let numbers = [
                    ("x0", Value::Float(o[0])),
                    ("z0", Value::Float(o[1])),
                    ("step", Value::Float(s)),
                    ("nx", Value::Int(part.nx() as i64)),
                    ("nz", Value::Int(part.nz() as i64)),
                    ("unit", Value::Float(unit)),
                    ("rows", rows),
                ];
                map_of(cx, &numbers)
            }
            _ => Err(self.no_member(cx, "terrain", f, true)),
        }
    }
}

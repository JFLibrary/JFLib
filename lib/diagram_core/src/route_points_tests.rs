// tests of the ways at connection points against the ways Visio 16 itself laid

use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::glue::{self, Target};
use crate::route_styles::tests::fx;

extern crate std;

// (exploration) JF_POINT_ROUTES=FILE: Visio's measured ways (tag, style, A's points ...) against ours
#[test]
fn measured() {
    let Ok(file) = std::env::var("JF_POINT_ROUTES") else { return };
    let text = std::fs::read_to_string(file).unwrap();
    let mut count = std::collections::BTreeMap::new();
    let mut bad = std::string::String::new();
    for l in text.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let num = |s: &str| -> Vec<f64> { s.split([',', ' ']).map(|x| x.parse().unwrap()).collect() };
        // tag, style, box A, box B, begin (wA / wB / x,y,dx,dy of shape 0/1), end, way, code
        let mut fx = fx();
        for c in ["AvenueSizeX", "AvenueSizeY"] {
            fx.set(None, c, 7.5 / 25.4);
        }
        fx.set(None, "RouteStyle", f[1].parse().unwrap());
        let shapes: Vec<_> = f[2].split(';').enumerate().map(|(i, b)| {
            let v = num(b);
            let pts: Vec<[f64; 4]> = [f[3], f[4]].iter().filter_map(|e| e.strip_prefix(&format!("p:{i}:"))).map(|e| { let v = num(&e.replace(':', ",")); [v[0], v[1], v[2], v[3]] }).collect();
            let s = fx.rect_points(i as u32 + 1, [v[0], v[1]], [v[2], v[3]], &pts);
            if v.len() > 4 && v[4] != 0.0 {
                fx.set(Some(s), "ObjType", v[4]);
            }
            s
        }).collect();
        let mut ends = Vec::new();
        let mut rows = [0u32; 8];
        for e in [f[3], f[4]] {
            let q: Vec<&str> = e.split(':').collect();
            let end = match q[0] {
                "f" => ([q[1].parse().unwrap(), q[2].parse().unwrap()], Target::None),
                "w" => (glue::centre(&fx.doc, shapes[q[1].parse::<usize>().unwrap()]), Target::Shape(shapes[q[1].parse::<usize>().unwrap()])),
                _ => {
                    let s = shapes[q[1].parse::<usize>().unwrap()];
                    let row = rows[q[1].parse::<usize>().unwrap()];
                    rows[q[1].parse::<usize>().unwrap()] += 1;
                    let at = glue::connection_points(&fx.doc, s)[row as usize].at;
                    (at, Target::Point { shape: s, row })
                }
            };
            ends.push(end);
        }
        let c = fx.connect_ends(ends[0], ends[1]);
        let got = fx.path(c);
        let code = fx.value(c, "ConFixedCode").unwrap_or(0.0) as i64;
        let want: Vec<[f64; 2]> = f[5].split(' ').map(|p| { let v = num(p); [v[0], v[1]] }).collect();
        let want = crate::route::simplify(want);
        let same = got.len() == want.len() && got.iter().zip(&want).all(|(a, b)| (a[0] - b[0]).abs() < 0.002 && (a[1] - b[1]).abs() < 0.002);
        let form = |w: &[[f64; 2]]| -> std::string::String { w.windows(2).map(|s| { let h = crate::route_styles::tests::heading(s[0], s[1]); if (s[0][0] - s[1][0]).abs() > 1e-3 && (s[0][1] - s[1][1]).abs() > 1e-3 { '/' } else if h[0] > 0.0 { 'R' } else if h[0] < 0.0 { 'L' } else if h[1] > 0.0 { 'U' } else { 'D' } }).collect() };
        let verdict = if same { "ok" } else if form(&got) == form(&want) { "form" } else { "no" };
        *count.entry((f[0].split(' ').next().unwrap().to_string(), f[1].to_string(), verdict)).or_insert(0) += 1;
        let codes = f[6].parse::<i64>() != Ok(code);
        if codes {
            *count.entry((f[0].split(' ').next().unwrap().to_string(), f[1].to_string(), "code")).or_insert(0) += 1;
        }
        if !same || codes {
            bad += &format!("{}\t{}\t{verdict}\tVisio {} {:?} {}\tours {} {:.3?} {code}\n", f[0], f[1], form(&want), &want[1..], f[6], form(&got), &got[1..]);
        }
    }
    for (k, n) in &count {
        std::println!("{k:?} {n}");
    }
    std::fs::write(std::env::var("JF_POINT_OUT").unwrap_or("points-bad.txt".into()), bad).unwrap();
}

// bild_land/haeuser/rohbau -- a house that is being built: its slab with the irons, walls of hollow bricks that go up in steps, lintels, a ceiling on its
// props with the boards at its edge, a frame of concrete, a roof's timber with laths and sheet, the scaffold.  What is how high: landstrich::rohbau, the
// same for the bodies.
//
//   Fluegel::rohbau      a wing in its stage
//   geruest              a scaffold before a wall
//   gestuerzt            what lies there of it when the building was hit

use alloc::vec::Vec;

use landstrich::kirchenbau::Oeffnung;
use landstrich::rohbau::{self as plan, Stand, DECKE, DICK, GERUEST, SCHICHT, STEIN};
use landstrich::ruinen::tiefste;

use super::bogen::{self, Kleid};
use super::farben::{self, Fach};
use super::form::{einheit, wuerfel, Bauplatz, Geruest, Muster, Rahmen, V};
use super::stoffe::{BALKEN, BETON, BRETT, GLATT, HOHLZIEGEL, SCHALUNG, WELLE};
use super::wand::Fluegel;
use super::Stufe;

/// a slab: its middle's frame, half its sides, from y0 to y1
fn platte(bp: &mut Bauplatz, r: &Rahmen, [a, b]: [f32; 2], y0: f32, y1: f32, rand: Kleid, oben: Kleid, unten: bool) {
    let o = |x: f32, y: f32, z: f32| r.p(x, y, z);
    // (in lengths of a colour's field)
    let n = (2.0 * b / 4.0) as usize + 1;
    for i in 0..n {
        let (z0, z1) = (-b + 2.0 * b * i as f32 / n as f32, -b + 2.0 * b * (i + 1) as f32 / n as f32);
        let q = [[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, z1 - z0], [0.0, z1 - z0]];
        bp.wand(oben.0, oben.1, &[o(-a, y1, z0), o(a, y1, z0), o(a, y1, z1), o(-a, y1, z1)], [0.0, 1.0, 0.0], &q);
        if unten {
            bp.wand(rand.0, rand.1, &[o(-a, y0, z0), o(a, y0, z0), o(a, y0, z1), o(-a, y0, z1)], [0.0, -1.0, 0.0], &q);
        }
    }
    let k = Rahmen { a, b, ..*r };
    for n in 0..4 {
        let s = k.seite(n);
        bp.wand(rand.0, rand.1, &[s.p(-s.a, y0, 0.0), s.p(s.a, y0, 0.0), s.p(s.a, y1, 0.0), s.p(-s.a, y1, 0.0)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, y1 - y0], [0.0, y1 - y0]]);
    }
}

/// scaffolds that fell: tubes and boards one over the other before their wall; `boden`: how high the ground is there now
pub fn gestuerzt(bp: &mut Bauplatz, v: &[Geruest], boden: &dyn Fn(f32, f32) -> f32, nah: bool) {
    let [ab, breit, je_h, je] = GERUEST;
    for (s, _, _, hoch, salz) in v {
        let (felder, stock) = (((2.0 * s.a / je) as u32).max(1), (hoch / je_h + 0.5) as u32);
        // (each piece: which one, how thick the heap is there)
        let lege = |bp: &mut Bauplatz, k: u32, lang: f32, brett: bool| {
            let w = |q: u32| wuerfel(salz ^ k.wrapping_mul(0x9E37_79B9), 40 + q);
            let (x, z) = ((2.0 * w(0) - 1.0) * (s.a - 0.3), ab + (breit + 1.9) * w(1) * w(2).max(0.35));
            let dreh = (w(3) - 0.5) * if w(4) < 0.7 { 0.9 } else { 2.8 };
            let (dx, dz) = (landstrich::math::cos(dreh) * 0.5 * lang, landstrich::math::sin(dreh) * 0.5 * lang);
            let e = [(x - dx, (z - dz).max(0.12)), (x + dx, (z + dz).max(0.12))].map(|(x, z)| { let p = s.p(x, 0.0, z); (p, boden(p[0], p[2])) });
            // (they lie on each other near the wall)
            let auf = (1.0 - (z - ab) / (breit + 1.9)) * 0.10 * stock as f32;
            let e = [0usize, 1].map(|i| [e[i].0[0], e[i].1 + 0.04 + auf * w(5 + i as u32), e[i].0[2]]);
            if brett {
                let n = einheit([e[0][2] - e[1][2], 0.0, e[1][0] - e[0][0]]);
                let q = [[0.0, 0.0], [lang, 0.0], [lang, 0.3], [0.0, 0.3]];
                for (h, d) in [(0.04f32, 1.0f32), (0.0, -1.0)] {
                    let p = |k: usize, b: f32| [e[k][0] + n[0] * b, e[k][1] + h, e[k][2] + n[2] * b];
                    bp.wand(BRETT, Muster::Meter(if w(8) < 0.5 { farben::HOLZ_GRAU } else { farben::HOLZ_HELL }), &[p(0, -0.15), p(1, -0.15), p(1, 0.15), p(0, 0.15)], [0.0, d, 0.0], &q);
                }
            } else {
                bp.rohr(GLATT, farben::STAHL_HELL, e[0], e[1], [0.026, 0.026], if nah { 6 } else { 3 });
            }
        };
        let (rohre, bretter) = if nah { (5, 3) } else { (2, 1) };
        for k in 0..(felder * stock * rohre).min(220) {
            lege(bp, 2 * k, 2.0 + 0.5 * (k % 3) as f32, false);
        }
        for k in 0..(felder * stock * bretter).min(130) {
            lege(bp, 2 * k + 1, 2.4, true);
        }
    }
}

/// a scaffold before a wall: from its foot up to a height over the floor `null`
pub fn geruest(bp: &mut Bauplatz, s: &Rahmen, null: f32, fuss: f32, hoch: f32, salz: u32, nah: bool) {
    if let Some(v) = &mut bp.gerueste {
        v.push((*s, null, fuss, hoch, salz));
        return;
    }
    let [ab, breit, je_h, je] = GERUEST;
    let n = ((2.0 * s.a / je) as usize).max(1);
    let l = 2.0 * s.a / n as f32;
    let x = |i: usize| -s.a + l * i as f32;
    let (b0, b1) = (ab, ab + breit);
    let stahl = farben::STAHL_HELL;
    let zahl = (hoch / je_h + 0.5) as usize;
    let oben = null + zahl as f32 * je_h;
    let kanten = if nah { 6 } else { 3 };
    let rohr = |bp: &mut Bauplatz, a: V, b: V, r: f32| bp.rohr(GLATT, stahl, a, b, [r, r], kanten);
    for i in 0..=n {
        for (b, auf) in [(b0, 0.0), (b1, 1.05)] {
            rohr(bp, s.p(x(i), fuss, b), s.p(x(i), oben + auf, b), 0.026);
            if nah {
                bp.kasten(BRETT, Muster::Meter(farben::HOLZ_GRAU), s.p(x(i), fuss, b), s.u, s.v, [0.16, 0.10], [-0.05, 0.05], false);
            }
        }
    }
    for k in 1..=zahl {
        let y = null + k as f32 * je_h;
        // ---- its boards, across them the frame's bar, the edge board, two rails
        let bretter = (BRETT, Muster::Meter(if wuerfel(salz, k as u32) < 0.5 { farben::HOLZ_GRAU } else { farben::HOLZ_HELL }));
        let q = [[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, breit], [0.0, breit]];
        for (h, d) in [(y + 0.05, 1.0f32), (y, -1.0)] {
            bp.wand(bretter.0, bretter.1, &[s.p(-s.a, h, b0), s.p(s.a, h, b0), s.p(s.a, h, b1), s.p(-s.a, h, b1)], [0.0, d, 0.0], &q);
        }
        bp.wand(bretter.0, bretter.1, &[s.p(-s.a, y - 0.02, b1 + 0.03), s.p(s.a, y - 0.02, b1 + 0.03), s.p(s.a, y + 0.17, b1 + 0.03), s.p(-s.a, y + 0.17, b1 + 0.03)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, 0.19], [0.0, 0.19]]);
        bp.wand(bretter.0, bretter.1, &[s.p(-s.a, y - 0.02, b1 + 0.005), s.p(s.a, y - 0.02, b1 + 0.005), s.p(s.a, y + 0.17, b1 + 0.005), s.p(-s.a, y + 0.17, b1 + 0.005)], s.d(0.0, 0.0, -1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, 0.19], [0.0, 0.19]]);
        for h in if nah { &[0.55f32, 1.02][..] } else { &[1.02f32][..] } {
            rohr(bp, s.p(-s.a, y + h, b1), s.p(s.a, y + h, b1), 0.020);
        }
        if nah {
            for i in 0..=n {
                rohr(bp, s.p(x(i), y - 0.04, b0), s.p(x(i), y - 0.04, b1), 0.022);
                // (a clamp into the wall)
                if (i + k) % 3 == 0 {
                    rohr(bp, s.p(x(i), y - 0.3, 0.0), s.p(x(i), y - 0.3, b0), 0.016);
                }
            }
            for z in [-s.a, s.a] {
                rohr(bp, s.p(z, y + 1.02, b0), s.p(z, y + 1.02, b1), 0.020);
            }
        }
    }
    // ---- braces over its outer face, a ladder in one bay
    let leiter = (salz >> 3) as usize % n;
    for k in 0..zahl {
        let (y0, y1) = (if k == 0 { fuss } else { null + k as f32 * je_h }, null + (k + 1) as f32 * je_h);
        for i in (0..n).filter(|i| (i + k) % 2 == 0) {
            let (p, q) = if k & 1 == 0 { (x(i), x(i + 1)) } else { (x(i + 1), x(i)) };
            rohr(bp, s.p(p, y0, b1 + 0.03), s.p(q, y1, b1 + 0.03), 0.018);
        }
        if nah {
            let (m, b) = (x(leiter) + 0.5 * l, 0.5 * (b0 + b1));
            for d in [-0.19f32, 0.19] {
                bp.stab(GLATT, farben::SILBER, s.p(m + d, y0, b + 0.25), s.p(m + d, y1 + 0.3, b - 0.1), 0.035);
            }
            for j in 0..8 {
                let t = (j as f32 + 0.5) / 8.0;
                let y = y0 + (y1 + 0.3 - y0) * t;
                bp.stab(GLATT, farben::SILBER, s.p(m - 0.19, y, b + 0.25 - 0.35 * t), s.p(m + 0.19, y, b + 0.25 - 0.35 * t), 0.025);
            }
        }
    }
}

impl Fluegel<'_> {
    pub fn rohbau(&self, bp: &mut Bauplatz, stand: Stand) {
        let t = self.t;
        let r = &self.r;
        let y = self.null;
        let (nah, fern) = (self.stufe == Stufe::Nah, self.stufe == Stufe::Fern);
        let k = |s, f: Fach| -> Kleid { if nah { (s, Muster::Meter(f)) } else { (GLATT, Muster::Farbe(f)) } };
        let (stein, beton, schalung) = (k(HOHLZIEGEL, farben::TON), k(BETON, farben::BETON), k(SCHALUNG, farben::BETON));
        let bretter = k(BRETT, farben::HOLZ_HELL);
        let w = |n: u32| wuerfel(self.wurf ^ 0xB0A, n);
        platte(bp, r, [r.a + 0.12, r.b + 0.12], self.tief, y, schalung, beton, false);
        // ---- its walls
        let seiten = plan::waende(self.haus.wurf, t, stand);
        for (n, w) in seiten.iter().enumerate() {
            let s = r.seite(n);
            if stand == Stand::Skelett {
                break;
            }
            let loecher: Vec<(Oeffnung, f32)> = if fern { Vec::new() } else { w.loecher.iter().map(|o| (*o, 0.0)).collect() };
            bogen::wand(bp, &s, y, stein, 0.0, &w.linie, &loecher, 0.0);
            let si = Rahmen { o: s.p(0.0, 0.0, -DICK), u: (-s.u.0, -s.u.1), v: (-s.v.0, -s.v.1), ..s };
            let mut gegen: Vec<[f32; 2]> = w.linie.iter().map(|p| [-p[0], p[1]]).collect();
            gegen.reverse();
            let gl: Vec<(Oeffnung, f32)> = loecher.iter().map(|(o, m)| (Oeffnung { x: -o.x, ..*o }, *m)).collect();
            bogen::wand(bp, &si, y, stein, 0.0, &gegen, &gl, 0.0);
            // ---- the course on top, its steps
            for p in w.linie.windows(2) {
                let d = [p[1][0] - p[0][0], p[1][1] - p[0][1]];
                if d[0].abs() + d[1].abs() < 0.01 {
                    continue;
                }
                let l = landstrich::math::sqrt(d[0] * d[0] + d[1] * d[1]);
                bp.wand(stein.0, stein.1, &[s.p(p[0][0], y + p[0][1], 0.0), s.p(p[1][0], y + p[1][1], 0.0), s.p(p[1][0], y + p[1][1], -DICK), s.p(p[0][0], y + p[0][1], -DICK)], einheit(s.d(-d[1], d[0], 0.0)), &[[0.0, 0.0], [l, 0.0], [l, DICK], [0.0, DICK]]);
                // (their chambers, seen from above)
                if nah && d[1].abs() < 0.01 && p[0][1] > 0.1 {
                    let zahl = (d[0] / 0.125) as usize;
                    for i in 0..zahl {
                        let x = p[0][0] + 0.0625 + i as f32 * d[0] / zahl as f32;
                        for b in [-0.06f32, -0.15, -0.24] {
                            bp.wand(GLATT, Muster::Farbe(farben::SCHWARZ), &[s.p(x - 0.035, y + p[0][1] + 0.003, b - 0.028), s.p(x + 0.035, y + p[0][1] + 0.003, b - 0.028), s.p(x + 0.035, y + p[0][1] + 0.003, b + 0.028), s.p(x - 0.035, y + p[0][1] + 0.003, b + 0.028)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
                        }
                    }
                }
            }
            for (o, _) in &loecher {
                bogen::gewaende(bp, &s, y, o, &[[0.0, 0.0], [0.0, -DICK]], stein, nah);
                bp.wand(stein.0, stein.1, &[s.p(o.x - o.halb, y + o.unten, 0.0), s.p(o.x + o.halb, y + o.unten, 0.0), s.p(o.x + o.halb, y + o.unten, -DICK), s.p(o.x - o.halb, y + o.unten, -DICK)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * o.halb, 0.0], [2.0 * o.halb, DICK], [0.0, DICK]]);
                // (its lintel)
                let (a, h) = (o.halb + 0.20, y + o.kaempfer);
                if tiefste(&w.linie, o.x - a, o.x + a) > o.kaempfer + 0.25 {
                    let q = [[0.0, 0.0], [2.0 * a, 0.0], [2.0 * a, 0.24], [0.0, 0.24]];
                    bp.wand(beton.0, beton.1, &[s.p(o.x - a, h, 0.006), s.p(o.x + a, h, 0.006), s.p(o.x + a, h + 0.24, 0.006), s.p(o.x - a, h + 0.24, 0.006)], s.d(0.0, 0.0, 1.0), &q);
                    bp.wand(beton.0, beton.1, &[s.p(o.x - a, h, -DICK - 0.006), s.p(o.x + a, h, -DICK - 0.006), s.p(o.x + a, h + 0.24, -DICK - 0.006), s.p(o.x - a, h + 0.24, -DICK - 0.006)], s.d(0.0, 0.0, -1.0), &q);
                }
            }
        }
        // ---- slabs
        let decken = plan::decken(t, stand);
        for (i, h) in decken.iter().enumerate() {
            let neu = i + 1 == decken.len() && matches!(stand, Stand::Decke | Stand::Skelett);
            let v = if stand == Stand::Skelett { 0.10 } else { 0.0 };
            // (a hole for the stairs in all of them: a dark patch from afar says as much)
            platte(bp, r, [r.a + v, r.b + v], y + h - DECKE, y + h, schalung, beton, true);
            if !fern {
                let q = [-0.9f32, 0.9].map(|x| x + 0.3 * r.a);
                bp.wand(GLATT, Muster::Farbe(farben::BETON_DUNKEL), &[r.p(q[0], y + h + 0.006, -0.55 * r.b - 1.6), r.p(q[1], y + h + 0.006, -0.55 * r.b - 1.6), r.p(q[1], y + h + 0.006, -0.55 * r.b + 1.6), r.p(q[0], y + h + 0.006, -0.55 * r.b + 1.6)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
            }
            if neu && !fern {
                // (the boards that hold its edge)
                let q = Rahmen { a: r.a + v + 0.03, b: r.b + v + 0.03, ..*r };
                for n in 0..4 {
                    let s = q.seite(n);
                    let e = |x: f32, h: f32, b: f32| s.p(x, h, b);
                    let (u, o) = (y + h - DECKE - 0.10, y + h + 0.05);
                    bp.wand(bretter.0, bretter.1, &[e(-s.a, u, 0.0), e(s.a, u, 0.0), e(s.a, o, 0.0), e(-s.a, o, 0.0)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, o - u], [0.0, o - u]]);
                    bp.wand(bretter.0, bretter.1, &[e(-s.a, o, 0.0), e(s.a, o, 0.0), e(s.a, o, -0.03), e(-s.a, o, -0.03)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [2.0 * s.a, 0.0], [2.0 * s.a, 0.03], [0.0, 0.03]]);
                    if nah {
                        let zahl = (2.0 * s.a / 1.1) as usize;
                        for i in 0..=zahl {
                            let x = -s.a + 0.1 + (2.0 * s.a - 0.2) * i as f32 / zahl.max(1) as f32;
                            bp.stab(BALKEN, farben::HOLZ_HELL, e(x, u - 0.05, 0.05), e(x, o + 0.02, 0.05), 0.08);
                            if stand == Stand::Skelett {
                                bp.stab(BRETT, farben::HOLZ_HELL, e(x, o, 0.04), e(x, y + h + 1.08, 0.04), 0.07);
                            }
                        }
                    }
                    if stand == Stand::Skelett {
                        for h1 in [0.55f32, 1.05] {
                            bp.stab(BRETT, farben::HOLZ_HELL, e(-s.a, y + h + h1, 0.07), e(s.a, y + h + h1, 0.07), 0.09);
                        }
                    }
                }
            } else if stand == Stand::Skelett && nah {
                let q = Rahmen { a: r.a - 0.1, b: r.b - 0.1, ..*r };
                for n in 0..4 {
                    let s = q.seite(n);
                    for h1 in [0.55f32, 1.05] {
                        bp.rohr(GLATT, farben::STAHL_HELL, s.p(-s.a, y + h + h1, 0.0), s.p(s.a, y + h + h1, 0.0), [0.018, 0.018], 5);
                    }
                    let zahl = (2.0 * s.a / 2.2) as usize + 1;
                    for i in 0..=zahl {
                        let x = -s.a + 2.0 * s.a * i as f32 / zahl as f32;
                        bp.rohr(GLATT, farben::STAHL_HELL, s.p(x, y + h, 0.0), s.p(x, y + h + 1.1, 0.0), [0.02, 0.02], 5);
                    }
                }
            }
        }
        // ---- props with their beams, columns
        if !fern {
            let st = plan::stuetzen(t, stand);
            for (p, y0, y1, dick) in &st {
                let o = r.p(p.0, 0.0, p.1);
                if *dick {
                    bp.kasten(schalung.0, schalung.1, o, r.u, r.v, [0.18, 0.18], [y + y0, y + y1 - DECKE + 0.21], false);
                } else {
                    bp.rohr(GLATT, farben::ROT, [o[0], y + y0, o[2]], [o[0], y + y0 + 0.55 * (y1 - y0), o[2]], [0.034, 0.034], if nah { 7 } else { 3 });
                    bp.rohr(GLATT, farben::STAHL_HELL, [o[0], y + y0 + 0.55 * (y1 - y0), o[2]], [o[0], y + y1 - 0.18, o[2]], [0.026, 0.026], if nah { 7 } else { 3 });
                    if nah {
                        bp.kasten(GLATT, Muster::Farbe(farben::STAHL_DUNKEL), o, r.u, r.v, [0.08, 0.08], [y + y0, y + y0 + 0.02], false);
                    }
                }
            }
            if stand == Stand::Decke && nah {
                let mut reihen: Vec<(f32, f32)> = st.iter().map(|q| (q.0.1, q.2)).collect();
                reihen.dedup_by(|a, b| (a.0 - b.0).abs() < 0.05);
                reihen.sort_by(|a, b| a.0.total_cmp(&b.0));
                reihen.dedup_by(|a, b| (a.0 - b.0).abs() < 0.05);
                for (z, h) in reihen {
                    bp.stab(BALKEN, farben::GELB, r.p(-r.a + 0.35, y + h - 0.10, z), r.p(r.a - 0.35, y + h - 0.10, z), 0.17);
                }
            }
            if stand == Stand::Skelett {
                self.eisen(bp, &st.iter().filter(|q| q.1 < 0.01).map(|q| q.0).collect::<Vec<_>>(), y + t.traufe() + DECKE);
                // (low down the first of its walls are filled in)
                for n in 0..4 {
                    let s = r.seite(n);
                    if n == 0 || w(60 + n as u32) < 0.4 {
                        continue;
                    }
                    let h = 0.6 + 1.9 * w(70 + n as u32);
                    let h = (h / SCHICHT) as i32 as f32 * SCHICHT;
                    let a = s.a - 0.36;
                    let l = [[-a, h], [a - 3.0 * STEIN, h], [a - 3.0 * STEIN, h + SCHICHT], [a, h + SCHICHT]];
                    let q = Rahmen { o: s.p(0.0, 0.0, -0.05), ..s };
                    bogen::wand(bp, &q, y, stein, 0.0, &l, &[], 0.0);
                    let hinten = Rahmen { o: s.p(0.0, 0.0, -0.05 - 0.24), u: (-s.u.0, -s.u.1), v: (-s.v.0, -s.v.1), ..s };
                    let mut g: Vec<[f32; 2]> = l.iter().map(|p| [-p[0], p[1]]).collect();
                    g.reverse();
                    bogen::wand(bp, &hinten, y, stein, 0.0, &g, &[], 0.0);
                    for p in l.windows(2).filter(|p| p[1][0] - p[0][0] > 0.1) {
                        bp.wand(stein.0, stein.1, &[q.p(p[0][0], y + p[0][1], 0.0), q.p(p[1][0], y + p[0][1], 0.0), q.p(p[1][0], y + p[0][1], -0.24), q.p(p[0][0], y + p[0][1], -0.24)], [0.0, 1.0, 0.0], &[[0.0, 0.0], [p[1][0] - p[0][0], 0.0], [p[1][0] - p[0][0], 0.24], [0.0, 0.24]]);
                    }
                }
            }
        }
        if stand == Stand::Sohle && !fern {
            self.schnurgeruest(bp);
            if nah {
                let mut p = Vec::new();
                for n in 0..4 {
                    let s = r.seite(n);
                    let zahl = (2.0 * s.a / 0.55) as usize;
                    for i in 0..zahl {
                        let q = s.p(-s.a + 0.15 + (2.0 * s.a - 0.3) * i as f32 / zahl as f32, 0.0, -0.15);
                        p.push(((q[0] - r.o[0]) * r.u.0 + (q[2] - r.o[2]) * r.u.1, (q[0] - r.o[0]) * r.v.0 + (q[2] - r.o[2]) * r.v.1));
                    }
                }
                for q in p {
                    let o = r.p(q.0, 0.0, q.1);
                    bp.rohr(GLATT, farben::ROST, [o[0], y, o[2]], [o[0] + 0.02, y + 0.62, o[2]], [0.008, 0.008], 4);
                }
                // (a mat of iron on it, pipes that come up)
                for i in 0..12 {
                    let a = -0.55 * r.a + i as f32 * 0.2;
                    bp.rohr(GLATT, farben::ROST, r.p(a, y + 0.03, -0.5 * r.b), r.p(a, y + 0.03, 0.4 * r.b), [0.006, 0.006], 3);
                }
                for i in 0..(4.5 * r.b) as usize {
                    let b = -0.5 * r.b + 0.2 * i as f32;
                    if b < 0.4 * r.b { bp.rohr(GLATT, farben::ROST, r.p(-0.55 * r.a, y + 0.04, b), r.p(-0.55 * r.a + 2.2, y + 0.04, b), [0.006, 0.006], 3); }
                }
                for (a, b) in [(0.45f32, -0.3f32), (0.52, -0.3), (0.3, 0.35)] {
                    bp.rohr(GLATT, farben::ORANGE, r.p(a * r.a, y - 0.1, b * r.b), r.p(a * r.a, y + 0.42, b * r.b), [0.055, 0.055], 9);
                }
            }
        }
        if stand == Stand::Dachstuhl {
            self.dachstuhl(bp);
        }
        if !fern {
            for (n, h) in plan::geruest(self.haus.wurf, t, stand).iter().enumerate().filter(|h| *h.1 > 0.0) {
                geruest(bp, &r.seite(n), y, self.tief.max(y - 1.4), *h, self.wurf ^ n as u32, nah);
            }
        }
    }

    /// the irons that stand out of columns
    fn eisen(&self, bp: &mut Bauplatz, orte: &[(f32, f32)], y: f32) {
        if self.stufe != Stufe::Nah {
            return;
        }
        for p in orte {
            for (a, b) in [(-0.12f32, -0.12f32), (0.12, -0.12), (0.12, 0.12), (-0.12, 0.12)] {
                let o = self.r.p(p.0 + a, y, p.1 + b);
                bp.rohr(GLATT, farben::ROST, o, [o[0], y + 0.95, o[2]], [0.010, 0.010], 5);
            }
        }
    }

    /// boards on stakes round a slab: from them the lines are drawn along which it is built
    fn schnurgeruest(&self, bp: &mut Bauplatz) {
        let r = &self.r;
        let y = self.null;
        let (u, o) = (self.tief.max(y - 1.2), y + 0.75);
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let ort = |p: f32, q: f32, h: f32| r.p(a * (r.a + 1.0 - p), h, b * (r.b + 1.0 - q));
            for (p, q) in [(0.0, 0.0), (1.5, 0.0), (0.0, 1.5)] {
                bp.stab(BRETT, farben::HOLZ_GRAU, ort(p, q, u), ort(p, q, o + 0.06), 0.07);
            }
            for (p, q) in [(1.55, -0.05), (-0.05, 1.55)] {
                bp.stab(BRETT, farben::HOLZ_HELL, ort(-0.05, -0.05, o), ort(p, q, o), 0.09);
            }
        }
        for n in 0..4 {
            let s = r.seite(n);
            bp.stab(GLATT, farben::WEISS, s.p(-s.a - 1.0, o + 0.05, 0.0), s.p(s.a + 1.0, o + 0.05, 0.0), 0.012);
        }
    }

    /// a new roof's timber: plates, rafters, a ridge; on one side sheet and laths already, on a part of it tiles
    fn dachstuhl(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let nah = self.stufe == Stufe::Nah;
        let fern = self.stufe == Stufe::Fern;
        let k = self.r.laengs(t.laengs);
        let (y, h) = (self.null + t.traufe() + DECKE, t.dachhoch);
        let steigt = h / k.b;
        let ue = 0.55;
        let holz = farben::HOLZ_HELL;
        let l = landstrich::math::sqrt(h * h + k.b * k.b);
        let ort = |a: f32, s: f32, z: f32, o: f32| -> V { let q = k.p(a, y + h * s, z * k.b * (1.0 - s)); let n = einheit(k.d(0.0, k.b, z * h)); [q[0] + n[0] * o, q[1] + n[1] * o, q[2] + n[2] * o] };
        let traufe = -ue / k.b;
        let seite = if wuerfel(self.wurf, 41) < 0.5 { 1.0f32 } else { -1.0 };
        let bis = 0.35 + 0.65 * wuerfel(self.wurf, 42);
        if fern {
            for z in [1.0f32, -1.0] {
                bogen::dachflaeche(bp, &[ort(-k.a, traufe, z, 0.0), ort(k.a, traufe, z, 0.0), ort(k.a, 1.0, z, 0.0), ort(-k.a, 1.0, z, 0.0)], (GLATT, Muster::Farbe(if z == seite { farben::STAHL } else { holz })));
            }
            return;
        }
        let zahl = (2.0 * (k.a + 0.3) / 0.78) as usize;
        let x = |i: usize| -k.a - 0.3 + (2.0 * k.a + 0.6) * i as f32 / zahl as f32;
        for i in 0..=zahl {
            for z in [1.0f32, -1.0] {
                bp.stab(BALKEN, holz, ort(x(i), traufe, z, -0.09), ort(x(i), 1.0, z, -0.09), if nah { 0.13 } else { 0.16 });
            }
            if nah && i % 2 == 1 {
                bp.stab(BALKEN, holz, k.p(x(i) + 0.07, y + 0.62 * h, -0.38 * k.b), k.p(x(i) + 0.07, y + 0.62 * h, 0.38 * k.b), 0.12);
            }
        }
        // (the ridge, a purlin half up, the plates on the walls)
        for (b, h1) in [(0.0f32, h - 0.20), (0.48 * k.b, 0.52 * h - 0.26), (-0.48 * k.b, 0.52 * h - 0.26), (k.b - 0.12, -0.06), (0.12 - k.b, -0.06)] {
            bp.stab(BALKEN, holz, k.p(-k.a - 0.35, y + h1, b), k.p(k.a + 0.35, y + h1, b), 0.17);
        }
        // ---- the side that is on: sheet, laths over it
        let a1 = -k.a - 0.3 + (2.0 * k.a + 0.6) * bis;
        let bahn: Kleid = (GLATT, Muster::Farbe(farben::STAHL));
        let (a0, a1) = if wuerfel(self.wurf, 43) < 0.5 { (-k.a - 0.3, a1) } else { (-a1, k.a + 0.3) };
        for (o, d) in [(0.015f32, 1.0f32), (-0.005, -1.0)] {
            let n = einheit(k.d(0.0, d * k.b, d * seite * h));
            let p = [ort(a0, traufe, seite, o), ort(a1, traufe, seite, o), ort(a1, 1.0, seite, o), ort(a0, 1.0, seite, o)];
            bp.wand(bahn.0, bahn.1, &p, n, &[[0.0, 0.0], [a1 - a0, 0.0], [a1 - a0, l], [0.0, l]]);
        }
        if nah {
            let zahl = ((l + ue) / 0.34) as usize;
            for i in 0..=zahl {
                let s = traufe + (1.0 - traufe) * i as f32 / zahl as f32;
                bp.stab(BRETT, holz, ort(a0, s, seite, 0.05), ort(a1, s, seite, 0.05), 0.045);
            }
            for i in 0..=((a1 - a0) / 0.78) as usize {
                bp.stab(BRETT, holz, ort(a0 + 0.78 * i as f32, traufe, seite, 0.025), ort(a0 + 0.78 * i as f32, 1.0, seite, 0.025), 0.035);
            }
            // (its first tiles; stacks of them on the laths)
            let ziegel: Kleid = (super::stoffe::DACHZIEGEL, Muster::Meter(farben::dach(t.dachfarbe, 0)));
            let b = 0.45 * wuerfel(self.wurf, 44);
            if b > 0.12 {
                bogen::dachflaeche(bp, &[ort(a0, traufe, seite, 0.12), ort(a1, traufe, seite, 0.12), ort(a1, b, seite, 0.12), ort(a0, b, seite, 0.12)], ziegel);
            }
            for i in 0..4 {
                let (a, s) = (a0 + (a1 - a0) * (0.15 + 0.23 * i as f32), b + 0.14 + 0.10 * (i & 1) as f32);
                let m = ort(a, s, seite, 0.08);
                bp.kasten(ziegel.0, ziegel.1, m, k.u, k.v, [0.17, 0.14], [0.0, 0.34], true);
            }
        }
        // ---- its chimney, bricks yet without their coat
        let m = k.p(0.28 * k.a, 0.0, 0.22 * k.b);
        bp.kasten(if nah { HOHLZIEGEL } else { GLATT }, if nah { Muster::Meter(farben::TON) } else { Muster::Farbe(farben::TON) }, m, k.u, k.v, [0.26, 0.26], [self.null, y + h + 0.55], false);
        let _ = (steigt, WELLE);
    }
}

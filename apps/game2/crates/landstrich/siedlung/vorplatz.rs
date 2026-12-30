//! The paved ground round a public building, an office tower, a department store: no plain of stone but places on it, a grove in beds with benches, a green
//! bed behind a hedge, bicycles in rows, tables under parasols, a well, tubs, a few bays for cars; between them one walks.

use super::bau::{Bau, Kiste};
use super::geo::*;
use super::hofraum::{Raum, Recht};
use super::parken::{self, Wozu};
use crate::typen::*;

pub fn ausstatten(bau: &mut Bau, p: &[P], u: P, autos: bool) {
    let mut raum = Raum::neu(bau, p, u, 1.2, 2.4, 1.2);
    for f in &bau.b.flaechen {
        if matches!(f.art, Grund::Parkplatz | Grund::Asphalt | Grund::Beton | Grund::Garten | Grund::Rasen) && f.ecken.len() < 24 && drin(p, schwerpunkt(&f.ecken)) && inhalt(&f.ecken).abs() < 0.8 * inhalt(p).abs() {
            raum.nimm_vieleck(&f.ecken);
        }
    }
    let offen = raum.offen();
    let mut da = [0.0f32; 7];
    for _ in 0..60 + (offen / 160.0) as usize {
        let bis = [bau.z(8.0, 15.0), bau.z(13.0, 28.0)];
        let Some(r) = raum.groesstes([4.6, 6.0], bis) else { break };
        let (l, b) = (2.0 * r.a, 2.0 * r.b);
        let w = [1.6, 1.5, if l < 16.0 { 0.6 } else { 0.0 }, if autos && b > 10.8 && l > 11.0 { 0.9 } else { 0.0 }, 0.55, if b > 10.0 && da[5] == 0.0 { 0.9 } else { 0.0 }, if b < 7.5 { 0.6 } else { 0.0 }];
        let w: [f32; 7] = core::array::from_fn(|i| w[i] / (1.0 + 1.3 * da[i]));
        let mut los = bau.z(0.0, 1.0) * w.iter().sum::<f32>();
        let was = w.iter().position(|x| { los -= x; *x > 0.0 && los <= 0.0 }).unwrap_or(1);
        da[was] += (l * b / 180.0).max(0.6);
        raum.nimm(&r, 2.8);
        teil(bau, p, &r, was);
    }
    for _ in 0..12 {
        let Some(r) = raum.groesstes([2.4, 2.4], [4.0, 6.0]) else { break };
        raum.nimm(&r, 2.6);
        match bau.wurf(4) {
            0 => { bau.ding(r.m, innen(r.u), Dingart::Fahrraeder); }
            1 => { bau.ding(r.m, innen(r.u), Dingart::Blumenkuebel); }
            _ => baum_im_beet(bau, r.m, r.u),
        }
    }
    if offen > 500.0 {
        let k = kasten(p);
        let (n, m) = ((k.lang / 24.0) as i32 + 1, (k.kurz / 24.0) as i32 + 1);
        for i in 0..n * m {
            let q = hin(hin(k.m, k.u, ((i % n) as f32 + 0.5) / n as f32 * k.lang - 0.5 * k.lang), innen(k.u), ((i / n) as f32 + 0.5) / m as f32 * k.kurz - 0.5 * k.kurz);
            if drin(p, q) && bau.platz(&Kiste { m: q, u: k.u, a: 0.3, b: 0.3, reihe: 0 }, 0.4, 1.0) {
                bau.klein(q, k.u, Dingart::Laterne, 0);
            }
        }
    }
}

fn baum_im_beet(bau: &mut Bau, m: P, u: P) {
    bau.grund(eckig(m, u, 1.9, 1.9).to_vec(), Grund::Garten);
    let h = bau.z(6.0, 10.0);
    let art = bau.einer(&[Baumart::Linde, Baumart::Ahorn, Baumart::Ahorn, Baumart::Esche]);
    bau.baum(m, h, art);
}

fn teil(bau: &mut Bau, p: &[P], r: &Recht, was: usize) {
    use Dingart as D;
    let v = innen(r.u);
    match was {
        // ---- a grove: trees in a grid, each in its bed, benches between them
        0 => {
            let boden = bau.einer(&[Grund::Verbund, Grund::Kies, Grund::Verbund]);
            bau.grund(r.ecken(), boden);
            let (n, m) = (((2.0 * r.a / 6.5) as i32).max(1), ((2.0 * r.b / 6.0) as i32).max(1));
            let art = bau.einer(&[Baumart::Linde, Baumart::Ahorn, Baumart::Kastanie, Baumart::Esche]);
            let hoch = bau.z(6.5, 9.5);
            for i in 0..n {
                for k in 0..m {
                    let q = r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 2.0 * r.a / n as f32, (k as f32 + 0.5 - 0.5 * m as f32) * 2.0 * r.b / m as f32);
                    bau.grund(eckig(q, r.u, 1.9, 1.9).to_vec(), Grund::Garten);
                    let h = hoch * bau.z(0.92, 1.08);
                    bau.baum(q, h, art);
                    if i + 1 < n && (i + k) % 2 == 0 {
                        let s = if k == 0 { v } else { mal(v, -1.0) };
                        bau.ding(hin(q, r.u, r.a / n as f32), s, D::Bank);
                    }
                }
            }
        }
        // ---- a green bed behind a low hedge, shrubs and a tree in it, benches with their backs to it
        1 => {
            bau.grund(r.ecken(), if r.b > 4.0 { Grund::Rasen } else { Grund::Garten });
            let e = |x: f32, y: f32| r.ort(x * (r.a - 0.3), y * (r.b - 0.3));
            bau.zaun(alloc::vec![e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0), e(-1.0, -1.0)], Zaunart::Hecke, 0.7);
            let n = (2.0 * r.a / 6.0) as i32;
            for i in 0..n.max(1) {
                let q = r.ort((i as f32 + 0.5 - 0.5 * n.max(1) as f32) * 6.0, bau.z(-0.4, 0.4) * r.b);
                if i % 2 == 0 { bau.irgendein_baum(q, 1); } else { let h = bau.z(1.4, 2.6); bau.baum(q, h, Baumart::Strauch); }
                if bau.ja(0.55) {
                    let s = if bau.ja(0.5) { 1.0f32 } else { -1.0 };
                    bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n.max(1) as f32) * 6.0, s * (r.b + 0.6)), mal(v, s), D::Bank);
                }
            }
        }
        2 => {
            bau.grund(r.ecken(), Grund::Verbund);
            let n = (2.0 * r.a / 3.0) as i32;
            for i in 0..n {
                bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 3.0, 0.0), v, D::Fahrraeder);
            }
        }
        3 => {
            bau.grund(r.ecken(), Grund::Asphalt);
            parken::auf(bau, &r.ecken(), 0.7, Wozu::Oeffentlich);
        }
        4 => {
            bau.grund(r.ecken(), Grund::Verbund);
            for i in 0..(2.0 * r.a / 4.2) as i32 {
                for k in 0..(2.0 * r.b / 4.2) as i32 {
                    let q = r.ort((i as f32 + 0.5) * 4.2 - r.a, (k as f32 + 0.5) * 4.2 - r.b);
                    bau.ding(q, r.u, D::Gartenmoebel);
                    if (i + k) % 2 == 0 {
                        bau.ding(hin(q, r.u, 0.3), r.u, D::Sonnenschirm);
                    }
                }
            }
        }
        5 => {
            bau.rund(r.m, r.b.min(6.0), Grund::Verbund);
            let a = bau.einer(&[D::Brunnen, D::Denkmal, D::Brunnen]);
            bau.ding(r.m, v, a);
            for i in 0..4 {
                let d = gedreht(r.u, i as f32 * core::f32::consts::FRAC_PI_2);
                bau.ding(hin(r.m, d, r.b.min(6.0) - 0.8), mal(d, -1.0), D::Bank);
            }
            for s in [-1.0f32, 1.0] {
                if r.a > 8.5 {
                    baum_im_beet(bau, r.ort(s * (r.a - 1.2), 0.0), r.u);
                }
            }
        }
        _ => {
            let n = (2.0 * r.a / 3.2) as i32;
            for i in 0..n {
                bau.ding(r.ort((i as f32 + 0.5 - 0.5 * n as f32) * 3.2, 0.0), v, if i % 3 == 1 { D::Bank } else { D::Blumenkuebel });
            }
        }
    }
    let _ = p;
}

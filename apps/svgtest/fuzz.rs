// fuzz -- svgtest --test fuzz (U25c): fixed-seed fuzzing of img_svg beyond unit.rs's byte mutations:
// the fixtures and hand-made documents changed at the level of SVG's tokens (attribute values,
// numbers, path data, transforms, colours, CSS, references to ids, units, entities, elements),
// then parsed and drawn at 48 x 40 and at their own size (up to 256 x 256) with text laid out by
// unit.rs's font of boxes (a TextHook, so <text> and <tspan> are drawn too), drawn once more by
// img_svg::rasterize (no TextHook: text left out), and decoded through img_core's codec (the
// registered CODEC: io::probe, io::decode_ex with a small pixel budget, straight and premultiplied,
// and io::decode's classic path for documents of at most 256 x 256). No call may panic or take a
// second, and the process may not grow past fuzzkit::PEAK_MIB where its peak can be measured
// (VmHWM of /proc/self/status; elsewhere the bound is not checked and the line says so).
// Exit code: the number of failures. JFLIB_FUZZ_SCALE=N runs N times the inputs; JFLIB_FUZZ_TRACE=1
// names each input before it runs (apps/codectest/fuzzkit.rs).

use alloc::format;
use alloc::vec::Vec;

use img_core::{ImgDec, IMGD_STRAIGHT};
use img_svg::{Opts, Svg};

use crate::fuzzkit::{self, mutate, Rng, Run};
use crate::unit::Boxes;
use crate::FIXTURES;

const QUICK_US: u64 = 1_000_000;

/// what replaces a token or goes in front of one
const TOKENS: [&[u8]; 44] = [
    b"1e308", b"-1e308", b"1e-308", b"NaN", b"inf", b"0", b"-0", b".5.5", b"1e", b"99999999999999999999", b"-1", b"360",
    b"100%", b"-50%", b"1em", b"2ex", b"3mm", b"4in", b"5pt", b"6pc", b"7cm", b"8px",
    b"M0 0", b"L 1e9 1e9", b"A 1 1 0 1 1 0 0", b"Q", b"T", b"S", b"C 0,0 0,0 0,0", b"Z", b"z m", b"H-1e9", b"V1e9",
    b"rotate(1e9)", b"matrix(0 0 0 0 0 0)", b"scale(1e-300)", b"skewX(90)", b"translate(", b"url(#a)", b"url(#",
    b"#a", b"xlink:href=\"#a\"", b"href=\"#\"", b"id=\"a\"",
];
const MORE: [&[u8]; 16] = [
    b"<use href=\"#a\"/>", b"<g id=\"a\"><use href=\"#a\"/></g>", b"<symbol id=\"a\" viewBox=\"0 0 0 0\"/>", b"<clipPath id=\"a\"><use href=\"#a\"/></clipPath>",
    b"<linearGradient id=\"a\" href=\"#a\"/>", b"<pattern id=\"a\" width=\"0\" height=\"1e9\"/>", b"<mask id=\"a\"/>",
    b"<style>*{stroke-width:1e9;stroke-dasharray:0.0001 0.0001}</style>", b"<svg viewBox=\"0 0 1e-9 1e-9\">", b"<image href=\"data:image/png;base64,iVBORw0KGgo=\"/>",
    b"<text x=\"0 1 2\" dy=\"1e9\">x<tspan>y</tspan></text>", b"<!ENTITY e \"&e;&e;\">", b"&e;", b"<![CDATA[", b"<!--", b"]]>",
];

/// a token-level change: a number, word or value replaced, something inserted before it
fn token_mutate(r: &mut Rng, d: &mut Vec<u8>) {
    for _ in 0..1 + r.below(3) {
        if d.is_empty() {
            d.extend_from_slice(b"<svg/>");
        }
        // the start and end of a token around a random place: letters, digits, '.', '-', '#'
        let at = r.below(d.len());
        let tok = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'#' | b'%' | b'+');
        let mut s = at;
        while s > 0 && tok(d[s - 1]) {
            s -= 1;
        }
        let mut e = at;
        while e < d.len() && tok(d[e]) {
            e += 1;
        }
        let pick: &[u8] = if r.chance(1, 4) { MORE[r.below(MORE.len())] } else { TOKENS[r.below(TOKENS.len())] };
        if r.chance(2, 3) && s < e {
            d.splice(s..e, pick.iter().copied());
        } else {
            d.splice(s..s, pick.iter().copied());
        }
    }
}

fn call(d: &[u8]) -> bool {
    let _ = img_svg::sniff(d);
    let Ok(s) = Svg::parse(d) else { return false };
    let _ = (s.size(), s.view_box(), s.title().len(), s.truncated(), s.element_count());
    let mut boxes = Boxes;
    let mut o = Opts { text: Some(&mut boxes), ..Opts::default() };
    let _ = s.rasterize(48, 40, &mut o);
    let (w, h) = s.size();
    let small = w.is_finite() && h.is_finite() && (1.0..=256.0).contains(&w) && (1.0..=256.0).contains(&h);
    if small {
        let _ = s.rasterize(w as i32, h as i32, &mut o);
    }
    let _ = img_svg::rasterize(d, 24, 24);
    // img_core's codec (img_svg::register in run)
    let _ = img_core::io::probe(d, None);
    for flags in [0, IMGD_STRAIGHT] {
        let _ = img_core::io::decode_ex(d, Some(&ImgDec { flags, maxpx: 1 << 16, ..ImgDec::default() }), None);
    }
    if small {
        let _ = img_core::io::decode(d);
    }
    true
}

pub fn run() -> i32 {
    let _quiet = fuzzkit::quiet();
    let scale = fuzzkit::scale();
    img_svg::register();
    img_all::use_core_codecs(); // the PNG of image.svg's embedded image (as unit::run)
    let mut seeds: Vec<Vec<u8>> = FIXTURES.iter().map(|f| f.1.to_vec()).collect();
    seeds.push(b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\"><defs><linearGradient id=\"a\"><stop offset=\"0\" stop-color=\"red\"/><stop offset=\"1\" stop-color=\"#00f8\"/></linearGradient><clipPath id=\"c\"><circle cx=\"10\" cy=\"10\" r=\"8\"/></clipPath></defs><g clip-path=\"url(#c)\" transform=\"rotate(30 10 10)\"><rect width=\"20\" height=\"20\" fill=\"url(#a)\" stroke=\"black\" stroke-dasharray=\"2 1\"/><path d=\"M2 2 C 5 0 15 0 18 2 A 8 4 0 0 1 2 18 Z\" fill-rule=\"evenodd\"/></g><use href=\"#u\" x=\"2\"/><symbol id=\"u\"><ellipse rx=\"3\" ry=\"2\"/></symbol></svg>".to_vec());
    seeds.push(b"<?xml version=\"1.0\"?><!DOCTYPE svg [<!ENTITY w \"40\">]><svg viewBox=\"0 0 &w; &w;\" style=\"fill:green\"><style>.k{opacity:.5;stroke:#123;stroke-width:2em}</style><polyline class=\"k\" points=\"0,0 10,20 20,0\"/><text x=\"2\" y=\"30\" font-size=\"8\">Hallo<tspan dx=\"1\">!</tspan></text></svg>".to_vec());
    fuzzkit::dump("svg", &seeds);
    let mut r = Rng::new(0x5F6);
    let mut run = Run::new("svg");
    for k in 0..10_000 * scale {
        let mut d = seeds[k % seeds.len()].clone();
        if r.chance(3, 4) {
            token_mutate(&mut r, &mut d);
        } else {
            mutate(&mut r, &mut d, &TOKENS, 3);
        }
        run.call(k, &d, call);
    }
    let mut fails = 0;
    let ok = run.worst_us < QUICK_US;
    fails += !ok as i32;
    plat::write_stdout(format!("{} svg fuzz: {}\n", if ok { "ok  " } else { "FAIL" }, run.line()).as_bytes());
    let (ok, what) = fuzzkit::memory();
    fails += !ok as i32;
    plat::write_stdout(format!("{} svg fuzz: {what}\n", if ok { "ok  " } else { "FAIL" }).as_bytes());
    fails
}

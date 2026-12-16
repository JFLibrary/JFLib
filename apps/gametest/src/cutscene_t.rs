// cutscene_t -- the group "cutscene": timelines (game::cutscene) against values computed by hand: camera keys and
// the eased way between them (u², u (2 - u), u² (3 - 2u), a Catmull-Rom point), the bars, subtitles, a figure's path
// tick by tick, effects run exactly once whether played or skipped at any tick, the validation's findings, parse
// errors with line and column, mutated files (the parser and the sampling answer, never panic)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cutscene::{Ease, Walk, ease};
use game::save::{Reader, Writer};
use game::story::{Effects, Known, Story, StoryEvent};
use game::{Timeline, TimelinePlayer, Vec3};
use physics::math::sincos;

use crate::quest_t;
use crate::{Ctx, Rng};

pub const ABSCHLUSS: &str = "# Die Uhr läuft wieder
timeline abschluss
rate 60
figure kessler
camera 0 eye 0 0 0 target 0 0 -10 fov 60
camera 100 eye 10 0 0 target 0 0 -10 fov 40
camera 200 eye 10 0 10 target 0 0 -10 ease linear curve
bars 0 0
bars 30 1
bars 570 1
bars 600 0 ease inout
text 40 120 \"Sie läuft wieder!\" speaker kessler
text 200 90 \"Danke, junger Mann.\" @kessler.danke
path kessler 60
  point 0 0 0 speed 1.25
  point 3 0 4 speed 2 wait 30
  point 3 0 10
at 0 do set szene.läuft
at 90 do give zahnrad 3; event glocke
at 600 do clear szene.läuft\n";

pub fn run(c: &mut Ctx) {
    eases(c);
    camera(c);
    bars_texts(c);
    path(c);
    once(c);
    validation(c);
    errors(c);
    fuzz(c);
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn eases(c: &mut Ctx) {
    let u = 0.25;
    let got = [ease(Ease::Linear, u), ease(Ease::In, u), ease(Ease::Out, u), ease(Ease::InOut, u)];
    c.check(got == [0.25, 0.0625, 0.4375, 0.15625], || format!("eases at 1/4: {:?}", got));
    let ends = [Ease::Linear, Ease::In, Ease::Out, Ease::InOut].iter().all(|&e| ease(e, 0.0) == 0.0 && ease(e, 1.0) == 1.0);
    c.check(ends && ease(Ease::InOut, 0.5) == 0.5, || String::from("eases at 0, 1/2, 1"));
}

fn tl() -> Option<Timeline> {
    Timeline::parse(ABSCHLUSS).ok()
}

fn camera(c: &mut Ctx) {
    let Some(t) = tl() else {
        c.check(false, || format!("the timeline: {:?}", Timeline::parse(ABSCHLUSS).err()));
        return;
    };
    c.check(t.id == "abschluss" && t.rate == 60 && t.length == 600 && !t.explicit_length && t.camera.len() == 3, || format!("parsed: {} {} {}", t.id, t.rate, t.length));
    // (tick, eye, fov): at the keys exactly; inout from 0 to 100 (1/4: 0.15625); the curve from 100 to 200 at 1/2:
    // 0.5 (2 P1 + (P2 - P0) / 2 + (2 P0 - 5 P1 + 4 P2 - P3) / 4 + (3 P1 - P0 - 3 P2 + P3) / 8) = (10.625, 0, 5)
    let cases: [(u32, [f64; 3], f64); 8] = [
        (0, [0.0, 0.0, 0.0], 60.0),
        (25, [1.5625, 0.0, 0.0], 56.875),
        (50, [5.0, 0.0, 0.0], 50.0),
        (100, [10.0, 0.0, 0.0], 40.0),
        (150, [10.625, 0.0, 5.0], 40.0),
        (200, [10.0, 0.0, 10.0], 40.0),
        (250, [10.0, 0.0, 10.0], 40.0),
        (600, [10.0, 0.0, 10.0], 40.0),
    ];
    let mut bad = Vec::new();
    for (tick, eye, fov) in cases {
        let s = t.camera_at(tick);
        let ok = s.is_some_and(|s| s.eye == Vec3::new(eye[0], eye[1], eye[2]) && s.target == Vec3::new(0.0, 0.0, -10.0) && s.fov == fov);
        if !ok {
            bad.push(format!("{}: {:?}", tick, s));
        }
    }
    c.check(bad.is_empty(), || format!("camera {:?}", bad));
    // linear in / out / inout between two keys, against the eased fraction
    for (word, e) in [("linear", Ease::Linear), ("in", Ease::In), ("out", Ease::Out), ("inout", Ease::InOut)] {
        let src = format!("timeline k\ncamera 10 eye 0 2 0 target 0 0 -1\ncamera 50 eye 8 2 -4 target 4 0 -1 ease {}\n", word);
        let t = Timeline::parse(&src);
        let mut worst = 0.0f64;
        if let Ok(t) = &t {
            for tick in 10..=50u32 {
                let s = ease(e, (tick - 10) as f64 / 40.0);
                let want = Vec3::new(8.0 * s, 2.0, -4.0 * s);
                let got = t.camera_at(tick).map_or(Vec3::new(1e9, 0.0, 0.0), |x| x.eye);
                worst = worst.max((got - want).length());
            }
        }
        c.check(t.is_ok() && worst < 1e-14, || format!("{}: {:e}", word, worst));
    }
    let v = t.camera_at(50).and_then(|s| s.view());
    c.check(v.is_some_and(|v| (v.forward - Vec3::new(-5.0, 0.0, -10.0).normalize_or_zero()).length() < 1e-15 && v.up.y > 0.0), || format!("view {:?}", v));
    c.check(Timeline::parse("timeline leer").is_ok_and(|t| t.camera_at(5).is_none() && t.bars_at(5) == 0.0 && t.length == 0), || String::from("no keys"));
}

fn bars_texts(c: &mut Ctx) {
    let Some(t) = tl() else { return };
    let cases = [(0, 0.0), (15, 0.5), (30, 1.0), (300, 1.0), (585, 0.5), (590, 7.0 / 27.0), (600, 0.0), (700, 0.0)];
    let bad: Vec<_> = cases.iter().filter(|(tick, a)| !near(t.bars_at(*tick), *a, 1e-15)).map(|(tick, _)| (*tick, t.bars_at(*tick))).collect();
    c.check(bad.is_empty(), || format!("bars {:?}", bad));
    let shown = |tick: u32| t.sample(tick).texts.iter().map(|q| q.text.text.clone()).collect::<Vec<_>>();
    let ok = shown(39).is_empty()
        && shown(40) == ["Sie läuft wieder!"]
        && shown(159) == ["Sie läuft wieder!"]
        && shown(160).is_empty()
        && shown(200) == ["Danke, junger Mann."]
        && shown(289).len() == 1
        && shown(290).is_empty();
    c.check(ok, || format!("texts {:?} {:?} {:?}", shown(40), shown(160), shown(289)));
    let q = &t.texts;
    c.check(q[0].speaker.as_deref() == Some("kessler") && q[1].text.key() == "kessler.danke" && t.texts().len() == 2, || String::from("cues"));
}

fn path(c: &mut Ctx) {
    let Some(t) = tl() else { return };
    // 5 m at 1.25 m/s: 240 ticks; 30 ticks wait; 6 m at 2 m/s: 180 ticks; from 60 to 510
    let cases: [(u32, [f64; 3], f64, Walk); 9] = [
        (0, [0.0, 0.0, 0.0], 0.0, Walk::Before),
        (59, [0.0, 0.0, 0.0], 0.0, Walk::Before),
        (60, [0.0, 0.0, 0.0], 1.25, Walk::Walking),
        (180, [1.5, 0.0, 2.0], 1.25, Walk::Walking),
        (300, [3.0, 0.0, 4.0], 0.0, Walk::Waiting),
        (330, [3.0, 0.0, 4.0], 2.0, Walk::Walking),
        (420, [3.0, 0.0, 7.0], 2.0, Walk::Walking),
        (510, [3.0, 0.0, 10.0], 0.0, Walk::Arrived),
        (600, [3.0, 0.0, 10.0], 0.0, Walk::Arrived),
    ];
    let mut bad = Vec::new();
    for (tick, pos, speed, walk) in cases {
        let f = t.sample(tick).figures;
        let ok = f.len() == 1 && f[0].figure == "kessler" && (f[0].pos - Vec3::new(pos[0], pos[1], pos[2])).length() < 1e-14 && f[0].speed == speed && f[0].walk == walk;
        // the heading faces the way: basis(h, 0).forward = (-sin h, 0, -cos h)
        let dir = if tick < 300 { Vec3::new(0.6, 0.0, 0.8) } else { Vec3::new(0.0, 0.0, 1.0) };
        let (s, co) = sincos(f.first().map_or(0.0, |x| x.heading));
        let facing = (Vec3::new(-s, 0.0, -co) - dir).length() < 1e-15;
        if !ok || !facing {
            bad.push(format!("{}: {:?}", tick, f));
        }
    }
    c.check(bad.is_empty(), || format!("path {:?}", bad));
    c.check(t.paths[0].durations.len() == 2 && t.paths[0].durations[0] == 240.0 && t.paths[0].durations[1] == 180.0 && t.paths[0].end() == 510.0, || format!("durations {:?}", t.paths[0].durations));
    // two paths of one figure: the later once it began
    let src = "timeline zwei\nfigure a\npath a 0\n  point 0 0 0\n  point 0 0 -1.4\npath a 100\n  point 5 0 0\n  point 5 0 -1.4\n";
    let t2 = Timeline::parse(src);
    let at = |tick| t2.as_ref().ok().map(|t| t.sample(tick).figures.iter().map(|f| (f.pos, f.walk)).collect::<Vec<_>>());
    let is = |tick, p: Vec3, w: Walk| at(tick).is_some_and(|v| v.len() == 1 && (v[0].0 - p).length() < 1e-12 && v[0].1 == w);
    let ok = is(30, Vec3::new(0.0, 0.0, -0.7), Walk::Walking) && is(99, Vec3::new(0.0, 0.0, -1.4), Walk::Arrived) && is(100, Vec3::new(5.0, 0.0, 0.0), Walk::Walking);
    c.check(ok, || format!("two paths {:?} {:?} {:?}", at(30), at(99), at(100)));
}

/// a timeline whose effects add powers of ten: any effect run twice or never shows in the sum
const ZAEHLER: &str = "timeline zaehler
length 100
at 10 do counter n += 10
at 0 do counter n += 1
at 10 do counter n += 100
at 100 do counter n += 1000
at 150 do counter n += 10000; set spaet\n";

fn counter_events(s: &mut Story) -> Vec<i64> {
    s.take_events().into_iter().filter_map(|e| if let StoryEvent::Counter { value, .. } = e { Some(value) } else { None }).collect()
}

fn once(c: &mut Ctx) {
    let Ok(t) = Timeline::parse(ZAEHLER) else {
        c.check(false, || String::from("zaehler"));
        return;
    };
    c.check(t.events.iter().map(|e| e.tick).collect::<Vec<_>>() == [0, 10, 10, 100, 150], || String::from("events in tick order"));
    // played through: ticks 0..=100, then None; every effect once, in order (one tick: the file's order)
    let Some(mut s) = quest_t::story() else { return };
    let mut p = TimelinePlayer::new();
    let mut ticks = Vec::new();
    while let Some(k) = p.tick(&t, &mut s) {
        ticks.push(k);
        if ticks.len() > 200 {
            break;
        }
    }
    let seq = counter_events(&mut s);
    let want_ticks: Vec<u32> = (0..=100).collect();
    c.check(ticks == want_ticks && seq == [1, 11, 111, 1111, 11111] && s.state.flags.contains("spaet") && p.finished, || format!("played: {:?} {:?}", seq, &ticks[..ticks.len().min(5)]));
    let end = s.state.clone();
    // skipped after k ticks, for every k: the same state, every effect once
    let mut bad = Vec::new();
    for k in 0..=102u32 {
        let Some(mut s) = quest_t::story() else { return };
        let mut p = TimelinePlayer::new();
        for _ in 0..k {
            p.tick(&t, &mut s);
        }
        let last = p.skip(&t, &mut s);
        let seq = counter_events(&mut s);
        if s.state != end || last != 100 || seq.last() != Some(&11111) || seq.len() != 5 || p.tick(&t, &mut s).is_some() {
            bad.push((k, seq));
        }
    }
    c.check(bad.is_empty(), || format!("skips {:?}", &bad[..bad.len().min(4)]));
    // the example: skipping at 45 gives the end state of playing
    let Some(t) = tl() else { return };
    let (Some(mut a), Some(mut b)) = (quest_t::story(), quest_t::story()) else { return };
    let mut pa = TimelinePlayer::new();
    while pa.tick(&t, &mut a).is_some() {}
    let mut pb = TimelinePlayer::new();
    for _ in 0..45 {
        pb.tick(&t, &mut b);
    }
    pb.skip(&t, &mut b);
    let ev_a = a.take_events();
    let ev_b = b.take_events();
    let glocke = ev_b.iter().filter(|e| **e == StoryEvent::Event(String::from("glocke"))).count();
    c.check(a.state == b.state && ev_a == ev_b && glocke == 1 && a.state.inventory.count("zahnrad") == 3 && !a.state.flags.contains("szene.läuft"), || format!("abschluss skipped: {:?}", ev_b));
    // the player as bytes
    let mut w = Writer::new();
    pb.write(&mut w);
    let back = TimelinePlayer::read(&mut Reader::new(&w.buf, *b"TEST"));
    c.check(w.buf.len() == 9 && back == Ok(pb), || format!("player bytes {:?}", w.buf));
    // a refused effect counts as run (StoryEvent::Refused), and is not tried again
    let Ok(t) = Timeline::parse("timeline arm\nat 0 do pay 100\nat 1 do earn 1\n") else { return };
    let Some(mut s) = quest_t::story() else { return };
    let mut p = TimelinePlayer::new();
    while p.tick(&t, &mut s).is_some() {}
    let ev = s.take_events();
    c.check(ev.len() == 2 && matches!(ev[0], StoryEvent::Refused(_)) && p.fired == 2 && s.state.wallet.balance == 1, || format!("refused {:?}", ev));
}

fn validation(c: &mut Ctx) {
    let src = "timeline kaputt
length 100
figure anna
camera 50 eye 0 0 0 target 0 0 -1
camera 20 eye 0 0 0 target 0 0 -1
camera 120 eye 0 0 0 target 1 0 0
text 90 20 \"Zu lang\"
path anna 0
  point 0 0 0
  point 0 0 -2.8
path anna 50
  point 5 0 0
path bert 0
  point 1 0 0
at 10 do start nirgends\n";
    let (Ok(t), Some(story)) = (Timeline::parse(src), quest_t::story()) else {
        c.check(false, || format!("kaputt: {:?}", Timeline::parse(src).err()));
        return;
    };
    let p: Vec<(u32, String)> = t.problems(&Known::of(&story)).into_iter().map(|p| (p.line, p.message)).collect();
    let want: [(u32, &str); 7] = [
        (5, "a camera key at or before the tick of the key before it"),
        (6, "a camera key after the length"),
        (7, "a text shown past the length"),
        (8, "a path that ends after the length"),
        (11, "overlaps the path of 'anna' in line 8"),
        (13, "the figure 'bert' is not declared"),
        (15, "unknown quest 'nirgends'"),
    ];
    let ok = p.len() == want.len() && p.iter().zip(want.iter()).all(|(a, b)| a.0 == b.0 && a.1.contains(b.1));
    c.check(ok, || format!("problems {:?}", p));
    // sorted keys: the camera still samples (20 before 50)
    c.check(t.camera.iter().map(|k| k.tick).collect::<Vec<_>>() == [20, 50, 120], || String::from("keys sorted"));
    let known = Known::of(&story).with_timelines(&["abschluss"]);
    let p = tl().map(|t| t.problems(&known));
    c.check(p.as_ref().is_some_and(|p| p.is_empty()), || format!("the example's problems {:?}", p));
}

fn errors(c: &mut Ctx) {
    let cases: &[(&str, u32, u32, &str)] = &[
        ("", 1, 1, "an empty file"),
        ("zeitleiste x", 1, 1, "expected 'timeline'"),
        ("timeline t\ncamera 0 eye 0 0 target 0 0 0", 2, 18, "expected z, found 'target'"),
        ("timeline t\nbars 10 2", 2, 9, "within 0 and 1"),
        ("timeline t\npoint 0 0 0", 2, 1, "a point before any path"),
        ("timeline t\npath a 0", 2, 1, "has no point"),
        ("timeline t\ncamera 0 eye 0 0 0 target 0 0 -1 fov 200", 2, 38, "within 0 and 180"),
        ("timeline t\ncamera 0 eye 0 0 0 target 0 0 -1 ease schnell", 2, 39, "unknown ease 'schnell'"),
        ("timeline t\nrate 0", 2, 6, "within 1 and 1000"),
        ("timeline t\nrate 30\nrate 60", 3, 1, "'rate' twice"),
        ("timeline t\nwarte 5", 2, 1, "unknown statement 'warte'"),
        ("timeline t\npath a 0\n  point 0 0 0 speed 0", 3, 21, "above 0"),
        ("timeline t\nat 5 give x", 2, 6, "expected 'do'"),
        ("timeline t\ntext 0 0 \"x\"", 2, 8, "within 1 and 100000000"),
        ("timeline t\nlength 10 20", 2, 11, "expected the end of the line"),
        ("timeline t\ncamera 0 eye 0 0 0.12345678901234567 target 0 0 0", 2, 18, "too many digits"),
    ];
    let mut bad = Vec::new();
    for (src, line, col, msg) in cases {
        match Timeline::parse(src) {
            Ok(_) => bad.push(format!("{:?} parsed", src)),
            Err(e) => {
                if e.line != *line || e.column != *col || !e.message.contains(msg) {
                    bad.push(format!("{:?}: {}", src, e));
                }
            }
        }
    }
    c.check(bad.is_empty(), || format!("timeline errors: {:?}", bad));
}

fn fuzz(c: &mut Ctx) {
    let mut r = Rng::new(57);
    let (mut ok, mut err) = (0u32, 0u32);
    let known = quest_t::story().map(|s| Known::of(&s)).unwrap_or_default();
    for _ in 0..c.n(5000) {
        let src = crate::dialog_t::mutate(ABSCHLUSS, &mut r);
        match Timeline::parse(&src) {
            Ok(t) => {
                ok += 1;
                let _ = t.problems(&known);
                for _ in 0..8 {
                    let f = t.sample(r.below(t.length as usize + 50) as u32);
                    let _ = (f.camera, f.bars, f.texts.len(), f.figures.len());
                }
                let Some(mut s) = quest_t::story() else { continue };
                let mut p = TimelinePlayer::new();
                for _ in 0..r.below(20) {
                    p.tick(&t, &mut s);
                }
                p.skip(&t, &mut s);
                let _ = s.apply(&Effects::default());
            }
            Err(e) => {
                err += 1;
                if e.line == 0 || e.column == 0 {
                    c.check(false, || format!("an error outside the file: {}", e));
                }
            }
        }
    }
    c.check(ok > 0 && err > 0, || format!("mutated timelines: {} parsed, {} refused", ok, err));
}

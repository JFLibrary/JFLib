// cutscene -- timelines for cutscenes: tracks keyed by tick, sampled at the tick rate, skippable (docs/GAMECORE.md
// "Zwischensequenzen")
//
//   file   := "timeline" NAME { line }                       one statement per line, in any order after the first
//   line   := "rate" N                                       ticks per second (default 60: FixedTick's)
//           | "length" N                                     the last tick (default: where the last track ends)
//           | "figure" NAME                                  a figure the timeline moves (paths name declared ones)
//           | "camera" TICK "eye" X Y Z "target" X Y Z [ "fov" DEG ] [ "ease" EASE ] [ "curve" ]
//                                                            a camera key: eye, the point looked at, the vertical
//                                                            field of view (default the key before's, else 60); ease
//                                                            and curve shape the way from the key before to this one
//           | "bars" TICK AMOUNT [ "ease" EASE ]              letterbox bars: 0 none, 1 full (the app's height)
//           | "text" TICK DURATION TEXT [ "speaker" NAME ]    a subtitle shown for DURATION ticks
//           | "path" FIGURE TICK                              a figure's walk from TICK over the points that follow
//           | "point" X Y Z [ "speed" M/S ] [ "wait" TICKS ]    a point of the last path: the figure waits there, then
//                                                            walks to the next point at the speed (default the
//                                                            point's before, else 1.4 m/s)
//           | "at" TICK "do" EFFECTS                          effects at a tick (story::Effects; play, event for the app)
//   EASE   := linear | in | out | inout      u, u², u (2 - u), u² (3 - 2u) of the fraction u of the way; camera
//                                            keys default to inout (the camera starts and stops softly at a key;
//                                            linear keys let it pass), bars to linear
//
// Between two camera keys eye and target move on the straight line, or with "curve" on a Catmull-Rom spline through
// the keys around them (the end keys doubled), both at the eased fraction; the fov follows it linearly.  Before
// the first key the first holds, after the last the last.  Paths give targets for the app's animation (where the
// figure should be, its heading as a yaw, its speed, whether it walks, waits or has arrived), not poses.
//
//   Timeline::parse, problems(&Known): keys out of order or at one tick, things past an explicit length, paths of
//                  undeclared figures or overlapping each other, unknown items, quests, timelines in the effects
//   sample(tick) -> Frame { camera, bars, texts, figures }: a pure function of the tick (+ - * /, physics' sqrt
//                  and atan2: the same bits everywhere)
//   TimelinePlayer { tick, fired, finished }: tick(&tl, &mut story) runs the effects due and returns the tick to
//                  sample; skip runs every effect not run yet (each exactly once) and stands at the end: the same state
//                  as playing to the end.  Plain data (write / read)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::camera::View;
use crate::save::{Reader, SaveError, Writer};
use crate::story::effect::{Effects, parse_effects};
use crate::story::text::{Cursor, ParseError, Problem, Text, lex, problem};
use crate::story::{Known, Refs, Story};
use physics::Vec3;
use physics::math::atan2;

/// ticks per second unless set
pub const DEFAULT_RATE: u32 = 60;

/// a figure's speed unless set (m/s)
pub const WALK_SPEED: f64 = 1.4;

/// the field of view unless set (degrees)
pub const DEFAULT_FOV: f64 = 60.0;

/// the most ticks a timeline may have
pub const MAX_TICK: u32 = 100_000_000;

/// how a way between two keys is timed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    Linear,
    In,
    Out,
    InOut,
}

/// the eased fraction of u (0..=1)
pub fn ease(e: Ease, u: f64) -> f64 {
    match e {
        Ease::Linear => u,
        Ease::In => u * u,
        Ease::Out => u * (2.0 - u),
        Ease::InOut => u * u * (3.0 - 2.0 * u),
    }
}

/// a point of a uniform Catmull-Rom spline between p1 (s 0) and p2 (s 1)
pub fn catmull_rom(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, s: f64) -> Vec3 {
    let s2 = s * s;
    let s3 = s2 * s;
    let a = p1 * 2.0;
    let b = (p2 - p0) * s;
    let c = (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * s2;
    let d = (p1 * 3.0 - p0 - p2 * 3.0 + p3) * s3;
    (a + b + c + d) * 0.5
}

/// a key of the camera track: where the camera is at a tick and how it gets there from the key before
#[derive(Clone, Debug, PartialEq)]
pub struct CameraKey {
    pub tick: u32,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f64,
    pub ease: Ease,
    pub curve: bool,
    pub line: u32,
}

/// a key of the letterbox bars
#[derive(Clone, Debug, PartialEq)]
pub struct BarKey {
    pub tick: u32,
    pub amount: f64,
    pub ease: Ease,
    pub line: u32,
}

/// a subtitle
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: u32,
    pub duration: u32,
    pub text: Text,
    pub speaker: Option<String>,
    pub line: u32,
}

/// a point of a figure's path
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub pos: Vec3,
    /// m/s on the way to the next point
    pub speed: f64,
    /// ticks to wait here first
    pub wait: u32,
}

/// a figure's walk
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub figure: String,
    pub start: u32,
    pub points: Vec<Waypoint>,
    /// ticks of each way (point i to i + 1)
    pub durations: Vec<f64>,
    pub line: u32,
}

impl Path {
    /// the tick it arrives (a fraction)
    pub fn end(&self) -> f64 {
        let mut t = self.start as f64;
        for (i, d) in self.durations.iter().enumerate() {
            t += self.points.get(i).map_or(0, |p| p.wait) as f64 + *d;
        }
        t
    }
}

/// effects at a tick
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineEvent {
    pub tick: u32,
    pub effects: Effects,
    pub line: u32,
}

/// a timeline
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub id: String,
    pub rate: u32,
    /// the last tick
    pub length: u32,
    /// length came from the file
    pub explicit_length: bool,
    pub figures: Vec<String>,
    pub camera: Vec<CameraKey>,
    pub bars: Vec<BarKey>,
    pub texts: Vec<Cue>,
    pub paths: Vec<Path>,
    /// in the order of their ticks (one tick: the file's order)
    pub events: Vec<TimelineEvent>,
    /// keys that were out of order or at one tick (line, track) for problems()
    disorder: Vec<(u32, &'static str)>,
}

/// where the camera is at a tick
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraShot {
    pub eye: Vec3,
    pub target: Vec3,
    /// vertical field of view in degrees
    pub fov: f64,
}

impl CameraShot {
    /// the View (Y up); None when eye and target coincide
    pub fn view(&self) -> Option<View> {
        View::look_at(self.eye, self.target, Vec3::Y)
    }
}

/// what a figure does at a tick
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// its path has not begun: at the first point
    Before,
    Walking,
    Waiting,
    /// at the last point
    Arrived,
}

/// where a figure should be at a tick (a target for the app's animation)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FigureTarget<'a> {
    pub figure: &'a str,
    pub pos: Vec3,
    /// the yaw it faces (0 along -Z, positive to the left, as camera::basis)
    pub heading: f64,
    /// m/s (0 unless walking)
    pub speed: f64,
    pub walk: Walk,
}

/// a timeline at a tick
#[derive(Clone, Debug, PartialEq)]
pub struct Frame<'a> {
    pub tick: u32,
    /// None without camera keys
    pub camera: Option<CameraShot>,
    /// letterbox bars 0..=1
    pub bars: f64,
    /// the subtitles shown, in the file's order
    pub texts: Vec<&'a Cue>,
    /// one per path that has a figure at this tick: the path that began last before it (or the first, before all)
    pub figures: Vec<FigureTarget<'a>>,
}

fn parse_ease(c: &mut Cursor<'_>) -> Result<Ease, ParseError> {
    let w = c.expect_name("linear, in, out or inout")?;
    match w.as_str() {
        "linear" => Ok(Ease::Linear),
        "in" => Ok(Ease::In),
        "out" => Ok(Ease::Out),
        "inout" => Ok(Ease::InOut),
        _ => Err(c.err_prev(&format!("unknown ease '{}' (linear, in, out, inout)", w))),
    }
}

fn vec3(c: &mut Cursor<'_>) -> Result<Vec3, ParseError> {
    let x = c.expect_num("x")?;
    let y = c.expect_num("y")?;
    let z = c.expect_num("z")?;
    Ok(Vec3::new(x, y, z))
}

fn tick(c: &mut Cursor<'_>, what: &str) -> Result<u32, ParseError> {
    Ok(c.expect_int(what, 0, MAX_TICK as i64)? as u32)
}

/// x rounded up to a tick (0 below 0, MAX_TICK at most)
fn ceil_tick(x: f64) -> u32 {
    if !(x > 0.0) {
        return 0;
    }
    if x >= MAX_TICK as f64 {
        return MAX_TICK;
    }
    let t = x as u32;
    if (t as f64) < x { t + 1 } else { t }
}

fn yaw_of(d: Vec3) -> Option<f64> {
    if d.x == 0.0 && d.z == 0.0 {
        return None;
    }
    // 0 - x, not -x: a way along +Z is pi, not -pi (atan2 of -0)
    Some(atan2(0.0 - d.x, 0.0 - d.z))
}

impl Timeline {
    /// a timeline from its file
    pub fn parse(src: &str) -> Result<Timeline, ParseError> {
        let lines = lex(src)?;
        let mut it = lines.iter();
        let Some(first) = it.next() else {
            return Err(ParseError { line: 1, column: 1, message: String::from("an empty file: a timeline begins with 'timeline NAME'") });
        };
        let mut c = Cursor::new(first);
        if !c.eat_word("timeline") {
            return Err(c.expected("'timeline'"));
        }
        let id = c.expect_name("the timeline's name")?;
        c.finish()?;
        let mut t = Timeline {
            id,
            rate: DEFAULT_RATE,
            length: 0,
            explicit_length: false,
            figures: Vec::new(),
            camera: Vec::new(),
            bars: Vec::new(),
            texts: Vec::new(),
            paths: Vec::new(),
            events: Vec::new(),
            disorder: Vec::new(),
        };
        let (mut rate_set, mut fov) = (false, DEFAULT_FOV);
        for line in it {
            let mut c = Cursor::new(line);
            let n = line.number;
            let Ok(word) = c.expect_name("rate, length, figure, camera, bars, text, path, point or at") else {
                return Err(c.expected("rate, length, figure, camera, bars, text, path, point or at"));
            };
            match word.as_str() {
                "rate" => {
                    if rate_set {
                        return Err(c.err_prev("'rate' twice"));
                    }
                    t.rate = c.expect_int("ticks per second", 1, 1000)? as u32;
                    rate_set = true;
                }
                "length" => {
                    if t.explicit_length {
                        return Err(c.err_prev("'length' twice"));
                    }
                    t.length = tick(&mut c, "the last tick")?;
                    t.explicit_length = true;
                }
                "figure" => {
                    let f = c.expect_name("the figure's name")?;
                    if t.figures.contains(&f) {
                        return Err(c.err_prev(&format!("the figure '{}' is declared twice", f)));
                    }
                    t.figures.push(f);
                }
                "camera" => {
                    let at = tick(&mut c, "the key's tick")?;
                    if !c.eat_word("eye") {
                        return Err(c.expected("'eye'"));
                    }
                    let eye = vec3(&mut c)?;
                    if !c.eat_word("target") {
                        return Err(c.expected("'target'"));
                    }
                    let target = vec3(&mut c)?;
                    let (mut e, mut curve) = (Ease::InOut, false);
                    while !c.at_end() {
                        if c.eat_word("fov") {
                            let col = c.column();
                            fov = c.expect_num("the field of view in degrees")?;
                            if !(fov > 0.0 && fov < 180.0) {
                                return Err(ParseError { line: n, column: col, message: String::from("the field of view must be within 0 and 180 degrees") });
                            }
                        } else if c.eat_word("ease") {
                            e = parse_ease(&mut c)?;
                        } else if c.eat_word("curve") {
                            curve = true;
                        } else {
                            return Err(c.expected("'fov', 'ease', 'curve' or the end of the line"));
                        }
                    }
                    t.camera.push(CameraKey { tick: at, eye, target, fov, ease: e, curve, line: n });
                }
                "bars" => {
                    let at = tick(&mut c, "the key's tick")?;
                    let col = c.column();
                    let amount = c.expect_num("the amount 0 to 1")?;
                    if !(0.0..=1.0).contains(&amount) {
                        return Err(ParseError { line: n, column: col, message: String::from("the amount must be within 0 and 1") });
                    }
                    let e = if c.eat_word("ease") { parse_ease(&mut c)? } else { Ease::Linear };
                    t.bars.push(BarKey { tick: at, amount, ease: e, line: n });
                }
                "text" => {
                    let start = tick(&mut c, "the tick it appears")?;
                    let duration = c.expect_int("its duration in ticks", 1, MAX_TICK as i64)? as u32;
                    let text = c.expect_text("the text in quotes")?;
                    let speaker = if c.eat_word("speaker") { Some(c.expect_name("the speaker's name")?) } else { None };
                    t.texts.push(Cue { start, duration, text, speaker, line: n });
                }
                "path" => {
                    let figure = c.expect_name("the figure's name")?;
                    let start = tick(&mut c, "the tick it starts")?;
                    t.paths.push(Path { figure, start, points: Vec::new(), durations: Vec::new(), line: n });
                }
                "point" => {
                    let pos = vec3(&mut c)?;
                    let Some(path) = t.paths.last_mut() else {
                        return Err(ParseError { line: n, column: 1, message: String::from("a point before any path") });
                    };
                    let mut speed = path.points.last().map_or(WALK_SPEED, |p| p.speed);
                    let mut wait = 0;
                    while !c.at_end() {
                        if c.eat_word("speed") {
                            let col = c.column();
                            speed = c.expect_num("the speed in m/s")?;
                            if !(speed > 0.0) {
                                return Err(ParseError { line: n, column: col, message: String::from("the speed must be above 0") });
                            }
                        } else if c.eat_word("wait") {
                            wait = tick(&mut c, "ticks to wait")?;
                        } else {
                            return Err(c.expected("'speed', 'wait' or the end of the line"));
                        }
                    }
                    path.points.push(Waypoint { pos, speed, wait });
                }
                "at" => {
                    let at = tick(&mut c, "the tick")?;
                    if !c.eat_word("do") {
                        return Err(c.expected("'do'"));
                    }
                    let effects = parse_effects(&mut c)?;
                    t.events.push(TimelineEvent { tick: at, effects, line: n });
                }
                _ => {
                    return Err(ParseError { line: n, column: 1, message: format!("unknown statement '{}' (rate length figure camera bars text path point at)", word) });
                }
            }
            c.finish()?;
        }
        for p in &t.paths {
            if p.points.is_empty() {
                return Err(ParseError { line: p.line, column: 1, message: format!("the path of '{}' has no point", p.figure) });
            }
        }
        let rate = t.rate as f64;
        for p in &mut t.paths {
            p.durations = p.points.windows(2).map(|w| (w[1].pos - w[0].pos).length() / w[0].speed * rate).collect();
        }
        for (i, w) in t.camera.windows(2).enumerate() {
            if w[1].tick <= w[0].tick {
                t.disorder.push((t.camera[i + 1].line, "camera"));
            }
        }
        for (i, w) in t.bars.windows(2).enumerate() {
            if w[1].tick <= w[0].tick {
                t.disorder.push((t.bars[i + 1].line, "bars"));
            }
        }
        t.camera.sort_by_key(|k| k.tick);
        t.bars.sort_by_key(|k| k.tick);
        t.events.sort_by_key(|e| e.tick);
        if !t.explicit_length {
            let mut end = 0u32;
            end = end.max(t.camera.last().map_or(0, |k| k.tick));
            end = end.max(t.bars.last().map_or(0, |k| k.tick));
            end = end.max(t.events.last().map_or(0, |e| e.tick));
            for q in &t.texts {
                end = end.max(q.start.saturating_add(q.duration).min(MAX_TICK));
            }
            for p in &t.paths {
                end = end.max(ceil_tick(p.end()));
            }
            t.length = end;
        }
        Ok(t)
    }

    /// what is wrong with the timeline as content (empty: nothing found)
    pub fn problems(&self, known: &Known) -> Vec<Problem> {
        let mut out = Vec::new();
        for &(line, track) in &self.disorder {
            out.push(problem(line, format!("a {} key at or before the tick of the key before it in the file", track)));
        }
        if self.explicit_length {
            let len = self.length;
            for k in &self.camera {
                if k.tick > len {
                    out.push(problem(k.line, "a camera key after the length"));
                }
            }
            for k in &self.bars {
                if k.tick > len {
                    out.push(problem(k.line, "a bars key after the length"));
                }
            }
            for q in &self.texts {
                if q.start.saturating_add(q.duration) > len.saturating_add(1) {
                    out.push(problem(q.line, "a text shown past the length"));
                }
            }
            for e in &self.events {
                if e.tick > len {
                    out.push(problem(e.line, "effects after the length (skipping runs them, playing at the last tick)"));
                }
            }
            for p in &self.paths {
                if p.end() > len as f64 {
                    out.push(problem(p.line, "a path that ends after the length"));
                }
            }
        }
        for (i, p) in self.paths.iter().enumerate() {
            if !self.figures.contains(&p.figure) {
                out.push(problem(p.line, format!("the figure '{}' is not declared", p.figure)));
            }
            for q in &self.paths[..i] {
                if q.figure == p.figure && (p.start as f64) < q.end() && (q.start as f64) < p.end() {
                    out.push(problem(p.line, format!("the path overlaps the path of '{}' in line {}", p.figure, q.line)));
                }
            }
        }
        for e in &self.events {
            let mut refs = Refs::default();
            e.effects.refs(&mut refs);
            known.check(&refs, e.line, &mut out);
        }
        out.sort_by_key(|p| p.line);
        out
    }

    /// every text, for a catalogue
    pub fn texts(&self) -> Vec<&Text> {
        self.texts.iter().map(|q| &q.text).collect()
    }

    /// the camera at a tick
    pub fn camera_at(&self, tick: u32) -> Option<CameraShot> {
        let keys = &self.camera;
        let first = keys.first()?;
        let shot = |k: &CameraKey| CameraShot { eye: k.eye, target: k.target, fov: k.fov };
        if tick <= first.tick {
            return Some(shot(first));
        }
        let i = keys.iter().rposition(|k| k.tick <= tick)?;
        let (Some(a), Some(b)) = (keys.get(i), keys.get(i + 1)) else {
            return keys.last().map(shot);
        };
        let u = (tick - a.tick) as f64 / (b.tick - a.tick) as f64;
        let s = ease(b.ease, u);
        let (eye, target) = if b.curve {
            let p0 = keys.get(i.wrapping_sub(1)).unwrap_or(a);
            let p3 = keys.get(i + 2).unwrap_or(b);
            (catmull_rom(p0.eye, a.eye, b.eye, p3.eye, s), catmull_rom(p0.target, a.target, b.target, p3.target, s))
        } else {
            (a.eye + (b.eye - a.eye) * s, a.target + (b.target - a.target) * s)
        };
        Some(CameraShot { eye, target, fov: a.fov + (b.fov - a.fov) * s })
    }

    /// the letterbox bars at a tick (0 without keys)
    pub fn bars_at(&self, tick: u32) -> f64 {
        let keys = &self.bars;
        let Some(first) = keys.first() else { return 0.0 };
        if tick <= first.tick {
            return first.amount;
        }
        let Some(i) = keys.iter().rposition(|k| k.tick <= tick) else { return first.amount };
        let (Some(a), Some(b)) = (keys.get(i), keys.get(i + 1)) else {
            return keys.last().map_or(0.0, |k| k.amount);
        };
        let s = ease(b.ease, (tick - a.tick) as f64 / (b.tick - a.tick) as f64);
        (a.amount + (b.amount - a.amount) * s).clamp(0.0, 1.0)
    }

    /// where a path's figure should be at a tick
    pub fn path_at<'a>(&'a self, p: &'a Path, tick: u32) -> FigureTarget<'a> {
        let pts = &p.points;
        let first = pts.first().map_or(Vec3::ZERO, |w| w.pos);
        let heading_from = |i: usize| -> f64 {
            // the yaw of the way from point i, else of the ways before it
            let mut j = i;
            loop {
                if let (Some(a), Some(b)) = (pts.get(j), pts.get(j + 1)) {
                    if let Some(y) = yaw_of(b.pos - a.pos) {
                        return y;
                    }
                }
                if j == 0 {
                    break;
                }
                j -= 1;
            }
            (i + 1..pts.len().saturating_sub(1)).find_map(|k| yaw_of(pts[k + 1].pos - pts[k].pos)).unwrap_or(0.0)
        };
        let target = |pos, heading, speed, walk| FigureTarget { figure: &p.figure, pos, heading, speed, walk };
        if tick < p.start {
            return target(first, heading_from(0), 0.0, Walk::Before);
        }
        let mut local = (tick - p.start) as f64;
        for (i, d) in p.durations.iter().enumerate() {
            let (Some(a), Some(b)) = (pts.get(i), pts.get(i + 1)) else { break };
            let w = a.wait as f64;
            if local < w {
                return target(a.pos, heading_from(i), 0.0, Walk::Waiting);
            }
            local -= w;
            if local < *d {
                let pos = a.pos + (b.pos - a.pos) * (local / *d);
                return target(pos, heading_from(i), a.speed, Walk::Walking);
            }
            local -= *d;
        }
        let last = pts.last().map_or(first, |w| w.pos);
        target(last, heading_from(pts.len().saturating_sub(2)), 0.0, Walk::Arrived)
    }

    /// everything at a tick
    pub fn sample(&self, tick: u32) -> Frame<'_> {
        let texts = self.texts.iter().filter(|q| q.start <= tick && tick - q.start < q.duration).collect();
        let mut figures: Vec<FigureTarget<'_>> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for p in &self.paths {
            if !names.contains(&p.figure.as_str()) {
                names.push(&p.figure);
            }
        }
        for name in names {
            // the path of this figure that began last at or before the tick (one tick: the later in the file), else
            // the one that begins first (one tick: the earlier in the file)
            let mine = || self.paths.iter().filter(|p| p.figure == name);
            let begun = mine().filter(|p| p.start <= tick).fold(None, |b: Option<&Path>, p| if b.is_none_or(|b| p.start >= b.start) { Some(p) } else { b });
            let best = begun.or_else(|| mine().fold(None, |b: Option<&Path>, p| if b.is_none_or(|b| p.start < b.start) { Some(p) } else { b }));
            if let Some(p) = best {
                figures.push(self.path_at(p, tick));
            }
        }
        Frame { tick, camera: self.camera_at(tick), bars: self.bars_at(tick), texts, figures }
    }
}

/// plays a timeline: plain data
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimelinePlayer {
    /// the next tick
    pub tick: u32,
    /// events run so far (in the timeline's order)
    pub fired: u32,
    pub finished: bool,
}

impl TimelinePlayer {
    /// at tick 0, nothing run
    pub fn new() -> TimelinePlayer {
        TimelinePlayer::default()
    }

    fn fire(&mut self, tl: &Timeline, story: &mut Story, upto: u32) {
        while let Some(e) = tl.events.get(self.fired as usize) {
            if e.tick > upto {
                break;
            }
            story.apply_or_report(&e.effects);
            self.fired += 1;
        }
    }

    /// run the effects due at the next tick and return that tick to sample, then move on; None after the last
    /// (the last tick also runs effects placed after the length)
    pub fn tick(&mut self, tl: &Timeline, story: &mut Story) -> Option<u32> {
        if self.finished {
            return None;
        }
        let now = self.tick.min(tl.length);
        self.fire(tl, story, if now >= tl.length { u32::MAX } else { now });
        if now >= tl.length {
            self.finished = true;
        } else {
            self.tick = now + 1;
        }
        Some(now)
    }

    /// to the end: every effect not run yet runs now, once, in order; returns the last tick (sample it for the end
    /// state)
    pub fn skip(&mut self, tl: &Timeline, story: &mut Story) -> u32 {
        self.fire(tl, story, u32::MAX);
        self.tick = tl.length;
        self.finished = true;
        tl.length
    }

    /// as bytes (a save in the middle of a cutscene)
    pub fn write(&self, w: &mut Writer) {
        w.u32(self.tick);
        w.u32(self.fired);
        w.bool(self.finished);
    }

    /// from bytes of write
    pub fn read(r: &mut Reader<'_>) -> Result<TimelinePlayer, SaveError> {
        Ok(TimelinePlayer { tick: r.u32()?, fired: r.u32()?, finished: r.bool()? })
    }
}

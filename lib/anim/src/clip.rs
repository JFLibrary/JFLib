// clip -- keys over time: tracks of a bone's translation, rotation or scale with step, linear or cubic-spline
// interpolation as glTF defines them (rotations: slerp on the shorter way; cubic: Hermite with an in- and an
// out-tangent per key, rotations normalised); sampling with looping or clamping; events at clip times (footsteps);
// root motion: how far and how much about +Y the root moved between two clip times, also across loops.
//
// Clip times are seconds since the clip began, not wrapped: a player only adds (the clip wraps them itself), so
// events and root motion can count the rounds in between.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::{Quat, Vec3};

use crate::skeleton::{Pose, Skeleton};
use crate::xform::{floor, slerp, turn_y, wrap_angle, yaw};
use crate::Error;

/// how a track fills the time between two keys
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interp {
    /// the value of the key before
    Step,
    /// straight ((1 - s) a + s b); rotations by slerp on the shorter way
    Linear,
    /// a cubic Hermite spline (glTF's CUBICSPLINE): per key an in-tangent, the value, an out-tangent (units per
    /// second); rotations normalised
    Cubic,
}

/// what a track moves
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// the bone's translation (3 numbers per value)
    Translation,
    /// its rotation, a quaternion x y z w (4)
    Rotation,
    /// its scale (3)
    Scale,
}

impl Path {
    /// numbers per value
    pub const fn width(self) -> usize {
        match self {
            Path::Rotation => 4,
            _ => 3,
        }
    }
}

/// what happens to clip times beyond the end
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// held at the end (and at 0 before the start)
    Clamp,
    /// from the start again (time modulo the duration)
    Loop,
}

/// keys of one bone's translation, rotation or scale
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub bone: usize,
    pub path: Path,
    pub interp: Interp,
    /// key times in seconds: finite, 0 or more, strictly increasing
    pub times: Vec<f64>,
    /// path.width() numbers per value: one value per key, three with Interp::Cubic (in-tangent, value,
    /// out-tangent, glTF's order)
    pub values: Vec<f64>,
}

impl Track {
    /// a track from its numbers -> Err when the times are not finite, below 0 or not increasing, or the values do not
    /// fit them or are not finite
    pub fn new(bone: usize, path: Path, interp: Interp, times: Vec<f64>, values: Vec<f64>) -> Result<Track, Error> {
        let t = Track { bone, path, interp, times, values };
        t.check()?;
        Ok(t)
    }

    /// a translation or scale with step or linear keys (time, value)
    pub fn vec3(bone: usize, path: Path, interp: Interp, keys: &[(f64, Vec3)]) -> Result<Track, Error> {
        let mut values = Vec::with_capacity(keys.len() * 3);
        for (_, v) in keys {
            values.extend_from_slice(&[v.x, v.y, v.z]);
        }
        Track::new(bone, path, interp, keys.iter().map(|k| k.0).collect(), values)
    }

    /// a rotation with step or linear keys (time, value)
    pub fn rotation(bone: usize, interp: Interp, keys: &[(f64, Quat)]) -> Result<Track, Error> {
        let mut values = Vec::with_capacity(keys.len() * 4);
        for (_, q) in keys {
            values.extend_from_slice(&[q.x, q.y, q.z, q.w]);
        }
        Track::new(bone, Path::Rotation, interp, keys.iter().map(|k| k.0).collect(), values)
    }

    /// a translation or scale with cubic keys (time, in-tangent, value, out-tangent)
    pub fn cubic3(bone: usize, path: Path, keys: &[(f64, Vec3, Vec3, Vec3)]) -> Result<Track, Error> {
        let mut values = Vec::with_capacity(keys.len() * 9);
        for (_, a, v, b) in keys {
            values.extend_from_slice(&[a.x, a.y, a.z, v.x, v.y, v.z, b.x, b.y, b.z]);
        }
        Track::new(bone, path, Interp::Cubic, keys.iter().map(|k| k.0).collect(), values)
    }

    /// a rotation with cubic keys (time, in-tangent, value, out-tangent)
    pub fn cubic_rotation(bone: usize, keys: &[(f64, Quat, Quat, Quat)]) -> Result<Track, Error> {
        let mut values = Vec::with_capacity(keys.len() * 12);
        for (_, a, v, b) in keys {
            values.extend_from_slice(&[a.x, a.y, a.z, a.w, v.x, v.y, v.z, v.w, b.x, b.y, b.z, b.w]);
        }
        Track::new(bone, Path::Rotation, Interp::Cubic, keys.iter().map(|k| k.0).collect(), values)
    }

    fn check(&self) -> Result<(), Error> {
        let w = format!("track of bone {} {:?}", self.bone, self.path);
        if self.times.is_empty() {
            return Err(Error::Clip(format!("{w}: no keys")));
        }
        if !(self.times[0] >= 0.0) || self.times.iter().any(|t| !t.is_finite()) || self.times.windows(2).any(|p| !(p[1] > p[0])) {
            return Err(Error::Clip(format!("{w}: key times that are not finite, below 0 or not increasing")));
        }
        let per = if self.interp == Interp::Cubic { 3 } else { 1 };
        if self.values.len() != self.times.len() * per * self.path.width() {
            return Err(Error::Clip(format!("{w}: {} numbers for {} keys", self.values.len(), self.times.len())));
        }
        if self.values.iter().any(|v| !v.is_finite()) {
            return Err(Error::Clip(format!("{w}: a value that is not finite")));
        }
        Ok(())
    }

    /// keys
    pub fn keys(&self) -> usize {
        self.times.len()
    }

    /// the last key time
    pub fn end(&self) -> f64 {
        self.times[self.times.len() - 1]
    }

    /// number `c` of the value of key k (cubic: the middle of its three)
    #[inline]
    fn at(&self, k: usize, part: usize, c: usize) -> f64 {
        let w = self.path.width();
        let per = if self.interp == Interp::Cubic { 3 } else { 1 };
        self.values[(k * per + part) * w + c]
    }

    #[inline]
    fn value(&self, k: usize) -> [f64; 4] {
        let part = if self.interp == Interp::Cubic { 1 } else { 0 };
        let mut v = [0.0; 4];
        for (c, x) in v.iter_mut().enumerate().take(self.path.width()) {
            *x = self.at(k, part, c);
        }
        v
    }

    #[inline]
    fn finish(&self, v: [f64; 4]) -> [f64; 4] {
        if self.path == Path::Rotation {
            let q = Quat::new(v[0], v[1], v[2], v[3]).normalize();
            [q.x, q.y, q.z, q.w]
        } else {
            v
        }
    }

    /// the value at time t (seconds, already wrapped): the first key's before it, the last key's after it; a
    /// rotation normalised.  [x, y, z, w] for rotations, [x, y, z, 0] otherwise
    pub fn sample(&self, t: f64) -> [f64; 4] {
        let n = self.times.len();
        if !(t > self.times[0]) {
            return self.finish(self.value(0));
        }
        if t >= self.times[n - 1] {
            return self.finish(self.value(n - 1));
        }
        // times[k] <= t < times[k + 1]
        let k = self.times.partition_point(|&x| x <= t) - 1;
        let (t0, t1) = (self.times[k], self.times[k + 1]);
        let td = t1 - t0;
        let s = (t - t0) / td;
        match self.interp {
            Interp::Step => self.finish(self.value(k)),
            Interp::Linear => {
                let (a, b) = (self.value(k), self.value(k + 1));
                if self.path == Path::Rotation {
                    // (keys of a file are unit quaternions only up to their f32 or integer rounding: slerp takes units)
                    let q = slerp(Quat::new(a[0], a[1], a[2], a[3]).normalize(), Quat::new(b[0], b[1], b[2], b[3]).normalize(), s);
                    [q.x, q.y, q.z, q.w]
                } else {
                    let v = 1.0 - s;
                    [a[0] * v + b[0] * s, a[1] * v + b[1] * s, a[2] * v + b[2] * s, 0.0]
                }
            }
            Interp::Cubic => {
                // glTF: p(s) = (2s^3 - 3s^2 + 1) v_k + td (s^3 - 2s^2 + s) b_k + (-2s^3 + 3s^2) v_k+1 + td (s^3 - s^2) a_k+1
                let s2 = s * s;
                let s3 = s2 * s;
                let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
                let h10 = (s3 - 2.0 * s2 + s) * td;
                let h01 = 3.0 * s2 - 2.0 * s3;
                let h11 = (s3 - s2) * td;
                let mut v = [0.0; 4];
                for (c, x) in v.iter_mut().enumerate().take(self.path.width()) {
                    *x = h00 * self.at(k, 1, c) + h10 * self.at(k, 2, c) + h01 * self.at(k + 1, 1, c) + h11 * self.at(k + 1, 0, c);
                }
                self.finish(v)
            }
        }
    }
}

/// a mark at a clip time (a footstep): an id the game gives meaning to
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipEvent {
    /// seconds from the clip's start, 0 ..= duration
    pub time: f64,
    pub id: u32,
}

/// how far the root went between two clip times, in the figure's frame at the earlier one: a translation on the
/// ground (y = 0) and a turn about +Y (radians, +Z toward +X).  Two in a row compose with `then`
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RootMotion {
    pub translation: Vec3,
    pub yaw: f64,
}

impl RootMotion {
    /// no motion
    pub const NONE: RootMotion = RootMotion { translation: Vec3::ZERO, yaw: 0.0 };

    /// self, then b (b's translation is in the frame self ends in)
    pub fn then(&self, b: &RootMotion) -> RootMotion {
        RootMotion { translation: self.translation + turn_y(b.translation, self.yaw), yaw: self.yaw + b.yaw }
    }

    /// times w (a share of a blend)
    pub fn weighted(&self, w: f64) -> RootMotion {
        RootMotion { translation: self.translation * w, yaw: self.yaw * w }
    }

    /// the sum (the shares of a blend)
    pub fn plus(&self, o: &RootMotion) -> RootMotion {
        RootMotion { translation: self.translation + o.translation, yaw: self.yaw + o.yaw }
    }

    /// a figure at `pos` facing `heading` (its yaw) moved by this -> (new position, new heading)
    pub fn apply(&self, pos: Vec3, heading: f64) -> (Vec3, f64) {
        (pos + turn_y(self.translation, heading), heading + self.yaw)
    }

    /// self n times in a row (by squaring: a step over a thousand rounds costs ten compositions)
    pub fn repeated(&self, mut n: u64) -> RootMotion {
        let mut out = RootMotion::NONE;
        let mut p = *self;
        while n > 0 {
            if n & 1 == 1 {
                out = out.then(&p);
            }
            p = p.then(&p);
            n >>= 1;
        }
        out
    }
}

/// at most this many rounds of a looping clip give their events in one call
pub const MAX_EVENT_ROUNDS: u64 = 1024;

/// tracks of a skeleton's bones over `duration` seconds, events, and the bone whose motion moves the figure
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    duration: f64,
    tracks: Vec<Track>,
    events: Vec<ClipEvent>,
    /// root motion: the bone, its translation and rotation track, its yaw at time 0
    root: Option<usize>,
    root_t: Option<usize>,
    root_r: Option<usize>,
    yaw0: f64,
}

impl Clip {
    /// a clip of `duration` seconds -> Err when the duration is not finite or below 0, a key lies beyond it, or two
    /// tracks move the same bone's same path
    pub fn new(name: &str, duration: f64, tracks: Vec<Track>) -> Result<Clip, Error> {
        if !(duration >= 0.0 && duration.is_finite()) {
            return Err(Error::Clip(format!("clip {name}: a duration of {duration}")));
        }
        for (i, t) in tracks.iter().enumerate() {
            t.check()?;
            if t.end() > duration {
                return Err(Error::Clip(format!("clip {name}: track {i} has a key at {} beyond the duration {duration}", t.end())));
            }
            if tracks[..i].iter().any(|o| o.bone == t.bone && o.path == t.path) {
                return Err(Error::Clip(format!("clip {name}: two tracks of bone {} {:?}", t.bone, t.path)));
            }
        }
        Ok(Clip { name: String::from(name), duration, tracks, events: Vec::new(), root: None, root_t: None, root_r: None, yaw0: 0.0 })
    }

    /// the same with these events (sorted by time, then id) -> Err when one lies outside 0 ..= duration
    pub fn with_events(mut self, mut events: Vec<ClipEvent>) -> Result<Clip, Error> {
        if let Some(e) = events.iter().find(|e| !(e.time >= 0.0 && e.time <= self.duration)) {
            return Err(Error::Clip(format!("clip {}: an event at {} outside 0 ..= {}", self.name, e.time, self.duration)));
        }
        events.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(core::cmp::Ordering::Equal).then(a.id.cmp(&b.id)));
        self.events = events;
        Ok(self)
    }

    /// the same with root motion from `bone` (a root bone of the skeleton): sampling keeps that bone over the
    /// figure's origin (its x and z 0) and at its yaw of time 0, root_motion gives what it moved instead
    pub fn with_root_motion(mut self, bone: usize) -> Clip {
        self.root = Some(bone);
        self.root_t = self.tracks.iter().position(|t| t.bone == bone && t.path == Path::Translation);
        self.root_r = self.tracks.iter().position(|t| t.bone == bone && t.path == Path::Rotation);
        self.yaw0 = self.root_r.map_or(0.0, |r| {
            let v = self.tracks[r].sample(0.0);
            yaw(Quat::new(v[0], v[1], v[2], v[3]))
        });
        self
    }

    /// seconds
    pub fn duration(&self) -> f64 {
        self.duration
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// sorted by time
    pub fn events(&self) -> &[ClipEvent] {
        &self.events
    }

    /// the bone of root motion
    pub fn root_bone(&self) -> Option<usize> {
        self.root
    }

    /// a clip time as (round, time within the round): looping, 0 <= time < duration; clamped, round 0 and the time
    /// held in 0 ..= duration
    pub fn split(&self, t: f64, wrap: Wrap) -> (f64, f64) {
        let d = self.duration;
        if !t.is_finite() {
            return (0.0, 0.0);
        }
        match wrap {
            Wrap::Loop if d > 0.0 => {
                let mut k = floor(t / d);
                let mut r = t - k * d;
                if r < 0.0 {
                    r += d;
                    k -= 1.0;
                }
                if r >= d {
                    r -= d;
                    k += 1.0;
                }
                (k, if r < 0.0 { 0.0 } else { r })
            }
            _ => (0.0, physics::math::clamp(t, 0.0, d)),
        }
    }

    /// a clip time wrapped into the clip
    pub fn local_time(&self, t: f64, wrap: Wrap) -> f64 {
        self.split(t, wrap).1
    }

    /// the pose at clip time t: the rest pose, then every track; with root motion the root bone held over the
    /// figure's origin at its yaw of time 0 (see with_root_motion).  Tracks of bones the skeleton lacks are left out
    pub fn sample(&self, sk: &Skeleton, t: f64, wrap: Wrap, out: &mut Pose) {
        out.set_rest(sk);
        let lt = self.local_time(t, wrap);
        for tr in &self.tracks {
            let Some(l) = out.local.get_mut(tr.bone) else { continue };
            let v = tr.sample(lt);
            match tr.path {
                Path::Translation => l.pos = Vec3::new(v[0], v[1], v[2]),
                Path::Rotation => l.rot = Quat::new(v[0], v[1], v[2], v[3]),
                Path::Scale => l.scale = Vec3::new(v[0], v[1], v[2]),
            }
        }
        if let Some(l) = self.root.and_then(|r| out.local.get_mut(r)) {
            l.pos.x = 0.0;
            l.pos.z = 0.0;
            if self.root_r.is_some() {
                l.rot = crate::xform::from_yaw(self.yaw0 - yaw(l.rot)).mul(l.rot).normalize();
            }
        }
    }

    /// the root's translation and yaw at a wrapped time (zero and None without tracks)
    fn root_at(&self, lt: f64) -> (Vec3, Option<f64>) {
        let p = self.root_t.map_or(Vec3::ZERO, |i| {
            let v = self.tracks[i].sample(lt);
            Vec3::new(v[0], v[1], v[2])
        });
        let y = self.root_r.map(|i| {
            let v = self.tracks[i].sample(lt);
            yaw(Quat::new(v[0], v[1], v[2], v[3]))
        });
        (p, y)
    }

    /// root motion between two wrapped times of one round (a <= b)
    fn segment(&self, a: f64, b: f64) -> RootMotion {
        let (pa, ya) = self.root_at(a);
        let (pb, yb) = self.root_at(b);
        let d = Vec3::new(pb.x - pa.x, 0.0, pb.z - pa.z);
        match (ya, yb) {
            (Some(ya), Some(yb)) => RootMotion { translation: turn_y(d, self.yaw0 - ya), yaw: wrap_angle(yb - ya) },
            _ => RootMotion { translation: d, yaw: 0.0 },
        }
    }

    /// how the root moved from clip time t0 to t1 (t0 <= t1; nothing without root motion): on the ground, in the
    /// figure's frame at t0.  Looping, a round's end does not jump back: the rounds in between are added whole
    pub fn root_motion(&self, t0: f64, t1: f64, wrap: Wrap) -> RootMotion {
        if self.root.is_none() || !(t1 > t0) || !t0.is_finite() || !t1.is_finite() {
            return RootMotion::NONE;
        }
        let d = self.duration;
        match wrap {
            Wrap::Loop if d > 0.0 => {
                let (k0, a) = self.split(t0, wrap);
                let (k1, b) = self.split(t1, wrap);
                if k1 <= k0 {
                    return self.segment(a, b);
                }
                let between = (k1 - k0 - 1.0).min(u64::MAX as f64) as u64;
                self.segment(a, d).then(&self.segment(0.0, d).repeated(between)).then(&self.segment(0.0, b))
            }
            Wrap::Loop => RootMotion::NONE,
            Wrap::Clamp => self.segment(self.local_time(t0, wrap), self.local_time(t1, wrap)),
        }
    }

    /// the events from clip time t0 (included) to t1 (not included), in order of time; clamped, an event at the end
    /// counts when t1 reaches it.  Looping: each round's events (an event at the duration counts as one at 0), at
    /// most MAX_EVENT_ROUNDS rounds.  f gets the event and its clip time (not wrapped)
    pub fn events_in(&self, t0: f64, t1: f64, wrap: Wrap, f: &mut dyn FnMut(&ClipEvent, f64)) {
        if self.events.is_empty() || !(t1 > t0) || !t0.is_finite() || !t1.is_finite() {
            return;
        }
        let d = self.duration;
        match wrap {
            Wrap::Loop if d > 0.0 => {
                let (k0, a) = self.split(t0, wrap);
                let (k1, b) = self.split(t1, wrap);
                let rounds = ((k1 - k0) as u64).min(MAX_EVENT_ROUNDS - 1);
                for r in 0..=rounds {
                    let k = k0 + r as f64;
                    let lo = if r == 0 { a } else { 0.0 };
                    let hi = if k >= k1 { b } else { d };
                    // an event at the duration is one at 0, the next round's start: those first (the list is sorted)
                    if lo <= 0.0 && 0.0 < hi {
                        for e in self.events.iter().filter(|e| e.time >= d) {
                            f(e, k * d);
                        }
                    }
                    for e in self.events.iter().filter(|e| e.time < d) {
                        if e.time >= lo && e.time < hi {
                            f(e, k * d + e.time);
                        }
                    }
                }
            }
            Wrap::Loop => {}
            Wrap::Clamp => {
                for e in &self.events {
                    let fire = if e.time < d { t0 <= e.time && e.time < t1 } else { t0 < d && d <= t1 };
                    if fire {
                        f(e, e.time);
                    }
                }
            }
        }
    }
}

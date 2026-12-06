// t_core -- the groups of lib/anim itself: placements and rotations (xform), the hierarchy, sampling, events,
// blending, blend spaces, the state machine, root motion, two-bone IK, look-at.  Each against refs.rs or a closed form.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use anim::blend::{self, Mask};
use anim::ik::{self, LookAt, TwoBone};
use anim::{BlendSpace1D, Bone, Clip, ClipEvent, Cond, Event, Interp, Machine, Path, Pose, Quat, RootMotion, Skeleton, State, Track, Transform,
           Transition, Vec3, Wrap};
use physics::math::{cos, sin, sqrt};

use crate::refs;
use crate::{Ctx, Rng};

const PI: f64 = core::f64::consts::PI;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn vclose(a: Vec3, b: Vec3, tol: f64) -> bool {
    (a - b).length() <= tol
}

fn qclose(a: Quat, b: Quat, tol: f64) -> bool {
    refs::qdist(a, b) <= tol
}

fn same(a: &Transform, b: &Transform) -> bool {
    a.pos.x.to_bits() == b.pos.x.to_bits()
        && a.pos.y.to_bits() == b.pos.y.to_bits()
        && a.pos.z.to_bits() == b.pos.z.to_bits()
        && a.rot.x.to_bits() == b.rot.x.to_bits()
        && a.rot.y.to_bits() == b.rot.y.to_bits()
        && a.rot.z.to_bits() == b.rot.z.to_bits()
        && a.rot.w.to_bits() == b.rot.w.to_bits()
        && a.scale.x.to_bits() == b.scale.x.to_bits()
        && a.scale.y.to_bits() == b.scale.y.to_bits()
        && a.scale.z.to_bits() == b.scale.z.to_bits()
}

fn rnd_transform(r: &mut Rng, uniform: bool) -> Transform {
    let s = if uniform { Vec3::splat(r.range(0.5, 2.0)) } else { Vec3::new(r.range(0.5, 2.0), r.range(0.5, 2.0), r.range(0.5, 2.0)) };
    Transform { pos: r.vec(-2.0, 2.0), rot: r.quat(), scale: s }
}

fn m4(t: &Transform) -> refs::M4 {
    refs::trs(t.pos, t.rot, t.scale)
}

// ---------------------------------------------------------------- xform

pub fn xform(c: &mut Ctx) {
    let mut r = Rng::new(1);
    for i in 0..c.n(2000) {
        // composition against the matrix product: exact with a uniform outer scale
        let a = rnd_transform(&mut r, true);
        let b = rnd_transform(&mut r, false);
        let ab = a.mul(&b);
        let d = refs::diff(&m4(&ab), &refs::mul(&m4(&a), &m4(&b)));
        c.check(d < 1e-12, || format!("case {i}: mul against the matrix product: {d:e}"));
        let p = r.vec(-3.0, 3.0);
        c.check(vclose(a.transform_point(p), refs::apply(&m4(&a), p), 1e-12), || format!("case {i}: transform_point"));
        let d = refs::diff(&refs::from_cols(&b.to_matrix()), &m4(&b));
        c.check(d < 1e-15, || format!("case {i}: to_matrix: {d:e}"));
        let back = Transform::from_matrix(&b.to_matrix());
        c.check(vclose(back.pos, b.pos, 1e-14) && qclose(back.rot, b.rot, 1e-12) && vclose(back.scale, b.scale, 1e-12), || format!("case {i}: from_matrix"));
        // slerp: the ends, the reference, the constant speed
        let (qa, qb) = (r.quat(), r.quat());
        let t = r.f();
        let s = anim::slerp(qa, qb, t);
        c.check(qclose(s, refs::slerp(qa, qb, t), 1e-12), || format!("case {i}: slerp against the turn about the relative axis"));
        let (ang, whole) = (refs::angle(qa, s), refs::angle(qa, qb));
        c.check(close(ang, t * whole, 1e-9), || format!("case {i}: slerp's angle {ang} at t {t} of {whole}"));
        c.check(qclose(anim::slerp(qa, qb, 0.0), qa, 1e-15) && qclose(anim::slerp(qa, qb, 1.0), qb, 1e-15), || format!("case {i}: slerp's ends"));
        // the shorter way: -qb gives the same
        let nb = Quat::new(-qb.x, -qb.y, -qb.z, -qb.w);
        c.check(qclose(anim::slerp(qa, nb, t), s, 1e-15), || format!("case {i}: slerp takes the shorter way"));
        // nlerp: the normalised straight blend
        let sgn = if qa.dot(qb) < 0.0 { -1.0 } else { 1.0 };
        let h = Quat::new(qa.x * (1.0 - t) + sgn * qb.x * t, qa.y * (1.0 - t) + sgn * qb.y * t, qa.z * (1.0 - t) + sgn * qb.z * t, qa.w * (1.0 - t) + sgn * qb.w * t);
        c.check(qclose(anim::nlerp(qa, qb, t), h.normalize(), 1e-15), || format!("case {i}: nlerp"));
        // yaw
        let y = r.range(-PI + 1e-9, PI);
        let pitch = r.range(-1.5, 1.5);
        let q = anim::from_yaw(y).mul(Quat::from_axis_angle(Vec3::X, pitch));
        c.check(close(anim::yaw(q), y, 1e-12), || format!("case {i}: yaw of a turn {y} and a pitch {pitch}: {}", anim::yaw(q)));
        let v = r.vec(-2.0, 2.0);
        c.check(vclose(anim::turn_y(v, y), anim::from_yaw(y).rotate(v), 1e-14) && vclose(anim::turn_y(v, y), refs::yaw_turn(v, y), 1e-14), || format!("case {i}: turn_y"));
        let w = r.range(-50.0, 50.0);
        let wa = anim::wrap_angle(w);
        let k = (w - wa) / (2.0 * PI);
        c.check(wa > -PI && wa <= PI && close(k, anim::floor(k + 0.5), 1e-9), || format!("case {i}: wrap_angle({w}) = {wa}"));
        // root motions: then is associative, repeated is n times then
        let m = |r: &mut Rng| RootMotion { translation: Vec3::new(r.range(-1.0, 1.0), 0.0, r.range(-1.0, 1.0)), yaw: r.range(-1.0, 1.0) };
        let (m1, m2, m3) = (m(&mut r), m(&mut r), m(&mut r));
        let (x, y2) = (m1.then(&m2).then(&m3), m1.then(&m2.then(&m3)));
        c.check(vclose(x.translation, y2.translation, 1e-12) && close(x.yaw, y2.yaw, 1e-12), || format!("case {i}: then is associative"));
        let n = r.below(40) as u64;
        let mut seq = RootMotion::NONE;
        for _ in 0..n {
            seq = seq.then(&m1);
        }
        let rep = m1.repeated(n);
        c.check(vclose(seq.translation, rep.translation, 1e-9) && close(seq.yaw, rep.yaw, 1e-12), || format!("case {i}: repeated({n})"));
    }
    for (x, f) in [(2.5, 2.0), (-2.5, -3.0), (-0.0, 0.0), (3.0, 3.0), (-3.0, -3.0), (1e300, 1e300), (-1e-300, -1.0), (4.5e15 + 0.5, 4.5e15), (4.6e15, 4.6e15)] {
        c.check(anim::floor(x) == f, || format!("floor({x}) = {} (expected {f})", anim::floor(x)));
    }
}

// ---------------------------------------------------------------- hierarchy

/// a random skeleton of n bones (parents earlier, random)
fn random_skeleton(r: &mut Rng, n: usize, uniform: bool) -> Skeleton {
    let bones = (0..n)
        .map(|i| {
            let parent = if i == 0 || r.below(8) == 0 { None } else { Some(r.below(i)) };
            Bone::new("b", parent, rnd_transform(r, uniform))
        })
        .collect();
    Skeleton::new(bones).expect("skeleton")
}

pub fn hierarchy(c: &mut Ctx) {
    let mut r = Rng::new(2);
    let mut model = Vec::new();
    for case in 0..c.n(400) {
        let n = 1 + r.below(40);
        let sk = random_skeleton(&mut r, n, true);
        let mut pose = sk.rest_pose();
        // a pose: uniform scales, but leaves may scale unevenly (no child sees it)
        let leaf: Vec<bool> = (0..n).map(|i| !(0..n).any(|j| sk.parent(j) == Some(i))).collect();
        for (i, l) in pose.local.iter_mut().enumerate() {
            *l = rnd_transform(&mut r, !leaf[i]);
        }
        sk.model(&pose, &mut model);
        for i in 0..n {
            // the naive product along the chain, from the root down
            let mut chain = vec![i];
            while let Some(p) = sk.parent(*chain.last().unwrap()) {
                chain.push(p);
            }
            let mut m = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
            for &b in chain.iter().rev() {
                m = refs::mul(&m, &m4(&pose.local[b]));
            }
            let scale = chain.iter().fold(1.0, |a, &b| a * pose.local[b].scale.x.max(pose.local[b].scale.y).max(pose.local[b].scale.z));
            let d = refs::diff(&m4(&model[i]), &m);
            c.check(d < 1e-11 * scale.max(1.0) * chain.len() as f64, || format!("case {case} bone {i} (depth {}): {d:e}", chain.len()));
        }
        // model_from after a change of one bone equals a full model
        if n > 1 {
            let k = r.below(n);
            pose.local[k] = rnd_transform(&mut r, !leaf[k]);
            let mut part = model.clone();
            sk.model_from(&pose, k, &mut part);
            sk.model(&pose, &mut model);
            c.check(part.iter().zip(model.iter()).all(|(a, b)| same(a, b)), || format!("case {case}: model_from({k})"));
        }
        // is_ancestor against the walk
        for _ in 0..8 {
            let (a, b) = (r.below(n), r.below(n));
            let mut at = Some(b);
            let mut brute = false;
            while let Some(i) = at {
                brute |= i == a;
                at = sk.parent(i);
            }
            c.check(sk.is_ancestor(a, b) == brute, || format!("case {case}: is_ancestor({a}, {b})"));
        }
        // a pose shorter than the skeleton: the rest for the others
        let mut short = pose.clone();
        short.local.truncate(n / 2);
        sk.model(&short, &mut model);
        let mut full = pose.clone();
        for i in n / 2..n {
            full.local[i] = sk.bones()[i].rest;
        }
        let mut model2 = Vec::new();
        sk.model(&full, &mut model2);
        c.check(model.iter().zip(model2.iter()).all(|(a, b)| same(a, b)), || format!("case {case}: a short pose"));
    }
    // refused skeletons
    let t = Transform::IDENTITY;
    let bad: [(&str, Vec<Bone>); 4] = [
        ("a parent after the bone", vec![Bone::new("a", None, t), Bone::new("b", Some(2), t), Bone::new("c", None, t)]),
        ("its own parent", vec![Bone::new("a", Some(0), t)]),
        ("NaN", vec![Bone::new("a", None, Transform::at(Vec3::new(f64::NAN, 0.0, 0.0)))]),
        ("a rotation of length 2", vec![Bone::new("a", None, Transform::new(Vec3::ZERO, Quat::new(0.0, 0.0, 0.0, 2.0)))]),
    ];
    for (what, b) in bad {
        c.check(matches!(Skeleton::new(b), Err(anim::Error::Skeleton(_))), || format!("refused: {what}"));
    }
    c.check(Skeleton::new(vec![Bone::new("x", None, t); anim::MAX_BONES + 1]).is_err(), || format!("refused: too many bones"));
    c.check(Skeleton::new(vec![Bone::new("x", None, t); anim::MAX_BONES]).is_ok(), || format!("MAX_BONES bones"));
}

// ---------------------------------------------------------------- sample

fn v3(a: [f64; 4]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn q4(a: [f64; 4]) -> Quat {
    Quat::new(a[0], a[1], a[2], a[3])
}

/// n increasing key times from 0
fn key_times(r: &mut Rng, n: usize) -> Vec<f64> {
    let mut t = 0.0;
    let mut v = Vec::with_capacity(n);
    for k in 0..n {
        if k > 0 {
            t += r.range(0.05, 0.7);
        }
        v.push(t);
    }
    v
}

pub fn sample(c: &mut Ctx) {
    let mut r = Rng::new(3);
    for case in 0..c.n(300) {
        let n = 2 + r.below(10);
        let times = key_times(&mut r, n);
        let vals: Vec<Vec3> = (0..n).map(|_| r.vec(-5.0, 5.0)).collect();
        let keys: Vec<(f64, Vec3)> = times.iter().copied().zip(vals.iter().copied()).collect();
        let lin = Track::vec3(0, Path::Translation, Interp::Linear, &keys).unwrap();
        let step = Track::vec3(0, Path::Translation, Interp::Step, &keys).unwrap();
        // at the keys: the key's value, bit for bit
        for k in 0..n {
            c.check(v3(lin.sample(times[k])) == vals[k] && v3(step.sample(times[k])) == vals[k], || format!("case {case}: key {k}"));
        }
        for _ in 0..10 {
            let k = r.below(n - 1);
            let s = r.f();
            let t = times[k] + (times[k + 1] - times[k]) * s;
            let s = (t - times[k]) / (times[k + 1] - times[k]);
            let want = vals[k] + (vals[k + 1] - vals[k]) * s;
            c.check(vclose(v3(lin.sample(t)), want, 1e-12), || format!("case {case}: linear between {k} and {}", k + 1));
            let st = if t >= times[k + 1] { vals[k + 1] } else { vals[k] };
            c.check(v3(step.sample(t)) == st, || format!("case {case}: step at {t}"));
        }
        // before and after
        c.check(v3(lin.sample(-1.0)) == vals[0] && v3(lin.sample(times[n - 1] + 1.0)) == vals[n - 1], || format!("case {case}: outside"));
        c.check(v3(lin.sample(f64::NAN)) == vals[0], || format!("case {case}: NaN gives the first key"));
        // linear rotations about one axis: the angle straight between the keys (closed form)
        let axis = r.dir();
        let angles: Vec<f64> = {
            let mut a = r.range(-3.0, 3.0);
            (0..n).map(|_| {
                a += r.range(-2.5, 2.5);
                a
            })
            .collect()
        };
        let rkeys: Vec<(f64, Quat)> = times.iter().zip(angles.iter()).map(|(&t, &a)| (t, Quat::from_axis_angle(axis, a))).collect();
        let rot = Track::rotation(1, Interp::Linear, &rkeys).unwrap();
        for _ in 0..10 {
            let k = r.below(n - 1);
            let t = times[k] + (times[k + 1] - times[k]) * r.f();
            let s = (t - times[k]) / (times[k + 1] - times[k]);
            let want = Quat::from_axis_angle(axis, angles[k] + (angles[k + 1] - angles[k]) * s);
            c.check(qclose(q4(rot.sample(t)), want, 1e-12), || format!("case {case}: a linear rotation about one axis at {t}"));
        }
        // linear rotations, any: the reference slerp
        let rk: Vec<(f64, Quat)> = times.iter().map(|&t| (t, r.quat())).collect();
        let any = Track::rotation(1, Interp::Linear, &rk).unwrap();
        for _ in 0..10 {
            let k = r.below(n - 1);
            let t = times[k] + (times[k + 1] - times[k]) * r.f();
            let s = (t - times[k]) / (times[k + 1] - times[k]);
            c.check(qclose(q4(any.sample(t)), refs::slerp(rk[k].1, rk[k + 1].1, s), 1e-11), || format!("case {case}: slerp keys at {t}"));
        }
        // cubic: a cubic polynomial with its derivative as tangents is reproduced exactly (closed form)
        let co: [Vec3; 4] = [r.vec(-2.0, 2.0), r.vec(-2.0, 2.0), r.vec(-1.0, 1.0), r.vec(-0.5, 0.5)];
        let p = |t: f64| co[0] + co[1] * t + co[2] * (t * t) + co[3] * (t * t * t);
        let dp = |t: f64| co[1] + co[2] * (2.0 * t) + co[3] * (3.0 * t * t);
        let ck: Vec<(f64, Vec3, Vec3, Vec3)> = times.iter().map(|&t| (t, dp(t), p(t), dp(t))).collect();
        let cub = Track::cubic3(2, Path::Scale, &ck).unwrap();
        for _ in 0..10 {
            let t = r.range(0.0, times[n - 1]);
            c.check(vclose(v3(cub.sample(t)), p(t), 1e-10 * (1.0 + p(t).length())), || format!("case {case}: a cubic polynomial at {t}"));
        }
        // cubic with any tangents: the Bezier form
        let ak: Vec<(f64, Vec3, Vec3, Vec3)> = times.iter().map(|&t| (t, r.vec(-3.0, 3.0), r.vec(-3.0, 3.0), r.vec(-3.0, 3.0))).collect();
        let any3 = Track::cubic3(2, Path::Translation, &ak).unwrap();
        for _ in 0..10 {
            let k = r.below(n - 1);
            let td = times[k + 1] - times[k];
            let t = times[k] + td * r.f();
            let s = (t - times[k]) / td;
            let got = v3(any3.sample(t));
            let (a, b) = (&ak[k], &ak[k + 1]);
            let want = Vec3::new(
                refs::hermite(a.2.x, a.3.x, b.2.x, b.1.x, td, s),
                refs::hermite(a.2.y, a.3.y, b.2.y, b.1.y, td, s),
                refs::hermite(a.2.z, a.3.z, b.2.z, b.1.z, td, s),
            );
            c.check(vclose(got, want, 1e-11), || format!("case {case}: cubic at {t}: {got:?} against {want:?}"));
        }
        for (k, key) in ak.iter().enumerate() {
            c.check(v3(any3.sample(times[k])) == key.2, || format!("case {case}: a cubic key {k}"));
        }
        // cubic rotations: the Bezier form per component, normalised
        let qk: Vec<(f64, Quat, Quat, Quat)> = times.iter().map(|&t| (t, r.quat(), r.quat(), r.quat())).collect();
        let cq = Track::cubic_rotation(3, &qk).unwrap();
        for _ in 0..5 {
            let k = r.below(n - 1);
            let td = times[k + 1] - times[k];
            let t = times[k] + td * r.f();
            let s = (t - times[k]) / td;
            let (a, b) = (&qk[k], &qk[k + 1]);
            let h = |f: fn(&Quat) -> f64| refs::hermite(f(&a.2), f(&a.3), f(&b.2), f(&b.1), td, s);
            let want = Quat::new(h(|q| q.x), h(|q| q.y), h(|q| q.z), h(|q| q.w)).normalize();
            c.check(qclose(q4(cq.sample(t)), want, 1e-11), || format!("case {case}: a cubic rotation at {t}"));
        }
        // a clip: looping and clamped times
        let d = times[n - 1];
        let clip = Clip::new("c", d, vec![lin.clone(), rot.clone()]).unwrap();
        let sk = Skeleton::new(vec![Bone::new("a", None, Transform::IDENTITY), Bone::new("b", Some(0), Transform::at(Vec3::Y))]).unwrap();
        let (mut p1, mut p2) = (sk.rest_pose(), sk.rest_pose());
        for _ in 0..6 {
            let tau = r.range(0.0, d);
            let k = r.below(6) as f64 - 2.0;
            clip.sample(&sk, k * d + tau, Wrap::Loop, &mut p1);
            clip.sample(&sk, tau, Wrap::Loop, &mut p2);
            c.check(vclose(p1.local[0].pos, p2.local[0].pos, 1e-9) && qclose(p1.local[1].rot, p2.local[1].rot, 1e-9), || format!("case {case}: loop {k} at {tau}"));
        }
        clip.sample(&sk, d, Wrap::Loop, &mut p1);
        c.check(p1.local[0].pos == vals[0], || format!("case {case}: looping, the duration is the start"));
        clip.sample(&sk, 2.0 * d, Wrap::Loop, &mut p1);
        c.check(p1.local[0].pos == vals[0], || format!("case {case}: looping, two durations are the start"));
        clip.sample(&sk, d * (1.0 - 1e-12), Wrap::Loop, &mut p1);
        c.check(vclose(p1.local[0].pos, vals[n - 1], 1e-9), || format!("case {case}: looping, just before the end"));
        clip.sample(&sk, d + 5.0, Wrap::Clamp, &mut p1);
        c.check(p1.local[0].pos == vals[n - 1], || format!("case {case}: clamped after the end"));
        clip.sample(&sk, -5.0, Wrap::Clamp, &mut p1);
        c.check(p1.local[0].pos == vals[0], || format!("case {case}: clamped before the start"));
        c.check(p1.local[1].pos == Vec3::Y && p1.local[0].rot == Quat::IDENTITY, || format!("case {case}: what no track moves stays at rest"));
        let (k, l) = clip.split(-0.25 * d, Wrap::Loop);
        c.check(k == -1.0 && close(l, 0.75 * d, 1e-12), || format!("case {case}: split of a negative time: {k} {l}"));
    }
    // refused tracks and clips
    let ok = |t: Vec<f64>, v: Vec<f64>| Track::new(0, Path::Translation, Interp::Linear, t, v);
    c.check(ok(vec![0.0, 0.0], vec![0.0; 6]).is_err(), || format!("refused: equal key times"));
    c.check(ok(vec![-1.0, 0.0], vec![0.0; 6]).is_err(), || format!("refused: a negative key time"));
    c.check(ok(vec![0.0, f64::NAN], vec![0.0; 6]).is_err(), || format!("refused: NaN key time"));
    c.check(ok(vec![0.0, 1.0], vec![0.0; 5]).is_err(), || format!("refused: five numbers for two keys"));
    c.check(ok(vec![0.0, 1.0], vec![0.0, 0.0, 0.0, 0.0, 0.0, f64::INFINITY]).is_err(), || format!("refused: an infinite value"));
    c.check(ok(vec![], vec![]).is_err(), || format!("refused: no keys"));
    c.check(Track::new(0, Path::Rotation, Interp::Cubic, vec![0.0], vec![0.0; 4]).is_err(), || format!("refused: a cubic rotation with one value"));
    let tr = ok(vec![0.0, 2.0], vec![0.0; 6]).unwrap();
    c.check(Clip::new("x", 1.0, vec![tr.clone()]).is_err(), || format!("refused: a key beyond the duration"));
    c.check(Clip::new("x", 2.0, vec![tr.clone(), tr.clone()]).is_err(), || format!("refused: two tracks of one bone and path"));
    c.check(Clip::new("x", -1.0, vec![]).is_err() && Clip::new("x", f64::NAN, vec![]).is_err(), || format!("refused: a negative or NaN duration"));
    c.check(Clip::new("x", 2.0, vec![tr]).unwrap().with_events(vec![ClipEvent { time: 3.0, id: 0 }]).is_err(), || format!("refused: an event after the end"));
}

// ---------------------------------------------------------------- events

pub fn events(c: &mut Ctx) {
    let mut r = Rng::new(4);
    for case in 0..c.n(300) {
        let d = r.range(0.3, 2.0);
        let mut ev: Vec<ClipEvent> = (0..1 + r.below(5)).map(|k| ClipEvent { time: r.range(0.0, d), id: k as u32 }).collect();
        if r.below(4) == 0 {
            ev.push(ClipEvent { time: 0.0, id: 90 });
        }
        if r.below(4) == 0 {
            ev.push(ClipEvent { time: d, id: 91 });
        }
        let tr = Track::vec3(0, Path::Translation, Interp::Linear, &[(0.0, Vec3::ZERO), (d, Vec3::X)]).unwrap();
        let clip = Clip::new("e", d, vec![tr]).unwrap().with_events(ev.clone()).unwrap();
        // looping over random steps: each event once per round (brute force over the rounds)
        let total = r.range(0.0, 6.0 * d);
        let mut t = 0.0;
        let mut got: Vec<(u32, f64)> = Vec::new();
        while t < total {
            let dt = if r.below(10) == 0 { r.range(0.0, 3.0 * d) } else { r.range(0.0, 0.05) };
            let t1 = (t + dt).min(total);
            clip.events_in(t, t1, Wrap::Loop, &mut |e, at| got.push((e.id, at)));
            t = t1;
        }
        let mut want: Vec<(u32, f64)> = Vec::new();
        for k in 0..8 {
            for e in &ev {
                let et = if e.time >= d { 0.0 } else { e.time };
                let at = k as f64 * d + et;
                if at < total {
                    want.push((e.id, at));
                }
            }
        }
        let key = |v: &mut Vec<(u32, f64)>| v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap().then(a.0.cmp(&b.0)));
        let mut g2 = got.clone();
        key(&mut g2);
        key(&mut want);
        let same_set = g2.len() == want.len() && g2.iter().zip(want.iter()).all(|(a, b)| a.0 == b.0 && close(a.1, b.1, 1e-9));
        c.check(same_set, || format!("case {case}: looping: {} events, {} expected", got.len(), want.len()));
        c.check(got.windows(2).all(|p| p[1].1 >= p[0].1 - 1e-12), || format!("case {case}: events out of order"));
        // clamped: each event once, the one at the end too
        let mut got = Vec::new();
        let mut t = 0.0;
        while t < 2.0 * d {
            let t1 = t + r.range(0.0, 0.2);
            clip.events_in(t, t1, Wrap::Clamp, &mut |e, _| got.push(e.id));
            t = t1;
        }
        got.sort();
        let mut want: Vec<u32> = ev.iter().map(|e| e.id).collect();
        want.sort();
        c.check(got == want, || format!("case {case}: clamped: {got:?} against {want:?}"));
        // one call over five rounds
        let mut n = 0;
        clip.events_in(0.0, 5.0 * d, Wrap::Loop, &mut |_, _| n += 1);
        c.check(n == 5 * ev.len(), || format!("case {case}: five rounds in one call: {n}"));
    }
}

// ---------------------------------------------------------------- blend

fn rnd_pose(r: &mut Rng, n: usize) -> Pose {
    Pose { local: (0..n).map(|_| rnd_transform(r, false)).collect() }
}

pub fn blend(c: &mut Ctx) {
    let mut r = Rng::new(5);
    let mut out = Pose::default();
    for case in 0..c.n(400) {
        let n = 1 + r.below(20);
        let (a, b, x) = (rnd_pose(&mut r, n), rnd_pose(&mut r, n), rnd_pose(&mut r, n));
        let w = r.f();
        blend::blend(&a, &b, w, &mut out);
        for i in 0..n {
            let (p, q) = (&a.local[i], &b.local[i]);
            let pos = p.pos * (1.0 - w) + q.pos * w;
            let sg = if p.rot.dot(q.rot) < 0.0 { -1.0 } else { 1.0 };
            let rot = Quat::new(p.rot.x * (1.0 - w) + sg * q.rot.x * w, p.rot.y * (1.0 - w) + sg * q.rot.y * w, p.rot.z * (1.0 - w) + sg * q.rot.z * w, p.rot.w * (1.0 - w) + sg * q.rot.w * w)
                .normalize();
            let sc = p.scale * (1.0 - w) + q.scale * w;
            let o = &out.local[i];
            c.check(vclose(o.pos, pos, 1e-14) && qclose(o.rot, rot, 1e-14) && vclose(o.scale, sc, 1e-14), || format!("case {case} bone {i}: blend at {w}"));
        }
        blend::blend(&a, &b, 0.0, &mut out);
        c.check(out.local.iter().zip(a.local.iter()).all(|(o, p)| o.pos == p.pos && o.scale == p.scale && qclose(o.rot, p.rot, 1e-15)), || format!("case {case}: weight 0"));
        blend::blend(&a, &b, 1.0, &mut out);
        c.check(out.local.iter().zip(b.local.iter()).all(|(o, p)| o.pos == p.pos && o.scale == p.scale && qclose(o.rot, p.rot, 1e-15)), || format!("case {case}: weight 1"));
        // many by weights
        let ws = [r.range(0.1, 2.0), r.range(0.1, 2.0), r.range(0.1, 2.0)];
        blend::blend_weighted(&[(&a, ws[0]), (&b, ws[1]), (&x, ws[2])], &mut out);
        let tot = ws[0] + ws[1] + ws[2];
        for i in 0..n {
            let ps = [&a.local[i], &b.local[i], &x.local[i]];
            let pos = (ps[0].pos * ws[0] + ps[1].pos * ws[1] + ps[2].pos * ws[2]) / tot;
            let mut q = [0.0f64; 4];
            for k in 0..3 {
                let s = if ps[0].rot.dot(ps[k].rot) < 0.0 { -ws[k] } else { ws[k] };
                q[0] += ps[k].rot.x * s;
                q[1] += ps[k].rot.y * s;
                q[2] += ps[k].rot.z * s;
                q[3] += ps[k].rot.w * s;
            }
            let rot = Quat::new(q[0], q[1], q[2], q[3]).normalize();
            c.check(vclose(out.local[i].pos, pos, 1e-12) && qclose(out.local[i].rot, rot, 1e-12), || format!("case {case} bone {i}: three weights"));
        }
        // two weights are blend, bit for bit
        let mut o2 = Pose::default();
        blend::blend_weighted(&[(&a, 1.0 - w), (&b, w)], &mut o2);
        blend::blend(&a, &b, w, &mut out);
        c.check(o2.local.iter().zip(out.local.iter()).all(|(p, q)| same(p, q)), || format!("case {case}: two weights against blend"));
        // a mask: bones outside keep theirs bit for bit
        let sk = random_skeleton(&mut r, n, true);
        let bone = r.below(n);
        let mask = Mask::subtree(&sk, bone);
        for i in 0..n {
            c.check((mask.get(i) == 1.0) == sk.is_ancestor(bone, i), || format!("case {case}: subtree mask bone {i}"));
        }
        let mut m = a.clone();
        blend::blend_masked(&mut m, &b, w, &mask);
        for i in 0..n {
            let ok = if mask.get(i) == 0.0 { same(&m.local[i], &a.local[i]) } else { same(&m.local[i], &a.local[i].lerp(&b.local[i], w)) };
            c.check(ok, || format!("case {case} bone {i}: masked blend"));
        }
        // additive: the delta of a pose to a reference, added back at 1, gives the pose; at w the hand computation
        let mut delta = Pose::default();
        blend::additive_delta(&b, &a, &mut delta);
        let mut back = a.clone();
        blend::add_layer(&mut back, &delta, 1.0, None);
        for i in 0..n {
            c.check(vclose(back.local[i].pos, b.local[i].pos, 1e-12) && qclose(back.local[i].rot, b.local[i].rot, 1e-12) && vclose(back.local[i].scale, b.local[i].scale, 1e-12), || {
                format!("case {case} bone {i}: additive at 1 gives the pose back")
            });
        }
        let mut base = x.clone();
        blend::add_layer(&mut base, &delta, w, Some(&mask));
        for i in 0..n {
            let k = w * mask.get(i);
            let (l, d) = (&x.local[i], &delta.local[i]);
            let want = if k == 0.0 {
                *l
            } else {
                // d's rotation by k: the turn about its axis by k times its angle (nlerp from the identity is not that:
                // compare against nlerp written out)
                let dq = if d.rot.w < 0.0 { Quat::new(-d.rot.x, -d.rot.y, -d.rot.z, -d.rot.w) } else { d.rot };
                let part = Quat::new(dq.x * k, dq.y * k, dq.z * k, (1.0 - k) + dq.w * k).normalize();
                Transform {
                    pos: l.pos + d.pos * k,
                    rot: l.rot.mul(part).normalize(),
                    scale: Vec3::new(l.scale.x * (1.0 + k * (d.scale.x - 1.0)), l.scale.y * (1.0 + k * (d.scale.y - 1.0)), l.scale.z * (1.0 + k * (d.scale.z - 1.0))),
                }
            };
            c.check(vclose(base.local[i].pos, want.pos, 1e-12) && qclose(base.local[i].rot, want.rot, 1e-12) && vclose(base.local[i].scale, want.scale, 1e-12), || {
                format!("case {case} bone {i}: additive at {k}")
            });
        }
    }
}

// ---------------------------------------------------------------- space

pub fn space(c: &mut Ctx) {
    let s = BlendSpace1D::new(vec![(0.0, 7), (1.4, 8), (4.0, 9)]).unwrap();
    let cases: [(f64, (usize, usize, f64)); 8] = [
        (-1.0, (0, 0, 0.0)),
        (0.0, (0, 0, 0.0)),
        (0.7, (0, 1, 0.5)),
        (1.4, (1, 2, 0.0)),
        (2.7, (1, 2, 0.5)),
        (4.0, (2, 2, 0.0)),
        (9.0, (2, 2, 0.0)),
        (f64::NAN, (0, 0, 0.0)),
    ];
    for (x, want) in cases {
        let got = s.weights(x);
        c.check(got.0 == want.0 && got.1 == want.1 && close(got.2, want.2, 1e-15), || format!("weights({x}) = {got:?}, expected {want:?}"));
    }
    c.check(s.clip(1) == 8, || format!("clip of point 1"));
    let mut r = Rng::new(6);
    for _ in 0..c.n(1000) {
        let x = r.range(0.0, 4.0);
        let (a, b, w) = s.weights(x);
        let back = s.points()[a].0 * (1.0 - w) + s.points()[b].0 * w;
        c.check(b == a + 1 && (0.0..1.0).contains(&w) && close(back, x, 1e-12), || format!("weights({x}) = {a} {b} {w}"));
    }
    for bad in [vec![], vec![(1.0, 0), (1.0, 1)], vec![(2.0, 0), (1.0, 1)], vec![(f64::NAN, 0)]] {
        c.check(BlendSpace1D::new(bad.clone()).is_err(), || format!("refused: {bad:?}"));
    }
}

// ---------------------------------------------------------------- machine

/// a clip that holds bone 0 at x = value (two keys), with an event at `ev` and a duration
fn hold(name: &str, x: f64, d: f64, ev: Option<f64>) -> Clip {
    let tr = Track::vec3(0, Path::Translation, Interp::Linear, &[(0.0, Vec3::new(x, 0.0, 0.0)), (d, Vec3::new(x, 0.0, 0.0))]).unwrap();
    let c = Clip::new(name, d, vec![tr]).unwrap();
    match ev {
        Some(t) => c.with_events(vec![ClipEvent { time: t, id: 7 }]).unwrap(),
        None => c,
    }
}

pub fn machine(c: &mut Ctx) {
    let sk = Skeleton::new(vec![Bone::new("a", None, Transform::IDENTITY)]).unwrap();
    let clips = vec![hold("A", 1.0, 1.0, None), hold("B", 2.0, 0.5, Some(0.25)), hold("C", 3.0, 0.5, None), hold("D", 5.0, 1.0, None)];
    // A -(p0 > 0.5, 0.25 s)-> B -(ended, 0.1 s)-> C; any -(p1 set, 0.2 s)-> D; D -(after 0.3 s, 0)-> A
    let m = Machine::new(
        vec![State::clip("A", 0, Wrap::Loop, 1.0), State::clip("B", 1, Wrap::Clamp, 2.0), State::clip("C", 2, Wrap::Loop, 1.0), State::clip("D", 3, Wrap::Loop, 1.0)],
        vec![
            Transition::new(Some(0), 1, &[Cond::Above(0, 0.5)], 0.25),
            Transition::new(Some(1), 2, &[Cond::Ended], 0.1),
            Transition::new(None, 3, &[Cond::Set(1)], 0.2),
            Transition::new(Some(3), 0, &[Cond::After(0.3)], 0.0),
        ],
        0,
        2,
    )
    .unwrap();
    // (a step of 1/64 s: every time below is a sum of exact binary fractions)
    let dt = 1.0 / 64.0;
    let mut rt = m.runtime(&sk);
    let mut ev = Vec::new();
    let mut pose = sk.rest_pose();
    let mut params = vec![0.0, 0.0];
    // ten steps in A
    for _ in 0..10 {
        m.step(&mut rt, &sk, &clips, &params, dt, &mut ev);
    }
    m.pose(&mut rt, &sk, &clips, &mut pose);
    c.check(rt.state() == 0 && rt.fading().is_none() && pose.local[0].pos.x == 1.0 && ev.is_empty(), || format!("A after ten steps"));
    // the condition holds: the transition fires in this step; the fade's weight is k dt / 0.25 after k steps
    params[0] = 1.0;
    let mut entered_b = None;
    let mut fired_at = None;
    let mut fade_ok = true;
    for k in 1..=40 {
        ev.clear();
        m.step(&mut rt, &sk, &clips, &params, dt, &mut ev);
        m.pose(&mut rt, &sk, &clips, &mut pose);
        if k == 1 {
            c.check(ev.first() == Some(&Event::Enter { state: 1, from: 0 }) && rt.state() == 1, || format!("the transition A -> B in the step its condition holds: {ev:?}"));
        }
        if rt.state() == 1 {
            entered_b.get_or_insert(k);
            let want = (k as f64 * dt / 0.25).min(1.0);
            let w = rt.fading().unwrap_or(1.0);
            let x = pose.local[0].pos.x;
            if !(close(w, want, 1e-12) && close(x, 1.0 + want, 1e-12)) {
                fade_ok = false;
            }
            if ev.iter().any(|e| matches!(e, Event::Clip { state: 1, id: 7, .. })) {
                fired_at.get_or_insert(k);
            }
        }
        if rt.state() == 2 {
            break;
        }
    }
    c.check(fade_ok, || format!("the fade A -> B: weight k dt / 0.25, the pose 1 + weight"));
    // B plays at speed 2: step k covers clip times [(k - 1) / 32, k / 32), its event at 0.25 falls into step 9; its end
    // (0.5) is reached after 16 steps, C follows in step 17
    c.check(fired_at == Some(9), || format!("B's event at clip time 0.25 (speed 2): step {fired_at:?}, expected 9"));
    c.check(rt.state() == 2, || format!("B -> C when B ended: state {}", rt.state()));
    // then the any-state transition to D, and D back to A after 0.3 s without a fade
    params[1] = 1.0;
    ev.clear();
    m.step(&mut rt, &sk, &clips, &params, dt, &mut ev);
    c.check(rt.state() == 3 && ev.contains(&Event::Enter { state: 3, from: 2 }), || format!("any -> D: {ev:?}"));
    params[1] = 0.0;
    let mut steps = 0;
    while rt.state() == 3 && steps < 100 {
        m.step(&mut rt, &sk, &clips, &params, dt, &mut ev);
        steps += 1;
    }
    // After(0.3) holds once elapsed >= 0.3: k / 64 >= 0.3 in the 20th step after the one D was entered in (which counted
    // the first 1/64)
    c.check(rt.state() == 0 && steps == 20, || format!("D -> A after 0.3 s: {steps} steps"));
    m.pose(&mut rt, &sk, &clips, &mut pose);
    c.check(rt.fading().is_none() && pose.local[0].pos.x == 1.0, || format!("a transition of duration 0 cuts"));

    // an interrupted fade starts from the pose of that moment: no jump
    let mut rt = m.runtime(&sk);
    let mut params = vec![1.0, 0.0];
    let mut last = 1.0;
    let mut jump: f64 = 0.0;
    for k in 0..24 {
        if k == 6 {
            params[1] = 1.0;
        }
        ev.clear();
        m.step(&mut rt, &sk, &clips, &params, dt, &mut ev);
        m.pose(&mut rt, &sk, &clips, &mut pose);
        let x = pose.local[0].pos.x;
        jump = jump.max((x - last).abs());
        last = x;
    }
    // A (1) -> B (2) over 0.25 s, interrupted after 6 steps toward D (5) over 0.2 s: at most (5 - 1.375) / 12.8 per step
    c.check(jump < 0.31 && close(last, 5.0, 1e-12), || format!("interrupted fade: largest step {jump}, end {last}"));

    // a blend space: two clips of 1 s and 0.5 s at weight 0.5 share a cycle of 0.75 s
    let space = BlendSpace1D::new(vec![(1.0, 0), (3.0, 1)]).unwrap();
    let m2 = Machine::new(vec![State::blend("move", space, 0), State::clip("A", 0, Wrap::Loop, 1.0)], vec![Transition::new(Some(0), 1, &[Cond::Ended], 0.0)], 0, 1).unwrap();
    let mut rt = m2.runtime(&sk);
    let p = [2.0];
    // 0.75 s are 48 steps: still in the blend space after 47, in A after 49 (the 48th lands on 1 up to rounding)
    for k in 0..47 {
        m2.step(&mut rt, &sk, &clips, &p, dt, &mut ev);
        if k == 20 {
            m2.pose(&mut rt, &sk, &clips, &mut pose);
            c.check(close(pose.local[0].pos.x, 1.5, 1e-12), || format!("the blend space's pose at weight 0.5: {}", pose.local[0].pos.x));
            c.check(close(rt.time(), 21.0 * dt / 0.75, 1e-12), || format!("its phase after 21 steps: {}", rt.time()));
        }
    }
    c.check(rt.state() == 0, || format!("not ended before its cycle"));
    m2.step(&mut rt, &sk, &clips, &p, dt, &mut ev);
    m2.step(&mut rt, &sk, &clips, &p, dt, &mut ev);
    c.check(rt.state() == 1, || format!("Ended after the cycle of 0.75 s"));
    // below the first value it plays slower: at 0.5 (first value 1) a cycle of 1 s takes 2 s
    let mut rt = m2.runtime(&sk);
    for _ in 0..64 {
        m2.step(&mut rt, &sk, &clips, &[0.5], dt, &mut ev);
    }
    c.check(close(rt.time(), 0.5, 1e-12), || format!("half the rate below the first value: phase {}", rt.time()));

    // refused machines
    let st = || vec![State::clip("A", 0, Wrap::Loop, 1.0)];
    c.check(Machine::new(st(), vec![], 1, 0).is_err(), || format!("refused: a start that is not there"));
    c.check(Machine::new(st(), vec![Transition::new(None, 3, &[], 0.1)], 0, 0).is_err(), || format!("refused: a transition to nowhere"));
    c.check(Machine::new(st(), vec![Transition::new(None, 0, &[Cond::Set(2)], 0.1)], 0, 1).is_err(), || format!("refused: a parameter beyond"));
    c.check(Machine::new(st(), vec![Transition::new(None, 0, &[], -1.0)], 0, 0).is_err(), || format!("refused: a negative fade"));
    c.check(Machine::new(vec![State::clip("A", 0, Wrap::Loop, f64::NAN)], vec![], 0, 0).is_err(), || format!("refused: a NaN speed"));
}

// ---------------------------------------------------------------- root

pub fn root(c: &mut Ctx) {
    let mut r = Rng::new(7);
    let sk = Skeleton::new(vec![Bone::new("root", None, Transform::IDENTITY), Bone::new("hips", Some(0), Transform::at(Vec3::Y))]).unwrap();
    for case in 0..c.n(200) {
        // straight: D metres along a direction per round, linear keys: after time t, D t / T (closed form)
        let t_round = r.range(0.4, 1.5);
        let dir = Vec3::new(r.range(-1.0, 1.0), 0.0, r.range(-1.0, 1.0));
        let tr = Track::vec3(0, Path::Translation, Interp::Linear, &[(0.0, Vec3::new(0.3, 0.1, -0.2)), (t_round, Vec3::new(0.3, 0.1, -0.2) + dir)]).unwrap();
        let clip = Clip::new("walk", t_round, vec![tr]).unwrap().with_root_motion(0);
        let total = r.range(0.0, 7.0 * t_round);
        let (mut t, mut pos, mut heading) = (0.0, Vec3::ZERO, 0.0);
        while t < total {
            let dt = if r.below(20) == 0 { r.range(0.0, 2.0 * t_round) } else { r.range(0.0, 0.03) };
            let t1 = (t + dt).min(total);
            (pos, heading) = clip.root_motion(t, t1, Wrap::Loop).apply(pos, heading);
            t = t1;
        }
        let want = dir * (total / t_round);
        c.check(vclose(pos, want, 1e-9) && heading == 0.0, || format!("case {case}: straight over {total} s: {pos:?} against {want:?}"));
        let one = clip.root_motion(0.0, total, Wrap::Loop);
        c.check(vclose(one.translation, want, 1e-9), || format!("case {case}: one call over {total} s"));
        // clamped: it stops at the end
        let cl = clip.root_motion(0.0, total + t_round, Wrap::Clamp);
        c.check(vclose(cl.translation, dir, 1e-12), || format!("case {case}: clamped, one round"));
        // the pose keeps the root over the origin
        let mut pose = sk.rest_pose();
        clip.sample(&sk, r.range(0.0, 3.0), Wrap::Loop, &mut pose);
        c.check(pose.local[0].pos.x == 0.0 && pose.local[0].pos.z == 0.0 && close(pose.local[0].pos.y, 0.1, 1e-15), || format!("case {case}: the root held over the origin"));

        // a curve: the root on a circle of radius R, turning with it (yaw = w t + yaw0); keys every few degrees.  The
        // figure moved by the root motion from (p(0), 0) stands at p(t) facing yaw(t) - yaw0 (in one round)
        let rad = r.range(0.5, 3.0);
        let yaw0 = r.range(-1.0, 1.0);
        let turn = r.range(0.5, 2.5) * if r.below(2) == 0 { 1.0 } else { -1.0 };
        let n = 60;
        let td = r.range(0.5, 2.0);
        let mut pk = Vec::new();
        let mut qk = Vec::new();
        for k in 0..=n {
            let tk = if k == n { td } else { td * k as f64 / n as f64 };
            let a = turn * tk / td;
            // forward along +Z turned by the heading yaw0 + a: the circle's tangent
            let centre_dir = refs::yaw_turn(Vec3::X, yaw0);
            let p = refs::yaw_turn(Vec3::new(0.0, 0.0, 0.0) - centre_dir * rad, a) + centre_dir * rad;
            pk.push((tk, Vec3::new(p.x, 0.9, p.z)));
            qk.push((tk, anim::from_yaw(yaw0 + a).mul(Quat::from_axis_angle(Vec3::X, 0.1))));
        }
        let tp = Track::vec3(0, Path::Translation, Interp::Linear, &pk).unwrap();
        let tq = Track::rotation(0, Interp::Linear, &qk).unwrap();
        let curve = Clip::new("curve", td, vec![tp.clone(), tq.clone()]).unwrap().with_root_motion(0);
        let p0 = v3(tp.sample(0.0));
        let (mut pos, mut heading) = (Vec3::new(p0.x, 0.0, p0.z), 0.0);
        let mut t = 0.0;
        let stop = r.range(0.0, td);
        while t < stop {
            let t1 = (t + r.range(0.0, 0.03)).min(stop);
            (pos, heading) = curve.root_motion(t, t1, Wrap::Loop).apply(pos, heading);
            t = t1;
        }
        let pt = v3(tp.sample(stop));
        let yt = anim::yaw(q4(tq.sample(stop)));
        c.check(vclose(pos, Vec3::new(pt.x, 0.0, pt.z), 1e-9) && close(anim::wrap_angle(heading - (yt - yaw0)), 0.0, 1e-9), || {
            format!("case {case}: a curve at {stop}: {pos:?} {heading} against {pt:?} {}", yt - yaw0)
        });
        // over rounds: the figure turns by the round's turn each round; its place sums the rounds' moves (closed form)
        let rounds = 1 + r.below(4);
        let (mut pos, mut heading) = (Vec3::ZERO, 0.0);
        let mut t = 0.0;
        let stop = rounds as f64 * td;
        while t < stop {
            let t1 = (t + r.range(0.0, 0.04)).min(stop);
            (pos, heading) = curve.root_motion(t, t1, Wrap::Loop).apply(pos, heading);
            t = t1;
        }
        let pe = v3(tp.sample(td));
        let ye = anim::yaw(q4(tq.sample(td)));
        let y0 = anim::yaw(q4(tq.sample(0.0)));
        let step = refs::yaw_turn(Vec3::new(pe.x - p0.x, 0.0, pe.z - p0.z), yaw0 - y0);
        let dyaw = anim::wrap_angle(ye - y0);
        let mut want = Vec3::ZERO;
        for k in 0..rounds {
            want += refs::yaw_turn(step, k as f64 * dyaw);
        }
        c.check(vclose(pos, want, 1e-8) && close(heading, rounds as f64 * dyaw, 1e-8), || format!("case {case}: {rounds} rounds of a curve: {pos:?} against {want:?}"));
        // the pose: the root at its yaw of time 0
        let mut pose = sk.rest_pose();
        curve.sample(&sk, r.range(0.0, td), Wrap::Loop, &mut pose);
        c.check(close(anim::yaw(pose.local[0].rot), yaw0, 1e-9), || format!("case {case}: the root's yaw held at {yaw0}: {}", anim::yaw(pose.local[0].rot)));
    }
    // without root motion nothing moves; reversed times nothing
    let tr = Track::vec3(0, Path::Translation, Interp::Linear, &[(0.0, Vec3::ZERO), (1.0, Vec3::X)]).unwrap();
    let plain = Clip::new("p", 1.0, vec![tr]).unwrap();
    c.check(plain.root_motion(0.0, 5.0, Wrap::Loop) == RootMotion::NONE, || format!("no root motion without a root bone"));
    c.check(plain.clone().with_root_motion(0).root_motion(2.0, 1.0, Wrap::Loop) == RootMotion::NONE, || format!("no root motion backwards"));
    // a blend space's root motion is the weighted one of its clips
    let walk = Clip::new("w", 1.0, vec![Track::vec3(0, Path::Translation, Interp::Linear, &[(0.0, Vec3::ZERO), (1.0, Vec3::new(0.0, 0.0, 1.4))]).unwrap()]).unwrap().with_root_motion(0);
    let run = Clip::new("r", 0.7, vec![Track::vec3(0, Path::Translation, Interp::Linear, &[(0.0, Vec3::ZERO), (0.7, Vec3::new(0.0, 0.0, 2.8))]).unwrap()]).unwrap().with_root_motion(0);
    let m = Machine::new(vec![State::blend("move", BlendSpace1D::new(vec![(1.4, 0), (4.0, 1)]).unwrap(), 0)], vec![], 0, 1).unwrap();
    let clips = [walk, run];
    for speed in [0.7, 1.4, 2.0, 2.7, 4.0, 5.0] {
        let mut rt = m.runtime(&sk);
        let mut ev = Vec::new();
        let (mut pos, mut h) = (Vec3::ZERO, 0.0);
        for _ in 0..120 {
            (pos, h) = m.step(&mut rt, &sk, &clips, &[speed], 1.0 / 60.0, &mut ev).apply(pos, h);
        }
        // the weighted mean of 1.4 / 1 and 4 / 0.7 per cycle, the cycle the weighted mean of 1 and 0.7: at the points
        // the speed itself; between them what the weights give (no exact match), beyond them the speed
        let (a, b, w) = m.states()[0].motion_space().weights(speed);
        let (da, db) = ([1.0, 0.7][a], [1.0, 0.7][b]);
        let (sa, sb) = ([1.4, 2.8][a], [1.4, 2.8][b]);
        let rate = if speed < 1.4 { speed / 1.4 } else if speed > 4.0 { speed / 4.0 } else { 1.0 };
        let per_s = (sa * (1.0 - w) + sb * w) / (da * (1.0 - w) + db * w) * rate;
        c.check(close(pos.z, 2.0 * per_s, 1e-9) && pos.x == 0.0, || format!("blend space at {speed}: {} m in 2 s, expected {}", pos.z, 2.0 * per_s));
    }
}

trait SpaceOf {
    fn motion_space(&self) -> &BlendSpace1D;
}

impl SpaceOf for State {
    fn motion_space(&self) -> &BlendSpace1D {
        match &self.motion {
            anim::Motion::Blend { space, .. } => space,
            _ => panic!("not a blend space"),
        }
    }
}

// ---------------------------------------------------------------- ik

/// a skeleton: a root, then a chain upper -> lower -> end -> tip (random rotations and offsets, uniform scales)
fn chain(r: &mut Rng) -> Skeleton {
    let t = |r: &mut Rng, len: f64| {
        let mut x = rnd_transform(r, true);
        x.pos = r.dir() * len;
        x
    };
    let (l1, l2) = (r.range(0.2, 0.8), r.range(0.2, 0.8));
    let root = t(r, 1.0);
    let upper = t(r, 0.5);
    let lower = t(r, l1);
    let end = t(r, l2);
    let tip = t(r, 0.2);
    Skeleton::new(vec![Bone::new("root", None, root), Bone::new("upper", Some(0), upper), Bone::new("lower", Some(1), lower), Bone::new("end", Some(2), end), Bone::new("tip", Some(3), tip)]).unwrap()
}

pub fn ik(c: &mut Ctx) {
    let mut r = Rng::new(8);
    let ch = TwoBone { upper: 1, lower: 2, end: 3 };
    let mut model = Vec::new();
    for case in 0..c.n(1000) {
        let sk = chain(&mut r);
        let mut pose = sk.rest_pose();
        for l in pose.local.iter_mut() {
            l.rot = r.quat();
        }
        sk.model(&pose, &mut model);
        let before = pose.clone();
        let (a, b, e) = (model[1].pos, model[2].pos, model[3].pos);
        let (l1, l2) = ((b - a).length(), (e - b).length());
        let (lo, hi) = ((l1 - l2).abs(), l1 + l2);
        let kind = r.below(4);
        let dist = match kind {
            0 => hi * r.range(1.01, 3.0),
            1 => lo * r.range(0.0, 0.99),
            _ => r.range(lo + 1e-3 * hi, hi * (1.0 - 1e-3)),
        };
        let u = r.dir();
        let target = a + u * dist;
        let pole = a + r.vec(-2.0, 2.0);
        let res = ik::two_bone(&sk, &mut pose, &mut model, ch, target, pole, 1.0).unwrap();
        let (b2, e2) = (model[2].pos, model[3].pos);
        c.check(model[1].pos == a && same(&pose.local[0], &before.local[0]), || format!("case {case}: the upper joint stays"));
        c.check(close((b2 - a).length(), l1, 1e-9 * hi) && close((e2 - b2).length(), l2, 1e-9 * hi), || format!("case {case}: the lengths stay"));
        let v = {
            let p = pole - a;
            (p - u * p.dot(u)).normalize_or_zero()
        };
        match kind {
            0 => {
                // beyond reach: stretched, pointing at the target
                c.check(!res.reached && vclose(e2, a + u * hi, 1e-9 * hi), || format!("case {case}: beyond reach: the end at full stretch toward the target"));
                let off = (b2 - a) - u * (b2 - a).dot(u);
                c.check(off.length() < 1e-7 * hi, || format!("case {case}: beyond reach: the knee on the line ({:e})", off.length()));
            }
            1 => {
                c.check(!res.reached && vclose(e2, a + u * lo, 1e-9 * hi), || format!("case {case}: closer than the difference: folded toward the target"));
            }
            _ => {
                c.check(res.reached && res.error < 1e-9 * hi && vclose(e2, target, 1e-9 * hi), || format!("case {case}: in reach: the end on the target ({:e})", res.error));
                // the knee toward the pole: in the plane of the target line and the pole, on the pole's side
                let side = (b2 - a).dot(v);
                let n = u.cross(v);
                c.check(side > 0.0 && (b2 - a).dot(n).abs() < 1e-9 * hi, || format!("case {case}: the knee on the pole's side ({side}) and in its plane"));
            }
        }
        // the model placements are those of the pose
        let fresh = anim::ik::model_of(&sk, &pose);
        c.check(fresh.iter().zip(model.iter()).all(|(p, q)| same(p, q)), || format!("case {case}: the model placements updated"));
        // weight 0 changes nothing
        let mut p0 = before.clone();
        let mut m0 = anim::ik::model_of(&sk, &p0);
        ik::two_bone(&sk, &mut p0, &mut m0, ch, target, pole, 0.0).unwrap();
        c.check(p0.local.iter().zip(before.local.iter()).all(|(p, q)| p.pos == q.pos && qclose(p.rot, q.rot, 1e-15)), || format!("case {case}: weight 0"));
        // align: the axis along the direction
        let axis = r.dir();
        let dir = r.dir();
        let mut pa = before.clone();
        let mut ma = anim::ik::model_of(&sk, &pa);
        ik::align(&sk, &mut pa, &mut ma, 3, axis, dir, 1.0).unwrap();
        c.check(vclose(ma[3].rot.rotate(axis), dir, 1e-12), || format!("case {case}: align"));
    }
    // not a chain
    let sk = Skeleton::new(vec![Bone::new("a", None, Transform::IDENTITY), Bone::new("b", Some(0), Transform::at(Vec3::Y)), Bone::new("c", Some(0), Transform::at(Vec3::X))]).unwrap();
    let mut pose = sk.rest_pose();
    let mut m = anim::ik::model_of(&sk, &pose);
    c.check(ik::two_bone(&sk, &mut pose, &mut m, TwoBone { upper: 0, lower: 1, end: 2 }, Vec3::X, Vec3::Z, 1.0).is_err(), || format!("refused: not a chain"));
    c.check(ik::two_bone(&sk, &mut pose, &mut m, TwoBone { upper: 0, lower: 1, end: 9 }, Vec3::X, Vec3::Z, 1.0).is_err(), || format!("refused: a bone beyond"));
    let zero = Skeleton::new(vec![Bone::new("a", None, Transform::IDENTITY), Bone::new("b", Some(0), Transform::IDENTITY), Bone::new("c", Some(1), Transform::at(Vec3::X))]).unwrap();
    let mut pose = zero.rest_pose();
    let mut m = anim::ik::model_of(&zero, &pose);
    c.check(ik::two_bone(&zero, &mut pose, &mut m, TwoBone { upper: 0, lower: 1, end: 2 }, Vec3::X, Vec3::Z, 1.0).is_err(), || format!("refused: a bone of length 0"));
}

// ---------------------------------------------------------------- look

pub fn look(c: &mut Ctx) {
    let mut r = Rng::new(9);
    let mut model = Vec::new();
    for case in 0..c.n(1000) {
        let sk = Skeleton::new(vec![Bone::new("torso", None, rnd_transform(&mut r, true)), Bone::new("neck", Some(0), rnd_transform(&mut r, true)), Bone::new("head", Some(1), rnd_transform(&mut r, true))]).unwrap();
        let mut pose = sk.rest_pose();
        sk.model(&pose, &mut model);
        let fwd = r.dir();
        let up = r.dir();
        let look = LookAt { bone: 2, forward: fwd, up, max_yaw: r.range(0.2, 2.5), max_pitch: r.range(0.2, 1.4) };
        let head = model[2];
        // the bone's frame: f, u (up made perpendicular), s = u x f; a target at a chosen yaw and pitch from it
        let f = fwd;
        let u = (up - f * up.dot(f)).normalize_or_zero();
        let s = u.cross(f);
        let inside = r.below(2) == 0;
        let (yaw, pitch) = if inside {
            (r.range(-look.max_yaw, look.max_yaw) * 0.99, r.range(-look.max_pitch, look.max_pitch) * 0.99)
        } else {
            (r.range(-3.1, 3.1), r.range(-1.5, 1.5))
        };
        let dir_local = (s * sin(yaw) + f * cos(yaw)) * cos(pitch) + u * sin(pitch);
        let dist = r.range(0.5, 10.0);
        let target = head.pos + head.rot.rotate(dir_local) * dist;
        let res = ik::look_at(&sk, &mut pose, &mut model, &look, target, 1.0).unwrap();
        let now = model[2].rot.rotate(f);
        let want_dir = (target - model[2].pos).normalize_or_zero();
        let (cy, cp) = (yaw.clamp(-look.max_yaw, look.max_yaw), pitch.clamp(-look.max_pitch, look.max_pitch));
        if inside || (cy == yaw && cp == pitch) {
            c.check(!res.limited && vclose(now, want_dir, 1e-9), || format!("case {case}: within the limits the forward axis points at the target"));
        } else {
            c.check(res.limited, || format!("case {case}: beyond a limit: limited"));
        }
        c.check(close(res.yaw, cy, 1e-9) && close(res.pitch, cp, 1e-9), || format!("case {case}: turned {} {} for {cy} {cp}", res.yaw, res.pitch));
        // the new forward, in the old frame, has the clamped yaw and pitch
        let lf = head.rot.inverse_rotate(now);
        let (x, y, z) = (lf.dot(s), lf.dot(u), lf.dot(f));
        let (gy, gp) = (physics::math::atan2(x, z), physics::math::atan2(y, sqrt(x * x + z * z)));
        c.check(close(gy, cy, 1e-9) && close(gp, cp, 1e-9), || format!("case {case}: the new forward at {gy} {gp}, expected {cy} {cp}"));
        // half the weight: half the angles
        let mut p2 = sk.rest_pose();
        let mut m2 = anim::ik::model_of(&sk, &p2);
        let half = ik::look_at(&sk, &mut p2, &mut m2, &look, target, 0.5).unwrap();
        c.check(close(half.yaw, 0.5 * cy, 1e-12) && close(half.pitch, 0.5 * cp, 1e-12), || format!("case {case}: weight 0.5"));
        // a chain neck + head: when the head's own limits do not hold it, the head points at the target
        let mut p3 = sk.rest_pose();
        let mut m3 = anim::ik::model_of(&sk, &p3);
        let neck = LookAt { bone: 1, forward: m3[1].rot.inverse_rotate(head.rot.rotate(f)), up: m3[1].rot.inverse_rotate(head.rot.rotate(u)), max_yaw: 0.3, max_pitch: 0.2 };
        let last = ik::look_chain(&sk, &mut p3, &mut m3, &[(neck, 0.4), (look, 1.0)], target, 1.0).unwrap();
        if !last.limited {
            let d = (target - m3[2].pos).normalize_or_zero();
            c.check(vclose(m3[2].rot.rotate(f), d, 1e-9), || format!("case {case}: neck and head: the head at the target"));
        }
    }
    let sk = Skeleton::new(vec![Bone::new("a", None, Transform::IDENTITY)]).unwrap();
    let mut pose = sk.rest_pose();
    let mut m = anim::ik::model_of(&sk, &pose);
    let bad = LookAt { bone: 0, forward: Vec3::Z, up: Vec3::Z, max_yaw: 1.0, max_pitch: 1.0 };
    c.check(ik::look_at(&sk, &mut pose, &mut m, &bad, Vec3::X, 1.0).is_err(), || format!("refused: forward and up parallel"));
    let ok = LookAt { bone: 0, forward: Vec3::Z, up: Vec3::Y, max_yaw: 1.0, max_pitch: 1.0 };
    let res = ik::look_at(&sk, &mut pose, &mut m, &ok, Vec3::ZERO, 1.0).unwrap();
    c.check(res.yaw == 0.0 && res.pitch == 0.0, || format!("a target at the eye: no turn"));
}

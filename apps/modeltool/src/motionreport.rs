// motionreport -- (GAME2 quality round 2) the motion check's report (motion.rs): its findings in groups (the same kind
// in the same region through the same bone: one defect of the weights, shown in several poses; the worst shows the
// group), German lines, the summary, the list bewegung.txt, the JSON of report.json ("motion") and a fingerprint.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use geom::Vec3;

use crate::host::Model;
use crate::json::J;
use crate::motion::{Finding, KINDS, Kind, Outcome, Unit};

/// findings of one kind in one region through the same bone: their numbers, and the one that shows them
pub struct Group {
    pub members: Vec<usize>,
    pub shown: usize,
}

fn key(f: &Finding) -> (usize, Kind, u32, Option<u32>, u32, u8) {
    let main = f.bones.first().map_or(u32::MAX, |b| b.0);
    // (a stretch and a squash, a bend and a twist beyond the range, are different defects)
    let note = if matches!(f.kind, Kind::Stretch | Kind::Range | Kind::Bone | Kind::SelfHit | Kind::Collapse | Kind::Twist) { f.note } else { 0 };
    (f.body, f.kind, f.region, f.other, if f.kind == Kind::Leak { main } else { 0 }, note)
}

/// the findings in groups, in the order of their first finding
pub fn groups(o: &Outcome) -> Vec<Group> {
    let mut out: Vec<(_, Group)> = Vec::new();
    for (k, f) in o.findings.iter().enumerate() {
        let kk = key(f);
        match out.iter_mut().find(|g| g.0 == kk) {
            Some(g) => {
                g.1.members.push(k);
                if f.amount > o.findings[g.1.shown].amount {
                    g.1.shown = k;
                }
            }
            None => out.push((kk, Group { members: vec![k], shown: k })),
        }
    }
    out.into_iter().map(|g| g.1).collect()
}

fn round1(x: f64) -> f64 {
    geom::math::floor(x * 10.0 + 0.5) / 10.0
}

/// millimetres with one decimal
pub fn mm(x: f64) -> String {
    geom::fnum(round1(x * 1000.0))
}

/// a share in percent, whole
pub fn pct(x: f64) -> String {
    format!("{}", geom::math::floor(x * 100.0 + 0.5) as i64)
}

/// an amount in its unit
pub fn amount(k: Kind, x: f64) -> String {
    match k.unit() {
        Unit::Metres => format!("{} mm", mm(x)),
        Unit::Share => format!("{} %", pct(x)),
        Unit::Degrees => format!("{}°", geom::fnum(round1(x))),
        Unit::Count => format!("{}", x as i64),
    }
}

fn place(p: Vec3) -> String {
    let r = |x: f64| geom::fnum(geom::math::floor(x * 1000.0 + 0.5) / 1000.0);
    format!("({}, {}, {})", r(p.x), r(p.y), r(p.z))
}

/// a bone's name in a body
pub fn bone(o: &Outcome, body: usize, b: u32) -> String {
    o.bodies[body].names.get(b as usize).cloned().unwrap_or_default()
}

/// the bones responsible with their weights: "upperarm_l 6 %, clavicle_l 2 %"
fn culprits(o: &Outcome, f: &Finding) -> String {
    f.bones.iter().map(|(j, w)| format!("{} {} %", bone(o, f.body, *j), pct(*w))).collect::<Vec<_>>().join(", ")
}

/// a finding as one German line
pub fn line(model: &Model, o: &Outcome, f: &Finding) -> String {
    let pose = &o.poses[f.pose].name;
    let region = if f.kind == Kind::Penetrates { model.parts[f.region as usize].name.clone() } else { bone(o, f.body, f.region) };
    let part = &model.parts[f.part as usize].name;
    let rule = f.limit.as_ref().map(|(l, at)| format!(" (erlaubt {}, {})", amount(f.kind, *l), crate::host::place(at))).unwrap_or_default();
    let at = place(f.at);
    let parent = f.bones.first().map(|b| bone(o, f.body, b.0)).unwrap_or_default();
    match f.kind {
        Kind::Drift => format!(
            "verrutscht in {pose}: der Bereich {region} ({part}) bewegt sich bis {} mm, obwohl die Pose ihn nicht bewegt; Gewichte von {} ({} Punkte über {} mm){rule}, bei {at}",
            mm(f.amount),
            culprits(o, f),
            f.count,
            mm(f.base)
        ),
        Kind::Lag => format!(
            "folgt nicht in {pose}: der Bereich {region} ({part}) bleibt bis {} mm neben dem Weg seines Knochens, er biegt sich außerhalb des Gelenks; Gewichte von {} ({} Punkte über {} mm){rule}, bei {at}",
            mm(f.amount),
            culprits(o, f),
            f.count,
            mm(f.base)
        ),
        Kind::Leak => format!(
            "Gewicht fremd: {} Punkte des Bereichs {region} ({part}) hängen bis {} % an {}, {} mm von ihm entfernt ({} mal seine Dicke{}){rule}, bei {at}",
            f.count,
            pct(f.amount),
            parent,
            mm(f.base),
            geom::fnum(round1(f.angle)),
            if f.note == 1 { "; ein Knochen einer anderen Gliedmaße" } else { "" }
        ),
        Kind::Collapse => format!(
            "knickt ein in {pose}: am Gelenk {parent} / {region} ({}° gebeugt) bleiben {} % des Querschnitts (Linear Blend Skinning hält bei halben Gewichten {} %{}){rule}, bei {at}",
            geom::fnum(round1(f.angle)),
            pct(1.0 - f.amount),
            pct(f.base),
            if f.note == 1 { ": die Grenze des Verfahrens, Gewichte helfen nicht" } else { ": die Gewichte verlieren mehr als nötig" }
        ),
        Kind::Twist => format!(
            "verdreht in {pose}: am Gelenk {parent} / {region} ({}° um den Knochen gedreht) bleiben {} % des Querschnitts: das Bonbon des Linear Blend Skinning (bei halben Gewichten cos²({}°) = {} %{}){rule}, bei {at}",
            geom::fnum(round1(f.angle)),
            pct(1.0 - f.amount),
            geom::fnum(round1(f.angle * 0.5)),
            pct(f.base),
            if f.note == 1 { "; Gewichte helfen nicht, nur Zwischenknochen oder ein anderes Skinning" } else { "; die Gewichte verlieren mehr als nötig" }
        ),
        Kind::Stretch => {
            let ratio = if f.note == 1 { 1.0 / (1.0 + f.amount) } else { 1.0 + f.amount };
            format!("{} in {pose}: im Bereich {region} ({part}) {} Kanten, bis auf {} % ihrer Länge{rule}, bei {at}", if f.note == 1 { "gestaucht" } else { "gedehnt" }, f.count, pct(ratio))
        }
        Kind::Flip => format!("umgeklappt in {pose}: im Bereich {region} ({part}) kehren {} Dreiecke ihre Seite um{rule}, bei {at}", f.count),
        Kind::SelfHit => {
            let other = f.other.map(|b| bone(o, f.body, b)).unwrap_or_default();
            if f.note == 1 {
                format!("faltet sich in {pose}: im Bereich {region} ({part}) kreuzen sich {} Paare von Dreiecken über {} mm{rule}, bei {at}", f.count, mm(f.amount))
            } else if f.note == 2 && f.other == Some(f.region) {
                format!("faltet sich im Gelenk {} in {pose}: im Bereich {region} ({part}) kreuzen sich {} Paare von Dreiecken über {} mm (die Innenseite der Beuge){rule}, bei {at}", parent, f.count, mm(f.amount))
            } else if f.note == 2 {
                format!(
                    "faltet sich im Gelenk {} in {pose}: {region} geht {} mm in {other} ({} Paare von Dreiecken, über {} mm; die Innenseite der Beuge){rule}, bei {at}",
                    parent,
                    mm(f.amount),
                    f.count,
                    mm(f.base)
                )
            } else {
                format!("durchdringt sich in {pose}: {region} geht {} mm in {other} ({} Paare von Dreiecken kreuzen sich, über {} mm){rule}, bei {at}", mm(f.amount), f.count, mm(f.base))
            }
        }
        Kind::Penetrates => {
            let other = f.other.map(|p| model.parts[p as usize].name.clone()).unwrap_or_default();
            format!("durchdringt in {pose}: {region} steckt {} mm tief in {other} (in Ruhe {} mm), bei {}", mm(f.amount), mm(f.base), place(f.at_pose))
        }
        Kind::Joint => {
            let child = f.bones.get(1).map(|b| bone(o, f.body, b.0)).unwrap_or_default();
            format!(
                "Gelenk daneben: zwischen {parent} und {child} wechselt die Hälfte der Gewichte {} mm {} dem Gelenk (das Glied ist {} mm dick): es biegt sich dort, nicht im Gelenk{rule}, bei {at}",
                mm(f.amount),
                if f.note == 1 { "vor" } else { "hinter" },
                mm(2.0 * f.base)
            )
        }
        Kind::Bone if f.note == 2 => format!(
            "Knochen daneben: {region} liegt bis {} mm außerhalb des Glieds, das er bewegt (bei {} % seiner Länge; das Glied ist {} mm dick){rule}, bei {at}",
            mm(f.amount),
            pct(f.angle),
            mm(2.0 * f.base)
        ),
        Kind::Bone => format!(
            "Knochen daneben: die Fläche des Fingers endet {} mm {} dem Ende seines letzten Knochens {region} ({} mm lang){rule}, bei {at}",
            mm(f.amount),
            if f.note == 1 { "hinter" } else { "vor" },
            mm(f.base)
        ),
        Kind::Range => format!(
            "außerhalb des Gelenks in {pose}: {region} ist {}° {} (höchstens {}°){rule}, bei {at}",
            geom::fnum(round1(f.amount)),
            ["gebeugt", "nach hinten gebogen", "zur Seite gebogen", "um sich gedreht"][f.note.min(3) as usize],
            geom::fnum(round1(f.base))
        ),
    }
}

/// the summary line
pub fn summary(o: &Outcome) -> String {
    let mut by: Vec<String> = Vec::new();
    for k in KINDS {
        let c = o.findings.iter().filter(|f| f.kind == k).count();
        if c > 0 {
            by.push(format!("{} {}", c, k.text()));
        }
    }
    let bones: usize = o.bodies.iter().map(|b| b.names.len()).sum();
    format!(
        "Bewegung: {} {} ({} Knochen, {} Punkte, {} Dreiecke), {} Posen{}; {} Befunde{}{}",
        o.bodies.len(),
        if o.bodies.len() == 1 { "Figur" } else { "Figuren" },
        bones,
        o.points,
        o.triangles,
        o.poses.len(),
        if o.skipped.is_empty() { String::new() } else { format!(" ({} ohne ihre Knochen)", o.skipped.len()) },
        o.findings.len(),
        if by.is_empty() { String::new() } else { format!(" ({})", by.join(", ")) },
        if o.exempted > 0 { format!(", {} von Regeln erlaubt", o.exempted) } else { String::new() }
    )
}

/// the smallest and largest amount of a group
pub fn range_of(o: &Outcome, g: &Group) -> (f64, f64) {
    let mut r = (f64::INFINITY, f64::NEG_INFINITY);
    for &k in &g.members {
        r.0 = r.0.min(o.findings[k].amount);
        r.1 = r.1.max(o.findings[k].amount);
    }
    r
}

/// the poses of a group's findings, in order, without repeats
pub fn group_poses(o: &Outcome, g: &Group) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for &k in &g.members {
        let n = &o.poses[o.findings[k].pose].name;
        if !v.contains(n) {
            v.push(n.clone());
        }
    }
    v
}

/// the text report: the summary, the poses, then the groups with every finding numbered
pub fn text(model: &Model, o: &Outcome) -> String {
    let mut s = summary(o);
    s.push('\n');
    s.push_str("\nPosen:\n");
    for p in &o.poses {
        let moved: Vec<String> = p.moved.iter().map(|&b| o.bodies[p.body].names[b].clone()).collect();
        let cut = if p.limited.is_empty() { String::new() } else { format!("; begrenzt: {}", p.limited.iter().map(|&b| o.bodies[p.body].names[b].clone()).collect::<Vec<_>>().join(", ")) };
        s.push_str(&format!("  {:<16} {} ({}){}\n", p.name, p.title, if moved.is_empty() { String::from("nichts bewegt") } else { moved.join(", ") }, cut));
    }
    for (p, b) in &o.skipped {
        s.push_str(&format!("  {:<16} nicht geprüft: es gibt keinen Knochen {}\n", p, b));
    }
    let gs = groups(o);
    s.push_str(&format!("\n{} Gruppen (dieselbe Art im selben Bereich, über alle Posen)\n", gs.len()));
    for (g, grp) in gs.iter().enumerate() {
        let (lo, hi) = range_of(o, grp);
        let k = o.findings[grp.shown].kind;
        s.push_str(&format!("\nGruppe {} ({} mal, {} bis {}; Posen {}): {}\n", g + 1, grp.members.len(), amount(k, lo), amount(k, hi), group_poses(o, grp).join(", "), line(model, o, &o.findings[grp.shown])));
        for &m in &grp.members {
            s.push_str(&format!("  {:>4}  {}\n", m + 1, line(model, o, &o.findings[m])));
        }
    }
    s
}

fn round_mm(p: Vec3) -> Vec3 {
    let r = |x: f64| geom::math::floor(x * 10000.0 + 0.5) / 10000.0;
    Vec3::new(r(p.x), r(p.y), r(p.z))
}

/// the findings as the report's JSON
pub fn json(model: &Model, o: &Outcome) -> J {
    let gs = groups(o);
    let mut group_of = vec![0usize; o.findings.len()];
    for (g, grp) in gs.iter().enumerate() {
        for &k in &grp.members {
            group_of[k] = g + 1;
        }
    }
    let items: Vec<J> = o
        .findings
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let region = if f.kind == Kind::Penetrates { model.parts[f.region as usize].name.clone() } else { bone(o, f.body, f.region) };
            let mut v = vec![("n", J::Int(k as i64 + 1)), ("group", J::Int(group_of[k] as i64)), ("kind", J::str(f.kind.key())), ("pose", J::str(&o.poses[f.pose].name)), ("region", J::Str(region))];
            if let Some(b) = f.other {
                let other = if f.kind == Kind::Penetrates { model.parts[b as usize].name.clone() } else { bone(o, f.body, b) };
                v.push(("other", J::Str(other)));
            }
            if !f.bones.is_empty() {
                v.push(("bones", J::Arr(f.bones.iter().map(|(b, w)| J::Arr(vec![J::Str(bone(o, f.body, *b)), J::Num(geom::math::floor(w * 1000.0 + 0.5) / 1000.0)])).collect())));
            }
            let val = match f.kind.unit() {
                crate::motion::Unit::Metres => ("mm", J::Num(round1(f.amount * 1000.0))),
                crate::motion::Unit::Share => ("percent", J::Num(round1(f.amount * 100.0))),
                crate::motion::Unit::Degrees => ("degrees", J::Num(round1(f.amount))),
                crate::motion::Unit::Count => ("count", J::Int(f.amount as i64)),
            };
            v.push(val);
            v.push(("at", J::vec3(round_mm(f.at))));
            v.push(("at_pose", J::vec3(round_mm(f.at_pose))));
            v.push(("part", J::str(&model.parts[f.part as usize].name)));
            v.push(("points", J::Int(f.count as i64)));
            if let Some((l, at)) = &f.limit {
                v.push(("allowed", J::Num(*l)));
                v.push(("rule", J::Str(crate::host::place(at))));
            }
            v.push(("text", J::Str(line(model, o, f))));
            J::obj(v).compact()
        })
        .collect();
    let poses: Vec<J> = o
        .poses
        .iter()
        .map(|p| {
            let moved: Vec<J> = p.moved.iter().map(|&b| J::Str(o.bodies[p.body].names[b].clone())).collect();
            let mut v = vec![("name", J::str(&p.name)), ("title", J::str(&p.title)), ("moved", J::Arr(moved))];
            if !p.limited.is_empty() {
                v.push(("limited", J::Arr(p.limited.iter().map(|&b| J::Str(o.bodies[p.body].names[b].clone())).collect())));
            }
            J::obj(v).compact()
        })
        .collect();
    let counts: Vec<(&str, J)> = KINDS.iter().map(|&k| (k.key(), J::Int(o.findings.iter().filter(|f| f.kind == k).count() as i64))).collect();
    J::obj(vec![
        (
            "tolerances",
            J::obj(vec![
                ("drift_mm", J::Num(o.options.drift * 1000.0)),
                ("falloff", J::Num(o.options.falloff)),
                ("collapse", J::Num(o.options.collapse)),
                ("stretch", J::Num(o.options.stretch)),
                ("self_mm", J::Num(o.options.self_depth * 1000.0)),
                ("leak", J::Num(o.options.leak)),
            ])
            .compact(),
        ),
        ("figures", J::Int(o.bodies.len() as i64)),
        ("points", J::Int(o.points as i64)),
        ("triangles", J::Int(o.triangles as i64)),
        ("poses", J::Arr(poses)),
        ("skipped", J::Arr(o.skipped.iter().map(|(p, b)| J::obj(vec![("pose", J::str(p)), ("bone", J::str(b))]).compact()).collect())),
        ("counts", J::obj(counts).compact()),
        ("exempted", J::Int(o.exempted as i64)),
        ("groups", J::Int(gs.len() as i64)),
        ("fingerprint", J::Str(format!("{:016x}", fingerprint(o)))),
        ("findings", J::Arr(items)),
    ])
}

/// a fingerprint of the findings (kind, figure, pose, region, the other, the variant, the count, amounts and places
/// rounded)
pub fn fingerprint(o: &Outcome) -> u64 {
    let mut h = geom::Fnv::new();
    h.u(o.bodies.len() as u64);
    h.u(o.poses.len() as u64);
    for f in &o.findings {
        h.u(f.kind as u64);
        h.u(f.body as u64);
        h.u(f.pose as u64);
        h.u(f.region as u64);
        h.u(f.other.map_or(u64::MAX, |b| b as u64));
        h.u(f.note as u64);
        h.u(f.count as u64);
        h.f(geom::math::floor(f.amount * 10000.0 + 0.5));
        let p = round_mm(f.at);
        h.f(p.x);
        h.f(p.y);
        h.f(p.z);
    }
    h.0
}

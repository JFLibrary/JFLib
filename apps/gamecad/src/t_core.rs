// t_core -- the core's test groups (gamecad --check): the plan, its file (round trips, the reader's errors with their
// lines, fuzz-like damage: truncated and changed bytes never panic, what the reader takes writes back the same),
// every rule of the checks on a small plan made for them (clean, then each rule broken on purpose), the JFScript export
// (its form, and JFScript itself reading it: compiled and run in the VM of the script crate), the drawing.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::checks::{self, Rule};
use crate::format as file;
use crate::model::*;
use crate::{draw, export, Ctx};

pub fn item(kind: Kind, sub: u8, name: &str, pts: &[[f64; 2]]) -> Item {
    let mut it = Item::new(kind, sub);
    it.name = String::from(name);
    it.pts = pts.to_vec();
    it
}

/// the small plan of the tests: two streets crossing, the market square, a lane, a path on the bank, three parcels, a
/// brook with a bridge, a tram line with two stops, a meadow, a wall, a tree, the start point.  It passes every rule.
pub fn sample() -> Plan {
    let mut p = Plan::new();
    p.name = String::from("Probe");
    let mut a = item(Kind::Street, 0, "Hauptstraße", &[[-100.0, 0.0], [100.0, 0.0]]);
    a.width = 8.0;
    a.sidewalk = 2.0;
    a.open = OPEN_START | OPEN_END;
    let a = p.add(a);
    let mut b = item(Kind::Street, 1, "Querstraße", &[[0.0, -80.0], [0.0, 80.0]]);
    b.width = 6.0;
    b.sidewalk = 1.5;
    b.open = OPEN_START;
    p.add(b);
    p.add(item(Kind::Square, 1, "Markt", &[[-25.0, 75.0], [25.0, 75.0], [25.0, 115.0], [-25.0, 115.0]]));
    let mut lane = item(Kind::Lane, 0, "Gerbergasse", &[[-60.0, 0.0], [-60.0, -50.0]]);
    lane.width = 3.0;
    lane.open = OPEN_END;
    p.add(lane);
    let mut path = item(Kind::Path, 3, "Uferweg", &[[52.0, 6.0], [52.0, 60.0]]);
    path.width = 2.0;
    path.open = OPEN_END;
    p.add(path);
    p.add(item(Kind::Parcel, 1, "Bäckerei", &[[10.0, 6.0], [30.0, 6.0], [30.0, 26.0], [10.0, 26.0]]));
    p.add(item(Kind::Parcel, 0, "", &[[30.0, 6.0], [50.0, 6.0], [50.0, 26.0], [30.0, 26.0]]));
    p.add(item(Kind::Special, 1, "Rathaus", &[[-45.0, 80.0], [-25.0, 80.0], [-25.0, 100.0], [-45.0, 100.0]]));
    let mut river = item(Kind::River, 1, "Mühlbach", &[[60.0, -100.0], [60.0, 0.0], [62.0, 100.0]]);
    river.widths = vec![10.0, 10.0, 12.0];
    let river = p.add(river);
    let mut br = item(Kind::Bridge, 0, "Bachbrücke", &[[52.0, 0.0], [68.0, 0.0]]);
    br.width = 8.0;
    br.way = a;
    br.water = river;
    p.add(br);
    let tram = p.add(item(Kind::Tram, 0, "Linie 1", &[[-90.0, 0.0], [90.0, 0.0]]));
    for (name, x) in [("West", -90.0), ("Ost", 90.0)] {
        let mut s = item(Kind::Point, POINT_STOP, name, &[[x, 0.0]]);
        s.line = tram;
        p.add(s);
    }
    p.add(item(Kind::Green, 3, "Wiese", &[[-200.0, -200.0], [-120.0, -200.0], [-120.0, -120.0], [-200.0, -120.0]]));
    let mut wall = item(Kind::Wall, 0, "", &[[-150.0, 30.0], [-110.0, 30.0], [-110.0, 60.0]]);
    wall.width = 6.0;
    p.add(wall);
    p.add(item(Kind::Point, POINT_TREE, "", &[[20.0, 40.0]]));
    let mut st = item(Kind::Point, POINT_START, "", &[[-20.0, 90.0]]);
    st.angle = 90.0;
    p.add(st);
    p
}

pub fn model(c: &mut Ctx) {
    let mut p = Plan::new();
    let s1 = p.add(item(Kind::Street, 0, "a", &[[0.004, 0.0], [10.006, 0.0]]));
    let pt = p.add(item(Kind::Point, 2, "", &[[1.0, 1.0]]));
    let s2 = p.add(item(Kind::Street, 0, "b", &[[0.0, 5.0], [10.0, 5.0]]));
    c.ok((s1, pt, s2) == (1, 2, 3) && p.next == 4, "ids are given in turn");
    let order: Vec<u32> = p.items.iter().map(|i| i.id).collect();
    c.ok(order == [1, 3, 2], &format!("the items stay sorted by kind, then id: {order:?}"));
    c.ok(p.get(1).is_some_and(|i| i.pts[0][0] == 0.0 && i.pts[1][0] == 10.01), "points are kept to the centimetre");
    let gone = p.remove(3);
    c.ok(gone.is_some() && p.next == 4, "a removed item's id is not given again");
    let again = p.add(item(Kind::Lane, 0, "", &[[0.0, 0.0], [1.0, 0.0]]));
    c.ok(again == 4, "the next id after a removal is a new one");
    if let Some(g) = gone {
        p.put(g);
    }
    c.ok(p.items.iter().map(|i| i.id).collect::<Vec<_>>() == [1, 3, 4, 2], "put brings an item back to its place");
    let mut st = Item::new(Kind::Street, 0);
    st.width = 8.0;
    st.sidewalk = 2.5;
    c.ok(st.band_width() == 13.0, "a street's band: carriageway and two pavements");
    c.ok(q(-0.005) == -0.01 && q(0.004999) == 0.0 && q(12.345) == 12.35 && cents(-1.235) == -124, "rounding to the centimetre: half away from zero");
    let sp = sample();
    c.ok(sp.items.len() == 17, &format!("the sample plan has {} items", sp.items.len()));
    for k in KINDS {
        let i = k.info();
        c.ok(Kind::of_token(i.token) == Some(k), &format!("the token {} names its kind", i.token));
    }
}

/// a plan of every kind and value, written, read, written again
pub fn file(c: &mut Ctx) {
    let p = sample();
    let a = file::write(&p);
    let back = file::read(a.as_bytes());
    c.ok(back.as_ref().is_ok_and(|b| *b == p), &format!("the sample plan comes back from its file: {:?}", back.as_ref().err()));
    if let Ok(b) = back {
        c.ok(file::write(&b) == a, "and is written as the same bytes");
    }
    c.ok(a.starts_with("citymap 1\nname \"Probe\"\nworld -1536.00 -1536.00 1536.00 1536.00\nnext 18\n\nstreet 1\n  name \"Hauptstraße\"\n  class main\n  width 8.00\n  sidewalk 2.00\n"),
         "the file starts as the format says");
    c.ok(a.contains("\nriver 9\n  name \"Mühlbach\"\n  kind brook\n  at 60.00 -100.00 10.00\n"), "a river's points carry their width");
    c.ok(a.contains("\n  open both\n") && a.contains("\n  floors 2 3\n  build timber 60 plaster 40\n  roof gable\n"), "dead ends and a parcel's values");
    // what the reader takes besides: comments, blank lines, CRLF, a BOM, other indentation, more decimals
    let loose = "\u{feff}# a plan\r\ncitymap 1\r\n\r\nname \"x\"\r\nlane 5\r\n\twidth 3.004\r\n\tat 0 0\r\n   at 10.006 -0.5\r\n";
    let r = file::read(loose.as_bytes());
    match &r {
        Ok(p) => {
            let l = &p.items[0];
            c.ok(l.width == 3.0 && l.pts == [[0.0, 0.0], [10.01, -0.5]] && p.next == 6, "a loose file: rounded to the centimetre, next after the highest id");
        }
        Err(e) => {
            c.ok(false, &format!("a loose file is read: {}", e.text()));
        }
    }
    // (a comment after a value is not allowed: the last line fails)
    // errors with their line
    let cases: [(&str, usize, &str); 23] = [
        ("", 0, "leer"),
        ("hallo\n", 1, "citymap-Datei"),
        ("citymap 3\n", 1, "Version 3"),
        // (S17) a marker in a file of version 1
        ("citymap 1\npoint 1\n  name \"m\"\n  kind marker\n  at 0 0\n", 0, "Version 2"),
        ("citymap 1\nstreet 1\n  width 8\n  at 0 0\n", 2, "zwei Punkte"),
        ("citymap 1\nstreet 1\n  width 8\n  at 0 0\n  at 1 x\n", 5, "keine Zahl"),
        ("citymap 1\nstreet 1\n  width 8\n  at 0 0\n  at 1e3 0\n", 5, "keine Zahl"),
        ("citymap 1\nstreet 1\n  width 8\n  at 0 0\n  at 2000000 0\n", 5, "keine Zahl"),
        ("citymap 1\nstreet 1\n  width 8\n  height 3\n", 4, "gibt es bei"),
        ("citymap 1\nhouse 1\n", 2, "keine Art"),
        ("citymap 1\nlane 1\n  width 3\n  at 0 0\n  at 1 0\nlane 1\n", 6, "zweimal"),
        ("citymap 1\n  width 3\n", 2, "ohne Objekt"),
        ("citymap 1\nriver 1\n  at 0 0\n", 3, "Breite"),
        ("citymap 1\nparcel 1\n  floors 3 2\n", 3, "Geschosse"),
        ("citymap 1\nparcel 1\n  floors 1 2\n  build timber 60 brick 30\n", 4, "ergeben 90"),
        ("citymap 1\nparcel 1\n  floors 1 2\n  front 3\n  at 0 0\n  at 1 0\n  at 1 1\n", 2, "Vorderseite"),
        ("citymap 1\nlane 1\n  width 3\n  name \"a\n", 4, "nicht geschlossen"),
        ("citymap 1\nlane 1\n  width 3\n  name \"a\\q\"\n", 4, "Escape"),
        ("citymap 1\nstreet 1\n  class wide\n", 3, "keine der Arten"),
        ("citymap 1\nstreet 1\n  at 0 0\n  at 1 1\n", 2, "„width“ fehlt"),
        ("citymap 1\nworld 10 0 0 10\n", 2, "x0 < x1"),
        ("citymap 1\nname \"a\"\nname \"b\"\n", 3, "zweimal im Kopf"),
        ("citymap 1\nlane 1\n  width 3\n  at 0 0\n  at 1 0 # x\n", 5, "braucht x und y"),
    ];
    for (text, line, want) in cases {
        match file::read(text.as_bytes()) {
            Ok(_) => {
                c.ok(false, &format!("refused: {:?}", text));
            }
            Err(e) => {
                c.ok(e.line == line && e.text().contains(want), &format!("{:?}: line {} \"{}\" (wanted line {line}, \"{want}\")", text, e.line, e.text()));
            }
        }
    }
    let bad = [0x63u8, 0x69, 0x74, 0x79, 0x6d, 0x61, 0x70, 0x20, 0x31, 0x0a, 0x6e, 0x61, 0x6d, 0x65, 0x20, 0x22, 0xff, 0x22, 0x0a];
    c.ok(file::read(&bad).err().is_some_and(|e| e.line == 2), "a byte that is no UTF-8 is refused at its line");
    let long = format!("citymap 1\nname \"{}\"\n", "x".repeat(5000));
    c.ok(file::read(long.as_bytes()).err().is_some_and(|e| e.line == 2), "a line longer than the reader takes is refused");
    // (S17) a marker: the file says version 2 and the marker comes back with its name and direction; a plan without one
    // stays version 1 (the sample above), an old file of version 1 still reads
    let mut pm = sample();
    let mut m = item(Kind::Point, POINT_MARKER, "auto_onkel", &[[-30.0, 20.0]]);
    m.angle = 11.88;
    pm.add(m);
    let am = file::write(&pm);
    c.ok(am.starts_with("citymap 2\n") && am.contains("\n  name \"auto_onkel\"\n  kind marker\n  angle 11.88\n  at -30.00 20.00\n"),
         "a plan with a marker is written as version 2, the marker with its name, kind, direction and place");
    let back = file::read(am.as_bytes());
    c.ok(back.as_ref().is_ok_and(|b| *b == pm) && back.is_ok_and(|b| file::write(&b) == am), "and comes back from its file as the same bytes");
    c.ok(file::read(crate::DRAFT).is_ok_and(|d| file::write(&d).starts_with("citymap 1\n")), "the first draft (no marker) is still version 1");
}

/// a small linear congruential generator: the same damage on every target
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

/// what the reader made of damaged bytes: an error, or a plan that writes and reads back the same
fn damaged(c: &mut Ctx, bytes: &[u8], what: &str) -> bool {
    match file::read(bytes) {
        Err(e) => {
            if e.text().is_empty() {
                c.ok(false, &format!("{what}: an error without a reason"));
            }
            false
        }
        Ok(p) => {
            let w = file::write(&p);
            let ok = file::read(w.as_bytes()).is_ok_and(|b| b == p);
            if !ok {
                c.ok(false, &format!("{what}: read, but its file does not read back the same"));
            }
            true
        }
    }
}

pub fn fuzz(c: &mut Ctx) {
    let mut sources = vec![file::write(&sample()).into_bytes()];
    sources.push(crate::DRAFT.to_vec());
    let (mut taken, mut refused) = (0u32, 0u32);
    let mut rng = Lcg(0x5eed_c17a);
    for (k, src) in sources.iter().enumerate() {
        // truncated at every line end and at many bytes in between
        let step = if k == 0 { 1 } else if c.quick { 997 } else { 61 };
        let mut cut = 0;
        while cut <= src.len() {
            if damaged(c, &src[..cut], "truncated") { taken += 1 } else { refused += 1 }
            cut += step;
        }
        for (i, &b) in src.iter().enumerate() {
            if b == b'\n' && (k == 0 || i % 7 == 0) && damaged(c, &src[..i], "cut at a line end") {
                taken += 1;
            }
        }
        // bytes changed: one to four at a time, by any value, or by the characters that matter to the format
        let rounds = if c.quick { 300 } else if k == 0 { 6000 } else { 1500 };
        const ALPHA: &[u8] = b" \t\n\r\"\\-.0123456789#atxyz";
        for _ in 0..rounds {
            let mut m = src.clone();
            let n = 1 + rng.next() % 4;
            for _ in 0..n {
                let at = (rng.next() as usize) % m.len().max(1);
                let v = if rng.next() % 2 == 0 { (rng.next() & 255) as u8 } else { ALPHA[(rng.next() as usize) % ALPHA.len()] };
                match rng.next() % 3 {
                    0 if !m.is_empty() => m[at] = v,
                    1 => m.insert(at.min(m.len()), v),
                    _ if !m.is_empty() => {
                        m.remove(at);
                    }
                    _ => {}
                }
            }
            if damaged(c, &m, "changed bytes") { taken += 1 } else { refused += 1 }
        }
    }
    c.ok(taken > 0 && refused > 0, &format!("damaged files: {taken} read (each writes back the same), {refused} refused with a reason, none panicked"));
    c.note(&format!("{taken} damaged files read, {refused} refused"));
}

/// the rules that fired, sorted, once each
fn rules(p: &Plan) -> Vec<Rule> {
    let mut v: Vec<Rule> = checks::check(p).findings.iter().map(|f| f.rule).collect();
    v.dedup();
    v
}

fn id_of(p: &Plan, name: &str) -> u32 {
    p.items.iter().find(|i| i.name == name).map_or(0, |i| i.id)
}

pub fn checks(c: &mut Ctx) {
    let base = sample();
    let rep = checks::check(&base);
    c.ok(rep.findings.is_empty(), &format!("the sample plan passes every rule: {:?}", rep.findings.iter().map(|f| f.text.clone()).collect::<Vec<_>>()));
    let bakery = id_of(&base, "Bäckerei");
    c.ok(rep.fronts.get(&bakery).is_some_and(|f| f.0 == 0 && f.1 == id_of(&base, "Hauptstraße") && f.2 == 20.0), &format!("the bakery's front: edge 0 at the main street, 20 m ({:?})", rep.fronts.get(&bakery)));
    c.ok(rep.fronts.get(&id_of(&base, "Rathaus")).is_some_and(|f| f.0 == 1 && f.1 == id_of(&base, "Markt")), "the town hall's front: edge 1 at the market");
    c.ok(rep.tram_streets == [id_of(&base, "Hauptstraße")], "the tram runs along the main street");
    let one = |c: &mut Ctx, what: &str, want: &[Rule], change: &dyn Fn(&mut Plan)| {
        let mut p = sample();
        change(&mut p);
        let got = rules(&p);
        c.ok(got == want, &format!("{what}: {got:?}, wanted {want:?}"));
    };
    one(c, "a parcel away from every way", &[Rule::Access], &|p| {
        p.add(item(Kind::Parcel, 0, "", &[[-200.0, 30.0], [-180.0, 30.0], [-180.0, 50.0], [-200.0, 50.0]]));
    });
    one(c, "a parcel whose front was set to its back", &[Rule::Access], &|p| {
        let id = id_of(p, "Bäckerei");
        if let Some(i) = p.get_mut(id) {
            i.front = Some(2);
        }
    });
    one(c, "a lane 2 m wide", &[Rule::Width], &|p| {
        let id = id_of(p, "Gerbergasse");
        if let Some(i) = p.get_mut(id) {
            i.width = 2.0;
        }
    });
    one(c, "a lane 6 m wide", &[Rule::Width], &|p| {
        let id = id_of(p, "Gerbergasse");
        if let Some(i) = p.get_mut(id) {
            i.width = 6.0;
        }
    });
    one(c, "the tram's street 7 m wide", &[Rule::Width], &|p| {
        let id = id_of(p, "Hauptstraße");
        if let Some(i) = p.get_mut(id) {
            i.width = 7.0;
        }
    });
    one(c, "a street 5 m wide", &[Rule::Width], &|p| {
        let id = id_of(p, "Querstraße");
        if let Some(i) = p.get_mut(id) {
            i.width = 5.0;
        }
    });
    one(c, "two parcels on each other", &[Rule::Overlap], &|p| {
        p.add(item(Kind::Parcel, 0, "", &[[20.0, 6.0], [40.0, 6.0], [40.0, 20.0], [20.0, 20.0]]));
    });
    one(c, "a parcel in the street", &[Rule::Overlap], &|p| {
        p.add(item(Kind::Parcel, 0, "", &[[-40.0, 3.0], [-30.0, 3.0], [-30.0, 20.0], [-40.0, 20.0]]));
    });
    one(c, "a parcel in the brook", &[Rule::Overlap], &|p| {
        p.add(item(Kind::Parcel, 0, "", &[[56.0, 6.0], [70.0, 6.0], [70.0, 20.0], [56.0, 20.0]]));
    });
    one(c, "the bridge gone", &[Rule::Overlap], &|p| {
        let id = id_of(p, "Bachbrücke");
        p.remove(id);
    });
    one(c, "a lane along the brook, its edge in the water", &[Rule::Overlap], &|p| {
        let mut l = item(Kind::Lane, 0, "Ufergasse", &[[54.0, 0.0], [54.0, 50.0]]);
        l.width = 5.0;
        l.open = OPEN_END;
        p.add(l);
    });
    one(c, "a mill away from water", &[Rule::Mill], &|p| {
        p.add(item(Kind::Special, 7, "Mühle", &[[10.0, -26.0], [30.0, -26.0], [30.0, -6.5], [10.0, -6.5]]));
    });
    one(c, "a mill at the brook", &[], &|p| {
        p.add(item(Kind::Special, 7, "Mühle", &[[36.0, -26.0], [54.6, -26.0], [54.6, -6.5], [36.0, -6.5]]));
    });
    one(c, "the bridge too short", &[Rule::Overlap, Rule::Bridge], &|p| {
        let id = id_of(p, "Bachbrücke");
        if let Some(i) = p.get_mut(id) {
            i.pts = vec![[57.0, 0.0], [68.0, 0.0]];
        }
    });
    one(c, "the bridge too narrow", &[Rule::Bridge], &|p| {
        let id = id_of(p, "Bachbrücke");
        if let Some(i) = p.get_mut(id) {
            i.width = 6.0;
        }
    });
    one(c, "a bridge over no water", &[Rule::Bridge], &|p| {
        let mut b = item(Kind::Bridge, 1, "", &[[-30.0, 0.0], [-20.0, 0.0]]);
        b.width = 8.0;
        p.add(b);
    });
    one(c, "a bridge beside its way", &[Rule::Bridge], &|p| {
        let mut b = item(Kind::Bridge, 1, "", &[[55.0, 30.0], [66.0, 30.0]]);
        b.width = 8.0;
        p.add(b);
    });
    one(c, "an open end not marked", &[Rule::OpenEnd], &|p| {
        let id = id_of(p, "Gerbergasse");
        if let Some(i) = p.get_mut(id) {
            i.open = 0;
        }
    });
    one(c, "a lane on its own", &[Rule::Network], &|p| {
        let mut l = item(Kind::Lane, 0, "", &[[-150.0, -60.0], [-150.0, -90.0]]);
        l.width = 3.0;
        l.open = OPEN_START | OPEN_END;
        p.add(l);
    });
    one(c, "the tram off the street", &[Rule::Tram], &|p| {
        let id = id_of(p, "Linie 1");
        if let Some(i) = p.get_mut(id) {
            i.pts = vec![[-90.0, 0.0], [-40.0, 0.0], [-40.0, 40.0], [-30.0, 40.0], [-30.0, 0.0], [90.0, 0.0]];
        }
    });
    one(c, "tram stops 500 m apart", &[Rule::Tram], &|p| {
        for name in ["Hauptstraße", "Linie 1"] {
            let id = id_of(p, name);
            if let Some(i) = p.get_mut(id) {
                i.pts = vec![[-400.0, 0.0], [100.0, 0.0]];
            }
        }
        let id = id_of(p, "West");
        if let Some(i) = p.get_mut(id) {
            i.pts = vec![[-400.0, 0.0]];
        }
        let id = id_of(p, "Ost");
        if let Some(i) = p.get_mut(id) {
            i.pts = vec![[100.0, 0.0]];
        }
    });
    one(c, "a stop beside its line", &[Rule::Tram], &|p| {
        let id = id_of(p, "Ost");
        if let Some(i) = p.get_mut(id) {
            i.pts = vec![[85.0, 10.0]];
        }
    });
    one(c, "no start point", &[Rule::Start], &|p| {
        let id = p.of(Kind::Point).find(|i| i.sub == POINT_START).map_or(0, |i| i.id);
        p.remove(id);
    });
    one(c, "two start points", &[Rule::Start], &|p| {
        p.add(item(Kind::Point, POINT_START, "", &[[10.0, 90.0]]));
    });
    one(c, "a tree outside the world", &[Rule::World], &|p| {
        p.add(item(Kind::Point, POINT_TREE, "", &[[2000.0, 0.0]]));
    });
    // (S17) markers: one with a name is fine, one without a name, two with the same name, a name with a space at its end
    one(c, "a marker with a name", &[], &|p| {
        p.add(item(Kind::Point, POINT_MARKER, "auto_onkel", &[[-30.0, 20.0]]));
    });
    one(c, "a marker without a name", &[Rule::Marker], &|p| {
        p.add(item(Kind::Point, POINT_MARKER, "", &[[-30.0, 20.0]]));
    });
    one(c, "two markers with the same name", &[Rule::Marker], &|p| {
        p.add(item(Kind::Point, POINT_MARKER, "auto_onkel", &[[-30.0, 20.0]]));
        p.add(item(Kind::Point, POINT_MARKER, "auto_onkel", &[[-35.0, 20.0]]));
    });
    one(c, "a marker's name ending in a space", &[Rule::Marker], &|p| {
        p.add(item(Kind::Point, POINT_MARKER, "auto_onkel ", &[[-30.0, 20.0]]));
    });
    let mut pd = sample();
    let first = pd.add(item(Kind::Point, POINT_MARKER, "tor", &[[-30.0, 20.0]]));
    let second = pd.add(item(Kind::Point, POINT_MARKER, "tor", &[[-35.0, 20.0]]));
    let rd = checks::check(&pd);
    c.ok(rd.findings.len() == 1 && rd.findings[0].a == second && rd.findings[0].b == first && rd.findings[0].text.contains("tor"),
         &format!("the second of two markers named alike is the finding, the first the other one: {:?}", rd.findings));
    // a finding names the two things and the place
    let mut p = sample();
    p.add(item(Kind::Parcel, 0, "Zuviel", &[[20.0, 6.0], [40.0, 6.0], [40.0, 20.0], [20.0, 20.0]]));
    let rep = checks::check(&p);
    let f = &rep.findings[0];
    c.ok(rep.findings.len() == 2 && f.rule == Rule::Overlap && f.a == id_of(&p, "Bäckerei") && f.b == id_of(&p, "Zuviel") && f.at == [25.0, 13.0] && f.text.contains(&format!("{} m²", crate::format::shown(140.0))),
         &format!("an overlap names both parcels, its place and its area: {:?}", rep.findings));
    let again = checks::check(&p);
    c.ok(again.findings == rep.findings, "the same plan, the same findings");
    // numbers in the texts as people read them: a decimal comma in German, a point in English
    let before = ui::i18n::language();
    let mut narrow = sample();
    let lane = id_of(&narrow, "Gerbergasse");
    if let Some(i) = narrow.get_mut(lane) {
        i.width = 2.0;
    }
    let text = |lang: u32| {
        ui::i18n::set_language(lang);
        let r = checks::check(&narrow);
        let w = r.findings.iter().find(|f| f.rule == Rule::Width).map(|f| f.text.clone()).unwrap_or_default();
        (w, checks::listing(&narrow, &r))
    };
    let (de, de_list) = text(ui::i18n::LANG_DE);
    let (en, en_list) = text(ui::i18n::LANG_EN);
    ui::i18n::set_language(before);
    c.ok(de.contains("2,00 m") && de.contains("2,50 m") && !de.contains("2.00") && de_list.contains("2,00 m"),
         &format!("a German finding with a decimal comma: {de}"));
    c.ok(en.contains("2.00 m") && en.contains("2.50 m") && !en.contains("2,00") && en_list.contains("2.00 m"), &format!("an English finding with a point: {en}"));
}

pub fn export(c: &mut Ctx) {
    let p = sample();
    let rep = checks::check(&p);
    let a = export::jfs(&p, &rep, "probe.citymap");
    c.ok(a == export::jfs(&p, &rep, "probe.citymap"), "the same plan, the same module");
    for s in ["let streets = [", "let lanes = [", "let paths = [", "let trams = [", "let railways = [", "let rivers = [", "let waters = [", "let squares = [", "let blocks = [",
              "let parcels = [", "let specials = [", "let greens = [", "let walls = [", "let points = [", "let bridges = [", "let start = {"] {
        c.ok(a.contains(s), &format!("the module has {s}"));
    }
    c.ok(a.contains("{id: 2, name: \"Querstraße\", class: \"side\", width: 6.00, sidewalk: 1.50, full_width: 9.00, surface: \"cobble\", radius: 4.00, tram: false, dead_ends: [\"start\"], length: 160.00, points: [[0.00, 80.00], [0.00, -80.00]]}"),
         "a street: its values, the plan's y as game 2's -z");
    c.ok(a.contains("tram: true"), "the tram's street is marked");
    // a ring the other way round: counter-clockwise from above, its front edge renumbered
    let mut q2 = sample();
    let id = id_of(&q2, "Bäckerei");
    if let Some(i) = q2.get_mut(id) {
        i.pts.reverse();
    }
    let rep2 = checks::check(&q2);
    let b = export::jfs(&q2, &rep2, "probe.citymap");
    let line = |s: &str| s.lines().find(|l| l.contains("Bäckerei")).map(String::from).unwrap_or_default();
    c.ok(line(&a) == line(&b), &format!("a parcel drawn clockwise exports as the same ring and front: {}", line(&b)));
    c.ok(line(&a).contains("front: {edge: 0, a: [10.00, -6.00], b: [30.00, -6.00]"), "the front runs with the parcel on its left");
    // (GC6: each stop also says where its sign stands)
    c.ok(a.contains("stops: [{id: 12, name: \"West\", at: [-90.00, 0.00], along: 0.00, sign: ") && a.contains("{id: 13, name: \"Ost\", at: [90.00, 0.00], along: 180.00, sign: "),
         "the tram's stops along it");
    c.ok(a.contains("let start = {id: 17, at: [-20.00, -90.00], bearing: 90.00}"), "the start point");
    // (S17) the markers in their own list, not among the points
    c.ok(a.contains("\nlet markers = [\n]\n"), "a plan without markers: an empty list");
    let mut qm = sample();
    let mut m = item(Kind::Point, POINT_MARKER, "auto_onkel", &[[-30.0, 20.0]]);
    m.angle = 11.88;
    let mid = qm.add(m);
    let em = export::jfs(&qm, &checks::check(&qm), "probe.citymap");
    c.ok(em.contains(&format!("let markers = [\n  {{id: {mid}, name: \"auto_onkel\", at: [-30.00, -20.00], bearing: 11.88, ground: ")) && !em.contains("kind: \"marker\""),
         "a marker in the list of markers with its name, place (game 2's z = -y) and direction, not in the points");
    match run_jfs("citymap.jfs", &(em + "\nprint(\"${len(markers)} ${markers[0].name} ${markers[0].bearing}\")\n")) {
        Ok(out) => {
            c.ok(out.trim() == "1 auto_onkel 11.88", &format!("JFScript reads the markers: {}", out.trim()));
        }
        Err(e) => {
            c.ok(false, &format!("JFScript reads the markers: {e}"));
        }
    }
    let mut q3 = sample();
    q3.name = String::from("A \"$x\" \\ b");
    let e = export::jfs(&q3, &checks::check(&q3), "x");
    c.ok(e.contains("let name = \"A \\\"\\$x\\\" \\\\ b\""), "names are escaped for JFScript (\" \\ $)");
}

/// a host for the VM: no functions (the module needs none)
struct NoHost;

impl script::Host for NoHost {
    fn call(&mut self, _cx: &mut script::Cx, _name: &str, _args: &[script::Value]) -> Result<script::Value, script::Fail> {
        Err(script::Fail::Unknown)
    }
}

/// run a JFScript program -> what it printed, or the error
pub fn run_jfs(name: &str, src: &str) -> Result<String, String> {
    let prog = script::compile_named(name, src).map_err(|d| d.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join("; "))?;
    let mut limits = script::Limits::default();
    limits.heap = 256 << 20;
    limits.fuel = 1_000_000_000;
    let mut vm = script::Vm::new(&prog, limits);
    let mut host = NoHost;
    loop {
        match vm.run(&mut host, 10_000_000) {
            script::Status::Done(_) => return Ok(vm.take_output()),
            script::Status::Yielded => continue,
            script::Status::Error(e) => return Err(format!("{e}")),
            _ => return Err(String::from("the script waited")),
        }
    }
}

/// the probe appended to an exported module: what JFScript reads of it
pub const PROBE: &str = "\nprint(\"${version} ${len(streets)} ${len(lanes)} ${len(paths)} ${len(trams)} ${len(rivers)} ${len(squares)} ${len(parcels)} ${len(specials)} ${len(points)} ${len(bridges)} ${streets[0].name} ${parcels[0].front.way} ${rivers[0].widths[2]} ${start.at[1]} ${trams[0].stops[1].along}\")\n";

pub fn script(c: &mut Ctx) {
    let p = sample();
    let src = export::jfs(&p, &checks::check(&p), "probe.citymap");
    match run_jfs("citymap.jfs", &(src + PROBE)) {
        Ok(out) => {
            c.ok(out.trim() == "1 2 1 1 1 1 1 2 1 4 1 Hauptstraße 1 12.0 -90.0 180.0", &format!("JFScript reads the module: {}", out.trim()));
        }
        Err(e) => {
            c.ok(false, &format!("JFScript reads the module: {e}"));
        }
    }
}

pub fn draw(c: &mut Ctx) {
    let p = sample();
    let mut d = match draw::Drawing::new() {
        Ok(d) => d,
        Err(e) => {
            c.ok(false, &format!("a drawing: {e:?}"));
            return;
        }
    };
    let built = d.world(p.world, true).and_then(|_| d.build(&p));
    c.ok(built.is_ok(), &format!("the sample plan's scene: {:?}", built.err()));
    let n = d.s.len();
    c.ok(n > 600, &format!("{n} entities (the grid's lines among them)"));
    let cam = render2d::Camera::new([20.0, 20.0], 0.25);
    let img = draw::image(&mut d.s, &cam, 640, 480);
    let px = |x: u32, y: u32| {
        let i = ((y * 640 + x) * 4) as usize;
        (img[i + 2] as u32) << 16 | (img[i + 1] as u32) << 8 | img[i] as u32
    };
    // the main street at y 0 is screen row 240 + 80 = 320; its carriageway at x 20 (column 320), the brook at x 60
    // (column 480) under the bridge's deck, the brook's water at y 50 (row 120)
    c.ok(px(400, 332) == 0xFB_F9F4, &format!("the carriageway's colour: {:06x}", px(400, 332)));
    c.ok(px(481, 120) == 0x9E_C8E8 || px(484, 120) == 0x9E_C8E8, &format!("the brook's water: {:06x}", px(484, 120)));
    c.ok(px(481, 320) == 0xD4_CFC6, &format!("the bridge's stone deck over it: {:06x}", px(481, 320)));
    let again = draw::image(&mut d.s, &cam, 640, 480);
    c.ok(again == img, "the same scene, the same pixels");
    // picking finds an item through its entities
    let _ = d.s.set_camera(&cam);
    let hit = d.s.pick([20.0, 0.0], 3.0);
    let owner = hit.iter().map(|h| d.owner(h.target.entity)).find(|&o| o != 0).unwrap_or(0);
    c.ok(owner == id_of(&p, "Linie 1") || owner == id_of(&p, "Hauptstraße"), &format!("a pick on the main street finds the tram or the street: {owner}"));
    // an edit draws one item again
    let mut p2 = p.clone();
    let id = id_of(&p2, "Querstraße");
    if let Some(i) = p2.get_mut(id) {
        i.pts[1] = [0.0, 60.0];
    }
    c.ok(d.sync(&p2, id).is_ok() && d.s.len() > n / 2, "an item drawn again (with the street area around it)");
    let hash = draw::fnv(&draw::image(&mut d.s, &cam, 640, 480));
    c.note(&format!("picture FNV-1a {hash:016x} (the same on every target)"));
    // names: two points with names at one place (the second finds no free place and is left out), a street through a
    // square with a stop in its middle, a lane from it: none on another, none on a symbol
    let mut p4 = Plan::new();
    let mut st4 = item(Kind::Street, 0, "Lange Straße", &[[-100.0, 0.0], [100.0, 0.0]]);
    st4.width = 8.0;
    p4.add(st4);
    let mut cross = item(Kind::Lane, 0, "Quergasse", &[[0.0, -80.0], [0.0, -20.0]]);
    cross.width = 3.0;
    p4.add(cross);
    p4.add(item(Kind::Square, 1, "Marktplatz", &[[-30.0, -20.0], [30.0, -20.0], [30.0, 20.0], [-30.0, 20.0]]));
    let tram4 = p4.add(item(Kind::Tram, 0, "", &[[-100.0, 0.0], [100.0, 0.0]]));
    let mut stop4 = item(Kind::Point, POINT_STOP, "Markt", &[[0.0, 0.0]]);
    stop4.line = tram4;
    p4.add(stop4);
    p4.add(item(Kind::Point, 0, "Brunnen am Markt", &[[60.0, 30.0]]));
    p4.add(item(Kind::Point, 1, "Denkmal am Markt", &[[60.0, 30.0]]));
    if let Ok(mut d4) = draw::Drawing::new() {
        let _ = d4.build(&p4);
        let (pairs, discs) = crate::labels::clashes(&d4.placed, &d4.obs);
        let names: Vec<&str> = d4.placed.iter().map(|l| l.text.as_str()).collect();
        c.ok(pairs == 0 && discs == 0 && !d4.placed.iter().any(|l| l.forced), &format!("names clear of each other and of the symbols: {pairs} pairs, {discs} on symbols ({names:?})"));
        let square = d4.placed.iter().find(|l| l.text == "Marktplatz");
        c.ok(square.is_some_and(|l| l.at != [0.0, 0.0]), "the square's name leaves the stop at its middle");
        let lane = d4.placed.iter().find(|l| l.text == "Quergasse");
        c.ok(lane.is_some_and(|l| l.at[1] < -30.0), "the lane's name is not on the crossing");
        let first = d4.placed.clone();
        let _ = d4.build(&p4);
        c.ok(d4.placed == first, "the same plan, the same places");
    }
    // things without length or area: the rest is drawn, the checks and the export go through
    let mut p3 = sample();
    p3.add(item(Kind::Parcel, 0, "", &[[0.0, 200.0], [10.0, 200.0], [20.0, 200.0]]));
    p3.add(item(Kind::Square, 0, "", &[[0.0, 250.0], [0.0, 250.0], [0.0, 250.0]]));
    let mut st = item(Kind::Street, 0, "", &[[5.0, 300.0], [5.0, 300.0]]);
    st.width = 6.0;
    p3.add(st);
    if let Ok(mut d3) = draw::Drawing::new() {
        let _ = d3.build(&p3);
        c.ok(d3.s.len() >= 40, &format!("a plan with degenerate things: {} entities drawn", d3.s.len()));
    }
    let rep = checks::check(&p3);
    let jfs = export::jfs(&p3, &rep, "x");
    c.ok(!rep.findings.is_empty() && jfs.contains("let parcels"), &format!("degenerate things: {} findings, the export", rep.findings.len()));
}

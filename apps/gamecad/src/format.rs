// format -- the .citymap file (docs/GAMECAD.md "Datei", apps/gamecad/README.md "Das Dateiformat"): UTF-8 text, one
// thing per line, so a change to the plan is a small diff in git.  The same plan is written as the same bytes:
// the items in the order of the plan (kind, then id), every property in a fixed order, numbers in metres with two
// decimals, nothing that depends on the machine.
//
//   citymap 1                      the kind of file and its version (2 when it holds a marker)
//   name "Entwurf 1"               the header: the plan's name, the world (x0 y0 x1 y1), the next id to give
//   world -1536.00 -1536.00 1536.00 1536.00
//   next 613
//
//   street 7                       an object: its kind and id, then its properties indented
//     name "Bahnhofstraße"
//     class main
//     width 10.00
//     sidewalk 3.00
//     surface cobble
//     at -470.00 -140.00           its points in order (a river: at x y width)
//     at -300.00 -100.00
//
// The reader takes what the writer writes and a little more (comments with #, blank lines, CRLF, a BOM, any
// indentation, properties in any order, more decimals: rounded to the centimetre), and refuses everything else with
// the line and a reason, never by panicking: bounded numbers, at most MAX_ITEMS objects and MAX_POINTS points each,
// lines of at most MAX_LINE bytes.  A newer version is refused (an older GameCAD would lose what it does not know).
// A file says the lowest version that holds what is in it: 1, or 2 when it has a marker (a point of the kind "marker",
// S17), so a plan without markers stays byte for byte what it was and an older GameCAD still reads it.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};

use crate::model::*;

/// the newest version this GameCAD reads and writes: 2 has markers (S17); GC5's terrain will be version 3
pub const VERSION: u32 = 2;
/// the version that brought markers
pub const VERSION_MARKER: u32 = 2;

/// the lowest version that holds everything in the plan (written in the file's first line)
pub fn version_of(p: &Plan) -> u32 {
    if p.items.iter().any(|i| i.kind == Kind::Point && i.sub == POINT_MARKER) { VERSION_MARKER } else { 1 }
}
/// the file's extension
pub const EXT: &str = "citymap";
/// the longest line the reader takes (bytes)
pub const MAX_LINE: usize = 4096;

/// why a file was refused: its line (1-based; 0: the file as a whole) and the reason (translated)
#[derive(Clone, Debug, PartialEq)]
pub struct ReadError {
    pub line: usize,
    pub msg: String,
}

impl ReadError {
    /// "Zeile 12: …" (translated)
    pub fn text(&self) -> String {
        if self.line == 0 {
            return self.msg.clone();
        }
        tf("Zeile {}: {}", &[&format!("{}", self.line), &self.msg])
    }
}

// ---------------------------------------------------------------- writing

/// a value in metres with two decimals ("-12.50", "0.00")
pub fn num(x: f64) -> String {
    let c = cents(x);
    let a = c.unsigned_abs();
    format!("{}{}.{:02}", if c < 0 { "-" } else { "" }, a / 100, a % 100)
}

/// a number in metres as people read it: two decimals, the decimal comma in German, the point in English (the file and
/// the export keep the point: num)
pub fn shown(x: f64) -> String {
    let s = num(x);
    if ui::i18n::language() == ui::i18n::LANG_DE { s.replace('.', ",") } else { s }
}

/// a string in quotes with \" \\ \n \t escaped
pub fn quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}

/// the file of a plan
pub fn write(p: &Plan) -> String {
    let mut o = String::with_capacity(64 + p.items.len() * 160);
    o.push_str(&format!("citymap {}\n", version_of(p)));
    if !p.name.is_empty() {
        o.push_str(&format!("name {}\n", quote(&p.name)));
    }
    o.push_str(&format!("world {} {} {} {}\n", num(p.world[0]), num(p.world[1]), num(p.world[2]), num(p.world[3])));
    o.push_str(&format!("next {}\n", p.next));
    for it in &p.items {
        o.push('\n');
        write_item(&mut o, it);
    }
    o
}

fn line(o: &mut String, s: &str) {
    o.push_str("  ");
    o.push_str(s);
    o.push('\n');
}

fn write_item(o: &mut String, it: &Item) {
    let info = it.kind.info();
    o.push_str(&format!("{} {}\n", info.token, it.id));
    if !it.name.is_empty() {
        line(o, &format!("name {}", quote(&it.name)));
    }
    if !info.subs.is_empty() {
        line(o, &format!("{} {}", info.sub_key, it.sub_token()));
    }
    match it.kind {
        Kind::Street => {
            line(o, &format!("width {}", num(it.width)));
            line(o, &format!("sidewalk {}", num(it.sidewalk)));
            line(o, &format!("surface {}", SURFACES[it.surface as usize].token));
        }
        Kind::Lane | Kind::Path => {
            line(o, &format!("width {}", num(it.width)));
            line(o, &format!("surface {}", SURFACES[it.surface as usize].token));
        }
        Kind::Railway => {
            line(o, &format!("tracks {}", it.tracks));
            line(o, &format!("width {}", num(it.width)));
        }
        Kind::Square => line(o, &format!("surface {}", SURFACES[it.surface as usize].token)),
        Kind::Parcel => {
            line(o, &format!("floors {} {}", it.floors[0], it.floors[1]));
            if it.build != [0; 4] {
                let mut s = String::from("build");
                for (k, b) in it.build.iter().enumerate() {
                    if *b > 0 {
                        s.push_str(&format!(" {} {}", BUILDS[k].token, b));
                    }
                }
                line(o, &s);
            }
            line(o, &format!("roof {}", ROOFS[it.roof as usize].token));
            if let Some(f) = it.front {
                line(o, &format!("front {f}"));
            }
        }
        Kind::Wall => {
            line(o, &format!("height {}", num(it.width)));
            if it.closed {
                line(o, "closed");
            }
        }
        Kind::Point => {
            if cents(it.angle) != 0 {
                line(o, &format!("angle {}", num(it.angle)));
            }
            if it.line != 0 {
                line(o, &format!("line {}", it.line));
            }
        }
        Kind::Bridge => {
            line(o, &format!("width {}", num(it.width)));
            if it.way != 0 {
                line(o, &format!("way {}", it.way));
            }
            if it.water != 0 {
                line(o, &format!("water {}", it.water));
            }
        }
        _ => {}
    }
    if it.kind.is_way() && it.open != 0 {
        line(o, match it.open {
            OPEN_START => "open start",
            OPEN_END => "open end",
            _ => "open both",
        });
    }
    if it.kind.is_way() && cents(it.radius) != 0 {
        line(o, &format!("radius {}", num(it.radius)));
    }
    if it.kind == Kind::Block {
        if it.pwidths != [0.0, 0.0] || cents(it.pdepth) != 0 {
            line(o, &format!("parcels {} {} {}", num(it.pwidths[0]), num(it.pwidths[1]), num(it.pdepth)));
        }
        if it.seed != 0 {
            line(o, &format!("seed {}", it.seed));
        }
    }
    if it.derived && matches!(it.kind, Kind::Block | Kind::Parcel | Kind::Special | Kind::Bridge) {
        line(o, "derived");
    }
    for (k, p) in it.pts.iter().enumerate() {
        if it.kind == Kind::River {
            line(o, &format!("at {} {} {}", num(p[0]), num(p[1]), num(it.width_at(k))));
        } else {
            line(o, &format!("at {} {}", num(p[0]), num(p[1])));
        }
    }
}

// ---------------------------------------------------------------- reading

/// the tokens of a line: words and quoted strings (unescaped)
fn tokens(s: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(&c) = it.peek() {
        if c == ' ' || c == '\t' {
            it.next();
            continue;
        }
        if c == '"' {
            it.next();
            let mut w = String::new();
            let mut closed = false;
            while let Some(c) = it.next() {
                match c {
                    '"' => {
                        closed = true;
                        break;
                    }
                    '\\' => match it.next() {
                        Some('"') => w.push('"'),
                        Some('\\') => w.push('\\'),
                        Some('n') => w.push('\n'),
                        Some('t') => w.push('\t'),
                        Some('r') => w.push('\r'),
                        _ => return Err(String::from(t("unbekannte Escape-Folge im Text (erlaubt: \\\" \\\\ \\n \\t \\r)"))),
                    },
                    _ => w.push(c),
                }
            }
            if !closed {
                return Err(String::from(t("der Text in Anführungszeichen ist nicht geschlossen")));
            }
            out.push(w);
            continue;
        }
        let mut w = String::new();
        while let Some(&c) = it.peek() {
            if c == ' ' || c == '\t' {
                break;
            }
            if c == '"' {
                return Err(String::from(t("ein Anführungszeichen mitten in einem Wort")));
            }
            w.push(c);
            it.next();
        }
        out.push(w);
    }
    Ok(out)
}

/// a decimal number in metres -> whole centimetres (more decimals rounded half away from zero); no exponents, no
/// infinities, at most MAX_COORD
pub fn parse_cents(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let (neg, rest) = match b.first() {
        Some(b'-') => (true, &b[1..]),
        Some(b'+') => (false, &b[1..]),
        _ => (false, b),
    };
    let (ip, fp) = match rest.iter().position(|&c| c == b'.') {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest, &rest[rest.len()..]),
    };
    if ip.is_empty() && fp.is_empty() {
        return None;
    }
    if ip.len() > 9 || fp.len() > 12 || !ip.iter().all(u8::is_ascii_digit) || !fp.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut v: i64 = 0;
    for &d in ip {
        v = v * 10 + (d - b'0') as i64;
    }
    let mut c = v * 100;
    let d0 = fp.first().map_or(0, |d| (d - b'0') as i64);
    let d1 = fp.get(1).map_or(0, |d| (d - b'0') as i64);
    c += d0 * 10 + d1;
    if fp.get(2).is_some_and(|&d| d >= b'5') {
        c += 1;
    }
    if c > (MAX_COORD * 100.0) as i64 {
        return None;
    }
    Some(if neg { -c } else { c })
}

fn metres(s: &str) -> Result<f64, String> {
    parse_cents(s).map(|c| c as f64 / 100.0).ok_or_else(|| tf("„{}“ ist keine Zahl in Metern (etwa 12.50)", &[&clip(s)]))
}

fn whole(s: &str, max: u64) -> Result<u64, String> {
    let ok = !s.is_empty() && s.len() <= 10 && s.bytes().all(|c| c.is_ascii_digit());
    let v = if ok { s.parse::<u64>().ok() } else { None };
    match v {
        Some(v) if v <= max => Ok(v),
        _ => Err(tf("„{}“ ist keine ganze Zahl von 0 bis {}", &[&clip(s), &format!("{max}")])),
    }
}

/// a token shortened for a message
fn clip(s: &str) -> String {
    let mut o: String = s.chars().take(24).collect();
    if s.chars().count() > 24 {
        o.push('…');
    }
    o
}

fn sub_of(subs: &[Sub], s: &str) -> Result<u8, String> {
    match subs.iter().position(|x| x.token == s) {
        Some(i) => Ok(i as u8),
        None => {
            let names: Vec<&str> = subs.iter().map(|x| x.token).collect();
            Err(tf("„{}“ ist keine der Arten {}", &[&clip(s), &names.join(", ")]))
        }
    }
}

/// what an object's lines said so far
struct Building {
    item: Item,
    line: usize,
    seen: Vec<&'static str>,
}

/// read a .citymap file
pub fn read(bytes: &[u8]) -> Result<Plan, ReadError> {
    let err = |line: usize, msg: String| ReadError { line, msg };
    let text = match core::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => {
            let at = e.valid_up_to();
            let line = bytes[..at].iter().filter(|&&c| c == b'\n').count() + 1;
            return Err(err(line, String::from(t("kein gültiges UTF-8"))));
        }
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut plan = Plan::new();
    let mut version_seen = false;
    let mut version = 1u64;
    let mut cur: Option<Building> = None;
    let mut header_seen: Vec<&'static str> = Vec::new();
    let mut next_given: Option<u32> = None;
    let mut ids: Vec<u32> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut points_total = 0usize;
    for (n, raw) in text.split('\n').enumerate() {
        let ln = n + 1;
        if raw.len() > MAX_LINE {
            return Err(err(ln, tf("die Zeile ist länger als {} Bytes", &[&format!("{MAX_LINE}")])));
        }
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let trimmed = raw.trim_matches(|c| c == ' ' || c == '\t');
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indented = raw.starts_with(' ') || raw.starts_with('\t');
        let tok = tokens(trimmed).map_err(|m| err(ln, m))?;
        let Some(key) = tok.first() else { continue };
        let key = key.as_str();
        let args = &tok[1..];
        if !version_seen {
            if key != "citymap" || indented {
                return Err(err(ln, String::from(t("keine citymap-Datei: die erste Zeile muss „citymap 1“ sein"))));
            }
            let v = args.first().map(|a| whole(a, 1_000_000)).ok_or_else(|| err(ln, String::from(t("die Version fehlt"))))?.map_err(|m| err(ln, m))?;
            if v == 0 {
                return Err(err(ln, String::from(t("Version 0 gibt es nicht"))));
            }
            if v > VERSION as u64 {
                return Err(err(ln, tf("die Datei hat Version {}, dieses GameCAD liest bis Version {}: bitte ein neueres GameCAD nehmen", &[&format!("{v}"), &format!("{VERSION}")])));
            }
            if args.len() > 1 {
                return Err(err(ln, String::from(t("nach der Version steht noch etwas"))));
            }
            version = v;
            version_seen = true;
            continue;
        }
        if indented {
            let Some(b) = cur.as_mut() else {
                return Err(err(ln, String::from(t("eine eingerückte Zeile ohne Objekt davor"))));
            };
            prop(b, key, args, &mut points_total).map_err(|m| err(ln, m))?;
            continue;
        }
        // a header line or a new object: the one before is finished
        if let Some(b) = cur.take() {
            items.push(finish(b).map_err(|(l, m)| err(l, m))?);
        }
        if let Some(kind) = Kind::of_token(key) {
            if args.len() != 1 {
                return Err(err(ln, tf("nach „{}“ gehört genau eine Nummer", &[key])));
            }
            let id = whole(&args[0], 1_000_000_000).map_err(|m| err(ln, m))? as u32;
            if id == 0 {
                return Err(err(ln, String::from(t("die Nummer 0 ist keine gültige Nummer"))));
            }
            if ids.contains(&id) {
                return Err(err(ln, tf("die Nummer {} kommt zweimal vor", &[&format!("{id}")])));
            }
            if items.len() >= MAX_ITEMS {
                return Err(err(ln, tf("mehr als {} Objekte", &[&format!("{MAX_ITEMS}")])));
            }
            ids.push(id);
            let mut item = Item::new(kind, 0);
            item.id = id;
            // (the defaults of Item::new are for drawing; a file says everything it means)
            item.width = 0.0;
            item.sidewalk = 0.0;
            item.surface = 0;
            item.tracks = 0;
            item.floors = [0, 0];
            item.build = [0; 4];
            item.radius = 0.0;
            cur = Some(Building { item, line: ln, seen: Vec::new() });
            continue;
        }
        let once = |h: &mut Vec<&'static str>, k: &'static str| -> Result<(), ReadError> {
            if h.contains(&k) {
                return Err(err(ln, tf("„{}“ steht zweimal im Kopf", &[k])));
            }
            h.push(k);
            Ok(())
        };
        match key {
            "name" => {
                once(&mut header_seen, "name")?;
                plan.name = name_of(args).map_err(|m| err(ln, m))?;
            }
            "world" => {
                once(&mut header_seen, "world")?;
                if args.len() != 4 {
                    return Err(err(ln, String::from(t("„world“ braucht vier Zahlen: x0 y0 x1 y1"))));
                }
                let mut w = [0.0; 4];
                for (k, a) in args.iter().enumerate() {
                    w[k] = metres(a).map_err(|m| err(ln, m))?;
                }
                if w[0] >= w[2] || w[1] >= w[3] {
                    return Err(err(ln, String::from(t("die Welt braucht x0 < x1 und y0 < y1"))));
                }
                plan.world = w;
            }
            "next" => {
                once(&mut header_seen, "next")?;
                if args.len() != 1 {
                    return Err(err(ln, String::from(t("„next“ braucht eine Zahl"))));
                }
                next_given = Some(whole(&args[0], 1_000_000_001).map_err(|m| err(ln, m))? as u32);
            }
            _ => return Err(err(ln, tf("„{}“ ist keine Art von Objekt und keine Angabe des Kopfs", &[&clip(key)]))),
        }
    }
    if !version_seen {
        return Err(err(0, String::from(t("die Datei ist leer oder keine citymap-Datei"))));
    }
    if let Some(b) = cur.take() {
        items.push(finish(b).map_err(|(l, m)| err(l, m))?);
    }
    // (S17) a marker needs version 2: a file of version 1 with one was not written by GameCAD
    if version < VERSION_MARKER as u64 {
        if let Some(m) = items.iter().find(|i| i.kind == Kind::Point && i.sub == POINT_MARKER) {
            return Err(err(0, tf("die Markierung {} braucht Version {} der Datei, die Datei hat Version {}", &[&format!("{}", m.id), &format!("{VERSION_MARKER}"), &format!("{version}")])));
        }
    }
    let max_id = ids.iter().copied().max().unwrap_or(0);
    plan.next = next_given.unwrap_or(0).max(max_id + 1);
    items.sort_by_key(|i| (i.kind, i.id));
    plan.items = items;
    Ok(plan)
}

fn name_of(args: &[String]) -> Result<String, String> {
    if args.len() != 1 {
        return Err(String::from(t("ein Name steht in Anführungszeichen")));
    }
    let n = &args[0];
    if n.chars().count() > MAX_NAME {
        return Err(tf("ein Name hat höchstens {} Zeichen", &[&format!("{MAX_NAME}")]));
    }
    if n.chars().any(|c| c.is_control()) {
        return Err(String::from(t("ein Name ohne Steuerzeichen (Zeilenumbruch, Tabulator)")));
    }
    Ok(n.clone())
}

/// one property line of an object
fn prop(b: &mut Building, key: &str, args: &[String], points_total: &mut usize) -> Result<(), String> {
    let kind = b.item.kind;
    let info = kind.info();
    let it = &mut b.item;
    // which keys this kind has (`at` may repeat)
    let has = |k: &str| -> bool {
        match k {
            "name" | "at" => true,
            "width" => matches!(kind, Kind::Street | Kind::Lane | Kind::Path | Kind::Railway | Kind::Bridge),
            "sidewalk" => kind == Kind::Street,
            "surface" => matches!(kind, Kind::Street | Kind::Lane | Kind::Path | Kind::Square),
            "open" => kind.is_way(),
            "tracks" => kind == Kind::Railway,
            "floors" | "build" | "roof" | "front" => kind == Kind::Parcel,
            "derived" => matches!(kind, Kind::Block | Kind::Parcel | Kind::Special | Kind::Bridge),
            "radius" => kind.is_way(),
            "parcels" | "seed" => kind == Kind::Block,
            "height" | "closed" => kind == Kind::Wall,
            "angle" | "line" => kind == Kind::Point,
            "way" | "water" => kind == Kind::Bridge,
            _ => !info.subs.is_empty() && k == info.sub_key,
        }
    };
    if !has(key) {
        return Err(tf("„{}“ gibt es bei „{}“ nicht", &[&clip(key), info.token]));
    }
    const KEYS: [&str; 23] = ["name", "width", "sidewalk", "surface", "open", "tracks", "floors", "build", "roof", "front", "derived", "height", "closed",
                              "angle", "line", "way", "water", "class", "kind", "use", "radius", "parcels", "seed"];
    if key != "at" {
        let k = KEYS.iter().copied().find(|x| *x == key).unwrap_or("?");
        if b.seen.contains(&k) {
            return Err(tf("„{}“ steht zweimal", &[k]));
        }
        b.seen.push(k);
    }
    let one = |args: &[String]| -> Result<String, String> {
        if args.len() != 1 {
            return Err(tf("„{}“ braucht genau einen Wert", &[&clip(key)]));
        }
        Ok(args[0].clone())
    };
    let width = |s: &str| -> Result<f64, String> {
        let w = metres(s)?;
        if !(0.0..=MAX_WIDTH).contains(&w) {
            return Err(tf("eine Breite von 0 bis {} m", &[&format!("{}", MAX_WIDTH as u32)]));
        }
        Ok(w)
    };
    match key {
        "name" => it.name = name_of(args)?,
        "at" => {
            let n = if kind == Kind::River { 3 } else { 2 };
            if args.len() != n {
                return Err(if n == 3 { String::from(t("„at“ braucht bei einem Fluss x, y und die Breite")) } else { String::from(t("„at“ braucht x und y")) });
            }
            if it.pts.len() >= MAX_POINTS {
                return Err(tf("mehr als {} Punkte", &[&format!("{MAX_POINTS}")]));
            }
            *points_total += 1;
            if *points_total > 4 * MAX_POINTS {
                return Err(tf("mehr als {} Punkte in der Datei", &[&format!("{}", 4 * MAX_POINTS)]));
            }
            let p = [metres(&args[0])?, metres(&args[1])?];
            it.pts.push(p);
            if n == 3 {
                let w = width(&args[2])?;
                if w <= 0.0 {
                    return Err(String::from(t("ein Fluss ist an jedem Punkt breiter als 0")));
                }
                it.widths.push(w);
            }
        }
        "width" => it.width = width(&one(args)?)?,
        "height" => it.width = width(&one(args)?)?,
        "sidewalk" => it.sidewalk = width(&one(args)?)?,
        "surface" => it.surface = sub_of(&SURFACES, &one(args)?)?,
        "open" => {
            it.open = match one(args)?.as_str() {
                "start" => OPEN_START,
                "end" => OPEN_END,
                "both" => OPEN_START | OPEN_END,
                _ => return Err(String::from(t("„open“ ist start, end oder both"))),
            }
        }
        "tracks" => {
            let n = whole(&one(args)?, 8)?;
            if n == 0 {
                return Err(String::from(t("eine Bahn hat mindestens ein Gleis")));
            }
            it.tracks = n as u8;
        }
        "floors" => {
            if args.len() != 2 {
                return Err(String::from(t("„floors“ braucht zwei Zahlen: von und bis")));
            }
            let a = whole(&args[0], MAX_FLOORS as u64)? as u8;
            let z = whole(&args[1], MAX_FLOORS as u64)? as u8;
            if a == 0 || a > z {
                return Err(String::from(t("Geschosse: von mindestens 1 und nicht über bis")));
            }
            it.floors = [a, z];
        }
        "build" => {
            if args.is_empty() || args.len() % 2 != 0 {
                return Err(String::from(t("„build“ braucht Paare aus Bauweise und Anteil (timber 60 plaster 40)")));
            }
            let mut sum = 0u32;
            for pair in args.chunks(2) {
                let k = sub_of(&BUILDS, &pair[0])? as usize;
                let v = whole(&pair[1], 100)? as u8;
                if it.build[k] != 0 {
                    return Err(tf("„{}“ steht zweimal", &[BUILDS[k].token]));
                }
                if v == 0 {
                    return Err(String::from(t("ein Anteil ist größer als 0")));
                }
                it.build[k] = v;
                sum += v as u32;
            }
            if sum != 100 {
                return Err(tf("die Anteile ergeben {} statt 100", &[&format!("{sum}")]));
            }
        }
        "roof" => it.roof = sub_of(&ROOFS, &one(args)?)?,
        "front" => it.front = Some(whole(&one(args)?, MAX_POINTS as u64)? as u32),
        "derived" | "closed" => {
            if !args.is_empty() {
                return Err(tf("nach „{}“ steht nichts", &[&clip(key)]));
            }
            if key == "derived" {
                it.derived = true;
            } else {
                it.closed = true;
            }
        }
        "angle" => {
            let a = metres(&one(args)?)?;
            if !(-360.0..=360.0).contains(&a) {
                return Err(String::from(t("ein Winkel von -360 bis 360 Grad")));
            }
            it.angle = a;
        }
        "line" => it.line = whole(&one(args)?, 1_000_000_000)? as u32,
        "radius" => {
            let r = metres(&one(args)?)?;
            if !(0.0..=100.0).contains(&r) {
                return Err(String::from(t("ein Eckradius von 0 bis 100 m")));
            }
            it.radius = r;
        }
        "parcels" => {
            if args.len() != 3 {
                return Err(String::from(t("„parcels“ braucht drei Zahlen: die schmalste und die breiteste Front und die Tiefe")));
            }
            let (a, b, d) = (metres(&args[0])?, metres(&args[1])?, metres(&args[2])?);
            if !(a >= 0.0 && a <= b && b <= 200.0 && (0.0..=200.0).contains(&d)) {
                return Err(String::from(t("Parzellen: Fronten von 0 bis 200 m, die schmalste nicht breiter als die breiteste, die Tiefe bis 200 m")));
            }
            it.pwidths = [a, b];
            it.pdepth = d;
        }
        "seed" => it.seed = whole(&one(args)?, u32::MAX as u64)? as u32,
        "way" => it.way = whole(&one(args)?, 1_000_000_000)? as u32,
        "water" => it.water = whole(&one(args)?, 1_000_000_000)? as u32,
        _ => it.sub = sub_of(info.subs, &one(args)?)?,
    }
    Ok(())
}

/// an object is complete: its points fit its form, its values their kind
fn finish(b: Building) -> Result<Item, (usize, String)> {
    let Building { item: it, line: ln, seen } = b;
    let e = |m: String| Err((ln, m));
    let n = it.pts.len();
    match it.kind {
        Kind::Bridge if n != 2 => return e(String::from(t("eine Brücke hat genau zwei Punkte („at“): ihren Anfang und ihr Ende"))),
        Kind::Point if n != 1 => return e(String::from(t("ein Punkt hat genau ein „at“"))),
        _ => {}
    }
    match it.form() {
        Form::Line if n < 2 => return e(String::from(t("eine Linie hat mindestens zwei Punkte („at“)"))),
        Form::Area if n < 3 => return e(String::from(t("eine Fläche hat mindestens drei Punkte („at“)"))),
        _ => {}
    }
    let need = |k: &str| seen.contains(&k);
    let missing = |k: &str| Err((ln, tf("„{}“ fehlt", &[k])));
    match it.kind {
        Kind::Street | Kind::Lane | Kind::Path | Kind::Railway | Kind::Bridge if !need("width") => return missing("width"),
        Kind::Wall if !need("height") => return missing("height"),
        Kind::Railway if !need("tracks") => return missing("tracks"),
        Kind::Parcel if !need("floors") => return missing("floors"),
        _ => {}
    }
    if matches!(it.kind, Kind::Street | Kind::Lane | Kind::Path | Kind::Railway | Kind::Bridge) && it.width <= 0.0 {
        return e(String::from(t("die Breite ist größer als 0")));
    }
    if let Some(f) = it.front {
        if f as usize >= n {
            return e(tf("die Vorderseite {} gibt es nicht: die Fläche hat {} Kanten", &[&format!("{f}"), &format!("{n}")]));
        }
    }
    let mut it = it;
    it.normalize();
    Ok(it)
}

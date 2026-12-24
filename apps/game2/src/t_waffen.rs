// t_waffen -- (Munster) game2 --test waffen: the player's weapons as their files describe them (game2_core handwaffen.rs, content/waffen/WAFFE.md)
//
//   alle      all of them read, in the inventory's order, with the names and lengths of the user's list and the moving parts it names for each;
//             what the game needs of them: a sight that looks forward along the barrel's side, the muzzle on the axis it fires along, the left
//             hand ahead of the right, the hold below the eye, the magazine's joint where a magazine is
//   kaputt    the checks of reading fail on broken copies of the G95's file (each break by itself), so they can find a wrong file

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::handwaffen::{Bewegung, Handwaffe, DATEIEN};

use crate::Ctx;

/// the user's list: name shown, length (m; J4FF's models are up to a twentieth off, the hammer of a pistol counted), the outer parts that move in the game's animations (the grip stock of the Stinger is the group waffe)
const LISTE: &[(&str, f64, &[&str])] = &[
    ("G95", 0.89, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("G36", 1.00, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("M4A1", 0.84, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("MP7A2", 0.64, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("MG5", 1.19, &["verschluss", "ladehebel", "deckel", "gurt", "abzug", "sicherung", "lauf", "zweibein"]),
    ("G28", 1.05, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "zweibein", "zielfernrohr"]),
    ("HK69A1", 0.67, &["lauf", "abzug", "sicherung", "visier"]),
    ("Panzerfaust 3", 1.20, &["rohr", "geschoss", "visier", "abzug"]),
    ("FIM-92 Stinger", 1.50, &["rohr", "rakete", "visier", "batterie"]),
    // (the model list)
    ("AK-12", 0.94, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "schaft"]),
    ("PKP Petscheneg", 1.19, &["verschluss", "ladehebel", "deckel", "gurt", "magazin", "abzug", "sicherung", "zweibein"]),
    ("P8", 0.194, &["verschluss", "fang", "abzug", "schlagstueck", "sicherung", "magazin"]),
    ("M870", 1.05, &["verschluss", "vorderschaft", "ladeklappe", "abzug", "sicherung"]),
    ("M1014", 1.01, &["verschluss", "ladehebel", "ladeklappe", "abzug", "sicherung", "schaft"]),
    ("G95SD", 1.05, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("MP7SD", 0.805, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("RGW 90", 0.90, &["rohr", "geschoss", "visier", "abzug", "vordergriff"]),
    ("RPG-29", 1.85, &["rohr", "geschoss", "visier", "abzug"]),
    ("9K338 Igla-S", 1.58, &["rohr", "rakete", "visier", "batterie", "abzug"]),
    ("HK416 F", 0.90, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("AK-74M", 0.94, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "schaft"]),
    ("L85A3", 0.78, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin"]),
    ("HK416 F SD", 1.05, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("M4A1 SD", 1.00, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("AK-12 SD", 1.10, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "schaft"]),
    ("L85A3 SD", 0.95, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin"]),
    ("Maljuk SD", 0.79, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin"]),
    ("Mk 18 CQBR", 0.68, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("PP-2000", 0.58, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("AKS-74U", 0.73, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "schaft"]),
    ("L22A2", 0.59, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin"]),
    ("HK416 F-C", 0.75, &["verschluss", "ladehebel", "fang", "abzug", "sicherung", "magazin", "schaft"]),
    ("M240B", 1.26, &["verschluss", "ladehebel", "deckel", "gurt", "abzug", "sicherung", "lauf", "zweibein"]),
    ("PKM", 1.19, &["verschluss", "ladehebel", "deckel", "gurt", "magazin", "abzug", "sicherung", "lauf", "zweibein"]),
    ("L7A2 GPMG", 1.23, &["verschluss", "ladehebel", "deckel", "gurt", "abzug", "sicherung", "lauf", "zweibein"]),
    ("MAG 58", 1.26, &["verschluss", "ladehebel", "deckel", "gurt", "abzug", "sicherung", "lauf", "zweibein"]),
    ("M110A1", 1.03, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "zweibein", "zielfernrohr"]),
    ("SWDM", 1.14, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "zweibein", "zielfernrohr"]),
    ("UAR-10", 1.05, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "zweibein", "zielfernrohr"]),
    ("L129A1", 0.99, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "zweibein", "zielfernrohr"]),
    ("SCAR-H PR", 1.07, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "zweibein", "zielfernrohr"]),
    ("Saiga-12K", 0.97, &["verschluss", "ladehebel", "abzug", "sicherung", "magazin", "schaft"]),
    ("M17", 0.203, &["verschluss", "fang", "abzug", "sicherung", "magazin"]),
    ("MP-443 Gratsch", 0.198, &["verschluss", "fang", "abzug", "schlagstueck", "sicherung", "magazin"]),
    ("Fort-17", 0.180, &["verschluss", "fang", "abzug", "schlagstueck", "sicherung", "magazin"]),
    ("L131A1", 0.203, &["verschluss", "fang", "abzug", "magazin"]),
    ("Glock 17 FR", 0.203, &["verschluss", "fang", "abzug", "magazin"]),
    ("M320 GLM", 0.57, &["lauf", "geschoss", "vordergriff", "visier", "abzug", "sicherung", "schaft"]),
    ("L123A3", 0.64, &["lauf", "geschoss", "visier", "abzug", "sicherung", "schaft"]),
    ("HK269 F", 0.57, &["lauf", "geschoss", "visier", "vordergriff", "abzug", "sicherung", "schaft"]),
    ("GP-34", 0.94, &["geschoss", "visier", "abzug", "sicherung"]),
    ("GP-25", 0.94, &["geschoss", "visier", "abzug", "sicherung"]),
    ("AT4 CS", 1.02, &["rohr", "geschoss", "visier", "abzug"]),
    ("FGM-148 Javelin", 1.20, &["rohr", "rakete", "batterie", "visier", "abzug"]),
    ("RPG-7W", 1.31, &["geschoss", "visier", "abzug"]),
    ("NLAW", 1.02, &["rohr", "geschoss", "visier", "abzug"]),
    ("Piorun", 1.58, &["rohr", "rakete", "visier", "batterie", "abzug"]),
    ("Starstreak HVM", 1.40, &["rohr", "rakete", "visier", "batterie", "abzug"]),
];

pub fn run(c: &mut Ctx) {
    alle(c);
    kaputt(c);
}

fn alle(c: &mut Ctx) {
    let w = match Handwaffe::alle() {
        Ok(w) => w,
        Err(e) => {
            c.check(false, || format!("die Waffen lesen: {e}"));
            return;
        }
    };
    c.check(w.len() == LISTE.len(), || format!("{} Waffen statt {}", w.len(), LISTE.len()));
    for (a, &(name, laenge, teile)) in w.iter().zip(LISTE) {
        c.check(a.name == name && (a.laenge - laenge).abs() < 0.08 * laenge, || format!("{}: {} {} statt {name} {laenge}", a.datei, a.name, a.laenge));
        let namen: Vec<&str> = a.gelenke.iter().map(|g| g.name.as_str()).collect();
        c.check(namen.len() == teile.len() && teile.iter().all(|t| namen.contains(t)), || format!("{name}: die Gelenke {namen:?} statt {teile:?}"));
        // (the sight's line runs forward beside the barrel within 12 cm, over it, or up to 16 cm beside a thick tube and a little lower: the Javelin's sight hangs at its left; through a scope or a red dot no more than 1 degree off the axis, a launcher's leaf sight up to 7)
        for v in &a.visiere {
            let d = (v.ziel - v.auge).normalize_or_zero();
            let neben = v.auge.x - a.muendung.x;
            let schief = if v.name == "Klappvisier" { 0.125 } else { 0.02 };
            c.check(d.z > 0.99 && physics::math::sqrt(d.x * d.x + d.y * d.y) <= schief && (neben.abs() < 0.12 && v.auge.y > a.muendung.y || neben > 0.10 && neben < 0.16 && v.auge.y > a.muendung.y - 0.06), || format!("{name}: das Visier {} sieht nicht nach vorn über den Lauf", v.name));
        }
        // (at a pistol the left hand lies around the right one's fingers, at the RPG-7W round the second grip behind it, at the Javelin round the sight's other grip)
        let vorn = if a.ohne_schaft { 0.04 } else { 0.05 };
        c.check((a.hand_l.z > vorn || a.hand_l.length() > 0.12) && a.halten.x < 0.0 && a.halten.y < 0.0 && a.halten.z > 0.15, || format!("{name}: die linke Hand liegt nicht vor der rechten, oder sie hält die Waffe nicht unten rechts vor dem Auge"));
        if let Some(m) = a.gelenk("magazin") {
            c.check(m.an == "waffe" && m.bewegung == Bewegung::Schub && m.achse.y < -0.9 && a.magazin > 1, || format!("{name}: das Magazin fällt nicht nach unten heraus"));
        }
        c.check(a.gurt == a.art.starts_with("Maschinengewehr"), || format!("{name}: gegurtet sind nur die Maschinengewehre"));
        c.check((a.schrot > 0 && a.gelenk("magazin").is_none()) == (a.je_patrone > 0.0) && (a.schrot > 0) == (a.art == "Flinte") && a.ohne_schaft == (a.art == "Pistole"), || format!("{name}: Schrot, Röhre oder Schaft passen nicht zu {}", a.art));
    }
    let mut dateien: Vec<&str> = w.iter().map(|a| a.datei).collect();
    dateien.sort_unstable();
    dateien.dedup();
    c.check(dateien.len() == DATEIEN.len(), || String::from("zwei Waffen mit derselben Datei"));
    c.note(&format!("{} Waffen, {} Gelenke", w.len(), w.iter().map(|a| a.gelenke.len()).sum::<usize>()));
}

fn kaputt(c: &mut Ctx) {
    let g95 = DATEIEN[0].1;
    c.check(Handwaffe::aus("g95", g95).is_ok(), || String::from("G95: die heile Datei"));
    let brueche: [(&str, &str, &str); 9] = [
        ("FEUER ohne sicher", "let FEUER = [\"sicher\", \"einzel\", \"dauer\"]", "let FEUER = [\"einzel\", \"dauer\"]"),
        ("ein Gelenk an einem, das es nicht gibt", "{name: \"fang\", an: \"waffe\"", "{name: \"fang\", an: \"klappe\""),
        ("eine Achse, die kein Einheitsvektor ist", "achse: [0, -1, 0]", "achse: [0, -2, 0]"),
        ("0 nicht zwischen von und bis", "achse: [0, 0, 1], art: \"schub\", von: 0, bis: 0.060", "achse: [0, 0, 1], art: \"schub\", von: 0.01, bis: 0.060"),
        ("das Ziel hinter dem Auge", "ziel: [0.0, 0.1265, 0.100]", "ziel: [0.0, 0.1265, -0.200]"),
        ("zu wenige Stellungen der Sicherung", "let SICHERUNG = [0, 90, 180]", "let SICHERUNG = [0, 90]"),
        ("eine Länge, zu der Mündung und Schulter nicht passen", "let LAENGE = 0.889", "let LAENGE = 0.70"),
        // ((military wave 2) what is carried, how far it scatters)
        ("eine Streuung von 20 mrad", "let STREUUNG = 0.35", "let STREUUNG = 20"),
        ("kein Vorrat", "let VORRAT = 6", "let VORAT = 6"),
    ];
    for (was, alt, neu) in brueche {
        c.check(g95.contains(alt), || format!("G95: \"{alt}\" steht nicht mehr in der Datei"));
        let r = Handwaffe::aus("g95", &g95.replacen(alt, neu, 1));
        c.check(r.is_err(), || format!("G95 mit {was}: nicht bemerkt"));
    }
}

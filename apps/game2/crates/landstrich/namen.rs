//! Names for mountains, waters and landscapes: put together from words, none of them a real place's as far as the lists here know.

use crate::landschaft::Form;
use crate::rng::Rng;
use crate::seen::Seeart;
use alloc::collections::BTreeSet;
use alloc::string::String;

/// (the names stay different from each other)
pub struct Namen {
    pub rng: Rng,
    da: BTreeSet<String>,
}

const FLUSS_A: [&str; 40] = [
    "Al", "Ar", "Ber", "Bro", "Dal", "Dar", "El", "Er", "Fal", "Fer", "Gal", "Gel", "Hal", "Har", "Hel", "Il", "Jas", "Kal", "Kar", "Lan", "Lar", "Mal", "Mel", "Mor", "Nar", "Nel", "Or", "Pel", "Ral", "Rau", "Sal", "Schwar", "Sel", "Tal", "Tar", "Tel", "Ul",
    "Var", "Wel", "Zar",
];
const FLUSS_B: [&str; 24] = ["be", "bach", "da", "de", "del", "der", "ga", "ge", "la", "lach", "le", "ma", "me", "na", "nach", "nau", "ne", "ra", "rach", "sa", "se", "sel", "ta", "ze"];
const BACH_A: [&str; 56] = [
    "Erlen", "Mühl", "Schwarz", "Weiden", "Stein", "Forellen", "Krebs", "Otter", "Rohr", "Wolfs", "Hirsch", "Eichen", "Birken", "Moor", "Sand", "Kalten", "Lauter", "Rot", "Weiß", "Grün", "Silber", "Kupfer", "Eisen", "Salz", "Biber", "Dachs", "Fuchs", "Reiher",
    "Kloster", "Kirchen", "Wiesen", "Wald", "Heide", "Hasel", "Linden", "Eschen", "Schilf", "Tief", "Klein", "Alten", "Breiten", "Krummen", "Trüben", "Hellen", "Hohen", "Nonnen", "Müller", "Köhler", "Schäfer", "Hammer", "Schmiede", "Ziegel", "Raben", "Kranich",
    "Teufels", "Mai",
];
const SEE_A: [&str; 40] = [
    "Schilf", "Kranich", "Hecht", "Barsch", "Aal", "Reiher", "Schwanen", "Kloster", "Wolfs", "Tiefen", "Mönchs", "Burg", "Eichen", "Birken", "Heiden", "Fischer", "Nixen", "Rohr", "Seerosen", "Bernstein", "Adler", "Milan", "Glas", "Spiegel", "Nebel", "Dorn", "Linden",
    "Wild", "Hirsch", "Falken", "Ritter", "Räuber", "Glocken", "Stech", "Laub", "Sommer", "Winter", "Stein", "Moos", "Otter",
];
const BERG_A: [&str; 60] = [
    "Raben", "Wolfs", "Eber", "Kahl ", "Hoh ", "Adler", "Falken", "Geier", "Bären", "Hirsch", "Donners", "Teufels", "Hexen", "Nebel", "Wetter", "Sonnen", "Stern", "Eulen", "Drachen", "Eisen", "Silber", "Kohl", "Buchen", "Tannen", "Fichten", "Eichen", "Stein",
    "Königs", "Bischofs", "Grenz", "Galgen", "Wart", "Hünen", "Riesen", "Zwerg", "Einsiedler", "Köhler", "Jäger", "Schäfer", "Auer", "Hahnen", "Reh", "Luchs", "Marder", "Kuckucks", "Schnee", "Frost", "Wind", "Sturm", "Blau ", "Schwarz ", "Rot ", "Spitz ",
    "Breit ", "Rund ", "Alt ", "Groß ", "Klein ", "Lang ", "Öd ",
];
const BERG_B: [&str; 12] = ["berg", "kopf", "stein", "kuppe", "höhe", "fels", "rücken", "hübel", "knüll", "buck", "bühl", "kulm"];
const ALPEN_B: [&str; 9] = ["horn", "spitze", "kogel", "wand", "zahn", "stock", "grat", "nock", "kar"];
const LAND_A: [&str; 40] = [
    "Raben", "Wolfs", "Elster", "Hollen", "Drachen", "Nebel", "Eber", "Falken", "Greifen", "Marder", "Silber", "Stern", "Königs", "Hexen", "Adler", "Bären", "Luchs", "Dohlen", "Eulen", "Riesen", "Fürsten", "Grafen", "Kloster", "Buchen", "Tannen", "Eichen", "Linden",
    "Ahorn", "Winter", "Sommer", "Oster", "Süder", "Wester", "Nord", "Ober", "Unter", "Hinter", "Vorder", "Mittel", "Kranich",
];
/// real ones the syllables could give
const ECHT: [&str; 83] = [
    "Alda", "Alme", "Aller", "Arda", "Arga", "Arna", "Berna", "Darme", "Dalma", "Elbe", "Elde", "Elda", "Elsa", "Erda", "Erle", "Erlach", "Ferse", "Ferra", "Galla", "Halle", "Harbach", "Harde", "Helme", "Helma", "Ilme", "Ilse", "Jasel", "Karlach", "Lana", "Larga",
    "Malda", "Melle", "Morne", "Morse", "Orla", "Orne", "Salda", "Salle", "Selke", "Selbach", "Telge", "Ulbach", "Ulster", "Varel", "Zarge", "Orbe",
    // (mountains and landscapes; the first one no landscape of a game is called after)
    "Buchenwald", "Westerwald", "Osterwald", "Nordwald", "Oberwald", "Riesengebirge", "Eulengebirge", "Adlergebirge", "Elstergebirge", "Falkengebirge",
    "Nordalpen", "Süderbergland", "Nordheide", "Königsberg", "Falkenstein", "Drachenfels", "Donnersberg", "Rabenstein", "Rabenberg", "Wolfsberg",
    "Schneeberg", "Schneekopf", "Falkenberg", "Hirschberg", "Hirschstein", "Silberberg", "Eisenberg", "Steinberg", "Kohlberg", "Eichenberg", "Tannenberg",
    "Buchenberg", "Sternberg", "Bärenstein", "Bärenfels", "Wartberg", "Teufelsberg",
];

impl Namen {
    pub fn neu(seed: u64) -> Namen {
        Namen { rng: Rng::new(seed ^ 0x4E61_6D65_6E21), da: BTreeSet::new() }
    }

    fn aus<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[(self.rng.next_u64() % v.len() as u64) as usize]
    }

    fn einmal(&mut self, bilden: &mut dyn FnMut(&mut Namen) -> String) -> String {
        for _ in 0..80 {
            let s = bilden(self);
            if !self.da.contains(&s) && !ECHT.contains(&s.as_str()) {
                self.da.insert(s.clone());
                return s;
            }
        }
        // (all of them are taken)
        for v in ["Alter ", "Neuer ", "Hinterer ", "Vorderer ", "Oberer ", "Unterer "] {
            let (mut s, kern) = (String::from(v), bilden(self));
            s.push_str(&kern);
            if !self.da.contains(&s) && !ECHT.contains(&kern.as_str()) {
                self.da.insert(s.clone());
                return s;
            }
        }
        bilden(self)
    }

    fn zwei(&mut self, a: &[&str], b: &[&str]) -> String {
        self.einmal(&mut |n| {
            let (a, b) = (n.aus(a), n.aus(b));
            let mut s = String::from(a);
            if let (true, Some(c)) = (a.ends_with(' '), b.chars().next()) {
                s.pop();
                s.push_str(match b {
                    "kuppe" | "höhe" | "spitze" | "wand" | "scharte" => "e ",
                    "horn" | "kar" | "joch" | "auge" | "loch" | "wasser" | "moorwasser" | "blatt" => "es ",
                    _ => "er ",
                });
                s.extend(c.to_uppercase());
                s.push_str(&b[c.len_utf8()..]);
            } else {
                s.push_str(b);
            }
            s
        })
    }

    pub fn fluss(&mut self) -> String {
        self.zwei(&FLUSS_A, &FLUSS_B)
    }

    pub fn bach(&mut self, berg: bool) -> String {
        self.zwei(&BACH_A, if berg { &["bach", "bach", "wasser", "ache", "graben"] } else { &["bach", "bach", "bach", "beek", "graben", "au"] })
    }

    pub fn kanal(&mut self) -> String {
        self.zwei(&LAND_A, &["kanal", "er Kanal"])
    }

    pub fn see(&mut self, art: Seeart, gross: bool) -> String {
        match art {
            Seeart::Meer => String::from(self.aus(&["Graue See", "Offene See", "Weites Haff", "Kalte See", "Nebelmeer"])),
            Seeart::Maar => self.zwei(&SEE_A, &["maar"]),
            Seeart::Bergsee => self.zwei(&SEE_A, &["see", "karsee", "auge"]),
            Seeart::Moorsee => self.zwei(&["Schwarz ", "Dunkl ", "Rund ", "Tief ", "Still ", "Tot "], &["auge", "loch", "wasser", "moorwasser", "blatt"]),
            Seeart::Altarm => self.zwei(&BACH_A, &["lache", "altwasser", "schlinge", "kolk"]),
            Seeart::Stausee => self.einmal(&mut |n| { let mut s = String::from("Talsperre "); let t = n.aus(&BACH_A); s.push_str(t.trim_end_matches('n')); s.push_str(n.aus(&["tal", "grund", "bach", "brunn"])); s }),
            Seeart::Teich | Seeart::Weiher | Seeart::Zierbecken => self.zwei(&BACH_A, &["teich", "weiher", "teich"]),
            Seeart::See => if gross { self.zwei(&SEE_A, &["see"]) } else { self.zwei(&SEE_A, &["see", "see", "pfuhl", "teich", "soll"]) },
        }
    }

    pub fn berg(&mut self, hoch: f32) -> String {
        if hoch > 1100.0 { self.zwei(&BERG_A, &ALPEN_B) } else { self.zwei(&BERG_A, &BERG_B) }
    }

    pub fn pass(&mut self, hoch: f32) -> String {
        self.zwei(&BERG_A[..50], if hoch > 900.0 { &["joch", "pass", "scharte"] } else { &["sattel", "pass", "höhe"] })
    }

    pub fn gegend(&mut self, f: Form) -> String {
        let b: &[&str] = match f {
            Form::Massiv => &["gebirge", "wald", "bergland"],
            Form::Kaemme => &["kämme", "gebirge", "berge"],
            Form::Stufe => &["steige", "alb", "leite"],
            Form::Graben => &["wald", "gebirge", "gründe"],
            Form::Schild => &["berg", "gebirge", "kuppen"],
            Form::Alpen => &["alpen", "hochgebirge"],
            Form::Bogen => &["höhen", "berge", "rücken"],
            Form::Kuppen => &["seenland", "seenplatte", "schweiz"],
            Form::Sander => &["sand", "heide"],
            Form::Tafel => &["felsenland", "steine", "tafelland"],
            Form::Rumpf => &["hochland", "rück", "platte"],
            Form::Huegel => &["hügelland", "gäu", "land"],
            Form::Ring => &["wald", "gebirge", "randgebirge"],
            Form::Moor => &["moor", "bruch", "filz"],
            Form::Duenen => &["heide", "dünen", "sande"],
            Form::Loess => &["börde", "gau", "felder"],
            Form::Senke => &["senke", "niederung", "auen"],
            Form::Ruecken => &["rücken", "wald", "höhenzug"],
        };
        self.zwei(&LAND_A, b)
    }
}

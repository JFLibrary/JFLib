// daten -- the data files of game 2's content (apps/game2/content/spiel/orte.jfs, gang.jfs): a small subset of JFScript
// that the game reads itself, so the content's scripts (import("orte.jfs")) and the game share one file
//
//   file    := { "let" NAME "=" value }
//   value   := NUMBER | STRING | "true" | "false" | "nil" | "[" [ value { "," value } [","] ] "]"
//            | "{" [ NAME ":" value { "," NAME ":" value } [","] ] "}"
//   NUMBER  := ["-"] digits ["." digits]          STRING := '"' characters without '"' or '\' '"'
//   comments: "//" to the end of the line
//
// Numbers are read exactly as Rust's f64 parser reads them (correctly rounded): the same bits on every target.  An error
// says the line and the column (characters).  Fields keep their order (a list of pairs).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// a value of a data file
#[derive(Clone, Debug, PartialEq)]
pub enum Wert {
    Nil,
    Bool(bool),
    Zahl(f64),
    Text(String),
    Liste(Vec<Wert>),
    /// fields in the order of the file
    Feld(Vec<(String, Wert)>),
}

impl Wert {
    /// a field by name (None: not a map or no such field)
    pub fn get(&self, name: &str) -> Option<&Wert> {
        match self {
            Wert::Feld(f) => f.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn zahl(&self) -> Option<f64> {
        match self {
            Wert::Zahl(z) => Some(*z),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Wert::Text(t) => Some(t),
            _ => None,
        }
    }

    pub fn liste(&self) -> Option<&[Wert]> {
        match self {
            Wert::Liste(l) => Some(l),
            _ => None,
        }
    }

    pub fn felder(&self) -> Option<&[(String, Wert)]> {
        match self {
            Wert::Feld(f) => Some(f),
            _ => None,
        }
    }

    /// a list of n numbers
    pub fn zahlen<const N: usize>(&self) -> Option<[f64; N]> {
        let l = self.liste()?;
        if l.len() != N {
            return None;
        }
        let mut out = [0.0; N];
        for (o, v) in out.iter_mut().zip(l) {
            *o = v.zahl()?;
        }
        Some(out)
    }
}

/// a data file: its top-level names in order
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Daten {
    pub namen: Vec<(String, Wert)>,
}

impl Daten {
    pub fn get(&self, name: &str) -> Option<&Wert> {
        self.namen.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// a file's text -> its names, or the first error ("Zeile L, Spalte C: ...")
    pub fn lesen(src: &str) -> Result<Daten, String> {
        let mut p = Leser { s: src.as_bytes(), i: 0, src };
        let mut namen = Vec::new();
        loop {
            p.leer();
            if p.i >= p.s.len() {
                return Ok(Daten { namen });
            }
            let w = p.wort()?;
            if w != "let" {
                return Err(p.fehler(&format!("„let“ erwartet, nicht „{w}“")));
            }
            p.leer();
            let name = p.wort()?;
            p.leer();
            p.zeichen(b'=')?;
            let v = p.wert(0)?;
            if namen.iter().any(|(k, _): &(String, Wert)| *k == name) {
                return Err(p.fehler(&format!("{name} zweimal")));
            }
            namen.push((name, v));
        }
    }
}

struct Leser<'a> {
    s: &'a [u8],
    i: usize,
    src: &'a str,
}

impl Leser<'_> {
    fn fehler(&self, was: &str) -> String {
        let vorher = &self.src[..self.i.min(self.src.len())];
        let zeile = vorher.bytes().filter(|&b| b == b'\n').count() + 1;
        let spalte = vorher.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        format!("Zeile {zeile}, Spalte {spalte}: {was}")
    }

    /// spaces, line ends and comments
    fn leer(&mut self) {
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == b' ' || c == b'\t' || c == b'\r' || c == b'\n' {
                self.i += 1;
            } else if c == b'/' && self.s.get(self.i + 1) == Some(&b'/') {
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
            } else {
                break;
            }
        }
    }

    fn zeichen(&mut self, c: u8) -> Result<(), String> {
        self.leer();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.fehler(&format!("„{}“ erwartet", c as char)))
        }
    }

    fn wort(&mut self) -> Result<String, String> {
        let a = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') {
            self.i += 1;
        }
        if a == self.i {
            return Err(self.fehler("ein Name erwartet"));
        }
        Ok(String::from(&self.src[a..self.i]))
    }

    fn wert(&mut self, tiefe: u32) -> Result<Wert, String> {
        if tiefe > 32 {
            return Err(self.fehler("zu tief verschachtelt"));
        }
        self.leer();
        let Some(&c) = self.s.get(self.i) else { return Err(self.fehler("ein Wert erwartet, die Datei ist zu Ende")) };
        match c {
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                loop {
                    self.leer();
                    if self.s.get(self.i) == Some(&b']') {
                        self.i += 1;
                        return Ok(Wert::Liste(l));
                    }
                    l.push(self.wert(tiefe + 1)?);
                    self.leer();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {}
                        _ => return Err(self.fehler("„,“ oder „]“ erwartet")),
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut f: Vec<(String, Wert)> = Vec::new();
                loop {
                    self.leer();
                    if self.s.get(self.i) == Some(&b'}') {
                        self.i += 1;
                        return Ok(Wert::Feld(f));
                    }
                    // (a name in quotes: one that begins with a digit)
                    let k = if self.s.get(self.i) == Some(&b'"') {
                        match self.wert(tiefe + 1)? {
                            Wert::Text(t) => t,
                            _ => return Err(self.fehler("ein Name erwartet")),
                        }
                    } else {
                        self.wort()?
                    };
                    self.zeichen(b':')?;
                    let v = self.wert(tiefe + 1)?;
                    if f.iter().any(|(n, _)| *n == k) {
                        return Err(self.fehler(&format!("das Feld {k} zweimal")));
                    }
                    f.push((k, v));
                    self.leer();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {}
                        _ => return Err(self.fehler("„,“ oder „}“ erwartet")),
                    }
                }
            }
            b'"' => {
                self.i += 1;
                let a = self.i;
                while self.i < self.s.len() && self.s[self.i] != b'"' {
                    if self.s[self.i] == b'\\' || self.s[self.i] == b'\n' {
                        return Err(self.fehler("ein Text ohne \\ und Zeilenende"));
                    }
                    self.i += 1;
                }
                if self.i >= self.s.len() {
                    return Err(self.fehler("der Text endet nicht"));
                }
                let t = String::from(&self.src[a..self.i]);
                self.i += 1;
                Ok(Wert::Text(t))
            }
            b'-' | b'0'..=b'9' => {
                let a = self.i;
                if c == b'-' {
                    self.i += 1;
                }
                let ziffern = |s: &mut Self| {
                    let b = s.i;
                    while s.i < s.s.len() && s.s[s.i].is_ascii_digit() {
                        s.i += 1;
                    }
                    s.i > b
                };
                if !ziffern(self) {
                    return Err(self.fehler("eine Zahl erwartet"));
                }
                if self.s.get(self.i) == Some(&b'.') {
                    self.i += 1;
                    if !ziffern(self) {
                        return Err(self.fehler("Ziffern nach dem Punkt erwartet"));
                    }
                }
                self.src[a..self.i].parse::<f64>().map(Wert::Zahl).map_err(|_| self.fehler("keine Zahl"))
            }
            _ => {
                let w = self.wort()?;
                match w.as_str() {
                    "true" => Ok(Wert::Bool(true)),
                    "false" => Ok(Wert::Bool(false)),
                    "nil" => Ok(Wert::Nil),
                    _ => Err(self.fehler(&format!("ein Wert erwartet, nicht „{w}“"))),
                }
            }
        }
    }
}

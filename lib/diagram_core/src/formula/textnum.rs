// textnum -- a text as a number, where a formula or a cell needs one ("1pt" is 1/72 inch)
//
//   text_number("1pt")  -> Some((0.01388..., Some(Unit::Points)))
//   text_number("1,5")  -> Some((1.5, None))
//   text_number("foo"), ("")  -> None             (the caller makes #VALUE! of it)
//
// Measured in Visio 16 (16.0.14334, German, 2026-12-03): a text that meets arithmetic or a cell
// holding numbers is worked out like a typed-in formula:
// * a number with '.' or ',' as the decimal sign ("1.5pt" and "1,5pt"), no digit groups ("1.000,5"
//   is none), an exponent ("1e1pt"), a fraction ("1/2", "1 1/2 in"), spaces around it;
// * a unit by its code or name, in any case, after spaces or none, most with a dot ("1 PT",
//   "0.5in.", "2 inches", "90 degrees", the signs ' " and the degree sign); an unknown unit makes
//   the whole text no number ("1 foo", "1 pt x"), also two lengths in a row ("1pt 2pt");
// * feet and inches, picas and points, ciceros and didots, degrees, minutes and seconds
//   ("1ft 6in", "1p6", "1c2", "45 deg 30 min");
// * + - * / ^ %, signs, brackets and a leading "=" ("2*3", "(1pt+1pt)*2", "=1pt"), TRUE and FALSE.
// The unit is the first one the text names ("1pt+1mm" shows in points).  DL, DP, DT, DA and DE stand
// before internal units ("1dt" is one inch), as Visio writes them in formulas.
//
// Left out: cell references and functions inside the text ("Width", "PI()": Visio works them out,
// the engine would need the sheet here and the language's list separator), comparisons, "0x10" and
// the unit names of other languages ("1 Zoll").  Visio in English may refuse the decimal comma; it is
// always taken here, so that a drawing computes the same in every language.

use alloc::string::String;

use super::math;
use crate::units::Unit;

// a longer text is none
const MAX_BYTES: usize = 512;
const MAX_DEPTH: u32 = 24;

// what each unit of a text is worth in internal units: Degrees, Minutes, Seconds combine, so do feet
// and inches, picas and points, ciceros and didots
const WORDS: &[(&str, Unit)] = &[
    ("in", Unit::Inches), ("in.", Unit::Inches), ("inch", Unit::Inches), ("inches", Unit::Inches),
    ("in_f", Unit::InchesFrac), ("ft", Unit::Feet), ("ft.", Unit::Feet), ("foot", Unit::Feet), ("feet", Unit::Feet),
    ("yd", Unit::Yards), ("yd.", Unit::Yards), ("yard", Unit::Yards), ("yards", Unit::Yards),
    ("mi", Unit::Miles), ("mi.", Unit::Miles), ("mile", Unit::Miles), ("miles", Unit::Miles),
    ("nm", Unit::NauticalMiles), ("nm.", Unit::NauticalMiles),
    ("mm", Unit::Millimeters), ("mm.", Unit::Millimeters), ("millimeter", Unit::Millimeters), ("millimeters", Unit::Millimeters),
    ("cm", Unit::Centimeters), ("cm.", Unit::Centimeters), ("centimeter", Unit::Centimeters), ("centimeters", Unit::Centimeters),
    ("m", Unit::Meters), ("m.", Unit::Meters), ("meter", Unit::Meters), ("meters", Unit::Meters),
    ("km", Unit::Kilometers), ("km.", Unit::Kilometers), ("kilometer", Unit::Kilometers), ("kilometers", Unit::Kilometers),
    ("pt", Unit::Points), ("pt.", Unit::Points), ("point", Unit::Points), ("points", Unit::Points),
    ("p", Unit::Picas), ("pica", Unit::Picas), ("picas", Unit::Picas),
    ("d", Unit::Didots), ("didot", Unit::Didots), ("didots", Unit::Didots),
    ("c", Unit::Ciceros), ("cicero", Unit::Ciceros), ("ciceros", Unit::Ciceros),
    ("dl", Unit::DrawingLength), ("dp", Unit::PageLength), ("dt", Unit::TextLength), ("da", Unit::DefaultAngle),
    ("de", Unit::DefaultDuration),
    ("deg", Unit::Degrees), ("deg.", Unit::Degrees), ("degree", Unit::Degrees), ("degrees", Unit::Degrees),
    ("rad", Unit::Radians), ("rad.", Unit::Radians), ("radian", Unit::Radians), ("radians", Unit::Radians),
    ("ed", Unit::Days), ("ed.", Unit::Days), ("eday", Unit::Days), ("eh", Unit::Hours), ("eh.", Unit::Hours),
    ("em", Unit::Minutes), ("em.", Unit::Minutes), ("es", Unit::Seconds), ("es.", Unit::Seconds), ("ew", Unit::Weeks),
    ("ew.", Unit::Weeks), ("acre", Unit::Acres), ("acres", Unit::Acres), ("ha", Unit::Hectares),
    ("ha.", Unit::Hectares), ("hectare", Unit::Hectares), ("hectares", Unit::Hectares),
];
const ARC_MINUTE: &[&str] = &["min", "min.", "minute", "minutes", "'"];
const ARC_SECOND: &[&str] = &["sec", "sec.", "second", "seconds", "\""];

// one internal unit per unit; the default units are internal ones here (see the head)
fn factor(u: Unit) -> f64 {
    match u {
        Unit::TextLength => 1.0,
        _ => u.factor().unwrap_or(1.0),
    }
}

// a value on the way: the number and the unit it carries
type Q = (f64, Option<Unit>);

/// the number a text stands for where one is needed, in internal units, and the unit it names ("1pt",
/// " 1,5 mm ", "1ft 6in", "50%", "2*3"); None: not a number (Visio's #VALUE!)
pub fn text_number(text: &str) -> Option<(f64, Option<Unit>)> {
    if text.len() > MAX_BYTES {
        return None;
    }
    let mut p = P { s: text, i: 0, depth: 0 };
    p.space();
    p.eat('=');
    let (x, u) = p.sum()?;
    p.space();
    (p.i == text.len() && x.is_finite()).then_some((x, u))
}

struct P<'a> {
    s: &'a str,
    i: usize,
    depth: u32,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s[self.i..].chars().next()
    }

    // only the plain space: a tab, a line break or a no-break space ends Visio's number
    fn space(&mut self) {
        while self.peek() == Some(' ') {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        if hit {
            self.i += c.len_utf8();
        }
        hit
    }

    // the precedence of the formula parser: + - below * / below ^ below the sign
    fn sum(&mut self) -> Option<Q> {
        let mut a = self.product()?;
        loop {
            self.space();
            let minus = match self.peek() {
                Some('+') => false,
                Some('-') => true,
                _ => return Some(a),
            };
            self.i += 1;
            let b = self.product()?;
            a = (if minus { a.0 - b.0 } else { a.0 + b.0 }, a.1.or(b.1));
        }
    }

    fn product(&mut self) -> Option<Q> {
        let mut a = self.power()?;
        loop {
            self.space();
            if self.eat('*') {
                let b = self.power()?;
                a = (a.0 * b.0, a.1.or(b.1));
            } else if self.eat('/') {
                let b = self.power()?;
                if b.0 == 0.0 {
                    return None;
                }
                // a length through a length is a plain number; "1/2 in" keeps the inches
                a = (a.0 / b.0, if a.1.is_some() && b.1.is_some() { None } else { a.1.or(b.1) });
            } else {
                return Some(a);
            }
        }
    }

    fn power(&mut self) -> Option<Q> {
        let mut a = self.signed()?;
        loop {
            self.space();
            if !self.eat('^') {
                return Some(a);
            }
            let b = self.signed()?;
            a = (math::pow(a.0, b.0), a.1);
        }
    }

    fn signed(&mut self) -> Option<Q> {
        let mut minus = false;
        loop {
            self.space();
            match self.peek() {
                Some('-') => minus = !minus,
                Some('+') => {}
                _ => break,
            }
            self.i += 1;
        }
        let mut a = if self.eat('(') {
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return None;
            }
            let v = self.sum()?;
            self.space();
            if !self.eat(')') {
                return None;
            }
            self.depth -= 1;
            v
        } else if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            match self.word().as_str() {
                "true" => (1.0, None),
                "false" => (0.0, None),
                _ => return None,
            }
        } else {
            self.quantity()?
        };
        loop {
            self.space();
            if !self.eat('%') {
                break;
            }
            a = (a.0 / 100.0, Some(Unit::Percent));
        }
        Some((if minus { -a.0 } else { a.0 }, a.1))
    }

    fn digits(&mut self) -> usize {
        let from = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        self.i - from
    }

    // digits, one decimal sign, digits, an exponent -> the number and whether it is whole
    fn number(&mut self) -> Option<(f64, bool)> {
        let from = self.i;
        let mut n = self.digits();
        let mut whole = true;
        if matches!(self.peek(), Some('.' | ',')) {
            whole = false;
            self.i += 1;
            n += self.digits();
        }
        if n == 0 {
            return None;
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            // without digits after it the E belongs to a unit ("1eh")
            let save = self.i;
            self.i += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.i += 1;
            }
            if self.digits() == 0 {
                self.i = save;
            } else {
                whole = false;
            }
        }
        let t = &self.s[from..self.i];
        let x: f64 = if t.contains(',') { t.replace(',', ".").parse().ok()? } else { t.parse().ok()? };
        Some((x, whole))
    }

    // a number or a whole number and a fraction ("6 1/2") -> the number and whether it had a fraction
    fn mixed(&mut self) -> Option<(f64, bool)> {
        let (x, whole) = self.number()?;
        let save = self.i;
        self.space();
        if whole && self.i > save {
            let from = self.i;
            if self.digits() > 0 {
                let a: f64 = self.s[from..self.i].parse().ok()?;
                self.space();
                if self.eat('/') {
                    self.space();
                    let from = self.i;
                    if self.digits() > 0 {
                        let b: f64 = self.s[from..self.i].parse().ok()?;
                        return if b == 0.0 { None } else { Some((x + a / b, true)) };
                    }
                }
            }
        }
        self.i = save;
        Some((x, false))
    }

    // letters, '_' and a dot at the end, in lower case
    fn word(&mut self) -> String {
        let from = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') {
            self.i += 1;
        }
        if self.i > from && self.peek() == Some('.') {
            self.i += 1;
        }
        self.s[from..self.i].to_ascii_lowercase()
    }

    // what stands after a number where a unit may: a word, a sign, nothing (the place stays then)
    fn unit_word(&mut self) -> String {
        let save = self.i;
        self.space();
        for c in ['\'', '"', '\u{b0}'] {
            if self.eat(c) {
                return String::from(c);
            }
        }
        let w = self.word();
        if w.is_empty() {
            self.i = save;
        }
        w
    }

    // a number with its unit, and the smaller unit that goes with it
    fn quantity(&mut self) -> Option<Q> {
        let (x, fraction) = self.mixed()?;
        let w = self.unit_word();
        if w.is_empty() {
            return Some((x, None));
        }
        let u = match w.as_str() {
            "'" => Unit::Feet,
            "\"" => Unit::Inches,
            "\u{b0}" => Unit::Degrees,
            // an angle's minutes and seconds alone ("30 min")
            w if ARC_MINUTE.contains(&w) => return Some((x * factor(Unit::Degrees) / 60.0, Some(Unit::DegreesMinSec))),
            w if ARC_SECOND.contains(&w) => return Some((x * factor(Unit::Degrees) / 3600.0, Some(Unit::DegreesMinSec))),
            w => WORDS.iter().find(|(k, _)| *k == w)?.1,
        };
        let v = x * factor(u);
        match u {
            Unit::Feet => Some(self.smaller(v, u, Unit::Inches, Unit::FeetInches)),
            Unit::Picas => Some(self.smaller(v, u, Unit::Points, Unit::PicasPoints)),
            Unit::Ciceros => Some(self.smaller(v, u, Unit::Didots, Unit::CicerosDidots)),
            Unit::Degrees => Some(self.arc(v)),
            Unit::Inches if fraction => Some((v, Some(Unit::InchesFrac))),
            _ => Some((v, Some(u))),
        }
    }

    // the second number of a pair: with the smaller unit or with none ("1ft 6in", "1ft 6", "1p6")
    fn smaller(&mut self, v: f64, u: Unit, small: Unit, pair: Unit) -> Q {
        let save = self.i;
        self.space();
        if let Some((y, _)) = self.mixed() {
            let w = self.unit_word();
            let hit = match w.as_str() {
                "" => true,
                "\"" => small == Unit::Inches,
                w => WORDS.iter().any(|&(k, x)| k == w && x == small),
            };
            if hit {
                return (v + y * factor(small), Some(pair));
            }
        }
        self.i = save;
        (v, Some(u))
    }

    // minutes and seconds after degrees
    fn arc(&mut self, v: f64) -> Q {
        let mut out = (v, Some(Unit::Degrees));
        for (words, part) in [(ARC_MINUTE, 60.0), (ARC_SECOND, 3600.0)] {
            let save = self.i;
            self.space();
            let Some((y, _)) = self.number() else {
                self.i = save;
                break;
            };
            let w = self.unit_word();
            if !w.is_empty() && !words.contains(&w.as_str()) {
                self.i = save;
                break;
            }
            out = (out.0 + y * factor(Unit::Degrees) / part, Some(Unit::DegreesMinSec));
        }
        out
    }
}

// text -- what the text formats of story and cutscene share: the lexer (lines of tokens with their line and
// column), parse errors that say where, texts with a key for translation, problems of a validation
//
//   lex(src) -> lines        one line per line of the file that holds a token; a token is a name (a letter or _,
//                            then letters, digits, _ and .), a number (digits, at most one . between digits), a
//                            string in "..." (escapes \" \\ \n), a key (@ and name characters) or a symbol
//                            (-> == != <= >= += -= && || ( ) , ; : < > = + - * !); # starts a comment to the end
//                            of the line (not inside a string).  A BOM and the \r of \r\n are dropped
//   Cursor                   the tokens of one line for a parser: peek, next, expect_*, err (an error at the
//                            token, or at the end of the line)
//   ParseError { line, column, message }   columns count characters (not bytes) from 1
//   Text { text, key }       a text of the content, German inline; its key for a catalogue is the text itself
//                            (as ui::i18n::Catalog keys its rows by the source text) unless @key names one
//   Problem { line, message }   what a validation found
//
// Never panics on any input: every index is checked, numbers are parsed with checked arithmetic.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

/// where a text file is wrong: line and column (both from 1; a column counts characters) and what is wrong
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}: {}", self.line, self.column, self.message)
    }
}

/// what a validation found in a file that parsed (an unknown jump, a node nobody reaches, ...): the line and
/// what is wrong
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub line: u32,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// a text of the content: the inline text (German in the files of game 2) and an explicit key, if the file
/// gave one with @key.  A catalogue looks it up by `key()`: the explicit key, else the text itself
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Text {
    /// the inline text
    pub text: String,
    /// the key of `@key`, if any
    pub explicit: Option<String>,
}

impl Text {
    /// a text without an explicit key
    pub fn new(text: &str) -> Text {
        Text { text: String::from(text), explicit: None }
    }

    /// the key a catalogue finds it by: the explicit key, else the text
    pub fn key(&self) -> &str {
        self.explicit.as_deref().unwrap_or(&self.text)
    }
}

/// a token of a line
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    /// a name: a letter or _, then letters, digits, _ and .
    Name(String),
    /// a number as written: digits, at most one . between digits
    Num(String),
    /// a string's contents (escapes resolved)
    Str(String),
    /// @key
    Key(String),
    /// a symbol
    Sym(&'static str),
}

impl Tok {
    /// how an error message names it
    pub(crate) fn describe(&self) -> String {
        match self {
            Tok::Name(n) => format!("'{}'", n),
            Tok::Num(n) => format!("the number {}", n),
            Tok::Str(_) => String::from("a text in quotes"),
            Tok::Key(k) => format!("the key @{}", k),
            Tok::Sym(s) => format!("'{}'", s),
        }
    }
}

/// the tokens of one line of the file and their columns
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub(crate) number: u32,
    pub(crate) toks: Vec<(Tok, u32)>,
    /// the column after the last character
    pub(crate) end: u32,
}

const SYMS: [&str; 21] = ["->", "==", "!=", "<=", ">=", "+=", "-=", "&&", "||", "(", ")", ",", ";", ":", "<", ">", "=", "+", "-", "*", "!"];

fn name_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn name_char(c: char) -> bool {
    c == '_' || c == '.' || c.is_alphanumeric()
}

/// the lines of a file that hold tokens
pub(crate) fn lex(src: &str) -> Result<Vec<Line>, ParseError> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut lines = Vec::new();
    for (i, raw) in src.split('\n').enumerate() {
        let number = u32::try_from(i + 1).unwrap_or(u32::MAX);
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let chars: Vec<char> = raw.chars().collect();
        let mut toks = Vec::new();
        let mut p = 0usize;
        let col = |p: usize| u32::try_from(p + 1).unwrap_or(u32::MAX);
        let err = |p: usize, m: &str| ParseError { line: number, column: col(p), message: String::from(m) };
        while p < chars.len() {
            let c = chars[p];
            if c == ' ' || c == '\t' {
                p += 1;
                continue;
            }
            if c == '#' {
                break;
            }
            let start = p;
            if name_start(c) {
                while p < chars.len() && name_char(chars[p]) {
                    p += 1;
                }
                toks.push((Tok::Name(chars[start..p].iter().collect()), col(start)));
            } else if c.is_ascii_digit() {
                let mut dot = false;
                while p < chars.len() {
                    let d = chars[p];
                    if d.is_ascii_digit() {
                        p += 1;
                    } else if d == '.' && !dot && p + 1 < chars.len() && chars[p + 1].is_ascii_digit() {
                        dot = true;
                        p += 1;
                    } else {
                        break;
                    }
                }
                if p < chars.len() && (name_char(chars[p]) || chars[p] == '.') {
                    return Err(err(start, "a number runs into letters (names begin with a letter)"));
                }
                toks.push((Tok::Num(chars[start..p].iter().collect()), col(start)));
            } else if c == '"' {
                p += 1;
                let mut s = String::new();
                loop {
                    let Some(&d) = chars.get(p) else {
                        return Err(err(start, "a text in quotes is not closed on its line"));
                    };
                    p += 1;
                    match d {
                        '"' => break,
                        '\\' => {
                            match chars.get(p) {
                                Some('"') => s.push('"'),
                                Some('\\') => s.push('\\'),
                                Some('n') => s.push('\n'),
                                _ => return Err(err(p - 1, "unknown escape (known: \\\" \\\\ \\n)")),
                            }
                            p += 1;
                        }
                        _ => s.push(d),
                    }
                }
                toks.push((Tok::Str(s), col(start)));
            } else if c == '@' {
                p += 1;
                while p < chars.len() && name_char(chars[p]) {
                    p += 1;
                }
                if p == start + 1 {
                    return Err(err(start, "@ needs a key after it (@name)"));
                }
                toks.push((Tok::Key(chars[start + 1..p].iter().collect()), col(start)));
            } else {
                let rest = &chars[p..];
                let sym = SYMS.iter().find(|s| {
                    let mut it = s.chars();
                    rest.iter().take(s.len()).all(|r| it.next() == Some(*r)) && it.next().is_none()
                });
                match sym {
                    Some(s) => {
                        p += s.len();
                        toks.push((Tok::Sym(s), col(start)));
                    }
                    None => return Err(err(start, &format!("unexpected character '{}'", c))),
                }
            }
        }
        if !toks.is_empty() {
            lines.push(Line { number, toks, end: col(chars.len()) });
        }
    }
    Ok(lines)
}

/// the tokens of one line for a parser
pub(crate) struct Cursor<'a> {
    pub(crate) line: &'a Line,
    pub(crate) i: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(line: &'a Line) -> Cursor<'a> {
        Cursor { line, i: 0 }
    }

    pub(crate) fn peek(&self) -> Option<&'a Tok> {
        self.line.toks.get(self.i).map(|t| &t.0)
    }

    pub(crate) fn peek2(&self) -> Option<&'a Tok> {
        self.line.toks.get(self.i + 1).map(|t| &t.0)
    }

    pub(crate) fn next(&mut self) -> Option<&'a Tok> {
        let t = self.peek();
        if t.is_some() {
            self.i += 1;
        }
        t
    }

    pub(crate) fn at_end(&self) -> bool {
        self.i >= self.line.toks.len()
    }

    /// the column of the next token (the end of the line after the last)
    pub(crate) fn column(&self) -> u32 {
        self.line.toks.get(self.i).map_or(self.line.end, |t| t.1)
    }

    /// an error at the next token
    pub(crate) fn err(&self, message: &str) -> ParseError {
        ParseError { line: self.line.number, column: self.column(), message: String::from(message) }
    }

    /// an error at the token just taken (a name defined twice)
    pub(crate) fn err_prev(&self, message: &str) -> ParseError {
        let column = self.i.checked_sub(1).and_then(|i| self.line.toks.get(i)).map_or(self.line.end, |t| t.1);
        ParseError { line: self.line.number, column, message: String::from(message) }
    }

    /// an error at the next token: "expected X, found Y"
    pub(crate) fn expected(&self, what: &str) -> ParseError {
        let found = self.peek().map_or(String::from("the end of the line"), |t| t.describe());
        self.err(&format!("expected {}, found {}", what, found))
    }

    /// the next token is the symbol s: take it
    pub(crate) fn eat_sym(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(x)) if *x == s) {
            self.i += 1;
            return true;
        }
        false
    }

    /// the next token is the name w: take it
    pub(crate) fn eat_word(&mut self, w: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Name(x)) if x == w) {
            self.i += 1;
            return true;
        }
        false
    }

    pub(crate) fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Name(x)) if x == w)
    }

    pub(crate) fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }

    pub(crate) fn expect_sym(&mut self, s: &str) -> Result<(), ParseError> {
        if self.eat_sym(s) { Ok(()) } else { Err(self.expected(&format!("'{}'", s))) }
    }

    pub(crate) fn expect_name(&mut self, what: &str) -> Result<String, ParseError> {
        match self.peek() {
            Some(Tok::Name(n)) => {
                self.i += 1;
                Ok(n.clone())
            }
            _ => Err(self.expected(what)),
        }
    }

    /// a whole number (an optional - in front), within lo..=hi
    pub(crate) fn expect_int(&mut self, what: &str, lo: i64, hi: i64) -> Result<i64, ParseError> {
        let at = self.i;
        let neg = self.eat_sym("-");
        let v = match self.peek() {
            Some(Tok::Num(n)) if !n.contains('.') => {
                let v = int_of(n).and_then(|v| if neg { v.checked_neg() } else { Some(v) });
                match v {
                    Some(v) => v,
                    None => return Err(self.err("the number is too large")),
                }
            }
            _ => {
                self.i = at;
                return Err(self.expected(what));
            }
        };
        if v < lo || v > hi {
            self.i = at;
            return Err(self.err(&format!("{} must be within {} and {}", what, lo, hi)));
        }
        self.i += 1;
        Ok(v)
    }

    /// a decimal number (an optional - in front; digits, at most one .), finite
    pub(crate) fn expect_num(&mut self, what: &str) -> Result<f64, ParseError> {
        let at = self.i;
        let neg = self.eat_sym("-");
        match self.peek() {
            Some(Tok::Num(n)) => {
                let v = match decimal(n) {
                    Some(v) => v,
                    None => return Err(self.err("the number has too many digits (at most 15 significant)")),
                };
                self.i += 1;
                Ok(if neg { -v } else { v })
            }
            _ => {
                self.i = at;
                Err(self.expected(what))
            }
        }
    }

    /// a text: "..." and an optional @key
    pub(crate) fn expect_text(&mut self, what: &str) -> Result<Text, ParseError> {
        let text = match self.peek() {
            Some(Tok::Str(s)) => s.clone(),
            _ => return Err(self.expected(what)),
        };
        self.i += 1;
        let explicit = match self.peek() {
            Some(Tok::Key(k)) => {
                self.i += 1;
                Some(k.clone())
            }
            _ => None,
        };
        Ok(Text { text, explicit })
    }

    /// nothing may follow
    pub(crate) fn finish(&self) -> Result<(), ParseError> {
        if self.at_end() { Ok(()) } else { Err(self.expected("the end of the line")) }
    }

    pub(crate) fn number(&self) -> u32 {
        self.line.number
    }
}

/// a whole number of digits, None when it does not fit an i64
pub(crate) fn int_of(digits: &str) -> Option<i64> {
    let mut v: i64 = 0;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as i64)?;
    }
    Some(v)
}

/// digits with at most one . to an f64: the digits as a whole number divided by a power of ten (both exact up to 15
/// significant digits, so one correctly rounded division: the same bits on every target).  None beyond 15 digits
pub(crate) fn decimal(text: &str) -> Option<f64> {
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    let digits = whole.trim_start_matches('0').len() + frac.len();
    if digits > 15 || frac.len() > 15 {
        return None;
    }
    let mut m: i64 = 0;
    for b in whole.bytes().chain(frac.bytes()) {
        if !b.is_ascii_digit() {
            return None;
        }
        m = m.checked_mul(10)?.checked_add((b - b'0') as i64)?;
    }
    let mut p = 1.0f64;
    for _ in 0..frac.len() {
        p *= 10.0;
    }
    Some(m as f64 / p)
}

/// a Problem at a line
pub(crate) fn problem(line: u32, message: impl ToString) -> Problem {
    Problem { line, message: message.to_string() }
}

// token -- the words of a text that are worth checking
//
// A word is a run of letters (alphabetic characters and combining marks, plus the
// dictionary's WORDCHARS); apostrophes and hyphens join letters ("don't", "E-Mail"), dots only
// when WORDCHARS has them ("z.B").  Skipped: words with a digit ("3D", "MP3", "1st"), and every
// blank-separated chunk that looks like a URL, an e-mail address or a path (contains "://",
// '@' or '\\', starts with "www.", '/' or "~/", or a drive "C:").  A token records whether a
// '.' follows it, so an abbreviation ("usw.") can be checked with its dot.
//
// (JD20) Opts are the exceptions of an office suite's proofing options: words with digits and
// addresses skipped (the default, as tokens() always did) or checked, words in UPPER CASE (two
// letters at least, no lower-case one) skipped; repeated() marks the second of a word written
// twice ("der der", "the the": the same word without regard to case, only blanks between them).

use alloc::vec::Vec;

/// what a check skips and marks besides misspelled words (an office suite's proofing options);
/// the default is what tokens() does: digits and addresses skipped, UPPER words checked, no
/// repeated words
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opts {
    /// words in UPPER CASE (two letters at least) are not checked
    pub ignore_upper: bool,
    /// words with a digit ("MP3") are not checked
    pub ignore_digits: bool,
    /// URLs, e-mail addresses and paths are not checked
    pub ignore_addresses: bool,
    /// a word written twice in a row is marked (repeated())
    pub repeated: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { ignore_upper: false, ignore_digits: true, ignore_addresses: true, repeated: false }
    }
}

impl Opts {
    /// an office suite's defaults: every exception on, repeated words marked
    pub fn office() -> Opts {
        Opts { ignore_upper: true, ignore_digits: true, ignore_addresses: true, repeated: true }
    }
}

/// a word of a text: its byte range, and whether a '.' follows it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub dot: bool,
}

/// a combining mark (the common blocks; core has no general category)
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2 | 0x05C4..=0x05C5 | 0x05C7
        | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED | 0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957 | 0x0962..=0x0963
        | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x200C..=0x200D | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

fn is_letter(c: char, wordchars: &[char]) -> bool {
    (c.is_alphabetic() || is_mark(c) || c.is_numeric() || wordchars.contains(&c)) && !is_joiner(c, wordchars)
}

// characters that belong to a word only between two letters
fn is_joiner(c: char, wordchars: &[char]) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{02BC}' | '-' | '\u{2010}' | '\u{2011}') || ((c == '.' || c == '\u{00B7}') && wordchars.contains(&c))
}

/// a blank-separated chunk that is no prose: a URL, an e-mail address, a path
fn no_prose(chunk: &str) -> bool {
    let t = chunk.trim_start_matches(|c: char| matches!(c, '(' | '[' | '{' | '<' | '"' | '\'' | '\u{201E}' | '\u{201C}' | '\u{00AB}'));
    let b = t.as_bytes();
    t.contains("://")
        || t.contains('@')
        || t.contains('\\')
        || (b.len() >= 4 && b[..4].eq_ignore_ascii_case(b"www."))
        || t.starts_with('/')
        || t.starts_with("~/")
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || b[2] == b'/' || b[2] == b'\\'))
}

/// the words of `text` to check (see the module header); `wordchars`: the dictionary's
/// WORDCHARS
pub fn tokens(text: &str, wordchars: &[char]) -> Vec<Token> {
    tokens_with(text, wordchars, &Opts::default())
}

/// tokens() with the exceptions of `opts`
pub fn tokens_with(text: &str, wordchars: &[char], opts: &Opts) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        // the next chunk between blanks
        let rest = &text[i..];
        let Some(s) = rest.find(|c: char| !c.is_whitespace()) else { break };
        let cs = i + s;
        let ce = text[cs..].find(char::is_whitespace).map_or(text.len(), |e| cs + e);
        if !opts.ignore_addresses || !no_prose(&text[cs..ce]) {
            words_in(text, cs, ce, wordchars, opts, &mut out);
        }
        i = ce;
    }
    out
}

// the words of the chunk text[cs..ce]
fn words_in(text: &str, cs: usize, ce: usize, wordchars: &[char], opts: &Opts, out: &mut Vec<Token>) {
    let chunk = &text[cs..ce];
    let cv: Vec<(usize, char)> = chunk.char_indices().collect();
    let mut k = 0;
    while k < cv.len() {
        if !is_letter(cv[k].1, wordchars) {
            k += 1;
            continue;
        }
        let start = k;
        let mut digit = false;
        while k < cv.len() {
            let c = cv[k].1;
            if is_letter(c, wordchars) {
                digit |= c.is_numeric();
                k += 1;
            } else if is_joiner(c, wordchars) && k + 1 < cv.len() && is_letter(cv[k + 1].1, wordchars) {
                k += 1;
            } else {
                break;
            }
        }
        let s = cs + cv[start].0;
        let e = if k < cv.len() { cs + cv[k].0 } else { ce };
        if (!digit || !opts.ignore_digits) && !(opts.ignore_upper && is_upper(&text[s..e])) {
            out.push(Token { start: s, end: e, dot: text[e..].starts_with('.') });
        }
    }
}

// a word in UPPER CASE: two letters at least, none in lower case
fn is_upper(w: &str) -> bool {
    let mut letters = 0;
    for c in w.chars() {
        if c.is_lowercase() {
            return false;
        }
        if c.is_uppercase() {
            letters += 1;
        }
    }
    letters >= 2
}

/// the second word of each pair written twice in a row (`toks`: the tokens of `text`): the
/// same word without regard to case, only blanks between them (no line break) -> byte ranges
pub fn repeated(text: &str, toks: &[Token]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for w in toks.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let gap = &text[a.end..b.start];
        if gap.is_empty() || !gap.chars().all(|c| matches!(c, ' ' | '\t' | '\u{00A0}')) {
            continue;
        }
        let (x, y) = (&text[a.start..a.end], &text[b.start..b.end]);
        let same = x.chars().count() == y.chars().count() && x.chars().zip(y.chars()).all(|(p, q)| p == q || p.to_lowercase().eq(q.to_lowercase()));
        if same {
            out.push((b.start, b.end));
        }
    }
    out
}

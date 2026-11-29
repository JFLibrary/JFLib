// edit::ser -- the bytes of a pdf::read::Object (ISO 32000-1, 7.3): what an incremental update
// writes for the objects it changes or adds.  Reals keep what they hold (up to ten decimals,
// never an exponent), names and strings are escaped as 7.3.4 and 7.3.5 have it: a string of
// printable text as a literal, anything else in hex.

use crate::obj;
use crate::read::{Error, Object};
use alloc::vec::Vec;
use core::fmt::Write as _;

/// the nesting a file of this reader can hold, and as deep as encryption reaches into an object
/// (crypt.rs): a string deeper down would be written in the clear
const MAX_DEPTH: u32 = crate::read::lex::MAX_DEPTH;

/// `v` as PDF writes it
pub(crate) fn object(o: &mut Vec<u8>, v: &Object) -> Result<(), Error> {
    write(o, v, 0)
}

fn write(o: &mut Vec<u8>, v: &Object, depth: u32) -> Result<(), Error> {
    if depth > MAX_DEPTH {
        return Err(Error::Limit("objects nested too deep to write"));
    }
    match v {
        Object::Null => o.extend_from_slice(b"null"),
        Object::Bool(b) => o.extend_from_slice(if *b { b"true" } else { b"false" }),
        Object::Int(i) => obj::int(o, *i),
        Object::Real(r) => real(o, *r),
        Object::String(s) => string(o, s),
        Object::Name(n) => obj::name(o, &n.0),
        Object::Array(a) => {
            o.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    o.push(b' ');
                }
                write(o, x, depth + 1)?;
            }
            o.push(b']');
        }
        Object::Dict(d) => {
            o.extend_from_slice(b"<<");
            for (k, x) in d.iter() {
                obj::name(o, &k.0);
                o.push(b' ');
                write(o, x, depth + 1)?;
            }
            o.extend_from_slice(b">>");
        }
        Object::Ref(r) => {
            let _ = write!(obj::Fmt(o), "{} {} R", r.num, r.generation);
        }
        Object::Stream(_) => return Err(Error::Invalid("a stream inside another object")),
    }
    Ok(())
}

/// a real: up to ten decimals, trailing zeros dropped, no exponent; not finite -> 0
fn real(o: &mut Vec<u8>, v: f64) {
    if !v.is_finite() {
        o.push(b'0');
        return;
    }
    let start = o.len();
    if v.abs() >= 1e15 {
        let _ = write!(obj::Fmt(o), "{v:.0}");
    } else {
        let _ = write!(obj::Fmt(o), "{v:.10}");
        while o.last() == Some(&b'0') {
            o.pop();
        }
        if o.last() == Some(&b'.') {
            o.pop();
        }
    }
    if &o[start..] == b"-0" {
        o.truncate(start);
        o.push(b'0');
    }
}

/// a string: printable ASCII (and tab, newline) as a literal, anything else as hex
pub(crate) fn string(o: &mut Vec<u8>, s: &[u8]) {
    if s.iter().all(|&c| (0x20..=0x7E).contains(&c) || c == b'\n' || c == b'\t') {
        o.push(b'(');
        for &c in s {
            match c {
                b'\\' | b'(' | b')' => {
                    o.push(b'\\');
                    o.push(c);
                }
                b'\n' => o.extend_from_slice(b"\\n"),
                b'\t' => o.extend_from_slice(b"\\t"),
                _ => o.push(c),
            }
        }
        o.push(b')');
    } else {
        obj::hex(o, s);
    }
}

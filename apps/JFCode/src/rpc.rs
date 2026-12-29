// rpc -- the frames of the Language Server Protocol and the Debug Adapter Protocol ("Content-Length: N", an empty
// line, N bytes of JSON) and short ways to build and read JSON
//
//   frame(&value) -> bytes      Frames::feed(bytes) -> Vec<Value>
//   s(..) n(..) b(..) arr(..) obj([(k, v), ..])   values
//   at(&v, "body.stackFrames") / text(&v, "a.b") / num(&v, "a.b")   members by path

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use formats::json::{self, Limits, Value};

const LIMITS: Limits = Limits { bytes: 256 << 20, depth: 128, values: 8_000_000, string_bytes: 64 << 20, members: 2_000_000 };

pub fn s(t: &str) -> Value {
    Value::string(t)
}
pub fn n(v: usize) -> Value {
    Value::u64(v as u64)
}
pub fn b(v: bool) -> Value {
    Value::Bool(v)
}
pub fn arr(v: Vec<Value>) -> Value {
    Value::Array(v)
}
pub fn obj<const N: usize>(f: [(&str, Value); N]) -> Value {
    Value::object(f)
}

pub fn parse(t: &[u8]) -> Option<Value> {
    json::parse_with_limits(t, LIMITS).ok()
}

pub fn write(v: &Value) -> String {
    json::stringify_with_limits(v, LIMITS).unwrap_or_default()
}

/// a member by its path, "a.b.c"
pub fn at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(v, |v, k| v.get(k))
}
pub fn text<'a>(v: &'a Value, path: &str) -> &'a str {
    at(v, path).and_then(Value::as_str).unwrap_or("")
}
pub fn num(v: &Value, path: &str) -> Option<i64> {
    at(v, path).and_then(Value::as_i64)
}
pub fn flag(v: &Value, path: &str) -> bool {
    at(v, path).and_then(Value::as_bool).unwrap_or(false)
}
pub fn list<'a>(v: &'a Value, path: &str) -> &'a [Value] {
    at(v, path).and_then(Value::as_array).unwrap_or(&[])
}

pub fn frame(v: &Value) -> Vec<u8> {
    let t = write(v);
    let mut out = format!("Content-Length: {}\r\n\r\n", t.len()).into_bytes();
    out.extend_from_slice(t.as_bytes());
    out
}

/// bytes before the end of a header; without one it is no frame
const HEAD_MAX: usize = 64 << 10;

#[derive(Default)]
pub struct Frames {
    buf: Vec<u8>,
}

impl Frames {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Value> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            let Some(h) = self.buf.windows(4).position(|w| w == b"\r\n\r\n") else {
                if self.buf.len() > HEAD_MAX {
                    self.buf.drain(..self.buf.len() - 3); // (the end may just begin)
                }
                break;
            };
            let head = String::from_utf8_lossy(&self.buf[..h]).to_ascii_lowercase();
            let len = head.lines().find_map(|l| l.trim().strip_prefix("content-length:").and_then(|x| x.trim().parse::<usize>().ok()));
            let Some(len) = len.filter(|l| *l <= LIMITS.bytes) else {
                // no frame (a program that writes something else first), or one nobody could read: skip it
                self.buf.drain(..h + 4);
                continue;
            };
            if self.buf.len() < h + 4 + len {
                break;
            }
            if let Some(v) = parse(&self.buf[h + 4..h + 4 + len]) {
                out.push(v);
            }
            self.buf.drain(..h + 4 + len);
        }
        out
    }
}

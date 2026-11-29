// out -- the XML of Visio 2003-2010 that the binary objects become (vss/mod.rs): a writer of
// elements, attributes and cells with a limit on its size

use alloc::string::String;

use crate::props::{escape, escaped_len};
use crate::vsdx::Error;

pub(super) struct Out {
    pub s: String,
    max: usize,
    // a value that would not have fit was left out: the next check fails
    over: bool,
}

impl Out {
    pub fn new(max: usize) -> Out {
        Out { s: String::with_capacity(1 << 16), max, over: false }
    }

    fn check(&self) -> Result<(), Error> {
        if self.over || self.s.len() > self.max {
            return Err(Error::Limit("file"));
        }
        Ok(())
    }

    // escape `t` when what it becomes fits (checked before: escaping makes up to six bytes of
    // one), else mark the writer as over its limit
    fn escaped(&mut self, t: &str) {
        if self.s.len().saturating_add(escaped_len(t)) > self.max {
            self.over = true;
        } else {
            escape(t, &mut self.s);
        }
    }

    /// `<name` (attributes follow, then `close` or `end_empty`)
    pub fn open(&mut self, name: &str) {
        self.s.push('<');
        self.s.push_str(name);
    }

    /// ` name='value'` (escaped)
    pub fn attr(&mut self, name: &str, value: &str) {
        self.s.push(' ');
        self.s.push_str(name);
        self.s.push_str("='");
        self.escaped(value);
        self.s.push('\'');
    }

    /// `>`
    pub fn close(&mut self) -> Result<(), Error> {
        self.s.push('>');
        self.check()
    }

    /// `/>`
    pub fn end_empty(&mut self) -> Result<(), Error> {
        self.s.push_str("/>");
        self.check()
    }

    /// `</name>`
    pub fn end(&mut self, name: &str) -> Result<(), Error> {
        self.s.push_str("</");
        self.s.push_str(name);
        self.s.push('>');
        self.check()
    }

    /// text content (escaped)
    pub fn text(&mut self, t: &str) -> Result<(), Error> {
        self.escaped(t);
        self.check()
    }

    /// raw markup the caller made well-formed
    pub fn raw(&mut self, t: &str) -> Result<(), Error> {
        self.s.push_str(t);
        self.check()
    }

    /// a cell element: `<name F='..' Unit='..'>value</name>`
    pub fn cell(&mut self, name: &str, value: &str, unit: Option<&str>, formula: Option<&str>) -> Result<(), Error> {
        self.open(name);
        if let Some(u) = unit {
            self.attr("Unit", u);
        }
        if let Some(f) = formula {
            self.attr("F", f);
        }
        self.s.push('>');
        self.escaped(value);
        self.end(name)
    }
}

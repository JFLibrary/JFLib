// parts -- (Munster) geom.parts: the parts of a model made elsewhere (a .cell file, vorlage.rs) as meshes of the script; the pictures of
// one as a material's textures (model.material's pictures)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use script::{Cx, Fail, Value};

use super::{ModelHost, arg, map_of, shown, throw};
use crate::texgen::TexSpec;
use crate::vorlage;

/// `path` as seen from the folder of the module `file`, its .. and . worked out
fn neben(file: &str, path: &str) -> String {
    let mut weg: Vec<&str> = file.split('/').collect();
    weg.pop();
    for t in path.split('/') {
        match t {
            "" | "." => {}
            ".." if weg.last().is_some_and(|w| *w != "..") => {
                weg.pop();
            }
            t => weg.push(t),
        }
    }
    weg.join("/")
}

impl ModelHost<'_> {
    /// geom.parts(file, sum)
    pub(super) fn parts_fn(&mut self, cx: &mut Cx, name: &str, args: &[Value]) -> Result<Value, Fail> {
        let text = |cx: &mut Cx, i: usize, n: &str| match (cx.str(arg(args, i)).map(String::from), arg(args, i)) {
            (Some(s), _) => Ok(s),
            (None, Value::Nil) if i > 0 => Ok(String::new()),
            (None, v) => {
                let s = shown(cx, v);
                Err(throw(cx, name, &format!("{n} muss ein str sein, nicht {s}")))
            }
        };
        let (file, sum) = (text(cx, 0, "file")?, text(cx, 1, "sum")?);
        if !file.ends_with(vorlage::ENDUNG) {
            return Err(throw(cx, name, &format!("\"{file}\" ist keine Datei mit Teilen ({}, modeltool --vorlage)", vorlage::ENDUNG)));
        }
        let path = neben(&cx.position().file.replace('\\', "/"), &file);
        let teile = match (self.loader)(&path).and_then(|t| vorlage::teile(&t, &sum)) {
            Ok(t) => t,
            Err(e) => return Err(throw(cx, name, &format!("{path}: {e}"))),
        };
        let mut out = Vec::with_capacity(teile.len());
        for t in teile {
            let m = self.handle_own(cx, name, t.netz, true)?;
            let group = cx.new_str(&t.gruppe)?;
            out.push(map_of(cx, &[("group", group), ("material", Value::Int(t.stoff as i64)), ("m", m)])?);
        }
        cx.new_list(out)
    }

    /// a material's pictures: the texture that stands for them (None: it names none).  They are looked for here, so that a script
    /// takes them from where its modules may come from, and a file that is missing is told at its line
    pub(super) fn pictures_of(&mut self, cx: &mut Cx, name: &str, v: Value) -> Result<Option<TexSpec>, Fail> {
        let Some(p) = cx.map_get_str(v, "pictures").filter(|x| !matches!(x, Value::Nil)) else { return Ok(None) };
        let Some(base) = cx.str(p).map(String::from) else {
            let s = shown(cx, p);
            return Err(throw(cx, name, &format!("pictures muss ein str sein, nicht {s}")));
        };
        let path = neben(&cx.position().file.replace('\\', "/"), &base);
        if path.contains(' ') {
            return Err(throw(cx, name, &format!("{path}: ein Leerzeichen im Pfad der Bilder")));
        }
        let mut alle = String::new();
        for a in vorlage::ARTEN {
            match (self.loader)(&format!("{path}_{a}{}", vorlage::BILD)) {
                Ok(t) => alle.push_str(&t),
                Err(e) => return Err(throw(cx, name, &format!("{path}_{a}{}: {e}", vorlage::BILD))),
            }
        }
        // (their checksum in the texture's name: another picture is another texture for every cache)
        let mut t = TexSpec::new(&format!("{}{}:{path}", vorlage::ART, vorlage::summe(alle.as_bytes())));
        t.tile = [1.0, 1.0];
        Ok(Some(t))
    }
}

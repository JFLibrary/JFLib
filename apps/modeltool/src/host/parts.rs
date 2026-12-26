// parts -- (Munster) geom.parts: the parts of a model made elsewhere (a .cell file, vorlage.rs) as meshes of the script; the pictures of
// one as a material's textures (model.material's pictures)

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use script::{Cx, Fail, Value};

use super::{ModelHost, SkinMode, arg, map_of, shown, throw};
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

    /// model.skin's {weights, group}: how a part of a figure made elsewhere hangs on the skeleton's bones of the same names
    pub(super) fn gewichte_of(&mut self, cx: &mut Cx, name: &str, sid: usize, file: &str, group: &str) -> Result<SkinMode, Fail> {
        let path = neben(&cx.position().file.replace('\\', "/"), file);
        let h = match (self.loader)(&path).and_then(|t| vorlage::Haut::decode(&t)) {
            Ok(h) => h,
            Err(e) => return Err(throw(cx, name, &format!("{path}: {e}"))),
        };
        let Some((_, orte)) = h.teile.iter().find(|t| t.0 == group) else { return Err(throw(cx, name, &format!("{path} hat kein Teil \"{group}\""))) };
        // (only the bones something hangs on: a maker's helpers may be missing here)
        let mut nr = vec![0u16; h.knochen.len()];
        for (k, n) in h.knochen.iter().enumerate() {
            if orte.iter().any(|o| (0..4).any(|i| o.1[i] > 0 && o.0[i] as usize == k)) {
                let v = cx.new_str(n)?;
                nr[k] = self.bone_of(cx, name, sid, v)? as u16;
            }
        }
        Ok(SkinMode::Orte(orte.iter().map(|(j, w)| (j.map(|j| nr.get(j as usize).copied().unwrap_or(0)), w.map(|w| w as f64 / 255.0))).collect()))
    }

    /// a material's pictures: the texture that stands for them (None: it names none).  They are looked for here, so that a script
    /// takes them from where its modules may come from, and a file that is missing is told at its line
    pub(super) fn pictures_of(&mut self, cx: &mut Cx, name: &str, v: Value) -> Result<Option<TexSpec>, Fail> {
        let Some(p) = cx.map_get_str(v, "pictures").filter(|x| !matches!(x, Value::Nil)) else { return Ok(None) };
        let zwei: Option<Vec<String>> = cx.list(p).map(|l| l.to_vec()).and_then(|l| l.into_iter().map(|v| cx.str(v).map(String::from)).collect());
        let Some(base) = cx.str(p).map(|s| [String::from(s)].to_vec()).or(zwei.filter(|z| z.len() == 2)) else {
            let s = shown(cx, p);
            return Err(throw(cx, name, &format!("pictures muss ein str sein oder [Farbe, Relief], nicht {s}")));
        };
        let hier = cx.position().file.replace('\\', "/");
        let path = base.iter().map(|b| neben(&hier, b)).collect::<Vec<_>>().join("|");
        if path.contains(' ') {
            return Err(throw(cx, name, &format!("{path}: ein Leerzeichen im Pfad der Bilder")));
        }
        let mut alle = String::new();
        for d in vorlage::dateien(&path) {
            match (self.loader)(&d) {
                Ok(t) => alle.push_str(&t),
                Err(e) => return Err(throw(cx, name, &format!("{d}: {e}"))),
            }
        }
        // (their checksum in the texture's name: another picture is another texture for every cache)
        let mut t = TexSpec::new(&format!("{}{}:{path}", vorlage::ART, vorlage::summe(alle.as_bytes())));
        t.tile = [1.0, 1.0];
        Ok(Some(t))
    }
}

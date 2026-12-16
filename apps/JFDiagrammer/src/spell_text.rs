// spell_text -- (JD20) proofing while a shape's text is edited (TX-07, LG-09): the language of
// each run into the editor, RT_SPELL, AutoCorrect while typing, the rows of the languages when
// the text goes back into the shape
//
//   EditLangs                  app.spell.edit: the Character row of every shown character and
//                              the editor's languages when the editing began, the editor's
//                              state after the last pass (AutoCorrect)
//   begin(app, s, doc, typed)  (edit_text::begin_with) each run's LangID as Fmt::lang of
//                              the editor (a run without one: "", the editing language of
//                              spell_setup; a typed first character takes the first run's)
//   flags(app, s) -> RT_*      RT_SPELL while Rechtschreibung während der Eingabe überprüfen is
//                              on and the shape is proofed (NoProofing 0)
//   after(app)                 (edit_text::frame) a word ended by a blank, punctuation or Enter:
//                              the AutoCorrect of its language corrects it (one undo step of
//                              the editor, Ctrl+Z takes it back)
//   char_langs(doc) -> Vec<String>   the language of every character of the editor's text
//   changed(edit, langs)       a language was set in the editor (the text alone did not change)
//   items(tx, s, edit, old, new, langs, items, marks) -> Option<items>   (edit_text::end) the
//                              new text with cp marks: unchanged characters keep their rows, new
//                              ones take the row before them, a language set in the editor gets
//                              a row with that LangID (lang::row_with_lang); None when it all is
//                              one row as before (edit_text's keep_marks then)
//   marks_text(app, ui) -> String    the marked words of the editor (test aid of --spell-dir)
//
// LangID is written only for a language the user set (the dialog Sprache, RU-04): a text
// without one stays without, its words are checked in the editing language.

use alloc::string::String;
use alloc::vec::Vec;

use diagram_core::{lang, EditError, ShapeRef, SheetRef, TextItem, Transaction};
use ui::i18n::t;
use ui::*;

use crate::spell_setup;
use crate::Diagrammer;

/// the editor's languages (see the module header)
#[derive(Default)]
pub(crate) struct EditLangs {
    pub cps: Vec<u32>,
    pub langs0: Vec<String>,
    last: (u64, usize, usize),
}

// the byte offset of character k of a text (its length after the last)
fn byte_of(text: &str, k: usize) -> usize {
    text.char_indices().nth(k).map_or(text.len(), |(b, _)| b)
}

/// (edit_text::begin_with) the runs' languages into the editor (see the module header)
pub(crate) fn begin(app: &mut Diagrammer, s: ShapeRef, doc: &mut RichDoc, typed: bool) {
    let Some(o) = app.opened.as_ref() else { return };
    let runs = lang::runs(&o.doc, s);
    let cps = lang::cps(&o.doc, s);
    let text = doc.text();
    let n = text.chars().count();
    let keep = doc.selection();
    if typed {
        if let Some(l) = runs.first().and_then(|r| r.lang.clone()) {
            doc.set_selection(TextSel::new(TextPos::new(0, 0), doc.end()));
            doc.set_lang(&l);
        }
    } else {
        for r in &runs {
            let Some(l) = &r.lang else { continue };
            let (a, b) = (r.start.min(n), r.end.min(n));
            if a >= b && n > 0 {
                continue;
            }
            let (pa, pb) = (doc.unflat(byte_of(&text, a)), doc.unflat(byte_of(&text, b)));
            doc.set_selection(TextSel::new(pa, pb));
            doc.set_lang(l);
        }
    }
    doc.set_selection(keep);
    let caret = doc.flat(doc.selection().caret);
    app.spell.edit = EditLangs { cps, langs0: char_langs(doc), last: (doc.revision(), caret, doc.text().len()) };
}

/// the editor's flags of proofing: RT_SPELL (see the module header)
pub(crate) fn flags(app: &Diagrammer, s: ShapeRef) -> u32 {
    let proofed = app.opened.as_ref().is_some_and(|o| !lang::no_proofing(&o.doc, s));
    if proofed && app.opts.get(&crate::options::PROOF_TYPING) { RT_SPELL } else { 0 }
}

/// the language of every character of the editor's text (paragraph breaks: the one before)
pub(crate) fn char_langs(doc: &RichDoc) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for (i, p) in doc.paras().iter().enumerate() {
        if i > 0 {
            let l = v.last().cloned().unwrap_or_default();
            v.push(l);
        }
        for (s, f) in p.runs() {
            for _ in s.chars() {
                v.push(f.lang.clone());
            }
        }
    }
    v
}

/// a language was set in the editor since the editing began
pub(crate) fn changed(edit: &EditLangs, langs: &[String]) -> bool {
    edit.langs0.as_slice() != langs
}

/// (edit_text::end) the new text's items with the rows of its languages (see the module header);
/// `marks`: the pp and tp marks that go in front
#[allow(clippy::too_many_arguments)]
pub(crate) fn items(tx: &mut Transaction, s: ShapeRef, edit: &EditLangs, old: &str, new: &str, langs: &[String], items: &[TextItem], marks: Vec<TextItem>) -> Result<Option<Vec<TextItem>>, EditError> {
    let o: Vec<char> = old.chars().collect();
    let n: Vec<char> = new.chars().collect();
    let mut p = 0;
    while p < o.len() && p < n.len() && o[p] == n[p] {
        p += 1;
    }
    let mut sfx = 0;
    while sfx < o.len() - p && sfx < n.len() - p && o[o.len() - 1 - sfx] == n[n.len() - 1 - sfx] {
        sfx += 1;
    }
    let old_cp = |i: usize| edit.cps.get(i).or(edit.cps.last()).copied().unwrap_or(0);
    // the row each character had or takes (a new one: the row before it)
    let mut cps: Vec<u32> = Vec::with_capacity(n.len() + 1);
    for i in 0..n.len() {
        let c = if i < p {
            old_cp(i)
        } else if i >= n.len() - sfx {
            old_cp(i + o.len() - n.len())
        } else if i > 0 {
            cps[i - 1]
        } else {
            old_cp(p)
        };
        cps.push(c);
    }
    // a language set in the editor that differs from its row's: a row with it
    let sheet = SheetRef::Shape(s);
    let mut have: Vec<(u32, Option<String>)> = Vec::new();
    let mut made: Vec<(u32, String, u32)> = Vec::new();
    for i in 0..n.len() {
        let want = langs.get(i).map_or("", String::as_str);
        if want.is_empty() {
            continue;
        }
        let c = cps[i];
        let cur = match have.iter().find(|h| h.0 == c) {
            Some(h) => h.1.clone(),
            None => {
                let l = lang::row_lang(tx.doc(), sheet, c);
                have.push((c, l.clone()));
                l
            }
        };
        if cur.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(want)) {
            continue;
        }
        let r = match made.iter().find(|m| m.0 == c && m.1 == want) {
            Some(m) => m.2,
            None => {
                let r = lang::row_with_lang(tx, s, c, want)?;
                made.push((c, String::from(want), r));
                r
            }
        };
        cps[i] = r;
    }
    // Visio's end mark: the row of the last character
    let end = cps.last().copied().unwrap_or_else(|| old_cp(0));
    cps.push(end);
    let first = cps[0];
    if made.is_empty() && cps.iter().all(|&c| c == first) && first == old_cp(0) {
        return Ok(None);
    }
    let doc = tx.doc();
    let len = |it: &TextItem| lang::item_len(doc, sheet, it);
    let mut out = marks;
    out.extend(lang::mark_runs(items.to_vec(), &cps, &len));
    // one Character row per run, as Visio reads them
    Ok(Some(lang::own_rows(tx, s, out)?))
}

/// (edit_text::frame, after the editor's pass) AutoCorrect at each word ended by what was typed
/// since the last pass (a script may type several words in one pass)
pub(crate) fn after(app: &mut Diagrammer) {
    let Some(te) = app.text.as_ref() else { return };
    let doc = &te.doc;
    let (rev, sel) = (doc.revision(), doc.selection());
    let text = doc.text();
    let caret = doc.flat(sel.caret);
    let last = app.spell.edit.last;
    app.spell.edit.last = (rev, caret, text.len());
    if rev == last.0 || !sel.is_empty() || text.len() <= last.2 {
        return;
    }
    let grown = text.len() - last.2;
    if grown > 256 || caret != last.1 + grown || !text.is_char_boundary(last.1) || !text.is_char_boundary(caret) {
        return;
    }
    // the words ended by a typed delimiter, from the left; a fix moves what follows
    let (mut from, mut caret) = (last.1, caret);
    loop {
        let Some(te) = app.text.as_ref() else { return };
        let text = te.doc.text();
        let Some((i, c)) = text[from..caret].char_indices().find(|&(_, c)| !(c.is_alphanumeric() || c == '\'' || c == '-')) else { break };
        let end = from + i + c.len_utf8();
        let at = te.doc.unflat(from + i);
        let mut tag = te.doc.para(at.line).fmt_at(at.byte.saturating_sub(1)).lang.clone();
        if tag.is_empty() {
            tag = spell_setup::editing_lang(app);
        }
        let fix = spell_setup::autocorrect(app, &tag).correct(&text[..end]);
        from = end;
        let Some(fix) = fix else { continue };
        let Some(te) = app.text.as_mut() else { return };
        let d = &mut te.doc;
        let (a, b) = (d.unflat(fix.start), d.unflat(fix.end));
        let delta = fix.with.len() as isize - (fix.end - fix.start) as isize;
        d.group_begin(t("AutoKorrektur"));
        d.set_selection(TextSel::new(a, b));
        d.insert_text(&fix.with);
        caret = (caret as isize + delta) as usize;
        from = (from as isize + delta) as usize;
        let at = d.unflat(caret);
        d.set_selection(TextSel::at(at));
        d.group_end();
    }
    if let Some(te) = app.text.as_ref() {
        app.spell.edit.last = (te.doc.revision(), caret, te.doc.text().len());
    }
}

/// the marked words of the editor, joined (test aid of --spell-dir)
pub(crate) fn marks_text(app: &Diagrammer, ui: &Ui) -> String {
    let Some(te) = app.text.as_ref() else { return String::new() };
    let text = te.doc.text();
    let v: Vec<&str> = ui.spell_errors(crate::edit_text::ID_TEXT).iter().filter_map(|&(a, b)| text.get(a..b)).collect();
    if v.is_empty() { String::from("-") } else { v.join(", ") }
}

/// the first pp and tp marks of a text (what edit_text's keep_marks keeps besides the cp)
pub(crate) fn lead_marks(old: Option<&diagram_core::Text>) -> Vec<TextItem> {
    let mut v: Vec<TextItem> = Vec::new();
    for it in old.map_or(&[][..], |t| &t.items[..]) {
        if matches!(it, TextItem::Pp(_) | TextItem::Tp(_)) && !v.iter().any(|x| core::mem::discriminant(x) == core::mem::discriminant(it)) {
            v.push(it.clone());
        }
    }
    v
}

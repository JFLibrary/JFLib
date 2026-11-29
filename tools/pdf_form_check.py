#!/usr/bin/env python3
"""pdf_form_check.py -- lib/pdf's forms (the writer's fields, pdf::edit filling them in and
flattening them, drawing fields without appearances) against qpdf, Poppler, pdfsig and
Ghostscript

The forms: the writer's (`pdftest --form`: every kind of field, one in an embedded font), forms
made here (text fields of every quadding, multiline, comb, password, borders S D B I U, turned
90 degrees, background colours; combo and list boxes; check boxes and radio buttons with and
without appearances; parents with kids; a cross-reference stream with object streams), each of
them also encrypted (RC4 40 and 128 bit, AES-128, AES-256), and CUPS's two forms
(/usr/share/cups/data/form_english.pdf, form_russian.pdf) when they are there.  For each form:

  - `pdftest --fill` sets its fields (Latin text, Cyrillic, Chinese and Arabic in some, so the
    fallback fonts of the system come in), saved as an incremental update
  - qpdf (libqpdf.so.30 through ctypes) checks the file (qpdf_check_pdf: no errors) and reads
    the values from /V
  - Poppler (libpoppler-glib.so.8 through ctypes) reads the values as a viewer shows them
  - the page drawn by `pdftest --render` and by pdftoppm: at most --max (0.5) percent of the
    pixels differ (tools/pdf_render_check.py's measure)
  - flattened: qpdf checks it, Poppler finds no fields, and pdftoppm draws it as it drew the
    filled form
  - Ghostscript reads every file without an error (reported, not counted)

And: Poppler fills the forms made here and saves them, `pdftest --read` reads its values; forms
with NeedAppearances (values, no appearances) drawn by Poppler, which makes its own appearances,
and by pdftest (where the ink of each field lies is compared); a file signed with a certificate
openssl makes here (adbe.pkcs7.detached) stays valid for pdfsig after another field is filled.

  python tools/pdf_form_check.py [--exe build/linux/pdftest] [--keep DIR] [--only NAME]

Nothing is downloaded.  Exit code 1 when a check fails.
"""
import argparse
import ctypes
import json
import shutil
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pdf_read_check as prc  # noqa: E402
from pdf_read_check import Pdf  # noqa: E402

try:
    from PIL import Image
    from pdf_render_check import diff_metric  # noqa: E402
except ImportError:  # pragma: no cover
    Image = None

ROOT = Path(__file__).resolve().parents[1]
US = "\x1f"


# ------------------------------------------------------------------ qpdf


class Qpdf:
    """libqpdf's C API: check a file, read the values of its fields"""

    def __init__(self):
        self.l = ctypes.CDLL("libqpdf.so.30")
        L = self.l
        L.qpdf_init.restype = ctypes.c_void_p
        for f in ("qpdf_read", "qpdf_check_pdf", "qpdf_more_warnings", "qpdf_has_error"):
            getattr(L, f).restype = ctypes.c_int
        L.qpdf_read.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_char_p]
        L.qpdf_check_pdf.argtypes = [ctypes.c_void_p]
        L.qpdf_more_warnings.argtypes = [ctypes.c_void_p]
        L.qpdf_has_error.argtypes = [ctypes.c_void_p]
        L.qpdf_next_warning.restype = ctypes.c_void_p
        L.qpdf_next_warning.argtypes = [ctypes.c_void_p]
        L.qpdf_get_error.restype = ctypes.c_void_p
        L.qpdf_get_error.argtypes = [ctypes.c_void_p]
        L.qpdf_get_error_full_text.restype = ctypes.c_char_p
        L.qpdf_get_error_full_text.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        L.qpdf_cleanup.argtypes = [ctypes.POINTER(ctypes.c_void_p)]
        L.qpdf_set_suppress_warnings.argtypes = [ctypes.c_void_p, ctypes.c_int]
        oh = ctypes.c_uint
        L.qpdf_get_root.restype = oh
        L.qpdf_get_root.argtypes = [ctypes.c_void_p]
        L.qpdf_oh_get_key.restype = oh
        L.qpdf_oh_get_key.argtypes = [ctypes.c_void_p, oh, ctypes.c_char_p]
        L.qpdf_oh_has_key.restype = ctypes.c_int
        L.qpdf_oh_has_key.argtypes = [ctypes.c_void_p, oh, ctypes.c_char_p]
        L.qpdf_oh_get_array_n_items.restype = ctypes.c_int
        L.qpdf_oh_get_array_n_items.argtypes = [ctypes.c_void_p, oh]
        L.qpdf_oh_get_array_item.restype = oh
        L.qpdf_oh_get_array_item.argtypes = [ctypes.c_void_p, oh, ctypes.c_int]
        for f in ("qpdf_oh_is_array", "qpdf_oh_is_string", "qpdf_oh_is_name", "qpdf_oh_is_dictionary", "qpdf_oh_get_object_id"):
            getattr(L, f).restype = ctypes.c_int
            getattr(L, f).argtypes = [ctypes.c_void_p, oh]
        L.qpdf_oh_get_utf8_value.restype = ctypes.c_char_p
        L.qpdf_oh_get_utf8_value.argtypes = [ctypes.c_void_p, oh]
        L.qpdf_oh_get_name.restype = ctypes.c_char_p
        L.qpdf_oh_get_name.argtypes = [ctypes.c_void_p, oh]

    def _open(self, path, pw):
        q = ctypes.c_void_p(self.l.qpdf_init())
        self.l.qpdf_set_suppress_warnings(q, 1)
        r = self.l.qpdf_read(q, str(path).encode(), (pw or "").encode())
        return q, r

    def _close(self, q):
        self.l.qpdf_cleanup(ctypes.byref(q))

    def check(self, path, pw=None):
        """(no errors, the messages)"""
        q, r = self._open(path, pw)
        msgs = []
        try:
            if r & 2:
                e = self.l.qpdf_get_error(q)
                return False, [self.l.qpdf_get_error_full_text(q, e).decode(errors="replace")]
            r = self.l.qpdf_check_pdf(q)
            while self.l.qpdf_more_warnings(q):
                w = self.l.qpdf_next_warning(q)
                msgs.append(self.l.qpdf_get_error_full_text(q, w).decode(errors="replace"))
            if self.l.qpdf_has_error(q):
                e = self.l.qpdf_get_error(q)
                msgs.append(self.l.qpdf_get_error_full_text(q, e).decode(errors="replace"))
            return (r & 2) == 0, msgs
        finally:
            self._close(q)

    def fields(self, path, pw=None):
        """full name -> the value as pdf::read gives it (text, a button's state, chosen options)"""
        q, r = self._open(path, pw)
        L = self.l
        out = {}
        try:
            if r & 2:
                return None
            root = L.qpdf_get_root(q)
            form = L.qpdf_oh_get_key(q, root, b"/AcroForm")
            if not L.qpdf_oh_is_dictionary(q, form):
                return out
            seen = set()

            def val(o):
                if L.qpdf_oh_is_string(q, o):
                    return [L.qpdf_oh_get_utf8_value(q, o).decode()]
                if L.qpdf_oh_is_name(q, o):
                    return [L.qpdf_oh_get_name(q, o).decode()[1:]]
                if L.qpdf_oh_is_array(q, o):
                    return [v for i in range(L.qpdf_oh_get_array_n_items(q, o)) for v in val(L.qpdf_oh_get_array_item(q, o, i))]
                return []

            def walk(node, parent, v, depth):
                oid = L.qpdf_oh_get_object_id(q, node)
                if depth > 32 or (oid and oid in seen):
                    return
                seen.add(oid)
                name = parent
                if L.qpdf_oh_has_key(q, node, b"/T"):
                    t = L.qpdf_oh_get_utf8_value(q, L.qpdf_oh_get_key(q, node, b"/T")).decode()
                    name = f"{parent}.{t}" if parent else t
                if L.qpdf_oh_has_key(q, node, b"/V"):
                    v = val(L.qpdf_oh_get_key(q, node, b"/V"))
                kids = L.qpdf_oh_get_key(q, node, b"/Kids")
                n = L.qpdf_oh_get_array_n_items(q, kids) if L.qpdf_oh_is_array(q, kids) else 0
                fk = [L.qpdf_oh_get_array_item(q, kids, i) for i in range(n)]
                fk = [k for k in fk if L.qpdf_oh_has_key(q, k, b"/T")]
                if fk:
                    for k in fk:
                        walk(k, name, v, depth + 1)
                else:
                    out[name] = v if v is not None else []

            fields = L.qpdf_oh_get_key(q, form, b"/Fields")
            for i in range(L.qpdf_oh_get_array_n_items(q, fields)):
                walk(L.qpdf_oh_get_array_item(q, fields, i), "", None, 0)
            return out
        finally:
            self._close(q)


# ------------------------------------------------------------------ Poppler


class GList(ctypes.Structure):
    pass


GList._fields_ = [("data", ctypes.c_void_p), ("next", ctypes.POINTER(GList)), ("prev", ctypes.POINTER(GList))]


class Rect(ctypes.Structure):
    _fields_ = [("x1", ctypes.c_double), ("y1", ctypes.c_double), ("x2", ctypes.c_double), ("y2", ctypes.c_double)]


class Mapping(ctypes.Structure):
    _fields_ = [("area", Rect), ("field", ctypes.c_void_p)]


class Poppler:
    """libpoppler-glib: the fields as a viewer has them, and filling them in"""

    def __init__(self):
        self.p = ctypes.CDLL("libpoppler-glib.so.8")
        self.g = ctypes.CDLL("libglib-2.0.so.0")
        self.o = ctypes.CDLL("libgobject-2.0.so.0")
        P, vp = self.p, ctypes.c_void_p
        P.poppler_document_new_from_file.restype = vp
        P.poppler_document_new_from_file.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.POINTER(vp)]
        P.poppler_document_get_n_pages.argtypes = [vp]
        P.poppler_document_get_page.restype = vp
        P.poppler_document_get_page.argtypes = [vp, ctypes.c_int]
        P.poppler_page_get_form_field_mapping.restype = ctypes.POINTER(GList)
        P.poppler_page_get_form_field_mapping.argtypes = [vp]
        P.poppler_page_free_form_field_mapping.argtypes = [ctypes.POINTER(GList)]
        P.poppler_form_field_get_field_type.argtypes = [vp]
        P.poppler_form_field_get_name.restype = vp
        P.poppler_form_field_get_name.argtypes = [vp]
        P.poppler_form_field_text_get_text.restype = vp
        P.poppler_form_field_text_get_text.argtypes = [vp]
        P.poppler_form_field_text_set_text.argtypes = [vp, ctypes.c_char_p]
        P.poppler_form_field_button_get_button_type.argtypes = [vp]
        P.poppler_form_field_button_get_state.argtypes = [vp]
        P.poppler_form_field_button_set_state.argtypes = [vp, ctypes.c_int]
        P.poppler_form_field_choice_get_n_items.argtypes = [vp]
        P.poppler_form_field_choice_get_item.restype = vp
        P.poppler_form_field_choice_get_item.argtypes = [vp, ctypes.c_int]
        P.poppler_form_field_choice_is_item_selected.argtypes = [vp, ctypes.c_int]
        P.poppler_form_field_choice_select_item.argtypes = [vp, ctypes.c_int]
        P.poppler_form_field_choice_unselect_all.argtypes = [vp]
        P.poppler_form_field_choice_get_text.restype = vp
        P.poppler_form_field_choice_get_text.argtypes = [vp]
        P.poppler_form_field_choice_get_choice_type.argtypes = [vp]
        P.poppler_document_save.argtypes = [vp, ctypes.c_char_p, ctypes.POINTER(vp)]
        self.g.g_free.argtypes = [vp]
        self.o.g_object_unref.argtypes = [vp]

    def _s(self, ptr):
        if not ptr:
            return None
        s = ctypes.string_at(ptr).decode(errors="replace")
        self.g.g_free(ptr)
        return s

    def open(self, path, pw=None):
        err = ctypes.c_void_p()
        d = self.p.poppler_document_new_from_file(Path(path).resolve().as_uri().encode(), pw.encode() if pw else None, ctypes.byref(err))
        return d

    def each(self, doc, fn):
        """fn(field, kind, name) for every widget of every page"""
        for i in range(self.p.poppler_document_get_n_pages(doc)):
            page = self.p.poppler_document_get_page(doc, i)
            lst = self.p.poppler_page_get_form_field_mapping(page)
            node = lst
            while node:
                m = ctypes.cast(node.contents.data, ctypes.POINTER(Mapping)).contents
                f = m.field
                name = self._s(self.p.poppler_form_field_get_name(f)) or ""
                fn(f, self.p.poppler_form_field_get_field_type(f), name, (m.area.x1, m.area.y1, m.area.x2, m.area.y2))
                node = node.contents.next
            if lst:
                self.p.poppler_page_free_form_field_mapping(lst)
            self.o.g_object_unref(page)

    def values(self, path, pw=None):
        """full name -> value (text; Yes/Off of a check box; the chosen items' texts)"""
        doc = self.open(path, pw)
        if not doc:
            return None
        out = {}
        P = self.p

        def one(f, kind, name, _):
            if kind == 2:
                out[name] = [self._s(P.poppler_form_field_text_get_text(f)) or ""]
            elif kind == 1 and P.poppler_form_field_button_get_button_type(f) == 1:
                out[name] = ["Yes" if P.poppler_form_field_button_get_state(f) else "Off"]
            elif kind == 1 and P.poppler_form_field_button_get_button_type(f) == 2:
                if P.poppler_form_field_button_get_state(f):
                    out[name] = ["on"]
                else:
                    out.setdefault(name, ["Off"])
            elif kind == 3:
                n = P.poppler_form_field_choice_get_n_items(f)
                sel = [self._s(P.poppler_form_field_choice_get_item(f, i)) for i in range(n) if P.poppler_form_field_choice_is_item_selected(f, i)]
                if not sel and P.poppler_form_field_choice_get_choice_type(f) == 0:
                    t = self._s(P.poppler_form_field_choice_get_text(f))
                    sel = [t] if t else []
                out[name] = sel
        self.each(doc, one)
        self.o.g_object_unref(doc)
        return out

    def fill(self, path, out, values, pw=None):
        """set text fields, check boxes and choices as values says (name -> value), save as out"""
        doc = self.open(path, pw)
        if not doc:
            return False
        P = self.p

        def one(f, kind, name, _):
            if name not in values:
                return
            v = values[name]
            if kind == 2:
                P.poppler_form_field_text_set_text(f, v.encode())
            elif kind == 1 and P.poppler_form_field_button_get_button_type(f) == 1:
                P.poppler_form_field_button_set_state(f, 1 if v else 0)
            elif kind == 3:
                n = P.poppler_form_field_choice_get_n_items(f)
                P.poppler_form_field_choice_unselect_all(f)
                for i in range(n):
                    if self._s(P.poppler_form_field_choice_get_item(f, i)) in v:
                        P.poppler_form_field_choice_select_item(f, i)
        self.each(doc, one)
        err = ctypes.c_void_p()
        ok = P.poppler_document_save(doc, Path(out).resolve().as_uri().encode(), ctypes.byref(err))
        self.o.g_object_unref(doc)
        return bool(ok)

    def rects(self, path):
        """name -> the widget rectangles"""
        doc = self.open(path)
        out = {}
        if not doc:
            return out
        self.each(doc, lambda f, k, n, r: out.setdefault(n, []).append(r))
        self.o.g_object_unref(doc)
        return out


# ------------------------------------------------------------------ forms made here


def ap(p, w, h, content, res=b""):
    return p.add(Pdf.stream(b"/Type /XObject /Subtype /Form /BBox [0 0 %g %g] /Resources << %s >>" % (w, h, res), content))


def form_doc(fields, objstm=False, need=False, page_h=400):
    """one page (300 x page_h) with the fields: [(dict body without << >>, kids ...)]; each
    gets its widget(s) on the page"""
    p = Pdf()
    cat, pages, page = p.add(b""), p.add(b""), p.add(b"")
    helv = p.add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    content = p.add(Pdf.stream(b"", b"0.9 g 0 0 300 4 re f"))
    roots, annots = [], []
    for f in fields:
        body, kids = f[0], f[1] if len(f) > 1 else []
        n = p.add(b"")
        if kids:
            kn = []
            for k in kids:
                kb = k if isinstance(k, bytes) else k(p)
                m = p.add(b"<< /Type /Annot /Subtype /Widget /Parent %d 0 R /P %d 0 R %s >>" % (n, page, kb))
                kn.append(m)
                annots.append(m)
            p.objs[n] = b"<< %s /Kids [%s] >>" % (body if isinstance(body, bytes) else body(p), b" ".join(b"%d 0 R" % k for k in kn))
        else:
            p.objs[n] = b"<< /Type /Annot /Subtype /Widget /P %d 0 R %s >>" % (page, body if isinstance(body, bytes) else body(p))
            annots.append(n)
        roots.append(n)
    acro = p.add(b"<< /Fields [%s] /DR << /Font << /Helv %d 0 R >> >> /DA (/Helv 0 Tf 0 g)%s >>" % (b" ".join(b"%d 0 R" % r for r in roots), helv, b" /NeedAppearances true" if need else b""))
    p.objs[cat] = b"<< /Type /Catalog /Pages %d 0 R /AcroForm %d 0 R >>" % (pages, acro)
    p.objs[pages] = b"<< /Type /Pages /Kids [%d 0 R] /Count 1 >>" % page
    p.objs[page] = b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 300 %d] /Contents %d 0 R /Resources << /Font << /Helv %d 0 R >> >> /Annots [%s] >>" % (pages, page_h, content, helv, b" ".join(b"%d 0 R" % a for a in annots))
    return p, cat


def button_aps(p, w, h, on=b"Yes", glyph=b"0 0 0 rg 4 4 m 8 2 l 14 12 l 8 4 l f"):
    yes = ap(p, w, h, b"1 1 1 rg 0 0 %g %g re f 0 0 0 RG 0.5 0.5 %g %g re S " % (w, h, w - 1, h - 1) + glyph)
    off = ap(p, w, h, b"1 1 1 rg 0 0 %g %g re f 0 0 0 RG 0.5 0.5 %g %g re S" % (w, h, w - 1, h - 1))
    return b"/AP << /N << /%s %d 0 R /Off %d 0 R >> >>" % (on, yes, off)


def made_forms():
    """name -> (Pdf, root, values to set, values expected after); several kinds of fields"""
    out = {}
    tx = lambda name, rect, extra=b"": (b"/FT /Tx /T (%s) /Rect [%s] %s" % (name, rect, extra),)
    fields = [
        tx(b"left", b"10 360 140 380", b"/MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"centre", b"150 360 290 380", b"/Q 1 /MK << /BC [0 0 1] /BG [0.9 0.9 1] >> /BS << /W 2 /S /D >>"),
        tx(b"right", b"10 330 140 350", b"/Q 2 /DA (/Helv 11 Tf 0 0.5 0 rg) /MK << /BC [1 0 0] >> /BS << /S /B >>"),
        tx(b"inset", b"150 330 290 350", b"/MK << /BC [0 0 0] /BG [1 1 0.8] >> /BS << /S /I >>"),
        tx(b"under", b"10 300 140 320", b"/MK << /BC [0 0 0] >> /BS << /S /U >>"),
        tx(b"comb", b"150 300 290 320", b"/Ff 16777216 /MaxLen 7 /MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"multi", b"10 230 140 290", b"/Ff 4096 /DA (/Helv 9 Tf 0 g) /MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"turned", b"150 230 170 290", b"/MK << /R 90 /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"pass", b"180 270 290 290", b"/Ff 8192 /MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"cyr", b"180 240 290 260", b"/MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"han", b"10 200 140 220", b"/MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        tx(b"arab", b"150 200 290 220", b"/Q 2 /MK << /BC [0 0 0] >> /BS << /W 1 >>"),
        (b"/FT /Ch /T (combo) /Ff 131072 /Opt [(Eins) (Zwei) (Drei)] /V (Eins) /Rect [10 170 140 190] /MK << /BC [0 0 0] >> /BS << /W 1 >>",),
        (b"/FT /Ch /T (list) /Ff 2097152 /Opt [(rot) (gr\xfcn) (blau) (gelb)] /Rect [150 120 290 190] /MK << /BC [0 0 0] >> /BS << /W 1 >>",),
        (lambda p: b"/FT /Btn /T (box) /Rect [10 140 30 160] /MK << /BC [0 0 0] >> /BS << /W 1 >> /AS /Off /V /Off " + button_aps(p, 20, 20),),
        (b"/FT /Btn /T (plain) /Rect [40 140 60 160] /MK << /BC [0 0 0] /CA (8) >> /BS << /W 1 >>",),
        (b"/FT /Btn /T (radio) /Ff 49152", [lambda p: b"/Rect [10 110 30 130] /AS /Off " + button_aps(p, 20, 20, b"a"), lambda p: b"/Rect [40 110 60 130] /AS /Off " + button_aps(p, 20, 20, b"b")]),
        (b"/T (group) /FT /Tx /DA (/Helv 10 Tf 0 0 1 rg)", []),
    ]
    # the last: a parent whose kids are fields
    fields.pop()
    values = {
        "left": "Links", "centre": "Mitte", "right": "Rechts 123", "inset": "Eingelassen", "under": "Unterstrichen",
        "comb": "1234567", "multi": "Ein langer Text, der in mehreren Zeilen steht\nund ein Absatz", "turned": "Gedreht",
        "pass": "geheim", "cyr": "Привет", "han": "漢字のテスト", "arab": "مرحبا", "combo": ["Drei"], "list": ["rot", "blau"],
        "box": True, "plain": True, "radio": ["b"],
    }
    p, root = form_doc(fields)
    out["kinds"] = (p, root, values)
    # parents with kids, inherited /FT and /DA, in a cross-reference stream with object streams
    p = Pdf()
    cat, pages, page = p.add(b""), p.add(b""), p.add(b"")
    helv = p.add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>")
    content = p.add(Pdf.stream(b"", b""))
    parent = p.add(b"")
    a, b_ = p.add(b""), p.add(b"")
    p.objs[a] = b"<< /T (a) /Parent %d 0 R /Type /Annot /Subtype /Widget /Rect [10 60 140 80] /P %d 0 R /MK << /BC [0 0 0] >> >>" % (parent, page)
    p.objs[b_] = b"<< /T (b) /Parent %d 0 R /Type /Annot /Subtype /Widget /Rect [150 60 290 80] /P %d 0 R /MK << /BC [0 0 0] >> /Q 1 >>" % (parent, page)
    p.objs[parent] = b"<< /T (person) /FT /Tx /DA (/Helv 12 Tf 0 0 0.6 rg) /Kids [%d 0 R %d 0 R] >>" % (a, b_)
    acro = p.add(b"<< /Fields [%d 0 R] /DR << /Font << /Helv %d 0 R >> >> /DA (/Helv 0 Tf 0 g) >>" % (parent, helv))
    p.objs[cat] = b"<< /Type /Catalog /Pages %d 0 R /AcroForm %d 0 R >>" % (pages, acro)
    p.objs[pages] = b"<< /Type /Pages /Kids [%d 0 R] /Count 1 >>" % page
    p.objs[page] = b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 300 100] /Contents %d 0 R /Resources << >> /Annots [%d 0 R %d 0 R] >>" % (pages, content, a, b_)
    out["kids"] = (p, cat, {"person.a": "Vorname", "person.b": "Nachname"}, "objstm")
    return out


def need_forms():
    """forms with values and NeedAppearances but no appearances"""
    fields = [
        (b"/FT /Tx /T (a) /V (Hallo Welt) /Rect [10 60 140 80] /MK << /BC [0 0 0] >> /BS << /W 1 >>",),
        (b"/FT /Tx /T (b) /V (rechts) /Q 2 /DA (/Helv 12 Tf 0 g) /Rect [150 60 290 80] /MK << /BC [0 0 0] >> /BS << /W 1 >>",),
        (b"/FT /Tx /T (c) /V (zwei\\nZeilen) /Ff 4096 /DA (/Helv 10 Tf 0 g) /Rect [10 10 140 50]",),
        (b"/FT /Ch /T (d) /Ff 131072 /Opt [(Eins) (Zwei)] /V (Zwei) /Rect [150 30 290 50] /MK << /BC [0 0 0] >> /BS << /W 1 >>",),
    ]
    p, root = form_doc(fields, need=True, page_h=100)
    return p, root


# ------------------------------------------------------------------ running


def run(exe, *args, timeout=300):
    return subprocess.run([exe, *map(str, args)], capture_output=True, text=True, timeout=timeout)


def fill(exe, src, out, values, d, pw=None, flatten=False):
    lines = []
    for k, v in values.items():
        if isinstance(v, bool):
            lines.append(f"C\t{k}\t{1 if v else 0}")
        elif isinstance(v, list):
            lines.append(f"L\t{k}\t{US.join(v)}")
        else:
            lines.append(f"T\t{k}\t{v.replace(chr(10), chr(92) + 'n')}")
    if flatten:
        lines.append("F\t")
    vf = d / (Path(out).stem + ".values")
    vf.write_text("\n".join(lines) + "\n", encoding="utf-8")
    r = run(exe, "--fill", src, "--out", out, "--values", vf, *(["--password", pw] if pw else []))
    return r.returncode == 0, (r.stdout + r.stderr).strip()


def expected(values):
    """values as pdf::read reports them"""
    out = {}
    for k, v in values.items():
        if isinstance(v, bool):
            out[k] = ["Yes" if v else "Off"]
        elif isinstance(v, list):
            out[k] = v
        else:
            out[k] = [v]
    return out


def ours_values(exe, f, pw=None):
    r = run(exe, "--read", f, *(["--password", pw] if pw else []))
    try:
        j = json.loads(r.stdout)
    except ValueError:
        return None
    return {fl["name"]: fl["value"] for fl in j.get("fields", [])}


def compare_render(exe, f, d, pw=None, tol=48):
    """the most pixels of a page that differ from pdftoppm's, in percent"""
    work = d / "render"
    shutil.rmtree(work, ignore_errors=True)
    (work / "o").mkdir(parents=True)
    (work / "r").mkdir(parents=True)
    run(exe, "--render", f, "--out", work / "o" / "p", *(["--password", pw] if pw else []))
    subprocess.run(["pdftoppm", "-r", "72"] + (["-upw", pw] if pw else []) + [str(f), str(work / "r" / "p")], capture_output=True, timeout=300)
    worst = 0.0
    for rp in sorted((work / "r").iterdir()):
        n = int(rp.stem.rsplit("-", 1)[1])
        op = work / "o" / f"p-{n}.ppm"
        if not op.exists():
            return 100.0
        a, b = Image.open(op).convert("RGB"), Image.open(rp).convert("RGB")
        if a.size != b.size:
            return 100.0
        bad, _, _ = diff_metric(a, b, tol)
        worst = max(worst, bad * 100)
    return worst


def ink(path, rect, page_h, dpi=72):
    """the dark pixels of a page image inside a page rectangle: count and their box"""
    im = Image.open(path).convert("L")
    x0, y0, x1, y1 = rect
    box = (int(x0), int(page_h - y1), int(x1), int(page_h - y0))
    c = im.crop(box)
    px = c.load()
    n, bx = 0, [10 ** 9, 10 ** 9, -1, -1]
    for y in range(c.height):
        for x in range(c.width):
            if px[x, y] < 128:
                n += 1
                bx = [min(bx[0], x), min(bx[1], y), max(bx[2], x), max(bx[3], y)]
    return n, bx


def signed_form(d, exe):
    """a form with a text field and a signature over the file (openssl: a self-signed
    certificate, CMS detached, SHA-256), or None without openssl"""
    if not shutil.which("openssl"):
        return None
    key, cert = d / "sig.key", d / "sig.crt"
    r = subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", str(key), "-out", str(cert), "-days", "30", "-subj", "/CN=JFLib form test"], capture_output=True)
    if r.returncode:
        return None
    hexlen = 16384
    fields = [
        (b"/FT /Tx /T (name) /Rect [10 60 140 80] /MK << /BC [0 0 0] >>",),
        (b"/FT /Tx /T (city) /Rect [150 60 290 80] /MK << /BC [0 0 0] >>",),
    ]
    p, root = form_doc(fields, page_h=100)
    sigv = p.add(b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0000000000 0000000000 0000000000 0000000000] /Contents <" + b"0" * hexlen + b"> /M (D:20261129120000Z) >>")
    page = [n for n, b in p.objs.items() if b.startswith(b"<< /Type /Page ")][0]
    sigw = p.add(b"<< /FT /Sig /T (sig) /V %d 0 R /Type /Annot /Subtype /Widget /Rect [0 0 0 0] /F 132 /P %d 0 R >>" % (sigv, page))
    acro = [n for n, b in p.objs.items() if b.startswith(b"<< /Fields")][0]
    p.objs[acro] = p.objs[acro].replace(b"/Fields [", b"/SigFlags 3 /Fields [%d 0 R " % sigw)
    p.objs[page] = p.objs[page].replace(b"/Annots [", b"/Annots [%d 0 R " % sigw)
    data = bytearray(p.write(root))
    c0 = data.index(b"/Contents <" + b"0" * 16) + len(b"/Contents ")
    c1 = c0 + hexlen + 2
    br = b"[%010d %010d %010d %010d]" % (0, c0, c1, len(data) - c1)
    i = data.index(b"[0000000000 0000000000 0000000000 0000000000]")
    data[i:i + len(br)] = br
    tbs = d / "sig.tbs"
    tbs.write_bytes(bytes(data[:c0]) + bytes(data[c1:]))
    der = d / "sig.der"
    r = subprocess.run(["openssl", "cms", "-sign", "-binary", "-in", str(tbs), "-signer", str(cert), "-inkey", str(key), "-outform", "DER", "-out", str(der), "-md", "sha256", "-nosmimecap"], capture_output=True)
    if r.returncode:
        return None
    h = der.read_bytes().hex().encode()
    data[c0 + 1:c0 + 1 + len(h)] = h
    f = d / "signed.pdf"
    f.write_bytes(bytes(data))
    return f


def sig_valid(f):
    r = subprocess.run(["pdfsig", str(f)], capture_output=True, text=True)
    out = r.stdout + r.stderr
    return "Signature is Valid" in out, out


def main():
    ap_ = argparse.ArgumentParser()
    ap_.add_argument("--exe", default=str(ROOT / "build/linux/pdftest"))
    ap_.add_argument("--keep")
    ap_.add_argument("--only")
    ap_.add_argument("--max", type=float, default=0.5)
    a = ap_.parse_args()
    if Image is None:
        print("pdf_form_check: Pillow is not installed")
        return 1
    d = Path(a.keep) if a.keep else Path(tempfile.mkdtemp(prefix="pdf_form_check_"))
    d.mkdir(parents=True, exist_ok=True)
    q, pop = Qpdf(), Poppler()
    results = {"ok": 0, "fail": 0}

    def check(name, cond, detail=""):
        if cond:
            results["ok"] += 1
        else:
            results["fail"] += 1
            print(f"FAIL {name}" + (f": {detail}" if detail else ""))
        return cond

    # the corpus: (name, file, password, values to set)
    corpus = []
    ours = d / "writer.pdf"
    r = run(a.exe, "--form", ours)
    if check("writer: --form", r.returncode == 0, r.stdout):
        corpus.append(("writer", ours, None, {"person.city": "Köln", "news": True, "land": ["CH"], "colours": ["red"], "note": "Zeile eins\nZeile zwei", "uni": "Добрый день"}))
    for name, item in made_forms().items():
        p, root, values = item[0], item[1], item[2]
        objstm = len(item) > 3
        f = d / f"{name}.pdf"
        f.write_bytes(p.write(root, xref_stream=objstm, objstm=objstm))
        corpus.append((name, f, None, values))
        if name == "kinds":
            for r_, aes, tag in ((2, False, "rc4_40"), (3, False, "rc4_128"), (4, True, "aes_128"), (6, True, "aes_256")):
                pe = made_forms()["kinds"][0]
                enc, id0 = prc.encrypt_doc(pe, root, None, r_, b"user", b"owner", aes)
                fe = d / f"kinds_{tag}.pdf"
                fe.write_bytes(pe.write(root, trailer_extra=b" /Encrypt %d 0 R /ID [<%s> <%s>]" % (enc, id0.hex().encode(), id0.hex().encode())))
                corpus.append((f"kinds_{tag}", fe, "user", values))
    for lang in ("english", "russian"):
        f = Path(f"/usr/share/cups/data/form_{lang}.pdf")
        if not f.exists():
            continue
        r = run(a.exe, "--read", f)
        kinds = {x["name"]: x["kind"] for x in json.loads(r.stdout).get("fields", [])} if r.returncode == 0 else {}
        text = "Проверка 12" if lang == "russian" else "Test 12"
        vals = {}
        for k, kind in kinds.items():
            if kind == "text":
                vals[k] = text
            elif kind == "checkbox":
                vals[k] = True
        corpus.append((f"cups_{lang}", f, None, vals))
    if a.only:
        corpus = [c for c in corpus if a.only in c[0]]

    for name, f, pw, values in corpus:
        out = d / f"{name}_filled.pdf"
        ok, msg = fill(a.exe, f, out, values, d, pw)
        if not check(f"{name}: filled", ok, msg):
            continue
        check(f"{name}: the file before is a prefix", out.read_bytes().startswith(f.read_bytes()))
        good, msgs = q.check(out, pw)
        check(f"{name}: qpdf finds no errors", good, "; ".join(msgs[:3]))
        want = expected(values)
        qv = q.fields(out, pw) or {}
        bad = {k: (qv.get(k), v) for k, v in want.items() if not isinstance(values[k], bool) and k != "radio" and qv.get(k) != v}
        check(f"{name}: qpdf reads the values", not bad, str(list(bad.items())[:3]))
        pv = pop.values(out, pw) or {}
        pbad = {}
        for k, v in values.items():
            got = pv.get(k)
            if isinstance(v, bool):
                exp = ["Yes" if v else "Off"]
            elif k == "radio":
                exp = ["on"]
            elif isinstance(v, list):
                exp = v
            else:
                exp = [v]
            if got != exp:
                pbad[k] = (got, exp)
        check(f"{name}: Poppler reads the values", not pbad, str(list(pbad.items())[:3]))
        # a file of elsewhere: measured against how far its page is from pdftoppm's unfilled
        base = compare_render(a.exe, f, d, pw) if name.startswith("cups") else 0.0
        limit = max(a.max, base + 0.3)
        worst = compare_render(a.exe, out, d, pw)
        check(f"{name}: drawn as pdftoppm draws it ({worst:.2f}% differ, unfilled {base:.2f}%)", worst <= limit)
        # flattened
        flat = d / f"{name}_flat.pdf"
        ok, msg = fill(a.exe, f, flat, values, d, pw, flatten=True)
        if check(f"{name}: flattened", ok, msg):
            good, msgs = q.check(flat, pw)
            check(f"{name}: qpdf finds no errors in the flat file", good, "; ".join(msgs[:3]))
            left = [k for k in (pop.values(flat, pw) or {}) if k != "sig"]
            check(f"{name}: Poppler finds no fields after flattening", not left, str(left[:5]))
            worst = compare_render(a.exe, flat, d, pw)
            check(f"{name}: the flat file drawn as pdftoppm draws it ({worst:.2f}%)", worst <= limit)
            # pdftoppm draws the flat file as it drew the filled one
            for g, tag in ((out, "filled"), (flat, "flat")):
                subprocess.run(["pdftoppm", "-r", "72", "-f", "1", "-l", "1", "-singlefile"] + (["-upw", pw] if pw else []) + [str(g), str(d / f"pp_{tag}")], capture_output=True)
            ia, ib = Image.open(d / "pp_filled.ppm").convert("RGB"), Image.open(d / "pp_flat.ppm").convert("RGB")
            bad_, _, _ = diff_metric(ia, ib, 48) if ia.size == ib.size else (1.0, 0, 0)
            check(f"{name}: Poppler draws the flat file as the filled one ({bad_ * 100:.2f}%)", bad_ * 100 <= a.max)
        if shutil.which("gs"):
            r = subprocess.run(["gs", "-q", "-dNOPAUSE", "-dBATCH", "-sDEVICE=nullpage"] + ([f"-sPDFPassword={pw}"] if pw else []) + [str(out)], capture_output=True, text=True, timeout=300)
            if r.returncode or "rror" in r.stdout + r.stderr:
                print(f"note {name}: Ghostscript: {(r.stdout + r.stderr).strip()[:200]}")

    # Poppler fills, pdf::read reads
    if not a.only or "poppler" in a.only:
        p, root, values = made_forms()["kinds"][:3]
        src = d / "pop_src.pdf"
        src.write_bytes(p.write(root))
        pvals = {k: v for k, v in values.items() if k in ("left", "centre", "multi", "cyr", "combo", "list", "box")}
        dst = d / "pop_filled.pdf"
        if check("Poppler: fills and saves", pop.fill(src, dst, pvals)):
            # what Poppler reads back from its own file (it saves no check box state here)
            ov, pv = ours_values(a.exe, dst) or {}, pop.values(dst) or {}
            bad = {}
            for k, v in pv.items():
                got = ov.get(k)
                if k in ("box", "plain"):
                    got = ["Yes" if got and got[0] != "Off" else "Off"]
                # no /V: Poppler shows an empty text
                if k in ("radio",) or got == v or not got and v in ([""], []):
                    continue
                bad[k] = (got, v)
            check(f"Poppler's values read by pdf::read ({len(pv)} fields)", not bad and len(pv) > 5, str(list(bad.items())[:4]))

    # NeedAppearances: Poppler's appearances and ours, where the ink lies
    if not a.only or "need" in a.only:
        p, root = need_forms()
        f = d / "need.pdf"
        f.write_bytes(p.write(root))
        work = d / "need"
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir()
        run(a.exe, "--render", f, "--out", work / "o")
        subprocess.run(["pdftoppm", "-r", "72", "-singlefile", str(f), str(work / "r")], capture_output=True)
        # inside the border (Poppler draws none without /BS)
        for nm, rect in (("a", (12, 62, 138, 78)), ("b", (152, 62, 288, 78)), ("c", (12, 12, 138, 48)), ("d", (152, 32, 288, 48))):
            no, bo = ink(work / "o-1.ppm", rect, 100)
            nr, br = ink(work / "r.ppm", rect, 100)
            close = nr > 0 and no > 0 and 0.4 < no / nr < 2.5 and all(abs(bo[i] - br[i]) <= 6 for i in range(4))
            check(f"NeedAppearances {nm}: the ink where Poppler puts it (ours {no} px {bo}, Poppler {nr} px {br})", close)

    # a signed file stays valid
    if (not a.only or "sign" in a.only) and shutil.which("pdfsig"):
        f = signed_form(d, a.exe)
        if f is None:
            print("note: openssl could not sign; the signature check is left out")
        else:
            v, out = sig_valid(f)
            if check("signed: valid before", v, out.strip()[-300:]):
                g = d / "signed_filled.pdf"
                ok, msg = fill(a.exe, f, g, {"name": "Jakob", "city": "Wien"}, d)
                if check("signed: filled", ok, msg):
                    v, out = sig_valid(g)
                    check("signed: still valid after the update", v, out.strip()[-300:])
                    check("signed: pdfsig sees the later revision", "not" in out.lower() and "total document" in out.lower() or "Signed Ranges" in out, out.strip()[-200:])
                    qv = q.fields(g) or {}
                    check("signed: the values", qv.get("name") == ["Jakob"] and qv.get("city") == ["Wien"], str(qv))

    total = results["ok"] + results["fail"]
    print(f"pdf_form_check: {results['ok']} of {total} checks passed" + ("" if a.keep else f" (files in {d}, removed)"))
    if not a.keep:
        shutil.rmtree(d, ignore_errors=True)
    return 1 if results["fail"] else 0


if __name__ == "__main__":
    sys.exit(main())

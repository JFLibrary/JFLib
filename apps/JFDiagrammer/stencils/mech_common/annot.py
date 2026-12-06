# annot.py -- (JD41) shared helpers of the annotation tables (sym_gdt*.py, sym_weld*.py) for
# make_mech.py: symbols of technical drawings on paper (geometrical tolerances, datums, surface
# texture, welding symbols).  Not a table itself.
#
# What every annotation master is (stencils/README.md, "Maschinenbau (JD41)"):
# - Paper size: lengths are multiples of User.U, one paper millimetre (US: 0.04 in) times the
#   page's scale (ThePage!DrawingScale / ThePage!PageScale), so a frame prints alike on every
#   scale; the text is 10 pt (ISO 3098, about 3.5 mm capitals).  Frames are 7 mm high (twice the
#   lettering, ISO 1101).
# - Look: lines from the connector list (1 pt in the variant colour), the text dark; solid
#   arrowheads in the line colour (FillForegnd = LineColor), every line section NoFill.
# - Values come from shape data and show as text fields (a frame's tolerance and datums, a weld's
#   dimensions); a leader runs to a yellow handle and ends in a filled arrowhead (as the callouts of
#   JD31).
#
# A table builds an Annot (a plans_common.Master with these cells) and adds geometry with lines(),
# fill() and items() (make_pid / strokes items in paper mm, placed at an offset); coordinates are
# formulas or numbers of paper millimetres (multiplied by User.U).  text_block() is a free text of
# its own (the shape's text, resizable), for the "Textblock" masters of both stencils.

import plans_common as PC
from make_pid import T, flat

LANGS = PC.LANGS


def u(v):
    """a paper length: a number of mm as a multiple of User.U, a formula as it is"""
    if isinstance(v, str):
        return v
    if abs(v) < 1e-12:
        return "0"
    return f"{PC.n(v)}*User.U"


def add(a, b):
    """the sum of two coordinates (formulas or numbers of paper mm) as a formula"""
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return u(a + b)
    if isinstance(b, (int, float)) and abs(b) < 1e-12:
        return u(a)
    if isinstance(a, (int, float)) and abs(a) < 1e-12:
        return u(b)
    sb = u(b)
    return f"{u(a)}-{sb[1:]}" if sb.startswith("-") else f"{u(a)}+{sb}"


def q(s):
    return PC.q(s)


class Annot:
    """an annotation master: `w`, `h` its box (numbers in paper mm or formulas)"""

    def __init__(self, nameu, file, names, desc, keywords, w, h, comment, categories="Mechanical;Annotation", text=None):
        self.m = PC.Master(file, nameu, names, desc, keywords, comment=comment, line_style="Connector", fill_style="Normal",
                           text_style="Normal", text=text)
        self.file = file
        self.name_u = nameu
        self.w, self.h = w, h
        self.categories = categories
        self.user = []
        self.props = []
        self.actions = []
        self.controls = []
        self.fields = []
        self.extra = []
        self.secs = []
        self.parts = []
        self.chars = None
        self.paras = None

    # ---- geometry (paper mm)
    def lines(self, *polylines, show=None):
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({show})\n" if show else "")
        for pl in polylines:
            sec += PC.moveto(u(pl[0][0]), u(pl[0][1])) + "".join(PC.lineto(u(x), u(y)) for x, y in pl[1:])
        self.secs.append(sec)
        return self

    def fill(self, pts, show=None):
        """a solid face in the line colour (an arrowhead, a flag)"""
        sec = "[Geometry]\nNoLine = TRUE\n" + (f"NoShow = NOT({show})\n" if show else "")
        sec += PC.moveto(u(pts[0][0]), u(pts[0][1])) + "".join(PC.lineto(u(x), u(y)) for x, y in pts[1:])
        sec += PC.lineto(u(pts[0][0]), u(pts[0][1]))
        self.secs.append(sec)
        return self

    def circle(self, cx, cy, r, solid=False, show=None):
        sec = "[Geometry]\n" + ("NoLine = TRUE\n" if solid else "NoFill = TRUE\n") + (f"NoShow = NOT({show})\n" if show else "")
        sec += PC.ellipse(u(cx), u(cy), u(r), u(r))
        self.secs.append(sec)
        return self

    def arc(self, x0, y0, x1, y1, mx, my, show=None):
        """a circular arc (paper mm) from (x0, y0) to (x1, y1) through (mx, my)"""
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({show})\n" if show else "")
        sec += PC.moveto(u(x0), u(y0)) + PC.earcto(u(x1), u(y1), u(mx), u(my))
        self.secs.append(sec)
        return self

    def items(self, items, ox=0, oy=0, show=None):
        """make_pid / strokes items drawn in paper mm at the offset (ox, oy) (numbers or formulas):
        lines and arcs as lines, ink faces solid, circles as lines"""
        for it in flat(items):
            cond = it.show if show is None else (show if it.show is None else f"AND({show},{it.show})")
            fig = it.fig
            if isinstance(fig, tuple) and fig[0] == "circle":
                _, cx, cy, r = fig
                self.circle(add(ox, cx), add(oy, cy), r, solid=(it.kind == "ink"), show=cond)
                continue
            head = "[Geometry]\n" + ("NoLine = TRUE\n" if it.kind == "ink" else "NoFill = TRUE\n") + (f"NoShow = NOT({cond})\n" if cond else "")
            rows = ""
            first = None
            for sg in fig.segs:
                if sg[0] == "M":
                    first = sg
                    rows += PC.moveto(add(ox, sg[1]), add(oy, sg[2]))
                elif sg[0] == "L":
                    rows += PC.lineto(add(ox, sg[1]), add(oy, sg[2]))
                elif sg[0] == "A":
                    rows += PC.earcto(add(ox, sg[1]), add(oy, sg[2]), add(ox, sg[3]), add(oy, sg[4]))
            if fig.closed and first is not None:
                rows += PC.lineto(add(ox, first[1]), add(oy, first[2]))
            self.secs.append(head + rows)
        return self

    def arrowhead(self, tx, ty, dx, dy, length=3.0, half=0.9, show=None):
        """a solid arrowhead with its tip at (tx, ty) (formulas), pointing along the unit vector
        (dx, dy) (formulas or numbers)"""
        L, Hh = u(length), u(half)
        dx, dy = str(dx), str(dy)
        p1 = (f"{tx}-({dx})*{L}-({dy})*{Hh}", f"{ty}-({dy})*{L}+({dx})*{Hh}")
        p2 = (f"{tx}-({dx})*{L}+({dy})*{Hh}", f"{ty}-({dy})*{L}-({dx})*{Hh}")
        return self.fill([(tx, ty), p1, p2], show=show)

    # ---- the master
    def render(self, gen):
        m = self.m
        m.shape = []
        cells = [("Width", f"GUARD({u(self.w)})"), ("Height", f"GUARD({u(self.h)})"), ("LockWidth", "1"), ("LockHeight", "1"),
                 ("FillForegnd", "LineColor"), ("FillPattern", "1"), ("QuickStyleType", "3"), ("QuickStyleLineMatrix", "2"),
                 ("QuickStyleLineColor", "100"), ("QuickStyleFontMatrix", "1"), ("BeginArrow", "0"), ("EndArrow", "0"),
                 ("LinePattern", "1"), ("ShdwPattern", "0")]
        if self.parts:
            cells += [("SelectMode", "0"), ("DisplayMode", "1")]
        cells += self.extra
        for k, v in cells:
            m.cell(k, v)
        m.sections = []
        m.user([("msvShapeCategories", q(self.categories)),
                ("U", "1 mm*ThePage!DrawingScale/ThePage!PageScale", "0.04 in*ThePage!DrawingScale/ThePage!PageScale",
                 "ein Papiermillimeter (US 0,04 in) im Maßstab der Seite")] + self.user)
        if self.props:
            m.raw(props_text(self.props))
        if self.actions:
            m.actions(self.actions)
        if self.chars:
            m.chars(self.chars)
        if self.paras:
            m.paras(self.paras)
        if self.fields:
            m.fields(self.fields)
        if self.controls:
            m.controls(self.controls)
        for s in self.secs:
            m.raw(s)
        m.parts = []
        for name, text in self.parts:
            m.part(name, text)
        return m.render(gen)


def text_part(name, pinx, piny, width, height, fields, texts=None, hide=None, size="10 pt", halign=1, comment=None):
    """the text of a part (a frame's cell, a weld dimension): its box (paper-mm formulas of the
    group, Sheet.1!User...), its fields ([Field] rows of plans_common.fields) and the text with
    `{fld N}` marks in five languages (default the fields one after the other); an invisible
    rectangle as geometry (a part draws its text only with a geometry of its own)"""
    if texts is None:
        t = "".join(f"{{fld {k}}}" for k in range(len(fields)))
        texts = {l: t for l in LANGS}
    out = ""
    if comment:
        out += f"# {comment}\n"
    for l in LANGS:
        out += f"text.{l}: {texts[l]}\n"
    out += "\n[Shape]\n"
    out += f"PinX = GUARD({pinx})\nPinY = GUARD({piny})\nWidth = GUARD({width})\nHeight = GUARD({height})\n"
    out += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
    out += ("LineColor = Sheet.1!LineColor\nFillForegnd = Sheet.1!FillForegnd\nShdwPattern = 0\nLockTextEdit = 1\n"
            "QuickStyleFontMatrix = 1\nVerticalAlign = 1\nLeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\n")
    if hide:
        out += f"HideText = {hide}\n"
    out += f"\n[Character]\nRow  Size = {size}\n\n[Paragraph]\nRow  HorzAlign = {halign}\n"
    out += "\n[Field]\n"
    for f in fields:
        out += f"Row  Value = {f['value']}; Format = {f.get('format', q('@'))}; Type = {f.get('type', 0)}\n"
    out += "\n[Geometry]\nNoFill = TRUE\nNoLine = TRUE\n" + "".join(PC.rect("0", "0", "Width", "Height"))
    return out


def text_block(nameu, file, names, desc, keywords, comment, text, w=40, h=8, size="10 pt", align=0):
    """a free text in paper size (Visio's "Textblock"): the shape's own text (`text`, five languages)
    in `size`, dark, no geometry and no margins, resizable (`w` x `h` paper mm at first)"""
    a = Annot(nameu, file, names, desc, keywords, w, h, comment, text=text)
    a.extra = [("Width", u(w)), ("Height", u(h)), ("LockWidth", "0"), ("LockHeight", "0"), ("VerticalAlign", "1"),
               ("LeftMargin", "0 pt"), ("RightMargin", "0 pt"), ("TopMargin", "0 pt"), ("BottomMargin", "0 pt")]
    a.chars = [{"Size": size}]
    a.paras = [{"HorzAlign": str(align)}]
    return a


def low(s):
    """a name inside a sentence (not German): its first letter small"""
    return s[:1].lower() + s[1:]


def kw_join(*parts):
    """keywords of five languages from parts (dicts of five comma lists, or None), duplicates (any
    case) and empty words left out"""
    out = {}
    for l in LANGS:
        seen = []
        for p in parts:
            if p is None:
                continue
            for w in p[l].split(", "):
                if w and w.lower() not in [s.lower() for s in seen]:
                    seen.append(w)
        out[l] = ", ".join(seen)
    return out


def props_text(rows):
    """[Property] as plans_common.Master.props, and with `value_lang`: the value in five languages
    (Value.de ...: the tool keeps all five, the instance shows the one of the app's language)"""
    out = "[Property]\n"
    for p in rows:
        name = p["name"]
        pad = " " * (len(name) + 2)
        out += f"{name}: Type = {p.get('type', 0)}\n"
        for l in LANGS:
            out += f"{pad}Label.{l} = {q(p['label'][l])}\n"
        for l in LANGS:
            out += f"{pad}Prompt.{l} = {q(p['prompt'][l])}\n"
        fmt = p.get("format")
        if isinstance(fmt, dict):
            for l in LANGS:
                out += f"{pad}Format.{l} = {q(fmt[l])}\n"
        elif fmt is not None:
            out += f"{pad}Format = {fmt}\n"
        if "value" in p:
            out += f"{pad}Value = {p['value']}\n"
        if "value_lang" in p:
            for l in LANGS:
                out += f"{pad}Value.{l} = {q(p['value_lang'][l])}\n"
    return out


def toggle_action(name, menu):
    return {"name": name, "action": f"SETF(GETREF(Prop.{name}),NOT(Prop.{name}))", "checked": f"Prop.{name}", "menu": menu}


def list_actions(name, menu, options, user):
    out = [{"name": name, "menu": menu}]
    for k, opt in enumerate(options):
        out.append({"name": f"{name}{k}", "action": f'SETF(GETREF(Prop.{name}),"INDEX({k},Prop.{name}.Format)")',
                    "checked": f"User.{user}={k}", "flyout": True, "menu": opt})
    return out


def list_prop(name, label, prompt, options, default=0):
    return {"name": name, "type": 1, "label": label, "prompt": prompt,
            "format": {l: ";".join(o[l] for o in options) for l in LANGS}, "value": f"INDEX({default},Prop.{name}.Format)"}


def bool_prop(name, label, prompt, default=False):
    return {"name": name, "type": 3, "label": label, "prompt": prompt, "value": "TRUE" if default else "FALSE"}


def text_prop(name, label, prompt, value):
    """a text of the shape data; `value` one text or five (a dict: the decimal sign of the language)"""
    p = {"name": name, "type": 0, "label": label, "prompt": prompt}
    if isinstance(value, dict):
        p["value_lang"] = value
    else:
        p["value"] = q(value)
    return p


__all__ = ["T"]

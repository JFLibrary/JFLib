#!/usr/bin/env python3
"""icc_pdf_check.py -- lib/pdf's ICC colours (ICCBased, Default*, output intents, rendering
intents) against Poppler's pdftoppm and LittleCMS

Pages made here, with the installed profiles (/usr/share/color/icc/colord and ghostscript: RGB,
grey, CMYK v2 and v4, a Lab space) and the v4 copies LittleCMS writes of the CMYK ones:
  profiles   per profile: 48 fills (the corners of its space and random colours), an image of
             8 and one of 16 bits per component
  intents    the four rendering intents through ri, ExtGState /RI and an image's /Intent, for
             CMYK and RGB profiles with LUTs
  defaults   DefaultGray, DefaultRGB and DefaultCMYK of the resources for g, rg, k and device
             images
  intent-oi  an output intent (GTS_PDFX, FOGRA39) for k and DeviceCMYK images: Poppler reads no
             output intents, it is given the same profile as -defaultcmykprofile; and a page
             whose DefaultCMYK (SWOP) wins over the output intent, against LittleCMS (Poppler
             given -defaultcmykprofile draws it with neither profile)
  jpeg       a CMYK JPEG in ICCBased FOGRA39 and an RGB JPEG in ICCBased Adobe RGB
  jpx        a JPEG 2000 image whose JP2 header holds an ICC profile (Poppler ignores it): against
             LittleCMS on the image's samples
The images in a Lab space (lab.icc) are compared with LittleCMS too: Poppler's image path does
not convert them as its fills (which pass).
Each page is drawn by `pdftest --render` and by pdftoppm at 72 dpi.  Poppler turns the components
of a colour into 8 bits before its transform, so every colour here is one of 8 bits; images are
blocks of 8 x 8 pixels of one colour (Splash interpolates an image at 1:1, the middles of the
blocks are left alone), 16-bit samples the 8-bit ones * 257.  A fill passes when the mean colour
of its middle differs by at most --fill (2) in every channel, an image when the middles of 99 % of
its blocks differ by at most --img (3).  Whether Poppler uses black point compensation is measured
on the black of FOGRA39 and reported.

    python tools/icc_pdf_check.py [--exe build/linux/pdftest] [--only profiles,jpeg] [--keep DIR]
                                  [--fill 2] [--img 3] [-v]

Exit code 1 when a check fails.
"""
import argparse
import io
import random
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pdf_render_check import Doc  # noqa: E402
import cms_check as cc  # noqa: E402

try:
    from PIL import Image
except ImportError:
    Image = None

ROOT = Path(__file__).resolve().parent.parent
COLS, ROWS, PW, PH = 8, 6, 40, 30   # fills: columns, rows, size in points
GAP = 8
INTENTS = [b"Perceptual", b"RelativeColorimetric", b"Saturation", b"AbsoluteColorimetric"]


def fills_layout():
    """(x, y) of every fill on a page of 8 x 6"""
    return [(GAP + c * (PW + GAP), GAP + r * (PH + GAP)) for r in range(ROWS) for c in range(COLS)]


PAGE_W = GAP + COLS * (PW + GAP)
PAGE_H = GAP + ROWS * (PH + GAP)
IMG_W, IMG_H, BLOCK = 256, 192, 8


def colours(rng, n, lab):
    out = []
    corners = [[float((i >> c) & 1) for c in range(n)] for i in range(1 << min(n, 4))] if n <= 4 else []
    out += corners
    while len(out) < COLS * ROWS:
        out.append([rng.randrange(256) / 255 for _ in range(n)])
    if lab:
        out = [[c[0] * 100, c[1] * 255 - 128, c[2] * 255 - 128] for c in out]
    return out[:COLS * ROWS]


def fmt(v):
    return b" ".join(b"%.4f" % x for x in v)


def samples(rng, n, bits):
    """an image of blocks of one random colour, bits per component (16: the 8-bit value * 257)"""
    bw, bh = IMG_W // BLOCK, IMG_H // BLOCK
    blocks = [[rng.randrange(256) for _ in range(n)] for _ in range(bw * bh)]
    out = bytearray()
    for y in range(IMG_H):
        for x in range(IMG_W):
            for s in blocks[(y // BLOCK) * bw + x // BLOCK]:
                out += bytes([s]) if bits == 8 else struct.pack(">H", s * 257)
    return bytes(out)


def fill_page(doc, cs_res, cols, setter=b"/CS0 cs %s scn", extra_ops=b""):
    c = bytearray(extra_ops)
    for (x, y), col in zip(fills_layout(), cols):
        c += b"q " + (setter % fmt(col)) + b" %d %d %d %d re f Q\n" % (x, y, PW, PH)
    doc.page(bytes(c), cs_res, box=b"[0 0 %d %d]" % (PAGE_W, PAGE_H))


def image_page(doc, cs_obj, n, bits, data, extra=b"", res_extra=b""):
    im = doc.stream(b"/Type /XObject /Subtype /Image /Width %d /Height %d /BitsPerComponent %d /ColorSpace %s %s" % (IMG_W, IMG_H, bits, cs_obj, extra), data)
    doc.page(b"q %d 0 0 %d 0 0 cm /Im0 Do Q" % (IMG_W, IMG_H), b"/XObject << /Im0 %d 0 R >> " % im + res_extra, box=b"[0 0 %d %d]" % (IMG_W, IMG_H))


def range_of(info_space):
    return b"/Range [0 100 -128 127 -128 127]" if info_space == b"Lab " else b""


class Page:
    """kind fills (cols: their colours; ref_cols: LittleCMS's RGB of each, else Poppler's page)
    or image (ref: LittleCMS's RGB pixels, else Poppler's page)"""

    def __init__(self, label, kind, cols=None, ref=None, ref_cols=None):
        self.label, self.kind, self.cols, self.ref, self.ref_cols = label, kind, cols, ref, ref_cols


def to8(v):
    return tuple(min(255, max(0, int(x * 255 + 0.5))) for x in v)


def lcms_pixels(lc, prof, srgb, n, data, bits):
    """LittleCMS's sRGB bytes of an image's samples (relative colorimetric, BPC)"""
    step = 1 if bits == 8 else 2
    top = 255.0 if bits == 8 else 65535.0
    vals = [data[i] if bits == 8 else (data[i] << 8 | data[i + 1]) for i in range(0, len(data), step)]
    cols = [[vals[i * n + c] / top for c in range(n)] for i in range(len(vals) // n)]
    out = lc.transform(prof, srgb, n, 3, 1, cc.ICF_BPC, cols)
    return bytes(v for c in out for v in to8(c))


# ------------------------------------------------------------------ the documents

def doc_profiles(profs, rng, lc):
    doc, pages = Doc(), []
    srgb = dict(profs)["builtin0"]
    for name, b in profs:
        cls, space, pcs, ver = cc.info(b)
        n = cc.channels(space)
        if n == 0 or n > 4:
            continue
        icc = doc.stream(b"/N %d %s" % (n, range_of(space)), b)
        cs = b"[/ICCBased %d 0 R]" % icc
        cols = colours(rng, n, space == b"Lab ")
        fill_page(doc, b"/ColorSpace << /CS0 %s >>" % cs, cols)
        pages.append(Page(f"{name} fills", "fills", cols))
        for bits in (8, 16):
            lab = space == b"Lab "
            dec = b"/Decode [0 100 -128 127 -128 127]" if lab else b""
            data = samples(rng, n, bits)
            image_page(doc, cs, n, bits, data, dec)
            ref = lcms_pixels(lc, b, srgb, n, data, bits) if lab else None
            pages.append(Page(f"{name} image {bits} bit" + (" (LittleCMS)" if lab else ""), "image", ref=ref))
    return doc.write(), pages, []


def doc_intents(profs, rng):
    doc, pages = Doc(), []
    pick = [n for n in ("colord/FOGRA39L_coated.icc", "colord/SWOP_TR005_coated_5.icc", "ghostscript/default_cmyk.icc",
                        "ghostscript/ps_cmyk.icc", "colord/FOGRA39L_coated.icc@v4", "colord/AdobeRGB1998.icc") if n in dict(profs)]
    for name in pick:
        b = dict(profs)[name]
        n = cc.channels(cc.info(b)[1])
        icc = doc.stream(b"/N %d" % n, b)
        cs = b"[/ICCBased %d 0 R]" % icc
        cols = colours(rng, n, False)
        data = samples(rng, n, 8)
        for k, it in enumerate(INTENTS):
            if k % 2:
                # through an ExtGState
                fill_page(doc, b"/ColorSpace << /CS0 %s >> /ExtGState << /G0 << /RI /%s >> >>" % (cs, it), cols, extra_ops=b"/G0 gs\n")
            else:
                fill_page(doc, b"/ColorSpace << /CS0 %s >>" % cs, cols, extra_ops=b"/%s ri\n" % it)
            pages.append(Page(f"{name} fills {it.decode()}", "fills", cols))
            image_page(doc, cs, n, 8, data, b"/Intent /" + it)
            pages.append(Page(f"{name} image {it.decode()}", "image"))
    return doc.write(), pages, []


def doc_defaults(profs, rng):
    doc, pages = Doc(), []
    P = dict(profs)
    fog = doc.stream(b"/N 4", P["colord/FOGRA39L_coated.icc"])
    adobe = doc.stream(b"/N 3", P["colord/AdobeRGB1998.icc"])
    gray = doc.stream(b"/N 1", P["ghostscript/sgray.icc"]) if "ghostscript/sgray.icc" in P else None
    res = b"/ColorSpace << /DefaultCMYK [/ICCBased %d 0 R] /DefaultRGB [/ICCBased %d 0 R]%s >>" % (
        fog, adobe, b" /DefaultGray [/ICCBased %d 0 R]" % gray if gray else b"")
    for n, op in ((4, b"%s k"), (3, b"%s rg"), (1, b"%s g")):
        cols = colours(rng, n, False)
        fill_page(doc, res, cols, setter=op)
        pages.append(Page(f"Default* {op.decode()}", "fills", cols))
    for n, dev in ((4, b"/DeviceCMYK"), (3, b"/DeviceRGB")):
        image_page(doc, dev, n, 8, samples(rng, n, 8), res_extra=res)
        pages.append(Page(f"Default* image {dev.decode()}", "image"))
    return doc.write(), pages, []


def doc_oi(profs, rng, work, lc):
    doc, pages = Doc(), []
    P = dict(profs)
    fb = P["colord/FOGRA39L_coated.icc"]
    oi = doc.stream(b"/N 4", fb)
    cols = colours(rng, 4, False)
    fill_page(doc, b"", cols, setter=b"%s k")
    pages.append(Page("output intent k", "fills", cols))
    image_page(doc, b"/DeviceCMYK", 4, 8, samples(rng, 4, 8))
    pages.append(Page("output intent DeviceCMYK image", "image"))
    # an explicit DefaultCMYK wins over the output intent; Poppler takes it as well
    sb = P["colord/SWOP_TR005_coated_5.icc"]
    swop = doc.stream(b"/N 4", sb)
    fill_page(doc, b"/ColorSpace << /DefaultCMYK [/ICCBased %d 0 R] >>" % swop, cols, setter=b"%s k")
    ref = [to8(c) for c in lc.transform(sb, P["builtin0"], 4, 3, 1, cc.ICF_BPC, cols)]
    pages.append(Page("DefaultCMYK over the output intent (LittleCMS, SWOP)", "fills", cols, ref_cols=ref))
    cat = b"/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (FOGRA39) /DestOutputProfile %d 0 R >>]" % oi
    prof = work / "oi_fogra39.icc"
    prof.write_bytes(fb)
    return doc.write(cat), pages, ["-defaultcmykprofile", str(prof)]


def doc_jpeg(profs, rng):
    doc, pages = Doc(), []
    P = dict(profs)
    w, h = IMG_W, IMG_H
    for name, mode, n in (("colord/FOGRA39L_coated.icc", "CMYK", 4), ("colord/AdobeRGB1998.icc", "RGB", 3)):
        raw = samples(rng, n, 8)
        im = Image.frombytes(mode, (w, h), raw)
        buf = io.BytesIO()
        im.save(buf, "JPEG", quality=95, subsampling=0)
        icc = doc.stream(b"/N %d" % n, P[name])
        # Pillow writes CMYK inverted (Adobe): Decode undoes it
        dec = b"/Decode [1 0 1 0 1 0 1 0]" if n == 4 else b""
        st = doc.stream(b"/Type /XObject /Subtype /Image /Width %d /Height %d /BitsPerComponent 8 /ColorSpace [/ICCBased %d 0 R] /Filter /DCTDecode %s" % (w, h, icc, dec),
                        buf.getvalue(), compress=False)
        doc.page(b"q %d 0 0 %d 0 0 cm /Im0 Do Q" % (w, h), b"/XObject << /Im0 %d 0 R >>" % st, box=b"[0 0 %d %d]" % (w, h))
        pages.append(Page(f"JPEG {mode} in {name}", "image"))
    return doc.write(), pages, []


def jp2_with_icc(raw_rgb, w, h, profile):
    """a lossless JP2 of raw RGB whose colr box holds profile (method 2)"""
    im = Image.frombytes("RGB", (w, h), raw_rgb)
    buf = io.BytesIO()
    im.save(buf, "JPEG2000", irreversible=False, no_jp2=False)
    d = buf.getvalue()
    out, p = bytearray(), 0
    while p + 8 <= len(d):
        ln, ty = struct.unpack(">I4s", d[p:p + 8])
        ln = len(d) - p if ln == 0 else ln
        body = d[p + 8:p + ln]
        if ty == b"jp2h":
            nb, q = bytearray(), 0
            while q + 8 <= len(body):
                l2, t2 = struct.unpack(">I4s", body[q:q + 8])
                if t2 == b"colr":
                    colr = bytes([2, 0, 0]) + profile
                    nb += struct.pack(">I4s", 8 + len(colr), b"colr") + colr
                else:
                    nb += body[q:q + l2]
                q += l2
            body = bytes(nb)
        out += struct.pack(">I4s", 8 + len(body), ty) + body
        p += ln
    return bytes(out)


def doc_jpx(profs, rng, lc):
    doc, pages, refs = Doc(), [], []
    P = dict(profs)
    srgb = P["builtin0"]
    for name in ("colord/AdobeRGB1998.icc", "colord/ProPhotoRGB.icc", "colord/WideGamutRGB.icc"):
        if name not in P:
            continue
        raw = samples(rng, 3, 8)
        jp2 = jp2_with_icc(raw, IMG_W, IMG_H, P[name])
        st = doc.stream(b"/Type /XObject /Subtype /Image /Width %d /Height %d /Filter /JPXDecode" % (IMG_W, IMG_H), jp2, compress=False)
        doc.page(b"q %d 0 0 %d 0 0 cm /Im0 Do Q" % (IMG_W, IMG_H), b"/XObject << /Im0 %d 0 R >>" % st, box=b"[0 0 %d %d]" % (IMG_W, IMG_H))
        cols = [[raw[i * 3 + c] / 255 for c in range(3)] for i in range(IMG_W * IMG_H)]
        out = lc.transform(P[name], srgb, 3, 3, 1, cc.ICF_BPC, cols)
        ref = bytes(min(255, max(0, int(v * 255 + 0.5))) for c in out for v in c)
        pages.append(Page(f"JPX with {name}", "image", ref=ref))
    return doc.write(), pages, None


# ------------------------------------------------------------------ comparison

def ppm(path):
    im = Image.open(path).convert("RGB")
    return im.width, im.height, im.tobytes()


def render(exe, pdf, work, popt):
    ours, ref = work / "ours", work / "ref"
    for p in (ours, ref):
        shutil.rmtree(p, ignore_errors=True)
        p.mkdir(parents=True)
    r = subprocess.run([exe, "--render", str(pdf), "--out", str(ours / "p"), "--dpi", "72"], capture_output=True, timeout=1800)
    refs = {}
    if popt is not None:
        subprocess.run(["pdftoppm", "-r", "72"] + popt + [str(pdf), str(ref / "p")], capture_output=True, timeout=1800)
        for p in ref.iterdir():
            refs[int(p.stem.rsplit("-", 1)[1])] = p
    return r, ours, refs


def compare_fills(a, b, w, cols, ref_cols=None):
    """the largest channel difference of the fills' middles (b: the other page, or None and
    ref_cols the colours they should have)"""
    worst, at = 0, None
    for k, ((x, y), col) in enumerate(zip(fills_layout(), cols)):
        # the middle 20 x 14 pixels of a fill (y from the top)
        y0 = PAGE_H - (y + PH) + 8
        x0 = x + 10
        for c in range(3):
            sa = sb = 0
            for yy in range(y0, y0 + 14):
                for xx in range(x0, x0 + 20):
                    i = (yy * w + xx) * 3 + c
                    sa += a[i]
                    sb += b[i] if b is not None else ref_cols[k][c]
            d = abs(sa - sb) / 280
            if d > worst:
                worst, at = d, (col, c, round(sa / 280), round(sb / 280))
    return worst, at


def compare_image(a, b, w):
    """the largest and the 99th percentile of the channel differences in the blocks' middles"""
    d = []
    for by in range(IMG_H // BLOCK):
        for bx in range(IMG_W // BLOCK):
            m = 0
            for oy, ox in ((3, 3), (4, 4)):
                i = ((by * BLOCK + oy) * w + bx * BLOCK + ox) * 3
                m = max(m, max(abs(a[i + c] - b[i + c]) for c in range(3)))
            d.append(m)
    d.sort()
    return d[-1], d[int(len(d) * 0.99)]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--exe", default=str(ROOT / "build" / "linux" / "pdftest"))
    ap.add_argument("--codectest", default=str(ROOT / "build" / "linux" / "codectest"))
    ap.add_argument("--only", default="")
    ap.add_argument("--keep")
    ap.add_argument("--fill", type=float, default=2)
    ap.add_argument("--img", type=int, default=3)
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()
    if Image is None or not shutil.which("pdftoppm"):
        print("icc_pdf_check: needs Pillow and pdftoppm")
        return 1
    lc = cc.Lcms()
    work = Path(a.keep) if a.keep else Path(tempfile.mkdtemp(prefix="icc_pdf_check_"))
    work.mkdir(parents=True, exist_ok=True)
    profs = cc.profiles(lc, a.codectest, work)
    rng = random.Random(a.seed)
    only = set(x for x in a.only.split(",") if x)
    docs = [("profiles", lambda: doc_profiles(profs, rng, lc)), ("intents", lambda: doc_intents(profs, rng)),
            ("defaults", lambda: doc_defaults(profs, rng)), ("intent-oi", lambda: doc_oi(profs, rng, work, lc)),
            ("jpeg", lambda: doc_jpeg(profs, rng)), ("jpx", lambda: doc_jpx(profs, rng, lc))]
    total = bad = 0
    stats = []
    for name, f in docs:
        if only and name not in only:
            continue
        data, pages, popt = f()
        pdf = work / f"{name}.pdf"
        pdf.write_bytes(data)
        r, ours, refs = render(a.exe, pdf, work / name, popt)
        if r.returncode != 0:
            print(f"  {name}: pdftest failed: {r.stdout.decode(errors='replace')[:300]}")
            bad += 1
            total += 1
        ok = 0
        for i, pg in enumerate(pages, 1):
            total += 1
            op = ours / f"p-{i}.ppm"
            own_ref = pg.ref is not None or pg.ref_cols is not None
            if not op.exists() or (not own_ref and i not in refs):
                bad += 1
                print(f"    FAIL {pg.label}: no page")
                continue
            w, h, oa = ppm(op)
            if pg.ref is not None:
                ob = pg.ref
            elif pg.ref_cols is not None:
                ob = None
            else:
                _, _, ob = ppm(refs[i])
            if pg.kind == "fills":
                d, at = compare_fills(oa, ob, w, pg.cols, pg.ref_cols)
                good = d <= a.fill
                msg = f"{d:.2f} at {at}"
            else:
                mx, p99 = compare_image(oa, ob, w)
                good = p99 <= a.img
                msg = f"max {mx}, p99 {p99}"
                d = p99
            stats.append((d, pg.label))
            if a.verbose:
                print(f"      {msg:40s} {pg.label}")
            if good:
                ok += 1
            else:
                bad += 1
                print(f"    FAIL {pg.label}: {msg}")
        print(f"  {name:10s} {ok} of {len(pages)} pages")
        # Poppler's black point compensation: FOGRA39's black (the corner 1 1 1 1, fill 15)
        if name == "profiles":
            fog = [i for i, pg in enumerate(pages, 1) if pg.label == "colord/FOGRA39L_coated.icc fills"]
            if fog:
                _, _, rb = ppm(refs[fog[0]])
                x, y = fills_layout()[15]
                px = (PAGE_H - (y + PH) + 15) * PAGE_W + x + 20
                pop = rb[px * 3:px * 3 + 3]
                P = dict(profs)
                srgb = P["builtin0"]
                v = [lc.transform(P["colord/FOGRA39L_coated.icc"], srgb, 4, 3, 1, fl, [[1.0, 1.0, 1.0, 1.0]])[0] for fl in (0, cc.ICF_BPC)]
                v8 = [tuple(min(255, max(0, int(c * 255 + 0.5))) for c in x) for x in v]
                print(f"  Poppler's FOGRA39 black {tuple(pop)}; LittleCMS without BPC {v8[0]}, with BPC {v8[1]}")
    stats.sort(reverse=True)
    if stats:
        print("icc_pdf_check: worst %s (%s)" % (stats[0][0], stats[0][1]))
    print("icc_pdf_check: %d of %d pages pass" % (total - bad, total))
    if not a.keep:
        shutil.rmtree(work, ignore_errors=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

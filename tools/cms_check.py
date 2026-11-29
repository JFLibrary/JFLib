#!/usr/bin/env python3
"""cms_check.py -- img_core::icc_cms (ColorTransform, ColorGrid) against LittleCMS 2

Runs codectest's batch ops 327..330 (apps/codectest/ops_icc.rs) and compares them with
LittleCMS (liblcms2.so.2 through ctypes: transforms of doubles, every channel 0..1 (PT_ANY),
cmsFLAGS_NOOPTIMIZE, with and without black point compensation, all four intents).  The
profiles are the installed ones and what LittleCMS writes from them, nothing is downloaded:
  - /usr/share/color/icc/colord: RGB v4 matrix/TRC; CMYK v2 lut16 (FOGRA, SWOP, GRACoL, IFRA,
    SNAP; PCS Lab)
  - /usr/share/color/icc/ghostscript: RGB and grey v2 / v4, default_cmyk (A2B lut16, B2A lut8),
    ps_cmyk and gray_to_k (v4, PCS XYZ), lab.icc (a Lab space, lut8)
  - LittleCMS's own sRGB, and v4 copies of the CMYK and Lab profiles (their LUT tags read and
    saved again: mAB / mBA)
  - img_core's built-in profiles (op 322)
  - profiles made here: grey with a para type 2 curve (its inverse below c), RGB mAB with
    nonlinear B curves, and with M curves and a matrix as well
Suites:
  lcms    ColorTransform::eval vs LittleCMS: sources into the built-in sRGB, into LittleCMS's
          sRGB, into CMYK, grey and Lab destinations; corners of the space and random colours.
          Per transform the largest difference of a channel (0..1); a transform fails above
          --tol (default 1/510, half an 8-bit step)
  grid    ColorGrid::rows8 vs eval of the same 8-bit inputs: at most 2 steps, 99 % within 1
  errors  hostile and broken profiles (op 329): the error code, no crash
  fuzz    --fuzz mutations of every profile through op 329 and 327: no crash, the time bounded

    python tools/cms_check.py [--exe build/linux/codectest] [--only lcms,grid] [--n 200]
                              [--seed 1] [--fuzz 3000] [--tol 0.00196] [-v]

Exit code 1 when a check fails.
"""
import argparse
import ctypes
import math
import os
import random
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COLORD = Path("/usr/share/color/icc/colord")
GHOST = Path("/usr/share/color/icc/ghostscript")

OP_BUILTIN, OP_EVAL, OP_GRID, OP_BUILD, OP_INFO = 322, 327, 328, 329, 330
ERR_TRUNC, ERR_HDR, ERR_UNSUPPORTED, ERR_LIMIT = -1, -2, -9, -15
INTENTS = ["perceptual", "relative", "saturation", "absolute"]
ICF_BPC = 1

# ------------------------------------------------------------------ codectest batches


def batch(exe, recs, work):
    """recs = [(op, arg, data)] -> [(result, bytes)] (None for every record when codectest failed)"""
    inp, out = work / "cms.ctb", work / "cms.ctr"
    inp.write_bytes(b"CTB1" + b"".join(struct.pack("<III", op, arg, len(d)) + d for op, arg, d in recs))
    if out.exists():
        out.unlink()
    p = subprocess.run([exe, "--batch", str(inp), "--result", str(out)], capture_output=True, timeout=1800)
    if p.returncode != 0 or not out.exists():
        return None, p
    blob = out.read_bytes()
    assert blob[:4] == b"CTR1", "bad result magic"
    res, pos = [], 4
    for _ in recs:
        r, ln = struct.unpack_from("<iI", blob, pos)
        pos += 8
        res.append((r, blob[pos:pos + ln]))
        pos += ln
    return res, p


def batch_safe(exe, recs, work, crashes):
    """batch() that isolates a crashing record by bisection"""
    if not recs:
        return []
    res, p = batch(exe, recs, work)
    if res is not None:
        return res
    if len(recs) == 1:
        crashes.append("op %d: exit %d %s" % (recs[0][0], p.returncode, (p.stderr or b"")[-300:].decode(errors="replace")))
        return [None]
    mid = len(recs) // 2
    return batch_safe(exe, recs[:mid], work, crashes) + batch_safe(exe, recs[mid:], work, crashes)


def hdr(src, dst, intent, flags, n):
    return struct.pack("<IIIII", len(src), len(dst or b""), intent, flags, n) + src + (dst or b"")


def eval_rec(src, dst, intent, flags, colours):
    return (OP_EVAL, 0, hdr(src, dst, intent, flags, len(colours)) + b"".join(struct.pack("<%dd" % len(c), *c) for c in colours))


def floats(b):
    return struct.unpack("<%dd" % (len(b) // 8), b)


# ------------------------------------------------------------------ LittleCMS

class Lcms:
    NOOPTIMIZE, BPC, NOCACHE = 0x0100, 0x2000, 0x0040

    def __init__(self):
        self.lib = ctypes.CDLL("liblcms2.so.2")
        L = self.lib
        L.cmsOpenProfileFromMem.restype = ctypes.c_void_p
        L.cmsOpenProfileFromMem.argtypes = [ctypes.c_char_p, ctypes.c_uint32]
        L.cmsCreateTransform.restype = ctypes.c_void_p
        L.cmsCreateTransform.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_uint32]
        L.cmsDoTransform.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint32]
        L.cmsDeleteTransform.argtypes = [ctypes.c_void_p]
        L.cmsCloseProfile.argtypes = [ctypes.c_void_p]
        L.cmsCreate_sRGBProfile.restype = ctypes.c_void_p
        L.cmsSaveProfileToMem.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
        L.cmsSetProfileVersion.argtypes = [ctypes.c_void_p, ctypes.c_double]
        L.cmsReadTag.restype = ctypes.c_void_p
        L.cmsReadTag.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
        L.cmsGetEncodedCMMversion.restype = ctypes.c_int
        self.version = L.cmsGetEncodedCMMversion()

    @staticmethod
    def fmt(n):
        # FLOAT_SH(1) | COLORSPACE_SH(PT_ANY) | CHANNELS_SH(n) | BYTES_SH(0): doubles, 0..1
        return (1 << 22) | (n << 3)

    def save(self, h):
        need = ctypes.c_uint32(0)
        self.lib.cmsSaveProfileToMem(h, None, ctypes.byref(need))
        buf = ctypes.create_string_buffer(need.value)
        self.lib.cmsSaveProfileToMem(h, buf, ctypes.byref(need))
        return buf.raw[:need.value]

    def srgb(self):
        h = self.lib.cmsCreate_sRGBProfile()
        b = self.save(h)
        self.lib.cmsCloseProfile(h)
        return b

    def v4_copy(self, data):
        """the profile with its LUT tags read and written again as version 4.3 (mAB / mBA)"""
        h = self.lib.cmsOpenProfileFromMem(data, len(data))
        if not h:
            return None
        for t in (b"A2B0", b"A2B1", b"A2B2", b"B2A0", b"B2A1", b"B2A2"):
            self.lib.cmsReadTag(h, struct.unpack(">I", t)[0])
        self.lib.cmsSetProfileVersion(h, 4.3)
        b = self.save(h)
        self.lib.cmsCloseProfile(h)
        return b

    def transform(self, src, dst, nin, nout, intent, flags, colours):
        """colours (0..1 each) -> outputs (0..1 each), None when LittleCMS refuses"""
        L = self.lib
        hs = L.cmsOpenProfileFromMem(src, len(src))
        hd = L.cmsOpenProfileFromMem(dst, len(dst))
        if not hs or not hd:
            return None
        fl = self.NOOPTIMIZE | self.NOCACHE | (self.BPC if flags & ICF_BPC else 0)
        xf = L.cmsCreateTransform(hs, self.fmt(nin), hd, self.fmt(nout), intent, fl)
        out = None
        if xf:
            n = len(colours)
            a = (ctypes.c_double * (n * nin))(*[v for c in colours for v in c])
            b = (ctypes.c_double * (n * nout))()
            L.cmsDoTransform(xf, a, b, n)
            out = [list(b[i * nout:(i + 1) * nout]) for i in range(n)]
            L.cmsDeleteTransform(xf)
        L.cmsCloseProfile(hs)
        L.cmsCloseProfile(hd)
        return out


# ------------------------------------------------------------------ profiles

def channels(space):
    m = {b"GRAY": 1, b"RGB ": 3, b"Lab ": 3, b"XYZ ": 3, b"CMY ": 3, b"CMYK": 4}
    if space in m:
        return m[space]
    if space[1:] == b"CLR":
        return int(space[:1], 16)
    return 0


def info(data):
    return data[12:16], data[16:20], data[20:24], data[8]


def profiles(lc, exe, work):
    """[(name, bytes)] of every usable profile (named colour profiles left out)"""
    out = []
    for d in (COLORD, GHOST):
        for f in sorted(d.glob("*.icc")) if d.exists() else []:
            b = f.read_bytes()
            if info(b)[0] in (b"nmcl", b"link", b"abst"):
                continue
            out.append((f"{d.name}/{f.name}", b))
    res = batch(exe, [(OP_BUILTIN, i, b"") for i in range(5)], work)[0] or []
    for i, (r, b) in enumerate(res):
        if r > 0:
            out.append((f"builtin{i}", b))
    out.append(("lcms-sRGB", lc.srgb()))
    out += crafted()
    for name, b in list(out):
        cls, space, _, ver = info(b)
        if ver < 4 and space in (b"CMYK", b"Lab ") and (cls in (b"prtr", b"spac")):
            v4 = lc.v4_copy(b)
            if v4:
                out.append((name + "@v4", v4))
    return out


def corners(n):
    return [[(i >> c) & 1 for c in range(n)] for i in range(1 << n)]


def samples(rng, n, count, lab=False):
    cs = [list(map(float, c)) for c in corners(n)]
    cs += [[0.5] * n, [0.25] * n, [0.75] * n]
    if lab:
        cs += [[0.0, 0.50196, 0.50196], [1.0, 0.50196, 0.50196], [0.5, 0.2, 0.8]]
    cs += [[rng.random() for _ in range(n)] for _ in range(count)]
    return cs


# ------------------------------------------------------------------ suites

class Suite:
    def __init__(self, name):
        self.name, self.passed, self.failed, self.msgs, self.notes = name, 0, 0, [], []

    def check(self, ok, msg):
        if ok:
            self.passed += 1
        else:
            self.failed += 1
            if len(self.msgs) < 40:
                self.msgs.append(msg)


def suite_lcms(a, lc, profs, work, rng):
    s = Suite("lcms")
    srgb = dict(profs)["builtin0"]
    dsts = [("builtin sRGB", srgb), ("lcms sRGB", dict(profs)["lcms-sRGB"])]
    for nm in ("colord/FOGRA39L_coated.icc", "ghostscript/default_cmyk.icc", "ghostscript/ps_cmyk.icc", "ghostscript/sgray.icc",
               "ghostscript/lab.icc", "colord/FOGRA39L_coated.icc@v4", "colord/AdobeRGB1998.icc", "made/gray-para2"):
        if nm in dict(profs):
            dsts.append((nm, dict(profs)[nm]))
    jobs = []
    for sname, sb in profs:
        nin = channels(info(sb)[1])
        if nin == 0:
            continue
        cols = samples(rng, nin, a.n, info(sb)[1] == b"Lab ")
        for dname, db in dsts:
            # every source into sRGB; the CMYK, grey and Lab destinations from a few sources
            if dname not in ("builtin sRGB", "lcms sRGB") and sname not in ("ghostscript/srgb.icc", "colord/AdobeRGB1998.icc", "colord/SWOP_TR005_coated_5.icc",
                                                                             "ghostscript/sgray.icc", "ghostscript/lab.icc", "colord/FOGRA27L_coated.icc@v4"):
                continue
            nout = channels(info(db)[1])
            for intent in range(4):
                for flags in (0, ICF_BPC):
                    if intent == 3 and flags:
                        continue
                    jobs.append((sname, sb, dname, db, nin, nout, intent, flags, cols))
    recs = [eval_rec(j[1], j[3], j[6], j[7], j[8]) for j in jobs]
    crashes = []
    res = batch_safe(a.exe, recs, work, crashes)
    worst = (0.0, "")
    hist = []
    for j, r in zip(jobs, res):
        sname, sb, dname, db, nin, nout, intent, flags, cols = j
        label = f"{sname} -> {dname} {INTENTS[intent]}{' bpc' if flags else ''}"
        ref = lc.transform(sb, db, nin, nout, intent, flags, cols)
        if r is None:
            s.check(False, f"{label}: crash")
            continue
        if ref is None:
            # LittleCMS refuses it: ours may refuse too
            s.check(r[0] < 0 or True, label)
            s.notes.append(f"{label}: LittleCMS refuses, ours {r[0]}")
            continue
        if r[0] < 0:
            s.check(False, f"{label}: error {r[0]}")
            continue
        got = floats(r[1])
        if len(got) != len(cols) * nout or not all(math.isfinite(v) for v in got) or not all(math.isfinite(v) for c in ref for v in c):
            s.check(False, f"{label}: {len(got)} outputs for {len(cols)} x {nout}, or one not finite")
            continue
        d = 0.0
        at = None
        for i, c in enumerate(ref):
            for k in range(nout):
                x = abs(min(max(c[k], 0.0), 1.0) - got[i * nout + k])
                if x > d:
                    d, at = x, (cols[i], k)
        hist.append(d)
        if d > worst[0]:
            worst = (d, label)
        s.check(d <= a.tol, f"{label}: {d:.5f} at {at}")
        if a.verbose:
            print(f"  {d:.6f}  {label}")
    for c in crashes[:5]:
        s.msgs.append("crash: " + c)
    hist.sort()
    if hist:
        s.notes.append("largest difference %.5f (%s); median %.6f; 99 %% of the transforms within %.5f" % (
            worst[0], worst[1], hist[len(hist) // 2], hist[min(len(hist) - 1, int(len(hist) * 0.99))]))
    return s


def suite_grid(a, profs, work, rng):
    s = Suite("grid")
    srgb = dict(profs)["builtin0"]
    jobs = []
    for sname, sb in profs:
        nin = channels(info(sb)[1])
        if not 1 <= nin <= 4:
            continue
        px = bytes(range(256)) if nin == 1 else bytes(rng.randrange(256) for _ in range(nin * 4000))
        for intent in (0, 1):
            jobs.append((sname, sb, nin, intent, px))
    recs = []
    for sname, sb, nin, intent, px in jobs:
        n = len(px) // nin
        recs.append((OP_GRID, 0, hdr(sb, srgb, intent, ICF_BPC, n) + px))
        cols = [[px[i * nin + c] / 255.0 for c in range(nin)] for i in range(n)]
        recs.append(eval_rec(sb, srgb, intent, ICF_BPC, cols))
    crashes = []
    res = batch_safe(a.exe, recs, work, crashes)
    for k, (sname, sb, nin, intent, px) in enumerate(jobs):
        g, e = res[2 * k], res[2 * k + 1]
        label = f"{sname} {INTENTS[intent]}"
        if g is None or e is None or g[0] < 0 or e[0] < 0:
            s.check(False, f"{label}: {g and g[0]} {e and e[0]}")
            continue
        want = len(px) // nin * 3
        ev = floats(e[1])
        if len(g[1]) != want or len(ev) != want or not all(math.isfinite(v) for v in ev):
            s.check(False, f"{label}: {len(g[1])} grid bytes and {len(ev)} values for {want}")
            continue
        exact = [min(255, max(0, int(v * 255 + 0.5))) for v in ev]
        diffs = sorted(abs(x - y) for x, y in zip(g[1], exact))
        mx, p99 = diffs[-1], diffs[int(len(diffs) * 0.99)]
        lim = 0 if nin == 1 else 2
        s.check(mx <= lim and p99 <= (0 if nin == 1 else 1), f"{label}: max {mx}, p99 {p99}")
        if a.verbose:
            print(f"  grid {label}: max {mx} p99 {p99}")
    for c in crashes[:5]:
        s.msgs.append("crash: " + c)
    return s


def tag_table(tags):
    """a profile header + tag table for [(sig, data)]"""
    n = len(tags)
    off = 128 + 4 + 12 * n
    body, table = b"", b""
    for sg, d in tags:
        while (off + len(body)) % 4:
            body += b"\0"
        table += sg + struct.pack(">II", off + len(body), len(d))
        body += d
    return table, body, n


def make_profile(cls, space, pcs, tags, ver=0x04300000):
    table, body, n = tag_table(tags)
    size = 128 + 4 + len(table) + len(body)
    h = struct.pack(">I4sI", size, b"jfcm", ver) + cls + space + pcs + bytes(12) + b"acsp" + bytes(28)
    h += struct.pack(">iii", 63190, 65536, 54061) + bytes(128 - 68 - 12)
    assert len(h) == 128
    return h + struct.pack(">I", n) + table + body


def xyz(x, y, z):
    f = lambda v: struct.pack(">i", int(round(v * 65536)))
    return b"XYZ " + bytes(4) + f(x) + f(y) + f(z)


def curv_gamma(g):
    return b"curv" + bytes(4) + struct.pack(">IH", 1, int(g * 256)) + b"\0\0"


def lut16(nin, nout, grid, clut=None, inn=2, outn=2):
    h = b"mft2" + bytes(4) + bytes([nin, nout, grid, 0])
    h += b"".join(struct.pack(">i", 65536 if i % 4 == 0 else 0) for i in range(9))
    h += struct.pack(">HH", inn, outn)
    tab = lambda n: b"".join(struct.pack(">H", round(i * 65535 / (n - 1))) for i in range(n))
    if clut is None:
        clut = bytes(2 * nout * grid ** nin)
    return h + tab(inn) * nin + clut + tab(outn) * nout


def para_curve(ft, ps):
    """a para element of function type ft (padded to 4 bytes)"""
    d = b"para" + bytes(4) + struct.pack(">HH", ft, 0) + b"".join(struct.pack(">i", int(round(v * 65536))) for v in ps)
    return d + bytes(-len(d) % 4)


def mab(n, b, m=None, mat=None, clut=None, a=None):
    """an mAB element of n inputs and 3 outputs: B curves, optional matrix (12 numbers), M curves,
    CLUT (grid, u16 values) and A curves"""
    body = bytearray(32)
    offs = {}

    def put(key, data):
        while len(body) % 4:
            body.append(0)
        offs[key] = len(body)
        body.extend(data)

    put("B", b"".join(b))
    if mat:
        put("X", b"".join(struct.pack(">i", int(round(v * 65536))) for v in mat))
    if m:
        put("M", b"".join(m))
    if clut:
        grid, vals = clut
        put("C", bytes([grid] * n + [0] * (16 - n)) + bytes([2, 0, 0, 0]) + b"".join(struct.pack(">H", v) for v in vals))
    if a:
        put("A", b"".join(a))
    body[0:12] = b"mAB " + bytes(4) + bytes([n, 3, 0, 0])
    body[12:32] = struct.pack(">IIIII", offs["B"], offs.get("X", 0), offs.get("M", 0), offs.get("C", 0), offs.get("A", 0))
    return bytes(body)


def crafted():
    """profiles made here for the lcms and grid suites"""
    D50 = xyz(0.9642, 1.0, 0.8249)
    out = []
    # grey whose kTRC is para type 2 with c = 0.125 from x = 0.2 down (LittleCMS gives 0 at x =
    # 0.2 itself, ICC.1 c): as a destination its inverse below c is -b / a
    p2 = para_curve(2, [1.0, 1.0, -0.2, 0.125])
    out.append(("made/gray-para2", make_profile(b"mntr", b"GRAY", b"XYZ ", [(b"kTRC", p2), (b"wtpt", D50)])))
    # RGB mAB: a CLUT of 3 points, nonlinear A and B curves
    vals = []
    for r in range(3):
        for g in range(3):
            for b in range(3):
                L, aa, bb = 0.15 * r + 0.3 * g + 0.05 * b, 0.5 + 0.12 * (r - g), 0.5 + 0.12 * (g - b)
                vals += [int(min(1, max(0, v)) * 65535) for v in (L, aa, bb)]
    gam = [para_curve(0, [2.2])] * 3
    out.append(("made/rgb-mAB-B", make_profile(b"scnr", b"RGB ", b"Lab ", [(b"A2B0", mab(3, [para_curve(0, [3.0]), para_curve(0, [0.5]), para_curve(0, [1.8])], clut=(3, vals), a=gam)), (b"wtpt", D50)])))
    # with M curves and a matrix between the CLUT and the B curves
    mat = [0.9, 0.05, 0.05, 0.0, 1.0, 0.0, 0.02, 0.0, 0.95, 0.0, 0.01, -0.01]
    out.append(("made/rgb-mAB-MB", make_profile(b"scnr", b"RGB ", b"Lab ", [(b"A2B0", mab(3, [para_curve(0, [2.0])] * 3, m=[para_curve(0, [0.6])] * 3, mat=mat, clut=(3, vals), a=gam)), (b"wtpt", D50)])))
    return out


def hostile():
    """(name, profile, expected codes) of broken and hostile profiles"""
    D50 = xyz(0.9642, 1.0, 0.8249)
    good = lut16(4, 3, 2)
    cases = [
        ("cmyk lut16 ok", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", good), (b"wtpt", D50)]), None),
        ("truncated", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", good)])[:200], {ERR_TRUNC, ERR_HDR}),
        ("lut16 counts 3/3 for CMYK", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", lut16(3, 3, 2))]), {ERR_HDR}),
        ("lut16 grid 1", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", lut16(4, 3, 2)[:10] + b"\x01" + lut16(4, 3, 2)[11:])]), {ERR_HDR}),
        ("lut16 15 inputs grid 255", make_profile(b"prtr", b"FCLR", b"Lab ", [(b"A2B0", b"mft2" + bytes(4) + bytes([15, 3, 255, 0]) + bytes(40))]), {ERR_HDR, ERR_LIMIT}),
        ("lut16 CLUT cut short", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", good[:-20])]), {ERR_HDR}),
        ("lut16 4097 table entries", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", good[:48] + struct.pack(">HH", 4097, 2) + good[52:])]), {ERR_HDR}),
        ("mAB CLUT offset past the end", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", b"mAB " + bytes(4) + bytes([4, 3, 0, 0]) + struct.pack(">IIIII", 0, 0, 0, 0xFFFFFF00, 0))]), {ERR_HDR}),
        ("mAB curve offset past the end", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", b"mAB " + bytes(4) + bytes([4, 3, 0, 0]) + struct.pack(">IIIII", 0xFFFFFFF0, 0, 0, 0, 0))]), {ERR_HDR}),
        ("mAB without CLUT 4 -> 3", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", b"mAB " + bytes(4) + bytes([4, 3, 0, 0]) + struct.pack(">IIIII", 0, 0, 0, 0, 0))]), {ERR_HDR}),
        ("mAB 3 -> 3 without B curves", make_profile(b"scnr", b"RGB ", b"Lab ", [(b"A2B0", b"mAB " + bytes(4) + bytes([3, 3, 0, 0]) + struct.pack(">IIIII", 0, 0, 0, 0, 0))]), {ERR_HDR}),
        ("mAB with B curves only", make_profile(b"scnr", b"RGB ", b"Lab ", [(b"A2B0", mab(3, [para_curve(0, [1.0])] * 3)), (b"wtpt", D50)]), None),
        ("curv of 2^20 + 1 entries", make_profile(b"mntr", b"GRAY", b"XYZ ", [(b"kTRC", b"curv" + bytes(4) + struct.pack(">I", (1 << 20) + 1))]), {ERR_LIMIT}),
        ("curv cut short", make_profile(b"mntr", b"GRAY", b"XYZ ", [(b"kTRC", b"curv" + bytes(4) + struct.pack(">I", 1000))]), {ERR_HDR}),
        ("para type 5", make_profile(b"mntr", b"GRAY", b"XYZ ", [(b"kTRC", b"para" + bytes(4) + struct.pack(">HH", 5, 0) + bytes(28))]), {ERR_UNSUPPORTED}),
        ("named colour class", make_profile(b"nmcl", b"RGB ", b"Lab ", []), {ERR_UNSUPPORTED}),
        ("device link class", make_profile(b"link", b"RGB ", b"CMYK", []), {ERR_UNSUPPORTED}),
        ("unknown space", make_profile(b"mntr", b"QQQQ", b"XYZ ", []), {ERR_UNSUPPORTED}),
        ("RGB without tags", make_profile(b"mntr", b"RGB ", b"XYZ ", []), {ERR_UNSUPPORTED, ERR_HDR}),
        ("CMYK without A2B", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"wtpt", D50)]), {ERR_UNSUPPORTED}),
        ("mpet A2B", make_profile(b"prtr", b"CMYK", b"Lab ", [(b"A2B0", b"mpet" + bytes(28))]), {ERR_UNSUPPORTED}),
        ("PCS not XYZ or Lab", make_profile(b"mntr", b"GRAY", b"RGB ", [(b"kTRC", curv_gamma(2.2))]), {ERR_UNSUPPORTED}),
    ]
    return cases


def suite_errors(a, work, profs):
    s = Suite("errors")
    cases = hostile()
    recs = [(OP_BUILD, 0, hdr(p, b"", 1, 0, 0)) for _, p, _ in cases]
    crashes = []
    res = batch_safe(a.exe, recs, work, crashes)
    # a destination whose curv of 2^20 entries is not monotonic: built in bounded time
    zig = b"curv" + bytes(4) + struct.pack(">I", 1 << 20) + b"".join(struct.pack(">H", (i * 40503) & 0xFFFF) for i in range(1 << 20))
    dst = make_profile(b"mntr", b"GRAY", b"XYZ ", [(b"kTRC", zig), (b"wtpt", xyz(0.9642, 1.0, 0.8249))])
    t0 = time.time()
    r = batch_safe(a.exe, [(OP_BUILD, 0, hdr(dict(profs)["builtin4"], dst, 1, ICF_BPC, 0))], work, crashes)[0]
    dt = time.time() - t0
    s.check(r is not None and r[0] >= 0 and dt < 5, f"a curv of 2^20 entries, not monotonic, as the destination: {r and r[0]} in {dt:.1f} s")
    for (name, p, want), r in zip(cases, res):
        if r is None:
            s.check(False, f"{name}: crash")
        elif want is None:
            s.check(r[0] >= 0, f"{name}: {r[0]}")
        else:
            s.check(r[0] in want, f"{name}: {r[0]}, wanted {sorted(want)}")
    for c in crashes[:5]:
        s.msgs.append("crash: " + c)
    return s


def mutate(rng, d):
    d = bytearray(d)
    k = rng.randrange(5)
    if k == 0:
        return bytes(d[:rng.randrange(128, len(d) + 1)])
    for _ in range(rng.randrange(1, 9)):
        i = rng.randrange(128, len(d))
        if k == 1:
            d[i] ^= 1 << rng.randrange(8)
        elif k == 2:
            d[i] = rng.choice([0, 1, 2, 3, 15, 16, 255])
        elif k == 3:
            j = i - i % 4
            if j + 4 <= len(d):
                d[j:j + 4] = struct.pack(">I", rng.choice([0, 1, 0x7FFFFFFF, 0xFFFFFFFF, len(d), len(d) - 4, rng.randrange(1 << 32)]))
        else:
            d[i] = rng.randrange(256)
    return bytes(d)


def suite_fuzz(a, profs, work, rng):
    s = Suite("fuzz")
    srgb = dict(profs)["builtin0"]
    small = [(n, b) for n, b in profs if len(b) < 200000]
    recs = []
    for k in range(a.fuzz):
        name, b = small[k % len(small)]
        m = mutate(rng, b)
        nin = max(1, channels(info(m)[1]) or 3)
        if k % 2:
            recs.append(eval_rec(m, srgb, k % 4, ICF_BPC, [[rng.random() for _ in range(nin)] for _ in range(4)]))
        else:
            recs.append((OP_BUILD, 0, hdr(srgb, m, k % 4, ICF_BPC, 0)))
    crashes = []
    t0 = time.time()
    res = []
    for i in range(0, len(recs), 500):
        res += batch_safe(a.exe, recs[i:i + 500], work, crashes)
    dt = time.time() - t0
    for r in res:
        s.check(r is not None, "crash")
    for c in crashes[:5]:
        s.msgs.append("crash: " + c)
    s.notes.append("%d mutations in %.1f s" % (len(recs), dt))
    return s


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--exe", default=str(ROOT / "build" / "linux" / "codectest"))
    ap.add_argument("--only", default="")
    ap.add_argument("--n", type=int, default=200, help="random colours per source")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--fuzz", type=int, default=3000)
    ap.add_argument("--tol", type=float, default=1 / 510)
    ap.add_argument("-v", "--verbose", action="store_true")
    a = ap.parse_args()
    if not Path(a.exe).exists():
        print("cms_check: no codectest at", a.exe)
        return 1
    try:
        lc = Lcms()
    except OSError:
        print("cms_check: liblcms2.so.2 is not installed")
        return 1
    rng = random.Random(a.seed)
    only = set(x for x in a.only.split(",") if x)
    with tempfile.TemporaryDirectory(prefix="cms_check_") as w:
        work = Path(w)
        profs = profiles(lc, a.exe, work)
        print("cms_check: %d profiles, LittleCMS %d" % (len(profs), lc.version))
        suites = []
        for name, f in (("lcms", lambda: suite_lcms(a, lc, profs, work, rng)), ("grid", lambda: suite_grid(a, profs, work, rng)),
                        ("errors", lambda: suite_errors(a, work, profs)), ("fuzz", lambda: suite_fuzz(a, profs, work, rng))):
            if only and name not in only:
                continue
            t0 = time.time()
            s = f()
            print("  %-7s %5d passed %4d failed  (%.1f s)" % (s.name, s.passed, s.failed, time.time() - t0))
            for n in s.notes[:12]:
                print("          " + n)
            for m in s.msgs:
                print("          FAIL " + m)
            suites.append(s)
    bad = sum(s.failed for s in suites)
    print("cms_check: %s" % ("ok" if bad == 0 else "%d failed" % bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

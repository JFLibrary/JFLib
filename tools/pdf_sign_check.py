#!/usr/bin/env python3
"""pdf_sign_check.py -- lib/pdf's encryption (the writer's, and files written again in full by
pdf::edit) against qpdf, Poppler, pdftoppm and Ghostscript

Encrypted by the writer (`pdftest --encrypt`: the sample document and the writer's form, AES-256
and AES-128, a user and an owner password, some permissions):

  - qpdf (libqpdf.so.30 through ctypes) opens them with the user password (qpdf_check_pdf: no
    errors), refuses them without it, and reads the permissions as they were set
  - Poppler (libpoppler-glib.so.8 through ctypes) opens them with the password, refuses them
    without, reads the permissions and the title
  - pdftoppm draws them as `pdftest --render` does (at most --max percent of the pixels differ)
  - Ghostscript reads them (an error is reported, not counted)

Written again in full (`pdftest --rewrite`): the sample encrypted by qpdf (AES-256 and AES-128,
with and without object streams) decrypted with the owner password, encrypted anew and kept;
the eight encrypted files of apps/pdftest/tests/read decrypted.  qpdf checks every result and
opens it with the password it should take, Poppler finds the same text on every page as in the
file before, and pdftoppm draws it as before.  The user password does not decrypt.

And: a password of 126 ASCII characters and an "é" (128 bytes) opens our file in qpdf, which
takes the first 127 bytes, as does the same with "è"; a file that encrypts strings but not streams
(/StmF /Identity, with a cross-reference stream) kept in full has no object stream, so its title
stays encrypted; a cut AES stream makes decrypting fail instead of writing it empty; unknown
modes of --rewrite and --encrypt are errors, and so are --security and --cipher that disagree.

And the signatures (tools/pdf_sign_cases.py, the case "sign"): lib/pdf's signatures checked by
pdfsig and openssl cms -verify, every kind of PKCS #12 file of openssl and cryptography signing,
our TSA's answers checked by openssl ts -verify, files signed by openssl and cryptography checked
by our verify.

  python tools/pdf_sign_check.py [--exe build/linux/pdftest] [--keep DIR] [--only NAME]

Nothing is downloaded.  Exit code 1 when a check fails.
"""
import argparse
import ctypes
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pdf_form_check import Poppler, Qpdf, compare_render, gs_reads, run  # noqa: E402
from pdf_read_check import PAGES_DE, base_doc, encrypt_doc  # noqa: E402

try:
    from PIL import Image
    from pdf_render_check import diff_metric  # noqa: E402
except ImportError:  # pragma: no cover
    Image = None

ROOT = Path(__file__).resolve().parents[1]
FIX = ROOT / "apps/pdftest/tests/read"

# the permissions set: print, fill in forms, print in full quality (bits 3, 9, 12)
PERMS = 0x904


class QpdfMore(Qpdf):
    """and: permissions, encrypting a file"""

    def __init__(self):
        super().__init__()
        L = self.l
        for f in ("qpdf_is_encrypted", "qpdf_allow_print_low_res", "qpdf_allow_print_high_res", "qpdf_allow_extract_all", "qpdf_allow_modify_form",
                  "qpdf_allow_modify_other", "qpdf_allow_modify_annotation", "qpdf_allow_modify_assembly", "qpdf_allow_accessibility", "qpdf_write"):
            getattr(L, f).restype = ctypes.c_int
            getattr(L, f).argtypes = [ctypes.c_void_p]
        L.qpdf_init_write.restype = ctypes.c_int
        L.qpdf_init_write.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
        b = ctypes.c_int
        L.qpdf_set_r6_encryption_parameters2.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_char_p, b, b, b, b, b, b, ctypes.c_int, b]
        L.qpdf_set_r4_encryption_parameters_insecure.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_char_p, b, b, b, b, b, b, ctypes.c_int, b, b]
        L.qpdf_set_object_stream_mode.argtypes = [ctypes.c_void_p, ctypes.c_int]
        L.qpdf_get_info_key.restype = ctypes.c_char_p
        L.qpdf_get_info_key.argtypes = [ctypes.c_void_p, ctypes.c_char_p]

    def info(self, path, pw, key):
        """a key of the document information as qpdf reads it (UTF-8), or None"""
        q, r = self._open(path, pw)
        try:
            if r & 2:
                self.l.qpdf_get_error(q)
                return None
            v = self.l.qpdf_get_info_key(q, key.encode())
            return v.decode(errors="replace") if v is not None else None
        finally:
            self._close(q)

    def opens(self, path, pw):
        q, r = self._open(path, pw)
        if r & 2:
            # taken, so qpdf does not warn of an error not handled
            self.l.qpdf_get_error(q)
        self._close(q)
        return (r & 2) == 0

    def perms(self, path, pw):
        """the permissions qpdf reads, or None when the file does not open"""
        q, r = self._open(path, pw)
        try:
            if r & 2:
                self.l.qpdf_get_error(q)
                return None
            L = self.l
            return {
                "encrypted": bool(L.qpdf_is_encrypted(q)),
                "print": bool(L.qpdf_allow_print_low_res(q)),
                "print_high": bool(L.qpdf_allow_print_high_res(q)),
                "copy": bool(L.qpdf_allow_extract_all(q)),
                "fill_forms": bool(L.qpdf_allow_modify_form(q)),
                "modify": bool(L.qpdf_allow_modify_other(q)),
                "annotate": bool(L.qpdf_allow_modify_annotation(q)),
                "assemble": bool(L.qpdf_allow_modify_assembly(q)),
            }
        finally:
            self._close(q)

    def encrypt(self, src, dst, user, owner, r6=True, objstm=False):
        """src encrypted by qpdf (every permission), written to dst"""
        q, r = self._open(src, None)
        try:
            if r & 2:
                return False
            L = self.l
            if L.qpdf_init_write(q, str(dst).encode()) & 2:
                return False
            if objstm:
                L.qpdf_set_object_stream_mode(q, 2)
            if r6:
                L.qpdf_set_r6_encryption_parameters2(q, user.encode(), owner.encode(), 1, 1, 1, 1, 1, 1, 0, 1)
            else:
                L.qpdf_set_r4_encryption_parameters_insecure(q, user.encode(), owner.encode(), 1, 1, 1, 1, 1, 1, 0, 1, 1)
            return (L.qpdf_write(q) & 2) == 0
        finally:
            self._close(q)


class PopplerMore(Poppler):
    """and: permissions, the title, the text of each page"""

    def __init__(self):
        super().__init__()
        vp = ctypes.c_void_p
        P = self.p
        P.poppler_document_get_permissions.argtypes = [vp]
        P.poppler_document_get_title.restype = vp
        P.poppler_document_get_title.argtypes = [vp]
        P.poppler_page_get_text.restype = vp
        P.poppler_page_get_text.argtypes = [vp]

    def info(self, path, pw=None):
        """(permission bits as Poppler names them, the title, the text of each page), or None"""
        doc = self.open(path, pw)
        if not doc:
            return None
        P = self.p
        perms = P.poppler_document_get_permissions(doc)
        title = self._s(P.poppler_document_get_title(doc))
        pages = []
        for i in range(P.poppler_document_get_n_pages(doc)):
            page = P.poppler_document_get_page(doc, i)
            pages.append(self._s(P.poppler_page_get_text(page)) or "")
            self.o.g_object_unref(page)
        self.o.g_object_unref(doc)
        return perms, title, pages


def main():
    ap_ = argparse.ArgumentParser()
    ap_.add_argument("--exe", default=str(ROOT / "build/linux/pdftest"))
    ap_.add_argument("--keep")
    ap_.add_argument("--only", help="the cases whose name holds this (writer_sample_aes256, ..., qpdf_aes256, ..., fix_r2_rc4_40, ..., user, long_password, identity, damaged, modes)")
    ap_.add_argument("--max", type=float, default=0.5)
    a = ap_.parse_args()
    if Image is None:
        print("pdf_sign_check: Pillow is not installed")
        return 1
    if a.keep:
        d = Path(a.keep)
        d.mkdir(parents=True, exist_ok=True)
        return checks(a, d)
    with tempfile.TemporaryDirectory(prefix="pdf_sign_check_") as tmp:
        return checks(a, Path(tmp))


def checks(a, d):
    q, pop = QpdfMore(), PopplerMore()
    results = {"ok": 0, "fail": 0, "cases": 0}

    def check(name, cond, detail=""):
        if cond:
            results["ok"] += 1
        else:
            results["fail"] += 1
            print(f"FAIL {name}" + (f": {detail}" if detail else ""))
        return cond

    def chosen(case):
        if a.only and a.only not in case:
            return False
        results["cases"] += 1
        return True

    def drawn_as_before(name, f, pw, before, before_pw):
        """pdftoppm draws f as it drew `before`, and as pdftest does"""
        worst, why = compare_render(a.exe, f, d, name, pw)
        check(f"{name}: drawn as pdftoppm draws it ({worst if worst is None else round(worst, 2)}%)", worst is not None and worst <= a.max, why)
        if before is None:
            return
        for i in range(1, 9):
            ia = poppler_page(before, d / f"pb_{name}_{i}.ppm", before_pw, i)
            ib = poppler_page(f, d / f"pa_{name}_{i}.ppm", pw, i)
            if ia is None and ib is None:
                break
            bad = diff_metric(ia, ib, 48)[0] if ia and ib and ia.size == ib.size else None
            check(f"{name}: page {i} drawn by pdftoppm as before ({bad if bad is None else round(bad * 100, 2)}%)", bad is not None and bad * 100 <= a.max)

    # ---- encrypted by the writer
    want = {"print": True, "print_high": True, "fill_forms": True, "copy": False, "modify": False, "annotate": False, "assemble": False}
    # Poppler's flags: print 1, modify 2, copy 4, notes 8, fill 16, extract 32, assemble 64, print high 128
    pwant = 1 | 16 | 128
    for what in ("sample", "form"):
        for cipher in ("aes256", "aes128"):
            name = f"writer_{what}_{cipher}"
            if not chosen(name):
                continue
            f = d / f"{name}.pdf"
            r = run(a.exe, "--encrypt", f, "--what", what, "--cipher", cipher, "--user", "Benutzer1", "--owner", "Besitzer1", "--permissions", f"{PERMS:x}")
            if not check(f"{name}: written", r.returncode == 0, r.stdout + r.stderr):
                continue
            good, msgs = q.check(f, "Benutzer1")
            check(f"{name}: qpdf finds no errors", good, "; ".join(msgs[:3]))
            check(f"{name}: qpdf refuses it without the password", not q.opens(f, ""))
            check(f"{name}: qpdf refuses a wrong password", not q.opens(f, "falsch"))
            check(f"{name}: qpdf opens it with the owner password", q.opens(f, "Besitzer1"))
            got = q.perms(f, "Benutzer1")
            bad = {k: ((got or {}).get(k), v) for k, v in want.items() if (got or {}).get(k) != v}
            check(f"{name}: qpdf reads the permissions", got is not None and got["encrypted"] and not bad, str(bad))
            pi = pop.info(f, "Benutzer1")
            check(f"{name}: Poppler opens it with the password", pi is not None)
            check(f"{name}: Poppler refuses it without", pop.info(f, None) is None)
            if pi:
                check(f"{name}: Poppler reads the permissions ({pi[0]:#x})", pi[0] & 0xFF == pwant, f"{pi[0]:#x}, want {pwant:#x}")
                if what == "sample":
                    check(f"{name}: Poppler reads the title ({pi[1]!r})", bool(pi[1]))
                    check(f"{name}: Poppler finds the text", any(len(t.strip()) > 20 for t in pi[2]))
            drawn_as_before(name, f, "Benutzer1", None, None)
            gs_reads(name, [f], "Benutzer1")

    # ---- written in full: the sample encrypted by qpdf, decrypted, encrypted anew, kept
    sample = d / "sample.pdf"
    r = run(a.exe, "--sample", sample)
    if check("the sample written", r.returncode == 0, r.stdout):
        plain_text = (pop.info(sample) or (0, "", []))[2]
        for r6, objstm, tag in ((True, False, "aes256"), (True, True, "aes256_objstm"), (False, False, "aes128"), (False, True, "aes128_objstm")):
            name = f"qpdf_{tag}"
            if not chosen(name):
                continue
            src = d / f"{name}.pdf"
            if not check(f"{name}: qpdf encrypts the sample", q.encrypt(sample, src, "u", "o", r6, objstm)):
                continue
            for sec, pw, new_pw in (("none", "o", ""), ("aes256", "o", "neu"), ("aes128", "o", "neu"), ("keep", "u", "u")):
                n = f"{name} -> {sec}"
                out = d / f"{name}_{sec}.pdf"
                extra = ["--user", "neu", "--owner", "neu2"] if sec.startswith("aes") else []
                r = run(a.exe, "--rewrite", src, "--out", out, "--password", pw, "--security", sec, *extra)
                if not check(f"{n}: written", r.returncode == 0, r.stdout + r.stderr):
                    continue
                good, msgs = q.check(out, new_pw)
                check(f"{n}: qpdf finds no errors", good, "; ".join(msgs[:3]))
                p = q.perms(out, new_pw)
                check(f"{n}: encrypted as asked", p is not None and p["encrypted"] == (sec != "none"), str(p))
                if sec != "none":
                    check(f"{n}: qpdf refuses it without the password", not q.opens(out, ""))
                pi = pop.info(out, new_pw or None)
                check(f"{n}: Poppler finds the text of the sample", pi is not None and pi[2] == plain_text, str((pi or (0, 0, []))[2])[:200])
                drawn_as_before(n.replace(" -> ", "_"), out, new_pw or None, sample, None)
                gs_reads(n, [out], new_pw or None)
        if chosen("user"):
            src = d / "qpdf_user.pdf"
            if check("user: qpdf encrypts the sample", q.encrypt(sample, src, "u", "o")):
                r = run(a.exe, "--rewrite", src, "--out", d / "user_none.pdf", "--password", "u", "--security", "none")
                check("user: the user password does not decrypt", r.returncode != 0 and "owner" in r.stdout, r.stdout)

    # ---- the eight encrypted files of the reader's tests, decrypted
    for f in sorted(FIX.glob("*.pdf")):
        name = f"fix_{f.stem}"
        if not chosen(name):
            continue
        before_pw = None if "no_user_pw" in f.stem else "user"
        out = d / f"{name}_none.pdf"
        r = run(a.exe, "--rewrite", f, "--out", out, "--password", "owner", "--security", "none")
        if not check(f"{name}: decrypted", r.returncode == 0, r.stdout + r.stderr):
            continue
        good, msgs = q.check(out, "")
        check(f"{name}: qpdf finds no errors", good, "; ".join(msgs[:3]))
        p = q.perms(out, "")
        check(f"{name}: not encrypted", p is not None and not p["encrypted"], str(p))
        before = pop.info(f, before_pw)
        after = pop.info(out)
        check(f"{name}: Poppler finds the same text and title", before is not None and after is not None and before[1:] == after[1:], str((before or [])[1:2]) + " / " + str((after or [])[1:2]))
        drawn_as_before(name, out, None, f, before_pw)

    # a password cut at 127 bytes inside a character, as qpdf cuts it
    if chosen("long_password"):
        f = d / "long_password.pdf"
        pw = "x" * 126 + "é"
        r = run(a.exe, "--encrypt", f, "--what", "sample", "--cipher", "aes256", "--user", pw, "--owner", "chef")
        if check("long_password: written", r.returncode == 0, r.stdout + r.stderr):
            check("long_password: qpdf opens it", q.opens(f, pw))
            check("long_password: and with the same 127 bytes (\"è\" for \"é\")", q.opens(f, "x" * 126 + "è"))
            check("long_password: not with 126", not q.opens(f, "x" * 126))

    # strings encrypted, streams not: kept in full without object streams
    if chosen("identity"):
        p, info = base_doc(PAGES_DE, title="Stringschutz")
        enc, id0 = encrypt_doc(p, 1, info, 4, b"user", b"owner", True, streams=False)
        f = d / "identity.pdf"
        f.write_bytes(p.write(1, info, trailer_extra=b" /Encrypt %d 0 R /ID [<%s> <%s>]" % (enc, id0.hex().encode(), id0.hex().encode()), xref_stream=True))
        check("identity: the title is encrypted before", b"Stringschutz" not in f.read_bytes())
        out = d / "identity_keep.pdf"
        r = run(a.exe, "--rewrite", f, "--out", out, "--password", "user", "--security", "keep")
        if check("identity: kept in full", r.returncode == 0, r.stdout + r.stderr):
            b = out.read_bytes()
            inflated = b"".join(inflate_all(b))
            check("identity: no object stream", b"/ObjStm" not in b and b"/ObjStm" not in inflated)
            check("identity: the title not in the clear", b"Stringschutz" not in b and b"Stringschutz" not in inflated)
            # Poppler does not decrypt such files (version 4 with /StmF /Identity), qpdf does
            title = q.info(out, "user", "/Title")
            check("identity: qpdf reads the title with the password", title == "Stringschutz", str(title))
            check("identity: and of the file before", q.info(f, "user", "/Title") == "Stringschutz")
            good, msgs = q.check(out, "user")
            check("identity: qpdf finds no errors", good, "; ".join(msgs[:3]))

    # a cut AES stream (15 bytes; 16, the IV alone): an error when decrypting, kept as it is
    for cut in (15, 16):
        if not chosen(f"damaged_{cut}"):
            continue
        p, info = base_doc(PAGES_DE)
        enc, id0 = encrypt_doc(p, 1, info, 6, b"user", b"owner", True)
        n = next(k for k, v in sorted(p.objs.items()) if b"stream\n" in v and b"/Type" not in v.split(b"stream\n")[0])
        head, rest = p.objs[n].split(b"stream\n", 1)
        p.objs[n] = re.sub(rb"/Length \d+", b"/Length %d" % cut, head) + b"stream\n" + rest[:cut] + b"\nendstream"
        f = d / f"damaged_{cut}.pdf"
        f.write_bytes(p.write(1, info, trailer_extra=b" /Encrypt %d 0 R /ID [<%s> <%s>]" % (enc, id0.hex().encode(), id0.hex().encode())))
        r = run(a.exe, "--rewrite", f, "--out", d / f"damaged_{cut}_none.pdf", "--password", "owner", "--security", "none")
        check(f"damaged_{cut}: decrypting a cut AES stream fails", r.returncode != 0 and "AES" in r.stdout, r.stdout)
        r = run(a.exe, "--rewrite", f, "--out", d / f"damaged_{cut}_keep.pdf", "--password", "user", "--security", "keep")
        check(f"damaged_{cut}: kept as it is", r.returncode == 0, r.stdout)

    # unknown modes
    if chosen("modes"):
        r = run(a.exe, "--rewrite", sample, "--out", d / "modes.pdf", "--security", "aes265")
        check("modes: --security aes265 refused", r.returncode != 0 and "aes265" in r.stdout, r.stdout)
        r = run(a.exe, "--encrypt", d / "modes2.pdf", "--cipher", "rc4", "--user", "u")
        check("modes: --cipher rc4 refused", r.returncode != 0 and "rc4" in r.stdout, r.stdout)
        for sec, cipher in (("aes265", "aes256"), ("keep", "aes256"), ("none", "aes128"), ("aes128", "aes256")):
            r = run(a.exe, "--rewrite", sample, "--out", d / "modes3.pdf", "--security", sec, "--cipher", cipher, "--user", "u")
            check(f"modes: --security {sec} with --cipher {cipher} refused", r.returncode != 0 and sec in r.stdout, r.stdout)
        r = run(a.exe, "--rewrite", sample, "--out", d / "modes4.pdf", "--security", "aes128", "--cipher", "aes128", "--user", "u")
        check("modes: --security and --cipher that agree", r.returncode == 0 and q.perms(d / "modes4.pdf", "u") is not None and q.perms(d / "modes4.pdf", "u")["encrypted"], r.stdout)
        r = run(a.exe, "--rewrite", sample, "--out", d / "modes5.pdf", "--cipher", "aes256", "--user", "u")
        check("modes: --cipher alone encrypts", r.returncode == 0 and not q.opens(d / "modes5.pdf", ""), r.stdout)

    # signatures (pdf_sign_cases.py)
    import pdf_sign_cases
    pdf_sign_cases.cases(a, d, check, chosen, q)

    if results["cases"] == 0:
        print(f"pdf_sign_check: no case matches --only {a.only}")
        return 1
    total = results["ok"] + results["fail"]
    print(f"pdf_sign_check: {results['ok']} of {total} checks passed in {results['cases']} cases" + (f" (files in {d})" if a.keep else ""))
    return 1 if results["fail"] else 0


def inflate_all(b):
    """the data of every FlateDecode stream of b that inflates"""
    import zlib
    for m in re.finditer(rb"stream\r?\n", b):
        try:
            yield zlib.decompressobj().decompress(b[m.end():])
        except zlib.error:
            continue


def poppler_page(f, out, pw=None, page=1):
    """a page by pdftoppm as an image, or None"""
    out.unlink(missing_ok=True)
    r = subprocess.run(["pdftoppm", "-r", "72", "-f", str(page), "-l", str(page), "-singlefile"] + (["-upw", pw] if pw else []) + [str(f), str(out.with_suffix(""))], capture_output=True)
    return Image.open(out).convert("RGB") if r.returncode == 0 and out.exists() else None


if __name__ == "__main__":
    if not shutil.which("pdftoppm"):
        print("pdf_sign_check: pdftoppm is not installed")
        sys.exit(1)
    sys.exit(main())

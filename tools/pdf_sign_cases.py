"""pdf_sign_cases.py -- the signature cases of tools/pdf_sign_check.py: lib/pdf's signatures
against OpenSSL, Poppler's pdfsig and Python's cryptography, and theirs against lib/pdf

  - a CA, signers (P-256 and RSA, EKU documentSigning) and a TSA (timeStamping, critical) made
    by openssl; their keys as PKCS #12 files of every MAC and encryption openssl writes, and of
    Python's cryptography; the legacy one (3DES, RC2) refused with what to do
  - `pdftest --sign` with each of them (PAdES and PKCS #7, certified, visible, time-stamped,
    into an encrypted file): pdfsig finds the signature valid, of its type, the whole file
    signed; `openssl cms -verify` checks the CMS over the byte ranges with the CA; our own
    `pdftest --verify` says valid with the CA, unknown without
  - our TSA answers openssl's TimeStampReq, `openssl ts -verify` checks the answer
  - `pdftest --p12-make`: openssl and cryptography read the file
  - files signed by openssl (cms -sign, -cades) and by cryptography's PKCS7 builder: our verify
    says valid; a byte changed in the signed part: invalid for us and for pdfsig
"""
import re
import subprocess
from pathlib import Path

from pdf_form_check import form_doc, run

try:
    from cryptography import x509 as cx509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.serialization import pkcs7, pkcs12
except ImportError:  # pragma: no cover
    cx509 = None


def openssl(d, *args):
    # it runs in d: a path given as a Path is made absolute (a relative --keep directory)
    r = subprocess.run(["openssl", *(str(x.resolve()) if isinstance(x, Path) else str(x) for x in args)], capture_output=True, text=True, cwd=d)
    return r.returncode == 0, (r.stdout + r.stderr).strip()


def make_pki(d):
    """ca.pem / ca.der / ca.key, ec.*, rsa.*, tsa.* in d; True when made"""
    (d / "ca.cnf").write_text("[req]\ndistinguished_name=dn\n[dn]\n[v3]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\nsubjectKeyIdentifier=hash\n")
    (d / "leaf.cnf").write_text("[doc]\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,nonRepudiation\nextendedKeyUsage=1.3.6.1.5.5.7.3.36\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n"
                                "[tsa]\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,timeStamping\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n")
    ok, _ = openssl(d, "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-subj", "/CN=pdf_sign_check CA/O=JFLib", "-days", "3650",
                    "-keyout", "ca.key", "-out", "ca.pem", "-config", "ca.cnf", "-extensions", "v3")
    if not ok:
        return False
    for name, newkey in (("ec", ["ec", "-pkeyopt", "ec_paramgen_curve:P-256"]), ("rsa", ["rsa:2048"]), ("tsa", ["ec", "-pkeyopt", "ec_paramgen_curve:P-256"])):
        ok1, _ = openssl(d, "req", "-newkey", *newkey, "-nodes", "-subj", f"/CN=pdf_sign_check {name}/O=JFLib", "-keyout", f"{name}.key", "-out", f"{name}.csr")
        ok2, _ = openssl(d, "x509", "-req", "-in", f"{name}.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial", "-days", "365", "-out", f"{name}.pem",
                         "-extfile", "leaf.cnf", "-extensions", "tsa" if name == "tsa" else "doc")
        if not (ok1 and ok2):
            return False
    for name in ("ca", "ec", "rsa", "tsa"):
        openssl(d, "x509", "-in", f"{name}.pem", "-outform", "DER", "-out", f"{name}.der")
    return True


def p12_files(d):
    """name -> (path, expect it to sign): openssl's kinds, cryptography's, the legacy one"""
    out = {}
    base = ["pkcs12", "-export", "-inkey", "ec.key", "-in", "ec.pem", "-certfile", "ca.pem", "-name", "pdf_sign_check", "-passout", "pass:geheim"]
    for name, extra in (("default", []), ("sha1mac", ["-macalg", "sha1"]), ("aes128", ["-keypbe", "AES-128-CBC", "-certpbe", "AES-128-CBC"]), ("pbmac1", ["-pbmac1_pbkdf2"]), ("nomac", ["-nomac"]), ("legacy", ["-legacy"])):
        ok, _ = openssl(d, *base, *extra, "-out", f"p12_{name}.p12")
        if ok:
            out[f"openssl {name}"] = (d / f"p12_{name}.p12", name not in ("legacy", "nomac"))
    ok, _ = openssl(d, "pkcs12", "-export", "-inkey", "rsa.key", "-in", "rsa.pem", "-certfile", "ca.pem", "-passout", "pass:geheim", "-out", "p12_rsa.p12")
    if ok:
        out["openssl rsa"] = (d / "p12_rsa.p12", True)
    openssl(d, "pkcs12", "-export", "-inkey", "tsa.key", "-in", "tsa.pem", "-certfile", "ca.pem", "-passout", "pass:geheim", "-out", "p12_tsa.p12")
    if cx509:
        key = serialization.load_pem_private_key((d / "ec.key").read_bytes(), None)
        cert = cx509.load_pem_x509_certificate((d / "ec.pem").read_bytes())
        ca = cx509.load_pem_x509_certificate((d / "ca.pem").read_bytes())
        b = pkcs12.serialize_key_and_certificates(b"cryptography", key, cert, [ca], serialization.BestAvailableEncryption(b"geheim"))
        (d / "p12_cryptography.p12").write_bytes(b)
        out["cryptography"] = (d / "p12_cryptography.p12", True)
    return out


def der_prefix(b):
    """the DER element at the start of b without what follows it (the zeros a PDF pads
    /Contents with); b itself for an indefinite length or one that does not fit"""
    if len(b) < 2:
        return b
    n = b[1]
    if n < 0x80:
        size = 2 + n
    elif n == 0x80 or 2 + (n & 0x7F) > len(b):
        return b
    else:
        k = n & 0x7F
        size = 2 + k + int.from_bytes(b[2:2 + k], "big")
    return b[:size] if size <= len(b) else b


def unescape(s):
    r"""a column of pdftest --verify: \t, \n, \r and \\ stand for a tab, a line feed, a
    carriage return and the backslash"""
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            out.append({"t": "\t", "n": "\n", "r": "\r"}.get(s[i + 1], s[i + 1]))
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def signatures_of(pdf):
    """each signature of a file: (the bytes its ranges cover, the CMS, the ranges)"""
    out = []
    for m in re.finditer(rb"/ByteRange\s*\[\s*(\d+)\s+(\d+)\s+(\d+)\s+(\d+)\s*\]", pdf):
        a, b, c, e = map(int, m.groups())
        gap = pdf[b:c]
        if not (gap.startswith(b"<") and gap.endswith(b">")):
            continue
        der = der_prefix(bytes.fromhex(gap[1:-1].decode()))
        out.append((pdf[a:a + b] + pdf[c:c + e], der, (a, b, c, e)))
    return out


def pdfsig(f, pw=None):
    r = subprocess.run(["pdfsig"] + (["-upw", pw] if pw else []) + [str(f)], capture_output=True, text=True)
    return r.stdout + r.stderr


def ours(exe, f, anchor=None, pw=None):
    """our verify: [(field, kind, status, time stamp)] (its columns escaped: unescape; the time
    stamp "-", its time, or its time and " (untrusted)"); an exit code other than 0 (2: the
    search for the signature fields stopped early, a partial report) is one row whose status
    says so, with what it printed: no check that wants a status takes it"""
    r = run(exe, "--verify", f, *(["--anchor", anchor] if anchor else []), *(["--password", pw] if pw else []))
    if r.returncode != 0:
        return [("-", "-", f"exit {r.returncode}: {(r.stdout + r.stderr).strip()[-300:]}", "-")]
    rows = []
    for line in r.stdout.split("\n"):
        parts = [unescape(x) for x in line.split("\t")]
        if len(parts) >= 7:
            rows.append((parts[0], parts[1], parts[3], parts[6]))
    return rows


def external_signed(d, tag, sign):
    """a form with an empty-looking signature placeholder signed by `sign(tbs) -> DER` (another
    program), adbe.pkcs7.detached or ETSI.CAdES.detached as `sign` says"""
    hexlen = 16384
    p, root = form_doc([(b"/FT /Tx /T (name) /Rect [10 60 140 80] /MK << /BC [0 0 0] >>",)], page_h=100)
    der_probe, sub = sign(b"probe")
    sigv = p.add(b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /" + sub + b" /ByteRange [0000000000 0000000000 0000000000 0000000000] /Contents <" + b"0" * hexlen + b"> /M (D:20261130120000Z) >>")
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
    der, _ = sign(bytes(data[:c0]) + bytes(data[c1:]))
    if der is None:
        return None
    h = der.hex().encode()
    data[c0 + 1:c0 + 1 + len(h)] = h
    f = d / f"external_{tag}.pdf"
    f.write_bytes(bytes(data))
    return f


def cases(a, d, check, chosen, q):
    """the signature cases (see the head); q: pdf_sign_check's QpdfMore"""
    if not chosen("sign"):
        return
    d = d / "sign"
    d.mkdir(exist_ok=True)
    if not check("sign: openssl makes the test PKI", make_pki(d)):
        return
    ca_der = d / "ca.der"
    # the writer's form, plain and encrypted
    form = d / "form.pdf"
    check("sign: the writer's form", run(a.exe, "--form", form).returncode == 0)
    enc = d / "form_enc.pdf"
    run(a.exe, "--encrypt", enc, "--what", "form", "--cipher", "aes256", "--user", "u", "--owner", "o")
    p12s = p12_files(d)
    # every PKCS #12 file signs, but the legacy one, which says what to do, and the one without a
    # MAC (its certificates unprotected)
    for name, (f, good) in p12s.items():
        out = d / f"signed_{name.replace(' ', '_')}.pdf"
        r = run(a.exe, "--sign", form, "--out", out, "--p12", f, "--p12-password", "geheim", "--field", "sig")
        if not good:
            why = "without a MAC" if name.endswith("nomac") else "legacy"
            check(f"sign {name}: refused with what to do", r.returncode != 0 and why in r.stdout, r.stdout)
            continue
        if not check(f"sign {name}: signed", r.returncode == 0, r.stdout):
            continue
        s = pdfsig(out)
        check(f"sign {name}: pdfsig finds it valid", "Signature is Valid" in s, s[-300:])
        check(f"sign {name}: pdfsig: the whole file signed", "Total document signed" in s and "Not total document signed" not in s, s[-300:])
        rows = ours(a.exe, out, ca_der)
        check(f"sign {name}: our verify: valid with the CA", rows and rows[0][2] == "valid", str(rows))
        rows = ours(a.exe, out)
        check(f"sign {name}: our verify: unknown without", rows and rows[0][2].startswith("unknown"), str(rows))
        # openssl checks the CMS over the byte ranges
        sigs = signatures_of(out.read_bytes())
        if check(f"sign {name}: one signature in the file", len(sigs) == 1):
            content, der, _ = sigs[0]
            (d / "content.bin").write_bytes(content)
            (d / "cms.der").write_bytes(der)
            ok, msg = openssl(d, "cms", "-verify", "-binary", "-inform", "DER", "-in", "cms.der", "-content", "content.bin", "-CAfile", "ca.pem", "-purpose", "any", "-out", "/dev/null")
            check(f"sign {name}: openssl cms -verify", ok and "Verification successful" in msg, msg[-300:])
    p12 = d / "p12_default.p12"
    # the options: PKCS #7, certified, visible, time-stamped, encrypted
    variants = (("pkcs7", ["--format", "pkcs7"], form, None, "adbe.pkcs7.detached"), ("certified", ["--certify", "2"], form, None, "ETSI.CAdES.detached"),
                ("visible", ["--visible", "--field", "Neu"], form, None, "ETSI.CAdES.detached"), ("tsa", ["--tsa-p12", d / "p12_tsa.p12"], form, None, "ETSI.CAdES.detached"),
                ("encrypted", ["--password", "u"], enc, "u", "ETSI.CAdES.detached"))
    for name, extra, src, pw, sub in variants:
        out = d / f"variant_{name}.pdf"
        args = ["--sign", src, "--out", out, "--p12", p12, "--p12-password", "geheim"] + (["--field", "sig"] if "--field" not in extra else []) + list(extra)
        r = run(a.exe, *args)
        if not check(f"sign {name}: signed", r.returncode == 0, r.stdout):
            continue
        s = pdfsig(out, pw)
        check(f"sign {name}: pdfsig finds it valid", "Signature is Valid" in s, s[-300:])
        check(f"sign {name}: pdfsig: {sub}", sub in s, s[-300:])
        rows = ours(a.exe, out, ca_der, pw)
        check(f"sign {name}: our verify: valid", rows and rows[0][2] == "valid", str(rows))
        if name == "tsa":
            # one signature, its time stamp a time and trusted (not "-", not "(untrusted)")
            rows = ours(a.exe, out, ca_der)
            check("sign tsa: our verify sees the time stamp, trusted", len(rows) == 1 and rows[0][3].isdigit(), str(rows))
        if pw:
            good, msgs = q.check(out, pw)
            check(f"sign {name}: qpdf finds no errors", good, "; ".join(msgs[:3]))
    # our TSA answers openssl's request; openssl checks the answer
    (d / "data.bin").write_bytes(b"pdf_sign_check time stamp\n" * 10)
    ok, msg = openssl(d, "ts", "-query", "-data", "data.bin", "-sha256", "-cert", "-out", "req.tsq")
    if check("sign: openssl ts -query", ok, msg):
        r = run(a.exe, "--ts-reply", d / "req.tsq", "--out", d / "resp.tsr", "--tsa-p12", d / "p12_tsa.p12", "--p12-password", "geheim")
        if check("sign: our TSA answers", r.returncode == 0, r.stdout):
            ok, msg = openssl(d, "ts", "-verify", "-queryfile", "req.tsq", "-in", "resp.tsr", "-CAfile", "ca.pem")
            check("sign: openssl ts -verify our answer", ok and "Verification: OK" in msg, msg[-300:])
    # our PKCS #12 files: openssl and cryptography read them
    mine = d / "mine.p12"
    if check("sign: --p12-make", run(a.exe, "--p12-make", mine, "--password", "pässwört").returncode == 0):
        ok, msg = openssl(d, "pkcs12", "-in", mine, "-info", "-noout", "-passin", "pass:pässwört")
        check("sign: openssl reads our PKCS #12", ok, msg[-300:])
        if cx509:
            try:
                k, c, _ = pkcs12.load_key_and_certificates(mine.read_bytes(), "pässwört".encode())
                check("sign: cryptography reads our PKCS #12", k is not None and c is not None)
            except ValueError as e:
                check("sign: cryptography reads our PKCS #12", False, str(e))
    # signed by others, checked by us
    def by_openssl(cades):
        def s(tbs):
            sub = b"ETSI.CAdES.detached" if cades else b"adbe.pkcs7.detached"
            (d / "tbs.bin").write_bytes(tbs)
            ok, _ = openssl(d, "cms", "-sign", "-binary", "-in", "tbs.bin", "-signer", "ec.pem", "-inkey", "ec.key", "-certfile", "ca.pem", "-outform", "DER", "-out", "ext.der", "-md", "sha256", "-nosmimecap", *(["-cades"] if cades else []))
            return ((d / "ext.der").read_bytes() if ok else None), sub
        return s

    def by_cryptography(rsa):
        def s(tbs):
            name = "rsa" if rsa else "ec"
            key = serialization.load_pem_private_key((d / f"{name}.key").read_bytes(), None)
            cert = cx509.load_pem_x509_certificate((d / f"{name}.pem").read_bytes())
            ca = cx509.load_pem_x509_certificate((d / "ca.pem").read_bytes())
            der = pkcs7.PKCS7SignatureBuilder().set_data(tbs).add_signer(cert, key, hashes.SHA256()).add_certificate(ca).sign(serialization.Encoding.DER, [pkcs7.PKCS7Options.DetachedSignature, pkcs7.PKCS7Options.Binary, pkcs7.PKCS7Options.NoCapabilities])
            return der, b"adbe.pkcs7.detached"
        return s

    makers = [("openssl", by_openssl(False)), ("openssl -cades", by_openssl(True))]
    if cx509:
        makers += [("cryptography ec", by_cryptography(False)), ("cryptography rsa", by_cryptography(True))]
    for name, maker in makers:
        f = external_signed(d, name.replace(" ", "_").replace("-", ""), maker)
        if not check(f"signed by {name}: made", f is not None):
            continue
        check(f"signed by {name}: pdfsig finds it valid", "Signature is Valid" in pdfsig(f))
        rows = ours(a.exe, f, ca_der)
        check(f"signed by {name}: our verify: valid", rows and rows[0][2] == "valid", str(rows))
        bad = bytearray(f.read_bytes())
        i = bad.index(b"/MediaBox")
        bad[i + 2] ^= 1
        g = d / f"external_bad_{name.replace(' ', '_').replace('-', '')}.pdf"
        g.write_bytes(bytes(bad))
        rows = ours(a.exe, g, ca_der)
        check(f"signed by {name}, a byte changed: our verify: invalid", rows and rows[0][2].startswith("invalid"), str(rows))
        check(f"signed by {name}, a byte changed: pdfsig: not valid", "Signature is Valid" not in pdfsig(g))

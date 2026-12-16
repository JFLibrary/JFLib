#!/usr/bin/env python3
"""cms_fixtures.py -- the fixtures of coretest's group cms (apps/coretest/tests/cms), made by
OpenSSL: what x509::cms and x509::pkcs12 must read as other programs write it

  python tools/cms_fixtures.py [--out apps/coretest/tests/cms]

Made (with `openssl` 3.4 or later on the PATH; the keys are test keys, valid for 100 years):

  ca.der, ec.der, rsa.der, tsa.der     a CA (P-256), a signer of each key (EKU documentSigning,
                                       keyUsage digitalSignature + nonRepudiation) and a TSA
                                       (EKU timeStamping, critical)
  data.bin                             the content signed
  cms_ec.p7s, cms_rsa.p7s              openssl cms -sign -binary -md sha256 (DER, detached)
  cms_cades.p7s                        the same with -cades (signingCertificateV2)
  cms_ber.p7s                          -stream: BER with indefinite lengths
  ts_req.tsq, ts_resp.tsr              openssl ts -query (SHA-256 of data.bin, a nonce, -cert)
                                       and the TSA's -reply
No private key is written (the repository keeps them out, .gitignore); PKCS #12 files of
OpenSSL are made and read by tools/pdf_sign_check.py.  Running it again makes new keys; the
group checks what the files are, not their bytes.
"""
import argparse
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def run(*args, cwd):
    r = subprocess.run(["openssl", *map(str, args)], capture_output=True, text=True, cwd=cwd)
    if r.returncode:
        sys.exit(f"cms_fixtures: openssl {' '.join(map(str, args))}: {r.stderr.strip()[:400]}")


def indefinite(b):
    """whether DER-looking bytes begin with an element of indefinite length (BER)"""
    return len(b) > 1 and b[1] == 0x80


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(ROOT / "apps/coretest/tests/cms"))
    a = ap.parse_args()
    if not shutil.which("openssl"):
        sys.exit("cms_fixtures: openssl is not installed")
    # absolute: openssl runs in the temporary directory
    out = Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="cms_fixtures_") as tmp:
        d = Path(tmp)
        days = "36500"
        (d / "ca.cnf").write_text("[req]\ndistinguished_name=dn\n[dn]\n[v3]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\nsubjectKeyIdentifier=hash\n")
        (d / "leaf.cnf").write_text("[doc]\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,nonRepudiation\nextendedKeyUsage=1.3.6.1.5.5.7.3.36\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n"
                                    "[tsa]\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,timeStamping\nsubjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid\n")
        run("req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-subj", "/CN=JFLib CMS Test CA/O=JFLib", "-days", days,
            "-keyout", "ca.key", "-out", "ca.pem", "-config", "ca.cnf", "-extensions", "v3", cwd=d)
        for name, newkey in (("ec", ["ec", "-pkeyopt", "ec_paramgen_curve:P-256"]), ("rsa", ["rsa:2048"]), ("tsa", ["ec", "-pkeyopt", "ec_paramgen_curve:P-256"])):
            run("req", "-newkey", *newkey, "-nodes", "-subj", f"/CN=JFLib CMS Test {name}/O=JFLib", "-keyout", f"{name}.key", "-out", f"{name}.csr", cwd=d)
            run("x509", "-req", "-in", f"{name}.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial", "-days", days, "-out", f"{name}.pem",
                "-extfile", "leaf.cnf", "-extensions", "tsa" if name == "tsa" else "doc", cwd=d)
        for name in ("ca", "ec", "rsa", "tsa"):
            run("x509", "-in", f"{name}.pem", "-outform", "DER", "-out", out / f"{name}.der", cwd=d)
        data = d / "data.bin"
        data.write_bytes(b"JFLib CMS fixture: the content that is signed.\n" * 20)
        shutil.copy(data, out / "data.bin")
        common = ["-binary", "-in", "data.bin", "-outform", "DER", "-md", "sha256", "-nosmimecap"]
        run("cms", "-sign", *common, "-signer", "ec.pem", "-inkey", "ec.key", "-out", out / "cms_ec.p7s", cwd=d)
        run("cms", "-sign", *common, "-signer", "rsa.pem", "-inkey", "rsa.key", "-out", out / "cms_rsa.p7s", cwd=d)
        run("cms", "-sign", *common, "-cades", "-signer", "ec.pem", "-inkey", "ec.key", "-out", out / "cms_cades.p7s", cwd=d)
        # BER of indefinite length: OpenSSL writes it with -stream (some versions only with the
        # content attached, -nodetach); the check keeps a fixture that is DER from passing for BER
        ber = out / "cms_ber.p7s"
        run("cms", "-sign", *common, "-stream", "-signer", "ec.pem", "-inkey", "ec.key", "-out", ber, cwd=d)
        if not indefinite(ber.read_bytes()):
            run("cms", "-sign", *common, "-stream", "-nodetach", "-signer", "ec.pem", "-inkey", "ec.key", "-out", ber, cwd=d)
        if not indefinite(ber.read_bytes()):
            sys.exit("cms_fixtures: openssl wrote no BER of indefinite length for cms_ber.p7s")
        # a time stamp of data.bin
        (d / "tsa.cnf").write_text(
            "[tsa]\ndefault_tsa=tsa1\n[tsa1]\ndir=.\nserial=./tsaserial\nsigner_cert=./tsa.pem\nsigner_key=./tsa.key\ncerts=./ca.pem\n"
            "signer_digest=sha256\ndefault_policy=1.3.6.1.4.1.99999.1\ndigests=sha256,sha384,sha512\naccuracy=secs:1\nordering=no\ntsa_name=no\n"
            "ess_cert_id_chain=no\ness_cert_id_alg=sha256\n")
        (d / "tsaserial").write_text("01\n")
        run("ts", "-query", "-data", "data.bin", "-sha256", "-cert", "-out", out / "ts_req.tsq", cwd=d)
        run("ts", "-reply", "-config", "tsa.cnf", "-queryfile", out / "ts_req.tsq", "-out", out / "ts_resp.tsr", cwd=d)
    print(f"cms_fixtures: written to {out}")


if __name__ == "__main__":
    main()

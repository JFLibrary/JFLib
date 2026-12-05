#!/usr/bin/env python3
# make_bp_symbols.py -- (JD36) writes the masters and stencil.txt of the symbol stencils of the business
# process category: workflow diagram (SH-034, stencils/workflow_diagram), ITIL (SH-038, stencils/itil) and
# compliance (SH-039, stencils/compliance), from the table <folder>/symbols.txt of each.  Deterministic; run
# it after a change there and commit what it writes (a folder name as argument: only that folder):
#
#     python apps/JFDiagrammer/stencils/make_bp_symbols.py [workflow_diagram|itil|compliance]
#
# Each master is a symbol in the style of the shared symbols (symbols/README.md: grid 64 x 48, ink outline,
# light body, one tint per stencil) like the workflow symbols of JD27, with size, text block and connection
# points from workflow_common/icon.inc.  Own drawings in the NetLab style; nothing drawn after Visio.
#
# symbols.txt: `#` comment lines; per master a block
#     [file] NameU
#     copy: ../<folder>/<file>                 a master of another stencil, copied with its NameU (a shared
#                                              master, JD26); nothing else in the block
#     svg: ../<folder>/<name>.svg              (optional) a drawing of another stencil; in another tint it is
#                                              written here as <file>.svg in this stencil's tint
#     name: de | en | es | it | fr
#     prompt: de | en | es | it | fr
#     keywords: de | en | es | it | fr          (each language: words separated by commas)
# Without svg: the drawing is <file>.svg in the folder (drawn by hand).  Errors name the file and line.

import os
import re
import sys

import bp_common as bp
import plans_common as pc
from bp_common import T

HERE = bp.HERE
GEN = "make_bp_symbols.py"

STENCILS = {
    "workflow_diagram": dict(
        nameu="Workflow Diagram Shapes", sh="SH-034", tint="#4F7396",
        name=T("Arbeitsflussdiagramm-Shapes", "Workflow diagram shapes", "Formas de diagrama de flujo de trabajo",
               "Forme per diagrammi del flusso di lavoro", "Formes de diagramme de flux de travail"),
        comment="Arbeitsflussdiagramm-Shapes (SH-034, JD36): Abteilungen, Personen und Stellen als kleine Symbole; die Abteilungen\n"
                "als Kopien aus den Abteilungen (SH-009), neue Symbole im selben Stil, dazu Verbinder und Seitenverweise."),
    "itil": dict(
        nameu="ITIL Shapes", sh="SH-038", tint="#6A6390",
        name=T("ITIL-Shapes", "ITIL shapes", "Formas de ITIL", "Forme ITIL", "Formes ITIL"),
        comment="ITIL-Shapes (SH-038, JD36): Bausteine für Abläufe des IT-Service-Managements, eigene Symbole in Violett."),
    "compliance": dict(
        nameu="Compliance Shapes", sh="SH-039", tint="#A65A4A",
        name=T("Compliance-Shapes", "Compliance shapes", "Formas de cumplimiento", "Forme di conformità", "Formes de conformité"),
        comment="Compliance-Shapes (SH-039, JD36, in Visio „Kompatibilitäts-Shapes“): Risiken, Kontrollen und Rollen für\n"
                "Kontrollprozesse, eigene Symbole in Ziegelrot."),
}


class Fail(Exception):
    pass


def five(path, n, key, value):
    parts = [p.strip() for p in value.split("|")]
    if len(parts) != 5 or not all(parts):
        raise Fail(f"{path}:{n}: {key}: fünf Einträge erwartet (de | en | es | it | fr)")
    return dict(zip(bp.LANGS, parts))


def read(folder):
    """the entries of a folder: dicts with file, nameu, copy, svg, name, prompt, keywords"""
    path = os.path.join(HERE, folder, "symbols.txt")
    out, cur = [], None
    for n, raw in enumerate(open(path, encoding="utf-8").read().splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            if "]" not in line:
                raise Fail(f"{path}:{n}: erwartet [datei] NameU")
            file, nameu = line[1:line.index("]")].strip(), line[line.index("]") + 1:].strip()
            if not file or not nameu or not all(c.isalnum() or c == "_" for c in file):
                raise Fail(f"{path}:{n}: erwartet [datei] NameU (datei aus Buchstaben, Ziffern und _)")
            if any(x["file"] == file or x["nameu"] == nameu for x in out):
                raise Fail(f"{path}:{n}: {file} / {nameu} doppelt")
            cur = dict(file=file, nameu=nameu, line=n)
            out.append(cur)
            continue
        key, _, value = line.partition(":")
        key, value = key.strip(), value.strip()
        if cur is None or key not in ("copy", "svg", "name", "prompt", "keywords"):
            raise Fail(f"{path}:{n}: unbekannte Zeile")
        cur[key] = value if key in ("copy", "svg") else five(path, n, key, value)
    for x in out:
        if "copy" in x:
            if any(k in x for k in ("svg", "name", "prompt", "keywords")):
                raise Fail(f"{path}:{x['line']}: [{x['file']}]: copy steht allein")
            src = os.path.join(HERE, folder, x["copy"] + ".master")
            if not os.path.exists(src):
                raise Fail(f"{path}:{x['line']}: {x['copy']}.master fehlt")
            first = [l for l in open(src, encoding="utf-8").read().splitlines() if l.startswith("master:")]
            if not first or first[0][7:].strip() != x["nameu"]:
                raise Fail(f"{path}:{x['line']}: {x['copy']} heißt {first[0][7:].strip() if first else '?'}, nicht {x['nameu']}")
        else:
            if not all(k in x for k in ("name", "prompt", "keywords")):
                raise Fail(f"{path}: [{x['file']}]: name, prompt und keywords gehören dazu")
            svg = x.get("svg") or x["file"] + ".svg"
            if not os.path.exists(os.path.join(HERE, folder, svg)):
                raise Fail(f"{path}:{x['line']}: {svg} fehlt")
    return out


TINT = re.compile(r'class="tint"[^>]*?fill="(#[0-9A-Fa-f]{6})"|fill="(#[0-9A-Fa-f]{6})"[^>]*?class="tint"')


def recolour(folder, entry, tint):
    """the svg line of a master: the drawing of another stencil as it is when it has this stencil's tint,
    else a copy in this stencil's tint written as <file>.svg"""
    src = entry["svg"]
    text = open(os.path.join(HERE, folder, src), encoding="utf-8").read()
    found = {a or b for a, b in TINT.findall(text)}
    if not found or found == {tint}:
        return src
    for c in found:
        text = text.replace(c, tint)
    text = re.sub(r"(<title>.*?</title>)", lambda m: m.group(1) + f"\n  <desc>Erzeugt von stencils/{GEN} ({pc.TAG}) aus {src} "
                  f"im Farbton {tint} -- nicht von Hand ändern.</desc>", text, count=1)
    with open(os.path.join(HERE, folder, entry["file"] + ".svg"), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    return entry["file"] + ".svg"


class Symbol:
    def __init__(self, folder, st, e):
        self.file = e["file"]
        self.folder, self.st, self.e = folder, st, e

    def render(self, gen):
        e, st = self.e, self.st
        svg = recolour(self.folder, e, st["tint"]) if "svg" in e else e["file"] + ".svg"
        out = f"# Erzeugt von stencils/{gen} ({pc.TAG}) -- nicht von Hand ändern.\n"
        out += f"# {e['name']['de']} ({st['sh']}, {pc.TAG}): eigene Grafik im Stil des Symbolsatzes ({svg})\n"
        out += f"master: {e['nameu']}\n"
        for key, table in (("name", e["name"]), ("prompt", e["prompt"]), ("keywords", e["keywords"]), ("text", e["name"])):
            out += "".join(f"{key}.{l}: {table[l]}\n" for l in bp.LANGS)
        out += f"line_style: Connector\nsvg: {svg}\ninclude: ../workflow_common/icon.inc\n"
        return out


def write(folder):
    st = STENCILS[folder]
    rows = read(folder)
    masters = []
    for e in rows:
        if "copy" in e:
            src_folder, src_file = e["copy"].removeprefix("../").split("/", 1)
            masters.append(bp.Copy(src_folder, src_file, dest=e["file"]))
        else:
            masters.append(Symbol(folder, st, e))
    head = dict(stencil=st["nameu"], file=folder, category="business", name=st["name"], comment=st["comment"])
    bp.write(folder, GEN, head, masters)


def main():
    folders = sys.argv[1:] or list(STENCILS)
    try:
        for f in folders:
            if f not in STENCILS:
                raise Fail(f"{f}: kein Ordner von {GEN} ({', '.join(STENCILS)})")
            write(f)
    except Fail as e:
        print(f"{GEN}: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()

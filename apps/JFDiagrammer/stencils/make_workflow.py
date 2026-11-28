#!/usr/bin/env python3
# make_workflow.py -- (JD27) writes the masters and stencil.txt of the workflow stencils
# departments (SH-009), workflow_objects (SH-023) and workflow_steps (SH-025) from the table
# <folder>/symbols.txt of each.  Deterministic; run it after a change there and commit what it
# writes (a folder name as argument: only that folder):
#
#     python apps/JFDiagrammer/stencils/make_workflow.py [departments|workflow_objects|workflow_steps]
#
# Each master is a symbol in the style of the shared network symbols (symbols/README.md: grid
# 64 x 48, ink outline, light body, a tint of its own per stencil) drawn in <folder>/<file>.svg by
# hand, with size, text block and connection points from workflow_common/icon.inc.  The master
# shows its name below the symbol in the text of the connector list (line style Connector:
# JFDiagrammer picks the list by its name, Visio by QuickStyleType 3 in icon.inc).  Tints:
# departments #4F7396, workflow_objects #3E8A86, workflow_steps #A0703C.  Do not edit the .master
# files and stencil.txt of these folders by hand.
#
# symbols.txt: `#` comment lines; per symbol a block
#     [file] NameU
#     name: de | en | es | it | fr
#     prompt: de | en | es | it | fr
#     keywords: de | en | es | it | fr        (each language: words separated by commas)
# in the order of the stencil.  Errors name the file and line.

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_workflow.py (JD27) -- nicht von Hand ändern.\n"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


STENCILS = {
    "departments": dict(
        nameu="Departments", sh="SH-009", category="flowchart",
        name=T("Abteilungen", "Departments", "Departamentos", "Reparti", "Services"),
        comment="Abteilungen (SH-009, JD27): Symbole für Unternehmensbereiche, eigene Grafik im Stil des Symbolsatzes."),
    "workflow_objects": dict(
        nameu="Workflow Objects", sh="SH-023", category="flowchart",
        name=T("Arbeitsfluss-Objekte", "Workflow objects", "Objetos de flujo de trabajo", "Oggetti del flusso di lavoro", "Objets de flux de travail"),
        comment="Arbeitsfluss-Objekte (SH-023, JD27): Personen, Dokumente und Dinge in Abläufen, eigene Grafik im Stil des Symbolsatzes."),
    "workflow_steps": dict(
        nameu="Workflow Steps", sh="SH-025", category="flowchart",
        name=T("Arbeitsfluss-Schritte", "Workflow steps", "Pasos de flujo de trabajo", "Passi del flusso di lavoro", "Étapes de flux de travail"),
        comment="Arbeitsfluss-Schritte (SH-025, JD27): Tätigkeiten und Ereignisse eines Ablaufs, eigene Grafik im Stil des Symbolsatzes."),
}


class Fail(Exception):
    pass


def five(path, n, key, value):
    parts = [p.strip() for p in value.split("|")]
    if len(parts) != 5 or not all(parts):
        raise Fail(f"{path}:{n}: {key}: fünf Einträge erwartet (de | en | es | it | fr)")
    return dict(zip(LANGS, parts))


def read(folder):
    """the symbols of a folder: [(file, NameU, names, prompts, keywords)]"""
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
            if not os.path.exists(os.path.join(HERE, folder, file + ".svg")):
                raise Fail(f"{path}:{n}: {file}.svg fehlt")
            if any(x[0] == file or x[1] == nameu for x in out):
                raise Fail(f"{path}:{n}: {file} / {nameu} doppelt")
            cur = [file, nameu, None, None, None]
            out.append(cur)
            continue
        key, _, value = line.partition(":")
        key = key.strip()
        if cur is None or key not in ("name", "prompt", "keywords"):
            raise Fail(f"{path}:{n}: unbekannte Zeile")
        cur[2 + ("name", "prompt", "keywords").index(key)] = five(path, n, key, value)
    for x in out:
        if None in x:
            raise Fail(f"{path}: [{x[0]}]: name, prompt und keywords gehören dazu")
    return out


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def write(folder):
    st = STENCILS[folder]
    rows = read(folder)
    for file, nameu, name, prompt, keywords in rows:
        out = GEN + f"# {name['de']} ({st['sh']}, JD27): eigene Grafik im Stil des Symbolsatzes ({file}.svg)\n"
        out += f"master: {nameu}\n" + tr(name, "name") + tr(prompt, "prompt") + tr(keywords, "keywords") + tr(name, "text")
        out += f"line_style: Connector\nsvg: {file}.svg\ninclude: ../workflow_common/icon.inc\n"
        with open(os.path.join(HERE, folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(out)
    out = GEN + f"# {st['comment']}\n"
    out += f"stencil: {st['nameu']}\nfile: {folder}\n" + tr(st["name"], "name")
    out += f"category: {st['category']}\nmasters: {', '.join(r[0] for r in rows)}\n"
    with open(os.path.join(HERE, folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)
    # masters of earlier runs that the table no longer has
    for name in os.listdir(os.path.join(HERE, folder)):
        if name.endswith(".master") and name[:-7] not in [r[0] for r in rows]:
            os.remove(os.path.join(HERE, folder, name))
    print(f"{folder}: {len(rows)}")


def main():
    folders = sys.argv[1:] or list(STENCILS)
    try:
        for f in folders:
            if f not in STENCILS:
                raise Fail(f"{f}: kein Ordner von make_workflow.py ({', '.join(STENCILS)})")
            write(f)
    except Fail as e:
        print(f"make_workflow.py: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()

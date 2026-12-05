#!/usr/bin/env python3
# make_3d.py -- (JD37) writes the masters and stencil.txt of the 3-D symbol stencils from the table
# <folder>/symbols3d.txt of each.  Deterministic; run it after a change there and commit what it
# writes (folder names as arguments: only those):
#
#     python apps/JFDiagrammer/stencils/make_3d.py [folder ...]
#
# A 3-D symbol is a master drawn from an SVG in the oblique view of symbols/draw3d.py; the colours of
# the drawing become tones of the shape's fill (icon3d_common/tones.inc, [SvgColors]).  Where a 2-D
# master stands for the same thing, the 3-D one takes over its names, QuickInfo, keywords, text,
# includes and sections (`from:`): the same shape data, so the same reports and legends count it.
# Its NameU gets " 3-D" (a drawing may hold both without "Router.12").
#
# symbols3d.txt: `#` comment lines; per master a block
#     [file] NameU                       file.master; NameU unique in the stencil
#     from: folder/file                  the 2-D master to take texts, includes and sections from
#     svg: name                          the drawing: ../../symbols/network3d/name.svg for network
#                                        stencils, name.svg in the folder for the others
#     color: 100 .. 106                  QuickStyleFillColor: the variant colour the tones come from
#     name: de | en | es | it | fr       (without from:) the names, also the text under the symbol
#     prompt: de | en | es | it | fr     (without from:)
#     keywords: de | en | es | it | fr   (without from:)
#     include: a.inc, b.inc              (without from:) more includes (net_common/...), beside the
#                                        symbol frame of the stencil
#     copy: folder/file                  instead of all that: the master copied as it is (the
#                                        dynamic connector, Ethernet ...)
# Errors name the file and line.

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_3d.py (JD37) -- nicht von Hand ändern.\n"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# kind: "network" (symbols/network3d, frame net_common/symbol.inc) or "workflow" (svg in the folder,
# frame workflow_common/icon.inc)
STENCILS = {
    "net_symbols_3d": dict(nameu="Network Symbols 3-D", sh="SH-157", kind="network", quick=4,
                           name=T("Netzwerksymbole 3D", "Network symbols 3-D", "Símbolos de red 3D", "Simboli di rete 3D", "Symboles réseau 3D")),
    "net_peripherals_3d": dict(nameu="Network and Peripherals 3-D", sh="SH-152", kind="network", quick=4,
                               name=T("Netzwerk und Peripheriegeräte 3D", "Network and peripherals 3-D", "Red y periféricos 3D", "Rete e periferiche 3D", "Réseau et périphériques 3D")),
    "net_computers_3d": dict(nameu="Computers and Monitors 3-D", sh="SH-141", kind="network", quick=4,
                             name=T("Computer und Monitore 3D", "Computers and monitors 3-D", "Equipos y monitores 3D", "Computer e monitor 3D", "Ordinateurs et moniteurs 3D")),
    "net_detailed_3d": dict(nameu="Detailed Network Diagram 3-D", sh="SH-143", kind="network", quick=4,
                            name=T("Detailliertes Netzwerkdiagramm 3D", "Detailed network diagram 3-D", "Diagrama de red detallado 3D", "Diagramma di rete dettagliato 3D", "Diagramme réseau détaillé 3D")),
    "net_locations_3d": dict(nameu="Network Locations 3-D", sh="SH-154", kind="network", quick=4,
                             name=T("Netzwerkstandorte 3D", "Network locations 3-D", "Ubicaciones de red 3D", "Sedi di rete 3D", "Sites réseau 3D")),
    "net_servers_3d": dict(nameu="Servers 3-D", sh="SH-159", kind="network", quick=4,
                           name=T("Server 3D", "Servers 3-D", "Servidores 3D", "Server 3D", "Serveurs 3D")),
    "rack_servers_3d": dict(nameu="Rack Mounted Servers 3-D", sh="SH-148", kind="network", quick=4,
                            name=T("Gestellmontierte Server 3D", "Rack-mounted servers 3-D", "Servidores en bastidor 3D", "Server in rack 3D", "Serveurs en baie 3D")),
    "departments_3d": dict(nameu="Departments 3-D", sh="SH-010", kind="workflow", quick=4,
                           name=T("Abteilungen 3D", "Departments 3-D", "Departamentos 3D", "Reparti 3D", "Services 3D")),
    "workflow_objects_3d": dict(nameu="Workflow Objects 3-D", sh="SH-024", kind="workflow", quick=4,
                                name=T("Arbeitsfluss-Objekte 3D", "Workflow objects 3-D", "Objetos de flujo de trabajo 3D", "Oggetti del flusso di lavoro 3D", "Objets de flux de travail 3D")),
    "workflow_steps_3d": dict(nameu="Workflow Steps 3-D", sh="SH-026", kind="workflow", quick=4,
                              name=T("Arbeitsfluss-Schritte 3D", "Workflow steps 3-D", "Pasos de flujo de trabajo 3D", "Passi del flusso di lavoro 3D", "Étapes de flux de travail 3D")),
}

TONES = "../icon3d_common/tones.inc"
FRAME = {"network": "../net_common/symbol.inc", "workflow": "../workflow_common/icon.inc"}


class Fail(Exception):
    pass


def five(path, n, key, value):
    parts = [p.strip() for p in value.split("|")]
    if len(parts) != 5 or not all(parts):
        raise Fail(f"{path}:{n}: {key}: fünf Einträge erwartet (de | en | es | it | fr)")
    return dict(zip(LANGS, parts))


def read(folder):
    """the entries of a folder: [dict(file, nameu, line, keys...)]"""
    path = os.path.join(HERE, folder, "symbols3d.txt")
    out, cur = [], None
    for n, raw in enumerate(open(path, encoding="utf-8").read().splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            m = re.match(r"^\[([a-z0-9_]+)\]\s*(.+)$", line)
            if not m:
                raise Fail(f"{path}:{n}: erwartet [datei] NameU (datei aus Kleinbuchstaben, Ziffern und _)")
            if any(x["file"] == m.group(1) or x["nameu"] == m.group(2).strip() for x in out):
                raise Fail(f"{path}:{n}: {m.group(1)} / {m.group(2)} doppelt")
            cur = dict(file=m.group(1), nameu=m.group(2).strip(), line=n)
            out.append(cur)
            continue
        key, _, value = line.partition(":")
        key, value = key.strip(), value.strip()
        if cur is None or key not in ("from", "svg", "color", "name", "prompt", "keywords", "include", "copy"):
            raise Fail(f"{path}:{n}: unbekannte Zeile")
        if key in cur:
            raise Fail(f"{path}:{n}: {key} doppelt")
        cur[key] = five(path, n, key, value) if key in ("name", "prompt", "keywords") else value
    for x in out:
        at = f"{path}:{x['line']}"
        if "copy" in x:
            continue
        if "svg" not in x or "color" not in x:
            raise Fail(f"{at}: [{x['file']}]: svg und color gehören dazu")
        if not re.match(r"^10[0-6]$", x["color"]):
            raise Fail(f"{at}: color ist 100 bis 106 (eine Variantenfarbe)")
        if "from" not in x and not all(k in x for k in ("name", "prompt", "keywords")):
            raise Fail(f"{at}: [{x['file']}]: ohne from: gehören name, prompt und keywords dazu")
    return path, out


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def split_master(text):
    """a master file: its header lines (key, value) without comments, and the rest from the first
    section on"""
    lines = text.splitlines()
    head, k = [], 0
    while k < len(lines):
        s = lines[k].strip()
        if s.startswith("["):
            break
        if s and not s.startswith("#"):
            key, _, value = s.partition(":")
            head.append((key.strip(), value.strip()))
        k += 1
    return head, "\n".join(lines[k:]).rstrip() + "\n" if k < len(lines) else ""


def with_color(sections, color):
    """the sections with QuickStyleFillColor in [Shape] (a [Shape] of their own when they have none)"""
    if re.search(r"^\[Shape\]\s*$", sections, re.M):
        return re.sub(r"^\[Shape\]\s*$", f"[Shape]\nQuickStyleFillColor = {color}", sections, count=1, flags=re.M)
    return f"[Shape]\nQuickStyleFillColor = {color}\n\n" + sections


def master_text(folder, st, x, path):
    at = f"{path}:{x['line']}"
    if "copy" in x:
        src = os.path.join(HERE, x["copy"] + ".master")
        if not os.path.exists(src):
            raise Fail(f"{at}: {x['copy']}.master fehlt")
        text = open(src, encoding="utf-8").read()
        head, _ = split_master(text)
        if dict(head).get("master") != x["nameu"]:
            raise Fail(f"{at}: copy: {x['copy']} heißt {dict(head).get('master')}, nicht {x['nameu']}")
        return GEN + f"# Kopie von {x['copy']}.master ({st['sh']}, JD37)\n" + text
    if st["kind"] == "network":
        svg = f"../../symbols/network3d/{x['svg']}.svg"
        if not os.path.exists(os.path.join(HERE, folder, svg)):
            raise Fail(f"{at}: {svg} fehlt")
    else:
        svg = f"{x['svg']}.svg"
        if not os.path.exists(os.path.join(HERE, folder, svg)):
            raise Fail(f"{at}: {folder}/{svg} fehlt")
    includes = [FRAME[st["kind"]]]
    sections = ""
    if "from" in x:
        src = os.path.join(HERE, x["from"] + ".master")
        if not os.path.exists(src):
            raise Fail(f"{at}: {x['from']}.master fehlt")
        head, sections = split_master(open(src, encoding="utf-8").read())
        h = {}
        for k, v in head:
            h.setdefault(k, v)
        names = {l: h.get(f"name.{l}", "") for l in LANGS}
        prompts = {l: h.get(f"prompt.{l}", "") for l in LANGS}
        keywords = {l: h.get(f"keywords.{l}", "") for l in LANGS}
        # the text under the symbol as the 2-D master has it (network symbols have none)
        texts = {l: h[f"text.{l}"] for l in LANGS} if all(f"text.{l}" in h for l in LANGS) else None
        if not all(names.values()) or not all(prompts.values()):
            raise Fail(f"{at}: {x['from']}: Namen oder QuickInfos fehlen")
        for inc in (h.get("include") or "").split(","):
            inc = inc.strip()
            if inc and inc not in includes:
                includes.append(inc)
        comment = f"{names['de']} 3D ({st['sh']}, JD37): Daten und Texte wie {x['from']}, Grafik {svg}"
    else:
        names, prompts, keywords = x["name"], x["prompt"], x["keywords"]
        texts = names if st["kind"] == "workflow" else None
        for inc in (x.get("include") or "").split(","):
            inc = inc.strip()
            if inc:
                includes.append(inc)
        comment = f"{names['de']} 3D ({st['sh']}, JD37): eigene Grafik {svg}"
    includes.append(TONES)
    out = GEN + f"# {comment}\n" + f"master: {x['nameu']}\n" + tr(names, "name") + tr(prompts, "prompt")
    if all(keywords.values()):
        out += tr(keywords, "keywords")
    if texts:
        out += tr(texts, "text")
    out += f"line_style: Connector\nsvg: {svg}\ninclude: {', '.join(includes)}\n\n"
    out += with_color(sections, x["color"])
    return out


def write(folder):
    st = STENCILS[folder]
    path, rows = read(folder)
    for x in rows:
        text = master_text(folder, st, x, path)
        with open(os.path.join(HERE, folder, x["file"] + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    out = GEN + f"# {st['name']['de']} ({st['sh']}, JD37): 3D-Symbole in Tönen der Füllung, Tabelle symbols3d.txt.\n"
    out += f"stencil: {st['nameu']}\nfile: {folder}\n" + tr(st["name"], "name")
    out += f"category: {'network' if st['kind'] == 'network' else 'flowchart'}\nmasters: {', '.join(r['file'] for r in rows)}\nquick: {min(st['quick'], len(rows))}\n"
    with open(os.path.join(HERE, folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)
    for name in os.listdir(os.path.join(HERE, folder)):
        if name.endswith(".master") and name[:-7] not in [r["file"] for r in rows]:
            os.remove(os.path.join(HERE, folder, name))
    print(f"{folder}: {len(rows)}")


def main():
    folders = sys.argv[1:] or [f for f in STENCILS if os.path.exists(os.path.join(HERE, f, "symbols3d.txt"))]
    try:
        for f in folders:
            if f not in STENCILS:
                raise Fail(f"{f}: kein Ordner von make_3d.py ({', '.join(STENCILS)})")
            write(f)
    except Fail as e:
        print(f"make_3d.py: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()

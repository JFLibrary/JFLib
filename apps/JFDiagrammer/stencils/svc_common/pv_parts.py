# pv_parts.py -- (JD44) drawing helpers of the pipe stencils ("Rohre und Ventile", SH-201 to SH-204) for
# make_services.py: hatched ground and ceiling lines of pipe supports and the sentence tail of what sits
# in a pipe.  Not a generator itself.

from make_pid import T, line

LANGS = ("de", "en", "es", "it", "fr")

SIT = T(" Setzt sich in die Leitung, auf die es fällt.", " Sits in the pipe it is dropped on.", " Se inserta en la tubería sobre la que cae.",
        " Si inserisce nella tubazione su cui cade.", " S'insère dans la tuyauterie sur laquelle il tombe.")


def d(de, en, es, it, fr):
    """a QuickInfo with the tail "sits in the pipe it is dropped on" """
    return {l: t + SIT[l] for l, t in zip(LANGS, (de, en, es, it, fr))}


def shared(module, nu, new, file, categories, sheet, visio, words="", **kw):
    """JD38's symbol under a NameU of its own (make_services.share), its comment headed by the sheet and
    Visio's names it covers, Visio's German names (`words`) added to the German keywords"""
    from make_services import share
    c = share(module, nu, new, file=file, categories=categories, **kw)
    c.comment = f"{sheet}, Visio: {visio}.\n" + c.comment
    if words:
        c.keywords = dict(c.keywords)
        c.keywords["de"] = c.keywords["de"] + ", " + words
    return c


def ground(y, x0, x1, show=None, up=False, step=1.5):
    """a line from (x0, y) to (x1, y) hatched below (up=True: above, a ceiling) with short strokes of 1 mm
    at 45 degrees, `step` apart"""
    out = [line((x0, y), (x1, y), show=show)]
    dy = 1.0 if up else -1.0
    x = x0 + 0.5
    while x <= x1 + 1e-9:
        out.append(line((round(x, 4), y), (round(x - 1.0, 4), y + dy), show=show))
        x += step
    return out

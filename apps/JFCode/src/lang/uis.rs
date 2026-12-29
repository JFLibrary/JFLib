// uis -- JFLib's test scripts (docs/guide/12-testing.md): the commands with their syntax and what they do, for
// completion, hover texts, signature help and the check while typing
//
//   COMMANDS / command(word)       the table
//   check(text) -> Vec<Diag>       unknown commands (with the closest one), a missing target, open strings, a
//                                  comment behind a command, `#!args` that is not the first line
//   assist: complete / hover       (assist.rs asks here)

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use ui::i18n::{t, tf};
use ui::*;

use crate::util;

pub struct Cmd {
    pub name: &'static str,
    pub syntax: &'static str,
    /// words the command needs at least
    pub min: usize,
}

const fn c(name: &'static str, syntax: &'static str, min: usize) -> Cmd {
    Cmd { name, syntax, min }
}

// (the syntax as the guide writes it)
pub static COMMANDS: &[Cmd] = &[
    c("click", "click TARGET [l|r|m] [MODIFIER...]", 1),
    c("rclick", "rclick TARGET", 1),
    c("dblclick", "dblclick TARGET [MODIFIER...]", 1),
    c("move", "move TARGET", 1),
    c("down", "down [TARGET] [l|r|m]", 0),
    c("up", "up [TARGET] [l|r|m]", 0),
    c("drag", "drag FROM TO [STEPS] [hold MS] [MODIFIER...] [right|middle]", 2),
    c("wheel", "wheel TARGET DY [DX] [fine|pixels] [MODIFIER...]", 2),
    c("pointer", "pointer mouse|pen|eraser|touch [P [TX TY]]", 1),
    c("motion", "motion DX DY", 2),
    c("tap", "tap TARGET", 1),
    c("longpress", "longpress TARGET [MS]", 1),
    c("swipe", "swipe FROM TO [MS] [hold]", 2),
    c("flick", "flick TARGET DX DY [MS]", 3),
    c("pinch", "pinch TARGET D0 D1 [MS]", 3),
    c("pan2", "pan2 TARGET DX DY [MS]", 3),
    c("finger", "finger [N] down|move TARGET | up | cancel", 1),
    c("key", "key CHORD...", 1),
    c("type", "type \"TEXT\"", 1),
    c("focus", "focus TARGET", 1),
    c("cmd", "cmd ID [ARG]", 1),
    c("keys", "keys [N] CHORD...", 1),
    c("keydown", "keydown CHORD [OPTION...]", 1),
    c("keyup", "keyup CHORD [OPTION...]", 1),
    c("commit", "commit \"TEXT\" [N]", 1),
    c("preedit", "preedit \"TEXT\" [CURSOR]", 1),
    c("wait", "wait MS | wait real MS", 1),
    c("sync", "sync [MS] [soft]", 0),
    c("expect", "expect TARGET STATE | value N | text \"TEXT\" | rect X Y W H", 1),
    c("expect_warn", "expect_warn", 0),
    c("expect_nowarn", "expect_nowarn", 0),
    c("size", "size W H", 2),
    c("scale", "scale PERCENT [window ID]", 1),
    c("theme", "theme dark|light|contrast|none | theme file PATH", 1),
    c("style", "style NAME", 1),
    c("window", "window ID|main|any", 1),
    c("movewin", "movewin ID X Y", 3),
    c("resizewin", "resizewin ID W H", 3),
    c("activate", "activate ID", 1),
    c("close", "close [window ID]", 0),
    c("screen", "screen ...", 1),
    c("shot", "shot FILE.png [X Y W H]", 1),
    c("dump", "dump [FILE]", 0),
    c("print", "print TEXT", 0),
    c("bench", "bench ...", 0),
    c("quit", "quit", 0),
    c("drop", "drop TARGET ...", 1),
    c("dragover", "dragover TARGET ...", 1),
    c("dragleave", "dragleave", 0),
    c("dragout", "dragout ...", 0),
    c("clip", "clip ...", 1),
    c("system", "system ...", 1),
    c("sensor", "sensor ...", 1),
    c("location", "location ...", 1),
    c("pad", "pad ...", 1),
    c("gpu", "gpu ...", 1),
    c("inspect", "inspect ...", 1),
    c("a11y", "a11y ...", 1),
    c("perm", "perm answer ...", 1),
    c("agent", "agent ...", 1),
    c("only", "only SYSTEM[,SYSTEM...]: COMMAND", 2),
];

/// what a command does, in the UI language
pub fn doc(name: &str) -> &'static str {
    match name {
        "click" => t("Klickt in die Mitte des Ziels."),
        "rclick" => t("Klick mit der rechten Taste, öffnet zum Beispiel ein Kontextmenü."),
        "dblclick" => t("Doppelklick mit der linken Taste."),
        "move" => t("Bewegt den Zeiger ohne Taste, für Hover und Tooltips."),
        "down" => t("Drückt die Taste, sie bleibt gedrückt."),
        "up" => t("Lässt die Taste los."),
        "drag" => t("Zieht mit gedrückter Taste von FROM nach TO."),
        "wheel" => t("Dreht das Mausrad; 120 ist eine Raste, negativ scrollt nach unten."),
        "pointer" => t("Die folgenden Mausbefehle kommen von Maus, Stift oder Finger."),
        "motion" => t("Rohe Mausbewegung, während die App den Zeiger festhält."),
        "tap" => t("Tippt mit dem Finger."),
        "longpress" => t("Hält den Finger, Vorgabe 600 ms."),
        "swipe" => t("Wischt mit gleichmäßiger Geschwindigkeit."),
        "flick" => t("Ein schneller Wisch, die Liste rollt weiter."),
        "pinch" => t("Zwei Finger, Abstand von D0 nach D1."),
        "pan2" => t("Zwei Finger verschieben."),
        "finger" => t("Einzelne Schritte eines Fingers."),
        "key" => t("Drückt Tasten nacheinander, zum Beispiel key ctrl+s."),
        "type" => t("Tippt den Text in das Widget mit dem Fokus; \\n drückt Enter."),
        "focus" => t("Gibt einem Widget den Tastaturfokus."),
        "cmd" => t("Führt das Kommando mit dieser Nummer aus."),
        "keys" => t("Sendet die Tasten N-mal in einem einzigen Durchgang."),
        "keydown" => t("Die Taste bleibt bis keyup gedrückt."),
        "keyup" => t("Lässt eine Taste von keydown los."),
        "commit" => t("Fügt den fertigen Text einer Eingabemethode ein."),
        "preedit" => t("Zeigt einen Text, der noch zusammengesetzt wird."),
        "wait" => t("Lässt die virtuelle Uhr laufen (real: echte Zeit für eigene Threads)."),
        "sync" => t("Wartet, bis keine Hintergrundarbeit mehr läuft."),
        "expect" => t("Prüft ein Widget, eine Farbe, ein Bild oder ein Fenster."),
        "expect_warn" => t("Seit der letzten Prüfung kam eine Warnung UIWARN."),
        "expect_nowarn" => t("Seit der letzten Prüfung kam keine Warnung UIWARN."),
        "size" => t("Gibt dem Hauptfenster eine neue Größe in DIP."),
        "scale" => t("Ändert die Anzeigeskalierung."),
        "theme" => t("Wechselt das Design."),
        "style" => t("Nimmt einen anderen eingebauten Style."),
        "window" => t("Sucht Ziele ab hier nur in diesem Fenster."),
        "movewin" => t("Der Anwender verschiebt das Fenster."),
        "resizewin" => t("Der Anwender ändert die Größe des Fensters."),
        "activate" => t("Der Anwender aktiviert das Fenster."),
        "close" => t("Der Anwender schließt das Fenster."),
        "screen" => t("Spielt die Bildschirme des Systems."),
        "shot" => t("Speichert ein Bild des Fensters (legt keine Ordner an)."),
        "dump" => t("Gibt den Widget-Baum als JSON-Zeilen aus."),
        "print" => t("Schreibt eine Zeile in die Ausgabe."),
        "bench" => t("Misst die Zeit der Durchgänge."),
        "quit" => t("Beendet das Skript."),
        "drop" => t("Lässt Dateien oder Text auf ein Ziel fallen."),
        "dragover" => t("Zieht etwas von außen über ein Ziel."),
        "dragleave" => t("Das Gezogene verlässt das Fenster."),
        "dragout" => t("Zieht etwas aus der App hinaus."),
        "clip" => t("Setzt oder prüft die Zwischenablage."),
        "system" => t("Spielt Einstellungen und Ereignisse des Systems."),
        "sensor" => t("Spielt einen Sensor."),
        "location" => t("Spielt den Standort."),
        "pad" => t("Spielt ein Gamepad."),
        "gpu" => t("Prüft die Ausgabe über die Grafikkarte."),
        "inspect" => t("Bedient den Inspektor."),
        "a11y" => t("Handelt wie ein Screenreader."),
        "perm" => t("Beantwortet eine Berechtigungsfrage."),
        "agent" => t("Spielt einen KI-Agenten."),
        "only" => t("Führt den Befehl nur auf diesen Systemen aus; ! schließt eines aus."),
        _ => "",
    }
}

pub const STATES: &[&str] = &[
    "exists", "missing", "enabled", "disabled", "checked", "unchecked", "selected", "unselected", "focused", "unfocused", "open", "closed", "pressed",
    "unpressed", "hover", "nohover", "value", "max", "text", "rect", "token", "pixel", "same", "window", "sound", "keyboard", "scrollcopy", "wm", "theme",
    "style",
];

/// the kinds of a target (kind:"label")
pub const KINDS: &[&str] = &[
    "button", "checkbox", "radio", "switch", "slider", "textbox", "combo", "link", "list", "listitem", "menu", "menuitem", "tab", "table", "row", "tree",
    "treeitem", "text", "heading", "image", "canvas", "dialog",
];

pub fn command(w: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.name == w)
}

/// the words of a line, strings whole; false: a string is still open at the end
fn words(t: &str) -> (Vec<(usize, &str)>, bool) {
    let mut v = Vec::new();
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let a = i;
        let mut q = false;
        while i < b.len() && (q || !b[i].is_ascii_whitespace()) {
            if q && b[i] == b'\\' {
                i += 1;
            } else if b[i] == b'"' {
                q = !q;
            }
            i += 1;
        }
        let e = i.min(b.len());
        v.push((a, &t[a..e]));
        if q {
            return (v, false);
        }
    }
    (v, true)
}

/// the command of a line behind an "only OS:": (its byte in the line, whether an only stands there that names none).
/// The list ends at the first ':', a blank after it is not needed
fn behind_only(t: &str) -> (usize, bool) {
    let lead = t.len() - t.trim_start().len();
    let Some(r) = t[lead..].strip_prefix("only").filter(|r| r.is_empty() || r.starts_with([' ', '\t'])) else { return (lead, false) };
    match r.find(':') {
        Some(k) => {
            let c = lead + 4 + k + 1;
            (c + t[c..].len() - t[c..].trim_start().len(), t[c..].trim().is_empty() || t[c..].trim_start().starts_with('#'))
        }
        None => (lead, true),
    }
}

fn closest(w: &str) -> Option<&'static str> {
    // one insertion, deletion, change or swap away
    let near = |a: &str, b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        if a.len().abs_diff(b.len()) > 1 {
            return false;
        }
        let p = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let s = a[p..].iter().rev().zip(b[p..].iter().rev()).take_while(|(x, y)| x == y).count();
        let (ra, rb) = (a.len() - p - s, b.len() - p - s);
        (ra <= 1 && rb <= 1) || (ra == 2 && rb == 2 && a[p] == b[p + 1] && a[p + 1] == b[p])
    };
    COMMANDS.iter().map(|c| c.name).find(|c| near(w, c))
}

/// what is wrong with a script while it is typed
pub fn check(doc: &CodeDoc) -> Vec<Diag> {
    let mut d = Vec::new();
    for (l, line) in doc.lines().iter().enumerate() {
        let text = line.trim_start();
        let lead = line.len() - text.len();
        let col = |b: usize| line[..(lead + b).min(line.len())].chars().count() + 1;
        if text.is_empty() {
            continue;
        }
        if text.starts_with('#') {
            if text.starts_with("#!args") && l != 0 {
                d.push(Diag::new(l + 1, 1, col(text.len()), DIAG_WARNING, t("Die Zeile #!args muss die erste sein")));
            }
            continue;
        }
        let (at, none) = behind_only(text);
        if none {
            d.push(Diag::new(l + 1, col(0), col(text.len()), DIAG_ERROR, t("Nach only SYSTEM: fehlt ein Befehl")));
            continue;
        }
        // (print writes its line as it stands)
        if text[at..].split_whitespace().next() == Some("print") {
            continue;
        }
        let (w, closed) = words(&text[at..]);
        let w: Vec<(usize, &str)> = w.into_iter().map(|(a, s)| (at + a, s)).collect();
        if !closed {
            let (a, s) = w[w.len() - 1];
            d.push(Diag::new(l + 1, col(a), col(a + s.len()), DIAG_ERROR, t("Hier fehlt ein schließendes Anführungszeichen")));
            continue;
        }
        let (a, name) = w[0];
        let Some(cmd) = command(name) else {
            let m = match closest(name) {
                Some(n) => tf("Unbekannter Befehl {}, meinst du {}?", &[name, n]),
                None => tf("Unbekannter Befehl {}", &[name]),
            };
            d.push(Diag::new(l + 1, col(a), col(a + name.len()), DIAG_ERROR, &m));
            continue;
        };
        if w.len() - 1 < cmd.min {
            d.push(Diag::new(l + 1, col(a), col(a + name.len()), DIAG_ERROR, &tf("Es fehlt etwas: {}", &[cmd.syntax])));
        }
        // "#12" is a widget, "#RRGGBB" and "#AARRGGBB" a colour (expect pixel, token)
        let sharp = |x: &str| x.strip_prefix('#').is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_digit()) && !(matches!(r.len(), 6 | 8) && r.bytes().all(|c| c.is_ascii_hexdigit())));
        if let Some((b, s)) = w.iter().skip(1).find(|x| sharp(x.1)) {
            d.push(Diag::new(l + 1, col(*b), col(b + s.len()), DIAG_WARNING, t("Ein Kommentar braucht eine eigene Zeile; # gehört hier zum Befehl")));
        }
    }
    d
}

/// the caret still stands in the command of its line
fn at_command(line: &str, byte: usize) -> bool {
    line[behind_only(line).0.min(byte)..byte].chars().all(util::is_word)
}

pub fn complete(code: &CodeDoc, at: TextPos) -> Option<CompList> {
    let line = code.line(at.line);
    let (a, _) = util::word_at(line, at.byte);
    let start = TextPos { line: at.line, byte: a };
    if line.trim_start().starts_with('#') {
        return None;
    }
    let item = |label: &str, kind: u8, detail: &str, d: &str| CompItem { doc: String::from(d), ..CompItem::new(label, kind, detail) };
    let items: Vec<CompItem> = if at_command(line, at.byte) {
        COMMANDS.iter().map(|c| item(c.name, CI_FUNCTION, c.syntax, doc(c.name))).collect()
    } else {
        let mut v: Vec<CompItem> = KINDS.iter().map(|k| CompItem { insert: format!("{k}:\""), ..CompItem::new(k, CI_FIELD, "KIND:\"LABEL\"") }).collect();
        if line[behind_only(line).0..].starts_with("expect") {
            v.extend(STATES.iter().map(|s| CompItem::new(s, CI_KEYWORD, "")));
        }
        v
    };
    Some(CompList { start, items })
}

pub fn hover(code: &CodeDoc, at: TextPos) -> Option<String> {
    let line = code.line(at.line);
    let (a, e) = util::word_at(line, at.byte);
    let c = command(&line[a..e])?;
    line[..a].chars().all(|c| c.is_whitespace() || c == ':' || util::is_word(c) || c == ',' || c == '!').then(|| format!("{}\n{}", c.syntax, doc(c.name)))
}

# 1. Regeln der Codebasis

Dieses Kapitel nennt die Regeln, an die sich der gesamte Code im Repository von JFLib hält. Du brauchst sie,
wenn du die Bibliothek änderst oder eine App innerhalb des Repositorys schreibst. Eine eigene App darf ihnen
folgen, muss aber nicht. `build_rs.py` prüft die Regeln vor jedem Build. So startest du nur diese Prüfung:

```sh
python build_rs.py check --quick
```

## Eine eigene App schreiben

`#![no_std]` bedeutet, dass eine Crate ohne Rusts Standardbibliothek auskommt. Das ist auch für deine eigene
App die beste Wahl: Die Laufzeit von JFLib bringt Einstiegspunkt, Panic-Handler und Allokator mit. Andere
`no_std`-Crates sind dort erlaubt.

Braucht deine App eine Crate, die `std` benutzt? Dann schalte das Feature `std` von `jflib` ein. Diese drei Teile
kommen dann von `std`, und jede `std`-Crate lässt sich linken. Wie das geht, steht in
[Kapitel 2](02-skeleton.md) unter „Eine App mit std“.

> **Achtung:** Code mit eigenen Systemaufrufen geht an `plat` vorbei, deshalb sieht `PERMISSIONS` ihn nicht.
> Beispiele sind `std::fs`, `windows-sys` und `rustix`. Nur die Zeile `sandbox` im Manifest schränkt
> solchen Code ein, und zwar so weit, wie das Betriebssystem das Manifest durchsetzt. Siehe [PERMISSIONS.md](../../PERMISSIONS.md),
> „OS sandbox“.

## Die Regeln des Repositorys einhalten

### Crates und Abhängigkeiten

| Regel | Einzelheiten |
|---|---|
| Überall `#![no_std]` | Nur `core` und `alloc` dürfen per `extern crate` eingebunden werden. |
| Keine fremden Crates | `build_rs.py` lehnt `std` und jede fremde Abhängigkeit ab. |
| Alles ist ein Cargo-Paket | Jede Crate und jede App gehört zum Workspace in der `Cargo.toml` des Hauptordners. `build_rs.py` baut mit Cargo. |
| Edition 2024 | `gen` ist ein Schlüsselwort und taugt deshalb nicht als Name. |
| Keine Warnungen | Eine Warnung lässt den Build scheitern (`-D warnings`). |

### Bibliotheken des Systems

JFLib bringt eigene Schriften, Icons und Codecs mit. Vom System benutzt es nur sehr wenig:

| System | Erlaubt |
|---|---|
| Windows | kernel32, user32 und gdi32. Andere DLLs nur über `GetProcAddress`, innerhalb von `plat`. |
| Linux | ausschließlich Systemaufrufe |

### Unsafe-Code

`unsafe` ist nur in `rt`, `simd`, `plat` und `gpu` erlaubt. Eine App braucht nicht mehr als die sicheren
Schnittstellen dieser vier Crates.

| Code | Attribut |
|---|---|
| jede andere Bibliotheks-Crate und Style-Crate | `#![forbid(unsafe_code)]` |
| Apps | `#![deny(unsafe_code)]`. Einzige Ausnahme ist der Einstiegspunkt `ui::main!`. |

### Texte und Farben

* Strings sind überall UTF-8. Die Texte in den Oberflächen der Apps sind deutsch.
* Farben haben in der API die Form `0xAARRGGBB` mit normalem Alpha: Die Farbwerte sind nicht mit dem Alphawert
  multipliziert.
* Bei Bildern und Ebenen sind sie damit multipliziert (premultiplied, `gfx::FMT_PARGB`).
* Effekte arbeiten mit normalem Alpha, also mit `FMT_ARGB`.

## Gleitkomma-Ergebnisse reproduzierbar halten

Ein Teil der Bibliothek muss bitgenau dasselbe liefern wie die Assembler-Referenz. Dort hält der
Gleitkomma-Code eine feste Reihenfolge der Rechenschritte ein. Der Code einer App braucht das nur, wenn sie
reproduzierbare Ausgaben verspricht.

| Statt | Nimm |
|---|---|
| FMA (Multiplizieren und Addieren in einem Schritt) | getrennte Rechenschritte |
| eigener SSE-Umwandlungen | `rt::fx`: `cvtt`, `cvtd`, `minsd` und andere |
| eigener x87-Schritte | `rt::x87` |

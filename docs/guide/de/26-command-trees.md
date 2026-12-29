# 26. Befehlsbäume: `base::cmdtree`

Netzwerkgeräte mit einer IOS-artigen Konsole haben eine Kommandozeile eigener Art. Jedes Wort darf man abkürzen, `?`
listet auf, was folgen kann, und Tab vervollständigt. `base::cmdtree` gibt deiner App eine solche Kommandozeile. Du
beschreibst die Befehle als Baum, und es liest die Zeilen, die der Benutzer tippt.

Das versteht es:

| Eingabe | Wirkung |
|---|---|
| `sh ip int br` | jeder Anfang eines Schlüsselworts geht, solange nur ein Schlüsselwort passt |
| `?` | listet auf, was folgen darf, mit einem Hilfetext |
| Tab | vervollständigt das Wort |
| `no ...` | verneint einen Befehl |
| ein falsches Wort | gibt einen Fehler mit einem `^` unter dem ersten falschen Zeichen |

Der Code ist [`lib/base/cmdtree.rs`](../../../lib/base/cmdtree.rs). Das große Beispiel ist die IOS-artige Konsole von JFNetworker
(`crates/jfn_sim/cli/ios.rs` in [JFNetworker](https://github.com/JFLibrary/JFNetworker)), das kleine die Gruppe `cmdtree`
von `apps/coretest`.

## Die Befehle beschreiben

Der Baum enthält keine Aktionen. Jeder Befehl bekommt einen Wert deines eigenen Typs `C`, meist ein Enum. Deine App prüft
ihn später und erledigt die Arbeit.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum C { Enable, ShowRoute, Hostname, Interface, IpAddr, Shutdown }

let mut t: Tree<C> = Tree::new();
let exec = t.mode("#", "Commands at the privileged level:", None, None);
let conf = t.mode("(config)#", "Commands for the whole device:", Some(exec), Some("Undo a setting or restore its default"));
let ifm = t.mode("(config-if)#", "Commands for this interface:", Some(conf), Some("Undo a setting or restore its default"));
t.add(exec, "enable", "Switch to the privileged level", Some(C::Enable), 0);
t.add(exec, "show", "Display the state of the device", None, 0);
t.add(exec, "show ip", "IPv4 state", None, 0);
t.add(exec, "show ip route", "Routes this device knows", Some(C::ShowRoute), 0);
t.add(conf, "hostname", "Give the device a name", None, F_NO);      // auch "no hostname"
t.add(conf, "hostname WORD=name", "The new name", Some(C::Hostname), 0);
t.add_no(conf, "hostname", C::Hostname);                            // die Form mit no endet früher
t.add(conf, "interface NAME=if", "", Some(C::Interface), 0);        // Namen aus der App
t.add(ifm, "ip address A.B.C.D=addr MASK=mask", "The network mask", Some(C::IpAddr), 0);
t.add(ifm, "shutdown", "Switch the interface off", Some(C::Shutdown), F_NO);
```

| Argument von `add` | Bedeutung |
|---|---|
| Modus | der Modus, zu dem der Befehl gehört |
| Pfad | die Wörter des Befehls. Der Hilfetext gehört zum letzten. |
| Hilfe | der Text für `?` |
| Befehl | dein Wert, oder `None`, solange der Befehl nicht vollständig ist |
| Flags | `F_NO`: Er lässt sich verneinen. `F_HIDDEN`: Hilfe und Tab zeigen ihn nicht. 0: weder noch. |

Pfade mit demselben Anfang teilen ihn sich. Rufst du `add` für einen vorhandenen Pfad auf, setzt das nur seine Hilfe, seinen
Befehl und seine Flags.

### Modi hinzufügen

Ein Modus ist eine Ebene der Konsole mit eigenem Prompt und eigenen Befehlen. Die Argumente von `mode` sind das Ende des
Prompts, der Titel der Hilfeliste, der Modus, auf den er zurückfällt, und der Hilfetext seines `no`.

Eine IOS-artige Konsole versucht eine Zeile, die in einem Untermodus der Konfiguration scheitert, noch einmal in der
globalen Konfiguration. Der Modus nennt nur seinen Elternmodus, `mode_info(m).parent`. Wann es einen zweiten Versuch gibt,
entscheidet deine App.

`find_mode(prompt)` findet einen Modus über seinen Prompt. Ein Teil der App, der später eigene Modi hinzufügt, braucht so
keine feste Modusnummer. Die Modi für Zugriffslisten in JFNetworker machen es so.

### Parameter benutzen

Ein Wort eines Pfads ist ein Schlüsselwort oder ein Parameter. Mit `=` gibst du seinem Wert einen Schlüssel, unter dem du
ihn später liest. `trunk=mode` speichert das Schlüsselwort `trunk` unter dem Schlüssel `mode`.

| Parameter | Nimmt |
|---|---|
| `<lo-hi>` | eine Zahl in diesem Bereich |
| `A.B.C.D` | eine IPv4-Adresse |
| `MASK` | eine Netzmaske. Der Wert ist ihre Länge. |
| `A.B.C.D/nn` | eine IPv4-Adresse mit Präfixlänge |
| `X:X:X:X::X` | eine IPv6-Adresse, als Text nach RFC 4291 2.2. `Parsed::ip6` liefert ihre 16 Bytes. |
| `X:X:X:X::X/<0-128>` | eine IPv6-Adresse mit Präfixlänge. Lies sie mit `Parsed::prefix6`. |
| `H.H.H` | eine MAC-Adresse |
| `WORD` | ein Wort |
| `LINE` | den Rest der Zeile |
| `NAME` .. `NAME9` | einen Namen aus einer Liste, die deine App über den Trait `Names` liefert, zum Beispiel ihre Schnittstellen. Ein `*` in einem Namen ist eine Zahl: `"Loopback*"`. |

Ein späterer Wert eines Schlüssels verdeckt einen früheren, darum liest sich `name WORD=name` als das Wort.
`cmdtree::parse_ipv6` liest eine IPv6-Adresse für sich allein.

### Optionen in beliebiger Reihenfolge erlauben

`also(mode, path, target)` sagt, dass die Wörter nach `target` auch auf `path` folgen dürfen. Damit kann ein Benutzer
Optionen in beliebiger Reihenfolge tippen, wie in `ping X repeat 5 size 100 df-bit`.

## Eine Zeile lesen

```rust
match t.parse(conf, line, &names) {
    Ok(p) if p.cmd == C::Hostname => set_name(if p.no { "Router" } else { p.text("name").unwrap_or("") }),
    Ok(p) => run(p),
    Err(e) => out(&e.render(prompt.len(), line)),   // "% Invalid input detected at '^' marker."
}
```

Das Ergebnis enthält in `cmd` deinen Befehl und in `no`, ob die Zeile mit `no` begann. Die Werte liest du über ihren
Schlüssel.

### Wie Wörter zugeordnet werden

* Groß- und Kleinschreibung spielt keine Rolle.
* Ein ganzes Schlüsselwort gewinnt gegen ein längeres mit demselben Anfang, etwa `ip` gegen `ipv6`.
* `WORD` und `LINE` nehmen nur, was kein Schlüsselwort nimmt.
* Der Typ eines Namens darf abgekürzt sein und getrennt von seiner Nummer stehen: `Gi 0/0/0`.

### Fehler zeigen

`Error::render(col, line)` schreibt den Text für die Konsole. `col` ist die Länge des Prompts, damit die Marke unter dem
richtigen Zeichen steht.

| Fehler | Bedeutung |
|---|---|
| `Error::Invalid(byte)` | das erste Zeichen, das nichts annimmt. Bei `show ip routee` ist es das zweite `e`. |
| `Ambiguous` | mehrere Schlüsselwörter passen: `% Ambiguous command:  "s"` |
| `Incomplete` | die Zeile endet zu früh |

`Ambiguous` und `Incomplete` erscheinen als die üblichen kurzen `%`-Zeilen. `knows_first` unterscheidet ein unbekanntes
erstes Wort von einem späteren Fehler. Ein IOS-artiges EXEC schlägt ein solches Wort als Hostnamen nach.

## `?` und Tab beantworten

```rust
out(&t.help(ifm, "ip address 10.0.0.1 ", &names).render(prompt.len(), line));   // "?" nach einer Zeile
let c = t.complete(conf, "int gi", &names);   // c.line == Some("int GigabitEthernet")
```

`Help::render` schreibt die Liste:

* Die Einträge stehen in ASCII-Reihenfolge. Parameter und Schnittstellentypen mit großem Anfangsbuchstaben kommen vor den
  kleingeschriebenen Schlüsselwörtern.
* Die Hilfetexte beginnen zwei Leerzeichen nach dem längsten Eintrag.
* `<cr>` erscheint, wenn die Zeile hier enden darf.
* Bei einer leeren Zeile steht der Titel des Modus davor.
* Bei einem angefangenen Wort steht dort, was daraus werden kann: `show  shutdown  `.

> **Tipp:** Schreibe Hilfetexte, Titel der Modi und Statuszeilen in eigenen Worten. Nur die Befehlswörter, ihre Syntax,
> Konfigurationszeilen und die kurzen `%`-Fehler sollten dem Original folgen. Das ist die Regel von JFNetworker, siehe
> dessen README.

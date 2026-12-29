# 38. Smartphones und Tablets

Dieselbe App läuft auf dem Desktop, auf einem Tablet und auf einem Smartphone. JFLib passt Titelleiste, Menüs und
Dialoge von selbst an. Was nur deine App wissen kann, etwa welche Panels auf ein Smartphone passen, entscheidest du mit
einer Frage: `ui.form_factor()`.

## Fragen, worauf die App läuft

```rust
if ui.form_factor() != FF_PHONE {
    self.side_panel(ui);        // auf einem Smartphone ist dafür kein Platz
}
```

| Wert | Bedeutung |
|---|---|
| `FF_DESKTOP` | Windows, Linux, macOS und der Browser, egal wie klein das Fenster ist |
| `FF_TABLET` | Android und iOS |
| `FF_PHONE` | Android und iOS, wenn die kürzere Seite des Hauptfensters unter 600 DIP liegt |

`ui.mobile()` ist auf einem Smartphone und auf einem Tablet true. Der Code steht in
[`lib/ui/form.rs`](../../../lib/ui/form.rs).

Die Plattform entscheidet, nie das Fenster allein. Ein schmales Fenster auf dem Desktop verhält sich also weiter wie auf
dem Desktop. Die Grenze von 600 DIP stammt von Android (`sw600dp`):

* Ein gedrehtes Smartphone bleibt ein Smartphone, denn die kürzere Seite zählt.
* Die App eines Tablets in einem schmalen geteilten Bildschirm sieht aus wie auf einem Smartphone.
* Ein iPad bleibt in Split View, Slide Over und Stage Manager `FF_TABLET`, solange das Fenster nicht so schmal ist. Das
  gilt auch für ein großes Fenster, denn iPadOS besitzt das Fenster und zeichnet dessen Bedienelemente
  ([APPLE.md](../../APPLE.md) AP9).

## Was die Bibliothek von selbst tut

Diese Änderungen gibt es nur auf einem Smartphone oder Tablet:

| Teil | Änderung |
|---|---|
| Titelleiste | sie hat keine Fensterknöpfe, denn das Fenster der App gehört dem System |
| Menüleiste | passt sie nicht in ihre Zeile, wird sie zu einer einzigen Menüschaltfläche, siehe unten |
| Statusleiste | ihre Einträge scrollen mit dem Finger seitwärts, solange sie breiter als die Leiste sind |
| Senkrechte Scrollansicht | ist ihr Inhalt breiter als die Ansicht, scrollt sie auch seitwärts, so weit der Inhalt reicht |
| Fenster | sie sind höchstens so groß wie der Bildschirm. Die des Hauptfensters liegen darin. |
| Zu niedrige Fenster und Dialoge | ihr Inhalt scrollt, und die Fußzeile eines Dialogs bleibt unten |
| Die Leisten des Systems | sie bekommen die Farben an den Rändern der App, siehe unten |

Zwei Dinge bringen eine Scrollansicht nicht dazu, seitwärts zu scrollen: ein umbrechender Text und eine Ansicht darin,
die selbst seitwärts scrollt.

### Die Menüschaltfläche

Die Schaltfläche zeigt `IC_MENU` und heißt „Menü“. Ihr Menü enthält die Menüs der Leiste als Untermenüs. Tasten
funktionieren wie auf der Leiste, ebenso das Schließen durch eine Berührung daneben.

Die anderen Bedienelemente der Zeile zählen mit der Breite aus dem letzten Durchlauf. Füllende Bedienelemente, die den
übrigen Platz nehmen, geben nach, behalten aber 64 DIP. So bleibt eine Bilderliste neben der Leiste sichtbar.

### Die Leisten des Systems

Android malt die Statusleiste, die Navigationsleiste und den Streifen an einer Kameraaussparung in den Farben, die die App
an ihren Rändern hat. Die Symbole sind dunkel auf hellen Farben und hell auf dunklen. Das System legt keinen Schleier
(Scrim) darüber, der halb durchsichtig wäre. iOS macht dasselbe rund um den sicheren Bereich (Safe Area). Eine App mit
eigenem Theme bekommt so Leisten in ihren Farben, nicht in denen des Systems.

## Entscheiden, was ein Smartphone zeigt

Mit `form_factor()` beantwortest du diese Fragen:

* Welche Panels zeigt ein Smartphone?
* Welche Zeilen scrollen?
* Welche Hinweise sprechen von einer Maus?

Damit eine Zeile der Werkzeugleiste auf kleinen Geräten scrollt, öffne `scroll_begin` um sie herum nur, wenn
`ui.mobile()` true ist. Die Zeile auf dem Desktop bleibt dann, wie sie war:

```rust
let small = ui.mobile();
if small { ui.scroll_begin(ID_TOOLS, SC_H | SC_NOBAR | BOX_XCENTER); }
self.tool_row(ui);
if small { ui.scroll_end(); }
```

## Auf dem Desktop testen

`jfgui_FORM` entscheidet anstelle der Plattform, überall. Möglich sind `desktop`, `tablet` und `phone`:

```sh
jfgui_FORM=phone target/debug/notes --size 390x780
```

In einem Skript nimmst du diese Zeile:

```uis
system env jfgui_FORM phone
```

Beispiele sind `apps/gallery/tests/form_factor.uis` und `apps/androidGallery/tests/touch_phone.uis`.

## Auf einem Emulator oder Simulator testen

| Gerät | Wie du es bekommst |
|---|---|
| Android-Tablet | das Emulator-Profil `pixel_tablet` |
| Android-Smartphone | derselbe Emulator mit `adb shell wm size 1080x2400` und `wm density 420` |
| iPad, schmales Fenster | `jfgui_IOS_WINDOW=320x1376` startet die App in einem Fenster dieser Größe in ihrer Szene |

320 ist die Breite von Slide Over. Die Größen von Split View und Stage Manager gehen genauso, und
`plattest --test ipad` geht sie alle durch.

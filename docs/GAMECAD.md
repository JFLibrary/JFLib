# GameCAD: Plan

Stand 08.12.2026, auf Basis von `main` 7bfeff356. GameCAD (Arbeitsname) ist ein kleines CAD, in dem wir die Stadt von
Spiel 2 ([GAME2.md](GAME2.md)) erst in 2D zeichnen und planen: Umrisse, Arten, Straßen, Gassen, Markt, Park, Fluss,
Brücke. Danach baut die Grammatik der Häuser (Welle 3b) sie aus dem Plan in 3D.

## Warum

- Welle 3b legt den Markt heute von Hand in JFScript an: Koordinaten im Skript. Für eine Stadt von etwa 700 × 600 m und
  eine Welt von 3 × 3 km (S8) ist das blind geplant. Wer plant, will den Plan sehen, verschieben und messen.
- Vorbild ist der Stadtplan aus `render2dtest` ([`cad.rs`](../apps/render2dtest/cad.rs)), den die Pocket Gallery auf
  dem Handy zeigt (Seite „2D-Zeichnung“, G6e3). Er war eine erzeugte Messszene zum Ansehen, kein Editor. GameCAD macht
  daraus ein Werkzeug zum Zeichnen, auf demselben `lib/render2d`. Fang, Griffe, Auswahl, Ebenen und die Überlagerung
  gibt es dort schon ([RENDER2D.md](RENDER2D.md)).

## Was man zeichnet

| Gruppe | Art | Form | Eigenschaften |
| --- | --- | --- | --- |
| Wege | Straße (Haupt-, Nebenstraße) | Mittellinie | Breite (Fahrbahn und Gehwege), Belag (Kopfstein, Pflaster, Schotter), Name |
| | Gasse | Mittellinie | Breite (2,5–5 m), Belag, Name |
| | Weg, Pfad | Mittellinie | Breite, Belag (Park, Feld, Uferweg) |
| | Straßenbahn | Linie auf Straßen | Name oder Nummer; Haltestellen als Punkte auf der Linie |
| | Eisenbahn | Mittellinie | Gleise; der Bahnhof ist ein Sonderbau |
| Wasser | Fluss, Bach | Mittellinie | Breite je Punkt, Fließrichtung |
| | Wasserfläche | Fläche | See, Hafenbecken, Mühlgraben |
| Flächen | Platz | Fläche | Markt, Kirchplatz; Belag |
| | Baublock | Fläche | entsteht aus den Straßen, von Hand änderbar |
| | Parzelle | Fläche | Nutzung (Wohnen, Laden, Werkstatt, Gasthaus, Hof), Geschosse von–bis, Bauweise (Fachwerk, Putz, Backstein, Sandstein; Anteile), Dach |
| | Sonderbau | Fläche | für ein Einzelstück reserviert: Kirche, Rathaus, Bahnhof, Schloss, die Werkstatt des Onkels, Schule … |
| | Grün und Land | Fläche | Park, Garten, Friedhof, Wiese, Acker, Wald, Hof |
| Grenzen | Mauer, Zaun | Linie | Stadtmauer, Parkmauer, Hofmauer; Höhe |
| Punkte | Dinge | Punkt | Brunnen, Denkmal, Baum, Laterne, Bank, Litfaßsäule, Tor, Startpunkt der Figur |
| Übergänge | Brücke | wo ein Weg Wasser kreuzt | Bauart (Stein, Holz, Eisen), Breite; erkannt aus der Kreuzung |
| Gelände (GC5) | Höhen | Punkte, Linien | Höhenpunkte, Höhenlinien, Tal, Schlossberg, Flussbett |

Koordinaten in Metern. Die x-Achse zeigt nach Osten wie die x-Achse von Spiel 2, die y-Achse des Plans nach Norden.
Wie der Plan auf die z-Achse von Spiel 2 abbildet, legt GC1 fest und beschreibt es hier.

## Was GameCAD ableitet

- Straßenflächen aus Mittellinie und Breite, mit sauberen Kreuzungen und Einmündungen (Ecken nach einem Radius gerundet).
- Baublöcke: die Flächen zwischen den Straßen. Das sind die Flächen des ebenen Graphen der Mittellinien, nach innen um die
  halbe Breite versetzt.
- Parzellen: Ein Block wird entlang seiner Straßenseiten geteilt (Breiten etwa 6–14 m, je Block einstellbar). Von Hand
  lassen sich die Grenzen verschieben.
- Brücken, wo ein Weg Wasser kreuzt.
- Zahlen: Flächen, Längen, die Zahl der Häuser, die Dreiecke je Zelle von 128 m (geschätzt, Welle 3a).

## Prüfregeln

Wie die Passungsprüfung von `modeltool`, nur in 2D. Die Befunde stehen in einer Liste und sind im Plan markiert: die
Stelle rot umkreist, die beiden beteiligten Dinge orange und blau, wie auf den Prüfbögen.

- Jede Parzelle grenzt an eine Straße, eine Gasse oder einen Platz: Eine Tür muss erreichbar sein.
- Die Wege bilden ein zusammenhängendes Netz. Ein offenes Ende ist nur als markierte Sackgasse erlaubt.
- Mindestbreiten (Vorschlag): Gasse 2,5 m, Straße 6 m, Straße mit Straßenbahn 8 m.
- Nichts überlappt: Parzellen, Sonderbauten, Wasser und Straßen, außer an Brücken.
- Jede Brücke überspannt das Wasser ganz, und das Wasser fließt durch.
- Die Straßenbahn fährt durchgehend auf Straßen; Haltestellen liegen höchstens etwa 400 m auseinander.
- Alles liegt in der Welt (3 × 3 km).

## Datei und Anbindung an Spiel 2

- **Eigene Textdatei** (Endung `.citymap`): versioniert, Zeile für Zeile, gut lesbar in git-Diffs.
  Derselbe Plan wird Byte für Byte gleich gespeichert.
- **Export als JFScript-Modul** (`citymap.jfs`, Listen von Straßen, Parzellen, Sonderbauten und Punkten). Die Module
  der Stadt (`apps/game2/content/stadt`) importieren es, JFScript bleibt dabei, wie es ist. Damit ist der Plan die
  eine Wahrheit für die Lage, und die Grammatik baut darauf die Häuser.
- **Export als Bild** (PNG über den CPU-Weg von render2d) zum Ansehen und für die Prüfbögen; PDF und DXF später.

## Bedienung

- Eine Fenster-App `apps/gamecad` (Titel „GameCAD“, App-ID `org.jflib.gamecad` wie `org.jflib.modeltool`), erst auf dem
  Desktop. Der Zeichenbereich ist `lib/render2d`, Menüs und Leisten kommen aus `lib/ui`.
- **Ansicht:** verschieben und zoomen (Maus und Rad, Touch später), Maßstabsleiste, Nordpfeil, Koordinaten in Metern,
  ein Raster.
- **Werkzeuge:** Auswahl, Straße, Gasse, Weg, Fluss, Fläche (Art wählen), Punkt (Art wählen), Brücke, Messen. Später
  kommt dazu, ein Bild hinterlegen zu können, etwa eine eingescannte Skizze zum Nachzeichnen.
- **Bearbeiten:** Fang (Endpunkt, Mitte, Schnitt, Lot, Raster) und Griffe aus `render2d`; die Eigenschaften der Auswahl
  in einer Seitenleiste; Ebenen je Art ein- und ausblenden; Rückgängig und Wiederholen; Öffnen und Speichern.
- **Prüfen:** Die Befunde stehen als Liste da; ein Klick springt zur Stelle.
- **3D-Vorschau (GC4):** der Plan als einfache Baukörper (Parzellen nach ihren Geschossen hochgezogen, Straßen, Wasser,
  Bäume) in `render3d`, zum Umsehen. Später baut „Stadt bauen“ die echte Grammatik über `modeltool`.

## Stufen

| Stufe | Inhalt |
| --- | --- |
| GC1 Kern | Datenmodell, Datei, Prüfregeln, JFScript-Export, `gamecad --check` ohne Fenster, Bilder des Plans über den CPU-Weg von render2d |
| GC2 Editor | Fenster, Werkzeuge, Fang, Griffe, Eigenschaften, Ebenen, Rückgängig, Öffnen und Speichern |
| GC3 Ableitungen | Straßenflächen mit Kreuzungen, Blöcke, Parzellen, Brücken; die Geometrie allgemein in `lib/geom` |
| GC4 3D-Vorschau | Baukörper in `render3d` |
| GC5 Gelände | Höhenpunkte und Höhenlinien; Tal, Schlossberg, Flussbett; daraus das Höhenfeld von Spiel 2 |
| GC6 Anbindung | die Module der Stadt bauen aus dem Plan; `modeltool` baut die ganze Stadt; Zellen (Welle 3a) |
| GC7 Handy | später und ohne Eile (der Nutzer am 08.12.2026: erst einmal unwichtig) |

## Jetzt (08.12.2026)

Zwei Agenten laufen neben Welle 3 von Spiel 2 (Opus 5.5 auf xhigh; mit Welle 3 sind es fünf):

- **gamecad-app:** GC1 und GC2 in `apps/gamecad`, dazu ein erster Entwurf der Stadt als Plan zum Weiterzeichnen: Fluss
  im Tal, Markt, Straßen und Gassen, Bahnhof, Brücke, Schlossberg mit Park, Straßenbahnlinie, Felder.
- **gamecad-geom:** die Geometrie von GC3 in `lib/geom`, allgemein und nur als Ergänzung. Aus einem Netz von
  Mittellinien mit Breiten werden Straßenflächen mit Kreuzungen; die Flächen des ebenen Graphen werden Blöcke; ein Block
  wird entlang seiner Straßenseiten in Parzellen geteilt. Dazu Unit-Tests.

Danach: Durchsicht, zusammenführen, GC3 in der App verdrahten, Bilder für den Nutzer. GC4 bis GC7 je mit einem Ja.

## Fragen an den Nutzer

Entschieden vom Nutzer am 08.12.2026:

- Das Werkzeug heißt **GameCAD**; die Dateiart ist englisch: **`.citymap`** (der JFScript-Export `citymap.jfs`).
- **Der Plan ist die eine Wahrheit** für die Lage der Stadt. Welle 3b legt den Markt noch im Skript an, in einem
  eigenen Datenmodul, und zieht danach auf den Export des Plans um.
- **Das Handy ist erst einmal unwichtig.** Gemeint war nur, dass das alte Test-CAD auf dem Handy lief.
- **Das Gelände kommt in GameCAD** (GC5): die Höhen der Welt (Tal, Flussbett, Hänge, Schlossberg) als Höhenpunkte und
  Höhenlinien im selben Plan, weil Straßen, Fluss und Häuser von ihnen abhängen. Gebaut wird es in seiner Stufe, nach
  einem Ja; Datenmodell und Datei bleiben bis dahin dafür offen.

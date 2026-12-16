# JFDiagrammer – Stand der Features

Stand 2026-12-06, Etappe JD15 (PLAN.md › „JD15: Bestandsaufnahme und P1-Abnahme“), mit JD16 bis JD22, JD26 bis JD33, JD34 (C4, Kubernetes, Gebäude und Netz) und den ersten P3-Zeilen (JD35 Elektrotechnik, JD36 Geschäftsprozess, JD37 3D und Perspektive, JD38 Verfahrenstechnik, JD39 Drahtmodelle und Webdiagramm, JD40 Terminplan, JD41 Maschinenbau, JD42 Software und Datenfluss, JD43 Flussdiagramm-Normen und ältere Notationen, JD44 Haustechnik, JD45 Gebäude, Sicherheit und Fabrik, JD46 Einrichtung). Diese Datei hält für
jede P1- und P2-Zeile aus [FEATURES.md](FEATURES.md) fest, wie weit sie in JFDiagrammer ist. Geprüft wurde
in der laufenden App (Skripte unter `tests/`, Screenshots), nicht nur im Code; die Schablonen aus
FEATURES 4.2 stehen mit einer Zeile je Schablone da.

**Nachtragen (JD16–JD34):** Wer eine Zeile weiterbringt, ändert hier Stand, Beleg und „Fehlt“ in derselben
Commit-Folge und lässt dann `python apps/JFDiagrammer/check_status.py --write` laufen. Das Skript prüft die
Datei gegen FEATURES.md (jede P1- und P2-Zeile genau einmal, Prio wie dort, Stand, Beleg bei fertig und
teilweise, „Fehlt“ bei teilweise, genannte Skripte vorhanden) und schreibt die Zusammenfassung neu; ohne
`--write` meldet es nur. Neue FEATURES-Zeilen kommen in derselben Form dazu, erledigte große Lücken fallen
aus der Liste unten.

Leseschlüssel:

- **Stand:** *fertig* – im Umfang der Beschreibung da (bei großen P1-Zeilen der Kern, den PLAN für P1
  vorsah); *teilweise* – „Fehlt“ sagt, was fehlt; *fehlt* – nichts davon bedienbar (ein grauer Befehl
  zählt als fehlt).
- **Beleg:** ein vorhandener Check, der die Zeile prüft: `tests/x.uis` (App-Skript, läuft in
  `python build_rs.py test JFDiagrammer` unter Windows und Linux), `diagramiotest GRUPPE`
  (`diagramiotest --check --only GRUPPE`, Teil derselben Suite), ein Unit-Test
  (`diagram_core modul::tests::name`, `cargo test -p jflib-diagram-core --lib`).
  Kürzel: `dit` und `dio` = diagramiotest-Gruppe, `core` und `io` = Unit-Tests von `diagram_core` und
  `diagram_io`; Skriptnamen ohne Pfad liegen in `tests/`. „Befehl …“ heißt: in der App bedienbar, aber noch
  ohne eigenen Check (nur bei teilweise); „(Probe)“ ist eine Beobachtung aus JD15 zusätzlich zum Check.
- Die P2-Zeilen gehören laut PLAN in Phase 2b (JD16–JD25) und Phase 3 (JD26–JD34). JD16 (ältere XML-Formate,
  Makro-Teile, Dokumenteigenschaften, Fensterzustand), JD17 (binäre Schablonen), JD18 (Datenquellen und
  Verknüpfung), JD19 (Datengrafiken und Berichte), JD20 (Kommentare, Prüfen und Sprache), JD22 (Seiten, Format und Ansicht), JD26 (Geschäftsgrafiken),
  JD27 (Prozessnotationen), JD28 (Organigramm), JD29 (Software und Datenbank), JD30 (Elektrotechnik), JD31
  (Pläne, Bemaßung, Titelblöcke), JD32 (AWS-Architektur), JD33 (Zeitachse) und aus JD34 C4, Kubernetes sowie Gebäude und Netz (SH-E05, SH-E08, SH-E13) sind eingetragen; P3-Zeilen (erlaubt, nicht Pflicht) aus JD36 (Geschäftsprozess: SH-034 bis SH-044, VL-34 bis VL-37) und JD37 (3D und Perspektive: SH-001, SH-005, SH-010, SH-024, SH-026, SH-141,
  SH-143, SH-148, SH-152, SH-154, SH-155, SH-157, SH-159).
  Aus P3 dazu JD38 (Verfahrenstechnik, SH-085 bis SH-092, VL-42), JD39 (Drahtmodelle und Webdiagramm: SH-228 bis
  SH-240, SH-261, SH-262, VL-73, VL-74), JD40 (Terminplan: SH-263 bis SH-265, VL-80 bis VL-82, RK-07, RK-12, AS-07, AS-08),
  JD41 (Maschinenbau: SH-077 bis SH-084, VL-41), JD42 (Software und Datenfluss: SH-241 bis SH-250, SH-259, SH-260, VL-72),
  JD43 (Flussdiagramm-Normen und ältere Notationen: SH-017, SH-020, SH-022, SH-279 bis SH-282, VL-24, VL-25),
  JD44 (Haustechnik: SH-175, SH-184 bis SH-187, SH-201 bis SH-206, VL-62), JD45 (Gebäude, Sicherheit und Fabrik: SH-160,
  SH-163, SH-167, SH-180, SH-181, SH-189 bis SH-191, SH-198 bis SH-200, SH-211, SH-212, VL-63) JD46 (Einrichtung des
  Bauplans: SH-161, SH-165, SH-169, SH-173, SH-182, SH-188, SH-207 und ihre Visio-2013-Zeilen) und JD47 (Außenanlagen:
  SH-164, SH-168, SH-176, SH-178, SH-194, SH-196, SH-209, SH-214 und ihre Visio-2013-Zeilen; VL-63 fertig), dazu JD48 (Karte und
  Wegbeschreibung: SH-216 bis SH-221, VL-64).

## Zusammenfassung

<!-- summary:begin (check_status.py --write) -->
| Abschnitt | P1 fertig | P1 teilweise | P1 fehlt | P2 fertig | P2 teilweise | P2 fehlt | P3 fertig | P3 teilweise | P3 fehlt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1.1 Visio-Formate ab 2013 (OPC/XML, „VSDX-Familie“) | 5 | 1 | 0 | 5 | 2 | 0 | 0 | 0 | 0 |
| 1.2 Ältere XML-Formate 2003–2010 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| 1.3 Binärformate (nur Import) | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 0 |
| 1.4 Export („Speichern unter“ und „Exportieren“) | 3 | 3 | 0 | 1 | 2 | 2 | 0 | 0 | 0 |
| 1.5 Import | 0 | 2 | 0 | 3 | 0 | 1 | 0 | 0 | 0 |
| 2.1 Dokument | 5 | 1 | 0 | 0 | 0 | 4 | 0 | 0 | 0 |
| 2.2 Seiten | 6 | 2 | 0 | 6 | 0 | 0 | 0 | 0 | 0 |
| 2.3 Ebenen | 4 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| 2.4 Master, Schablonen und Formatvorlagen | 6 | 0 | 0 | 2 | 2 | 0 | 0 | 0 | 0 |
| 2.5 Shapes, Geometrie und Gruppen | 8 | 3 | 0 | 3 | 3 | 0 | 0 | 0 | 0 |
| 2.6 Format: Linie, Füllung, Schatten, Effekte | 3 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| 2.7 Text und Felder | 6 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 |
| 2.8 Verbinder, Kleben, Routing und Layout | 10 | 0 | 0 | 5 | 2 | 0 | 0 | 0 | 0 |
| 2.9 Container, Listen, Swimlanes, Beschriftungen, Legenden | 5 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 0 |
| 2.10 Daten | 2 | 0 | 0 | 4 | 3 | 1 | 0 | 0 | 0 |
| 2.11 Hyperlinks, QuickInfos und Kommentare | 1 | 0 | 0 | 3 | 1 | 0 | 0 | 0 | 0 |
| 2.12 Designs (Themes), Varianten und Schnellformatvorlagen | 4 | 0 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| 2.13 ShapeSheet: Abschnitte | 14 | 9 | 0 | 8 | 7 | 1 | 0 | 0 | 0 |
| 2.14 Formel-Engine und Funktionen | 5 | 4 | 0 | 3 | 1 | 1 | 0 | 0 | 0 |
| 3.1 Fenster, Start und Backstage | 7 | 7 | 0 | 2 | 1 | 1 | 0 | 0 | 0 |
| 3.2 Titelleiste, Registerzeile und Menüband allgemein | 2 | 3 | 0 | 1 | 1 | 1 | 0 | 0 | 0 |
| 3.3 Register „Start“ | 21 | 2 | 0 | 2 | 3 | 2 | 0 | 0 | 0 |
| 3.4 Register „Einfügen“ | 6 | 2 | 0 | 1 | 0 | 1 | 0 | 0 | 0 |
| 3.6 Register „Entwurf“ | 8 | 0 | 0 | 3 | 0 | 0 | 0 | 0 | 0 |
| 3.7 Register „Daten“ | 1 | 0 | 0 | 7 | 0 | 0 | 0 | 0 | 0 |
| 3.8 Register „Prozess“ | 0 | 0 | 0 | 0 | 0 | 5 | 0 | 0 | 0 |
| 3.9 Register „Überprüfen“, „Ansicht“, „Entwicklertools“, „Hilfe“ | 3 | 3 | 0 | 8 | 2 | 6 | 0 | 0 | 0 |
| 3.10 Kontext- und Vorlagenregister | 3 | 0 | 0 | 3 | 1 | 0 | 2 | 1 | 0 |
| 3.11 Shapes-Seitenleiste | 6 | 2 | 0 | 2 | 0 | 0 | 0 | 0 | 0 |
| 3.12 Zeichenfenster | 8 | 8 | 0 | 6 | 0 | 0 | 0 | 0 | 0 |
| 3.13 Aufgabenbereiche | 1 | 5 | 0 | 4 | 2 | 1 | 0 | 0 | 0 |
| 3.14 Statusleiste | 2 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| 3.15 Drucken und Seite einrichten | 5 | 3 | 0 | 1 | 0 | 0 | 0 | 0 | 0 |
| 3.16 Tastenkürzel | 9 | 6 | 0 | 1 | 1 | 1 | 0 | 0 | 0 |
| 3.17 Sprachen und Regionen | 7 | 1 | 0 | 2 | 0 | 1 | 0 | 0 | 0 |
| 4.0 Regeln für alle Schablonen | 5 | 1 | 0 | 1 | 0 | 1 | 0 | 0 | 0 |
| 4.2 Übersicht aller Schablonen | 16 | 0 | 0 | 63 | 0 | 2 | 142 | 0 | 20 |
| 4.14 Vorschläge für eigene Kategorien | 0 | 0 | 0 | 6 | 0 | 0 | 0 | 0 | 0 |
| 5.1 Vorlagen-Infrastruktur | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 5.2 Vorlagen nach Kategorie | 7 | 0 | 0 | 13 | 0 | 0 | 17 | 0 | 0 |
| 5.3 Assistenten und Generatoren | 0 | 0 | 0 | 5 | 1 | 1 | 1 | 1 | 0 |
| **zusammen** | **208** | **73** | **0** | **186** | **38** | **33** | **162** | **2** | **20** |

P2-Zeilen, die schon fertig sind (186): DF-04, DF-05, DF-07, DF-11, DF-12, DF-20, DF-21, EX-16, IM-05, IM-08, IM-10, PG-08, PG-09, PG-10, PG-12, PG-13, PG-14, LY-05, MS-05, MS-07, SP-13, SP-15, SP-16, FM-04, FM-09, TX-07, CN-06, CN-08, CN-09, CN-10, CN-14, ST-03, ST-08, ST-09, DA-05, DA-08, DA-11, DA-13, HL-02, HL-03, HL-04, TH-05, TH-06, SS-08, SS-11, SS-21, SS-22, SS-26, SS-31, SS-33, SS-36, FX-10, FX-11, FX-12, UI-14, UI-17, UI-33, RS-17, RS-28, RE-14, RW-07, RW-08, RW-09, RD-02, RD-03, RD-04, RD-05, RD-07, RD-09, RD-10, RU-01, RU-03, RU-04, RU-05, RU-06, RA-01, RA-04, RA-09, RK-02, RK-08, RK-10, SL-08, SL-10, ZF-11, ZF-16, ZF-17, ZF-19, ZF-20, ZF-21, AB-07, AB-09, AB-10, AB-12, SB-03, PR-04, KB-18, LG-05, LG-09, SH-G06, SH-003, SH-004, SH-007, SH-009, SH-015, SH-023, SH-025, SH-030, SH-031, SH-032, SH-033, SH-036, SH-041, SH-049, SH-061, SH-063, SH-095, SH-097, SH-098, SH-099, SH-100, SH-101, SH-102, SH-103, SH-104, SH-105, SH-106, SH-107, SH-108, SH-109, SH-110, SH-111, SH-112, SH-113, SH-114, SH-115, SH-116, SH-118, SH-119, SH-120, SH-121, SH-171, SH-192, SH-213, SH-222, SH-223, SH-224, SH-225, SH-226, SH-227, SH-251, SH-252, SH-253, SH-254, SH-255, SH-256, SH-257, SH-258, SH-266, SH-267, SH-268, SH-274, SH-276, SH-E01, SH-E02, SH-E03, SH-E05, SH-E08, SH-E13, VL-12, VL-22, VL-23, VL-30, VL-32, VL-33, VL-38, VL-40, VL-54, VL-60, VL-61, VL-70, VL-71, AS-03, AS-04, AS-05, AS-11, AS-20.

P3-Zeilen, die schon fertig sind (162): RK-07, RK-09, SH-001, SH-005, SH-010, SH-017, SH-020, SH-022, SH-024, SH-026, SH-034, SH-035, SH-037, SH-038, SH-039, SH-040, SH-042, SH-043, SH-044, SH-045, SH-046, SH-047, SH-048, SH-050, SH-051, SH-052, SH-053, SH-054, SH-055, SH-057, SH-058, SH-059, SH-064, SH-065, SH-066, SH-067, SH-068, SH-070, SH-071, SH-072, SH-073, SH-074, SH-075, SH-077, SH-078, SH-079, SH-080, SH-081, SH-082, SH-083, SH-084, SH-085, SH-086, SH-087, SH-088, SH-089, SH-090, SH-091, SH-092, SH-141, SH-143, SH-148, SH-152, SH-154, SH-155, SH-157, SH-159, SH-160, SH-161, SH-163, SH-164, SH-165, SH-167, SH-168, SH-169, SH-173, SH-175, SH-176, SH-178, SH-180, SH-182, SH-184, SH-185, SH-186, SH-187, SH-188, SH-189, SH-191, SH-194, SH-196, SH-198, SH-199, SH-200, SH-201, SH-202, SH-203, SH-204, SH-205, SH-206, SH-207, SH-209, SH-211, SH-212, SH-214, SH-216, SH-217, SH-218, SH-219, SH-220, SH-221, SH-228, SH-229, SH-230, SH-231, SH-232, SH-233, SH-234, SH-235, SH-236, SH-237, SH-238, SH-239, SH-240, SH-241, SH-242, SH-243, SH-244, SH-245, SH-246, SH-247, SH-248, SH-249, SH-250, SH-259, SH-260, SH-261, SH-262, SH-263, SH-264, SH-265, SH-279, SH-280, SH-281, SH-282, VL-24, VL-25, VL-34, VL-35, VL-36, VL-37, VL-41, VL-42, VL-62, VL-63, VL-64, VL-72, VL-73, VL-74, VL-80, VL-81, VL-82, AS-08.
<!-- summary:end -->

## Offene Entscheidungen des Nutzers

- **Neue Seite (RE-01, PG-02):** Plus-Knopf und Einfügen › Neue Seite fügen die Seite hinter der aktuellen ein;
  Visio 2016 hängt sie am Ende an (nur das Kontextmenü des Seitenregisters fügt dort hinter der aktuellen ein).
  Bis zur Entscheidung bleibt es hinter der aktuellen Seite (PLAN › Offene Fragen 3).
- **Begriff für „AutoVerbinden“ (CN-07, ZF-10):** Platzhalter „Verbindungspfeile“ (PLAN › Offene Fragen 2).
- **Lokalisierte Visio-Tasten (KB-*, LG-08):** it „in primo piano“ Strg+O, „ruota a sinistra“ Strg+T, fr Rechteck
  Strg+Umschalt+I sind nicht übernommen; die Tabelle hält Visios englische Tasten für Visio-eigene Befehle
  (Übergabe JD8 Rest).
- **Standardnamen „Sheet.n“ (SP-01):** Ungenannte Shapes heißen in jeder Sprache „Sheet.n“ (NameU wie Visio);
  FEATURES nennt für die deutsche Oberfläche „Blatt.n“. Eine Übersetzung der Anzeige änderte die Namen in allen
  Skripten und für Bildschirmleser.
- **Gemeinsamer Symbolsatz (SH-G09):** das eigene Repository (Vorschlag `JFLibrary/JFSymbols`) legt der Nutzer an;
  bis dahin `apps/JFDiagrammer/symbols/`.
- **Schablonen neben einer Zeichnung (DF-10):** Schablonen aus dem Fensterteil öffnen nur, wenn sie eingebaut sind
  oder in `data://shapes` liegen; Dateien neben der Zeichnung zu lesen, erlaubt `fs.user` nicht (Übergabe JD16).
- **Visio-Gegenproben offen:** JD10 (Strukturen), JD13 Netzwerk und Rack (`Documents\JFLib-jd13n-visio-check`),
  JD16 (`Documents\JFLib-jd16-visio-check`), JD15: Textfelder in den Bemaßungen (Field-Abschnitt ohne
  UICat/UICod/UIFmt, Annahme: Visio zeigt sie als eigene Formel), Platzierungsstil und -richtung (PG-11, Werte von
  PlaceFlip nach Annahme), Actions-Zeilen im Kontextmenü (SP-12).

## In JD15 geschlossen

| Bereich | IDs | Checks |
|---|---|---|
| Schablonen | SH-146 (Bemaßung horizontal/vertikal), SH-272 (Auto-Bemaßung), SH-G04 (Schnell-Shapes der Beschriftungen); Bauwerkzeug schreibt Textfelder (`[Field]`, `{fld N}`) | network_rack_dimension.uis, callouts_auto_dimension.uis; dit stencils; io tests::stencil_text_fields |
| Datei und Menüs | UI-12/KB-01 (Speichern-Rückfrage), DF-15, DM-09, UI-04, UI-05, UI-06 (Kopie), UI-08, UI-11, UI-13 (Keine QuickInfos), UI-15, UI-18 (Rückgängig-Tiefe), TX-01/KB-10 (Eingabetaste), LG-07, DM-04, SP-01 (Dialog), ST-05, AB-03 | file_*.uis, context_jd15.uis; core ops::tests |
| Zeichenfläche | RA-02, RS-31, RA-06, RA-07 (Dialog), SB-02, SB-04, ZF-06, ZF-08, KB-04, KB-06, KB-09, CN-03, SS-29, SS-39, AB-06 | canvas_*.uis |
| Format, Seite, Druck, Modell | RW-02, PG-04, PG-06/PR-07, PG-07 (ohne Tage/Wochen), PR-08, PG-11, PR-05, RS-09, RS-21, MS-10, SS-18, FX-06 (RAND), CN-16 (Shapes verbinden), SP-12/SS-31, SL-04 | page_formats.uis, actions_menu.uis, text_dialog.uis; core instance/glue/formula-Tests |
| ohne eigenen Check bisher | 8 neue Prüfskripte für Zeilen, die schon gingen | status_*.uis |

## Große P1-Lücken nach Etappe

Was in P1-Zeilen noch fehlt und mehr als eine kleine Änderung ist. Aufwand S = eine Session, M = zwei bis drei,
L = mehr. P2-Teile von P1-Zeilen stehen bei ihrer P2-Etappe.

| Etappe | ID | Was fehlt | Aufwand |
|---|---|---|---|
| JD20 | UI-16 | mehrere Bearbeitungssprachen mit Reihenfolge (eine Bearbeitungssprache und die Korrektursprache je Text seit JD20) | S |
| JD20 | ZF-18 | Alternativtext und Lesereihenfolge für Bildschirmleser (RU-03) | S |
| JD22 | DM-03, RA-07 | Einrast- und Klebeziele, Stärke, Einrastwinkel, im Dokument speichern | S |
| JD22 | PG-03, ZF-14 | Seitenregister per Ziehen umordnen (`ui.tabs`) | S |
| JD22 | SP-10, ZF-04, AB-04 | Führungslinien per Klick wählen, verschieben, drehen, Mitnehmen geklebter Shapes, Führungspunkte | M |
| JD22 | FM-01, SS-03 | Ecken-Verbindungstyp, Doppel-/Dreifachlinie, Verlaufslinie, alle Strichmuster | S |
| JD22 | TX-03, ZF-07, KB-08 | Textblock-Werkzeug (mit Verbindungspunkt- und Zuschneide-Werkzeug, Strg+Umschalt+1/2/4) | M |
| JD22 | ZF-01, ZF-02, ZF-03, ZF-05 | Seitenfarbe aus dem Design, Nullpunkt verschieben, Rasterstufen und Dialog „Lineal und Gitternetz“, Abstandspfeile im dynamischen Gitter | M |
| JD22 | ZF-09 | Livedynamik aus: Umriss beim Ziehen | S |
| JD22 | AB-05 | Effekte Spiegelung, Leuchten, weiche Kanten, 3D; Schatten-Voreinstellungen | M |
| JD22 | KB-11 | doppelt unterstrichen, Großbuchstaben, Kapitälchen, hoch/tief, größer/kleiner als Befehle | S |
| JD22 | PR-02, SS-41 | Drucken: „Aktuelle Ansicht“ und „Auswahl“, Druckeinrichtung je Seite | M |
| JD22 | RE-06, RE-07 | je 8 weitere Container- und Beschriftungsstile, Katalog mit Vorschau | S |
| JD23 | SS-14 | ClippingPath bei Bildern (Darstellung, PDF, SVG) | S–M |
| JD23 | SS-15 | Schutz-Dialog, Sperren durchsetzen (LockDelete, Select, Format, CustProp, Crop, Replace) | S |
| JD23 | FX-01 | lokalisierte Formelnamen (LG-10) | S |
| JD23 | KB-15 | Bild↑/↓, Umschalt+Enter, Strg+A in der Seitenleiste | S |
| JD25 | DF-14, IM-01, SP-09 | TIFF, WebP, EMF, WMF, SVG und OLE-Vorschaubilder | M |
| JD25 | EX-01, EX-04 | PDF: Auswahl, Tags, PDF/A, Dokumenteigenschaften; PNG-Optionen | M |
| JD25 | EX-14, IM-06 | eigenes Format und EMF über die Zwischenablage (Mehrformat in `plat`); SVG einfügen | M |
| JD25 | UI-01 | mehrere Zeichnungen in einer Instanz, Fenster wechseln (mit RA-08, KB-14) | L |
| JD25 | UI-03 | Startbildschirm (Begrüßung, empfohlene Vorlagen, Zuletzt verwendet, Angeheftet) | S |
| JD25 | UI-06 | Orte in Datei › Öffnen | S |
| JD25 | UI-15 | AutoWiederherstellen (DM-10) | M |
| JD25 | RS-04, SL-02 | Livevorschau der Schrift und beim Zeigen auf eine Kachel | S |
| JD25 | SL-01 | eingeklappte Seitenleiste mit Symbolen, spaltenweise Breite | S |
| JD25 | PR-01 | Druckvorschau zoomen und verschieben | S |
| JD25 | KB-16, LG-03 | Hilfe (F1), Beschreibungen in den QuickInfos aller Befehle in fünf Sprachen | M |
| JD31 | SH-272 | Benutzerdefinierte Beschriftung 1–3 (Konfigurations-Mechanik) | S |
| Umzug | SH-G09 | Symbolsatz als eigenes Repository, Submodule in JFDiagrammer und JFNetworker | S |
| neu | TX-02, SS-07 | Textbearbeitung mit Formaten (Läufe, Tabstopps, Nummerierung, Rechts-nach-links, Blocksatz) | L |
| neu | UI-18, UI-13 | Optionen anschließen (Livedynamik, Verbinder teilen/mit löschen, Rad zoomt, Zoom zentrieren, Einheiten, Entwicklermodus …; Minisymbolleiste mit ZF-11) | M |
| neu | UI-34 | Menüband-Anzeige: reduzieren, automatisch ausblenden, Touch-Modus, QuickInfos mit Beschreibung | M |
| neu | SL-01, AB-01 | Andocken oben (`lib/ui/dock.rs`) | S |
| neu | SS-06 | Schrift je Schriftsystem (asiatisch, komplex) | S |

Kleinere Reste, die in JD15 offen blieben: PG-07 Tage und Wochen (mit JD33), FX-06 RAND flüchtig, KB-06
Enter/Umschalt+Enter-Auswahl, SS-39 UIVisibility (die SP-12-Trennlinie BeginGroup kam mit JD27).

## 1. Dateiformate, Import und Export

### 1.1 Visio-Formate ab 2013 (OPC/XML, „VSDX-Familie“)

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| DF-01 | `.vsdx` lesen | P1 | fertig | dit samples, corpus (Z2/Z3/Fav: 0 Warnungen), viewer.uis | – |
| DF-02 | `.vsdx` schreiben | P1 | fertig | dit roundtrip (deterministisch, 2. Schreiben bytegleich, DEFLATE), edit_save.uis; Visio-Gegenproben JD5/JD7 | – |
| DF-03 | Unbekanntes erhalten | P1 | fertig | dit samples (Extras an ihrem Platz, fremde Teile/Beziehungen), dit roundtrip samples + corpus modellgleich | – |
| DF-04 | `.vsdm` | P2 | fertig | macros.uis (Hinweis, Datei › Info, Speichern als .vsdx fragt: ohne Makros / als .vsdm / Abbrechen), status_formats.uis; dit vdx (Makro-Rundlauf), dit rels, roundtrip vsdm | Visio-Gegenprobe von JD16 offen |
| DF-05 | `.vstx`/`.vstm` | P2 | fertig | templates_own.uis (Vorlage → neue Zeichnung, Als Vorlage speichern); dit vdx (.vstm: die neue Zeichnung behält die Makros), roundtrip vstx/vstm | Visio-Gegenprobe von JD16 offen |
| DF-06 | `.vssx` | P1 | fertig | stencils.uis, stencils_favorites.uis, my_shapes.uis, status_formats.uis; dit stencils, roundtrip „new stencil masters“ | – |
| DF-07 | `.vssm` | P2 | fertig | status_formats.uis (öffnet in der Seitenleiste); dit samples, roundtrip vssm, vdx (Makro-Rundlauf .vssm) | Visio-Gegenprobe von JD16 offen |
| DF-09 | Dokumenteigenschaften | P2 | teilweise | xml_formats.uis (Datei › Info zeigt und ändert den Titel, gespeichert und wieder geöffnet); dit vdx (props) | benutzerdefinierte Eigenschaften in der Oberfläche, Datum nach Region, „Geändert“/„zuletzt geändert von“ beim Speichern; Visio-Gegenprobe von JD16 offen |
| DF-10 | Fenster- und Ansichtszustand | P2 | teilweise | xml_formats.uis (Zoom aus der Datei); dit vdx (windows), roundtrip (Zeichenfenster) | „Arbeitsbereich speichern“ abschaltbar, Verbindungspunkte-Anzeige, Schablonen neben der Zeichnung öffnen (fs.user); Visio-Gegenprobe von JD16 offen |
| DF-11 | Kommentare-Teil | P2 | fertig | comments.uis (speichern, wieder öffnen), comments_legacy.uis (ältere Anmerkungen jd20-anmerkungen.vsdx), io comments::tests (Rundlauf, wie Visio es schreibt, Nichtverstandenes bleibt Bytes, Grenzen), core comments::tests (annotations), dit samples/comments; Visio-Gegenprobe (Visio 16, 2026-12-02): liest unsere Kommentare mit Ziel, Zeit und Erledigt, speichert unsere Einträge zeichengleich; die Annotation-Zeilen der älteren Versionen verwirft Visio beim Speichern, wir behalten sie | – |
| DF-12 | Datenverbindungen-Teile | P2 | fertig | dit data (Rundlauf von connections.xml, recordsets.xml und den ADO-Datenteilen, Paket wie Visio es schreibt: Visio_RowID, RefreshConflict, AutoLinkComparison, unbekannte Attribute; Aktualisieren gespeichert; Nichtverstandenes bleibt Bytes; feindliche Teile), io data::tests; die Daten zeigt der Bereich Externe Daten ohne Dateizugriff (data_import_xlsx.uis); Visio-Gegenprobe (Visio 16, 2026-11-27): öffnet ohne Rückfrage, erkennt die Bindungen und Shape-Daten, speichert die Teile wie wir; Visios eigene Datenteile und seine Neuspeicherung lesen wir (dit data/visio-stale) | – |
| DF-14 | Eingebettete Medien | P1 | teilweise | PNG/JPEG/GIF/BMP lesen, schreiben, zeichnen: pictures.uis, dit render/pictures, roundtrip „new pictures“ | TIFF, EMF, WMF, SVG und OLE-Vorschaubilder nur als Platzhalter gezeichnet (gelesen und geschrieben werden sie) |
| DF-15 | Robustheit | P1 | fertig | file_broken.uis (beschädigte Datei auf der Kommandozeile meldet sich), file_open_modes.uis (Durchsuchen: Meldung sofort); dit xml, limits, zip, refs, rels (Grenzen, ZIP64, Bomben) | – (der Detailtext aus vsdx::Error ist englisch) |

### 1.2 Ältere XML-Formate 2003–2010

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| DF-20 | `.vsx` lesen | P2 | fertig | xml_stencil.uis (.vsx in der Seitenleiste, Master ablegen); dit vdx | Visio-Gegenprobe von JD16 offen |
| DF-21 | `.vdx` lesen | P2 | fertig | xml_formats.uis (.vdx öffnen, Speichern schreibt .vsdx, wieder öffnen); dit vdx (Rundlauf, feindliche Dateien, Grenzen) | Visio-Gegenprobe von JD16 offen |

### 1.3 Binärformate (nur Import)

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| DF-30 | `.vss` importieren | P2 | teilweise | binary_stencil.uis (.vss in der Seitenleiste, Hinweis „umgewandelt“, Master ablegen); dit vss (Container, Streams, feindliche und abgeschnittene Dateien, Korpus, Rundlauf nach .vssx), vss/sample | Visio-Gegenprobe von JD17 offen; binäre Mastersymbole (die App zeichnet eigene), NURBS- und Polylinien-Zeilen, Bilder (Fremdobjekte), Ebenen der Masterseite, Seiten-Abschnitte (Lineal/Raster, Layout, Druck); Version 6 (Visio 2000/2002) |
| DF-34 | Lokaler Testkorpus Binärformate | P2 | teilweise | dit vss/corpus und vss/compare (`context/files/SWDB_DE` per Hochwandern oder `JFD_VSS_CORPUS`, Visios .vssx daneben per `JFD_VSS_REFERENCE`; fehlen sie, übersprungen) | Korpus nur Version 11 und nur Schablonen: Version 6 und binäre Zeichnungen fehlen |

### 1.4 Export („Speichern unter“ und „Exportieren“)

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| EX-01 | PDF | P1 | teilweise | export.uis; dit export/pdf (Text eingebettet, ToUnicode, Lesezeichen, Links, Hintergrundseiten, Seitenbereich) | Auswahl als Bereich, Barrierefreiheits-Tags, PDF/A, Dokumenteigenschaften außer Titel |
| EX-03 | SVG | P1 | fertig | export.uis; dit export/svg (Pfade, Text, Verläufe, Schraffuren, Transparenz, Shape-Daten als Attribute, Links) | – |
| EX-04 | PNG | P1 | teilweise | export.uis (96/150/300/eigene dpi, transparent); dit export/png | Auflösung „Quelle“, Größe wählen, Hintergrundfarbe, Farbtiefe, Interlace, Bereich = Auswahl (nur „Als Bild kopieren“ nimmt die Auswahl) |
| EX-05 | JPEG | P2 | teilweise | export.uis (Qualität); dit export/jpeg | Hintergrundfarbe, Bereich = Auswahl |
| EX-07 | EMF | P2 | fehlt | – | alles (JD25) |
| EX-09 | Webseite | P2 | fehlt | Format in der Liste grau | alles (JD25) |
| EX-11 | Als Vorlage/Schablone speichern | P1 | fertig | templates_own.uis (`.vstx`), status_formats.uis (`.vssx`), dit roundtrip „new stencil masters“, templates | – |
| EX-12 | Shape-Bericht exportieren | P2 | teilweise | reports_output.uis (Excel-Arbeitsmappe, CSV, Webseite), reports.uis (Tabellen-Shape), codectest --sheet (XLSX- und CSV-Schreiber) | XML-Ausgabe (Visios XML-Berichtsformat ist nicht dokumentiert) |
| EX-14 | Kopieren in die Zwischenablage | P1 | teilweise | export.uis (Seite/Auswahl als PNG+DIB oder SVG-Text), edit_group.uis (app-interne Zwischenablage) | eigenes Format über die System-Zwischenablage (zwischen Fenstern), EMF, Text für andere Programme, Bild + SVG in einem Vorgang |
| EX-15 | Drucken | P1 | fertig | print.uis (Seite einrichten, Kacheln, Vorschau) | – (Windows druckt als Raster 300 dpi; Vektor JD25) |
| EX-16 | Daten exportieren | P2 | fertig | reports_output.uis (Datei › Exportieren › Daten exportieren: alle Seiten als CSV und XLSX) | – |

### 1.5 Import

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| IM-01 | Bilder einfügen | P1 | teilweise | pictures.uis (PNG, BMP, GIF), dit roundtrip „new pictures“ (JPEG), picture_tools.uis | TIFF, WebP (JD52: Zuschneiden, Helligkeit/Kontrast, Transparenz über Bildtools › Format) |
| IM-02 | SVG einfügen | P2 | fehlt | Bild aus Datei nimmt nur png/jpg/gif/bmp | alles (JD25) |
| IM-05 | Daten importieren | P2 | fertig | data_import_xlsx.uis (Blatt, Schlüssel), data_import_csv.uis (Semikolon, Windows-1252, Dezimalkomma, ohne Kopfzeile), data_refresh_conflict.uis (erneut lesen), orgchart_import_csv.uis und orgchart_import_xlsx.uis (Quelle des Organigramm-Assistenten, AS-01); CSV und .xlsx in P2, ODBC/SQL grau (P3, F6) | – |
| IM-06 | Einfügen aus der Zwischenablage | P1 | teilweise | paste_special.uis (Text → Textfeld, Bild, eigene Shapes, Inhalte einfügen mit Formatwahl, Als Link) | SVG einfügen; eigene Shapes aus einem anderen Fenster/Programmlauf (kein Systemformat) |
| IM-08 | Verbundene Zeichnung aus CSV | P2 | fertig | data_text_drawing.uis (Komma, mehrzeiliger Text, Shape-Daten, X/Y, Probleme je Zeile, Ebenen-Layout, geklebte Verbinder, Rückgängig, neue Seite), io textdraw::tests (Tab, Semikolon, sep=, Kommentar-Überschriften, Einheiten, feindliche Texte, Layout, Aufbau); Feldfolge nach UG Kap. 21, ohne Visio-Gegenprobe | – |
| IM-10 | XLSX-Leser | P2 | fertig | lib/sheet_io (`cargo test -p jflib-sheet-io --lib`: Blätter, Namen, Tabellen, Shared Strings, alle Zelltypen, Datumssysteme, strict OOXML, feindliche Mappen), codectest --sheet (Bomben, Tiefe, Grenzen mit Zeitschranke), data_import_xlsx.uis | – |

## 2. Dokumentmodell

### 2.1 Dokument

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| DM-01 | Dokument als Ganzes | P1 | fertig | core tests::pages_backgrounds_masters_styles; dit samples (EventList, Teile für Kommentare/Daten, Einstellungen, Farben, Schriften); edit_save.uis („Zeichnung2“) | – |
| DM-02 | Rückgängig/Wiederholen | P1 | fertig | edit_shapes.uis (je Geste ein Schritt), qat.uis (Name des Schritts), orgchart_styles.uis (Organigramm-Stil wechseln), core tests::transaction_undo_redo_cells, merge_drag_steps, glue_tests::undo_takes_a_whole_gesture_back | – (fest 500 Stufen; die Option „Rückgängig-Stufen“ wirkt nicht) |
| DM-03 | Einstellungen im Dokument | P1 | teilweise | canvas_snap.uis (Dialog Ausrichten und Kleben: Ausrichten, Kleben, dynamisches Gitter, an Raster / Führungslinien), edit_view.uis | Speichern im Dokument (DocumentSettings Snap/Glue werden nur erhalten), übrige Einrast- und Klebeziele (Geometrie, Ziehpunkte, Scheitelpunkte), Stärke, Einrastwinkel, Schutz (DM-11) |
| DM-04 | Standard-Formatvorlagen | P1 | fertig | core ops::tests::new_shapes_take_the_documents_default_styles; file_open_modes.uis (TopPage beim Öffnen); dit roundtrip/new (Default*Style, TopPage geschrieben); io tests::text_only_is_top_left | – |
| DM-05 | Schriften und Farben | P1 | fertig | dit render/text/substitution, render/fills/colour-index; Hinweisleiste „Ersetzte Schriften“ (Probe) | – |
| DM-06 | Dateigröße verringern | P2 | fehlt | – | alles (JD25) |
| DM-07 | Persönliche Informationen entfernen | P2 | fehlt | – | alles (JD25) |
| DM-09 | Schreibgeschützt öffnen | P1 | fertig | file_open_modes.uis (Kästchen in Datei › Öffnen, Titel „[Schreibgeschützt]“, Strg+S führt zu Speichern unter, die Datei wird nie geschrieben) | – |
| DM-10 | Automatisch wiederherstellen | P2 | fehlt | Option „AutoWiederherstellen“ vorhanden, ohne Wirkung | alles (JD25) |
| DM-11 | Dokumentschutz | P2 | fehlt | – | alles (JD25) |

### 2.2 Seiten

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| PG-01 | Vordergrundseiten | P1 | fertig | pages.uis, page_setup_ribbon.uis, viewer.uis (Seiten mit eigener Größe/Maßstab), designs.uis (Design je Seite), core pagesetup::tests::a_new_page_takes_the_settings_of_the_active_one | – |
| PG-02 | Hintergrundseiten | P1 | fertig | pages.uis („Hintergrund-1“, Zuweisung), viewer.uis, dit render/pages/background, refs/background-cycle, page_backgrounds.uis („VHintergrund-n“) | – |
| PG-03 | Seiten verwalten | P1 | teilweise | pages.uis (einfügen, duplizieren, umbenennen, löschen, Dialog neu anordnen, Zählung) | Umordnen durch Ziehen der Register (`ui.tabs` kann es nicht); „Neue Seite“ hinter der aktuellen (Nutzerentscheidung offen) |
| PG-04 | Seitengröße | P1 | fertig | page_setup_ribbon.uis, page_formats.uis (34 Formate im Dialog: ISO A/B, JIS B, Umschläge, Executive, Government, ANSI A–E, ARCH A–E) | – |
| PG-05 | Automatische Größe | P1 | fertig | page_setup_ribbon.uis; core pagesetup::tests::the_page_grows_by_tiles_to_the_right_and_up, the_page_shrinks_back_when_a_tile_is_empty | – |
| PG-06 | Zeichnungsmaßstab | P1 | fertig | print.uis, network_rack.uis (1:20), page_formats.uis (Architektur, Bauingenieurwesen); dit render/pages/scale | – |
| PG-07 | Maßeinheiten | P1 | teilweise | panes_edit.uis, page_formats.uis (km, yd, mi, Pica, Cicero, Didot im Dialog und in Größe und Position); core tests::units_codes_and_conversion | Tage und Wochen (Zeitachsen) in Oberfläche und Eingabe |
| PG-08 | Seitenfarbe und -schatten | P2 | fertig | smoke.uis (Seitenschatten), page_shadow.uis (Option Seiten › Seitenschatten anzeigen), page_backgrounds.uis (Seitenfarbe über Hintergrund und Hintergrundfarbe) | – |
| PG-09 | Hintergründe (Galerie) | P2 | fertig | page_backgrounds.uis; core background::tests | – (sieben eigene Motive, vom Nutzer abgenommen; Visio 16 ersetzt und entfernt sie, Gegenprobe 2026-12-02; die Zelle hinter Visios „Hintergrundfarbe“: Handprüfung) |
| PG-10 | Rahmen und Titel | P2 | fertig | page_borders.uis; core background::tests, core field::tests (Seitenzahl auf der Hintergrundseite) | – (sieben eigene Motive, vom Nutzer abgenommen; Visio 16 ersetzt und entfernt sie und zeigt Datum und Seitenzahl, Gegenprobe 2026-12-02; das Datum ist `NOW()` beim Einfügen, unsere Anzeige rechnet es beim Öffnen nicht neu) |
| PG-11 | Seiten-Layout und Routing | P1 | fertig | structures_layout.uis, page_formats.uis (Platzierungsstil, Richtung, Tiefe, Spiegeln) | – (PlaceFlip-Bits nach Annahme, Visio-Gegenprobe) |
| PG-12 | Seiten-Shape-Daten und -Zellen | P2 | fertig | dit samples, roundtrip (Seitenblatt mit Property/User/Hyperlink gelesen, erhalten, Formeln), page_shape_data.uis (Shape-Daten und Link der Seite ohne Auswahl) | – (Aktionen der Seite im Kontextmenü nicht eigens) |
| PG-13 | Seiten-Ansichtszustand | P2 | fertig | page_view_state.uis (gelesen, nur geänderte Seiten geschrieben; unveränderte Datei byteweise gleich) | – (ViewScale −2, Seitenbreite, wird wie −1 als Anpassen gelesen) |
| PG-14 | Seitengröße am Rand ziehen | P2 | fertig | page_edge.uis; core pagesetup::tests::an_edge_drag_resizes_one_side_and_keeps_ruler_coordinates | – |

### 2.3 Ebenen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| LY-01 | Ebenen je Seite | P1 | fertig | layers.uis; core tests::layers | – |
| LY-02 | Ebeneneigenschaften | P1 | fertig | layers.uis (Sichtbar, Drucken, Aktiv, Sperren, Einrasten, Kleben, Farbe + Transparenz, Anzahl); core tests::layers_print_and_show, render::layer_tests (Darstellung der Ebenenfarbe, in Visio 16 geprüft) | – |
| LY-03 | Zuordnen und Automatik | P1 | fertig | layers.uis (Ebene zuweisen); core instance::tests::place_brings_the_masters_layers, ops::tests::paste_on_another_page_brings_the_layers | – |
| LY-04 | Ebene löschen | P1 | fertig | layers.uis (Rückfrage, Shapes anderer Ebenen bleiben) | – |
| LY-05 | Nach Ebene auswählen | P2 | fertig | select_by_type.uis (nach Ebene, „Keine Ebene“), panes_layers.uis (aus dem Bereich) | – |

### 2.4 Master, Schablonen und Formatvorlagen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| MS-01 | Master | P1 | fertig | dit stencils (Namen, IDs, BaseID/UniqueID, Icon, Prompt, Hidden …), stencils.uis, dit corpus | – |
| MS-02 | Instanzen und Vererbung | P1 | fertig | stencils_drop.uis (Master einmal im Dokument), master_window.uis (Dokument-Master im Master-Fenster: beide Instanzen folgen, eine Undo-Stufe), core instance::tests::import_copies_once_and_maps_styles, instance::master_edit::tests::a_master_edited_as_a_page_comes_back_with_its_instances, tests::inheritance_master_style_default | – |
| MS-04 | Schnell-Shapes | P1 | fertig | stencils.uis (oben, Trennlinie), stencils_favorites.uis (Umordnen per Ziehen) | – |
| MS-05 | Dokumentschablone | P2 | fertig | master_window.uis (Weitere Shapes › Dokumentschablone anzeigen, Master-Shape bearbeiten), master_props.uis (Shape hineinziehen, Master-Eigenschaften, einen benutzten Master löscht sie nicht) | – |
| MS-06 | Eigene Schablonen | P1 | fertig | stencil_edit.uis (neu, Shape von der Seite hineinziehen, Master-Eigenschaften, Neues Master-Shape, Rückfrage beim Schließen), master_props.uis (Speichern unter), stencils_favorites.uis, my_shapes.uis; io stencil_own::tests | – (der Ordner „Meine Shapes“ in den Dokumenten nur in Fensterläufen, headless im Speicher) |
| MS-07 | Metrische und US-Varianten | P2 | fertig | templates.uis (US-Einheiten, Letter), dit templates (beide Fassungen), Schablonen `_m`/`_u` | – („Weitere Shapes“ folgt der Region, nicht dem Maßsystem der Zeichnung) |
| MS-09 | Master-Eigenschaften | P1 | fertig | stencil_edit.uis (Name, QuickInfo), master_files.uis (Suchbegriffe, Symbolgröße, Abgleich über Namen; Visio 16 liest sie, 2026-12-08), master_props.uis (Typ Füllmuster, Symbol automatisch aus); io stencil_own::tests::props_change_the_language_and_the_fields_that_followed | – (die Seitenleiste zeigt Kacheln jeder Symbolgröße gleich groß) |
| MS-10 | Instanz und Master im Detail | P1 | fertig | core instance::tests::place_adjusts_beyond_eight_times_the_scale, formula::tests::inherited_formula_runs_in_the_instance; dit stencils/network/rack/range-of-eight | – (Bogenzellen A/B werden nicht umgerechnet) |
| MS-11 | Muster als Master | P2 | teilweise | master_props.uis (Füllmuster gekachelt in Shape formatieren), master_files.uis (zentriert; Visio 16 zeichnet beide gleich, 2026-12-08); core render::patterns::tests | Linienende und Füllmuster „nicht skaliert“ wie skaliert gezeichnet (in Visio nicht gemessen); die Muster-Master stehen in Shape formatieren, nicht in den Menüs Linie/Füllung des Menübands |
| MS-08 | Formatvorlagen | P2 | teilweise | gelesen, vererbt, geschrieben (core tests::inheritance_*); Nach Typ auswählen › Formatvorlage (select_by_type.uis); master_props.uis (Formatvorlage definieren mit Formatierung des gewählten Shapes, Formatvorlage… nur Füllung, Format des Masters verwenden) | die Formate einer Formatvorlage über die Format-Dialoge ändern (statt dessen übernimmt sie die des gewählten Shapes); Regel beim Einfügen ohne eigenen Check |

### 2.5 Shapes, Geometrie und Gruppen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SP-01 | Shape-Arten | P1 | teilweise | 2D/1D/Gruppen/Fremdobjekte/Führungslinien: edit_*.uis, pictures.uis, edit_view.uis; context_jd15.uis (Dialog Shape-Name: Name und Name universell) | Führungspunkte; Anzeige „Sheet.n“ statt „Blatt.n“ (Entscheidung offen, siehe oben) |
| SP-02 | Geometrie darstellen | P1 | fertig | dit render/geometry (alle Zeilenarten, mehrere Abschnitte mit NoFill/NoLine/NoShow), render/corpus; core geometry-Tests, render::fill_tests (Messwerte aus Visio 16: offene Pfade, Pfeilspitzen, Texthintergrund, DisplayMode, Schraffuren) | – |
| SP-03 | Transformation | P1 | fertig | edit_shapes.uis, edit_golden.uis; core ops::tests::every_grip_keeps_the_opposite_edge, rotate_about_a_centre, set_pin_leaves_the_shape_in_place, lock_bits_follow_the_lock_names | – |
| SP-04 | Steuerpunkte | P1 | fertig | status_model.uis (ziehen, Rückgängig); glue_control.uis (JD21: Ethernet-Abzweig klebt am Router, folgt ihm, bleibt beim Verschieben des Busses, QuickInfo, Lösen, Rückgängig); structures_callout.uis; core ops::tests::control_points_write_cells_as_visio_does, pointglue::tests (klebt wie Visio: LOC(PNT(..)), Connect von Controls.Row_k; folgt; Rückgängig; Ziel gelöscht); dit pointglue (Rundlauf, folgt nach dem Lesen); Visio-Gegenprobe JD21 offen (JD21-glue.vsdx) | – |
| SP-05 | Scheitelpunkte bearbeiten | P1/P2 | fertig | status_model.uis (ziehen, Strg+Klick fügt ein); shapeops_frame.uis (JD21: der Rahmen folgt der Geometrie); glue_vertices.uis (JD21: mehrere mit Umschalt ziehen und löschen, Bogengriff, Exzentrizitätsgriffe, Freihand zurücknehmen); core ops::tests::vertices_move_insert_delete_with_closing_rows, ops::arcs::tests, shapeops::tests::frame_follows_vertex_edits, frame_follows_a_shape_with_an_arc | – |
| SP-06 | Gruppen | P1 | fertig | edit_group.uis (gruppieren, aufheben, Unterauswahl); groups_behavior.uis (JD21: Elemente zuerst, DontMoveChildren, Ablegen in die Gruppe, Gruppentext); core ops::tests::group_inside_a_group_and_setatref, turning_and_flipping_a_group_takes_its_members_along, groups::tests (the_ungroup_warning, an_instance_made_plain_and_ungrouped, dropping_into_a_group_needs_both_cells) | – (Warnung vor dem Aufheben: Master-Instanz und Formeln, die die Gruppe nennen; Visio-Gegenprobe jd21-gruppen.vsdx) |
| SP-07 | Stapelreihenfolge | P1 | fertig | edit_group.uis; core ops::tests::reorder_front_back_forward_backward | – |
| SP-08 | Shape-Operationen | P2 | teilweise | shapeops_union.uis, shapeops_combine.uis, shapeops_fragment.uis, shapeops_intersect.uis, shapeops_subtract.uis (Start › Anordnen › Gruppieren › Vorgänge bis JD23); dit shapeops (Bögen bleiben Bögen, Rundlauf der Zeilen und Formeln, gestreckt); core shapeops::tests (Rechtecke, Ellipsen, gedreht, gespiegelt, Gruppen, Löcher, leeres Ergebnis); geom tests (region) | Verbinden, Trimmen, Versatz, Kurve anpassen, benutzerdefiniertes Anpassen; Visio-Gegenprobe der Zeilen und Formeln (jd21-vorgaenge.vsdx) |
| SP-09 | Bilder als Shapes | P1 | teilweise | pictures.uis (Bild-Shape, drehbar, gespeichert); dit render/pictures (ImgOffset/ImgWidth); picture_tools.uis | SVG als Vektor (JD52: Zuschneiden, Helligkeit, Kontrast, Gamma, Transparenz) |
| SP-10 | Führungslinien und -punkte | P1 | teilweise | edit_view.uis (aus dem Lineal, Shapes rasten ein), canvas_guides.uis (Ansicht › Führungslinien aus, Nach Typ auswählen, Entf, Rückgängig) | per Klick wählen, verschieben, drehen; Kleben und Mitnehmen; Führungspunkte; per Größe und Position; Ausrichten legt Führungslinien an |
| SP-11 | Shape ändern | P2 | teilweise | groups_change_shape.uis (Galerie, einzeln und mehrere, Text, Größe, Verbinder, Rückgängig); dit groups (Rundlauf: Text, Daten, ReplaceCopyCells, Klebung); core replace::tests (Sperrzellen, ReplaceCopyCells, nicht ersetzbare Shapes, Container) | Kommentare und Datenverknüpfungen (JD18) bleiben beim alten Shape-ID; Galerie ohne Vorschaubilder; Visio-Gegenprobe jd21-gruppen.vsdx |
| SP-12 | Intelligente Shapes | P1 | fertig | actions_menu.uis (Actions-Zeilen im Kontextmenü, Formel wirkt, Rückgängig), actions_flyout.uis (JD27: FlyoutChild als Untermenü, BeginGroup als Trennlinie), network_rack.uis (Höheneinheiten); dit render/geometry/sections | – |
| SP-13 | Shape-Daten beim Ablegen abfragen | P2 | fertig | data_ask_drop.uis (Ablegen aus Favoriten, Duplizieren, Einfügen, Strg+Umschalt+Ziehen; OK schreibt, Abbrechen behält, Rückgängig) | – |
| SP-14 | Verschieben ohne Raster und Feinschritte | P1 | fertig | status_model.uis (Pfeil = Rasterschritt, Umschalt = 1 px, Alt-Ziehen frei) | – |
| SP-15 | Gruppe öffnen | P2 | fertig | groups_open.uis (isolierte Ansicht auf der Zeichenfläche: Mitglieder wählen, verschieben, Zeichnen, Ziehen von der Seite und aus der Schablone, Schließen passt den Rahmen an, Doppelklick OPENGROUPWIN) | – (eigenes Fenster bewusst nicht: siehe groups_view.rs) |
| SP-16 | Ausrichtungsrahmen aktualisieren | P2 | fertig | shapeops_frame.uis (Gruppe um ein herausgeschobenes Mitglied, Rückgängig); core shapeops::tests::alignment_box_of_a_group | – |
| SP-17 | Grenzfälle Gruppen | P2 | teilweise | core groups::tests::a_guide_and_its_shape_only_together (Führungslinie und angeklebte Shapes nur gemeinsam) | In Gruppe umwandeln (Metadateien liegen nur als Bytes vor, ohne EMF/WMF-Leser); Bitmaps drehen mit (Visio ab 2010 dreht Bilder, die alte Regel nicht übernommen) |

### 2.6 Format: Linie, Füllung, Schatten, Effekte

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| FM-01 | Linie | P1 | teilweise | format.uis (Stärke, Strich), Shape formatieren (Farbe, Transparenz, Abschluss, Eckenrundung), dit render/lines | Ecken-Verbindungstyp, Doppel-/Dreifachlinie (gezeichnet einfach), Verlaufslinie, nur 8 der 23 Strichmuster angeboten |
| FM-02 | Linienenden | P1 | fertig | status_model.uis (Pfeile-Menü), Shape formatieren (45 Enden × 7 Größen), dit render/lines/arrows, arrow-sizes; core render::style::tests::every_arrow_has_a_shape | – (eigene Enden über Muster-Master: MS-11, JD50) |
| FM-03 | Füllung | P1 (einfarbig), P2 | teilweise | P1-Teil fertig: format.uis (einfarbig, Transparenz, keine); dit render/fills zeichnet Verläufe und Muster | nur P2-Teil: Verläufe und Muster einstellen |
| FM-04 | Schatten | P2 | fertig | format.uis, format_shadow.uis; core render::jd22_tests, shadow_tests (Messwerte aus Visio 16: was den Schatten wirft, ShapeShdwShow, Vergrößerung 0, Innenschatten), formula::theme_tests | – (Innenschatten ohne Voreinstellung im Aufgabenbereich; weiche und transparente im PDF als Rasterbild; Werte und Bild in Visio 16 geprüft) |
| FM-07 | Format übertragen | P1 | fertig | format_painter.uis | – |
| FM-08 | Farbwähler | P1 | fertig | format.uis (Designfarben mit Abstufungen, Variantenfarben, zuletzt verwendet, Weitere Farben, keine Füllung) | – |
| FM-09 | Format wiederholen | P2 | fertig | format_repeat.uis | – |

### 2.7 Text und Felder

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| TX-01 | Shape-Text | P1 | fertig | edit_text.uis (F2, Lostippen, Doppelklick, Textwerkzeug), file_options.uis (Eingabetaste beendet, Umschalt+Eingabe neue Zeile); LockTextEdit (ops.rs) | – |
| TX-02 | Formatierter Text | P1 | teilweise | dit render/text/runs, bullet; text_dialog.uis | Bearbeiten macht Läufe zu einem Format; Tabstopps, Nummerierung, Rechts-nach-links |
| TX-03 | Textblock | P1 | teilweise | text_dialog.uis (9 Ausrichtungen, Ränder, Hintergrund), text_vertical.uis, core ops::tests::text_block_frame_moves_and_sizes | Textblock auf der Zeichenfläche verschieben, Größe ändern, drehen (kein Werkzeug) |
| TX-04 | Textausrichtung beim Drehen | P1 | fertig | dit render/transform/text-flipx, text-flipy, text-angle, render/text/txtangle | – |
| TX-05 | Textfelder | P1 | fertig | edit_text.uis (Textwerkzeug), text_vertical.uis | – |
| TX-06 | Felder im Text | P1 | fertig | fields.uis (auch Feld davor, erstes Feld gelöscht, Feld ohne Text), text_pages.uis, network_rack_dimension.uis; core field::tests; dit fields (Feldzeilen in der Reihenfolge, in der Visio zählt; in Visio 16 geprüft); io tests::stencil_text_fields (Felder in Schablonen) | – |
| TX-07 | Rechtschreibprüfung | P2 | fertig | spell_editor.uis (Wellenlinien, Vorschläge, AutoKorrektur), spell_lang.uis; spelltest rich.uis (RT_SPELL); spell tests::autocorrect_list, autocorrect_caps | – |
| TX-08 | Suchen und Ersetzen | P1 | fertig | find.uis, text_pages.uis | – |
| TX-09 | Schriftersatz | P1 | fertig | dit render/text/substitution; Hinweisleiste (Probe); Designschriften über THEMEVAL (core formula::tests::themed_values) | – (Auffälligkeit 5) |
| TX-10 | Tabstopps und Textlineal | P2 | teilweise | format_tabs.uis (Lineal: setzen, Art, verschieben, entfernen; Dialog Text › Tabstopps) | je Absatz verschiedene Tabstopps (Lineal und Dialog bearbeiten die erste Zeile), echte Tab-Abstände im Bearbeitungsfeld |

### 2.8 Verbinder, Kleben, Routing und Layout

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| CN-01 | Verbindungspunkte | P1 | fertig | beim Verbinden sichtbar (edit_connect.uis), Ansicht › Verbindungspunkte; glue_cpoint.uis (JD21: Verbindungspunkt-Werkzeug hinzufügen, verschieben, Art nach außen wirkt, löschen, Rückgängig); core glue_tests::connection_points_turn_with_the_shape, pointglue::tests::the_connection_point_tool_adds_moves_and_deletes_points; dit pointglue (Art im Rundlauf); benannte Punkte (Zeilen mit N: Top, Right …): glue_named.uis (Werkzeug: hinzufügen als Row_n, löschen, Rückgängig), core glue::named_tests (geerbt, gelöscht, eigene, gemischt), dit namedpoints, Visio-Gegenprobe 2.12.; Wege an Punkten wie Visio 16 (Seite, Ecke, knapp innerhalb, außerhalb, mit Richtung): core route_points::tests | – |
| CN-02 | Statisches Kleben | P1 | fertig | dit edit (statisch an Punkten), draw_tools.uis; glue_targets.uis (JD21: an Führungslinie, Scheitelpunkt, Shape-Ziehpunkt; folgt); core glue_tests::static_glue_writes_visio_cells_and_follows, pointglue::tests (Anker, Führungslinien); dit pointglue; an benannte Punkte (ToCell Connections.Right.X): glue_named.uis (kleben, folgen, umkleben, lösen), core glue::named_tests, dit namedpoints, Visio-Gegenprobe 2.12.; Visio-Gegenprobe JD21 offen | – |
| CN-03 | Dynamisches Kleben | P1 | fertig | edit_connect.uis (ganzes Shape, grüne Enden, folgt), canvas_glue.uis (Strg schaltet statisch/dynamisch, mit dem Verbinder-Werkzeug und beim Ziehen eines Endes); core glue_tests::dynamic_glue_*; das Ende läuft wie in Visio 16 zum Verbindungspunkt auf seiner Seite: core route_points::tests (p6), dit pointroutes, data_text_drawing.uis | – |
| CN-04 | Dynamischer Verbinder | P1 | fertig | edit_connect.uis, edit_golden.uis, route_segment.uis (Mittelpunkte und Scheitelpunkte: Segment verschieben, Stummel und Versatz am Ende, Form bleibt beim Bewegen, Knick per Strg+Klick hinzufügen, Entf entfernt, Verbinder zurücksetzen); Verbinder rechtwinklig/gerade/gebogen/zurücksetzen (core glue_tests::styles_straight_and_curved, a_fixed_route_keeps_its_corners, route_edit::tests); dit route (Weg von Hand nach dem Lesen gehalten) | – |
| CN-05 | Routing um Hindernisse | P1 | fertig | edit_golden.uis, structures_layout.uis, route_styles.uis (Seite einrichten: Stil und Richtung, Verbinder-Verhalten: Weg), route_permeable.uis; core glue_tests::routes_never_cross_obstacles, a_hundred_obstacles, the_page_scale_and_spacing_count, route_styles::tests (alle Stile in allen Richtungen, Durchlässigkeit); (JD21v) core route_styles::visio_tests (alle 23 Stile × zehn Lagen und 34 eigene Fälle gegen Visio 16: Wege, ConFixedCode; Hindernisse nur platzierbare Shapes wie Visio: obstacles_against_visio; Verbinder an denselben Shapes auseinander: spreading_against_visio); dit route (eine Seite je Stil, Rundlauf); Enden an Verbindungspunkten und frei wie Visio 16: core route_points::tests (1265 von 9158 gemessenen Wegen; alle zusammen 8752 gleich), dit pointroutes; Gegenprobe 3.12.: 60 von 60 Wegen gleich; Abstand an den Enden und zu Hindernissen nach den Pfeilenden des Verbinders wie Visio 16 (1,8 × Pfeillänge, NetLab 0,264 in; Berichtslinien ohne Pfeil halbe AvenueSize): core glue_tests::the_line_ends_of_a_connector_count, route_styles::tests::org_chart_cards_close_together_take_half_the_avenue_size; Gegenprobe visio-obst-2: 76 von 100 Wegen wie Visio | – (Umwege um Hindernisse: Visios Seite und späte Rückkehr nicht immer getroffen; mit Pfeilenden am Verbinder wählt Visio bei gleich langen Wegen und engem Platz manchmal die andere Seite: 5850 von 6368 Punkt-Fällen gleich; Pfeil-Verbinder zwischen Karten 10 mm übereinander: Visio halbiert den Abstand, wir gehen herum) |
| CN-06 | Linienübergänge | P2 | fertig | JD21v wie Visio in der Geometrie der Verbinder beim Verlegen: jumps.uis (anzeigen, Stil, Größe, Richtung, je Verbinder, Export), dit jumps (alle Codes und Stile, Rundlauf, SVG, PNG; --compare-visio-jumps), core jumps::tests (Visios Zeilen jedes Stils und beider Richtungen, Partner gewinnen/verlieren, Steigungen, Löschen, Wege ohne Sprünge, große Seite); Visio-Gegenprobe JD21v: Visio zeigt unsere Sprünge ungeöffnet, neu verlegt 126 von 135 Verbindern gleich (Codes 4/5: Visio-Eigenheit direkt nach dem Öffnen) | – |
| CN-07 | AutoVerbinden | P1 | fertig | structures_arrows.uis, structures_arrows_overlap.uis (Pfeile, Klick, Ziehen, Schalter), autoconn_quick.uis (Schnell-Shapes-Leiste, Livevorschau halbtransparent, Klick) | – |
| CN-08 | Automatisch einfügen | P2 | fertig | autoconn_split.uis (aus der Schablone und von der Seite, Ausrichten, Platz schaffen, Rückgängig, Option aus), autoconn_page.uis (PageShapeSplit), autoconn_multi.uis (Leuchten beim Ziehen); core autoconn::tests (split, insert, Zellen) | – |
| CN-09 | Automatisch löschen | P2 | fertig | autoconn_heal.uis (Heilen, Ende des Flusses, Option aus); core autoconn::tests (Text bleibt, mehrdeutig, Ketten, Schleifen) | – |
| CN-10 | Verbinderwerkzeug-Automatik | P2 | fertig | autoconn_tools.uis (Kette aus der Schablone mit aktivem Verbinder) | – |
| CN-11 | Verbinder-Werkzeug „einmal“ | P2 | teilweise | autoconn_tools.uis (Kontextmenü „Einen Verbinder zeichnen“, danach Zeigertool) | die Minisymbolleiste (JD22) hängt CONNECTOR_ONCE ein |
| CN-12 | Linien statt Verbinder | P1 | fertig | draw_tools.uis; core glue_tests::a_line_keeps_its_form, freeform_glues_and_keeps_its_form, arc_is_a_quarter_ellipse_that_glues | – |
| CN-13 | Seite neu layouten | P2 | teilweise | layout_relayout.uis, layout_options.uis; core layout::tests (alle Stile und Richtungen, Zyklen, Teile, feste Shapes, Container, Determinismus) | Organigramm-Stil nicht im Dialog (Organigramme ordnet Organigramm › Neu layouten an, JD28), PlaceFlip/ShapePlaceFlip und ShapePlaceStyle je Shape, Abstand Linie zu Linie beim Layout; Regeln teils angenommen (Visio-Gegenprobe JD21) |
| CN-14 | Auto-Ausrichten und -Abstand | P2 | fertig | layout_position.uis (Automatische Ausrichtung und Abstände mit Livevorschau, Automatischer Abstand, Abstandsoptionen), shell_commands.uis (Automatisch ausrichten); core layout::tests::align_space_* | – |
| CN-15 | Verbindungsmodell | P1 | fertig | dit edit (Connect-Einträge und Formeln bleiben, Enden folgen nach dem Lesen), edit_save.uis | – |
| CN-16 | Shapes verbinden | P1 | fertig | structures_arrows.uis (Auswahlreihenfolge, Kurvenverbinder aus der markierten Kachel), autoconn_tools.uis (Einfügen › Verbinder zeichnet den markierten Verbinder-Master) | – |
| CN-17 | Layout-Verhalten je Shape | P1 | fertig | structures_layout.uis; Router lässt ObjType 4 aus | – |

### 2.9 Container, Listen, Swimlanes, Beschriftungen, Legenden

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| ST-01 | Container | P1 | fertig | structures_container.uis; core structure::tests (membership_follows_moves, container_carries_its_members, overlapping_containers_both_take_a_shape); dit structures | – |
| ST-02 | Containerformat | P1 | fertig | structures_styles.uis (14 Stile als Galerie mit Livevorschau, Kopfzeilenstile je Stil, Einfügen › Container), structures_categories.uis (erforderliche/ausgeschlossene Kategorien, Kategorien des Shapes), structures_container.uis, context.uis, status_ribbon_3.uis; dit stencils (stencils/structure/container/styles: 14 Stile × Kopfzeilenstile); Visio-Gegenprobe JD21 offen | – |
| ST-03 | Randmitglieder | P2 | fertig | groups_boundary.uis (auf die Kante gezogen, Container breiter, verschoben, Rückgängig); dit groups (Relationships 7–10 Rundlauf); core structure::tests::boundary_members_follow_their_edge | – (Visio-Gegenprobe jd21-gruppen.vsdx: Erkennung, Mitte auf der Kante) |
| ST-04 | Listen | P1 | fertig | structures_list.uis; core structure::tests::lists_keep_order, structure_functions (LISTORDER) | – |
| ST-05 | Swimlanes | P1 | fertig | structures_cff.uis, context_jd15.uis (Bahn davor/danach einfügen); dit structures | – |
| ST-06 | Beschriftungen | P1 | fertig | structures_callout.uis; core structure::tests::callouts_follow_their_target; Lösen/Anheften über den Steuerpunkt (structures.rs `callout_point`) | – |
| ST-08 | Legende für Datengrafiken | P2 | fertig | data_graphics_edit.uis (senkrecht und waagerecht, je ein Rückgängig-Schritt), dit datagraphics, core datagraphic::tests | – |
| ST-09 | Zählende Legende | P2 | fertig | network_devices.uis (zählt, wächst und schrumpft) | – |

### 2.10 Daten

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| DA-01 | Shape-Daten | P1 | fertig | panes_edit.uis (Zahl, feste Liste); Bereich kennt alle 8 Typen (pane_data.rs); Werte über `Engine::user_set` | – |
| DA-02 | Shape-Daten definieren | P1 | fertig | panes_edit.uis (Shape-Daten definieren, mehrere Shapes) | – |
| DA-04 | Datenverknüpfung | P2 | teilweise | data_import_xlsx.uis (Quelle anbinden, Schlüssel, Spalten umbenennen/umtypisieren/ordnen, Quelle umbenennen und entfernen), data_drag_row.uis (Zeile auf ein Shape, auf die leere Fläche mit und ohne gewählten Master, mehrere Zeilen, Verknüpfung aufheben), data_link.uis (automatisch über Spaltenabgleich), core data::tests | Spalten ausblenden (Visios Format kennt dafür kein Feld, das wir kennen); mehrere Zeilen auf ein Shape gezogen: nur die erste |
| DA-05 | Daten aktualisieren | P2 | fertig | data_refresh_conflict.uis (alle und einzeln, Intervall, Quelle neu wählen, fehlende Zeile, eigener Wert, gelöst mit Rückgängig), core data::tests (Schlüssel, Reihenfolge, doppelte Schlüssel, überschreiben), dit data (Aktualisieren gespeichert); in Visio nur von Hand prüfbar: Visio fragt vor dem Aktualisieren mit einem Sicherheitshinweis. Handprüfung 2026-11-29 mit einer Datei des alten Schreibers (ohne _Visio_RowID_): „???“, behoben (Zeilen-IDs immer, FileName der Arbeitsmappe; dit data/parts/row-id, data/parts/file-name; visio_check: Visio liest die Zeilen sofort); erneute Handprüfung ausstehend | – |
| DA-07 | Datengrafiken | P2 | teilweise | data_graphics.uis, data_graphics_edit.uis, dit datagraphics, core datagraphic::tests, Visio-Gegenprobe (visio_check) | Mehrfachbalken und Torte als Datenleiste; Überschrift-Elemente nur gelesen und behalten, nicht angeboten; der Rahmen (visDGShowBorder) wird gespeichert, nicht gezeichnet; Farben nur aus einer Palette; Visio 16 erkennt Text- und Datenleisten-Elemente (Gegenprobe 2026-11-27), Symbolsätze und Farbe nach Wert zeichnet und behält es, listet sie aber nicht als Elemente (ihre Speicherung lässt sich nur aus einer in Visios Oberfläche angelegten Datei ermitteln); Visios eigene Legende baut für unsere Grafiken nichts |
| DA-08 | Datengrafik-Felder | P2 | fertig | data_graphics.uis (Bereich Datengrafikfelder, Galerie, Position, Konfigurieren) | – |
| DA-09 | Shape-Berichte | P2 | teilweise | reports.uis, reports_output.uis, core report::tests, io report::tests, dit reports; Codes, Summen und Kriterien mit Visios Berichts-Add-on geprüft (Gegenprobe 2026-11-27) | XML-Ausgabe; Flussdiagramm-, Organigramm-, Raum- und Fenster/Türen-Berichte (Berichtsdefinitionen fehlen; die Organigramm-Karten haben seit JD28 Shape-Daten); Untershapes von Master-Instanzen und Hintergrundseiten zählen nicht; Tabellen-Shape bis 2000 Zeilen |
| DA-10 | Diagramm überprüfen | P2 (Prüfen) | fehlt | Vorlagen bringen Regelsätze mit (dit templates), Prüfen gibt es nicht | alles (JD24) |
| DA-11 | Organigramm-Daten | P2 | fertig | orgchart_import_csv.uis (Shape-Daten je Person, Fotos, verknüpft und Alle aktualisieren), orgchart_register.uis (Exportieren als CSV), orgchart_size_photos.uis (Mehrere Bilder); core orgchart::tests (Tabelle lesen, prüfen, bauen, zurück als Tabelle) | – |
| DA-13 | Bericht aktualisieren | P2 | fertig | reports.uis (Kontextmenü „Bericht aktualisieren“, ein Rückgängig-Schritt), reports_output.uis (über die Verknüpfung zum mitgelieferten Bericht); Ebene „Bericht“ | – |

### 2.11 Hyperlinks, QuickInfos und Kommentare

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| HL-01 | Hyperlinks | P1 | fertig | hyperlink.uis, text_pages.uis; dit export/pdf/links, svg/links | – |
| HL-02 | Hyperlinkbasis | P2 | fertig | link_base.uis (Datei › Info, Relativen Pfad für Hyperlink verwenden, ein relativer Link hinter der Basis), a11y_save.uis; dit a11y/roundtrip | – |
| HL-03 | QuickInfo am Shape | P2 | fertig | screen_tip.uis (Einfügen › QuickInfo, Zeigen, Rückgängig, Speichern/Öffnen), a11y_save.uis; dit a11y/xml; core a11y::tests::comment_cell | – |
| HL-04 | Kommentare | P2 | fertig | comments.uis: an Shape (erstes ausgewähltes = Anker) und Seite, Autor aus Optionen › Allgemein, Zeit (UTC in der Datei, Ortszeit in der Anzeige), Antworten (Verlauf je Ziel, bleibt nach dem Speichern), Bearbeiten, Erledigt, einzelne Einträge löschen, je ein Rückgängig-Schritt; Tag am Shape (ein-/ausblendbar, steht in der Datei) öffnet den Bereich, Klick auf das Ziel zeigt das Shape; Löschen und Kopieren des Shapes nehmen die Kommentare mit (wie Visio); Gegenprobe siehe DF-11; wie Visios Oberfläche den Verlauf zeigt, steht in der Handprüfung 6 | – |
| HL-06 | Link-Verlauf | P2 | teilweise | link_history.uis (Seiten mit Ansicht, Alt+Pfeil, Seitenmenü), link_base.uis (Dokumente) | eine verknüpfte Zeichnung, die die App nicht lesen darf (PERMISSIONS fs.user: nicht vom Nutzer geöffnet), zeigt weiter der Dateimanager statt sie zu öffnen (Entscheidung offen, JD20) |

### 2.12 Designs (Themes), Varianten und Schnellformatvorlagen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| TH-01 | Theme-Modell | P1 | fertig | dit designs (Teile, Rundlauf, Golden), core design-Tests, formula::theme_tests (Messwerte aus Visio 16: Farben der Stillisten, FillColor2, tint/shade, Verläufe, Muster, monotone Varianten, QuickStyleType) | – |
| TH-02 | Designs anwenden | P1 | fertig | designs.uis (alle Seiten, Seite, Live-Vorschau, neue Shapes, Undo); dit designs/apply (THEMEGUARD, Sperren) | – |
| TH-03 | Eigene Designs | P1 | fertig | designs.uis (NetLab, Kontur, Kontrast; vom Nutzer abgenommen) | – |
| TH-04 | Varianten | P1 | fertig | designs.uis, dit designs/variant | – |
| TH-05 | Farben, Effekte, Verbinder, Verzierung | P2 | fertig | theme_parts.uis, theme_colors.uis, theme_embellishment.uis; dit designs/parts | – (keine Live-Vorschau in diesen Galerien; eigene Farbsätze als nummeriertes Farbschema, in Visio 16 geprüft, dort nicht unter „Benutzerdefiniert“) |
| TH-06 | Schnellformatvorlagen | P2 | fertig | format.uis (Variantenstile, Matrix, Golden format_quick), shell_commands.uis | – |

### 2.13 ShapeSheet: Abschnitte

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SS-01 | Shape-Transformation | P1 | fertig | dit render/transform; core ops::tests; edit_shapes.uis | – |
| SS-02 | 1D-Endpunkte | P1 | fertig | dit render/transform/1d; core glue_tests | – |
| SS-03 | Linienformat | P1 | teilweise | dit render/lines (Muster, Kappen, Rundung, Transparenz, Enden) | CompoundType wird einfach gezeichnet |
| SS-04 | Füllformat und Schatten | P1 (Füllung), P2 | fertig | dit render/fills; core render::shadow_tests (auch Innenschatten) | – |
| SS-05 | Verlaufseigenschaften + Verlaufsstopps | P2 | teilweise | dit render/fills/gradients, export/pdf/fills/shadings | rechteckige und Pfad-Verläufe als radial genähert, Linienverläufe genähert, keine Oberfläche |
| SS-06 | Zeichen (Character) | P1 | teilweise | dit render/text (Läufe, fett/kursiv, Unterstreichung, Durchstreichung, Hoch/Tief, Case, FontScale) | asiatische und komplexe Schrift samt Größe |
| SS-07 | Absatz (Paragraph) | P1 | teilweise | dit render/text (Einzüge, Abstände, Ausrichtung, Aufzählung) | Blocksatz/verteilt wird linksbündig gezeichnet, Rechts-nach-links, BulletFont/-größe |
| SS-08 | Tabstopps | P2 | fertig | dit roundtrip (Abschnitt bleibt erhalten), format_tabs.uis; core render::jd22_tests | – (in Visio 16 geprüft: fünf Stopps, Zellen ab `Position0`) |
| SS-09 | Textblockformat | P1 | fertig | dit render/text/valign, background, vertical | – |
| SS-10 | Texttransformation | P1 | fertig | dit render/text/txtangle; core ops::tests::text_block_frame_moves_and_sizes | – |
| SS-11 | Textfelder (Field) | P2 | fertig | fields.uis; core field::tests | – |
| SS-12 | Ereignisse | P2 | teilweise | Datei: diagram_core formula (EventXFMod/_XFTRIGGER werden ausgewertet) | EventDblClick, EventDrop … werden in der App nicht ausgeführt |
| SS-13 | Bildeigenschaften | P2 | teilweise | dit roundtrip (Abschnitt bleibt erhalten) | Helligkeit, Kontrast, Gamma … nicht angewandt |
| SS-14 | Fremdbild-Info | P1 | teilweise | dit render/pictures (ImgOffset/ImgWidth, Zuschnitt am Shape-Kasten) | ClippingPath (Zuschnitt per Pfad in Darstellung, PDF und SVG; S–M, JD23) |
| SS-15 | Schutz | P1 | teilweise | core ops::tests::lock_bits_follow_the_lock_names, move_shapes_subshapes_lines_and_locks, set_frame_locks_aspect_and_1d; graue Griffe | Schutz-Dialog; LockDelete, LockSelect, LockFormat, LockCustProp, LockCrop, LockReplace ohne Wirkung |
| SS-16 | Verschiedenes | P2 | teilweise | stencils_search.uis (ShapeKeywords); dit stencils/structure (HideText); NonPrinting/ObjType in der Darstellung | Comment als QuickInfo, NoObjHandles/NoCtlHandles, DropOnPageScale, Kalender |
| SS-17 | Gruppeneigenschaften | P1 | fertig | network_devices.uis (SVG-Gruppen mit SelectMode 0); groups_behavior.uis (SelectMode 2, DontMoveChildren, IsDropTarget/IsDropSource, IsTextEditTarget im Dialog Verhalten); dit groups (Rundlauf der Zellen); core groups::tests, glue_to_a_member_of_a_group (IsSnapTarget); DisplayMode in der Darstellung (dit render) | – |
| SS-18 | Klebeinfo | P1 | fertig | core glue_tests::static_glue_writes_visio_cells_and_follows, glue::tests::walk_preference_picks_the_sides; dit edit | – (WalkPreference ändert wie in Visio 16 keinen Weg eines dynamischen Verbinders, JD21v) |
| SS-19 | Shape-Layout | P1 | teilweise | ObjType, ShapeRouteStyle, ConFixedCode, Relationships wirken (structures_layout.uis, dit structures); ObjType und ShapeFixedCode im Seitenlayout (core layout::tests::fixed_and_unplaceable_shapes_stay); ShapeSplit, ShapeSplittable, ShapePlowCode wirken (core autoconn::tests::the_cells_decide, plowing_follows_the_cells, a_fixed_shape_stops_the_room_making); ConLineJumpCode/-Style/-DirX/-DirY (jumps.uis, dit jumps); ShapePermeableX/Y, ShapePermeablePlace, ConFixedCode 1/2, ConLineRouteExt (route_permeable.uis, route_styles.uis; core route_styles::tests::permeable_shapes_let_ways_through_one_way, a_layout_may_place_shapes_on_permeable_ones; dit route); (JD21v) ConFixedCode 6/0 (mit einem Ende am Verbindungspunkt 5/4) nach dem Verlegen wie Visio, Durchlässigkeit gegen Visio (core route_styles::visio_tests); Hindernisse nur platzierbare Shapes (ObjType mit Bit 1, Gruppen mit 8 über ihre Teile) wie Visio 16 (core route_styles::visio_tests::obstacles_against_visio) | ShapePlaceFlip/ShapePlaceStyle, DisplayLevel |
| SS-20 | Ebenenzugehörigkeit | P1 | fertig | layers.uis; dit render/fills/hidden-layer, two-layers | – |
| SS-21 | Theme-Eigenschaften | P2 | fertig | dit designs (foreign/mixed-numbers), render/pages/themed; core formula::tests::themed_values | – |
| SS-22 | Schnellformatvorlage | P2 | fertig | format.uis (Schnellformatvorlagen); core formula::tests::themed_values | – |
| SS-26 | Shape-ersetzen-Verhalten | P2 | fertig | dit roundtrip (Abschnitt bleibt erhalten), dit groups (Rundlauf); core replace::tests::the_masters_locks_and_copy_cells (ReplaceLockShapeData/Text/Format, ReplaceCopyCells) | – |
| SS-28 | Geometrie (mehrere Abschnitte) | P1 | fertig | dit render/geometry (alle Zeilenarten inkl. Spline, Rel*), core geometry-Tests | – |
| SS-29 | Verbindungspunkte | P1 | fertig | canvas_glue.uis (Type 1 ist kein Ziel, Prompt als QuickInfo); core glue_tests::connection_points_turn_with_the_shape, static_glue_* | – |
| SS-30 | Steuerelemente (Controls) | P1 | fertig | status_model.uis; glue_control.uis (CanGlue, Tip als QuickInfo); core ops::tests::control_points_write_cells_as_visio_does, pointglue::tests | – |
| SS-31 | Aktionen | P2 | fertig | actions_menu.uis (Menu, Checked, Disabled, Invisible; Klick führt Action aus), actions_flyout.uis (FlyoutChild, BeginGroup); core formula::tests::run_action_effects | – (Effekte wie GOTOPAGE ohne eigene Wirkung, FX-14) |
| SS-33 | Hyperlinks | P2 | fertig | hyperlink.uis (Beschreibung, Adresse, Unteradresse, Standard), übrige Zellen erhalten | – |
| SS-34 | Shape-Daten (Property) | P1 | fertig | panes_edit.uis (Typ, Format, Wert, Invisible), Shape-Daten definieren | – (Verify = SP-13, P2) |
| SS-35 | Benutzerdefinierte Zellen (User) | P1 | fertig | core formula::tests::parses_reference_forms, dit structures (msv*-Zellen), dit formulas | – |
| SS-36 | Scratch | P2 | fertig | core formula::tests::parses_reference_forms; dit formulas (Korpus) | – |
| SS-38 | Ebenen (Seite) | P1 | fertig | layers.uis | – |
| SS-39 | Seiteneigenschaften | P1 | teilweise | page_setup_ribbon.uis, canvas_glue.uis (InhibitSnap der Seite schaltet Raster, Führungslinien und dynamisches Gitter ab); core pagesetup::tests | UIVisibility ohne Wirkung |
| SS-40 | Seitenlayout | P1 | teilweise | RouteStyle, AvenueSize, LineToNode wirken (structures_layout.uis); PlaceStyle, PlaceDepth, AvenueSize, BlockSize, ResizePage, LineRouteExt wirken im Seitenlayout (layout_options.uis, core layout::tests::store_writes_the_page_cells); PageShapeSplit und PlowCode wirken (autoconn_page.uis); LineJumpCode/-Style, LineJumpFactorX/Y, LineToLineX/Y, PageLineJumpDirX/Y (jumps.uis, dit jumps); RouteStyle 0–22 mit Richtung, LineRouteExt, DynamicsOff wirken, LineAdjustFrom/To in Seite einrichten (route_styles.uis; core route_styles::tests; dit route); (JD21v) die Wege aller RouteStyles, auch an Verbindungspunkten (core route_points::tests), AvenueSize/2 als Stummel und Abstand wie Visio 16 (core route_styles::visio_tests) | PlaceFlip ohne Wirkung; LineAdjustFrom/To (Verbinder auseinanderziehen) und CtrlAsInput nur gespeichert |
| SS-41 | Druckeigenschaften | P1 | teilweise | print.uis (Ränder, Zentrieren, Kacheln, Papier, Ausrichtung, Skalierung) | Raster drucken; Druckeinrichtung gilt je Dokument statt je Seite |
| SS-42 | Lineal und Raster | P2 | teilweise | dit roundtrip (Abschnitt bleibt erhalten) | Rasterabstand/-dichte und Ursprung der Seite wirken nicht |
| SS-43 | Dokumenteigenschaften (Dokument-ShapeSheet) | P2 | teilweise | erhalten (dit samples/doc-sheet) | ohne Wirkung |
| SS-44 | Formatvorlagen-Eigenschaften | P2 | teilweise | dit roundtrip (Abschnitt bleibt erhalten) | EnableLine/Fill/TextProps, HideForApply ohne Wirkung |
| SS-46 | ShapeSheet-Fenster | P2 | fehlt | – | alles (JD23) |

### 2.14 Formel-Engine und Funktionen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| FX-01 | Formel-Parser | P1 | teilweise | core formula::tests::parses_* (Einheiten, Operatoren, Bezüge, Fehlerwerte) | lokalisierte Namen (nur universelle Schreibweise) |
| FX-02 | Auswertung und Neuberechnung | P1 | fertig | dit formulas (Orakel 96,85 % / 99,31 %, Wachstum linear); core formula::tests::recalc_*, cycles_do_not_crash, deep_chain_*, formula::text_tests (Text in Zahlenzellen wie Visio 16: `"1pt"`, `"1,5 mm"`, `#VALUE!`; Leser einer Zelle im Fehler bekommen ihren alten Wert) | – (Visio wertet im Text auch Bezüge und Funktionen aus, `"Width"`; INDEX liefert in User- und Prop-Zellen dort eine Zahl mit Einheit, hier den Text) |
| FX-03 | Vererbung | P1 | fertig | core tests::inheritance_*, formula::tests::style_formula_runs_in_the_shape, inherited_formula_runs_in_the_instance | – |
| FX-04 | Schutzmechanik | P1 | fertig | core formula::tests::user_set_guard_and_plain_cells, user_set_through_setatref, user_set_setatref_with_expression, run_action_setf_toggles | – |
| FX-05 | Einheiten | P1 | fertig | core tests::units_codes_and_conversion, formula::tests::parses_numbers_with_units; dit render/pages/scale | – |
| FX-06 | Mathe und Logik | P1 | teilweise | core formula::tests::math_functions, rounding_functions, logic_and_errors, index_and_lookup, rand_with_a_fixed_seed | RAND rechnet nur, wenn die Zelle neu berechnet wird (nicht flüchtig) |
| FX-07 | Geometrie | P1/P2 | teilweise | P1-Teil fertig: core formula::tests::points_and_information_functions, loctoloc_loctopar_and_angles, bound_function, nurbs_and_polyline_texts | nur P2-Teil: PATHLENGTH, POINTALONGPATH, ANGLEALONGPATH, DISTTOPATH, NEARESTPOINTONPATH, INTERSECTX/Y, SEGMENTCOUNT, GRAVITY |
| FX-08 | Farbe und Theme | P1 | fertig | core formula::tests::colour_functions, hsl_hue_sat_lum, tint_shade_msotint_blend, themeval_and_references_as_values | – |
| FX-09 | Text | P1/P2 | teilweise | P1-Teil fertig: core formula::tests::shape_text_and_text_sizes, text_functions, find_function, substitute_replace_rept | nur P2-Teil: FORMAT, FORMATEX, EVALTEXT nicht berechnet |
| FX-10 | Datum und Zeit | P2 | fertig | NOW (core field::tests::clock_file_and_properties); core formula::tests::date_functions_as_visio | – |
| FX-11 | Dokument- und Shape-Info | P2 | fertig | core formula::tests::shape_and_page_information, points_and_information_functions; field::tests | – |
| FX-12 | Struktur | P2 | fertig | core structure::tests::structure_functions | – (WALKGLUE rechnet der Router in glue.rs, nicht die Engine) |
| FX-14 | Aktionen ohne VBA | P2 | teilweise | core formula::tests::run_action_effects | App führt Effekte (OPENTEXTWIN, GOTOPAGE, HYPERLINK, DOCMD …) nicht aus |
| FX-16 | Formel-Editor | P2 | fehlt | – | alles (JD23) |

## 3. Oberfläche

### 3.1 Fenster, Start und Backstage

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| UI-01 | Hauptfenster | P1 | teilweise | tests/smoke.uis, tests/panes.uis, tests/templates.uis (Titel „ZeichnungN – JFDiagrammer“) | nur **eine** Zeichnung je Instanz (`app.opened: Option`), Neu/Öffnen ersetzt sie; kein Fensterwechsel |
| UI-02 | NetLab-Look | P1 | fertig | tests/options.uis (Hell/Dunkel per Token), tests/smoke.uis; bei 200 % Skalierung scharf (Probe) | – |
| UI-03 | Startbildschirm | P1 | teilweise | tests/backstage.uis, tests/templates.uis (Vorlagen in Datei › Neu), tests/edit_save.uis (Zuletzt verwendet in Öffnen) | kein Startbildschirm: die App startet immer mit „Zeichnung1“; Option „Startbildschirm …“ wird gespeichert, aber nirgends gelesen; Begrüßung, empfohlene Vorlagen + Zuletzt verwendet auf einer Seite, Angeheftet, Änderungsdatum fehlen |
| UI-04 | Vorlagen-Vorschau | P1 | fertig | tests/templates.uis, tests/backstage.uis, tests/file_templates.uis (Doppelklick auf eine Katalogkachel erstellt), tests/status_ribbon_3.uis | – |
| UI-05 | Neu | P1 | fertig | tests/templates.uis, tests/templates_own.uis, tests/file_templates.uis (Suche in fünf Sprachen), tests/file_open_modes.uis (Neu aus vorhandener Zeichnung) | – |
| UI-06 | Öffnen | P1 | teilweise | tests/backstage.uis, tests/edit_save.uis, tests/viewer.uis, tests/file_open_modes.uis (schreibgeschützt, als Kopie), tests/xml_formats.uis | Orte (JD25); Filter für Binär-, SVG- und DXF-Formate (P2/P3) |
| UI-07 | Informationen | P2 | fehlt | – | Info zeigt nur Version/Lizenzen; keine Dokumenteigenschaften, Datei verkleinern, Schutz … (JD25) |
| UI-08 | Speichern / Speichern unter | P1 | fertig | tests/edit_save.uis, tests/templates_own.uis, tests/file_save_as.uis (Dateitypen, zuletzt genutzte Ordner) | – |
| UI-09 | Drucken (Backstage) | P1 | fertig | tests/print.uis (Einzelheiten 3.15) | – |
| UI-11 | Exportieren | P1 | fertig | tests/export.uis (PDF, SVG, PNG, JPEG, Seiten, Zwischenablage), tests/file_save_as.uis (Dateityp ändern) | – (Webseite ist P2, EX-09; XPS P3) |
| UI-12 | Schließen, Info | P1 | fertig | tests/file_ask_save.uis (Rückfrage bei Schließen, Strg+W, Neu, Öffnen, Fenster schließen; Abbrechen), tests/backstage.uis (Info), aws.uis (AWS-Namensnennung in Info) | – |
| UI-13 | Optionen – Allgemein | P1 | teilweise | tests/options.uis (Hell/Dunkel), tests/status_ribbon_2.uis (Livevorschau aus), tests/file_options.uis („Keine QuickInfos“ wirkt), view_mini.uis (Option Minisymbolleiste) | QuickInfos „mit Beschreibung“ (Texte, UI-34), Startbildschirm (UI-03), Benutzername/Initialen (mit Kommentaren, JD20) |
| UI-14 | Optionen – Dokumentprüfung | P2 | fertig | spell_options.uis (Ausnahmen, AutoKorrektur-Optionen, Benutzerwörterbücher, Prüfer je Sprache), spell_editor.uis (Rechtschreibung während der Eingabe aus); spell tests::exceptions | – |
| UI-15 | Optionen – Speichern | P1 | teilweise | tests/options.uis, tests/templates_own.uis (Ort persönlicher Vorlagen), tests/file_options.uis (Standardspeicherort für Zeichnungen) | AutoWiederherstellen (DM-10, JD25) |
| UI-16 | Optionen – Sprache | P1 | teilweise | tests/lang_switch.uis (5 Sprachen ohne Neustart), tests/options.uis (Region); spell_lang.uis (Bearbeitungssprache, Korrektursprache je Text, JD20) | mehrere Bearbeitungssprachen mit Reihenfolge (eine seit JD20) |
| UI-17 | Optionen – Barrierefreiheit | P2 | fertig | a11y_options.uis (Tastenkombinationen in QuickInfos, QuickInfo-Format wie Allgemein, Prüfung in der Statusleiste) | – |
| UI-18 | Optionen – Erweitert | P1 | teilweise | tests/options.uis (Verbindungspfeile), tests/file_options.uis (Rückgängig-Tiefe ab der nächsten Zeichnung, Eingabetaste beendet Text), view_text_zoom.uis (Text-Zoom) | wirkungslos: Livedynamik, Verbinder teilen, Verbinder mit Shapes löschen, Rad zoomt, Auswahl beim Zoomen zentrieren, Maßeinheit, Entwicklermodus; ganz fehlend: Übergänge, mehr Griffe, Formel-Autovervollständigen, Freihand, Seitenansicht drehen, Warnungen, Visio-Daten in SVG, Speicherorte Schablonen |
| UI-19 | Menüband/Schnellzugriff anpassen | P2 | teilweise | tests/qat.uis (beliebige Befehle, Reihenfolge, Zurücksetzen) | unter dem Menüband, Import/Export (Menüband anpassen P3) |

### 3.2 Titelleiste, Registerzeile und Menüband allgemein

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| UI-30 | Schnellzugriff | P1 | fertig | tests/qat.uis, tests/status_ribbon.uis (QuickInfo „Rückgängig: Ausrichtung (Strg+Z)“), tests/status_ribbon_2.uis | – |
| UI-31 | Registerzeile | P1 | teilweise | tests/smoke.uis | Register Zeichnen, Daten, Prozess, Überprüfen, Entwicklertools (Entwicklermodus), Hilfe |
| UI-32 | Befehlssuche | P2 | fehlt | – | kein Feld in der Registerzeile (JD25) |
| UI-33 | Kommentare-Knopf | P2 | fertig | comments.uis (Knopf Kommentare rechts in der Registerzeile blendet den Bereich ein und aus) | – |
| UI-34 | Menüband-Verhalten | P1 | teilweise | tests/smoke.uis (DS, groß/klein), tests/status_ribbon_2.uis (schmales Fenster: nur Icons, Gruppen falten zu einem Knopf), tests/keytips.uis | Menüband reduzieren / automatisch ausblenden / nur Register, Touch-Modus, QuickInfos mit Beschreibung (nur Name + Kürzel), Kataloge mit Scrollpfeilen (Designs nur ▾-Menü) |
| UI-35 | Livevorschau | P2 | teilweise | tests/designs.uis, tests/status_ribbon_2.uis (abschaltbar) | nur Designs und Varianten; Schnellformatvorlagen, Effekte, Ausrichten, Layout, Container, Legenden, Schrift ohne |
| UI-36 | Kontextregister | P1 | teilweise | tests/structures_container.uis, tests/context.uis (Container, farbiger Kopf), tests/edit_text.uis (Text), tests/structures_cff.uis, tests/templates.uis (CFF), tests/orgchart_register.uis, tests/orgchart_drop.uis (Organigramm, farbiger Kopf, mit Karten oder aus der Vorlage), tests/timeline.uis (Zeitachse, farbiger Kopf, mit einer Zeitachse), tests/gantt.uis (Gantt-Diagramm), tests/calendar.uis (Kalender) | Bild (P2), Schablone bearbeiten (P2), Brainstorming/Symbol-Editor (P3); CFF-Register ohne farbigen Kopf (gewöhnliches Register) |
| UI-37 | Zugriffstasten | P1 | fertig | tests/keytips.uis | – (Backstage ohne Key-Tips, Menüs über Mnemonics) |

### 3.3 Register „Start“

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RS-01 | Einfügen (SK) | P1 | fertig | tests/paste_special.uis, tests/edit_group.uis (Duplizieren) | – |
| RS-02 | Ausschneiden / Kopieren | P1 | fertig | tests/edit_group.uis, tests/status_ribbon.uis | – |
| RS-03 | Format übertragen | P1 | fertig | tests/format_painter.uis | – |
| RS-04 | Schriftart, Schriftgrad | P1 | teilweise | tests/status_ribbon.uis (Georgia, 24 pt wirken, Dialog zeigt sie), tests/shell_commands.uis | Livevorschau; Liste = Design-, Dokument- und feste Familien (keine installierten) |
| RS-05 | Schriftgrad +/- | P2 | fehlt | – | kein Befehl (JD25) |
| RS-06 | F/K/U/Durchgestrichen | P1 | fertig | tests/format.uis (Fett), tests/status_ribbon.uis (Kursiv, Unterstrichen, Durchgestrichen) | – (P2-Rest: Durchgestrichen zeigt keinen Umschaltzustand) |
| RS-08 | Schriftfarbe | P1 | fertig | tests/status_ribbon.uis (Design-, Variant-, Standardfarben, Zuletzt verwendet, Farbe im Dialog) | – |
| RS-09 | DS Dialog „Text“ | P1 | fertig | tests/text_dialog.uis (mit Register Zeichen: Position, Groß-/Kleinschreibung, Skalierung, Zeichenabstand) | – (Tabstopps, Aufzählungszeichen sind P2) |
| RS-10 | Oben/Mittig/Unten | P1 | fertig | tests/status_ribbon.uis, tests/text_dialog.uis | – |
| RS-11 | Links/Zentriert/Rechts/Blocksatz | P1 | fertig | tests/format.uis, tests/status_ribbon.uis | – |
| RS-12 | Einzug, Aufzählung, Text drehen | P2 | teilweise | tests/text_dialog.uis (Einzug im Dialog) | Knöpfe im Menüband, Aufzählungszeichen, Text drehen (JD22/JD25) |
| RS-13 | Zeigertool | P1 | fertig | tests/smoke.uis, tests/status_ribbon.uis (Strg+1) | – |
| RS-14 | Verbinder | P1 | fertig | tests/edit_connect.uis, tests/status_ribbon.uis (Strg+3, bleibt aktiv) | – |
| RS-15 | Text | P1 | fertig | tests/edit_text.uis, tests/status_ribbon.uis (Strg+2) | – |
| RS-16 | Zeichentools | P1 | fertig | tests/draw_tools.uis, tests/status_ribbon.uis (Bleistift, Linie) | – |
| RS-17 | Verbindungspunkt-Werkzeug | P2 | fertig | glue_cpoint.uis (Start › Tools › Verbindungspunkt, Strg+Umschalt+1) | – |
| RS-18 | Textblock-Werkzeug | P2 | fehlt | – | (JD22) |
| RS-19 | Schnellformatvorlagen | P2 | teilweise | tests/format.uis, tests/shell_commands.uis | nur im Bereich Shape formatieren, keine Galerie im Menüband; „Designs zulassen“ |
| RS-20 | Füllung | P1 | fertig | tests/format.uis | – |
| RS-21 | Linie | P1 | fertig | tests/format.uis, tests/shell_commands.uis, tests/status_ribbon.uis (13 Pfeil-Schnellwahlen) | – |
| RS-22 | Effekte | P2 | teilweise | tests/format.uis (Schatten im Bereich) | kein Effekte-Menü im Menüband; Spiegelung, Leuchten usw. (P3) |
| RS-23 | DS Shape formatieren | P1 | fertig | tests/panes.uis, tests/format.uis | – |
| RS-24 | Ausrichten | P1 | fertig | tests/shell_commands.uis (Automatisch ausrichten), tests/status_ribbon.uis (Links ausrichten zum Anker) | – |
| RS-25 | Positionieren | P1 | fertig | layout_position.uis (Automatischer Abstand, Automatische Ausrichtung und Abstände, Abstandsoptionen, Weitere Verteilungsoptionen, Seitenumbrüche verschieben/vermeiden, Diagramm drehen), tests/status_ribbon.uis (Horizontal verteilen), tests/edit_shapes.uis (Drehen/Spiegeln) | – |
| RS-26 | Vordergrund / Hintergrund | P1 | fertig | tests/edit_group.uis | – |
| RS-27 | Gruppieren | P1 | fertig | tests/edit_group.uis; groups_add_remove.uis (Zu Gruppe hinzufügen, Aus Gruppe entfernen, Kontextmenü) | – |
| RS-28 | Shape ändern | P2 | fertig | groups_change_shape.uis (Start › Bearbeiten › Shape ändern: Schnell-Shapes der aktiven Schablone, Schablonen aufklappbar) | – |
| RS-29 | Suchen | P1 | fertig | tests/find.uis | – |
| RS-30 | Ebenen | P1 | fertig | tests/layers.uis | – |
| RS-31 | Markieren | P1 | teilweise | tests/qat.uis, tests/edit_group.uis (Lasso), tests/select_by_type.uis, tests/canvas_guides.uis (Führungslinien nach Typ) | Nach Typ: OLE und Freihand |

### 3.4 Register „Einfügen“

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RE-01 | Neue Seite | P1 | fertig | tests/pages.uis | – (offen: Entscheidung „hinter aktueller Seite oder am Ende“) |
| RE-02 | Bilder | P1 | fertig | tests/pictures.uis | – |
| RE-06 | Container | P1 | teilweise | tests/structures_container.uis, tests/status_ribbon_2.uis (leer einfügen) | 6 statt 14 Stile; Menü statt Katalog mit Vorschau |
| RE-07 | Beschriftung | P1 | teilweise | tests/structures_callout.uis, tests/status_ribbon_2.uis (ohne Auswahl) | 6 statt 14 Stile (fehlen u. a. Unterstrich, Klammer/Rechteck mit Zeiger, Keil, Ellipse mit Zeiger, Gedankenwolke, ovale Sprechblase, Tropfen, Zickzack, schräges Etikett); Menü statt Katalog |
| RE-08 | Verbinder | P1 | fertig | tests/status_ribbon_2.uis (schaltet das Werkzeug ein) | – |
| RE-09 | Link | P1 | fertig | tests/hyperlink.uis | – |
| RE-10 | Textfeld | P1 | fertig | tests/text_vertical.uis, tests/edit_text.uis | – |
| RE-11 | QuickInfo | P2 | fehlt | Befehl grau (cmds_later) | (JD20) |
| RE-13 | Feld | P1 | fertig | tests/fields.uis | – |
| RE-14 | Symbol | P2 | fertig | symbol.uis | – (JD52: 20 Zeichen, zuletzt verwendete zuerst, Weitere Symbole mit Bereichen und Zeichencode; auch unter Einfügen › Text) |

### 3.6 Register „Entwurf“

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RW-01 | Ausrichtung | P1 | fertig | tests/page_setup_ribbon.uis | – |
| RW-02 | Format | P1 | fertig | tests/page_setup_ribbon.uis, tests/page_formats.uis (Umschläge und Behördenformate im Menü Größe) | – |
| RW-03 | Automatisch anpassen | P1 | fertig | tests/page_setup_ribbon.uis | – |
| RW-04 | DS Seite einrichten | P1 | fertig | tests/page_setup_ribbon.uis, tests/print.uis, tests/panes.uis | – (Inhalt 3.15) |
| RW-05 | Designkatalog | P1 | fertig | tests/designs.uis, tests/status_ribbon_2.uis (eigenes Design speichern) | – (eigene Designs statt Visios Gruppen, V3) |
| RW-06 | Varianten | P1 | fertig | tests/designs.uis, theme_parts.uis, theme_embellishment.uis | – (ob Visio 16 „Schriftarten“ im Menü hat, ist unbestätigt) |
| RW-07 | Hintergründe | P2 | fertig | page_backgrounds.uis | – |
| RW-08 | Rahmen und Titel | P2 | fertig | page_borders.uis | – |
| RW-09 | Seite neu layouten | P2 | fertig | layout_relayout.uis (Menü mit Livevorschau), layout_options.uis (Weitere Layoutoptionen) | – |
| RW-10 | Verbinder (Layout) | P1 | fertig | tests/status_ribbon_2.uis (Rechtwinklig, Gerade, Gebogen), tests/edit_connect.uis, tests/jumps.uis (Linienübergänge anzeigen; Stil über Seite einrichten wie Visio) | – |
| RW-11 | DS Layout und Routing | P1 | fertig | tests/structures_layout.uis | – |

### 3.7 Register „Daten“

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RD-02 | Benutzerdefinierter Import | P2 | fertig | data_import_xlsx.uis, data_import_csv.uis (Datenauswahl-Assistent; ODBC/SQL grau, P3) | – |
| RD-03 | Alle aktualisieren | P2 | fertig | data_refresh_conflict.uis (Alle aktualisieren, Daten aktualisieren..., Intervall, nach Aktualisierung automatisch verknüpfen) | – |
| RD-04 | Datengrafik-Katalog | P2 | fertig | data_graphics.uis (Keine, Text, Datenleisten, Symbolsätze, Farbe nach Wert; Kacheln gerendert) | – |
| RD-05 | Position, Konfigurieren | P2 | fertig | data_graphics.uis | – |
| RD-07 | Legende einfügen | P2 | fertig | data_graphics_edit.uis | – |
| RD-08 | Fenster Shape-Daten, Externe Daten, Datengrafikfelder | P1 | fertig | tests/panes.uis, tests/panes_edit.uis, data_import_xlsx.uis (Fenster „Shape-Daten“ und „Externe Daten“), data_graphics.uis (Datengrafikfelder) | – |
| RD-09 | Daten verknüpfen | P2 | fertig | data_link.uis | – |
| RD-10 | Erweiterte Datengrafiken | P2 | fertig | data_graphics_edit.uis (Neu, Bearbeiten, Umbenennen, Duplizieren, Löschen, Shapes mit dieser Grafik auswählen) | – |

### 3.8 Register „Prozess“

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RP-01 | Teilprozess neu erstellen | P2 | fehlt | – | Register fehlt (JD24) |
| RP-02 | Mit vorhandenem verknüpfen | P2 | fehlt | – | (JD24) |
| RP-04 | Diagramm überprüfen | P2 | fehlt | – | (JD24; Vorlagen bringen Regelsätze schon mit) |
| RP-05 | Problem ignorieren | P2 | fehlt | – | (JD24) |
| RP-06 | Problemfenster | P2 | fehlt | – | (JD24) |

### 3.9 Register „Überprüfen“, „Ansicht“, „Entwicklertools“, „Hilfe“

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RU-01 | Rechtschreibung (F7) | P2 | fertig | spell_dialog.uis (Ändern, Alle ändern, Ignorieren, Hinzufügen, Löschen, Rückgängig, Auswahl zuerst), spell_lang.uis (Sprache je Lauf) | – |
| RU-03 | Barrierefreiheit überprüfen | P2 | fertig | a11y_check.uis (Bereich, Befunde, Schnellkorrekturen, Rückgängig), a11y_save.uis, reading_order.uis (Lesereihenfolge festlegen); dit a11y; core a11y::tests | – |
| RU-04 | Sprache | P2 | fertig | spell_lang.uis (Auswahl im Editor, ganze Shapes, Rückgängig, Speichern/Öffnen), spell_visio.uis; core lang::tests | – |
| RU-05 | Kommentare | P2 | fertig | comments.uis (Überprüfen › Kommentare: Neuer Kommentar, Kommentarbereich, Tags anzeigen; Neuer Kommentar auch im Shape-Menü) | – |
| RU-06 | Shape-Berichte | P2 | fertig | reports.uis (Register Überprüfen › Berichte, Dialog Berichte) | – |
| RA-01 | Präsentationsmodus | P2 | fertig | view_present.uis | – |
| RA-02 | Lineal, Seitenumbruch, Gitternetz, Führungslinien | P1 | fertig | tests/panes.uis (Gitternetz, Lineal), tests/edit_view.uis, tests/status_ribbon_2.uis, tests/canvas_guides.uis (Führungslinien aus: nicht gezeichnet, kein Einrasten, keine neue aus dem Lineal) | – |
| RA-03 | Aufgabenbereiche | P1 | teilweise | tests/panes.uis, tests/shell_commands.uis | Zeichnungsexplorer, Ebenen, Kommentare, Probleme (alle P2: JD22/JD20/JD24) |
| RA-04 | DS Lineal und Gitternetz | P2 | fertig | view_rulers.uis, view_visio_file.uis; core pagesetup::tests::the_ruler_and_grid_cells_read_with_visios_defaults_and_written_once | – (Zellen in Visio 16 geprüft) |
| RA-05 | Zoom, An Fenster anpassen, Seitenbreite | P1 | fertig | tests/shell_commands.uis, tests/viewer.uis, tests/status_ribbon_2.uis | – |
| RA-06 | Dyn. Gitter, Verbindungspfeile, Verbindungspunkte | P1 | fertig | tests/edit_view.uis, tests/structures_arrows.uis, tests/status_ribbon_2.uis, tests/canvas_snap.uis (Verbindungspunkte aller Shapes, Pixelprüfung) | – |
| RA-07 | DS Ausrichten und Kleben | P1 | teilweise | tests/canvas_snap.uis (Dialogstarter und Alt+F9 öffnen den Dialog; OK übernimmt, Abbrechen nicht) | übrige Ziele (Geometrie, Ziehpunkte, Scheitelpunkte …), Kleben-Ziele, Einraststärke, im Dokument speichern (DM-03; JD22) |
| RA-08 | Neues Fenster, Anordnen, Wechseln | P2 | fehlt | – | (JD25) |
| RA-09 | Add-Ons (Array, Nummerieren) | P2 | fertig | tools_number.uis, tools_array.uis, tools_dimension.uis (Ansicht › Add-Ons); core tools::tests; Zeichnung drucken nach Bereichen ist P3 | – |
| RX-03 | ShapeSheet anzeigen | P2 | fehlt | – | Register fehlt (JD23) |
| RX-04 | Zeichentools, Vorgänge, Gruppieren | P1 | teilweise | tests/draw_tools.uis, tests/edit_group.uis (im Register Start); shapeops_union.uis (Vorgänge, JD21: in Start › Anordnen › Gruppieren) | Register Entwicklertools (JD23); Verbinden, Trimmen, Versatz (SP-08) |
| RX-05 | Shape-Name | P2 | fehlt | – | (JD23) |
| RX-06 | Verhalten | P2 | fehlt | – | (JD23) |
| RX-07 | Schutz | P2 | fehlt | – | (JD23) |
| RX-08 | Neue Schablone (metrisch/US) | P2 | teilweise | Weitere Shapes › Neue Schablone (metrisch): stencil_edit.uis | kein Register Entwicklertools |
| RX-09 | Dokumentschablone, Zeichnungsexplorer, Masterexplorer | P2 | teilweise | Dokumentschablone über Weitere Shapes (master_window.uis), Zeichnungsexplorer über Ansicht › Aufgabenbereiche mit Menüs für Master und Formatvorlagen (master_props.uis) | kein Register Entwicklertools; kein Masterexplorer |
| RH-01 | Hilfe (F1) | P2 | fehlt | – | kein Register, kein F1 (JD25) |

### 3.10 Kontext- und Vorlagenregister

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| RK-01 | Container-Tools › Format | P1 | fertig | tests/structures_container.uis, tests/status_ribbon_3.uis (Ränder, Automatische Größe, Stile, Kopfzeile, Sperren, Inhalt auswählen) | – |
| RK-02 | Bildtools › Format | P2 | fertig | picture_tools.uis, core ops::picture::tests (picture_corrections, crop_and_replace) | – (JD52: Anpassen mit Helligkeit, Kontrast, Bildkorrekturoptionen, Automatischer Ausgleich, Bilder komprimieren; Linie, Effekte; vor/zurück, Drehen, Zuschneiden; Zellen Brightness, Contrast, Gamma, Transparency, Blur, Sharpen, Denoise, ImgOffsetX/Y, ImgWidth/Height; Visio 16 liest sie, sein PNG-/SVG-Export zeigt nur Transparenz; PDF und SVG von JFDiagrammer ohne die Korrekturen) |
| RK-03 | Funktionsübergreifendes Flussdiagramm | P1 | fertig | tests/structures_cff.uis, tests/templates.uis, tests/status_ribbon_3.uis, tests/cff_register.uis, dit structures (cff/direction, cff/reorient, cff/copy) | – (JD52: Einfügen › Seite mit Rückfrage, Ausrichtung auch für ein vorhandenes Flussdiagramm, Richtung von links/rechts, Ränder, Formatvorlage als Menü mit vier Looks statt Visios Katalog) |
| RK-04 | Organigramm | P2 | teilweise | orgchart_register.uis (Layout, Abstand, Verschieben, Untergeordnete, Kartenform, Positionstyp, Bild, Exportieren, An Seite anpassen), orgchart_size_photos.uis (Höhe, Breite, Mehrere Bilder), orgchart_drop.uis, orgchart_markers.uis, orgchart_visio.uis (Organigramme aus Visio; in Visio 16 gegengeprüft 2026-12-02), orgchart_styles.uis (JD49: Shapes › die elf Stile als Galerie, für die Seite oder die Auswahl, ein Schritt); core orgchart::tests | sechs Anordnungen statt Visios Katalog mit 18 Layouts; Bild ändern ohne eigenen Befehl (Bild einfügen ersetzt); auf Visios eigenen Karten gibt es Kartenform, Bild, Positionstyp und Untergeordnete ein-/ausblenden nicht (grau), Neu layouten macht aus einem Baum von links nach rechts einen von oben nach unten; Kleben an Visios benannte Verbindungspunkte fehlt der Bibliothek; Visios Add-on erkennt unsere Karten nicht; Vergleichen, Synchronisieren (P3, grau) |
| RK-07 | Kalender | P3 | fertig | calendar.uis (Kalender konfigurieren: Monat und Jahr, Rückgängig; Termin einfügen, Termin bearbeiten); core calendar::tests; io ics::tests (Termine importieren) | – |
| RK-08 | Schablone bearbeiten | P2 | fertig | stencil_edit.uis (Schablone bearbeiten, Neues Master-Shape, Master-Eigenschaften, Kopieren/Einfügen, Löschen), master_props.uis (Symbol bearbeiten, Speichern unter), master_files.uis | – |
| RK-09 | Symbol-Editor | P3 | fertig | master_props.uis (Symbol bearbeiten: Stift, OK schaltet „Symbol automatisch“ aus), master_files.uis (Visio 16 liest das Symbol); io stencil_own::tests::icons_go_through_decode_and_encode | – |
| RK-10 | Master bearbeiten | P2 | fertig | master_window.uis (Register Master bearbeiten, Rückfrage, Instanzen folgen, Verwerfen), master_files.uis (Master einer Schablone) | – (im selben Fenster wie die Zeichnung, bis UI-01 mehrere Fenster bringt) |
| RK-11 | Textbearbeitung | P1 | fertig | tests/edit_text.uis, tests/fields.uis, tests/context_text.uis, tests/status_ribbon_3.uis, tests/symbol.uis, tests/view_mini.uis | – (JD52: Symbol, Feld, Link, QuickInfo beim Bearbeiten an; die Minisymbolleiste einer Textauswahl zeigt Schrift und Größe, ihre Knöpfe wirken auf das ganze Shape, Zeichenformate im Text sind TX-02) |
| RK-12 | Gantt-Diagramm, Wertstromdiagramm, Raumplan, Elektro u. a. | P3 | teilweise | gantt.uis, gantt_navigation.uis (Gantt-Diagramm: Vorgänge, Gliederung, Abhängigkeiten, (JD51) Spalten, Navigation, Arbeitszeit); plan_register.uis, plan_visio.uis (JD51: Plan der Baupläne: In Wände konvertieren, Anzeigeoptionen, Wand-Kontextmenü; mit Vorlage, nach Speichern, bei Visios Zeichnungen); space_plan.uis, space_plan_visio.uis (JD51: Plan des Raumplans: Shapes beschriften, Kategorie zuweisen, Daten, Raum-Explorer); process_register.uis, process_visio.uis (JD51: Verfahrenstechnik: Neu nummerieren, Kennzeichenformate, In Komponenten umwandeln, Diagrammoptionen, Komponenten- und Anschluss-Explorer); core gantt::tests, plan::tests, field::tests, tags::tests; io template::tests (Visios Add-on-Ereignisse) | Register Brainstorming, Pivotdiagramm, Websiteübersicht, Datenbank (eigene Etappen); Zeitachse: Datums-/Uhrzeitformat, Import/Export; Gantt: Arbeitszeit als Uhrzeit, Spalten einfügen nur die sieben eigenen; Plan: Wachstumsrichtung und Spiegeln (unsere Wände liegen mittig auf der Achse), Führungslinien in In Wände konvertieren nur als Führungslinie, Komponenten von Türen (Rahmen, Schwelle …), Raum: Automatische Anpassung an Wände; Verfahrenstechnik: eigene Kennzeichenformate hinzufügen, Shape-Konvertierung aus CAD; Wertstrom und Elektro haben in Visio 16 kein Register (nichts zu tun) |

### 3.11 Shapes-Seitenleiste

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SL-01 | Aufbau | P1 | teilweise | stencils.uis, status_ui_panel.uis (Dock-Menü) | Einklappen gibt nur eine Leiste mit dem Bereichssymbol (keine Shape-/Schablonensymbole); kein Andocken oben (nur links/rechts/unten/schwebend); spaltenweises Breitenziehen nicht vorhanden/geprüft |
| SL-02 | Shape-Kacheln | P1 | teilweise | stencils.uis (4 Ansichten), Probe (QuickInfo „Name – Beschreibung“) | Livevorschau beim Zeigen (Option) |
| SL-03 | Platzieren | P1 | fertig | stencils_drop.uis, status_ui_panel.uis (Strg+Enter), autoconn_multi.uis (Strg-Klick mehrerer Kacheln, Leuchten von Verbinder und Container beim Ziehen), autoconn_split.uis (Ablegen auf Verbinder teilt ihn) | – |
| SL-04 | Shapes suchen | P1 | fertig | stencils_search.uis (ein Wort genügt, Suche ausblenden), stencils_lang.uis; core instance::tests::search_reads_the_quickinfo | – |
| SL-05 | Weitere Shapes | P1 | fertig | stencils.uis, network_devices.uis, master_window.uis (Dokumentschablone anzeigen), Probe | – (Azure-Eintrag P3) |
| SL-06 | Schnell-Shapes | P1 | fertig | stencils.uis, autoconn_quick.uis (die ersten vier Schnell-Shapes der aktiven Schablone in der Leiste an den Verbindungspfeilen) | – |
| SL-07 | Favoriten / Meine Shapes | P1 | fertig | stencils_favorites.uis, my_shapes.uis | – (`.vssx` im Benutzerordner nur in Fensterläufen, headless im Speicher) |
| SL-08 | Schablonen-Menü | P2 | fertig | stencils.uis, panes.uis, stencil_edit.uis (Schablone bearbeiten, Neues Master-Shape, Speichern unter, Reihenfolge der Schablonen, Schließen mit Rückfrage) | – |
| SL-09 | Leerzustand | P1 | fertig | stencils.uis | – |
| SL-10 | Master aus Zeichnung | P2 | fertig | stencil_edit.uis (Shape von der Seite in die Schablone gezogen), master_props.uis (in die Dokumentschablone), my_shapes.uis (über Kontextmenü) | – |

### 3.12 Zeichenfenster

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| ZF-01 | Seite und Zeichenfläche | P1 | teilweise | status_ui_print.uis (Seitenumbrüche + Shot), page_setup_ribbon.uis, Probe | Seitenfarbe aus dem Design (Seite immer weiß) |
| ZF-02 | Lineale | P1 | fertig | edit_view.uis, view_rulers.uis (Nullpunkt), Probe (1:10-Seite zählt in Zeichnungseinheiten, Marken der Auswahl) | – |
| ZF-03 | Raster | P1 | teilweise | panes.uis, edit_shapes.uis (Einrasten) | Rasterstufen fein/normal/grob/fest; Dialog „Lineal und Gitternetz“ |
| ZF-04 | Führungslinien | P1 | teilweise | edit_view.uis (aus dem Lineal, Einrasten) | Führungslinie auswählen, verschieben, löschen, geklebte Shapes mitnehmen (Probe: Klick wählt nichts, Ziehen/Entf wirkungslos) |
| ZF-05 | Dynamisches Gitter | P1 | teilweise | edit_view.uis | Abstandspfeile bei gleichem Abstand, Maßgleichheit beim Größenändern |
| ZF-06 | Auswahl | P1 | fertig | edit_shapes.uis, edit_group.uis, status_ui_panel.uis, select_by_type.uis, canvas_keys.uis (Option „Teilweise umschlossene Shapes auswählen“) | – |
| ZF-07 | Griffe | P1 | teilweise | edit_golden.uis, edit_shapes.uis, edit_connect.uis | Textblock-Griffe (TX-03); gesperrte Griffe grau statt schraffiert |
| ZF-08 | Zoom und Verschieben | P1 | fertig | status_ui_keys.uis, edit_view.uis, panes.uis, canvas_view.uis (Zoom und Ausschnitt je Seite) | – |
| ZF-09 | Livedynamik | P1 | teilweise | edit_shapes.uis (Vorschau beim Ziehen) | Option „Livedynamik aktivieren“ ohne Wirkung (nur in options.rs gelesen), kein Umriss-Modus |
| ZF-10 | AutoVerbinden-Pfeile und Schnell-Shape-Leiste | P1 | fertig | structures_arrows.uis, structures_arrows_overlap.uis, autoconn_quick.uis | – |
| ZF-11 | Minisymbolleiste | P2 | fertig | view_mini.uis | – (alle Knöpfe der Beschreibung da; die Menüknöpfe öffnen das Menü am Menüband; bei einer Textauswahl wirken Schrift, Größe und F/K/U auf das ganze Shape, Zeichenformate sind TX-02) |
| ZF-12 | Kontextmenü am Shape | P1 | teilweise | status_ui_panel.uis, hyperlink.uis, my_shapes.uis, actions_menu.uis (Aktionen des Shapes), context_jd15.uis (Shape-Name, Bahn davor/danach), data_drag_row.uis (Daten › Verknüpfung mit Zeile aufheben), data_graphics_edit.uis (Daten › Datengrafik bearbeiten), reports.uis (Bericht aktualisieren an Berichtstabellen) | Daten ▸ verknüpfte Zeile anzeigen, Kommentar grau (JD20) |
| ZF-13 | Kontextmenüs Seite, Register, Schablone | P1 | fertig | status_ui_panel.uis, pages.uis, panes.uis | – |
| ZF-14 | Seitenregister | P1 | teilweise | pages.uis, viewer.uis | Ziehen = Umordnen (Probe; nur Dialog „Seiten neu anordnen“) |
| ZF-15 | Hyperlink-Zeiger | P1 | fertig | hyperlink.uis | – (Link-Cursor nicht skriptbar) |
| ZF-16 | Text-Zoom | P2 | fertig | view_text_zoom.uis, text_vertical.uis | – (Visios Zielgröße nach Annahme, Handprüfung) |
| ZF-17 | Präsentationsmodus | P2 | fertig | view_present.uis | – (Klick ohne Link und Hintergrundseiten nach Annahme, Handprüfung) |
| ZF-18 | Barrierefreiheit | P1 | fertig | edit_shapes.uis (Tab), status_ui_keys.uis, a11y_check.uis (Alternativtext als Name und Beschreibung, Tab in Lesereihenfolge), a11y_save.uis, reading_order.uis (eine Lesereihenfolge in Navigation, Tab-Taste, Bildschirmleser und Prüfung), panes_navigation.uis (`visNavOrder`) | – |
| ZF-19 | Stempel-Werkzeug | P2 | fertig | view_stamp.uis, status_ui_panel.uis | – |
| ZF-20 | Zeichnung zentrieren | P2 | fertig | view_center.uis; core pagesetup::tests::center_drawing_moves_the_box_into_the_middle | – (Visio 16 hat den Befehl nicht im Menüband; die App zeigt ihn unter Start › Anordnen › Positionieren) |
| ZF-21 | Nullpunkt verschieben | P2 | fertig | view_rulers.uis, view_visio_file.uis | – (welche Achse beim Strg-Ziehen aus einem Lineal wandert: Annahme, Handprüfung) |
| ZF-22 | Lupe | P1 | fertig | edit_view.uis | – |

### 3.13 Aufgabenbereiche

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| AB-01 | Allgemein | P1 | teilweise | panes.uis, status_ui_panel.uis | Andocken oben (Dock kennt links/rechts/unten, schwebend, Einklappen, Ausblenden) |
| AB-02 | Shapes | P1 | teilweise | stencils.uis, status_ui_panel.uis (wie 3.11) | wie SL-01 bis SL-06 (eingeklappte Leiste, Livevorschau, Teilen beim Ablegen …) |
| AB-03 | Shape-Daten | P1 | teilweise | panes_edit.uis (Zahl, feste Liste), context_jd15.uis (Kontextmenü: Shape-Daten definieren), data_ask_drop.uis (Boolesch, Mehrfachauswahl; Boolesch schrieb immer FALSE, behoben in JD18) | Shape-Datensätze im Kontextmenü (DA-03, P3); Datum ohne Skript |
| AB-04 | Größe und Position | P1 | teilweise | panes_edit.uis | Führungslinien-Felder (Art, X, Y, Winkel); 1D-Formen „Anfang+Länge+Winkel“/„Ende+…“ als Wahl (alle Felder auf einmal) |
| AB-05 | Shape formatieren | P1 | teilweise | format.uis, panes.uis | Effekte Spiegelung, Leuchten, weiche Kanten, 3D grau; Schatten nur aus/außen ohne Voreinstellungen |
| AB-06 | Verschieben und Zoomen | P1 | fertig | panes_edit.uis, status_ui_panel.uis (Rahmen ziehen schwenkt), canvas_view.uis (Kante oder Ecke ziehen zoomt) | – |
| AB-07 | Navigation | P2 | fertig | panes_navigation.uis, reading_order.uis (die Tab-Taste der Zeichenfläche folgt); core navorder::tests | – |
| AB-08 | Zeichnungsexplorer | P2 | teilweise | panes_explorer.uis | Ordner „Fenster“, ShapeSheet im Kontextmenü, Kontextmenüs für Master, Formatvorlagen und Muster (JD23) |
| AB-09 | Ebenen | P2 | fertig | panes_layers.uis, layers.uis (Dialog) | – (Transparenz nur im Dialog Ebeneneigenschaften) |
| AB-10 | Kommentare | P2 | fertig | comments.uis (Bereich Kommentare: Kommentare der Seite als Verläufe, neuer Kommentar, Antworten, Bearbeiten, Erledigt, Löschen), comments_legacy.uis (ältere Anmerkungen nur lesend) | – |
| AB-11 | Externe Daten | P2 | teilweise | data_import_xlsx.uis, data_import_csv.uis, data_drag_row.uis (Register je Quelle, Kettensymbol, Sortieren, Kontextmenü, Ziehen) | seitliches Scrollen bei vielen Spalten |
| AB-12 | Datengrafikfelder | P2 | fertig | data_graphics.uis | – |
| AB-13 | Probleme | P2 | fehlt | – | → JD24 |

### 3.14 Statusleiste

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SB-01 | Seite | P1 | fertig | viewer.uis, status_ui_keys.uis | – |
| SB-02 | Maße der Auswahl | P1 | fertig | panes.uis, status_ui_keys.uis, canvas_keys.uis (1D: „Länge: 89 mm  Winkel: -27°“) | – |
| SB-03 | Sprache | P2 | fertig | spell_lang.uis (Sprache an der Einfügemarke und der Auswahl, Klick öffnet den Dialog) | – |
| SB-04 | Zoom | P1 | teilweise | panes.uis, shell_commands.uis, canvas_view.uis (Regler mit 100 % in der Mitte), view_present.uis (Knopf Präsentationsmodus) | Fenster wechseln (JD25) |

### 3.15 Drucken und Seite einrichten

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| PR-01 | Druckansicht | P1 | teilweise | print.uis, status_ui_print.uis | Zoom und Verschieben in der Vorschau |
| PR-02 | Druckbereich | P1 | teilweise | print.uis, status_ui_print.uis | „Aktuelle Ansicht“ und „Auswahl“ (M, JD22), hohe Qualität (Effekte ein/aus); Drucker nur über den Systemdialog |
| PR-03 | Kacheln | P1 | fertig | print.uis (4 × 2 Blätter), page_setup_ribbon.uis, status_ui_print.uis, layout_position.uis (Von Seitenumbrüchen verschieben, Seitenumbrüche vermeiden) | – |
| PR-04 | Kopf- und Fußzeile | P2 | fertig | panes_header_footer.uis; io header_footer::tests | – (Texte, Ränder, Farbe und Schrift in Visio 16 geprüft; Platzierung auf dem Blatt: Handprüfung) |
| PR-05 | Drucken einrichten | P1 | teilweise | print.uis, status_ui_print.uis, page_formats.uis (Gitternetz drucken: Häkchen und Vorschau) | Vorschau im Dialog; PDF-Druck des Gitters unter Linux ungeprüft |
| PR-06 | Seitengröße | P1 | fertig | print.uis, status_ui_print.uis, page_setup_ribbon.uis (Automatisch anpassen über Entwurf) | – |
| PR-07 | Zeichnungsmaßstab | P1 | fertig | page_setup_ribbon.uis, status_ui_print.uis, page_formats.uis (vier Gruppen) | – |
| PR-08 | Seiteneigenschaften | P1 | fertig | print.uis, status_ui_print.uis, page_formats.uis (Maßeinheit der Seite) | – |
| PR-09 | Layout und Routing | P1 | fertig | structures_layout.uis, status_ui_print.uis, autoconn_page.uis („Shapes auf Verbinder teilen“, „Shapes beim Ablegen verschieben“), jumps.uis (Linienübergänge: wo, Stil, Größe, Richtung), route_styles.uis (Routing-Stil, Richtung des Routings, Darstellung) | – („Linien trennen und überlappen“ wird gespeichert, wirkt aber nicht: SS-40) |

### 3.16 Tastenkürzel

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| KB-01 | Datei | P1 | fertig | status_ui_keys.uis, lang_switch.uis, file_ask_save.uis (Strg+W mit Rückfrage) | – |
| KB-02 | Bearbeiten | P1 | fertig | edit_shapes.uis, edit_group.uis, find.uis | – (Spiegeln auf Strg+Umschalt+H) |
| KB-03 | Zoom | P1 | fertig | status_ui_keys.uis, edit_view.uis, viewer.uis | – |
| KB-04 | Schwenken | P1 | fertig | status_ui_keys.uis (Rad, Umschalt+Rad), canvas_keys.uis (Strg+Umschalt+Rechts-Ziehen schwenkt, ohne Kontextmenü) | – |
| KB-05 | Seiten | P1 | fertig | status_ui_keys.uis, viewer.uis | – |
| KB-06 | Fokus/Barrierefreiheit | P1 | teilweise | status_ui_keys.uis, canvas_keys.uis (Tab ohne Auswahl wählt das erste Shape, Umschalt+Tab das letzte) | Tab wählt sofort (Enter/Umschalt+Enter-Auswahl entfällt, Enter bearbeitet Text); Überspringen gesperrter Shapes ungeprüft |
| KB-07 | Anordnen | P1 | fertig | status_ui_keys.uis, edit_shapes.uis, edit_group.uis | – (Aufheben Strg+Umschalt+G, Vorder-/Hintergrund Strg+Umschalt+Bild↑/↓ laut shortcuts.tsv, F8 nur mit ≥ 2 Shapes) |
| KB-08 | Werkzeuge | P1 | teilweise | status_ui_keys.uis, format_painter.uis | Strg+Umschalt+1/2/4 (Verbindungspunkt-, Zuschneide-, Textblock-Werkzeug fehlen) |
| KB-09 | Zeichenwerkzeuge | P1 | fertig | draw_tools.uis, status_ui_keys.uis, canvas_keys.uis (Strg+Umschalt-Ziehen kopiert und hält die Achse, eine Rückgängig-Stufe) | – |
| KB-10 | Text | P1 | teilweise | edit_text.uis, text_dialog.uis, file_options.uis (Eingabetaste beendet / Umschalt+Eingabe) | F7 Rechtschreibung (JD20) |
| KB-11 | Textformat | P1/P2 | teilweise | status_ui_keys.uis (Fett/Kursiv/Unterstrichen) | doppelt unterstrichen, Großbuchstaben, Kapitälchen, tief/hoch, größer/kleiner, ältere Visio-Belegung |
| KB-12 | Textausrichtung | P1 | fertig | status_ui_keys.uis | – |
| KB-13 | Links | P1 | fertig | hyperlink.uis | – |
| KB-14 | Fenster | P2 | teilweise | canvas_snap.uis (Alt+F9 öffnet Ausrichten und Kleben), view_present.uis (F5, Esc, Bild auf/ab) | Fenster anordnen → JD25 |
| KB-15 | Shapes-Seitenleiste | P1 | teilweise | status_ui_panel.uis (Pfeile, Pos1/Ende, Strg+Enter), stencil_edit.uis (F2, Entf in bearbeitbarer Schablone) | Bild↑/↓; Umschalt+Enter wählen (legt ab); Strg+A |
| KB-16 | Menüband | P1 | teilweise | keytips.uis, status_ui_keys.uis (Umschalt+F10) | F1 Hilfe (keine Hilfe); F6 wechselt den Fokus (Probe, ohne Skript) |
| KB-17 | Entwickler | P2 | fehlt | – | → JD23 |
| KB-18 | Wiederholen | P2 | fertig | format_repeat.uis (F4 in allen Sprachen) | – |

### 3.17 Sprachen und Regionen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| LG-01 | Fünf Oberflächensprachen | P1 | fertig | lang_en.uis, lang_es.uis, lang_it.uis, lang_fr.uis, lang_switch.uis, check_lang.py | – |
| LG-02 | Umschalten ohne Neustart | P1 | fertig | lang_switch.uis | – |
| LG-03 | Hilfe und QuickInfos | P1 | teilweise | Probe („Kopieren (Strg+C)“) | Beschreibung in Befehls-QuickInfos (Option „Mit Beschreibung“ ohne Wirkung); Offline-Hilfe/Online-Doku |
| LG-04 | Namen von Schablonen, Shapes, Vorlagen | P1 | fertig | stencils_drop.uis, stencils_lang.uis, dio stencils (masters/place), dio templates | – |
| LG-05 | Mehrsprachige Shape-Suche | P2 | fertig | stencils_search.uis, stencils_lang.uis | – |
| LG-06 | Begriffsglossar | P1 | fertig | lang/glossary.tsv, check_lang.py | – (Begriff „AutoVerbinden“ weiter offen) |
| LG-07 | Einheiten und Papierformate je Region | P1 | fertig | file_region_us.uis (en-US: Startzeichnung und Datei › Neu in Zoll/Letter); dio stencils (_m/_u), templates.uis (US-Vorlage) | – |
| LG-08 | Tastenkürzel je Sprache | P1 | fertig | lang/shortcuts.tsv, check_lang.py (Konflikte), lang_switch.uis | – |
| LG-09 | Rechtschreibung je Sprache | P2 | fertig | spell_lang.uis, spell_visio.uis (fünf Sprachen, LangID gespeichert und gelesen); core lang::tests; spelltest rich.uis | – |
| LG-10 | Formelnamen | P2 | fehlt | – | → JD23 |
| LG-11 | Übersetzungsprüfung | P1 | fertig | check_lang.py (Kataloge), Bauwerkzeug + dio stencils/errors (Namenslisten) | – |

## 4. Shape-Kategorien und Schablonen

### 4.0 Regeln für alle Schablonen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SH-G01 | Stilrichtlinie | P1 | fertig | stencils/README.md › Stilregeln, symbols/README.md (vom Nutzer abgenommen) | – (SVG-Symbole behalten feste Kategoriefarben) |
| SH-G02 | Echte Master | P1 | fertig | dio stencils (masters, engine, shapes, network), dio stencils/layers (flowchart, net_computers, connectors, bpmn, site_vehicles, site_plants, walls, known, copies, drop); io tests (stencil_layers_and_categories, stencil_layers_txt) | – (JD52: alle Schablonen auf den Ebenen von Visios Schablone derselben Art, dieselben NameU; keine Ebene, wo Visio keine hat; Gruppen ohne Visio-Gegenstück auf Network, Software oder Security; Kategorien je Gruppe; je Ordner in layers.txt, die die Erzeuger nicht überschreiben; eine Kopie in mehreren Schablonen wie in ihrer Ausgangsschablone) |
| SH-G03 | Schablonen als Dateien | P1 | fertig | dio stencils, stencils_lang.uis | – |
| SH-G04 | Schnell-Shapes je Schablone | P1 | fertig | stencils.uis, dio stencils/masters, dio stencils/structure/callouts/*/quick (Beschriftungen mit vier Schnell-Shapes) | – (Nutzung für AutoVerbinden: CN-07, JD21) |
| SH-G05 | Fremde Master anzeigen | P1 | fertig | dio render (lokaler Korpus), viewer.uis | – („Shape ändern“ wechselt auf eigene Shapes: SP-11, groups_change_shape.uis) |
| SH-G06 | AWS-Icons ausliefern (Paket 2026-07-31 unverändert, `make_aws.py` spielt neue Ausgaben ein; Namensnennung in Info, Schablonen, THIRD_PARTY_NOTICES) | P2 | fertig | dio stencils/aws (jedes Symbol gegen sein SVG, Kontrast), aws.uis | – |
| SH-G08 | Eigene Ergänzungen | P2 | fehlt | – | → JD34 |
| SH-G09 | Gemeinsamer Netzwerk-Symbolsatz | P1 | teilweise | network_devices.uis, dio stencils/network | liegt in `apps/JFDiagrammer/symbols/`; eigenes Repo + Submodule, JFNetworker noch auf eigenem `icons/` |

### 4.2 Übersicht aller Schablonen

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SH-001 | 3D-Block-Shapes (`blocks_3d`, 19; Titel „3D-Blöcke“) | P3 | fertig | dit stencils/3d (oblique), templates_3d.uis; in Visio 16 geprüft (JD37-Gegenprobe) | – (Tiefe und Richtung an einem Steuerpunkt) |
| SH-002 | Blöcke (`blocks`, 37) | P1 | fertig | dio stencils/shapes | – |
| SH-003 | Dekorative Shapes (`decorative`, 17) | P2 | fertig | dio stencils/business | – |
| SH-004 | Diagramm- und Mathematik-Shapes (`charting`, 10) | P2 | fertig | dio stencils/business/values, business_charts.uis | – („Mehrzeilig“ heißt „Linienzug“, Visios Name als Stichwort) |
| SH-005 | Perspektivische Blöcke (`blocks_perspective`, 19) | P3 | fertig | dit stencils/3d (perspective), templates_3d.uis; in Visio 16 geprüft (JD37-Gegenprobe) | – (Fluchtpunkt-Shape, an das die Blöcke kleben; Tiefe in den Shape-Daten) |
| SH-006 | Standard-Shapes (`standard`, 50) | P1 | fertig | stencils.uis, dio stencils | – (+ Pfeil, Textfeld) |
| SH-007 | Venn-Diagramm-Shapes (`venn`, 12) | P2 | fertig | dio stencils/business/parts | – |
| SH-009 | Abteilung (`departments`, 43) | P2 | fertig | dio stencils/process, process_templates.uis | – |
| SH-010 | Abteilung - 3D (`departments_3d`, 43; Titel „Abteilungen 3D“) | P3 | fertig | dit stencils/3d (tones, shape-data), templates_3d.uis; in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-015 | BPMN-Grundelemente (`bpmn`, 16; Typwahl im Kontextmenü) | P2 | fertig | dio stencils/process/types, actions_flyout.uis, process_templates.uis | – |
| SH-016 | Funktionsübergreifendes Flussdiagramm (`cff`, 4 + 3 verborgen) | P1 | fertig | structures_cff.uis, dio stencil_structs | – |
| SH-017 | IDEF0-Diagramm-Shapes (`idef0`, 11 und 2 verborgene Linienenden, FIPS 183: Aktivität mit ICOM-Punkten, Pfeile mit runden Knicken, getunnelte Pfeile, Verzweigung, Pfeilbeschriftung mit Zacke, Textblock 8 pt, Titelblock, Formblatt) | P3 | fertig | dio stencils/notations, notation_templates.uis | – (Pfeile kleben am Kasten nur an Punkten, GlueType 8) |
| SH-019 | Pfeil-Shapes (`arrows`, 20) | P1 | fertig | dio stencils/shapes | – |
| SH-020 | SDL-Diagramm-Shapes (`sdl`, 34 nach ITU-T Z.100, dazu Visios ISO-5807-Formen als Kopien) | P3 | fertig | dio stencils/notations, notation_templates.uis | – (Makroaufruf und verzögernde Kanäle entfallen; vorrangiger Eingang und Transitionsoption gedeutet) |
| SH-021 | Standardflussdiagramm ISO 5807 (`flowchart`, 14) | P1 | fertig | dio stencils/shapes/flowchart, templates.uis | – |
| SH-022 | Verschiedene Flussdiagramm-Shapes (`flowchart_misc`, 62: ISO 5807, ANSI X3.5, IDEF3-Verknüpfungen, Datenflussdiagramm, Kopien aus audit, flowchart, fault_tree, sdl) | P3 | fertig | dio stencils/notations | – („Sortiervorgang 2“ ist dieselbe Form wie „Sortieren“) |
| SH-023 | Arbeitsfluss-Objekte (`workflow_objects`, 25) | P2 | fertig | dio stencils/process | – |
| SH-024 | Workflowobjekte - 3D (`workflow_objects_3d`, 27; Titel „Arbeitsfluss-Objekte 3D“) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-025 | Arbeitsfluss-Schritte (`workflow_steps`, 22) | P2 | fertig | dio stencils/process, process_templates.uis | – |
| SH-026 | Workflowschritte - 3D (`workflow_steps_3d`, 15; Titel „Arbeitsfluss-Schritte 3D“) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-030 | Marketingdiagramme (`marketing`, 30) | P2 | fertig | dio stencils/business/counts, dio stencils/business/fields, business_charts.uis | – (JD52: Marktanteil, Marktanalyse und Unterteilter 3D-Balken zeigen ihre Shape-Daten als Textfeld) |
| SH-031 | Matrixdiagramm-Shapes (`matrix`, 15) | P2 | fertig | dio stencils/business | – |
| SH-032 | Pyramiden-Shapes (`pyramid`, 11) | P2 | fertig | dio stencils/business/counts, business_charts.uis | – |
| SH-033 | Zyklusdiagramm-Shapes (`cycle`, 20) | P2 | fertig | dio stencils/business/counts | – |
| SH-034 | Arbeitsflussdiagramm-Shapes (`workflow_diagram`, 42; Abteilungen als Kopien aus SH-009) | P3 | fertig | dio stencils/bp, bp_templates.uis (ITIL-Vorlage) | – |
| SH-035 | Auditdiagramm-Shapes (`audit`, 33; ISO 5807, Prüfmarke im Kontextmenü) | P3 | fertig | dio stencils/bp, dio templates | – |
| SH-036 | EPK-Elemente (`epc`, 14; Verknüpfung im Kontextmenü) | P2 | fertig | dio stencils/process/types, process_templates.uis | – |
| SH-037 | Fehlerstrukturanalyse-Shapes (`fault_tree`, 14; IEC 61025, Gatter auch nach IEC 60617-12) | P3 | fertig | dio stencils/bp, dio templates | – |
| SH-038 | ITIL-Shapes (`itil`, 11) | P3 | fertig | dio stencils/bp, dio templates, bp_templates.uis | – |
| SH-039 | Compliance-Shapes (`compliance`, 7; Visio: „Kompatibilitäts-Shapes“) | P3 | fertig | dio stencils/bp | – |
| SH-040 | Six Sigma-Flussdiagramm-Shapes (`six_sigma_flow`, 14 Kopien des Standardflussdiagramms) | P3 | fertig | dio stencils/bp, dio templates | – |
| SH-041 | Ursache/Wirkung-Diagramme (`cause_effect`, 12) | P2 | fertig | dio stencils/business/fishbone, business_templates.uis | – |
| SH-042 | House of Quality-Shapes (`house_of_quality`, 14; Zeilen und Spalten aus Shape-Daten) | P3 | fertig | dio stencils/bp, dio templates | – |
| SH-043 | TQM-Diagramm-Shapes (`tqm`, 52; ASME-Arbeitsablaufsymbole, Raster und Kräftediagramm aus Shape-Daten) | P3 | fertig | dio stencils/bp, dio templates, bp_templates.uis | – |
| SH-044 | Wertstrom-Shapes (`value_stream`, 29; Zahlen aus Shape-Daten als Felder) | P3 | fertig | dio stencils/bp, dio templates, bp_templates.uis | – |
| SH-045 | Augenzahl – Organigramm-Shapes (`org_pips`, 15; ein Würfel in der Farbe der Art, die Augen zeigen die Art) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-046 | Blütenblätter – Organigramm-Shapes (`org_petals`, 15; Karte als Blatt, Blütenblatt mit Foto-Platz) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-047 | Eingebunden – Organigramm-Shapes (`org_bound`, 15; Buchrücken und Eckenschoner) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-048 | Gürtel – Organigramm-Shapes (`org_belt`, 15; Gürtel mit Schnalle) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-049 | Karten – Organigramm-Shapes (`orgchart`, 15; seit JD49 Kategorie `orgstyles`, Untermenü Geschäft › Organigramm) | P2 | fertig | dio stencils/orgchart, orgchart_drop.uis, orgchart_markers.uis, orgchart_templates.uis; Aussehen, Kleben, Fotos und Ablegen aller 15 in Visio 16 geprüft (Gegenproben 2026-12-02 und 2026-12-03: Kopfzeile der Mitarbeitenden, Randfarben in NetLab, Kontur, Kontrast) | – |
| SH-050 | Kerbe – Organigramm-Shapes (`org_notch`, 15; Kerbe mit Plättchen oben links) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-051 | Münze – Organigramm-Shapes (`org_coin`, 15; Münze mit hellem Rand und Foto-Platz, Schild mit dem Text) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-052 | Perspektive – Organigramm-Shapes (`org_perspective`, 15; schräg von vorn wie die 3D-Blöcke) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-053 | Shapetakulär – Organigramm-Shapes, eigener Name „Formenspiel“ (`org_shapes`, 15; jede Art in eigener Form) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-054 | Stein – Organigramm-Shapes (`org_stone`, 15; Kiesel mit kleinem Stein davor) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-055 | Tafel – Organigramm-Shapes (`org_slate`, 15; Rahmen mit Ablage, großer Foto-Platz) | P3 | fertig | dio stencils/orgstyles, orgchart_styles.uis | – |
| SH-057 | Analoge und digitale Logik (`elec_logic`, 20 nach IEC 60617-12/-13: Verknüpfungsglied mit Typ und 2–8 Eingängen, Kippglieder, Rechenglieder, Operationsverstärker; Visios Kurvenform-Gatter (IEEE 91) als IEC-Kasten; „Positionaler Servo“ entfällt, keine IEC-Entsprechung) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-058 | Baugruppen (Elektro) (`elec_assemblies`, 9 nach IEC 60617-6/-7/-10: Verstärker mit Umgehung, Zweiwegverstärker, Gleich-, Wechsel- und Umrichter, Modulator, Phasenschieber, Heizelement, Näherungssensor; Gyrometer, Positionsanzeiger und -geber, Desynn, Feuerlöschkontakte entfallen (Nutzer 2026-12-05, keine IEC-Entsprechung), ebenso NLT-Verstärker, Gleichrichtergruppe, Netznieders…; Magnetverstärker = Transduktor in `elec_transformers`) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-059 | Kennzeichen und Schaltgruppen (`elec_qualifying`, 14 nach IEC 60617-2/-6, Dreieck- und Sechsphasenformen als Varianten; „Spezieller Verbinder“ entfällt, keine IEC-Entsprechung) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-060 | Beschriftungssymbole - Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-059, Doppelung (`elec_qualifying`), JD35 |
| SH-061 | Grundlegende Elemente (Elektro) (`elec_basic`, 56 nach IEC 60617 und Leitung, Verbindungsstelle; Varianten im Kontextmenü) | P2 | fertig | dio stencils/electrical, electrical_templates.uis | – |
| SH-062 | Grundlegende Elemente - Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-061, Doppelung (`elec_basic`), JD35 |
| SH-063 | Halbleiter und Röhren (`elec_semi`, 30 nach IEC 60617-5 und (JD35) 4 Röhren aus SH-064; Typ, Kanal, Gate und Gehäuse im Kontextmenü) | P2 | fertig | dio stencils/electrical, electrical_templates.uis | – |
| SH-064 | Halbleiter und Elektronenröhren - Visio 2013 (in `elec_semi` „Halbleiter und Röhren“: die gemeinsamen Symbole von SH-063, dazu Röhrendiode, Triode, Tetrode, Pentode nach IEC 60617-5; Visios MOSFET/IGFET N/P sind die MOSFET N-/P-Kanal) | P3 | fertig | dio stencils/electrical, electrical_p3.uis, electrical_templates.uis | – |
| SH-065 | Integrierte Schaltkreise (`elec_ic`, 15 nach IEC 60617-12: Baustein mit 2–12 Anschlüssen je Seite statt Visios Stapelteilen, Multiplexer, Decoder, Zähler/Teiler, Register, Umsetzer, Treiber, Monoflop …) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-066 | Kraftwerke und Stationen (`elec_maps`, 4 nach IEC 60617-11 mit Arten: Kraftwerk 13 Energiearten, Umspannwerk, Funkstelle 12 Arten, Fernmeldestelle; „Antriebsmaschine“ entfällt, keine IEC-Entsprechung) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-067 | Maschinen und mechanische Funktionen (`elec_rotating`, 16 nach IEC 60617-6/-2; „Synchro“ entfällt, IEC 60617-6 hat keinen Drehmelder) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-068 | Schalter und Relais (`elec_switches`, 20 nach IEC 60617-7, Kontakte senkrecht; Betätigung, Kontaktart, Verzögerung, Stellungen im Kontextmenü; Quecksilber-, Trägheitsschalter, Kurzschließer, Freiauslösung entfallen, keine sichere IEC-Entsprechung) | P3 | fertig | dio stencils/electrical, electrical_p3.uis, electrical_templates.uis | – |
| SH-069 | Schalter und Relais - Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-068, Doppelung (`elec_switches`), JD35 |
| SH-070 | Stecker und Klemmen (`elec_connectors`, 12 nach IEC 60617-3/-11: Klemmleiste 2–12, mehrpolige, Klinken-, Koaxial-Steckverbindung, Steckdose statt Visios US-Steckdosen, D-Sub und Kaltgerätestecker als eigene Bildzeichen; Mittelleiterkontakt entfällt) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-071 | Vermittlung und Peripherie (`elec_telecom`, 16 nach IEC 60617-9/-10) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-072 | Transformatoren und Wicklungen (`elec_transformers`, 10 nach IEC 60617-6, Kreis- und Wicklungsform als Variante; koaxiale Drossel, Außenspule entfallen, Linearkoppler = Transformator ohne Kern) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-073 | Hochfrequenz und Wellenleiter (`elec_rf`, 18 nach IEC 60617-10, die zehn Stoßstellen als ein Master; Amplitudenregler mit Feldpolarisation (IEEE 315) und Rubinlaser entfallen) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-074 | Wartungssymbole (`elec_maintenance`, 7: die IEC-60617-Entsprechungen der IEEE-315-Formen, waagrecht in Signalrichtung: Signalgenerator, Relaiskontakt, Relaisspule, Schalter, Verbundschalter, Verstärker, Wirkrichtungspfeil; Lineares Element, Signalcode, Referenzsignal, Relaiserregung, Geberimpuls, Testsignal, Rückkopplung entfallen, Nutzer 2026-12-05) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-075 | Leitungen und Übertragungswege (`elec_paths`, 10 gerade Leitungen nach IEC 60617-3/-11, kein Visio-Material: Leitergruppe, geschirmt, verdrillt, Kabel, koaxial, flexibel, Sammelschiene, Leiterkennzeichnung, Phasenvertauschung) | P3 | fertig | dio stencils/electrical, electrical_p3.uis | – |
| SH-076 | Übertragungspfade - Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-075, Doppelung (`elec_paths`), JD35 |
| SH-077 | Federn und Lager (`mech_springs`, 27: Wälzlager nach ISO 8826 im Schnitt oder vereinfacht mit d, D, B aus den DIN-Reihen, Schraubendruck- und Zugfeder nach ISO 2162, Stirnrad nach ISO 2203, Formelemente an Wellen und Bohrungen nach ISO 128, ISO 6410, ISO 6411, DIN 509; maßstäblich aus den Shape-Daten) | P3 | fertig | dio stencils/mech, mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-078 | Form- und Lagetoleranzen (`mech_tolerances`, 38; Visio: Geometrische Bemaßungen und Toleranzen: Toleranzrahmen nach ISO 1101 mit Art, Wert, Ø, Zusatzzeichen und bis zu drei Bezügen aus den Shape-Daten als Textfelder, die 14 Toleranzarten als eigene Master, Bezug und Bezugsstelle nach ISO 5459, Oberflächenangabe nach ISO 21920-1, Hinweise, Maßzeichen) | P3 | fertig | dio stencils/mech (fields), mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-079 | Fluidtechnik – Geräte (`fluid_equipment`, 30 nach ISO 1219-1: Druckquelle, Pumpe/Motor, Verdichter, Antriebe, Zylinder, Speicher, Behälter, Aufbereitung (setzt sich in die Leitung), Messgeräte; Medium, Dämpfung und Bauarten im Kontextmenü) | P3 | fertig | dio stencils/mech (inline, glue), mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-080 | Fluidtechnik – Ventilbaukasten (`fluid_valve_kit`, 50 und 3 verborgene Linienmuster; Visio: Ventilanordnung: Arbeits-, Steuer-, Leck- und elektrische Leitung als Verbinder, die an den Anschlüssen kleben, Schlauchleitung, Ventilkörper mit 2 bis 4 Stellungen und 2 bis 5 Anschlüssen, 14 Feldeinsätze, Betätigungen, Leitungselemente) | P3 | fertig | dio stencils/mech (inline, glue), mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-081 | Fluidtechnik – Ventile (`fluid_valves`, 18 nach ISO 1219-1: Wegeventile 2/2 bis 5/3 aus ihren Schaltstellungen mit Betätigungen, Ruhe- und Mittelstellung im Kontextmenü, Anschlussnummern nach ISO 5599-3; Sperr-, Druck- und Stromventile, die sich in die Leitung setzen) | P3 | fertig | dio stencils/mech (inline, variants), mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-082 | Schrauben und Muttern (`mech_screws`, 28; Visio: Schrauben 1: Schrauben und Muttern in Ansicht und Draufsicht, maßstäblich aus Gewindegröße M3 bis M24 und Länge nach den ISO- und DIN-Tabellen, vereinfacht nach ISO 6410; Schlitz oder Kreuzschlitz im Kontextmenü) | P3 | fertig | dio stencils/mech (sizes), mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-083 | Gewindestifte, Niete, Scheiben (`mech_screws2`, 24; Visio: Schrauben 2: Gewindestifte, Niete mit oder ohne Schließkopf, Scheiben, Federring, Kegelstift, Bolzen, Kugeldruckstück; der Bundniet entfällt, keine Norm) | P3 | fertig | dio stencils/mech; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-084 | Schweißsymbole (`mech_welding`, 34: Schweißangabe nach ISO 2553 System A mit allen 23 Grundsymbolen, Seite, Nahtmaß, Länge, Prozess, Nahtoberfläche, Badsicherung, Ringsum und Baustelle aus den Shape-Daten; die Grundsymbole einzeln, Pfeillinien; Visios Einfügen entfällt, nur AWS A2.4) | P3 | fertig | dio stencils/mech (fields), mech_templates.uis; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| SH-085 | Geräte – Behälter (`pid_vessels`, 17 nach ISO 10628-2; Einbauten, Kolonnenböden und Dächer im Kontextmenü) | P3 | fertig | dio stencils/pid, process_templates.uis | – |
| SH-086 | Geräte – Pumpen und Verdichter (`pid_pumps`, 8; Bauarten im Kontextmenü, die Inline-Pumpe setzt sich in die Leitung) | P3 | fertig | dio stencils/pid | – |
| SH-087 | Geräte – Wärmeübertrager (`pid_heat`, 19; Gebläseflügel stehen in Pumpen und Verdichter) | P3 | fertig | dio stencils/pid | – |
| SH-088 | Instrumente (EMSR) (`pid_instruments`, 25 und 10 verborgene Linienmuster; Kennbuchstaben und Nummer aus den Shape-Daten als Feldtext, Wirkungslinien nach ISA 5.1 als Verbinder mit Linienmuster; Visios binäre und „2/3“-Linien ohne eigene Master, ISA 5.1-2009 zeichnet sie gleich) | P3 | fertig | dio stencils/pid, process_templates.uis | – |
| SH-089 | Prozessanmerkungen (`pid_annotations`, 9: Übergabestelle, Gefälle, Leitungsfahne und Hinweis mit Zeiger, Text, Armaturen-, Messstellen-, Apparate- und Rohrleitungsliste, die die App füllt) | P3 | fertig | dio stencils/pid, process_templates.uis | – |
| SH-090 | Rohrleitungen (`pid_pipes`, 2: Haupt- und Nebenleitung als Verbinder, Fließrichtung im Kontextmenü) | P3 | fertig | dio stencils/pid, process_templates.uis | – |
| SH-091 | Armaturen und Rohrleitungsteile (`pid_valves`, 36; setzen sich in die Leitung, auf die sie fallen) | P3 | fertig | dio stencils/pid, process_templates.uis | – |
| SH-092 | Geräte – Maschinen und Fördertechnik (`pid_equipment`, 25; Visio „Zubehör – Allgemein“) | P3 | fertig | dio stencils/pid | – |
| SH-095 | AWS Allgemein (`aws_general`, 49: allgemeine Ressourcen, AWS Marketplace, Kategoriesymbol Multi-Cloud) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-096 | AWS AR VR | P2 | fehlt | – | entfällt: das offizielle AWS-Paket (2026-07-31) hat keine Kategorie AR/VR mehr (Amazon Sumerian eingestellt), JD32 |
| SH-097 | AWS Compute (`aws_compute`, 39; die Container-Dienste in `aws_containers`, 19) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-098 | AWS Endbenutzer-Computing (`aws_end_user`, 2) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-099 | AWS Internet der Dinge (`aws_iot`, 86) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-100 | AWS Machine Learning (`aws_ai` „AWS Künstliche Intelligenz“, 52) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-101 | AWS Mobile (`aws_frontend` „AWS Web und Mobil“, 10) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-102 | AWS Networking und Inhaltsbereitstellung (`aws_networking`, 66) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-103 | AWS Quantum-Technologien (`aws_quantum`, 15) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-104 | AWS-Analysen (`aws_analytics`, 52) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-105 | AWS-Anwendungsintegration (`aws_app_integration`, 26) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-106 | AWS-Blockchain (`aws_blockchain`, 3) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-107 | AWS-Container: die Gruppenrahmen (`aws_groups` „AWS Gruppen“, 16 Container mit dem AWS-Gruppensymbol) | P2 | fertig | dio stencils/aws, aws.uis, dio stencils/aws/frames | – |
| SH-108 | AWS-Datenbank (`aws_databases`, 51) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-109 | AWS-Entwicklertools (`aws_devtools`, 18) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-110 | AWS-Konformität der Sicherheitsidentität (`aws_security`, 57) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-111 | AWS-Kostenmanagement (`aws_cost`, 8) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-112 | AWS-Kundenbefähigung (`aws_enablement`, 9) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-113 | AWS-Kundenbindung (Amazon Connect, Pinpoint, SES in `aws_business`: AWS führt die Kategorie nicht mehr eigens) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-114 | AWS-Management Governance (`aws_management`, 75) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-115 | AWS-Mediendienste (`aws_media`, 23) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-116 | AWS-Migrationsübertragung (`aws_migration`, 23) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-117 | AWS-Robotik | P2 | fehlt | – | entfällt: das offizielle AWS-Paket (2026-07-31) hat keine Kategorie Robotik mehr (AWS RoboMaker eingestellt), JD32 |
| SH-118 | AWS-Satellite (`aws_satellite`, 2) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-119 | AWS-Speicher (`aws_storage`, 89) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-120 | AWS-Spieltechnologie (`aws_games`, 4) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-121 | AWS-Unternehmensanwendungen (`aws_business`, 18) | P2 | fertig | dio stencils/aws, aws.uis | – |
| SH-140 | Computer und Monitore (`net_computers`, 11) | P1 | fertig | dio stencils/network | – |
| SH-141 | Computer und Monitore - 3D (`net_computers_3d`, 10) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – (zwei eigene All-in-One-PCs statt Visios iMac-Formen) |
| SH-142 | Detailliertes Netzwerkdiagramm (`net_detailed`, 15) | P1 | fertig | dio stencils/network | – |
| SH-143 | Detailliertes Netzwerkdiagramm - 3D (`net_detailed_3d`, 16) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-145 | Freistehende Gestelle (`rack_freestanding`, 9; Titel „Freistehende Geräte“) | P1 | fertig | dio stencils/network | – |
| SH-146 | Gestellmontierte Geräte (`rack_equipment`, 19) | P1 | fertig | network_rack.uis, network_rack_dimension.uis; dit stencils/network (rack, rack_equipment/*/dimension); Bemaßung in Visio 16 geprüft (JD31-Gegenprobe, Rack 1:20) | – |
| SH-147 | Gestellmontierte Server (`rack_servers`, 17) | P1 | fertig | dio stencils/network | – |
| SH-148 | Gestellmontierte Server - 3D (`rack_servers_3d`, 17) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – (3D-Bilder liegender Einschübe mit den Shape-Daten der Server; Rack-Einrasten haben nur die 2D-Einschübe) |
| SH-151 | Netzwerk und Peripheriegeräte (`net_peripherals`, 31) | P1 | fertig | network_devices.uis, dio stencils/network | – |
| SH-152 | Netzwerk und Peripheriegeräte - 3D (`net_peripherals_3d`, 31; nicht im Material: als 3D-Fassung von SH-151 gebaut) | P3 | fertig | dit stencils/3d (tones, shape-data), network_3d.uis; in Visio 16 geprüft (JD37-Gegenprobe) | – (Ethernet, Ringnetz, Wählverbindung als Kopien der 2D-Master; die Legende aus SH-151 zählt die 3D-Geräte mit) |
| SH-153 | Netzwerkadressen (`net_locations`, 8; Titel „Netzwerkstandorte“) | P1 | fertig | dio stencils/network | – |
| SH-154 | Netzwerkadressen - 3D (`net_locations_3d`, 8; Titel „Netzwerkstandorte 3D“) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-155 | Netzwerkraumelemente (`net_room`, 4) | P3 | fertig | dit stencils/3d, network_3d.uis; in Visio 16 geprüft (JD37-Gegenprobe) | – („Tabelle“ heißt Tisch, Visios Name als Stichwort) |
| SH-156 | Netzwerksymbole (`net_symbols`, 24) | P1 | fertig | dio stencils/network | – |
| SH-157 | Netzwerksymbole - 3D (`net_symbols_3d`, 24) | P3 | fertig | dit stencils/3d (tones, shape-data); in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-158 | Server (`net_servers`, 17) | P1 | fertig | dio stencils/network | – |
| SH-159 | Server - 3D (`net_servers_3d`, 17) | P3 | fertig | dit stencils/3d (tones, shape-data), network_3d.uis; in Visio 16 geprüft (JD37-Gegenprobe) | – |
| SH-160 | Alarmsteuerung und Zutrittskontrolle (`bld_access`, 15; Titel „Alarm und Zutrittskontrolle“, eigene Plansymbole in Papiergröße, Name aus den Shape-Daten unter dem Symbol) | P3 | fertig | dio stencils/bld, building_templates.uis; in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-161 | Arbeitsbereiche (`workspaces`, 16) | P3 | fertig | dio stencils/furnishing; in Visio 16 geprüft (JD46-Gegenprobe) | – (Eckplatten, Rollcontainer (Sockel) und Aktenschrank als Kopien der Büromöbel; „Kreisförmiger Arbeitsplatz“ als Viertelkreis-Arbeitsplatz) |
| SH-162 | Arbeitsbereiche – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-161, abgedeckt durch `workspaces`, JD46 |
| SH-163 | Auslöser und Melder (`bld_fire`, 20; Titel „Brandmelder und Feuerwehr“; nicht im Material: eigene Liste der Brandmeldetechnik, rot nach der Art von DIN 14034-6, Formen als Deutung, Einbauort in den Shape-Daten) | P3 | fertig | dio stencils/bld; in Visio 16 geprüft (JD45-Gegenprobe) | – (DIN 14034-6 lag nicht vor: Formen gedeutet, Urteil des Nutzers in der Handprüfung) |
| SH-164 | Außen (`site_exterior`, 28; Unfall- und Tatortskizzen im Freien: Pkw von oben und von der Seite, Fahrbahnmarkierungen, dazu die Master aus Fahrzeuge, Pflanzen, Gartenzubehör, Parkplätze und Straßen, Öffentliche Plätze und Kopien aus Beweismittel, Anmerkungen, Bemaßung und Titelblöcken) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – („Trennzeichen“ als durchgezogene Fahrstreifenbegrenzung) |
| SH-165 | Bad- und Küchenplan (`bath_kitchen`, 30; nicht im Material: zusammengestellt aus den Sanitärobjekten und Spülen von SH-188, den Küchenschränken von SH-207 und den Geräten von SH-182) | P3 | fertig | dio stencils/furnishing; in Visio 16 geprüft (JD46-Gegenprobe) | – |
| SH-166 | Bad- und Küchenplan – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-165, abgedeckt durch `bath_kitchen`, JD46 |
| SH-167 | Beweis (`bld_evidence`, 40; Titel „Beweismittel“, Gegenstände in echter Größe, Spurenmarke und Kamerastandort in Papiergröße) | P3 | fertig | dio stencils/bld; in Visio 16 geprüft (JD45-Gegenprobe) | – (eigene schlichte Silhouetten) |
| SH-168 | Bewässerung (`site_irrigation`, 12; Regner in echter Größe mit Wurfweite und Sektor in den Shape-Daten, die sich in die Leitung setzen; Leitungen und Armaturen als Symbole wie JD38/JD44) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – (Versenkregner ergänzt, auch Gartensprinkler 3 in SH-178) |
| SH-169 | Büroausstattung (`office_equipment`, 24) | P3 | fertig | dio stencils/furnishing; in Visio 16 geprüft (JD46-Gegenprobe) | – („LSX“ entfällt, Bedeutung unklar; Telefonanschluss, Schalter und Steckdose als Schaltzeichen aus SH-E03) |
| SH-170 | Büroausstattung – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-169, abgedeckt durch `office_equipment`, JD46 |
| SH-171 | Büromöbel (`office_furniture`, 29) | P2 | fertig | dio stencils/plans (drop auf 1:50); in Visio 16 geprüft (JD31-Gegenprobe) | – (eigene Zeichnung; Stuhlzahl der Konferenztische in Prop.Chairs, Modultische in Prop.Tables) |
| SH-172 | Büromöbel – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-171, abgedeckt durch `office_furniture`, JD46 |
| SH-173 | Bürozubehör (`office_accessories`, 29) | P3 | fertig | dio stencils/furnishing; in Visio 16 geprüft (JD46-Gegenprobe) | – („Kleiderhaken“ als Garderobenständer; Pflanzen und Tischtennisplatte als Kopien aus SH-192) |
| SH-174 | Bürozubehör – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-173, abgedeckt durch `office_accessories`, JD46 |
| SH-175 | Elektrik und Telekommunikation (keine eigene Schablone, Entscheidung des Nutzers 2026-12-07: die Symbole stehen in `electrical_install`, SH-E03, nach DIN EN 60617-11; neu Einbauleuchte, Lichtband, Büroleuchte, Rettungszeichenleuchte, Wartungsschalter, Zugschalter, Lautsprecheranschluss, Raumthermostat, Deckenventilator, Brandmeldetaster; die übrigen 17 Visio-Shapes sind vorhandene Master) | P3 | fertig | dio stencils/plans, dio stencils/services/names; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-176 | Fahrzeuge (`site_vehicles`, 28; europäische Maße nach EU 96/53, Wendekreise als Kreisring aus Shape-Daten) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – („Schienenbus“ als Stadtbus, Schulbus als europäischer Bus) |
| SH-177 | Fahrzeuge – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-176, abgedeckt durch `site_vehicles`, JD47 |
| SH-178 | Gartenzubehör (`site_garden`, 31; Zäune und Mauern als Streifen auf der Achse, in die Tore einrasten, Beläge mit Größe in den Shape-Daten, Gartenregner aus SH-168) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – (Gartenweg ergänzt) |
| SH-179 | Gartenzubehör – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-178, abgedeckt durch `site_garden`, JD47 |
| SH-180 | Gebäudekern (`bld_core`, 27: Treppen nach DIN 1356-1 mit Steigungen aus den Shape-Daten und dem Text „n Stg. h/a“, Fahrtreppe, Aufzüge, Schacht, Rampen, Geländer, Sanitärobjekte, Kabinen, Waschräume) | P3 | fertig | dio stencils/bld (stairs), building_templates.uis; in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-181 | Gebäudekern – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-180, Doppelung (`bld_core`), JD45 |
| SH-182 | Haushaltsgeräte (`appliances`, 21) | P3 | fertig | dio stencils/furnishing; in Visio 16 geprüft (JD46-Gegenprobe) | – (Geräte, die von oben wie ein Schrank aussehen, tragen ihr Kürzel als Text) |
| SH-183 | Haushaltsgeräte – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-182, abgedeckt durch `appliances`, JD46 |
| SH-184 | HLK-Elemente (`hvac_equipment` „HLK-Geräte“, 18: Pumpen und Ventilatoren mit JD38s Zeichnung, Verdichter, Filter, Register, Entfeuchter, Verflüssiger, Trockner, Sammler, Kältemaschine, Revisionsöffnung) | P3 | fertig | dio stencils/services, services_templates.uis; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-185 | HKL-Rohre (`hvac_ducts` „HLK-Kanäle“, 18: Luftkanal als 1D-Shape wie die Wand in echter Größe mit Luftart und Querschnitt, Formstücke mit Größen aus den Shape-Daten, Klappen, Volumenstromregler, Segeltuchstutzen und Schalldämpfer docken in den Kanal) | P3 | fertig | dio stencils/services, services_templates.uis, dio stencils/services/dock, dio stencils/services/label; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-186 | HKL-Steuerungen (`hvac_controls` „HLK-Regelung“, 24: Fühler als Messstellen nach ISA 5.1 / IEC 62424 statt Visios Sechsecken, Stellantrieb, E/A-Modul, Wirklinien) | P3 | fertig | dio stencils/services, services_templates.uis; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-187 | HKL-Steuerungszubehör (`hvac_schematic` „HLK-Anlagenschema“, 30: Zu- und Abluftkanal auf dem Papier, Bauteile nach DIN EN 12792, die in den Kanal docken, Wasserseite mit Pumpe und Ventilen) | P3 | fertig | dio stencils/services, services_templates.uis, dio stencils/services/dock; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-188 | Innen (`interior`, 58) | P3 | fertig | dio stencils/furnishing; in Visio 16 geprüft (JD46-Gegenprobe) | – (Wände, Möbel, Anmerkungen, Bemaßung und Titelblock als Kopien der P2-Master; Visios zweite „Wand“ (Wand.127) als Raum) |
| SH-189 | Interessante Punkte (`bld_poi`, 75 Pins mit eigenen Piktogrammen, die Spitze ist der Ort; Rettung grün, Brandschutz rot nach ISO 3864-1) | P3 | fertig | dio stencils/bld; in Visio 16 geprüft (JD45-Gegenprobe) | – (eigene Piktogramme, Entscheidung des Nutzers; Visios Fehlübersetzungen „Beenden“, „Balken“ als Ausgang und Bar) |
| SH-190 | Interessante Punkte – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-189, Doppelung (`bld_poi`), JD45 |
| SH-191 | Lagerhaus - Versand und Warenannahme (`bld_warehouse`, 20; Titel „Lager – Versand und Warenannahme“; Tore rasten in Wände ein) | P3 | fertig | dio stencils/bld (dock); in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-192 | Möbel (`furniture`, 34) | P2 | fertig | dio stencils/plans (drop auf 1:50); in Visio 16 geprüft (JD31-Gegenprobe) | – (eigene Zeichnung; „Wohnzimmerschrank/Sessel“ als zwei Master) |
| SH-193 | Möbel – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-192, abgedeckt durch `furniture`, JD46 |
| SH-194 | Parkplätze und Straßen (`site_parking`, 25; Stellplätze nach EAR 05, Zahl per Ziehen oder Shape-Daten, Straßen als Streifen, in die Zebrastreifen einrasten) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – |
| SH-195 | Parkplätze und Straßen – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-194, abgedeckt durch `site_parking`, JD47 |
| SH-196 | Pflanzen (`site_plants`, 25; Kronendurchmesser in den Shape-Daten, Hecken als Streifen auf der Achse; Kaktus als Kopie aus SH-192) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – |
| SH-197 | Pflanzen – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-196, abgedeckt durch `site_plants`, JD47 |
| SH-198 | Produktionsstätte - Lagerhaltung und Verteilung (`bld_logistics`, 27; Titel „Fabrik – Lager und Verteilung“) | P3 | fertig | dio stencils/bld; in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-199 | Produktionsstätte - Maschinen und Einrichtungen (`bld_machines`, 25; Titel „Fabrik – Maschinen und Einrichtungen“) | P3 | fertig | dio stencils/bld, building_templates.uis; in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-200 | Ressourcen (`bld_resources`, 9; Räume, Personen, Inventar mit Shape-Daten; Raum-, Inventarbericht und Umzugsliste füllt die App wie JD38s Listen) | P3 | fertig | dio stencils/bld; in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-201 | Rohre und Ventile - Rohre 1 (`piping_pipes1`, 39 und 9 verborgene Linienmuster: Rohrleitung mit Medium, Leitungsarten als Verbinder, Kreuzungen, Abzweige, Rohrhalterungen und Rohrteile, die sich in die Leitung setzen) | P3 | fertig | dio stencils/services, services_templates.uis, dio stencils/services/inline; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-202 | Rohre und Ventile - Rohre 2 (`piping_pipes2`, 19: Rohrverbindungen und Rohrleitungsteile nach DIN 2429 und ISO 10628, JD38s Zeichnung geteilt, dazu Muffen, Glockenmuffe, Auslass) | P3 | fertig | dio stencils/services, services_templates.uis; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-203 | Rohre und Ventile - Ventile 1 (`piping_valves1`, 18: JD38s Armaturen unter eigener NameU, dazu Schraubventil) | P3 | fertig | dio stencils/services, services_templates.uis, dio stencils/services/inline; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-204 | Rohre und Ventile - Ventile 2 (`piping_valves2`, 17: je Visio-Shape ein Ventil mit seinem Antrieb, 16 Antriebe im Kontextmenü) | P3 | fertig | dio stencils/services, services_templates.uis; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-205 | Sanitär (`sanitary` „Sanitär und Heizung“, 17: Sanitärobjekte und Heizkörper in echter Größe, Seiten- und Stirnansichten als Varianten, Speicher, Umwälzpumpe) | P3 | fertig | dio stencils/services, services_templates.uis; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-206 | Schieber, Gitter und Diffusoren (`hvac_diffusers` „Luftdurchlässe und Gitter“, 6: in echter Größe mit Luftart und Volumenstrom, das Wandgitter rastet in eine Wand ein) | P3 | fertig | dio stencils/services, services_templates.uis, dio stencils/services/dock; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| SH-207 | Schränke (`cabinets`, 25) | P3 | fertig | dio stencils/furnishing, furnishing.uis; in Visio 16 geprüft (JD46-Gegenprobe) | – (Oberschränke gestrichelt; „Wandschrank-… 1“ als Brückenschrank, die Schienen als Lichtleisten gedeutet) |
| SH-208 | Schränke – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-207, abgedeckt durch `cabinets`, JD46 |
| SH-209 | Sport- und Freizeitanlagen (`site_sports`, 24; Spielfelder nach den Regeln der Verbände auf Masterseiten 1:200) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – (American Football und Baseball nach US-Regeln, F14) |
| SH-210 | Sport- und Freizeitanlagen – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-209, abgedeckt durch `site_sports`, JD47 |
| SH-211 | Videoüberwachung (`bld_video`, 16; Kameras mit Blickfeld in echter Größe aus Reichweite und Blickwinkel) | P3 | fertig | dio stencils/bld (camera), building_templates.uis; in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-212 | Wände, Rohbau und Strukturen (`bld_structure`, 42; Titel „Wände, Rohbau und Tragwerk“; die Grundteile von SH-213 als Kopien, dazu Außenwand, Türen und Fenster nach DIN 1356-1, die in Wände einrasten, Stützen, Unterzug, Rasterachse, Bodenplatte, (JD47) Rasterdecke für den Deckenspiegel, Türen- und Fensterliste) | P3 | fertig | dio stencils/bld (dock); in Visio 16 geprüft (JD45-Gegenprobe) | – |
| SH-213 | Wände, Türen und Fenster (`walls`, 15) | P2 | fertig | dio stencils/plans/dock, dio stencils/plans/join, plans_walls.uis; in Visio 16 geprüft (JD31-Gegenprobe) | – |
| SH-214 | Öffentliche Plätze (`site_public`, 35) | P3 | fertig | dio stencils/outdoor, outdoor.uis; in Visio 16 geprüft (JD47-Gegenprobe) | – (eigenes Rollstuhl-Piktogramm statt ISO 7001) |
| SH-215 | Öffentliche Plätze – Visio 2013 | P3 | fehlt | – | entfällt: ältere Fassung von SH-214, abgedeckt durch `site_public`, JD47 |
| SH-216 | Freizeitanlagen-Shapes (`map_recreation`, 28; Titel „Freizeitanlagen“; eigene Piktogramme auf Kacheln von 10 mm in der Variantenfarbe des Designs) | P3 | fertig | dio stencils/directions, directions.uis | – |
| SH-217 | Shapes für markante Gebäude o.ä. (`map_landmarks`, 33; Titel „Markante Gebäude“; 3D-Symbole in der Schrägansicht von JD37, Ziel, Nordpfeil, Maßstab für Skizzen statt Visios Maßstab) | P3 | fertig | dio stencils/directions, directions.uis | – |
| SH-218 | Stadtbahn-Shapes (`map_metro`, 8; Linien als Wände eigener Art, die sich aneinanderfügen; Stationen rasten ein; Umsteigestation, Haltestellenbeschriftung) | P3 | fertig | dio stencils/directions (station, starters) | – |
| SH-219 | Straßen-Shapes (`map_roads`, 14; Straßen als Wände eigener Art: Enden fügen sich an Kreuzungen, Kurven und auf eine Achse, Breite aus den Shape-Daten; Brücke und Straßenunterbrechung rasten ein; Kleeblatt, Raute) | P3 | fertig | dio stencils/directions (join, junction, bridge), directions.uis | – |
| SH-220 | Verkehrs-Shapes (`map_transport`, 29; Verkehrszeichen nach dem Wiener Übereinkommen in der Form der StVO; intelligente Straßen mit Straßenart, Biegepunkten, Entfernung, Kreuzungen und Versatz) | P3 | fertig | dio stencils/directions (smart, smartjunction), directions.uis | Visios Steuerpunkt „An benachbartes Straßenstück kleben“ fehlt mit Absicht: freie Enden fügen sich von selbst an |
| SH-221 | Wegbeschreibung 3D-Shapes (`map_directions_3d`, 39; isometrische Kacheln 20 × 10 mm, Pin in der Mitte der Bodenzelle) | P3 | fertig | dio stencils/directions (starters), directions.uis | Kacheln drehen nicht (Spiegeln statt Drehen); Kurve und Rampe nur in den Lagen, die Spiegeln ergibt |
| SH-222 | Chen-Datenbanknotation (`db_chen`, 10) | P2 | fertig | dio stencils/software, software_templates.uis | – |
| SH-223 | Crow's Foot-Datenbanknotation (`db_crows_foot`, 7; Titel „Krähenfuß-Datenbanknotation“) | P2 | fertig | dio stencils/software/lists, software_lists.uis, software_templates.uis | – |
| SH-224 | Entitätsbeziehung (`db_entity_relationship`, 9) | P2 | fertig | dio stencils/software/lists | – |
| SH-225 | IDEF1X-Datenbanknotation (`db_idef1x`, 6) | P2 | fertig | dio stencils/software/lists | – |
| SH-226 | Objekt - relational (`db_object_relational`, 12; Titel „Objektrelational“) | P2 | fertig | dio stencils/software/lists | – |
| SH-227 | UML-Datenbanknotation (`db_uml`, 6) | P2 | fertig | dio stencils/software/lists | – |
| SH-228 | Allgemeine Symbole (Drahtmodell) (`wf_icons`, 79; Titel „UI-Symbole“) | P3 | fertig | dio stencils/wireframe, wireframe_templates.uis | – (eigene Zeichnungen allgemein üblicher Motive) |
| SH-229 | Cursor und Gesten (`wf_pointers`, 26; Titel „Zeiger und Gesten“) | P3 | fertig | dio stencils/wireframe | – („Überfüllen“ heißt Spreizen) |
| SH-230 | Mobile Karten und Container (`wf_mobile_containers`, 21) | P3 | fertig | dio stencils/wireframe/frames, dio stencils/wireframe/frames/member, wireframe_templates.uis | – (Visios drei Rahmen sind ein Master mit Bildschirmgröße im Kontextmenü; dazu ein Tablet-Bildschirm) |
| SH-231 | Mobile Medien (`wf_mobile_media`, 13) | P3 | fertig | dio stencils/wireframe | – |
| SH-232 | Mobile Navigation (`wf_mobile_nav`, 14) | P3 | fertig | dio stencils/wireframe/bars, dio stencils/wireframe/accordion, wireframe_templates.uis | – (Akkordeon 1 und 2 sind ein Master mit Marke im Kontextmenü) |
| SH-233 | Mobile Steuerelemente (`wf_mobile_controls`, 20) | P3 | fertig | dio stencils/wireframe/actions, dio stencils/wireframe/slider, wireframe_templates.uis | – |
| SH-234 | Mobiler Text und Anmerkungen (`wf_mobile_text`, 19) | P3 | fertig | dio stencils/wireframe/actions | – |
| SH-235 | Web- und Mediensymbole (Drahtmodell) (`wf_media_icons`, 26) | P3 | fertig | dio stencils/wireframe | – |
| SH-236 | Web-Navigation (`wf_web_nav`, 12) | P3 | fertig | dio stencils/wireframe/bars, dio stencils/wireframe/copies | – |
| SH-237 | Webcontainer (`wf_web_containers`, 15) | P3 | fertig | dio stencils/wireframe/browser, dio stencils/wireframe/copies, wireframe_templates.uis | – |
| SH-238 | Webmedien (`wf_web_media`, 12) | P3 | fertig | dio stencils/wireframe/copies | – |
| SH-239 | Websteuerelemente (`wf_web_controls`, 20) | P3 | fertig | dio stencils/wireframe/actions, dio stencils/wireframe/copies, wireframe_templates.uis | – |
| SH-240 | Webtext und -anmerkungen (`wf_web_text`, 17) | P3 | fertig | dio stencils/wireframe/actions, dio stencils/wireframe/copies | – |
| SH-241 | Allgemeine Symbole (Software) (`sw_symbols`, 22) | P3 | fertig | dio stencils/sw, dataflow_templates.uis | – (JD39s Zeichnungen der UI-Symbole in der Variantenfarbe des Designs) |
| SH-242 | COM und OLE (`sw_com_ole`, 16) | P3 | fertig | dio stencils/sw/actions | – |
| SH-243 | Cursor (`sw_cursors`, 14) | P3 | fertig | dio stencils/sw | – (JD39s Zeiger unter eigenen Namen, QuickInfo neu) |
| SH-244 | Datenflussdiagramm-Shapes (`sw_dfd`, 21; Titel „Datenfluss (Yourdon/DeMarco)“) | P3 | fertig | dio stencils/sw/fields, dio stencils/sw/flow, dataflow_templates.uis | – (Visios „Variabler Zustand“, „Objektbeschriftung“ und „Ovaler Prozess (Datenübertragung)“ ohne Gegenstück in der Notation entfallen; Ward/Mellors Steuerprozess, Ereignisspeicher und Steuerfluss dazu) |
| SH-245 | Dialoge (`sw_dialogs`, 17) | P3 | fertig | dio stencils/sw/actions, dataflow_templates.uis | – (Statusleiste „schlicht“ = Statusleiste mit einem Feld; eine senkrechte Statusleiste kennt Windows nicht) |
| SH-246 | Gane-Sarson (`sw_gane_sarson`, 4; Titel „Datenfluss (Gane-Sarson)“) | P3 | fertig | dio stencils/sw/gane_sarson, dataflow_templates.uis | – |
| SH-247 | Speicherobjekte (`sw_memory`, 14) | P3 | fertig | dio stencils/sw/actions | – |
| SH-248 | Sprachebenen-Shapes (`sw_structure`, 13; Titel „Strukturdiagramm“) | P3 | fertig | dio stencils/sw/actions | – (Visios „Programmstruktur“ und „Flussdiagramm-Symbole“ ohne Gegenstück in der Notation entfallen; Transaktionszentrum, Informationscluster dazu) |
| SH-249 | Steuerelemente (`sw_controls`, 16) | P3 | fertig | dio stencils/sw/list_box, dio stencils/sw/actions | – |
| SH-250 | Symbolleisten (`sw_toolbars`, 19) | P3 | fertig | dio stencils/sw/actions | – |
| SH-251 | UML-Aktivität (`uml_activity`, 10) | P2 | fertig | dio stencils/software | – |
| SH-252 | UML-Anwendungsfall (`uml_use_case`, 8) | P2 | fertig | dio templates/starter, software_templates.uis | – |
| SH-253 | UML-Klasse (`uml_class`, 15) | P2 | fertig | dio stencils/software/lists, dio stencils/software/composite, software_lists.uis | – |
| SH-254 | UML-Kommunikation (`uml_communication`, 6) | P2 | fertig | dio stencils/software | – |
| SH-255 | UML-Komponente (`uml_component`, 10) | P2 | fertig | dio stencils/software/composite | – |
| SH-256 | UML-Sequenz (`uml_sequence`, 13) | P2 | fertig | dio stencils/software, dio templates/starter | – |
| SH-257 | UML-Statuscomputer (`uml_state`, 9; Titel „UML-Zustandsautomat“) | P2 | fertig | dio stencils/software | – |
| SH-258 | UML-Verteilung (`uml_deployment`, 18) | P2 | fertig | dio stencils/software | – |
| SH-259 | Unternehmensanwendung (`sw_enterprise`, 19) | P3 | fertig | dio stencils/sw | – (Rechner aus den gemeinsamen Netzwerksymbolen) |
| SH-260 | Web- und Mediensymbole (Software) (`sw_media`, 36) | P3 | fertig | dio stencils/sw/icons | – |
| SH-261 | Konzeptionelle Website-Shapes (`web_concept`, 14) | P3 | fertig | dio stencils/wireframe, wireframe_templates.uis | – (Start/Homepage, die zwei Seitenelemente und die zwei Siteübersichtsrahmen sind je ein Master mit Wahl im Kontextmenü) |
| SH-262 | Websiteübersicht-Shapes (`web_sitemap`, 42) | P3 | fertig | dio stencils/wireframe, wireframe_templates.uis | – (eigene Zeichnungen; Visios vier farbige Markierungen, darunter „Blaues Dreieck“, sind ein Master mit Formwahl im Kontextmenü; ergänzt: Verzeichnis, Server, Weiterleitung, externer und fehlerhafter Link, unbekanntes Protokoll) |
| SH-263 | Gantt-Diagramm-Shapes (`gantt`, 14) | P3 | fertig | dit stencils/schedule/gantt, dit stencils/schedule; gantt.uis; core gantt::tests; in Visio 16 geprüft (JD40-Probe) | – |
| SH-264 | Kalender-Shapes (`calendar`, 40) | P3 | fertig | dit stencils/schedule/calendar, dit stencils/schedule; calendar.uis; core calendar::tests; in Visio 16 geprüft (JD40-Probe) | – (Ereignis- und Wettersymbole eigene Zeichnungen) |
| SH-265 | PERT-Diagramm-Shapes (`pert`, 9) | P3 | fertig | dit stencils/schedule/pert, dit stencils/schedule; core pert::tests; in Visio 16 geprüft (JD40-Probe) | – |
| SH-266 | Zeitachsen-Shapes | P2 | fertig | dit stencils/timeline; timeline.uis; core timeline::tests | – |
| SH-267 | Anmerkungen (`annotations`, 39) | P2 | fertig | dio stencils/plans, dio stencils/plans/values/scale; in Visio 16 geprüft (JD31-Gegenprobe) | – |
| SH-268 | Bemaßung - Technik (`dimensions`, 25) | P2 | fertig | dio stencils/plans/values/dimension, plans_walls.uis; in Visio 16 geprüft (JD31-Gegenprobe) | „Gewichtetes Trapping“ nicht gebaut (Bedeutung unklar, FEATURES 4.13) |
| SH-272 | Beschriftungen (`callouts`, 39 + Tipp) | P1 | fertig | structures_callout.uis, callouts_auto_dimension.uis; dit stencils/structure; in Visio 16 geprüft (JD31-Gegenprobe) | – (JD31: Benutzerdefinierte Beschriftung 1–3, Rahmen, Zeigerlinie und Linienende im Kontextmenü) |
| SH-274 | Symbole (`signs`, 33) | P2 | fertig | dio stencils/plans; in Visio 16 geprüft (JD31-Gegenprobe) | – (eigene Piktogramme, Entscheidung des Nutzers; „Recycling 1“ nicht nachgebaut) |
| SH-276 | Titelblöcke (`title_blocks`, 29) | P2 | fertig | dio stencils/plans/values/title_block; in Visio 16 geprüft (JD31-Gegenprobe) | – |
| SH-277 | Verbinder (`connectors`, 69) | P1 | fertig | dio stencils/shapes/1d | – (Verhalten: siehe Auffälligkeiten) |
| SH-279 | Express-G (`express_g`, 17 nach ISO 10303-11 Anhang D) | P3 | fertig | dio stencils/notations | – („Beziehungszeiger“ unklar und „Zeichenblatt-Referenz“ doppelt: entfallen) |
| SH-280 | Jackson (`jackson`, 8: JSP-Komponenten mit Folge, Wiederholung, Auswahl im Kontextmenü; JSD) | P3 | fertig | dio stencils/notations | – |
| SH-281 | ORM-Diagramm (`orm`, 27 in der ORM-2-Notation; Faktentypen mit 1–8 Rollen aus Shape-Daten statt Rollen-Listen) | P3 | fertig | dio stencils/notations | – (die ORM-1-Pfeilstriche links/Mitte/rechts entfallen) |
| SH-282 | ROOM (`room`, 24 in der Form der eTrice-Werkzeuge) | P3 | fertig | dio stencils/notations | – (optionale Akteurreferenz, History und Gruppenübergang gedeutet) |

### 4.14 Vorschläge für eigene Kategorien

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| SH-E01 | Kubernetes und Container-Plattformen (`kubernetes`, 43) | P2 | fertig | dio stencils/architecture (k8s/icons, k8s/frames, drop), dio templates, architecture_templates.uis; in Visio 16 geprüft (JD34a-Gegenprobe) | – (offizielle Symbole, Apache-2.0; die sechs Komponenten ohne ihre Kurzbeschriftung, Helm-Chart eigene Zeichnung) |
| SH-E02 | C4-Modell (`c4`, 17) | P2 | fertig | dio stencils/architecture (levels, external, boundary, relationship, drop), dio templates, architecture_templates.uis; in Visio 16 geprüft (JD34a-Gegenprobe) | – |
| SH-E03 | Elektro-Hausinstallation (`electrical_install`, 37) | P2 | fertig | dio stencils/plans, dio templates/starter; in Visio 16 geprüft (JD31-Gegenprobe) | – |
| SH-E05 | Smart Home und Gebäudeautomation (`smart_home`, 34) | P2 | fertig | dio stencils/building, dio templates (Vorlage Gebäudeautomation mit Startdiagramm); in Visio 16 geprüft (JD34-Gegenprobe) | – |
| SH-E08 | Flucht- und Rettungspläne (`escape_plan`, 32, eigene Piktogramme) | P2 | fertig | dio stencils/building, dio templates (Vorlage Flucht- und Rettungsplan 1:100 mit Startdiagramm); in Visio 16 geprüft (JD34-Gegenprobe) | – |
| SH-E13 | Netzwerk-Dokumentation im JFNetworker-Stil (`net_docs`, 21) | P2 | fertig | dio stencils/building (Ports, PoE, Kabelarten), dio templates (Vorlage Netzwerk-Dokumentation mit Startdiagramm); in Visio 16 geprüft (JD34-Gegenprobe) | – |

## 5. Vorlagen, Diagrammtypen und Assistenten

### 5.1 Vorlagen-Infrastruktur

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| VL-01 | Vorlagenkatalog | P1 | fertig | templates.uis, network_templates.uis | – |
| VL-02 | Vorlagen-Inhalt | P1 | fertig | dio templates (402), templates.uis | – (Regelsätze werden mitgeschrieben, Prüfung erst JD24) |
| VL-03 | Eigene Vorlagen | P1 | fertig | templates_own.uis (`.vstx` öffnen = neue Zeichnung; Dateimanager über PACKAGE `filetypes`) | – |
| VL-04 | Vorlagenabhängige Register | P1 | fertig | templates.uis (CFF-Register mit der Vorlage), (JD51) plan_register.uis (Register Plan aus der Vorlage, nach Speichern und Öffnen), plan_visio.uis, space_plan_visio.uis, process_visio.uis (Register bei Zeichnungen aus Visios Vorlagen), io template::tests | – (übrige Register kommen mit P2/P3-Vorlagen) |

### 5.2 Vorlagen nach Kategorie

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| VL-10 | Leere Zeichnung | P1 | fertig | templates.uis | – |
| VL-11 | Standarddiagramm | P1 | fertig | templates.uis, dio templates | – |
| VL-12 | Blockdiagramm, Blockdiagramm mit Perspektive, 3D-Blockdiagramm | P2 | fertig | business_templates.uis, templates_3d.uis, dio templates/starter/glue, dit stencils/3d; in Visio 16 geprüft (JD37-Gegenprobe) | – (mit Perspektive: die Blöcke kleben im Startdiagramm am Fluchtpunkt) |
| VL-20 | Standardflussdiagramm | P1 | fertig | templates.uis, dio templates | – |
| VL-21 | Funktionsübergreifendes Flussdiagramm | P1 | fertig | templates.uis, structures_cff.uis | – |
| VL-22 | BPMN-Diagramm | P2 | fertig | process_templates.uis, dio templates (Regelsatz BPMN, Startdiagramm mit Actions) | – |
| VL-23 | Arbeitsflussdiagramm (2D/3D) | P2 | fertig | process_templates.uis, templates_3d.uis, dio templates; in Visio 16 geprüft (JD37-Gegenprobe) | – (3D als eigene Vorlage „Arbeitsflussdiagramm 3D“) |
| VL-24 | IDEF0-Diagramm (Startdiagramm „Beispiel: Auftrag abwickeln“ im Formblatt) | P3 | fertig | notation_templates.uis, dio templates | – |
| VL-25 | SDL-Diagramm (Startdiagramm „Beispiel: Zähler“) | P3 | fertig | notation_templates.uis, dio templates | – |
| VL-30 | Organigramm, Organigramm-Assistent | P2 | fertig | orgchart_templates.uis, dio stencils/orgchart/template, dio stencils/orgstyles/starters, dio templates | – |
| VL-32 | Ursache-Wirkung-Diagramm (Ishikawa) | P2 | fertig | business_templates.uis, dio templates/starter/glue | – |
| VL-33 | Auditdiagramm, EPK-Diagramm | P2 | fertig | process_templates.uis, bp_templates.uis, dio templates (Regelsatz EPK; Auditdiagramm mit dem Regelsatz Flussdiagramm, JD36) | – |
| VL-34 | Fehlerstrukturanalyse | P3 | fertig | dio templates (Startdiagramm, Verbinder als Baum), bp_templates.uis | – |
| VL-35 | ITIL-Diagramm | P3 | fertig | dio templates, bp_templates.uis | – |
| VL-36 | Six Sigma, House of Quality, TQM | P3 | fertig | dio templates (Six Sigma mit House of Quality und DMAIC, TQM-Diagramm), bp_templates.uis | – |
| VL-37 | Wertstromdiagramm | P3 | fertig | dio templates (A3), bp_templates.uis | – |
| VL-38 | Diagramme und Grafiken, Marketingdiagramme | P2 | fertig | business_charts.uis, dio templates | – |
| VL-40 | Grundlagen Elektrotechnik, Schaltkreise und Logik, Industriesteuerungen, Elektrische Systeme (`electrical`, (JD35) `electrical_circuits`, `electrical_control`, `electrical_systems`, je mit Startschaltplan) | P2 | fertig | electrical_templates.uis, electrical_p3.uis, dio templates, dio stencils/electrical | – |
| VL-41 | Teile und Baugruppen, Fluidtechnik (`mech_parts` mit Startdiagramm „Beispiel: Schweißkonsole“ in echten Maßen, `fluid_power` mit „Beispiel: Pneumatische Steuerung“) | P3 | fertig | mech_templates.uis, dio templates; in Visio 16 geprüft (JD41-Gegenprobe) | – |
| VL-50 | Standardnetzwerk (2D/3D) | P1 | fertig | network_templates.uis, network_devices.uis, dio templates | – (3D-Form braucht P3-Schablonen) |
| VL-51 | Detailliertes Netzwerk (2D/3D) | P1 | fertig | network_templates.uis, network_3d.uis, dio templates, reports.uis (Netzwerkgeräte, Netzwerkausstattung mitgeliefert); in Visio 16 geprüft (JD37-Gegenprobe) | – (3D als eigene Vorlage „Detailliertes Netzwerk 3D“; die Raumelemente in beiden) |
| VL-52 | Rack-Diagramm | P1 | fertig | network_templates.uis, network_rack.uis | – (Startdiagramm nur mit leerem Gestell) |
| VL-42 | R&I-Fließbild, Verfahrensfließbild (Startdiagramme „Beispiel: R&I-Fließbild“ und „Beispiel: Destillation“) | P3 | fertig | process_templates.uis, dio templates | – |
| VL-54 | AWS-Architektur (Startdiagramm „Beispiel: Webanwendung“) | P2 | fertig | aws.uis, dio templates | – |
| VL-60 | Grundriss, Hausplan, Büroplan (`floor_plan`, `home_plan`, `office_plan`) | P2 | fertig | dio templates; in Visio 16 geprüft (JD31-Gegenprobe) | – (Bad/Küche SH-165 ist P3) |
| VL-61 | Elektro- und Telekommunikationsplan (`electrical_plan`) | P2 | fertig | dio templates; in Visio 16 geprüft (JD31-Gegenprobe) | – |
| VL-62 | HLK-Plan, HLK-Steuerungslogik, Sanitär- und Rohrleitungsplan (`hvac_plan`, `hvac_control`, `plumbing_plan`, je mit Startdiagramm) | P3 | fertig | dio templates, services_templates.uis; in Visio 16 geprüft (JD44-Gegenprobe) | – |
| VL-63 | Deckenspiegel, Lageplan, Raumplan, Fabrikplan, Sicherheits- und Zutrittsplan, Flucht- und Rettungsplan (`ceiling_plan`, `site_plan`, `space_plan`, `plant_layout`, `security_plan` mit Startdiagrammen; Flucht- und Rettungsplan ist JD34s `escape_plan`) | P3 | fertig | dio templates, building_templates.uis, outdoor.uis; in Visio 16 geprüft (JD45- und JD47-Gegenprobe) | – (Lageplan mit den Außenanlagen und Deckenspiegel mit Rasterdecke und Luftdurchlässen seit JD47) |
| VL-64 | Wegbeschreibung, Wegbeschreibung 3D (`directional_map`, `directional_map_3d` mit Startdiagrammen) | P3 | fertig | dio templates, dio stencils/directions (starters), directions.uis | – |
| VL-70 | UML (Klasse, Sequenz, Anwendungsfall, Aktivität, Komponente, Verteilung, Zustand, Kommunikation) | P2 | fertig | software_templates.uis, dio templates | – |
| VL-71 | Datenbankmodell (Krähenfuß, Chen, IDEF1X, UML-Datenbank, objektrelational) | P2 | fertig | software_templates.uis, dio templates | – |
| VL-72 | Datenflussdiagramm (Gane-Sarson, Yourdon) (`dfd`, Startdiagramme Yourdon und Gane-Sarson, Regelsatz) | P3 | fertig | dataflow_templates.uis, dio templates | – |
| VL-73 | Wireframe (Web, Mobil) (`wireframe_web`, `wireframe_mobile`) | P3 | fertig | wireframe_templates.uis, dio templates | – |
| VL-74 | Websiteübersicht, konzeptionelle Website (`website_map`, `website_concept`) | P3 | fertig | wireframe_templates.uis, dio templates | – (eine Übersicht aus einer bestehenden Website erzeugen ist nicht Teil der Zeile) |
| VL-80 | Zeitachse | P3 | fertig | dio templates; timeline.uis | – |
| VL-81 | Kalender | P3 | fertig | dio templates; calendar.uis; io ics::tests | – |
| VL-82 | Gantt-Diagramm, PERT-Diagramm | P3 | fertig | dio templates; gantt.uis; core pert::tests | – |

### 5.3 Assistenten und Generatoren

| ID | Feature | Prio | Stand | Beleg | Fehlt |
|---|---|---|---|---|---|
| AS-01 | Organigramm-Assistent | P2 | teilweise | orgchart_import_csv.uis, orgchart_import_xlsx.uis, orgchart_import_errors.uis, orgchart_sample.uis, orgchart_templates.uis; core orgchart::tests | welche Felder auf der Karte stehen (immer Name und Titel, die übrigen werden Shape-Daten); Kopien auf anderen Seiten nur über die gemeinsame Datenzeile synchron (eine Änderung von Hand nicht) |
| AS-03 | Datenauswahl-Assistent | P2 | fertig | data_import_xlsx.uis, data_import_csv.uis (Quelle, Bereich, Spalten und Zeilen, Schlüssel) | – |
| AS-04 | Daten verknüpfen | P2 | fertig | data_link.uis (Seite oder Auswahl, mehrere Paare, ersetzen, Rückgängig) | – |
| AS-05 | Berichtsdefinition | P2 | fertig | reports.uis (vier Schritte, Kriterium, Spalten, Teilergebnisse, Sortieren, In dieser Zeichnung), reports_output.uis (.vrd öffnen) | – |
| AS-07 | Gantt-Optionen | P3 | teilweise | gantt.uis (Gantt-Optionen beim Ablegen); core gantt::tests (Skala, Arbeitswoche); Vorgänge importieren und exportieren (CSV, Excel) ohne eigenes Skript | Project-XML; Format der Balken (Formen und Farben je Vorgangsart) |
| AS-08 | Zeitachse/Kalender konfigurieren | P3 | fertig | timeline.uis (Zeitachse konfigurieren), calendar.uis (Kalender konfigurieren); io ics::tests (iCalendar) | – |
| AS-11 | Shapes nummerieren, Array, Maßlinien | P2 | fertig | tools_number.uis (Auswahlreihenfolge, Zeilen, Präfix/Start/Schritt, vor/nach dem Text, Undo, Weiterzählen beim Ablegen), tools_array.uis (2×3 mit Abstand, Mitte zu Mitte, Richtung), tools_dimension.uis (zwischen zwei Shapes, an einem Shape, als Werkzeug; folgt beim Verschieben); core tools::tests; Visio-Gegenprobe JD21 offen | – |
| AS-17 | Verhalten-Assistent (ohne Formeln) | P2 | fehlt | – | → JD23 |
| AS-20 | Verbundene Zeichnung aus Text | P2 | fertig | data_text_drawing.uis (Vorschau der Datensätze und Probleme als Tabelle, Trennzeichen und Einheit, Master-Zuordnung aus geöffneten Schablonen und Zeichnung, angezeigte oder neue Seite) | – |

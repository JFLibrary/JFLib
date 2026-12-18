# ENGINE_LEISTUNG -- Forschungswelle L1: Laden, Speicher, Bild

Stand 18.12.2026. Die Forschungswelle zur Leistung der Engine (Wunsch des Nutzers vom 18.12.: Welten, Texturen und Objekte so laden,
dass es auch für komplexe Spiele trägt; der Übungsplatz Munster ist der Prüfstein). Drei Teile, je ein Agent: „Auf der Platte“ (was
auf der Platte liegt und wie es gelesen wird), „Im Speicher“ (was wann im Speicher und auf der Grafikkarte ist), „Im Bild“ (was GPU
und CPU je Bild ausgeben). Das Ergebnis ist ein gemessener Plan, kein fertiges System; die Umsetzungswelle entscheidet der Nutzer.

## Im Speicher

Agent „laden“, Zweig `claude/l1-laden` (Basis 97caa6049). Gemessen auf dem Hauptrechner (Ryzen 5 3600, RTX 2070 SUPER mit 8 GB,
Windows 11), Release, offscreen, 1920 × 1080. Auf der Maschine bauten und testeten zwei andere Agenten und eine andere Sitzung; die
GPU war geteilt (`nvidia-smi` zeigte 2,6 bis 3,4 GB belegt und 7 bis 41 % Last durch andere). Speicherzahlen hängen davon kaum ab,
Zeiten schon: Ladezeiten sind unter dieser Last gemessen. Bilder und Rohdaten: `C:\Users\jakob\Documents\JFLib-wip-archiv\l1-laden\`.

### Kurz

- **Private Bytes unter Windows sind eigener Speicher plus der ganze Grafikspeicher** (gemessen: Windows legt für jede Zuteilung auf
  der GPU eine Rückfallfläche in den Adressraum des Prozesses). In der Stadt sind von 2,5 bis 3,0 GB privat 2,0 bis 2,3 GB die GPU
  und 0,25 bis 0,9 GB der eigene Heap. Das Ziel 1,5 GB heißt also: GPU und Heap zusammen. Vorschlag: zwei Ziele (Frage 1).
- **Munster hält 2,75 GB auf der GPU, davon rund 1,5 GB, was es nie zeichnet**: die Wracks (600 MB Netze, 175 MB Texturen), Werkstatt,
  Auto und Werkbank der Stadt, leeren Platz in Pools und Arrays. Und die Texturen aller 25 Fahrzeuge in voller Größe (530 MB).
- **Prototyp Mip-Strom** (Texturen der Fahrzeuge nur so groß, wie der Bildschirm sie braucht): 26 bis 39 MB statt 530 MB, kein
  sichtbares Nachladen zu Fuß, im Auto und nach einem Sprung (höchstens 0,001 % der Pixel um mehr als 8 von 255 anders).
- **Prototyp „schlank“** (ohne das, was Munster nie zeichnet) **mit Mip-Strom: Munster mit 0,98 GB auf der GPU und 1,44 bis 1,49 GB
  privat statt 2,77 und 3,3 bis 3,5 GB, geladen in 5,4 statt 9 bis 22 s** (unter Last). Beides braucht kein neues System; es ist
  der erste Schritt der Umsetzung (R1, R2).
- **Der Heap der Stadt wächst beim Gehen von 0,25 auf 0,8 GB** und sinkt nicht wieder; die Zellen sind es nicht. Ursache offen (die
  Allokation behält kleine Blöcke, oder Caches je Zelle).
- **Entwurf**: eine Residenz für alles (Zellen, Modelle, Texturen, Netze) mit einer Prioritätsliste, festen Pools nach einem Budget je
  Qualitätsklasse und der kleinsten Stufe von allem als Grundstufe. Neun Stücke, zusammen rund 35 bis 48 Agent-Stunden.

### Wie Windows zählt: private Bytes sind eigener Speicher plus Grafikspeicher

Das Ziel „höchstens 1,5 GB private Bytes“ kann die Stadt mit 1,9 GB auf der Grafikkarte nicht erreichen, und das liegt nicht an
einem Fehler: **Windows rechnet jede Zuteilung auf der Grafikkarte dem Prozess als private Bytes an.** Gemessen mit dem neuen
Werkzeug `tools/proc_memory.py`, das einen Prozess von außen abtastet (Seiten seines Adressraums nach Art, die Zähler „GPU Process
Memory“ von Windows) und jede Zeile, die das Programm ausgibt, mit dem Stand in diesem Augenblick versieht:

| Stadt, Stehen am Markt | MB |
| --- | --- |
| private Bytes (Commit des Prozesses, „Zugesicherte Größe“ im Task-Manager) | 2 524 |
| davon Seiten mit Lesen/Schreiben: der Heap des Spiels, der Treiber, Stapel | 245 |
| davon Seiten, die *write-combined* eingeblendet sind | 2 264 |
| Grafikkarte laut Windows (GPU Process Memory, Total Committed) | 2 019 |
| Grafikkarte laut lib/gpu (alle Blöcke, `memory_reserved`) | 1 964 |
| Arbeitsspeicher (Working Set) | 638 |

Die write-combined Seiten folgen dem Grafikspeicher in jedem Abschnitt des Ladens und des Spiels (Abstand 0 bis 250 MB, in Munster
2 832 gegen 2 817 MB): Der Videospeicher-Manager von Windows (WDDM) hält für jede Zuteilung eine Rückfallfläche im Adressraum des
Prozesses bereit, damit er sie bei Not in den Hauptspeicher auslagern kann. Sie kostet Commit (Hauptspeicher plus Auslagerungsdatei
als Zusage), aber keinen Arbeitsspeicher, solange nichts ausgelagert wird: Der Arbeitsspeicher bleibt bei 0,6 bis 1,1 GB. Microsoft
schreibt das nirgends so deutlich; der DirectX-Blog sagt, Videospeicher sei „nur durch das gesamte Commit-Limit des Systems
begrenzt“, und eine Messung im NVIDIA-Forum fand dasselbe für D3D12 (Quellen unten). Auf anderen Treibern unter Windows (AMD, Intel)
ist es nicht gemessen; Linux, macOS und Android zählen Grafikspeicher nicht so.

**Folge für die Ziele.** „Private Bytes“ sind unter Windows die Summe aus eigenem Speicher und Grafikspeicher. Ich schlage vor, zwei
Ziele getrennt zu führen: den **eigenen Speicher** (Heap, gemessen als Seiten mit Lesen/Schreiben) und den **Grafikspeicher**
(Budget je Klasse, unten). 1,5 GB private Bytes hieße sonst z. B. 0,3 GB Heap und 1,2 GB GPU.

### Was heute ist

**Die Stadt** (`game2 --bench --bench-teil stadt`, mit Leuten, Verkehr und Bahn; Höchstwerte je Teil, Median in Klammern):

| | Stehen am Markt | Gehen (90 s) | Fahren (93 s) |
| --- | --- | --- | --- |
| Arbeitsspeicher | 698 (638) | 962 (883) | 1 109 (979) |
| private Bytes | 2 578 (2 524) | 2 978 (2 883) | 3 045 (2 926) |
| eigener Heap (Lesen/Schreiben) | 245 (245) | 862 (768) | 943 (818) |
| Grafikkarte (Windows) | 1 948 | 2 007 | 2 024 |
| darin Texturen / Netze in ihrem Platz (render3d) | 973 / 454 in 576 | 973 / 557 in 624 | 973 / 563 in 624 |
| beim Laden davor, höchstens: Heap / private Bytes | 1 346 / 3 317 | 1 295 / 3 631 | 923 / 2 958 |

**Woher die privaten Bytes der Stadt kommen** (die Frage aus der Grundlagenrunde): 2,0 bis 2,3 GB sind die Rückfallfläche des
Grafikspeichers (oben), davon 973 MB Texturen, 450 bis 560 MB Netze in 576 bis 624 MB Platz, rund 450 MB Ziele, Schatten und Listen
und 80 bis 100 MB Speicher, den die CPU beschreibt (Upload-Puffer, `memory_reserved_host`, neu). Staging, das bleibt, ist es also
nicht (der vermutete Grund): Der Upload-Ring von lib/gpu gibt große Puffer nach einer Sekunde zurück. Der Rest ist der eigene Heap, und
der **wächst beim Gehen von 245 auf 815 MB** (`--speicher-zeilen`, alle 10 s), mit Leuten und Verkehr wie ohne (202 → 778 MB): in
Stufen, jedes Mal, wenn Stücke kommen, und er sinkt nicht wieder. Die Zellen, die die Streamer halten, sind es nicht (nah 5 bis 60 MB,
die Kollision der ganzen Stadt 63 MB, fern 0, nichts wartet). Zwei Verdächtige, nicht mehr getrennt gemessen: die Allokation von
lib/rt gibt kleine Blöcke (bis 2 KB) nie an das System zurück und hält bis 32 MB mittlerer Läufe; was beim Entpacken einer Zelle
in vielen kleinen Stücken entsteht, bleibt also als freie Liste liegen. Und was lib/games `Assets` und die `CellScene` je Zelle
behalten (Stufen, Texturdateien bis zum Hochladen). Ein Zähler je Größenklasse in lib/rt (additiv, nur auf Wunsch) würde es klären.

**Munster** (`game2 --speicher --uebungsplatz`, neu): alles wird beim Start geladen und bleibt, nichts kommt oder geht. An jedem Ort
(Heide, Fahrt über die Heide, Hof, über dem Hof, in der Luft, im Gefecht mit zwei zerstörten Fahrzeugen) dieselben Zahlen:

| Munster | MB |
| --- | --- |
| Arbeitsspeicher | 500 bis 1 050 (je nach Lauf) |
| private Bytes | 3 250 bis 3 483 |
| eigener Heap | 416 bis 444 |
| Grafikkarte (Windows) | 2 740 dediziert, 75 bis 90 geteilt |
| Grafikkarte (lib/gpu, alle Blöcke) | 2 749 bis 2 804, davon für die CPU sichtbar 45 (296 gleich nach dem Laden) |
| Texturen: Arrays / Inhalt | 1 132 / rund 800 (1 564 Texturen) |
| Netze: belegt / Platz | 868 / 1 167 |
| Rest (Ziele, Schatten, Gelände, Pflanzen, Rauch, Listen) | rund 450 |

Was beim Laden dazukommt (Zeilen `#` von `--speicher`, render3d zählt):

| nach | Texturen (Arrays) | Netze (belegt) | was |
| --- | --- | --- | --- |
| Werkstatt | 57 (134 MB) | 1 MB | die Werkstatt der Stadt; dazu reserviert Munster den Netzplatz der Stadt (576 MB) |
| Figuren, Wagen | 133 (268 MB) | 12 MB | die Figur (gebraucht: die Besatzungen) und das Auto der Stadt (nicht gebraucht) |
| Werkbank | 142 (273 MB) | 19 MB | die Geräte der Werkbank (nicht gebraucht) |
| Fahrzeuge | 1 378 (1 043 MB) | 817 MB | 25 Arten mit je zwei Wracks, 81 Modelle, 8,8 Mio. Dreiecke; Texturen 531 MB Inhalt |
| davon die Wracks | | **599 MB** | und 175 MB Texturen: drei Viertel der Netze der Fahrzeuge |
| Übungsplatz | 1 564 (1 133 MB) | 869 MB | Boden, weites Land, 21 611 Bäume, Bauten, Kraut (54 MB Texturen) |

**Was Munster hält und nie zeichnet**, solange nichts zerstört ist: die Wracks (599 MB Netze, 175 MB Texturen), die Werkstatt, das
Auto und die Werkbank der Stadt (rund 140 MB Texturen, 18 MB Netze), leeren Platz in den Netz-Pools (300 MB: der Platz der Stadt
wird reserviert, dann verdoppelt) und in den Textur-Arrays (rund 330 MB: Arrays wachsen auf die nächste Zweierpotenz an Ebenen, in
Munster ist nichts vorher reserviert). Zusammen rund 1,5 GB der 2,75 GB. Dazu die Texturen der 25 Fahrzeuge in voller Größe, auch
wenn alle 500 m weit weg stehen (531 MB).

**Laden.** Munster: 9,0 bis 22,4 s bis zum Ende des Ladens (16 bis 19 s CPU, fünf Läufe unter der wechselnden Last der anderen);
davon Gelände 0,5 s, Fahrzeuge 2,9 bis 7,9 s, Übungsplatz 2,6 bis 4,0 s (Bäume 1,5 s, Bauten 1,0 s, Kraut 0,8 s im ruhigsten Lauf). Die Stadt am Markt: 1,2 bis 1,8 s mit den
Dateien im Cache, beim allerersten Lauf nach dem Kopieren 13 s. Beim Laden der Stadt steigt der Heap kurz auf 1,3 GB (die Zellen
werden auf mehreren Fäden entpackt, während der Hauptfaden hochlädt) und die privaten Bytes auf 3,3 bis 3,8 GB.

**Was das Laden tut und was warten könnte.** Munster rechnet das Gelände (0,5 s auf allen Kernen), liest 81 Modelle zu dritt und lädt
sie hoch (heute 2,9 bis 7,9 s; zwei Drittel der Modelle sind Wracks, drei Viertel der Netze gehören ihnen), baut das weite Land, die Bäume mit
ihren Impostoren, die Bauten und das Kraut (zusammen 3,7 s). Vor dem ersten Bild nötig sind Gelände, Kollision, die Grundstufen der
Modelle in Sichtweite und die Bäume als Impostoren; die großen Mip-Stufen, feine Detailstufen ferner Fahrzeuge und alle Wracks können
danach kommen. „Schlank“ mit Mip-Strom zeigt, was das bringt: 5,4 s statt 9 bis 22 s. Die Stadt lädt am Markt in 1,2 bis 1,8 s, das
ist schon gut; ihre Spitze beim Laden (Heap 1,3 GB, privat 3,3 bis 3,8 GB) käme mit einer Grenze für gleichzeitig entpackte Bytes
herunter.

### Wie andere es machen

- **Unreal: Texturen nach Mip-Stufe, aus UV-Dichte und Bildschirmgröße.** Der Streamer rechnet für jede Textur die Auflösung,
  die ihre sichtbaren Meshes brauchen; die UV-Dichte wird je Material berechnet, nicht je Mesh. Alles liegt in einem Pool fester
  Größe (`r.Streaming.PoolSize`); passt „Wanted Mips = Visible + Hidden + Forced“ nicht hinein, bekommen einige Texturen weniger
  als nötig, Sichtbares geht vor. Verdecktes bekommt eine Stufe weniger. Geometrie streamt Nanite in Seiten nach Bedarf, Texturen
  wahlweise als *Streaming Virtual Texturing* (Kacheln, die die GPU anfordert, ein Cache auf der GPU; „reaktiv“, daher Nachladen im
  Bild möglich).
- **Unity: Mipmap-Streaming** mit einem Speicherbudget für alle Texturen. Die nötige Stufe kommt aus den Meshes, die eine Textur
  zeigen, ihren UVs und der Kamera; nutzen mehrere Objekte eine Textur, gilt die größte Anforderung. Reicht das Budget nicht, lädt
  Unity für einige Texturen kleinere Stufen; „Max Level Reduction“ ist die kleinste Stufe, die immer da ist (und die beim Start
  geladen wird) — sie darf das Budget überschreiten.
- **Godot** hat seit 4.8 dev 5 (2026) Mip-Streaming als Experiment: Der Fragment-Shader schreibt, welche Stufe er braucht, die CPU
  liest das ab und zu zurück; was niemand anfordert, wird allmählich kleiner; Budget aus (512 MB, wenn an). Netze streamt Godot
  nicht.
- **id Tech 5 (Rage): virtuelle Texturen mit Rückmeldung der GPU.** Ein eigener Durchgang in etwa einem Zehntel der Auflösung
  schreibt je Pixel Seite, Stufe und Textur; die CPU wertet ihn ein Bild später aus und lädt Seiten nach Priorität (je weiter die
  gewünschte Stufe von der vorhandenen, desto dringender). Wird der Cache zu voll, erhöht sie den Bias für die Rückmeldung
  (Hochwasser-/Niedrigwassermarke): weniger Detail, aber kein Flattern. id Tech 7 (Doom Eternal) ist davon wieder abgegangen
  und streamt ganze Bilder nach Mip-Stufen (aus zweiter Hand; den Vortrag konnte ich nicht lesen).
- **Dünn besetzte (sparse) Texturen** wären der Weg, nur einen Teil der Stufen einer Textur zu halten: Vulkan
  `sparseResidencyImage2D` (auf Android nur rund 35 % der gemeldeten Geräte, auf allen 48 %), D3D12 Tiled Resources mit Sampler
  Feedback, Metal ab Apple-GPU-Familie 6 (A13). **WebGPU hat nichts davon** (gpuweb #455, seit 2019 offen, nichts geplant). Für
  uns heißt das: Residenz ganzer Mip-Ketten, in allen Wegen gleich, nicht Kacheln.
- **KTX2 ist für Streaming gebaut:** Die Stufen liegen von der kleinsten zur größten in der Datei, jede mit Versatz und Länge im
  Index, und eine Superkompression gilt je Stufe für sich, „um Streaming und wahlfreien Zugriff zu erlauben“. Man kann also die
  kleinen Stufen zuerst lesen und die großen später, ohne die Datei ganz zu lesen.
- **Budgets:** `VK_EXT_memory_budget` gibt je Heap ein Budget und den eigenen Verbrauch (ein Richtwert, der sich mit anderen
  Programmen ändert; empfohlen: jedes Bild abfragen, bei Überschreitung Mip-Stufen senken). DXGI `QueryVideoMemoryInfo` ebenso;
  wer darüber liegt, wird laut Microsoft zeitweise angehalten und ausgelagert. Apple: `os_proc_available_memory()` sagt, wie viel
  eine App noch darf (iOS beendet sie darüber). Android: kein offizielles Budget für Grafikspeicher (geteilter Hauptspeicher),
  `onTrimMemory` warnt. Der Browser sagt gar nichts über Speicher; WebGPU garantiert 256 MB je Puffer und 128 MB je Bindung.

### Prototyp 1: Mip-Strom (Texturen nur so groß, wie der Bildschirm sie braucht)

`game2 --mip-strom` (`fuhrpark.rs`, `MipStrom`; nur die Fahrzeuge von Munster, alles andere wie bisher). Jede Textur der Fahrzeuge
geht beim Laden mit 128 Texeln hoch (die Stufen ab 128 aus ihrer KTX2-Datei). Beim Laden der Modelle rechnet der Fuhrpark je
Material die UV-Dichte seiner Netze (Wurzel aus UV-Fläche durch Fläche im Raum). Jedes Bild wünscht sich jede Textur eines
Fahrzeugs `Pixel je Meter in der Entfernung des nächsten Punkts seiner Kugel / UV-Dichte`, auf eine Zweierpotenz aufgerundet,
höchstens die heutige Größe (512 oder 1024). Ist der Wunsch größer als das, was da ist, liest ein Faden die Datei (höchstens vier
zugleich), der Hauptfaden lädt die neue Kette hoch (höchstens 6 MB je Bild), setzt jedes Material, das die alte Textur nennt, neu und
entfernt die alte. Kleiner wird sie, wenn sie 2 s lang nur die Hälfte braucht. render3d bleibt unverändert: es geht mit
`add_texture_levels`, `set_material_desc`, `remove_texture`.

Gemessen mit `game2 --speicher --uebungsplatz --fahrt DIR` (neu): drei Wege zu den Fahrzeugen am Hof, zu Fuß (1,5 m/s von 36 auf
6 m), mit dem Auto (12 m/s von 257 m heran) und ein Sprung aus 780 m auf 7 m vor einen Kampfpanzer; jedes 15. Bild (beim Sprung jedes
4.) in halber Auflösung, verglichen mit demselben Weg ohne Mip-Strom (`apps/game2/tools/mipvergleich.py`). Zwei Läufe ohne Mip-Strom
sind untereinander Pixel für Pixel gleich (höchstens 0,001 % der Pixel um mehr als 8 anders), das Rauschen ist also null.

| Munster | ohne | mit Mip-Strom |
| --- | --- | --- |
| Texturen der Fahrzeuge auf der GPU (ihre Stufen) | 530 MB | **26 MB** fern, **39 MB** am Ende der Wege |
| Textur-Arrays | 1 132 MB | 354 bis 377 MB |
| Grafikkarte (lib/gpu, alle Blöcke) nach dem Laden / nach den Wegen | 2 787 / 2 758 MB | 1 692 / 1 996 MB |
| private Bytes nach dem Laden / nach den Wegen | 3 212 / 3 305 bis 3 348 MB | 2 262 / 2 546 MB |
| Fahrzeuge geladen in (unter Last, drei Läufe im Wechsel) | 7,3 und 7,9 s | 2,5 s |
| Pixel um mehr als 8 anders, zu Fuß / mit dem Auto / nach dem Sprung | | 0,001 % / 0,001 % / 0 % (höchstens) |
| nach dem Sprung: bis alles in voller Größe da ist | | 6 Bilder (0,1 s), im zweiten Bild danach höchstens 6 von 255 anders |
| hochgeladen über alle drei Wege | | 110-mal größer, 52-mal kleiner, 37 MB |

Kein Bild zeigt ein Nachladen (Bögen `mip_gehen.png`, `mip_fahren.png`, `mip_sprung.png`: oben ohne, Mitte mit, unten der Unterschied
vierfach). Dass schon das zweite Bild nach dem Sprung fast gleich aussieht, liegt auch am Stil: Die Texturen der Spielzeug-Fahrzeuge
tragen wenig feines Detail, zeitliche Kantenglättung mittelt den Rest. Zur Gegenprobe derselbe Weg mit `--mip-grundstufe` (nie
größer als 128): 7 m vor dem Panzer sind dann 0,25 % der Pixel um mehr als 8 anders (höchstens 31 von 255), die Ränder der Tarnflecken
und die Nummer am Turm sind sichtbar weicher (`grundstufe_ausschnitt.png`: oben ohne und mit Mip-Strom, unten nur die Grundstufe und
der Unterschied achtfach). Die großen Stufen werden nah also gebraucht, und der Mip-Strom bringt sie rechtzeitig.

Was der Prototyp nicht kann und die Umsetzung braucht: Er liest die Datei ganz und wirft die großen Stufen weg (KTX2 erlaubt, nur
die gewünschten Bytes zu lesen); er sieht beim Wechsel alle Materialien durch (bei 647 Materialien unmerklich, bei Tausenden nicht);
er streamt nur die Fahrzeuge, nicht Bäume, Bauten, Figuren und die Stadt; er kennt kein Budget, nur Wünsche (über 1 200 Texturen
reicht das hier, weil nie viele Fahrzeuge zugleich nah sind; in einem Gefecht, in dem 20 Fahrzeuge nah stehen, wären es bis
zu 20 × 15 MB). Die Textur-Arrays bleiben, wie sie sind: Was größer wird, kommt in ein anderes Array, das wächst (354 → 377 MB).

### Prototyp 2: was doppelt oder unnötig gehalten wird

**Kopien auf der CPU nach dem Hochladen** gibt es kaum noch: render3d behält keine Kopie eines Netzes oder einer Textur, die Zellen
geben ihre Netze nach dem Hochladen frei (seit S31), Munster wirft das gelesene Modell nach dem Hochladen weg bis auf die Dreiecke
für Treffer. Der Heap von Munster (416 bis 444 MB) ist Gelände, Erde, Bäume, Kollision und das Spiel. **Staging, das bleibt**, ist
klein: lib/gpu hält nach dem Laden kurz 280 bis 300 MB Upload-Puffer (große Uploads bekommen je einen eigenen), eine Sekunde später
noch 45 MB (Munster) oder 80 bis 100 MB (Stadt, wo laufend Stücke kommen). Was viel ausmacht, ist **was gehalten und nie gezeichnet
wird**. `game2 --schlank` (Prototyp) lässt es in Munster weg: die Wracks (das Spiel würde sie beim Zerstören lesen; im Prototyp bleibt
ein zerstörtes Fahrzeug, wie es ist), Werkstatt, Auto und Werkbank der Stadt, und reserviert keinen Netzplatz für die Stadt.

| Munster, `--speicher --uebungsplatz` | heute | schlank | schlank + Mip-Strom |
| --- | --- | --- | --- |
| Grafikkarte (lib/gpu, alle Blöcke) | 2 766 bis 2 804 MB | 1 419 bis 1 436 MB | **978 bis 987 MB** |
| Textur-Arrays | 1 132 MB | 678 MB | 220 MB |
| Netze in ihrem Platz | 868 in 1 167 MB | 260 in 306 MB | 260 in 306 MB |
| private Bytes | 3 254 bis 3 483 MB | 1 890 bis 1 999 MB | **1 444 bis 1 489 MB** |
| Arbeitsspeicher | 556 bis 838 MB | 521 bis 599 MB | 463 bis 485 MB |
| geladen in (unter Last) | 9,0 bis 22,4 s | 5,2 s | 5,4 s |
| davon die Fahrzeuge | 2,9 bis 7,9 s | 1,1 s | 1,0 s |

Damit erreicht Munster mit allem an das Ziel der Stadt (1,5 GB privat) und passt mit unter 1 GB in das Budget einer 4-GB-Karte der
mittleren Klasse. Noch nicht darin: Arrays und Pools genau reserviert (die Arrays haben in „schlank“ noch 30 % leere Ebenen, die
Pools 15 % leeren Platz), Wracks bei Bedarf statt gar nicht, und der Mip-Strom für Bäume, Bauten und den Boden.

### Entwurf: ein Residenzsystem

Ein System, das für alles entscheidet, was im Speicher und auf der GPU liegt: Zellen der Stadt, Fahrzeuge, Bäume, Figuren, Gebäude,
ihre Texturen und ihre Detailstufen. Heute lädt jeder Teil auf seine eigene Weise (der Streamer der Zellen nach Entfernung, der
Fuhrpark alles beim Start, die Werkbank, die Leute und der Verkehr ebenso), und keiner weiß vom anderen.

**Die Einheit ist eine Stufe einer Ressource.** Eine Textur hat ihre Mip-Ketten ab 128, 256, 512, 1024, 2048 Texeln, ein Netz seine
Detailstufen von grob nach fein, eine Zelle ihre Kollision, ihre Netze und ihren Stellvertreter. Die kleinste Stufe von allem, was
in der Welt ist, bleibt immer da (die *Grundstufe*: in Munster alle Texturen der Fahrzeuge zu 128 Texeln, 26 MB statt 530); alles
darüber kommt und geht. Dünn besetzte Texturen (Kacheln) nicht: WebGPU hat sie nicht, Android meist nicht, und die Mip-Kette ganz
reicht für unsere Welten.

**Wünsche, eine Liste.** Jedes Bild meldet jeder Nutzer, welche Stufe er braucht, mit demselben Maß: Pixel, die ein Texel oder ein
Dreieck auf dem Bildschirm hätte. Für Texturen aus der UV-Dichte (Einheiten je Meter, beim Backen gerechnet) und den Pixeln je Meter
in der Entfernung des Objekts (wie Unreal und Unity, im Prototyp gebaut), für Netze aus der Bildschirmgröße wie render3ds
Detailstufen, für Zellen aus der Entfernung. Die Priorität ist der Fehler, den eine Stufe behebt, je Byte: sichtbar vor verdeckt
(die Bits der Verdeckung kennt render3d schon), nah vor fern, fehlende Stufen vor Vorrat. Eine Rückmeldung der GPU (wie Godot,
id Tech 5) ist ein späterer Schritt für Fälle, in denen die UV-Dichte lügt (Decals, Atlanten).

**Budgets je Klasse, feste Pools.** render3ds Textur-Arrays schrumpfen nicht und wachsen durch Verdoppeln, seine Netz-Pools ebenso.
Das passt zu festen Pools: Beim Start werden Arrays und Pools in der Größe des Budgets reserviert (heute schon `reserve_textures`,
`reserve_meshes`), und das System hält sich darin, statt wachsen zu lassen. Vorschlag (GPU, ohne Ziele des Bildes):

| Klasse | Gerät | Texturen | Netze | zusammen |
| --- | --- | --- | --- | --- |
| Hoch | 8 GB (RTX 2070 SUPER) | 1 200 MB | 800 MB | 2,0 GB |
| Mittel | 4 GB (T500, Iris Xe mit 4 GB geteilt) | 500 MB | 400 MB | 0,9 GB |
| Niedrig / Telefon | Adreno, Mali, 6 bis 8 GB geteilt | 250 MB | 200 MB | 0,45 GB |
| Browser | unbekannt (keine Abfrage) | 250 MB | 200 MB | 0,45 GB |

Wo das Gerät ein Budget nennt (`VK_EXT_memory_budget`, unter Windows dasselbe wie DXGI), senkt das System die Pools, wenn andere
Programme Speicher brauchen; Metal: `recommendedMaxWorkingSetSize`, iOS: `os_proc_available_memory`. Im Browser bleibt nur das feste
Budget und ein Fehler beim Anlegen als Notbremse.

**Verdrängen.** Wird ein Pool voll, geht zuerst, was am längsten nicht gewünscht wurde und am wenigsten Fehler macht, eine Stufe
nach der anderen (aus 1024 wird 512, nicht gleich 128). Nie unter die Grundstufe. Kleiner wird eine Textur erst, wenn sie eine
Weile (im Prototyp 2 s) nur noch die Hälfte braucht: kein Flattern an einer Schwelle. Wie id Tech 5: Ist das Budget dauerhaft zu
knapp, steigt ein Bias für alle Wünsche, statt dass einzelne Texturen hin und her springen.

**Der Fluss** von der Platte zur GPU: Lesefäden lesen nur die Bytes der gewünschten Stufe (der Index von KTX2, der Index der
Pakete), Entpackfäden entpacken (LZ4, Zstandard; für Telefone später Basis-Universal nach ASTC oder ETC2), der Hauptfaden lädt
in einem Byte-Budget je Bild hoch (im Prototyp 6 MB; lib/gpu legt es in seinen Upload-Puffer vor das Bild). Die zweite
Warteschlange lohnt dafür nicht (G5d hat es gemessen; Kopien sind kurz). Nach dem Hochladen bleibt keine Kopie auf der CPU, außer
wo die CPU sie braucht (Kollision, Treffer); Freigeben wartet, bis die GPU fertig ist (render3d tut das schon). Große Uploads
bekommen in lib/gpu je einen eigenen Puffer, der nach einer Sekunde geht: gleich nach dem Laden von Munster sind das 296 MB, eine
Sekunde später 45 MB; ein fester Ring von z. B. 64 MB, über den auch große Texturen in Stücken gehen, hielte die Spitze klein.

**Schnittstellen.**
- *lib/game*: ein `Residenz`-Teil neben dem Streamer. Der Streamer bleibt für die Kollision (sie ist klein und muss da sein) und meldet
  für Netze und Texturen seiner Zellen Wünsche an, statt alles einer Zelle auf einmal hochzuladen. Objekte (Fahrzeuge, Figuren,
  Bäume) melden beim Erscheinen ihre Ressourcen an und jedes Bild ihre Lage und Größe auf dem Bildschirm.
- *render3d*: Texturen, die ihre Größe wechseln, ohne dass jedes Material neu gesetzt wird (heute: neue Textur, jedes Material, das
  sie nennt, neu, alte weg; im Prototyp geht das, kostet aber je Wechsel alle Materialien durchzusehen). Besser eine Umleitung: das
  Material nennt einen Griff, der Griff zeigt auf Klasse und Ebene. Zusätzlich: feste Pools, deren Größe das Budget setzt.
- *Plattenformat* (Agent „platte“): je Textur die Stufen einzeln lesbar, kleinste zuerst (KTX2 tut das; je Stufe für sich
  komprimiert); je Modell die Detailstufen getrennt (heute steht in `fertig.bin` jede Stufe voll hintereinander, aber nicht einzeln
  adressiert); die UV-Dichte je Material und Netz beim Backen gerechnet; je Welt die Summen (Ecken, Indizes, Texturen je Klasse),
  damit Pools genau reserviert werden; die Grundstufen aller Modelle einer Welt zusammenhängend, damit der Start sie mit einem Lesen
  holt; Wracks als eigene Einträge, die erst bei Bedarf gelesen werden. Was „platte“ an Kompression wählt, ändert am Entwurf nichts,
  solange Stufen einzeln lesbar bleiben.
- *Bild* (Agent „zeichnen“): Ich nehme an, dass die Sichtbarkeit (Hi-Z, Verdeckungsbits) je Instanz bleibt; sie wäre die Quelle für
  „sichtbar vor verdeckt“. Mehr GPU-getriebenes Zeichnen ändert die Residenz nicht, solange Netze in render3ds Pools liegen.

### Die Umsetzungswelle

In der Reihenfolge, in der ich sie machen würde. Aufwand in Agent-Stunden (Opus, ohne Prüfläufe der ganzen Testreihe).

| | Stück | Aufwand | Risiko | Was der Nutzer merkt |
| --- | --- | --- | --- | --- |
| R1 | **Munster schlank**: Wracks erst beim Zerstören lesen (hinter Feuer und Rauch, ein paar Bilder später), keine Werkstatt, kein Auto, keine Werkbank der Stadt, Netz-Pools und Textur-Arrays genau so groß wie gebraucht (Summen aus dem Backen) | 3 bis 4 | niedrig | Munster mit rund 1,3 statt 2,75 GB auf der GPU, 1,9 statt 3,3 GB privat (Prototyp „schlank“: 1,42 und 1,9 GB); Laden in der Hälfte der Zeit |
| R2 | **Mip-Strom für Modelle** (Fahrzeuge, Figuren, Bauten, Bäume), wie der Prototyp, mit Lesen nur der gewünschten Stufen, Priorität nach Fehler je Byte, Budget je Bild | 4 bis 6 | mittel (Nachladen im Bild) | Texturen der Fahrzeuge 20 bis 40 MB statt 360 (ohne Wracks); mit R1 Munster unter 1 GB GPU und 1,5 GB privat (Prototyp: 0,98 und 1,44 bis 1,49 GB); nichts sichtbar beim Gehen und Fahren |
| R3 | **lib/gpu: Budget abfragen** (`VK_EXT_memory_budget`, Metal `recommendedMaxWorkingSetSize`), additiv; fester Upload-Ring statt eigener Puffer je großem Upload | 2 | niedrig | nichts direkt; Spitze nach dem Laden kleiner |
| R4 | **render3d: Texturgriffe mit Umleitung** und feste Pools nach Budget | 4 bis 6 | mittel (Shader, alle Wege, Browser) | nichts direkt; R2 und R5 werden billig |
| R5 | **Residenz in lib/game**: eine Liste für Zellen, Modelle, Texturen und Netze, Budgets je Klasse, Verdrängen, Bias bei Knappheit; Streamer und Fuhrpark als Nutzer | 8 bis 12 | mittel bis hoch | die Stadt und Munster in einem Budget; schwache GPUs bekommen weniger statt Fehler |
| R6 | **Mip-Strom für die nahen Stücke der Stadt** (ihre Texturen nach Entfernung, die größte Stufe nur ganz nah) | 3 bis 4 | mittel | Stadt schätzungsweise 450 bis 700 statt 973 MB Texturen (nicht gemessen: 1024 und 2048 nur in den nächsten Stücken) |
| R7 | **Detailstufen von fern nach nah streamen** (erst die grobe Stufe, die feinen nur für Nahes; braucht das Plattenformat) | 6 bis 8 | mittel | Netze der Fahrzeuge schätzungsweise 100 statt 210 MB (ohne Wracks; nicht gemessen); schnelleres erstes Bild |
| R8 | **Erstes Bild mit Grundstufen**, alles andere danach (Ladebildschirm nur für Kollision und Grundstufen) | 3 | niedrig | Munster in schätzungsweise 3 s statt 5 (schlank) oder 9 bis 22 s (heute) |
| R9 | **Der wachsende Heap der Stadt**: Zähler je Größenklasse in lib/rt (nur auf Wunsch), dann die Ursache beheben (kleine Blöcke zurückgeben oder Caches je Zelle leeren); früh möglich, unabhängig von den anderen | 2 bis 3 | niedrig bis mittel (Allokation betrifft alles) | Heap der Stadt beim Gehen und Fahren bei rund 0,3 statt 0,8 bis 0,9 GB (Ziel) |

Nicht in meinem Teil, aber mit der größten Wirkung auf Netze: Ecken mit 16 statt 32 Byte (quantisiert) halbieren alle Netz-Pools
(Munster 868 → rund 430 MB, die Stadt 450 → 225 MB); das ist eine Frage an „platte“ und „zeichnen“.

### Offene Fragen an den Nutzer

1. **Welches Speicherziel gilt?** „Private Bytes“ enthalten unter Windows den ganzen Grafikspeicher. Vorschlag: eigener Heap höchstens
   0,5 GB in der Stadt und in Munster, Grafikspeicher nach dem Budget der Klasse (Hoch 2 GB, Mittel 0,9 GB). Oder sollen es wirklich
   private Bytes bleiben (dann höchstens rund 1,1 GB auf der GPU)?
2. **Wracks später laden?** Ein Wrack erschiene dann ein paar Bilder nach dem Treffer (hinter dem Feuerball). Oder sollen Wracks
   sofort da sein und dafür vereinfacht (eine grobe Detailstufe, 10 % der Netze)?
3. **Budgets je Klasse**: die Tabelle oben als Ausgangspunkt? Für Telefone und den Browser habe ich keine Messung, nur Schätzungen.
4. **Reihenfolge**: R1 und R2 bringen in Munster sofort viel und brauchen kein neues System; R5 ist der eigentliche Umbau. Soll die
   Umsetzungswelle mit R1, R2 beginnen und R5 danach, oder R5 zuerst?

### Quellen

Gelesen am 18.12.2026 (zusammengefasst, nicht übernommen):

- Unreal: Texture Streaming, Konfiguration und Messwerte; Nanite; Streaming Virtual Texturing —
  https://dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-configuration-in-unreal-engine,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/texture-streaming-metrics-in-unreal-engine,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-virtualized-geometry-in-unreal-engine,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/streaming-virtual-texturing-in-unreal-engine
- Unity: Mipmap streaming — https://docs.unity.com/en-us/engine/current/manual/materials-and-shaders/textures/texture-loading/texture-streaming/introduction
- Godot: Texture streaming (4.8 dev 5) — https://godotengine.org/article/dev-snapshot-godot-4-8-dev-5/,
  https://docs.godotengine.org/en/latest/tutorials/rendering/texture_streaming.html
- J. M. P. van Waveren, „Software Virtual Textures“ (2012) und „id Tech 5 Challenges“ (SIGGRAPH 2009) —
  https://www.quaddicted.com/webarchive/mrelusive.com_20170131/publications/papers/Software-Virtual-Textures.pdf;
  zu id Tech 7 aus zweiter Hand: https://simoncoenen.com/blog/programming/graphics/DoomEternalStudy
- Vulkan: Sparse Resources, `VK_EXT_memory_budget` — https://docs.vulkan.org/spec/latest/chapters/sparsemem.html,
  https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_memory_budget.html; Verbreitung: https://vulkan.gpuinfo.org/listfeaturescore10.php?platform=android
- D3D12: Tiled Resources, Sampler Feedback, Residenz, DXGI-Budget —
  https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency,
  https://microsoft.github.io/DirectX-Specs/d3d/SamplerFeedback.html,
  https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/ns-dxgi1_4-dxgi_query_video_memory_info
- Windows und Videospeicher: https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/,
  https://forums.developer.nvidia.com/t/rtx-spark-on-windows-cuda-allocations-consume-system-commit-even-with-96-gib-dedicated-gpu-memory/386453
- Metal: sparse Texturen — https://developer.apple.com/documentation/metal/managing-sparse-texture-memory; iOS:
  https://developer.apple.com/documentation/os/os_proc_available_memory
- WebGPU: gpuweb #455 (Sparse Resources) — https://github.com/gpuweb/gpuweb/issues/455; Grenzen:
  https://developer.mozilla.org/en-US/docs/Web/API/GPUSupportedLimits
- KTX 2.0 (Reihenfolge der Stufen, Index, Superkompression je Stufe) — https://registry.khronos.org/KTX/specs/2.0/ktxspec.v2.html
- glTF-Erweiterungen MSFT_lod, KHR_texture_basisu, EXT_meshopt_compression, KHR_mesh_quantization —
  https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0

### Werkzeuge und wie man nachmisst

```sh
python build_rs.py app game2 --target win --release
python -u tools/proc_memory.py -- build/release/win/game2.exe --speicher --welt build/game2-stadt       # die Stadt am Markt
python -u tools/proc_memory.py -- build/release/win/game2.exe --speicher --uebungsplatz                 # Munster, Orte und Gefecht
python -u tools/proc_memory.py -- build/release/win/game2.exe --speicher --uebungsplatz --schlank --mip-strom
python -u tools/proc_memory.py -- build/release/win/game2.exe --bench --bench-teil stadt --nur gehen --speicher-zeilen --welt build/game2-stadt
build/release/win/game2.exe --speicher --uebungsplatz --fahrt A ; build/release/win/game2.exe --speicher --uebungsplatz --fahrt B --mip-strom
python -u apps/game2/tools/mipvergleich.py A B --png BILDER
```

Prüfsummen: `game2 --sums` unverändert (`nachbau=f20f4499a36535d3`, `leute=f672fea1a8f1db27`, `werkbank=7ebf31e3e8d20e67`); alle
Prototypen sind nur mit ihren Schaltern an. Geprüft: `build_rs.py check`, `tools/gendoc.py --check`, `cargo check -p jflib` für
Windows, Linux, wasm32 und Android mit und ohne `std`, `build_rs.py test game2` unter Windows und Linux (je 10 von 10 Skripten).
Nicht gemessen: andere GPUs (Iris Xe, T500, UHD 615, Telefone, der Browser), andere Treiber unter Windows.

# 3D-Symbole (JD37): die Flächen der Grafik sind Töne der Füllung des Shapes (Sheet.1 ist das
# Master-Shape, die Gruppe).  Die Grafiken (../../symbols/draw3d.py, symbols/README.md › network3d)
# zeichnen mit fünf Tonfarben; jede wird hier eine Formel: Farbton und Sättigung der Füllung (die
# Sättigung höchstens 80 von 240, der gedeckte NetLab-Ton), die Helligkeit fest.  So färben Design,
# Variante, Schnellformatvorlage und eine Füllfarbe der Gruppe das ganze Symbol, hell und dunkel
# bleiben, wo sie sind (auch in Kontur: weiße Füllung gibt Grautöne).  GUARD: Visio überträgt eine
# Füllfarbe der Gruppe nicht auf die Teile, sie folgen ihr über die Formel.  Umriss (#2E343B) und
# Statuslicht (#3C9A5F) bleiben fest wie bei den 2D-Symbolen.
# Die Füllung der Gruppe ist die Variantenfarbe des Schnellformats (THEMEVAL(QuickStyleFillColor),
# die volle Farbe, nicht die helle Fläche eines Shapes): Schnellformattyp 3 (Text unter dem Symbol
# in der Schrift der Verbinder, dunkel auf der Seite) nähme sonst die Füllung der Verbinder-Liste,
# weiß.  THEMEGUARD: ein Design ersetzt die Formel nicht, eine Füllfarbe von Hand schon.  Ohne Design (die
# Masterseite: das Bild in der Seitenleiste) gilt der Farbton der 2D-Symbole derselben Kategorie, nicht
# Visios Ersatzfarbe (ein Rot).
[Shape]
FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor,IF(QuickStyleFillColor=101,RGB(62,138,134),IF(QuickStyleFillColor=102,RGB(160,112,60),IF(QuickStyleFillColor=103,RGB(166,90,74),IF(QuickStyleFillColor=104,RGB(106,99,144),IF(QuickStyleFillColor=105,RGB(142,133,64),IF(QuickStyleFillColor=106,RGB(122,130,140),RGB(79,115,150)))))))))
QuickStyleType = 3
QuickStyleFillMatrix = 100
QuickStyleFontMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0

[SvgColors]
# screen 226, top 212, front 180, side 134, deep 88
Row  Color = #ECF0F5; Value = GUARD(HSL(HUE(Sheet.1!FillForegnd),MIN(SAT(Sheet.1!FillForegnd),80),226))
Row  Color = #D8E1EA; Value = GUARD(HSL(HUE(Sheet.1!FillForegnd),MIN(SAT(Sheet.1!FillForegnd),80),212))
Row  Color = #ACBFD3; Value = GUARD(HSL(HUE(Sheet.1!FillForegnd),MIN(SAT(Sheet.1!FillForegnd),80),180))
Row  Color = #6C8EB1; Value = GUARD(HSL(HUE(Sheet.1!FillForegnd),MIN(SAT(Sheet.1!FillForegnd),80),134))
Row  Color = #415D7A; Value = GUARD(HSL(HUE(Sheet.1!FillForegnd),MIN(SAT(Sheet.1!FillForegnd),80),88))

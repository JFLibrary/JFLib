# Eine Zeile einer UML- oder Datenbank-Liste (JD29): Attribut, Operation, Spalte.  Die Höhe folgt dem
# Text (mindestens 6 mm), die Breite gibt die Liste vor (JFD_ListStretch).  Die Zeile zeichnet weder
# Fläche noch Linie: sie liegt auf der Fläche der Liste.  Ihre Fläche ist ganz durchsichtig
# (FillForegndTrans 100 %, begründete Ausnahme der Stilregeln), damit ein Klick sie trifft; die
# Farbe bleibt die des Designs.  Der Master setzt msvShapeCategories und den Text; Datenbank-Zeilen
# haben dazu Verbindungspunkte links und rechts (Fremdschlüssel auf Spaltenebene).

[Shape]
Width = 60 mm
Width.us = 2.5 in
Height = GUARD(MAX(6 mm,TEXTHEIGHT(TheText,Width)))
Height.us = GUARD(MAX(0.25 in,TEXTHEIGHT(TheText,Width)))
LockHeight = 1
FillForegndTrans = 100%
FillBkgndTrans = 100%
LeftMargin = 2 mm
LeftMargin.us = 0.08 in
RightMargin = 1 mm
RightMargin.us = 0.04 in
TopMargin = 0.5 mm
TopMargin.us = 0.02 in
BottomMargin = 0.5 mm
BottomMargin.us = 0.02 in

[Geometry]
NoLine = TRUE
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height
LineTo  X = 0; Y = Height
LineTo  X = Geometry1.X1; Y = Geometry1.Y1

[Paragraph]
Row  HorzAlign = 0

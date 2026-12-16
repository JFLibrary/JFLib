# Arbeitsfluss-Symbole (JD27): Größe, Textblock und Verbindungspunkte aller Symbole von
# departments (SH-009), workflow_objects (SH-023) und workflow_steps (SH-025).  Die Grafik liegt im
# Raster 64 x 48 wie bei den Netzwerksymbolen (symbols/README.md); das Shape ist 24 x 18 mm (US 1 x
# 0,75 in), der Name steht mittig darunter, in der Schrift der Verbinder-Liste (dunkel auf der Seite
# auch in Designs, die auf Shapes weiß schreiben).  Vier Verbindungspunkte in der Mitte der Seiten:
# Arbeitsflüsse verbinden die Symbole mit Pfeilen; platzierbar (ObjType 1), dynamische Verbinder
# laufen um sie herum.
[Shape]
Width = 24 mm
Width.us = 1 in
Height = 18 mm
Height.us = 0.75 in
TxtWidth = Width*1.6
TxtHeight = 8 mm
TxtHeight.us = 0.32 in
TxtPinX = Width*0.5
TxtPinY = 0 mm
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight
VerticalAlign = 0
ObjType = 1
QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100
# die Gruppe nimmt die Linien-Formatvorlage Connector nur für ihren Text: keine Pfeilspitzen
BeginArrow = 0
EndArrow = 0

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

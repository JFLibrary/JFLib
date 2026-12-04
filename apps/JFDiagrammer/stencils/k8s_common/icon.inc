# Erzeugt von stencils/make_kubernetes.py (JD34) -- nicht von Hand ändern.
# Kubernetes-Symbole (SH-E01): Größe, Text und Verbindungspunkte aller Symbole.  15 mm breit, die Höhe im
# Seitenverhältnis des Originals (viewBox 18,035 x 17,500), nur gleichmäßig skalierbar (LockAspect: die
# Symbole bleiben, wie die Kubernetes-Autoren sie zeichnen).  Der Name steht mittig unter dem Symbol; vier
# Verbindungspunkte auf den Seitenmitten, die Richtung ins Symbol.  Wie JD32s AWS-Symbole.
[Shape]
Width = 15 mm
Width.us = 0.6 in
Height = 14.555 mm
Height.us = 0.5730 in
LockAspect = 1
# kein Design ändert das Symbol: ein Design von Visio gab fremden Symbolen sonst einen Schatten (über die
# Formatvorlage, deshalb auch ShdwPattern 0; JD32s Gegenprobe); das Bauwerkzeug gibt beides an die Untershapes
# weiter
LockThemeEffects = 1
ShdwPattern = 0
# der Name in der Schrift der Verbinder-Liste: dunkel auf der Seite auch in Designs, die auf Shapes weiß
# schreiben (Kontrast); keine Pfeilspitzen
QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0
# breit genug für die langen Namen der Ressourcen (CustomResourceDefinition) ohne Umbruch im Wort
TxtWidth = 50 mm
TxtWidth.us = 2 in
TxtHeight = 8 mm
TxtHeight.us = 0.3 in
TxtPinX = Width*0.5
TxtPinY = 0 mm
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight
VerticalAlign = 0
ShapeSplit = 1

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

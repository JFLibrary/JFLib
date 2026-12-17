# AWS-Symbole (JD32, make_aws.py): Größe, Text und Verbindungspunkte aller AWS-Symbole.
# 15 x 15 mm (US 0,6 in), nur gleichmäßig skalierbar (LockAspect: die Symbole bleiben, wie AWS sie
# zeichnet, F3/NO-14).  Der Name steht mittig unter dem Symbol; vier Verbindungspunkte auf den
# Seitenmitten, die Richtung ins Symbol (unten, rechts, oben, links).
[Shape]
Width = 15 mm
Width.us = 0.6 in
Height = 15 mm
Height.us = 0.6 in
LockAspect = 1
# Designs ändern die Symbole nicht (F3): Visio gab ihnen sonst den Schatten seines Designs (über die
# Formatvorlage, deshalb auch ShdwPattern 0); das Bauwerkzeug gibt beides an die Untershapes weiter
LockThemeEffects = 1
ShdwPattern = 0
# der Name in der Schrift der Verbinder-Liste: dunkel auf der Seite auch in Designs, die auf Shapes
# weiß schreiben (Kontrast; wie die Arbeitsfluss-Symbole, JD27); keine Pfeilspitzen
QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0
TxtWidth = 32 mm
TxtWidth.us = 1.25 in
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

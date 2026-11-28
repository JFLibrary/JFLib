# UML-Notiz (Kommentar, JD29): ein Kasten mit Eselsohr oben rechts, eine Beschriftung (JD10,
# msvStructureType "Callout", wie Visios eigene UML-Notiz): Controls.Association ist die Spitze der
# Leitlinie, die der Nutzer auf das Element zieht; liegt sie im Kasten, ist die Leitlinie aus.  Die
# Höhe folgt dem Text (mindestens 15 mm).  Faltkante und Leitlinie zeichnet jeder Notiz-Master als
# Teile [Part Fold] und [Part Leader] (eine eingebundene Datei hat keine Teile): die Faltkante
# liegt auf der Fläche (Verbinder-Liste, in Kontrast weiß), die Leitlinie daneben (reine Linie,
# Verbinder-Stil), sonst verschwänden beide in Designs ohne Shape-Linien.  Die Leitlinie ist
# durchgezogen.
# DisplayMode 1: die Gruppe zeichnet ihre Fläche hinter den Teilen.

[Shape]
Width = 40 mm
Width.us = 1.5 in
Height = GUARD(MAX(15 mm,TEXTHEIGHT(TheText,Width)+User.Fold))
Height.us = GUARD(MAX(0.6 in,TEXTHEIGHT(TheText,Width)+User.Fold))
LockHeight = 1
TxtWidth = Width
TxtHeight = Height-User.Fold
TxtPinX = Width*0.5
TxtPinY = (Height-User.Fold)*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
DisplayMode = 1
LeftMargin = 2 mm
LeftMargin.us = 0.08 in
RightMargin = 2 mm
RightMargin.us = 0.08 in

[User]
msvStructureType:         Value = "Callout"
msvShapeCategories:       Value = "UML;Note"
msvSDCalloutNoHighlight:  Value = FALSE
Ax:                       Value = Controls.Association
Ay:                       Value = Controls.Association.Y
Out:                      Value = OR(User.Ax<0,User.Ax>Width,User.Ay<0,User.Ay>Height)
Px:                       Value = MIN(MAX(User.Ax,0),Width)
Py:                       Value = MIN(MAX(User.Ay,0),Height)
Fold:                     Value = 4 mm
                          Value.us = 0.16 in

# 1 die Notiz
[Geometry]
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height-User.Fold
LineTo  X = Width-User.Fold; Y = Height
LineTo  X = 0; Y = Height
LineTo  X = Geometry1.X1; Y = Geometry1.Y1

[Controls]
Association:  X = -12 mm; Y = -10 mm
              X.us = -0.5 in; Y.us = -0.4 in
              XDyn = User.Px; YDyn = User.Py
              XCon = 2; YCon = 2; CanGlue = FALSE
              Tip.de = "Leitlinie auf das Element ziehen"
              Tip.en = "Drag the leader onto the element"
              Tip.es = "Arrastre la guía hasta el elemento"
              Tip.it = "Trascina la linea guida sull'elemento"
              Tip.fr = "Faites glisser la ligne de rappel sur l'élément"

[Paragraph]
Row  HorzAlign = 0

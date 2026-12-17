# Erzeugt von stencils/make_kubernetes.py (JD34) -- nicht von Hand ändern.
# Kubernetes-Rahmen (SH-E01): Cluster, Namespace, Knoten als Container (JD10) ohne Fläche, nur Linie
# (style Connector, QuickStyleType 3, Linie 2 der Verbinder-Liste in Variantenfarbe 1: auch in Designs ohne
# Shape-Linien sichtbar).  Der Name steht fett oben links, die Kopfzeile ist zugleich ein Teil "Heading" wie
# bei Visios Containern (die Innenseite unten), damit Visio beim Anpassen Platz für den Namen lässt.
[Shape]
Width = 120 mm
Width.us = 4.75 in
Height = 80 mm
Height.us = 3.25 in
ObjType = 4
QuickStyleType = 3
QuickStyleLineMatrix = 2
QuickStyleLineColor = 100
BeginArrow = 0
EndArrow = 0
TxtWidth = MAX(Width-User.Pad*2,0.04 in)
TxtHeight = User.JFD_HeadingSize
TxtPinX = Width*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = 1

[User]
msvStructureType:                 Value = "Container"
msvSDContainerMargin:             Value = 5 mm
                                  Value.us = 0.2 in
msvSDContainerResize:             Value = 1
msvSDContainerLocked:             Value = FALSE
msvSDContainerNoHighlight:        Value = FALSE
msvSDContainerNoRibbon:           Value = FALSE
msvSDContainerStyle:              Value = 1
msvSDContainerStyleCount:         Value = 1
msvSDHeadingStyle:                Value = 1
msvSDHeadingStyleCount:           Value = 1
msvSDContainerRequiredCategories: Value = ""
msvSDContainerExcludedCategories: Value = "DoNotContain"
JFD_HeadingEdge:                  Value = "Top"
JFD_HeadingSize:                  Value = GUARD(MAX(8 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(0.3 in,TEXTHEIGHT(TheText,Width)))
# der Abstand des Namens zum Rahmen
Pad:                              Value = 2 mm
                                  Value.us = 0.08 in

# der Rahmen
[Geometry]
NoFill = TRUE
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height
LineTo  X = 0; Y = Height
LineTo  X = Geometry1.X1; Y = Geometry1.Y1

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

[Character]
Row  Style = 1; Size = 10 pt

[Paragraph]
Row  HorzAlign = 0

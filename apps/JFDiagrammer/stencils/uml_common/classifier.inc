# UML-Klassifizierer als Liste (JD29): Klasse, Schnittstelle, Aufzählung, Datenbank-Entitäten.
# Eine Liste (JD10, diagram_core::structure) mit Visios Zellen: msvSDListItemMaster1, 2, 3 nennen
# die Zeilen, die beim Ablegen mitkommen (in JFDiagrammer structure::add_start_items, in Visio
# Visio selbst), msvSDListItemMaster die Zeile der Einfügemarken.  Die Zeilen sind eigene Shapes
# untereinander ohne Abstand; die Liste passt sich ihnen an (msvSDContainerResize 2), die Höhe
# wächst also mit jeder Zeile.  Der Text ist der Name im Kopf; der Kopf wächst mit dem Text
# (JFD_HeadingSize aus TEXTHEIGHT: zwei Zeilen mit «Stereotyp»).  Den Kopf trägt wie bei Visio ein
# Teil mit msvStructureType "Heading" (Visio misst eine Liste aus Zeilen und Kopf-Teil, sonst rutscht
# die erste Zeile unter den Namen); der Master schreibt ihn als [Part Heading] samt der Linie
# darunter.  Fläche und Rahmen aus dem Design, die Zeilen zeichnen keine eigene Fläche.  Der Master
# setzt die Zeilen-Master und den Text.

[Shape]
Width = 60 mm
Width.us = 2.5 in
Height = 30 mm
Height.us = 1.25 in
ObjType = 1
DisplayMode = 1
TxtWidth = Width
TxtHeight = User.JFD_HeadingSize
TxtPinX = Width*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
LeftMargin = 2 mm
LeftMargin.us = 0.08 in
RightMargin = 2 mm
RightMargin.us = 0.08 in
TopMargin = 1 mm
TopMargin.us = 0.04 in
BottomMargin = 1 mm
BottomMargin.us = 0.04 in
VerticalAlign = 1

[User]
msvStructureType:                 Value = "List"
msvSDContainerMargin:             Value = 0 mm
                                  Value.us = 0 in
msvSDContainerResize:             Value = 2
msvSDContainerLocked:             Value = FALSE
msvSDContainerNoHighlight:        Value = FALSE
msvSDContainerNoRibbon:           Value = FALSE
msvSDContainerStyle:              Value = 1
msvSDContainerStyleCount:         Value = 1
msvSDHeadingStyle:                Value = 1
msvSDHeadingStyleCount:           Value = 1
msvSDContainerExcludedCategories: Value = "DoNotContain"
msvSDListDirection:               Value = 2
msvSDListSpacing:                 Value = 0 mm
                                  Value.us = 0 in
msvSDListAlignment:               Value = 0
msvSDListExcludedCategories:      Value = ""
JFD_ListStretch:                  Value = TRUE
JFD_HeadingEdge:                  Value = "Top"
JFD_HeadingSize:                  Value = GUARD(MAX(8 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(0.3 in,TEXTHEIGHT(TheText,Width)))

# 1 der Kasten
[Geometry]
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
Row  Style = 1

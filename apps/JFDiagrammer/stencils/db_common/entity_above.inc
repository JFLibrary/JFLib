# Entität mit dem Namen über dem Kasten (IDEF1X, JD29): eine Liste wie uml_common/classifier.inc, der
# Kopf ohne Fläche und Rahmen (der Name steht darüber; den Kopf trägt wie bei Visio das Teil
# "Heading" des Masters), der Kasten darunter nimmt die Zeilen.  Eine
# abhängige Entität hat gerundete Ecken (User.Dependent, Kontextmenü), wie IDEF1X es verlangt.  Der
# Master setzt Kategorien, Zeilen-Master und Text.

[Shape]
Width = 60 mm
Width.us = 2.5 in
Height = 30 mm
Height.us = 1.25 in
DisplayMode = 1
TxtWidth = Width
TxtHeight = User.JFD_HeadingSize
TxtPinX = Width*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
LeftMargin = 1 mm
LeftMargin.us = 0.04 in
RightMargin = 1 mm
RightMargin.us = 0.04 in
TopMargin = 0.5 mm
TopMargin.us = 0.02 in
BottomMargin = 0.5 mm
BottomMargin.us = 0.02 in
VerticalAlign = 2
# der Name steht außerhalb der Fläche: dunkle Schrift in jedem Design (Schriftstil 1 wie "Text Only")
QuickStyleFontMatrix = 1
QuickStyleVariation = 2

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
JFD_HeadingSize:                  Value = GUARD(MAX(7 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(0.28 in,TEXTHEIGHT(TheText,Width)))
Dependent:                        Value = FALSE
R:                                Value = IF(User.Dependent,MIN(4 mm,Width*0.2,(Height-User.JFD_HeadingSize)*0.3),0 mm)
                                  Value.us = IF(User.Dependent,MIN(0.15 in,Width*0.2,(Height-User.JFD_HeadingSize)*0.3),0 in)
B:                                Value = Height-User.JFD_HeadingSize

# der Kasten unter dem Namen
[Geometry]
MoveTo  X = User.R; Y = 0
LineTo  X = Width-User.R; Y = 0
ArcTo   X = Width; Y = User.R; A = User.R*0.29289322
LineTo  X = Width; Y = User.B-User.R
ArcTo   X = Width-User.R; Y = User.B; A = User.R*0.29289322
LineTo  X = User.R; Y = User.B
ArcTo   X = 0; Y = User.B-User.R; A = User.R*0.29289322
LineTo  X = 0; Y = User.R
ArcTo   X = Geometry1.X1; Y = Geometry1.Y1; A = User.R*0.29289322

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = User.B*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = User.B; DirX = 0; DirY = -1
Row  X = 0; Y = User.B*0.5; DirX = 1; DirY = 0

[Actions]
Dependent:  Action = SETF(GETREF(User.Dependent),NOT(User.Dependent))
            Checked = User.Dependent
            Menu.de = "Abhängige Entität"
            Menu.en = "Dependent entity"
            Menu.es = "Entidad dependiente"
            Menu.it = "Entità dipendente"
            Menu.fr = "Entité dépendante"

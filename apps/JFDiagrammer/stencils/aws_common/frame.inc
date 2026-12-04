# AWS-Gruppenrahmen (JD32, make_aws.py): Container wie der Teamrahmen (JD28).  Rahmen und Name
# in der Farbe der AWS-Gruppe (begründete Ausnahme von „keine Farben im Master“: die Gruppen
# unterscheiden sich durch ihre Farbe, wie in AWS' eigenen Diagrammen), das AWS-Gruppensymbol
# oben links (Teil Icon, unverändert), der Name rechts daneben.  DisplayMode 1: die Fläche der
# Subnetze liegt hinter dem Symbol.  ObjType 4: Verbinder laufen über den Rahmen hinweg.
[Shape]
ObjType = 4
DisplayMode = 1
SelectMode = 0
# kein Schatten aus dem Design (Rahmen und Gruppensymbol bleiben, wie AWS sie zeigt)
LockThemeEffects = 1
ShdwPattern = 0
LineWeight = 1 pt
TxtWidth = MAX(Width-User.Icon-User.Pad*2,0.04 in)
TxtHeight = User.JFD_HeadingSize
TxtPinX = User.Icon+User.Pad+TxtWidth*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = 1
LeftMargin = 0 mm
RightMargin = 0 mm

[User]
msvStructureType:                 Value = "Container"
msvShapeCategories:               Value = "AWSGroup"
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
JFD_HeadingSize:                  Value = GUARD(MAX(User.Icon,6 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(User.Icon,0.25 in,TEXTHEIGHT(TheText,Width)))
# der Abstand des Namens zum Symbol bzw. zum Rahmen
Pad:                              Value = 2 mm
                                  Value.us = 0.08 in

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

[Paragraph]
Row  HorzAlign = 0

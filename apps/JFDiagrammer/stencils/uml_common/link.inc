# UML- und Datenbank-Beziehungen (JD29): dynamischer Verbinder (ObjType 2) wie
# connectors/dynamic_connector, die App verlegt ihn.  Die Art steht in den Linienenden und im
# Linienmuster: Visios Nummern, gemessen an Visios eigener SVG-Ausgabe (diagram_core::render::style),
# etwa 12 offene Spitze, 14 hohles Dreieck, 22 hohle Raute, 25 bis 30 die Krähenfüße; die gefüllte
# Raute der Komposition ist das Linienende USE("Composite").  Die Enden sind die Bedeutung des Shapes
# (begründete Ausnahme der Stilregeln); Linie, Farbe und Größe kommen aus "Connector".  Der Master
# setzt BeginArrow, EndArrow, LinePattern und msvShapeCategories.

[Shape]
BeginX = 0 mm
BeginY = 0 mm
EndX = 40 mm
EndX.us = 1.5 in
EndY = 20 mm
EndY.us = 0.75 in
Width = GUARD(EndX-BeginX)
Height = GUARD(EndY-BeginY)
Angle = GUARD(0DA)
ObjType = 2
ShapeSplittable = 1
GlueType = 2
ShapeRouteStyle = 0
ConLineRouteExt = 0
ConFixedCode = 0
NoAlignBox = TRUE
DynFeedback = 2
TxtWidth = 30 mm
TxtWidth.us = 1.25 in
TxtHeight = 8 mm
TxtHeight.us = 0.3 in
TxtPinX = Controls.TextPosition
TxtPinY = Controls.TextPosition.Y
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5

[Geometry]
NoFill = TRUE
RelMoveTo  X = 0; Y = 0
RelLineTo  X = 0.5; Y = 0
RelLineTo  X = 0.5; Y = 1
RelLineTo  X = 1; Y = 1

[Controls]
TextPosition:  X = Width*0.5; Y = Height*0.5
        XDyn = Controls.TextPosition; YDyn = Controls.TextPosition.Y
        XCon = IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0); YCon = 0; CanGlue = FALSE
        Tip.de = "Text verschieben"
        Tip.en = "Move the text"
        Tip.es = "Mover el texto"
        Tip.it = "Sposta il testo"
        Tip.fr = "Déplacer le texte"


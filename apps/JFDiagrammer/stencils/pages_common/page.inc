# (JD22 pages) Hintergründe und Rahmen (stencils/backgrounds, PG-09, PG-10): das Shape füllt die
# Seite, auf der es liegt (die Hintergrundseite), und folgt ihrer Größe.  Größe und Lage sind
# Formeln auf ThePage!PageWidth / PageHeight unter GUARD und gesperrt: Ziehen und Drehen ändern
# nichts, eine neue Seitengröße zieht das Shape mit.
#
#   JFD_Paper   Zeichnungs- zu Papiermaß (1 auf einer Seite 1:1, 100 bei 1:100)
#   JFD_Unit    die Längeneinheit der Motive auf dem Papier: 1 mm (US 0.04 in), damit Ränder,
#               Leisten und Abstände auf jeder Seite und in jedem Maßstab gleich groß gedruckt werden
[Shape]
Width = GUARD(ThePage!PageWidth)
Height = GUARD(ThePage!PageHeight)
PinX = GUARD(ThePage!PageWidth*0.5)
PinY = GUARD(ThePage!PageHeight*0.5)
LocPinX = GUARD(Width*0.5)
LocPinY = GUARD(Height*0.5)
Angle = GUARD(0 deg)
LockMoveX = 1
LockMoveY = 1
LockWidth = 1
LockHeight = 1
LockRotate = 1

[User]
JFD_Paper: Value = ThePage!DrawingScale/ThePage!PageScale
JFD_Unit:  Value = 1 mm*User.JFD_Paper
           Value.us = 0.04 in*User.JFD_Paper

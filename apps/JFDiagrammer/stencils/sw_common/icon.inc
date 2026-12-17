# Erzeugt von stencils/make_software.py (JD42) -- nicht von Hand ändern.
# Software-Symbole (JD42): die Zeichnung aus JD39 (Raster 24, Striche 1,5) in der Variantenfarbe des
# Designs.  Die Gruppe trägt die Farbe (THEMEVAL(QuickStyleFillColor), ohne Design NetLab-Blau); JD39s Grau
# #595959 wird zu GUARD(Sheet.1!FillForegnd), so färbt auch eine Füllfarbe von Hand das ganze Symbol.
# Schnellformattyp 3: die Beschriftung unter dem Symbol in der Schrift der Verbinder (dunkel auf der Seite,
# auch in Kontrast).
[Shape]
FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor,RGB(31,95,168)))
FillBkgnd = FillForegnd
QuickStyleFillColor = 100
QuickStyleType = 3
QuickStyleFillMatrix = 100
QuickStyleFontMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0
LockAspect = 1

[SvgColors]
Row  Color = #595959; Value = GUARD(Sheet.1!FillForegnd)

# Kontextmenü der Krähenfuß-Beziehung (JD29): die Kardinalität an jedem Ende wählen (Visios
# Linienenden 25 genau eins, 30 null oder eins, 28 eins oder viele, 29 null oder viele; gemessen in
# Visios SVG-Ausgabe, diagram_core::render::style) und identifizierend (durchgezogen) oder nicht
# (gestrichelt).  Dazu ../uml_common/link.inc.

[Actions]
BeginOne:  Action = SETF(GETREF(BeginArrow),25)
         Checked = BeginArrow=25
         Menu.de = "Anfang: genau eins"
         Menu.en = "Start: exactly one"
         Menu.es = "Inicio: exactamente uno"
         Menu.it = "Inizio: esattamente uno"
         Menu.fr = "Début: exactement un"
BeginZeroOne:  Action = SETF(GETREF(BeginArrow),30)
         Checked = BeginArrow=30
         Menu.de = "Anfang: null oder eins"
         Menu.en = "Start: zero or one"
         Menu.es = "Inicio: cero o uno"
         Menu.it = "Inizio: zero o uno"
         Menu.fr = "Début: zéro ou un"
BeginOneMany:  Action = SETF(GETREF(BeginArrow),28)
         Checked = BeginArrow=28
         Menu.de = "Anfang: eins oder viele"
         Menu.en = "Start: one or many"
         Menu.es = "Inicio: uno o varios"
         Menu.it = "Inizio: uno o molti"
         Menu.fr = "Début: un ou plusieurs"
BeginZeroMany:  Action = SETF(GETREF(BeginArrow),29)
         Checked = BeginArrow=29
         Menu.de = "Anfang: null oder viele"
         Menu.en = "Start: zero or many"
         Menu.es = "Inicio: cero o varios"
         Menu.it = "Inizio: zero o molti"
         Menu.fr = "Début: zéro ou plusieurs"
EndOne:  Action = SETF(GETREF(EndArrow),25)
         Checked = EndArrow=25
         Menu.de = "Ende: genau eins"
         Menu.en = "End: exactly one"
         Menu.es = "Final: exactamente uno"
         Menu.it = "Fine: esattamente uno"
         Menu.fr = "Fin: exactement un"
EndZeroOne:  Action = SETF(GETREF(EndArrow),30)
         Checked = EndArrow=30
         Menu.de = "Ende: null oder eins"
         Menu.en = "End: zero or one"
         Menu.es = "Final: cero o uno"
         Menu.it = "Fine: zero o uno"
         Menu.fr = "Fin: zéro ou un"
EndOneMany:  Action = SETF(GETREF(EndArrow),28)
         Checked = EndArrow=28
         Menu.de = "Ende: eins oder viele"
         Menu.en = "End: one or many"
         Menu.es = "Final: uno o varios"
         Menu.it = "Fine: uno o molti"
         Menu.fr = "Fin: un ou plusieurs"
EndZeroMany:  Action = SETF(GETREF(EndArrow),29)
         Checked = EndArrow=29
         Menu.de = "Ende: null oder viele"
         Menu.en = "End: zero or many"
         Menu.es = "Final: cero o varios"
         Menu.it = "Fine: zero o molti"
         Menu.fr = "Fin: zéro ou plusieurs"
Identifying:  Action = SETF(GETREF(LinePattern),IF(LinePattern=1,2,1))
         Checked = LinePattern=1
         Menu.de = "Identifizierend"
         Menu.en = "Identifying"
         Menu.es = "De identificación"
         Menu.it = "Identificante"
         Menu.fr = "Identifiante"

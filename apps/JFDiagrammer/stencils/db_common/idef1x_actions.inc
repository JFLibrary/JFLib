# Kontextmenü der IDEF1X-Beziehung (JD29): identifizierend (durchgezogen) oder nicht (gestrichelt),
# der Elternteil optional (hohle Raute 22 am Ende).  Dazu ../uml_common/link.inc.

[Actions]
Identifying:  Action = SETF(GETREF(LinePattern),IF(LinePattern=1,2,1))
         Checked = LinePattern=1
         Menu.de = "Identifizierend"
         Menu.en = "Identifying"
         Menu.es = "De identificación"
         Menu.it = "Identificante"
         Menu.fr = "Identifiante"
ParentOptional:  Action = SETF(GETREF(EndArrow),IF(EndArrow=22,0,22))
         Checked = EndArrow=22
         Menu.de = "Elternteil optional (Raute)"
         Menu.en = "Parent optional (diamond)"
         Menu.es = "Padre opcional (rombo)"
         Menu.it = "Genitore facoltativo (rombo)"
         Menu.fr = "Parent facultatif (losange)"

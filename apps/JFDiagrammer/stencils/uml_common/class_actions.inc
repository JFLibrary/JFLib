# Kontextmenü der UML-Klassenbeziehungen (JD29): die Art wechseln wie bei Visios eigenen
# Beziehungen, je Zeile ein SETF der drei Zellen BeginArrow, EndArrow, LinePattern; ein Linienende
# über 45 ist ein eigenes (USE("Composite"), Visios Wert 254).  Dazu link.inc.  User.JFD_CompositeEnd
# nennt den Master des Linienendes in einer Formel, damit er beim Ablegen mitkommt: Visio kopiert
# nur Master, die eine Formel mit USE() nennt, nicht die im Text einer Aktion (in Visio geprüft);
# JFDiagrammer liest beides.

[User]
msvShapeCategories:  Value = "UML;Relationship"
JFD_CompositeEnd:    Value = USE("Composite")

[Actions]
Association:  Action = SETF(GETREF(BeginArrow),0)+SETF(GETREF(EndArrow),0)+SETF(GETREF(LinePattern),1)
         Checked = AND(BeginArrow=0,EndArrow=0,LinePattern=1)
         Menu.de = "Assoziation"
         Menu.en = "Association"
         Menu.es = "Asociación"
         Menu.it = "Associazione"
         Menu.fr = "Association"
Directed:  Action = SETF(GETREF(BeginArrow),0)+SETF(GETREF(EndArrow),12)+SETF(GETREF(LinePattern),1)
         Checked = AND(BeginArrow=0,EndArrow=12,LinePattern=1)
         Menu.de = "Gerichtete Assoziation"
         Menu.en = "Directed association"
         Menu.es = "Asociación dirigida"
         Menu.it = "Associazione diretta"
         Menu.fr = "Association orientée"
Aggregation:  Action = SETF(GETREF(BeginArrow),22)+SETF(GETREF(EndArrow),0)+SETF(GETREF(LinePattern),1)
         Checked = AND(BeginArrow=22,EndArrow=0,LinePattern=1)
         Menu.de = "Aggregation"
         Menu.en = "Aggregation"
         Menu.es = "Agregación"
         Menu.it = "Aggregazione"
         Menu.fr = "Agrégation"
Composition:  Action = SETF(GETREF(BeginArrow),"USE(""Composite"")")+SETF(GETREF(EndArrow),0)+SETF(GETREF(LinePattern),1)
         Checked = AND(BeginArrow>45,EndArrow=0)
         Menu.de = "Komposition"
         Menu.en = "Composition"
         Menu.es = "Composición"
         Menu.it = "Composizione"
         Menu.fr = "Composition"
Dependency:  Action = SETF(GETREF(BeginArrow),0)+SETF(GETREF(EndArrow),12)+SETF(GETREF(LinePattern),2)
         Checked = AND(BeginArrow=0,EndArrow=12,LinePattern=2)
         Menu.de = "Abhängigkeit"
         Menu.en = "Dependency"
         Menu.es = "Dependencia"
         Menu.it = "Dipendenza"
         Menu.fr = "Dépendance"
Generalization:  Action = SETF(GETREF(BeginArrow),0)+SETF(GETREF(EndArrow),14)+SETF(GETREF(LinePattern),1)
         Checked = AND(BeginArrow=0,EndArrow=14,LinePattern=1)
         Menu.de = "Generalisierung"
         Menu.en = "Generalization"
         Menu.es = "Generalización"
         Menu.it = "Generalizzazione"
         Menu.fr = "Généralisation"
Realization:  Action = SETF(GETREF(BeginArrow),0)+SETF(GETREF(EndArrow),14)+SETF(GETREF(LinePattern),2)
         Checked = AND(BeginArrow=0,EndArrow=14,LinePattern=2)
         Menu.de = "Realisierung"
         Menu.en = "Realization"
         Menu.es = "Realización"
         Menu.it = "Realizzazione"
         Menu.fr = "Réalisation"

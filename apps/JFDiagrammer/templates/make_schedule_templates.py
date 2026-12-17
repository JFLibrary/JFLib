#!/usr/bin/env python3
# make_schedule_templates.py -- (JD40) writes the schedule templates (VL-80 Zeitachse, VL-81 Kalender,
# VL-82 Gantt-Diagramm and PERT-Diagramm) from the tables below.  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_schedule_templates.py
#
# The starters use `layout: schedule` (templates/README.md): the timeline gets its ticks and the
# markers on it their dates by their places, the task rows lying on the Gantt chart become its rows
# (their predecessors in User.JFD_GPreds), the year sheet its months, the PERT network its formulas.
# A new drawing from the calendar template shows this month (the app, schedule_ui::from_template).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_schedule_templates.py (JD40) -- nicht von Hand ändern.\n"
US = 0.037  # inches per millimetre for places on Letter (297 mm of A4 -> 11 in)

D2026 = 46023  # 1 January 2026


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def q(s):
    return s.replace('"', '""')


def cells5(name, table):
    return "; ".join(f'{name}.{l} = "{q(table[l])}"' for l in LANGS)


def at(x, y):
    return f"PinX = {x:g} mm; PinY = {y:g} mm; PinX.us = {x * US:.3f} in; PinY.us = {y * US:.3f} in"


def write(folder, name, text):
    os.makedirs(os.path.join(HERE, folder), exist_ok=True)
    with open(os.path.join(HERE, folder, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


TIP = T("Tipp: Doppelklicken Sie auf Text, um ihn zu ändern. Diesen Hinweis können Sie löschen.",
        "Tip: Double-click text to change it. You can delete this note.",
        "Consejo: haga doble clic en un texto para cambiarlo. Puede eliminar esta nota.",
        "Suggerimento: fare doppio clic su un testo per modificarlo. È possibile eliminare questa nota.",
        "Astuce : double-cliquez sur un texte pour le modifier. Vous pouvez supprimer cette note.")


def tip(x, y, text=TIP):
    return f'tip:    Stencil = "callouts"; Master = "Tip"; Tip = TRUE; {at(x, y)}\n        {cells5("Text", text)}\n'


def title(x, y, text):
    return f'title:  Stencil = "gantt"; Master = "Gantt title"; {at(x, y)}\n        {cells5("Text", text)}\n'


def head(template, file, names, descs, order, stencils, registers, starters, default):
    out = GEN
    out += f"template: {template}\nfile: {file}\n" + tr(names, "name") + tr(descs, "description")
    out += f"category: schedule\norder: {order}\nstencils: {stencils}\nregisters: {registers}\nstarters: {starters}\ndefault: {default}\n"
    return out


def starter(name, names, descs, layout=True):
    out = GEN + f"starter: {name}\n"
    if layout:
        out += "layout: schedule\n"
    return out + tr(names, "name") + tr(descs, "description") + "\n[Shapes]\n"


# ---------------------------------------------------------------- VL-80 Zeitachse

def timeline():
    out = head("Timeline", "timeline", T("Zeitachse", "Timeline", "Escala de tiempo", "Sequenza temporale", "Chronologie"),
               T("Zeitachsen als Balken, Linie oder Röhre mit Meilensteinen, Intervallen, der Heute-Markierung und erweiterten Ausschnitten; was man auf einer Zeitachse ablegt, setzt sich nach seinem Datum.",
                 "Timelines as a bar, a line or a tube with milestones, intervals, the today marker and expanded parts; what is dropped onto a timeline goes to its date.",
                 "Escalas de tiempo como barra, línea o tubo con hitos, intervalos, la marca de hoy y partes ampliadas; lo que se coloca en una escala de tiempo va a su fecha.",
                 "Sequenze temporali come barra, linea o tubo con milestone, intervalli, l'indicatore di oggi e parti espanse; ciò che si rilascia su una sequenza va alla sua data.",
                 "Chronologies en barre, en ligne ou en tube avec jalons, intervalles, le repère d'aujourd'hui et des parties agrandies ; ce qui est déposé sur une chronologie va à sa date."),
               80, "timeline, callouts", "timeline", "sample", "sample")
    write("timeline", "template.txt", out)
    # a year 2026 from x 25 to 272 mm at y 105 mm: the markers' places from their dates
    b, e, x0, x1 = D2026, D2026 + 365, 25.0, 272.0

    def x_of(d):
        return x0 + (d - b) / (e - b) * (x1 - x0)

    st = starter("sample", T("Projekt", "Project", "Proyecto", "Progetto", "Projet"),
                 T("Ein Jahresprojekt auf einer Blockzeitachse mit Meilensteinen und Intervallen, zum Abwandeln.",
                   "A year's project on a block timeline with milestones and intervals, to adapt.",
                   "Un proyecto de un año en una escala de tiempo de bloque con hitos e intervalos, para adaptar.",
                   "Un progetto annuale su una sequenza temporale a blocco con milestone e intervalli, da adattare.",
                   "Un projet d'un an sur une chronologie en bloc avec jalons et intervalles, à adapter."))
    st += title(120, 185, T("Projekt „Neue Website“ 2026", "Project “New website” 2026", "Proyecto «Nuevo sitio web» 2026", "Progetto «Nuovo sito web» 2026", "Projet « Nouveau site web » 2026"))
    st += (f'line:   Stencil = "timeline"; Master = "Block timeline"\n'
           f'        BeginX = {x0:g} mm; BeginY = 105 mm; EndX = {x1:g} mm; EndY = 105 mm\n'
           f'        BeginX.us = {x0 * US:.3f} in; BeginY.us = {105 * US:.3f} in; EndX.us = {x1 * US:.3f} in; EndY.us = {105 * US:.3f} in\n'
           f'        User.visBeginDate = {b}; User.visEndDate = {e}; User.visTimeScale = 5\n')
    marks = [
        ("kickoff", "Diamond milestone", D2026 + 11, None, T("Kick-off", "Kick-off", "Inicio", "Kick-off", "Lancement")),
        ("concept", "Block interval", D2026 + 14, D2026 + 57, T("Konzept", "Concept", "Concepto", "Concetto", "Concept")),
        ("build", "Block interval", D2026 + 60, D2026 + 211, T("Umsetzung", "Implementation", "Implementación", "Realizzazione", "Réalisation")),
        ("draft", "Circle milestone", D2026 + 123, None, T("Entwurf fertig", "Draft ready", "Borrador listo", "Bozza pronta", "Ébauche prête")),
        ("test", "Curly bracket interval", D2026 + 214, D2026 + 272, T("Test", "Test", "Prueba", "Test", "Test")),
        ("launch", "Triangle milestone", D2026 + 273, None, T("Start", "Launch", "Lanzamiento", "Lancio", "Lancement")),
    ]
    for key, nu, d0, d1, text in marks:
        if d1 is None:
            st += f'{key}:  Stencil = "timeline"; Master = "{nu}"; {at(x_of(d0), 105)}\n'
        else:
            w = x_of(d1) - x_of(d0)
            st += f'{key}:  Stencil = "timeline"; Master = "{nu}"; {at((x_of(d0) + x_of(d1)) / 2, 105)}\n'
            st += f'        Width = {w:.2f} mm; Width.us = {w * US:.3f} in\n'
        st += f'        {cells5("Prop.visName", text)}\n'
    st += tip(200, 40, T("Tipp: Legen Sie Meilensteine und Intervalle auf die Zeitachse; sie setzen sich nach ihrem Datum. Zeitachse › Zeitachse konfigurieren ändert Zeitraum und Skala. Diesen Hinweis können Sie löschen.",
                         "Tip: Drop milestones and intervals onto the timeline; they go to their dates. Timeline › Configure Timeline changes the span and the scale. You can delete this note.",
                         "Consejo: coloque hitos e intervalos en la escala de tiempo; van a su fecha. Escala de tiempo › Configurar cambia el periodo y la escala. Puede eliminar esta nota.",
                         "Suggerimento: rilasciare milestone e intervalli sulla sequenza temporale; vanno alla loro data. Sequenza temporale › Configura cambia periodo e scala. È possibile eliminare questa nota.",
                         "Astuce : déposez jalons et intervalles sur la chronologie ; ils vont à leur date. Chronologie › Configurer change la période et l'échelle. Vous pouvez supprimer cette note."))
    write("timeline", "sample.starter", st)


# ---------------------------------------------------------------- VL-81 Kalender

def calendar():
    out = head("Calendar", "calendar", T("Kalender", "Calendar", "Calendario", "Calendario", "Calendrier"),
               T("Monats-, Wochen-, Tages- und Jahresblätter mit Wochenenden und den Feiertagen der Region; Termine, mehrtägige Ereignisse und Symbole sitzen auf ihren Tagen, Kalender › Termine importieren liest iCalendar-Dateien.",
                 "Month, week, day and year sheets with the weekends and the region's holidays; appointments, multi-day events and symbols sit on their days, Calendar › Import Appointments reads iCalendar files.",
                 "Hojas de mes, semana, día y año con fines de semana y festivos de la región; citas, eventos de varios días y símbolos van a sus días, Calendario › Importar citas lee archivos iCalendar.",
                 "Fogli mensili, settimanali, giornalieri e annuali con fine settimana e festività della regione; appuntamenti, eventi di più giorni e simboli stanno sui loro giorni, Calendario › Importa appuntamenti legge file iCalendar.",
                 "Feuilles de mois, de semaine, de jour et d'année avec les week-ends et les jours fériés de la région ; rendez-vous, événements sur plusieurs jours et symboles se placent sur leurs jours, Calendrier › Importer des rendez-vous lit les fichiers iCalendar."),
               81, "calendar, callouts", "calendar", "month, week, year", "month")
    write("calendar", "template.txt", out)
    hint = T("Tipp: Ziehen Sie Termine und Symbole auf einen Tag. Kalender › Kalender konfigurieren wählt Monat, Wochenbeginn und Feiertage. Diesen Hinweis können Sie löschen.",
             "Tip: Drag appointments and symbols onto a day. Calendar › Configure Calendar chooses the month, the first day of the week and the holidays. You can delete this note.",
             "Consejo: arrastre citas y símbolos a un día. Calendario › Configurar calendario elige el mes, el primer día de la semana y los festivos. Puede eliminar esta nota.",
             "Suggerimento: trascinare appuntamenti e simboli su un giorno. Calendario › Configura calendario sceglie mese, primo giorno della settimana e festività. È possibile eliminare questa nota.",
             "Astuce : faites glisser rendez-vous et symboles sur un jour. Calendrier › Configurer le calendrier choisit le mois, le premier jour de la semaine et les jours fériés. Vous pouvez supprimer cette note.")
    for key, nu, names, descs, x, y, tx, ty in [
        ("month", "Month", T("Monat", "Month", "Mes", "Mese", "Mois"),
         T("Ein Monatsblatt mit sechs Wochen.", "A month sheet of six weeks.", "Una hoja de mes de seis semanas.", "Un foglio mensile di sei settimane.", "Une feuille de mois de six semaines."), 118, 110, 252, 60),
        ("week", "Week", T("Woche", "Week", "Semana", "Settimana", "Semaine"),
         T("Ein Wochenblatt mit Stunden von 8 bis 18 Uhr.", "A week sheet with hours from 8 to 18.", "Una hoja semanal con horas de 8 a 18.", "Un foglio settimanale con ore dalle 8 alle 18.", "Une feuille de semaine avec les heures de 8 à 18 h."), 120, 108, 255, 60),
        ("year", "Year", T("Jahr", "Year", "Año", "Anno", "Année"),
         T("Eine Jahresübersicht aus zwölf kleinen Monaten.", "A year at a glance of twelve small months.", "Un resumen del año de doce meses pequeños.", "Una panoramica dell'anno di dodici piccoli mesi.", "Une vue de l'année en douze petits mois."), 118, 105, 255, 30),
    ]:
        st = starter(key, names, descs, layout=(key == "year"))
        st += f'sheet:  Stencil = "calendar"; Master = "{nu}"; {at(x, y)}\n'
        st += tip(tx, ty, hint)
        write("calendar", f"{key}.starter", st)


# ---------------------------------------------------------------- VL-82 Gantt-Diagramm, PERT-Diagramm

TASKS = [
    # name, start (days after 1 January 2026), duration, complete, level, predecessors (1-based), kind
    (T("Neue Website", "New website", "Nuevo sitio web", "Nuovo sito web", "Nouveau site web"), 4, 1, 0, 0, "", "Gantt summary"),
    (T("Konzept", "Concept", "Concepto", "Concetto", "Concept"), 4, 8, 100, 1, "", "Gantt task"),
    (T("Design", "Design", "Diseño", "Design", "Conception graphique"), 4, 6, 60, 1, "2", "Gantt task"),
    (T("Umsetzung", "Implementation", "Implementación", "Realizzazione", "Réalisation"), 4, 10, 20, 1, "3", "Gantt task"),
    (T("Schulung", "Training", "Formación", "Formazione", "Formation"), 4, 3, 0, 1, "3", "Gantt task"),
    (T("Test", "Test", "Prueba", "Test", "Test"), 4, 5, 0, 1, "4", "Gantt task"),
    (T("Livegang", "Go-live", "Puesta en marcha", "Messa in linea", "Mise en ligne"), 4, 0, 0, 1, "5;6", "Gantt milestone"),
]


def gantt():
    out = head("Gantt Chart", "gantt", T("Gantt-Diagramm, PERT-Diagramm", "Gantt Chart, PERT Chart", "Diagrama de Gantt, diagrama PERT", "Diagramma di Gantt, diagramma PERT", "Diagramme de Gantt, diagramme PERT"),
               T("Terminpläne: Gantt-Diagramme mit Vorgängen, Meilensteinen, Sammelvorgängen, Fortschritt und Verknüpfungen auf einer Zeitskala (Arbeitstage), PERT-Netzpläne mit Vor- und Rückwärtsrechnung und kritischem Weg.",
                 "Schedules: Gantt charts with tasks, milestones, summary tasks, progress and links on a time scale (working days), PERT networks with the forward and backward pass and the critical path.",
                 "Cronogramas: diagramas de Gantt con tareas, hitos, tareas de resumen, progreso y vínculos sobre una escala de tiempo (días laborables), redes PERT con cálculo hacia delante y hacia atrás y ruta crítica.",
                 "Pianificazioni: diagrammi di Gantt con attività, milestone, riepiloghi, avanzamento e collegamenti su una scala temporale (giorni lavorativi), reticoli PERT con calcolo in avanti e all'indietro e percorso critico.",
                 "Plannings : diagrammes de Gantt avec tâches, jalons, tâches récapitulatives, avancement et liens sur une échelle de temps (jours ouvrés), réseaux PERT avec calcul aller et retour et chemin critique."),
               82, "gantt, pert, callouts", "gantt", "sample, pert", "sample")
    write("gantt", "template.txt", out)
    st = starter("sample", T("Gantt-Diagramm", "Gantt chart", "Diagrama de Gantt", "Diagramma di Gantt", "Diagramme de Gantt"),
                 T("Ein Projekt mit Sammelvorgang, fünf verknüpften Vorgängen und einem Meilenstein, zum Abwandeln.",
                   "A project with a summary task, five linked tasks and a milestone, to adapt.",
                   "Un proyecto con una tarea de resumen, cinco tareas vinculadas y un hito, para adaptar.",
                   "Un progetto con un'attività di riepilogo, cinque attività collegate e una milestone, da adattare.",
                   "Un projet avec une tâche récapitulative, cinq tâches liées et un jalon, à adapter."))
    st += title(75, 195, T("Projektplan", "Project plan", "Plan del proyecto", "Piano di progetto", "Plan de projet"))
    st += f'chart:  Stencil = "gantt"; Master = "Gantt chart"; {at(15, 185)}\n'
    for i, (name, start, dur, cpl, level, preds, nu) in enumerate(TASKS):
        y = 185 - 12 - 7 * i - 3.5
        st += f'row{i + 1}:   Stencil = "gantt"; Master = "{nu}"; {at(45, y)}\n'
        st += f'        {cells5("Prop.Name", name)}\n'
        st += f"        User.JFD_GPlan = {D2026 + start}; User.JFD_GLevel = {level}"
        if nu == "Gantt task":
            st += f"; Prop.Duration = {dur}; Prop.Complete = {cpl}"
        if preds:
            st += f'; User.JFD_GPreds = "{preds}"'
        st += "\n"
    st += tip(150, 45, T("Tipp: Gantt-Diagramm › Vorgang einfügen fügt unter dem gewählten Vorgang an; Anfang, Ende und Dauer stehen in den Shape-Daten. Diesen Hinweis können Sie löschen.",
                         "Tip: Gantt Chart › Insert Task adds a task below the selected one; start, finish and duration are in the shape data. You can delete this note.",
                         "Consejo: Diagrama de Gantt › Insertar tarea añade una tarea debajo de la seleccionada; inicio, fin y duración están en los datos de forma. Puede eliminar esta nota.",
                         "Suggerimento: Diagramma di Gantt › Inserisci attività aggiunge un'attività sotto quella selezionata; inizio, fine e durata sono nei dati della forma. È possibile eliminare questa nota.",
                         "Astuce : Diagramme de Gantt › Insérer une tâche ajoute une tâche sous celle sélectionnée ; début, fin et durée sont dans les données de forme. Vous pouvez supprimer cette note."))
    write("gantt", "sample.starter", st)
    # the PERT network of the same tasks
    st = starter("pert", T("PERT-Diagramm", "PERT chart", "Diagrama PERT", "Diagramma PERT", "Diagramme PERT"),
                 T("Ein Netzplan mit fünf Vorgängen, Start und Ende; der kritische Weg ist rot.",
                   "A network of five tasks, a start and an end; the critical path is red.",
                   "Una red de cinco tareas, inicio y fin; la ruta crítica es roja.",
                   "Un reticolo di cinque attività, inizio e fine; il percorso critico è rosso.",
                   "Un réseau de cinq tâches, un début et une fin ; le chemin critique est rouge."))
    st += title(75, 195, T("Netzplan", "Network plan", "Diagrama de red", "Reticolo", "Réseau"))
    nodes = [
        ("start", "PERT start", 22, 150, None, 0),
        ("n1", "PERT 1", 72, 150, TASKS[1][0], 8),
        ("n2", "PERT 1", 135, 150, TASKS[2][0], 6),
        ("n3", "PERT 1", 198, 150, TASKS[3][0], 10),
        ("n4", "PERT 1", 135, 55, TASKS[4][0], 3),
        ("n5", "PERT 1", 198, 100, TASKS[5][0], 5),
        ("end", "PERT end", 262, 100, None, 0),
    ]
    for k, (key, nu, x, y, name, dur) in enumerate(nodes):
        st += f'{key}:{" " * max(1, 7 - len(key))}Stencil = "pert"; Master = "{nu}"; {at(x, y)}\n'
        if name:
            st += f'        {cells5("Text", name)}\n        Prop.Nr = "{k}"; Prop.Duration = {dur}\n'
    for i, (a, b) in enumerate([("start", "n1"), ("n1", "n2"), ("n2", "n3"), ("n2", "n4"), ("n3", "n5"), ("n4", "end"), ("n5", "end")]):
        st += f'c{i + 1}:     From = "{a}"; To = "{b}"\n'
    st += f'legend: Stencil = "pert"; Master = "PERT legend 1"; {at(45, 100)}\n'
    st += tip(55, 40, T("Tipp: Verbinden Sie Knoten mit dem Verbinder; die App rechnet frühe und späte Lagen und Puffer. Diesen Hinweis können Sie löschen.",
                         "Tip: Link nodes with the connector; the app computes early and late dates and float. You can delete this note.",
                         "Consejo: una los nodos con el conector; la aplicación calcula fechas tempranas y tardías y holguras. Puede eliminar esta nota.",
                         "Suggerimento: collegare i nodi con il connettore; l'app calcola date al più presto e al più tardi e margini. È possibile eliminare questa nota.",
                         "Astuce : reliez les nœuds avec le connecteur ; l'application calcule les dates au plus tôt et au plus tard et les marges. Vous pouvez supprimer cette note."))
    write("gantt", "pert.starter", st)


def main():
    timeline()
    calendar()
    gantt()
    print("wrote templates timeline, calendar, gantt")


if __name__ == "__main__":
    main()

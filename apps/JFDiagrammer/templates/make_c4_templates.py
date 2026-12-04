#!/usr/bin/env python3
# make_c4_templates.py -- (JD34) writes the template C4-Architektur (templates/c4) with its starter
# diagrams from the tables below.  Deterministic; run it after a change here and commit what it
# writes:
#
#     python apps/JFDiagrammer/templates/make_c4_templates.py
#
# Why a generator: every text is in five languages and every length has its US form (the same
# place on the paper: A4 and Letter landscape share the 270 x 200 mm the starters use).
# Texts carry the run mark of the C4 masters ({cp 1}: the type and the description under the bold
# name; templates/README.md › Startdiagramme).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_c4_templates.py (JD34) -- nicht von Hand ändern.\n"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def inch(mm):
    """a length in mm as inches, rounded to 0.05 in"""
    return f"{round(mm / 25.4 * 20) / 20:g} in"


def texts(table):
    q = {l: table[l].replace('"', '""') for l in LANGS}
    return "        " + "; ".join(f'Text.{l} = "{q[l]}"' for l in LANGS[:3]) + "\n        " + "; ".join(f'Text.{l} = "{q[l]}"' for l in LANGS[3:]) + "\n"


def el(name, kind, desc=None):
    """an element's text: bold name over the type in brackets and the description"""
    out = {}
    for l in LANGS:
        t = f"{name[l]}\\n{{cp 1}}{kind[l]}"
        if desc:
            t += f"\\n{desc[l]}"
        out[l] = t
    return out


def rel(what, tech=None):
    return {l: f"{what[l]}\\n{{cp 1}}[{tech}]" if tech else what[l] for l in LANGS}


def shape(key, master, x, y, text=None, size=None, extra=""):
    out = f'{key + ":":<8}Stencil = "{"callouts" if master == "Tip" else "c4"}"; Master = "{master}"\n'
    out += f"        PinX = {x:g} mm; PinY = {y:g} mm; PinX.us = {inch(x)}; PinY.us = {inch(y)}\n"
    if size:
        w, h = size
        out += f"        Width = {w:g} mm; Height = {h:g} mm; Width.us = {inch(w)}; Height.us = {inch(h)}\n"
    if extra:
        out += f"        {extra}\n"
    if text:
        out += texts(text)
    return out


def link(key, a, b, text):
    return f'{key + ":":<8}Stencil = "c4"; Master = "Relationship"; From = "{a}"; To = "{b}"\n' + texts(text)


def tech(word):
    """[Container: X] in the five languages"""
    return T(f"[Container: {word}]", f"[Container: {word}]", f"[Contenedor: {word}]", f"[Container: {word}]", f"[Conteneur : {word}]")


K_PERSON = T("[Person]", "[Person]", "[Persona]", "[Persona]", "[Personne]")
K_SYSTEM = T("[Softwaresystem]", "[Software System]", "[Sistema de software]", "[Sistema software]", "[Système logiciel]")
K_ENTERPRISE = T("[Unternehmen]", "[Enterprise]", "[Empresa]", "[Azienda]", "[Entreprise]")
BANKING = T("Onlinebanking", "Online banking", "Banca en línea", "Home banking", "Banque en ligne")
CUSTOMER = T("Bankkunde", "Bank customer", "Cliente del banco", "Cliente della banca", "Client de la banque")

# ---------------------------------------------------------------- the system context

CONTEXT = (
    "context",
    T("Beispiel: Systemkontext", "Sample: system context", "Ejemplo: contexto del sistema", "Esempio: contesto del sistema", "Exemple : contexte du système"),
    T("Ein Softwaresystem in seiner Umgebung: wer es nutzt und mit welchen Systemen es spricht, zum Abwandeln.",
      "A software system in its surroundings: who uses it and which systems it talks to, to adapt.",
      "Un sistema de software en su entorno: quién lo usa y con qué sistemas se comunica, para adaptar.",
      "Un sistema software nel suo ambiente: chi lo usa e con quali sistemi comunica, da adattare.",
      "Un système logiciel dans son environnement : qui l'utilise et avec quels systèmes il communique, à adapter."),
    "".join([
        shape("title", "Diagram title", 80, 195, {l: f"{a}\\n{{cp 1}}{b}" for l, a, b in zip(LANGS,
              T("[Systemkontext] Onlinebanking", "[System Context] Online banking", "[Contexto del sistema] Banca en línea",
                "[Contesto del sistema] Home banking", "[Contexte du système] Banque en ligne").values(),
              T("Wer das Onlinebanking nutzt und womit es spricht", "Who uses online banking and what it talks to",
                "Quién usa la banca en línea y con qué se comunica", "Chi usa l'home banking e con cosa comunica",
                "Qui utilise la banque en ligne et avec quoi elle communique").values())}, size=(140, 15)),
        shape("bank", "Enterprise boundary", 167, 98, el(T("Musterbank", "Sample Bank", "Banco Ejemplo", "Banca Esempio", "Banque Exemple"), K_ENTERPRISE), size=(190, 160)),
        shape("cust", "Person", 35, 138, el(CUSTOMER, K_PERSON, T("Privatkunde mit Girokonto", "Personal customer with a current account",
                                                                  "Cliente particular con cuenta corriente", "Cliente privato con conto corrente",
                                                                  "Client particulier avec un compte courant"))),
        shape("sys", "Software system", 130, 140, el(BANKING, K_SYSTEM, T("Konten ansehen, überweisen", "View accounts, transfer money",
                                                                          "Ver cuentas, transferir", "Vedere i conti, bonificare",
                                                                          "Consulter les comptes, virer")), extra='In = "bank"'),
        shape("staff", "Person", 225, 143, el(T("Kundenberater", "Customer adviser", "Asesor de clientes", "Consulente clienti", "Conseiller clientèle"),
                                              K_PERSON, T("Betreut die Kunden", "Looks after the customers", "Atiende a los clientes",
                                                          "Segue i clienti", "Suit les clients")), extra='In = "bank"'),
        shape("mail", "External software system", 130, 62, el(T("E-Mail-System", "E-mail system", "Sistema de correo", "Sistema di posta", "Système de messagerie"),
                                                               K_SYSTEM, T("Versendet Nachrichten", "Sends messages", "Envía mensajes",
                                                                           "Invia messaggi", "Envoie les messages")), extra='In = "bank"'),
        shape("core", "External software system", 225, 62, el(T("Kernbankensystem", "Core banking system", "Sistema bancario central",
                                                                "Sistema bancario centrale", "Système bancaire central"),
                                                              K_SYSTEM, T("Konten und Buchungen", "Accounts and transactions", "Cuentas y movimientos",
                                                                          "Conti e movimenti", "Comptes et opérations")), extra='In = "bank"'),
        link("r1", "cust", "sys", rel(T("Sieht Konten an, überweist", "Views accounts, transfers money", "Ve cuentas, transfiere",
                                        "Vede i conti, bonifica", "Consulte ses comptes, vire"), "HTTPS")),
        link("r2", "staff", "sys", rel(T("Hilft Kunden", "Helps customers", "Ayuda a los clientes", "Aiuta i clienti", "Aide les clients"), "HTTPS")),
        link("r3", "sys", "core", rel(T("Liest und bucht", "Reads and posts", "Lee y contabiliza", "Legge e registra", "Lit et comptabilise"), "REST/JSON")),
        link("r4", "sys", "mail", rel(T("Sendet Nachrichten", "Sends messages", "Envía mensajes", "Invia messaggi", "Envoie des messages"), "SMTP")),
        link("r5", "mail", "cust", rel(T("Schickt E-Mails an", "Sends e-mails to", "Envía correos a", "Invia e-mail a", "Envoie des e-mails à"))),
        shape("tip", "Tip", 37, 28, T(
            "Tipp: Legen Sie Elemente in die Grenze, sie wächst mit. Im Kontextmenü macht „Extern“ ein Element grau. Diesen Hinweis können Sie löschen.",
            "Tip: Drop elements into the boundary; it grows with them. In the context menu, External turns an element grey. You can delete this note.",
            "Consejo: coloque elementos en el límite; crece con ellos. En el menú contextual, Externo pone un elemento en gris. Puede eliminar esta nota.",
            "Suggerimento: rilasciare gli elementi nel confine; cresce con essi. Nel menu contestuale, Esterno rende grigio un elemento. È possibile eliminare questa nota.",
            "Conseil : déposez des éléments dans la limite ; elle s'agrandit avec eux. Dans le menu contextuel, Externe grise un élément. Vous pouvez supprimer cette note."),
            size=(50, 42), extra="Tip = TRUE"),
    ]),
)

# ---------------------------------------------------------------- the containers

CONTAINERS = (
    "containers",
    T("Beispiel: Container", "Sample: containers", "Ejemplo: contenedores", "Esempio: container", "Exemple : conteneurs"),
    T("Die Container eines Softwaresystems in seiner Grenze: Webanwendung, App, API, Datenbank und Warteschlange, zum Abwandeln.",
      "The containers of a software system inside its boundary: web application, app, API, database and queue, to adapt.",
      "Los contenedores de un sistema de software dentro de su límite: aplicación web, app, API, base de datos y cola, para adaptar.",
      "I container di un sistema software nel suo confine: applicazione web, app, API, database e coda, da adattare.",
      "Les conteneurs d'un système logiciel dans sa limite : application web, app, API, base de données et file d'attente, à adapter."),
    "".join([
        shape("title", "Diagram title", 80, 195, {l: f"{a}\\n{{cp 1}}{b}" for l, a, b in zip(LANGS,
              T("[Container] Onlinebanking", "[Container] Online banking", "[Contenedor] Banca en línea",
                "[Container] Home banking", "[Conteneur] Banque en ligne").values(),
              T("Woraus das Onlinebanking besteht", "What online banking is made of", "De qué se compone la banca en línea",
                "Di cosa è fatto l'home banking", "De quoi se compose la banque en ligne").values())}, size=(140, 15)),
        shape("sb", "Software system boundary", 170, 100, el(BANKING, K_SYSTEM), size=(180, 160)),
        shape("cust", "Person", 35, 148, el(CUSTOMER, K_PERSON)),
        shape("web", "Web browser container", 120, 150, el(T("Web-App", "Web app", "Aplicación web", "App web", "Application web"), tech("TypeScript"),
                                                           T("Oberfläche im Browser", "User interface in the browser", "Interfaz en el navegador",
                                                             "Interfaccia nel browser", "Interface dans le navigateur")), extra='In = "sb"'),
        shape("app", "Mobile app container", 205, 145, el(T("Banking-App", "Banking app", "App bancaria", "App bancaria", "Application bancaire"), tech("Kotlin"),
                                                          T("Für Android", "For Android", "Para Android", "Per Android", "Pour Android")), extra='In = "sb"'),
        shape("api", "Container", 170, 100, el(T("API-Anwendung", "API application", "Aplicación API", "Applicazione API", "Application API"), tech("Rust"),
                                               T("JSON über HTTPS", "JSON over HTTPS", "JSON sobre HTTPS", "JSON su HTTPS", "JSON sur HTTPS")), extra='In = "sb"'),
        shape("db", "Database container", 170, 45, el(T("Datenbank", "Database", "Base de datos", "Database", "Base de données"), tech("PostgreSQL"),
                                                      T("Nutzer, Sitzungen", "Users, sessions", "Usuarios, sesiones", "Utenti, sessioni",
                                                        "Utilisateurs, sessions")), extra='In = "sb"'),
        shape("queue", "Queue container", 240, 100, el(T("Ereignisse", "Events", "Eventos", "Eventi", "Événements"), tech("Kafka"),
                                                      T("Buchungen, Hinweise", "Postings, notices", "Movimientos, avisos", "Movimenti, avvisi",
                                                        "Opérations, avis")), extra='In = "sb"'),
        link("r1", "cust", "web", rel(T("Nutzt", "Uses", "Usa", "Usa", "Utilise"), "HTTPS")),
        link("r2", "web", "api", rel(T("Ruft auf", "Calls", "Llama a", "Chiama", "Appelle"), "JSON/HTTPS")),
        link("r3", "app", "api", rel(T("Ruft auf", "Calls", "Llama a", "Chiama", "Appelle"), "JSON/HTTPS")),
        link("r4", "api", "db", rel(T("Liest und schreibt", "Reads and writes", "Lee y escribe", "Legge e scrive", "Lit et écrit"), "SQL")),
        link("r5", "api", "queue", rel(T("Meldet Ereignisse", "Publishes events", "Publica eventos", "Pubblica eventi", "Publie des événements"), "Kafka")),
        shape("tip", "Tip", 37, 55, T(
            "Tipp: Datenbank, Warteschlange, Webbrowser und Mobile App sind eigene Formen des Containers. Diesen Hinweis können Sie löschen.",
            "Tip: Database, queue, web browser and mobile app are forms of the container of their own. You can delete this note.",
            "Consejo: base de datos, cola, navegador web y aplicación móvil son formas propias del contenedor. Puede eliminar esta nota.",
            "Suggerimento: database, coda, browser web e app mobile sono forme proprie del container. È possibile eliminare questa nota.",
            "Conseil : base de données, file d'attente, navigateur web et application mobile sont des formes propres du conteneur. Vous pouvez supprimer cette note."),
            size=(50, 50), extra="Tip = TRUE"),
    ]),
)

STARTERS = [CONTEXT, CONTAINERS]


def template_txt():
    out = GEN + ("# C4-Architektur (JD34, SH-E02): Softwarearchitektur nach dem C4-Modell mit der Schablone C4-Modell, A4\n"
                 "# bzw. Letter quer.  Zwei Startdiagramme: Systemkontext (Grenze des Unternehmens, Personen, Systeme) und\n"
                 "# Container (Systemgrenze mit Webbrowser, App, API, Datenbank, Warteschlange).  Quellformat: ../README.md\n")
    out += "template: C4 Architecture\nfile: c4\n"
    out += tr(T("C4-Architektur", "C4 architecture", "Arquitectura C4", "Architettura C4", "Architecture C4"), "name")
    out += tr(T("Softwarearchitektur nach dem C4-Modell: Systemkontext, Container, Komponenten und Deployment.",
                "Software architecture after the C4 model: system context, containers, components and deployment.",
                "Arquitectura de software según el modelo C4: contexto del sistema, contenedores, componentes y despliegue.",
                "Architettura software secondo il modello C4: contesto del sistema, container, componenti e deployment.",
                "Architecture logicielle selon le modèle C4 : contexte du système, conteneurs, composants et déploiement."), "description")
    out += "category: software\norder: 92\nstencils: c4\n"
    out += "starters: " + ", ".join(s[0] for s in STARTERS) + "\n"
    return out


def starter(key, names, desc, shapes):
    out = GEN + f"starter: {key}\n" + tr(names, "name") + tr(desc, "description") + "\n[Shapes]\n" + shapes
    return out


def main():
    d = os.path.join(HERE, "c4")
    os.makedirs(d, exist_ok=True)
    files = {"template.txt": template_txt()}
    for key, names, desc, shapes in STARTERS:
        files[f"{key}.starter"] = starter(key, names, desc, shapes)
    for name, body in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as f:
            f.write(body)
    print(f"wrote {len(files)} files to templates/c4")


if __name__ == "__main__":
    main()

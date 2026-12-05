#!/usr/bin/env python3
# wf_icons_ui.py -- (JD39) the UI icons of the wireframes (SH-228 Allgemeine Symbole).  Own drawings of commonly used motifs, nothing from Visio's stencils;
# the grid, the strokes and the helpers: wf_icons.py.  Used by make_wireframe.py (masters(folder)).

from wf_common import T
from wf_icons import svg, g, path, circ, gear, hand, page, icons, STROKE, FILL, OUTLINE, NOFILL, HAND, HAND_LINES

UI = [
    ("back", "Back", T("Zurück", "Back", "Atrás", "Indietro", "Retour"),
     T("Zurück, Pfeil, links, vorherige Seite", "back, arrow, left, previous page", "atrás, flecha, izquierda, página anterior",
       "indietro, freccia, sinistra, pagina precedente", "retour, flèche, gauche, page précédente"),
     svg(g(path("M19 12 H5") + path("M11 6 L5 12 L11 18")))),
    ("search", "Search", T("Suchen", "Search", "Buscar", "Cerca", "Rechercher"),
     T("Suchen, Lupe, Suche, finden", "search, magnifier, find, query", "buscar, lupa, búsqueda, encontrar",
       "cerca, lente, ricerca, trovare", "rechercher, loupe, recherche, trouver"),
     svg(g(circ(10.5, 10.5, 6.5) + path("M15.3 15.3 L20.5 20.5")))),
    ("configure", "Configure", T("Konfigurieren", "Configure", "Configurar", "Configura", "Configurer"),
     T("Konfigurieren, Zahnrad, Einstellungen, Optionen", "configure, gear, settings, options", "configurar, engranaje, ajustes, opciones",
       "configura, ingranaggio, impostazioni, opzioni", "configurer, engrenage, paramètres, options"),
     svg(g(gear(12, 12, 9.2, 6.8, 8, 3)))),
    ("user", "User", T("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
     T("Benutzer, Person, Konto, Profil", "user, person, account, profile", "usuario, persona, cuenta, perfil",
       "utente, persona, account, profilo", "utilisateur, personne, compte, profil"),
     svg(g(circ(12, 8, 4) + path("M4 21 C4 16.6 7.6 14 12 14 C16.4 14 20 16.6 20 21")))),
    ("shopping_cart", "Shopping cart", T("Einkaufswagen", "Shopping cart", "Carrito", "Carrello", "Panier"),
     T("Einkaufswagen, Warenkorb, Einkauf, Shop", "shopping cart, basket, purchase, shop", "carrito, cesta, compra, tienda",
       "carrello, acquisto, negozio", "panier, chariot, achat, boutique"),
     svg(g(path("M2.5 3.5 H5.5 L8 15 H18.5 L20.5 7 H6.5") + circ(9.5, 19.5, 1.6) + circ(17, 19.5, 1.6)))),
    ("share", "Share", T("Teilen", "Share", "Compartir", "Condividi", "Partager"),
     T("Teilen, weitergeben, verbreiten", "share, pass on, spread", "compartir, difundir", "condividi, diffondere", "partager, diffuser"),
     svg(g(circ(18, 5.5, 2.5) + circ(6, 12, 2.5) + circ(18, 18.5, 2.5) + path("M8.2 10.8 L15.8 6.7 M8.2 13.2 L15.8 17.3")))),
    ("home", "Home", T("Start", "Home", "Inicio", "Home", "Accueil"),
     T("Start, Startseite, Haus, Home", "home, home page, house, start", "inicio, página de inicio, casa", "home, pagina iniziale, casa",
       "accueil, page d'accueil, maison"),
     svg(g(path("M3 11.5 L12 3.5 L21 11.5") + path("M5.5 9.5 V20.5 H10 V14.5 H14 V20.5 H18.5 V9.5")))),
    ("email", "Email", T("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"),
     T("E-Mail, Brief, Nachricht, Post", "email, letter, message, mail", "correo electrónico, carta, mensaje", "e-mail, lettera, messaggio, posta",
       "e-mail, courriel, lettre, message"),
     svg(g(path("M3 5.5 H21 V18.5 H3 Z") + path("M3.5 6.5 L12 13 L20.5 6.5")))),
]


def masters(folder):
    if folder == "wf_icons":
        return icons("ui", UI)
    return [], {}

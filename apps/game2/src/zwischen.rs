// zwischen -- (wave 5, the story) what the window shows of the story over the picture: a cutscene's bars, its lines, the dark before and
// after it, how to pass it by; a chapter's title; the great-uncle's mark under the loupe; the pages of his cash book; the notebook
//
//   gestalten   the story's people, a customer in person, a cutscene's figures among the town's people (bild_leute.rs draws them)
//   Zwischen    the window's part: zeichnen (once a frame, before the rest of the HUD; true: nothing else is shown), the notebook
//               (taste, umschalten, buch; the game waits while it is open)
//
// The camera, the figures and the clock of a cutscene are the core's (kapitel.rs): here is only what lies over the picture.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use game2_core::erzaehlung::KAPITEL;
use game2_core::gesten::Geste;
use game2_core::kapitel::{Gestalt, HALTEN, LUPE_TAKTE, TITEL_TAKTE};
use game2_core::passanten::Haltung;
use game2_core::spiel::{Modus, Spiel};
use gfx::{Surface, FMT_PARGB};
use physics::math::{clamp, sincos, sqrt};
use physics::Vec3;
use ui::*;

use crate::app::{text, App2};
use crate::bild_leute::Eins;
use crate::texte::{geld, t};

const ID_ROLL: u32 = 170;
const ID_BUCH: u32 = 171;
const ID_ZU: u32 = 172;

/// the chapters' numbers (the names are their quests')
const ZAHLEN: [&str; 6] = ["Erstes Kapitel", "Zweites Kapitel", "Drittes Kapitel", "Viertes Kapitel", "Fünftes Kapitel", "Sechstes Kapitel"];

/// the ink of the cash book, its red
const TINTE: u32 = 0xFF2A_2C44;
const BLASS: u32 = 0xFF6A_6258;

/// the story's figures as people of the town's drawing, behind the town's own numbers
pub fn gestalten(s: &Spiel, leute: &mut Vec<Eins>) {
    let Some(k) = &s.kapitel else { return };
    let mut v: Vec<Gestalt> = Vec::new();
    k.gestalten(&mut v);
    let takt = s.takt as f64;
    leute.extend(v.into_iter().map(|g| {
        let geht = g.tempo > 0.05;
        let geste = Geste {
            tempo: g.tempo,
            weg: g.weg,
            zeit: takt / 60.0 + (g.nr % 1000) as f64 * 1.37,
            haltung: if geht { None } else { Some(if g.redet { Haltung::Redet } else { g.haltung }) },
            halt: 1.0,
            redet: if g.redet && !geht { 1.0 } else { 0.0 },
            sitzt: if g.haltung == Haltung::Sitzt && !geht { 1.0 } else { 0.0 },
            gruss: None,
            winkt: 0.0,
            blick: 0.0,
        };
        Eins { nr: g.nr, art: g.art, aussehen: g.aussehen, ort: g.ort, gier: g.gier, geste, sicht: 1.0 }
    }));
}

/// (the scripts' `cmd 17 N`) where the player stands before somebody of the story, and the point he looks at: 0.. the people of
/// kapitel_orte.jfs, 20.. those of orte.jfs, 40.. the things
pub fn platz(s: &Spiel, n: usize) -> Option<(Vec3, Vec3)> {
    let k = s.kapitel.as_ref()?;
    let (ort, gier) = match n {
        40.. => k.daten.ort(&k.daten.dinge.get(n - 40)?.ort).map(|o| (o.ort, o.gier))?,
        20.. => s.leute.get(n - 20).map(|p| (p.ort, p.gier))?,
        _ => k.leute.get(n).filter(|m| m.stelle.is_some()).map(|m| (m.ort, m.grund))?,
    };
    let (sn, cs) = sincos(gier);
    Some((ort + Vec3::new(-sn * 1.35, 0.02, -cs * 1.35), ort + Vec3::new(0.0, 1.4, 0.0)))
}

/// (the scripts' `cmd 18 N`) 0..99: mark N under the loupe; 100: the cash book is opened; 101: everything the notebook can hold; 102: the
/// next customer comes for his piece;
/// 110 + N: the first N chapters are done
pub fn zustand(s: &mut Spiel, n: u32) {
    let Some(d) = s.kapitel.as_ref().map(|k| k.daten.clone()) else { return };
    match n {
        0..=99 => {
            let bis = s.takt + game2_core::kapitel::LUPE_TAKTE;
            if let Some(k) = s.kapitel.as_mut().filter(|_| (n as usize) < d.zeichen.len()) {
                k.lupe = Some((n as u8, bis));
            }
        }
        100 => s.benutzen("kassenbuch"),
        101 => {
            for f in ["onkel.gefragt", "lindner.zeichen", "hinweis.wendt", "hinweis.sommer", "hinweis.liesel", "hinweis.hagedorn", "hinweis.lindner", "schlossuhr.steht", "grabow.gefragt"] {
                s.story.state.flags.insert(String::from(f));
            }
            for z in &d.zeichen {
                s.story.state.flags.insert(format!("zeichen.{}", z.kunde));
            }
            s.story.update();
        }
        102 => {
            s.tuer.aufgeschlossen = true;
            if let Some(b) = s.werkbank.as_mut() {
                b.kunde = b.kunde.max(1);
                b.laden = game2_core::reparatur::Laden::Regal(0);
            }
        }
        110..=116 => {
            for q in game2_core::erzaehlung::KAPITEL.iter().take(n as usize - 110) {
                s.story.state.quests.insert(String::from(*q), game::story::QuestProgress { state: game::story::QuestState::Done, order: 0, blocked: false });
            }
            s.story.update();
        }
        _ => {}
    }
}

/// (`--kapitel N`, to try things out) a new game on the market that begins with chapter N (2..4; what comes after hangs on the castle):
/// what the chapters before it ask for has been done, so they end by themselves, with what they give
pub fn vorspulen(s: &mut Spiel, n: u32) {
    if s.kapitel.is_none() || n < 2 {
        return;
    }
    s.tuer.aufgeschlossen = true;
    let marken: [&[&str]; 3] = [&["hagedorn.kennt", "werkstatt.offen"], &["buch.nachts", "schloss.gewusst"], &["grabow.gefragt", "achenbach.gefragt", "schicht.frei"]];
    for m in marken.iter().take(n as usize - 1).copied().flatten() {
        s.story.state.flags.insert(String::from(*m));
    }
    if n > 2 {
        s.story.state.counters.insert(String::from("zeichen"), 2);
    }
    s.story.state.quests.insert(String::from("taschenuhr"), game::story::QuestProgress { state: game::story::QuestState::Done, order: 0, blocked: false });
    if let Some(b) = s.werkbank.as_mut() {
        b.kunde = b.kunde.max(1);
    }
    s.story.update();
    s.story.take_events();
}

/// a drawn picture and what it was drawn for
type Fach<K> = Option<(K, Rc<Surface>)>;

#[derive(Default)]
pub struct Zwischen {
    /// the notebook lies open
    pub notizbuch: bool,
    ver: u32,
    lupe: Fach<(u8, i32)>,
    seite: Fach<(i32, i32)>,
}

pub(crate) fn breite(ui: &mut Ui, s: &str, px: i32, font: u32) -> i32 {
    ui.text.set_font(font, px << 8);
    ui.text.width(s)
}

/// a text in lines no wider than w
pub(crate) fn umbruch(ui: &mut Ui, s: &str, px: i32, font: u32, w: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut z = String::new();
    for wort in s.split(' ') {
        let neu = if z.is_empty() { wort.to_string() } else { format!("{z} {wort}") };
        if !z.is_empty() && breite(ui, &neu, px, font) > w {
            out.push(core::mem::replace(&mut z, wort.to_string()));
        } else {
            z = neu;
        }
    }
    if !z.is_empty() {
        out.push(z);
    }
    out
}

/// a line whose top is at y
fn schreiben(ui: &mut Ui, x: i32, y: i32, s: &str, px: i32, font: u32, farbe: u32) {
    ui.draw_color(farbe);
    ui.draw_text(x, y + px, s, ((px as u32) << 16) | font);
}

/// what the picture shows as drawn text, for screen readers and scripts
fn vorlesen(ui: &mut Ui, r: [i32; 4], s: &str, gleich: bool) {
    let sem = ui.sem_rect(K_TEXT, 0, r, Some(s), 0);
    if gleich {
        sem.live(LIVE_POLITE);
    }
}

fn dunkel(ui: &mut Ui, w: i32, h: i32, k: f64) {
    if k > 0.0 {
        ui.draw_color(((clamp(k, 0.0, 1.0) * 255.0 + 0.5) as u32) << 24);
        ui.draw_rect(0, 0, w, h);
    }
}

/// a thing that is told about, not somebody who speaks: its lines stand without quotation marks
pub fn erzaehlt(sprecher: &str) -> bool {
    matches!(sprecher, "Das Kassenbuch" | "Die Turmuhr" | "Die Bretterwand" | "Die Kammer hinter der Nische")
}

impl Zwischen {
    /// a book lies open over the picture: the money and the aim make room for it
    pub fn liest(&self, s: &Spiel) -> bool {
        self.notizbuch || s.kapitel.is_some() && s.kassenbuch_seite().is_some()
    }

    /// once a frame, over the picture -> nothing else of the HUD is shown
    pub fn zeichnen(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel) -> bool {
        let Some(k) = &s.kapitel else { return false };
        let schwarz = k.schwarz();
        dunkel(ui, w, h, schwarz);
        let Some(f) = &k.film else {
            self.kapiteltitel(ui, w, h, s);
            self.lupe(ui, w, h, s);
            self.kassenbuch(ui, w, h, s);
            return schwarz > 0.35;
        };
        // ---- the bars
        let balken = (0.115 * h as f64 * k.balken() + 0.5) as i32;
        if balken > 0 {
            ui.draw_color(0xFF00_0000);
            ui.draw_rect(0, 0, w, balken);
            ui.draw_rect(0, h - balken, w, balken);
        }
        // ---- what is said and told: in the lower bar, large enough to read from the sofa
        let film = &k.daten.filme[f.nr];
        let px = (ui.dp(21)).max(h / 34);
        let zh = px * 5 / 4;
        let voll = (0.115 * h as f64 + 0.5) as i32;
        let b = film.tl.sample(f.takt);
        if f.aus.is_none() {
            for c in &b.texts {
                let zeilen = umbruch(ui, &t(&c.text.text), px, FONT_REG, w * 5 / 6);
                let name = c.speaker.as_ref().and_then(|n| k.daten.sprecher(&s.inhalt.dialoge, n)).map(t);
                let klein = px * 3 / 4;
                let hoch = zeilen.len() as i32 * zh + if name.is_some() { klein * 5 / 4 } else { 0 };
                let mut y = h - voll + (voll - hoch) / 2;
                vorlesen(ui, [w / 12, y, w * 5 / 6, hoch], &t(&c.text.text), true);
                if let Some(n) = name {
                    let x = (w - breite(ui, &n, klein, FONT_SEMI)) / 2;
                    text(ui, x, y + klein, &n, klein, false, 0xFFD9_B878);
                    y += klein * 5 / 4;
                }
                for z in &zeilen {
                    let x = (w - breite(ui, z, px, FONT_REG)) / 2;
                    text(ui, x, y + px, z, px, false, 0xFFF4_EFE4);
                    y += zh;
                }
            }
            // ---- how to pass it by: at the beginning, and while the key is held
            if f.takt < 300 || f.halten > 0 {
                let klein = ui.dp(13);
                let z = t("Leertaste halten: überspringen");
                let x = w - ui.dp(20) - breite(ui, &z, klein, FONT_REG);
                let y = ui.dp(14);
                text(ui, x, y + klein, &z, klein, false, 0xC0E8_E2D6);
                vorlesen(ui, [x, y, w - ui.dp(20) - x, klein * 5 / 4], &z, false);
                if f.halten > 0 {
                    ui.draw_color(0xFFD9_B878);
                    ui.draw_rect(x, y + klein * 3 / 2, (w - ui.dp(20) - x) * f.halten.min(HALTEN) as i32 / HALTEN as i32, ui.dp(2).max(1));
                }
            }
        }
        true
    }

    /// "Erstes Kapitel", its name, for some seconds
    fn kapiteltitel(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
        let Some((nr, bis)) = s.kapitel.as_ref().and_then(|k| k.titel) else { return };
        let Some(q) = KAPITEL.get(nr as usize) else { return };
        let name = s.story.journal().iter().find(|j| j.quest == *q).map(|j| t(&j.title.text)).unwrap_or_default();
        let rest = bis.saturating_sub(s.takt) as f64;
        let a = clamp((TITEL_TAKTE as f64 - rest) / 40.0, 0.0, 1.0).min(clamp(rest / 50.0, 0.0, 1.0));
        let deck = |c: u32, k: f64| (((a * k * 255.0) as u32) << 24) | c;
        let (gross, klein) = (ui.dp(40), ui.dp(17));
        let zahl = t(ZAHLEN[nr as usize]);
        let y = h / 5;
        let halb = breite(ui, &name, gross, FONT_REG).max(ui.dp(220)) / 2 + ui.dp(40);
        // (a soft band behind it: readable before a white wall)
        for i in 0..12 {
            let k = i as f64 / 11.0;
            let b = (halb as f64 * (1.0 + 0.5 * k)) as i32;
            ui.draw_color(deck(0x0010_1218, 0.055));
            ui.draw_rrect(w / 2 - b, y - ui.dp(24) - (k * ui.dp(14) as f64) as i32, 2 * b, klein + gross + ui.dp(68) + (2.0 * k * ui.dp(14) as f64) as i32, ui.dp(40));
        }
        let x = (w - breite(ui, &zahl, klein, FONT_REG)) / 2;
        schreiben(ui, x, y, &zahl, klein, FONT_REG, deck(0x00D9_B878, 1.0));
        let x = (w - breite(ui, &name, gross, FONT_REG)) / 2;
        schreiben(ui, x + ui.dp(1), y + klein * 3 / 2 + ui.dp(1), &name, gross, FONT_REG, deck(0, 0.6));
        schreiben(ui, x, y + klein * 3 / 2, &name, gross, FONT_REG, deck(0x00F6_F0E4, 1.0));
        vorlesen(ui, [w / 2 - halb, y, 2 * halb, klein * 3 / 2 + gross * 5 / 4], &format!("{zahl}: {name}"), true);
        ui.draw_color(deck(0x00D9_B878, 0.8));
        ui.draw_rect(w / 2 - ui.dp(36), y + klein * 3 / 2 + gross * 3 / 2, ui.dp(72), ui.dp(1).max(1));
    }

    /// the mark scratched into a part, large under the loupe
    fn lupe(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
        let Some(k) = &s.kapitel else { return };
        let Some((nr, bis)) = k.lupe else { return };
        let Some(z) = k.daten.zeichen.get(nr as usize) else { return };
        let kante = (h * 2 / 5).max(ui.dp(180));
        if self.lupe.as_ref().is_none_or(|l| l.0 != (nr, kante)) {
            self.ver += 1;
            let holz = matches!(z.teil.as_str(), "rueckwand" | "glasdeckel");
            self.lupe = Some(((nr, kante), glas(kante, &z.tag, holz)));
        }
        // (it comes up from below and goes the same way)
        let rest = bis.saturating_sub(s.takt) as f64;
        let a = clamp((LUPE_TAKTE as f64 - rest) / 24.0, 0.0, 1.0).min(clamp(rest / 24.0, 0.0, 1.0));
        let weg = ((1.0 - a * a * (3.0 - 2.0 * a)) * (kante + h / 6) as f64) as i32;
        let (x, y) = (w - kante - ui.dp(28), h / 6 - weg);
        if let Some((_, b)) = &self.lupe {
            ui.draw_image(b, self.ver, x, y, kante, kante);
        }
    }

    /// the double page of the cash book that lies open
    fn kassenbuch(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
        let Some(nr) = s.kassenbuch_seite() else { return };
        let Some(seite) = s.kapitel.as_ref().and_then(|k| k.daten.seiten.get(nr)) else { return };
        let bw = (w * 7 / 8).min(ui.dp(1080));
        let bh = (h - ui.dp(196)).min(bw * 11 / 20);
        let (x0, y0) = ((w - bw) / 2, ui.dp(14));
        if self.seite.as_ref().is_none_or(|l| l.0 != (bw, bh)) {
            self.ver += 1;
            self.seite = Some(((bw, bh), papier(bw, bh)));
        }
        if let Some((_, b)) = &self.seite {
            ui.draw_image(b, self.ver, x0, y0, bw, bh);
        }
        let halb = bw / 2;
        let rand = bw / 28;
        let px = ui.dp(16).min(bh / 26);
        // (the first page is empty but for whose book it is)
        if seite.zeilen.is_empty() {
            for (i, (z, g)) in [("Kassenbuch", 2), ("E. Haberland, Uhrmacher", 1), ("Hafnergasse, Gerbersheim", 1)].into_iter().enumerate() {
                let z = t(z);
                let p = px * g;
                let x = x0 + halb + (halb - breite(ui, &z, p, FONT_REG)) / 2;
                let y = y0 + bh / 3 + i as i32 * px * 5 / 2;
                schreiben(ui, x, y, &z, p, FONT_REG, TINTE);
                let b = breite(ui, &z, p, FONT_REG);
                vorlesen(ui, [x, y, b, p * 5 / 4], &z, false);
            }
            return;
        }
        let titel = t(&seite.monat);
        schreiben(ui, x0 + rand + px * 3, y0 + bh / 14, &titel, px * 5 / 4, FONT_SEMI, TINTE);
        let links = seite.zeilen.len().div_ceil(2);
        // (the lines of the paper: the first entry on the third, all as far apart, each on a line)
        let linie = |n: i32| y0 + (bh as f64 * (LINIEN_OBEN + n as f64 / LINIEN) + 0.5) as i32;
        let zeile = 17 / links.max(5) as i32;
        for (i, e) in seite.zeilen.iter().enumerate() {
            let (sp, r) = if i < links { (0, i) } else { (1, i - links) };
            let x = x0 + sp * halb + rand;
            let nr = 1 + r as i32 * zeile;
            let auf = |n: i32| linie(nr + n) - px * 7 / 6;
            let y = auf(0);
            schreiben(ui, x + px * 3 / 2, y, &e.tag, px, FONT_REG, BLASS);
            let betrag = if e.ein > 0 { geld(e.ein) } else if e.aus > 0 { format!("− {}", geld(e.aus)) } else { String::new() };
            let bb = breite(ui, &betrag, px, FONT_REG);
            schreiben(ui, x0 + (sp + 1) * halb - rand - bb, y, &betrag, px, FONT_REG, if e.aus > 0 { 0xFF8A_2C24 } else { TINTE });
            let tx = x + px * 4;
            let platz = halb - 2 * rand - px * 4 - if bb > 0 { bb + px } else { 0 };
            for (n, z) in umbruch(ui, &t(&e.text), px, FONT_REG, platz).iter().enumerate() {
                let ty = auf(n as i32);
                schreiben(ui, tx, ty, z, px, FONT_REG, TINTE);
                if e.strich {
                    let b = breite(ui, z, px, FONT_REG);
                    ui.draw_color(TINTE);
                    ui.draw_rect(tx, ty + px * 9 / 8, b, 1);
                    ui.draw_rect(tx + 1, ty + px * 9 / 8 + 2, b - 3, 1);
                }
            }
            let laut = if betrag.is_empty() { format!("{} {}", e.tag, t(&e.text)) } else { format!("{} {}, {betrag}", e.tag, t(&e.text)) };
            vorlesen(ui, [x, y, halb - 2 * rand, px * 5 / 4], &laut, false);
            // (the night's trips: the small tower at the margin)
            if e.nachts {
                turm(ui, x, y, px);
            }
        }
    }

    // ---- the notebook

    /// opens or closes it: on foot, when nothing else is going on
    pub fn umschalten(&mut self, s: Option<&Spiel>) {
        let geht = s.is_some_and(|s| s.kapitel.is_some() && !s.im_film() && s.gespraech.is_none() && !s.am_werk() && s.modus != Modus::ImPanzer);
        self.notizbuch = !self.notizbuch && geht;
    }

    /// a key while the game plays -> it was the notebook's
    pub fn taste(&mut self, code: u32, s: Option<&Spiel>) -> bool {
        if code == KC_N {
            self.umschalten(s);
            return true;
        }
        if !self.notizbuch {
            return false;
        }
        if [plat::KC_ESCAPE, plat::KC_E, plat::KC_ENTER, plat::KC_SPACE].contains(&code) {
            self.notizbuch = false;
        }
        true
    }

    /// the notebook: the chapter, what is to do, what one knows
    pub fn buch(&mut self, ui: &mut Ui, w: i32, h: i32, s: &Spiel) {
        if !self.notizbuch {
            return;
        }
        let edge = ui.dp(18);
        let (pw, ph) = (ui.dp(620).min(w - 4 * edge).max(1), (h - 6 * edge).max(1));
        let (x, y) = ((w - pw) / 2, (h - ph) / 2);
        ui.draw_color(0xF21C_2230);
        ui.draw_rrect(x - edge, y - edge, pw + 2 * edge, ph + 2 * edge, ui.dp(14));
        ui.next_rect_px(x, y, pw, ph);
        ui.scroll_begin(ID_ROLL, SC_V | BOX_V);
        ui.next_size(-1, 0);
        ui.box_begin(ID_BUCH, BOX_V, 8);
        ui.heading(1, TS_TITLE, &t("Notizbuch"));
        if let Some(n) = s.kapitel_nr() {
            let name = s.story.journal().iter().find(|j| j.quest == KAPITEL[n]).map(|j| t(&j.title.text)).unwrap_or_default();
            ui.text(TS_BODY_STRONG | TX_ACCENT, &format!("{}: {}", t(ZAHLEN[n]), name));
        }
        if let Some(z) = s.kapitel_ziel() {
            ui.text(TS_BODY | TX_WRAP, &t(&z));
        }
        if let Some((titel, schritt)) = s.auftrag().filter(|a| !KAPITEL.iter().any(|k| s.story.journal().iter().any(|j| j.quest == *k && j.title.text == a.0))) {
            ui.spacer(4);
            ui.text(TS_BODY_STRONG, &t(&titel));
            ui.text(TS_BODY | TX_WRAP, &t(&schritt));
        }
        let mut gruppe = String::new();
        for (g, z) in s.notizen() {
            if g != gruppe {
                ui.spacer(6);
                ui.heading(2, TS_SUBTITLE, &t(&g));
                gruppe = g;
            }
            ui.text(TS_BODY | TX_WRAP, &t(&z));
        }
        ui.spacer(8);
        if App2::knopf(ui, ID_ZU, &format!("{}  [N]", t("Zuklappen"))) {
            self.notizbuch = false;
        }
        ui.box_end();
        ui.scroll_end();
    }
}

const KC_N: u32 = plat::KC_A + 13;

// ---------------------------------------------------------------- the pictures

/// a picture of w x h from a colour (0 .. 1) and an opacity per pixel
fn malen(w: i32, h: i32, f: impl Fn(f64, f64) -> ([f64; 3], f64)) -> Rc<Surface> {
    let mut s = Surface::new(w, h, FMT_PARGB);
    let stride = s.stride as usize;
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (c, a) = f(x as f64 + 0.5, y as f64 + 0.5);
            if a <= 0.0 {
                continue;
            }
            let b = |v: f64| (clamp(v * a * 255.0, 0.0, a * 255.0) + 0.5) as u8;
            let p = y * stride + 4 * x;
            if let Some(q) = s.px.get_mut(p..p + 4) {
                q.copy_from_slice(&[b(c[2]), b(c[1]), b(c[0]), (a * 255.0 + 0.5) as u8]);
            }
        }
    }
    Rc::new(s)
}

/// a number of a place, 0 .. 1, the same in every run
fn korn(x: i32, y: i32) -> f64 {
    let mut z = (x as u32).wrapping_mul(0x9E37_79B9) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    z ^= z >> 15;
    z = z.wrapping_mul(0x2C1B_3C6D);
    z ^= z >> 12;
    (z & 0xFFFF) as f64 / 65535.0
}

/// korn, smooth between the places
fn wolke(x: f64, y: f64) -> f64 {
    let (i, j) = (anim::floor(x), anim::floor(y));
    let (u, v) = (x - i, y - j);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let k = |a: i32, b: i32| korn(i as i32 + a, j as i32 + b);
    (k(0, 0) * (1.0 - u) + k(1, 0) * u) * (1.0 - v) + (k(0, 1) * (1.0 - u) + k(1, 1) * u) * v
}

fn stufe(a: f64, b: f64, x: f64) -> f64 {
    let u = clamp((x - a) / (b - a), 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// the signs as a graver scratches them: strokes in a box 1 wide and 1 high (y down); None: no such sign
fn zug(c: char) -> Option<(&'static [&'static [[f64; 2]]], f64)> {
    Some(match c {
        '0' => (&[&[[0.45, 0.0], [0.12, 0.2], [0.08, 0.7], [0.4, 1.0], [0.75, 0.75], [0.78, 0.25], [0.45, 0.0]]], 0.85),
        '1' => (&[&[[0.05, 0.3], [0.4, 0.0], [0.38, 1.0]]], 0.55),
        '2' => (&[&[[0.08, 0.25], [0.3, 0.02], [0.65, 0.06], [0.72, 0.35], [0.05, 1.0], [0.8, 0.97]]], 0.85),
        '3' => (&[&[[0.1, 0.08], [0.55, 0.0], [0.7, 0.22], [0.36, 0.45], [0.74, 0.7], [0.5, 1.0], [0.06, 0.92]]], 0.85),
        '7' => (&[&[[0.05, 0.02], [0.75, 0.0], [0.3, 1.0]]], 0.8),
        '9' => (&[&[[0.7, 0.3], [0.4, 0.5], [0.1, 0.28], [0.35, 0.0], [0.7, 0.12], [0.66, 0.6], [0.45, 1.0]]], 0.85),
        'I' => (&[&[[0.2, 0.0], [0.17, 1.0]]], 0.38),
        'V' => (&[&[[0.05, 0.0], [0.38, 1.0], [0.72, 0.02]]], 0.78),
        'X' => (&[&[[0.05, 0.0], [0.7, 1.0]], &[[0.72, 0.03], [0.05, 0.98]]], 0.78),
        'E' => (&[&[[0.72, 0.02], [0.1, 0.0], [0.08, 1.0], [0.75, 0.97]], &[[0.09, 0.48], [0.6, 0.47]]], 0.85),
        'H' => (&[&[[0.1, 0.0], [0.08, 1.0]], &[[0.75, 0.02], [0.77, 1.0]], &[[0.09, 0.5], [0.76, 0.47]]], 0.95),
        '.' => (&[&[[0.12, 0.95], [0.16, 1.0]]], 0.3),
        ' ' => (&[], 0.42),
        _ => return None,
    })
}

/// a line of signs, its middle at (x, y), so high -> strokes
fn ritzen(out: &mut Vec<[f64; 4]>, zeile: &str, x: f64, y: f64, hoch: f64) {
    let b: f64 = zeile.chars().filter_map(zug).map(|z| (z.1 + 0.12) * 0.72).sum();
    let mut cx = x - 0.5 * b * hoch;
    for (n, c) in zeile.chars().enumerate() {
        let Some((striche, breit)) = zug(c) else { continue };
        // (by hand: no two stand quite alike)
        let schief = (korn(n as i32, c as i32) - 0.5) * 0.10;
        let p = |q: &[f64; 2]| [cx + (q[0] * 0.72 - schief * (q[1] - 0.5)) * hoch, y + (q[1] - 0.5 + schief * 0.5) * hoch];
        for s in striche {
            for w in s.windows(2) {
                let (a, e) = (p(&w[0]), p(&w[1]));
                out.push([a[0], a[1], e[0], e[1]]);
            }
        }
        cx += (breit + 0.12) * 0.72 * hoch;
    }
}

/// the loupe: its brass ring, in it the metal (or the wood) with "E. H.", the day and the small tower
fn glas(kante: i32, tag: &str, holz: bool) -> Rc<Surface> {
    let mut striche: Vec<[f64; 4]> = Vec::new();
    ritzen(&mut striche, "E. H.", 0.0, -0.40, 0.30);
    ritzen(&mut striche, tag, 0.0, -0.02, 0.22);
    let turm = [[-0.13, 0.62], [-0.13, 0.34], [0.0, 0.18], [0.13, 0.34], [0.13, 0.62], [-0.13, 0.62]];
    for w in turm.windows(2) {
        striche.push([w[0][0], w[0][1], w[1][0], w[1][1]]);
    }
    for i in 0..8 {
        let p = |k: i32| {
            let (s, c) = sincos(k as f64 * core::f64::consts::TAU / 8.0);
            [0.052 * c, 0.43 + 0.052 * s]
        };
        let (a, e) = (p(i), p(i + 1));
        striche.push([a[0], a[1], e[0], e[1]]);
    }
    let r = 0.5 * kante as f64;
    malen(kante, kante, |x, y| {
        let (u, v) = ((x - r) / r, (y - r) / r);
        let d = sqrt(u * u + v * v);
        if d > 1.0 {
            return ([0.0; 3], 0.0);
        }
        let rand = stufe(1.0, 1.0 - 2.5 / r, d);
        // (the ring: turned brass, lit from the upper left)
        if d > 0.90 {
            let q = (d - 0.95) / 0.05;
            let licht = 0.55 + 0.45 * clamp((-u - v) / d.max(1e-6) * 0.7 * q + 0.25 * (1.0 - q * q), -1.0, 1.0);
            let l = licht * (1.0 - 0.6 * stufe(0.75, 1.0, q.abs()));
            return ([0.80 * l, 0.62 * l, 0.30 * l], rand);
        }
        // what lies under the glass
        let (hell, dunkel_, zieht) = if holz { ([0.52, 0.36, 0.21], [0.36, 0.23, 0.13], 0.55) } else { ([0.78, 0.64, 0.36], [0.60, 0.47, 0.25], 0.35) };
        let maser = if holz { wolke(u * 3.0 + 9.0, v * 34.0 + 3.0 * wolke(u * 2.0, v * 2.0)) } else { 0.6 * wolke(u * 4.0 + 3.0, v * 150.0) + 0.4 * wolke(u * 9.0, v * 60.0 + 7.0) };
        let mut c = [0, 1, 2].map(|i| hell[i] + (dunkel_[i] - hell[i]) * (maser * zieht + 0.3 * wolke(u * 2.0 + 5.0, v * 2.0)));
        // the scratches: a bright bottom, a dark edge on the side of the light
        let mut nah = f64::INFINITY;
        let mut seite = 0.0;
        for s in &striche {
            let (ax, ay, bx, by) = (s[0], s[1], s[2], s[3]);
            let (rx, ry) = (bx - ax, by - ay);
            let k = clamp(((u - ax) * rx + (v - ay) * ry) / (rx * rx + ry * ry).max(1e-9), 0.0, 1.0);
            let (qx, qy) = (u - ax - k * rx, v - ay - k * ry);
            let e = sqrt(qx * qx + qy * qy);
            if e < nah {
                (nah, seite) = (e, qx + qy);
            }
        }
        let breit = 0.012 + 0.006 * wolke(u * 25.0, v * 25.0);
        let rille = stufe(breit + 0.008, breit - 0.004, nah);
        let grat = stufe(0.05, breit, nah) * (1.0 - rille) * clamp(seite * 60.0, -1.0, 1.0);
        for (i, x) in c.iter_mut().enumerate() {
            let boden = if holz { [0.80, 0.64, 0.44][i] } else { [0.98, 0.90, 0.68][i] };
            *x = *x * (1.0 + 0.30 * grat) * (1.0 - rille) + boden * rille * if seite < 0.0 { 0.62 } else { 1.0 };
        }
        // the glass: darker at its rim, a window's reflection
        let glanz = 0.16 * stufe(0.30, 0.0, ((u + 0.42) * 0.8 + (v + 0.48) * 0.6).abs()) * stufe(0.88, 0.60, d) * stufe(-0.1, -0.5, v);
        let l = 1.0 - 0.55 * stufe(0.62, 0.90, d);
        (c.map(|x| x * l + glanz), 1.0)
    })
}

/// a double page: old paper with blue lines and the red ones of the money's columns, the fold, the leather around it
fn papier(w: i32, h: i32) -> Rc<Surface> {
    let (fw, fh) = (w as f64, h as f64);
    let leder = fh * 0.022;
    malen(w, h, |x, y| {
        let innen = x.min(fw - x).min(y).min(fh - y);
        if innen < leder {
            let n = 0.75 + 0.35 * wolke(x * 0.35, y * 0.35);
            let l = n * (0.55 + 0.45 * stufe(0.0, 0.35 * leder, innen)) * (1.0 - 0.35 * stufe(0.7 * leder, leder, innen));
            return ([0.30 * l, 0.17 * l, 0.10 * l], stufe(0.0, 1.5, innen));
        }
        let fleck = wolke(x / 90.0, y / 90.0) * 0.6 + wolke(x / 23.0, y / 23.0) * 0.25 + korn(x as i32, y as i32) * 0.15;
        let mut c = [0.925 - 0.07 * fleck, 0.875 - 0.09 * fleck, 0.755 - 0.13 * fleck];
        // (browner towards its edges, dark into the fold)
        let saum = stufe(0.12 * fh, leder, innen);
        let falz = (x - 0.5 * fw).abs() / fw;
        let l = (1.0 - 0.12 * saum) * (1.0 - 0.42 * stufe(0.055, 0.0, falz) * stufe(0.055, 0.0, falz)) * if falz * fw < 0.8 { 0.45 } else { 1.0 };
        // the ruling
        let zeile = fh / LINIEN;
        let r = (y - LINIEN_OBEN * fh) / zeile;
        let linie = r > -0.02 && y < fh * 0.955 && (r - anim::floor(r + 0.5)).abs() * zeile < 0.6;
        if linie {
            c = [c[0] * 0.86, c[1] * 0.90, c[2] * 0.98];
        }
        let halb = 0.5 * fw;
        let hx = if x < halb { x } else { x - halb };
        if [0.105, 0.775, 0.785].iter().any(|k| (hx - k * halb).abs() < 0.6) && y > 0.05 * fh && y < 0.955 * fh {
            c = [c[0] * 0.93, c[1] * 0.70, c[2] * 0.66];
        }
        (c.map(|v| v * l), 1.0)
    })
}

/// the ruling: so many lines a page's height, the first one so far down
const LINIEN: f64 = 24.0;
const LINIEN_OBEN: f64 = 0.155;

/// the small tower at the margin
fn turm(ui: &mut Ui, x: i32, y: i32, px: i32) {
    let (b, o, m, u) = (px * 5 / 8, y + px / 8, y + px / 2, y + px * 9 / 8);
    ui.draw_color(TINTE);
    for (x0, y0, x1, y1) in [(x, u, x, m), (x, m, x + b / 2, o), (x + b / 2, o, x + b, m), (x + b, m, x + b, u), (x + b, u, x, u)] {
        let f = |v: i32| (v << 8) + 128;
        ui.draw_line(f(x0), f(y0), f(x1), f(y1), 320);
    }
    ui.draw_rect(x + b / 2 - 1, m + px / 8, 2, 2);
}

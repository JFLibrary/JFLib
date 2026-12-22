// t_kapitel -- (wave 5, the story) the group kapitel: the six chapters of game2_core (kapitel.rs) played to the end
//
//   inhalt      every text file against the items, quests, timelines and places there are; every speaker's lines in the catalogue is
//               the business of the group menu
//   durchlauf   the whole story in the replica of the market by a player's inputs (who is talked to is walked up to and looked at),
//               with the errands' and the tram's flags set where a player would earn them and the castle's places put up beside the
//               market: from the arrival to the end; a save in every chapter, loaded into a new game, ends the same way
//   wirr        many players who do what comes to their mind (seeded): every one of them reaches the end, nobody can get stuck
//   alt         saves from before the story: they go on in the right chapter
//   (and in the whole baked town, with its people, traffic and tram: t_kapitel_stadt.rs)
//
// summen() is its line of `game2 --sums`.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game::story::QuestState;
use game2_core::ablauf::{self, Handwerker, Schritt, Spieler, Summe};
use game2_core::erzaehlung::{Erzaehlung, KAPITEL};
use game2_core::kapitel::Gastphase;
use game2_core::orte::Ort;
use game2_core::reparatur::Laden;
use game2_core::spiel::{Anzeige, Eingabe, Modus, Spiel};
use game2_core::{speicher, welt};
use physics::Vec3;

use crate::t_spiel::nachbau_spiel;
use crate::{out, Ctx};

/// the castle's places for the tests, beside the replica of the market (nothing of it is built yet)
fn mit_schloss(d: &mut Erzaehlung) {
    for (n, x, z) in [("schloss_tor", -215.0, 0.0), ("schloss_hof", -212.0, 3.0), ("turm_uhr", -209.0, 0.0), ("turm_wand", -205.0, 0.0), ("turm_werkstatt", -200.0, 0.0)] {
        d.setze_ort(n, Ort { ort: Vec3::new(x, -0.15, z), gier: 0.0 });
    }
}

/// a game of the story in the replica: one ground under everything, the bench, the chapters
pub fn spiel(schloss: bool) -> Result<Spiel, String> {
    let mut s = nachbau_spiel()?;
    welt::gelaende_boden(&mut s.sim, &s.orte.gelaende.clone(), -0.2);
    s.einrichten(Arc::new(game2_core::geraete::Daten::eingebaut()?));
    let mut d = Erzaehlung::eingebaut(&s.orte.gelaende)?;
    if schloss {
        mit_schloss(&mut d);
    }
    s.erzaehlen(Arc::new(d));
    Ok(s)
}

/// seeded chance
struct Wurf(u64);

impl Wurf {
    fn n(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n.max(1) as u64) as usize
    }
}

/// a player of the story: what he does turned into inputs, tick by tick
pub struct Held<'a> {
    pub s: Spiel,
    sum: Summe,
    pub fehler: Vec<String>,
    /// what every speaker said, in the order it was heard
    pub gehoert: Vec<String>,
    /// called each tick
    pub dabei: Option<&'a mut dyn FnMut(&Spiel)>,
    /// (the baked town) every way is walked; else the figure is put before whom it talks to
    pub geht: bool,
    /// (the baked town) the world around the figure, before each tick
    pub boden: Option<alloc::boxed::Box<dyn FnMut(&mut Spiel) + 'a>>,
    /// (kapitel_text.rs) the play written down, by a player who asks everything there is to ask
    pub buch: Option<Buch>,
}

impl<'a> Held<'a> {
    pub fn neu(s: Spiel) -> Held<'a> {
        Held { s, sum: Summe::default(), fehler: Vec::new(), gehoert: Vec::new(), dabei: None, geht: false, boden: None, buch: None }
    }

    /// the game and what went wrong; whatever watched it is let go
    pub fn ab(self) -> (Spiel, Vec<String>) {
        (self.s, self.fehler)
    }

    pub fn tick(&mut self, e: &Eingabe) {
        if let Some(b) = self.boden.as_mut() {
            b(&mut self.s);
        }
        self.s.tick(e);
        if self.s.takt % 60 == 0 {
            self.sum.spiel(&self.s);
        }
        if let Some(f) = self.dabei.as_mut() {
            f(&self.s);
        }
        if let Some(b) = self.buch.as_mut() {
            b.sehen(&self.s);
        }
    }

    pub fn warte(&mut self, n: u32) {
        for _ in 0..n {
            self.tick(&Eingabe::default());
        }
    }

    pub fn fehlt(&mut self, was: String) {
        if self.fehler.len() < 6 {
            let p = self.s.ort();
            self.fehler.push(format!("Takt {}, bei ({:.1}, {:.1}), {:?}: {was}", self.s.takt, p.x, p.z, self.s.kapitel_ziel()));
        }
    }

    pub fn flag(&self, f: &str) -> bool {
        self.s.story.state.flags.contains(f)
    }

    pub fn setze(&mut self, f: &str) {
        self.s.story.state.flags.insert(String::from(f));
        self.s.story.update();
    }

    pub fn schritte(&mut self, v: Vec<Schritt>) {
        let mut p = Spieler::neu(v);
        let ende = self.s.takt + 10 * 3600;
        while !p.fertig() && self.s.takt < ende {
            let e = p.eingabe(&self.s);
            self.tick(&e);
        }
        if let Some(f) = p.fehler {
            self.fehlt(f);
        }
    }

    /// a cutscene: watched, or skipped with the key held
    pub fn film(&mut self, ueber: bool) {
        let mut n = 0;
        while self.s.im_film() {
            self.tick(&Eingabe { bremse: ueber, ..Eingabe::default() });
            n += 1;
            if n > 10_000 {
                self.fehlt(String::from("die Zwischensequenz endet nicht"));
                return;
            }
        }
        self.warte(2);
    }

    /// somebody's place: the point, the way it looks
    pub fn wo(&self, name: &str) -> Option<(Vec3, f64)> {
        if let Some(p) = self.s.leute.iter().find(|p| p.name == name) {
            return Some((p.ort, p.gier));
        }
        let k = self.s.kapitel.as_ref()?;
        if name == "kunde" {
            return k.gast.filter(|g| g.phase == Gastphase::Steht).map(|g| (g.ort, g.gier));
        }
        if let Some(i) = k.daten.leute.iter().position(|m| m.name == name) {
            return k.leute[i].stelle.map(|_| (k.leute[i].ort, k.leute[i].grund));
        }
        let x = k.daten.dinge.iter().find(|x| x.name == name)?;
        if x.wenn.as_ref().is_some_and(|c| !c.eval(&self.s.story)) {
            return None;
        }
        k.daten.ort(&x.ort).map(|o| (o.ort, o.gier))
    }

    /// on foot along the people's ways to a point (out of the workshop first), round whoever stands in the way
    pub fn hin(&mut self, ziel: Vec3) {
        let w = self.s.orte.werkstatt.clone();
        if w.im_raum(self.s.ort()) {
            let raus = [[4.6, 0.25, -3.4], [4.15, 0.25, -1.6], [4.15, 0.15, 1.6]];
            self.schritte(raus.iter().map(|p| Schritt::Gehe { ziel: w.welt(Vec3::new(p[0], p[1], p[2])), laufen: false, nah: 0.2 }).collect());
        }
        let punkte = self.route(ziel);
        let (mut i, mut fest, mut seite, mut zuletzt) = (0, 0u32, 1.0, self.s.ort());
        // (how long one goes aside, in ticks: each time longer, a wagon that waits is five metres long)
        let (mut breit, mut frei_seit) = (50, 0u32);
        let ende = self.s.takt + 8 * 3600;
        while i < punkte.len() {
            let p = self.s.ort();
            let d = Vec3::new(punkte[i].x - p.x, 0.0, punkte[i].z - p.z);
            let l = physics::math::sqrt(d.x * d.x + d.z * d.z);
            if l < if i + 1 == punkte.len() { 0.25 } else { 0.7 } {
                i += 1;
                continue;
            }
            let soll = physics::math::atan2(-d.x, -d.z);
            let mut e = Eingabe { vor: if l < 0.6 { 0.4 } else { 1.0 }, blick_x: -game::camera::wrap_angle(soll - self.s.kamera.yaw), ..Eingabe::default() };
            // (a second without getting on: round it, now on this side, now on that)
            if fest > 60 {
                (e.seite, e.vor) = (seite, 0.2);
                if fest > 60 + breit {
                    (fest, seite, breit) = (0, -seite, (breit * 2).min(500));
                }
            }
            self.tick(&e);
            let q = self.s.ort();
            let ging = physics::math::sqrt((q.x - zuletzt.x) * (q.x - zuletzt.x) + (q.z - zuletzt.z) * (q.z - zuletzt.z));
            fest = if ging < 0.008 || fest > 60 { fest + 1 } else { 0 };
            zuletzt = q;
            frei_seit = if fest == 0 { frei_seit + 1 } else { 0 };
            if frei_seit > 240 {
                breit = 50;
            }
            if self.s.takt > ende {
                let wer = self.s.leben.as_ref().and_then(|l| l.sammlung.hindernisse.iter().map(|h| ((h.ort.x - q.x).abs() + (h.ort.z - q.z).abs(), h)).min_by(|a, b| a.0.total_cmp(&b.0)));
                let wer = wer.map_or_else(String::new, |(d, h)| format!(", {d:.1} m vor {:?} {} ({:.1} × {:.1})", h.art, h.nr, h.halb[0] * 2.0, h.halb[1] * 2.0));
                self.fehlt(format!("kommt nicht nach ({:.1}, {:.1}){wer}", ziel.x, ziel.z));
                return;
            }
        }
    }

    /// the points of a way over the people's net from the figure to a place (the last one the place itself)
    fn route(&self, ziel: Vec3) -> Vec<Vec3> {
        let mut v = Vec::new();
        let da = self.s.ort();
        let (dx, dz) = (da.x - ziel.x, da.z - ziel.z);
        if let Some(l) = self.s.leben.as_ref().filter(|_| dx * dx + dz * dz > 64.0) {
            let n = &l.passanten.netz;
            let bei = |p: Vec3| {
                let mut best = (0u16, 0.0, f64::INFINITY);
                for (i, k) in n.kanten.iter().enumerate() {
                    let (s, d, _, _) = n.naechste(i as u16, p, k.von, u32::MAX / 4);
                    if d < best.2 {
                        best = (i as u16, s, d);
                    }
                }
                (best.0, best.1)
            };
            let (a, b) = (bei(da), bei(ziel));
            let weg = n.weg(a, b, &mut Default::default()).unwrap_or_default();
            let letzter = weg.len().max(1) - 1;
            for (i, w) in weg.iter().enumerate() {
                let lang = n.kanten[w.kante as usize].laenge;
                let von = if i == 0 { a.1 } else if w.vor { 0.0 } else { lang };
                let bis = if i == letzter { b.1 } else if w.vor { lang } else { 0.0 };
                let m = 1 + ((bis - von).abs() / 1.5) as usize;
                v.extend((0..=m).map(|k| n.lage(w.kante, von + (bis - von) * k as f64 / m as f64).ort));
            }
        }
        v.push(ziel);
        v
    }

    /// up to somebody (over long ways put there: 4 m before him), a look at him, "use"
    pub fn ansprechen(&mut self, name: &str) -> bool {
        let Some((ort, gier)) = self.wo(name) else { return false };
        let (sn, cs) = physics::math::sincos(gier);
        let vor = Vec3::new(-sn, 0.0, -cs);
        let da = self.s.ort();
        let (dx, dz) = (da.x - ort.x, da.z - ort.z);
        if self.geht && name == "kunde" {
            self.in_die_werkstatt();
        } else if self.geht {
            self.hin(ort + vor * 1.6);
        } else if dx * dx + dz * dz > 36.0 {
            let p = ort + vor * 4.0;
            self.s.figur = physics::CharacterState::new(Vec3::new(p.x, p.y + 0.02, p.z));
            self.s.kamera_setzen();
            self.warte(20);
        }
        // (the customer looks at the counter: one stands beside him, towards the door)
        let seite = self.s.orte.werkstatt.drehung().rotate(Vec3::new(1.3, 0.0, 0.0));
        let steht = if name == "kunde" { ort + seite } else { ort + vor * 1.25 };
        self.schritte(alloc::vec![Schritt::Gehe { ziel: steht, laufen: false, nah: 0.25 }, Schritt::Schaue(ort + Vec3::new(0.0, 1.4, 0.0)), Schritt::Warte(3), Schritt::Schaue(ort + Vec3::new(0.0, 1.4, 0.0)), Schritt::Warte(2)]);
        if self.s.hinweis.is_none() {
            self.fehlt(format!("kein Hinweis vor {name}"));
            return false;
        }
        self.tick(&Eingabe { benutzen: true, ..Eingabe::default() });
        if self.s.gespraech.is_none() {
            self.fehlt(format!("{name} redet nicht"));
            return false;
        }
        true
    }

    /// the dialog that runs, to its end; `wahl` picks among the answers
    pub fn gespraech(&mut self, wahl: &mut dyn FnMut(&[String]) -> usize) {
        let mut n = 0;
        while let Some(g) = self.s.gespraech.as_ref() {
            let e = match &g.anzeige {
                Anzeige::Zeile { sprecher, text } => {
                    self.gehoert.push(format!("{sprecher}: {text}"));
                    if let Some(b) = self.buch.as_mut() {
                        b.zeile(sprecher, text);
                    }
                    Eingabe { weiter: true, ..Eingabe::default() }
                }
                Anzeige::Wahl(a) => {
                    let i = wahl(a).min(a.len().max(1) - 1);
                    if let Some(b) = self.buch.as_mut() {
                        b.antwort(a, i);
                    }
                    Eingabe { antwort: Some(i as u8), ..Eingabe::default() }
                }
            };
            self.tick(&e);
            n += 1;
            if n > 600 {
                self.fehlt(String::from("das Gespräch endet nicht"));
                self.s.gespraech = None;
                return;
            }
        }
    }

    /// a talk in which every answer that begins with one of these is given in turn, then the last one
    pub fn reden(&mut self, name: &str, worte: &[&str]) {
        if !self.ansprechen(name) {
            self.fehlt(format!("{name} ist nicht da"));
            return;
        }
        let mut i = 0;
        let mut offen: Vec<String> = Vec::new();
        if let Some(b) = self.buch.as_mut() {
            b.wer = sprecher(&self.s, name);
        }
        let mut gefragt: Option<Vec<String>> = self.buch.as_ref().map(|b| b.gesagt.clone());
        self.gespraech(&mut |a| {
            // (who writes it down asks first what nobody has asked yet)
            if let Some(g) = gefragt.as_mut() {
                let neu = a[..a.len() - 1].iter().position(|t| !g.contains(t) && !worte.iter().any(|w| t.starts_with(w)));
                if let Some(k) = neu.or_else(|| worte.iter().find_map(|w| a.iter().position(|t| !g.contains(t) && t.starts_with(w)))) {
                    g.push(a[k].clone());
                    return k;
                }
            }
            if let Some(k) = worte.get(i).and_then(|w| a.iter().position(|t| t.starts_with(w))) {
                i += 1;
                return k;
            }
            offen = a.to_vec();
            a.len() - 1
        });
        if self.buch.is_some() {
            // (a talk may begin a cutscene)
            self.warte(3);
            self.film(false);
        } else if i < worte.len() {
            self.fehlt(format!("{name}: die Antwort „{}“ kam nicht, zuletzt {offen:?}", worte[i]));
        }
    }

    /// into the workshop: the key in the lock if need be, then before the counter
    pub fn in_die_werkstatt(&mut self) {
        let w = self.s.orte.werkstatt.clone();
        if w.im_raum(self.s.ort()) {
            return;
        }
        let vor = w.welt(Vec3::new(4.15, 0.0, 1.6));
        if self.geht {
            self.hin(vor);
        } else {
            self.s.figur = physics::CharacterState::new(vor + Vec3::new(0.0, 0.02, 0.0));
            self.s.kamera_setzen();
        }
        self.warte(10);
        if !self.s.tuer.offen {
            let hinweis = if self.s.tuer.aufgeschlossen { "Tür öffnen" } else { "Werkstatt aufschließen" };
            self.schritte(alloc::vec![Schritt::Schaue(w.welt(Vec3::new(4.15, 1.3, 0.0))), Schritt::Warte(3), Schritt::Benutze(hinweis), Schritt::Warte(60)]);
        }
        self.schritte(alloc::vec![Schritt::Gehe { ziel: w.welt(Vec3::new(4.15, 0.25, -1.6)), laufen: false, nah: 0.2 }, Schritt::Gehe { ziel: w.welt(Vec3::new(4.6, 0.25, -3.4)), laufen: false, nah: 0.2 }]);
    }

    /// the device on the bench mended by hand
    pub fn reparieren(&mut self) {
        self.s.benutzen("werkbank");
        let mut n = 0;
        loop {
            let Some(b) = self.s.werkbank.as_ref().filter(|b| b.an) else {
                self.fehlt(String::from("sitzt nicht an der Werkbank"));
                return;
            };
            if b.lauf.is_some() && b.arbeit.as_ref().is_some_and(|a| a.fertig) {
                break;
            }
            let bank = Handwerker { zeiger: false, erst_falsch: false }.eingabe(b);
            self.tick(&Eingabe { bank, ..Eingabe::default() });
            n += 1;
            if n > 5 * 3600 {
                self.fehlt(String::from("nicht repariert"));
                return;
            }
        }
        self.schritte(alloc::vec![Schritt::Aufstehen]);
    }

    /// the next customer: his letter, the repair, his visit with this talk
    pub fn kunde(&mut self, worte: &[&str]) {
        self.in_die_werkstatt();
        let mut n = 0;
        while self.s.werkbank.as_ref().is_some_and(|b| b.laden != Laden::Theke) && n < 4 * 3600 {
            self.tick(&Eingabe::default());
            n += 1;
        }
        self.s.benutzen("theke");
        self.gespraech(&mut |_| 0);
        self.warte(5);
        self.reparieren();
        self.besuch(worte);
    }

    /// wait for the customer in person and serve him
    pub fn besuch(&mut self, worte: &[&str]) {
        self.in_die_werkstatt();
        let mut n = 0;
        while self.wo("kunde").is_none() {
            self.tick(&Eingabe::default());
            n += 1;
            if n > 4 * 3600 {
                let g = self.s.kapitel.as_ref().and_then(|k| k.gast);
                self.fehlt(format!("der Kunde kommt nicht: {g:?}, {:?}", self.s.werkbank.as_ref().map(|b| b.laden)));
                return;
            }
        }
        self.reden("kunde", worte);
        n = 0;
        while self.s.kapitel.as_ref().is_some_and(|k| k.gast.is_some()) || self.s.werkbank.as_ref().is_some_and(|b| !matches!(b.laden, Laden::Wartet(_) | Laden::Theke)) {
            self.tick(&Eingabe::default());
            n += 1;
            if n > 4 * 3600 {
                let g = self.s.kapitel.as_ref().and_then(|k| k.gast);
                self.fehlt(format!("der Kunde geht nicht: {g:?}"));
                return;
            }
        }
    }

    pub fn kapitel(&self) -> usize {
        (0..KAPITEL.len()).filter(|i| self.s.story.quest_state(KAPITEL[*i]) == QuestState::Done).count()
    }
}

/// a speaker's name as the window shows it
fn sprecher(s: &Spiel, id: &str) -> String {
    String::from(s.kapitel.as_ref().and_then(|k| k.daten.sprecher(&s.inhalt.dialoge, id)).unwrap_or(id))
}

/// the story as it is played, written down to be read (Markdown)
#[derive(Default)]
pub struct Buch {
    pub text: String,
    /// the answers given so far
    pub gesagt: Vec<String>,
    /// every line of a talk that was heard, with its speaker
    pub gehoert: Vec<String>,
    kapitel: usize,
    ziel: String,
    film: Option<usize>,
    redet: String,
    /// whom the player talks to (a talk may begin with what the player says)
    wer: String,
    war_im_gespraech: bool,
    /// where the talk of the moment begins in `text`, and whether anything new was said in it (else it is not written down)
    anfang: usize,
    neues: bool,
}

impl Buch {
    /// what the window would show beside the talks: a new chapter, the aim, a cutscene's lines
    fn sehen(&mut self, s: &Spiel) {
        let Some(k) = s.kapitel.as_ref() else { return };
        // (what changes in the middle of a talk comes after it)
        if s.gespraech.is_some() {
            self.war_im_gespraech = true;
            return;
        }
        if core::mem::take(&mut self.war_im_gespraech) {
            self.redet.clear();
            if !self.neues {
                self.text.truncate(self.anfang);
            }
        }
        if let Some(n) = s.kapitel_nr().filter(|n| n + 1 != self.kapitel) {
            self.kapitel = n + 1;
            let name = s.story.quests.iter().find(|q| q.id == KAPITEL[n]).map_or(String::new(), |q| q.title.text.clone());
            self.text.push_str(&format!("\n## Kapitel {}: {name}\n", n + 1));
        }
        let film = k.film.as_ref().map(|f| f.nr);
        if film != self.film {
            self.film = film;
            if let Some(f) = film.map(|n| &k.daten.filme[n]) {
                self.text.push_str(&format!("\n### Zwischensequenz „{}“\n\n", f.name));
                for c in &f.tl.texts {
                    self.text.push_str(&match &c.speaker {
                        Some(n) => format!("> **{}:** {}  \n", sprecher(s, n), c.text.text),
                        None => format!("> {}  \n", c.text.text),
                    });
                }
            }
        }
        if let Some(z) = s.kapitel_ziel().filter(|z| *z != self.ziel) {
            self.text.push_str(&format!("\n*Ziel: {z}*\n"));
            self.ziel = z;
        }
    }

    fn zeile(&mut self, sprecher: &str, text: &str) {
        if self.redet != sprecher {
            if self.redet.is_empty() {
                self.kopf(sprecher);
            }
            self.redet = String::from(sprecher);
            self.text.push_str(&format!("\n**{sprecher}:**  \n"));
        }
        self.text.push_str(&format!("{text}  \n"));
        if !self.gehoert.iter().any(|t| t == text) {
            self.neues = true;
            self.gehoert.push(String::from(text));
        }
    }

    fn kopf(&mut self, wer: &str) {
        (self.anfang, self.neues) = (self.text.len(), false);
        self.text.push_str(&format!("\n### {wer}\n"));
    }

    fn antwort(&mut self, a: &[String], i: usize) {
        let Some(t) = a.get(i) else { return };
        if self.redet.is_empty() {
            let wer = core::mem::take(&mut self.wer);
            self.kopf(&wer);
        }
        self.text.push_str(&format!("\n– *{t}*\n"));
        self.gesagt.push(t.clone());
        self.redet = String::from("-");
    }
}

/// the story from the end of chapter `ab` on (0: from the beginning), one straight way through it; `marke` after each chapter
pub fn weiter(h: &mut Held<'_>, ab: usize, marke: &mut dyn FnMut(usize, &mut Held<'_>)) {
    if ab < 1 {
        h.film(true);
        if !h.flag("markt.da") {
            let p = h.s.kapitel.as_ref().and_then(|k| k.daten.ort("markt")).map_or(Vec3::ZERO, |o| o.ort);
            h.s.figur = physics::CharacterState::new(p + Vec3::new(0.0, 0.02, 0.0));
            h.s.kamera_setzen();
            h.warte(30);
        }
        h.reden("lindner", &[]);
        h.reden("hagedorn", &["Wo ist mein", "So viel Geld"]);
        h.in_die_werkstatt();
        h.reden("lindner", &["Was ist es", "Geben Sie her"]);
        h.in_die_werkstatt();
        h.reparieren();
        h.reden("lindner", &["Hier ist Ihre Uhr"]);
        h.warte(30);
        marke(1, h);
    }
    if ab < 2 {
        h.kunde(&["Hat er gesagt", "Ihre Uhr"]);
        h.kunde(&["Für die Uhr im", "Ihre Spieluhr"]);
        h.in_die_werkstatt();
        h.s.benutzen("kassenbuch");
        let mut n = 0;
        h.gespraech(&mut |a| {
            n += 1;
            if n <= 3 { 0 } else { a.len() - 1 }
        });
        h.reden("lindner", &["Was bedeutet", "Im Kassenbuch"]);
        h.reden("hagedorn", &["Im Kassenbuch"]);
        h.in_die_werkstatt();
        h.s.benutzen("kassenbuch");
        h.gespraech(&mut |a| a.iter().position(|t| t.starts_with("Wer oder was") || t == "Hohenkalm.").unwrap_or(a.len() - 1));
        h.warte(5);
        marke(2, h);
    }
    if ab < 3 {
        h.reden("grabow", &[]);
        h.setze("fahrt.erlenried");
        h.reden("grabow", &["Was hat", "Zweiundzwanzig", "Wohin"]);
        h.setze("fahrt.lindenhof");
        h.reden("achenbach", &["Was hat", "Was war", "Wohin"]);
        h.warte(5);
        marke(3, h);
    }
    if ab < 4 {
        h.reden("brandes", &["Fährt sie", "Ich mache es"]);
        h.setze("schicht.schloss");
        h.reden("thiele", &["Haben Sie meinen", "Ich bin Uhrmacher", "Was ist das", "Ich sehe mir"]);
        h.reden("turmuhr", &["Die Gewichte", "Das Pendel", "In die Hemmung", "Den Keil"]);
        h.warte(5);
        marke(4, h);
    }
    if ab < 5 {
        h.reden("thiele", &[]);
        h.reden("wand", &["Rufen", "Zurückklopfen", "Hagedorn", "Ihr Großneffe"]);
        h.warte(2);
        h.film(false);
        h.reden("onkel", &["Warum", "Was ist das", "Sie haben die", "Was kann ich"]);
        h.reden("wendt", &["Es ist sehr viel"]);
        h.reden("sommer", &["Eine Handbreit"]);
        h.reden("liesel", &["Darf ich"]);
        h.reden("pfeiffer", &["Wie breit"]);
        h.reden("wirt", &["Etwas, das"]);
        h.reden("achenbach", &["In guten"]);
        h.reden("hagedorn", &["Springer nach f6. Von"]);
        h.reden("onkel", &[]);
        h.warte(5);
        marke(5, h);
    }
    if ab < 6 {
        h.reden("lindner", &["Heute Nacht"]);
        h.warte(2);
        h.film(false);
        h.reden("nische", &["Zuerst", "Die Welle", "Die Räder", "Die Glocken", "Die Figuren", "Aufziehen"]);
        h.warte(5);
        h.reden("rat", &["Lassen Sie", "Es ist die Uhr", "Er steht"]);
        h.warte(5);
        h.reden("onkel", &["Es ist eine"]);
        h.warte(2);
        h.film(false);
        h.warte(30);
        marke(6, h);
    }
}

fn inhalt(c: &mut Ctx) {
    let e = game2_core::gelaende::Gelaende::eingebaut().and_then(|g| Erzaehlung::eingebaut(&Arc::new(g)));
    match (game2_core::inhalt::Inhalt::eingebaut(), e) {
        (Ok(i), Ok(e)) => {
            let mut p = i.probleme();
            p.extend(e.probleme(&i.anfang(), &i.dialoge));
            // (at the workshop's counter `rat` is the usher: the mayor must not speak under his name)
            for (id, name) in [("rat", "Bürgermeister Overbeck"), ("wendt", "Frau Wendt"), ("liesel", "Liesel"), ("onkel", "Emil Haberland"), ("held", "Sie")] {
                let da = e.sprecher(&i.dialoge, id);
                if da != Some(name) {
                    p.push(format!("in a cutscene {id} is called {da:?}, not {name}"));
                }
            }
            c.check(p.is_empty(), || format!("die Texte der Kapitel: {}", p.join("\n    ")));
            // every mark's part is one that comes out in that customer's repair
            if let Ok(d) = game2_core::geraete::Daten::eingebaut() {
                for z in &e.zeichen {
                    let k = d.kunden.iter().find(|k| k.id == z.kunde);
                    let da = k.is_some_and(|k| d.geraete[k.geraet as usize].teile.iter().any(|t| t.id == z.teil));
                    c.check(da, || format!("das Zeichen in {}: kein Teil {}", z.kunde, z.teil));
                }
            }
            let worte: usize = i.dialoge.iter().skip(3).map(|(_, d)| d.texts().iter().map(|t| t.text.split(' ').count()).sum::<usize>()).sum();
            c.note(&format!("{} Gespräche, {} Wörter; {} Zwischensequenzen, {} s", i.dialoge.len() - 3, worte, e.filme.len(), e.filme.iter().map(|f| f.tl.length / 60).sum::<u32>()));
        }
        (a, b) => {
            c.check(false, || format!("{:?} {:?}", a.err(), b.err()));
        }
    }
}

/// what must be the same at the end of the story, whichever way led there
fn ende(h: &Held<'_>) -> (usize, i64, Vec<String>) {
    let f = h.s.story.state.flags.iter().filter(|f| !f.starts_with("tafel.")).cloned().collect();
    (h.kapitel(), h.s.story.state.counters.get("schulden").copied().unwrap_or(-1), f)
}

fn durchlauf(c: &mut Ctx) -> Option<u64> {
    let mut s = match spiel(true) {
        Ok(s) => s,
        Err(e) => {
            c.check(false, || e);
            return None;
        }
    };
    s.ankommen();
    let mut h = Held::neu(s);
    let mut staende: Vec<(usize, Vec<u8>, u64)> = Vec::new();
    weiter(&mut h, 0, &mut |n, h| {
        let k = h.kapitel();
        if k != n {
            h.fehlt(format!("nach Kapitel {n} sind {k} zu Ende"));
        }
        staende.push((n, speicher::speichern(&h.s), h.s.takt));
    });
    c.check(h.fehler.is_empty(), || format!("der Durchlauf: {}", h.fehler.join("\n    ")));
    c.check(h.kapitel() == 6, || format!("der Durchlauf endet nach Kapitel {}: {:?}", h.kapitel(), h.s.kapitel_ziel()));
    c.check(h.s.story.state.counters.get("schulden") == Some(&0) && h.flag("schulden.getilgt"), || String::from("die Schulden sind nicht getilgt"));
    let soll = ende(&h);
    let zeiten: Vec<String> = staende.iter().map(|(n, _, t)| format!("{n}: {:.1} min", *t as f64 / 3600.0)).collect();
    c.note(&format!("ein gerader Weg ohne die Wege dazwischen: {}; {} Zeilen gehört", zeiten.join(", "), h.gehoert.len()));
    for (n, bytes, takt) in &staende {
        let Ok(mut s) = spiel(true) else { continue };
        let r = speicher::laden(&mut s, bytes);
        c.check(r.is_ok(), || format!("der Stand nach Kapitel {n}: {r:?}"));
        c.check(speicher::speichern(&s) == *bytes, || format!("der Stand nach Kapitel {n}: noch einmal gespeichert ist er ein anderer"));
        let mut g = Held::neu(s);
        weiter(&mut g, *n, &mut |_, _| {});
        c.check(g.fehler.is_empty() && ende(&g) == soll, || format!("aus dem Stand nach Kapitel {n} (Takt {takt}): {} {:?} statt {:?}", g.fehler.join("\n    "), ende(&g), soll));
    }
    // the castle is not built: the story waits at its gate and nothing breaks
    if let Ok(mut s) = spiel(false) {
        if let Some((_, b, _)) = staende.iter().find(|x| x.0 == 3) {
            c.check(speicher::laden(&mut s, b).is_ok(), || String::from("der Stand ohne das Schloss"));
            let mut g = Held::neu(s);
            g.reden("brandes", &["Ich mache es"]);
            g.setze("schicht.schloss");
            g.warte(60);
            c.check(g.fehler.is_empty() && g.wo("thiele").is_none() && g.s.kapitel_nr() == Some(3), || format!("ohne das Schloss: {:?}", g.fehler));
        }
    }
    Some(h.sum.h)
}

/// a player who does what comes to his mind, until the story is over -> how many things he did
fn wirr(samen: u64) -> Result<u32, String> {
    let mut s = spiel(true)?;
    if samen % 2 == 0 {
        s.ankommen();
    } else {
        s.am_markt();
    }
    let mut h = Held::neu(s);
    let mut w = Wurf(samen);
    let mut wach = 0;
    h.film(samen % 4 == 0);
    if !h.flag("markt.da") {
        h.setze("markt.da");
    }
    const WER: [&str; 15] = ["hagedorn", "lindner", "brandes", "wendt", "sommer", "liesel", "wirt", "pfeiffer", "grabow", "achenbach", "thiele", "onkel", "rat", "wand", "turmuhr"];
    for n in 0..3000u32 {
        if h.kapitel() == 6 {
            return Ok(n);
        }
        let rede = |h: &mut Held<'_>, w: &mut Wurf| h.gespraech(&mut |a| w.n(a.len()));
        match w.n(12) {
            0..=5 => {
                let wer = WER[w.n(WER.len())];
                if h.wo(wer).is_some() {
                    h.s.benutzen(&format!("rede:{wer}"));
                    rede(&mut h, &mut w);
                }
            }
            6 => {
                if h.wo("nische").is_some() {
                    h.s.benutzen("rede:nische");
                    rede(&mut h, &mut w);
                }
            }
            7 => {
                h.s.benutzen("kassenbuch");
                rede(&mut h, &mut w);
            }
            8 => {
                // (the errands, once the story has opened them; the tram)
                if h.flag("fahrten.frei") {
                    let f = if w.n(2) == 0 { "fahrt.erlenried" } else { "fahrt.lindenhof" };
                    h.setze(f);
                    *h.s.story.state.counters.entry(String::from("fahrten.zahl")).or_insert(0) += 1;
                    h.s.story.state.wallet.balance += 950;
                }
                if h.flag("schicht.frei") && w.n(2) == 0 {
                    h.setze("schicht.schloss");
                }
            }
            _ => {
                // the workshop: whatever is to be done there
                if h.s.story.state.inventory.count("schluessel") == 0 && !h.s.tuer.aufgeschlossen {
                    continue;
                }
                h.in_die_werkstatt();
                let laden = h.s.werkbank.as_ref().map(|b| (b.laden, b.arbeit.is_some() || b.kunde == 0));
                match laden {
                    Some((Laden::Theke, _)) => {
                        h.s.benutzen("theke");
                        rede(&mut h, &mut w);
                        h.warte(4);
                    }
                    Some((Laden::Bank, _)) => h.reparieren(),
                    Some((Laden::Bote, _)) if h.s.story.state.inventory.count("taschenuhr") > 0 && !h.flag("uhr.repariert") => h.reparieren(),
                    Some((Laden::Regal(_), _)) => {
                        h.warte(1800);
                        if h.wo("kunde").is_some() {
                            h.s.benutzen("rede:kunde");
                            rede(&mut h, &mut w);
                        }
                    }
                    _ => h.warte(1200),
                }
            }
        }
        h.warte(3);
        h.film(w.n(2) == 0);
        if !h.fehler.is_empty() {
            return Err(format!("Samen {samen}, nach {n} Dingen: {}", h.fehler.join("; ")));
        }
        wach += 1;
    }
    Err(format!("Samen {samen}: nach {wach} Dingen erst Kapitel {}: {:?}, {:?}", h.kapitel() + 1, h.s.kapitel_ziel(), h.s.story.state.flags))
}

/// saves from before the story, made at the marks of the standard play, loaded into a game that tells it
fn alt(c: &mut Ctx) {
    let Ok(mut s) = nachbau_spiel() else { return };
    let schritte = ablauf::geschichte(&s.orte);
    let mut staende: Vec<(&'static str, Vec<u8>)> = Vec::new();
    ablauf::spielen(&mut s, schritte, 6 * 3600, |m, s| staende.push((m, speicher::speichern(s))));
    for (m, b) in &staende {
        let Ok(mut s) = spiel(true) else { return };
        let r = speicher::laden(&mut s, b);
        if !c.check(r.is_ok(), || format!("der alte Stand „{m}“: {r:?}")) {
            continue;
        }
        s.modus = if s.modus == Modus::ImAuto { Modus::ImAuto } else { Modus::ZuFuss };
        for _ in 0..30 {
            s.tick(&Eingabe::default());
        }
        let fertig = s.story.quest_state("taschenuhr") == QuestState::Done;
        let (nr, ziel) = (s.kapitel_nr(), s.kapitel_ziel());
        c.check(nr == Some(if fertig { 1 } else { 0 }) && ziel.is_some(), || format!("der alte Stand „{m}“ ist in Kapitel {nr:?}: {ziel:?}"));
        c.check(!s.im_film(), || format!("der alte Stand „{m}“: die Ankunft läuft"));
    }
}

/// `--kapitel N` begins in chapter N, with what the chapters before it open
fn vorgespult(c: &mut Ctx) {
    for n in 1..=4u32 {
        let Ok(mut s) = spiel(true) else { return };
        s.am_markt();
        crate::zwischen::vorspulen(&mut s, n);
        for _ in 0..60 {
            s.tick(&Eingabe::default());
        }
        let (nr, ziel) = (s.kapitel_nr(), s.kapitel_ziel());
        c.check(nr == Some(n as usize - 1) && ziel.is_some(), || format!("--kapitel {n} ist in Kapitel {nr:?}: {ziel:?}"));
        let offen = ["fahrten.frei", "schicht.frei"].map(|f| s.story.state.flags.contains(f));
        c.check(offen == [n >= 2, n >= 4], || format!("--kapitel {n}: Fahrten und Schicht offen {offen:?}"));
    }
}

/// the line of `game2 --sums`: the straight way through the story in the replica
pub fn summen() -> Option<u64> {
    let mut c = Ctx::new("kapitel", true);
    durchlauf(&mut c).filter(|_| c.failed == 0)
}

pub fn run(c: &mut Ctx) {
    // (--nur-stadt: the part in the baked town alone, minutes shorter)
    if crate::flag("--nur-stadt") {
        return;
    }
    inhalt(c);
    let sum = durchlauf(c);
    if let Some(h) = sum {
        c.note(&format!("die Summe des Durchlaufs {h:016x}"));
    }
    alt(c);
    vorgespult(c);
    // (some five seconds each in the debug build)
    let n = if c.quick { 2 } else if crate::flag("--ganz") { 24 } else { 6 };
    let mut dinge = Vec::new();
    for k in 0..n {
        match wirr(0x1912 + k) {
            Ok(d) => {
                dinge.push(d);
                c.check(true, String::new);
            }
            Err(e) => {
                c.check(false, || e);
            }
        }
    }
    dinge.sort_unstable();
    if let (Some(a), Some(b)) = (dinge.first(), dinge.last()) {
        c.note(&format!("{} von {n} Spielern, die tun, was ihnen einfällt, kommen ans Ende: nach {a} bis {b} Dingen", dinge.len()));
    }
    let _ = out;
}

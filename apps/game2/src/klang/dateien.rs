// klang/dateien -- (wave 5) `game2 --klang DIR`: what the game sounds like, as files the user judges by ear (nothing is
// played): every sound of the bank with its variants, every lasting source for some seconds, and scenes of 20 to 30 s as the
// game would play them (the director and the desk of the game, fed by the game's own logic in the replica of the market or
// by made-up sources), 48 kHz, 16 bit; liste.txt says what each is
//
//   Buehne       the director and the desk without a device, a frame at a time (the group "klang" uses it too)
//   SZENEN       the scenes: their names, what happens in them

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::View;
use game2_core::ablauf::{Schritt, Spieler};
use game2_core::gang::{Gang, GangDaten, Gangwerk};
use game2_core::orte::Orte;
use game2_core::spiel::{Eingabe, Ereignis, Modus, Spiel};
use game2_core::umfeld::{DauerArt, Dauerlaut, Laut, LautArt};
use physics::Vec3;
use plat::audio::Sound;

use super::karte::Karte;
use super::misch::{Post, Pult, BLOCK};
use super::quellen::{Art, Quelle, Wasser};
use super::regie::{Hoerbild, Lautstaerken, Regie};
use super::synth::{Bank, Grund, Ton, RATE};
use super::{hoerbild, Gehoert, Rahmen};

/// frames a second of the scenes, samples a frame
pub const BILDER: usize = 60;
pub const PROBEN: usize = RATE as usize / BILDER;
pub const DT: f64 = 1.0 / BILDER as f64;

/// the director and the desk, without a device
pub struct Buehne {
    pub regie: Regie,
    pub pult: Pult,
    pub post: Post,
    pub vol: Lautstaerken,
    /// the most voices and sources the desk had, the smallest gain of its ceiling
    pub meist: (usize, usize),
    pub gedrueckt: f32,
}

impl Buehne {
    pub fn neu(bank: &Arc<Bank>, same: u64) -> Option<Buehne> {
        let mut regie = Regie::neu(Karte::eingebaut()?, same);
        regie.bank(bank.clone());
        Some(Buehne { regie, pult: Pult::neu(bank.clone()), post: Post::default(), vol: Lautstaerken { gesamt: 100, umgebung: 100, geraeusche: 100 }, meist: (0, 0), gedrueckt: 1.0 })
    }

    /// a frame heard: its samples behind `out`
    pub fn bild(&mut self, h: &Hoerbild<'_>, out: &mut Vec<f32>) {
        self.regie.bild(h, &self.vol, DT, &mut self.post);
        self.klingen(out);
    }

    pub fn klingen(&mut self, out: &mut Vec<f32>) {
        self.pult.post(&mut self.post);
        let von = out.len();
        out.resize(von + 2 * PROBEN, 0.0);
        self.pult.mischen(&mut out[von..]);
        let (a, b) = self.pult.laeuft();
        self.meist = (self.meist.0.max(a), self.meist.1.max(b));
        self.gedrueckt = self.gedrueckt.min(self.pult.gedrueckt());
    }
}

/// a game's frames heard: the game with the figure's gait
pub struct Vorstellung {
    pub s: Spiel,
    takt: Gang,
    gang: Gangwerk,
    neu: Gehoert,
    meldung: u64,
    pub abend: bool,
    pub dauer: Vec<Dauerlaut>,
}

impl Vorstellung {
    pub fn neu() -> Option<Vorstellung> {
        let s = crate::t_spiel::nachbau_spiel().ok()?;
        let leer = anim::Skeleton::new(vec![anim::Bone::new("root", None, anim::Transform::IDENTITY)]).ok()?;
        let takt = Gang::neu(&GangDaten::eingebaut().ok()?, &leer).ok()?;
        Some(Vorstellung { s, takt, gang: Gangwerk::default(), neu: Gehoert::default(), meldung: 0, abend: false, dauer: Vec::new() })
    }

    /// a tick of the game and what it sounds like
    pub fn tick(&mut self, e: &Eingabe, b: &mut Buehne, out: &mut Vec<f32>) {
        self.s.tick(e);
        self.neu.nimm(&self.s);
        let tempo = if self.s.modus == Modus::ZuFuss { self.s.tempo() } else { 0.0 };
        self.gang.step(&self.takt, tempo, DT);
        let bis = self.s.meldung.as_ref().map_or(0, |m| m.bis);
        let r = Rahmen { laeuft: true, abend: self.abend, ohr: self.s.ansicht(), gang: (self.gang.phase, self.gang.tempo) };
        let h = hoerbild(&self.s, &r, &self.dauer, &self.neu, bis > self.meldung);
        b.bild(&h, out);
        self.meldung = bis;
        self.neu.ereignisse.clear();
        self.neu.laute.clear();
    }

    /// steps of a scripted play for at most so many seconds
    pub fn spiele(&mut self, schritte: Vec<Schritt>, sekunden: f64, b: &mut Buehne, out: &mut Vec<f32>) -> Option<String> {
        let mut p = Spieler::neu(schritte);
        let ende = out.len() + (sekunden * RATE as f64) as usize * 2;
        while out.len() < ende {
            let e = if p.fertig() { Eingabe::default() } else { p.eingabe(&self.s) };
            self.tick(&e, b, out);
        }
        p.fehler
    }
}

/// an ear that walks along points at a speed, on foot (no game behind it)
struct Weg {
    punkte: Vec<Vec3>,
    tempo: f64,
    strecke: f64,
}

impl Weg {
    /// after `t` seconds: the feet, the direction
    fn bei(&self, t: f64) -> (Vec3, Vec3) {
        let mut s = t * self.tempo;
        for w in self.punkte.windows(2) {
            let d = w[1] - w[0];
            let l = d.length();
            if s <= l {
                return (w[0] + d * (s / l), d * (1.0 / l));
            }
            s -= l;
        }
        let n = self.punkte.len();
        let d = self.punkte[n - 1] - self.punkte[n - 2];
        (self.punkte[n - 1], d * (1.0 / d.length()))
    }

    /// the phase of a walk's gait there (a round takes 1.45 m)
    fn phase(&self, t: f64) -> f64 {
        let x = t * self.tempo / self.strecke;
        x - x as i64 as f64
    }
}

/// a scene's samples and what went wrong
type Szene = (Vec<f32>, Option<String>);

/// the scenes: name, what happens, how
pub const SZENEN: [(&str, &str, fn(&Arc<Bank>) -> Szene); 7] = [
    ("szene_1_markt_morgen", "Morgens über den Markt, 30 s: an der Haltestelle los, zum Kutscher am Brunnen (Plätschern, Stimmengewirr), dann erst laufend, dann gehend über das Pflaster zur Werkstatt; Vögel, der Schmied weit weg, die Kirche schlägt neun (ab Sekunde 13)", markt),
    ("szene_2_werkstatt", "In die Werkstatt, 30 s: der Schlüssel, die Ladentür mit ihrer Glocke, Schritte auf den Dielen, zehn Uhren, jede in ihrem Takt; die Tür wird geschlossen, der Markt wird dumpf", werkstatt),
    ("szene_3_fahrt", "Eine Fahrt, 30 s: einsteigen, ankurbeln, anfahren aus der Gasse auf den Markt, schalten, hupen, bremsen, aussteigen", fahrt),
    ("szene_4_fluss_abend", "Abends am Fluss, 30 s: auf dem Uferweg (Kies) nach Süden, das Wasser rechts, Amseln, Grillen, eine Ente, das Abendläuten der kleinen Glocke", fluss),
    ("szene_5_bahn", "Die Straßenbahn kommt, 30 s: an der Haltestelle am Markt; Linie 1 fährt von links ein, bremst, klingelt, hält, fährt weiter; dazu ein Fuhrwerk und ein Wagen", bahn),
    ("szene_6_schlossberg", "Auf dem Schlossberg, 25 s: Wind, der Kies des Schlosshofs, weit unten ein Zug: sein Pfiff, die Dampfstöße vor dem Bahnhof", berg),
    ("szene_7_werkbank", "An der Werkbank, 30 s: eine Taschenuhr: Deckel, Schraube, Pinzette, ein falsches Teil, das richtige, aufziehen, sie tickt; danach die Spieluhr", werkbank),
];

fn markt(bank: &Arc<Bank>) -> Szene {
    let (Some(mut v), Some(mut b)) = (Vorstellung::neu(), Buehne::neu(bank, 11)) else { return (Vec::new(), Some(String::from("kein Spiel"))) };
    b.regie.vorziehen(Some(13.0), None);
    let o = v.s.orte.clone();
    let l = o.leute.iter().find(|p| p.name == "lindner").map_or(Vec3::ZERO, |p| p.ort.ort);
    let von = l + (o.start.ort - l).normalize_or_zero() * 1.6;
    let tuer = o.werkstatt.welt(Vec3::new(4.15, 0.0, 1.6));
    let mut out = Vec::new();
    use Schritt::*;
    let f = v.spiele(vec![Warte(60), Gehe { ziel: von, laufen: false, nah: 0.3 }, Schaue(l + Vec3::new(0.0, 1.4, 0.0)), Warte(150), Gehe { ziel: von.lerp(tuer, 0.45), laufen: true, nah: 0.3 }, Gehe { ziel: tuer, laufen: false, nah: 0.3 }], 30.0, &mut b, &mut out);
    (out, f)
}

fn werkstatt(bank: &Arc<Bank>) -> Szene {
    let (Some(mut v), Some(mut b)) = (Vorstellung::neu(), Buehne::neu(bank, 12)) else { return (Vec::new(), Some(String::from("kein Spiel"))) };
    let o = v.s.orte.clone();
    let w = &o.werkstatt;
    v.s.figur = physics::CharacterState::new(w.welt(Vec3::new(4.15, 0.0, 3.4)));
    v.s.kamera_setzen();
    let mut out = Vec::new();
    use Schritt::*;
    let f = v.spiele(
        vec![
            Gehe { ziel: w.welt(Vec3::new(4.15, 0.0, 1.6)), laufen: false, nah: 0.2 },
            Schaue(w.welt(Vec3::new(4.15, 1.4, 0.0))),
            Benutze("Werkstatt aufschließen"),
            Warte(90),
            Gehe { ziel: w.welt(Vec3::new(4.15, 0.28, -1.75)), laufen: false, nah: 0.15 },
            Schaue(w.welt(Vec3::new(4.15, 1.4, 0.0))),
            Benutze("Tür schließen"),
            Warte(150),
            Gehe { ziel: w.welt(Vec3::new(2.6, 0.28, -5.6)), laufen: false, nah: 0.25 },
            Warte(200),
            Gehe { ziel: w.welt(Vec3::new(6.2, 0.28, -3.95)), laufen: false, nah: 0.2 },
        ],
        30.0,
        &mut b,
        &mut out,
    );
    (out, f)
}

fn fahrt(bank: &Arc<Bank>) -> Szene {
    let (Some(mut v), Some(mut b)) = (Vorstellung::neu(), Buehne::neu(bank, 13)) else { return (Vec::new(), Some(String::from("kein Spiel"))) };
    let a = v.s.orte.auto;
    let (s, c) = physics::math::sincos(a.gier);
    let rechts = Vec3::new(c, 0.0, -s);
    v.s.figur = physics::CharacterState::new(a.ort + rechts * 1.4);
    v.s.kamera.yaw = a.gier;
    v.s.kamera_setzen();
    let mut out = Vec::new();
    use Schritt::*;
    let mut f = v.spiele(vec![Warte(40), Schaue(a.ort + Vec3::new(0.0, 0.9, 0.0)), Benutze("Einsteigen")], 5.0, &mut b, &mut out);
    // (throttle, steering, seconds; H now and then)
    for (vor, seite, sek, hupe) in [(0.8, 0.0, 3.5, false), (1.0, 0.1, 3.0, true), (0.7, 0.5, 4.0, false), (0.9, 0.35, 4.0, true), (0.5, 0.3, 2.0, false), (-0.7, 0.0, 2.6, false), (0.0, 0.0, 1.2, false)] {
        for k in 0..(sek * BILDER as f64) as usize {
            v.tick(&Eingabe { vor, seite, hupe: hupe && k == 20, ..Eingabe::default() }, &mut b, &mut out);
        }
    }
    for _ in 0..240 {
        // (until it stands)
        if v.s.auto_tempo().abs() < 0.4 {
            break;
        }
        v.tick(&Eingabe { vor: if v.s.auto_tempo() > 0.0 { -1.0 } else { 1.0 }, bremse: true, ..Eingabe::default() }, &mut b, &mut out);
    }
    v.tick(&Eingabe { benutzen: true, ..Eingabe::default() }, &mut b, &mut out);
    if v.s.modus != Modus::ZuFuss && f.is_none() {
        f = Some(String::from("nicht ausgestiegen"));
    }
    while out.len() < 30 * 2 * RATE as usize {
        v.tick(&Eingabe::default(), &mut b, &mut out);
    }
    (out, f)
}

/// a scene without a game: the ear walks, `mehr` gives what else there is at a time
fn spaziergang(b: &mut Buehne, o: &Orte, weg: &Weg, abend: bool, sekunden: f64, mut mehr: impl FnMut(f64, &mut Vec<Ereignis>, &mut Vec<Laut>, &mut Vec<Dauerlaut>, &mut Option<Art>)) -> Vec<f32> {
    let mut out = Vec::new();
    let (mut ev, mut la, mut da, mut bk) = (Vec::new(), Vec::new(), Vec::new(), None);
    for k in 0..(sekunden * BILDER as f64) as usize {
        let t = k as f64 * DT;
        let (p, d) = weg.bei(t);
        ev.clear();
        la.clear();
        da.clear();
        mehr(t, &mut ev, &mut la, &mut da, &mut bk);
        let h = Hoerbild {
            ohr: View { eye: p - d * 2.0 + Vec3::new(0.0, 1.9, 0.0), forward: d, up: Vec3::Y },
            abend,
            laeuft: true,
            figur: Some((p, weg.phase(t), if weg.tempo > 0.1 { weg.tempo } else { 0.0 })),
            luft: None,
            wagen: None,
            werkstatt: &o.werkstatt,
            tuer: 0.0,
            ereignisse: &ev,
            laute: &la,
            dauer: &da,
            meldung: false,
            bank: bk,
            bankort: game2_core::reparatur::ort_der_werkbank(o),
            heide: false,
        };
        b.bild(&h, &mut out);
    }
    out
}

fn fluss(bank: &Arc<Bank>) -> Szene {
    let (Ok(o), Some(mut b)) = (Orte::eingebaut(), Buehne::neu(bank, 14)) else { return (Vec::new(), Some(String::from("keine Orte"))) };
    b.regie.vorziehen(None, None);
    let weg = Weg { punkte: [Vec3::new(8.75, 0.0, -159.0), Vec3::new(4.25, 0.0, -118.75), Vec3::new(1.1, 0.0, -76.0)].map(|p| o.gelaende.welt(p)).to_vec(), tempo: 1.45, strecke: 1.45 };
    b.regie.abendlaeuten(9.0);
    (spaziergang(&mut b, &o, &weg, true, 30.0, |_, _, _, _, _| {}), None)
}

/// the tram of a scene t seconds in: its place along a straight line, its speed, its load
fn bahnfahrt(t: f64) -> (f64, f64, f64) {
    const V: f64 = 6.5;
    // it comes in, brakes from 8 s to 14 s, stands until 21 s, starts again
    if t < 8.0 {
        (-(V * (8.0 - t)) - 19.5, V, 0.3)
    } else if t < 14.0 {
        let u = (t - 8.0) / 6.0;
        (-19.5 * (1.0 - u) * (1.0 - u), V * (1.0 - u), 0.0)
    } else if t < 21.0 {
        (0.0, 0.0, 0.0)
    } else {
        let u = t - 21.0;
        (0.35 * u * u, (0.7 * u).min(V), 0.9)
    }
}

fn bahn(bank: &Arc<Bank>) -> Szene {
    let (Ok(o), Some(mut b)) = (Orte::eingebaut(), Buehne::neu(bank, 15)) else { return (Vec::new(), Some(String::from("keine Orte"))) };
    // (at the stop, looking over the tracks to the north)
    let p = Vec3::new(-255.0, -0.15, -12.0);
    let weg = Weg { punkte: vec![p, p + Vec3::new(0.0, 0.0, -1.0)], tempo: 0.0, strecke: 1.45 };
    let mut n = 0;
    let out = spaziergang(&mut b, &o, &weg, false, 30.0, |t, _, la, da, _| {
        let (s, v, last) = bahnfahrt(t);
        let ort = Vec3::new(-255.0 + s, 0.0, -16.0 - 0.078 * s);
        da.push(Dauerlaut { id: 1 << 32, art: DauerArt::Bahn { tempo: v, last }, ort, tempo: Vec3::new(v, 0.0, 0.0) });
        // a carriage crosses behind it, a car further off
        let f = t - 3.0;
        da.push(Dauerlaut { id: 2 << 32, art: DauerArt::Gespann { tempo: 2.1 }, ort: Vec3::new(-228.0 - 2.1 * f, 0.0, -24.0), tempo: Vec3::new(-2.1, 0.0, 0.0) });
        let c = Vec3::new(-310.0 + 7.0 * (t - 12.0), 0.0, -4.0);
        if t > 12.0 {
            da.push(Dauerlaut { id: 3 << 32, art: DauerArt::Motor { drehzahl: 1150.0 + 250.0 * physics::math::sin(t * 1.3), gas: 0.5 }, ort: c, tempo: Vec3::new(7.0, 0.0, 0.0) });
        }
        for (i, (wann, art)) in [(5.5, LautArt::Bahnklingel), (10.5, LautArt::Bremse), (14.6, LautArt::Bahntuer), (15.8, LautArt::Gruss), (17.0, LautArt::Peitsche), (19.6, LautArt::Bahntuer), (20.4, LautArt::Bahnklingel), (23.5, LautArt::Wiehern), (25.0, LautArt::Hupe)].into_iter().enumerate() {
            if n == i && t >= wann {
                n += 1;
                let ort = match art {
                    LautArt::Peitsche | LautArt::Wiehern => Vec3::new(-228.0 - 2.1 * f, 0.0, -24.0),
                    LautArt::Hupe => c,
                    LautArt::Gruss => p + Vec3::new(1.5, 0.3, -1.5),
                    _ => ort,
                };
                la.push(Laut { art, ort });
            }
        }
    });
    (out, None)
}

fn berg(bank: &Arc<Bank>) -> Szene {
    let (Ok(o), Some(mut b)) = (Orte::eingebaut(), Buehne::neu(bank, 16)) else { return (Vec::new(), Some(String::from("keine Orte"))) };
    b.regie.vorziehen(None, Some(0.5));
    let weg = Weg { punkte: [Vec3::new(400.0, 0.0, -268.0), Vec3::new(364.0, 0.0, -262.0)].map(|p| o.gelaende.welt(p)).to_vec(), tempo: 1.45, strecke: 1.45 };
    (spaziergang(&mut b, &o, &weg, false, 25.0, |_, _, _, _, _| {}), None)
}

fn werkbank(bank: &Arc<Bank>) -> Szene {
    use game2_core::reparatur::Banklaut as B;
    let (Ok(o), Some(mut b)) = (Orte::eingebaut(), Buehne::neu(bank, 17)) else { return (Vec::new(), Some(String::from("keine Orte"))) };
    let p = o.werkstatt.welt(Vec3::new(6.3, 0.28, -4.02));
    let d = (o.werkstatt.welt(Vec3::new(6.95, 0.28, -4.02)) - p).normalize_or_zero();
    let weg = Weg { punkte: vec![p + d * 2.0, p + d * 2.4], tempo: 0.0, strecke: 1.45 };
    let mut n = 0;
    let out = spaziergang(&mut b, &o, &weg, false, 30.0, |t, ev, _, _, bk| {
        for (i, (wann, was)) in [(1.0, B::Deckel), (2.4, B::Schraube), (3.6, B::Schraube), (5.0, B::Fassen), (6.0, B::Schublade), (7.4, B::Fassen), (8.0, B::Falsch), (9.2, B::Fassen), (10.0, B::Sitzt), (11.0, B::Schraube), (12.4, B::Pinsel), (13.6, B::Aufziehen), (14.4, B::Aufziehen), (15.1, B::Aufziehen), (18.6, B::Deckel)].into_iter().enumerate() {
            if n == i && t >= wann {
                n += 1;
                ev.push(Ereignis::Bank(was));
            }
        }
        *bk = if t < 15.8 {
            None
        } else if t < 19.5 {
            Some(Art::Uhr { groesse: 0, periode: 0.2 })
        } else {
            Some(Art::Spieluhr { tempo: ((30.0 - t) / 3.0).clamp(0.0, 1.0) })
        };
    });
    (out, None)
}

/// the lasting sources as files: name, what, the numbers over time (seconds)
type Verlauf = (&'static str, &'static str, fn(f64) -> Art);

pub const DAUER: [Verlauf; 20] = [
    ("dauer_motor", "der Motor des Wagens: im Leerlauf, dann Gas bis 1700 Umdrehungen, schalten, wieder hinauf, Leerlauf", |t| {
        let (n, g) = if t < 2.5 { (560.0, 0.05) } else if t < 5.0 { (700.0 + 400.0 * (t - 2.5), 0.9) } else if t < 7.5 { (1050.0 + 220.0 * (t - 5.0), 0.8) } else { (600.0, 0.05) };
        Art::Motor { drehzahl: n, gas: g }
    }),
    ("dauer_raeder", "die Räder des Wagens auf Pflaster, 2 bis 11 m/s", |t| Art::Rollen { tempo: 2.0 + 0.9 * t, grund: Grund::Pflaster }),
    ("dauer_bahn", "die Straßenbahn: sie fährt an, rollt, bremst: Räder, Schienenstöße, die Motoren singen", |t| Art::Bahn { tempo: if t < 5.0 { 1.4 * t } else { (7.0 - 1.6 * (t - 5.8)).clamp(0.0, 7.0) }, last: if t < 5.0 { 0.9 } else { 0.0 } }),
    ("dauer_gespann_schritt", "ein Fuhrwerk im Schritt", |_| Art::Gespann { tempo: 1.5 }),
    ("dauer_gespann_trab", "eine Kutsche im Trab", |_| Art::Gespann { tempo: 3.3 }),
    ("dauer_gemurmel_3", "drei Leute reden", |_| Art::Gemurmel { leute: 3 }),
    ("dauer_gemurmel_viele", "eine Menge auf dem Markt", |_| Art::Gemurmel { leute: 14 }),
    ("dauer_rotor", "Hubschrauber im Schwebeflug", |_| Art::Rotor { schlaege: 18.5, last: 0.5 }),
    ("dauer_wind", "Wind auf dem Schlossberg", |_| Art::Wind { staerke: 0.9 }),
    ("dauer_fluss", "der Fluss", |_| Art::Wasser(Wasser::Fluss)),
    ("dauer_brunnen", "der Marktbrunnen", |_| Art::Wasser(Wasser::Brunnen)),
    ("dauer_wehr", "das Wehr am Mühlgraben", |_| Art::Wasser(Wasser::Wehr)),
    ("dauer_muehlrad", "das Rad der Kalmemühle", |_| Art::Muehlrad),
    ("dauer_lok", "eine Dampflok fährt an", |t| Art::Lok { tempo: 1.1 * t, dampf: 0.9 }),
    ("dauer_spieluhr", "die Spieluhr: O du lieber Augustin", |_| Art::Spieluhr { tempo: 1.0 }),
    ("dauer_spielwerk", "das Uhrwerk eines Spielzeugs läuft ab", |t| Art::Spielwerk { tempo: 1.0 - 0.08 * t }),
    // (the jet's stays the last: the sounds before it keep their seed)
    ("dauer_strahl", "ein Jet: Leerlauf, voller Schub, der Nachbrenner, zurück", |t| Art::Strahl { dreht: 1.0, schub: if t < 2.0 { 0.0 } else if t < 8.0 { (0.4 * (t - 2.0)).min(1.0) } else { 0.2 }, nb: if t > 5.0 && t < 8.0 { 1.0 } else { 0.0 } }),
    // (new ones at the end: each has its noise by its number)
    ("dauer_drohne", "eine kleine Drohne: sie läuft an, schwebt, gibt Gas", |t| Art::Drohne { ton: 300.0 * (0.4 * t).min(1.0) * if t > 6.0 { 1.35 } else { 1.0 }, last: if t > 6.0 { 1.0 } else { 0.4 } }),
    // (the region: cars of today; at the end, a source's chance goes by its place)
    ("dauer_auto", "ein Wagen von heute: Leerlauf, zweimal hochschalten, Rollen mit 25 m/s", |t| {
        let (n, g, v) = if t < 2.0 { (850.0, 0.05, 0.0) } else if t < 4.5 { (1200.0 + 1300.0 * (t - 2.0), 0.9, 4.5 * (t - 2.0)) } else if t < 7.0 { (2400.0 + 800.0 * (t - 4.5), 0.8, 11.0 + 4.0 * (t - 4.5)) } else { (2500.0, 0.3, 25.0) };
        Art::Auto { drehzahl: n, gas: g, tempo: v, schwer: 0.05 }
    }),
    ("dauer_laster", "ein schwerer Lastwagen: Leerlauf, Anfahren, Rollen mit 20 m/s", |t| {
        let (n, g, v) = if t < 3.0 { (560.0, 0.05, 0.0) } else if t < 7.0 { (800.0 + 260.0 * (t - 3.0), 0.95, 2.0 * (t - 3.0)) } else { (1250.0, 0.5, 20.0) };
        Art::Auto { drehzahl: n, gas: g, tempo: v, schwer: 1.0 }
    }),
];

/// a lasting source alone for some seconds
pub fn quelle(bank: &Bank, f: fn(f64) -> Art, sekunden: f64, id: u64) -> Vec<f32> {
    let mut q = Quelle::neu(f(0.0), id);
    let mut out = Vec::new();
    let mut b = [0.0f32; BLOCK];
    for k in 0..(sekunden * RATE as f64) as usize / BLOCK {
        q.art = f((k * BLOCK) as f64 / RATE as f64);
        q.block(bank, &mut b);
        out.extend_from_slice(&b);
    }
    out
}

/// for the files: as loud as 0.8 allows
fn ausgesteuert(mut v: Vec<f32>) -> Vec<f32> {
    let p = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if p > 0.0 {
        for x in &mut v {
            *x *= 0.8 / p;
        }
    }
    v
}

/// `game2 --klang DIR` -> exit code
pub fn schreiben(dir: &str) -> i32 {
    let dir = dir.trim_end_matches(['/', '\\']);
    let t0 = plat::time_us();
    let bank = Arc::new(Bank::rechnen());
    crate::out(&format!("klang: {} Klänge in {} ms berechnet\n", Ton::ALLE.len(), (plat::time_us() - t0) / 1000));
    let mut liste = String::from("Der Klang von Spiel 2 (game2 --klang ORDNER): alles im Programm berechnet, keine Aufnahmen. 48 kHz, 16 Bit.\r\n\r\n");
    let mut zahl = 0;
    let mut datei = |name: &str, kan: u16, v: Vec<f32>| -> Option<u32> {
        let s = Sound::new(RATE, kan, v).ok()?;
        zahl += 1;
        plat::write_file(&format!("{dir}/{name}.wav"), &s.to_wav()).then(|| s.duration_ms())
    };
    let kaputt = |n: &str| {
        crate::out(&format!("klang: {dir}/{n}.wav lässt sich nicht schreiben\n"));
        1
    };
    liste.push_str("SZENEN (Stereo, so laut wie im Spiel bei voller Lautstärke; am besten mit Kopfhörern)\r\n\r\n");
    for (name, was, f) in SZENEN {
        let t0 = plat::time_us();
        let (v, fehler) = f(&bank);
        if let Some(e) = fehler {
            crate::out(&format!("klang: {name}: {e}\n"));
            return 1;
        }
        let p = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let sek = v.len() as f64 / 2.0 / RATE as f64;
        crate::out(&format!("klang: {name}: {sek:.0} s in {} ms, die lauteste Probe {p:.2}\n", (plat::time_us() - t0) / 1000));
        let Some(ms) = datei(name, 2, v) else { return kaputt(name) };
        liste.push_str(&format!("{name}.wav  ({} s)\r\n    {was}\r\n", ms / 1000));
    }
    liste.push_str("\r\nWAS DAUERT (einzeln, mono, voll ausgesteuert; im Spiel leiser und an seinem Ort)\r\n\r\n");
    for (i, (name, was, f)) in DAUER.into_iter().enumerate() {
        let Some(ms) = datei(name, 1, ausgesteuert(quelle(&bank, f, 10.0, 100 + i as u64))) else { return kaputt(name) };
        liste.push_str(&format!("{:<28} {:>5} ms  {was}\r\n", format!("{name}.wav"), ms));
    }
    liste.push_str("\r\nWAS EINMAL KLINGT (einzeln, mono, voll ausgesteuert; _1, _2, ..: Varianten, im Spiel wechseln sie sich ab)\r\n\r\n");
    for t in Ton::ALLE {
        let (name, was, ms, n) = t.angaben();
        for v in 0..n {
            let nr = format!("{name}_{}", v + 1);
            if datei(&nr, 1, bank.klang(t, v).to_vec()).is_none() {
                return kaputt(&nr);
            }
        }
        let a = super::regie::angaben(t);
        liste.push_str(&format!("{:<28} {:>5} ms  {was} ({n} Variante{}, Pegel {:.2}, {})\r\n", format!("{name}_1.wav"), ms, if n == 1 { "" } else { "n" }, a.pegel, if a.schiene == super::misch::Schiene::Umgebung { "Umgebung" } else { "Geräusche" }));
    }
    if !plat::write_file(&format!("{dir}/liste.txt"), liste.as_bytes()) {
        crate::out(&format!("klang: {dir}/liste.txt lässt sich nicht schreiben\n"));
        return 1;
    }
    crate::out(&format!("klang: {zahl} Dateien und liste.txt in {dir}\n"));
    0
}

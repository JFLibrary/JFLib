// klang/synth -- (wave 5) the synthesiser of game 2's sounds that happen once: everything is computed, no recordings (the
// user's decision for game 1, kept here)
//
//   Ton          what can be heard once (a step on cobbles, the shop door's bell, a blackbird's phrase, ..): its name, its
//                length, how many variants there are (no sound repeats exactly: the player takes another variant each time
//                and changes the pitch and the level a little)
//   Bank         every variant of every Ton as 48 kHz mono samples, the loudest sample 1; rechnen() computes them all (0.3 s
//                in a release build: klang.rs does it on a thread of its own)
//   Blatt        a sound being built: ringing modes (moden: metal, wood, stone, bells), gliding tones (ton), filtered
//                noise (rausch), a whistled line (pfiff: birds), a voice (stimme: glottal pulses through formants)
//
// Only + - x / and lib/physics' math (its sine is rt's portable one): the same samples on every target (the group "klang"
// keeps their checksum).  Nothing here plays anything.

use alloc::vec;
use alloc::vec::Vec;

use base::rng::Pcg32;
use physics::math::sincos;

/// samples a second, everywhere in klang
pub const RATE: u32 = 48_000;
const SR: f64 = RATE as f64;

/// what is under a foot, a hoof or a wheel
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// cobbles, the streets and squares
    Pflaster,
    /// slabs, the pavements
    Platten,
    Kies,
    /// grass, gardens, earth
    Gras,
    /// the workshop's boards, a wooden bridge
    Holz,
}

impl Grund {
    pub const ALLE: [Grund; 5] = [Grund::Pflaster, Grund::Platten, Grund::Kies, Grund::Gras, Grund::Holz];
}

/// a sound that happens once
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ton {
    Schritt(Grund),
    // the shop door
    Schloss,
    TuerAuf,
    TuerZu,
    Ladenglocke,
    // the uncle's car
    Anlasser,
    MotorAus,
    Gang,
    Bremse,
    Hupe,
    Wagentuer,
    // money, messages, the menu
    Muenzen,
    Papier,
    AuftragNeu,
    AuftragFertig,
    Klick,
    Schublade,
    // the town
    GlockeGross,
    GlockeKlein,
    Amsel,
    Spatz,
    Buchfink,
    Meise,
    Taube,
    Segler,
    Grille,
    Hahn,
    Hund,
    Ente,
    Amboss,
    Lokpfiff,
    // the tram, the carriages, the people
    Bahnklingel,
    Bahntuer,
    Bahnbremse,
    Peitsche,
    Wiehern,
    Gruss,
    Huf,
    // clocks
    TickKlein,
    TickMittel,
    TickGross,
    Uhrschlag,
    Kuckuck,
    Zunge,
    // the bench
    Schraube,
    Pinzette,
    Einsetzen,
    Falsch,
    Aufziehen,
    Pinsel,
    Deckel,
    // ---- the figure off the ground
    /// pushes off for a jump
    Absprung,
    /// lands on both feet
    Landung(Grund),
    // ---- (Munster) the Tiger's gun, its shell in a wall
    Kanone,
    Einschlag,
    /// a shot of a machine gun, a new belt put in
    Mg,
    Gurt,
    /// a shell glances off armour, bites into it; a track tears; ammunition burns; a tank goes up; its turret comes down
    Abpraller,
    Panzertreffer,
    KetteRiss,
    Stichflamme,
    Explosion,
    Aufschlag,
    /// a shot of an automatic cannon; a rocket leaves
    Maschinenkanone,
    Raketenstart,
    /// (the region) a car's sheet metal gives way; its panes break
    Blech,
    Glas,
    /// ... its horn: 0 a small one's, 1 an ordinary one's, 2 a van's, 3 a lorry's
    Autohupe(u8),
}

impl Ton {
    pub const ALLE: [Ton; 79] = [
        Ton::Schritt(Grund::Pflaster),
        Ton::Schritt(Grund::Platten),
        Ton::Schritt(Grund::Kies),
        Ton::Schritt(Grund::Gras),
        Ton::Schritt(Grund::Holz),
        Ton::Schloss,
        Ton::TuerAuf,
        Ton::TuerZu,
        Ton::Ladenglocke,
        Ton::Anlasser,
        Ton::MotorAus,
        Ton::Gang,
        Ton::Bremse,
        Ton::Hupe,
        Ton::Wagentuer,
        Ton::Muenzen,
        Ton::Papier,
        Ton::AuftragNeu,
        Ton::AuftragFertig,
        Ton::Klick,
        Ton::Schublade,
        Ton::GlockeGross,
        Ton::GlockeKlein,
        Ton::Amsel,
        Ton::Spatz,
        Ton::Buchfink,
        Ton::Meise,
        Ton::Taube,
        Ton::Segler,
        Ton::Grille,
        Ton::Hahn,
        Ton::Hund,
        Ton::Ente,
        Ton::Amboss,
        Ton::Lokpfiff,
        Ton::Bahnklingel,
        Ton::Bahntuer,
        Ton::Bahnbremse,
        Ton::Peitsche,
        Ton::Wiehern,
        Ton::Gruss,
        Ton::Huf,
        Ton::TickKlein,
        Ton::TickMittel,
        Ton::TickGross,
        Ton::Uhrschlag,
        Ton::Kuckuck,
        Ton::Zunge,
        Ton::Schraube,
        Ton::Pinzette,
        Ton::Einsetzen,
        Ton::Falsch,
        Ton::Aufziehen,
        Ton::Pinsel,
        Ton::Deckel,
        // (new ones at the end: a tone's chance goes by its place, so the others stay as they are)
        Ton::Absprung,
        Ton::Landung(Grund::Pflaster),
        Ton::Landung(Grund::Platten),
        Ton::Landung(Grund::Kies),
        Ton::Landung(Grund::Gras),
        Ton::Landung(Grund::Holz),
        Ton::Kanone,
        Ton::Einschlag,
        Ton::Mg,
        Ton::Gurt,
        Ton::Abpraller,
        Ton::Panzertreffer,
        Ton::KetteRiss,
        Ton::Stichflamme,
        Ton::Explosion,
        Ton::Aufschlag,
        Ton::Maschinenkanone,
        Ton::Raketenstart,
        Ton::Blech,
        Ton::Glas,
        Ton::Autohupe(0),
        Ton::Autohupe(1),
        Ton::Autohupe(2),
        Ton::Autohupe(3),
    ];

    /// its place in ALLE
    pub fn platz(self) -> usize {
        Ton::ALLE.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// the name of its files, what it is (liste.txt), its length (ms), how many variants
    pub fn angaben(self) -> (&'static str, &'static str, u32, u32) {
        match self {
            Ton::Schritt(Grund::Pflaster) => ("schritt_pflaster", "ein Schritt auf Pflaster: die Ferse mit Nägeln auf Stein, dann die Sohle", 210, 6),
            Ton::Schritt(Grund::Platten) => ("schritt_platten", "ein Schritt auf Gehwegplatten: glatter und weicher als auf Pflaster", 210, 6),
            Ton::Schritt(Grund::Kies) => ("schritt_kies", "ein Schritt auf Kies: viele Körner knirschen", 300, 6),
            Ton::Schritt(Grund::Gras) => ("schritt_gras", "ein Schritt im Gras: ein dumpfer Tritt, Halme rascheln", 260, 5),
            Ton::Schritt(Grund::Holz) => ("schritt_holz", "ein Schritt auf Dielen: hohl, das Holz klingt nach", 280, 6),
            Ton::Schloss => ("schloss", "der Schlüssel im Schloss der Ladentür, der Riegel geht zurück", 900, 2),
            Ton::TuerAuf => ("tuer_auf", "die Ladentür geht auf: die Falle, die Angeln knarren leise", 1000, 3),
            Ton::TuerZu => ("tuer_zu", "die Ladentür fällt zu: Knarren, der Schlag, die Scheibe klirrt, die Falle", 1100, 3),
            Ton::Ladenglocke => ("ladenglocke", "die Glocke der Ladentür an ihrer Feder", 1900, 3),
            Ton::Anlasser => ("anlasser", "der Wagen wird angekurbelt: drei Umdrehungen, die ersten Zündungen", 1700, 2),
            Ton::MotorAus => ("motor_aus", "der Motor läuft aus, ein letzter Seufzer", 1100, 2),
            Ton::Gang => ("gangwechsel", "der Gangwechsel: Zahnräder kratzen kurz, der Hebel rastet ein", 330, 4),
            Ton::Bremse => ("bremse", "die Bremse des Wagens quietscht leise", 750, 3),
            Ton::Hupe => ("hupe", "die Ballhupe: ein Druck auf den Gummiball, dann zieht er Luft", 620, 3),
            Ton::Wagentuer => ("wagentuer", "die Tür des Wagens", 320, 2),
            Ton::Muenzen => ("muenzen", "Münzen fallen in die Hand", 650, 4),
            Ton::Papier => ("papier", "eine Meldung: ein Blatt Papier", 320, 4),
            Ton::AuftragNeu => ("auftrag_neu", "ein neuer Auftrag: zwei Töne einer Taschenuhr mit Schlagwerk", 1300, 1),
            Ton::AuftragFertig => ("auftrag_fertig", "ein Auftrag ist erledigt: drei Töne aufwärts", 1700, 1),
            Ton::Klick => ("menue", "das Menü: das Klicken einer Uhrenkrone", 70, 3),
            Ton::Schublade => ("schublade", "eine Schublade des Schranks: Holz gleitet, Kleinteile klappern", 700, 3),
            Ton::GlockeGross => ("glocke_gross", "die große Glocke der Stadtkirche, ein Schlag", 9500, 1),
            Ton::GlockeKlein => ("glocke_klein", "die kleine Glocke der Stadtkirche, ein Schlag (das Abendläuten)", 6500, 1),
            Ton::Amsel => ("amsel", "eine Amsel: eine geflötete Strophe", 2300, 6),
            Ton::Spatz => ("spatz", "ein Spatz tschilpt", 190, 6),
            Ton::Buchfink => ("buchfink", "ein Buchfink: der abfallende Schlag mit dem Schnörkel am Ende", 2300, 3),
            Ton::Meise => ("meise", "eine Kohlmeise: zizibäh", 1300, 4),
            Ton::Taube => ("taube", "eine Taube auf dem Dach gurrt", 2500, 3),
            Ton::Segler => ("mauersegler", "ein Mauersegler über den Dächern: srii", 1300, 5),
            Ton::Grille => ("grille", "eine Grille im Gras", 1100, 3),
            Ton::Hahn => ("hahn", "ein Hahn, weit weg", 2100, 2),
            Ton::Hund => ("hund", "ein Hund bellt, weit weg", 900, 3),
            Ton::Ente => ("ente", "eine Ente auf dem Fluss", 900, 3),
            Ton::Amboss => ("amboss", "ein Schlag auf den Amboss", 900, 5),
            Ton::Lokpfiff => ("lokpfiff", "der Pfiff einer Dampflok", 1700, 2),
            Ton::Bahnklingel => ("bahnklingel", "die Fußglocke der Straßenbahn, zwei Schläge", 1500, 3),
            Ton::Bahntuer => ("bahntuer", "die Schiebetür der Straßenbahn", 900, 2),
            Ton::Bahnbremse => ("bahnbremse", "die Straßenbahn bremst: ein tiefes Quietschen", 1100, 3),
            Ton::Peitsche => ("peitsche", "eine Peitsche knallt", 380, 3),
            Ton::Wiehern => ("wiehern", "ein Pferd wiehert", 1700, 3),
            Ton::Gruss => ("gruss", "jemand grüßt: gemurmelt, keine Wörter", 560, 8),
            Ton::Huf => ("huf", "ein Huf auf Pflaster", 130, 6),
            Ton::TickKlein => ("tick_klein", "das Ticken einer Taschenuhr", 45, 2),
            Ton::TickMittel => ("tick_mittel", "das Ticken einer Kaminuhr", 80, 2),
            Ton::TickGross => ("tick_gross", "das Ticken einer Standuhr", 200, 2),
            Ton::Uhrschlag => ("uhrschlag", "der Schlag einer Kaminuhr auf ihre Tonfeder", 2600, 1),
            Ton::Kuckuck => ("kuckuck", "der Ruf der Kuckucksuhr", 1250, 1),
            Ton::Zunge => ("spieluhr_zunge", "eine Zunge vom Kamm der Spieluhr", 1600, 1),
            Ton::Schraube => ("schraube", "der Schraubenzieher dreht eine kleine Schraube", 650, 4),
            Ton::Pinzette => ("pinzette", "die Pinzette fasst ein Teil", 90, 4),
            Ton::Einsetzen => ("einsetzen", "ein Teil sitzt", 220, 3),
            Ton::Falsch => ("falsch", "ein Teil passt nicht: zweimal stumpf", 300, 3),
            Ton::Aufziehen => ("aufziehen", "die Feder wird aufgezogen: die Klinke klickt über das Sperrrad", 560, 4),
            Ton::Pinsel => ("pinsel", "ein Pinsel wischt den Schmutz ab", 420, 3),
            Ton::Deckel => ("deckel", "der Deckel eines Gehäuses springt auf oder schnappt zu", 240, 3),
            Ton::Absprung => ("absprung", "die Figur stößt sich zum Sprung ab: die Sohlen scharren, die Weste fliegt auf", 260, 4),
            Ton::Abpraller => ("abpraller", "eine Granate prallt ab: der helle Schlag auf Stahl, das Geschoss jault davon", 1700, 3),
            Ton::Panzertreffer => ("panzertreffer", "eine Granate im Panzer: ein harter Schlag, der Stahl dröhnt nach", 1900, 3),
            Ton::KetteRiss => ("kette_riss", "eine Kette reißt: ein Knall, die Glieder rasseln zu Boden", 1500, 2),
            Ton::Stichflamme => ("stichflamme", "Pulver brennt ab: ein Fauchen, das anschwillt und abreißt", 2600, 2),
            Ton::Explosion => ("explosion", "ein Panzer fliegt in die Luft: der Schlag, das Grollen, Trümmer fallen", 4600, 2),
            Ton::Aufschlag => ("aufschlag", "ein Turm schlägt auf: elf Tonnen Stahl auf Pflaster", 1700, 2),
            Ton::Maschinenkanone => ("maschinenkanone", "ein Schuss einer Maschinenkanone: hart und kurz, ein trockener Nachhall", 420, 4),
            Ton::Raketenstart => ("raketenstart", "eine Rakete verlässt ihr Rohr: ein Fauchen, das sich entfernt", 1900, 3),
            Ton::Blech => ("blech", "das Blech eines Autos gibt nach: es knautscht, knackt und ächzt", 900, 5),
            Ton::Glas => ("glas", "die Scheiben eines Autos brechen: ein Schlag, die Krümel rieseln", 1100, 4),
            Ton::Autohupe(0) => ("autohupe_klein", "die Hupe eines kleinen Wagens: ein einzelner heller Ton", 420, 1),
            Ton::Autohupe(1) => ("autohupe", "die Hupe eines Wagens: zwei Töne, eine Terz auseinander", 460, 1),
            Ton::Autohupe(2) => ("autohupe_transporter", "die Hupe eines Transporters: zwei Töne, tiefer", 480, 1),
            Ton::Autohupe(_) => ("autohupe_laster", "das Horn eines Lastwagens: drei tiefe Töne aus Luft", 720, 1),
            Ton::Kanone => ("kanone", "die Kanone des Tigers: der Knall, der Druck, das Grollen zwischen den Häusern", 3200, 2),
            Ton::Einschlag => ("einschlag", "das Geschoss schlägt ein: der Schlag, Steine fallen", 2300, 2),
            Ton::Mg => ("mg", "ein Schuss des Maschinengewehrs: trocken und hell, ein kurzes Echo", 260, 5),
            Ton::Gurt => ("gurt", "ein neuer Gurt: der Deckel auf, der Gurt hinein, zu, durchgeladen", 2600, 2),
            Ton::Landung(Grund::Pflaster) => ("landung_pflaster", "beide Füße landen auf Pflaster: zwei Absätze kurz nacheinander, das Gewicht dumpf darunter", 420, 4),
            Ton::Landung(Grund::Platten) => ("landung_platten", "beide Füße landen auf Gehwegplatten", 420, 4),
            Ton::Landung(Grund::Kies) => ("landung_kies", "beide Füße landen im Kies: er spritzt weg", 480, 4),
            Ton::Landung(Grund::Gras) => ("landung_gras", "beide Füße landen im Gras: weich und dumpf", 420, 4),
            Ton::Landung(Grund::Holz) => ("landung_holz", "beide Füße landen auf Dielen: der ganze Boden dröhnt", 620, 4),
        }
    }

    pub fn varianten(self) -> u32 {
        self.angaben().3
    }
}

// ---------------------------------------------------------------- the workbench of sounds

/// e^-x for x >= 0 (1 / (1 + x/1024))^1024: one division, ten products
pub fn abfall(x: f64) -> f64 {
    let mut y = 1.0 / (1.0 + x * (1.0 / 1024.0));
    for _ in 0..10 {
        y *= y;
    }
    y
}

/// 0 at 0, 1 at 1, flat at both
pub fn sanft(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// a soft limit at 1
pub fn weich(x: f64) -> f64 {
    x / (1.0 + x.abs())
}

/// a sine by its phase in turns (Bhaskara's, 0.16 % off: enough for a tone with other sounds around it)
pub fn sinus(phase: f64) -> f64 {
    let p = phase - phase as i64 as f64;
    let (x, s) = if p < 0.5 { (p * 2.0, 1.0) } else { (p * 2.0 - 1.0, -1.0) };
    let q = 4.0 * x * (1.0 - x);
    s * 4.0 * q / (5.0 - q)
}

fn proben(ms: f64) -> usize {
    (ms * (SR * 0.001)) as usize
}

/// what a filter lets through
#[derive(Clone, Copy)]
enum Was {
    Tief,
    Band,
    Hoch,
}

/// filtered noise: from `at` for `len` (ms), the corner from f0 to f1, the damping q (2 dull .. 0.1 ringing), the attack
/// (ms), how fast it dies (0: not), its gain
struct Rausch {
    at: f64,
    len: f64,
    was: Was,
    f0: f64,
    f1: f64,
    q: f64,
    an: f64,
    ab: f64,
    g: f64,
}

/// a tone gliding from f0 to f1 with harmonics (ober: the share of the 2nd and 3rd)
struct Gleit {
    at: f64,
    len: f64,
    f0: f64,
    f1: f64,
    ober: f64,
    an: f64,
    ab: f64,
    g: f64,
}

/// a point of a whistled line: when (ms), how high (Hz), how loud
type Punkt = (f64, f64, f64);

/// the first two formants (Hz) of a few vowels: a, e, i, o, u, ö, schwa
pub const VOKALE: [(f64, f64); 7] = [(730.0, 1180.0), (450.0, 1950.0), (300.0, 2250.0), (460.0, 820.0), (330.0, 720.0), (440.0, 1480.0), (520.0, 1450.0)];

struct Blatt {
    v: Vec<f64>,
    rng: Pcg32,
}

impl Blatt {
    fn neu(ms: u32, seed: u64) -> Blatt {
        Blatt { v: vec![0.0; proben(ms as f64)], rng: Pcg32::derive(0x1912, seed) }
    }

    fn zw(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.rng.f64()
    }

    /// ringing modes struck at once: (frequency, the time to 1/e in ms, gain) each, all times `k` in pitch
    fn moden(&mut self, at: f64, g: f64, k: f64, m: &[(f64, f64, f64)]) -> &mut Blatt {
        let von = proben(at);
        for &(f, tau, gain) in m {
            let f = f * k;
            if f >= SR * 0.45 {
                continue;
            }
            let r = 1.0 / (1.0 + 1000.0 / (tau * SR));
            let (s, c) = sincos(core::f64::consts::TAU * f / SR);
            let (a, b) = (2.0 * r * c, r * r);
            let (mut y1, mut y2) = (g * gain * s, 0.0);
            // (until it is 60 dB down)
            let n = proben(tau * 7.0).min(self.v.len().saturating_sub(von));
            let ende = n / 8;
            for i in 0..n {
                let x = if i + ende >= n { sanft((n - i) as f64 / ende.max(1) as f64) } else { 1.0 };
                self.v[von + i] += y2 * x;
                let y = a * y1 - b * y2;
                y2 = y1;
                y1 = y;
            }
        }
        self
    }

    fn huelle(i: usize, n: usize, an: f64, ab: f64) -> f64 {
        let u = i as f64 / n as f64;
        let a = proben(an).max(1);
        let auf = if i < a { sanft(i as f64 / a as f64) } else { 1.0 };
        auf * abfall(ab * u) * sanft((1.0 - u) * 6.0)
    }

    fn rausch(&mut self, t: Rausch) -> &mut Blatt {
        let (von, n) = (proben(t.at), proben(t.len));
        let (mut tief, mut band) = (0.0f64, 0.0f64);
        for i in 0..n {
            let x = self.rng.f64() * 2.0 - 1.0;
            let Some(o) = self.v.get_mut(von + i) else { break };
            let fc = (t.f0 + (t.f1 - t.f0) * i as f64 / n as f64).clamp(20.0, SR / 7.0);
            let a = core::f64::consts::PI * fc / SR;
            let k = 2.0 * (a - a * a * a * (1.0 / 6.0));
            tief += k * band;
            let hoch = x - tief - t.q * band;
            band += k * hoch;
            let s = match t.was {
                Was::Tief => tief,
                Was::Band => band * t.q,
                Was::Hoch => hoch,
            };
            *o += t.g * Blatt::huelle(i, n, t.an, t.ab) * s;
        }
        self
    }

    fn gleit(&mut self, t: Gleit) -> &mut Blatt {
        let (von, n) = (proben(t.at), proben(t.len));
        let mut ph = 0.0;
        for i in 0..n {
            let Some(o) = self.v.get_mut(von + i) else { break };
            let f = t.f0 + (t.f1 - t.f0) * i as f64 / n as f64;
            *o += t.g * Blatt::huelle(i, n, t.an, t.ab) * (sinus(ph) + t.ober * (0.6 * sinus(2.0 * ph) + 0.4 * sinus(3.0 * ph)));
            ph += f / SR;
            ph -= ph as i64 as f64;
        }
        self
    }

    /// a whistled line through its points (frequency and level between them smooth), `ober` the share of the second
    /// harmonic, `hauch` breath beside it
    fn pfiff(&mut self, at: f64, g: f64, pts: &[Punkt], ober: f64, hauch: f64) -> &mut Blatt {
        let Some(&(t0, _, _)) = pts.first() else { return self };
        let Some(&(t1, _, _)) = pts.last() else { return self };
        let von = proben(at + t0);
        let n = proben(t1 - t0);
        let (mut ph, mut k, mut tief) = (0.0f64, 0usize, 0.0f64);
        for i in 0..n {
            let t = t0 + i as f64 * 1000.0 / SR;
            while k + 2 < pts.len() && t >= pts[k + 1].0 {
                k += 1;
            }
            let (a, b) = (pts[k], pts[k + 1]);
            let u = sanft((t - a.0) / (b.0 - a.0).max(1e-6));
            let f = a.1 + (b.1 - a.1) * u;
            let l = a.2 + (b.2 - a.2) * u;
            let r = self.rng.f64() * 2.0 - 1.0;
            let Some(o) = self.v.get_mut(von + i) else { break };
            tief += (r - tief) * 0.35;
            *o += g * l * (sinus(ph) + ober * sinus(2.0 * ph) + hauch * tief);
            ph += f / SR;
            ph -= ph as i64 as f64;
        }
        self
    }

    /// a voice: glottal pulses (f0) through two moving formants and a fixed third; points: (ms, f0, level, vowel of VOKALE)
    fn stimme(&mut self, at: f64, g: f64, groesse: f64, pts: &[(f64, f64, f64, usize)]) -> &mut Blatt {
        let (Some(a0), Some(z)) = (pts.first(), pts.last()) else { return self };
        let von = proben(at + a0.0);
        let n = proben(z.0 - a0.0);
        let mut s = Stimmband::neu();
        let mut k = 0usize;
        for i in 0..n {
            let t = a0.0 + i as f64 * 1000.0 / SR;
            while k + 2 < pts.len() && t >= pts[k + 1].0 {
                k += 1;
            }
            let (a, b) = (pts[k], pts[k + 1]);
            let u = sanft((t - a.0) / (b.0 - a.0).max(1e-6));
            let (va, vb) = (VOKALE[a.3 % 7], VOKALE[b.3 % 7]);
            let f = [(va.0 + (vb.0 - va.0) * u) * groesse, (va.1 + (vb.1 - va.1) * u) * groesse];
            let r = self.rng.f64() * 2.0 - 1.0;
            let y = s.probe(a.1 + (b.1 - a.1) * u, f, r);
            let Some(o) = self.v.get_mut(von + i) else { break };
            *o += g * (a.2 + (b.2 - a.2) * u) * y;
        }
        self
    }

    /// what was there so far once more after `ms`, `g` as loud
    fn echo(&mut self, ms: f64, g: f64) -> &mut Blatt {
        let d = proben(ms).max(1);
        for i in (d..self.v.len()).rev() {
            self.v[i] += self.v[i - d] * g;
        }
        self
    }

    fn treiben(&mut self, k: f64) -> &mut Blatt {
        for x in &mut self.v {
            *x = weich(*x * k);
        }
        self
    }

    /// without what is below 30 Hz, from 0 within a millisecond, to 0 within the last 12 ms, the loudest sample 1
    fn fertig(mut self) -> Vec<f32> {
        let n = self.v.len();
        let r = 1.0 - core::f64::consts::TAU * 30.0 / SR;
        let (mut x1, mut y1) = (0.0, 0.0);
        let (kopf, schwanz) = (48usize, proben(12.0));
        let mut spitze = 0.0f64;
        for (i, x) in self.v.iter_mut().enumerate() {
            let y = *x - x1 + r * y1;
            x1 = *x;
            y1 = y;
            let mut e = 1.0;
            if i < kopf {
                e = sanft(i as f64 / kopf as f64);
            }
            if i + schwanz >= n {
                e *= sanft((n - 1 - i) as f64 / schwanz as f64);
            }
            *x = y * e;
            spitze = spitze.max(x.abs());
        }
        let k = if spitze > 0.0 { 1.0 / spitze } else { 0.0 };
        self.v.iter().map(|x| (x * k) as f32).collect()
    }
}

/// a resonator of two poles (a mode driven by a signal): the frequency may move from sample to sample
#[derive(Clone, Copy, Debug, Default)]
pub struct Resonator {
    tief: f64,
    band: f64,
}

impl Resonator {
    /// the band around f (Hz), q the damping (0.1 narrow .. 1 wide)
    pub fn band(&mut self, x: f64, f: f64, q: f64) -> f64 {
        let a = core::f64::consts::PI * (f / SR).min(0.14);
        let k = 2.0 * (a - a * a * a * (1.0 / 6.0));
        self.tief += k * self.band;
        let hoch = x - self.tief - q * self.band;
        self.band += k * hoch;
        self.band * q
    }

    /// what is below f
    pub fn tief(&mut self, x: f64, f: f64, q: f64) -> f64 {
        self.band(x, f, q);
        self.tief
    }
}

/// the throat of a voice: pulses, two moving formants, a third
#[derive(Clone, Debug)]
pub struct Stimmband {
    ph: f64,
    f: [Resonator; 3],
    alt: f64,
}

impl Stimmband {
    pub fn neu() -> Stimmband {
        Stimmband { ph: 0.0, f: [Resonator::default(); 3], alt: 0.0 }
    }

    /// the next sample: pitch f0, formants f, a noise sample for the breath
    pub fn probe(&mut self, f0: f64, f: [f64; 2], rausch: f64) -> f64 {
        self.ph += f0 / SR;
        self.ph -= self.ph as i64 as f64;
        // (a glottal pulse: opens over 40 % of the turn, shuts within 16 %, its slope is what is heard)
        let p = self.ph;
        let puls = if p < 0.4 {
            sanft(p / 0.4)
        } else if p < 0.56 {
            1.0 - sanft((p - 0.4) / 0.16)
        } else {
            0.0
        };
        let x = (puls - self.alt) * 12.0 + rausch * 0.035;
        self.alt = puls;
        self.f[0].band(x, f[0], 0.16) + 0.55 * self.f[1].band(x, f[1], 0.09) + 0.2 * self.f[2].band(x, 2700.0, 0.08)
    }
}

// ---------------------------------------------------------------- the sounds

/// the modes of a bell of this strike tone (Hz), `lang` its hum's time to 1/e (ms): hum, prime, tierce, quint, nominal and
/// above, each as a pair a little apart (a bell is never round: it beats)
fn glocke(b: &mut Blatt, at: f64, f: f64, lang: f64, g: f64) {
    for &(r, t, a) in &[(0.5, 1.0, 0.55), (1.0, 0.62, 0.8), (1.19, 0.5, 0.75), (1.5, 0.28, 0.35), (2.0, 0.34, 1.0), (2.52, 0.18, 0.3), (2.67, 0.16, 0.3), (3.01, 0.15, 0.4), (4.1, 0.1, 0.28), (5.4, 0.06, 0.16), (6.8, 0.04, 0.1)] {
        b.moden(at, g * a * 0.55, 1.0, &[(f * r * 0.9992, lang * t, 1.0)]);
        b.moden(at, g * a * 0.45, 1.0, &[(f * r * 1.0011, lang * t * 0.93, 1.0)]);
    }
    // the clapper
    b.rausch(Rausch { at, len: 28.0, was: Was::Band, f0: 2600.0, f1: 1500.0, q: 0.9, an: 0.3, ab: 5.0, g: 0.5 * g });
}

/// a small click of metal: two high modes and a breath of noise
fn klick(b: &mut Blatt, at: f64, f: f64, g: f64) {
    b.moden(at, g, 1.0, &[(f, 4.0, 1.0), (f * 1.83, 2.4, 0.6), (f * 0.47, 5.0, 0.35)]);
    b.rausch(Rausch { at, len: 7.0, was: Was::Band, f0: f * 1.2, f1: f, q: 0.8, an: 0.2, ab: 5.0, g: 0.7 * g });
}

fn schritt(b: &mut Blatt, grund: Grund) {
    let k = b.zw(0.92, 1.09);
    // (from the heel to the sole)
    let rollen = b.zw(62.0, 88.0);
    match grund {
        Grund::Pflaster => {
            b.moden(0.0, 0.5, k, &[(128.0, 18.0, 0.42), (930.0, 9.0, 0.9), (1720.0, 7.0, 0.85), (2950.0, 5.0, 0.6), (4300.0, 3.0, 0.3)]);
            b.rausch(Rausch { at: 0.0, len: 20.0, was: Was::Band, f0: 2900.0 * k, f1: 1700.0, q: 0.8, an: 0.3, ab: 5.0, g: 1.5 });
            let g = b.zw(0.55, 0.9);
            b.rausch(Rausch { at: rollen, len: 55.0, was: Was::Band, f0: 1700.0 * k, f1: 800.0, q: 1.1, an: 3.0, ab: 4.0, g });
            b.moden(rollen, 0.2, k, &[(240.0, 14.0, 0.7), (760.0, 8.0, 0.8), (1380.0, 6.0, 0.6)]);
            // (a grain of sand between sole and stone)
            let at = rollen + b.zw(20.0, 45.0);
            b.rausch(Rausch { at, len: 35.0, was: Was::Band, f0: 4200.0, f1: 3300.0, q: 0.7, an: 8.0, ab: 2.0, g: 0.12 });
        }
        Grund::Platten => {
            b.moden(0.0, 0.5, k, &[(112.0, 22.0, 0.6), (640.0, 10.0, 0.8), (1130.0, 7.0, 0.4), (1900.0, 3.5, 0.12)]);
            b.rausch(Rausch { at: 0.0, len: 22.0, was: Was::Band, f0: 1000.0 * k, f1: 600.0, q: 0.8, an: 0.6, ab: 5.0, g: 0.45 });
            b.rausch(Rausch { at: rollen, len: 70.0, was: Was::Band, f0: 900.0 * k, f1: 600.0, q: 0.9, an: 6.0, ab: 3.0, g: 0.35 });
        }
        Grund::Kies => {
            b.moden(0.0, 0.3, k, &[(105.0, 24.0, 0.7), (210.0, 16.0, 0.6)]);
            b.rausch(Rausch { at: 0.0, len: 190.0, was: Was::Band, f0: 1900.0 * k, f1: 1300.0, q: 1.3, an: 10.0, ab: 2.6, g: 0.5 });
            for i in 0..58 {
                // (dense under the heel, thinner towards the toes, a few that roll on)
                let u = b.rng.f64();
                let at = 250.0 * u * u + i as f64 * 0.6;
                let f = b.zw(1500.0, 6200.0);
                let g = b.zw(0.15, 0.8) * (1.0 - at / 320.0);
                let len = b.zw(4.0, 11.0);
                b.rausch(Rausch { at, len, was: Was::Band, f0: f, f1: f * 0.8, q: 0.35, an: 0.3, ab: 4.0, g });
            }
        }
        Grund::Gras => {
            b.moden(0.0, 0.35, k, &[(90.0, 26.0, 0.7), (165.0, 18.0, 0.5)]);
            b.rausch(Rausch { at: 0.0, len: 150.0, was: Was::Band, f0: 800.0 * k, f1: 450.0, q: 1.1, an: 14.0, ab: 2.4, g: 0.8 });
            b.rausch(Rausch { at: 30.0, len: 200.0, was: Was::Band, f0: 3600.0 * k, f1: 2600.0, q: 1.2, an: 45.0, ab: 1.8, g: 0.3 });
            for _ in 0..9 {
                let at = b.zw(20.0, 190.0);
                let g = b.zw(0.08, 0.2);
                b.rausch(Rausch { at, len: 16.0, was: Was::Band, f0: 5200.0, f1: 4200.0, q: 0.8, an: 4.0, ab: 2.5, g });
            }
        }
        Grund::Holz => {
            b.moden(0.0, 0.5, k, &[(98.0, 40.0, 0.8), (176.0, 46.0, 0.9), (312.0, 32.0, 0.8), (545.0, 20.0, 0.6), (860.0, 11.0, 0.45), (1350.0, 6.0, 0.25)]);
            b.rausch(Rausch { at: 0.0, len: 16.0, was: Was::Band, f0: 1500.0 * k, f1: 700.0, q: 1.0, an: 0.6, ab: 5.0, g: 0.5 });
            b.moden(rollen, 0.22, k * 1.13, &[(140.0, 40.0, 1.0), (262.0, 30.0, 0.7), (480.0, 15.0, 0.4)]);
            b.rausch(Rausch { at: rollen, len: 40.0, was: Was::Band, f0: 900.0, f1: 600.0, q: 1.2, an: 5.0, ab: 4.0, g: 0.25 });
        }
    }
}

/// wood on wood or an iron hinge that turns slowly: stick and slip, a row of small clicks through resonances
fn knarren(b: &mut Blatt, at: f64, len: f64, f: f64, takt0: f64, takt1: f64, g: f64) {
    let mut t = 0.0;
    while t < len {
        let u = t / len;
        let a = sanft(u * 5.0) * sanft((1.0 - u) * 4.0);
        let k = b.zw(0.96, 1.05);
        b.moden(at + t, g * a, k, &[(f, 9.0, 1.0), (f * 2.1, 5.0, 0.6), (f * 3.4, 3.0, 0.3)]);
        t += (takt0 + (takt1 - takt0) * u) * b.zw(0.8, 1.25);
    }
}

/// a coin that rings: (its pitch) the modes of a small disc
fn muenze(b: &mut Blatt, at: f64, f: f64, g: f64) {
    b.moden(at, g, 1.0, &[(f, 55.0, 1.0), (f * 1.64, 40.0, 0.8), (f * 2.31, 24.0, 0.45), (f * 1.012, 50.0, 0.5)]);
    b.rausch(Rausch { at, len: 5.0, was: Was::Hoch, f0: 4000.0, f1: 4000.0, q: 1.4, an: 0.2, ab: 4.0, g: 0.3 * g });
}

fn vogel_amsel(b: &mut Blatt) {
    // five to seven fluted notes, each gliding a little, then a high twitter
    let mut t = 20.0;
    let mut f = b.zw(1700.0, 2300.0);
    let n = 5 + b.rng.below(3);
    for _ in 0..n {
        let len = b.zw(90.0, 260.0);
        let ziel = (f * b.zw(0.78, 1.3)).clamp(1450.0, 3000.0);
        let mitte = 0.5 * (f + ziel) * b.zw(0.94, 1.1);
        let l = b.zw(0.7, 1.0);
        b.pfiff(t, l, &[(0.0, f, 0.0), (18.0, f, 1.0), (0.5 * len, mitte, 0.9), (len - 22.0, ziel, 0.8), (len, ziel, 0.0)], 0.06, 0.02);
        t += len + b.zw(12.0, 70.0);
        f = (ziel * b.zw(0.85, 1.22)).clamp(1500.0, 2900.0);
        if t > 1650.0 {
            break;
        }
    }
    for _ in 0..4 + b.rng.below(4) {
        let a = b.zw(4300.0, 6800.0);
        let z = b.zw(3800.0, 6400.0);
        let len = b.zw(22.0, 48.0);
        b.pfiff(t, 0.28, &[(0.0, a, 0.0), (6.0, a, 1.0), (len - 6.0, z, 0.8), (len, z, 0.0)], 0.1, 0.05);
        t += len + b.zw(5.0, 26.0);
    }
}

fn bau(t: Ton, variante: u32) -> Vec<f32> {
    let (_, _, ms, _) = t.angaben();
    let mut blatt = Blatt::neu(ms, t.platz() as u64 * 64 + variante as u64);
    let b = &mut blatt;
    let v = variante as f64;
    match t {
        Ton::Schritt(g) => schritt(b, g),
        Ton::Absprung => {
            // (the soles scrape off, the cloth follows)
            let f = b.zw(1100.0, 1500.0);
            b.rausch(Rausch { at: 0.0, len: 90.0, was: Was::Band, f0: f, f1: f * 1.9, q: 0.8, an: 18.0, ab: 2.2, g: 0.8 });
            b.moden(0.0, 0.4, 1.0, &[(104.0, 20.0, 0.5), (210.0, 12.0, 0.3)]);
            b.rausch(Rausch { at: 50.0, len: 190.0, was: Was::Band, f0: 620.0, f1: 980.0, q: 0.6, an: 60.0, ab: 1.8, g: 0.35 });
        }
        Ton::Landung(g) => {
            // both feet, the second a little later, the weight under them, the cloth falls back
            schritt(b, g);
            let spaet = b.zw(12.0, 34.0);
            let k = b.zw(0.9, 1.08);
            let (tief, hart, f) = match g {
                Grund::Pflaster => (1.0, 1.2, 1900.0),
                Grund::Platten => (1.1, 0.8, 1100.0),
                Grund::Kies => (0.9, 1.1, 2600.0),
                Grund::Gras => (1.2, 0.45, 700.0),
                Grund::Holz => (1.7, 0.7, 900.0),
            };
            b.moden(spaet * 0.5, 0.5, k, &[(58.0, 62.0, 1.1 * tief), (88.0, 48.0, 1.2 * tief), (143.0, 30.0, 0.7 * tief)]);
            b.rausch(Rausch { at: spaet, len: 60.0, was: Was::Band, f0: f * k, f1: f * 0.6, q: 0.9, an: 0.8, ab: 4.0, g: hart });
            if g == Grund::Holz {
                b.moden(spaet, 0.5, k, &[(74.0, 120.0, 1.2), (121.0, 90.0, 0.8), (205.0, 55.0, 0.5)]);
            }
            b.rausch(Rausch { at: 60.0, len: 200.0, was: Was::Band, f0: 900.0, f1: 520.0, q: 0.6, an: 40.0, ab: 2.0, g: 0.16 });
        }
        Ton::Schloss => {
            let mut at = 10.0;
            for _ in 0..4 {
                let (f, g) = (b.zw(2600.0, 3600.0), b.zw(0.25, 0.5));
                klick(b, at, f, g);
                at += b.zw(35.0, 80.0);
            }
            b.rausch(Rausch { at: 250.0, len: 220.0, was: Was::Band, f0: 1400.0, f1: 2100.0, q: 0.6, an: 60.0, ab: 1.0, g: 0.18 });
            // (the bolt: iron into iron, the door's wood behind it)
            b.moden(500.0 + 30.0 * v, 1.0, 1.0, &[(640.0, 16.0, 0.9), (1480.0, 9.0, 0.7), (2550.0, 5.0, 0.4), (170.0, 30.0, 0.9)]);
            klick(b, 575.0 + 30.0 * v, 1900.0, 0.5);
        }
        Ton::TuerAuf => {
            klick(b, 4.0, 1500.0, 0.7);
            b.moden(26.0, 0.5, 1.0, &[(150.0, 35.0, 1.0), (330.0, 22.0, 0.5)]);
            knarren(b, 90.0, 640.0, 430.0 + 45.0 * v, 11.0, 24.0, 0.16);
            b.rausch(Rausch { at: 60.0, len: 800.0, was: Was::Tief, f0: 260.0, f1: 180.0, q: 1.4, an: 180.0, ab: 1.0, g: 0.5 });
        }
        Ton::TuerZu => {
            knarren(b, 0.0, 420.0, 400.0 + 40.0 * v, 20.0, 9.0, 0.12);
            let s = 560.0 + 20.0 * v;
            b.moden(s, 1.0, 1.0, &[(74.0, 60.0, 1.5), (132.0, 48.0, 1.0), (246.0, 30.0, 0.6), (520.0, 14.0, 0.3)]);
            b.rausch(Rausch { at: s, len: 60.0, was: Was::Tief, f0: 1400.0, f1: 300.0, q: 1.0, an: 0.8, ab: 5.0, g: 0.8 });
            // (the pane in its rebate)
            for i in 0..5 {
                let (f, at) = (b.zw(2500.0, 3900.0), s + 8.0 + i as f64 * b.zw(13.0, 22.0));
                b.moden(at, 0.16 / (1.0 + i as f64 * 0.6), 1.0, &[(f, 10.0, 1.0), (f * 1.7, 6.0, 0.5)]);
            }
            klick(b, s + 46.0, 1700.0, 0.55);
        }
        Ton::Ladenglocke => {
            let k = 1.0 + 0.006 * v;
            let (mut t, mut g) = (6.0, 1.0);
            for _ in 0..9 {
                b.moden(t, g, k, &[(2140.0, 330.0, 0.8), (2153.0, 300.0, 0.5), (5120.0, 120.0, 0.5), (8450.0, 50.0, 0.25), (3480.0, 90.0, 0.2)]);
                t += b.zw(82.0, 150.0);
                g *= b.zw(0.62, 0.86);
            }
        }
        Ton::Anlasser => {
            // three half turns of the crank: the ratchet, a wheeze, then the cylinders catch
            let mut t = 0.0;
            for i in 0..3 {
                b.rausch(Rausch { at: t, len: 230.0, was: Was::Band, f0: 240.0, f1: 460.0, q: 0.8, an: 90.0, ab: 1.0, g: 0.8 });
                for j in 0..6 {
                    let f = b.zw(1100.0, 1400.0);
                    klick(b, t + 20.0 + j as f64 * (34.0 - 3.0 * i as f64), f, 0.22);
                }
                t += 320.0 - 25.0 * i as f64;
            }
            let mut p = 130.0 - 8.0 * v;
            while t < 1600.0 {
                let g = b.zw(0.7, 1.0);
                b.moden(t, g, 1.0, &[(62.0, 34.0, 1.5), (118.0, 22.0, 0.9), (310.0, 9.0, 0.4)]);
                b.rausch(Rausch { at: t, len: 46.0, was: Was::Band, f0: 700.0, f1: 260.0, q: 1.0, an: 1.5, ab: 4.0, g: 0.6 * g });
                t += p;
                p = (p * 0.82).max(38.0);
            }
        }
        Ton::MotorAus => {
            let (mut t, mut p) = (0.0, 46.0 + 4.0 * v);
            while t < 620.0 {
                let g = 1.0 - t / 800.0;
                b.moden(t, g, 1.0, &[(58.0, 34.0, 1.5), (112.0, 22.0, 0.9), (290.0, 9.0, 0.35)]);
                b.rausch(Rausch { at: t, len: 42.0, was: Was::Band, f0: 560.0, f1: 220.0, q: 1.0, an: 2.0, ab: 4.0, g: 0.5 * g });
                t += p;
                p *= 1.2;
            }
            b.rausch(Rausch { at: 640.0, len: 400.0, was: Was::Band, f0: 900.0, f1: 300.0, q: 1.2, an: 30.0, ab: 2.5, g: 0.35 });
        }
        Ton::Gang => {
            let n = 7 + (variante % 3) as i32;
            for i in 0..n {
                let (f, g) = (b.zw(900.0, 1250.0), b.zw(0.2, 0.42));
                b.moden(6.0 + i as f64 * 13.0, g, 1.0, &[(f, 6.0, 1.0), (f * 1.9, 4.0, 0.7), (f * 3.1, 2.5, 0.3)]);
            }
            let s = 130.0 + b.zw(0.0, 30.0);
            let k = b.zw(0.94, 1.07);
            b.moden(s, 1.0, k, &[(165.0, 26.0, 1.1), (430.0, 14.0, 0.7), (1150.0, 8.0, 0.45), (2280.0, 4.0, 0.2)]);
        }
        Ton::Bremse => {
            let f = 1480.0 + 130.0 * v;
            let mut pts: Vec<Punkt> = vec![(0.0, f, 0.0)];
            for i in 1..14 {
                let l = b.zw(0.4, 1.0);
                pts.push((i as f64 * 52.0, f * (1.0 - 0.012 * i as f64) * b.zw(0.992, 1.008), l));
            }
            pts.push((740.0, f * 0.82, 0.0));
            b.pfiff(0.0, 0.6, &pts, 0.35, 0.2);
            b.rausch(Rausch { at: 0.0, len: 740.0, was: Was::Band, f0: 900.0, f1: 500.0, q: 1.2, an: 120.0, ab: 0.8, g: 0.5 });
        }
        Ton::Hupe => {
            // the reed of a bulb horn: a buzz through its trumpet, the pitch sinks as the air goes; then the ball draws
            let f = 262.0 - 9.0 * v;
            let mut ph = 0.0;
            let (mut r1, mut r2) = (Resonator::default(), Resonator::default());
            let n = proben(330.0 + 30.0 * v);
            for i in 0..n {
                let u = i as f64 / n as f64;
                let a = sanft(u * 18.0) * sanft((1.0 - u) * 5.0);
                let fi = f * (1.0 + 0.05 * sanft(u * 8.0) - 0.16 * sanft(u * 1.6 - 0.6));
                ph += fi / SR;
                ph -= ph as i64 as f64;
                let x = weich(6.0 * sinus(ph)) + 0.3 * weich(4.0 * sinus(2.0 * ph + 0.1));
                let y = x * 0.35 + 1.1 * r1.band(x, 880.0, 0.25) + 0.7 * r2.band(x, 1750.0, 0.2);
                b.v[i] += a * y;
            }
            let z = 400.0 + 30.0 * v;
            b.rausch(Rausch { at: z, len: 170.0, was: Was::Band, f0: 900.0, f1: 1500.0, q: 0.7, an: 40.0, ab: 1.0, g: 0.16 });
            b.gleit(Gleit { at: z, len: 120.0, f0: f * 1.42, f1: f * 1.5, ober: 0.6, an: 25.0, ab: 1.0, g: 0.06 });
        }
        Ton::Autohupe(n) => {
            // (a membrane that a coil or air beats against its seat: a hard buzz with many overtones; a lorry's come up more slowly out of their pipes)
            let (toene, lang, an, ab): (&[f64], f64, f64, f64) = match n {
                0 => (&[466.0], 400.0, 60.0, 14.0),
                1 => (&[415.0, 523.0], 440.0, 60.0, 14.0),
                2 => (&[349.0, 440.0], 460.0, 50.0, 13.0),
                _ => (&[155.0, 196.0, 233.0], 700.0, 14.0, 9.0),
            };
            let zahl = proben(lang);
            for (k, f) in toene.iter().enumerate() {
                let mut ph = 0.13 * k as f64;
                let mut r = [Resonator::default(); 2];
                for i in 0..zahl {
                    let u = i as f64 / zahl as f64;
                    let a = sanft(u * an) * sanft((1.0 - u) * ab);
                    ph += f * (1.0 - 0.012 * sanft(1.0 - u * an)) / SR;
                    ph -= ph as i64 as f64;
                    let x = weich(4.5 * sinus(ph) + 1.2 * sinus(2.0 * ph + 0.2));
                    b.v[i] += a * (0.30 * x + 0.9 * r[0].band(x, 1650.0, 0.3) + 0.5 * r[1].band(x, 2900.0, 0.25)) / toene.len() as f64;
                }
            }
        }
        Ton::Kanone => {
            // (the crack, the blast that falls in pitch, the rumble off the houses, the case thrown out)
            b.rausch(Rausch { at: 0.0, len: 90.0, was: Was::Hoch, f0: 2600.0, f1: 900.0, q: 0.8, an: 0.3, ab: 6.0, g: 1.1 });
            b.gleit(Gleit { at: 0.0, len: 520.0, f0: 96.0 + 6.0 * v, f1: 31.0, ober: 0.5, an: 1.0, ab: 4.2, g: 1.9 });
            b.rausch(Rausch { at: 2.0, len: 900.0, was: Was::Tief, f0: 900.0, f1: 110.0, q: 0.7, an: 1.0, ab: 5.0, g: 2.6 });
            for (at, g) in [(190.0, 0.55), (410.0, 0.40), (760.0, 0.26)] {
                b.rausch(Rausch { at: at + 25.0 * v, len: 1700.0, was: Was::Tief, f0: 380.0, f1: 70.0, q: 0.7, an: 45.0, ab: 4.0, g });
            }
            b.moden(980.0 + 40.0 * v, 0.10, 1.0, &[(1180.0, 260.0, 1.0), (2650.0, 170.0, 0.7), (4100.0, 90.0, 0.4)]);
        }
        Ton::Maschinenkanone => {
            b.rausch(Rausch { at: 0.0, len: 45.0, was: Was::Hoch, f0: 2100.0 + 150.0 * v, f1: 1000.0, q: 0.8, an: 0.2, ab: 5.5, g: 1.1 });
            b.gleit(Gleit { at: 0.0, len: 130.0, f0: 150.0 + 8.0 * v, f1: 52.0, ober: 0.5, an: 0.4, ab: 4.6, g: 1.5 });
            b.rausch(Rausch { at: 1.0, len: 170.0, was: Was::Tief, f0: 1200.0, f1: 200.0, q: 0.7, an: 0.5, ab: 5.0, g: 1.6 });
            b.moden(30.0, 0.12, 1.0 + 0.03 * v, &[(980.0, 24.0, 1.0), (2300.0, 12.0, 0.6)]);
            b.rausch(Rausch { at: 80.0 + 8.0 * v, len: 320.0, was: Was::Tief, f0: 520.0, f1: 130.0, q: 0.7, an: 20.0, ab: 4.2, g: 0.35 });
        }
        Ton::Raketenstart => {
            b.rausch(Rausch { at: 0.0, len: 110.0, was: Was::Hoch, f0: 1800.0, f1: 2600.0, q: 0.7, an: 2.0, ab: 3.5, g: 0.8 });
            b.rausch(Rausch { at: 0.0, len: 1800.0, was: Was::Band, f0: 900.0 + 80.0 * v, f1: 260.0, q: 0.5, an: 25.0, ab: 3.0, g: 1.9 });
            b.rausch(Rausch { at: 10.0, len: 1500.0, was: Was::Tief, f0: 380.0, f1: 110.0, q: 0.7, an: 30.0, ab: 3.2, g: 1.4 });
        }
        Ton::Abpraller => {
            b.rausch(Rausch { at: 0.0, len: 60.0, was: Was::Hoch, f0: 3000.0, f1: 1500.0, q: 0.8, an: 0.2, ab: 6.0, g: 1.0 });
            b.moden(0.0, 1.0, 1.0 + 0.05 * v, &[(620.0, 260.0, 1.0), (1370.0, 190.0, 0.9), (2410.0, 120.0, 0.7), (3820.0, 70.0, 0.5), (5300.0, 40.0, 0.3)]);
            // (it whines away, tumbling)
            let f = 2300.0 + 260.0 * v;
            let mut pts: Vec<Punkt> = vec![(30.0, f * 1.25, 0.0)];
            for i in 1..22 {
                let u = i as f64 / 22.0;
                pts.push((30.0 + 1300.0 * u, f * (1.25 - 0.75 * u) * b.zw(0.985, 1.015), (1.0 - u) * b.zw(0.45, 1.0)));
            }
            pts.push((1380.0, f * 0.48, 0.0));
            b.pfiff(0.0, 0.5, &pts, 0.25, 0.25);
        }
        Ton::Panzertreffer => {
            b.rausch(Rausch { at: 0.0, len: 80.0, was: Was::Hoch, f0: 2200.0, f1: 800.0, q: 0.8, an: 0.3, ab: 5.5, g: 1.2 });
            b.gleit(Gleit { at: 0.0, len: 300.0, f0: 130.0, f1: 42.0, ober: 0.5, an: 0.6, ab: 4.0, g: 1.5 });
            b.moden(0.0, 1.0, 1.0 + 0.04 * v, &[(96.0, 420.0, 1.3), (187.0, 330.0, 1.0), (344.0, 240.0, 0.8), (713.0, 150.0, 0.6), (1490.0, 80.0, 0.4), (2730.0, 40.0, 0.25)]);
            b.rausch(Rausch { at: 4.0, len: 420.0, was: Was::Tief, f0: 1100.0, f1: 140.0, q: 0.7, an: 1.0, ab: 5.0, g: 1.4 });
        }
        Ton::KetteRiss => {
            b.rausch(Rausch { at: 0.0, len: 60.0, was: Was::Hoch, f0: 2600.0, f1: 1100.0, q: 0.8, an: 0.2, ab: 6.0, g: 1.0 });
            b.moden(0.0, 1.0, 1.0, &[(210.0, 90.0, 1.0), (540.0, 60.0, 0.8), (1330.0, 35.0, 0.5)]);
            let mut t = 90.0;
            for i in 0..22 {
                let (f, g) = (b.zw(320.0, 900.0), b.zw(0.25, 0.7) * (1.0 - i as f64 * 0.028));
                b.moden(t, g, 1.0, &[(f, 34.0, 1.0), (f * 2.4, 18.0, 0.6), (f * 4.1, 9.0, 0.3)]);
                t += b.zw(22.0, 74.0);
            }
            b.rausch(Rausch { at: 700.0, len: 300.0, was: Was::Tief, f0: 600.0, f1: 150.0, q: 0.7, an: 6.0, ab: 4.5, g: 0.6 });
        }
        Ton::Stichflamme => {
            b.rausch(Rausch { at: 0.0, len: 2200.0, was: Was::Band, f0: 380.0, f1: 900.0 + 80.0 * v, q: 0.5, an: 420.0, ab: 1.6, g: 1.5 });
            b.rausch(Rausch { at: 0.0, len: 2400.0, was: Was::Tief, f0: 240.0, f1: 150.0, q: 0.7, an: 260.0, ab: 1.8, g: 1.5 });
            b.rausch(Rausch { at: 60.0, len: 1500.0, was: Was::Hoch, f0: 2400.0, f1: 3600.0, q: 0.7, an: 500.0, ab: 2.2, g: 0.35 });
            for _ in 0..14 {
                let (at, f, g) = (b.zw(120.0, 2100.0), b.zw(700.0, 2600.0), b.zw(0.08, 0.3));
                klick(b, at, f, g);
            }
        }
        Ton::Explosion => {
            b.rausch(Rausch { at: 0.0, len: 120.0, was: Was::Hoch, f0: 2400.0, f1: 600.0, q: 0.8, an: 0.3, ab: 5.0, g: 1.1 });
            b.gleit(Gleit { at: 0.0, len: 1100.0, f0: 74.0 + 5.0 * v, f1: 22.0, ober: 0.5, an: 1.0, ab: 3.6, g: 2.3 });
            b.rausch(Rausch { at: 2.0, len: 1700.0, was: Was::Tief, f0: 760.0, f1: 70.0, q: 0.7, an: 2.0, ab: 4.2, g: 3.0 });
            for (at, g) in [(260.0, 0.9), (620.0, 0.62), (1150.0, 0.42), (1900.0, 0.26)] {
                b.rausch(Rausch { at: at + 35.0 * v, len: 2300.0, was: Was::Tief, f0: 300.0, f1: 55.0, q: 0.7, an: 70.0, ab: 3.6, g });
            }
            let mut t = 900.0;
            for _ in 0..22 {
                let (f, g) = (b.zw(400.0, 1900.0), b.zw(0.05, 0.26));
                b.moden(t, g, 1.0, &[(f, 40.0, 1.0), (f * 2.6, 20.0, 0.6), (f * 4.4, 10.0, 0.3)]);
                t += b.zw(40.0, 210.0);
            }
        }
        Ton::Blech => {
            // (the sheet buckles in jerks: each a dull clap of the panel, cracks of its folds; under it a groan that goes down)
            b.rausch(Rausch { at: 0.0, len: 260.0, was: Was::Tief, f0: 900.0 + 120.0 * v, f1: 170.0, q: 0.7, an: 3.0, ab: 4.0, g: 1.1 });
            let mut t = 0.0;
            for i in 0..7 {
                let (f, g) = (b.zw(150.0, 330.0), b.zw(0.45, 1.0) / (1.0 + 0.28 * i as f64));
                b.moden(t, g, 1.0, &[(f, 46.0, 1.1), (f * 2.3, 30.0, 0.8), (f * 4.7, 18.0, 0.5), (f * 9.1, 8.0, 0.28)]);
                b.rausch(Rausch { at: t, len: 46.0, was: Was::Band, f0: 2100.0, f1: 900.0, q: 0.8, an: 0.5, ab: 4.5, g: 0.55 * g });
                t += b.zw(38.0, 120.0);
            }
            for _ in 0..12 {
                let (at, f, g) = (b.zw(20.0, 620.0), b.zw(1500.0, 3900.0), b.zw(0.06, 0.26));
                klick(b, at, f, g);
            }
            let f = 340.0 + 40.0 * v;
            let mut pts: Vec<Punkt> = vec![(60.0, f, 0.0)];
            for i in 1..12 {
                let l = b.zw(0.2, 0.9) * (1.0 - i as f64 / 13.0);
                pts.push((60.0 + 55.0 * i as f64, f * (1.0 - 0.028 * i as f64) * b.zw(0.97, 1.03), l));
            }
            pts.push((760.0, f * 0.62, 0.0));
            b.pfiff(0.0, 0.22, &pts, 0.6, 0.35);
        }
        Ton::Glas => {
            // (it cracks all at once, then the crumbs rain for a second)
            b.rausch(Rausch { at: 0.0, len: 70.0, was: Was::Hoch, f0: 3400.0, f1: 2200.0, q: 0.8, an: 0.3, ab: 5.0, g: 0.9 });
            b.moden(0.0, 0.5, 1.0 + 0.05 * v, &[(410.0, 22.0, 1.0), (1260.0, 14.0, 0.7), (3150.0, 9.0, 0.5)]);
            let mut t = 8.0;
            for i in 0..46 {
                let (f, g) = (b.zw(3900.0, 9200.0), b.zw(0.05, 0.34) * (1.0 - i as f64 / 52.0));
                b.moden(t, g, 1.0, &[(f, 16.0, 1.0), (f * 1.47, 9.0, 0.6)]);
                t += b.zw(3.0, 12.0) + 0.55 * i as f64;
            }
        }
        Ton::Aufschlag => {
            b.gleit(Gleit { at: 0.0, len: 340.0, f0: 92.0, f1: 30.0, ober: 0.5, an: 1.0, ab: 4.0, g: 1.9 });
            b.rausch(Rausch { at: 0.0, len: 420.0, was: Was::Tief, f0: 1300.0, f1: 130.0, q: 0.7, an: 0.8, ab: 5.0, g: 1.8 });
            b.moden(0.0, 1.0, 1.0 + 0.05 * v, &[(118.0, 380.0, 1.2), (263.0, 290.0, 0.9), (571.0, 170.0, 0.6), (1240.0, 80.0, 0.35)]);
            let mut t = 220.0;
            for i in 0..9 {
                let (f, g) = (b.zw(260.0, 900.0), b.zw(0.2, 0.5) / (1.0 + 0.3 * i as f64));
                b.moden(t, g, 1.0, &[(f, 60.0, 1.0), (f * 2.7, 28.0, 0.5)]);
                t += b.zw(60.0, 150.0);
            }
        }
        Ton::Mg => {
            b.rausch(Rausch { at: 0.0, len: 34.0, was: Was::Hoch, f0: 2300.0 + 220.0 * v, f1: 1300.0, q: 0.8, an: 0.2, ab: 5.0, g: 1.0 });
            b.gleit(Gleit { at: 0.0, len: 70.0, f0: 210.0 + 14.0 * v, f1: 85.0, ober: 0.4, an: 0.3, ab: 5.0, g: 0.9 });
            b.rausch(Rausch { at: 1.0, len: 90.0, was: Was::Tief, f0: 1500.0, f1: 320.0, q: 0.7, an: 0.4, ab: 5.5, g: 1.3 });
            // (the bolt, the echo)
            b.moden(22.0, 0.10, 1.0 + 0.03 * v, &[(1850.0, 16.0, 1.0), (3400.0, 9.0, 0.6)]);
            b.rausch(Rausch { at: 60.0 + 6.0 * v, len: 190.0, was: Was::Tief, f0: 700.0, f1: 200.0, q: 0.7, an: 14.0, ab: 4.5, g: 0.22 });
        }
        Ton::Gurt => {
            for (at, f, g) in [(40.0, 900.0, 0.7), (620.0, 620.0, 0.4), (1180.0, 740.0, 0.5), (1640.0, 520.0, 0.9), (2080.0, 1150.0, 0.8), (2230.0, 820.0, 1.0)] {
                b.moden(at + 18.0 * v, g, 1.0, &[(f, 22.0, 1.0), (f * 2.7, 11.0, 0.5), (f * 4.3, 6.0, 0.3)]);
            }
            for i in 0..9 {
                let (g, at) = (b.zw(0.05, 0.16), 700.0 + 44.0 * i as f64 + b.zw(0.0, 12.0));
                b.moden(at, g, 1.0, &[(2600.0, 8.0, 1.0), (4100.0, 5.0, 0.6)]);
            }
        }
        Ton::Einschlag => {
            b.rausch(Rausch { at: 0.0, len: 500.0, was: Was::Tief, f0: 1500.0, f1: 160.0, q: 0.7, an: 1.0, ab: 5.0, g: 2.0 });
            b.gleit(Gleit { at: 0.0, len: 260.0, f0: 120.0, f1: 45.0, ober: 0.4, an: 1.0, ab: 4.0, g: 1.2 });
            let mut t = 130.0;
            for _ in 0..16 {
                let (f, g) = (b.zw(500.0, 2300.0), b.zw(0.05, 0.28));
                b.moden(t, g, 1.0, &[(f, 14.0, 1.0), (f * 2.3, 7.0, 0.5)]);
                t += b.zw(35.0, 150.0);
            }
        }
        Ton::Wagentuer => {
            b.moden(0.0, 1.0, 1.0 + 0.05 * v, &[(105.0, 40.0, 1.3), (230.0, 24.0, 0.8), (610.0, 11.0, 0.4)]);
            klick(b, 18.0, 1350.0, 0.6);
            klick(b, 64.0, 2100.0, 0.25);
        }
        Ton::Muenzen => {
            let mut t = 8.0;
            for _ in 0..4 + variante as i32 {
                let (f, g) = (b.zw(4100.0, 6900.0), b.zw(0.4, 1.0));
                muenze(b, t, f, g);
                t += b.zw(35.0, 105.0);
            }
            b.rausch(Rausch { at: 0.0, len: 400.0, was: Was::Band, f0: 700.0, f1: 500.0, q: 1.3, an: 60.0, ab: 2.0, g: 0.12 });
        }
        Ton::Papier => {
            for _ in 0..15 {
                let (at, f, g) = (b.zw(0.0, 240.0), b.zw(2200.0, 5400.0), b.zw(0.2, 1.0));
                let (len, f1) = (b.zw(6.0, 30.0), f * b.zw(0.8, 1.2));
                b.rausch(Rausch { at, len, was: Was::Band, f0: f, f1, q: 0.9, an: 2.0, ab: 2.5, g });
            }
        }
        Ton::AuftragNeu => {
            for (at, f) in [(0.0, 1318.5), (210.0, 1046.5)] {
                b.moden(at, 0.8, 1.0, &[(f, 330.0, 1.0), (f * 2.74, 120.0, 0.28), (f * 5.2, 40.0, 0.1), (f * 1.003, 300.0, 0.4)]);
            }
        }
        Ton::AuftragFertig => {
            for (at, f) in [(0.0, 1046.5), (190.0, 1318.5), (380.0, 1568.0)] {
                b.moden(at, 0.8, 1.0, &[(f, 380.0, 1.0), (f * 2.74, 130.0, 0.26), (f * 5.2, 40.0, 0.1), (f * 1.003, 340.0, 0.4)]);
            }
        }
        Ton::Klick => klick(b, 0.0, 2100.0 + 170.0 * v, 1.0),
        Ton::Schublade => {
            b.moden(0.0, 0.4, 1.0, &[(190.0, 24.0, 1.0), (420.0, 14.0, 0.6)]);
            b.rausch(Rausch { at: 10.0, len: 430.0, was: Was::Band, f0: 420.0, f1: 720.0, q: 1.1, an: 90.0, ab: 0.8, g: 0.7 });
            for _ in 0..16 {
                let (at, f, g) = (b.zw(110.0, 560.0), b.zw(2400.0, 5200.0), b.zw(0.05, 0.22));
                b.moden(at, g, 1.0, &[(f, 8.0, 1.0), (f * 1.6, 5.0, 0.6)]);
            }
            b.moden(440.0 + 25.0 * v, 0.8, 1.0, &[(128.0, 40.0, 1.2), (285.0, 24.0, 0.7), (640.0, 10.0, 0.3)]);
        }
        Ton::GlockeGross => glocke(b, 0.0, 247.0, 4200.0, 1.0),
        Ton::GlockeKlein => glocke(b, 0.0, 370.0, 2900.0, 1.0),
        Ton::Amsel => vogel_amsel(b),
        Ton::Spatz => {
            let (f, len) = (b.zw(3000.0, 3900.0), b.zw(70.0, 130.0));
            b.pfiff(4.0, 1.0, &[(0.0, f, 0.0), (9.0, f * 1.18, 1.0), (0.45 * len, f * 1.42, 0.85), (0.8 * len, f * 1.05, 0.7), (len, f * 0.85, 0.0)], 0.4, 0.22);
            if variante % 2 == 1 {
                b.pfiff(4.0 + len + 14.0, 0.5, &[(0.0, f * 1.2, 0.0), (6.0, f * 1.3, 1.0), (30.0, f, 0.0)], 0.4, 0.2);
            }
        }
        Ton::Buchfink => {
            let (mut t, mut p, mut f) = (6.0, 185.0, 4900.0 + 150.0 * v);
            for i in 0..11 {
                let len = (p * 0.62f64).max(34.0);
                let g = 0.5 + 0.04 * i as f64;
                b.pfiff(t, g, &[(0.0, f * 1.16, 0.0), (6.0, f * 1.1, 1.0), (len - 8.0, f * 0.84, 0.8), (len, f * 0.8, 0.0)], 0.12, 0.06);
                t += p;
                p = (p * 0.9).max(70.0);
                f *= 0.955;
            }
            b.pfiff(t, 1.0, &[(0.0, 3300.0, 0.0), (10.0, 3600.0, 1.0), (70.0, 5000.0, 0.9), (120.0, 2700.0, 1.0), (190.0, 3500.0, 0.6), (235.0, 2500.0, 0.0)], 0.15, 0.08);
        }
        Ton::Meise => {
            let (hoch, tief) = (6400.0 + 160.0 * v, 4700.0 + 90.0 * v);
            let mut t = 5.0;
            for _ in 0..3 + (variante % 2) as i32 {
                b.pfiff(t, 0.75, &[(0.0, hoch, 0.0), (10.0, hoch, 1.0), (85.0, hoch * 0.97, 0.9), (105.0, hoch * 0.96, 0.0)], 0.05, 0.05);
                b.pfiff(t + 125.0, 1.0, &[(0.0, tief, 0.0), (10.0, tief, 1.0), (105.0, tief * 0.98, 0.9), (130.0, tief * 0.97, 0.0)], 0.1, 0.05);
                t += 290.0;
            }
        }
        Ton::Taube => {
            // gu guuu gu  gu gu: the throat's hum, a breath with it
            let f = 428.0 + 18.0 * v;
            for (at, len, k, g) in [(0.0, 190.0, 0.97, 0.6), (270.0, 560.0, 1.08, 1.0), (930.0, 260.0, 0.98, 0.7), (1330.0, 220.0, 1.0, 0.6), (1640.0, 300.0, 0.95, 0.55)] {
                let s = f * k;
                b.pfiff(at, g, &[(0.0, s * 0.9, 0.0), (0.25 * len, s, 1.0), (0.7 * len, s * 1.03, 0.8), (len, s * 0.88, 0.0)], 0.22, 0.16);
            }
        }
        Ton::Segler => {
            let len = b.zw(650.0, 1200.0);
            let (f, hub) = (b.zw(5300.0, 5900.0), b.zw(22.0, 32.0));
            let mut pts: Vec<Punkt> = Vec::new();
            let n = (len / (500.0 / hub)) as i32;
            for i in 0..=n {
                let u = i as f64 / n as f64;
                let huel = sanft(u * 3.0) * sanft((1.0 - u) * 3.0);
                let bogen = f * (1.0 + 0.1 * u - 0.28 * u * u);
                let (k, l) = if i % 2 == 0 { (1.12, 1.0) } else { (0.92, 0.4) };
                pts.push((u * len, bogen * k, huel * l));
            }
            b.pfiff(5.0, 1.0, &pts, 0.1, 0.12);
        }
        Ton::Grille => {
            let f = 4350.0 + 190.0 * v;
            let mut t = 4.0;
            for _ in 0..4 {
                for j in 0..3 {
                    let at = t + j as f64 * 36.0;
                    b.pfiff(at, 0.8, &[(0.0, f, 0.0), (7.0, f, 1.0), (18.0, f * 0.995, 0.8), (26.0, f * 0.99, 0.0)], 0.04, 0.02);
                }
                t += 262.0;
            }
        }
        Ton::Hahn => {
            let k = 1.0 - 0.07 * v;
            for (at, len, f0, f1, g) in [(0.0, 150.0, 620.0, 760.0, 0.7), (210.0, 130.0, 880.0, 930.0, 0.8), (380.0, 330.0, 960.0, 1120.0, 1.0), (760.0, 900.0, 1120.0, 690.0, 1.0)] {
                let mut pts = vec![(0.0, f0 * k, 0.0), (25.0, f0 * k * 1.03, 1.0)];
                for i in 1..8 {
                    let u = i as f64 / 8.0;
                    pts.push((25.0 + (len - 60.0) * u, (f0 + (f1 - f0) * u) * k * if i % 2 == 0 { 1.02 } else { 0.985 }, 0.95 - 0.3 * u));
                }
                pts.push((len, f1 * k * 0.93, 0.0));
                b.pfiff(at, g, &pts, 0.55, 0.3);
            }
            b.treiben(1.6);
        }
        Ton::Hund => {
            for i in 0..2 {
                let at = i as f64 * (330.0 + 40.0 * v);
                let f = 290.0 - 24.0 * v;
                b.stimme(at, 1.0 - 0.2 * i as f64, 0.9, &[(0.0, f * 0.9, 0.0, 4), (16.0, f * 1.35, 1.0, 3), (70.0, f * 1.15, 0.8, 0), (150.0, f * 0.75, 0.0, 4)]);
                b.rausch(Rausch { at, len: 130.0, was: Was::Band, f0: 900.0, f1: 600.0, q: 0.9, an: 8.0, ab: 4.0, g: 0.7 });
            }
        }
        Ton::Ente => {
            let mut at = 0.0;
            for i in 0..4 {
                let f = 245.0 + 8.0 * v;
                b.stimme(at, 1.0 - 0.2 * i as f64, 1.25, &[(0.0, f, 0.0, 6), (10.0, f * 1.08, 1.0, 6), (70.0, f, 0.8, 0), (125.0, f * 0.82, 0.0, 0)]);
                at += 165.0 + 22.0 * i as f64;
            }
        }
        Ton::Amboss => {
            let k = b.zw(0.985, 1.02);
            b.moden(0.0, 1.0, k, &[(1180.0, 190.0, 0.6), (2390.0, 170.0, 1.0), (2405.0, 150.0, 0.5), (3760.0, 110.0, 0.6), (5280.0, 70.0, 0.4), (7100.0, 35.0, 0.2)]);
            b.moden(0.0, 0.8, 1.0, &[(140.0, 22.0, 1.0), (390.0, 12.0, 0.6)]);
            b.rausch(Rausch { at: 0.0, len: 12.0, was: Was::Band, f0: 3000.0, f1: 2000.0, q: 0.9, an: 0.2, ab: 4.0, g: 1.0 });
            // (the hammer falls back beside the iron)
            let at = b.zw(190.0, 260.0);
            b.moden(at, 0.14, k * 1.01, &[(2390.0, 90.0, 1.0), (3760.0, 50.0, 0.5)]);
        }
        Ton::Lokpfiff => {
            let len = 1150.0 + 350.0 * v;
            for (f, g) in [(523.0, 0.9), (659.0, 0.7), (784.0, 0.6)] {
                let pts = [(0.0, f * 0.86, 0.0), (70.0, f * 0.99, 0.8), (220.0, f, 1.0), (len - 180.0, f * 1.002, 0.95), (len, f * 0.9, 0.0)];
                b.pfiff(0.0, g, &pts, 0.3, 0.12);
            }
            b.rausch(Rausch { at: 0.0, len: len + 100.0, was: Was::Band, f0: 1900.0, f1: 1700.0, q: 1.2, an: 60.0, ab: 0.2, g: 0.35 });
        }
        Ton::Bahnklingel => {
            let k = 1.0 + 0.004 * v;
            for (at, g) in [(0.0, 1.0), (170.0 + 18.0 * v, 0.85)] {
                b.moden(at, g, k, &[(880.0, 520.0, 0.9), (886.0, 480.0, 0.5), (2310.0, 260.0, 0.8), (4180.0, 130.0, 0.5), (6350.0, 60.0, 0.25)]);
                b.rausch(Rausch { at, len: 9.0, was: Was::Band, f0: 3600.0, f1: 2600.0, q: 0.9, an: 0.2, ab: 4.0, g: 0.5 * g });
            }
        }
        Ton::Bahntuer => {
            b.rausch(Rausch { at: 0.0, len: 620.0, was: Was::Band, f0: 260.0, f1: 420.0, q: 1.0, an: 110.0, ab: 0.6, g: 1.0 });
            for i in 0..11 {
                let g = b.zw(0.08, 0.2);
                b.moden(60.0 + i as f64 * 48.0, g, 1.0, &[(760.0, 9.0, 1.0), (1800.0, 5.0, 0.5)]);
            }
            b.moden(640.0 + 30.0 * v, 1.0, 1.0, &[(120.0, 44.0, 1.2), (268.0, 26.0, 0.8), (820.0, 11.0, 0.4)]);
        }
        Ton::Bahnbremse => {
            let f = 640.0 + 55.0 * v;
            let mut pts: Vec<Punkt> = vec![(0.0, f * 1.08, 0.0)];
            for i in 1..12 {
                let l = b.zw(0.5, 1.0);
                pts.push((i as f64 * 88.0, f * (1.08 - 0.018 * i as f64) * b.zw(0.995, 1.005), l));
            }
            pts.push((1085.0, f * 0.84, 0.0));
            b.pfiff(0.0, 0.55, &pts, 0.7, 0.25);
            b.rausch(Rausch { at: 0.0, len: 1080.0, was: Was::Band, f0: 420.0, f1: 240.0, q: 1.1, an: 150.0, ab: 1.0, g: 0.9 });
        }
        Ton::Peitsche => {
            b.rausch(Rausch { at: 0.0, len: 130.0, was: Was::Band, f0: 700.0, f1: 2600.0, q: 0.6, an: 100.0, ab: 0.2, g: 0.22 });
            b.rausch(Rausch { at: 130.0 + 8.0 * v, len: 22.0, was: Was::Hoch, f0: 1800.0, f1: 1800.0, q: 1.2, an: 0.2, ab: 6.0, g: 1.0 });
            b.echo(86.0, 0.14);
        }
        Ton::Wiehern => {
            // a trembling voice that starts high and runs down
            let k = 1.0 + 0.09 * v;
            let mut pts: Vec<(f64, f64, f64, usize)> = vec![(0.0, 620.0 * k, 0.0, 2)];
            for i in 1..24 {
                let u = i as f64 / 24.0;
                let f = (980.0 - 640.0 * u + 180.0 * sanft(u * 5.0)) * k;
                pts.push((u * 1500.0, f * if i % 2 == 0 { 1.1 } else { 0.9 }, (1.0 - 0.6 * u) * if i % 2 == 0 { 1.0 } else { 0.6 }, if u < 0.5 { 2 } else { 1 }));
            }
            pts.push((1560.0, 290.0 * k, 0.0, 6));
            b.stimme(0.0, 1.0, 1.1, &pts);
            b.rausch(Rausch { at: 1150.0, len: 480.0, was: Was::Band, f0: 500.0, f1: 300.0, q: 0.9, an: 60.0, ab: 2.0, g: 0.25 });
        }
        Ton::Gruss => {
            // two or three syllables in the melody of a greeting; men and women by turns
            let (f, gr) = if variante % 2 == 0 { (118.0 + 7.0 * v, 1.0) } else { (205.0 + 6.0 * v, 1.16) };
            let vok = [6usize, 0, 3, 5, 4, 1];
            let (p, q) = (vok[variante as usize % 6], vok[(variante as usize * 2 + 1) % 6]);
            b.stimme(0.0, 1.0, gr, &[(0.0, f, 0.0, 6), (30.0, f * 1.04, 0.6, p), (110.0, f * 1.02, 0.5, p), (150.0, f, 0.12, 6), (200.0, f * 1.22, 1.0, q), (330.0, f * 1.1, 0.9, q), (430.0, f * 0.88, 0.4, 6), (520.0, f * 0.8, 0.0, 6)]);
            b.rausch(Rausch { at: 142.0, len: 34.0, was: Was::Band, f0: 3200.0, f1: 2400.0, q: 0.9, an: 4.0, ab: 4.0, g: 0.05 });
        }
        Ton::Huf => {
            let k = b.zw(0.86, 1.16);
            b.moden(0.0, 1.0, k, &[(560.0, 13.0, 1.0), (1090.0, 9.0, 0.8), (1870.0, 6.0, 0.55), (3100.0, 3.0, 0.25), (150.0, 18.0, 0.25)]);
            b.rausch(Rausch { at: 0.0, len: 11.0, was: Was::Band, f0: 2400.0 * k, f1: 1400.0, q: 0.9, an: 0.2, ab: 5.0, g: 0.55 });
        }
        Ton::TickKlein => {
            let k = 1.0 - 0.09 * v;
            b.moden(0.0, 1.0, k, &[(4650.0, 2.6, 1.0), (6900.0, 1.7, 0.6), (2350.0, 3.4, 0.5)]);
            b.moden(5.5, 0.45, k, &[(5200.0, 2.0, 1.0), (3100.0, 2.4, 0.5)]);
        }
        Ton::TickMittel => {
            let k = 1.0 - 0.12 * v;
            b.moden(0.0, 1.0, k, &[(2650.0, 5.0, 1.0), (4150.0, 3.0, 0.6), (1080.0, 9.0, 0.6), (390.0, 14.0, 0.5)]);
            b.moden(9.0, 0.35, k, &[(3050.0, 4.0, 1.0), (1500.0, 6.0, 0.5)]);
        }
        Ton::TickGross => {
            let k = 1.0 - 0.14 * v;
            b.moden(0.0, 1.0, k, &[(172.0, 42.0, 1.0), (305.0, 30.0, 0.7), (880.0, 11.0, 0.7), (1750.0, 6.0, 0.5), (2900.0, 3.0, 0.2)]);
            b.moden(16.0, 0.3, k, &[(1250.0, 7.0, 1.0), (2100.0, 4.0, 0.5)]);
        }
        Ton::Uhrschlag => {
            // a wire gong: low, with partials that are no harmonics
            b.moden(0.0, 1.0, 1.0, &[(294.0, 900.0, 0.8), (296.1, 820.0, 0.5), (726.0, 560.0, 0.7), (1290.0, 330.0, 0.5), (2040.0, 170.0, 0.28), (2960.0, 80.0, 0.14)]);
            b.moden(0.0, 0.4, 1.0, &[(210.0, 16.0, 1.0), (520.0, 9.0, 0.6)]);
        }
        Ton::Kuckuck => {
            // the two pipes a minor third apart, their bellows clap
            for (at, f, len) in [(40.0, 659.3, 250.0), (430.0, 554.4, 420.0)] {
                b.moden(at - 34.0, 0.14, 1.0, &[(230.0, 22.0, 1.0), (560.0, 10.0, 0.6)]);
                b.pfiff(at, 0.9, &[(0.0, f * 0.97, 0.0), (28.0, f, 1.0), (len - 60.0, f * 0.998, 0.85), (len, f * 0.97, 0.0)], 0.12, 0.14);
                b.rausch(Rausch { at, len: 45.0, was: Was::Band, f0: 2100.0, f1: 1600.0, q: 0.8, an: 3.0, ab: 4.0, g: 0.14 });
            }
        }
        Ton::Zunge => {
            let f = 1046.5;
            b.moden(0.0, 1.0, 1.0, &[(f, 420.0, 1.0), (f * 1.0015, 380.0, 0.4), (f * 6.27, 38.0, 0.16), (f * 2.0, 110.0, 0.1), (f * 3.02, 60.0, 0.05)]);
            b.rausch(Rausch { at: 0.0, len: 4.0, was: Was::Band, f0: 5200.0, f1: 4200.0, q: 0.9, an: 0.2, ab: 4.0, g: 0.12 });
        }
        Ton::Schraube => {
            for i in 0..3 {
                let at = i as f64 * (195.0 + 10.0 * v);
                knarren(b, at, 130.0, 2300.0 + 120.0 * v, 4.0, 6.0, 0.35);
                b.rausch(Rausch { at, len: 135.0, was: Was::Band, f0: 2600.0, f1: 3300.0, q: 0.8, an: 35.0, ab: 1.5, g: 0.3 });
                klick(b, at + 138.0, 3300.0, 0.4);
            }
        }
        Ton::Pinzette => {
            klick(b, 0.0, 3700.0 + 300.0 * v, 0.8);
            klick(b, 26.0 + 6.0 * v, 4300.0, 0.4);
        }
        Ton::Einsetzen => {
            klick(b, 0.0, 2900.0, 0.4);
            b.moden(52.0 + 9.0 * v, 1.0, 1.0, &[(1500.0, 11.0, 0.9), (2850.0, 7.0, 0.7), (640.0, 15.0, 0.6), (240.0, 22.0, 0.4)]);
        }
        Ton::Falsch => {
            for (at, g) in [(0.0, 0.8), (125.0 + 14.0 * v, 1.0)] {
                b.moden(at, g, 1.0, &[(480.0, 11.0, 1.0), (860.0, 7.0, 0.5), (210.0, 18.0, 0.6)]);
                b.rausch(Rausch { at, len: 14.0, was: Was::Band, f0: 1200.0, f1: 800.0, q: 1.1, an: 0.6, ab: 4.0, g: 0.35 * g });
            }
        }
        Ton::Aufziehen => {
            let mut t = 0.0;
            let mut p = b.zw(46.0, 54.0);
            while t < 500.0 {
                let g = b.zw(0.75, 1.0);
                klick(b, t, 2450.0 + 90.0 * v, g);
                b.moden(t + 7.0, 0.3 * g, 1.0, &[(980.0, 9.0, 1.0), (1650.0, 6.0, 0.5)]);
                t += p;
                p *= b.zw(0.97, 1.06);
            }
        }
        Ton::Pinsel => {
            for i in 0..3 {
                let g = b.zw(0.6, 1.0);
                b.rausch(Rausch { at: i as f64 * 130.0, len: 125.0, was: Was::Band, f0: 3300.0, f1: 4300.0, q: 1.1, an: 45.0, ab: 1.2, g });
            }
        }
        Ton::Deckel => {
            klick(b, 0.0, 2300.0 + 220.0 * v, 0.8);
            b.moden(7.0, 0.9, 1.0 + 0.06 * v, &[(1320.0, 34.0, 0.9), (2740.0, 22.0, 0.6), (4480.0, 12.0, 0.35), (610.0, 18.0, 0.4)]);
        }
    }
    blatt.fertig()
}

/// every sound computed: the samples of each variant, and from each 10 ms on the loudest still to come
pub struct Bank {
    klaenge: Vec<Vec<Vec<f32>>>,
    rest: Vec<Vec<Vec<f32>>>,
}

/// the blocks of `rest` (samples)
const BLOCK: usize = 480;

impl Bank {
    pub fn rechnen() -> Bank {
        let mut b = Bank { klaenge: Vec::new(), rest: Vec::new() };
        for t in Ton::ALLE {
            let mut vs = Vec::new();
            let mut rs = Vec::new();
            for v in 0..t.varianten() {
                let s = bau(t, v);
                let mut r: Vec<f32> = s.chunks(BLOCK).map(|k| k.iter().fold(0.0f32, |m, x| m.max(x.abs()))).collect();
                for i in (0..r.len().saturating_sub(1)).rev() {
                    r[i] = r[i].max(r[i + 1]);
                }
                vs.push(s);
                rs.push(r);
            }
            b.klaenge.push(vs);
            b.rest.push(rs);
        }
        b
    }

    /// the samples of a variant (counted round)
    pub fn klang(&self, t: Ton, variante: u32) -> &[f32] {
        let v = &self.klaenge[t.platz()];
        &v[variante as usize % v.len()]
    }

    /// the same by its place in Ton::ALLE
    pub fn klang_bei(&self, platz: usize, variante: u32) -> &[f32] {
        let v = &self.klaenge[platz % self.klaenge.len()];
        &v[variante as usize % v.len()]
    }

    /// the loudest sample from this one on
    pub fn rest(&self, platz: usize, variante: u32, probe: usize) -> f32 {
        let v = &self.rest[platz % self.rest.len()];
        v[variante as usize % v.len()].get(probe / BLOCK).copied().unwrap_or(0.0)
    }

    /// all samples (the tests' checksum), their bytes
    pub fn proben(&self) -> usize {
        self.klaenge.iter().flatten().map(|v| v.len()).sum()
    }
}

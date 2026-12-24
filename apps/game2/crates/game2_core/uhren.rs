// uhren -- where a tick's time goes, part by part (docs/LEISTUNG_PLAN.md, J2)
//
//   Uhr        the parts of a tick; one that stands inside another counts for both
//   stellen    who measures gives the clock (this crate has none of its own) and takes it away again
//   messe      from here to the end of the block the time goes to that part
//   zaehle     something was done so many times (rays, ways)
//   lesen      what came together since `null`
//
// The clocks stay in the program.  As long as nobody has given a clock, each of these places asks one flag and goes on, and nothing in the game ever
// reads what they measure: a tick makes the same with them and without them (game2 --test schritt compares both).

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use rt::sync::SpinLock;

macro_rules! uhren {
    ($($name:ident $tief:literal $text:literal,)*) => {
        /// a part of a tick
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Uhr { $($name,)* }

        impl Uhr {
            pub const ALLE: &'static [Uhr] = &[$(Uhr::$name,)*];

            /// in which other part it lies (0: the tick itself), what it is
            pub fn text(self) -> (usize, &'static str) {
                match self { $(Uhr::$name => ($tief, $text),)* }
            }
        }
    };
}

uhren! {
    Schritt 0 "der ganze Schritt",
    Davor 1 "davor: Figur, Türen, Drohnen, das Leben der Stadt",
    Karte 1 "Karte: fallende Bäume, Erde, Schießbahn",
    Boden 1 "Boden unter Rädern, Wasser",
    Vorher 1 "Gefecht vor der Physik",
    Ziele 2 "was alle voneinander sehen, Nebel",
    Besatzung 2 "Besatzungen, denken",
    Suchen 3 "wen sie sieht",
    Zielpunkt 3 "wohin sie zielt",
    Richten 3 "richten, ob der Weg frei ist",
    Fahren 3 "wohin sie fährt",
    Weg 4 "ein Weg durch das Netz",
    Bemannt 2 "Fahrzeuge mit jemandem darin",
    Leer 2 "Fahrzeuge ohne jemanden",
    Sitze 3 "Sitze, Lenkung, Türme (alle Fahrzeuge)",
    Fangen 3 "Lenkwaffen und Radar suchen ihr Ziel (alle)",
    Schiessen 3 "Waffen laden, Schüsse (alle)",
    Mgs 3 "Maschinengewehre (alle)",
    Rotor 3 "Luftfahrzeuge fliegen (alle)",
    Ketten 3 "Ketten und Federn auf dem Boden (alle)",
    Raeder 3 "Räder auf dem Boden (alle)",
    Anhaenger 3 "Anhänger auf dem Boden (alle)",
    Zustand 2 "Brände, Schäden",
    Geraete 2 "Kräne, Brücken, Ladung, Schleppen",
    Geschosse 2 "Geschosse, Granaten",
    Aufklaerung 1 "Aufklärung",
    Treffer 1 "was Schüsse mit Boden und Bäumen machen",
    Physik 1 "Physik",
    Nachher 1 "Gefecht nach der Physik",
    Danach 1 "danach: Benutzen, Geschichte, Kamera",
    // (counted, not timed)
    StrahlFeder 0 "Strahlen unter Rädern und Rollen",
    StrahlSicht 0 "Strahlen: was eine Besatzung sieht",
    StrahlFang 0 "Strahlen: was eine Lenkwaffe sieht",
    StrahlSchuss 0 "Strahlen mit Panzerung: Zielblick, Kugeln",
}

const N: usize = Uhr::ALLE.len();
static AN: AtomicBool = AtomicBool::new(false);
static GEBER: SpinLock<Option<fn() -> u64>> = SpinLock::new(None);
static ZEIT: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
static ZAHL: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];

/// the clock (nanoseconds) of who measures; None: nobody does
pub fn stellen(uhr: Option<fn() -> u64>) {
    *GEBER.lock() = uhr;
    AN.store(uhr.is_some(), Relaxed);
}

fn jetzt() -> u64 {
    GEBER.lock().map_or(0, |f| f())
}

/// a part under way: it ends with its block
pub struct Lauf(Option<(Uhr, u64)>);

#[inline]
pub fn messe(was: Uhr) -> Lauf {
    Lauf(if AN.load(Relaxed) { Some((was, jetzt())) } else { None })
}

impl Drop for Lauf {
    #[inline]
    fn drop(&mut self) {
        if let Some((was, von)) = self.0 {
            ZEIT[was as usize].fetch_add(jetzt().saturating_sub(von), Relaxed);
            ZAHL[was as usize].fetch_add(1, Relaxed);
        }
    }
}

#[inline]
pub fn zaehle(was: Uhr, wie_oft: usize) {
    if AN.load(Relaxed) {
        ZAHL[was as usize].fetch_add(wie_oft as u64, Relaxed);
    }
}

/// everything back to nothing
pub fn null() {
    ZEIT.iter().chain(&ZAHL).for_each(|z| z.store(0, Relaxed));
}

/// how long a part took in all (nanoseconds), how often it was
pub fn lesen(was: Uhr) -> (u64, u64) {
    (ZEIT[was as usize].load(Relaxed), ZAHL[was as usize].load(Relaxed))
}

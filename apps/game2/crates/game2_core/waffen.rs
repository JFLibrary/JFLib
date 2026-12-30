// waffen -- (Munster) what the vehicles and helicopters fire: guns that load shell by shell, automatic cannons, rockets, guided missiles
//
//   Waffe         what a weapon can do (by hand, after the real ones)
//   Munition      what its shells are: steel that bursts inside, darts, high explosive, a shaped charge
//   WaffenStand   how a vehicle's weapon stands: what is in the belt or the tube, what is left, how far the loading is
//
// A gun that loads shell by shell has tempo 0: every press a shot, then `nachladen` seconds.  An automatic cannon fires `tempo` shots a second while
// the trigger is held, until its belt (`magazin`) is empty.  Rockets leave their pods one after the other by turns, guided missiles one a press.

/// what a shell does when it meets something
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Munition {
    /// steel with a little explosive: it glances off flat armour, bursts inside
    Voll,
    /// a dart: straight through
    Pfeil,
    /// high explosive: little through steel, a blast around it
    Spreng,
    /// a shaped charge: the same through steel from any distance, a blast
    Hohl,
}

/// how it flies
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flug {
    /// out of a barrel: it drops
    Geschoss,
    /// its motor carries it on, a little off its line
    Rakete,
    /// it steers to its target
    Lenk,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waffe {
    /// the German key of its name
    pub name: &'static str,
    pub munition: Munition,
    pub flug: Flug,
    /// mm; what it goes through at the muzzle (mm of steel, square on), what it loses per kilometre
    pub kaliber: f64,
    pub durchschlag: f64,
    pub abfall: f64,
    /// m/s
    pub v0: f64,
    /// shots a second while the trigger is held (0: one a press), shots until it has to be loaded, the seconds for that, the shots aboard
    pub tempo: f64,
    pub magazin: u32,
    pub nachladen: f64,
    pub vorrat: u32,
    /// its kick (N s), how far its shots scatter (rad)
    pub rueckstoss: f64,
    pub streut: f64,
    /// how far from its way through a tank it breaks things (m), how hard, the radius of its blast (m)
    pub splitter: f64,
    pub wirkung: f64,
    pub spreng: f64,
    /// what bursts in it: kg of explosive, as TNT (0: none).  It digs the crater and fells the trees around (munster.rs, krater_mass)
    pub ladung: f64,
    /// the first of its muzzles in Bauart::muendungen and how many it fires by turns (guns only)
    pub muendung: usize,
    pub rohre: usize,
    /// (an aircraft's guided ones) how far it finds and follows its target (m; 0: as the others), the cosine of the cone it looks into, what it
    /// finds; it bursts beside what it has missed by less than this (m); a bomb: no motor, it falls and glides
    pub reichweite: f64,
    pub kegel: f64,
    pub sucht: Sucht,
    pub naehe: f64,
    pub gleitet: bool,
    /// (military wave 2) it arms so far from the muzzle (m; 0: at once): nearer it meets what it meets and does not burst; what it pushes
    /// where it meets something (N s; 0: as much as a shell of its calibre, which is a fast one: the player's rounds are slow)
    pub scharf: f64,
    pub wucht: f64,
    /// (the region) a fuse with a delay: it bursts so far (m) behind the first wall or roof of a building it met (0: at it)
    pub verzug: f64,
}

/// what a guided weapon's eye takes for a target
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sucht {
    Alles,
    Luft,
    Boden,
}

impl Waffe {
    pub fn pfeil(&self) -> bool {
        matches!(self.munition, Munition::Pfeil | Munition::Hohl)
    }

    /// it comes out of the turret's gun (its bore must be laid), not out of a pod or a tube
    pub fn rohrwaffe(&self) -> bool {
        self.flug == Flug::Geschoss
    }
}

/// how a weapon of a vehicle stands
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaffenStand {
    /// what is loaded, what is left besides
    pub drin: u32,
    pub vorrat: u32,
    /// seconds until it may fire again: loading, or the next shot of a burst
    pub laedt: f64,
    pub naechster: f64,
    /// how many it has fired (which barrel is next)
    pub fiel: u32,
}

impl WaffenStand {
    pub fn voll(w: &Waffe) -> WaffenStand {
        let drin = w.magazin.min(w.vorrat);
        WaffenStand { drin, vorrat: w.vorrat - drin, laedt: 0.0, naechster: 0.0, fiel: 0 }
    }

    pub fn alle(&self) -> u32 {
        self.drin + self.vorrat
    }

    /// how far the loading is (1: ready)
    pub fn geladen(&self, w: &Waffe, mal: f64) -> f64 {
        if self.laedt <= 0.0 { 1.0 } else { (1.0 - self.laedt / (w.nachladen * mal)).clamp(0.0, 1.0) }
    }

    /// a tick: it loads, it counts down to the next shot; `mal`: so much longer takes the loading
    pub fn tick(&mut self, w: &Waffe, dt: f64, mal: f64) {
        self.naechster = (self.naechster - dt).max(-dt);
        if self.laedt > 0.0 {
            self.laedt = (self.laedt - dt).max(0.0);
            if self.laedt == 0.0 {
                let n = w.magazin.min(self.vorrat);
                (self.drin, self.vorrat) = (n, self.vorrat - n);
            }
        } else if self.drin == 0 && self.vorrat > 0 {
            self.laedt = w.nachladen * mal;
        }
    }

    /// a shot, if it can (`druck`: the trigger pressed in this tick, `halten`: held)
    pub fn schuss(&mut self, w: &Waffe, druck: bool, halten: bool) -> bool {
        let will = if w.tempo > 0.0 { halten || druck } else { druck };
        if !will || self.laedt > 0.0 || self.drin == 0 || self.naechster > 0.0 {
            return false;
        }
        self.drin -= 1;
        self.fiel += 1;
        self.naechster += if w.tempo > 0.0 { 1.0 / w.tempo } else { 0.25 };
        true
    }
}

pub(crate) const LEER: Waffe = Waffe {
    name: "",
    munition: Munition::Voll,
    flug: Flug::Geschoss,
    kaliber: 0.0,
    durchschlag: 0.0,
    abfall: 0.0,
    v0: 800.0,
    tempo: 0.0,
    magazin: 1,
    nachladen: 5.0,
    vorrat: 0,
    rueckstoss: 0.0,
    streut: 0.0,
    splitter: 0.5,
    wirkung: 1.0,
    spreng: 0.0,
    ladung: 0.0,
    muendung: 0,
    rohre: 1,
    reichweite: 0.0,
    kegel: 0.978,
    sucht: Sucht::Alles,
    naehe: 0.0,
    gleitet: false,
    scharf: 0.0,
    wucht: 0.0,
    verzug: 0.0,
};

// ---- the tanks' guns

pub const KWK_88: Waffe = Waffe { name: "8,8-cm-Kanone", kaliber: 88.0, durchschlag: 165.0, abfall: 27.0, v0: 773.0, nachladen: 4.0, vorrat: 92, rueckstoss: 26_000.0, splitter: 0.60, wirkung: 1.0, ..LEER };
pub const M1_76: Waffe = Waffe { name: "76-mm-Kanone", kaliber: 76.0, durchschlag: 128.0, abfall: 20.0, v0: 792.0, nachladen: 4.6, vorrat: 71, rueckstoss: 13_500.0, splitter: 0.50, wirkung: 0.85, ..LEER };
pub const L55_120: Waffe = Waffe { name: "120-mm-Kanone", munition: Munition::Pfeil, kaliber: 120.0, durchschlag: 760.0, abfall: 55.0, v0: 1720.0, nachladen: 5.6, vorrat: 42, rueckstoss: 30_000.0, splitter: 0.38, wirkung: 0.9, ..LEER };
pub const M256_120: Waffe = Waffe { name: "120-mm-Kanone", munition: Munition::Pfeil, kaliber: 120.0, durchschlag: 700.0, abfall: 60.0, v0: 1670.0, nachladen: 5.8, vorrat: 42, rueckstoss: 29_000.0, splitter: 0.38, wirkung: 0.9, ..LEER };
pub const A46_125: Waffe = Waffe { name: "125-mm-Kanone", munition: Munition::Pfeil, kaliber: 125.0, durchschlag: 640.0, abfall: 65.0, v0: 1700.0, nachladen: 7.0, vorrat: 43, rueckstoss: 29_000.0, splitter: 0.38, wirkung: 0.95, ..LEER };
pub const A46_125_ALT: Waffe = Waffe { name: "125-mm-Kanone", durchschlag: 520.0, abfall: 75.0, nachladen: 7.5, vorrat: 36, ..A46_125 };
/// what modern tanks carry against houses, men and thin steel
pub const SPRENG_120: Waffe = Waffe { name: "Sprenggranate", munition: Munition::Spreng, kaliber: 120.0, durchschlag: 45.0, abfall: 0.0, v0: 1000.0, nachladen: 6.0, vorrat: 14, rueckstoss: 22_000.0, splitter: 1.0, wirkung: 1.0, spreng: 7.0, ladung: 2.3, ..LEER };
pub const PZH_155: Waffe = Waffe { name: "155-mm-Haubitze", munition: Munition::Spreng, kaliber: 155.0, durchschlag: 70.0, abfall: 0.0, v0: 945.0, nachladen: 7.5, vorrat: 60, rueckstoss: 46_000.0, splitter: 1.4, wirkung: 1.3, spreng: 16.0, ladung: 9.0, verzug: 3.0, ..LEER };
/// the same on a trailer: loaded by hand, few rounds beside it, its legs take the kick
pub const FELD_155: Waffe = Waffe { nachladen: 12.0, vorrat: 24, rueckstoss: 3_000.0, ..PZH_155 };

// ---- the automatic cannons

pub const MK30: Waffe = Waffe { name: "30-mm-Maschinenkanone", munition: Munition::Pfeil, kaliber: 30.0, durchschlag: 110.0, abfall: 25.0, v0: 1385.0, tempo: 10.0, magazin: 40, nachladen: 3.0, vorrat: 400, rueckstoss: 900.0, streut: 0.0010, splitter: 0.18, wirkung: 0.20, ..LEER };
pub const M242: Waffe = Waffe { name: "25-mm-Maschinenkanone", kaliber: 25.0, durchschlag: 85.0, abfall: 24.0, v0: 1345.0, tempo: 3.5, magazin: 70, nachladen: 4.0, vorrat: 300, rueckstoss: 700.0, wirkung: 0.18, ..MK30 };
pub const A72_30: Waffe = Waffe { name: "30-mm-Maschinenkanone", munition: Munition::Voll, durchschlag: 60.0, abfall: 22.0, v0: 1120.0, tempo: 5.5, magazin: 100, nachladen: 5.0, vorrat: 500, rueckstoss: 800.0, wirkung: 0.22, ..MK30 };
pub const A70_100: Waffe = Waffe { name: "100-mm-Kanone", munition: Munition::Spreng, kaliber: 100.0, durchschlag: 40.0, abfall: 0.0, v0: 355.0, nachladen: 6.0, vorrat: 40, rueckstoss: 8_000.0, splitter: 1.0, wirkung: 0.9, spreng: 7.5, ladung: 2.0, muendung: 1, ..LEER };
pub const KDA_35: Waffe = Waffe { name: "2 x 35-mm-Flak", munition: Munition::Spreng, kaliber: 35.0, durchschlag: 40.0, abfall: 14.0, v0: 1175.0, tempo: 18.0, magazin: 120, nachladen: 6.0, vorrat: 680, rueckstoss: 700.0, streut: 0.0022, splitter: 0.3, wirkung: 0.10, spreng: 2.4, ladung: 0.11, rohre: 2, ..LEER };
/// the towed twin gun: a magazine of drums on each side of its platform
pub const GDF_35: Waffe = Waffe { magazin: 112, nachladen: 7.0, vorrat: 448, streut: 0.0020, ..KDA_35 };
pub const KDG_35: Waffe = Waffe { name: "35-mm-Flak", tempo: 16.0, magazin: 60, nachladen: 5.0, vorrat: 252, streut: 0.0016, spreng: 2.8, rohre: 1, ..KDA_35 };
/// the helicopters' cannons
pub const M230: Waffe = Waffe { name: "30-mm-Bordkanone", munition: Munition::Hohl, kaliber: 30.0, durchschlag: 50.0, abfall: 0.0, v0: 805.0, tempo: 10.4, magazin: 60, nachladen: 3.0, vorrat: 1200, rueckstoss: 200.0, streut: 0.0040, splitter: 0.3, wirkung: 0.16, spreng: 1.8, ladung: 0.03, ..LEER };
pub const GIAT_30: Waffe = Waffe { name: "30-mm-Bordkanone", v0: 1025.0, tempo: 12.0, vorrat: 450, streut: 0.0030, ..M230 };
pub const A42_30: Waffe = Waffe { name: "30-mm-Bordkanone", munition: Munition::Voll, durchschlag: 58.0, abfall: 22.0, v0: 980.0, tempo: 7.0, magazin: 60, nachladen: 3.0, vorrat: 460, rueckstoss: 300.0, streut: 0.0025, splitter: 0.25, wirkung: 0.22, spreng: 1.2, ladung: 0.05, ..LEER };
pub const YAKB_127: Waffe = Waffe { name: "12,7-mm-Bordkanone", munition: Munition::Voll, kaliber: 12.7, durchschlag: 20.0, abfall: 12.0, v0: 810.0, tempo: 30.0, magazin: 200, nachladen: 4.0, vorrat: 1470, streut: 0.0040, splitter: 0.08, wirkung: 0.05, ..LEER };

// ---- heavy machine guns as the only weapon

pub const M2_127: Waffe = Waffe { name: "12,7-mm-MG", munition: Munition::Voll, kaliber: 12.7, durchschlag: 22.0, abfall: 13.0, v0: 890.0, tempo: 9.0, magazin: 100, nachladen: 5.0, vorrat: 800, rueckstoss: 40.0, streut: 0.0016, splitter: 0.08, wirkung: 0.05, ..LEER };
pub const MG5: Waffe = Waffe { name: "MG5", kaliber: 7.62, durchschlag: 9.0, abfall: 9.0, v0: 840.0, tempo: 12.0, magazin: 120, nachladen: 4.5, vorrat: 1200, rueckstoss: 12.0, wirkung: 0.02, ..M2_127 };

// ---- (the model list, 2026-12-22)
pub const MG3: Waffe = Waffe { name: "MG3", v0: 820.0, tempo: 19.0, ..MG5 };
pub const MSTA_152: Waffe = Waffe { name: "152-mm-Haubitze", kaliber: 152.0, durchschlag: 68.0, v0: 810.0, nachladen: 8.0, vorrat: 50, rueckstoss: 40_000.0, ..PZH_155 };

/// the F-35A's gun; its bays hold two missiles and two bombs
pub const GAU_22: Waffe = Waffe { name: "25-mm-Bordkanone", kaliber: 25.0, durchschlag: 52.0, v0: 1040.0, tempo: 50.0, magazin: 180, vorrat: 180, ..BK_27 };

pub const METEOR_2: Waffe = Waffe { magazin: 2, vorrat: 2, ..METEOR };
pub const LENKBOMBE_2: Waffe = Waffe { magazin: 2, vorrat: 2, ..LENKBOMBE };

pub const L30_120: Waffe = Waffe { durchschlag: 690.0, abfall: 58.0, v0: 1650.0, nachladen: 6.0, vorrat: 35, ..L55_120 };

/// on a tripod: one in the tube, the next ones lie beside it
pub const SPIKE_1: Waffe = Waffe { name: "Spike LR2", magazin: 1, nachladen: 14.0, vorrat: 4, ..SPIKE };

pub const KORNET: Waffe = Waffe { name: "Kornet", kaliber: 152.0, durchschlag: 1000.0, v0: 300.0, magazin: 1, nachladen: 15.0, vorrat: 4, ..LENK };

/// from the shoulder: a light shaped charge on a flat arc; a heavy one on a rocket
pub const RGW_90: Waffe = Waffe { name: "RGW 90", flug: Flug::Geschoss, kaliber: 90.0, durchschlag: 500.0, v0: 250.0, wirkung: 0.8, wucht: 600.0, ..PANZERFAUST_3 };

pub const RPG_29: Waffe = Waffe { name: "RPG-29", kaliber: 105.0, durchschlag: 740.0, v0: 280.0, wucht: 900.0, ..PANZERFAUST_3 };

pub const IGLA_S: Waffe = Waffe { name: "Igla-S", kaliber: 72.0, v0: 600.0, wirkung: 1.2, ladung: 1.2, reichweite: 6_000.0, ..STINGER };

pub const AT4: Waffe = Waffe { name: "AT4", kaliber: 84.0, durchschlag: 420.0, v0: 220.0, wucht: 500.0, ..RGW_90 };

pub const RPG_7: Waffe = Waffe { name: "RPG-7", kaliber: 85.0, durchschlag: 500.0, v0: 180.0, wirkung: 0.85, wucht: 420.0, ..PANZERFAUST_3 };

pub const NLAW: Waffe = Waffe { name: "NLAW", kaliber: 150.0, durchschlag: 600.0, v0: 200.0, wucht: 700.0, ..PANZERFAUST_3 };

pub const JAVELIN: Waffe = Waffe { name: "Javelin", kaliber: 127.0, durchschlag: 760.0, v0: 170.0, wirkung: 1.05, wucht: 900.0, ..PANZERFAUST_3 };

/// the one from the shoulder (the Stormer's are STARSTREAK)
pub const STARSTREAK_1: Waffe = Waffe { name: "Starstreak", kaliber: 130.0, durchschlag: 40.0, v0: 1100.0, wirkung: 1.2, ladung: 1.2, reichweite: 7_000.0, ..STINGER };

pub const MOERSER_120: Waffe = Waffe { name: "120-mm-Mörser", kaliber: 120.0, durchschlag: 40.0, v0: 320.0, nachladen: 6.0, vorrat: 40, rueckstoss: 200.0, wirkung: 1.0, spreng: 13.0, ladung: 3.5, ..PZH_155 };

/// the Warrior's gun: two clips of three
pub const RARDEN_30: Waffe = Waffe { kaliber: 30.0, durchschlag: 100.0, abfall: 22.0, v0: 1175.0, tempo: 1.5, magazin: 6, nachladen: 3.5, vorrat: 250, streut: 0.0008, ..A72_30 };

/// the AS90's gun: 39 calibres long
pub const AS90_155: Waffe = Waffe { v0: 827.0, nachladen: 8.5, vorrat: 48, rueckstoss: 40_000.0, ..PZH_155 };

/// the M109A7's gun: 39 calibres long, loaded with some help
pub const M284_155: Waffe = Waffe { v0: 827.0, nachladen: 11.0, vorrat: 39, rueckstoss: 40_000.0, ..PZH_155 };

/// the BMP-2's gun: faster than the BMP-3's, the round the same
pub const A42_BMP: Waffe = Waffe { v0: 970.0, tempo: 7.0, magazin: 160, nachladen: 6.0, vorrat: 500, ..A72_30 };

/// one tube on the roof, the next one put on by hand
pub const KONKURS: Waffe = Waffe { name: "Konkurs", kaliber: 135.0, durchschlag: 750.0, v0: 208.0, magazin: 1, nachladen: 16.0, vorrat: 4, ..LENK };
/// the Ukrainian one, two on the station of the BTR-4E
pub const BARJER: Waffe = Waffe { name: "Barjer", kaliber: 130.0, durchschlag: 800.0, v0: 200.0, magazin: 2, nachladen: 18.0, vorrat: 4, ..LENK };

/// the Panzir's guns: two twin barrels, a cloud of small rounds
pub const A38_30: Waffe = Waffe { name: "4 x 30-mm-Flak", kaliber: 30.0, durchschlag: 34.0, abfall: 17.0, v0: 960.0, tempo: 32.0, magazin: 240, vorrat: 1400, streut: 0.0030, wirkung: 0.08, spreng: 1.8, ladung: 0.05, rohre: 4, ..KDA_35 };

/// its missiles: twelve in their tubes, fast, against what flies
pub const E6_57: Waffe = Waffe { name: "Flugabwehrrakete", kaliber: 90.0, durchschlag: 40.0, v0: 900.0, magazin: 12, nachladen: 40.0, vorrat: 12, wirkung: 1.3, spreng: 7.0, ladung: 4.0, reichweite: 9_000.0, kegel: 0.90, naehe: 5.0, ..IRIS_T };

/// the British machine gun of the same calibre
pub const L7A2: Waffe = Waffe { name: "L7A2", ..MG5 };

/// the Leclerc's gun, 52 calibres long, loaded by a machine
pub const CN120_26: Waffe = Waffe { durchschlag: 740.0, v0: 1790.0, nachladen: 6.0, vorrat: 40, ..L55_120 };

/// the French machine gun of the same calibre
pub const MAG_58: Waffe = Waffe { name: "MAG 58", ..MG5 };

/// the Russian machine guns: the one with a fixed barrel, the heavy one
pub const PKP: Waffe = Waffe { name: "PKP", v0: 825.0, tempo: 11.0, magazin: 250, ..MG5 };

pub const KORD: Waffe = Waffe { v0: 840.0, tempo: 11.0, magazin: 50, nachladen: 4.0, vorrat: 600, ..M2_127 };

/// eight in their tubes, faster than anything else that is guided
pub const STARSTREAK: Waffe = Waffe { name: "Starstreak", kaliber: 130.0, durchschlag: 60.0, v0: 1000.0, magazin: 8, nachladen: 45.0, vorrat: 16, wirkung: 1.2, spreng: 4.0, ladung: 2.0, reichweite: 6_500.0, kegel: 0.96, naehe: 3.0, ..IRIS_T };

/// the French 25 mm gun, faster than the American one
pub const M811: Waffe = Waffe { tempo: 6.7, magazin: 75, vorrat: 450, ..M242 };

/// the American machine gun of the same calibre
pub const M240B: Waffe = Waffe { name: "M240B", v0: 853.0, tempo: 10.8, magazin: 200, ..MG5 };

/// the M-SHORAD's gun: slow, small rounds that burst near what flies
pub const XM914: Waffe = Waffe { name: "30-mm-Kanone", kaliber: 30.0, durchschlag: 45.0, abfall: 0.0, v0: 805.0, tempo: 3.4, magazin: 115, nachladen: 12.0, vorrat: 460, streut: 0.0016, wirkung: 0.14, spreng: 2.4, ladung: 0.06, rohre: 1, ..KDA_35 };

/// its four small missiles
pub const STINGER_4: Waffe = Waffe { magazin: 4, nachladen: 30.0, vorrat: 8, kegel: 0.96, naehe: 2.5, ..STINGER };

/// the CAESAR's: loaded by hand from the boxes behind the cab, its spade takes most of the kick
pub const CAESAR_155: Waffe = Waffe { nachladen: 10.0, vorrat: 18, rueckstoss: 12_000.0, ..PZH_155 };

/// the Serval's two missiles, four more inside
pub const MISTRAL_2: Waffe = Waffe { name: "Mistral", kaliber: 90.0, durchschlag: 30.0, v0: 860.0, magazin: 2, nachladen: 25.0, vorrat: 6, wirkung: 1.2, spreng: 6.0, ladung: 3.0, reichweite: 6_000.0, kegel: 0.96, naehe: 3.0, ..STINGER };

/// the Bohdana's: an arm brings the shells, five to six rounds a minute
pub const BOHDANA_155: Waffe = Waffe { nachladen: 11.0, vorrat: 20, ..CAESAR_155 };

/// the older one of that calibre
pub const PKM: Waffe = Waffe { name: "PKM", v0: 825.0, tempo: 10.8, magazin: 100, ..MG5 };

/// the Rafale's gun
pub const NEXTER_30: Waffe = Waffe { name: "30-mm-Bordkanone", kaliber: 30.0, durchschlag: 56.0, v0: 1025.0, tempo: 40.0, magazin: 125, vorrat: 125, ..BK_27 };

pub const MICA: Waffe = Waffe { name: "MICA", ..IRIS_T };

/// the Su-35S's gun, its missiles against what flies
pub const GSCH_30: Waffe = Waffe { v0: 870.0, tempo: 28.0, magazin: 150, vorrat: 150, wirkung: 0.32, spreng: 2.2, ..NEXTER_30 };

pub const R_73: Waffe = Waffe { name: "R-73", ..IRIS_T };

pub const R_77: Waffe = Waffe { name: "R-77", reichweite: 12_000.0, ..METEOR };

/// the F-16AM's
pub const M61_20: Waffe = Waffe { name: "20-mm-Bordkanone", kaliber: 20.0, durchschlag: 34.0, v0: 1030.0, tempo: 60.0, magazin: 510, vorrat: 510, wirkung: 0.15, spreng: 1.4, ..BK_27 };

pub const AIM_9: Waffe = Waffe { name: "AIM-9", ..IRIS_T };

pub const AIM_120_2: Waffe = Waffe { name: "AIM-120", magazin: 2, vorrat: 2, reichweite: 12_000.0, ..METEOR };

/// the list's other two on a tripod
pub const STUGNA: Waffe = Waffe { name: "Stugna-P", durchschlag: 800.0, v0: 200.0, nachladen: 15.0, ..KORNET };

pub const AKERON: Waffe = Waffe { name: "Akeron MP", durchschlag: 950.0, v0: 180.0, ..SPIKE_1 };

/// one missile on the pole, the next ones in their cases
pub const MISTRAL_1: Waffe = Waffe { magazin: 1, nachladen: 16.0, vorrat: 4, ..MISTRAL_2 };

// ---- (military wave 2) the player's cartridges on foot (schuetze.rs: the weapon's file gives the speed at its muzzle, its rate, its magazine).
// A bullet goes through a few millimetres of steel and stops at any armour; it falls with its way like the shells (gefecht.rs, `GEWEHR`)

pub const PATRONE_556: Waffe = Waffe { name: "5,56 × 45 mm", munition: Munition::Voll, kaliber: 5.56, durchschlag: 7.0, abfall: 5.0, v0: 900.0, splitter: 0.05, wirkung: 0.015, ..LEER };
pub const PATRONE_46: Waffe = Waffe { name: "4,6 × 30 mm", kaliber: 4.6, durchschlag: 5.0, abfall: 8.0, v0: 720.0, wirkung: 0.01, ..PATRONE_556 };
pub const PATRONE_762: Waffe = Waffe { name: "7,62 × 51 mm", kaliber: 7.62, durchschlag: 9.0, abfall: 6.0, v0: 820.0, splitter: 0.08, wirkung: 0.02, ..PATRONE_556 };
// (the model list)
pub const PATRONE_545: Waffe = Waffe { name: "5,45 × 39 mm", kaliber: 5.45, v0: 900.0, ..PATRONE_556 };
pub const PATRONE_762R: Waffe = Waffe { name: "7,62 × 54 mm R", v0: 825.0, ..PATRONE_762 };
pub const PATRONE_9: Waffe = Waffe { name: "9 × 19 mm", kaliber: 9.0, durchschlag: 2.0, abfall: 10.0, v0: 350.0, wirkung: 0.01, ..PATRONE_556 };
/// one ball of a buckshot cartridge
pub const SCHROT_12: Waffe = Waffe { name: "12/70", kaliber: 8.4, durchschlag: 1.0, abfall: 20.0, v0: 400.0, splitter: 0.02, wirkung: 0.004, ..PATRONE_556 };

// ---- rockets and guided missiles

pub const RAKETE_70: Waffe = Waffe { name: "Raketen", munition: Munition::Spreng, flug: Flug::Rakete, kaliber: 70.0, durchschlag: 60.0, abfall: 0.0, v0: 640.0, tempo: 5.0, magazin: 19, nachladen: 9.0, vorrat: 76, rueckstoss: 0.0, streut: 0.0075, splitter: 1.0, wirkung: 0.55, spreng: 6.5, ladung: 1.5, ..LEER };
pub const RAKETE_80: Waffe = Waffe { kaliber: 80.0, vorrat: 80, magazin: 20, wirkung: 0.60, spreng: 7.0, ladung: 1.6, ..RAKETE_70 };
const LENK: Waffe = Waffe { munition: Munition::Hohl, flug: Flug::Lenk, abfall: 0.0, nachladen: 4.0, splitter: 0.5, wirkung: 1.0, spreng: 4.0, ladung: 2.0, ..LEER };
pub const SPIKE: Waffe = Waffe { name: "Spike", kaliber: 130.0, durchschlag: 900.0, v0: 180.0, magazin: 2, nachladen: 18.0, vorrat: 6, ..LENK };
pub const TOW: Waffe = Waffe { name: "TOW", kaliber: 152.0, durchschlag: 860.0, v0: 280.0, magazin: 2, nachladen: 18.0, vorrat: 7, ..LENK };
pub const HOT: Waffe = Waffe { name: "HOT 3", kaliber: 150.0, durchschlag: 1100.0, v0: 240.0, magazin: 4, nachladen: 12.0, vorrat: 8, ..LENK };
pub const HELLFIRE: Waffe = Waffe { name: "Hellfire", kaliber: 178.0, durchschlag: 1000.0, v0: 420.0, magazin: 4, nachladen: 10.0, vorrat: 16, ..LENK };
pub const ATAKA: Waffe = Waffe { name: "Ataka", kaliber: 130.0, durchschlag: 850.0, v0: 400.0, magazin: 4, nachladen: 10.0, vorrat: 16, ..LENK };
pub const WICHR: Waffe = Waffe { name: "Wichr", kaliber: 130.0, durchschlag: 900.0, v0: 560.0, magazin: 6, nachladen: 12.0, vorrat: 12, ..LENK };
pub const STURM: Waffe = Waffe { name: "Schturm", kaliber: 130.0, durchschlag: 650.0, v0: 345.0, magazin: 2, nachladen: 10.0, vorrat: 8, ..LENK };

// ---- what a jet carries (what it has is in the belt and on the rails: nothing is loaded in the air)

/// one barrel, 28 shots a second, fixed in the right wing's root
pub const BK_27: Waffe = Waffe { name: "27-mm-Bordkanone", munition: Munition::Spreng, kaliber: 27.0, durchschlag: 48.0, abfall: 14.0, v0: 1025.0, tempo: 28.0, magazin: 150, nachladen: 8.0, vorrat: 150, rueckstoss: 400.0, streut: 0.0022, splitter: 0.25, wirkung: 0.20, spreng: 1.6, ladung: 0.03, ..LEER };
/// against what flies: near and nimble; far and fast
pub const IRIS_T: Waffe = Waffe { name: "IRIS-T", munition: Munition::Spreng, kaliber: 127.0, durchschlag: 40.0, v0: 520.0, magazin: 2, nachladen: 8.0, vorrat: 2, wirkung: 1.2, spreng: 8.0, ladung: 5.0, reichweite: 6_000.0, kegel: 0.80, sucht: Sucht::Luft, naehe: 4.5, ..LENK };
pub const METEOR: Waffe = Waffe { name: "Meteor", munition: Munition::Spreng, kaliber: 178.0, durchschlag: 50.0, v0: 760.0, magazin: 4, nachladen: 8.0, vorrat: 4, wirkung: 1.4, spreng: 11.0, ladung: 7.0, reichweite: 14_000.0, kegel: 0.88, sucht: Sucht::Luft, naehe: 6.0, ..LENK };
/// against what drives: a missile, a bomb that finds its target by itself
pub const BRIMSTONE: Waffe = Waffe { name: "Brimstone", kaliber: 178.0, durchschlag: 950.0, v0: 380.0, magazin: 6, nachladen: 8.0, vorrat: 6, ladung: 6.0, reichweite: 7_000.0, kegel: 0.94, sucht: Sucht::Boden, ..LENK };
pub const LENKBOMBE: Waffe = Waffe { name: "Lenkbombe 227 kg", munition: Munition::Spreng, kaliber: 273.0, durchschlag: 120.0, v0: 0.0, magazin: 4, nachladen: 8.0, vorrat: 4, wirkung: 1.9, spreng: 22.0, ladung: 100.0, reichweite: 9_000.0, kegel: 0.92, sucht: Sucht::Boden, gleitet: true, verzug: 9.0, ..LENK };

// ---- (military wave 2) what the player's launchers fire on foot (werfer.rs; the speed at the muzzle is the weapon file's V0).  Slow rounds: each
// pushes what it meets by its own momentum (wucht), not by its calibre, and arms only some way from the muzzle (scharf)

/// the HK69A1's grenade: a high, slow arc; a small blast that goes through the thin steel of a lorry or a jeep, not through armour.  Its charge
/// is too small for a crater of its own: on the ground it digs the smallest there is (munster.rs, Karte::granate)
pub const GRANATE_40: Waffe = Waffe { name: "40-mm-Granate", munition: Munition::Spreng, kaliber: 40.0, durchschlag: 18.0, v0: 76.0, splitter: 0.4, wirkung: 0.22, spreng: 3.5, ladung: 0.04, scharf: 20.0, wucht: 17.0, ..LEER };
/// the Panzerfaust 3's warhead: a shaped charge on a rocket that flies nearly flat and fast, the same through steel at any distance
pub const PANZERFAUST_3: Waffe = Waffe { name: "Panzerfaust 3", munition: Munition::Hohl, flug: Flug::Rakete, kaliber: 110.0, durchschlag: 700.0, v0: 160.0, splitter: 0.5, wirkung: 0.95, spreng: 3.0, ladung: 1.0, scharf: 15.0, wucht: 480.0, ..LEER };
/// the Stinger's missile: it follows the heat its seeker locked on to (schuetze.rs), flares may lure it, it bursts beside what it reaches.  Its
/// seeker sees within the cone `kegel` (the cosine of 2.5 degrees)
pub const STINGER: Waffe = Waffe { name: "Stinger", munition: Munition::Spreng, kaliber: 70.0, durchschlag: 20.0, v0: 750.0, wirkung: 1.1, spreng: 5.0, ladung: 1.0, reichweite: 4_800.0, kegel: 0.999_048, sucht: Sucht::Luft, naehe: 1.5, scharf: 100.0, wucht: 200.0, ..LENK };

// ---- (Munster) what the small drones carry (drohnenflug.rs): the kamikaze drones' warheads go off where the drone meets something, the
// Bayraktar TB2's bombs fall from under its wings (Gefecht::sprengen: blast, crater, what near by gives way)

/// the FPV drone's warhead: light, against what is not armoured
pub const FPV_SPRENGKOPF: Waffe = Waffe { name: "FPV-Drohne", munition: Munition::Hohl, flug: Flug::Rakete, kaliber: 60.0, durchschlag: 90.0, splitter: 0.5, wirkung: 0.9, spreng: 4.0, ladung: 1.2, ..LEER };
/// the Lancet-3's warhead: heavier, breaks a lorry and its load, tears a track at a near miss
pub const LANCET_SPRENGKOPF: Waffe = Waffe { name: "Lancet-3", munition: Munition::Hohl, flug: Flug::Rakete, kaliber: 85.0, durchschlag: 180.0, splitter: 0.6, wirkung: 1.6, spreng: 6.0, ladung: 3.0, ..LEER };
/// a bomb under the TB2's wings: it falls without a motor; a blast of 8 m, a crater of its own
pub const DROHNENBOMBE: Waffe = Waffe { name: "Drohnenbombe", munition: Munition::Spreng, flug: Flug::Rakete, kaliber: 95.0, durchschlag: 60.0, splitter: 0.8, wirkung: 1.5, spreng: 8.0, ladung: 5.0, ..LEER };

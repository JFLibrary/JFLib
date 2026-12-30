// arten -- (Munster) which vehicles and helicopters there are, and what each can do (by hand, after the real ones)
//
//   Art      the kinds, in the order of everything that counts them; a new one is a line of the table `arten!` at the end and its Werte
//   Werte    what it can do
//
// Its model is content/fahrzeuge/NAME.jfs, its dimensions and its armour NAME_masse.jfs and NAME_panzerung.jfs (bauart.rs reads them).

use core::f64::consts::PI;

use crate::autos::Wagenart;
use crate::waffen::*;

const GRAD: f64 = PI / 180.0;

/// what of a gun stays on its target while the hull moves
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stabil {
    Nichts,
    /// only its height
    Hoehe,
    Ganz,
}

/// what it can do
#[derive(Clone, Copy, Debug)]
pub struct Werte {
    pub masse: f64,
    /// forwards and backwards at most (m/s), the push (m/s²) and where its power ends it (m²/s³; a helicopter: how fast it climbs, m/s),
    /// turning on the spot, or about the inner track where they cannot run against each other (rad/s)
    pub vor: f64,
    pub zurueck: f64,
    pub anzug: f64,
    pub kraft: f64,
    pub wenden: f64,
    /// whether its tracks can run against each other, so that it turns on the spot about its middle (an overlaid steering gear: Leopard,
    /// Abrams, Tiger); a planetary or clutch-and-brake box only stops the inner track (T-90M, T-64BV), a controlled differential does
    /// neither (Sherman)
    pub gegenlauf: bool,
    /// the narrowest circle of its middle its tracks are geared for (radius, m; 0: as tight as `wenden` lets it); on the ground they slip,
    /// and it is wider
    pub kreis: f64,
    /// the motor's revolutions a minute: idling, at most
    pub drehzahl: [f64; 2],
    /// the turret's and the gun's speed (rad/s) and how fast they gather it (rad/s²), how far the turret turns to each side, the gun's
    /// limits
    pub turm_tempo: f64,
    pub turm_auf: f64,
    pub rohr_tempo: f64,
    pub rohr_auf: f64,
    pub schwenk: f64,
    pub rohr: [f64; 2],
    pub stabil: Stabil,
    /// the sight's magnifications and the share of their speed turret and gun have at each
    pub zoom: [f64; 3],
    pub zoom_tempo: [f64; 3],
    /// it measures the distance and lifts the gun by itself
    pub rechner: bool,
    /// a radar leads its gun against what flies; a howitzer fires over the hills at a place on the map
    pub radar: bool,
    pub haubitze: bool,
    /// what it fires, the main gun first (waffen.rs)
    pub waffen: &'static [Waffe],
    /// how often its crew can put out a fire
    pub loescher: u8,
    /// the machine guns: shots a second, rounds in a belt, aboard for each
    pub mg_tempo: f64,
    pub gurt: u32,
    pub mg_vorrat: u32,
}

// ---- the tanks

const TIGER: Werte = Werte {
    masse: 57_000.0,
    vor: 10.5,
    zurueck: 3.2,
    anzug: 1.9,
    kraft: 12.0,
    wenden: 0.44,
    gegenlauf: true,
    kreis: 0.0,
    drehzahl: [620.0, 1940.0],
    turm_tempo: 8.51 * GRAD,
    turm_auf: 0.6,
    rohr_tempo: 5.0 * GRAD,
    rohr_auf: 0.45,
    schwenk: PI,
    rohr: [-8.0 * GRAD, 17.0 * GRAD],
    stabil: Stabil::Nichts,
    zoom: [1.5, 2.5, 5.0],
    zoom_tempo: [1.0, 0.62, 0.30],
    rechner: false,
    radar: false,
    haubitze: false,
    waffen: &[KWK_88],
    loescher: 1,
    mg_tempo: 14.0,
    gurt: 150,
    mg_vorrat: 2250,
};

const SHERMAN: Werte = Werte {
    masse: 33_600.0,
    vor: 11.6,
    zurueck: 1.9,
    anzug: 2.2,
    kraft: 13.5,
    wenden: 0.42,
    // (a controlled differential: it does not turn on the spot, and its narrowest circle is 62 feet across where the tracks slip: geared tighter)
    gegenlauf: false,
    kreis: 7.6,
    drehzahl: [650.0, 2600.0],
    turm_tempo: 24.0 * GRAD,
    turm_auf: 0.9,
    rohr_tempo: 7.0 * GRAD,
    rohr_auf: 0.6,
    rohr: [-10.0 * GRAD, 25.0 * GRAD],
    stabil: Stabil::Hoehe,
    zoom: [1.5, 3.0, 5.0],
    zoom_tempo: [0.75, 0.36, 0.17],
    waffen: &[M1_76],
    mg_tempo: 9.0,
    gurt: 250,
    mg_vorrat: 3000,
    ..TIGER
};

const LEOPARD: Werte = Werte {
    masse: 66_500.0,
    vor: 18.5,
    zurueck: 8.5,
    anzug: 3.1,
    kraft: 20.0,
    // (once round on the spot in ten seconds)
    wenden: 0.63,
    gegenlauf: true,
    kreis: 0.0,
    drehzahl: [700.0, 2600.0],
    turm_tempo: 40.0 * GRAD,
    turm_auf: 2.0,
    rohr_tempo: 14.0 * GRAD,
    rohr_auf: 1.4,
    schwenk: PI,
    rohr: [-9.0 * GRAD, 20.0 * GRAD],
    stabil: Stabil::Ganz,
    zoom: [2.0, 4.0, 12.0],
    zoom_tempo: [0.50, 0.20, 0.06],
    rechner: true,
    radar: false,
    haubitze: false,
    waffen: &[L55_120, SPRENG_120],
    loescher: 2,
    mg_tempo: 20.0,
    gurt: 250,
    mg_vorrat: 4500,
};

const ABRAMS: Werte = Werte {
    masse: 63_000.0,
    vor: 18.0,
    zurueck: 9.5,
    anzug: 3.2,
    kraft: 20.5,
    wenden: 0.69,
    drehzahl: [900.0, 3000.0],
    rohr: [-10.0 * GRAD, 20.0 * GRAD],
    zoom: [3.0, 6.0, 13.0],
    zoom_tempo: [0.32, 0.14, 0.055],
    waffen: &[M256_120, SPRENG_120],
    mg_tempo: 12.5,
    gurt: 200,
    mg_vorrat: 5000,
    ..LEOPARD
};

const T_90M: Werte = Werte {
    masse: 48_000.0,
    vor: 16.7,
    zurueck: 2.2,
    anzug: 2.9,
    kraft: 17.3,
    // (two planetary side gearboxes: the inner track stops and it turns about it)
    wenden: 0.6,
    gegenlauf: false,
    drehzahl: [800.0, 2000.0],
    turm_tempo: 32.0 * GRAD,
    turm_auf: 1.6,
    rohr_tempo: 9.0 * GRAD,
    rohr_auf: 1.0,
    rohr: [-5.0 * GRAD, 14.0 * GRAD],
    zoom: [2.7, 5.0, 12.0],
    zoom_tempo: [0.36, 0.17, 0.06],
    waffen: &[A46_125, SPRENG_120],
    mg_tempo: 12.0,
    gurt: 250,
    mg_vorrat: 2000,
    ..LEOPARD
};

// ---- infantry fighting vehicles and the like

const PUMA: Werte = Werte {
    masse: 43_000.0,
    vor: 19.4,
    zurueck: 8.3,
    anzug: 3.5,
    kraft: 18.5,
    wenden: 0.95,
    drehzahl: [800.0, 3600.0],
    turm_tempo: 60.0 * GRAD,
    turm_auf: 3.0,
    rohr_tempo: 45.0 * GRAD,
    rohr_auf: 2.4,
    rohr: [-10.0 * GRAD, 45.0 * GRAD],
    zoom: [2.0, 5.0, 12.0],
    zoom_tempo: [0.45, 0.18, 0.065],
    waffen: &[MK30, SPIKE],
    mg_tempo: 14.8,
    gurt: 200,
    mg_vorrat: 2000,
    ..LEOPARD
};

/// light, with three weapons in one cradle: the thin barrel for what is thin, the thick one's shells for the rest
const BMP_3: Werte = Werte {
    masse: 18_700.0,
    vor: 19.4,
    zurueck: 5.6,
    anzug: 3.2,
    kraft: 19.5,
    wenden: 0.95,
    drehzahl: [700.0, 2000.0],
    turm_tempo: 35.0 * GRAD,
    turm_auf: 1.8,
    rohr_tempo: 30.0 * GRAD,
    rohr_auf: 1.8,
    rohr: [-6.0 * GRAD, 60.0 * GRAD],
    waffen: &[A72_30, A70_100],
    loescher: 1,
    mg_vorrat: 2000,
    ..PUMA
};

/// two barrels and two radars on the hull of a Leopard 1: nothing flies near it for long
const GEPARD: Werte = Werte {
    masse: 47_500.0,
    vor: 18.0,
    zurueck: 6.7,
    anzug: 2.4,
    kraft: 12.9,
    wenden: 0.72,
    drehzahl: [750.0, 2200.0],
    turm_tempo: 90.0 * GRAD,
    turm_auf: 5.0,
    rohr_tempo: 45.0 * GRAD,
    rohr_auf: 4.0,
    rohr: [-10.0 * GRAD, 85.0 * GRAD],
    zoom: [1.5, 4.0, 10.0],
    zoom_tempo: [0.55, 0.22, 0.08],
    radar: true,
    waffen: &[KDA_35],
    gurt: 0,
    mg_vorrat: 0,
    ..LEOPARD
};

/// a gun that throws over the hills: on the map one shows it a place; thin steel, it keeps away from the others
const PZH_2000: Werte = Werte {
    masse: 55_800.0,
    vor: 16.7,
    zurueck: 3.3,
    anzug: 2.2,
    kraft: 12.6,
    wenden: 0.58,
    drehzahl: [650.0, 2700.0],
    turm_tempo: 14.0 * GRAD,
    turm_auf: 0.7,
    rohr_tempo: 9.0 * GRAD,
    rohr_auf: 0.7,
    rohr: [-2.5 * GRAD, 65.0 * GRAD],
    zoom: [2.0, 4.0, 8.0],
    zoom_tempo: [0.5, 0.25, 0.12],
    haubitze: true,
    waffen: &[PZH_155],
    ..LEOPARD
};

/// a gun on wheels that a lorry pulls (anhaenger.rs; wenden: how fast its crew turns the whole of it): it swings a little to each side
const FELDHAUBITZE: Werte = Werte {
    masse: 9_000.0,
    vor: 0.0,
    zurueck: 0.0,
    wenden: 9.0 * GRAD,
    drehzahl: [0.0; 2],
    turm_tempo: 10.0 * GRAD,
    schwenk: 20.0 * GRAD,
    rohr: [-2.0 * GRAD, 52.0 * GRAD],
    stabil: Stabil::Nichts,
    waffen: &[FELD_155],
    loescher: 0,
    gurt: 0,
    mg_vorrat: 0,
    ..PZH_2000
};

/// over iron sights one leans in and looks harder, no more; a weapon station's camera (sicht.rs) comes near like a sight
const KIMME_ZOOM: [f64; 3] = [1.0, 1.5, 2.2];
const KIMME_TEMPO: [f64; 3] = [0.8, 0.55, 0.35];
const SCHIRM_ZOOM: [f64; 3] = [1.5, 4.0, 10.0];
const SCHIRM_TEMPO: [f64; 3] = [0.55, 0.22, 0.08];

/// what the engineers' vehicles have in common: a machine gun on a ring, turned by hand, no sight worth the name
const DIENST: Werte = Werte {
    turm_tempo: 120.0 * GRAD,
    turm_auf: 9.0,
    rohr_tempo: 80.0 * GRAD,
    rohr_auf: 8.0,
    rohr: [-10.0 * GRAD, 45.0 * GRAD],
    stabil: Stabil::Nichts,
    zoom: KIMME_ZOOM,
    zoom_tempo: KIMME_TEMPO,
    rechner: false,
    gurt: 0,
    mg_vorrat: 0,
    ..LEOPARD
};

/// a shovel in front, an arm that digs: no gun but the one at the hatch
const DACHS: Werte = Werte {
    masse: 43_000.0,
    vor: 17.2,
    zurueck: 6.9,
    anzug: 2.3,
    kraft: 14.0,
    wenden: 0.72,
    waffen: &[MG5],
    ..DIENST
};

/// the Leopard 2's hull with a crane, a winch and a shovel: whoever stops beside it is mended
const BUEFFEL: Werte = Werte {
    masse: 54_300.0,
    vor: 18.9,
    zurueck: 8.3,
    anzug: 2.6,
    kraft: 20.0,
    wenden: 0.85,
    waffen: &[MG5],
    ..DIENST
};

/// the American one: a thin fast barrel, two missiles in a box at its side that swings up for them
const BRADLEY: Werte = Werte {
    masse: 30_400.0,
    vor: 17.0,
    zurueck: 5.0,
    anzug: 2.9,
    kraft: 14.8,
    wenden: 0.92,
    drehzahl: [700.0, 2600.0],
    turm_tempo: 60.0 * GRAD,
    rohr_tempo: 45.0 * GRAD,
    rohr: [-10.0 * GRAD, 59.0 * GRAD],
    waffen: &[M242, TOW],
    mg_vorrat: 2200,
    ..PUMA
};

/// the Ukrainian one: light and low under its bricks, an older gun of the same bore
const T_64BV: Werte = Werte {
    masse: 42_400.0,
    vor: 16.8,
    zurueck: 1.6,
    anzug: 2.5,
    kraft: 12.3,
    wenden: 0.6,
    turm_tempo: 18.0 * GRAD,
    rohr: [-6.0 * GRAD, 14.0 * GRAD],
    waffen: &[A46_125_ALT, SPRENG_120],
    ..T_90M
};

/// it carries its bridge on its back
const LEGUAN: Werte = Werte {
    masse: 63_000.0,
    vor: 17.5,
    zurueck: 7.0,
    anzug: 2.2,
    kraft: 17.0,
    wenden: 0.62,
    waffen: &[MG5],
    ..DIENST
};

// ---- on wheels (wenden has no meaning: they steer)

const BOXER: Werte = Werte {
    masse: 36_500.0,
    vor: 28.6,
    zurueck: 7.0,
    anzug: 3.2,
    kraft: 22.0,
    wenden: 0.5,
    drehzahl: [650.0, 2300.0],
    turm_tempo: 70.0 * GRAD,
    turm_auf: 4.0,
    rohr_tempo: 45.0 * GRAD,
    rohr_auf: 3.0,
    rohr: [-12.0 * GRAD, 70.0 * GRAD],
    zoom: [1.5, 4.0, 10.0],
    zoom_tempo: [0.55, 0.22, 0.08],
    waffen: &[M2_127],
    gurt: 0,
    mg_vorrat: 0,
    ..LEOPARD
};

/// the Boxer with a gun against what flies: its radar leads the barrel
const SKYRANGER_35: Werte = Werte {
    masse: 38_500.0,
    turm_tempo: 110.0 * GRAD,
    turm_auf: 7.0,
    rohr_tempo: 80.0 * GRAD,
    rohr_auf: 6.0,
    rohr: [-10.0 * GRAD, 85.0 * GRAD],
    radar: true,
    waffen: &[KDG_35],
    gurt: 200,
    mg_vorrat: 1200,
    ..BOXER
};

/// a light open car with a machine gun on a post: fast, small, and nothing on it stops a bullet
pub(crate) const JEEP: Werte = Werte {
    masse: 2_350.0,
    vor: 31.0,
    zurueck: 8.0,
    anzug: 4.2,
    kraft: 27.0,
    drehzahl: [750.0, 4200.0],
    turm_tempo: 120.0 * GRAD,
    turm_auf: 9.0,
    rohr_tempo: 80.0 * GRAD,
    rohr_auf: 8.0,
    rohr: [-10.0 * GRAD, 40.0 * GRAD],
    stabil: Stabil::Nichts,
    zoom: KIMME_ZOOM,
    zoom_tempo: KIMME_TEMPO,
    rechner: false,
    waffen: &[MG5],
    loescher: 0,
    ..BOXER
};

/// the American one: twice the weight, a heavy machine gun in a ring on its roof
const HMMWV: Werte = Werte {
    masse: 4_700.0,
    vor: 30.0,
    anzug: 3.8,
    kraft: 25.0,
    drehzahl: [700.0, 3600.0],
    turm_tempo: 90.0 * GRAD,
    rohr_tempo: 70.0 * GRAD,
    rohr: [-10.0 * GRAD, 45.0 * GRAD],
    waffen: &[M2_127],
    ..JEEP
};

/// a lorry: slow to start, a crowd on its bed, a machine gun over the cab
const LKW_HX: Werte = Werte {
    masse: 19_500.0,
    vor: 25.0,
    zurueck: 6.0,
    anzug: 2.5,
    kraft: 14.0,
    drehzahl: [600.0, 2100.0],
    rohr: [-10.0 * GRAD, 45.0 * GRAD],
    waffen: &[MG5],
    ..JEEP
};

// ---- the helicopters (wenden: how fast they turn about themselves in the hover)

/// a heavy one with two rotors, its cannon at the right side: it aims with the whole helicopter
const KA_52: Werte = Werte {
    masse: 10_400.0,
    vor: 74.0,
    zurueck: 22.0,
    anzug: 6.0,
    kraft: 12.5,
    wenden: 1.25,
    gegenlauf: true,
    kreis: 0.0,
    drehzahl: [600.0, 1500.0],
    turm_tempo: 70.0 * GRAD,
    turm_auf: 6.0,
    rohr_tempo: 60.0 * GRAD,
    rohr_auf: 6.0,
    schwenk: 9.0 * GRAD,
    rohr: [-37.0 * GRAD, 3.0 * GRAD],
    stabil: Stabil::Ganz,
    zoom: [1.5, 4.0, 12.0],
    zoom_tempo: [0.75, 0.28, 0.09],
    rechner: true,
    radar: false,
    haubitze: false,
    waffen: &[A42_30, RAKETE_80, WICHR],
    loescher: 1,
    mg_tempo: 10.0,
    gurt: 0,
    mg_vorrat: 0,
};

/// whether a masse file is a helicopter's (a const look for its key; it stands near the top, and the look ends there: read to their ends, some
/// seventy files were more than a const may take)
const fn luft(t: &str) -> bool {
    let (t, k) = (t.as_bytes(), b"let ANTRIEB = \"luft\"");
    let mut i = 0;
    while i + k.len() <= t.len() {
        let mut j = 0;
        while j < k.len() && t[i + j] == k[j] {
            j += 1;
        }
        if j == k.len() {
            return true;
        }
        if j > 11 {
            return false;
        }
        i += 1;
    }
    false
}

/// light and nimble, its sight over the rotor: it looks over a wood without showing itself
const UH_TIGER: Werte = Werte {
    masse: 6_000.0,
    vor: 78.0,
    zurueck: 24.0,
    anzug: 6.8,
    kraft: 11.5,
    wenden: 1.45,
    schwenk: 5.0 * GRAD,
    rohr: [-10.0 * GRAD, 5.0 * GRAD],
    waffen: &[M2_127, RAKETE_70, HOT],
    ..KA_52
};

/// the same with a cannon under its nose that looks to both sides
const TIGRE_HAD: Werte = Werte {
    masse: 6_600.0,
    vor: 76.0,
    kraft: 12.0,
    turm_tempo: 100.0 * GRAD,
    rohr_tempo: 70.0 * GRAD,
    schwenk: 90.0 * GRAD,
    rohr: [-30.0 * GRAD, 28.0 * GRAD],
    waffen: &[GIAT_30, RAKETE_70, HELLFIRE],
    ..UH_TIGER
};

/// the heaviest of the western ones, its cannon under the belly looks almost everywhere
const AH_64E: Werte = Werte {
    masse: 9_200.0,
    vor: 79.0,
    zurueck: 24.0,
    anzug: 6.4,
    kraft: 12.0,
    wenden: 1.3,
    turm_tempo: 100.0 * GRAD,
    rohr_tempo: 80.0 * GRAD,
    schwenk: 86.0 * GRAD,
    rohr: [-60.0 * GRAD, 11.0 * GRAD],
    waffen: &[M230, RAKETE_70, HELLFIRE],
    ..KA_52
};

/// the oldest and the fastest straight ahead, heavy in a bend: a gun of four barrels, room for eight soldiers
const MI_24: Werte = Werte {
    masse: 11_200.0,
    vor: 86.0,
    zurueck: 18.0,
    anzug: 6.1,
    kraft: 10.5,
    wenden: 1.0,
    turm_tempo: 60.0 * GRAD,
    rohr_tempo: 50.0 * GRAD,
    schwenk: 60.0 * GRAD,
    rohr: [-60.0 * GRAD, 20.0 * GRAD],
    waffen: &[YAKB_127, RAKETE_80, STURM],
    ..KA_52
};

/// narrow and armoured, its cannon looks far to both sides, sixteen missiles at its wings
const MI_28N: Werte = Werte {
    masse: 10_900.0,
    vor: 82.0,
    zurueck: 22.0,
    anzug: 6.2,
    kraft: 13.0,
    wenden: 1.2,
    turm_tempo: 90.0 * GRAD,
    rohr_tempo: 70.0 * GRAD,
    schwenk: 110.0 * GRAD,
    rohr: [-40.0 * GRAD, 13.0 * GRAD],
    waffen: &[A42_30, RAKETE_80, ATAKA],
    ..KA_52
};

/// an aircraft with fixed wings (how it flies: jet.rs): two engines, a gun in the wing's root, missiles and bombs under it
const EUROFIGHTER: Werte = Werte {
    masse: 15_800.0,
    vor: 410.0,
    zurueck: 0.0,
    anzug: 11.0,
    kraft: 150.0,
    wenden: 0.6,
    drehzahl: [4000.0, 10_000.0],
    turm_tempo: 1.0,
    rohr_tempo: 1.0,
    schwenk: 0.0,
    rohr: [0.0, 0.0],
    stabil: Stabil::Nichts,
    zoom: [1.0, 1.0, 1.0],
    zoom_tempo: [1.0, 1.0, 1.0],
    waffen: &[BK_27, IRIS_T, METEOR, BRIMSTONE, LENKBOMBE],
    ..KA_52
};

/// A lightly loaded transport. No gun, stores or ammunition.
const A400M: Werte = Werte {
    masse: 98_000.0,
    vor: 220.0,
    anzug: 3.2,
    kraft: 320.0,
    drehzahl: [450.0, 850.0],
    waffen: &[],
    ..EUROFIGHTER
};

/// The small transport: 29 t empty, with fuel for a short flight. No gun, stores or ammunition.
const C160: Werte = Werte { masse: 42_000.0, vor: 180.0, anzug: 2.6, drehzahl: [500.0, 860.0], ..A400M };

/// (Munster) the reconnaissance plane: a big business jet, light for its thrust, no weapon (what it finds: aufklaerung.rs)
const PEGASUS: Werte = Werte {
    masse: 40_000.0,
    vor: 250.0,
    anzug: 3.4,
    kraft: 130.0,
    drehzahl: [3000.0, 8200.0],
    waffen: &[],
    ..EUROFIGHTER
};

/// The largest of the transports: fuel for a short way, no gun, 28 wheels.
const C5: Werte = Werte {
    masse: 230_000.0,
    vor: 235.0,
    anzug: 3.0,
    kraft: 300.0,
    drehzahl: [900.0, 3600.0],
    waffen: &[],
    ..EUROFIGHTER
};

/// (Munster) the flying radar: a four-engined airliner with a dome on its back, fuel for some hours, no weapon (awacs.rs)
const E_3A: Werte = Werte {
    masse: 108_000.0,
    vor: 235.0,
    anzug: 3.0,
    kraft: 240.0,
    drehzahl: [2600.0, 6800.0],
    waffen: &[],
    ..EUROFIGHTER
};

/// a rough-terrain forklift: slow, heavy, four driven and steered wheels as high as a man's hip
const STAPLER: Werte = Werte {
    masse: 16_800.0,
    vor: 8.3,
    zurueck: 6.5,
    anzug: 1.7,
    kraft: 6.0,
    drehzahl: [750.0, 2300.0],
    waffen: &[],
    ..JEEP
};

/// (the heavy transporter, tieflader.rs) a tractor of eight driven wheels with what lies on its saddle by itself: 500 kW before 28 t
const SLT_MAMMUT: Werte = Werte {
    masse: 28_000.0,
    vor: 24.7,
    zurueck: 5.0,
    anzug: 2.7,
    kraft: 17.9,
    drehzahl: [600.0, 2100.0],
    waffen: &[],
    ..JEEP
};

/// its low-loader: seven axles under a deck for one tank or several smaller vehicles
const SLT_TIEFLADER: Werte = Werte {
    masse: 28_000.0,
    ..VERSORGUNGSANHAENGER
};

/// a trailer for supplies (anhaenger.rs, ladung.rs): it only rolls, nobody turns it by hand
const VERSORGUNGSANHAENGER: Werte = Werte {
    masse: 4_900.0,
    vor: 0.0,
    zurueck: 0.0,
    wenden: 0.0,
    drehzahl: [0.0; 2],
    waffen: &[],
    loescher: 0,
    ..JEEP
};

/// (the model list) the howitzer of the other side: lighter than the PzH 2000, a shorter barrel, a machine gun on its cupola
const MSTA_S: Werte = Werte {
    masse: 42_000.0,
    vor: 16.7,
    zurueck: 2.2,
    anzug: 2.2,
    kraft: 13.2,
    wenden: 0.60,
    drehzahl: [800.0, 2000.0],
    turm_tempo: 11.0 * GRAD,
    rohr_tempo: 5.0 * GRAD,
    rohr: [-4.0 * GRAD, 68.0 * GRAD],
    waffen: &[MSTA_152],
    ..PZH_2000
};

/// a transport helicopter: no weapon, heavy, a cabin with a ramp
const NH90: Werte = Werte {
    masse: 8_800.0,
    vor: 83.0,
    zurueck: 15.0,
    anzug: 5.8,
    kraft: 10.5,
    wenden: 0.95,
    waffen: &[],
    ..UH_TIGER
};

/// one engine, everything in two bays: a gun in its shoulder, two missiles against what flies, two bombs
const F_35A: Werte = Werte { masse: 18_500.0, vor: 390.0, anzug: 9.0, waffen: &[GAU_22, METEOR_2, LENKBOMBE_2], ..EUROFIGHTER };

/// its sister with the lift fan: heavier, no gun aboard
const F_35B: Werte = Werte { masse: 18_900.0, waffen: &[METEOR_2, LENKBOMBE_2], ..F_35A };

/// (the model list) the recovery vehicle on the T-90's chassis: a crane, a blade that props it, a winch
const BREM_1M: Werte = Werte { masse: 45_000.0, vor: 16.7, zurueck: 1.6, anzug: 2.4, kraft: 14.0, wenden: 0.66, waffen: &[M2_127], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..BUEFFEL };

/// (the model list) the engineers' vehicle on the T-90's hull: a blade in two wings, a telescopic arm on a turning cabin
const IMR_3: Werte = Werte { masse: 50_800.0, vor: 16.7, zurueck: 1.6, anzug: 2.1, kraft: 14.5, wenden: 0.60, waffen: &[M2_127], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..DIENST };

/// the British one: heavy, slower than the Leopard, a rifled barrel
const CHALLENGER_2: Werte = Werte { masse: 64_000.0, vor: 16.4, zurueck: 8.0, anzug: 2.6, kraft: 18.0, wenden: 0.58, waffen: &[L30_120, SPRENG_120], ..LEOPARD };

/// a missile on a tripod, one man behind it: it turns all round, he aims it by hand
const SPIKE_LR2: Werte = Werte {
    masse: 60.0,
    turm_tempo: 45.0 * GRAD,
    turm_auf: 4.0,
    rohr_tempo: 25.0 * GRAD,
    schwenk: PI,
    rohr: [-10.0 * GRAD, 25.0 * GRAD],
    zoom: [2.0, 5.0, 10.0],
    haubitze: false,
    waffen: &[SPIKE_1],
    ..FELDHAUBITZE
};

const KORNET_EM: Werte = Werte { waffen: &[KORNET], ..SPIKE_LR2 };

/// (the model list) the mortar on its base plate: laid on the map like a howitzer, only steep; two men turn it on its plate
const MOERSER: Werte = Werte {
    masse: 260.0,
    turm_tempo: 12.0 * GRAD,
    schwenk: 10.0 * GRAD,
    rohr: [45.0 * GRAD, 80.0 * GRAD],
    waffen: &[MOERSER_120],
    ..FELDHAUBITZE
};

/// the Challenger 2's hull with a crane, a blade and a winch
const CRARRV: Werte = Werte { masse: 61_200.0, vor: 16.4, zurueck: 8.0, anzug: 2.4, kraft: 18.5, wenden: 0.60, waffen: &[L7A2], ..BUEFFEL };

/// two barrels against what flies on a cross carriage a lorry pulls: it turns all round by its own current, a radar beside it leads it
const FLAK_35: Werte = Werte {
    masse: 6_700.0,
    turm_tempo: 95.0 * GRAD,
    turm_auf: 5.0,
    rohr_tempo: 60.0 * GRAD,
    rohr_auf: 5.0,
    schwenk: PI,
    rohr: [-5.0 * GRAD, 85.0 * GRAD],
    zoom: [1.5, 4.0, 10.0],
    zoom_tempo: [0.55, 0.22, 0.08],
    radar: true,
    haubitze: false,
    waffen: &[GDF_35],
    ..FELDHAUBITZE
};

/// the T-90's chassis with a bridge of 24 m in three parts; under the bridge its machine gun has little room
const MTU_90: Werte = Werte { masse: 46_500.0, vor: 16.7, zurueck: 1.6, anzug: 2.3, kraft: 15.0, wenden: 0.64, rohr: [-5.0 * GRAD, 5.0 * GRAD], waffen: &[M2_127], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..DIENST };

/// the Challenger 2's hull with a wide plough, an arm that digs, bundles of pipes to fill a ditch
const TROJAN: Werte = Werte { masse: 62_500.0, vor: 16.4, zurueck: 8.0, anzug: 2.3, kraft: 18.0, wenden: 0.60, waffen: &[L7A2], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..DIENST };

/// the Challenger's chassis with a scissors bridge of 26 m; under the bridge its machine gun has little room
const TITAN: Werte = Werte { masse: 62_500.0, vor: 16.4, zurueck: 8.0, anzug: 2.3, kraft: 18.0, wenden: 0.60, rohr: [-5.0 * GRAD, 3.0 * GRAD], waffen: &[L7A2], ..DIENST };

/// the Abrams's hull with a plough across its whole width and two launchers for clearing lines
const M1150_ABV: Werte = Werte { masse: 65_000.0, vor: 18.0, zurueck: 8.0, anzug: 2.4, kraft: 19.0, wenden: 0.62, rohr: [-8.0 * GRAD, 30.0 * GRAD], waffen: &[M2_127], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..DIENST };

/// the Leopard 2's hull with a mine plough, a crane and two clearing lines, a machine gun on a remote station
const KEILER: Werte = Werte { masse: 63_000.0, vor: 18.0, zurueck: 8.6, anzug: 2.6, kraft: 19.5, wenden: 0.62, rohr: [-8.0 * GRAD, 60.0 * GRAD], waffen: &[M2_127], ..DIENST };

/// the British infantry fighting vehicle: a gun loaded by clips of three, slow and exact
const WARRIOR: Werte = Werte { masse: 28_000.0, vor: 20.8, zurueck: 11.0, anzug: 3.0, kraft: 15.5, wenden: 0.90, turm_tempo: 45.0 * GRAD, rohr_tempo: 35.0 * GRAD, rohr: [-10.0 * GRAD, 45.0 * GRAD], waffen: &[RARDEN_30], mg_vorrat: 2000, ..BRADLEY };

/// the Abrams's hull with a scissors bridge of 19 m
const M1074_JAB: Werte = Werte { masse: 64_000.0, vor: 18.0, zurueck: 8.0, anzug: 2.4, kraft: 19.0, wenden: 0.60, rohr: [-5.0 * GRAD, 5.0 * GRAD], waffen: &[M2_127], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..DIENST };

/// the British howitzer on tracks: a shorter tube, a turret that turns slowly
const AS90: Werte = Werte { masse: 45_000.0, vor: 15.3, zurueck: 2.8, anzug: 2.1, kraft: 11.0, wenden: 0.58, turm_tempo: 10.0 * GRAD, rohr_tempo: 10.0 * GRAD, rohr: [-5.0 * GRAD, 70.0 * GRAD], waffen: &[AS90_155], mg_vorrat: 1000, ..PZH_2000 };

/// the American howitzer on the Bradley's running gear
const M109A7: Werte = Werte { masse: 35_400.0, vor: 16.9, zurueck: 3.0, anzug: 2.4, kraft: 14.0, wenden: 0.66, turm_tempo: 12.0 * GRAD, rohr_tempo: 9.0 * GRAD, rohr: [-3.0 * GRAD, 75.0 * GRAD], waffen: &[M284_155], ..PZH_2000 };

/// the American recovery vehicle: an A-frame that swings over the bow, a blade that props it
const M88A2: Werte = Werte { masse: 63_500.0, vor: 13.3, zurueck: 4.0, anzug: 2.0, kraft: 14.0, wenden: 0.55, waffen: &[M2_127], zoom: SCHIRM_ZOOM, zoom_tempo: SCHIRM_TEMPO, ..BUEFFEL };

/// light and low: the same calibre as the BMP-3's thin barrel, a missile on the turret's roof
const BMP_2: Werte = Werte { masse: 14_300.0, vor: 18.0, zurueck: 2.8, anzug: 3.0, kraft: 17.0, rohr: [-5.0 * GRAD, 74.0 * GRAD], waffen: &[A42_BMP, KONKURS], ..BMP_3 };

/// four barrels and twelve missiles on a lorry: a radar that turns, one that leads
const PANZIR_S1: Werte = Werte { masse: 30_000.0, vor: 23.0, zurueck: 5.0, anzug: 2.2, kraft: 11.5, turm_tempo: 100.0 * GRAD, rohr_tempo: 70.0 * GRAD, rohr: [-5.0 * GRAD, 87.0 * GRAD], waffen: &[A38_30, E6_57], gurt: 0, mg_vorrat: 0, ..SKYRANGER_35 };

/// the British one: heavier than it looks, a floor like a boat's against mines
const FOXHOUND: Werte = Werte { masse: 7_500.0, vor: 34.0, anzug: 3.4, kraft: 19.0, drehzahl: [700.0, 4000.0], waffen: &[L7A2], ..HMMWV };

/// the British lorry: two axles, shorter and lighter than the German one
const MAN_SV: Werte = Werte { masse: 14_000.0, anzug: 2.7, kraft: 15.0, waffen: &[L7A2], ..LKW_HX };

/// the French one: the lightest of the western ones, two men in its turret, a machine loads
const LECLERC: Werte = Werte { masse: 56_000.0, vor: 19.7, zurueck: 10.5, anzug: 3.6, kraft: 23.5, wenden: 0.68, rohr: [-8.0 * GRAD, 20.0 * GRAD], waffen: &[CN120_26, SPRENG_120], mg_tempo: 12.0, gurt: 200, mg_vorrat: 1100, ..LEOPARD };

/// the Leclerc's recovery vehicle, one road wheel longer
const LECLERC_DNG: Werte = Werte { masse: 59_000.0, vor: 18.5, zurueck: 10.0, anzug: 2.9, kraft: 21.5, wenden: 0.62, waffen: &[MAG_58], ..BUEFFEL };

/// the Russian lorry: three axles, benches on its bed
const KAMAZ_5350: Werte = Werte { masse: 14_000.0, vor: 26.0, anzug: 2.7, kraft: 15.0, waffen: &[PKP], ..LKW_HX };

/// the Russian one: high on its wheels, a heavy machine gun in a ring on its roof
const TIGR_M: Werte = Werte { masse: 7_800.0, vor: 33.0, anzug: 3.3, kraft: 19.0, rohr: [-10.0 * GRAD, 60.0 * GRAD], waffen: &[KORD], ..HMMWV };

/// eight fast missiles on a small tracked carrier: no radar, its gunner looks for himself
const STORMER_HVM: Werte = Werte { masse: 13_500.0, vor: 22.0, zurueck: 6.0, anzug: 3.2, kraft: 14.0, wenden: 0.95, turm_tempo: 60.0 * GRAD, rohr_tempo: 40.0 * GRAD, rohr: [-5.0 * GRAD, 60.0 * GRAD], waffen: &[STARSTREAK], gurt: 0, mg_vorrat: 0, ..WARRIOR };

/// the French infantry fighting vehicle: eight wheels, one man in its turret
const VBCI: Werte = Werte { masse: 28_000.0, vor: 27.8, anzug: 3.0, kraft: 19.0, turm_tempo: 50.0 * GRAD, rohr_tempo: 40.0 * GRAD, rohr: [-7.0 * GRAD, 45.0 * GRAD], stabil: Stabil::Ganz, zoom: [2.5, 5.0, 10.0], zoom_tempo: [0.40, 0.18, 0.07], rechner: true, waffen: &[M811], mg_tempo: 14.0, gurt: 200, mg_vorrat: 1000, ..BOXER };

/// (the model list) the older recovery vehicle, on the T-72's hull: a crane on its left, a blade that props it
const BREM_1: Werte = Werte { masse: 41_000.0, vor: 16.7, zurueck: 1.6, anzug: 2.3, kraft: 13.0, wenden: 0.64, waffen: &[PKP], ..BUEFFEL };

/// the older engineers' vehicle, on the T-72's hull: a blade in two wings, an arm with a grab beside its operator's cabin
const IMR_2: Werte = Werte { masse: 44_300.0, vor: 15.3, zurueck: 1.6, anzug: 2.1, kraft: 13.0, wenden: 0.60, waffen: &[PKP], ..DIENST };

/// the American lorry: three axles, all driven, a canvas over its bed
const FMTV_M1083: Werte = Werte { masse: 13_000.0, vor: 26.0, anzug: 2.7, kraft: 15.0, waffen: &[M240B], ..LKW_HX };

/// eight wheels, four radars, an unmanned turret with a light gun and four small missiles (the two big ones on its rail are only to look at)
const M_SHORAD: Werte = Werte { masse: 20_500.0, vor: 26.9, zurueck: 6.0, anzug: 2.9, kraft: 17.0, turm_tempo: 57.0 * GRAD, rohr_tempo: 50.0 * GRAD, rohr: [-20.0 * GRAD, 60.0 * GRAD], waffen: &[XM914, STINGER_4], ..SKYRANGER_35 };

/// the small French scout car: low, light, quick
const VBL: Werte = Werte { masse: 3_600.0, vor: 26.4, anzug: 3.6, kraft: 21.0, drehzahl: [750.0, 4000.0], waffen: &[M2_127], ..HMMWV };

/// the German scout car: low and wide, quick, the machine gun on a station fired from inside, behind it the observation head on its mast (mast.rs)
const FENNEK: Werte = Werte { masse: 10_300.0, vor: 31.9, zurueck: 7.5, anzug: 3.6, kraft: 17.2, drehzahl: [700.0, 2800.0], turm_tempo: 70.0 * GRAD, turm_auf: 4.0, rohr_tempo: 45.0 * GRAD, rohr_auf: 3.0, rohr: [-15.0 * GRAD, 55.0 * GRAD], stabil: Stabil::Ganz, zoom: [1.5, 4.0, 10.0], zoom_tempo: [0.55, 0.22, 0.08], rechner: true, waffen: &[M2_127], loescher: 1, ..HMMWV };

/// a howitzer on a lorry's bed: it only swings a little to each side, the lorry turns for the rest, its spade goes down when it stands
const CAESAR: Werte = Werte { masse: 17_700.0, vor: 25.0, zurueck: 5.0, anzug: 2.5, kraft: 14.0, drehzahl: [600.0, 2300.0], schwenk: 17.0 * GRAD, turm_tempo: 8.0 * GRAD, rohr_tempo: 8.0 * GRAD, rohr: [0.0, 66.0 * GRAD], waffen: &[CAESAR_155], gurt: 0, mg_vorrat: 0, ..PZH_2000 };

/// the French engineers' vehicle on the AMX-30's hull: a wide blade, an arm with a bucket on its right
const EBG: Werte = Werte { masse: 38_000.0, vor: 18.0, zurueck: 6.0, anzug: 2.4, kraft: 14.0, wenden: 0.66, waffen: &[MAG_58], ..DIENST };

/// a French armoured car: on its roof two missiles that look for what flies, a heavy machine gun beside them
const SERVAL_MISTRAL: Werte = Werte { masse: 16_000.0, vor: 27.8, anzug: 3.0, kraft: 17.0, drehzahl: [650.0, 2500.0], turm_tempo: 70.0 * GRAD, rohr_tempo: 50.0 * GRAD, rohr: [-10.0 * GRAD, 70.0 * GRAD], waffen: &[M2_127, MISTRAL_2], ..HMMWV };

/// a Ukrainian howitzer on an eight-wheeled lorry: thirty degrees to each side, for the rest the lorry turns
const BOHDANA: Werte = Werte { masse: 28_000.0, vor: 22.2, zurueck: 4.5, schwenk: 30.0 * GRAD, rohr: [0.0, 65.0 * GRAD], waffen: &[BOHDANA_155], ..CAESAR };

/// a Ukrainian armoured patrol car for ten, a heavy machine gun in its roof hatch
const KOSAK_2: Werte = Werte { masse: 13_500.0, vor: 30.5, anzug: 2.8, kraft: 16.0, drehzahl: [650.0, 2500.0], rohr: [-15.0 * GRAD, 60.0 * GRAD], waffen: &[M2_127], ..HMMWV };

/// the French lorry: three axles, a bonnet, canvas doors, a machine gun in a ring over the cab
const GBC_180: Werte = Werte { masse: 11_000.0, vor: 24.4, zurueck: 2.8, anzug: 2.5, kraft: 14.0, waffen: &[MAG_58], ..LKW_HX };

/// a French bridge layer on five axles with a bridge of 26 m
const SPRAT: Werte = Werte { masse: 58_500.0, vor: 19.4, zurueck: 4.0, anzug: 1.9, kraft: 11.0, waffen: &[MAG_58], ..LKW_HX };

/// the Ukrainian lorry: a long bonnet, three axles on big tyres, slower than the others
const KRAZ_6322: Werte = Werte { masse: 17_000.0, vor: 22.2, zurueck: 2.8, anzug: 2.3, kraft: 14.0, waffen: &[PKM], ..LKW_HX };

/// the T-55's hull with a bridge of 20 m whose ends lie folded on it; under the bridge its machine gun has little room
const MTU_20: Werte = Werte { masse: 37_000.0, vor: 13.9, zurueck: 1.8, anzug: 2.0, kraft: 14.0, wenden: 0.60, rohr: [-5.0 * GRAD, 8.0 * GRAD], waffen: &[PKM], ..DIENST };

/// the big British one: three engines, five blades, slower to turn than the NH90
const MERLIN: Werte = Werte { masse: 12_500.0, vor: 80.0, zurueck: 14.0, anzug: 5.5, kraft: 9.8, wenden: 0.80, ..NH90 };

/// a small one on skids, its tail rotor in a ring: light and quick
const H145M: Werte = Werte { masse: 3_300.0, vor: 72.0, zurueck: 16.0, anzug: 6.5, kraft: 11.5, wenden: 1.25, ..NH90 };

/// the American one: long and low, on a tail wheel, two sliding doors and no ramp
const UH_60M: Werte = Werte { masse: 8_000.0, vor: 81.7, zurueck: 15.0, anzug: 6.0, kraft: 10.8, wenden: 1.0, ..NH90 };

/// the Russian ones: round, heavy, slower than the western transports (the rocket pods are only to look at)
const MI_8: Werte = Werte { masse: 10_500.0, vor: 69.4, zurueck: 13.0, anzug: 5.0, kraft: 9.5, wenden: 0.80, ..NH90 };

/// the recovery lorry: heavy, strong for its weight, it drives with a lorry behind it as well (abschleppen.rs), its crane is small and quick (kran.rs)
const BISON: Werte = Werte {
    masse: 36_000.0,
    vor: 23.5,
    zurueck: 4.5,
    anzug: 2.0,
    kraft: 12.6,
    drehzahl: [600.0, 1900.0],
    turm_tempo: 16.0 * GRAD,
    rohr_tempo: 8.0 * GRAD,
    rohr: [0.0, 76.0 * GRAD],
    ..KRANWAGEN
};

/// (military round 3) the cranes on three and on two axles: lighter, livelier
const KRAN_MITTEL: Werte = Werte { masse: 29_000.0, vor: 21.0, anzug: 2.1, kraft: 10.0, turm_tempo: 12.0 * GRAD, rohr_tempo: 5.5 * GRAD, rohr: [0.0, 80.0 * GRAD], drehzahl: [600.0, 2100.0], ..KRANWAGEN };
const KRAN_LEICHT: Werte = Werte { masse: 16_100.0, vor: 22.0, anzug: 2.4, kraft: 11.0, turm_tempo: 15.0 * GRAD, rohr_tempo: 6.5 * GRAD, rohr: [0.0, 78.0 * GRAD], drehzahl: [600.0, 2300.0], ..KRANWAGEN };

/// (military round 3) the crane on four axles: heavy, slow to start; what its crane does is in its own file (KRAN) and in kran.rs
const KRANWAGEN: Werte = Werte {
    masse: 44_000.0,
    vor: 20.0,
    zurueck: 4.0,
    anzug: 1.7,
    kraft: 9.4,
    drehzahl: [600.0, 1900.0],
    turm_tempo: 10.0 * GRAD,
    rohr_tempo: 4.5 * GRAD,
    rohr: [0.0, 82.0 * GRAD],
    zoom: [1.0; 3],
    zoom_tempo: [1.0; 3],
    waffen: &[],
    gurt: 0,
    mg_vorrat: 0,
    ..LKW_HX
};

/// four turboprops, a hold for light vehicles
const C130J: Werte = Werte { masse: 60_000.0, vor: 180.0, anzug: 2.6, ..A400M };

/// two turboprops, a low hold: no vehicle goes in
const AN26: Werte = Werte { masse: 21_000.0, vor: 145.0, anzug: 2.4, drehzahl: [500.0, 860.0], ..A400M };

/// two engines, a delta wing with canards: a gun, two and four missiles against what flies, four bombs
const RAFALE: Werte = Werte { masse: 15_500.0, vor: 395.0, anzug: 9.0, waffen: &[NEXTER_30, MICA, METEOR, LENKBOMBE], ..EUROFIGHTER };

/// four jet engines, a hold 20 m long: 47 t
const IL_76MD: Werte = Werte { masse: 110_000.0, vor: 230.0, anzug: 3.0, ..C5 };

/// two engines set wide apart, ten stores
const SU_35S: Werte = Werte { masse: 25_300.0, vor: 400.0, anzug: 9.0, waffen: &[GSCH_30, R_73, R_77, LENKBOMBE], ..EUROFIGHTER };

/// one engine, small and nimble
const F_16AM: Werte = Werte { masse: 11_500.0, vor: 395.0, anzug: 9.0, waffen: &[M61_20, AIM_9, AIM_120_2, LENKBOMBE], ..EUROFIGHTER };

/// the gunner sits a few steps away at a screen
const STUGNA_P: Werte = Werte { waffen: &[STUGNA], ..SPIKE_LR2 };

const AKERON_MP: Werte = Werte { waffen: &[AKERON], ..SPIKE_LR2 };

/// against what flies, one man at the pole
const MISTRAL_3: Werte = Werte { turm_tempo: 60.0 * GRAD, rohr_tempo: 40.0 * GRAD, waffen: &[MISTRAL_1], ..SPIKE_LR2 };

// ---- (2026-12-22) the motor pool's civilian cars: unarmed, light and quick; they stand in the barracks' west shelter
/// a pickup of today: four doors, a short bed, all four wheels driven
const PICKUP_DOPPEL: Werte = Werte { masse: 2_100.0, vor: 47.2, zurueck: 9.7, anzug: 4.4, kraft: 50.0, drehzahl: [750.0, 4000.0], waffen: &[], ..JEEP };

/// the old one: two doors, a long bed, only the rear wheels driven
const PICKUP_EINZEL: Werte = Werte { masse: 1_300.0, vor: 36.0, zurueck: 8.3, anzug: 3.4, kraft: 38.0, drehzahl: [850.0, 5000.0], waffen: &[], ..JEEP };

/// the heavy one: twin tyres behind, a service body with lids
const PICKUP_SCHWER: Werte = Werte { masse: 4_200.0, vor: 40.3, zurueck: 6.9, anzug: 4.0, kraft: 52.0, drehzahl: [650.0, 3200.0], waffen: &[], ..JEEP };

/// a panel van: high roof, the rear wheels drive
const KASTENWAGEN: Werte = Werte { masse: 2_300.0, vor: 43.0, zurueck: 8.5, anzug: 3.4, kraft: 40.0, drehzahl: [750.0, 4000.0], waffen: &[], ..JEEP };

/// a minibus with nine seats, the front wheels drive
const KLEINBUS: Werte = Werte { masse: 2_000.0, vor: 45.8, zurueck: 9.0, anzug: 3.5, kraft: 42.0, drehzahl: [750.0, 4200.0], waffen: &[], ..JEEP };

/// the boxy off-road bus: slow, all four wheels driven
const GELAENDEBUS: Werte = Werte { masse: 1_900.0, vor: 29.2, zurueck: 7.0, anzug: 3.6, kraft: 28.0, drehzahl: [800.0, 4200.0], waffen: &[], ..JEEP };
/// (the swimmers, 2026-12-22: schwimmen.rs) the German one: six wheels, a boat's hull, two screws that turn to steer, a machine gun on its hatch's ring
const FUCHS: Werte = Werte { masse: 16_800.0, vor: 26.7, zurueck: 5.0, anzug: 2.7, kraft: 16.0, drehzahl: [650.0, 2500.0], rohr: [-12.0 * GRAD, 55.0 * GRAD], waffen: &[MG3], ..HMMWV };

/// the American one: eight wheels under a ship's bow, two screws in nozzles, a heavy machine gun in a remote station
const ACV: Werte = Werte { masse: 29_500.0, vor: 29.0, zurueck: 5.5, anzug: 2.6, kraft: 16.0, drehzahl: [650.0, 2300.0], rohr: [-12.0 * GRAD, 50.0 * GRAD], waffen: &[M2_127], ..HMMWV };

/// the British one: two cars on rubber tracks with a joint between them (glied.rs), which swim by their tracks; the front one has the motor, and pulls as if
/// it were alone: the rear one runs by itself
const VIKING: Werte = Werte { masse: 5_600.0, vor: 18.0, zurueck: 4.5, anzug: 2.2, kraft: 13.0, wenden: 0.75, gegenlauf: true, kreis: 8.0, drehzahl: [700.0, 2600.0], waffen: &[L7A2], ..HMMWV };

/// its rear car
const VIKING_HINTEN: Werte = Werte { masse: 4_400.0, ..VERSORGUNGSANHAENGER };

/// the Russian one: eight wheels, long sloping walls, the BMP-3's thin barrel on a small turret, one water jet in the stern
const BTR_82A: Werte = Werte { masse: 15_400.0, vor: 22.2, zurueck: 4.5, anzug: 2.9, kraft: 19.0, wenden: 0.5, drehzahl: [750.0, 2600.0], rohr: [-5.0 * GRAD, 60.0 * GRAD], waffen: &[A72_30], gurt: 300, ..BMP_3 };

/// the Ukrainian one: eight wheels, a long bonnet under two big panes, a station with a 30 mm gun and two missiles, two screws in nozzles behind the wheels
const BTR_4: Werte = Werte { masse: 19_300.0, vor: 30.5, zurueck: 5.0, anzug: 2.8, kraft: 18.0, wenden: 0.5, drehzahl: [700.0, 2400.0], rohr: [-5.0 * GRAD, 60.0 * GRAD], waffen: &[A42_BMP, BARJER], ..BMP_3 };

/// the amphibious bridging vehicle (schwimmbruecke.rs): four tall wheels, a boat's hull, its floats folded on top; British and German crews
/// have the same one
const EFA: Werte = Werte { masse: 43_000.0, vor: 19.4, zurueck: 4.0, anzug: 1.6, kraft: 13.0, drehzahl: [600.0, 2100.0], waffen: &[], ..JEEP };
const AMPHIBIE_M3: Werte = Werte { masse: 28_000.0, vor: 22.2, zurueck: 4.5, anzug: 1.9, kraft: 11.0, drehzahl: [600.0, 2200.0], waffen: &[], ..JEEP };
const PMM_2M: Werte = Werte { masse: 36_000.0, vor: 15.3, zurueck: 2.8, anzug: 1.9, kraft: 13.0, wenden: 0.62, waffen: &[], ..DIENST };

/// the ribbon bridges (faltbruecke.rs): the lorries that carry their links, the links (no engine), the boats that push them
const M1977_CBT: Werte = Werte { masse: 17_600.0, vor: 25.0, zurueck: 5.0, anzug: 2.4, kraft: 14.0, waffen: &[], ..LKW_HX };
const KRAZ_PMP: Werte = Werte { waffen: &[], ..KRAZ_6322 };
const IRB: Werte = Werte { masse: 6_350.0, ..VERSORGUNGSANHAENGER };
const PMP: Werte = Werte { masse: 6_790.0, ..VERSORGUNGSANHAENGER };
const M30_BEB: Werte = Werte { masse: 6_800.0, vor: 6.5, zurueck: 2.6, anzug: 1.2, kraft: 9.0, drehzahl: [700.0, 2800.0], waffen: &[], ..JEEP };
const BMK_130: Werte = Werte { masse: 3_700.0, vor: 4.6, zurueck: 1.9, anzug: 1.0, kraft: 9.0, drehzahl: [600.0, 2000.0], waffen: &[], ..JEEP };
/// (containers) a lorry with a hook that takes containers onto its back (hakenlader.rs); a wheeled lifter for them (containerheber.rs)
const CONTAINER_LKW: Werte = Werte { masse: 17_500.0, vor: 23.6, zurueck: 5.0, anzug: 2.1, kraft: 13.0, drehzahl: [600.0, 2100.0], waffen: &[], gurt: 0, mg_vorrat: 0, ..LKW_HX };
const CONTAINERHEBER: Werte = Werte { masse: 53_000.0, vor: 9.7, zurueck: 6.5, anzug: 0.9, kraft: 5.0, drehzahl: [700.0, 2200.0], waffen: &[], ..JEEP };

// ---- (military round 3) the two-axle lorry with an open bed, the ambulances: unarmed; the box body and the protected ones stand high, so they start gently
const LKW_ZWEI: Werte = Werte { masse: 8_900.0, vor: 25.0, zurueck: 6.0, anzug: 2.7, kraft: 18.0, drehzahl: [600.0, 2300.0], zoom: [1.0; 3], zoom_tempo: [1.0; 3], waffen: &[], gurt: 0, mg_vorrat: 0, ..LKW_HX };
const LKW_SANI: Werte = Werte { masse: 11_000.0, anzug: 2.5, kraft: 15.0, ..LKW_ZWEI };
const SANI_GELAENDE: Werte = Werte { masse: 9_500.0, vor: 28.0, zurueck: 7.0, anzug: 3.0, kraft: 18.0, drehzahl: [650.0, 2600.0], ..LKW_ZWEI };
const SANI_DREIACHS: Werte = Werte { masse: 13_000.0, vor: 27.0, zurueck: 7.0, anzug: 2.8, kraft: 16.5, drehzahl: [600.0, 2400.0], ..LKW_ZWEI };

struct Eintrag {
    datei: &'static str,
    name: &'static str,
    hinweis: &'static str,
    seite: u8,
    werte: Werte,
    texte: [&'static str; 2],
    fliegt: bool,
}

macro_rules! arten {
    ($($art:ident $datei:literal $name:literal $hinweis:literal $seite:literal $werte:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Art {
            $($art,)*
            /// (a region) a civil car somebody drives (gefahren.rs).  It is none of ALLE: nobody puts one up, no list shows it
            Zivil(Wagenart),
        }
        /// (their places in the table)
        #[derive(Clone, Copy)]
        enum Platz {
            $($art,)*
        }
        impl Art {
            pub const ZAHL: usize = [$($datei,)*].len();
            pub const ALLE: [Art; Art::ZAHL] = [$(Art::$art,)*];

            /// its place among ALLE; the civil cars' come after those
            pub const fn nr(self) -> usize {
                match self {
                    $(Art::$art => Platz::$art as usize,)*
                    Art::Zivil(a) => Art::ZAHL + a as usize,
                }
            }
        }
        const TAFEL: [Eintrag; Art::ZAHL] = [$(
            Eintrag {
                datei: $datei,
                name: $name,
                hinweis: $hinweis,
                seite: $seite,
                werte: $werte,
                texte: [include_str!(concat!("../../content/fahrzeuge/", $datei, "_masse.jfs")), include_str!(concat!("../../content/fahrzeuge/", $datei, "_panzerung.jfs"))],
                fliegt: luft(include_str!(concat!("../../content/fahrzeuge/", $datei, "_masse.jfs"))),
            },
        )*];
    };
}

// the kind, its model's name (content/modelle.txt), its name and what "use" says beside it (German keys), on whose side its crew fights
arten! {
    Tiger "tiger" "Tiger" "In den Tiger steigen" 0 TIGER;
    Sherman "sherman" "Sherman" "In den Sherman steigen" 1 SHERMAN;
    Leopard "leopard" "Leopard 2" "In den Leopard 2 steigen" 0 LEOPARD;
    Abrams "abrams" "Abrams" "In den Abrams steigen" 1 ABRAMS;
    Puma "puma" "Puma" "In den Puma steigen" 0 PUMA;
    Boxer "gtk_boxer" "Boxer" "In den Boxer steigen" 0 BOXER;
    Ka52 "ka_52" "Ka-52" "In die Ka-52 steigen" 1 KA_52;
    T90M "t_90m" "T-90M" "In den T-90M steigen" 1 T_90M;
    UhTiger "uh_tiger" "UH Tiger" "In den UH Tiger steigen" 0 UH_TIGER;
    TigreHad "tigre_had" "Tigre HAD" "In den Tigre HAD steigen" 0 TIGRE_HAD;
    Jeep "jeep" "Wolf" "In den Wolf steigen" 0 JEEP;
    Skyranger35 "skyranger_35" "Skyranger 35" "In den Skyranger steigen" 0 SKYRANGER_35;
    Hmmwv "hmmwv" "HMMWV" "In den HMMWV steigen" 0 HMMWV;
    Ah64E "ah_64e_apache" "AH-64E Apache" "In den Apache steigen" 0 AH_64E;
    LkwHx "lkw_man_hx" "LKW HX" "In den LKW steigen" 0 LKW_HX;
    Bmp3 "bmp_3" "BMP-3" "In den BMP-3 steigen" 1 BMP_3;
    Mi24 "mi_24" "Mi-24" "In die Mi-24 steigen" 0 MI_24;
    Mi28N "mi_28n" "Mi-28N" "In die Mi-28N steigen" 1 MI_28N;
    Gepard "flakpanzer_gepard" "Gepard" "In den Gepard steigen" 0 GEPARD;
    Pzh2000 "pzh_2000" "PzH 2000" "In die PzH 2000 steigen" 0 PZH_2000;
    Dachs "pionierpanzer_dachs" "Dachs" "In den Dachs steigen" 0 DACHS;
    Bueffel "bergepanzer_bueffel" "Büffel" "In den Büffel steigen" 0 BUEFFEL;
    Bradley "m2a3_bradley" "Bradley" "In den Bradley steigen" 0 BRADLEY;
    T64Bv "t_64bv" "T-64BV" "In den T-64BV steigen" 0 T_64BV;
    Leguan "brueckenleger_leguan" "Leguan" "In den Leguan steigen" 0 LEGUAN;
    Feldhaubitze "feldhaubitze" "Feldhaubitze" "An die Feldhaubitze treten" 0 FELDHAUBITZE;
    Eurofighter "eurofighter" "Eurofighter" "In den Eurofighter steigen" 0 EUROFIGHTER;
    A400M "a400m" "A400M" "In die A400M steigen" 0 A400M;
    C160 "c160" "Transall C-160" "In die Transall C-160 steigen" 0 C160;
    C5 "c5" "C-5 Super Galaxy" "In die C-5 steigen" 0 C5;
    Pegasus "pegasus" "Pegasus" "In den Pegasus steigen" 0 PEGASUS;
    Stapler "stapler" "Geländestapler" "In den Geländestapler steigen" 0 STAPLER;
    Versorgungsanhaenger "versorgungsanhaenger" "Versorgungsanhänger" "An den Versorgungsanhänger treten" 0 VERSORGUNGSANHAENGER;
    MstaS "2s19_msta_s" "2S19 Msta-S" "In die Msta-S steigen" 1 MSTA_S;
    Nh90 "nh90" "NH90" "In den NH90 steigen" 0 NH90;
    Caiman "nh90_caiman" "NH90 Caïman" "In den NH90 Caïman steigen" 0 NH90;
    F35A "f_35a" "F-35A" "In die F-35A steigen" 0 F_35A;
    F35B "f_35b" "F-35B" "In die F-35B steigen" 0 F_35B;
    Brem1M "brem_1m" "BREM-1M" "In die BREM-1M steigen" 1 BREM_1M;
    Imr3 "imr_3" "IMR-3" "In den IMR-3 steigen" 1 IMR_3;
    Challenger2 "challenger_2" "Challenger 2" "In den Challenger 2 steigen" 0 CHALLENGER_2;
    SpikeLr2 "spike_lr2" "Spike LR2" "An die Spike LR2 treten" 0 SPIKE_LR2;
    Kornet "kornet_em" "Kornet-EM" "An die Kornet-EM treten" 1 KORNET_EM;
    Moerser120 "moerser_120" "Mörser 120 mm" "An den Mörser treten" 0 MOERSER;
    Crarrv "crarrv" "CRARRV" "In den CRARRV steigen" 0 CRARRV;
    Flak35 "flak_35_gdf" "35-mm-Zwillingsflak" "An die Zwillingsflak treten" 0 FLAK_35;
    Mtu90 "mtu_90" "MTU-90" "In den MTU-90 steigen" 1 MTU_90;
    Trojan "trojan" "Trojan" "In den Trojan steigen" 0 TROJAN;
    Titan "titan" "Titan" "In den Titan steigen" 0 TITAN;
    M1150Abv "m1150_abv" "M1150 ABV" "In den M1150 ABV steigen" 0 M1150_ABV;
    Warrior "fv510_warrior" "FV510 Warrior" "In den Warrior steigen" 0 WARRIOR;
    M1074Jab "m1074_jab" "M1074 JAB" "In den M1074 JAB steigen" 0 M1074_JAB;
    As90 "as90" "AS90" "In die AS90 steigen" 0 AS90;
    M109A7 "m109a7_paladin" "M109A7 Paladin" "In die M109A7 steigen" 0 M109A7;
    M88A2 "m88a2_hercules" "M88A2 Hercules" "In den M88A2 steigen" 0 M88A2;
    Bmp2 "bmp_2" "BMP-2" "In den BMP-2 steigen" 0 BMP_2;
    PanzirS1 "panzir_s1" "Panzir-S1" "In den Panzir steigen" 1 PANZIR_S1;
    Foxhound "foxhound" "Foxhound" "In den Foxhound steigen" 0 FOXHOUND;
    ManSv "man_sv" "MAN SV" "In den MAN SV steigen" 0 MAN_SV;
    Leclerc "leclerc" "Leclerc" "In den Leclerc steigen" 0 LECLERC;
    LeclercDng "leclerc_dng" "Leclerc DNG" "In den Leclerc DNG steigen" 0 LECLERC_DNG;
    Kamaz5350 "kamaz_5350" "KamAZ-5350" "In den KamAZ steigen" 1 KAMAZ_5350;
    TigrM "tigr_m" "Tigr-M" "In den Tigr steigen" 1 TIGR_M;
    StormerHvm "stormer_hvm" "Stormer HVM" "In den Stormer steigen" 0 STORMER_HVM;
    Vbci "vbci" "VBCI" "In den VBCI steigen" 0 VBCI;
    Brem1 "brem_1" "BREM-1" "In die BREM-1 steigen" 0 BREM_1;
    Imr2 "imr_2" "IMR-2" "In den IMR-2 steigen" 0 IMR_2;
    FmtvM1083 "fmtv_m1083" "FMTV M1083" "In den FMTV steigen" 0 FMTV_M1083;
    MShorad "m_shorad" "M-SHORAD" "In den M-SHORAD steigen" 0 M_SHORAD;
    Vbl "vbl" "VBL" "In den VBL steigen" 0 VBL;
    Caesar "caesar" "CAESAR" "In den CAESAR steigen" 0 CAESAR;
    Ebg "ebg" "EBG" "In den EBG steigen" 0 EBG;
    ServalMistral "serval_mistral" "Serval Mistral" "In den Serval steigen" 0 SERVAL_MISTRAL;
    Bohdana "2s22_bohdana" "2S22 Bohdana" "In die Bohdana steigen" 0 BOHDANA;
    Kosak2 "kosak_2" "Kosak-2" "In den Kosak-2 steigen" 0 KOSAK_2;
    Gbc180 "gbc_180" "GBC 180" "In den GBC 180 steigen" 0 GBC_180;
    Sprat "sprat" "SPRAT" "In den SPRAT steigen" 0 SPRAT;
    Kraz6322 "kraz_6322" "KrAZ-6322" "In den KrAZ-6322 steigen" 0 KRAZ_6322;
    Mtu20 "mtu_20" "MTU-20" "In den MTU-20 steigen" 0 MTU_20;
    Keiler "keiler" "Keiler" "In den Keiler steigen" 0 KEILER;
    Merlin "merlin_hc4" "Merlin HC4" "In den Merlin steigen" 0 MERLIN;
    H145m "h145m" "H145M" "In die H145M steigen" 0 H145M;
    Uh60m "uh_60m_black_hawk" "UH-60M Black Hawk" "In den Black Hawk steigen" 0 UH_60M;
    Mi8Amtsch "mi_8amtsch" "Mi-8AMTSch" "In den Mi-8AMTSch steigen" 1 MI_8;
    Mi8 "mi_8" "Mi-8" "In den Mi-8 steigen" 0 MI_8;
    E3A "e3a" "E-3A AWACS" "In die E-3A steigen" 0 E_3A;
    Kranwagen "kranwagen" "Kranwagen, schwer" "In den Kranwagen steigen" 0 KRANWAGEN;
    KranMittel "kran_mittel" "Kranwagen, mittel" "In den Kranwagen steigen" 0 KRAN_MITTEL;
    KranLeicht "kran_leicht" "Kranwagen, leicht" "In den Kranwagen steigen" 0 KRAN_LEICHT;
    SltMammut "slt_mammut" "SLT Mammut" "In den SLT Mammut steigen" 0 SLT_MAMMUT;
    SltTieflader "slt_tieflader" "Tieflader" "An den Tieflader treten" 0 SLT_TIEFLADER;
    Fennek "fennek" "Fennek" "In den Fennek steigen" 0 FENNEK;
    C130J "c_130j" "C-130J" "In die C-130J steigen" 0 C130J;
    An26 "an_26" "An-26" "In die An-26 steigen" 0 AN26;
    Rafale "rafale" "Rafale" "In die Rafale steigen" 0 RAFALE;
    Il76 "il_76md" "Il-76MD" "In die Il-76MD steigen" 0 IL_76MD;
    Su35S "su_35s" "Su-35S" "In die Su-35S steigen" 1 SU_35S;
    F16AM "f_16am" "F-16AM" "In die F-16AM steigen" 0 F_16AM;
    StugnaP "stugna_p" "Stugna-P" "An die Stugna-P treten" 0 STUGNA_P;
    AkeronMp "akeron_mp" "Akeron MP" "An die Akeron MP treten" 0 AKERON_MP;
    Mistral3 "mistral_3" "Mistral 3" "An die Mistral 3 treten" 0 MISTRAL_3;
    PickupDoppel "pickup_doppel" "Pickup, Doppelkabine" "In den Pickup steigen" 0 PICKUP_DOPPEL;
    PickupEinzel "pickup_einzel" "Pickup, Einzelkabine" "In den Pickup steigen" 0 PICKUP_EINZEL;
    PickupSchwer "pickup_schwer" "Schwerer Pickup" "In den Pickup steigen" 0 PICKUP_SCHWER;
    Kastenwagen "kastenwagen" "Kastenwagen" "In den Kastenwagen steigen" 0 KASTENWAGEN;
    Kleinbus "kleinbus" "Kleinbus" "In den Kleinbus steigen" 0 KLEINBUS;
    Gelaendebus "gelaendebus" "Geländebus" "In den Geländebus steigen" 0 GELAENDEBUS;
    AmphibieM3 "amphibie_m3" "Amphibie M3" "In die Amphibie M3 steigen" 0 AMPHIBIE_M3;
    Efa "efa" "EFA" "In den EFA steigen" 0 EFA;
    Pmm2m "pmm_2m" "PMM-2M" "In den PMM-2M steigen" 1 PMM_2M;
    M1977Cbt "m1977_cbt" "M1977 CBT" "In den M1977 CBT steigen" 0 M1977_CBT;
    Irb "irb" "IRB" "An das Brückenglied treten" 0 IRB;
    M30Beb "m30_beb" "M30 BEB" "In das Schubboot steigen" 0 M30_BEB;
    KrazPmp "kraz_pmp" "KrAZ-6322 PMP" "In den KrAZ-6322 PMP steigen" 0 KRAZ_PMP;
    Pmp "pmp" "PMP" "An das Brückenglied treten" 0 PMP;
    Bmk130 "bmk_130" "BMK-130M" "In das Schubboot steigen" 0 BMK_130;
    Fuchs "fuchs" "Fuchs" "In den Fuchs steigen" 0 FUCHS;
    Acv "acv" "ACV" "In das ACV steigen" 0 ACV;
    Viking "viking" "BvS10 Viking" "In den Viking steigen" 0 VIKING;
    VikingHinten "viking_hinten" "Viking, hinten" "In den Viking steigen" 0 VIKING_HINTEN;
    Btr82A "btr_82a" "BTR-82A" "In den BTR-82A steigen" 1 BTR_82A;
    Btr4 "btr_4" "BTR-4E" "In den BTR-4E steigen" 0 BTR_4;
    ContainerLkw "container_lkw" "Container-LKW" "In den Container-LKW steigen" 0 CONTAINER_LKW;
    Containerheber "containerheber" "Containerheber" "In den Containerheber steigen" 0 CONTAINERHEBER;
    Bison "bison" "Bison" "In den Bison steigen" 0 BISON;
    // (the two-axle lorry and the ambulances: sanitaet.rs)
    LkwZwei "lkw_zwei" "LKW, zwei Achsen" "In den LKW steigen" 0 LKW_ZWEI;
    LkwSani "lkw_sani" "Sanitäts-LKW" "In den Sanitäts-LKW steigen" 0 LKW_SANI;
    SaniGelaende "sani_gelaende" "Sanitätsgeländewagen" "In den Sanitätsgeländewagen steigen" 0 SANI_GELAENDE;
    SaniDreiachs "sani_dreiachs" "Sanitätswagen 6x6" "In den Sanitätswagen steigen" 0 SANI_DREIACHS;
}

impl Art {
    /// how many numbers there are, the civil cars' with them
    pub const MIT_ZIVILEN: usize = Art::ZAHL + Wagenart::ZAHL;

    /// a civil car: which one
    pub fn wagen(self) -> Option<Wagenart> {
        if let Art::Zivil(a) = self { Some(a) } else { None }
    }

    /// the kind of a number (Art::nr)
    pub fn von_nr(n: usize) -> Option<Art> {
        Self::ALLE.get(n).copied().or_else(|| Wagenart::ALLE.get(n.wrapping_sub(Self::ZAHL)).map(|a| Art::Zivil(*a)))
    }

    pub fn datei(self) -> &'static str {
        self.wagen().map_or_else(|| TAFEL[self.nr()].datei, |a| a.mass().name)
    }

    pub fn name(self) -> &'static str {
        self.wagen().map_or_else(|| TAFEL[self.nr()].name, |a| crate::gefahren::worte(a)[0])
    }

    pub fn hinweis(self) -> &'static str {
        self.wagen().map_or_else(|| TAFEL[self.nr()].hinweis, |a| crate::gefahren::worte(a)[1])
    }

    /// on whose side its crew fights where nobody says otherwise
    pub fn seite(self) -> u8 {
        self.wagen().map_or_else(|| TAFEL[self.nr()].seite, |_| 0)
    }

    /// it works rather than fights: a lorry, a recovery tank, an engineer tank, a bridge layer
    pub fn dienst(self) -> bool {
        self.repariert() || self.bringt_munition() || self.brueckenglied() || matches!(self.datei(), "pionierpanzer_dachs" | "brueckenleger_leguan" | "imr_3" | "stapler" | "versorgungsanhaenger" | "mtu_90" | "trojan" | "titan" | "m1150_abv" | "m1074_jab" | "imr_2" | "ebg" | "sprat" | "mtu_20" | "keiler" | "kranwagen" | "kran_mittel" | "kran_leicht" | "slt_mammut" | "slt_tieflader" | "pickup_doppel" | "pickup_einzel" | "pickup_schwer" | "kastenwagen" | "kleinbus" | "gelaendebus" | "container_lkw" | "containerheber" | "lkw_zwei") || self.sanitaet()
    }

    /// an ambulance: unarmed, no crew aims at it (sanitaet.rs)
    pub fn sanitaet(self) -> bool {
        matches!(self, Self::LkwSani | Self::SaniGelaende | Self::SaniDreiachs)
    }

    /// it stands on its place, empty, while the others fight: a jet, and what came to the park with the model list (so the two sides stay as
    /// even as they were). The player can drive every one of them, also in the fight
    pub fn wartet(self) -> bool {
        self.jet().is_some() || self.aus_der_liste() || self.slt()
    }

    /// a link of a floating bridge, or what brings or pushes one: it stands on the river's bank, not on the park
    pub fn brueckenglied(self) -> bool {
        matches!(self.datei(), "amphibie_m3" | "efa" | "pmm_2m" | "m1977_cbt" | "irb" | "m30_beb" | "kraz_pmp" | "pmp" | "bmk_130")
    }

    /// a boat that pushes such links: it knows no land
    pub fn boot(self) -> bool {
        matches!(self.datei(), "m30_beb" | "bmk_130")
    }

    /// the heavy transporter: it has a place of its own (app.rs)
    pub fn slt(self) -> bool {
        matches!(self, Self::SltMammut | Self::SltTieflader)
    }

    /// everything after the supply trailer in the table: the model list of 2026-12-22 (app.rs puts them up last, so that the others keep their
    /// numbers); not the flying radar and the Fennek, whose crews take part
    pub fn aus_der_liste(self) -> bool {
        self.nr() > Self::Versorgungsanhaenger.nr() && !matches!(self, Self::E3A | Self::Fennek) && !self.slt()
    }

    /// a civilian car of the motor pool: they stand in the barracks' west shelter (kaserne.rs REIHEN[1]), not in the park's two rows
    pub fn zivil(self) -> bool {
        matches!(self.datei(), "pickup_doppel" | "pickup_einzel" | "pickup_schwer" | "kastenwagen" | "kleinbus" | "gelaendebus")
    }

    /// who stops beside it gets ammunition; is mended
    pub fn bringt_munition(self) -> bool {
        matches!(self.datei(), "lkw_man_hx" | "man_sv" | "kamaz_5350" | "fmtv_m1083" | "gbc_180" | "kraz_6322")
    }

    /// a gun or a missile on the ground: it has no engine, men or a lorry move it
    pub fn gezogen(self) -> bool {
        matches!(self.datei(), "feldhaubitze" | "versorgungsanhaenger" | "flak_35_gdf" | "spike_lr2" | "kornet_em" | "moerser_120" | "irb" | "pmp" | "slt_tieflader" | "stugna_p" | "akeron_mp" | "mistral_3" | "viking_hinten")
    }

    /// it only stands behind the one it belongs to, which brings it along (glied.rs)
    pub fn nachlaeufer(self) -> bool {
        self.datei() == "viking_hinten"
    }

    pub fn repariert(self) -> bool {
        matches!(self.datei(), "bergepanzer_bueffel" | "brem_1m" | "crarrv" | "m88a2_hercules" | "leclerc_dng" | "brem_1" | "bison")
    }

    /// a helicopter, a jet
    pub fn fliegt(self) -> bool {
        self.wagen().is_none() && TAFEL[self.nr()].fliegt
    }

    /// an aircraft with fixed wings: what it can do in the air
    pub fn jet(self) -> Option<crate::jet::Jetwerte> {
        match self {
            Self::Eurofighter => Some(crate::jet::EUROFIGHTER),
            Self::A400M => Some(crate::jet::A400M),
            Self::C160 => Some(crate::jet::C160),
            Self::C130J => Some(crate::jet::C130J),
            Self::An26 => Some(crate::jet::AN26),
            Self::Rafale => Some(crate::jet::RAFALE),
            Self::Il76 => Some(crate::jet::IL_76MD),
            Self::Su35S => Some(crate::jet::SU_35S),
            Self::F16AM => Some(crate::jet::F_16AM),
            Self::C5 => Some(crate::jet::C5),
            Self::F35A => Some(crate::jet::F_35A),
            Self::F35B => Some(crate::jet::F_35B),
            Self::Pegasus => Some(crate::jet::PEGASUS),
            Self::E3A => Some(crate::jet::E_3A),
            _ => None,
        }
    }

    /// a transport plane: its hold
    pub fn laderaum(self) -> Option<&'static crate::fracht::Laderaum> {
        match self {
            Self::A400M => Some(&crate::fracht::A400M),
            Self::C160 => Some(&crate::fracht::C160),
            Self::C130J => Some(&crate::fracht::C130J),
            Self::An26 => Some(&crate::fracht::AN26),
            Self::Il76 => Some(&crate::fracht::IL_76MD),
            Self::C5 => Some(&crate::fracht::C5),
            _ => None,
        }
    }

    pub fn werte(self) -> Werte {
        self.wagen().map_or_else(|| TAFEL[self.nr()].werte, crate::gefahren::werte)
    }

    /// its files: the dimensions, the armour
    pub fn texte(self) -> [&'static str; 2] {
        self.wagen().map_or_else(|| TAFEL[self.nr()].texte, |a| a.texte().unwrap_or(["", ""]))
    }
}

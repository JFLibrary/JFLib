//! What stands in a place, in the terms everybody shares: the planners write it (siedlung, stadt, bauplan), the picture, the bodies and the
//! maps read it.  Everything about the place's middle (m; +x east, +z south), directions as (cos, sin) in (x, z).

use alloc::vec::Vec;

pub type P = (f32, f32);

// ---- buildings

/// what a building is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Hausart {
    Wohnhaus, Doppelhaus, Reihenhaus, Stadthaus, Villa, Mehrfamilienhaus, Zeile, Punkthaus, Plattenbau, Hochhaus,
    Bauernhaus, Scheune, Stall, Silo, Schuppen, Garage, Gewaechshaus, Biogas,
    Laden, Gasthof, Hotel, Buero, Bank, Supermarkt, Kaufhaus, Tankstelle, Parkhaus, Markthalle,
    Kirche, Kapelle, Kloster, Rathaus, Schloss, Burg, Stadttor, Mauerturm, Museum, Theater, Schule, Universitaet, Krankenhaus, Feuerwehr, Polizei, Post, Stadion, Sporthalle, Schwimmbad,
    Bahnhof, Bahnsteigdach, Gueterhalle, Stellwerk, Lokschuppen,
    Fabrik, Halle, Lager, Werkstatt, Kraftwerk, Kuehlturm, Schlot, Gasometer, Tank, Foerderturm, Wasserturm, Hafenspeicher, Kran,
    Windmuehle, Wassermuehle, Windrad, Sendemast, Umspannwerk, Aussichtsturm,
    Forsthaus, Berghuette, Jagdhuette, Bergstation, Saegewerk, Steinbruch,
    Unterkunft, Fahrzeughalle, Wache, Kommandohaus, Munitionsbunker,
    Ruine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Dachform {
    /// two slopes to the eaves, a gable at both ends
    Sattel,
    /// four slopes
    Walm,
    /// a gable whose top is cut off by a small slope
    Krueppelwalm,
    /// steep below, flat above
    Mansarde,
    /// one slope
    Pult,
    Flach,
    /// a row of saw teeth (works)
    Shed,
    /// a pyramid (towers)
    Zelt,
    Kuppel,
    /// half a barrel (stations, hangars)
    Tonne,
    /// walls only
    Ohne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fassade {
    Putz, Fachwerk, Backstein, Klinker, Sandstein, Bruchstein, Holz, Schindeln, Platte, Beton, Glas, Blech,
}

/// bits of Trakt::merkmale
pub mod merkmal {
    /// shop windows on the ground floor of the front
    pub const LADEN: u16 = 1;
    pub const GAUBEN: u16 = 2;
    pub const SCHORNSTEIN: u16 = 4;
    pub const BALKONE: u16 = 8;
    /// a door in the middle of the front
    pub const TUER: u16 = 16;
    /// large gates in the front
    pub const TORE: u16 = 32;
    /// a stepped or curved gable to the street
    pub const ZIERGIEBEL: u16 = 64;
    pub const ERKER: u16 = 128;
    pub const ARKADE: u16 = 256;
    pub const FENSTERLOS: u16 = 512;
    pub const RAMPE: u16 = 1024;
    pub const KREUZ: u16 = 2048;
    pub const UHR: u16 = 4096;
    pub const SOLAR: u16 = 8192;
    /// round instead of rectangular (breit = tief: the diameter)
    pub const RUND: u16 = 16384;
    /// burnt or shot: holes, no roof cover
    pub const ZERSTOERT: u16 = 32768;
}

/// a wing of a building: a box with its roof.  A building of several (L, U, T, a tower on a church) is several of them that touch or overlap
#[derive(Clone, Copy, Debug)]
pub struct Trakt {
    pub x: f32,
    pub z: f32,
    /// where its front looks
    pub hin: P,
    /// along the front, away from it
    pub breit: f32,
    pub tief: f32,
    /// it begins so high over the building's ground (0: on it; more: on another wing)
    pub ab: f32,
    pub geschosse: u8,
    /// a storey's height
    pub hoch: f32,
    pub dach: Dachform,
    /// from the eaves to the ridge
    pub dachhoch: f32,
    /// the ridge runs along the front
    pub laengs: bool,
    pub fassade: Fassade,
    /// of the palettes: the walls' (0 .. 15 of its Fassade), the roof's (0 .. 7 red to brown, 8 .. 15 slate, grey, sheet)
    pub farbe: u8,
    pub dachfarbe: u8,
    pub merkmale: u16,
}

impl Trakt {
    /// the eaves over the building's ground
    pub fn traufe(&self) -> f32 {
        self.ab + self.geschosse as f32 * self.hoch
    }

    pub fn first(&self) -> f32 {
        self.traufe() + self.dachhoch
    }

    /// a place in its frame: along the front (to its right as one looks at it from outside: -hin turned), towards the front
    pub fn innen(&self, x: f32, z: f32) -> P {
        let (dx, dz) = (x - self.x, z - self.z);
        (dz * self.hin.0 - dx * self.hin.1, dx * self.hin.0 + dz * self.hin.1)
    }

    /// a corner or another place of its frame (-1 .. 1 along the front, 1 the front .. -1 the back)
    pub fn ecke(&self, a: f32, b: f32) -> P {
        let (u, v) = (0.5 * a * self.breit, 0.5 * b * self.tief);
        (self.x - self.hin.1 * u + self.hin.0 * v, self.z + self.hin.0 * u + self.hin.1 * v)
    }

    pub fn hat(&self, m: u16) -> bool {
        self.merkmale & m != 0
    }
}

/// a building: its wings lie one behind the other in Bestand::trakte
#[derive(Clone, Copy, Debug)]
pub struct Haus {
    pub art: Hausart,
    pub erster: u32,
    pub zahl: u16,
    /// a circle round all of it
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub wurf: u32,
}

// ---- streets, grounds, fences, things

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Belag {
    Asphalt, Pflaster, Kopfstein, Platten, Kies, Erde,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Gassenart {
    /// the roads of the region go on in it
    Hauptstrasse,
    /// trees or a strip of green along its middle or sides
    Allee,
    Strasse,
    Gasse,
    /// a drive, a yard's way
    Zufahrt,
    Fussweg,
}

#[derive(Clone, Debug)]
pub struct Gasse {
    pub punkte: Vec<P>,
    /// half its carriageway
    pub halb: f32,
    /// a pavement on each side so wide (0: none)
    pub gehweg: f32,
    /// so much of the pavement is a strip of green along the kerb, where its trees stand (0: they stand in the pavement)
    pub gruen: f32,
    /// half a strip of green along its middle (0: none)
    pub mitte: f32,
    /// a strip for parked cars inside of the carriageway, so wide: on its right, on its left as its points run (right: siedlung::geo::innen)
    pub parken: [f32; 2],
    pub belag: Belag,
    pub art: Gassenart,
    /// lines are painted on it
    pub markiert: bool,
}

impl Gasse {
    /// a way without a pavement: a drive, a path
    pub fn weg(punkte: Vec<P>, halb: f32, belag: Belag, art: Gassenart) -> Gasse {
        Gasse { punkte, halb, gehweg: 0.0, gruen: 0.0, mitte: 0.0, parken: [0.0; 2], belag, art, markiert: false }
    }
}

/// a drive that was laid last of all (siedlung::zufahrt): its line up to where a car goes on by itself; its ground lies among Bestand::flaechen
#[derive(Clone, Debug)]
pub struct Fahrt {
    pub punkte: Vec<P>,
    pub halb: f32,
    /// it ends at a street: there the kerb is low
    pub strasse: bool,
}

/// what the ground is between the houses
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Grund {
    Garten, Nutzgarten, Rasen, Wiese, Park, Obst, Sportplatz, Tennisplatz, Friedhof, Spielplatz,
    Pflaster, Asphalt, Parkplatz, Hof, Kies, Beton, Gleisschotter, Brache, Lagerplatz, Teich, Becken, Acker, Exerzierplatz,
    /// a paved runway with its markings, a concrete place with the helicopters' sign
    Startbahn, Landeplatz,
    /// slabs of light stone on a square; what a mine has heaped up
    Platten, Abraum,
    /// under a sewage works' basins: what is seen of them from afar; blocks of concrete in a bond, as yards and car parks have them; a bath's slabs
    Klaerbecken, Verbund, Badplatten,
    /// concrete before a hall's gates: bays to load in, hatched at the edge
    Ladezone,
    /// (of an airfield) concrete where aircraft stand or taxi: broader than 30 m with stands (its first side by the taxiway), else a taxiway
    Vorfeld,
}

impl Grund {
    /// a works' tracks lie flush in it, in grooves
    pub fn rille(self) -> bool {
        matches!(self, Grund::Pflaster | Grund::Asphalt | Grund::Hof | Grund::Beton | Grund::Lagerplatz)
    }
}

/// a simple polygon (no holes, any turn), not overlapping its neighbours where it can be helped; later ones lie over earlier ones
#[derive(Clone, Debug)]
pub struct Flaeche {
    pub ecken: Vec<P>,
    pub art: Grund,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Zaunart {
    Latten, Maschen, Mauer, Bruchsteinmauer, Hecke, Stadtmauer, Stacheldraht, Gelaender, Weidezaun, Kaimauer,
    /// wires on wooden poles, one every so many metres: nobody drives against them
    Freileitung,
    /// the panels round where something is built
    Bauzaun,
}

impl Zaunart {
    /// what one puts up round a garden, a yard: none of it stands in the water
    pub fn im_garten(self) -> bool {
        matches!(self, Zaunart::Latten | Zaunart::Maschen | Zaunart::Mauer | Zaunart::Bruchsteinmauer | Zaunart::Hecke | Zaunart::Weidezaun)
    }
}

#[derive(Clone, Debug)]
pub struct Zaun {
    pub punkte: Vec<P>,
    pub art: Zaunart,
    pub hoch: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Dingart {
    Laterne, Bank, Brunnen, Denkmal, Schild, Ortsschild, Haltestelle, Litfasssaeule, Telefonzelle, Muelleimer, Container, Fahnenmast,
    Auto, Lieferwagen, Traktor, Anhaenger, Bagger, Gabelstapler, Boot,
    Strohballen, Holzstapel, Palettenstapel, Fass, Rohre, Kabeltrommel, Muellcontainer,
    Strommast, Leitungsmast, Oberleitungsmast, Signal, Prellbock, Schranke, Gueterwagen, Kesselwagen, Flachwagen, Lokomotive,
    Marktstand, Sonnenschirm, Grabstein, Wegkreuz, Bildstock, Hochsitz, Futterkrippe, Picknicktisch, Wegweiser, Felsblock,
    Panzersperre, Sandsaecke, Wachhaus, Zielscheibe,
    // ---- yards and gardens
    /// a few bins side by side; a line with washing between two posts (along its front's side); one that turns
    Muelltonnen, Waescheleine, Waeschespinne,
    /// a table with its chairs; a frame with swings, a slide, a sandpit, bars to climb on, a trampoline, a stone table for table tennis
    Gartenmoebel, Schaukel, Rutsche, Sandkasten, Klettergeruest, Trampolin, Tischtennis,
    /// a box of boards for compost with a barrel for rain; a small glasshouse; a bed with a border; a bar to beat carpets on
    Kompost, Gewaechshaus, Hochbeet, Teppichstange,
    /// a heap of dung with straw; a heap of sand, gravel or coal (9 m across)
    Misthaufen, Schuettgut,
    // ---- streets and squares
    Fahrraeder, Stromkasten, Briefkasten, Hydrant, Poller, Kiosk, Blumenkuebel, Zapfsaeule, Einkaufswagen,
    // ---- where something is built, where one camps, at the water
    Schuttmulde, Baukran, Baustoffe, Wohnwagen, Zelt,
    /// a jetty of boards: from its foot on the bank 9 m out over the water, the way it looks
    Steg,
    // ---- what was left behind and needs more room than a car (abgestellt.rs)
    /// a lorry with its box; a bus (Ding::wurf odd: a town's, even: a coach)
    Lastwagen, Bus,
    // ---- where a house is built (siedlung/baustelle.rs)
    /// the builders' wagon; a cabin; hollow bricks on a pallet; mats and rods of iron; planks; heaps of sand, of earth; the sign at the gate
    Bauwagen, Toilettenhaus, Steinpalette, Baustahl, Schalholz, Sandhaufen, Erdhaufen, Bauschild,
    // ---- works, yards, baths, car parks: their sizes, their variants (Ding::wurf) stand in siedlung/technik.rs
    /// a sewage works: basins with their bridges, the grit channel, digesters, the gas, pipes
    Rundbecken, Belebung, Absetzbecken, Sandfang, Faulturm, Gasblase, Rohrleitung,
    /// a switchyard's transformer, one of its bays
    Umspanner, Schaltfeld,
    /// a bath: pools, the tower, the slide, where one washes one's feet, loungers
    Schwimmbecken, Planschbecken, Sprungturm, Wasserrutsche, Fussbecken, Liegen,
    /// what is poured: a heap, a box with it, scrap and rubble
    Haufen, Schuettbox, Schrotthaufen,
    /// a car park: the trolleys' shelter, a barrier, a machine for tickets, signs, a post that charges
    Wagenbox, Parkschranke, Parkautomat, Tafel, Ladesaeule,
    /// a yard: boxes of wire, tyres, wrecks, steel, parts of concrete, packs of boards and bricks, tanks, boxes to work in, conveyors, a screen, masts of
    /// lamps, containers one on the other, a bollard for ships
    Gitterboxen, Reifenstapel, Wrackstapel, Stahllager, Betonteile, Ballen, Kleintank, Buerocontainer, Foerderband, Siebanlage, Lichtmast, Containerstapel,
    Schiffspoller,
    /// a filling station's island with its pumps, the pole with its prices; a pitch's shelter for the teams, its board; a mine's covered conveyor; a
    /// gardener's tables, a tunnel of film; a grave; a machine that cools; a works' pond for fire water; a fire brigade's tower
    Zapfinsel, Preistafel, Trainerbank, Spielstand, Bandbruecke, Pflanztisch, Folientunnel, Grab, Kuehlaggregat, Loeschteich, Uebungsturm,
    /// a head of concrete in a bank with the pipe from which a sewage works' water runs out
    Auslauf,
}

#[derive(Clone, Copy, Debug)]
pub struct Ding {
    pub x: f32,
    pub z: f32,
    pub hin: P,
    pub art: Dingart,
    pub wurf: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Baumart {
    Linde, Kastanie, Ahorn, Eiche, Buche, Birke, Erle, Weide, Pappel, Esche, Apfel, Birne, Kirsche, Fichte, Tanne, Kiefer, Laerche, Eibe, Strauch, Hasel,
    /// dwarf pine at the tree line, juniper on the heath
    Latsche, Wacholder,
}

impl Baumart {
    pub fn nadel(self) -> bool {
        matches!(self, Baumart::Fichte | Baumart::Tanne | Baumart::Kiefer | Baumart::Laerche | Baumart::Eibe | Baumart::Latsche | Baumart::Wacholder)
    }

    pub fn obst(self) -> bool {
        matches!(self, Baumart::Apfel | Baumart::Birne | Baumart::Kirsche)
    }
}

/// a single tree
#[derive(Clone, Copy, Debug)]
pub struct Baum {
    pub x: f32,
    pub z: f32,
    pub hoch: f32,
    pub art: Baumart,
}

/// a city's own small barracks: whoever holds it can begin there
#[derive(Clone, Debug, Default)]
pub struct Kaserne {
    pub mitte: P,
    /// its ground
    pub ecken: Vec<P>,
    /// where one drives in, which way (inwards)
    pub tor: P,
    pub hinein: P,
    /// the mast in its yard: here it is taken
    pub fahne: P,
    /// where vehicles stand: place, front
    pub plaetze: Vec<(P, P)>,
    /// a level place for a helicopter and what comes down by parachute, its radius
    pub landeplatz: (P, f32),
    /// where tanks come off the train: a place on a track, which way that runs (the end of the barracks' own siding, else beside the ramp at the
    /// station; None: no railway comes to the town)
    pub rampe: Option<(P, P)>,
}

/// all that stands in a place
#[derive(Clone, Debug, Default)]
pub struct Bestand {
    /// the ground first, then what lies on it
    pub flaechen: Vec<Flaeche>,
    pub gassen: Vec<Gasse>,
    pub haeuser: Vec<Haus>,
    pub trakte: Vec<Trakt>,
    pub zaeune: Vec<Zaun>,
    pub dinge: Vec<Ding>,
    pub baeume: Vec<Baum>,
    /// drives to gates, car parks, yards
    pub fahrten: Vec<Fahrt>,
    pub kaserne: Option<Kaserne>,
    /// how far it is built up (one ring, positive): outside of it lie fields; its main streets go on to where the region's roads end
    pub umriss: Vec<P>,
    /// tracks beside the region's own line: a station's, sidings to works and to the barracks' ramp
    pub gleise: Vec<Vec<P>>,
    /// where streets cross water
    pub bruecken: Vec<Ortsbruecke>,
    /// its roads out between its last houses and where the region's own begin (Ort::einfahrten): they become roads of the region (Netz::anhaengen)
    pub landwege: Vec<(Vec<P>, Klasse)>,
    /// platforms and ramps where vehicles drive onto wagons (bodies: bruecken::Rampe::koerper)
    pub rampen: Vec<Rampe>,
    /// what kind of place it became
    pub typ: Option<Ortstyp>,
    /// which ground is what: for checks, tools, pictures
    pub anlagen: Vec<Anlagenort>,
    /// how its buildings stand on their ground (game2_core land_boden.rs works it out when the land is there; empty: on level ground)
    pub lage: crate::aufbau::lage::Lagen,
    /// the numbers of its buildings the war has already been at (ruinen::merken): the plan has them whole, a game finds them hit and burnt
    /// (game2_core zerstoerung/vorher.rs)
    pub gebrannt: Vec<u32>,
}

/// a ground with one purpose: a block of a town, a site of its own
#[derive(Clone, Debug)]
pub struct Anlagenort {
    pub art: Anlagenart,
    pub ecken: Vec<P>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Anlagenart {
    // ---- blocks of dwellings and what is mixed with them
    Wohnblock, Zeilen, Hochhaus, City, Hotels, Speicher, Gewerbe,
    // ---- a block of its own
    Kirchplatz, Kloster, Schule, Kindergarten, Friedhof, Sport, Stadion, Freibad, Park, Supermarkt, Kleingarten, Theater, Museum, Feuerwehr, Klaerwerk, Umspannwerk, Kraftwerk,
    Markthalle, Polizei, Klinik, Kaufhaus, Parkhaus, Gaertnerei, Fabrik, Hafen, Einkauf, Campus, Kasernenblock, Gruen,
    // ---- what the town's plan has fixed
    Markt, Bahnhofsplatz, Bahnhof, Gleisfeld, Wallgruen, Dom, Burg, Schloss, Schlossgarten, Kurpark, Werk, Zeche, Kaserne, Halde,
    // ---- plots
    Tankstelle, Autohaus, Campingplatz, Parkplatz, Bauhof, Schrottplatz, Baustoffhof, Spedition, Hallenbad, Wasserwerk, Kieswerk, Saegewerk, Steinbruch,
}

/// a platform of concrete, level with a wagon's floor: its middle, which way it runs, how long and broad its level part is, how high over the ground
/// it lies; how long the slope before its beginning, behind its end is (0: a wall)
#[derive(Clone, Copy, Debug)]
pub struct Rampe {
    pub x: f32,
    pub z: f32,
    pub hin: P,
    pub lang: f32,
    pub breit: f32,
    pub hoch: f32,
    pub auf: [f32; 2],
}

/// a street of a place over water: the region builds a bridge of it (its deck lies on the line of its street)
#[derive(Clone, Debug)]
pub struct Ortsbruecke {
    /// of Bestand::gassen
    pub gasse: u32,
    /// from bank to bank
    pub linie: Vec<P>,
    pub halb: f32,
    pub art: Brueckenart,
}

/// what a place is like: how a town began and what it lives on, how a village lies, what a single site is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Ortstyp {
    // ---- towns and cities
    /// an old centre inside a wall or the green belt the wall left
    Mauerstadt,
    /// one long wide market street
    Marktstrasse,
    /// two towns on two banks, a bridge between them
    Doppelstadt,
    /// below a castle on a hill
    Burgstadt,
    /// a palace, avenues that meet before it, its park
    Residenz,
    /// streets at right angles, laid out at once
    Planstadt,
    /// quays, warehouses, cranes
    Hafenstadt,
    /// a mine, its colonies
    Zechenstadt,
    /// one large works, the town built for it
    Werkstadt,
    /// a railway junction with its yards
    Eisenbahnstadt,
    /// a spa: villas, hotels, a park
    Kurort,
    Universitaetsstadt,
    /// an old mining town on a slope
    Bergstadt,
    /// built anew after a war: wide streets, slabs, towers
    Wiederaufbau,
    Garnisonsstadt,
    /// a cathedral in its close
    Bischofsstadt,
    /// bastions in a star
    Festungsstadt,
    /// a town that grew together from villages
    Doerferstadt,
    // ---- villages
    Haufendorf,
    Strassendorf,
    Angerdorf,
    Reihendorf,
    Waldhufendorf,
    Rundling,
    /// along a brook
    Bachdorf,
    Marschhufendorf,
    Gutsdorf,
    Bergdorf,
    Fischerdorf,
    Winzerdorf,
    /// round a church on its own ground
    Kirchdorf,
    /// a crossroads
    Kreuzdorf,
    // ---- hamlets
    Weiler,
    Einzelhoefe,
    Muehlenweiler,
    Gutshof,
    // ---- single sites (OrtArt::Einzel)
    Berghuette,
    Jagdhuette,
    Forsthaus,
    Schutzhuette,
    Aussichtsturm,
    Burgruine,
    Kapelle,
    Saegewerk,
    Steinbruch,
    Muehle,
    Einzelhof,
    Umspannwerk,
    Windrad,
    Sendemast,
    Alm,
    Biwakplatz,
    // ---- (more towns)
    /// towers of glass over broad streets
    Metropole,
    /// one great grid of equal closed blocks, avenues across it
    Blockstadt,
    /// circles of small houses round a green
    Gartenstadt,
}

impl Ortstyp {
    pub const STAEDTE: [Ortstyp; 21] = {
        use Ortstyp::*;
        [Mauerstadt, Marktstrasse, Doppelstadt, Burgstadt, Residenz, Planstadt, Hafenstadt, Zechenstadt, Werkstadt, Eisenbahnstadt, Kurort, Universitaetsstadt, Bergstadt, Wiederaufbau, Garnisonsstadt, Bischofsstadt, Festungsstadt, Doerferstadt, Metropole, Blockstadt, Gartenstadt]
    };
    pub const DOERFER: [Ortstyp; 14] = {
        use Ortstyp::*;
        [Haufendorf, Strassendorf, Angerdorf, Reihendorf, Waldhufendorf, Rundling, Bachdorf, Marschhufendorf, Gutsdorf, Bergdorf, Fischerdorf, Winzerdorf, Kirchdorf, Kreuzdorf]
    };
    pub const WEILER: [Ortstyp; 4] = [Ortstyp::Weiler, Ortstyp::Einzelhoefe, Ortstyp::Muehlenweiler, Ortstyp::Gutshof];
    pub const EINZEL: [Ortstyp; 16] = {
        use Ortstyp::*;
        [Berghuette, Jagdhuette, Forsthaus, Schutzhuette, Aussichtsturm, Burgruine, Kapelle, Saegewerk, Steinbruch, Muehle, Einzelhof, Umspannwerk, Windrad, Sendemast, Alm, Biwakplatz]
    };
}

impl Bestand {
    /// a building of these wings
    pub fn haus(&mut self, art: Hausart, wurf: u32, trakte: &[Trakt]) {
        let Some((x, z, r)) = Bestand::kreis(trakte) else { return };
        self.haeuser.push(Haus { art, erster: self.trakte.len() as u32, zahl: trakte.len() as u16, x, z, r, wurf });
        self.trakte.extend_from_slice(trakte);
    }

    /// one more wing for a building: the wings of all that came after it move up by one
    pub fn anbauen(&mut self, haus: usize, t: &Trakt) {
        let Some(h) = self.haeuser.get_mut(haus) else { return };
        self.trakte.insert(h.erster as usize + h.zahl as usize, *t);
        h.zahl += 1;
        let (von, bis) = (h.erster as usize, h.erster as usize + h.zahl as usize);
        if let Some(k) = Bestand::kreis(&self.trakte[von..bis]) {
            (h.x, h.z, h.r) = k;
        }
        for h in &mut self.haeuser[haus + 1..] {
            h.erster += 1;
        }
    }

    /// a circle round some wings
    fn kreis(trakte: &[Trakt]) -> Option<(f32, f32, f32)> {
        let t0 = trakte.first()?;
        let (mut x0, mut z0, mut x1, mut z1) = (t0.x, t0.z, t0.x, t0.z);
        for t in trakte {
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let e = t.ecke(a, b);
                (x0, z0, x1, z1) = (x0.min(e.0), z0.min(e.1), x1.max(e.0), z1.max(e.1));
            }
        }
        Some((0.5 * (x0 + x1), 0.5 * (z0 + z1), 0.5 * crate::math::sqrt((x1 - x0) * (x1 - x0) + (z1 - z0) * (z1 - z0))))
    }

    pub fn teile(&self, h: &Haus) -> &[Trakt] {
        &self.trakte[h.erster as usize..h.erster as usize + h.zahl as usize]
    }
}

// ---- the ways of the region

/// what a road, a track or a railway is (the better first)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Klasse {
    Autobahn,
    /// a federal road: it joins cities and towns
    Haupt,
    /// a country road from village to village
    #[default]
    Neben,
    /// a paved lane between hamlets: two vehicles pass each other slowly
    Weg,
    /// a farm track between the fields: gravel or two ruts
    Feldweg,
    /// a forest road: gravel, winding up the slopes
    Waldweg,
    Bahn,
}

impl Klasse {
    /// half as wide as its surface is (m; the railway: its ballast of one track)
    pub fn halb(self) -> f32 {
        match self {
            Klasse::Autobahn => 14.5,
            Klasse::Haupt => 5.0,
            Klasse::Neben => 4.1,
            Klasse::Weg => 3.0,
            Klasse::Feldweg => 1.8,
            Klasse::Waldweg => 2.25,
            Klasse::Bahn => 2.6,
        }
    }

    /// the steepest it gets
    pub fn steil(self) -> f32 {
        match self {
            Klasse::Autobahn => 0.045,
            Klasse::Haupt => 0.065,
            Klasse::Neben => 0.09,
            Klasse::Weg => 0.13,
            Klasse::Feldweg => 0.15,
            Klasse::Waldweg => 0.14,
            Klasse::Bahn => 0.022,
        }
    }

    pub fn strasse(self) -> bool {
        self != Klasse::Bahn
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Brueckenart {
    /// pipes under a dam: nothing to see but the ends
    Durchlass,
    /// one slab from bank to bank
    Platte,
    /// girders on piers
    Balken,
    /// arches of stone
    Steinbogen,
    /// a truss of steel, the way between its sides
    Fachwerk,
    /// an arch of steel over the way, which hangs from it
    Stahlbogen,
    /// cables from high pylons
    Schraegseil,
    Holz,
}

/// a way through a mountain: its floor from mouth to mouth.  The ground over it is untouched (Landstrich::hoehe); before each mouth the
/// way lies in a cutting whose end wall is the hill, as high as the first point's cover
#[derive(Clone, Debug)]
pub struct Tunnel {
    pub klasse: Klasse,
    /// every 10 m or less
    pub linie: Vec<(P, f32)>,
    /// half its width inside
    pub halb: f32,
    /// of Netz::strassen
    pub strasse: u32,
    /// it has a mouth at its first, its last point (else the region ends there)
    pub anfang: bool,
    pub ende: bool,
    /// the others (of Netz::tunnel) that run into it in the mountain; whether they or another way outside come so near that some of its walls are not
    /// there (Netz::ohne_wand)
    pub trifft: Vec<u32>,
    pub offen: bool,
}

/// a bridge of a road or railway
#[derive(Clone, Debug)]
pub struct Bruecke {
    pub klasse: Klasse,
    pub art: Brueckenart,
    /// the middle of its deck from one bank to the other in the region's coordinates, the surface's height
    pub linie: Vec<(P, f32)>,
    /// half its deck
    pub halb: f32,
    /// where its piers stand, along it (m from the first point)
    pub pfeiler: Vec<f32>,
    /// which way the river runs under it, its piers stand along that ((0, 0): square to the way)
    pub strom: P,
    /// blown up: the deck is gone from here to there (m along it); it lies in the water below
    pub luecke: Option<[f32; 2]>,
    /// so far below the way its girders, its floor reach (m; of an arch: at its crown)
    pub tief: f32,
    /// what it bears (t)
    pub traegt: f32,
    /// where another way joins or leaves on it there is no parapet: from here to there (m along it), on its right, on its left
    pub offen: [Vec<[f32; 2]>; 2],
}

impl Bruecke {
    pub fn lang(&self) -> f32 {
        self.linie.windows(2).map(|w| { let (dx, dz) = (w[1].0.0 - w[0].0.0, w[1].0.1 - w[0].0.1); crate::math::sqrt(dx * dx + dz * dz) }).sum()
    }
}

// ---- fields and woods

/// what grows on a field, a meadow, open land
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Frucht {
    Weizen, Gerste, Roggen, Hafer, Mais, Raps, Rueben, Kartoffeln, Sonnenblumen, Klee,
    /// a meadow that is mown; one with cattle on it; mown, the hay in rows
    Wiese, Weide, Heu,
    /// after the harvest; ploughed; nothing sown, weeds
    Stoppel, Acker, Brache,
    Wein, Hopfen, Obstwiese, Spargel, Kohl, Lavendel,
    Heide, Moor,
}

pub const FRUECHTE: usize = Frucht::Moor as usize + 1;

/// a field: a piece of land with one crop, its corners in Fluren::punkte (its sides bend with the roads: umriss::innen says what lies in it)
#[derive(Clone, Copy, Debug)]
pub struct Feldstueck {
    pub erster: u32,
    pub zahl: u8,
    pub frucht: Frucht,
    /// the way its rows run
    pub reihe: P,
}

/// what covers the ground, coarse (Fluren::decke)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Decke {
    Feld, Wiese, Laubwald, Nadelwald, Mischwald, Kahlschlag, Heide, Moor, Ort, Wasser,
    /// above the tree line and on steep walls: bare rock, scree
    Fels,
}

impl Decke {
    pub fn wald(self) -> bool {
        matches!(self, Decke::Laubwald | Decke::Nadelwald | Decke::Mischwald)
    }

    pub fn aus(n: u8) -> Decke {
        const ALLE: [Decke; 11] = [Decke::Feld, Decke::Wiese, Decke::Laubwald, Decke::Nadelwald, Decke::Mischwald, Decke::Kahlschlag, Decke::Heide, Decke::Moor, Decke::Ort, Decke::Wasser, Decke::Fels];
        ALLE[(n as usize).min(ALLE.len() - 1)]
    }
}

/// a track that follows the ground as it is (no bank of its own): farm tracks, rides in the woods, footpaths
#[derive(Clone, Debug)]
pub struct Pfad {
    pub klasse: Klasse,
    pub punkte: Vec<P>,
}

// ---- what stands in the woods

/// a trunk one drives against and a shell meets (Landstrich::staemme), in the region's coordinates
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamm {
    pub x: f32,
    pub z: f32,
    /// its radius at the ground, how high the tree is (m)
    pub r: f32,
    pub hoch: f32,
    pub art: Baumart,
}

//! A land as bytes, and back: making one takes a minute, reading it a second.  Every type that is part of a `Landstrich` is listed below with all of its
//! fields (a field that is missing here does not compile).  Whoever keeps such bytes says with a mark of his own which generator made them (`kennung`: the
//! game takes a sum over its own program), so that no land of an older generator comes back.

use crate::{Landstrich, Werk};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// where one reads
pub struct Quelle<'a> {
    d: &'a [u8],
}

impl<'a> Quelle<'a> {
    pub fn neu(d: &'a [u8]) -> Quelle<'a> {
        Quelle { d }
    }

    fn nimm<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (a, b) = self.d.split_first_chunk::<N>()?;
        self.d = b;
        Some(*a)
    }
}

pub trait Ablage: Sized {
    fn ablegen(&self, o: &mut Vec<u8>);
    fn holen(q: &mut Quelle) -> Option<Self>;
}

macro_rules! zahlen {
    ($($t:ty),*) => { $(impl Ablage for $t {
        #[inline]
        fn ablegen(&self, o: &mut Vec<u8>) {
            o.extend_from_slice(&self.to_le_bytes());
        }

        #[inline]
        fn holen(q: &mut Quelle) -> Option<Self> {
            q.nimm().map(<$t>::from_le_bytes)
        }
    })* };
}
zahlen!(u8, u16, u32, u64, i16, f32);

impl Ablage for usize {
    fn ablegen(&self, o: &mut Vec<u8>) {
        (*self as u64).ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        u64::holen(q)?.try_into().ok()
    }
}

impl Ablage for bool {
    fn ablegen(&self, o: &mut Vec<u8>) {
        o.push(u8::from(*self));
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        match u8::holen(q)? { 0 => Some(false), 1 => Some(true), _ => None }
    }
}

impl Ablage for String {
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.len().ablegen(o);
        o.extend_from_slice(self.as_bytes());
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let n = usize::holen(q)?;
        let (a, b) = q.d.split_at_checked(n)?;
        q.d = b;
        core::str::from_utf8(a).ok().map(String::from)
    }
}

impl<T: Ablage> Ablage for Vec<T> {
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.len().ablegen(o);
        o.reserve(self.len() * core::mem::size_of::<T>());
        self.iter().for_each(|v| v.ablegen(o));
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let n = usize::holen(q)?;
        // (nothing takes less than a byte: a wrong number asks for no more room than there are bytes)
        if n > q.d.len() {
            return None;
        }
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(T::holen(q)?);
        }
        Some(v)
    }
}

impl<T: Ablage> Ablage for Option<T> {
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.is_some().ablegen(o);
        if let Some(v) = self {
            v.ablegen(o);
        }
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        Some(if bool::holen(q)? { Some(T::holen(q)?) } else { None })
    }
}

impl<T: Ablage, const N: usize> Ablage for [T; N] {
    #[inline]
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.iter().for_each(|v| v.ablegen(o));
    }

    #[inline]
    fn holen(q: &mut Quelle) -> Option<Self> {
        let mut da = true;
        let v: [Option<T>; N] = core::array::from_fn(|_| {
            let v = if da { T::holen(q) } else { None };
            da = v.is_some();
            v
        });
        da.then(|| v.map(|v| v.unwrap_or_else(|| unreachable!())))
    }
}

impl<A: Ablage, B: Ablage> Ablage for (A, B) {
    #[inline]
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.0.ablegen(o);
        self.1.ablegen(o);
    }

    #[inline]
    fn holen(q: &mut Quelle) -> Option<Self> {
        Some((A::holen(q)?, B::holen(q)?))
    }
}

impl<A: Ablage, B: Ablage, C: Ablage> Ablage for (A, B, C) {
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.0.ablegen(o);
        self.1.ablegen(o);
        self.2.ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        Some((A::holen(q)?, B::holen(q)?, C::holen(q)?))
    }
}

/// a type with all its fields
macro_rules! ablegbar {
    ($t:ty { $($f:ident),* $(,)? }) => {
        impl $crate::ablage::Ablage for $t {
            fn ablegen(&self, o: &mut alloc::vec::Vec<u8>) {
                $($crate::ablage::Ablage::ablegen(&self.$f, o);)*
            }

            fn holen(q: &mut $crate::ablage::Quelle) -> Option<Self> {
                Some(Self { $($f: $crate::ablage::Ablage::holen(q)?),* })
            }
        }
    };
}
pub(crate) use ablegbar;

/// a type that is one of several names
macro_rules! arten {
    ($t:ty: $($v:ident),* $(,)?) => {
        impl Ablage for $t {
            #[inline]
            fn ablegen(&self, o: &mut Vec<u8>) {
                // (every one of them is listed)
                match self { $(Self::$v => {})* }
                o.push(*self as u8);
            }

            #[inline]
            fn holen(q: &mut Quelle) -> Option<Self> {
                let n = u8::holen(q)?;
                $(if n == Self::$v as u8 { return Some(Self::$v); })*
                None
            }
        }
    };
}

impl Ablage for crate::baeche::Wohin {
    fn ablegen(&self, o: &mut Vec<u8>) {
        use crate::baeche::Wohin as W;
        let (a, n) = match self { W::Rand => (0u8, 0u32), W::See(n) => (1, *n), W::Band(n) => (2, *n), W::Weg => (3, 0) };
        (a, n).ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        use crate::baeche::Wohin as W;
        let (a, n) = <(u8, u32)>::holen(q)?;
        Some(match a { 0 => W::Rand, 1 => W::See(n), 2 => W::Band(n), 3 => W::Weg, _ => return None })
    }
}

impl Ablage for crate::landschaft::Ende {
    fn ablegen(&self, o: &mut Vec<u8>) {
        use crate::landschaft::Ende as E;
        match self { E::Ort(p) => (0u8, *p).ablegen(o), E::Fluss(n) => (1u8, *n).ablegen(o), E::Meer => 2u8.ablegen(o) }
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        use crate::landschaft::Ende as E;
        Some(match u8::holen(q)? { 0 => E::Ort(Ablage::holen(q)?), 1 => E::Fluss(Ablage::holen(q)?), 2 => E::Meer, _ => return None })
    }
}

// ---- the whole

const ZEICHEN: u64 = 0x3130_444E_414C_464A;

/// a sum over bytes, eight at a time: bytes that changed on the disk are no land
pub fn summe(d: &[u8]) -> u64 {
    let mut s = 0xCBF2_9CE4_8422_2325u64 ^ d.len() as u64;
    let (worte, rest) = d.as_chunks::<8>();
    for w in worte {
        s = (s ^ u64::from_le_bytes(*w)).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
    for b in rest {
        s = (s ^ *b as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    s ^ (s >> 32)
}

/// parts of it, each on a hand of its own, one behind the other
fn schreiben(kopf: [u64; 4], teile: &[&(dyn Fn(&mut Vec<u8>) + Sync)], werk: &Werk) -> Vec<u8> {
    let teile: Vec<Vec<u8>> = werk.alle(teile.len(), &|n| {
        let mut v = Vec::new();
        (teile[n])(&mut v);
        let s = summe(&v);
        s.ablegen(&mut v);
        v
    });
    let mut o = Vec::with_capacity(64 + 8 * teile.len() + teile.iter().map(|t| t.len()).sum::<usize>());
    (ZEICHEN, kopf, teile.iter().map(|t| t.len()).collect::<Vec<_>>()).ablegen(&mut o);
    let s = summe(&o);
    s.ablegen(&mut o);
    teile.iter().for_each(|t| o.extend_from_slice(t));
    o
}

/// the parts again (None: they are not what they were, or not what is asked for)
fn teilen(d: &[u8], kopf: [u64; 4], zahl: usize) -> Option<Vec<&[u8]>> {
    let mut q = Quelle::neu(d);
    let (zeichen, k, laengen) = <(u64, [u64; 4], Vec<usize>)>::holen(&mut q)?;
    let bis = d.len() - q.d.len();
    if zeichen != ZEICHEN || k != kopf || laengen.len() != zahl || u64::holen(&mut q)? != summe(&d[..bis]) {
        return None;
    }
    let mut rest = q.d;
    let mut v = Vec::new();
    for l in laengen {
        let (a, b) = rest.split_at_checked(l)?;
        v.push(a);
        rest = b;
    }
    rest.is_empty().then_some(v)
}

/// one part, if all of it is there and as it was written
fn teil<T: Ablage>(d: &[u8]) -> Option<T> {
    let (a, s) = d.split_at_checked(d.len().checked_sub(8)?)?;
    if u64::holen(&mut Quelle::neu(s))? != summe(a) {
        return None;
    }
    let mut q = Quelle::neu(a);
    let v = T::holen(&mut q)?;
    q.d.is_empty().then_some(v)
}

impl Landstrich {
    /// the land as bytes; `kennung`: which generator made it (Landstrich::holen wants the same)
    pub fn ablegen(&self, kennung: u64, werk: &Werk) -> Vec<u8> {
        schreiben([kennung, self.seed, self.zone as u64, self.salz as u64], &[
            &|o| self.feld.ablegen(o), &|o| self.wasser.ablegen(o), &|o| self.landschaft.ablegen(o), &|o| self.orte.ablegen(o), &|o| self.netz.ablegen(o), &|o| self.wege.ablegen(o), &|o| self.fluren.ablegen(o),
            &|o| self.ortskorb.ablegen(o), &|o| self.kais.ablegen(o),
        ], werk)
    }

    /// a land from its bytes: None if they are not whole, or of another generator, another seed
    pub fn holen(d: &[u8], kennung: u64, seed: u64, zone: crate::Zone, werk: &Werk) -> Option<Landstrich> {
        let salz = crate::rng::Rng::new(seed ^ crate::SAAT).next_u64() as u32;
        let t = teilen(d, [kennung, seed, zone as u64, salz as u64], 9)?;
        let (mut feld, mut wasser, mut landschaft, mut orte, mut netz, mut wege, mut fluren, mut ortskorb, mut kais) = (None, None, None, None, None, None, None, None, None);
        let kisten: Vec<Box<dyn FnOnce() + Send + '_>> = alloc::vec![
            Box::new(|| feld = teil(t[0])), Box::new(|| wasser = teil(t[1])), Box::new(|| landschaft = teil(t[2])), Box::new(|| orte = teil(t[3])), Box::new(|| netz = teil(t[4])),
            Box::new(|| wege = teil(t[5])), Box::new(|| fluren = teil(t[6])), Box::new(|| ortskorb = teil(t[7])), Box::new(|| kais = teil(t[8])),
        ];
        (werk.kisten)(kisten);
        Some(Landstrich { seed, zone, salz, feld: feld?, wasser: wasser?, landschaft: landschaft?, orte: orte?, netz: netz?, wege: wege?, fluren: fluren?, ortskorb: ortskorb?, kais: kais?, zeiten: Vec::new() })
    }
}

impl crate::Land {
    /// only the land before men came (tools that try something on it do not wait for it each time)
    pub fn ablegen(&self, kennung: u64, seed: u64, werk: &Werk) -> Vec<u8> {
        schreiben([kennung, seed, u64::MAX, 0], &[&|o| self.feld.ablegen(o), &|o| self.wasser.ablegen(o), &|o| self.landschaft.ablegen(o)], werk)
    }

    pub fn holen(d: &[u8], kennung: u64, seed: u64) -> Option<crate::Land> {
        let t = teilen(d, [kennung, seed, u64::MAX, 0], 3)?;
        Some(crate::Land { feld: teil(t[0])?, wasser: teil(t[1])?, landschaft: teil(t[2])? })
    }
}


arten!(crate::typen::Klasse: Autobahn, Haupt, Neben, Weg, Feldweg, Waldweg, Bahn);
arten!(crate::typen::Ortstyp: Mauerstadt, Marktstrasse, Doppelstadt, Burgstadt, Residenz, Planstadt, Hafenstadt, Zechenstadt, Werkstadt, Eisenbahnstadt, Kurort,
    Universitaetsstadt, Bergstadt, Wiederaufbau, Garnisonsstadt, Bischofsstadt, Festungsstadt, Doerferstadt, Haufendorf, Strassendorf, Angerdorf, Reihendorf, Waldhufendorf,
    Rundling, Bachdorf, Marschhufendorf, Gutsdorf, Bergdorf, Fischerdorf, Winzerdorf, Kirchdorf, Kreuzdorf, Weiler, Einzelhoefe, Muehlenweiler, Gutshof, Berghuette, Jagdhuette,
    Forsthaus, Schutzhuette, Aussichtsturm, Burgruine, Kapelle, Saegewerk, Steinbruch, Muehle, Einzelhof, Umspannwerk, Windrad, Sendemast, Alm, Biwakplatz, Metropole, Blockstadt, Gartenstadt);
arten!(crate::typen::Brueckenart: Durchlass, Platte, Balken, Steinbogen, Fachwerk, Stahlbogen, Schraegseil, Holz);
arten!(crate::typen::Gassenart: Hauptstrasse, Allee, Strasse, Gasse, Zufahrt, Fussweg);
arten!(crate::typen::Frucht: Weizen, Gerste, Roggen, Hafer, Mais, Raps, Rueben, Kartoffeln, Sonnenblumen, Klee, Wiese, Weide, Heu, Stoppel, Acker, Brache, Wein, Hopfen, Obstwiese,
    Spargel, Kohl, Lavendel, Heide, Moor);
arten!(crate::typen::Grund: Garten, Nutzgarten, Rasen, Wiese, Park, Obst, Sportplatz, Tennisplatz, Friedhof, Spielplatz, Pflaster, Asphalt, Parkplatz, Hof, Kies, Beton,
    Gleisschotter, Brache, Lagerplatz, Teich, Becken, Acker, Exerzierplatz, Startbahn, Landeplatz, Platten, Abraum, Klaerbecken, Verbund, Badplatten, Ladezone, Vorfeld);
arten!(crate::typen::Anlagenart: Wohnblock, Zeilen, Hochhaus, City, Hotels, Speicher, Gewerbe, Kirchplatz, Kloster, Schule, Kindergarten, Friedhof, Sport, Stadion, Freibad, Park,
    Supermarkt, Kleingarten, Theater, Museum, Feuerwehr, Klaerwerk, Umspannwerk, Kraftwerk, Markthalle, Polizei, Klinik, Kaufhaus, Parkhaus, Gaertnerei, Fabrik, Hafen, Einkauf,
    Campus, Kasernenblock, Gruen, Markt, Bahnhofsplatz, Bahnhof, Gleisfeld, Wallgruen, Dom, Burg, Schloss, Schlossgarten, Kurpark, Werk, Zeche, Kaserne, Halde, Tankstelle, Autohaus,
    Campingplatz, Parkplatz, Bauhof, Schrottplatz, Baustoffhof, Spedition, Hallenbad, Wasserwerk, Kieswerk, Saegewerk, Steinbruch);
arten!(crate::typen::Belag: Asphalt, Pflaster, Kopfstein, Platten, Kies, Erde);
arten!(crate::typen::Hausart: Wohnhaus, Doppelhaus, Reihenhaus, Stadthaus, Villa, Mehrfamilienhaus, Zeile, Punkthaus, Plattenbau, Hochhaus, Bauernhaus, Scheune, Stall, Silo,
    Schuppen, Garage, Gewaechshaus, Biogas, Laden, Gasthof, Hotel, Buero, Bank, Supermarkt, Kaufhaus, Tankstelle, Parkhaus, Markthalle, Kirche, Kapelle, Kloster, Rathaus, Schloss,
    Burg, Stadttor, Mauerturm, Museum, Theater, Schule, Universitaet, Krankenhaus, Feuerwehr, Polizei, Post, Stadion, Sporthalle, Schwimmbad, Bahnhof, Bahnsteigdach, Gueterhalle,
    Stellwerk, Lokschuppen, Fabrik, Halle, Lager, Werkstatt, Kraftwerk, Kuehlturm, Schlot, Gasometer, Tank, Foerderturm, Wasserturm, Hafenspeicher, Kran, Windmuehle, Wassermuehle,
    Windrad, Sendemast, Umspannwerk, Aussichtsturm, Forsthaus, Berghuette, Jagdhuette, Bergstation, Saegewerk, Steinbruch, Unterkunft, Fahrzeughalle, Wache, Kommandohaus,
    Munitionsbunker, Ruine);
arten!(crate::typen::Dachform: Sattel, Walm, Krueppelwalm, Mansarde, Pult, Flach, Shed, Zelt, Kuppel, Tonne, Ohne);
arten!(crate::typen::Fassade: Putz, Fachwerk, Backstein, Klinker, Sandstein, Bruchstein, Holz, Schindeln, Platte, Beton, Glas, Blech);
arten!(crate::typen::Zaunart: Latten, Maschen, Mauer, Bruchsteinmauer, Hecke, Stadtmauer, Stacheldraht, Gelaender, Weidezaun, Kaimauer, Freileitung,
    Bauzaun);
arten!(crate::typen::Dingart: Laterne, Bank, Brunnen, Denkmal, Schild, Ortsschild, Haltestelle, Litfasssaeule, Telefonzelle, Muelleimer, Container,
    Fahnenmast, Auto, Lieferwagen, Traktor, Anhaenger, Bagger, Gabelstapler, Boot, Strohballen, Holzstapel, Palettenstapel, Fass, Rohre, Kabeltrommel,
    Muellcontainer, Strommast, Leitungsmast, Oberleitungsmast, Signal, Prellbock, Schranke, Gueterwagen, Kesselwagen, Flachwagen, Lokomotive, Marktstand,
    Sonnenschirm, Grabstein, Wegkreuz, Bildstock, Hochsitz, Futterkrippe, Picknicktisch, Wegweiser, Felsblock, Panzersperre, Sandsaecke, Wachhaus,
    Zielscheibe, Muelltonnen, Waescheleine, Waeschespinne, Gartenmoebel, Schaukel, Rutsche, Sandkasten, Klettergeruest, Trampolin, Tischtennis, Kompost,
    Gewaechshaus, Hochbeet, Teppichstange, Misthaufen, Schuettgut, Fahrraeder, Stromkasten, Briefkasten, Hydrant, Poller, Kiosk, Blumenkuebel, Zapfsaeule,
    Einkaufswagen, Schuttmulde, Baukran, Baustoffe, Wohnwagen, Zelt, Steg, Lastwagen, Bus, Bauwagen, Toilettenhaus,
    Steinpalette, Baustahl, Schalholz, Sandhaufen, Erdhaufen, Bauschild,
    Rundbecken, Belebung, Absetzbecken, Sandfang, Faulturm, Gasblase, Rohrleitung, Umspanner, Schaltfeld, Schwimmbecken, Planschbecken, Sprungturm, Wasserrutsche,
    Fussbecken, Liegen, Haufen, Schuettbox, Schrotthaufen, Wagenbox, Parkschranke, Parkautomat, Tafel, Ladesaeule, Gitterboxen, Reifenstapel, Wrackstapel,
    Stahllager, Betonteile, Ballen, Kleintank, Buerocontainer, Foerderband, Siebanlage, Lichtmast, Containerstapel, Schiffspoller, Zapfinsel, Preistafel,
    Trainerbank, Spielstand, Bandbruecke, Pflanztisch, Folientunnel, Grab, Kuehlaggregat, Loeschteich, Uebungsturm, Auslauf);
arten!(crate::typen::Baumart: Linde, Kastanie, Ahorn, Eiche, Buche, Birke, Erle, Weide, Pappel, Esche, Apfel, Birne, Kirsche, Fichte, Tanne, Kiefer, Laerche, Eibe, Strauch, Hasel,
    Latsche, Wacholder);
arten!(crate::orte::OrtArt: Platz, Stuetzpunkt, Grossstadt, Stadt, Dorf, Weiler, Einzel);
arten!(crate::orte::Einzelart: Berghuette, Jagdhuette, Forsthaus, Schutzhuette, Aussichtsturm, Burgruine, Kapelle, Saegewerk, Steinbruch, Muehle, Hof, Umspannwerk, Windrad,
    Sendemast, Alm, Biwak);
arten!(crate::seen::Seeart: Meer, See, Maar, Bergsee, Moorsee, Altarm, Stausee, Teich, Weiher, Zierbecken);
arten!(crate::wasser::Gewaesser: Strom, Fluss, Bach, Nebenarm, Kanal, Graben);
arten!(crate::wasser::Ufer: Boeschung, Sand, Kies, Schilf, Fels, Mauer);
arten!(crate::wasser::Wallart: Deich, Erddamm, Staumauer);
arten!(crate::landschaft::Grundplan: Kaemme, Massiv, Stufenland, Graben, Vulkanland, Hochgebirge, Seenplatte, Boerde, Stromland, Kueste, Heide, Sandstein, Karst, Rumpfland,
    Becken, Huegelland);
arten!(crate::landschaft::Form: Massiv, Kaemme, Stufe, Graben, Schild, Alpen, Bogen, Kuppen, Sander, Tafel, Rumpf, Huegel, Ring, Moor, Duenen, Loess, Senke, Ruecken);
arten!(crate::landschaft::Gestein: Schwemmland, Sand, Geschiebe, Loess, Ton, Kalk, Sandstein, Schiefer, Granit, Basalt, Torf);
arten!(crate::landschaft::Raumart: Boerde, Gaeu, Huegelland, Waldberge, Moraenen, Heide, Niederung, Platte);
arten!(crate::wege::Art: Autobahn, Haupt, Neben, Rampe, Weg, Feldweg, Waldweg, Strich, Asphalt, Pflaster, Kopfstein, Platten, Kies, Erde);
arten!(crate::wege::Knotenart: Uebergang, Einmuendung, Kreuzung, Kreisverkehr, Ueberweg, Wende, Ende);
arten!(crate::lichtungen::Lichtart: Wildwiese, Kuppe, Moorauge, Kahlschlag, Kultur, Windwurf);
arten!(crate::Zone: Mitteleuropa);

ablegbar!(crate::form::Feld { nx, nz, schritt, v });
ablegbar!(crate::form::Strom { punkte, spiegel, halb, aue });
ablegbar!(crate::wasser::Bach { punkte, spiegel, halb });
ablegbar!(crate::seen::See { x, z, r, y, salz, art, name, rand, inseln, flaeche, tief, kasten });
ablegbar!(crate::wasser::Lauf { a, b, y, halb });
ablegbar!(crate::wasser::Band { art, name, punkte, halb, spiegel, nach, aus });
ablegbar!(crate::wasser::Laufart { band, bogen, tempo, schaum, hang, kiesbett, ufer });
ablegbar!(crate::wasser::Wall { art, punkte, krone, halb, steil, see });
ablegbar!(crate::wasser::Schleuse { x, z, hin, oben, unten, halb });
ablegbar!(crate::landschaft::Plan { art, neben, salz, grund, raeume, steine, fluesse, meer, kegel, maare, mulden, ebenen, stauseen, teiche, mitte, stuetzen });
ablegbar!(crate::landschaft::Raum { art, x, z, hin, stark, weit, salz });
ablegbar!(crate::landschaft::Baustein { art, x, z, hin, l, b, hoch, p, salz, gestein });
ablegbar!(crate::landschaft::Wunsch { von, ueber, nach, halb, spiel, alter, aue, gefaelle, kies, platz, kanal });
ablegbar!(crate::landschaft::Meer { seite, z, y, haff, buchten, salz });
ablegbar!(crate::landschaft::Mulde { x, z, hin, l, b, tief, salz, gruppe });
ablegbar!(crate::gelaende::Gipfel { x, z, y, schart, name });
ablegbar!(crate::gelaende::Pass { x, z, y, hin, name });
ablegbar!(crate::gelaende::Aussicht { x, z, y, hin, tief });
ablegbar!(crate::gelaende::Gegend { name, art, x, z, hin, l, b, hoch });
ablegbar!(crate::orte::Ort { art, x, z, radius, name, einfahrten, zufahrten, gleise, bestand, einzel, typ, korb });
ablegbar!(crate::netz::Netz { strassen, stuecke, korb, bruecken, tunnel, uebergaenge, knoten, ein });
ablegbar!(crate::netz::Strasse { klasse, halb, gleise, knoten, punkte, y, bruecke, tunnel, rampe, keil });
ablegbar!(crate::netz::Stueck { a, b, y, klasse, halb, bruecke, tunnel, strasse, mund, kopf, innen });
ablegbar!(crate::netz::Uebergang { ort, hin, y, halb });
ablegbar!(crate::typen::Bestand { flaechen, gassen, haeuser, trakte, zaeune, dinge, baeume, fahrten, kaserne, umriss, gleise, bruecken, landwege, rampen, typ, anlagen, lage, gebrannt });
ablegbar!(crate::typen::Anlagenort { art, ecken });
ablegbar!(crate::typen::Bruecke { klasse, art, linie, halb, pfeiler, strom, luecke, tief, traegt, offen });
ablegbar!(crate::typen::Tunnel { klasse, linie, halb, strasse, anfang, ende, trifft, offen });
ablegbar!(crate::typen::Flaeche { ecken, art });
ablegbar!(crate::typen::Gasse { punkte, halb, gehweg, gruen, mitte, parken, belag, art, markiert });
ablegbar!(crate::typen::Fahrt { punkte, halb, strasse });
ablegbar!(crate::typen::Haus { art, erster, zahl, x, z, r, wurf });
ablegbar!(crate::typen::Trakt { x, z, hin, breit, tief, ab, geschosse, hoch, dach, dachhoch, laengs, fassade, farbe, dachfarbe, merkmale });
ablegbar!(crate::typen::Zaun { punkte, art, hoch });
ablegbar!(crate::typen::Ding { x, z, hin, art, wurf });
ablegbar!(crate::typen::Baum { x, z, hoch, art });
ablegbar!(crate::typen::Kaserne { mitte, ecken, tor, hinein, fahne, plaetze, landeplatz, rampe });
ablegbar!(crate::typen::Ortsbruecke { gasse, linie, halb, art });
ablegbar!(crate::typen::Rampe { x, z, hin, lang, breit, hoch, auf });
ablegbar!(crate::typen::Feldstueck { erster, zahl, frucht, reihe });
ablegbar!(crate::typen::Pfad { klasse, punkte });
ablegbar!(crate::wege::Kante { um, punkte, y, s, profil, art, klasse, gasse, rang, ort, nr, anfang, knoten, ab, ende, quer, keil, hoch, unter, quert, offen, zebra, spur, weit, bahn, gesperrt, durch });
ablegbar!(crate::wege::Profil { halb, seite, bord, gruen, mitte, parken });
ablegbar!(crate::wege::Quert { s, halb, rechts, kante });
ablegbar!(crate::wege::Bahnstelle { s, von, bis, gleis, y, steigt, neben, folgt, vor });
ablegbar!(crate::wege::Arm { kante, hinten, mit });
ablegbar!(crate::Verzeichnis { nx, nz, je, ab, was });

// land_boden/umgelegt -- what of the places' lesser things does not stand any more: fences, hedges, lamps, tables, stalls, containers, cranes
//
//   Umgelegt     which of them; those that fell over: which way, since when.  One that is down and did not fall over is broken to pieces (run over, blown up)
//   Liste        the same for the picture: shared until something changes
//   ding_druck   how near a burst breaks a thing, how near it throws it over
//   zaun_druck   ... a piece of a fence

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::typen::{Dingart, Zaunart};

use super::{Schluessel, Sorte};

/// it lies after so long (s)
const LIEGT: f64 = 2.3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Liste {
    /// place, a wall or a thing, its number, a wall's piece
    pub platt: Vec<(u16, bool, u32, u32)>,
    /// place, number, which way: those that lie there
    pub gekippt: Vec<(u16, u32, [f64; 2])>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Umgelegt {
    da: BTreeSet<Schluessel>,
    gekippt: BTreeMap<Schluessel, ([f64; 2], f64)>,
    faellt: BTreeSet<Schluessel>,
    liste: Arc<Liste>,
    neu: bool,
}

impl Umgelegt {
    pub fn contains(&self, s: &Schluessel) -> bool {
        self.da.contains(s)
    }

    /// is it more than thrown over
    pub fn zerbrochen(&self, s: &Schluessel) -> bool {
        self.da.contains(s) && !self.gekippt.contains_key(s)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Schluessel> + '_ {
        self.da.iter()
    }

    /// it is down (in pieces, or gone)
    pub fn insert(&mut self, s: Schluessel) -> bool {
        let neu = self.da.insert(s);
        self.neu |= neu;
        neu
    }

    /// it falls that way; `seit`: so long ago
    pub fn faellt(&mut self, s: Schluessel, hin: [f64; 2], seit: f64) {
        self.da.insert(s);
        self.gekippt.insert(s, (hin, seit));
        if seit < LIEGT {
            self.faellt.insert(s);
        }
        self.neu = true;
    }

    /// what fell or stood is in pieces now
    pub fn zerbricht(&mut self, s: Schluessel) {
        self.da.insert(s);
        self.gekippt.remove(&s);
        self.faellt.remove(&s);
        self.neu = true;
    }

    /// weeks went by: nothing falls any more
    pub fn liegen(&mut self) {
        self.gekippt.values_mut().for_each(|k| k.1 = k.1.max(LIEGT));
        self.faellt.clear();
        self.nachziehen();
    }

    pub fn tick(&mut self, dt: f64) {
        let gekippt = &mut self.gekippt;
        let vorher = self.faellt.len();
        self.faellt.retain(|s| gekippt.get_mut(s).is_some_and(|k| { k.1 += dt; k.1 < LIEGT }));
        self.neu |= self.faellt.len() != vorher;
        if self.neu {
            self.nachziehen();
        }
    }

    pub fn nachziehen(&mut self) {
        self.neu = false;
        self.liste = Arc::new(Liste { platt: self.da.iter().map(|s| (s.1, s.0 == Sorte::Zaun, s.2, s.3)).collect(), gekippt: self.gekippt.iter().filter(|k| k.1.1 >= LIEGT).map(|(s, k)| (s.1, s.2, k.0)).collect() });
    }

    /// what lies; what is just falling: which way, since when (s)
    pub fn bild(&self) -> (Arc<Liste>, Vec<(u16, u32, [f64; 2], f64)>) {
        (self.liste.clone(), self.faellt.iter().filter_map(|s| self.gekippt.get(s).map(|k| (s.1, s.2, k.0, k.1))).collect())
    }
}

/// how a thing stands a burst: so many times the cube root of its charge (kg, m) away it is broken to pieces, thrown over (0: it is not); None: it stands
pub(super) fn ding_druck(a: Dingart) -> Option<[f64; 2]> {
    use Dingart as D;
    Some(match a {
        // (cloth, wire, plastic, thin boards)
        D::Sonnenschirm | D::Marktstand | D::Gartenmoebel | D::Liegen | D::Zelt | D::Waescheleine | D::Waeschespinne | D::Trampolin | D::Folientunnel | D::Gewaechshaus | D::Einkaufswagen | D::Futterkrippe | D::Pflanztisch => [2.6, 5.0],
        D::Fahrraeder | D::Muelltonnen | D::Muelleimer | D::Fass | D::Blumenkuebel | D::Bauschild | D::Schild | D::Ortsschild | D::Wegweiser | D::Tafel | D::Zielscheibe | D::Toilettenhaus | D::Spielstand | D::Hochsitz | D::Kompost => [2.0, 4.4],
        // (planks, iron on a foot of concrete)
        D::Bank | D::Picknicktisch | D::Haltestelle | D::Telefonzelle | D::Schaukel | D::Rutsche | D::Klettergeruest | D::Teppichstange | D::Palettenstapel | D::Kiosk | D::Trainerbank | D::Wagenbox | D::Gitterboxen => [1.8, 3.2],
        D::Stromkasten | D::Briefkasten | D::Parkautomat | D::Ladesaeule | D::Parkschranke | D::Schranke | D::Wegkreuz | D::Bildstock | D::Zapfsaeule | D::Zapfinsel | D::Wachhaus | D::Hochbeet | D::Baustoffe | D::Schalholz | D::Holzstapel => [1.7, 2.6],
        D::Bauwagen | D::Wohnwagen | D::Buerocontainer | D::Kuehlaggregat | D::Kleintank | D::Foerderband | D::Siebanlage | D::Schaltfeld | D::Umspanner => [1.6, 0.0],
        D::Container | D::Muellcontainer | D::Containerstapel | D::Reifenstapel | D::Steinpalette | D::Kabeltrommel | D::Tischtennis | D::Ballen | D::Baustahl => [1.4, 0.0],
        // (masts: their foot shears off)
        D::Laterne | D::Fahnenmast | D::Signal | D::Preistafel | D::Lichtmast => [0.0, 2.3],
        D::Litfasssaeule | D::Grabstein | D::Grab | D::Poller | D::Hydrant => [1.0, 1.8],
        D::Strommast | D::Leitungsmast | D::Oberleitungsmast => [0.0, 1.9],
        // (a crane stands on ballast on a small foot, high and narrow)
        D::Baukran => [0.0, 4.2],
        _ => return None,
    })
}

/// does it burn with the house beside it: cloth, boards, plastic
pub(super) fn brennt(a: Dingart) -> bool {
    use Dingart as D;
    matches!(a, D::Sonnenschirm | D::Marktstand | D::Gartenmoebel | D::Liegen | D::Zelt | D::Trampolin | D::Folientunnel | D::Futterkrippe | D::Pflanztisch | D::Muelltonnen | D::Spielstand | D::Kompost | D::Bank | D::Picknicktisch
        | D::Palettenstapel | D::Kiosk | D::Trainerbank | D::Holzstapel | D::Schalholz | D::Hochbeet | D::Bauwagen | D::Toilettenhaus | D::Ballen)
}

/// can it be broken to pieces: by a burst, by a tank
pub fn zerbricht(a: Dingart) -> bool {
    ding_druck(a).is_some_and(|d| d[0] > 0.0) || super::ding_haelt(a).is_some() || super::gibt(a)
}

/// ... a piece of a fence or a hedge
pub(super) fn zaun_druck(z: &landstrich::typen::Zaun) -> f64 {
    match z.art {
        Zaunart::Latten | Zaunart::Maschen | Zaunart::Bauzaun => 2.8,
        Zaunart::Stacheldraht | Zaunart::Weidezaun => 2.0,
        Zaunart::Hecke => 2.0,
        _ => 1.6,
    }
}

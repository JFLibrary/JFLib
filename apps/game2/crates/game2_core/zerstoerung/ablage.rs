// zerstoerung/ablage -- all the damage as bytes, and back (a game that is kept)
//
//   Zerstoerung::ablegen   houses, walls, rubble, craters, what burns, what is in the air
//   Zerstoerung::holen     the same again; None: the bytes are not whole, or of another land
//
// Whoever keeps them says which land they belong to (`kennung`): a tile's number means nothing on another one.  What a floor already carries and how
// often a tile was hit by bullets begins anew, and so does what a vehicle was pushing at.

use alloc::sync::Arc;
use alloc::vec::Vec;

use landstrich::ablage::{summe, Ablage, Quelle};
use physics::Vec3;

use super::auflage::{Auflage, Schuttart, Zelle, SEITE};
use super::schutt::{Belag, Fallstueck, Krater};
use super::treffer::Sprengung;
use super::{feuer, Brand, Klasse, Schaden, Treffer, Zerstoerung};

const ZEICHEN: u64 = 0x3130_5454_5548_4353;

macro_rules! zahl {
    ($t:ty, $($n:expr => $v:path),*) => {
        impl Ablage for $t {
            fn ablegen(&self, o: &mut Vec<u8>) {
                o.push(*self as u8);
            }

            fn holen(q: &mut Quelle) -> Option<Self> {
                match u8::holen(q)? { $($n => Some($v),)* _ => None }
            }
        }
    };
}
zahl!(Klasse, 0 => Klasse::Heil, 1 => Klasse::Loecher, 2 => Klasse::DachWeg, 3 => Klasse::Ausgebrannt, 4 => Klasse::Stumpf);
zahl!(Schuttart, 0 => Schuttart::Erde, 1 => Schuttart::Ziegel, 2 => Schuttart::Stein, 3 => Schuttart::Beton, 4 => Schuttart::Holz, 5 => Schuttart::Blech);
zahl!(Belag, 0 => Belag::Erde, 1 => Belag::Decke, 2 => Belag::Beton, 3 => Belag::Bruecke);

fn ort(p: Vec3) -> [u64; 3] {
    [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]
}

fn ort_von(q: &mut Quelle) -> Option<Vec3> {
    let p = <[u64; 3]>::holen(q)?.map(f64::from_bits);
    let p = Vec3::new(p[0], p[1], p[2]);
    p.is_finite().then_some(p)
}

impl Ablage for Treffer {
    fn ablegen(&self, o: &mut Vec<u8>) {
        (self.ort, self.art, self.mass).ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let (ort, art, mass) = Ablage::holen(q)?;
        Some(Treffer { ort, art, mass })
    }
}

impl Ablage for Schaden {
    fn ablegen(&self, o: &mut Vec<u8>) {
        self.lauf.ablegen(o);
        // (most of a building stands: whole bytes of whole tiles are counted, not written)
        self.stand.len().ablegen(o);
        let mut n = 0;
        while n < self.stand.len() {
            let gleich = self.stand[n..].iter().take(255).take_while(|b| **b == self.stand[n]).count();
            o.extend([gleich as u8, self.stand[n]]);
            n += gleich;
        }
        self.fern.ablegen(o);
        self.brand.map(|b| (b.seit, b.weit)).ablegen(o);
        self.klasse.ablegen(o);
        self.hoch.ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let lauf = u32::holen(q)?;
        let lang = usize::holen(q)?;
        let mut stand: Vec<u8> = Vec::new();
        while stand.len() < lang {
            let [n, b] = <[u8; 2]>::holen(q)?;
            if n == 0 || stand.len() + n as usize > lang {
                return None;
            }
            stand.resize(stand.len() + n as usize, b);
        }
        let fern = Ablage::holen(q)?;
        let brand = <Option<(u64, f32)>>::holen(q)?.map(|(seit, weit)| Brand { seit, weit });
        Some(Schaden { lauf, stand: Arc::from(stand), fern, brand, klasse: Ablage::holen(q)?, hoch: Ablage::holen(q)? })
    }
}

impl Ablage for Fallstueck {
    fn ablegen(&self, o: &mut Vec<u8>) {
        ((self.nr, self.haus, self.tafel), (self.i, self.j, self.maske), [ort(self.ort), ort(self.v), ort(self.achse)]).ablegen(o);
        ((self.dreh, self.ab, self.auf), (self.menge, self.flaeche, self.art), (self.decke, self.faellt)).ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let ((nr, haus, tafel), (i, j, maske)) = Ablage::holen(q)?;
        let (ort, v, achse) = (ort_von(q)?, ort_von(q)?, ort_von(q)?);
        let ((dreh, ab, auf), (menge, flaeche, art), (decke, faellt)) = Ablage::holen(q)?;
        Some(Fallstueck { nr, haus, tafel, i, j, maske, ort, v, achse, dreh, ab, auf, menge, flaeche, art, decke, faellt })
    }
}

impl Ablage for Krater {
    fn ablegen(&self, o: &mut Vec<u8>) {
        (self.nr, ort(self.ort), (self.r, self.tief, self.belag)).ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let nr = u32::holen(q)?;
        let ort = ort_von(q)?;
        let (r, tief, belag) = Ablage::holen(q)?;
        Some(Krater { nr, ort, r, tief, belag })
    }
}

impl Ablage for Sprengung {
    fn ablegen(&self, o: &mut Vec<u8>) {
        (self.haus, ort(self.ort), (self.ladung, self.nr)).ablegen(o);
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let haus = Ablage::holen(q)?;
        let ort = ort_von(q)?;
        let (ladung, nr) = Ablage::holen(q)?;
        Some(Sprengung { haus, ort, ladung, nr })
    }
}

impl Ablage for Auflage {
    fn ablegen(&self, o: &mut Vec<u8>) {
        (self.kacheln.len(), self.lauf).ablegen(o);
        for (n, (lauf, k)) in &self.kacheln {
            (n.0 as u32, n.1 as u32, *lauf).ablegen(o);
            // (empty places are counted)
            let mut n = 0;
            while n < k.len() {
                let leer = k[n..].iter().take(255).take_while(|z| **z == Zelle::default()).count();
                n += leer;
                let voll = k[n..].iter().take(255).take_while(|z| **z != Zelle::default()).count();
                o.extend([leer as u8, voll as u8]);
                k[n..n + voll].iter().for_each(|z| (z.hoch, z.schutt, z.art).ablegen(o));
                n += voll;
            }
        }
    }

    fn holen(q: &mut Quelle) -> Option<Self> {
        let (zahl, lauf) = <(usize, u32)>::holen(q)?;
        let mut a = Auflage { lauf, ..Default::default() };
        for _ in 0..zahl {
            let (x, z, lauf) = <(u32, u32, u32)>::holen(q)?;
            let mut k = alloc::boxed::Box::new([Zelle::default(); SEITE * SEITE]);
            let mut n = 0;
            while n < k.len() {
                let [leer, voll] = <[u8; 2]>::holen(q)?;
                n += leer as usize;
                for _ in 0..voll {
                    let (hoch, schutt, art) = Ablage::holen(q)?;
                    *k.get_mut(n)? = Zelle { hoch, schutt, art };
                    n += 1;
                }
                if leer == 0 && voll == 0 {
                    return None;
                }
            }
            let (x, z, s) = (x as i32, z as i32, SEITE as i32);
            a.kacheln.insert((x, z), (lauf, k.into()));
            a.frisch.push((x, z));
            a.neu.insert((x, z), (x * s, z * s, x * s + s - 1, z * s + s - 1));
        }
        Some(a)
    }
}

impl Zerstoerung {
    pub fn ablegen(&mut self, kennung: u64) -> Vec<u8> {
        for h in self.arbeit.keys().copied().collect::<Vec<_>>() {
            self.zurueck(h);
        }
        let mut o = Vec::new();
        (ZEICHEN, kennung).ablegen(&mut o);
        ((self.lauf, self.takt), (self.nr, self.staub_nr), (self.rest.to_bits(), self.gefallen.to_bits())).ablegen(&mut o);
        self.haeuser.iter().map(|(n, s)| (*n, s)).fold(self.haeuser.len().ablegen(&mut o), |(), (n, s)| {
            n.ablegen(&mut o);
            s.ablegen(&mut o);
        });
        self.mauern.iter().map(|(n, b)| (*n, [*b as u64, (*b >> 64) as u64])).collect::<Vec<_>>().ablegen(&mut o);
        self.auflage.ablegen(&mut o);
        self.stuecke.ablegen(&mut o);
        self.stille.ablegen(&mut o);
        self.kraters.ablegen(&mut o);
        self.offen.iter().copied().collect::<Vec<_>>().ablegen(&mut o);
        // (a building whose forces are being worked out begins again)
        let mut s = self.schlange.clone();
        if let Some(super::Arbeit::Gruenden(h, _) | super::Arbeit::Kraft(h, _)) = &self.rechnung {
            s.insert(*h, self.takt);
        }
        s.into_iter().collect::<Vec<_>>().ablegen(&mut o);
        self.rutscht.iter().map(|(k, i)| (*k as u32, *i as u32)).collect::<Vec<_>>().ablegen(&mut o);
        self.brennt.iter().map(|(h, f)| (*h, (f.je, f.stufe, f.herd))).collect::<Vec<_>>().ablegen(&mut o);
        self.faellig.iter().copied().collect::<Vec<_>>().ablegen(&mut o);
        self.herde.iter().map(|(h, n)| (*h, *n)).collect::<Vec<_>>().ablegen(&mut o);
        self.bruecken.iter().map(|(n, w)| (*n, *w)).collect::<Vec<_>>().ablegen(&mut o);
        self.rampen.iter().map(|((i, k), h)| (*i as u32, *k as u32, *h)).collect::<Vec<_>>().ablegen(&mut o);
        let s = summe(&o);
        s.ablegen(&mut o);
        o
    }

    pub fn holen(d: &[u8], kennung: u64) -> Option<Zerstoerung> {
        let (d, s) = d.split_at_checked(d.len().checked_sub(8)?)?;
        if u64::holen(&mut Quelle::neu(s))? != summe(d) {
            return None;
        }
        let q = &mut Quelle::neu(d);
        if <(u64, u64)>::holen(q)? != (ZEICHEN, kennung) {
            return None;
        }
        let ((lauf, takt), (nr, staub_nr), (rest, gefallen)) = <((u32, u64), (u32, u32), (u64, u64))>::holen(q)?;
        let mut z = Zerstoerung { lauf, takt, nr, staub_nr, rest: f64::from_bits(rest), gefallen: f64::from_bits(gefallen), ..Default::default() };
        for _ in 0..usize::holen(q)? {
            let n = Ablage::holen(q)?;
            let s = Schaden::holen(q)?;
            if s.klasse >= Klasse::DachWeg {
                Arc::make_mut(&mut z.reste).hoch.insert(n, s.hoch);
            }
            if s.klasse > Klasse::Heil {
                z.geformt.insert(n);
            }
            z.haeuser.insert(n, s);
            z.frisch.push(n);
        }
        z.mauern = <Vec<((u16, u32, u32), [u64; 2])>>::holen(q)?.into_iter().map(|(n, b)| (n, b[0] as u128 | (b[1] as u128) << 64)).collect();
        z.auflage = Ablage::holen(q)?;
        z.stuecke = Ablage::holen(q)?;
        z.stille = Ablage::holen(q)?;
        z.kraters = Ablage::holen(q)?;
        z.offen = <Vec<Sprengung>>::holen(q)?.into();
        z.schlange = <Vec<_>>::holen(q)?.into_iter().collect();
        z.rutscht = <Vec<(u32, u32)>>::holen(q)?.into_iter().map(|(k, i)| (k as i32, i as i32)).collect();
        z.brennt = <Vec<((u16, u32), (u32, u8, u32))>>::holen(q)?.into_iter().map(|(h, (je, stufe, herd))| (h, feuer::Feuer { je, stufe, herd })).collect();
        z.faellig = <Vec<_>>::holen(q)?.into_iter().collect();
        z.herde = <Vec<_>>::holen(q)?.into_iter().collect();
        z.bruecken = <Vec<((u32, u32), f32)>>::holen(q)?.into_iter().collect();
        z.rampen = <Vec<(u32, u32, i16)>>::holen(q)?.into_iter().map(|(i, k, h)| ((i as i32, k as i32), h)).collect();
        z.mauern_lauf = z.lauf;
        z.sammeln();
        Some(z)
    }
}

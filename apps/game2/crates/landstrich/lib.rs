// landstrich -- a whole region from a seed (docs/GAME2.md "Landstrich"): 100 km from west to east, 60 km from north to south, with
// hills and a mountain range that running water shaped, rivers, lakes, cities with towns and villages around them, roads and
// motorways, fields, meadows and woods.  At its west and its east end the ground is even: there the barracks with their airfield lie.
//
// The idea of a map from a seed comes from another game.  The relief is worn down by running water (form.rs: stream power,
// Braun & Willett 2013) on a field of its own shape.  Everything is integer hashes and plain f32: every machine makes the same land.
//
//   entwurf   from the seed to a ground plan (sixteen kinds of land, mixed); landschaft: the plan's building stones, what each makes of the ground
//   stroeme   the plan's rivers: their way over the land, their level, their bends (flusslauf); canals
//   form      the relief: the rivers pinned, uplift, erosion, slopes that creep; ice, dunes, sinks, flood plains, terraces; the two airfields' plains
//   baeche    the streams traced from the relief; walls that hold lakes back
//   wasser    all water: bands (rivers, arms, streams, ditches), lakes and the sea (seen, umriss), beds, banks, dykes, how it runs
//   gelaende  what the land is like for those who build on it: soil, wetness, rock, woods, peaks, passes, views, names (namen)
//   relief    the bare land as a picture
//   orte      where cities, towns, villages, hamlets lie, their names
//   terrassen the ground of the places at a river: so high over it that boats go under their bridges
//   arten     which kind each city and town is
//   halden    hills of spoil beside mines
//   siedlung  what stands in each: streets, quarters, plots, houses, works, stations, the barracks of the towns
//   gitter    motorways, main roads, side roads, railways: who is joined with whom, by which way over the relief; trassen: that as lines
//   gradiente how a way climbs: the line in height that costs least
//   netz      the lines with their heights, banks, bridges, tunnels; anschluss: slip roads
//   wege      all roads and streets as one net: edges, junctions, their surfaces
//   sperren   where roads leave the region: closed
//   flur      what covers the land: woods, heath, bog; the fields between the ways (flurnetz: the open land in pieces, flurteilen: a piece in blocks,
//             feldbau: how a block is worked), lichtungen: the clearings; pruefen_flur measures them
//   querungen what crosses what, measured: room under bridges, rails where none belong, level crossings
//   kai       the level ground behind the walls along the water in places
//   boote     what lies along those walls and beside the jetties
//   karte     the map as a picture
//   baeume    where every tree stands, what lies on the ground of a wood
//   kirchenbau  how a church is built: its style, its windows, doors, buttresses, spires; ruinen: what still stands of a broken building; rohbau: how far one is that is being built; vorbau: gates' arches, porticos, arcades
//   aufbau    a building taken apart into sheets of tiles, its rooms: for whoever goes in, for what hits it
//   abfragen  what the game's solid ground asks: trunks, road surfaces, bridges, crowns
//   ablage    a land as bytes and back
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod abfragen;
pub mod abgestellt;
pub mod ablage;
pub mod anschluss;
pub mod arten;
pub mod aufbau;
pub mod ausgleich;
pub mod baeche;
pub mod bahn;
pub mod baeume;
pub mod boote;
pub mod bruecken;
pub mod entwurf;
pub mod fachwerk;
pub mod flur;
pub mod feldbau;
pub mod flurdinge;
mod flurnetz;
mod flurteilen;
pub mod lichtungen;
pub mod flusslauf;
pub mod form;
pub mod gelaende;
pub mod geo;
pub mod gitter;
pub mod gradiente;
pub mod halden;
pub mod kai;
pub mod karte;
pub mod kirchenbau;
pub mod ladehof;
pub mod landschaft;
pub mod masten;
pub mod math;
pub mod namen;
pub mod netz;
pub mod noise;
pub mod orte;
pub mod pruefen;
pub mod pruefen_bauten;
pub mod pruefen_flur;
pub mod querungen;
pub mod relief;
pub mod rng;
pub mod rohbau;
pub mod ruinen;
pub mod seen;
pub mod siedlung;
pub mod sperren;
pub mod stroeme;
pub mod terrassen;
pub mod trassen;
pub mod typen;
pub mod umriss;
mod viadukte;
pub mod vorbau;
pub mod wasser;
pub mod wege;
pub mod weiher;
pub mod wildnis;

use alloc::boxed::Box;
use alloc::vec::Vec;
use form::Feld;

/// the region (m): the west airfield's map has its middle at (0, 0), the east one's at (OST, 0); -z is north
pub const X0: f32 = -8000.0;
pub const X1: f32 = 96_000.0;
pub const Z0: f32 = -30_000.0;
pub const Z1: f32 = 30_000.0;
pub const OST: f32 = 88_000.0;
/// what men made lies between these lines (x): behind the two main barracks there is only green land, where aircraft turn; it ends 4 km behind them
pub const WELT: [f32; 2] = [-1900.0, 89_900.0];
/// the red lines (x): between them and the barracks lie each side's bases and no town
pub const ROT: [f32; 2] = [5500.0, 82_500.0];
/// the front at the beginning (x)
pub const MITTE: f32 = 44_000.0;
/// land shaped around it, so that its edge is nothing special
pub const RAND: f32 = 3000.0;
/// the airfields' ground: even up to here from their middle, the region's own from there on
pub const EBEN: [f32; 2] = [3600.0, 7600.0];
pub const EBEN_Y: f32 = 12.0;

/// an index of what lies where: squares of KORB m, each with the numbers of what touches it
pub const KORB: f32 = 250.0;

#[derive(Clone, Debug, Default)]
pub struct Verzeichnis {
    pub nx: usize,
    pub nz: usize,
    je: f32,
    ab: Vec<u32>,
    was: Vec<u32>,
}

impl Verzeichnis {
    /// `kaesten`: for thing n its box [x0, z0, x1, z1]
    pub fn neu(kaesten: &[[f32; 4]]) -> Verzeichnis {
        Verzeichnis::mit(KORB, kaesten)
    }

    /// with squares of `je` m
    pub fn mit(je: f32, kaesten: &[[f32; 4]]) -> Verzeichnis {
        let nx = ((X1 - X0 + 2.0 * RAND) / je) as usize + 1;
        let nz = ((Z1 - Z0 + 2.0 * RAND) / je) as usize + 1;
        let i = |v: f32, o: f32, n: usize| noise::floor_i((v - o + RAND) / je).clamp(0, n as i32 - 1) as usize;
        let mut zahl = alloc::vec![0u32; nx * nz + 1];
        let alle = |f: &mut dyn FnMut(usize, u32)| {
            for (n, k) in kaesten.iter().enumerate() {
                for b in i(k[1], Z0, nz)..=i(k[3], Z0, nz) {
                    for a in i(k[0], X0, nx)..=i(k[2], X0, nx) {
                        f(b * nx + a, n as u32);
                    }
                }
            }
        };
        alle(&mut |k, _| zahl[k] += 1);
        let mut sum = 0;
        for z in &mut zahl {
            let n = *z;
            *z = sum;
            sum += n;
        }
        let ab = zahl.clone();
        let mut was = alloc::vec![0u32; sum as usize];
        alle(&mut |k, n| {
            was[zahl[k] as usize] = n;
            zahl[k] += 1;
        });
        Verzeichnis { nx, nz, je, ab, was }
    }

    /// what touches the square (x, z) lies in
    #[inline]
    pub fn an(&self, x: f32, z: f32) -> &[u32] {
        if self.nx == 0 {
            return &[];
        }
        let a = noise::floor_i((x - X0 + RAND) / self.je).clamp(0, self.nx as i32 - 1) as usize;
        let b = noise::floor_i((z - Z0 + RAND) / self.je).clamp(0, self.nz as i32 - 1) as usize;
        let k = b * self.nx + a;
        &self.was[self.ab[k] as usize..self.ab[k + 1] as usize]
    }

    /// everything in a box, each once
    pub fn kasten(&self, k: [f32; 4]) -> Vec<u32> {
        let mut out = Vec::new();
        if self.nx == 0 {
            return out;
        }
        let mut z = k[1];
        loop {
            let mut x = k[0];
            loop {
                out.extend_from_slice(self.an(x, z));
                if x >= k[2] {
                    break;
                }
                x = (x + self.je).min(k[2]);
            }
            if z >= k[3] {
                break;
            }
            z = (z + self.je).min(k[3]);
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

pub fn point_segment_dist_sq(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let q = lot(px, pz, ax, az, bx, bz);
    q[0]
}

/// a point against a line: [its distance squared, the share of the way from a to b, on which side (> 0: right of it)]
#[inline]
pub fn lot(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> [f32; 3] {
    let (ex, ez) = (bx - ax, bz - az);
    let l = ex * ex + ez * ez;
    let t = if l > 1e-9 { (((px - ax) * ex + (pz - az) * ez) / l).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cz) = (ax + ex * t - px, az + ez * t - pz);
    [cx * cx + cz * cz, t, ex * (pz - az) - ez * (px - ax)]
}

/// behind the barracks: nothing but green land there
pub fn jenseits(x: f32) -> bool {
    x < WELT[0] || x > WELT[1]
}

/// how deep in a side's land a place lies, as its enemy sees it (m from the line of the nearer main barracks towards the middle; < 0: behind them)
pub fn tiefe(x: f32) -> f32 {
    x.min(OST - x)
}

/// how far from the nearer airfield's middle
pub fn vom_platz(x: f32, z: f32) -> f32 {
    let d = |ox: f32| math::sqrt((x - ox) * (x - ox) + z * z);
    d(0.0).min(d(OST))
}

/// which part of the world a region looks like: its landscapes, its ways of building, its crops, its names
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Zone {
    Mitteleuropa,
    // (later: Russland, Afrika, ...)
}

/// what the caller lends the generator: a clock (µs), an ear for how far it is (0 .. 1, what it does), hands: `viele(n, f)` calls f(0) .. f(n - 1),
/// each once, in any order, maybe at the same time (the results must not depend on it)
pub struct Werk<'a> {
    pub uhr: &'a dyn Fn() -> u64,
    pub melde: &'a dyn Fn(f32, &str),
    pub viele: &'a dyn Fn(usize, &(dyn Fn(usize) + Sync)),
    /// the same for work that owns its place: runs each of them once, on many hands, and comes back when all are done
    pub kisten: &'a dyn for<'b> Fn(Vec<Box<dyn FnOnce() + Send + 'b>>),
}

impl Werk<'_> {
    /// f(0) .. f(n - 1) on many hands; what they give, in their order
    pub fn alle<T: Send>(&self, n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
        let mut out: Vec<Option<T>> = Vec::new();
        out.resize_with(n, || None);
        let je = n.div_ceil(400).max(1);
        let kisten: Vec<Box<dyn FnOnce() + Send + '_>> = out.chunks_mut(je).enumerate().map(|(t, platz)| {
            Box::new(move || {
                for (i, p) in platz.iter_mut().enumerate() {
                    *p = Some(f(t * je + i));
                }
            }) as Box<dyn FnOnce() + Send + '_>
        }).collect();
        (self.kisten)(kisten);
        out.into_iter().flatten().collect()
    }
}

/// the land before men came
pub struct Land {
    pub feld: Feld,
    pub wasser: wasser::Wasser,
    pub landschaft: gelaende::Landschaft,
}

impl Land {
    /// `rng`, `salz`: as Landstrich::neu begins them (Land::allein)
    fn neu(seed: u64, zone: Zone, rng: &mut rng::Rng, salz: u32, werk: &Werk, fertig: &mut dyn FnMut(&'static str)) -> Land {
        let melde = werk.melde;
        melde(0.0, "Grundplan");
        let plan = match zone {
            Zone::Mitteleuropa => entwurf::entwerfen(seed, rng, salz, werk),
        };
        let fluesse = stroeme::fluesse(&plan, werk);
        fertig("Flüsse");
        melde(0.02, "Gebirge und Täler");
        let mut roh = form::formen(&plan, fluesse, werk, &|v| melde(0.02 + 0.40 * v, "Gebirge und Täler"));
        fertig("Relief");
        melde(0.42, "Bäche und Seen");
        let mut wasser = wasser::Wasser::neu(&mut roh, &plan, werk);
        fertig("Wasser");
        melde(0.55, "Böden und Gipfel");
        let form::Roh { feld, aue, raster, .. } = roh;
        let landschaft = gelaende::Landschaft::neu(plan, &feld, raster, &aue, &mut wasser, seed, werk);
        fertig("Böden");
        Land { feld, wasser, landschaft }
    }

    /// only the land of a seed: the same as Landstrich::neu makes it
    pub fn allein(seed: u64, zone: Zone, werk: &Werk) -> Land {
        let mut rng = rng::Rng::new(seed ^ SAAT);
        let salz = rng.next_u64() as u32;
        Land::neu(seed, zone, &mut rng, salz, werk, &mut |_| {})
    }
}

const SAAT: u64 = 0x1A4D_57A1_C8E0_2B37;

pub struct Landstrich {
    pub seed: u64,
    pub zone: Zone,
    pub salz: u32,
    pub feld: Feld,
    pub wasser: wasser::Wasser,
    pub landschaft: gelaende::Landschaft,
    pub orte: Vec<orte::Ort>,
    pub netz: netz::Netz,
    /// the region's roads and the places' streets as one net: what lies where
    pub wege: wege::Wegenetz,
    pub fluren: flur::Fluren,
    /// the ground behind the walls along the water in places
    pub kais: kai::Kais,
    /// the houses' and streets' index: the places' boxes
    pub ortskorb: Verzeichnis,
    /// how long each part took, as the caller's clock says
    pub zeiten: Vec<(&'static str, u64)>,
}

impl Landstrich {
    /// the land with its roads and lines, its places no more than circles on it: how Landstrich::neu begins, and enough for whoever only asks who comes where
    /// (pruefen::spiel)
    pub fn rohbau(seed: u64, zone: Zone, werk: &Werk, fertig: &mut dyn FnMut(&'static str)) -> Landstrich {
        let mut rng = rng::Rng::new(seed ^ SAAT);
        let salz = rng.next_u64() as u32;
        let land = Land::neu(seed, zone, &mut rng, salz, werk, fertig);
        Landstrich::darauf(seed, zone, land, rng, salz, werk, fertig)
    }

    /// the same on a land that is there already (Land::allein of that seed)
    pub fn rohbau_auf(seed: u64, zone: Zone, land: Land, werk: &Werk, fertig: &mut dyn FnMut(&'static str)) -> Landstrich {
        let mut rng = rng::Rng::new(seed ^ SAAT);
        let salz = rng.next_u64() as u32;
        // (what the ground plan took of it)
        rng.next_u64();
        Landstrich::darauf(seed, zone, land, rng, salz, werk, fertig)
    }

    fn darauf(seed: u64, zone: Zone, land: Land, mut rng: rng::Rng, salz: u32, werk: &Werk, fertig: &mut dyn FnMut(&'static str)) -> Landstrich {
        let melde = werk.melde;
        let Land { feld, wasser, landschaft } = land;
        melde(0.62, "Städte und Dörfer");
        // (the ground with the places' terraces: laid as soon as one knows where they are)
        let (hoch, gefasst);
        let (mut orte, mut p) = orte::waehlen(&feld, &wasser, &landschaft, &mut rng, salz, werk);
        (hoch, gefasst) = terrassen::anlegen(&feld, &wasser, &orte, werk);
        (p.f, p.w) = (&hoch, &gefasst);
        p.orte_eintragen(&orte);
        fertig("Orte");
        melde(0.67, "Schienen");
        p.bahn(&orte, werk);
        fertig("Schienen");
        p.bahn_ausgleichen(&orte, werk);
        fertig("Schienen gleich");
        melde(0.69, "Autobahnen");
        p.autobahn(&orte);
        fertig("Autobahnen");
        melde(0.71, "Straßen");
        p.landstrassen(&orte, werk);
        fertig("Straßen");
        p.strassen_ausgleichen(&orte, werk);
        fertig("Straßen gleich");
        melde(0.74, "Fluren und Wälder");
        let fluren = flur::Fluren::neu(&hoch, &gefasst, &landschaft, &orte, salz, werk);
        fertig("Fluren");
        melde(0.77, "Waldwege und Hütten");
        let mut einzel = wildnis::einzelplaetze(&hoch, &gefasst, &landschaft, &fluren, &orte, salz);
        for o in &mut einzel {
            (o.x, o.z) = p.rasten((o.x, o.z));
        }
        wildnis::passstrassen(&mut p, &landschaft, &orte);
        wildnis::waldwege(&mut p, &hoch, &gefasst, &fluren, &einzel, salz, werk);
        fertig("Waldwege");
        melde(0.80, "Brücken");
        orte.extend(einzel);
        let netz = p.fertig_ausgeglichen(&mut orte, werk);
        fertig("Brücken");
        Landstrich { seed, zone, salz, feld: hoch, wasser: gefasst, landschaft, orte, netz, wege: wege::Wegenetz::default(), fluren, kais: kai::Kais::default(), ortskorb: Verzeichnis::neu(&[]), zeiten: Vec::new() }
    }

    pub fn neu(seed: u64, zone: Zone, werk: &Werk) -> Landstrich {
        let uhr = werk.uhr;
        let mut zeiten = Vec::new();
        let mut t = uhr();
        let mut fertig = |was: &'static str| {
            let j = uhr();
            zeiten.push((was, j - t));
            t = j;
        };
        let mut l = Landstrich::rohbau(seed, zone, werk, &mut fertig).ausbauen(werk, &mut fertig);
        l.zeiten = zeiten;
        l
    }

    /// which kind each town is, what its mines have heaped up, what stands in every place
    pub fn besiedeln(&mut self, werk: &Werk) {
        arten::verteilen(&mut self.orte, &self.feld, &self.wasser, self.seed);
        let halden = halden::schuetten(&mut self.feld, &self.wasser, &self.netz, &self.orte, self.salz);
        orte::planen(&mut self.orte, &halden, &self.feld, &self.wasser, &self.netz, self.seed, self.zone, werk);
    }

    /// from the net to the last house and field
    pub fn ausbauen(self, werk: &Werk, fertig: &mut dyn FnMut(&'static str)) -> Landstrich {
        let melde = werk.melde;
        let mut l = self;
        melde(0.84, "Häuser");
        l.besiedeln(werk);
        let hoefe = ladehof::planen(&l.netz, &l.feld, &l.orte);
        l.orte.extend(hoefe);
        let zu = sperren::planen(&l.netz, &l.orte);
        l.orte.extend(zu);
        weiher::anlegen(&mut l.wasser, &mut l.orte, &l.feld, l.salz);
        let anschluesse = wege::bauen::landwege(&mut l.netz, &mut l.orte, &l.feld, &l.wasser, l.salz);
        let mut orte = core::mem::take(&mut l.orte);
        siedlung::bahnstreifen::hofgleise_vor_strassen(&l, &mut orte);
        wege::fusswege::zu_ende(&mut orte, &l.wasser, werk);
        ruinen::merken(&mut orte);
        l.orte = orte;
        l.ortskorb = Verzeichnis::neu(&l.orte.iter().map(|o| o.kasten()).collect::<Vec<_>>());
        flur::hofwiesen(&mut l.orte, &l.fluren);
        fertig("Häuser");
        melde(0.92, "Felder und Wälder");
        l.fluren.bestellen(&l.feld, &l.wasser, &l.landschaft, &l.orte, &l.netz, werk);
        fertig("Felder");
        melde(0.97, "Kreuzungen");
        l.wege = wege::Wegenetz::neu(&l, &anschluesse, werk);
        let mehr = l.wege.uebergaenge(&l);
        let mut w = core::mem::take(&mut l.wege);
        w.bahn_verzeichnen(&l, werk);
        l.wege = w;
        // (a truss beside the rails would stand in the way of a street that crosses there as high as they are)
        for b in l.netz.bruecken.iter_mut().filter(|b| b.klasse == typen::Klasse::Bahn && matches!(b.art, typen::Brueckenart::Fachwerk | typen::Brueckenart::Stahlbogen)) {
            let lang = b.lang();
            let quer = (0..=(lang / 2.0) as i32).any(|i| {
                let (p, y, _) = b.an(2.0 * i as f32);
                l.wege.korb.an(p.0, p.1).iter().any(|&n| {
                    let (k, q) = l.wege.stuecke[n as usize];
                    let k = &l.wege.kanten[k as usize];
                    let (a, c) = (k.punkte[q as usize - 1], k.punkte[q as usize]);
                    let t = lot(p.0 - k.um.0, p.1 - k.um.1, a.0, a.1, c.0, c.1);
                    let h = k.hoehe(k.s[q as usize - 1] + (k.s[q as usize] - k.s[q as usize - 1]) * t[1]);
                    t[0] < (b.halb + k.breit()) * (b.halb + k.breit()) && (h.is_nan() || (h - y).abs() < 3.0)
                })
            });
            if quer {
                b.art = typen::Brueckenart::Balken;
            }
        }
        l.netz.uebergaenge.extend(mehr);
        let hofgleise = bruecken::hofgleise(&l);
        l.netz.bruecken.extend(hofgleise);
        let stege = wege::bauen::stege_bis_ans_land(&l);
        let mut wege = core::mem::take(&mut l.wege);
        for (n, ende, stueck) in stege {
            wege.steg_weiter(n, ende, &stueck);
        }
        bruecken::koepfe_ans_land(&mut l.netz.bruecken, &mut wege, &l.wasser);
        l.wege = wege;
        bruecken::pfeiler_ans_ufer(&mut l.netz.bruecken, &l.wasser);
        bruecken::pfeiler_ans_ufer(&mut l.wege.bruecken, &l.wasser);
        bruecken::frei_fuer_boote(&mut l);
        // (nor a pier on a street below its bridge)
        let wege = core::mem::take(&mut l.wege);
        let (feld, wasser, salz) = (&l.feld, &l.wasser, l.salz);
        let boden = |p: typen::P| wasser.bett(p.0, p.1, form::genau(feld, p.0, p.1, salz));
        l.netz.pfeiler_frei(&|p, y| wege.an(p.0, p.1).is_some_and(|s| if s.y.is_nan() { boden(p) } else { s.y } < y - 2.5));
        l.wege = wege;
        wege::raeumen::raeumen(&mut l, werk);
        wege::kurven::freimachen(&mut l, werk);
        wege::huelle::freimachen(&mut l, werk);
        weiher::senken(&mut l);
        masten::setzen(&mut l);
        for o in &mut l.orte {
            if siedlung::reihe::ohne_lose(&mut o.bestand) {
                o.neu_verzeichnen();
            }
            if siedlung::reihe::hoefe_lichten(o) {
                o.neu_verzeichnen();
            }
        }
        // (the boards at a place's ends have its name on them: wege::schilder)
        for o in &mut l.orte {
            o.bestand.dinge.retain(|d| d.art != typen::Dingart::Ortsschild);
        }
        sperren::aufstellen(&mut l);
        l.kais = kai::Kais::neu(&l);
        baeume::orte_raeumen(&mut l, werk);
        fachwerk::ordnen(&mut l);
        rohbau::einruesten(&mut l);
        fertig("Kreuzungen");
        boote::anlegen(&mut l, werk);
        abgestellt::abstellen(&mut l, werk);
        for o in &mut l.orte {
            siedlung::technik::raeumen(&mut o.bestand);
            siedlung::parken::raeumen(&mut o.bestand);
        }
        siedlung::orte_pruefen::nachziehen(&mut l, werk);
        abgestellt::von_wegen(&mut l, werk);
        fertig("Fahrzeuge");
        melde(1.0, "fertig");
        l
    }

    /// the ground without beds and banks: what fields and woods lie on as one sees them from afar
    pub fn offen(&self, x: f32, z: f32) -> f32 {
        form::genau(&self.feld, x, z, self.salz)
    }

    /// the ground without what men did to it
    pub fn roh(&self, x: f32, z: f32) -> f32 {
        self.wasser.bett(x, z, form::genau(&self.feld, x, z, self.salz))
    }

    /// the ground: with its river beds and the roads' banks, level under the streets, nowhere above a road
    pub fn hoehe(&self, x: f32, z: f32) -> f32 {
        let natur = self.wasser.bett(x, z, form::genau(&self.feld, x, z, self.salz));
        let h = self.mit_strassen(x, z, natur).min(self.wege.deckel(x, z));
        if h < natur + 0.02 { h } else { h.min(self.am_wasser(x, z, natur)) }
    }

    /// so high a bank may stand there that men heaped up: nothing of it in the water (a bridge goes over it from bank to bank), steeply up behind its edge.  A
    /// way without a bridge has its own bank through a brook, a pipe goes through that; a quay is a wall
    fn am_wasser(&self, x: f32, z: f32, natur: f32) -> f32 {
        let fluss = self.wasser.fluss(x, z);
        let d = fluss.map_or(f32::MAX, |f| f[0]).min(self.wasser.see(x, z).map_or(f32::MAX, |s| s.0));
        // (a water that has a bridge over it has none of a road's bank in it, wherever two ways meet; beside it that comes down as steeply as an abutment)
        if d < 1.6 && fluss.is_none_or(|f| f[2] > bruecken::ROHR) && !(d > -0.2 && self.kais.hoehe(x, z, natur) > natur + 0.01) {
            return if d < 0.0 { natur } else if self.netz.auf_damm(x, z, 1.2) || self.wege.auf_damm(x, z, 1.2) { natur + 0.25 + 4.0 * d } else { natur + 0.25 + 1.1 * d };
        }
        if d > 6.0 || self.netz.auf_damm(x, z, 1.2) || self.wege.auf_damm(x, z, 1.2) || d > -0.2 && self.kais.hoehe(x, z, natur) > natur + 0.01 {
            return f32::MAX;
        }
        if d < 0.0 { natur } else { natur + 0.25 + 1.1 * d }
    }

    fn mit_strassen(&self, x: f32, z: f32, natur: f32) -> f32 {
        let h = self.kais.hoehe(x, z, natur);
        let h = self.netz.damm(x, z, h, &|| self.wasser.fluss(x, z).filter(|f| f[2] < 6.0).map_or(f32::MAX, |f| f[0]));
        let s = self.wege.sohle(x, z, h);
        if h >= s {
            return s;
        }
        // (a street beside a railway does not fill its cutting, nor does the ground at a place's end come up through the region's road that leads down
        // from it)
        let k = self.netz.neben_gleis(x, z);
        if k < 3.6 {
            return s + (h - s) * (1.0 - noise::smooth(0.6, 3.6, k));
        }
        let auf = s > h + 0.03 && self.wege.an(x, z).is_some_and(|q| q.kante != wege::KEINER && !q.y.is_nan() && self.wege.kanten[q.kante as usize].ort == wege::KEINER);
        if auf { h } else { s }
    }

    /// the height something that flies would touch a thing at: crowns, roofs, the ground, the water
    pub fn hindernis(&self, x: f32, z: f32) -> f32 {
        let h = self.hoehe(x, z);
        let h = self.wasser.spiegel(x, z).map_or(h, |y| y.max(h));
        // (nothing stands on a road)
        if self.netz.nah(x, z, 0.0) < 4.0 {
            return h;
        }
        match self.fluren.decke(x, z) {
            d if d.wald() => h + self.kronen(x, z),
            _ => h + self.dach(x, z),
        }
    }

    /// how high the roof over a place is (0: none)
    pub fn dach(&self, x: f32, z: f32) -> f32 {
        let mut hoch = 0.0f32;
        for &n in self.ortskorb.an(x, z) {
            let o = &self.orte[n as usize];
            for &h in o.haeuser_bei(x, z) {
                for t in o.bestand.teile(&o.bestand.haeuser[h as usize]) {
                    let (u, v) = t.innen(x - o.x, z - o.z);
                    let (a, b) = (2.0 * u / t.breit, 2.0 * v / t.tief);
                    if if t.hat(typen::merkmal::RUND) { a * a + b * b < 1.0 } else { a.abs() < 1.0 && b.abs() < 1.0 } {
                        hoch = hoch.max(t.first());
                    }
                }
            }
        }
        hoch
    }
}

/// how high the wood round the airfields stands (the game's flugplatz.rs KRONEN); elsewhere Landstrich::kronen says it
pub const KRONEN: f32 = 14.0;

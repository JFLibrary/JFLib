// t_fluss -- (Munster, water) game2 --test fluss: the river, the test ditch, what water does to a body, without a window
//
//   auftrieb   a box floats as deep as its weight says and comes to rest there, one that is too heavy lies on the ground, a load on one
//              end presses that end down, a flooded one sinks; the current takes a floating one along as fast as it flows; all of it
//              computed twice is the same to the last bit
//   boden      the fights' ground, the heliport and the barracks are what they were; the river from edge to edge without a gap, as wide
//              and as deep as planned; the ford, the deep place, the ramps; the crossings' gaps measured on the finished ground; the paved
//              place level, its places dry and apart from each other
//   angaben    how deep each vehicle wades; a hull that does not swim always sinks
//   furt       a battle tank and a wheeled carrier drive through the ford and stay dry, a light car floods in it
//   versinken  a battle tank down the ramp into the river: its motor drowns after a few metres, it goes no farther, it lies under water;
//              the player comes up beside it and swims; the vehicle is lost for the fight, R makes it whole
//   spieler    he wades slower the deeper it is, swims across the river, the current takes him along, he walks out on the other bank
//   kampf      crews on both banks: none drives into the water
//   geschosse  a shot splashes at the surface, a shell with a fuse bursts there and digs nothing; on land beside it both do what they did;
//              a smoke grenade goes out in the water; a parachutist comes down swimming
//   lasten     what falls off into the river: a drum floats, a crate goes down after a while, both drift with the current
//   absturz    a helicopter whose motor fails over the river and a jet that dives into it: they go down in it, nothing burns under water
//   bruecken   each bridge layer at each crossing of the test ditch: its bridge lies where it is long enough and nowhere else, and a battle
//              tank drives over it to the other bank (--art NAME: that one alone)
//   bruecke    the bridge that always stands: a tank drives over it dry and no crew takes the river under it for water ahead, beside it
//              every crew does; the player walks over it
//   wege       none of the ways the computer's crews know goes through water, looked at every half metre
//   weit       the river beyond the map: where the map's own ground ends it goes on in its bed, on to the haze; low banks, nothing to touch
//              over it, clear of villages and lakes

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart};
use game2_core::fluss::{self, Uebergang};
use game2_core::munster::{self, Gelaende};
use game2_core::panzer::Panzer;
use game2_core::spiel::{Eingabe, Modus, Spiel};
use game2_core::wasser::{self, Gewaesser, Kasten, Nass, Rumpf};
use physics::math::{sqrt, Mat3};
use physics::{BodyId, Iso, MassProps, RigidBody, Shape, Simulation, Vec3};

use crate::Ctx;

const DT: f64 = game2_core::spiel::DT;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let teil = crate::nur_teil();
    let mut lauf = |n: &str, f: &mut dyn FnMut(&mut Ctx) -> Result<(), String>| {
        if teil.as_deref().is_none_or(|t| t == n) {
            if let Err(e) = f(c) {
                c.check(false, || format!("{n}: {e}"));
            }
        }
    };
    lauf("auftrieb", &mut auftrieb);
    lauf("boden", &mut |c| boden(c, &g));
    lauf("angaben", &mut angaben);
    lauf("furt", &mut |c| furt(c, &g));
    lauf("versinken", &mut |c| versinken(c, &g));
    lauf("spieler", &mut |c| spieler(c, &g));
    lauf("kampf", &mut |c| kampf(c, &g));
    lauf("absturz", &mut |c| absturz(c, &g));
    lauf("geschosse", &mut |c| geschosse(c, &g));
    lauf("lasten", &mut |c| lasten(c, &g));
    lauf("bruecken", &mut |c| bruecken(c, &g));
    lauf("bruecke", &mut |c| bruecke(c, &g));
    lauf("wege", &mut |c| wege(c, &g));
    lauf("weit", &mut |c| weit(c, &g));
}

// ---- vehicles and the player on the training area

const OST: f64 = -0.5 * core::f64::consts::PI;
const NICHTS: Eingabe = crate::t_jet::NICHTS;

/// the training area with these kinds alone (their place, their yaw), settled
pub(crate) fn spiel(g: &Arc<Gelaende>, wer: &[(Art, f64, f64, f64)]) -> Result<Spiel, String> {
    let orte = game2_core::orte::Orte::eingebaut()?;
    let mut s = Spiel::munster(&orte, Arc::new(game2_core::inhalt::Inhalt::eingebaut()?), g.clone())?;
    for &(a, x, z, gier) in wer {
        let o = (Vec3::new(x, g.hoehe(x, z) + 0.05, z), gier);
        s.panzer_dazu(a, o, o);
    }
    lauf(&mut s, 90, &NICHTS);
    Ok(s)
}

fn lauf(s: &mut Spiel, n: u32, e: &Eingabe) {
    for _ in 0..n {
        s.tick(e);
    }
}

pub(crate) fn panzer(s: &Spiel, k: usize) -> &Panzer {
    s.gefecht.as_ref().and_then(|g| g.panzer.get(k)).unwrap_or_else(|| unreachable!())
}

fn wo(s: &Spiel, k: usize) -> Vec3 {
    panzer(s, k).lage(&s.sim).pos
}

/// the player drives the first vehicle to the east for so many seconds, not faster than `tempo` -> how deep it stood at most, how full it got
fn nach_osten(s: &mut Spiel, sekunden: f64, tempo: f64, bis: f64) -> (f64, f64) {
    let (mut tief, mut voll) = (0.0f64, 0.0f64);
    for _ in 0..(sekunden / DT) as usize {
        let l = panzer(s, 0).lage(&s.sim);
        let v = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        // (straight on, whatever the ground does to it)
        let seite = (4.0 * -v.z).clamp(-1.0, 1.0);
        let schnell = panzer(s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if schnell < tempo { 1.0 } else { 0.0 }, seite, ..NICHTS });
        let w = &panzer(s, 0).wasser;
        (tief, voll) = (tief.max(w.tiefe), voll.max(w.rumpf.voll));
        if l.pos.x > bis {
            break;
        }
    }
    (tief, voll)
}

fn furt(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for (art, durch) in [(Art::Leopard, true), (Art::Boxer, true), (Art::Hmmwv, false)] {
        let mut s = spiel(g, &[(art, fluss::FURT[0] - 40.0, fluss::FURT[1], OST)])?;
        s.benutzen("panzer:0");
        lauf(&mut s, 30, &NICHTS);
        let (tief, voll) = nach_osten(&mut s, 45.0, 3.0, fluss::FURT[0] + 34.0);
        let x = wo(&s, 0).x;
        c.note(&format!("{}: durch die Furt bis x = {x:.0}, {tief:.2} m tief, {:.0} % vollgelaufen", art.name(), 100.0 * voll));
        c.check(tief > 0.7 && tief < 1.15, || format!("{}: in der Furt steht das Wasser {tief:.2} m hoch", art.name()));
        if durch {
            c.check(x > fluss::FURT[0] + 33.0 && voll == 0.0, || format!("{}: kommt nicht trocken durch die Furt (x = {x:.0}, {voll:.2} voll)", art.name()));
        } else {
            c.check(x < fluss::FURT[0] + 20.0 && panzer(&s, 0).wasser.abgesoffen, || format!("{}: fährt durch die Furt, obwohl sie ihm zu tief ist (x = {x:.0}, {voll:.2} voll)", art.name()));
        }
    }
    Ok(())
}

fn versinken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (o, _) = fluss::RAMPEN[2];
    let mut s = spiel(g, &[(Art::Leopard, o[0] - 14.0, o[1], OST), (Art::Leopard, -100.0, 200.0, 0.0)])?;
    s.benutzen("panzer:0");
    lauf(&mut s, 30, &NICHTS);
    let start = g.hoehe(o[0] - 14.0, o[1]);
    let (mut ab, mut raus) = (None, None);
    for t in 0..60 * 60 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        let p = panzer(&s, 0);
        if ab.is_none() && p.wasser.abgesoffen {
            ab = Some((t, wo(&s, 0)));
        }
        if raus.is_none() && s.modus != Modus::ImPanzer {
            raus = Some(t);
        }
    }
    let ort = wo(&s, 0);
    let (Some((t, dort)), Some(raus)) = (ab, raus) else { return Err(format!("er säuft nicht ab: x = {:.0}, {:.2} m tief", ort.x, panzer(&s, 0).wasser.tiefe)) };
    let ein = g.spiegel(ort.x, ort.z).unwrap_or(0.0) - ort.y;
    c.note(&format!("Leopard: abgesoffen nach {:.1} s, {:.0} m vor der Rampe, ausgestiegen nach {:.1} s, er liegt {ein:.1} m tief, {:.0} m weiter", t as f64 * DT, dort.x - o[0], raus as f64 * DT, ort.x - dort.x));
    c.check(ort.x - dort.x < 14.0 && ort.x < fluss::TIEF[0], || format!("er rollt abgesoffen noch {:.0} m am Grund weiter", ort.x - dort.x));
    c.check(ein > 1.8 && start - ort.y > 3.0 && panzer(&s, 0).wasser.rumpf.voll >= 1.0, || format!("er liegt nur {ein:.1} m tief ({:.2} voll)", panzer(&s, 0).wasser.rumpf.voll));
    c.check(!panzer(&s, 0).zerstoert() && panzer(&s, 0).wasser.verloren(), || String::from("er ist ein Wrack oder zählt nicht als verloren"));
    // ---- the player: on the water, not in the vehicle, not on the ground of the river
    c.check(s.modus == Modus::ZuFuss && s.figur.position.y + 1.62 > fluss::SPIEGEL, || format!("der Spieler ist nicht über Wasser: {:?}, Füße bei {:.2}", s.modus, s.figur.position.y));
    // ---- it cannot be used where it lies; R puts it back whole
    s.benutzen("panzer:0");
    s.tick(&NICHTS);
    c.check(s.modus == Modus::ZuFuss, || String::from("man steigt unter Wasser wieder ein"));
    s.tick(&Eingabe { zuruecksetzen: true, ..NICHTS });
    lauf(&mut s, 30, &NICHTS);
    let w = &panzer(&s, 0).wasser;
    c.check(wo(&s, 0).x < o[0] && w.rumpf.voll == 0.0 && !w.abgesoffen, || format!("nach R: x = {:.0}, {:.2} voll", wo(&s, 0).x, w.rumpf.voll));
    Ok(())
}

fn spieler(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let mut s = spiel(g, &[])?;
    let (o, _) = fluss::RAMPEN[1];
    s.figur = physics::CharacterState::new(Vec3::new(o[0] + 4.0, g.hoehe(o[0] + 4.0, o[1]) + 0.02, o[1]));
    s.kamera.yaw = OST;
    s.gier = OST;
    let vor = Eingabe { vor: 1.0, ..NICHTS };
    let (mut trocken, mut brust, mut schwamm, mut tief) = (0.0f64, f64::MAX, 0, f64::MAX);
    let mut drueben = None;
    for t in 0..60 * 170 {
        s.tick(&vor);
        let (p, v) = (s.figur.position, s.figur.velocity);
        let tempo = sqrt(v.x * v.x + v.z * v.z);
        let w = s.schwimmer;
        if t > 60 && w.tiefe <= 0.0 && drueben.is_none() && p.x < o[0] + 20.0 {
            trocken = trocken.max(tempo);
        }
        if !w.an && w.tiefe > 1.05 && p.x < 940.0 {
            brust = brust.min(tempo);
        }
        if w.an {
            schwamm += 1;
            // (after the first second: who steps in goes under a little)
            if schwamm > 60 {
                tief = tief.min(p.y + 1.62 - fluss::SPIEGEL);
            }
        }
        if schwamm > 0 && !w.an && w.tiefe < 0.3 {
            drueben = Some((t, p));
            break;
        }
    }
    let Some((t, p)) = drueben else { return Err(format!("er kommt nicht hinüber: {:?}, schwimmt {:?}", s.figur.position, s.schwimmer)) };
    c.note(&format!("Spieler: trocken {trocken:.2} m/s, bis zur Brust {brust:.2} m/s, {:.0} s geschwommen, nach {:.0} s drüben, {:.0} m abgetrieben", f64::from(schwamm) * DT, t as f64 * DT, p.z - o[1]));
    c.check(trocken > 1.3 && brust < 0.75 * trocken && brust > 0.4, || format!("im Wasser geht er {brust:.2}, trocken {trocken:.2} m/s"));
    c.check(tief > 0.05, || format!("sein Kopf ist {tief:.2} m unter Wasser"));
    c.check(p.x > 960.0 && p.z - o[1] > 8.0 && p.z - o[1] < 60.0, || format!("er kommt bei x = {:.0} heraus, {:.0} m abgetrieben", p.x, p.z - o[1]));
    // ---- he can stand and walk there as before
    lauf(&mut s, 240, &vor);
    c.check(!s.schwimmer.an && s.figur.position.x > p.x + 2.5, || String::from("am anderen Ufer geht er nicht weiter"));
    Ok(())
}

fn kampf(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // (four on each bank, their enemies in sight over the water)
    let mut wer = Vec::new();
    for k in 0..4 {
        let (p, _) = fluss::uferplatz(3 * k + 2);
        wer.push(([Art::Leopard, Art::Puma, Art::Boxer, Art::Jeep][k], p.x, p.z, OST));
        wer.push(([Art::T90M, Art::T64Bv, Art::Bmp3, Art::Tiger][k], 1030.0, 520.0 + 60.0 * k as f64, -OST));
    }
    let mut s = spiel(g, &wer)?;
    s.figur.position = Vec3::new(0.0, g.hoehe(0.0, 600.0), 600.0);
    if let Some(g) = s.gefecht.as_mut() {
        for (k, p) in g.panzer.iter_mut().enumerate() {
            // (their guns cold: it is about where they drive)
            p.seite = (k % 2) as u8;
            p.waffen.iter_mut().for_each(|w| w.vorrat = 0);
            p.nebel = 0;
        }
        g.an = true;
    }
    let mut weg = Vec::new();
    let anfang: Vec<Vec3> = (0..8).map(|k| wo(&s, k)).collect();
    let mut tief = [0.0f64; 8];
    for _ in 0..60 * 90 {
        s.tick(&NICHTS);
        for (k, t) in tief.iter_mut().enumerate() {
            *t = t.max(panzer(&s, k).wasser.tiefe);
        }
    }
    for (k, a) in anfang.iter().enumerate() {
        let p = panzer(&s, k);
        weg.push((wo(&s, k) - *a).length());
        // (one shot to pieces at the water's edge fills up there: that is not its crew's doing)
        c.check((p.zerstoert() || !p.wasser.abgesoffen) && tief[k] < p.bau.wasser.watet + 0.05, || format!("{} von Seite {} fährt ins Wasser: {:.2} m tief", p.bau.art.name(), k % 2, tief[k]));
    }
    c.note(&format!("Gefecht über den Fluss: gefahren {} m, am tiefsten {} m", weg.iter().map(|w| format!("{w:.0}")).collect::<Vec<_>>().join(", "), tief.iter().map(|w| format!("{w:.1}")).collect::<Vec<_>>().join(", ")));
    c.check(weg.iter().filter(|w| **w > 15.0).count() >= 3, || String::from("sie fahren gar nicht"));
    Ok(())
}

/// one in the air over the river, its motors dead, so fast
fn jet_im_fluss(g: &Arc<Gelaende>, art: Art, v: Vec3) -> Result<Spiel, String> {
    let mut s = spiel(g, &[])?;
    s.figur.position = Vec3::new(850.0, fluss::UFER_Y + 0.05, 520.0);
    let oben = (Vec3::new(948.0, fluss::SPIEGEL + 45.0, 600.0), core::f64::consts::PI);
    s.panzer_dazu(art, oben, oben);
    let koerper = panzer(&s, 0).koerper;
    s.sim.set_velocity(koerper, v, Vec3::ZERO);
    if let Some(p) = s.gefecht.as_mut().and_then(|g| g.panzer.get_mut(0)) {
        if let Some(f) = p.flug.as_mut() {
            f.in_der_luft();
            if let Some(j) = f.jet.as_mut() {
                j.boden = false;
            }
        }
        p.schaden.teile.fill(0.0);
    }
    Ok(s)
}

fn absturz(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    for (art, v) in [(Art::Mi24, Vec3::new(0.0, 0.0, 4.0)), (Art::Eurofighter, Vec3::new(0.0, -60.0, 90.0))] {
        let mut s = jet_im_fluss(g, art, v)?;
        lauf(&mut s, 60 * 45, &NICHTS);
        let (p, l) = (panzer(&s, 0), wo(&s, 0));
        let ein = fluss::SPIEGEL - l.y;
        c.note(&format!("{}: liegt {ein:.1} m unter dem Spiegel bei ({:.0}, {:.0}), {:.0} % voll, Wrack {}", art.name(), l.x, l.z, 100.0 * p.wasser.rumpf.voll, p.zerstoert()));
        c.check(ein > 1.5 && p.wasser.rumpf.voll >= 1.0 && (p.zerstoert() || p.wasser.verloren()), || format!("{} geht im Fluss nicht unter: {ein:.1} m tief", art.name()));
        c.check(p.schaden.brennt == 0.0, || format!("{} brennt unter Wasser", art.name()));
        // ---- a fire down there goes out at once, one on the bank burns on
        s.panzer_dazu(Art::Leopard, (Vec3::new(830.0, fluss::UFER_Y + 0.05, 610.0), OST), (Vec3::new(830.0, fluss::UFER_Y + 0.05, 610.0), OST));
        for p in s.gefecht.iter_mut().flat_map(|g| g.panzer.iter_mut()) {
            p.schaden.brennt = 0.5;
        }
        lauf(&mut s, 5, &NICHTS);
        let (unten, oben) = (panzer(&s, 0).schaden.brennt, panzer(&s, 1).schaden.brennt);
        c.check(unten == 0.0 && oben > 0.5, || format!("ein Feuer: unter Wasser {unten:.2} s, am Ufer {oben:.2} s alt"));
    }
    Ok(())
}

// ---- a basin

/// water everywhere, its level at 0, the ground so deep under it, a current
struct Becken {
    tief: f64,
    fluss: [f64; 2],
}

impl Gewaesser for Becken {
    fn spiegel(&self, _: f64, _: f64) -> Option<f64> {
        Some(0.0)
    }
    fn stroemung(&self, _: f64, _: f64) -> [f64; 2] {
        self.fluss
    }
    fn grund(&self, _: f64, _: f64) -> f64 {
        -self.tief
    }
}

struct Lauf {
    sim: Simulation,
    id: BodyId,
    rumpf: Rumpf,
    becken: Becken,
}

impl Lauf {
    /// a box of `halb` and `masse` kg let go with its middle at the level; its weight lies `schwer` from its middle
    fn neu(halb: Vec3, masse: f64, schwer: Vec3, becken: Becken) -> Result<Lauf, String> {
        let mut sim = Simulation::new();
        game2_core::welt::kiste(&mut sim, Vec3::new(-400.0, -becken.tief - 1.0, -400.0), Vec3::new(400.0, -becken.tief, 400.0));
        let k = masse / 3.0;
        let m = MassProps::new(masse, schwer, Mat3::diagonal(Vec3::new(k * (halb.y * halb.y + halb.z * halb.z), k * (halb.x * halb.x + halb.z * halb.z), k * (halb.x * halb.x + halb.y * halb.y))));
        let id = sim.add(RigidBody::dynamic(Shape::cuboid(halb), Iso::at(Vec3::ZERO)).with_mass(m)).map_err(|e| format!("{e:?}"))?;
        Ok(Lauf { sim, id, rumpf: Rumpf::neu(Vec::from([Kasten { mitte: Vec3::ZERO, halb, dicht: 1.0 }])).aus_stahl(masse), becken })
    }

    fn sekunden(&mut self, s: f64) -> Option<Nass> {
        let mut n = None;
        for _ in 0..(s / DT) as usize {
            n = wasser::wirken(&mut self.sim, self.id, Vec3::ZERO, &self.rumpf, &self.becken, DT);
            self.sim.step(DT);
        }
        n
    }

    fn iso(&self) -> Iso {
        self.sim.iso(self.id).unwrap_or(Iso::at(Vec3::ZERO))
    }

    fn v(&self) -> Vec3 {
        self.sim.velocity(self.id).map_or(Vec3::ZERO, |v| v.0)
    }
}

fn auftrieb(c: &mut Ctx) -> Result<(), String> {
    let tief = |t: f64| Becken { tief: t, fluss: [0.0; 2] };
    // ---- a pontoon of 6 x 1.2 x 10 m: 36 t press it 0.6 m deep, 18 t half as deep
    for (masse, soll) in [(36000.0, 0.6), (18000.0, 0.3), (60000.0, 1.0)] {
        let mut l = Lauf::neu(Vec3::new(3.0, 0.6, 5.0), masse, Vec3::ZERO, tief(4.0))?;
        let n = l.sekunden(25.0).ok_or("sie berührt kein Wasser")?;
        let ist = 0.6 - l.iso().pos.y;
        c.check((ist - soll).abs() < 0.015, || format!("{masse} kg tauchen {ist:.3} m tief ein, {soll} erwartet"));
        c.check((n.verdraengt / masse - 1.0).abs() < 0.02, || format!("{masse} kg verdrängen {:.0} kg", n.verdraengt));
        c.check(l.v().length() < 0.01 && l.iso().rot.rotate(Vec3::Y).y > 0.9999, || format!("sie kommt nicht zur Ruhe: {:?}", l.v()));
    }
    // ---- too heavy: it lies on the ground, let go of from the level it gets there slower than through the air
    let mut l = Lauf::neu(Vec3::new(1.5, 0.6, 3.0), 40000.0, Vec3::ZERO, tief(4.0))?;
    l.sekunden(12.0);
    c.check((l.iso().pos.y + 3.4).abs() < 0.03, || format!("der schwere Kasten liegt bei {:.2}", l.iso().pos.y));
    // ---- a load on one end: that end goes down, the other comes up
    let mut l = Lauf::neu(Vec3::new(3.0, 0.6, 5.0), 24000.0, Vec3::new(0.0, 0.0, 0.8), tief(4.0))?;
    l.sekunden(30.0);
    let (a, b) = (l.iso().transform_point(Vec3::new(0.0, 0.0, 5.0)).y, l.iso().transform_point(Vec3::new(0.0, 0.0, -5.0)).y);
    // (0.8 m of 24 t against 1/12 of 10³ m⁴ x 6 m of water's plane: 0.040 rad)
    let soll = 24000.0 * 0.8 / (1000.0 * 6.0 * 1000.0 / 12.0);
    c.check(((b - a) / 10.0 - soll).abs() < 0.15 * soll, || format!("die Last am Ende neigt sie um {:.4}, {soll:.4} erwartet", (b - a) / 10.0));
    // ---- flooded it goes under; pumped out again it comes up
    let mut l = Lauf::neu(Vec3::new(3.0, 0.6, 5.0), 24000.0, Vec3::ZERO, tief(5.0))?;
    l.sekunden(6.0);
    let vorher = l.iso().pos.y;
    let raum = l.rumpf.raum();
    l.rumpf.laeuft_voll(0.9 * raum);
    l.sekunden(20.0);
    c.check(vorher > 0.1 && (l.iso().pos.y + 4.4).abs() < 0.05, || format!("vollgelaufen liegt sie bei {:.2} (vorher {vorher:.2})", l.iso().pos.y));
    l.rumpf.laeuft_voll(-raum);
    l.sekunden(30.0);
    c.check((l.iso().pos.y - vorher).abs() < 0.02, || format!("ausgepumpt schwimmt sie bei {:.2}, vorher {vorher:.2}", l.iso().pos.y));
    // ---- the current: it is taken along as fast as the water goes, not faster; it does not drive upstream
    let mut l = Lauf::neu(Vec3::new(1.5, 0.5, 3.0), 5000.0, Vec3::ZERO, Becken { tief: 4.0, fluss: [0.0, 1.0] })?;
    l.sekunden(8.0);
    let frueh = l.v().z;
    l.sekunden(50.0);
    c.check(frueh > 0.3 && frueh < 1.0 && (l.v().z - 1.0).abs() < 0.05, || format!("die Strömung treibt sie nach 8 s mit {frueh:.2}, nach 58 s mit {:.2} m/s", l.v().z));
    // ---- from high up into the water: it never comes out faster than it went in, it comes to rest
    let mut l = Lauf::neu(Vec3::new(1.0, 0.4, 1.0), 400.0, Vec3::ZERO, tief(8.0))?;
    l.sim.set_velocity(l.id, Vec3::new(0.0, -60.0, 0.0), Vec3::ZERO);
    let mut hoch = f64::NEG_INFINITY;
    for _ in 0..600 {
        l.sekunden(DT * 1.5);
        hoch = hoch.max(l.v().y);
    }
    c.check(hoch < 6.0 && l.iso().pos.y.abs() < 0.5, || format!("der leichte Kasten schießt mit {hoch:.1} m/s heraus, liegt bei {:.2}", l.iso().pos.y));
    // ---- twice the same
    let bits = || -> Result<[u64; 6], String> {
        let mut l = Lauf::neu(Vec3::new(1.4, 0.5, 3.1), 6100.0, Vec3::new(0.2, 0.0, 0.3), Becken { tief: 3.0, fluss: [0.35, 0.8] })?;
        l.sim.set_velocity(l.id, Vec3::new(3.0, -2.0, 1.0), Vec3::new(0.2, 0.4, 0.1));
        l.sekunden(20.0);
        let (p, v) = (l.iso().pos, l.v());
        Ok([p.x, p.y, p.z, v.x, v.y, v.z].map(f64::to_bits))
    };
    let (a, b) = (bits()?, bits()?);
    c.check(a == b, || format!("zweimal gerechnet ist es nicht dasselbe: {a:?} {b:?}"));
    Ok(())
}

fn boden(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    // ---- the fights' ground, the heliport, the barracks: not a millimetre
    let mut anders = 0;
    for (x0, z0, x1, z1) in [(-1270.0, -1270.0, 650.0, 1270.0), (650.0, -1270.0, 680.0, 640.0)] {
        let mut z: f64 = z0;
        while z <= z1 {
            let mut x: f64 = x0;
            while x <= x1 {
                if fluss::hoehe(x, z, 7.25) != 7.25 || fluss::nass(x, z) || fluss::platte(x, z) || fluss::wald(x, z) != 1.0 {
                    anders += 1;
                }
                x += 7.0;
            }
            z += 7.0;
        }
    }
    c.check(anders == 0, || format!("der Fluss ändert {anders} Stellen auf dem Gefechtsfeld oder am Hubschrauberplatz"));
    // ---- the river from the north edge to the south edge: wet in its middle, dry beside it, the widths as planned
    let mut trocken = Vec::new();
    let mut breiten = Vec::new();
    let mut tiefste: f64 = 0.0;
    for w in fluss::FLUSS.windows(2).filter(|w| w[0][1].abs() < 1270.0) {
        let [x, z, breit] = w[0];
        let l = sqrt((w[1][0] - x) * (w[1][0] - x) + (w[1][1] - z) * (w[1][1] - z));
        let quer = [(w[1][1] - z) / l, -(w[1][0] - x) / l];
        let t = g.wasser(x, z);
        tiefste = tiefste.max(t);
        if t < 0.7 {
            trocken.push(z);
        }
        // (from its middle to both sides until it is dry)
        let bis = |s: f64| (0..200).map(|k| 0.5 * k as f64).find(|d| g.wasser(x + s * d * quer[0], z + s * d * quer[1]) <= 0.0).unwrap_or(100.0);
        let ist = bis(1.0) + bis(-1.0);
        breiten.push((z, breit, ist));
    }
    c.check(trocken.is_empty(), || format!("der Fluss ist unterbrochen bei z = {trocken:?}"));
    // (where the ditch comes in and at the ramps it is wider)
    let falsch: Vec<_> = breiten.iter().filter(|(z, soll, ist)| (ist - soll).abs() > 8.0 && (z - 950.0).abs() > 50.0).collect();
    c.check(falsch.is_empty(), || format!("der Fluss ist woanders breiter oder schmaler als geplant (z, geplant, gemessen): {falsch:?}"));
    let im = |a: f64, b: f64| {
        let q: Vec<f64> = breiten.iter().filter(|q| q.0 > a && q.0 < b).map(|q| q.2).collect();
        (q.iter().copied().fold(f64::MAX, f64::min), q.iter().copied().fold(0.0, f64::max))
    };
    let (wald, platz, sued) = (im(-1270.0, -100.0), im(500.0, 730.0), im(1050.0, 1270.0));
    c.note(&format!("Breite im Wald {:.0} bis {:.0} m, am Uferplatz {:.0} bis {:.0} m, im Süden {:.0} bis {:.0} m, in der Mitte bis {tiefste:.1} m tief", wald.0, wald.1, platz.0, platz.1, sued.0, sued.1));
    // ---- the ford: over the whole river along its line a tank gets through, beside it it does not
    let furt = |z: f64| (0..160).map(|k| g.wasser(fluss::FURT[0] - 40.0 + 0.5 * k as f64, z)).fold(0.0, f64::max);
    for dz in [-6.0, -3.0, 0.0, 3.0, 6.0] {
        let t = furt(fluss::FURT[1] + dz);
        c.check(t > 0.7 && t < fluss::FURT_TIEFE + 0.03, || format!("die Furt ist {dz} m neben ihrer Mitte {t:.2} m tief"));
    }
    c.check(furt(fluss::FURT[1] - 30.0) > 1.9 && furt(fluss::FURT[1] + 30.0) > 1.9, || String::from("neben der Furt ist es nicht tiefer"));
    c.check(g.wasser(fluss::TIEF[0], fluss::TIEF[1]) > fluss::TIEF_TIEFE - 0.3, || format!("die tiefe Stelle ist {:.2} m tief", g.wasser(fluss::TIEF[0], fluss::TIEF[1])));
    // ---- the ramps: from the dry into the water, nowhere steeper than they are built
    for (n, (o, hin)) in fluss::RAMPEN.iter().enumerate() {
        let h = |l: f64| g.hoehe(o[0] + hin * l, o[1]);
        let steil = (0..28).map(|k| (h(k as f64) - h(k as f64 + 1.0)).abs()).fold(0.0, f64::max);
        let nass = g.wasser(o[0] + hin * (fluss::RAMPE_L - 1.0), o[1]);
        c.check((h(0.0) - fluss::UFER_Y).abs() < 0.05 && steil < fluss::RAMPE_FALL + 0.02 && nass > 1.5, || format!("Rampe {n}: oben {:.2}, steilste Stelle {steil:.2}, unten {nass:.2} m Wasser", h(0.0)));
    }
    // ---- the crossings: the gap measured on the finished ground, the floor, the level places before it
    for u in &fluss::UEBERGAENGE {
        let ist = luecke(g, u, 0.0);
        let rand = [-6.0, 6.0].map(|s| luecke(g, u, s));
        c.check((ist - u.weite).abs() < 0.12 && rand.iter().all(|r| (r - u.weite).abs() < 0.12), || format!("der Übergang mit {} m misst {ist:.2} m, am Rand {rand:?}", u.weite));
        let [x, z] = u.ort(0.0, 0.0);
        c.check((g.wasser(x, z) - fluss::SOHLE).abs() < 0.3, || format!("unter dem Übergang mit {} m stehen {:.2} m Wasser", u.weite, g.wasser(x, z)));
        for s in [-1.0, 1.0] {
            for l in [1.0, 10.0, 20.0] {
                let [x, z] = u.ort(s * (0.5 * u.weite + l), 0.0);
                c.check((g.hoehe(x, z) - fluss::UFER_Y).abs() < 0.03, || format!("vor dem Übergang mit {} m ist es {l} m vom Rand {:.2} hoch", u.weite, g.hoehe(x, z)));
            }
        }
    }
    // ---- the paved place: level and dry, the places on it far enough from each other
    let plaetze: Vec<Vec3> = (0..2 * fluss::UFER_REIHE).map(|k| fluss::uferplatz(k).0).collect();
    for (k, p) in plaetze.iter().enumerate() {
        let eben = [(-7.0, 0.0), (7.0, 0.0), (0.0, -3.0), (0.0, 3.0)].iter().map(|(a, b)| (g.hoehe(p.x + a, p.z + b) - fluss::UFER_Y).abs()).fold(0.0, f64::max);
        c.check(eben < 0.02 && g.beton_da(p.x, p.z) && g.wasser(p.x, p.z) <= 0.0, || format!("Platz {k} am Ufer ({:.0}, {:.0}) liegt nicht eben: {eben:.2}", p.x, p.z));
        c.check(!g.baeume.iter().any(|b| (b.ort.x - p.x).abs() < 9.0 && (b.ort.z - p.z).abs() < 6.0), || format!("auf Platz {k} am Ufer steht ein Baum"));
        c.check(plaetze[..k].iter().all(|q| (q.x - p.x).abs() > 16.0 || (q.z - p.z).abs() > 9.0), || format!("Platz {k} am Ufer liegt auf einem anderen"));
    }
    // ---- no tree in the water; no crew's way through it
    let nass = g.baeume.iter().filter(|b| g.wasser(b.ort.x, b.ort.z) > 0.0).count();
    c.check(nass == 0, || format!("{nass} Bäume stehen im Wasser"));
    let (knoten, _) = munster::wege(g, 40.0);
    let nass = knoten.iter().filter(|k| g.wasser(k[0], k[1]) > 0.0).count();
    c.check(nass == 0, || format!("{nass} Wegpunkte der Mannschaften liegen im Wasser"));
    // ---- the current: to the south, about 1 m/s where it is narrow, slower where it is wide, none at the edge and in the pool
    let mitte = |z: f64| fluss::FLUSS.iter().min_by(|a, b| (a[1] - z).abs().total_cmp(&(b[1] - z).abs())).map_or([0.0; 2], |p| [p[0], p[1]]);
    let v = |p: [f64; 2]| g.stroemung(p[0], p[1]);
    let (schmal, breit) = (v(mitte(-900.0)), v(mitte(640.0)));
    c.check(schmal[1] > 0.8 && schmal[1] < 1.3 && breit[1] > 0.2 && breit[1] < 0.5, || format!("die Strömung: {schmal:?} im Schmalen, {breit:?} im Breiten"));
    c.check(v([munster::FURT[0], munster::FURT[1]]) == [0.0; 2] && v([0.0, 0.0]) == [0.0; 2], || String::from("im Becken oder an Land strömt es"));
    // ---- the pool's level is what it was
    c.check(g.spiegel(munster::FURT[0], munster::FURT[1]) == Some(munster::wasserspiegel()) && g.spiegel(0.0, 0.0).is_none(), || String::from("der Spiegel des Beckens stimmt nicht"));
    Ok(())
}

/// how wide the gap of a crossing is a metre and a half under its edges, `seite` metres beside its middle
fn luecke(g: &Gelaende, u: &Uebergang, seite: f64) -> f64 {
    let bis = |s: f64| {
        (0..6000).map(|k| 0.01 * k as f64).find(|l| {
            let [x, z] = u.ort(s * l, seite);
            g.hoehe(x, z) > fluss::UFER_Y - 0.05
        })
    };
    bis(1.0).unwrap_or(99.0) + bis(-1.0).unwrap_or(99.0)
}

fn angaben(c: &mut Ctx) -> Result<(), String> {
    let mut zeilen = Vec::new();
    for art in Art::ALLE {
        let b: Bauart = Bauart::lesen(art)?;
        let r = wasser::rumpf(&b.wasser, b.mitte, b.halb, b.w.masse);
        c.check((0.3..=12.0).contains(&b.wasser.watet), || format!("{}: watet {} m tief", art.datei(), b.wasser.watet));
        // (a bay of a floating bridge floats on its pontoons: test group schwimmbruecke)
        if b.antriebslos() {
            continue;
        }
        if b.wasser.schwimmt() {
            c.check(r.traegt() > 1.1 * b.w.masse, || format!("{}: der Rumpf trägt {:.0} kg, es wiegt {:.0}", art.datei(), r.traegt(), b.w.masse));
        } else {
            c.check(r.traegt() < 0.9 * b.w.masse, || format!("{}: es schwimmt, obwohl es nicht soll ({:.0} von {:.0} kg)", art.datei(), r.traegt(), b.w.masse));
        }
        let mut voll = r;
        voll.voll = 1.0;
        c.check(voll.traegt() < 0.5 * b.w.masse, || format!("{}: vollgelaufen trägt es noch {:.0} von {:.0} kg", art.datei(), voll.traegt(), b.w.masse));
        zeilen.push((b.wasser.watet, art.datei()));
    }
    let bei = |t: f64| zeilen.iter().filter(|z| (z.0 - t).abs() < 1e-9).count();
    c.note(&format!("Wattiefe: {} Fahrzeuge 1,2 m, {} 1,0 m, {} 0,8 m, {} 0,6 m", bei(1.2), bei(1.0), bei(0.8), bei(0.6)));
    Ok(())
}

fn geschosse(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::gefecht::{Geschoss, Was};
    let mut s = spiel(g, &[(Art::Leopard, 830.0, 610.0, OST)])?;
    let waffen: Vec<_> = game2_core::bauart::Bauart::alle()?.iter().flat_map(|b| b.w.waffen.to_vec()).collect();
    let voll = *waffen.iter().find(|w| w.spreng == 0.0 && w.kaliber > 80.0).ok_or("keine Vollgranate")?;
    let spreng = *waffen.iter().find(|w| w.ladung >= munster::LADUNG_MIN && w.kaliber > 80.0 && w.flug == game2_core::waffen::Flug::Geschoss).ok_or("keine Sprenggranate")?;
    // (beside it: the meadow south of the paved place)
    for (w, x, z, nass) in [(voll, 948.0, 640.0, true), (spreng, 948.0, 640.0, true), (voll, 850.0, 755.0, false), (spreng, 850.0, 755.0, false)] {
        let vorher = s.gefecht.as_ref().map_or(0, |g| g.vorfaelle.last().map_or(0, |v| v.nr));
        let tief = g.hoehe(x, z);
        if let Some(g) = s.gefecht.as_mut() {
            g.geschosse.push(Geschoss { nr: 9000 + vorher, waffe: w, von: 0, ort: Vec3::new(x - 60.0, 26.0, z), v: Vec3::new(300.0, -90.0, 0.0), weit: 900.0, durchschlag: 500.0, prall: 0, ziel: None, koeder: None, leucht: true });
        }
        lauf(&mut s, 60, &NICHTS);
        let da: Vec<_> = s.gefecht.as_ref().map(|g| g.vorfaelle.iter().filter(|v| v.nr > vorher).copied().collect()).unwrap_or_default();
        let soll = if w.spreng > 0.0 { Was::Sprengung } else if nass { Was::Wasser } else { Was::Einschlag };
        let Some(v) = da.iter().find(|v| v.was == soll) else {
            c.check(false, || format!("Kaliber {} bei x = {x}: kein {soll:?}, sondern {:?}", w.kaliber, da.iter().map(|v| v.was).collect::<Vec<_>>()));
            continue;
        };
        let oben = if nass { fluss::SPIEGEL } else { g.hoehe(v.ort.x, v.ort.z) };
        c.check(da.len() == 1 && (v.ort.y - oben).abs() < 0.3, || format!("{soll:?} bei {:.2} m statt {oben:.2} m, {} Vorfälle", v.ort.y, da.len()));
        let loch = s.karte.as_ref().map_or(0.0, |k| g.hoehe(v.ort.x, v.ort.z) - k.hoehe(v.ort.x, v.ort.z));
        c.check((loch > 0.1) == (w.spreng > 0.0 && !nass), || format!("{soll:?} bei x = {:.0}: ein Loch von {loch:.2} m (Grund {tief:.1})", v.ort.x));
    }
    // ---- smoke from a hand: on the bank a cloud, in the river none
    for (x, wolken) in [(862.0, true), (948.0, false)] {
        if let Some(g) = s.gefecht.as_mut() {
            let k = game2_core::wurf::WUERFE.iter().position(|w| w.raucht).ok_or("keine Nebelhandgranate")?;
            g.werfen(k as u8, Vec3::new(x, 9.5, 560.0), Vec3::new(0.0, 1.0, 0.0));
        }
        lauf(&mut s, 60 * 12, &NICHTS);
        let da = s.gefecht.as_ref().is_some_and(|g| g.nebel.iter().any(|w| (w.ort.x - x).abs() < 25.0));
        c.check(da == wolken, || format!("Nebelhandgranate bei x = {x}: Wolke {da}"));
    }
    Ok(())
}

fn lasten(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::ladung::SORTEN;
    let mut s = spiel(g, &[(Art::Leopard, 830.0, 610.0, OST)])?;
    let n = s.gefecht.as_ref().map_or(0, |g| g.ladung.stuecke.len());
    for (k, _) in SORTEN.iter().enumerate() {
        if let Some(g) = s.gefecht.as_mut() {
            g.ladung.dazu(&mut s.sim, k, Vec3::new(948.0, fluss::SPIEGEL + 1.0, 540.0 + 12.0 * k as f64), 0.3);
        }
    }
    let ort = |s: &Spiel, k: usize| s.gefecht.as_ref().and_then(|g| g.ladung.stuecke.get(n + k)).and_then(|x| s.sim.iso(x.koerper)).map_or(Vec3::ZERO, |i| i.pos);
    lauf(&mut s, 60 * 8, &NICHTS);
    let frueh: Vec<Vec3> = (0..SORTEN.len()).map(|k| ort(&s, k)).collect();
    lauf(&mut s, 60 * 80, &NICHTS);
    for (k, a) in SORTEN.iter().enumerate() {
        let (f, o) = (frueh[k], ort(&s, k));
        let dichte = a.masse / (8.0 * a.halb.x * a.halb.y * a.halb.z);
        c.note(&format!("{}: {dichte:.0} kg/m³, nach 8 s {:.1} m tief, nach 88 s {:.1} m tief, {:.0} m getrieben", a.name, fluss::SPIEGEL - f.y, fluss::SPIEGEL - o.y, o.z - f.z));
        c.check(o.y > g.hoehe(o.x, o.z) - 0.2, || format!("{} fällt durch den Grund", a.name));
        if a.rund {
            c.check(fluss::SPIEGEL - o.y < a.halb.y + 0.1 && o.z - f.z > 5.0, || format!("{} schwimmt nicht davon", a.name));
        } else if dichte < 700.0 {
            // (after eight seconds an eighth of it is full)
            c.check(fluss::SPIEGEL - f.y < a.halb.y + 0.15 && fluss::SPIEGEL - o.y > a.halb.y + 0.5, || format!("{} schwimmt erst und sinkt dann nicht", a.name));
        }
    }
    Ok(())
}

/// how much of a bridge must lie on the ground, both ends together (m)
const AUFLAGE: f64 = 1.0;

fn bruecken(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let nur = crate::arg("--art");
    let mut zahl = 0;
    for art in Art::ALLE {
        let b = Bauart::lesen(art)?;
        let Some((_, profil, an)) = &b.bruecke else { continue };
        zahl += 1;
        if nur.as_deref().is_some_and(|n| n != art.datei()) {
            continue;
        }
        let (weg, nah) = (profil[0][0], profil[profil.len() - 1][0]);
        let lang = weg - nah;
        // (where its ends come to lie, ahead of where it stands)
        let aus: Vec<f64> = b.gelenke.iter().map(|g| if g.nutzen == game2_core::bauart::Nutzen::Legen { g.bis } else { g.ruhe }).collect();
        let vorn = munster_z(&b, &aus, *an);
        let mut zeile = format!("{} ({lang:.1} m):", art.name());
        for u in &fluss::UEBERGAENGE {
            let passt = lang >= u.weite + AUFLAGE;
            // (long enough: its middle over the ditch's; too short: its near end half a metre on the edge, the best a driver can do)
            let hier = if passt { -(vorn + 0.5 * (weg + nah)) } else { -0.5 * u.weite - 0.5 - (vorn + nah) };
            let (liegt, drueben, tief) = ueber(g, art, u, hier)?;
            c.check(liegt == passt, || format!("{}: seine {lang:.1} m lange Brücke {} über {} m", art.name(), if liegt { "liegt" } else { "liegt nicht" }, u.weite));
            if liegt {
                c.check(drueben && tief < 0.05, || format!("{}: ein Leopard kommt über seine Brücke bei {} m {}, {tief:.2} m tief im Wasser", art.name(), u.weite, if drueben { "hinüber" } else { "nicht hinüber" }));
            }
            zeile += &format!(" {} m {}{}", u.weite, if liegt { "liegt" } else { "zu kurz" }, if drueben { ", Leopard drüben;" } else { ";" });
        }
        c.note(&zeile);
    }
    c.check(zahl >= 6, || format!("nur {zahl} Brückenleger"));
    Ok(())
}

/// how far ahead of a bridge layer its bridge's middle comes to lie (the pictures)
pub fn bruecke_vorn(b: &Bauart) -> Option<f64> {
    let (_, profil, an) = b.bruecke.as_ref()?;
    let aus: Vec<f64> = b.gelenke.iter().map(|g| if g.nutzen == game2_core::bauart::Nutzen::Legen { g.bis } else { g.ruhe }).collect();
    Some(munster_z(b, &aus, *an) + 0.5 * (profil[0][0] + profil[profil.len() - 1][0]))
}

/// how far ahead of a vehicle's middle its bridge's own middle lies once all its joints are out
fn munster_z(b: &Bauart, aus: &[f64], an: usize) -> f64 {
    game2_core::panzer::gelenk_iso(b, &Iso::IDENTITY, 0.0, 0.0, aus, an).pos.z
}

/// a bridge layer `hier` metres along the way over a crossing lays its bridge; then a Leopard drives over it -> it lies, the tank reached the
/// other bank, how deep it stood in the water at most
fn ueber(g: &Arc<Gelaende>, art: Art, u: &Uebergang, hier: f64) -> Result<(bool, bool, f64), String> {
    use game2_core::panzer::Legen;
    // (forwards is along +x or +z)
    let gier = if u.quer { OST } else { core::f64::consts::PI };
    // (the tank waits on the level place beyond the ditch: 24 m behind the layer it stood in the wood, came to rest on top of a tree and
    // fell off it on its tracks or on its roof)
    let ([x, z], [lx, lz]) = (u.ort(hier, 0.0), u.ort(0.5 * u.weite + 16.0, 0.0));
    let mut s = spiel(g, &[(art, x, z, gier), (Art::Leopard, lx, lz, gier)])?;
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &NICHTS);
    s.tick(&Eingabe { kuppeln: true, ..NICHTS });
    for _ in 0..60 * 120 {
        s.tick(&NICHTS);
        if panzer(&s, 0).legen == Legen::Nichts {
            break;
        }
    }
    if s.gefecht.as_ref().is_none_or(|g| g.bruecken.is_empty()) {
        return Ok((false, false, 0.0));
    }
    // ---- the layer makes room, the tank drives
    let k = panzer(&s, 0).koerper;
    let l = s.sim.iso(k).ok_or("Körper")?;
    s.sim.set_iso(k, Iso::new(l.pos + Vec3::new(0.0, 0.0, 40.0) * if u.quer { 1.0 } else { 0.0 } + Vec3::new(40.0, 0.0, 0.0) * if u.quer { 0.0 } else { 1.0 }, l.rot));
    let k = panzer(&s, 1).koerper;
    let l = s.sim.iso(k).ok_or("Körper")?;
    s.sim.set_iso(k, Iso::new(Vec3::new(x, l.pos.y - g.hoehe(lx, lz) + g.hoehe(x, z) + 0.05, z), l.rot));
    s.aussteigen();
    lauf(&mut s, 60, &NICHTS);
    let steht = panzer(&s, 1).lage(&s.sim);
    if steht.rot.rotate(Vec3::Y).y < 0.98 {
        return Err(format!("der Leopard steht vor der Brücke nicht auf seinen Ketten: {steht:?}"));
    }
    s.benutzen("panzer:1");
    let mut tief = 0.0f64;
    let laengs = |o: Vec3| if u.quer { (o.x - u.x, o.z - u.z) } else { (o.z - u.z, u.x - o.x) };
    for _ in 0..60 * 60 {
        let l = panzer(&s, 1).lage(&s.sim);
        let v = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        let (weit, quer) = laengs(l.pos);
        if weit > 0.5 * u.weite + 8.0 {
            return Ok((true, true, tief));
        }
        let ab = if u.quer { v.z } else { -v.x };
        let schnell = panzer(&s, 1).tempo(&s.sim);
        s.tick(&Eingabe { vor: if schnell < 3.0 { 0.7 } else { 0.0 }, seite: (-4.0 * ab - 0.4 * quer).clamp(-1.0, 1.0), ..NICHTS });
        tief = tief.max(panzer(&s, 1).wasser.tiefe);
    }
    Ok((true, false, tief))
}

/// would a crew take the water ahead of the first vehicle for too deep (they look only while a fight is on)
fn zu_tief(s: &mut Spiel) -> bool {
    let (Some(g), Some(k)) = (s.gefecht.as_mut(), s.karte.as_ref()) else { return false };
    game2_core::waten::voraus(&mut g.panzer[0], &s.sim, k);
    g.panzer[0].wasser.zu_tief[0]
}

fn bruecke(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let [bx, bz, halb] = fluss::BRUECKE;
    let mut s = spiel(g, &[(Art::Leopard, bx - halb - 14.0, bz, OST)])?;
    s.benutzen("panzer:0");
    lauf(&mut s, 20, &NICHTS);
    let (mut tief, mut gewarnt, mut unten) = (0.0f64, 0, f64::MAX);
    for _ in 0..60 * 40 {
        let l = panzer(&s, 0).lage(&s.sim);
        let v = l.rot.rotate(Vec3::new(0.0, 0.0, 1.0));
        let schnell = panzer(&s, 0).tempo(&s.sim);
        s.tick(&Eingabe { vor: if schnell < 5.0 { 0.8 } else { 0.0 }, seite: (-4.0 * v.z - 0.4 * (l.pos.z - bz)).clamp(-1.0, 1.0), ..NICHTS });
        tief = tief.max(panzer(&s, 0).wasser.tiefe);
        gewarnt += u32::from(zu_tief(&mut s));
        if (l.pos.x - bx).abs() < halb - 4.0 {
            unten = unten.min(l.pos.y);
        }
        if l.pos.x > bx + halb + 6.0 {
            break;
        }
    }
    let x = wo(&s, 0).x;
    c.check(x > bx + halb + 5.0 && tief == 0.0 && unten > fluss::BRUECKE_Y - 0.2, || format!("über die feste Brücke bis x = {x:.0}, {tief:.2} m tief, am tiefsten bei {unten:.2}"));
    c.check(gewarnt == 0, || format!("auf der festen Brücke hält eine Mannschaft das Wasser {gewarnt} Schritte lang für zu tief"));
    // ---- beside it, its nose to the river
    let mut s2 = spiel(g, &[(Art::Leopard, bx - halb + 1.0, bz + 40.0, OST)])?;
    let mut x = bx - halb - 8.0;
    while g.wasser(x, bz + 40.0) <= 0.0 && x < bx {
        x += 0.5;
    }
    let k = panzer(&s2, 0).koerper;
    let l = s2.sim.iso(k).ok_or("Körper")?;
    s2.sim.set_iso(k, Iso::new(Vec3::new(x - 1.0, g.hoehe(x - 1.0, bz + 40.0) + l.pos.y - g.hoehe(l.pos.x, l.pos.z), bz + 40.0), l.rot));
    lauf(&mut s2, 30, &NICHTS);
    c.check(zu_tief(&mut s2), || String::from("neben der Brücke hält eine Mannschaft das Wasser nicht für zu tief"));
    // ---- the player on foot
    let mut s = spiel(g, &[])?;
    s.figur = physics::CharacterState::new(Vec3::new(bx - halb - 3.0, g.hoehe(bx - halb - 3.0, bz) + 0.02, bz));
    s.kamera.yaw = OST;
    s.gier = OST;
    let mut unten = f64::MAX;
    for _ in 0..60 * 45 {
        s.tick(&Eingabe { vor: 1.0, ..NICHTS });
        if (s.figur.position.x - bx).abs() < halb - 2.0 {
            unten = unten.min(s.figur.position.y);
        }
        if s.figur.position.x > bx + halb + 2.0 {
            break;
        }
    }
    let p = s.figur.position;
    c.check(p.x > bx + halb + 1.0 && unten > fluss::BRUECKE_Y - 0.1, || format!("der Spieler kommt über die Brücke bis {p:?}, am tiefsten {unten:.2}"));
    Ok(())
}

/// the river beyond the map, as one sees it from a jet (bild_weite.rs)
fn weit(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    use game2_core::flugplatz::{hindernis, DOERFER, FLUR_AB, SEEN};
    for (n, l) in [("Norden", &fluss::NORD), ("Süden", &fluss::SUED)] {
        // ---- both rivers where the one hands over to the other, and a little before that
        for d in [40.0, 5.0] {
            let z = l[l.len() - 1][1].signum() * (FLUR_AB - d);
            let mitte = |wo: &dyn Fn(f64) -> Option<f64>| {
                let nass: Vec<f64> = (0..1200).map(|k| 800.0 + 0.4 * f64::from(k)).filter(|x| wo(*x).is_some_and(|d| d < 0.0)).collect();
                (0.5 * (nass.first().copied().unwrap_or(0.0) + nass.last().copied().unwrap_or(0.0)), nass.len())
            };
            let (a, na) = mitte(&|x| fluss::ufer(x, z, 1.0).map(|u| u.d));
            let (b, nb) = mitte(&|x| fluss::draussen(x, z).map(|u| u.d));
            c.check(na > 40 && nb > 40 && (a - b).abs() < 4.0, || format!("{n}, z = {z}: die Mitte springt von {a:.1} nach {b:.1} ({na}, {nb} Punkte)"));
        }
        // ---- on to the haze
        let (mut hoch, mut flach, mut fest, mut nah) = (f64::MIN, f64::MAX, 0, None);
        let mut weg = 0.0;
        for w in l.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let lang = sqrt(dx * dx + dz * dz);
            weg += lang;
            if w[0][1].abs() < FLUR_AB {
                continue;
            }
            let q = [dz / lang, -dx / lang];
            hoch = hoch.max(munster::hoehe_fern(w[0][0], w[0][1]));
            for s in [-1.0, 1.0] {
                let r = 0.5 * w[0][2] + 12.0;
                let (x, z) = (w[0][0] + s * r * q[0], w[0][1] + s * r * q[1]);
                let y = munster::hoehe_fern(x, z);
                flach = flach.min(y);
                hoch = hoch.max(y - 3.5);
                fest += u32::from(hindernis(None, x, z, y) != y);
            }
            for d in SEEN.iter().chain(&DOERFER) {
                let e = sqrt((d[0] - w[0][0]) * (d[0] - w[0][0]) + (d[1] - w[0][1]) * (d[1] - w[0][1])) - d[2];
                if e < 250.0 {
                    nah = Some((d[0], d[1], e));
                }
            }
        }
        c.check(hoch < fluss::SPIEGEL - 1.0 && flach > fluss::SPIEGEL + 0.3, || format!("{n}: das Bett bis {hoch:.1} m, die Ufer ab {flach:.1} m, der Spiegel {:.1} m", fluss::SPIEGEL));
        c.check(fest == 0 && nah.is_none(), || format!("{n}: {fest} Stellen am Ufer mit etwas darauf, zu nah {nah:?}"));
        c.check(weg > 15_000.0 && l[l.len() - 1][1].abs() > 16_000.0, || format!("{n}: nur {weg:.0} m weit"));
    }
    // ---- the map itself has none of it
    let innen = (0..400).map(|k| (640.0 + 1.6 * f64::from(k), -1280.0 + 6.4 * f64::from(k))).all(|(x, z)| fluss::tal(x, z, 3.25) == 3.25);
    c.check(innen && g.wasser(1135.0, -1270.0) > 1.0, || "das Tal draußen ändert das Gelände".into());
    Ok(())
}

fn wege(c: &mut Ctx, g: &Arc<Gelaende>) -> Result<(), String> {
    let (knoten, kanten) = munster::wege(g, 40.0);
    let (mut nass, mut wo, mut am) = (0, None, 0);
    for &(a, b) in &kanten {
        let (p, q) = (knoten[a], knoten[b]);
        if p[0].max(q[0]) < 640.0 {
            continue;
        }
        am += 1;
        let l = sqrt((q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]));
        let n = (2.0 * l) as usize;
        if (0..=n).any(|k| g.wasser(p[0] + (q[0] - p[0]) * k as f64 / n as f64, p[1] + (q[1] - p[1]) * k as f64 / n as f64) > 0.0) {
            nass += 1;
            wo = Some((p, q));
        }
    }
    c.check(nass == 0 && am > 20, || format!("{nass} von {am} Wegen im Osten gehen durchs Wasser, zum Beispiel {wo:?}"));
    c.note(&format!("{} Wegpunkte, {} Wege, {am} im Osten", knoten.len(), kanten.len()));
    // ---- the drawn ways and roads: in the water only at the ford, over it only at the dam and the bridge
    let mut nass = None;
    for w in fluss::WEGE.iter().chain(&fluss::STRASSEN).flat_map(|w| w.windows(2)) {
        for k in 0..=100 {
            let t = f64::from(k) / 100.0;
            let (x, z) = (w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t);
            let nah = |o: [f64; 2], r: f64| (x - o[0]).abs() < r && (z - o[1]).abs() < 4.0;
            if g.wasser(x, z) > 0.0 && !nah(fluss::FURT, 24.0) && !nah(fluss::DAMM, 14.0) {
                nass = Some((x, z, g.wasser(x, z)));
            }
        }
    }
    c.check(nass.is_none(), || format!("ein Weg geht durchs Wasser: {nass:?}"));
    Ok(())
}

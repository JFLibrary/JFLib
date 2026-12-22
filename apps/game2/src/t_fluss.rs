// t_fluss -- (Munster, water) game2 --test fluss: the river, the test ditch, what water does to a body, without a window
//
//   auftrieb   a box floats as deep as its weight says and comes to rest there, one that is too heavy lies on the ground, a load on one
//              end presses that end down, a flooded one sinks; the current takes a floating one along as fast as it flows; all of it
//              computed twice is the same to the last bit
//   boden      the fights' ground, the heliport and the barracks are what they were; the river from edge to edge without a gap, as wide
//              and as deep as planned; the ford, the deep place, the ramps; the crossings' gaps measured on the finished ground; the paved
//              place level, its places dry and apart from each other
//   angaben    how deep each vehicle wades; a hull that does not swim always sinks

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::{Art, Bauart};
use game2_core::fluss::{self, Uebergang};
use game2_core::munster::{self, Gelaende};
use game2_core::wasser::{self, Gewaesser, Kasten, Nass, Rumpf};
use physics::math::{sqrt, Mat3};
use physics::{BodyId, Iso, MassProps, RigidBody, Shape, Simulation, Vec3};

use crate::Ctx;

const DT: f64 = game2_core::spiel::DT;

pub fn run(c: &mut Ctx) {
    let g = crate::app::munster_gelaende();
    let teil = crate::arg("--teil");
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

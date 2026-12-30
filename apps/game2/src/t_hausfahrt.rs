// t_hausfahrt -- a tank and a car at houses that were shot up: along their fronts over what fell on the street, and right through them
//
//   game2 --test landstrich --teil hausfahrt    (a piece of the part `schutt`; --spur: where each is, what its hull touches; --nur N,N: these houses alone)
//
// Houses of many places, heights and kinds of wall, shot at so long that one lost its front, another its roof and floors, a third stands no higher than a man.
// Nobody may stand still for more than HALT: a tank comes through whatever is left; a car comes over rubble and, where a wall stands before it, back out.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::bauart::Art;
use game2_core::flugplatz::Land;
use game2_core::land_boden::fest;
use game2_core::munster::Gelaende;
use game2_core::spiel::{Eingabe, Spiel};
use game2_core::zerstoerung::treffer::haus_an;
use game2_core::zerstoerung::{HausNr, Klasse, Zerstoerung};
use landstrich::orte::OrtArt;
use landstrich::typen::{merkmal, Trakt};
use physics::Vec3;

use crate::t_land_boden::{boden, gier, panzer, wo};
use crate::Ctx;

const NICHTS: Eingabe = crate::t_jet::NICHTS;
/// nobody stands longer in one go (ticks)
const HALT: u32 = 180;

/// a house one drives at: which one, its wing, its middle on the ground
#[derive(Clone, Copy)]
pub struct Haus {
    pub nr: HausNr,
    pub t: Trakt,
    pub m: Vec3,
}

impl Haus {
    /// out of its front, along it
    fn achsen(&self) -> (Vec3, Vec3) {
        let vorn = Vec3::new(self.t.hin.0 as f64, 0.0, self.t.hin.1 as f64);
        (vorn, Vec3::new(-vorn.z, 0.0, vorn.x))
    }
}

/// is a strip free for what drives there: from `von` for `lang` metres that way, so far to both sides: level ground, no house (but `nr`, of the place `o`), no water, nothing that stands there
fn frei(land: Land, nr: Option<HausNr>, o: &landstrich::orte::Ort, von: Vec3, d: Vec3, lang: f64, seite: f64) -> bool {
    let l = land.0;
    let q = Vec3::new(-d.z, 0.0, d.x);
    let y = fest(land, von.x, von.z);
    let eben = (0..=lang as i32).all(|s| [-seite, 0.0, seite].iter().all(|a| {
        let p = von + d * s as f64 + q * *a;
        let (x, z) = (p.x as f32, p.z as f32);
        haus_an(land, p.x, p.z, 0.4).is_none_or(|h| Some(h) == nr) && l.kronen(x, z) == 0.0 && !l.wasser.nass(x, z, 1.0) && (fest(land, p.x, p.z) - y).abs() < 0.9
    }));
    let im_weg = |x: f32, z: f32| {
        let p = Vec3::new((o.x + x) as f64, 0.0, (o.z + z) as f64) - Vec3::new(von.x, 0.0, von.z);
        (-1.0..lang + 1.0).contains(&p.dot(d)) && p.dot(q).abs() < seite + 0.8
    };
    let b = &o.bestand;
    eben && !b.dinge.iter().any(|t| im_weg(t.x, t.z)) && !b.baeume.iter().any(|t| im_weg(t.x, t.z))
        && !b.zaeune.iter().any(|z| z.punkte.windows(2).any(|w| (0..=20).any(|k| { let f = k as f32 / 20.0; im_weg(w[0].0 + (w[1].0 - w[0].0) * f, w[0].1 + (w[1].1 - w[0].1) * f) })))
}

/// houses with a free way along the front and one through the middle: each of another place, of as many kinds as there are
fn haeuser(land: Land, zahl: usize) -> Vec<Haus> {
    let l = land.0;
    let mut v: Vec<(Haus, (OrtArt, u8, u8))> = Vec::new();
    // (first those of a kind that is not there yet, then whatever there is)
    for streng in [true, false] {
        for (n, o) in l.orte.iter().enumerate().filter(|(_, o)| matches!(o.art, OrtArt::Grossstadt | OrtArt::Stadt | OrtArt::Dorf | OrtArt::Weiler)) {
            if v.len() >= zahl {
                break;
            }
            if v.iter().any(|h| h.0.nr.0 as usize == n) {
                continue;
            }
            let b = &o.bestand;
            let neu = b.haeuser.iter().enumerate().find_map(|(k, h)| {
                let t = b.teile(h)[0];
                let art = (o.art, t.geschosse.min(4), t.fassade as u8);
                if t.geschosse < 2 || !(9.0..30.0).contains(&t.breit) || t.tief < 7.0 || t.tief > 16.0 || t.ab > 0.05 || t.hat(merkmal::RUND) || streng && v.iter().any(|q| (q.1 .1, q.1 .2) == (art.1, art.2)) {
                    return None;
                }
                let nr = (n as u16, k as u32);
                if !game2_core::zerstoerung::werk::bricht(land, nr) {
                    return None;
                }
                let m = Vec3::new((o.x + t.x) as f64, 0.0, (o.z + t.z) as f64);
                let h = Haus { nr, t, m: Vec3::new(m.x, fest(land, m.x, m.z), m.z) };
                let (vorn, quer) = h.achsen();
                let front = h.m + vorn * (0.5 * t.tief as f64 + 2.4);
                (frei(land, None, o, front - quer * 24.0, quer, 48.0, 1.8) && frei(land, Some(nr), o, h.m + vorn * (0.5 * t.tief as f64 + 17.0), -vorn, t.tief as f64 + 34.0, 2.2)).then_some((h, art))
            });
            v.extend(neu);
        }
    }
    v.into_iter().map(|h| h.0).collect()
}

/// shells of 20 kg at its front, all of them or in halves with its back; `n`: how hard it has it (every fourth until nothing of it is higher than a man, at
/// most four times as many)
fn beschiessen(land: Land, h: &Haus, n: usize) -> Zerstoerung {
    let (vorn, _) = h.achsen();
    let mut z = Zerstoerung::default();
    let zahl = [42, 84, 21, 140][n % 4];
    for k in 0..if n % 4 == 3 { 4 * zahl } else { zahl } {
        if k >= zahl && z.haus(h.nr).is_some_and(|s| s.klasse == Klasse::Stumpf) {
            break;
        }
        let hinten = n % 4 != 0 && k % 2 == 1;
        let t = Trakt { hin: if hinten { (-h.t.hin.0, -h.t.hin.1) } else { h.t.hin }, ..h.t };
        z.treffer(land, crate::t_schutt::frontschlag(&t, h.m, if n % 4 == 0 { k } else { k / 2 }), if hinten { -vorn } else { vorn }, 20.0, 0.0, 3000 + k);
        for _ in 0..40 {
            let takt = z.takt();
            z.tick(land, takt + 1);
        }
    }
    for _ in 0..600 {
        let takt = z.takt();
        z.tick(land, takt + 1);
    }
    z
}

/// what became of one that drove
struct Fahrt {
    /// how far it came past the middle, how far it wanted
    weit: f64,
    ziel: f64,
    /// ... from the middle, any way
    weg: f64,
    takte: u32,
    /// the longest stop (ticks), where
    halt: u32,
    fest_bei: Vec3,
    /// it had to go back
    heraus: bool,
    /// over the ground as it stands there, more than at rest
    hoch: f64,
    /// so long in one go it touched nothing at all, neither with a wheel nor with its hull (ticks)
    schwebt: u32,
    /// what its hull touched where it stood longest
    beruehrt: String,
}

fn fahren(s: &mut Spiel, land: Land, art: Art, h: &Haus, mitte: Vec3, d: Vec3, ziel: f64) -> Fahrt {
    let seite = Vec3::new(-d.z, 0.0, d.x);
    let mut f = Fahrt { weit: 0.0, ziel, weg: 0.0, takte: 0, halt: 0, fest_bei: Vec3::ZERO, heraus: false, hoch: 0.0, schwebt: 0, beruehrt: String::new() };
    let anfang = wo(s, 0);
    let ruhe = anfang.y - boden(s).hoehe(anfang.x, anfang.z);
    let (mut steht, mut luft) = (0u32, 0u32);
    let mut weiter = (f64::MIN, 0u32);
    for n in 0..60 * 45 {
        let p = wo(s, 0);
        let v = s.sim.velocity(panzer(s, 0).koerper).map_or(0.0, |v| v.0.length());
        let blick = panzer(s, 0).lage(&s.sim).rot.rotate(game2_core::panzer::VORN);
        let ab = (p - mitte).dot(seite);
        let schief = blick.dot(seite);
        if crate::flag("--spur") && n % 30 == 0 {
            let q = panzer(s, 0);
            let b = s.karte.as_ref().and_then(|k| k.land_boden.as_ref());
            let an = q.koerper;
            let auf: String = b.map_or(String::new(), |b| s.sim.world().body(an).map_or(String::new(), |k| b.kloetze_an(&s.sim, h.nr, &k.shape, &k.iso, Some(an)).join(" | ")));
            let hoch: Vec<String> = b.map_or(Vec::new(), |b| (-2..=4).map(|k| { let q = p + blick * (1.5 * k as f64); format!("{:.2}", b.hoehe(q.x, q.z) - h.m.y) }).collect());
            crate::out(&format!("    {:.1} s: {:.1} m, {ab:+.1} daneben, {schief:+.2} schief, Nase {:+.2}, Dach {:+.2}, {:.2} hoch, v {v:.2}, will {:.2}; Boden {}; {auf}\n", n as f64 / 60.0, (p - mitte).dot(d), blick.y, panzer(s, 0).lage(&s.sim).rot.rotate(Vec3::Y).y, p.y - h.m.y, q.fahrt, hoch.join(" ")));
        }
        if crate::flag("--spur") && steht == 60 {
            unter_ihm(s, land, h.nr);
        }
        // (a car stands at a wall it cannot break: out the way it came in)
        f.heraus |= art == Art::Jeep && steht > 60;
        // (or it slides back again and again from a heap that is too steep for it: half a tower's floors lie there)
        let hier = (p - mitte).dot(d);
        if hier > weiter.0 + 0.3 {
            weiter = (hier, n);
        }
        f.heraus |= art == Art::Jeep && n - weiter.1 > 600;
        let vor = if f.heraus { -1.0 } else { 1.0 };
        s.tick(&Eingabe { vor: if v < 4.0 { vor } else { 0.0 }, seite: if f.heraus { 0.0 } else { (-0.25 * ab - 2.0 * schief).clamp(-1.0, 1.0) }, ..NICHTS });
        steht = if v < 0.25 && n > 120 { steht + 1 } else { 0 };
        if steht > f.halt {
            (f.halt, f.fest_bei) = (steht, p);
            if steht == HALT {
                let an = panzer(s, 0).koerper;
                f.beruehrt = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).and_then(|b| s.sim.world().body(an).map(|k| b.kloetze_an(&s.sim, h.nr, &k.shape, &k.iso, Some(an)).join(" | "))).unwrap_or_default();
            }
        }
        f.hoch = f.hoch.max(p.y - boden(s).hoehe(p.x, p.z) - ruhe);
        let q = panzer(s, 0);
        let traegt = q.ketten.iter().any(|k| k.rollen.iter().any(|r| r.traegt)) || {
            let mut an = Vec::new();
            let filter = physics::Filter { exclude: Some(q.koerper), ..physics::Filter::mask(game2_core::welt::EBENE_WELT) };
            if let Some(k) = s.sim.world().body(q.koerper) {
                s.sim.world().contacts(&k.shape, &k.iso, 0.05, &filter, &mut an);
            }
            !an.is_empty()
        };
        luft = if traegt { 0 } else { luft + 1 };
        f.schwebt = f.schwebt.max(luft);
        f.takte = n;
        f.weit = (wo(s, 0) - mitte).dot(d);
        // (out is out, whatever way it turned meanwhile)
        f.weg = { let q = wo(s, 0) - mitte; Vec3::new(q.x, 0.0, q.z).length() };
        if if f.heraus { f.weg > ziel } else { f.weit > ziel } {
            break;
        }
    }
    f
}

/// the ground the physics has under it, as it lies in its own frame (cm over the plane it stands on), its wheels that carry
fn unter_ihm(s: &mut Spiel, land: Land, haus: HausNr) {
    let p = panzer(s, 0);
    let l = p.lage(&s.sim);
    let b = &p.bau;
    crate::out(&format!("    Wanne {:?} +- {:?}, Achsen {:.1?}, Spur {:.2}\n", b.mitte, b.halb, &b.achsen[..b.n()], b.spur));
    for (k, n) in p.ketten.iter().zip(["links", "rechts"]) {
        crate::out(&format!("    {n}: {:.2} m/s, {}\n", k.tempo, k.rollen[..b.n()].iter().map(|r| format!("{}{:.0}", if r.traegt { "" } else { "-" }, 100.0 * r.hub)).collect::<Vec<_>>().join(" ")));
    }
    let auf = l.rot.rotate(Vec3::Y);
    // (where its hull rests on something: the place, the way that pushes it)
    let an = p.koerper;
    let ist = p.fahrt;
    if let Some(k) = s.sim.world().body(an) {
        let mut v = Vec::new();
        let filter = physics::Filter { exclude: Some(an), ..physics::Filter::mask(game2_core::welt::EBENE_WELT) };
        s.sim.world().contacts(&k.shape, &k.iso, 0.03, &filter, &mut v);
        for (id, c) in v.iter().take(12) {
            let name = s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).map_or(String::new(), |b| b.klotz(haus, id));
            let (o, n) = (k.iso.inverse_transform_point(c.point), l.rot.conjugate().rotate(c.normal));
            crate::out(&format!("    Kontakt bei {:.2?}, Normale {:.2?}, {:.3} tief: {name}\n", o.to_array(), n.to_array(), c.depth));
        }
        crate::out(&format!("    {} Kontakte, fahrt {ist:.2}\n", v.len()));
    }
    let grund = s.karte.as_ref().and_then(|k| k.land_boden.as_ref());
    let mut was: Vec<String> = Vec::new();
    // (the layer's places round it: how high against its own frame's plane, how much of that is loose; cm, dm)
    if let Some(b) = grund {
        for k in -4..=4 {
            let zeile: Vec<String> = (-4..=4).map(|i| {
                let (x, z) = (landstrich::noise::floor_i(l.pos.x as f32) + i, landstrich::noise::floor_i(l.pos.z as f32) + k);
                let c = b.zerstoerung.auflage.zelle(x, z);
                let o = l.inverse_transform_point(Vec3::new(x as f64, game2_core::zerstoerung::schutt::grund(land, x as f64, z as f64) + 0.01 * c.hoch as f64, z as f64));
                format!("{:>4}/{:<2}({:+.1} {:+.1} {:+.2})", c.hoch, c.schutt, o.x, o.z, o.y)
            }).collect();
            crate::out(&format!("    Lage {}\n", zeile.join(" ")));
        }
    }
    for z in (-10..=10).rev() {
        let zeile: Vec<String> = (-5..=5).map(|x| {
            let o = l.transform_point(Vec3::new(-0.45 * x as f64, 3.0, 0.5 * z as f64));
            let Some((id, h)) = s.sim.world().ray_cast(o, -auf, 5.4, &physics::Filter::mask(game2_core::welt::EBENE_WELT)) else { return String::from("    . ") };
            let name = grund.map_or(String::new(), |b| b.klotz(haus, &id));
            let nr = was.iter().position(|w| *w == name).unwrap_or_else(|| { was.push(name); was.len() - 1 });
            format!("{:>4.0}{}", 100.0 * (3.0 - h.t), (b'a' + nr.min(25) as u8) as char)
        }).collect();
        crate::out(&format!("    {:+.1}: {}\n", 0.5 * z as f64, zeile.join(" ")));
    }
    crate::out(&format!("    {}\n", was.iter().enumerate().map(|(n, w)| format!("{} {w}", (b'a' + n.min(25) as u8) as char)).collect::<Vec<_>>().join(", ")));
}

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let alle = haeuser(land, 9);
    c.check(alle.len() >= 8, || format!("nur {} Häuser mit freiem Weg davor und hindurch", alle.len()));
    let nur: Option<Vec<usize>> = crate::arg("--nur").map(|n| n.split(',').filter_map(|n| n.parse().ok()).collect());
    let mut klassen: Vec<Klasse> = Vec::new();
    for (n, h) in alle.iter().enumerate().filter(|(n, _)| nur.as_ref().is_none_or(|v| v.contains(n))) {
        let (vorn, quer) = h.achsen();
        let z = beschiessen(land, h, n);
        let klasse = z.haus(h.nr).map_or(Klasse::Heil, |s| s.klasse);
        klassen.push(klasse);
        let o = &land.0.orte[h.nr.0 as usize];
        let wer = format!("Haus {n} ({:?}, {} Geschosse, {:?}, {:.0} x {:.0} m, {klasse:?}, bei {:.0} {:.0})", o.art, h.t.geschosse, h.t.fassade, h.t.breit, h.t.tief, h.m.x, h.m.z);
        c.note(&wer);
        for (name, art) in [("Kampfpanzer", Art::Leopard), ("Geländewagen", Art::Jeep)] {
            for durch in [false, true] {
                let (mitte, d, vor, ziel) = if durch { (h.m, -vorn, 0.5 * h.t.tief as f64 + 13.0, 0.5 * h.t.tief as f64 + 9.0) } else { (h.m + vorn * (0.5 * h.t.tief as f64 + 2.4), quer, 22.0, 16.0) };
                let von = mitte - d * vor;
                let nach = mitte + d * 40.0;
                let mut s = crate::t_land_boden::spiel(g, &[])?;
                {
                    let b = s.karte.as_mut().and_then(|k| k.land_boden.as_mut()).ok_or("kein Boden")?;
                    b.zerstoerung = z.clone();
                    b.nachholen(&mut s.sim);
                }
                // (before a long house rubble lies where it starts too: on top of it)
                let seite = Vec3::new(-d.z, 0.0, d.x);
                let hoch = (-4..=4).flat_map(|a| (-2..=2).map(move |b| (a, b))).map(|(a, b)| { let q = von + d * a as f64 + seite * b as f64; boden(&mut s).hoehe(q.x, q.z) }).fold(f64::MIN, f64::max);
                let ort = (Vec3::new(von.x, hoch + 0.05, von.z), gier(von, [nach.x, nach.z]));
                s.panzer_dazu(art, ort, ort);
                s.benutzen("panzer:0");
                for k in 0..90 {
                    if crate::flag("--spur") && k < 60 && k % 6 == 0 {
                        let p = wo(&s, 0);
                        let an = panzer(&s, 0).koerper;
                        let auf = s.karte.as_ref().and_then(|q| q.land_boden.as_ref()).and_then(|b| s.sim.world().body(an).map(|q| b.kloetze_an(&s.sim, h.nr, &q.shape, &q.iso, Some(an)).join(" | "))).unwrap_or_default();
                        crate::out(&format!("    vorher {k}: {:.2} {:.2} {:.2}; {auf}\n", p.x - ort.0.x, p.y - ort.0.y, p.z - ort.0.z));
                    }
                    crate::t_land_boden::lauf(&mut s, 1, &Eingabe { bremse: true, ..NICHTS });
                }
                let wohin = if durch { "hindurch" } else { "die Front entlang" };
                if crate::flag("--spur") {
                    crate::out(&format!("  {name} {wohin}\n"));
                }
                let f = fahren(&mut s, land, art, h, mitte, d, ziel);
                let da = if f.heraus { f.weg > f.ziel } else { f.weit > f.ziel };
                c.note(&format!("  {name} {wohin}: {} nach {:.1} s, längster Halt {:.1} s, höchstens {:.2} m über dem Boden als in Ruhe", if !da { "bleibt hängen" } else if f.heraus { "vor einer Mauer, wieder heraus" } else { "drüben" }, f.takte as f64 / 60.0, f.halt as f64 / 60.0, f.hoch));
                c.check(da && f.halt <= HALT, || format!("{name} {wohin}, {wer}: {:.1} von {:.1} m, längster Halt {:.1} s bei {:.1} {:.1}: {}", f.weit, f.ziel, f.halt as f64 / 60.0, f.fest_bei.x, f.fest_bei.z, f.beruehrt));
                c.check(f.schwebt < 45, || format!("{name} {wohin}, {wer}: {:.1} s in der Luft", f.schwebt as f64 / 60.0));
            }
        }
    }
    klassen.sort();
    klassen.dedup();
    c.check(nur.is_some() || klassen.len() >= 3, || format!("nur Schäden von {klassen:?}"));
    Ok(())
}

// t_klang -- the group klang: (wave 5) the town's sound, rendered without a device: the desk gives its samples to the checks
// (klang/dateien.rs: Buehne), no test opens a device, nothing can be heard
//
//   toene        every sound of the bank with its variants: its length, the loudest sample 1 and none above, from 0 and to 0
//                without a click, no offset, not silent; two variants are not the same; a fixed checksum of all samples
//   spektren     what a sound is made of against what it should be: the bells' partials, the cuckoo's two notes, the order
//                of the steps from dull to bright, a motor's firing rate, the tram's song with its speed, a clock's beat
//   quellen      every lasting source for ten seconds: its level, its loudest sample, finite, a fixed checksum
//   gleiten      gains that jump from frame to frame leave no steps in the samples; a voice's pitch moves its tone
//   decke        forty bells at once: nothing above the ceiling, nothing cut flat
//   gedraenge    the busiest scene (trams, motors, carriages, crowds, bells, the own car): the ceiling does not act, the
//                voices and sources stay within their limits, the own sounds are there
//   orte         left and right, near and far, the walls of the workshop by how far its door is open, the ground's map
//   still        silent in the pause and without the focus within an eighth of a second, going on afterwards; the volumes at
//                0; the start menu but for its clicks; a script's run opens nothing
//   geraet       without a device: a few tries, no frame waits (the opener of the test has none)
//   sprung       the figure jumps and falls: one push, one landing by the ground there, louder from higher up, no step in the
//                air, nothing for a step down; a fall in the game itself
//   schritte     a walk of the scripted play: a step for each 0.73 m, left and right by turns, by the ground there
//   szenen       the scenes of `game2 --klang`: they play to their end, their level, their loudest sample, the ceiling does
//                not act, a fixed checksum

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use game::View;
use game2_core::ablauf::Schritt;
use game2_core::orte::Orte;
use game2_core::spiel::Ereignis;
use game2_core::umfeld::{DauerArt, Dauerlaut, Laut, LautArt};
use physics::Vec3;
use plat::audio::level;

use crate::klang::dateien::{quelle, Buehne, Vorstellung, BILDER, DAUER, DT, PROBEN, SZENEN};
use crate::klang::karte::Karte;
use crate::klang::misch::{Post, Pult, Schiene, Stand, Start, Ziel, DECKE, STIMMEN_MAX};
use crate::klang::quellen::Art;
use crate::klang::regie::{Hoerbild, Lautstaerken, Wagenklang, Zahlen, QUELLEN_MAX};
use crate::klang::synth::{Bank, Grund, Ton, RATE};
use crate::klang::{Gehoert, Klang, Rahmen};
use crate::Ctx;

/// the samples of every sound, of the lasting sources, of the scenes, as bits: the same on every target
// (Munster: with the tanks' guns, hits and explosions at the end; without them 0x3ca8_3d96_8fbe_6a9b, the others are the same samples)
const SUMME_TOENE: u64 = 0xe256_9840_9d45_b4ea;
/// ... those before the region's cars (Ton::Blech, Ton::Glas): the town's and the training area's sound as ever
const SUMME_VORHER: u64 = 0x9b74_63b2_695c_466d;
/// ... those before the horns of the cars one drives (Ton::Autohupe)
const SUMME_OHNE_HUPEN: u64 = 0xd302_2767_3434_9f2f;
const SUMME_QUELLEN: u64 = 0x5ac3_8cef_7664_e9e5;
const SUMME_SZENEN: u64 = 0xf193_77ab_7a88_408d;

fn fnv(h: u64, v: &[f32]) -> u64 {
    v.iter().fold(h, |h, x| x.to_bits().to_le_bytes().iter().fold(h, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3)))
}
const FNV0: u64 = 0xcbf2_9ce4_8422_2325;

fn spitze(v: &[f32]) -> f32 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

fn stark(v: &[f32]) -> f64 {
    physics::math::sqrt(v.iter().map(|x| *x as f64 * *x as f64).sum::<f64>() / v.len().max(1) as f64)
}

/// the level of a tone in a mono signal
fn ton_bei(v: &[f32], f: f64) -> f64 {
    level(v, 1, 0, RATE, f as f32) as f64
}

/// the centre of a signal's spectrum (Hz), in 40 bands from 60 Hz to 12 kHz
fn schwerpunkt(v: &[f32]) -> f64 {
    let (mut f, mut a, mut b) = (60.0f64, 0.0, 0.0);
    for _ in 0..40 {
        let mut e = 0.0;
        for k in 0..5 {
            let l = ton_bei(v, f * (0.94 + 0.03 * k as f64));
            e += l * l;
        }
        // (a band is as wide as it is high: the energy in it by its width)
        a += e * f * f;
        b += e * f;
        f *= 1.145_545_5;
    }
    a / b.max(1e-30)
}

pub fn run(c: &mut Ctx) {
    if c.quick {
        c.note("--quick: ohne die Szenen");
    }
    let t0 = plat::time_us();
    let bank = Arc::new(Bank::rechnen());
    c.note(&format!("{} Klänge, {} Varianten, {:.1} s, {:.1} MB, in {} ms berechnet", Ton::ALLE.len(), Ton::ALLE.iter().map(|t| t.varianten()).sum::<u32>(), bank.proben() as f64 / RATE as f64, bank.proben() as f64 * 4e-6, (plat::time_us() - t0) / 1000));
    toene(c, &bank);
    spektren(c, &bank);
    quellen(c, &bank);
    gleiten(c, &bank);
    decke(c, &bank);
    gedraenge(c, &bank);
    orte(c, &bank);
    still(c, &bank);
    geraet(c);
    schritte(c, &bank);
    sprung(c, &bank);
    if !c.quick {
        szenen(c, &bank);
    }
}

fn toene(c: &mut Ctx, bank: &Bank) {
    let mut h = FNV0;
    for t in Ton::ALLE {
        let (name, _, ms, n) = t.angaben();
        if t == Ton::Blech {
            c.check(h == SUMME_VORHER, || format!("die Prüfsumme der Klänge von Stadt und Platz ist {h:016x}, nicht {SUMME_VORHER:016x}"));
        }
        if t == Ton::Autohupe(0) {
            c.check(h == SUMME_OHNE_HUPEN, || format!("die Prüfsumme der Klänge ohne die Hupen ist {h:016x}, nicht {SUMME_OHNE_HUPEN:016x}"));
        }
        let mut eine: Option<Vec<f32>> = None;
        for k in 0..n {
            let v = bank.klang(t, k);
            h = fnv(h, v);
            let l = v.len();
            c.check(l == (ms * RATE / 1000) as usize, || format!("{name} {k}: {l} Proben für {ms} ms"));
            c.check(v.iter().all(|x| x.is_finite()) && (0.9999..=1.0).contains(&spitze(v)), || format!("{name} {k}: die lauteste Probe {}", spitze(v)));
            let laut = v.chunks(480).map(stark).fold(0.0, f64::max);
            c.check(laut > 0.06, || format!("{name} {k}: die lautesten 10 ms haben {laut:.3}"));
            let sprung = v[l - 96..].windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            c.check(v[0] == 0.0 && v[l - 1] == 0.0 && spitze(&v[l - 96..]) < 0.02 && sprung < 0.004, || format!("{name} {k}: Anfang {}, Ende {}, in den letzten 2 ms {:.4}, Sprünge {sprung:.4}", v[0], v[l - 1], spitze(&v[l - 96..])));
            let mitte = v.iter().map(|x| *x as f64).sum::<f64>() / l as f64;
            c.check(mitte.abs() < 0.004, || format!("{name} {k}: verschoben um {mitte:.4}"));
            match &eine {
                None => eine = Some(v.to_vec()),
                Some(e) => {
                    let d = stark(&v.iter().zip(e).map(|(a, b)| a - b).collect::<Vec<f32>>());
                    c.check(d > 0.02 * stark(v), || format!("{name} {k}: wie die erste Variante ({d:.4})"));
                }
            }
        }
    }
    c.check(h == SUMME_TOENE, || format!("die Prüfsumme der Klänge ist {h:016x}, nicht {SUMME_TOENE:016x}"));
    c.note(&format!("klang toene={h:016x}"));
}

fn spektren(c: &mut Ctx, bank: &Bank) {
    // the great bell: hum, prime, tierce and nominal of a strike tone of 247 Hz stand out of what lies between them
    let g = &bank.klang(Ton::GlockeGross, 0)[4800..];
    for (f, name) in [(123.5, "Unterton"), (247.0, "Prime"), (293.9, "Terz"), (494.0, "Nominal")] {
        let (hier, daneben) = (ton_bei(g, f), ton_bei(g, f * 1.1).max(ton_bei(g, f * 0.9)));
        c.check(hier > 8.0 * daneben && hier > 0.0003, || format!("die große Glocke: {name} {f} Hz {hier:.4}, daneben {daneben:.4}"));
    }
    // the cuckoo: a minor third down
    let k = bank.klang(Ton::Kuckuck, 0);
    let (a, b) = (&k[3600..12000], &k[24000..36000]);
    c.check(ton_bei(a, 659.3) > 5.0 * ton_bei(a, 554.4) && ton_bei(b, 554.4) > 5.0 * ton_bei(b, 659.3), || String::from("der Kuckuck ruft nicht in seiner Terz"));
    // the steps: wood dullest, then slabs, cobbles brighter, gravel brightest
    let hell = |g: Grund| (0..Ton::Schritt(g).varianten()).map(|v| schwerpunkt(bank.klang(Ton::Schritt(g), v))).sum::<f64>() / Ton::Schritt(g).varianten() as f64;
    let [pf, pl, ki, gr, ho] = Grund::ALLE.map(hell);
    c.note(&format!("die Schritte, Schwerpunkt: Holz {ho:.0} Hz, Platten {pl:.0}, Pflaster {pf:.0}, Gras {gr:.0}, Kies {ki:.0}"));
    c.check(ho < pl && pl < pf && pf < ki && ho < 900.0 && ki > 2200.0, || format!("die Schritte: Holz {ho:.0}, Platten {pl:.0}, Pflaster {pf:.0}, Kies {ki:.0} Hz"));
    // birds sing high, the pigeon low
    for (t, lo, hi) in [(Ton::Amsel, 1500.0, 3600.0), (Ton::Spatz, 3000.0, 7500.0), (Ton::Meise, 4000.0, 8000.0), (Ton::Segler, 4300.0, 8000.0), (Ton::Taube, 350.0, 900.0), (Ton::Grille, 3900.0, 5200.0), (Ton::Huf, 500.0, 2600.0), (Ton::Amboss, 1500.0, 5500.0), (Ton::Ladenglocke, 2000.0, 6500.0), (Ton::TickKlein, 2500.0, 7500.0), (Ton::TickGross, 150.0, 2200.0)] {
        let s = schwerpunkt(bank.klang(t, 0));
        c.check(s > lo && s < hi, || format!("{}: Schwerpunkt {s:.0} Hz, nicht zwischen {lo:.0} und {hi:.0}", t.angaben().0));
    }
    // a motor at 1200 turns a minute fires 40 times a second, at 600 turns 20 times
    for n in [600.0, 1200.0] {
        let f: fn(f64) -> Art = if n == 600.0 { |_| Art::Motor { drehzahl: 600.0, gas: 0.6 } } else { |_| Art::Motor { drehzahl: 1200.0, gas: 0.6 } };
        let v = quelle(bank, f, 6.0, 3);
        let takt = schlaege(&v, 12.0, 90.0);
        c.check((takt - n / 30.0).abs() < 0.04 * n / 30.0, || format!("der Motor bei {n} U/min: {takt:.1} Zündungen/s statt {:.1}", n / 30.0));
    }
    // the tram's motors sing in step with its speed (46 Hz a m/s and 18)
    for v in [3.0, 6.0] {
        let f: fn(f64) -> Art = if v == 3.0 { |_| Art::Bahn { tempo: 3.0, last: 1.0 } } else { |_| Art::Bahn { tempo: 6.0, last: 1.0 } };
        let s = quelle(bank, f, 4.0, 4);
        let f0 = 46.0 * v + 18.0;
        let (hier, daneben) = (ton_bei(&s, f0), ton_bei(&s, f0 * 1.16).max(ton_bei(&s, f0 * 0.86)));
        c.check(hier > 3.0 * daneben, || format!("die Bahn bei {v} m/s: {f0:.0} Hz {hier:.4}, daneben {daneben:.4}"));
    }
    // a clock of half a second
    let v = quelle(bank, |_| Art::Uhr { groesse: 1, periode: 0.5 }, 20.0, 5);
    let takt = schlaege(&v, 1.0, 5.0);
    // (tick and tock differ and limp a little: their pair comes once a second)
    c.check((takt - 1.0).abs() < 0.005, || format!("eine Uhr mit 0,5 s: {takt:.3} mal Tick und Tack je Sekunde"));
}

/// how many beats a second a signal has between lo and hi: the peak of its envelope's self-similarity
fn schlaege(v: &[f32], lo: f64, hi: f64) -> f64 {
    // (the envelope at 1 kHz, its mean off)
    let mut e = 0.0f64;
    let mut env: Vec<f64> = Vec::new();
    for (i, x) in v.iter().enumerate() {
        e += (x.abs() as f64 - e) * 0.02;
        if i % 48 == 47 {
            env.push(e);
        }
    }
    let env = &env[200..];
    let m = env.iter().sum::<f64>() / env.len() as f64;
    let (von, bis) = ((1000.0 / hi) as usize, (1000.0 / lo) as usize);
    let korr = |k: usize| env.iter().zip(&env[k..]).map(|(a, b)| (a - m) * (b - m)).sum::<f64>() / (env.len() - k) as f64;
    let werte: Vec<f64> = (von..=bis).map(korr).collect();
    let beste = werte.iter().cloned().fold(f64::MIN, f64::max);
    // (the first lag that comes near the best: not its double)
    let mut k = werte.iter().position(|x| *x > 0.82 * beste).unwrap_or(0);
    while k + 1 < werte.len() && werte[k + 1] > werte[k] {
        k += 1;
    }
    // (between the samples: the parabola through three)
    let d = if k > 0 && k + 1 < werte.len() {
        let (a, b, z) = (werte[k - 1], werte[k], werte[k + 1]);
        0.5 * (a - z) / (a - 2.0 * b + z)
    } else {
        0.0
    };
    1000.0 / (von as f64 + k as f64 + d)
}

fn quellen(c: &mut Ctx, bank: &Bank) {
    let mut h = FNV0;
    let mut zeilen: Vec<String> = Vec::new();
    for (i, (name, _, f)) in DAUER.into_iter().enumerate() {
        let t0 = plat::time_us();
        let v = quelle(bank, f, 10.0, 100 + i as u64);
        let ns = (plat::time_us() - t0) as f64 * 1000.0 / v.len() as f64;
        // (the jet's and the small drones' came later: the sum is that of all before them)
        if !matches!(name, "dauer_strahl" | "dauer_drohne" | "dauer_auto" | "dauer_laster") {
            h = fnv(h, &v);
        }
        let (s, p) = (stark(&v), spitze(&v));
        zeilen.push(format!("{} {:.2}/{:.2} {:.0} ns", name.trim_start_matches("dauer_"), s, p, ns));
        c.check(v.iter().all(|x| x.is_finite()) && s > 0.012 && s < 0.5 && p < 2.2, || format!("{name}: Pegel {s:.3}, die lauteste Probe {p:.2}"));
        // no offset, and it does not stop: every second has something
        let mitte = v.iter().map(|x| *x as f64).sum::<f64>() / v.len() as f64;
        c.check(mitte.abs() < 0.1 * s, || format!("{name}: verschoben um {mitte:.4} bei {s:.3}"));
        let leise = v.chunks(2 * RATE as usize).map(stark).fold(f64::MAX, f64::min);
        c.check(leise > 0.03 * s, || format!("{name}: zwei Sekunden lang nur {leise:.4} bei {s:.3}"));
    }
    c.note(&format!("was dauert (Pegel/Spitze, Zeit je Probe): {}", zeilen.join(", ")));
    c.check(h == SUMME_QUELLEN, || format!("die Prüfsumme der Quellen ist {h:016x}, nicht {SUMME_QUELLEN:016x}"));
    c.note(&format!("klang quellen={h:016x}"));
}

/// a desk with these starts and an open stand
fn pult(bank: &Arc<Bank>, starts: Vec<Start>) -> Pult {
    let mut p = Pult::neu(bank.clone());
    let mut post = Post { starts, stand: Some(offen()), leer: None };
    p.post(&mut post);
    p
}

fn offen() -> Stand {
    Stand { gesamt: 1.0, umgebung: 1.0, geraeusche: 1.0, welt: true, raum: 0.3, ..Stand::default() }
}

fn start(id: u64, ton: Ton, hoehe: f32, g: f32) -> Start {
    Start { id, ton, variante: 0, hoehe, schiene: Schiene::Geraeusche, welt: true, ziel: Ziel::mitte(g), verzug: 0 }
}

fn links(v: &[f32]) -> Vec<f32> {
    v.iter().step_by(2).copied().collect()
}

fn gleiten(c: &mut Ctx, bank: &Arc<Bank>) {
    // a bell whose gains jump by five times every 100 ms against one that stands: no steeper step between two samples
    let lauf = |springt: bool| {
        let mut p = pult(bank, vec![start(1, Ton::GlockeGross, 1.0, 0.5)]);
        let mut out = vec![0.0f32; 2 * PROBEN];
        let mut alle: Vec<f32> = Vec::new();
        for k in 0..180 {
            let mut st = offen();
            let g = if springt && (k / 6) % 2 == 1 { 0.1 } else { 0.5 };
            st.ziele.push((1, Ziel::mitte(g)));
            p.post(&mut Post { starts: Vec::new(), stand: Some(st), leer: None });
            p.mischen(&mut out);
            alle.extend_from_slice(&out);
        }
        links(&alle[2 * RATE as usize / 2..])
    };
    let steil = |v: &[f32]| v.windows(3).fold(0.0f32, |m, w| m.max((w[2] - 2.0 * w[1] + w[0]).abs()));
    let (ruhig, springt) = (lauf(false), lauf(true));
    c.check(steil(&springt) <= 1.02 * steil(&ruhig) + 1e-5 && stark(&springt) < 0.9 * stark(&ruhig), || format!("springende Verstärkungen: die steilste Kante {:.5} statt {:.5}", steil(&springt), steil(&ruhig)));
    // the same step without the glide would be this steep (the check sees it)
    let hart: Vec<f32> = ruhig.iter().enumerate().map(|(i, x)| if (i / 4800) % 2 == 1 { 0.2 * x } else { *x }).collect();
    c.check(steil(&hart) > 2.0 * steil(&ruhig), || String::from("die Prüfung sieht eine harte Kante nicht"));
    // a pitch of 1.5 moves the cuckoo's first note up a fifth
    let mut p = pult(bank, vec![start(1, Ton::Kuckuck, 1.5, 0.5)]);
    let mut v = vec![0.0f32; 2 * 9600];
    p.mischen(&mut v);
    let v = links(&v)[2400..8000].to_vec();
    c.check(ton_bei(&v, 988.9) > 5.0 * ton_bei(&v, 659.3), || String::from("die Tonhöhe einer Stimme wirkt nicht"));
}

fn decke(c: &mut Ctx, bank: &Arc<Bank>) {
    let mut p = pult(bank, (0..STIMMEN_MAX as u64).map(|k| start(k, if k % 2 == 0 { Ton::GlockeGross } else { Ton::TuerZu }, 1.0 + 0.003 * k as f32, 0.8)).collect());
    let mut v = vec![0.0f32; 2 * 2 * RATE as usize];
    p.mischen(&mut v);
    let oben = spitze(&v);
    let g = p.gedrueckt();
    // (flat: three samples in a row at the very top)
    let flach = links(&v).windows(3).filter(|w| w.iter().all(|x| x.abs() > 0.999 * DECKE)).count();
    c.check(oben <= DECKE + 1e-4 && oben > 0.5 && g < 0.5, || format!("{STIMMEN_MAX} laute Stimmen: die lauteste Probe {oben}, die Decke bei {g:.3}"));
    c.check(flach < 40, || format!("{STIMMEN_MAX} laute Stimmen: {flach} Stellen flach abgeschnitten"));
    c.note(&format!("{STIMMEN_MAX} laute Stimmen auf einmal: die lauteste Probe {oben:.4} (Decke {DECKE}), heruntergeregelt bis {g:.3}"));
}

/// a frame's picture around an ear, with nothing in it
fn leer<'a>(o: &'a Orte, ohr: Vec3, vorn: Vec3) -> Hoerbild<'a> {
    Hoerbild { ohr: View { eye: ohr, forward: vorn, up: Vec3::Y }, abend: false, laeuft: true, figur: None, luft: None, wagen: None, werkstatt: &o.werkstatt, tuer: 0.0, ereignisse: &[], laute: &[], dauer: &[], meldung: false, bank: None, bankort: Vec3::ZERO, heide: false }
}

fn gedraenge(c: &mut Ctx, bank: &Arc<Bank>) {
    let (Ok(o), Some(mut b)) = (Orte::eingebaut(), Buehne::neu(bank, 21)) else {
        c.check(false, || String::from("orte.jfs oder die Karte lässt sich nicht lesen"));
        return;
    };
    b.regie.vorziehen(Some(4.0), Some(1.0));
    let m = Vec3::new(-255.0, 0.0, -16.0);
    let mut out = Vec::new();
    let (mut us, mut laengste) = (0u64, 0u64);
    let sek = if c.quick { 6 } else { 24 };
    for k in 0..sek * BILDER {
        let t = k as f64 * DT;
        let mut da: Vec<Dauerlaut> = Vec::new();
        let mut dazu = |i: u64, art: DauerArt, x: f64, z: f64, v: f64| da.push(Dauerlaut { id: i << 32, art, ort: m + Vec3::new(x, 0.0, z), tempo: Vec3::new(v, 0.0, 0.0) });
        let kreis = |p: f64, r: f64| physics::math::sincos(0.3 * t + p).0 * r;
        for i in 0..2u64 {
            dazu(1 + i, DauerArt::Bahn { tempo: 5.0, last: 0.8 }, kreis(i as f64 * 3.0, 30.0), 3.0 * i as f64, 5.0);
        }
        for i in 0..6u64 {
            dazu(10 + i, DauerArt::Motor { drehzahl: 900.0 + 150.0 * i as f64, gas: 0.7 }, kreis(i as f64, 22.0), -9.0 + 4.0 * i as f64, 6.0);
        }
        for i in 0..5u64 {
            dazu(20 + i, DauerArt::Gespann { tempo: 1.4 + 0.5 * i as f64 }, kreis(1.0 + i as f64, 18.0), 8.0 - 3.0 * i as f64, 2.0);
        }
        for i in 0..5u64 {
            dazu(30 + i, DauerArt::Gemurmel { leute: 3 + 3 * i as u32 }, -12.0 + 6.0 * i as f64, 7.0, 0.0);
        }
        let mut la: Vec<Laut> = Vec::new();
        for (i, art) in [LautArt::Bahnklingel, LautArt::Hupe, LautArt::Gruss, LautArt::Peitsche, LautArt::Wiehern, LautArt::Bremse, LautArt::Bahntuer].into_iter().enumerate() {
            if k % 60 == 8 * i {
                la.push(Laut { art, ort: m + Vec3::new(kreis(i as f64, 12.0), 0.0, 4.0) });
            }
        }
        let ev: Vec<Ereignis> = match k % 240 {
            0 => vec![Ereignis::Geld],
            60 => vec![Ereignis::Hupe],
            120 => vec![Ereignis::AuftragFertig, Ereignis::Geld],
            _ => Vec::new(),
        };
        let mut h = leer(&o, m + Vec3::new(0.0, 2.5, 6.5), Vec3::new(0.0, 0.0, -1.0));
        h.wagen = Some(Wagenklang { ort: m, tempo: 7.0, drehzahl: 1500.0, gas: 1.0, bremse: 0.0, gang: 1 + (k / 120) as i32 % 3 });
        h.dauer = &da;
        h.laute = &la;
        h.ereignisse = &ev;
        let t0 = plat::time_us();
        b.bild(&h, &mut out);
        let dt = plat::time_us() - t0;
        us += dt;
        laengste = laengste.max(dt);
    }
    let z = b.regie.zahl;
    c.check(spitze(&out) < DECKE && b.gedrueckt == 1.0, || format!("das größte Gedränge: die lauteste Probe {:.3}, die Decke bei {:.3}", spitze(&out), b.gedrueckt));
    c.check(b.meist.0 <= STIMMEN_MAX && b.meist.1 <= 2 * QUELLEN_MAX && z.quellen <= QUELLEN_MAX && b.meist.0 > 10, || format!("das größte Gedränge: bis {} Stimmen, {} Quellen", b.meist.0, b.meist.1));
    c.check(stark(&out) > 0.05, || format!("das größte Gedränge: Pegel nur {:.3}", stark(&out)));
    let bilder = (sek * BILDER) as f64;
    c.note(&format!("das größte Gedränge ({sek} s): die lauteste Probe {:.3}, Pegel {:.3}, die Decke greift nicht; bis {} Stimmen und {} Quellen, {} begonnen, {} ausgelassen, {} verdrängt; Regie und Pult {:.2} ms je Bild (16,7 ms Klang), höchstens {:.1}", spitze(&out), stark(&out), b.meist.0, b.meist.1, z.begonnen, z.ausgelassen, z.verdraengt, us as f64 / bilder / 1000.0, laengste as f64 / 1000.0));
}

/// what one lasting source sounds like from an ear, left and right, after it has faded in
fn gehoert(bank: &Arc<Bank>, o: &Orte, ohr: Vec3, vorn: Vec3, ort: Vec3, tuer: f64) -> (f64, f64, f64) {
    let Some(mut b) = Buehne::neu(bank, 3) else { return (0.0, 0.0, 0.0) };
    // (the surroundings off: the voice alone; a bell of the tram, once)
    let mut out = Vec::new();
    for k in 0..90 {
        let la = [Laut { art: LautArt::Bahnklingel, ort }];
        let mut h = leer(o, ohr, vorn);
        h.tuer = tuer;
        if k == 59 {
            h.laute = &la;
        }
        // (the town's own sources must not be in it: the mixer's other bus carries nothing else here)
        b.regie.bild(&h, &b.vol, DT, &mut b.post);
        if let Some(st) = b.post.stand.as_mut() {
            st.quellen.clear();
        }
        b.post.starts.retain(|s| s.ton == Ton::Bahnklingel);
        b.klingen(&mut out);
    }
    let v = &out[59 * 2 * PROBEN..];
    let (l, r) = (links(v), links(&v[1..]));
    // (how bright: the bell's high partials against its lowest)
    (stark(&l), stark(&r), (ton_bei(&l, 4180.0) + ton_bei(&l, 2310.0)) / ton_bei(&l, 880.0).max(1e-12))
}

fn orte(c: &mut Ctx, bank: &Arc<Bank>) {
    let Ok(o) = Orte::eingebaut() else { return };
    let p = Vec3::new(-250.0, 1.7, -15.0);
    let n = Vec3::new(0.0, 0.0, -1.0);
    let bei = |dx: f64, dz: f64| gehoert(bank, &o, p, n, p + Vec3::new(dx, -1.2, dz), 0.0);
    let (a, b, m, fern) = (bei(-10.0, -3.0), bei(10.0, -3.0), bei(0.0, -10.0), bei(0.0, -60.0));
    c.check(a.0 > 1.8 * a.1 && b.1 > 1.8 * b.0, || format!("von links {:.4} {:.4}, von rechts {:.4} {:.4}", a.0, a.1, b.0, b.1));
    c.check((m.0 - m.1).abs() < 0.12 * m.0 && m.0 > 0.0, || format!("von vorn {:.4} {:.4}", m.0, m.1));
    c.check(fern.0 < 0.35 * m.0 && fern.0 > 0.0 && fern.2 < 1.2 * m.2, || format!("aus 60 m {:.4} (Höhen {:.3}), aus 10 m {:.4} ({:.3})", fern.0, fern.2, m.0, m.2));
    // the tram's bell on the street heard in the workshop: muffled, louder through the open door
    let w = &o.werkstatt;
    let (drin, strasse) = (w.welt(Vec3::new(4.15, 1.9, -3.0)), w.welt(Vec3::new(4.15, 1.2, 8.0)));
    let vorn = (strasse - drin).normalize_or_zero();
    let (zu, auf) = (gehoert(bank, &o, drin, vorn, strasse, 0.0), gehoert(bank, &o, drin, vorn, strasse, 1.0));
    let frei = gehoert(bank, &o, strasse + vorn * 11.0, vorn * -1.0, strasse, 0.0);
    c.check(zu.0 < 0.5 * auf.0 && auf.0 < 0.9 * frei.0 && zu.2 < 0.7 * auf.2, || format!("in der Werkstatt: Tür zu {:.4} (Höhen {:.3}), auf {:.4} ({:.3}), draußen {:.4}", zu.0, zu.2, auf.0, auf.2, frei.0));
    // the ground's map at places of the plan
    let Some(k) = Karte::eingebaut() else {
        c.check(false, || String::from("boden.karte lässt sich nicht lesen"));
        return;
    };
    for (x, z, g, was) in [(-254.0, -20.0, Grund::Pflaster, "der Markt"), (-400.0, -1.1, Grund::Pflaster, "die Hohe Straße"), (-740.0, 45.0, Grund::Platten, "der Bahnhofsplatz"), (4.25, -118.75, Grund::Kies, "der Uferweg"), (390.0, -280.0, Grund::Kies, "der Schlosshof"), (-40.0, 140.0, Grund::Gras, "die Mühlwiese"), (32.0, -46.0, Grund::Pflaster, "die Alte Brücke"), (7.3, 30.5, Grund::Holz, "der Steg über den Mühlgraben"), (5000.0, 0.0, Grund::Gras, "weit draußen")] {
        c.check(k.grund(x, z) == g, || format!("{was} ({x}, {z}): {:?}, nicht {g:?}", k.grund(x, z)));
    }
    c.check(k.wasser(32.0, -80.0) && !k.wasser(-254.0, -20.0), || String::from("der Fluss liegt nicht, wo er liegt"));
    let (q, d) = k.fluss_bei(o.gelaende.welt(Vec3::new(4.25, 0.0, -118.75)));
    c.check(d > 3.0 && d < 20.0 && q.x > 8.0, || format!("vom Uferweg zum Fluss {d:.1} m, bei {q:?}"));
    c.check(k.baeume.len() > 300 && k.brunnen.len() == 2 && k.gasthaus.len() == 3, || format!("{} Bäume, {} Brunnen, {} Gasthäuser", k.baeume.len(), k.brunnen.len(), k.gasthaus.len()));
}

fn still(c: &mut Ctx, bank: &Arc<Bank>) {
    let (Ok(o), Some(mut b)) = (Orte::eingebaut(), Buehne::neu(bank, 5)) else { return };
    let h = leer(&o, Vec3::new(-250.0, 1.7, -15.0), Vec3::new(0.0, 0.0, -1.0));
    let mut out = Vec::new();
    let sek = |b: &mut Buehne, h: &Hoerbild<'_>, out: &mut Vec<f32>, n: usize| {
        out.clear();
        for _ in 0..n {
            b.bild(h, out);
        }
        (stark(out), spitze(&out[out.len().saturating_sub(2 * PROBEN)..]))
    };
    let (an, _) = sek(&mut b, &h, &mut out, 120);
    // the pause, or another window in front
    let mut pause = h.clone();
    pause.laeuft = false;
    let (_, ende) = sek(&mut b, &pause, &mut out, 45);
    let vorher = spitze(&out[2 * PROBEN * 20..]);
    c.check(an > 0.003 && ende == 0.0 || vorher < 2e-3, || format!("in der Pause: vorher {an:.4}, nach einer drittel Sekunde noch {vorher:.5}, am Ende {ende}"));
    // a click of the menu is heard in it
    b.regie.klick(&mut b.post);
    let (klick, _) = sek(&mut b, &pause, &mut out, 10);
    c.check(klick > 0.002, || format!("ein Klick im Menü: {klick:.5}"));
    // the world goes on
    let (wieder, _) = sek(&mut b, &h, &mut out, 120);
    c.check(wieder > 0.5 * an, || format!("nach der Pause {wieder:.4}, vorher {an:.4}"));
    // the volumes at 0: the town, then all of it
    b.vol = Lautstaerken { gesamt: 100, umgebung: 0, geraeusche: 100 };
    sek(&mut b, &h, &mut out, 60);
    let (_, u) = sek(&mut b, &h, &mut out, 60);
    c.check(u < 1e-5, || format!("die Umgebung auf 0: noch {u}"));
    b.vol = Lautstaerken { gesamt: 0, umgebung: 100, geraeusche: 100 };
    sek(&mut b, &h, &mut out, 60);
    b.regie.klick(&mut b.post);
    let (a, _) = sek(&mut b, &h, &mut out, 60);
    c.check(a < 1e-5, || format!("die Lautstärke auf 0: noch {a}"));
    // a script's run and --stumm: nothing is begun
    let mut k = Klang::mit(true, |_| panic!("ein stummer Lauf öffnet ein Gerät"));
    let Ok(s) = crate::t_spiel::nachbau_spiel() else { return };
    let r = Rahmen { laeuft: true, abend: false, ohr: s.ansicht(), gang: (0.0, 0.0) };
    let mut neu = Gehoert { ereignisse: vec![Ereignis::Geld], laute: Vec::new() };
    for _ in 0..30 {
        k.klick();
        k.bild(Some(&s), &r, DT, &mut neu);
    }
    c.check(k.versuche == 0 && neu.ereignisse.is_empty(), || String::from("ein stummer Lauf rührt ein Gerät an"));
    // the settings' lines back and forth, nonsense left out
    k.vol = Lautstaerken { gesamt: 35, umgebung: 0, geraeusche: 95 };
    let t = k.einstellungen();
    let mut l = Klang::neu(true);
    l.einstellen(&t);
    c.check(l.vol == k.vol, || format!("die Lautstärken: {:?} aus {t:?}", l.vol));
    l.einstellen("gesamt=700\numgebung=laut\nunsinn\n=3\ngeraeusche=-5");
    c.check(l.vol == Lautstaerken { gesamt: 100, umgebung: 0, geraeusche: 0 }, || format!("Unsinn in den Lautstärken: {:?}", l.vol));
}

fn geraet(c: &mut Ctx) {
    // (no device: the opener refuses, as plat does without one)
    let mut k = Klang::mit(false, |_| Err(plat::audio::AudioError::Unavailable));
    let Ok(mut s) = crate::t_spiel::nachbau_spiel() else { return };
    let mut neu = Gehoert::default();
    let (mut laengste, mut summe) = (0u64, 0u64);
    // 40 seconds of frames, as fast as they go, with a wait until the thread has answered
    let t0 = plat::time_us();
    while k.versuche == 0 || k.arbeitet() {
        let r = Rahmen { laeuft: true, abend: false, ohr: s.ansicht(), gang: (0.0, 0.0) };
        let a = plat::time_us();
        k.bild(Some(&s), &r, DT, &mut neu);
        laengste = laengste.max(plat::time_us() - a);
        plat::sleep_ms(1);
        if plat::time_us() - t0 > 30_000_000 {
            break;
        }
    }
    let rechnen = (plat::time_us() - t0) / 1000;
    let n = 40 * BILDER;
    for i in 0..n {
        if i % 60 == 0 {
            s.ereignisse.push(Ereignis::Geld);
            neu.nimm(&s);
            s.ereignisse.clear();
        }
        let r = Rahmen { laeuft: true, abend: false, ohr: s.ansicht(), gang: (0.0, 0.0) };
        let a = plat::time_us();
        k.bild(Some(&s), &r, DT, &mut neu);
        let d = plat::time_us() - a;
        laengste = laengste.max(d);
        summe += d;
        if k.arbeitet() {
            // (its thread refuses at once)
            plat::sleep_ms(1);
        }
    }
    c.check((3..=5).contains(&k.versuche), || format!("ohne Gerät: {} Versuche in 40 s", k.versuche));
    c.check(summe / (n as u64) < 2000, || format!("ohne Gerät: {} us je Bild", summe / n as u64));
    c.note(&format!("ohne Gerät: {} Versuche in 40 s, die Klänge nach {rechnen} ms berechnet (auf einem anderen Thread), ein Bild {:.3} ms im Mittel, höchstens {:.1} ms", k.versuche, summe as f64 / n as f64 / 1000.0, laengste as f64 / 1000.0));
}

fn schritte(c: &mut Ctx, bank: &Arc<Bank>) {
    let (Some(mut v), Some(mut b)) = (Vorstellung::neu(), Buehne::neu(bank, 9)) else { return };
    let von = v.s.ort();
    let ziel = von + Vec3::new(-14.0, 0.0, 0.0);
    let mut out = Vec::new();
    let f = v.spiele(vec![Schritt::Gehe { ziel, laufen: false, nah: 0.2 }], 11.0, &mut b, &mut out);
    let weit = (v.s.ort() - von).length();
    let n = b.regie.zahl.schritte as f64;
    c.check(f.is_none() && (n - weit / 0.725).abs() <= 2.0, || format!("{weit:.1} m gegangen, {n} Schritte statt {:.1} ({f:?})", weit / 0.725));
    // running: a round takes 2.9 m
    let vorher = b.regie.zahl.schritte;
    let von = v.s.ort();
    let f = v.spiele(vec![Schritt::Gehe { ziel: von + Vec3::new(14.0, 0.0, -10.0), laufen: true, nah: 0.2 }], 6.0, &mut b, &mut out);
    let weit = (v.s.ort() - von).length();
    let n = (b.regie.zahl.schritte - vorher) as f64;
    c.check(f.is_none() && n > weit / 1.75 && n < weit / 1.0, || format!("{weit:.1} m gelaufen, {n} Schritte ({f:?})"));
    // standing: none
    let vorher = b.regie.zahl.schritte;
    v.spiele(vec![Schritt::Warte(1)], 2.0, &mut b, &mut out);
    c.check(b.regie.zahl.schritte == vorher, || String::from("im Stehen Schritte"));
}

/// a jump as the window will have it (made up here: up with 3.4 m/s, down by gravity), falls from some heights, a step down
fn sprung(c: &mut Ctx, bank: &Arc<Bank>) {
    let Ok(o) = Orte::eingebaut() else { return };
    let ort = o.start.ort;
    // (the energy of the landing, what was counted, the loudest sample)
    let fall = |hoch: f64, v0: f64| -> Option<(f64, Zahlen, f32)> {
        let mut b = Buehne::neu(bank, 21)?;
        let mut out = Vec::new();
        let (mut y, mut v) = (hoch, v0);
        let mut phase = 0.0;
        let mut unten = 0usize;
        for k in 0..200 {
            let t = k as f64 / 60.0;
            let mut luft = None;
            if t > 0.5 && (y > 0.0 || v > 0.0) {
                luft = Some(v);
                v -= 9.81 / 60.0;
                y = (y + v / 60.0).max(0.0);
                unten = out.len();
            }
            // (running all the while)
            phase += 4.0 / 2.9 / 60.0;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            let p = ort + Vec3::new(0.0, y, 0.0);
            let tempo = if luft.is_some() { 4.0 } else { 0.0 };
            let h = Hoerbild { figur: Some((p, phase, tempo)), luft, ..leer(&o, p + Vec3::new(0.0, 1.7, 2.0), Vec3::new(0.0, 0.0, -1.0)) };
            b.bild(&h, &mut out);
        }
        let teil = &out[unten.min(out.len())..(unten + RATE as usize).min(out.len())];
        Some((stark(teil), b.regie.zahl, spitze(&out)))
    };
    let (Some(s), Some(tief), Some(hoch), Some(stufe)) = (fall(0.0, 3.4), fall(0.6, 0.0), fall(3.0, 0.0), fall(0.1, 0.0)) else { return };
    c.check(s.1.spruenge == 1 && s.1.landungen == 1 && s.1.schritte <= 1, || format!("ein Sprung: {:?}", s.1));
    c.check(tief.1.spruenge == 0 && tief.1.landungen == 1 && hoch.1.landungen == 1, || format!("Stürze: {:?}, {:?}", tief.1, hoch.1));
    c.check(hoch.0 > 1.25 * tief.0 && hoch.2 < DECKE, || format!("ein Sturz aus 3 m klingt mit {:.4}, aus 0,6 m mit {:.4}, die lauteste Probe {:.2}", hoch.0, tief.0, hoch.2));
    c.check(stufe.1.landungen == 0 && stufe.1.spruenge == 0, || format!("eine Stufe hinab: {:?}", stufe.1));
    c.note(&format!("Sprung und Landung: aus 0,6 m {:.1} dB, aus 3 m {:.1} dB; ein Sprung {} Absprung, {} Landung", db(tief.0), db(hoch.0), s.1.spruenge, s.1.landungen));
    // in the game: the figure let go 1.2 m above the market lands once
    let (Some(mut v), Some(mut b)) = (Vorstellung::neu(), Buehne::neu(bank, 22)) else { return };
    let mut out = Vec::new();
    v.spiele(vec![Schritt::Warte(1)], 0.5, &mut b, &mut out);
    let vorher = b.regie.zahl.landungen;
    v.s.figur.position.y += 1.2;
    v.s.figur.grounded = false;
    v.spiele(vec![Schritt::Warte(1)], 1.5, &mut b, &mut out);
    c.check(b.regie.zahl.landungen == vorher + 1 && b.regie.zahl.spruenge == 0, || format!("im Spiel aus 1,2 m gefallen: {:?}", b.regie.zahl));
}

fn szenen(c: &mut Ctx, bank: &Arc<Bank>) {
    let mut h = FNV0;
    for (name, _, f) in SZENEN {
        let (v, fehler) = f(bank);
        h = fnv(h, &v);
        let (s, p) = (stark(&v), spitze(&v));
        c.check(fehler.is_none(), || format!("{name}: {}", fehler.clone().unwrap_or_default()));
        c.check(v.iter().all(|x| x.is_finite()) && s > 0.004 && p > 0.05 && p < DECKE, || format!("{name}: Pegel {s:.4}, die lauteste Probe {p:.3}"));
        c.note(&format!("{name}: {:.0} s, Pegel {:.1} dB, die lauteste Probe {p:.2}", v.len() as f64 / 2.0 / RATE as f64, db(s)));
    }
    c.check(h == SUMME_SZENEN, || format!("die Prüfsumme der Szenen ist {h:016x}, nicht {SUMME_SZENEN:016x}"));
    c.note(&format!("klang szenen={h:016x}"));
}

/// decibels (20 log10): by halving, for the notes only
fn db(x: f64) -> f64 {
    let (mut x, mut d) = (x.max(1e-9), 0.0);
    while x < 0.5 {
        x *= 2.0;
        d -= 6.0206;
    }
    // (ln by its series between a half and one)
    let u = (x - 1.0) / (x + 1.0);
    d + 17.3718 * (u + u * u * u / 3.0)
}

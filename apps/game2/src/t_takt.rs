// t_takt -- (2026-12-16) game2 --test takt: even motion (takt.rs).  A display, the window's loop and the cost of the pictures are
// played in numbers, the way before this round (a picture at each turn of the loop, showing the moment it was begun at) beside the
// way now, on displays of 60, 120, 144 and 165 Hz:
//
//   the display shows at each refresh the newest picture the GPU has finished (mailbox).  A picture's error is how much longer or
//   shorter the step of its motion is than the time since the picture before it was first seen: 0, and everything moves evenly.  At
//   a walk (1.4 m/s) a millisecond moves the ground three metres ahead of the eye by 0.3 pixels of 1080 lines.
//   The loop of before wakes at the ticks of Windows' clock (15.6 ms), or, while the mouse moves, at once.
//
// (2026-12-23) After slow pictures it is soon as quick as before (erholung).
// And what Takt promises: never more pictures than refreshes, the step that fits the cost, a missed refresh is not caught up, a clock
// that jumps and a display that changes.

use alloc::format;
use alloc::vec::Vec;

use crate::takt::Takt;
use crate::Ctx;

/// the costs of a picture (us): the CPU's, the GPU's, how much they vary, how often one takes three times as long (one in n)
#[derive(Clone, Copy)]
struct Kosten {
    cpu: f64,
    gpu: f64,
    streut: f64,
    ausreisser: u32,
    /// other programs keep the processor busy: one wake-up in six is late, by up to so much (us)
    spaet: f64,
}

impl Kosten {
    fn verspaetung(&self, z: &mut Zufall) -> f64 {
        if self.spaet > 0.0 && z.zahl() * 6.0 < 1.0 { self.spaet * z.zahl() } else { 0.0 }
    }
}

struct Zufall(u32);

impl Zufall {
    fn zahl(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / u32::MAX as f64
    }
}

/// a picture: the moment it shows, when the GPU had finished it
type Bild = (f64, f64);

/// what the display made of them: the error's root mean square and largest (ms), pictures begun, pictures seen, refreshes
#[derive(Clone, Copy, Debug)]
struct Ergebnis {
    fehler: f64,
    groesster: f64,
    bilder: usize,
    gesehen: usize,
    wechsel: usize,
}

fn zeigen(bilder: &[Bild], periode: f64, phase: f64, ende: f64) -> Ergebnis {
    let mut letztes: Option<(usize, f64)> = None;
    let (mut quadrat, mut groesster, mut gesehen, mut wechsel) = (0.0f64, 0.0f64, 0, 0);
    let mut v = phase;
    let mut naechstes = 0;
    while v < ende {
        // (the first second settles)
        let zaehlt = v > 1e6;
        wechsel += zaehlt as usize;
        let mut da = None;
        while naechstes < bilder.len() && bilder[naechstes].1 <= v {
            da = Some(naechstes);
            naechstes += 1;
        }
        if let Some(k) = da {
            if let (Some((vor, seit)), true) = (letztes, zaehlt) {
                let e = ((bilder[k].0 - bilder[vor].0) - (v - seit)) / 1000.0;
                quadrat += e * e;
                groesster = groesster.max(e.abs());
                gesehen += 1;
            }
            letztes = Some((k, v));
        }
        v += periode;
    }
    Ergebnis { fehler: physics::math::sqrt(quadrat / (gesehen.max(1)) as f64), groesster, bilder: bilder.iter().filter(|b| b.0 > 1e6).count(), gesehen, wechsel }
}

fn kosten(k: &Kosten, z: &mut Zufall) -> (f64, f64) {
    let mal = if k.ausreisser > 0 && z.zahl() * (k.ausreisser as f64) < 1.0 { 3.0 } else { 1.0 };
    let s = |z: &mut Zufall| 1.0 + k.streut * (z.zahl() - 0.5) * 2.0;
    (k.cpu * s(z) * mal, k.gpu * s(z))
}

/// the way before: each turn of the loop a picture of its own moment; maus: something wakes the loop all the time
fn vorher(k: &Kosten, maus: bool, sekunden: f64, z: &mut Zufall) -> Vec<Bild> {
    const UHR: f64 = 15_625.0;
    let (mut t, mut gpu_frei) = (0.0f64, 0.0f64);
    let mut b = Vec::new();
    while t < sekunden * 1e6 {
        let (cpu, gpu) = kosten(k, z);
        let ab = t + cpu;
        let fertig = ab.max(gpu_frei) + gpu;
        b.push((t, fertig));
        // (two pictures in flight: the third waits for the first)
        let frei = if b.len() >= 2 { b[b.len() - 2].1 } else { 0.0 };
        gpu_frei = fertig;
        let wach = ab.max(frei);
        t = if maus { wach + 1_000.0 * z.zahl() + 200.0 } else { ((wach + 1_000.0) / UHR) as u64 as f64 * UHR + UHR };
        t += k.verspaetung(z);
    }
    b
}

/// the way now
fn jetzt(k: &Kosten, periode: f64, phase: f64, bekannt: bool, sekunden: f64, z: &mut Zufall) -> (Vec<Bild>, Takt) {
    let mut takt = Takt::default();
    takt.anzeige(periode, if bekannt { phase + 3.0 * periode } else { 0.0 });
    let (mut t, mut gpu_frei) = (1.0f64, 0.0f64);
    let mut b: Vec<Bild> = Vec::new();
    while t < sekunden * 1e6 {
        match takt.faellig(t as u64) {
            Some(zeigt) => {
                let (cpu, gpu) = kosten(k, z);
                let ab = t + cpu;
                let fertig = ab.max(gpu_frei) + gpu;
                let frei = if b.len() >= 2 { b[b.len() - 2].1 } else { 0.0 };
                b.push((zeigt as f64, fertig));
                gpu_frei = fertig;
                takt.gebraucht(cpu, gpu);
                t = ab.max(frei) + 100.0;
            }
            // (the loop wakes on time, in whole ms and a little late; now and then the mouse wakes it before)
            None => t += takt.warten(t as u64) as f64 * 1_000.0 * if z.zahl() < 0.2 { 0.4 } else { 1.0 } + 400.0 * z.zahl() + 20.0 + k.verspaetung(z),
        }
    }
    (b, takt)
}

/// a game played for a while: what a picture costs besides the game's ticks (us), each tick of the time it moves on by, the GPU; how long it is
/// slow at first (s) and by how much; slow pictures in a row (their number, how many times as long) every so many seconds
#[derive(Clone, Copy)]
struct Verlauf {
    bild: f64,
    takt: f64,
    gpu: f64,
    /// the GPU takes so many times as long while it has little to do (its clock goes down)
    faul: f64,
    anfang: (f64, f64),
    stocken: (usize, f64),
    alle: f64,
    /// the processor is full of other work: this share of the pictures takes so many times as long, at most
    last: (f64, f64),
}

/// -> pictures a second in each second; ohne: each begun as soon as there is room for it, as many as the machine can draw
fn spielen(v: &Verlauf, periode: f64, sekunden: usize, z: &mut Zufall) -> Vec<u32> {
    spielen_mit(v, periode, sekunden, z, false)
}

fn spielen_mit(v: &Verlauf, periode: f64, sekunden: usize, z: &mut Zufall, ohne: bool) -> Vec<u32> {
    let mut takt = Takt::default();
    takt.grenze(crate::takt::GENUG);
    takt.anzeige(periode, 1_000.0);
    let mut je = alloc::vec![0u32; sekunden];
    let (mut t, mut gpu_frei, mut gesehen, mut akku) = (1.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut fertig: Vec<f64> = Vec::new();
    let (mut langsam, mut naechstes) = (0, v.alle);
    let (mut lief, mut vor) = (0.0f64, 0.0f64);
    while t < sekunden as f64 * 1e6 {
        let Some(zeigt) = takt.faellig(t as u64).or(ohne.then_some(t as u64)) else {
            t += takt.warten(t as u64) as f64 * 1_000.0 + 200.0 * z.zahl();
            continue;
        };
        if v.alle > 0.0 && t > naechstes * 1e6 {
            (langsam, naechstes) = (v.stocken.0, naechstes + v.alle);
        }
        // the ticks up to the moment shown, eight at most as in the game
        akku += (zeigt as f64 - gesehen).min(250_000.0);
        gesehen = zeigt as f64;
        let n = ((akku * 60.0 / 1e6) as u32).min(8);
        akku = if n == 8 { 0.0 } else { akku - n as f64 * 1e6 / 60.0 };
        let s = (0.9 + 0.2 * z.zahl()) * if t < v.anfang.0 * 1e6 { v.anfang.1 } else if langsam > 0 { v.stocken.1 } else { 1.0 };
        let s = if z.zahl() < v.last.0 { s * (1.0 + (v.last.1 - 1.0) * z.zahl()) } else { s };
        langsam = langsam.saturating_sub(1);
        let spiel = n as f64 * v.takt * s;
        let ab = t + v.bild * s + spiel;
        // (its clock follows how busy it was with the last picture)
        let gpu = v.gpu * (0.95 + 0.1 * z.zahl()) * if fertig.len() > 2 && lief / (t - vor).max(1.0) > 0.5 { 1.0 } else { v.faul };
        (lief, vor) = (gpu, t);
        let ende = ab.max(gpu_frei) + gpu;
        let frei = if fertig.len() >= 2 { fertig[fertig.len() - 2] } else { 0.0 };
        (gpu_frei, je[((t * 1e-6) as usize).min(sekunden - 1)]) = (ende, je[((t * 1e-6) as usize).min(sekunden - 1)] + 1);
        fertig.push(ende);
        takt.gebraucht_mit(ab - t, gpu, spiel, n);
        t = ab.max(frei) + 100.0;
    }
    je
}

/// (2026-12-23, the user: nearly unplayable, everything smeared) the window drew 13 pictures a second on a machine that can draw 55: some slow
/// pictures (what came in after loading, a build beside the game) sent the step up to its limit, and down it went by one every 90 pictures
fn erholung(c: &mut Ctx, z: &mut Zufall) {
    let ruhig = Verlauf { bild: 6_000.0, takt: 1_000.0, gpu: 8_600.0, faul: 1.0, anfang: (0.0, 1.0), stocken: (0, 1.0), alle: 0.0, last: (0.0, 1.0) };
    for hz in [60.0, 144.0, 165.0] {
        let soll = *spielen(&ruhig, 1e6 / hz, 8, z).last().unwrap_or(&0) as f64;
        c.check(soll > 50.0, || format!("{hz} Hz: ein ruhiges Spiel mit {soll} Bildern je Sekunde"));
        // the first two seconds after loading are slow
        let je = spielen(&Verlauf { anfang: (2.0, 12.0), ..ruhig }, 1e6 / hz, 12, z);
        let ab = je.iter().position(|n| *n as f64 >= 0.9 * soll).unwrap_or(99);
        c.note(&format!("{hz} Hz: zwei langsame Sekunden nach dem Laden, Bilder je Sekunde {je:?} (ruhig {soll})"));
        c.check(ab <= 4, || format!("{hz} Hz: nach zwei langsamen Sekunden erst in Sekunde {ab} wieder so viele Bilder wie sonst ({soll}): {je:?}"));
        // six slow ones every three seconds: what is streamed in
        let je = spielen(&Verlauf { stocken: (6, 5.0), alle: 3.0, ..ruhig }, 1e6 / hz, 16, z);
        let mittel = je[4..].iter().sum::<u32>() as f64 / (je.len() - 4) as f64;
        c.note(&format!("{hz} Hz: alle 3 s sechs langsame Bilder: im Mittel {mittel:.1} je Sekunde (ruhig {soll}): {je:?}"));
        c.check(mittel > 0.68 * soll, || format!("{hz} Hz: alle 3 s sechs langsame Bilder, im Mittel {mittel:.1} je Sekunde statt {soll}: {je:?}"));
        // the game's ticks cost a lot: fewer pictures make each of them dearer, that is no reason to stay with few
        let teuer = Verlauf { bild: 9_000.0, takt: 3_500.0, gpu: 9_000.0, anfang: (2.0, 8.0), ..ruhig };
        let je = spielen(&teuer, 1e6 / hz, 14, z);
        c.note(&format!("{hz} Hz: teure Schritte des Spiels: {je:?}"));
        // a machine full of other work (measured in the window on 2026-12-23: the scene 11 ms, a tick 3.5, now and then a picture of 60 to 90 ms)
        for (anteil, bis) in [(0.12, 5.0), (0.2, 6.0)] {
            let voll = Verlauf { bild: 11_000.0, takt: 3_500.0, gpu: 10_000.0, anfang: (2.0, 4.0), last: (anteil, bis), ..ruhig };
            let (mut je, mut kann) = (alloc::vec![0.0f64; 16], 0.0);
            for _ in 0..12 {
                for (a, b) in je.iter_mut().zip(spielen(&voll, 1e6 / hz, 16, z)) {
                    *a += b as f64 / 12.0;
                }
                kann += spielen_mit(&voll, 1e6 / hz, 16, z, true)[4..].iter().sum::<u32>() as f64 / (12.0 * 12.0);
            }
            let mittel = je[4..].iter().sum::<f64>() / (je.len() - 4) as f64;
            let zeile = je.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" ");
            c.note(&format!("{hz} Hz: ein Rechner voller Arbeit, {:.0} % der Bilder bis {bis}-mal so lang: {mittel:.1} je Sekunde, ohne Takt {kann:.1}: {zeile}", anteil * 100.0));
            // (even pictures are fewer than all it can draw: against the display's rate that lies below that)
            let stufe = (1..20).map(|n| hz / n as f64).find(|r| *r <= kann).unwrap_or(kann);
            c.check(mittel > 0.62 * stufe, || format!("{hz} Hz: ein Rechner voller Arbeit ({anteil}, {bis}): im Mittel {mittel:.1} Bilder je Sekunde, ohne Takt {kann:.1}: {zeile}"));
        }
        let faul = spielen(&Verlauf { gpu: 9_500.0, faul: 1.6, anfang: (2.0, 12.0), ..ruhig }, 1e6 / hz, 16, z);
        c.note(&format!("{hz} Hz: eine GPU, die ihren Takt senkt, wenn sie wenig zu tun hat: {faul:?}"));
        c.check(faul[6..].iter().sum::<u32>() as f64 / (faul.len() - 6) as f64 > 45.0, || format!("{hz} Hz: eine GPU, die ihren Takt senkt: {faul:?}"));
        let letzte = je[5..].iter().sum::<u32>() as f64 / (je.len() - 5) as f64;
        c.check(letzte > if hz == 60.0 { 27.0 } else { 45.0 }, || format!("{hz} Hz: teure Schritte des Spiels, es bleibt bei {letzte:.1} Bildern je Sekunde: {je:?}"));
    }
}

pub fn run(c: &mut Ctx) {
    let mut z = Zufall(0x2545_F491);
    erholung(c, &mut Zufall(0x1F12_3BB5));
    let sekunden = if c.quick { 6.0 } else { 20.0 };
    // the town on the RTX 2070 SUPER, a weaker machine, a light scene, the town while the processor is busy with something else,
    // a GPU that changes its clock
    for (name, k) in [("die Stadt", Kosten { cpu: 3_000.0, gpu: 8_000.0, streut: 0.15, ausreisser: 400, spaet: 0.0 }), ("schwache GPU", Kosten { cpu: 5_000.0, gpu: 14_500.0, streut: 0.1, ausreisser: 0, spaet: 0.0 }),
                      ("leicht", Kosten { cpu: 1_200.0, gpu: 1_800.0, streut: 0.2, ausreisser: 0, spaet: 0.0 }),
                      ("die Stadt unter Last", Kosten { cpu: 3_000.0, gpu: 8_000.0, streut: 0.15, ausreisser: 0, spaet: 12_000.0 }),
                      ("leicht unter Last", Kosten { cpu: 1_200.0, gpu: 1_800.0, streut: 0.2, ausreisser: 0, spaet: 12_000.0 }),
                      ("die Stadt, GPU schwankt", Kosten { cpu: 2_500.0, gpu: 7_000.0, streut: 0.25, ausreisser: 0, spaet: 0.0 }),
                      ("die Stadt, GPU schwankt stark", Kosten { cpu: 2_500.0, gpu: 7_000.0, streut: 0.45, ausreisser: 0, spaet: 0.0 })] {
        for hz in [60.0, 120.0, 143.9, 165.0] {
            let periode = 1e6 / hz;
            let phase = periode * z.zahl();
            let ende = sekunden * 1e6;
            let a = zeigen(&vorher(&k, false, sekunden, &mut z), periode, phase, ende);
            let m = zeigen(&vorher(&k, true, sekunden, &mut z), periode, phase, ende);
            let (b, takt) = jetzt(&k, periode, phase, true, sekunden, &mut z);
            let j = zeigen(&b, periode, phase, ende);
            c.note(&format!("{name}, {hz:.0} Hz: vorher {:.2} ms daneben (größter {:.1}), mit der Maus {:.2} ({:.1}); jetzt {:.2} ({:.1}), jeder {}. Wechsel, {:.0} Bilder/s",
                            a.fehler, a.groesster, m.fehler, m.groesster, j.fehler, j.groesster, takt.teiler, j.bilder as f64 / (sekunden - 1.0)));
            // (the town's one picture in 400 that takes three times as long misses its refresh whatever one does: that alone is 0.6 ms)
            // (and where the loop wakes late, some pictures are late whatever one does: better than before, at the full number of pictures)
            // (costs that vary by more than a refresh: some pictures are ready before the refresh ahead of theirs; no worse than before)
            let (hoechstens, anteil, ohne_uhr) = if k.spaet > 0.0 { (2.4, 0.6, 1.0) } else if k.streut > 0.4 { (4.0, 0.95, 1.05) } else { (0.95, 0.35, 0.8) };
            c.check(j.fehler < hoechstens, || format!("{name}, {hz} Hz: die Bewegung ist um {:.2} ms je Bild ungleich (höchstens {hoechstens})", j.fehler));
            c.check(j.fehler < anteil * a.fehler.max(m.fehler).max(1.0), || format!("{name}, {hz} Hz: {:.2} ms, vorher {:.2} und {:.2}", j.fehler, a.fehler, m.fehler));
            c.check(j.bilder <= j.wechsel + 2, || format!("{name}, {hz} Hz: {} Bilder für {} Wechsel", j.bilder, j.wechsel));
            c.check(j.gesehen + j.bilder / 50 + 2 >= j.bilder, || format!("{name}, {hz} Hz: von {} Bildern sah man {}", j.bilder, j.gesehen));
            // the step fits the cost: not more than one refresh slower than it must be
            let muss = (k.cpu.max(k.gpu) / periode) as u32 + 1;
            c.check(takt.teiler >= muss && takt.teiler <= muss + 1, || format!("{name}, {hz} Hz: jeder {}. Wechsel, nötig ist jeder {muss}.", takt.teiler));
            // a display whose moments nobody knows: how the pictures' completion lies to its refreshes is luck (takt.rs), so the
            // mean over sixteen places of them
            let (mut u, mut v) = (0.0, 0.0);
            for i in 0..16 {
                let ph = periode * (i as f64 + 0.5) / 16.0;
                u += zeigen(&jetzt(&k, periode, ph, false, 6.0, &mut z).0, periode, ph, 6e6).fehler / 16.0;
                v += zeigen(&vorher(&k, false, 6.0, &mut z), periode, ph, 6e6).fehler / 16.0;
            }
            c.note(&format!("{name}, {hz:.0} Hz, Anzeige ohne Uhr: {u:.2} ms im Mittel über ihre Lage, vorher {v:.2}"));
            c.check(u < ohne_uhr * v, || format!("{name}, {hz} Hz, Anzeige ohne Uhr: {u:.2} ms, vorher {v:.2}"));
        }
    }
    // (S35) the window's bound: the display's rate, or the half, the third of it, and what --rate asks for
    for (hz, grenze, soll) in [(60.0, 80.0, 60.0), (59.94, 80.0, 59.94), (75.0, 80.0, 75.0), (100.0, 80.0, 50.0), (120.0, 80.0, 60.0), (144.0, 80.0, 72.0), (165.0, 80.0, 82.5), (240.0, 80.0, 80.0),
                              // ((2026-12-22) a display says its own number, not the round one; 170 Hz has no rate near the bound)
                              (164.83, 80.0, 82.415), (165.08, 80.0, 82.54), (143.86, 80.0, 71.93), (170.0, 80.0, 56.667), (165.0, 60.0, 55.0),
                              (144.0, 0.0, 144.0), (144.0, 30.0, 28.8), (60.02, 60.0, 60.02), (60.0, f64::NAN, 60.0)] {
        let mut t = Takt::default();
        t.grenze(grenze);
        t.anzeige(1e6 / hz, 1_000.0);
        let (mut now, mut n) = (2_000u64, 0u32);
        while now < 10_002_000 {
            if t.faellig(now).is_some() {
                n += 1;
                t.gebraucht(800.0, 1_500.0);
                now += 900;
            }
            now += (t.warten(now) as u64 * 1000).min(1_300);
        }
        c.check((n as f64 / 10.0 - soll).abs() < 0.02 * soll, || format!("Anzeige {hz} Hz, höchstens {grenze}: {} Bilder je Sekunde, {soll} erwartet", n as f64 / 10.0));
    }
    // one long hitch: the pictures go on from the refresh after it, none twice, none in a burst
    let mut t = Takt::default();
    t.anzeige(1e6 / 60.0, 1_000.0);
    let mut now = 5_000u64;
    let mut gezeigt: Vec<u64> = Vec::new();
    for k in 0..200 {
        if let Some(x) = t.faellig(now) {
            gezeigt.push(x);
            t.gebraucht(2_000.0, 4_000.0);
            now += if k == 100 { 250_000 } else { 2_200 };
        }
        now += t.warten(now) as u64 * 1000;
    }
    let schritte: Vec<f64> = gezeigt.windows(2).map(|w| (w[1] - w[0]) as f64 * 60.0 / 1e6).collect();
    let ganze = schritte.iter().all(|s| (s - (s + 0.5) as u64 as f64).abs() < 0.01 && *s > 0.9);
    let lange = schritte.iter().filter(|s| **s > 1.5).count();
    c.check(ganze, || format!("Schritte, die keine ganzen Wechsel sind: {schritte:?}"));
    c.check(lange <= 3, || format!("nach einem Hänger {lange} lange Schritte"));
    // a clock that jumps back, another display, nonsense
    let mut vorher = None;
    let mut now = 1_000u64;
    while vorher.is_none() && now < 200_000 {
        vorher = t.faellig(now);
        now += 1_000;
    }
    c.check(vorher.is_some_and(|x| x < 60_000), || format!("nach einem Sprung der Uhr: {vorher:?}"));
    t.anzeige(1e6 / 165.0, 0.0);
    c.check((t.periode() - 6060.6).abs() < 1.0 && t.teiler == 1, || format!("eine andere Anzeige: {} us", t.periode()));
    t.anzeige(f64::NAN, 5.0);
    t.anzeige(0.0, 5.0);
    c.check((t.periode() - 6060.6).abs() < 1.0, || format!("Unsinn ändert nichts: {} us", t.periode()));
    c.check((1..=50).contains(&t.warten(u64::MAX / 4)) && (1..=50).contains(&t.warten(0)), || format!("warten: 1 bis 50 ms"));
}

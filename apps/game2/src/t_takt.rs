// t_takt -- (2026-12-16) game2 --test takt: even motion (takt.rs).  A display, the window's loop and the cost of the pictures are
// played in numbers, the way before this round (a picture at each turn of the loop, showing the moment it was begun at) beside the
// way now, on displays of 60, 120, 144 and 165 Hz:
//
//   the display shows at each refresh the newest picture the GPU has finished (mailbox).  A picture's error is how much longer or
//   shorter the step of its motion is than the time since the picture before it was first seen: 0, and everything moves evenly.  At
//   a walk (1.4 m/s) a millisecond moves the ground three metres ahead of the eye by 0.3 pixels of 1080 lines.
//   The loop of before wakes at the ticks of Windows' clock (15.6 ms), or, while the mouse moves, at once.
//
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

pub fn run(c: &mut Ctx) {
    let mut z = Zufall(0x2545_F491);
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

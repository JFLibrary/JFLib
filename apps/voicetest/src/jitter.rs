// jitter -- packets through networks of every kind: in order, with losses, late, in bursts; pauses; nonsense

use alloc::format;
use alloc::vec::Vec;

use voice::jitter::{Jitter, Packet, Slot};

use crate::{Noise, T};

const MS: u64 = 1_000_000;

/// n packets of one spurt, one every 20 ms, each after delay(i) ms (None: lost) -> what is played every 20 ms
fn play(j: &mut Jitter, from_ms: u64, seq: u16, n: u16, mut delay: impl FnMut(u16) -> Option<u64>) -> Vec<Slot> {
    let mut come: Vec<(u64, u16)> = (0..n).filter_map(|i| Some((from_ms + i as u64 * 20 + delay(i)?, i))).collect();
    come.sort_unstable();
    let mut out = Vec::new();
    let mut next = 0;
    for k in 0..n as u64 + 40 {
        let now = from_ms + k * 20 + 3;
        while let Some(&(at, i)) = come.get(next).filter(|c| c.0 <= now) {
            j.push(Packet { seq: seq.wrapping_add(i), first: i == 0, last: i + 1 == n, data: alloc::vec![i as u8] }, at * MS);
            next += 1;
        }
        out.push(j.pull());
    }
    out
}

fn heard(slots: &[Slot]) -> Vec<u8> {
    slots.iter().filter_map(|s| if let Slot::Packet(d) = s { Some(d[0]) } else { None }).collect()
}

fn count(slots: &[Slot], what: &Slot) -> usize {
    slots.iter().filter(|s| *s == what).count()
}

pub fn run(t: &mut T) {
    // a packet far ahead in the same counting (a voice the relay let through again): six covered, then it plays
    let mut j = Jitter::new(1, 1);
    j.push(Packet { seq: 0, first: true, last: false, data: alloc::vec![0] }, 0);
    let first = j.pull();
    j.push(Packet { seq: 249, first: false, last: false, data: alloc::vec![249] }, 40 * MS);
    let after: Vec<Slot> = (0..10).map(|_| j.pull()).collect();
    let covered = after.iter().take_while(|s| **s == Slot::Lost).count();
    t.check(first == Slot::Packet(alloc::vec![0]) && covered <= 6 && heard(&after) == [249], &format!("jitter: a packet far ahead waits behind {covered} covered ones, not seconds of them"));
    // a spurt's last packet is never dropped to catch up: the next spurt begins anew
    let mut j = Jitter::new(1, 1);
    j.push(Packet { seq: 0, first: true, last: false, data: alloc::vec![0] }, 0);
    j.pull();
    j.push(Packet { seq: 1, first: false, last: true, data: alloc::vec![1] }, 0);
    for s in 3..10u16 {
        j.push(Packet { seq: s, first: false, last: false, data: alloc::vec![s as u8] }, 0);
    }
    let out: Vec<Slot> = (0..12).map(|_| j.pull()).collect();
    t.check(heard(&out).first() == Some(&1), &format!("jitter: the packet that ends a spurt is played, not dropped to catch up ({:?})", heard(&out)));
    let order = |v: &[u8]| v.iter().enumerate().all(|(i, &d)| d == i as u8);
    // (seq wraps on the way)
    let mut j = Jitter::new(1, 15);
    let out = play(&mut j, 1000, 65_500, 200, |_| Some(30));
    t.check(heard(&out).len() == 200 && order(&heard(&out)) && count(&out, &Slot::Lost) == 0, "jitter: a steady network: every packet, in order, nothing covered");
    t.check(j.delay() <= 2 && !j.talking(), &format!("jitter: ... with {} packets of delay, over with the last one", j.delay()));

    // pauses of any length between spurts are no lateness and no loss
    let mut j = Jitter::new(2, 15);
    let (mut from, mut seq, mut all, mut lost) = (0u64, 0u16, 0, 0);
    for pause in [30u64, 100, 400, 1500, 9000, 60] {
        let out = play(&mut j, from, seq, 50, |_| Some(25));
        (all, lost) = (all + heard(&out).len(), lost + count(&out, &Slot::Lost));
        (from, seq) = (from + 90 * 20 + pause, seq + 50);
    }
    t.check(all == 300 && lost == 0 && j.delay() == 2, &format!("jitter: six spurts with pauses: {all} packets, {lost} covered, {} of delay", j.delay()));

    let mut j = Jitter::new(2, 15);
    let out = play(&mut j, 0, 7, 300, |i| (i % 10 != 5).then_some(25));
    t.check(count(&out, &Slot::Lost) == 30 && j.stats.played == 270 && j.stats.lost == 30, "jitter: every tenth packet lost: each covered once");

    let mut r = Noise::new(9);
    let mut j = Jitter::new(2, 15);
    let out = play(&mut j, 0, 0, 250, |_| Some(20 + r.below(70) as u64));
    let bad = j.stats.lost + j.stats.late;
    let rising = heard(&out).windows(2).all(|w| w[0] < w[1]);
    t.check((3..=6).contains(&j.delay()) && rising && bad < 25, &format!("jitter: up to 70 ms late: {} packets of delay, in order, {} covered, {} too late", j.delay(), j.stats.lost, j.stats.late));

    // a stall: 600 ms nothing, then everything at once
    let mut j = Jitter::new(2, 15);
    let out = play(&mut j, 0, 0, 250, |i| Some(if (100..130).contains(&i) { 20 + (130 - i as u64) * 20 } else { 20 }));
    let idle_in_spurt = out[10..240].iter().filter(|s| **s == Slot::Idle).count();
    t.check(heard(&out).last() == Some(&249) && idle_in_spurt < 30 && j.stats.lost < 10 && j.stats.skipped < 30, &format!("jitter: a stall of 600 ms: the rest is heard ({} skipped, {} covered)", j.stats.skipped, j.stats.lost));
    let mut j = Jitter::new(2, 8);
    (0..40u16).for_each(|i| j.push(Packet { seq: i, first: i == 0, last: false, data: Vec::new() }, 1000 * MS));
    let first = [j.pull(), j.pull()].iter().all(|s| matches!(s, Slot::Packet(_)));
    t.check(first && j.queued() <= j.delay() + 4, &format!("jitter: 40 packets at once: {} wait", j.queued()));

    // a spurt whose last packet is lost, the next one soon after
    let mut j = Jitter::new(2, 15);
    let slots: Vec<Slot> = (0..40u16)
        .map(|i| {
            if i < 10 {
                j.push(Packet { seq: i, first: i == 0, last: false, data: alloc::vec![i as u8] }, i as u64 * 20 * MS);
            }
            j.pull()
        })
        .collect();
    t.check(heard(&slots).len() == 10 && count(&slots, &Slot::Lost) == 6 && !j.talking(), "jitter: an end that was lost: covered six times, then over");

    // twice, out of order, after its turn
    let mut j = Jitter::new(3, 15);
    for seq in [1u16, 0, 2, 1, 3] {
        j.push(Packet { seq, first: seq == 0, last: false, data: alloc::vec![seq as u8] }, 0);
    }
    let slots: Vec<Slot> = (0..4).map(|_| j.pull()).collect();
    j.push(Packet { seq: 2, first: false, last: false, data: Vec::new() }, 80 * MS);
    t.check(heard(&slots) == [0, 1, 2, 3] && j.stats.duplicates == 1 && j.stats.late == 1, "jitter: a duplicate and a late one are dropped, the order is restored");

    // the same after the spurt is over: no crumb of it in the silence, and the next one plays
    let mut j = Jitter::new(1, 15);
    let packet = |seq: u16, first, last| Packet { seq, first, last, data: alloc::vec![seq as u8] };
    (0..5u16).for_each(|i| j.push(packet(i, i == 0, i == 4), 0));
    let spurt: Vec<Slot> = (0..8).map(|_| j.pull()).collect();
    j.push(packet(4, false, true), 160 * MS);
    j.push(packet(2, false, false), 170 * MS);
    let silence: Vec<Slot> = (0..4).map(|_| j.pull()).collect();
    (5..8u16).for_each(|i| j.push(packet(i, i == 5, i == 7), 260 * MS));
    let next: Vec<Slot> = (0..6).map(|_| j.pull()).collect();
    t.check(
        heard(&spurt) == [0, 1, 2, 3, 4] && count(&silence, &Slot::Idle) == 4 && heard(&next) == [5, 6, 7] && j.stats.late == 2 && j.stats.duplicates == 0,
        &format!("jitter: packets that come late or twice after the end of their spurt are not played ({:?}, {:?})", heard(&silence), heard(&next)),
    );
    // a speaker who counts anew (he came back) is heard: at once where the count is far off, else after a second
    (0..3u16).for_each(|i| j.push(packet(i, i == 0, i == 2), 1300 * MS));
    let back: Vec<Slot> = (0..6).map(|_| j.pull()).collect();
    t.check(heard(&back) == [0, 1, 2], &format!("jitter: ... a speaker who counts anew a second later is ({:?})", heard(&back)));

    // strangers
    let mut j = Jitter::new(1, 8);
    let (mut most, n) = (0, if t.quick { 20_000 } else { 200_000 });
    for k in 0..n {
        let p = Packet { seq: r.next() as u16 >> r.below(16), first: r.below(9) == 0, last: r.below(9) == 0, data: Vec::new() };
        // (a clock that jumps, too)
        j.push(p, if r.below(50) == 0 { r.next() as u64 * MS } else { k * 7 * MS });
        if r.below(3) == 0 {
            j.pull();
        }
        most = most.max(j.queued());
    }
    t.check(most <= 64 && j.delay() <= 8, &format!("jitter: {n} packets of nonsense: at most {most} wait, {} of delay", j.delay()));
}

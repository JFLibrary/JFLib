// stoppuhr -- (2026-12-24, LEISTUNG_PLAN D1) what a picture of the window is made of, part by part: --mitschnitt turns it on, and then the app
// and the scene say at the end of each of their parts what it was.  Off, a call costs the look at a flag.
//
//   beginn()        a picture begins (the window's thread; App2::takten)
//   runde(name)     the time since the last call goes to `name`; the same name again adds to it (a picture has several ticks)
//   weiter()        the time since the last call goes to nobody
//   dazu(name, us)  a part measured elsewhere, inside of one of these (render3d's own)
//   nimm()          the picture's parts, in the order they first came
//   probe()         the same small piece of work, timed: a core whose clock is down, or whose time others take, needs longer for it

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use alloc::vec::Vec;

use rt::sync::SpinLock;

static AN: AtomicBool = AtomicBool::new(false);
static BILD: SpinLock<(u64, Vec<(&'static str, u32)>)> = SpinLock::new((0, Vec::new()));

pub fn anstellen() {
    AN.store(true, Relaxed);
}

pub fn an() -> bool {
    AN.load(Relaxed)
}

pub fn beginn() {
    if an() {
        let mut b = BILD.lock();
        b.0 = plat::time_us();
        b.1.clear();
    }
}

pub fn runde(name: &'static str) {
    if an() {
        let jetzt = plat::time_us();
        let mut b = BILD.lock();
        let us = jetzt.saturating_sub(core::mem::replace(&mut b.0, jetzt)) as u32;
        zu(&mut b.1, name, us);
    }
}

pub fn weiter() {
    if an() {
        BILD.lock().0 = plat::time_us();
    }
}

pub fn dazu(name: &'static str, us: u32) {
    if an() {
        zu(&mut BILD.lock().1, name, us);
    }
}

pub fn nimm() -> Vec<(&'static str, u32)> {
    if an() { core::mem::take(&mut BILD.lock().1) } else { Vec::new() }
}

fn zu(v: &mut Vec<(&'static str, u32)>, name: &'static str, us: u32) {
    match v.iter_mut().find(|x| x.0 == name) {
        Some(x) => x.1 += us,
        None => v.push((name, us)),
    }
}

/// a chain of 60000 multiplications, each waiting for the one before: about 50 us on a core at 3.7 to 4.8 GHz
pub fn probe() {
    if an() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..60_000 {
            x = x.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 1;
        }
        core::hint::black_box(x);
        runde("probe");
    }
}

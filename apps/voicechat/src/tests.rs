// tests -- voicechat --test room: two people in one room on localhost, with the microphone jfgui_AUDIO_INPUT names
// (silence in the tests) and without loudspeakers; exit code = failures

use alloc::format;

use plat::net::{IpAddr, SocketAddr};
use voice::Talk;

use crate::room::Room;

/// wait until it is so, 5 s at most
fn until(mut done: impl FnMut() -> bool) -> bool {
    (0..500).any(|_| {
        let d = done();
        if !d {
            plat::sleep_ms(10);
        }
        d
    })
}

pub fn run() -> i32 {
    let mut failures = 0;
    let mut check = |ok: bool, name: &str| {
        failures += !ok as i32;
        plat::write_stdout(format!("{} {name}\n", if ok { "PASS" } else { "FAIL" }).as_bytes());
    };
    let any = SocketAddr::new(IpAddr::LOCALHOST_V4, 0);
    let Ok(alice) = Room::open(any, true, "Alice", true) else {
        check(false, "room: opened");
        return failures;
    };
    let Some(bob) = alice.addr().and_then(|a| Room::open(a, false, "Bob", true).ok()) else {
        check(false, "room: joined");
        return failures;
    };
    let both = |r: &Room| ["Alice", "Bob"].iter().all(|n| r.lock().people.iter().any(|p| p.1 == *n));
    check(until(|| both(&alice) && both(&bob)), "room: both see each other");
    let number = bob.lock().me;
    check(number != alice.lock().me, "room: each has a number");
    let hears = |r: &Room| r.lock().chat.speakers().any(|s| s.peer == number && s.speaking);
    check(bob.lock().mic().is_none(), "room: nobody talks: the microphone was not opened");
    bob.lock().chat.talk(true);
    check(until(|| hears(&alice)) && bob.lock().mic().is_some(), "room: the key is held: Alice sees Bob speak");
    bob.lock().chat.talk(false);
    check(until(|| !hears(&alice)) && bob.lock().mic() == Some(Ok(plat::audio::CaptureState::Paused)), "room: let go: silent, the microphone stands still");
    bob.lock().chat.set_mode(Talk::Open);
    check(until(|| hears(&alice)), "room: an open microphone");
    alice.lock().chat.mute(number, true);
    check(until(|| !hears(&alice)), "room: muted by Alice");
    drop(bob);
    check(until(|| alice.lock().people.len() == 1), "room: Bob left");
    plat::write_stdout(format!("voicechat: {failures} failure(s)\n").as_bytes());
    failures
}

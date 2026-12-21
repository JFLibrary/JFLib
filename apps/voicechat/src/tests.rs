// tests -- voicechat --test room: two people in one room on localhost, with the microphone jfgui_AUDIO_INPUT names
// (silence in the tests) and without loudspeakers; the host's key; exit code = failures

use alloc::format;
use alloc::string::String;

use plat::net::{IpAddr, SocketAddr};
use voice::Talk;

use crate::room::{BadDoor, Door, Room, next_number};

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
    let Ok(alice) = Room::open(Door::Host(any), "Alice", true) else {
        check(false, "room: opened");
        return failures;
    };
    let invitation = alice.invitation().unwrap_or_default();
    let Some(bob) = Door::parse(&invitation).ok().and_then(|d| Room::open(d, "Bob", true).ok()) else {
        check(false, "room: joined");
        return failures;
    };
    let both = |r: &Room| ["Alice", "Bob"].iter().all(|n| r.lock().people.iter().any(|p| p.1 == *n));
    let both_here = |r: &Room| until(|| r.lock().people.len() == 2);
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
    // the key: another one is another host; the address alone still gets in
    let (addr, key) = invitation.split_once('#').unwrap_or_default();
    check(key.len() == 64 && matches!(Door::parse(&invitation), Ok(Door::Join(a, Some(_))) if Some(a) == alice.addr()), "room: the invitation is the address and the key");
    let mut wrong = String::from(key);
    let last = wrong.pop();
    wrong.push(if last == Some('0') { '1' } else { '0' });
    let stranger = Door::parse(&format!("{addr}#{wrong}")).ok().and_then(|d| Room::open(d, "Carol", true).ok());
    let told = stranger.as_ref().is_some_and(|s| until(|| s.lock().stranger));
    check(told && alice.lock().people.len() == 1 && stranger.is_some_and(|s| s.lock().chat.status().is_none()), "room: a host without the key is not talked to");
    let plain = Door::parse(addr).ok().and_then(|d| Room::open(d, "Dave", true).ok());
    check(plain.as_ref().is_some_and(both_here), "room: the address without a key gets in, too");
    let bad = [format!("{addr}#"), format!("{addr}#{}", key.get(1..).unwrap_or("")), format!("{addr}#{key}0"), format!("{addr}#{}", "g".repeat(64))];
    check(bad.iter().all(|b| Door::parse(b) == Err(BadDoor::Key)) && Door::parse("nowhere#").is_err(), "room: a key that is none is refused, not left out");
    // a room on every address is joined at this computer's own, in both families
    let every = |s: &str| SocketAddr::parse(s).and_then(|a| Room::open(Door::Host(a), "Eve", true).ok()).map(|r| until(|| r.lock().people.len() == 1));
    check(every("0.0.0.0:0") == Some(true), "room: open on every address");
    // (a machine without IPv6 cannot open the second one)
    check(every("[::]:0") != Some(false), "room: ... of IPv6");
    // numbers wrap around, over those of people who are still here
    let some = next_number(u16::MAX - 1, |n| [u16::MAX, 0, 1].contains(&n));
    check(some == Some(2) && next_number(7, |_| false) == Some(8) && next_number(7, |_| true).is_none(), "room: a number in use is not given twice");
    plat::write_stdout(format!("voicechat: {failures} failure(s)\n").as_bytes());
    failures
}

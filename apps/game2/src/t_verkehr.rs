// t_verkehr -- the group verkehr: (wave 5) the traffic and the tram
//
// (the seam only: wave 5's agent fills it in)

use alloc::string::String;

use crate::Ctx;

pub fn run(c: &mut Ctx) {
    // the town's life is off in a new game and on after beleben; its things in the way do not change the standard play's start
    match crate::t_spiel::nachbau_spiel() {
        Ok(mut s) => {
            c.check(s.leben.is_none(), || String::from("ein neues Spiel hat schon Verkehr"));
            s.beleben();
            s.tick(&game2_core::spiel::Eingabe::default());
            c.check(s.leben.is_some(), || String::from("beleben tut nichts"));
        }
        Err(e) => {
            c.check(false, || e.clone());
        }
    }
}

// t_passanten -- the group passanten: (wave 5) the people of the town
//
// (the seam only: wave 5's agent fills it in)

use alloc::string::String;

use crate::Ctx;

pub fn run(c: &mut Ctx) {
    // a save of a game with the town's life is read by one with it and by one without it
    let spiele = (crate::t_spiel::nachbau_spiel(), crate::t_spiel::nachbau_spiel());
    let (Ok(mut a), Ok(mut b)) = spiele else {
        c.check(false, || String::from("der Nachbau"));
        return;
    };
    a.beleben();
    for _ in 0..60 {
        a.tick(&game2_core::spiel::Eingabe::default());
    }
    let bytes = game2_core::speicher::speichern(&a);
    c.check(game2_core::speicher::laden(&mut b, &bytes).is_ok(), || String::from("ein Spiel ohne Leben liest den Stand nicht"));
    b.beleben();
    c.check(game2_core::speicher::laden(&mut b, &bytes).is_ok(), || String::from("ein Spiel mit Leben liest den Stand nicht"));
    c.check(game2_core::speicher::speichern(&b) == bytes, || String::from("speichern, laden, speichern: andere Bytes"));
}

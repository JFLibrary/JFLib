// t_klang -- the group klang: (wave 5) the town's sound, rendered without a device
//
// (the seam only: wave 5's agent fills it in)

use crate::Ctx;

pub fn run(c: &mut Ctx) {
    c.check(crate::klang::Klang::neu(true).stumm, || alloc::string::String::from("stumm ist nicht stumm"));
}

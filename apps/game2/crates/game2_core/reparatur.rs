// reparatur -- (wave 5) repairs at the workshop's bench: a customer's watch or device is opened, its fault found, the part
// chosen and put in

use physics::Vec3;

use crate::orte::Orte;

/// what can be heard at the bench
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banklaut {
    /// the screwdriver turns a screw
    Schraube,
    /// a lid or a case opens or snaps shut
    Deckel,
    /// the tweezers take a part
    Fassen,
    /// a part sits
    Sitzt,
    /// it does not fit
    Falsch,
    /// the spring is wound
    Aufziehen,
    /// the brush
    Pinsel,
    /// a drawer of the parts
    Schublade,
    /// the device strikes, calls
    Schlag,
    Kuckuck,
    /// a letter, a note
    Papier,
    /// the shop door's bell: a customer
    Glocke,
}

/// where the device lies on the bench, in the town
pub fn ort_der_werkbank(o: &Orte) -> Vec3 {
    o.werkstatt.welt(Vec3::new(6.95, 1.235, -4.02))
}

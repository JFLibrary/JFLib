// raeumbahn -- (Munster, military round 3) the clearing lane of the training area: where the engineers' tanks show what they can do.  It lies in the
// hollow between the barracks and the airfield, south of the range, where nothing else stands and no crew of a fight drives
//
// One drives it from the south to the north, two lanes side by side: the start, a field for the plough, a stretch to stop on, a field for the line,
// steel hedgehogs to steer between, the finish, a sandy way back to the road.  R lays the mines anew and levels the fields (Karte::bahn_neu).
//
//   PLATZ .. ZIEL   the measures (x and z in the world, m)
//   minen           where each mine lies: rows across the field, one over the other's gaps, about half of them half in the ground
//   bauten          tape, signs, flags, the boards at the start and the finish (models: content/munster/raeumbahn.jfs)
//   sand            how bare the ground is there

use alloc::vec::Vec;

use crate::minen::Mine;
use crate::munster::{stufe, wurf};

/// the level place [middle x, middle z, half, half], its height
pub const PLATZ: [f64; 4] = [-560.0, 674.0, 19.0, 138.0];
pub const PLATZ_Y: f64 = -2.4;
/// the lane's middle, half its width between the tapes, the middles of its two lanes, half a lane's width
pub const X: f64 = PLATZ[0];
pub const HALB: f64 = 14.0;
pub const SPUREN: [f64; 2] = [-567.0, -553.0];
pub const SPUR_B: f64 = 3.0;
/// the start line; the field for the plough, from where to where; the line to stop at before the second; the field for the line; the finish
pub const START: f64 = 776.0;
pub const PFLUG: [f64; 2] = [742.0, 698.0];
pub const HALT: f64 = 671.5;
/// the white bar before it: a tank stands with its plough behind it when its middle is at HALT
pub const LINIE: f64 = HALT - 6.2;
pub const SCHNUR: [f64; 2] = [655.0, 611.0];
pub const ZIEL: f64 = 548.0;
/// where the two vehicles wait, where the lorry with new lines stands, where the player begins on foot [x, z, his yaw]
pub const STAND_Z: f64 = 786.0;
pub const VERSORGER: [f64; 3] = [-541.0, 790.0, 0.0];
pub const FUSS: [f64; 3] = [-560.0, 797.0, 0.0];
/// the hedgehogs one steers between: the ways are open left and right of each
pub const IGEL: [[f64; 2]; 8] = [[-567.0, 596.0], [-553.0, 596.0], [-574.0, 582.0], [-560.0, 582.0], [-546.0, 582.0], [-567.0, 568.0], [-553.0, 568.0], [-560.0, 556.0]];

/// a field's box [x0, z0, x1, z1]
pub const fn feld(f: [f64; 2]) -> [f64; 4] {
    [X - HALB, f[1], X + HALB, f[0]]
}

/// how far outside the level place a point is (0 inside)
pub fn abstand(x: f64, z: f64) -> f64 {
    let (a, b) = (((x - PLATZ[0]).abs() - PLATZ[2]).max(0.0), ((z - PLATZ[1]).abs() - PLATZ[3]).max(0.0));
    physics::math::sqrt(a * a + b * b)
}

/// between the tapes, from the start to the finish
pub fn drin(x: f64, z: f64) -> bool {
    (x - X).abs() < HALB && z < START + 4.0 && z > ZIEL - 4.0
}

/// how bare the ground is: 1 in the fields and on the two lanes, 0 outside
pub fn sand(x: f64, z: f64) -> f64 {
    let quer = stufe(HALB + 1.5, HALB - 1.0, (x - X).abs());
    let feld = |f: [f64; 2]| quer * stufe(f[0] + 3.0, f[0], z) * stufe(f[1] - 3.0, f[1], z);
    let spur = SPUREN.iter().map(|s| stufe(3.4, 2.0, (x - s).abs())).fold(0.0, f64::max) * stufe(PLATZ[1] + PLATZ[3], START + 10.0, z) * stufe(ZIEL - 8.0, ZIEL, z);
    feld(PFLUG).max(feld(SCHNUR)).max(0.8 * spur)
}

/// a row of mines every so many metres, one every so many in it; none nearer to the tape than this
const REIHE: f64 = 3.9;
const JE: f64 = 3.3;
const RAND: f64 = 1.6;

/// where the mines lie: the numbers are the ground's own dice, the same in every game
pub fn minen() -> Vec<Mine> {
    let mut out = Vec::new();
    for (f, [von, bis]) in [PFLUG, SCHNUR].into_iter().enumerate() {
        let reihen = ((von - bis - 2.0) / REIHE) as i64;
        for k in 0..=reihen {
            let z = von - 1.4 - k as f64 * (von - bis - 2.8) / reihen as f64;
            let vor = if k % 2 == 0 { 0.0 } else { 0.5 * JE };
            let n = ((2.0 * (HALB - RAND) - vor) / JE) as i64;
            for i in 0..=n {
                let w = |s: u64| wurf(i + 100 * k, f as i64, 0x7261_6500 + s);
                let x = X - HALB + RAND + vor + i as f64 * JE + 0.7 * (w(1) - 0.5);
                out.push(Mine::neu(x.clamp(X - HALB + 1.0, X + HALB - 1.0), z + 1.3 * (w(2) - 0.5), w(3) * core::f64::consts::TAU, if w(4) < 0.5 { 0.0 } else { 0.045 + 0.02 * w(5) }));
            }
        }
    }
    out
}

/// a piece of tape is as long (m), its posts stand at its ends
pub const BAND: f64 = 4.0;

/// what stands along it: the model's name after `munster_`, x, z, turned to the left (degrees; 0: its front to the south, to who comes)
pub fn bauten() -> Vec<(&'static str, f64, f64, f64)> {
    let mut v = Vec::new();
    // ---- the tape: along both sides from before the first field to behind the second, across the fields' ends beside the lanes
    let (a, b) = (PFLUG[0] + 2.0, SCHNUR[1] - 2.0);
    let n = ((a - b) / BAND + 0.5) as i64;
    for s in [-1.0, 1.0] {
        for k in 0..n {
            v.push(("raeumband", X + s * (HALB + 0.6), a - (k as f64 + 0.5) * (a - b) / n as f64, 90.0));
        }
    }
    // ---- a sign on the tape, to both sides of the field, every twelve metres; one to who drives in
    for f in [PFLUG, SCHNUR] {
        for z in [f[0] - 6.0, 0.5 * (f[0] + f[1]), f[1] + 6.0] {
            v.push(("raeumschild", X - HALB - 0.9, z, -90.0));
            v.push(("raeumschild", X + HALB + 0.9, z, 90.0));
        }
        v.push(("raeumschild", X, f[0] + 1.6, 0.0));
        // ---- the lanes' marks at the fields' ends: a flag left and right, its red side to who comes
        for s in SPUREN {
            for z in [f[0] + 1.2, f[1] - 1.2] {
                v.push(("raeumfahne", s - SPUR_B, z, 0.0));
                v.push(("raeumfahne", s + SPUR_B, z, 0.0));
            }
        }
    }
    // ---- the boards: the start, which field is for what, where to stop, the finish
    v.push(("raeumstart", X, START, 0.0));
    v.push(("raeumtafel", X + HALB - 0.6, PFLUG[0] + 9.0, 0.0));
    v.push(("raeumtafel1", X + HALB - 0.6, HALT + 6.0, 0.0));
    for s in SPUREN {
        v.push(("raeumlinie", s, LINIE, 0.0));
    }
    v.push(("raeumziel", X, ZIEL, 0.0));
    for [x, z] in IGEL {
        v.push(("igel", x, z, 40.0 * wurf(x as i64, z as i64, 3)));
    }
    v
}

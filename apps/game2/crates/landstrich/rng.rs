//! Dice: the same seed gives the same throws on every machine (PCG XSH-RR, M. E. O'Neill 2014: a 64-bit state, 32 bits a throw).

#[derive(Clone, Debug)]
pub struct Rng {
    stand: u64,
}

const MAL: u64 = 6_364_136_223_846_793_005;
const PLUS: u64 = 1_442_695_040_888_963_407;

impl Rng {
    pub const fn new(samen: u64) -> Rng {
        // (one step before and one after the seed goes in: seeds side by side begin far apart)
        Rng { stand: samen.wrapping_add(PLUS).wrapping_mul(MAL).wrapping_add(PLUS) }
    }

    fn next_u32(&mut self) -> u32 {
        let s = self.stand;
        self.stand = s.wrapping_mul(MAL).wrapping_add(PLUS);
        (((s >> 18 ^ s) >> 27) as u32).rotate_right((s >> 59) as u32)
    }

    pub fn next_u64(&mut self) -> u64 {
        let hoch = self.next_u32() as u64;
        hoch << 32 | self.next_u32() as u64
    }

    /// 0 <= .. < 1
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// von <= .. < bis
    pub fn range_f32(&mut self, von: f32, bis: f32) -> f32 {
        von + self.next_f32() * (bis - von)
    }

    /// true with this probability
    pub fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }
}

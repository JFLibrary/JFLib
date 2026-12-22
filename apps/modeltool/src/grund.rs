// grund -- (GAME2, the terrain wave) the ground a block of the town stands on, for what counts heights from it: the collision (what
// begins 2.3 m above the ground is made coarser, a door begins at the ground) and the far stand-in (what is ground has one chart).
// Until this wave the ground was y = 0 everywhere.
//
//   --grund DATEI     (--kollteil, --fernteil) a text file, welt.py writes it from the block's order:
//                       grund 1
//                       feld X0 Z0 SCHRITT NX NZ EINHEIT     the heights, whole steps of EINHEIT, NZ lines "h" of NX numbers follow
//                       h 12 13 13 ..
//                       boden Y                              a floor besides the ground (a chamber up in a tower)
//                       fein X0 Z0 X1 Z1                     here nothing is made coarser for lying high (a tower one climbs)
//
// Everything in the world's metres; `bei` moves the questions into a block's frame.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use geom::height::Heightfield;

#[derive(Clone, Default)]
pub struct Grund {
    feld: Option<Heightfield>,
    boeden: Vec<f32>,
    fein: Vec<[f32; 4]>,
    /// the frame's origin: x, y, z
    o: [f64; 3],
}

impl Grund {
    /// the text of a file (see the module header)
    pub fn lesen(text: &str) -> Result<Grund, String> {
        let mut g = Grund::default();
        let mut z = text.lines();
        if z.next().map(str::trim) != Some("grund 1") {
            return Err(String::from("beginnt nicht mit „grund 1“"));
        }
        let mut kopf: Option<[f64; 6]> = None;
        let mut stufen: Vec<i64> = Vec::new();
        for l in z {
            let mut w = l.split_whitespace();
            let Some(art) = w.next() else { continue };
            let zahlen = |w: core::str::SplitWhitespace| -> Result<Vec<f64>, String> { w.map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{art}: „{x}“ ist keine Zahl"))).collect() };
            match art {
                "feld" => kopf = Some(zahlen(w)?.try_into().map_err(|_| String::from("feld: sechs Zahlen"))?),
                "h" => {
                    for x in w {
                        stufen.push(x.parse().map_err(|_| format!("h: „{x}“ ist keine ganze Zahl"))?);
                    }
                }
                "boden" => g.boeden.extend(zahlen(w)?.iter().map(|v| *v as f32)),
                "fein" => {
                    let v = zahlen(w)?;
                    let [a, b, c, d] = v[..] else { return Err(String::from("fein: vier Zahlen")) };
                    g.fein.push([a as f32, b as f32, c as f32, d as f32]);
                }
                _ => return Err(format!("„{art}“ kennt diese Datei nicht")),
            }
        }
        if let Some([x0, z0, s, nx, nz, e]) = kopf {
            if !(nx >= 2.0 && nz >= 2.0 && nx * nz <= 4e6) {
                return Err(String::from("feld: zu klein oder zu groß"));
            }
            let mut f = Heightfield::new(nx as usize, nz as usize, s, [x0, z0], 0).map_err(|e| format!("feld: {}", e.message()))?;
            f.set_steps(e, &stufen).map_err(|e| format!("feld: {}", e.message()))?;
            g.feld = Some(f);
        }
        Ok(g)
    }

    /// what `--grund DATEI` says (without it: the ground at 0)
    pub fn aus(args: &[String]) -> Result<Grund, String> {
        let Some(f) = crate::geodatei::arg(args, "--grund") else { return Ok(Grund::default()) };
        let b = plat::read_file(f).ok_or_else(|| format!("kann {f} nicht lesen"))?;
        Grund::lesen(core::str::from_utf8(&b).map_err(|_| format!("{f}: kein UTF-8"))?).map_err(|e| format!("{f}: {e}"))
    }

    /// the same for questions in the frame of a block with this origin
    pub fn bei(&self, o: [f64; 3]) -> Grund {
        Grund { o, ..self.clone() }
    }

    /// whether there are heights
    pub fn da(&self) -> bool {
        self.feld.is_some()
    }

    /// the ground's height at (x, z), in the frame
    pub fn hoehe(&self, x: f32, z: f32) -> f32 {
        self.feld.as_ref().map_or(0.0, |f| (f.surface(x as f64 + self.o[0], z as f64 + self.o[2]).0 - self.o[1]) as f32)
    }

    /// how far a body's foot (its box) lies above the ground under its middle, or above the floor it stands on; where nothing is made
    /// coarser: as if it stood on the ground
    pub fn ueber(&self, lo: [f32; 3], hi: [f32; 3]) -> f32 {
        let (x, z) = ((lo[0] + hi[0]) * 0.5, (lo[2] + hi[2]) * 0.5);
        let (wx, wz) = (x + self.o[0] as f32, z + self.o[2] as f32);
        if self.fein.iter().any(|f| wx >= f[0] && wz >= f[1] && wx <= f[2] && wz <= f[3]) {
            return lo[1].min(0.0);
        }
        let unten = self.boeden.iter().map(|b| b - self.o[1] as f32).filter(|b| *b <= lo[1] + 0.3).fold(self.hoehe(x, z), f32::max);
        lo[1] - unten
    }

    /// whether an opening's corner lies at a floor: from 30 cm under it to `schwelle` above it
    pub fn am_boden(&self, p: [f32; 3], schwelle: f32) -> bool {
        let an = |b: f32| p[1] > b - 0.3 && p[1] < b + schwelle;
        (self.da() && an(self.hoehe(p[0], p[2]))) || self.boeden.iter().any(|b| an(b - self.o[1] as f32))
    }
}

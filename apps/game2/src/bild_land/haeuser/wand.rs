// bild_land/haeuser/wand -- a wing's walls: from afar a face with the colour of all of it, in the middle distance a picture for each storey, near by
// holes with windows set into them, sills, surrounds, cornices, beams, doors with their steps, shop fronts, gates, balconies

use landstrich::typen::{merkmal, Dachform, Fassade, Haus, Hausart, Trakt};

use super::form::Bruch;

use super::dach::{giebel, hat_giebel};
use super::farben::{self, Fach};
use super::fenster::{self, masse, Art, Tafel};
use super::form::{wuerfel, Bauplatz, Muster, Rahmen, V};
use super::rahmen::{self, Zelle};
use super::raeume;
use super::stoffe::{self, Bucht, FENSTER, GLATT, TAFEL};
use super::Stufe;
use crate::bild_land::Stoff;

/// how a wing looks
#[derive(Clone, Copy, Debug)]
pub struct Stil {
    pub art: Art,
    /// its colour as the pictures of storeys have it
    pub farbe: u8,
}

/// what kind of windows a wing has
pub fn stil(h: Hausart, t: &Trakt, wurf: u32) -> Stil {
    use Hausart as H;
    let flach = t.dach == Dachform::Flach;
    let nach_hoehe = |alt: bool| {
        if t.hoch > 3.15 { Art::Hoch } else if alt || t.hoch < 2.70 || t.fassade == Fassade::Fachwerk { Art::Klein } else if t.hat(merkmal::SOLAR) || flach || (t.hoch > 2.74 && t.hoch < 2.76 && wurf & 0x30 == 0) { Art::Modern } else if (2.7..2.9).contains(&t.hoch) && t.fassade != Fassade::Bruchstein { Art::Zwei } else { Art::Klein }
    };
    // (as broad as deep, of several low storeys: a tower)
    let turm = (t.breit - t.tief).abs() < 0.02 && t.geschosse >= 2 && matches!(h, H::Kirche | H::Kapelle | H::Kloster | H::Burg | H::Stadttor | H::Mauerturm | H::Ruine);
    let art = if t.hat(merkmal::FENSTERLOS) {
        Art::Ohne
    } else if turm {
        Art::Turm
    } else {
        match h {
            H::Kirche | H::Kapelle => if t.hoch > 3.9 { Art::Kirche } else { Art::Klein },
            H::Kloster => if t.hoch > 5.0 { Art::Kirche } else { Art::Klein },
            H::Scheune | H::Stall | H::Schuppen | H::Garage | H::Silo | H::Saegewerk | H::Umspannwerk | H::Burg | H::Stadttor | H::Mauerturm | H::Munitionsbunker | H::Wassermuehle if t.geschosse < 2 || h == H::Burg => Art::Stall,
            H::Gewaechshaus => Art::Glas,
            H::Halle | H::Lager | H::Werkstatt | H::Gueterhalle | H::Fahrzeughalle | H::Lokschuppen | H::Fabrik | H::Kraftwerk | H::Steinbruch | H::Biogas => {
                if t.fassade == Fassade::Glas { Art::Glas } else if t.fassade == Fassade::Blech { Art::Blech } else if t.hoch >= 4.0 { Art::Werk } else if t.hoch > 3.15 && !flach { Art::Hoch } else { Art::Zwei }
            }
            H::Hafenspeicher => Art::Klein,
            H::Plattenbau => if wurf & 3 == 0 { Art::Zwei } else { Art::Platte },
            H::Hochhaus | H::Punkthaus | H::Zeile => match t.fassade { Fassade::Glas => Art::Glas, Fassade::Platte => Art::Platte, _ => Art::Zwei },
            H::Buero | H::Krankenhaus | H::Universitaet | H::Schule | H::Post | H::Polizei | H::Feuerwehr | H::Bank | H::Museum | H::Hotel | H::Bahnhof | H::Theater | H::Rathaus => match t.fassade {
                Fassade::Glas => Art::Glas,
                Fassade::Beton | Fassade::Platte => Art::Band,
                Fassade::Putz | Fassade::Klinker if flach && matches!(h, H::Buero | H::Schule | H::Universitaet | H::Krankenhaus) => Art::Band,
                _ if t.hoch > 5.2 => Art::Kirche,
                _ => nach_hoehe(false),
            },
            H::Supermarkt | H::Tankstelle | H::Kaufhaus | H::Parkhaus | H::Markthalle | H::Sporthalle | H::Schwimmbad | H::Stadion => match t.fassade {
                Fassade::Glas => Art::Glas,
                Fassade::Blech => Art::Blech,
                Fassade::Beton | Fassade::Klinker | Fassade::Putz if t.hoch < 5.5 => Art::Band,
                _ => Art::Werk,
            },
            H::Schloss => Art::Hoch,
            _ => nach_hoehe(matches!(h, H::Bauernhaus | H::Gasthof | H::Berghuette | H::Forsthaus | H::Jagdhuette)),
        }
    };
    let f = if matches!(art, Art::Ohne | Art::Turm) { t.farbe & 15 } else { stoffe::reihe(art, t.fassade, t.farbe).1 };
    Stil { art, farbe: f }
}

/// a wing on its place
pub struct Fluegel<'a> {
    pub t: &'a Trakt,
    pub haus: &'a Haus,
    pub r: Rahmen,
    /// the house's floor, its foot in the ground
    pub null: f32,
    pub tief: f32,
    pub stufe: Stufe,
    /// (of the middle one) without what is small (Stufe::Weit)
    pub knapp: bool,
    pub wurf: u32,
    pub stil: Stil,
    /// the storey's height, not less than makes sense
    pub hoch: f32,
    /// which of its walls look at a street: there it has its ornament, to its yard it is plain
    pub schau: [bool; 4],
}

impl Fluegel<'_> {
    pub fn fach(&self) -> Fach {
        farben::wand(self.t.fassade, self.stil.farbe, self.haus.wurf >> 3)
    }

    /// a wall's material and pattern
    pub fn stoff(&self) -> (Stoff, Muster) {
        match self.stufe {
            Stufe::Nah => (stoffe::wandstoff(self.t.fassade), Muster::Meter(self.fach())),
            // (sheds' corners are shared: form.rs `kleine`)
            Stufe::Mittel if !self.knapp && self.t.breit * self.t.tief > 40.0 => (stoffe::wandstoff(self.t.fassade), Muster::Meter(self.fach())),
            Stufe::Mittel | Stufe::Weit => (GLATT, Muster::Farbe(self.fach())),
            Stufe::Fern => (GLATT, Muster::Farbe(farben::wand_fern(self.t.fassade, self.stil.farbe, !matches!(self.stil.art, Art::Ohne | Art::Turm)))),
        }
    }

    fn w(&self, k: u32) -> f32 {
        wuerfel(self.wurf, k)
    }

    /// a piece of the wall s: from x0 to x1 (from its middle), y0 to y1, `vor` it
    #[allow(clippy::too_many_arguments)]
    pub(super) fn stueck(&self, bp: &mut Bauplatz, s: &Rahmen, (st, m): (Stoff, Muster), [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], vor: f32) {
        if x1 - x0 < 0.004 || y1 - y0 < 0.004 {
            return;
        }
        let q = |x: f32, y: f32| [x + s.a, y - self.null + 60.0];
        bp.wand(st, m, &[s.p(x0, y0, vor), s.p(x1, y0, vor), s.p(x1, y1, vor), s.p(x0, y1, vor)], s.d(0.0, 0.0, 1.0), &[q(x0, y0), q(x1, y0), q(x1, y1), q(x0, y1)]);
    }

    /// the walls; `davor(side, along, away)`: how high something else stands so far before that place of a wall (absolute; f32::MIN: nothing).
    /// -> which sides stand free for the roof
    pub fn bauen(&self, bp: &mut Bauplatz, davor: &dyn Fn(usize, f32, f32) -> f32) -> [bool; 4] {
        let t = self.t;
        let (y0, y1) = (self.null + t.ab, self.null + t.ab + t.geschosse as f32 * self.hoch);
        let mut frei = [true; 4];
        // (a wing over a gateway: its floor from below, on beams)
        if t.ab > 2.0 && t.breit > 3.0 && !matches!(self.haus.art, Hausart::Kran | Hausart::Bahnsteigdach) && self.stufe != Stufe::Fern {
            let r = &self.r;
            bp.wand(GLATT, Muster::Farbe(farben::STEIN), &[r.p(-r.a, y0, -r.b), r.p(r.a, y0, -r.b), r.p(r.a, y0, r.b), r.p(-r.a, y0, r.b)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
            if self.stufe == Stufe::Nah {
                for i in 0..((2.0 * r.b / 1.4) as i32) {
                    let b = -r.b + 0.7 + 1.4 * i as f32;
                    bp.stab(GLATT, farben::HOLZ_DUNKEL, r.p(-r.a, y0 - 0.1, b), r.p(r.a, y0 - 0.1, b), 0.22);
                }
            }
        }
        let mut giebelwand = [false; 4];
        for (n, f) in frei.iter_mut().enumerate() {
            let s = self.r.seite(n);
            // ---- what stands before it
            let (mut lo, mut hi, mut zu) = (f32::MAX, f32::MIN, 0);
            let k = if s.a > 9.0 { 5 } else { 3 };
            for i in 0..k {
                let h = davor(n, (i as f32 / (k - 1) as f32 - 0.5) * 1.8 * s.a, 0.28);
                (lo, hi, zu) = (lo.min(h), hi.max(h), zu + i32::from(h >= y1 - 0.4));
            }
            // (a neighbour that stands a little farther out covers one end: the gable is there all the same)
            *f = 2 * zu < k;
            if lo > y1 - 0.15 {
                continue;
            }
            let fuss = if t.ab > 0.05 { y0 } else { self.tief };
            let fuss = fuss.max(lo.min(y1) - 0.1);
            let wand = self.stoff();
            if self.stufe == Stufe::Fern {
                self.stueck(bp, &s, wand, [-s.a, s.a], [fuss, y1], 0.0);
                continue;
            }
            // (far off the lowest storey's picture reaches into the ground)
            let fern_unten = if self.knapp && fuss > y0 - 1.6 { fuss.min(y0) } else { y0 };
            if fuss < y0 - 0.02 && fern_unten >= y0 {
                self.stueck(bp, &s, if self.stufe == Stufe::Nah { (stoffe::BETON, Muster::Meter(farben::SOCKEL)) } else { (GLATT, Muster::Farbe(farben::SOCKEL)) }, [-s.a, s.a], [fuss, y0], 0.0);
            }
            // (a wall at a neighbour's: no windows)
            let angebaut = n & 1 == 1 && (hi > y0 + 1.0 || self.stufe != Stufe::Fern && davor(n, 0.0, 1.9) > y0 + 0.6 * (y1 - y0));
            let fenster = !matches!(self.stil.art, Art::Ohne | Art::Turm) && !angebaut && 2.0 * s.a > 2.4;
            let ab = ((lo - y0) / self.hoch + 0.05) as i32;
            for g in ab.max(0)..t.geschosse as i32 {
                let (a, e) = (y0 + g as f32 * self.hoch, y0 + (g + 1) as f32 * self.hoch);
                let laden = n == 0 && g == 0 && t.hat(merkmal::LADEN);
                if self.stufe == Stufe::Mittel {
                    let a = if g == 0 { fern_unten } else { a };
                    if laden {
                        self.laden_fern(bp, &s, [a, e]);
                    } else if fenster {
                        self.geschoss_fern(bp, &s, n, g as u32, [a, e]);
                    } else {
                        // (all of the rest in one)
                        self.stueck(bp, &s, wand, [-s.a, s.a], [a, y1], 0.0);
                        break;
                    }
                } else if laden {
                    self.laden(bp, &s, [a, e]);
                } else if fenster {
                    self.geschoss(bp, &s, n, g as u32, [a, e], davor);
                } else {
                    self.stueck(bp, &s, wand, [-s.a, s.a], [a, y1], 0.0);
                    break;
                }
            }
            if n == 0 && t.ab < 0.05 && ab <= 0 {
                self.tore(bp, &s, [y0, y1]);
            }
            if self.stil.art == Art::Turm {
                self.turm(bp, &s, n, [y0, y1], lo.max(y0));
            }
            if (fenster || self.stil.art == Art::Turm) && t.geschosse > 0 && !self.knapp {
                self.vorbauten(bp, &s, n, [y0, y1]);
            }
            giebelwand[n] = fenster && hat_giebel(t, n) && !self.knapp;
            if self.stufe == Stufe::Nah {
                self.gesimse(bp, &s, n, [y0, y1]);
                self.an_der_wand(bp, &s, n, [y0, y1], fuss.max(lo), fenster);
            }
            if fenster && !self.knapp && self.stil.art == Art::Hoch && matches!(self.haus.art, Hausart::Schloss | Hausart::Rathaus | Hausart::Theater | Hausart::Museum | Hausart::Bahnhof | Hausart::Universitaet | Hausart::Bank | Hausart::Hotel) {
                self.pilaster(bp, &s, n, [y0, y1]);
            }
        }
        // ---- windows and beams in a gable: only where the roof leaves a wall for them (dach.rs)
        for n in (0..4).filter(|&n| giebelwand[n] && frei[n] && !super::dach::rundum(t, &self.r, frei)) {
            self.giebelfenster(bp, &self.r.seite(n), y1);
        }
        frei
    }

    /// what is left of a wing that burnt, or was a castle: its walls broken off at every height, open above, rubble inside, some of its rafters
    pub fn ruine(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let (y0, y1) = (self.null + t.ab, self.null + t.ab + t.geschosse as f32 * self.hoch);
        let gebrannt = t.hat(merkmal::ZERSTOERT) && self.haus.art != Hausart::Ruine;
        let (st, m) = match self.stufe { Stufe::Nah => (stoffe::wandstoff(t.fassade), Muster::Meter(self.fach())), _ => (GLATT, Muster::Farbe(self.fach())) };
        let innen = Muster::Farbe(if gebrannt { farben::RUSS } else { self.fach() });
        // (how much of the wall stands at a place round it)
        let steht = |i: i32| { let g = if gebrannt { 0.42 } else { 0.30 }; g + (1.0 - g) * (0.65 * wuerfel(self.wurf, 80 + (i / 3) as u32) + 0.35 * wuerfel(self.wurf, 130 + i as u32)) };
        let dick = 0.45;
        let mut nr = 0i32;
        for n in 0..4 {
            let s = self.r.seite(n);
            let zahl = if self.stufe == Stufe::Fern { 2 } else { ((2.0 * s.a / 1.6) as i32).max(2) };
            for i in 0..zahl {
                let (x0, x1) = (-s.a + 2.0 * s.a * i as f32 / zahl as f32, -s.a + 2.0 * s.a * (i + 1) as f32 / zahl as f32);
                let (h0, h1) = (y0 + (y1 - y0) * steht(nr), y0 + (y1 - y0) * steht(nr + 1));
                nr += 1;
                let q = |x: f32, y: f32| [x + s.a, y - self.null + 60.0];
                // (holes where its windows were: one sees through them)
                let hx = [0.5 * (x0 + x1) - 0.52, 0.5 * (x0 + x1) + 0.52];
                let mut loecher: [[f32; 2]; 8] = [[0.0; 2]; 8];
                let mut zahl_l = 0;
                if self.stufe != Stufe::Fern && i % 2 == 1 {
                    for g in 0..(t.geschosse as usize).min(8) {
                        let y = y0 + g as f32 * self.hoch;
                        let (u, o) = (y + 0.30 * self.hoch, y + 0.78 * self.hoch);
                        if o + 0.4 > h0.min(h1) {
                            break;
                        }
                        loecher[zahl_l] = [u, o];
                        zahl_l += 1;
                    }
                }
                let hoch = |x: f32| h0 + (h1 - h0) * (x - x0) / (x1 - x0);
                for (b, z, mu, stoff) in [(0.0f32, 1.0f32, m, st), (-dick, -1.0, innen, GLATT)] {
                    let mut platte = |a: f32, e: f32, u: f32, o: [f32; 2]| {
                        bp.wand(stoff, mu, &[s.p(a, u, b), s.p(e, u, b), s.p(e, o[1], b), s.p(a, o[0], b)], s.d(0.0, 0.0, z), &[q(a, u), q(e, u), q(e, o[1]), q(a, o[0])]);
                    };
                    if zahl_l == 0 {
                        platte(x0, x1, self.tief, [h0, h1]);
                        continue;
                    }
                    platte(x0, hx[0], self.tief, [h0, hoch(hx[0])]);
                    platte(hx[1], x1, self.tief, [hoch(hx[1]), h1]);
                    let mut u = self.tief;
                    for l in &loecher[..zahl_l] {
                        platte(hx[0], hx[1], u, [l[0], l[0]]);
                        u = l[1];
                    }
                    platte(hx[0], hx[1], u, [hoch(hx[0]), hoch(hx[1])]);
                }
                for l in &loecher[..zahl_l] {
                    self.laibung_mit(bp, &s, hx, *l, [0.0, -dick], if gebrannt { farben::RUSS } else { farben::STEIN });
                    if gebrannt {
                        // (soot over them, what is left of a frame)
                        super::zierde::russ(bp, &s, [hx[0] - 0.25, hx[1] + 0.25], [l[1] - 0.15, (l[1] + 1.5).min(h0.min(h1))], self.stufe == Stufe::Nah);
                        if self.stufe == Stufe::Nah {
                            self.leiste(bp, &s, hx, [l[0] - 0.08, l[0]], 0.07, farben::STEIN);
                            if wuerfel(self.wurf, 300 + nr as u32) < 0.5 {
                                bp.stab(GLATT, farben::RUSS, s.p(hx[0], l[0], -0.2), s.p(hx[0] + 0.05, l[1], -0.2), 0.07);
                                bp.stab(GLATT, farben::RUSS, s.p(hx[0], l[1] - 0.05, -0.2), s.p(hx[1], l[1] - 0.12, -0.22), 0.07);
                            }
                        }
                    }
                }
                // (the broken edge shows its bricks)
                let bruch = Muster::Farbe(if matches!(t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker) { farben::KAMIN } else if gebrannt { farben::RUSS } else { self.fach() });
                bp.wand(GLATT, bruch, &[s.p(x0, h0, 0.0), s.p(x1, h1, 0.0), s.p(x1, h1, -dick), s.p(x0, h0, -dick)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
            }
        }
        // ---- rubble inside, highest in its middle
        let r = &self.r;
        let schutt = Muster::Farbe(farben::SCHUTT);
        let hoch = y0 + if gebrannt { 0.9 + 0.12 * (y1 - y0) } else { 0.4 };
        for n in 0..4 {
            let s = Rahmen { a: r.a - dick, b: r.b - dick, ..*r }.seite(n);
            let (tief, o) = (if n & 1 == 0 { r.b - dick } else { r.a - dick }, r.p(0.15 * r.a, hoch, -0.1 * r.b));
            let _ = tief;
            let e = [s.p(-s.a, y0 + 0.25, 0.0), s.p(s.a, y0 + 0.25, 0.0), o];
            let nn = super::form::einheit(super::form::kreuz(super::form::minus(e[1], e[0]), super::form::minus(e[2], e[0])));
            bp.wand(GLATT, schutt, &e, if nn[1] < 0.0 { [-nn[0], -nn[1], -nn[2]] } else { nn }, &[[0.0, 0.0], [2.0 * s.a, 0.0], [s.a, 0.0]]);
        }
        // ---- rafters that still stand
        if gebrannt && self.stufe != Stufe::Fern && matches!(t.dach, Dachform::Sattel | Dachform::Walm | Dachform::Krueppelwalm | Dachform::Mansarde) {
            let k = r.laengs(t.laengs);
            let zahl = (2.0 * k.a / 1.1) as i32;
            for i in 0..zahl {
                if wuerfel(self.wurf, 200 + i as u32) < 0.5 {
                    continue;
                }
                let a = -k.a + (i as f32 + 0.5) * 2.0 * k.a / zahl as f32;
                for z in [-1.0f32, 1.0] {
                    let bis = 0.55 + 0.45 * wuerfel(self.wurf, 240 + i as u32);
                    bp.stab(GLATT, farben::RUSS, k.p(a, y1 - 0.1, z * k.b), k.p(a, y1 + t.dachhoch * bis, z * k.b * (1.0 - bis)), 0.16);
                }
            }
        }
    }

    // ---- the middle distance

    fn geschoss_fern(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, g: u32, [y0, y1]: [f32; 2]) {
        let (art, zahl) = self.felder(s, n, g);
        let (r, _) = stoffe::reihe(art, self.t.fassade, self.stil.farbe);
        let f0 = self.erstes_feld(n, g);
        let z = |x: f32, y: f32| r.an(f0 as f32 + x * zahl as f32, y);
        bp.flaeche(r.stoff(), &[s.p(-s.a, y0, 0.0), s.p(s.a, y0, 0.0), s.p(s.a, y1, 0.0), s.p(-s.a, y1, 0.0)], s.d(0.0, 0.0, 1.0), &[z(0.0, 0.0), z(1.0, 0.0), z(1.0, 1.0), z(0.0, 1.0)]);
    }

    fn laden_fern(&self, bp: &mut Bauplatz, s: &Rahmen, [y0, y1]: [f32; 2]) {
        let r = stoffe::ladenreihe(self.haus.wurf >> 7);
        let zahl = ((2.0 * s.a / 4.0 + 0.5) as i32).max(1) as f32 / 0.72;
        let f0 = (((self.wurf >> 4) % 4 * 25) as f32 / 0.72 / 32.0).br() * 32.0;
        let z = |x: f32, y: f32| r.an(f0 + x * zahl, y);
        bp.flaeche(r.stoff(), &[s.p(-s.a, y0, 0.0), s.p(s.a, y0, 0.0), s.p(s.a, y1, 0.0), s.p(-s.a, y1, 0.0)], s.d(0.0, 0.0, 1.0), &[z(0.0, 0.0), z(1.0, 0.0), z(1.0, 1.0), z(0.0, 1.0)]);
        if self.knapp {
            return;
        }
        // (its awnings: without them a street loses its colours where the near stage ends)
        let zahl = ((2.0 * s.a / 4.0 + 0.5) as i32).max(1);
        let (feld, oben) = (2.0 * s.a / zahl as f32, y0 + (0.77 * (y1 - y0)).min(3.1));
        let pfosten = (0.10 * feld).min(0.28);
        if let Some((m, yo, yu, vor)) = self.markise(oben) {
            for i in 0..zahl {
                let q = [-s.a + i as f32 * feld + pfosten, -s.a + (i + 1) as f32 * feld - pfosten];
                bp.flaeche(TAFEL, &[s.p(q[0], yu, vor), s.p(q[1], yu, vor), s.p(q[1], yo, 0.13), s.p(q[0], yo, 0.13)], s.d(0.0, 0.9, 0.43), &[m.an(0.0, 0.0), m.an(1.0, 0.0), m.an(1.0, 1.0), m.an(0.0, 1.0)]);
                bp.flaeche(TAFEL, &[s.p(q[0], yu - 0.22, vor), s.p(q[1], yu - 0.22, vor), s.p(q[1], yu, vor), s.p(q[0], yu, vor)], s.d(0.0, 0.0, 1.0), &[m.an(0.0, 0.0), m.an(1.0, 0.0), m.an(1.0, 0.2), m.an(0.0, 0.2)]);
            }
        }
    }

    /// a shop's awning, if it has one: its cloth, where it begins, where it ends, how far it stands out
    fn markise(&self, oben: f32) -> Option<(Tafel, f32, f32, f32)> {
        let k = self.haus.wurf >> 7;
        ((k >> 9) & 1 == 0 && self.stil.art != Art::Band).then(|| (fenster::T_MARKISE[(k >> 10) as usize % 3], oben + 0.02, oben - 0.62, 1.35))
    }

    /// which bay of its picture a storey begins with
    fn erstes_feld(&self, n: usize, g: u32) -> u32 {
        ((self.wurf >> 4) + g * 5 + n as u32 * 11) % stoffe::FELDER as u32
    }

    /// what is in the i-th bay of a storey: what hangs there, whether its lamp is on
    pub(super) fn bucht(&self, n: usize, g: u32, i: u32) -> Bucht {
        stoffe::bucht(stoffe::reihe(self.stil.art, self.t.fassade, self.stil.farbe).0, self.erstes_feld(n, g) + i)
    }

    /// a window of this kind as it is seen `breit` x `hoch` m large, with the room behind it
    pub(super) fn fenster(&self, art: Art, [breit, hoch]: [f32; 2], u: Bucht) -> Bild {
        let raum = raeume::raum(self.haus.art, u.samen as f32 / 256.0);
        Bild::raum(rahmen::fenster(art, self.stil.farbe, self.t.fassade == Fassade::Fachwerk), [breit, hoch], raum, u)
    }

    /// which windows a storey has, how many bays
    pub(super) fn felder(&self, s: &Rahmen, n: usize, g: u32) -> (Art, u32) {
        let art = match self.stil.art {
            Art::Platte if self.t.hat(merkmal::BALKONE) && n == 0 && g > 0 && self.haus.wurf & 1 == 0 => Art::Loggia,
            a => a,
        };
        let zahl = ((2.0 * s.a / masse(art).feld + 0.35) as i32).max(1) as u32;
        (art, zahl)
    }

    // ---- near by

    /// what is set into a hole or laid before a wall: x0 .. x1, y0 .. y1, `b` before the wall (less than 0: behind it)
    pub(super) fn bild(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], b: f32, was: Bild) {
        let z = |x: f32, y: f32| was.an(x, y);
        bp.flaeche(was.stoff(), &[s.p(x0, y0, b), s.p(x1, y0, b), s.p(x1, y1, b), s.p(x0, y1, b)], was.normale(s.d(0.0, 0.0, 1.0)), &[z(0.0, 0.0), z(1.0, 0.0), z(1.0, 1.0), z(0.0, 1.0)]);
    }

    /// the sides of a hole in the wall, `t` deep
    fn laibung(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], y: [f32; 2], t: f32) {
        self.laibung_mit(bp, s, k, y, [0.0, -t], self.fach());
    }

    /// the same from `von` before the wall (its surround's inner edge) to `bis`, of a colour of its own
    #[allow(clippy::too_many_arguments)]
    pub(super) fn laibung_mit(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], [von, bis]: [f32; 2], f: Fach) {
        let m = Muster::Farbe(f);
        for (x, d) in [(x0, 1.0f32), (x1, -1.0)] {
            bp.wand(GLATT, m, &[s.p(x, y0, von), s.p(x, y1, von), s.p(x, y1, bis), s.p(x, y0, bis)], s.d(d, 0.0, 0.0), &[[0.0; 2]; 4]);
        }
        bp.wand(GLATT, m, &[s.p(x0, y1, von), s.p(x1, y1, von), s.p(x1, y1, bis), s.p(x0, y1, bis)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
        bp.wand(GLATT, m, &[s.p(x0, y0, von), s.p(x1, y0, von), s.p(x1, y0, bis), s.p(x0, y0, bis)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
    }

    /// a ledge before the wall: its front, its top, its underside
    pub(super) fn leiste(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], vor: f32, f: Fach) {
        let m = Muster::Farbe(f);
        let l = x1 - x0;
        let q = [[0.0, 0.0], [l, 0.0], [l, 0.0], [0.0, 0.0]];
        bp.wand(GLATT, m, &[s.p(x0, y0, vor), s.p(x1, y0, vor), s.p(x1, y1, vor), s.p(x0, y1, vor)], s.d(0.0, 0.0, 1.0), &q);
        bp.wand(GLATT, m, &[s.p(x0, y1, vor), s.p(x1, y1, vor), s.p(x1, y1, 0.0), s.p(x0, y1, 0.0)], [0.0, 1.0, 0.0], &q);
        bp.wand(GLATT, m, &[s.p(x0, y0, vor), s.p(x1, y0, vor), s.p(x1, y0, 0.0), s.p(x0, y0, 0.0)], [0.0, -1.0, 0.0], &q);
        // (the ends of a thin one nobody sees)
        for (x, d) in [(x0, -1.0f32), (x1, 1.0)].into_iter().filter(|_| vor > 0.1) {
            bp.wand(GLATT, m, &[s.p(x, y0, 0.0), s.p(x, y0, vor), s.p(x, y1, vor), s.p(x, y1, 0.0)], s.d(d, 0.0, 0.0), &[[0.0; 2]; 4]);
        }
    }

    /// a storey with its windows, on the ground floor of the front its door
    fn geschoss(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, g: u32, [y0, y1]: [f32; 2], davor: &dyn Fn(usize, f32, f32) -> f32) {
        let t = self.t;
        let (art, zahl) = self.felder(s, n, g);
        let m = masse(art);
        let zier = self.zier(n);
        let reich = self.reich(n);
        let fach = t.fassade == Fassade::Fachwerk;
        // (a rich house's ground floor is of large blocks)
        let wand = if g == 0 && zier.bosse { (stoffe::BOSSE, Muster::Meter(self.fach())) } else { self.stoff() };
        let h = y1 - y0;
        let feld = 2.0 * s.a / zahl as f32;
        let hw = (m.halb * feld).min(m.halb * m.feld * 1.12);
        let (fu, fo) = (y0 + m.unten * h, y0 + m.oben * h);
        // ---- where a door is: in the middle bay of the front
        let tuer = (n == 0 && g == 0 && t.hat(merkmal::TUER) && t.ab < 0.05).then_some(zahl / 2);
        let tore = n == 0 && g == 0 && t.hat(merkmal::TORE);
        let da = |i: u32| {
            let x = -s.a + (i as f32 + 0.5) * feld;
            // (none behind a gate, none where another wing begins)
            !(tore && y0 + h * m.unten < y0 + 4.6 && self.im_tor(s, x)) && [x - hw, x + hw].iter().all(|x| davor(n, *x, 0.28) < fu)
        };
        let gebogen = matches!(art, Art::Kirche | Art::Werk);
        let glatt = matches!(art, Art::Blech | Art::Glas);
        if gebogen || glatt || art == Art::Band && t.fassade == Fassade::Glas {
            // ---- the wall in one, the windows before it
            self.stueck(bp, s, wand, [-s.a, s.a], [y0, y1], 0.0);
            for i in 0..zahl {
                let x = -s.a + (i as f32 + 0.5) * feld;
                if tuer == Some(i) {
                    self.tuer(bp, s, x, y0, h, 0.03);
                    continue;
                }
                if !da(i) {
                    continue;
                }
                if gebogen {
                    self.bogenfenster(bp, s, x, hw, [fu, fo], art, self.bucht(n, g, i));
                } else {
                    let b = self.fenster(art, [2.0 * hw, fo - fu], self.bucht(n, g, i));
                    self.bild(bp, s, [x - hw, x + hw], [fu, fo], 0.035, b);
                    self.am_fenster(bp, s, [x - hw, x + hw], [fu, fo], -0.035, g, i * 13 + g * 7 + n as u32 * 101);
                }
            }
            return;
        }
        // ---- the wall under and over the windows, between them
        self.stueck(bp, s, wand, [-s.a, s.a], [fo, y1], 0.0);
        let tiefe = self.rueckt(art);
        if fach {
            self.fachwerk(bp, s, zahl, feld, [y0, y1], n as u32 * 7 + g * 3);
        }
        let mut x0 = -s.a;
        // (under the sills: a door cuts it)
        let mut unten = -s.a;
        for i in 0..zahl {
            let x = -s.a + (i as f32 + 0.5) * feld;
            if tuer == Some(i) {
                let halb = self.tuermass(h).0;
                self.stueck(bp, s, wand, [x0, x - halb], [fu, fo], 0.0);
                self.stueck(bp, s, wand, [unten, x - halb], [y0, fu], 0.0);
                self.tuer(bp, s, x, y0, h, -tiefe.min(0.2));
                let o = y0 + self.tuermass(h).1;
                self.stueck(bp, s, wand, [x - halb, x + halb], [o.min(fo), fo], 0.0);
                (x0, unten) = (x + halb, x + halb);
                continue;
            }
            if !da(i) {
                continue;
            }
            if self.balkon_an(s, n, g, i) {
                // ---- a door onto the balcony, as high as the windows beside it
                let (u, hb) = (y0 + 0.13, hw.min(0.62));
                let k = [x - hb, x + hb];
                self.stueck(bp, s, wand, [x0, k[0]], [fu, fo], 0.0);
                self.stueck(bp, s, wand, [unten, k[0]], [y0, fu], 0.0);
                self.stueck(bp, s, wand, k, [y0, u], 0.0);
                (x0, unten) = (k[1], k[1]);
                let (von, f) = if art == Art::Hoch && reich { (super::tiefe::GEWAENDE_VOR, self.stein()) } else { (0.0, self.fach()) };
                self.laibung_mit(bp, s, k, [u, fo], [von, -tiefe], f);
                self.bild(bp, s, k, [u, fo], -tiefe, Bild::raum(if art == Art::Hoch || art == Art::Klein { rahmen::BALKONTUER } else { rahmen::fenster(art, self.stil.farbe, false) }, [2.0 * hb, fo - u], raeume::WOHNEN, self.bucht(n, g, i)));
                if art == Art::Hoch {
                    self.umrahmung(bp, s, k, [u, fo], 0.13, if reich { von } else { 0.012 }, self.stein());
                }
                continue;
            }
            let k = [x - hw, x + hw];
            self.stueck(bp, s, wand, [x0, k[0]], [fu, fo], 0.0);
            x0 = k[1];
            let u = self.bucht(n, g, i);
            if art == Art::Loggia {
                self.loggia(bp, s, k, [fu, fo], u);
                continue;
            }
            // (its sides: of the surround's stone, of the timber, of the wall)
            let (von, f) = if fach { (super::tiefe::BALKEN_VOR, self.balkenfach()) } else if art == Art::Hoch && reich && !(g == 0 && zier.bosse) { (super::tiefe::GEWAENDE_VOR, self.stein()) } else { (0.0, self.fach()) };
            self.laibung_mit(bp, s, k, [fu, fo], [von, -tiefe], f);
            self.bild(bp, s, k, [fu, fo], -tiefe, self.fenster(art, [2.0 * hw, fo - fu], u));
            self.am_fenster(bp, s, k, [fu, fo], tiefe, g, i * 13 + g * 7 + n as u32 * 101);
            match art {
                Art::Hoch if reich => self.gewaende(bp, s, k, [fu, fo], [n as u32, g, i], y1),
                Art::Hoch => {
                    self.sohlbank(bp, s, k, fu, 0.11, farben::STEIN_HELL, false);
                    self.fasche(bp, s, k, [fu, fo], 0.13, farben::STEIN_HELL);
                }
                _ if fach => {
                    self.leiste(bp, s, [k[0] - 0.02, k[1] + 0.02], [fu - 0.045, fu], 0.075, farben::HOLZ);
                }
                Art::Klein | Art::Zwei | Art::Stall => {
                    self.schlicht(bp, s, art, k, [fu, fo]);
                    self.laeden(bp, s, art, x, hw, [fu, fo], [g, i * 13 + g * 7 + n as u32 * 101]);
                }
                Art::Modern | Art::Band => {
                    self.leiste(bp, s, [k[0] - 0.02, k[1] + 0.02], [fu - 0.03, fu + 0.005], 0.05, farben::ZINK);
                    if art == Art::Band && self.haus.wurf & 0x800 == 0 && i + 1 < zahl {
                        // (a fin between two windows, from their sill to their head)
                        let x = x + 0.5 * feld;
                        self.leiste(bp, s, [x - 0.045, x + 0.045], [fu - 0.10, fo + 0.10], 0.13, if self.haus.wurf & 0x1000 == 0 { farben::STAHL_HELL } else { farben::BETON });
                    }
                }
                _ => {}
            }
        }
        self.stueck(bp, s, wand, [x0, s.a], [fu, fo], 0.0);
        self.stueck(bp, s, wand, [unten, s.a], [y0, fu], 0.0);
        if t.fassade == Fassade::Platte {
            // (the slabs' joints)
            for i in 1..zahl {
                let x = -s.a + i as f32 * feld;
                bp.wand(GLATT, Muster::Farbe(farben::BETON_DUNKEL), &[s.p(x - 0.02, y0, 0.012), s.p(x + 0.02, y0, 0.012), s.p(x + 0.02, y1, 0.012), s.p(x - 0.02, y1, 0.012)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
            }
            bp.wand(GLATT, Muster::Farbe(farben::BETON_DUNKEL), &[s.p(-s.a, y0 - 0.02, 0.012), s.p(s.a, y0 - 0.02, 0.012), s.p(s.a, y0 + 0.02, 0.012), s.p(-s.a, y0 + 0.02, 0.012)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
        }
    }

    /// a frame of four boards before the wall round a hole
    #[allow(clippy::too_many_arguments)]
    fn umrahmung(&self, bp: &mut Bauplatz, s: &Rahmen, [x0, x1]: [f32; 2], [y0, y1]: [f32; 2], breit: f32, vor: f32, f: Fach) {
        let m = Muster::Farbe(f);
        let mut brett = |a: [f32; 2], b: [f32; 2]| {
            bp.wand(GLATT, m, &[s.p(a[0], b[0], vor), s.p(a[1], b[0], vor), s.p(a[1], b[1], vor), s.p(a[0], b[1], vor)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
        };
        brett([x0 - breit, x0], [y0, y1 + breit]);
        brett([x1, x1 + breit], [y0, y1 + breit]);
        brett([x0, x1], [y1, y1 + breit]);
        if vor < 0.055 {
            return;
        }
        for (x, d) in [(x0 - breit, -1.0f32), (x1 + breit, 1.0)] {
            bp.wand(GLATT, m, &[s.p(x, y0, 0.0), s.p(x, y0, vor), s.p(x, y1 + breit, vor), s.p(x, y1 + breit, 0.0)], s.d(d, 0.0, 0.0), &[[0.0; 2]; 4]);
        }
        bp.wand(GLATT, m, &[s.p(x0 - breit, y1 + breit, 0.0), s.p(x1 + breit, y1 + breit, 0.0), s.p(x1 + breit, y1 + breit, vor), s.p(x0 - breit, y1 + breit, vor)], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
    }

    /// shutters on their hinges: most lie at the wall, some stand off it, one here and there is shut
    fn laeden(&self, bp: &mut Bauplatz, s: &Rahmen, art: Art, x: f32, hw: f32, [y0, y1]: [f32; 2], [g, nr]: [u32; 2]) {
        let Some(l) = stoffe::laeden(art, self.t.fassade, self.stil.farbe) else { return };
        let b = hw.min(0.5);
        let w = |k: u32| wuerfel(self.wurf ^ nr.wrapping_mul(0x9E37_79B9), 620 + k);
        let bild = Bild::holz(rahmen::laden(l, self.stil.farbe & 4 == 0));
        let zu = w(0) < 0.035;
        for (i, q) in [-1.0f32, 1.0].into_iter().enumerate() {
            // (the angle off the wall; low down none reaches into the street)
            let weit = if g == 0 { 0.30 } else { 1.1 };
            let grad = if zu { 0.0 } else if w(1 + i as u32) < 0.78 { 0.05 + 0.06 * w(3) } else { 0.12 + (weit - 0.12) * w(4 + i as u32) };
            let (sn, cs) = (landstrich::math::sin(grad), landstrich::math::cos(grad));
            const DICK: f32 = 0.034;
            // (from its hinge outwards; shut it lies before the window)
            let angel = [x + q * (hw + if zu { 0.0 } else { 0.03 }), if zu { 0.006 } else { 0.030 }];
            let hin = if zu { [-q, 0.0] } else { [q * cs, sn] };
            let aus = [-hin[1] * q, cs];
            let e = |u: f32, d: f32| [angel[0] + hin[0] * b * u + aus[0] * d, angel[1] + hin[1] * b * u + aus[1] * d];
            let mut flaeche = |a: [f32; 2], c: [f32; 2], n: [f32; 2]| {
                let (l, r) = if a[0] < c[0] { (a, c) } else { (c, a) };
                let nn = s.d(n[0], 0.0, n[1]);
                bp.flaeche(bild.stoff(), &[s.p(l[0], y0, l[1]), s.p(r[0], y0, r[1]), s.p(r[0], y1, r[1]), s.p(l[0], y1, l[1])], bild.normale(nn), &[bild.an(0.0, 0.0), bild.an(1.0, 0.0), bild.an(1.0, 1.0), bild.an(0.0, 1.0)]);
            };
            flaeche(e(0.0, DICK), e(1.0, DICK), aus);
            if grad > 0.2 {
                flaeche(e(0.0, 0.0), e(1.0, 0.0), [-aus[0], -aus[1]]);
            }
            // (its outer edge, its top)
            let f = Muster::Farbe([farben::TUER_GRUEN, farben::TUER_BRAUN, farben::TUER_BLAU, farben::STOFF_HELL][l as usize & 3]);
            let (o, i) = (e(1.0, DICK), e(1.0, 0.0));
            bp.wand(GLATT, f, &[s.p(o[0], y0, o[1]), s.p(i[0], y0, i[1]), s.p(i[0], y1, i[1]), s.p(o[0], y1, o[1])], s.d(hin[0], 0.0, hin[1]), &[[0.0; 2]; 4]);
            let (p, r) = (e(0.0, DICK), e(0.0, 0.0));
            bp.wand(GLATT, f, &[s.p(o[0], y1, o[1]), s.p(i[0], y1, i[1]), s.p(r[0], y1, r[1]), s.p(p[0], y1, p[1])], [0.0, 1.0, 0.0], &[[0.0; 2]; 4]);
        }
    }

    /// a window round at its top, in a surround of stone, a hand before the wall
    fn bogenfenster(&self, bp: &mut Bauplatz, s: &Rahmen, x: f32, hw: f32, y: [f32; 2], art: Art, u: Bucht) {
        let kirche = art == Art::Kirche;
        let f = if kirche { farben::STEIN_HELL } else if self.t.fassade == Fassade::Putz { farben::STEIN } else if matches!(self.t.fassade, Fassade::Beton) { farben::BETON_DUNKEL } else { farben::KAMIN };
        self.bogen(bp, s, x, hw, y, if kirche { hw } else { 0.35 * hw }, if kirche { 0.22 } else { 0.16 }, self.fenster(art, [2.0 * hw, y[1] - y[0]], u), f);
    }

    /// (how high its round is, how broad the surround, its picture, the surround's colour)
    #[allow(clippy::too_many_arguments)]
    fn bogen(&self, bp: &mut Bauplatz, s: &Rahmen, x: f32, hw: f32, [y0, y1]: [f32; 2], rund: f32, rahmen: f32, b: Bild, f: Fach) {
        const N: usize = 7;
        let bogen = |mehr: f32| -> [[f32; 2]; N + 2] {
            let (h, r) = (hw + mehr, rund + mehr);
            let mut p = [[0.0; 2]; N + 2];
            p[0] = [-h, y0];
            for i in 0..N {
                let w = core::f32::consts::PI * (1.0 - i as f32 / (N - 1) as f32);
                p[i + 1] = [h * landstrich::math::cos(w), y1 - rund + r * landstrich::math::sin(w).max(0.0)];
            }
            p[N + 1] = [h, y0];
            p
        };
        let (innen, aussen) = (bogen(0.0), bogen(rahmen));
        let e: [V; N + 2] = core::array::from_fn(|i| s.p(x + innen[i][0], innen[i][1], 0.02));
        let z: [[f32; 2]; N + 2] = core::array::from_fn(|i| b.an(innen[i][0] / (2.0 * hw) + 0.5, (innen[i][1] - y0) / (y1 - y0)));
        bp.flaeche(b.stoff(), &e, b.normale(s.d(0.0, 0.0, 1.0)), &z);
        let m = Muster::Farbe(f);
        let v = 0.09;
        for i in 0..N + 1 {
            let (a, c, d, g) = (innen[i], innen[i + 1], aussen[i + 1], aussen[i]);
            bp.wand(GLATT, m, &[s.p(x + a[0], a[1], v), s.p(x + c[0], c[1], v), s.p(x + d[0], d[1], v), s.p(x + g[0], g[1], v)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
            let n = [-(c[1] - a[1]), c[0] - a[0]];
            bp.wand(GLATT, m, &[s.p(x + a[0], a[1], v), s.p(x + c[0], c[1], v), s.p(x + c[0], c[1], 0.0), s.p(x + a[0], a[1], 0.0)], s.d(-n[0], -n[1], 0.0), &[[0.0; 2]; 4]);
            bp.wand(GLATT, m, &[s.p(x + g[0], g[1], v), s.p(x + d[0], d[1], v), s.p(x + d[0], d[1], 0.0), s.p(x + g[0], g[1], 0.0)], s.d(n[0], n[1], 0.0), &[[0.0; 2]; 4]);
        }
        self.leiste(bp, s, [x - hw - 0.2, x + hw + 0.2], [y0 - 0.14, y0], 0.16, f);
    }

    /// a tower's openings: slits one over the other, two arches for the bells under its roof; its door; bands of stone
    fn turm(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2], frei: f32) {
        let t = self.t;
        let nah = self.stufe == Stufe::Nah;
        let kirche = matches!(self.haus.art, Hausart::Kirche | Hausart::Kapelle | Hausart::Kloster);
        let dunkel = (GLATT, Muster::Farbe(farben::STAHL_DUNKEL));
        let h = self.hoch;
        for g in 1..t.geschosse as i32 {
            let y = y0 + g as f32 * h;
            if y < frei + 0.3 {
                continue;
            }
            if g + 1 == t.geschosse as i32 && kirche {
                let zahl = if s.a > 2.6 { 2 } else { 1 };
                let hw = (0.20 * s.a).clamp(0.35, 0.75) * if zahl == 1 { 1.5 } else { 1.0 };
                for i in 0..zahl {
                    let x = if zahl == 1 { 0.0 } else { (i as f32 - 0.5) * 0.86 * s.a };
                    let k = [y + 0.10 * h, y + 0.10 * h + (0.62 * h).min(4.2 * hw)];
                    if nah {
                        self.bogen(bp, s, x, hw, k, hw, 0.16, Bild::Tafel(fenster::T_LUEFTER), farben::STEIN_HELL);
                    } else {
                        self.stueck(bp, s, dunkel, [x - hw, x + hw], k, 0.04);
                    }
                }
            } else if g & 1 == 1 || !kirche {
                let (hw, k) = (if kirche { 0.22 } else { 0.16 }, [y + 0.28 * h, y + 0.28 * h + if kirche { 1.35 } else { 1.0 }]);
                self.stueck(bp, s, dunkel, [-hw, hw], k, 0.03);
                if nah {
                    self.umrahmung(bp, s, [-hw, hw], k, 0.14, 0.08, if kirche { farben::STEIN_HELL } else { farben::STEIN });
                }
            }
            if kirche && g & 1 == 0 {
                if nah {
                    self.leiste(bp, s, [-s.a - 0.06, s.a + 0.06], [y - 0.12, y + 0.10], 0.09, farben::STEIN_HELL);
                } else {
                    self.stueck(bp, s, (GLATT, Muster::Farbe(farben::STEIN_HELL)), [-s.a, s.a], [y - 0.14, y + 0.12], 0.05);
                }
            }
        }
        if n == 0 && t.hat(merkmal::TUER) && frei < y0 + 0.5 {
            self.tuer(bp, s, 0.0, y0, t.geschosse as f32 * h, 0.03);
        }
        if nah && kirche {
            self.leiste(bp, s, [-s.a - 0.1, s.a + 0.1], [y1 - 0.35, y1], 0.20, farben::STEIN_HELL);
        }
    }

    /// the beams of a timbered storey
    fn fachwerk(&self, bp: &mut Bauplatz, s: &Rahmen, zahl: u32, feld: f32, [y0, y1]: [f32; 2], salz: u32) {
        let m = Muster::Meter(self.balkenfach());
        let h = y1 - y0;
        const VOR: f32 = super::tiefe::BALKEN_VOR;
        for i in 0..=zahl {
            for (nr, (b, breit)) in stoffe::balken(i + salz + (self.wurf >> 6 & 31)).into_iter().enumerate() {
                if breit <= 0.0 || (i == zahl && nr != 2) {
                    continue;
                }
                let x = |v: f32| (-s.a + (i as f32 + v) * feld).clamp(-s.a, s.a);
                let (a, e) = ([x(b[0]), y0 + b[1] * h], [x(b[2]), y0 + b[3] * h]);
                let (dx, dy) = (e[0] - a[0], e[1] - a[1]);
                let l = super::form::wurzel(dx * dx + dy * dy).max(1e-4);
                let (nx, ny) = (-dy / l * 0.5 * breit, dx / l * 0.5 * breit);
                let q = |p: [f32; 2], s2: f32, b: f32| s.p((p[0] + nx * s2).clamp(-s.a, s.a), p[1] + ny * s2, b);
                // (the grain runs along it; its sides, where the light rakes over the wall)
                let (vor, o) = (VOR + nr as f32 * 0.0006, 3.7 * (i * 11 + nr as u32) as f32 + 9.0);
                let z = [[o, 0.0], [o + l, 0.0], [o + l, breit], [o, breit]];
                bp.wand(stoffe::BALKEN, m, &[q(a, -1.0, vor), q(e, -1.0, vor), q(e, 1.0, vor), q(a, 1.0, vor)], s.d(0.0, 0.0, 1.0), &z);
                for s2 in [-1.0f32, 1.0] {
                    bp.wand(GLATT, Muster::Farbe(self.balkenfach()), &[q(a, s2, 0.0), q(e, s2, 0.0), q(e, s2, vor), q(a, s2, vor)], s.d(s2 * nx / (0.5 * breit), s2 * ny / (0.5 * breit), 0.0), &[[0.0; 2]; 4]);
                }
            }
        }
    }

    /// the timber's colour
    pub(super) fn balkenfach(&self) -> Fach {
        Fach(4 + (self.stil.farbe / 2 & 3), BALKEN_REIHE)
    }

    /// half a door's breadth, its height
    pub(super) fn tuermass(&self, h: f32) -> (f32, f32) {
        match self.stil.art {
            Art::Kirche => (1.3, 3.4f32.min(0.45 * h)),
            Art::Turm => (0.95, 2.7f32.min(0.4 * h)),
            Art::Hoch => (0.72, 2.75f32.min(0.84 * h)),
            Art::Band | Art::Glas | Art::Platte | Art::Loggia | Art::Zwei if h > 3.0 || self.t.geschosse > 2 => (0.85, 2.35f32.min(0.86 * h)),
            _ => (0.55, 2.12f32.min(0.86 * h)),
        }
    }

    /// a door at x on the floor y0, `b` behind the wall (more than 0: before it), the steps to it
    fn tuer(&self, bp: &mut Bauplatz, s: &Rahmen, x: f32, y0: f32, h: f32, b: f32) {
        let (halb, hoch) = self.tuermass(h);
        let k = [x - halb, x + halb];
        let w = self.haus.wurf >> 11;
        let u = Bucht { tuch: None, an: w & 7 < 4, samen: (w >> 3) as u8 };
        let bild = match self.stil.art {
            Art::Kirche | Art::Turm => Bild::Tafel(fenster::T_KIRCHTUER),
            Art::Band | Art::Glas => Bild::raum(rahmen::LADENTUER[1], [2.0 * halb, hoch], raeume::BUERO, u),
            a => Bild::raum(rahmen::tuer(!matches!(a, Art::Zwei | Art::Modern | Art::Platte | Art::Loggia), a == Art::Hoch, w), [2.0 * halb, hoch], raeume::TREPPE, u),
        };
        let portal = self.reich(0) && self.stil.art == Art::Hoch;
        if b < 0.0 {
            let (von, f) = if portal { (0.10, self.stein()) } else if self.t.fassade == Fassade::Fachwerk { (super::tiefe::BALKEN_VOR, self.balkenfach()) } else { (0.0, self.fach()) };
            self.laibung_mit(bp, s, k, [y0, y0 + hoch], [von, b], f);
        }
        self.bild(bp, s, k, [y0, y0 + hoch], b, bild);
        if portal {
            self.portal(bp, s, k, [y0, y0 + hoch]);
        } else if matches!(self.stil.art, Art::Hoch | Art::Kirche | Art::Turm) || self.t.fassade == Fassade::Fachwerk {
            self.umrahmung(bp, s, k, [y0, y0 + hoch], 0.18, 0.06, if self.t.fassade == Fassade::Fachwerk { farben::HOLZ_DUNKEL } else { farben::STEIN_HELL });
        } else if self.haus.wurf & 0x3000 == 0 || self.stil.art == Art::Modern {
            // (a small roof over it)
            self.leiste(bp, s, [k[0] - 0.35, k[1] + 0.35], [y0 + hoch + 0.12, y0 + hoch + 0.22], 1.0, farben::STAHL);
        }
        // ---- steps down to the ground
        let unter = (y0 - self.tief - 0.45).clamp(0.0, 1.6);
        let stufen = (unter / 0.17 + 0.6) as i32;
        let seitlich = if portal { 0.34 } else { 0.25 };
        for i in 0..stufen {
            let (o, vor) = (y0 - 0.02 - 0.17 * i as f32, 0.55 + 0.30 * i as f32);
            self.leiste(bp, s, [k[0] - seitlich, k[1] + seitlich], [if i + 1 == stufen { o - 0.5 } else { o - 0.17 }, o], vor, farben::STEIN);
        }
    }

    fn loggia(&self, bp: &mut Bauplatz, s: &Rahmen, k: [f32; 2], [fu, fo]: [f32; 2], u: Bucht) {
        let t = 1.15;
        let bruest = fu + 0.95;
        let f = [farben::STAHL_HELL, farben::BEIGE, farben::GRAU, farben::ORANGE][(self.haus.wurf >> 5) as usize & 3];
        self.laibung(bp, s, k, [fu, fo], t);
        self.bild(bp, s, k, [fu, fo], -t, self.fenster(Art::Loggia, [k[1] - k[0], fo - fu], u));
        self.leiste(bp, s, k, [fu - 0.05, bruest], 0.05, f);
        // (the parapet from behind)
        bp.wand(GLATT, Muster::Farbe(f), &[s.p(k[0], fu, -0.03), s.p(k[1], fu, -0.03), s.p(k[1], bruest, -0.03), s.p(k[0], bruest, -0.03)], s.d(0.0, 0.0, -1.0), &[[0.0; 2]; 4]);
    }

    /// a shop's front: posts, panes behind them, a door, the board with the name nobody reads, an awning
    fn laden(&self, bp: &mut Bauplatz, s: &Rahmen, [y0, y1]: [f32; 2]) {
        let zahl = ((2.0 * s.a / 4.0 + 0.5) as i32).max(1);
        let feld = 2.0 * s.a / zahl as f32;
        let h = y1 - y0;
        let oben = y0 + (0.77 * h).min(3.1);
        let pfosten = (0.10 * feld).min(0.28);
        let stein = Muster::Farbe(if self.haus.wurf & 1 == 0 { farben::STEIN_HELL } else { farben::STEIN });
        let k = self.haus.wurf >> 7;
        // (over the panes: the wall, the board)
        self.stueck(bp, s, self.stoff(), [-s.a, s.a], [oben, y1], 0.0);
        let schild = [farben::TUER_GRUEN, farben::WEINROT, farben::TUER_BLAU, farben::STOFF_HELL, farben::HOLZ, farben::STAHL_DUNKEL, farben::WEISS, farben::ROT][(k >> 3) as usize & 7];
        self.leiste(bp, s, [-s.a + 0.12, s.a - 0.12], [oben + 0.03, (oben + 0.62).min(y1 - 0.12)], 0.12, schild);
        self.leiste(bp, s, [-s.a, s.a], [y1 - 0.12, y1], 0.14, farben::STEIN_HELL);
        for i in 0..=zahl {
            let x = -s.a + i as f32 * feld;
            let (a, e) = ((x - pfosten).max(-s.a), (x + pfosten).min(s.a));
            self.stueck(bp, s, (GLATT, stein), [a, e], [y0, oben], 0.0);
        }
        let eingang = (k >> 6) as i32 % zahl;
        for i in 0..zahl {
            let x = -s.a + i as f32 * feld;
            let q = [x + pfosten, x + feld - pfosten];
            self.laibung(bp, s, q, [y0, oben], 0.30);
            // (what is sold there; one shop, one front)
            let (ware, front) = (raeume::LADEN + (k % 6) as u8, rahmen::SCHAUFENSTER[(k >> 12) as usize & 3]);
            let scheibe = |bp: &mut Bauplatz, [a, e]: [f32; 2], nr: u32| {
                // (panes no broader than such panes are)
                let zahl = ((e - a) / 1.9 + 0.7) as u32;
                for j in 0..zahl.max(1) {
                    let (x0, x1) = (a + (e - a) * j as f32 / zahl.max(1) as f32, a + (e - a) * (j + 1) as f32 / zahl.max(1) as f32);
                    let u = Bucht { tuch: None, an: (k >> 14) & 7 < 6, samen: (wuerfel(self.wurf, 90 + nr * 4 + j) * 256.0) as u8 };
                    self.bild(bp, s, [x0, x1], [y0, oben], -0.30, Bild::raum(front, [x1 - x0, oben - y0], ware, u));
                }
            };
            if i == eingang {
                let t = q[0] + 1.05f32.min(0.4 * (q[1] - q[0]));
                self.bild(bp, s, [q[0], t], [y0, oben], -0.30, Bild::raum(rahmen::LADENTUER[(front.0 == 2) as usize], [t - q[0], oben - y0], ware, Bucht { tuch: None, an: (k >> 14) & 7 < 6, samen: i as u8 }));
                scheibe(bp, [t, q[1]], i as u32);
            } else {
                scheibe(bp, q, i as u32);
            }
            if let Some((m, yo, yu, vor)) = self.markise(oben) {
                let n = s.d(0.0, 0.9, 0.43);
                for nn in [n, [-n[0], -n[1], -n[2]]] {
                    bp.flaeche(TAFEL, &[s.p(q[0], yu, vor), s.p(q[1], yu, vor), s.p(q[1], yo, 0.13), s.p(q[0], yo, 0.13)], nn, &[m.an(0.0, 0.0), m.an(1.0, 0.0), m.an(1.0, 1.0), m.an(0.0, 1.0)]);
                }
                for nn in [1.0f32, -1.0] {
                    bp.flaeche(TAFEL, &[s.p(q[0], yu - 0.22, vor), s.p(q[1], yu - 0.22, vor), s.p(q[1], yu, vor), s.p(q[0], yu, vor)], s.d(0.0, 0.0, nn), &[m.an(0.0, 0.0), m.an(1.0, 0.0), m.an(1.0, 0.2), m.an(0.0, 0.2)]);
                }
            }
        }
    }

    // ---- both

    /// the front's gates: how many, half their breadth, their height, what they look like
    fn tormass(&self, s: &Rahmen) -> (u32, f32, f32, Tafel) {
        use Hausart as H;
        let l = 2.0 * s.a;
        let w = (self.haus.wurf >> 8) as usize & 3;
        let h = self.t.geschosse as f32 * self.hoch;
        let z = |je: f32, hoechstens: u32| ((l / je) as u32).clamp(1, hoechstens);
        match self.haus.art {
            H::Garage => (z(3.2, 12), (0.42 * l).min(1.22), 2.15f32.min(h - 0.2), fenster::T_GARAGE[w]),
            H::Scheune | H::Stall | H::Schuppen | H::Bauernhaus | H::Forsthaus | H::Wassermuehle | H::Saegewerk => (z(13.0, 2), (0.30 * l).min(1.9), (0.74 * h).clamp(2.0, 4.0), fenster::T_SCHEUNE[w]),
            H::Fahrzeughalle | H::Feuerwehr => (z(5.6, 16), (0.42 * l).min(2.1), (0.80 * h).clamp(2.4, 4.4), fenster::T_ROLLTOR[if self.haus.art == H::Feuerwehr { 2 } else { w & 1 }]),
            H::Lokschuppen => (1, (0.36 * l).min(2.3), (0.86 * h).min(5.2), fenster::T_SCHEUNE[1]),
            H::Gueterhalle => (z(8.0, 8), 1.6, (0.62 * h).min(3.2), fenster::T_SCHEUNE[0]),
            _ => (z(14.0, 7), (0.30 * l).min(2.0), (0.70 * h).clamp(2.2, 4.4), fenster::T_ROLLTOR[w]),
        }
    }

    fn im_tor(&self, s: &Rahmen, x: f32) -> bool {
        let (zahl, halb, _, _) = self.tormass(s);
        (0..zahl).any(|i| ((-s.a + (i as f32 + 0.5) * 2.0 * s.a / zahl as f32) - x).abs() < halb + 0.9)
    }

    fn tore(&self, bp: &mut Bauplatz, s: &Rahmen, [y0, _]: [f32; 2]) {
        let t = self.t;
        let nah = self.stufe == Stufe::Nah;
        if t.hat(merkmal::TORE) && s.a > 0.9 {
            let (zahl, halb, hoch, bild) = self.tormass(s);
            let auf = if t.hat(merkmal::RAMPE) { 1.1 } else { 0.0 };
            for i in 0..zahl {
                let x = -s.a + (i as f32 + 0.5) * 2.0 * s.a / zahl as f32;
                let (k, y) = ([x - halb, x + halb], [y0 + auf - 0.05, y0 + auf + hoch]);
                self.bild(bp, s, k, y, if nah { 0.03 } else { 0.05 }, Bild::Tafel(bild));
                if nah {
                    self.umrahmung(bp, s, k, y, 0.16, 0.08, if t.fassade == Fassade::Blech { farben::STAHL_DUNKEL } else { farben::STEIN });
                    if auf == 0.0 {
                        // (a slope to the ground)
                        self.leiste(bp, s, [k[0] - 0.1, k[1] + 0.1], [self.tief, y0 - 0.02], 0.9, farben::BETON);
                    }
                }
            }
        }
        if t.hat(merkmal::RAMPE) {
            self.leiste(bp, s, [-s.a, s.a], [self.tief, y0 + 1.05], 2.4, farben::BETON);
            if nah {
                self.leiste(bp, s, [-s.a, s.a], [y0 + 4.5, y0 + 4.62], 3.4, farben::STAHL);
            }
        }
        if !nah && t.hat(merkmal::TUER) && !t.hat(merkmal::LADEN) {
            let (halb, hoch) = self.tuermass(self.hoch);
            let zahl = self.felder(s, 0, 0).1;
            let x = -s.a + (zahl as f32 / 2.0) as u32 as f32 * 2.0 * s.a / zahl as f32 + s.a / zahl as f32;
            self.stueck(bp, s, (GLATT, Muster::Farbe([farben::TUER_BRAUN, farben::TUER_GRUEN, farben::HOLZ, farben::TUER_BLAU][(self.haus.wurf >> 11) as usize & 3])), [x - halb, x + halb], [y0, y0 + hoch], 0.05);
        }
    }

    /// (the wall, the first storey, every so many bays, the first of them) where a house has its balconies
    fn balkone(&self, s: &Rahmen) -> Option<(usize, u32, u32, u32)> {
        let t = self.t;
        let (art, zahl) = self.felder(s, 0, 1);
        // (to the street at slabs and towers, to the yard at the others)
        let vorn = matches!(self.haus.art, Hausart::Plattenbau | Hausart::Zeile | Hausart::Hochhaus | Hausart::Punkthaus) && self.haus.wurf & 2 == 0;
        let je = if zahl > 4 { 3 } else { 2 };
        (t.hat(merkmal::BALKONE) && art != Art::Loggia && zahl >= 2).then(|| (if vorn { 0 } else { 2 }, u32::from(t.geschosse > 1), je, (self.haus.wurf >> 17) % je.min(zahl)))
    }

    /// is there a balcony before a bay (its window is a door)
    fn balkon_an(&self, s: &Rahmen, n: usize, g: u32, i: u32) -> bool {
        self.balkone(s).is_some_and(|(wand, ab, je, i0)| n == wand && g >= ab && i >= i0 && (i - i0) % je == 0) || self.strassenbalkone(s, n).is_some_and(|q| i == q && g >= 1 && (g as i32) < (self.t.geschosse as i32 - 1).min(4))
    }

    /// balconies, bays that stand out, a clock
    fn vorbauten(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2]) {
        let t = self.t;
        let nah = self.stufe == Stufe::Nah;
        let (art, zahl) = self.felder(s, n, 1);
        let feld = 2.0 * s.a / zahl as f32;
        // ---- balconies
        if let Some((_, von, je, i0)) = self.balkone(s).filter(|b| b.0 == n) {
            let von = von as i32;
            let _ = art;
            let f = [farben::STAHL_DUNKEL, farben::STAHL_HELL, farben::BEIGE, farben::WEISS, farben::GRAU, farben::TUER_GRUEN, farben::BETON, farben::ORANGE][(self.haus.wurf >> 14) as usize & 7];
            for g in von..t.geschosse as i32 {
                let y = y0 + g as f32 * self.hoch;
                let mut i = i0;
                while i < zahl {
                    let x = -s.a + (i as f32 + 0.5) * feld;
                    let (hb, vor) = ((0.5 * feld + 0.25).min(1.75), 1.25);
                    let k = [(x - hb).max(-s.a), (x + hb).min(s.a)];
                    if nah {
                        self.auf_balkon(bp, s, k, y, vor, i * 31 + g as u32 * 7 + n as u32);
                        self.leiste(bp, s, k, [y - 0.12, y + 0.05], vor, farben::BETON);
                        let gitter = self.haus.wurf >> 13 & 1 == 0;
                        for (a, b) in [([k[0], k[1]], None), ([0.0, vor], Some(k[0])), ([0.0, vor], Some(k[1]))] {
                            let p = |u: f32, y: f32| match b { None => s.p(u, y, vor), Some(x) => s.p(x, y, u) };
                            let nn = match b { None => s.d(0.0, 0.0, 1.0), Some(x) => s.d(if x == k[0] { -1.0 } else { 1.0 }, 0.0, 0.0) };
                            if gitter {
                                // (a rail and bars)
                                bp.stab(GLATT, f, p(a[0], y + 1.05), p(a[1], y + 1.05), 0.05);
                                super::zaun::blatt(bp, &[p(a[0], y + 0.05), p(a[1], y + 0.05)], 3, 1.6, 0.0, 1.0);
                            } else {
                                for d in [1.0f32, -1.0] {
                                    bp.wand(GLATT, Muster::Farbe(f), &[p(a[0], y + 0.02), p(a[1], y + 0.02), p(a[1], y + 1.05), p(a[0], y + 1.05)], [nn[0] * d, 0.0, nn[2] * d], &[[0.0; 2]; 4]);
                                }
                            }
                        }
                    } else {
                        // (a tray: front and floor)
                        self.stueck(bp, s, (GLATT, Muster::Farbe(f)), k, [y - 0.1, y + 1.0], vor);
                        bp.wand(GLATT, Muster::Farbe(farben::BETON_DUNKEL), &[s.p(k[0], y - 0.1, 0.0), s.p(k[1], y - 0.1, 0.0), s.p(k[1], y - 0.1, vor), s.p(k[0], y - 0.1, vor)], [0.0, -1.0, 0.0], &[[0.0; 2]; 4]);
                        for x in k {
                            bp.wand(GLATT, Muster::Farbe(f), &[s.p(x, y - 0.1, 0.0), s.p(x, y - 0.1, vor), s.p(x, y + 1.0, vor), s.p(x, y + 1.0, 0.0)], s.d(if x == k[0] { -1.0 } else { 1.0 }, 0.0, 0.0), &[[0.0; 2]; 4]);
                        }
                    }
                    i += je;
                }
            }
        }
        // ---- a bay over the first floors, of its own colour now and then
        if t.hat(merkmal::ERKER) && n == 0 && t.geschosse >= 2 && s.a > 2.6 {
            let x = if self.w(31) < 0.5 { 0.0 } else { (self.w(32) - 0.5) * (2.0 * s.a - 4.0) };
            let (hb, vor) = (1.25f32, 0.85);
            let (a, e) = (y0 + self.hoch - 0.1, if t.geschosse > 3 { y1 - self.hoch } else { y1 - 0.05 });
            let wand = self.stoff();
            let q = Rahmen { o: s.p(x, 0.0, 0.5 * vor), u: s.u, v: s.v, a: hb, b: 0.5 * vor };
            // (in the middle distance only its front has windows)
            let geschosse = ((e - a) / self.hoch + 0.5) as i32;
            for n in [0usize, 1, 3] {
                let w = q.seite(n);
                let m = masse(self.stil.art);
                let halb = if n == 0 { 0.78 } else { 0.24 };
                if !nah {
                    self.stueck(bp, &w, wand, [-w.a, w.a], [a, e], 0.0);
                    for g in 0..if n == 0 { geschosse } else { 0 } {
                        let y = y0 + (g + 1) as f32 * self.hoch;
                        let (fu, fo) = (y + m.unten * self.hoch, y + m.oben * self.hoch);
                        self.bild(bp, &w, [-halb, halb], [fu, fo], 0.03, self.fenster(self.stil.art, [2.0 * halb, fo - fu], self.bucht(n, g as u32 + 1, 3)));
                    }
                    continue;
                }
                let stein = self.stein();
                let mut unten = a;
                for g in 0..geschosse {
                    let y = y0 + (g + 1) as f32 * self.hoch;
                    let (fu, fo) = (y + m.unten * self.hoch, y + m.oben * self.hoch);
                    // (the wall under the window, beside it; the rest with the next storey)
                    self.stueck(bp, &w, wand, [-w.a, w.a], [unten, fu], 0.0);
                    self.stueck(bp, &w, wand, [-w.a, -halb], [fu, fo], 0.0);
                    self.stueck(bp, &w, wand, [halb, w.a], [fu, fo], 0.0);
                    unten = fo;
                    self.laibung_mit(bp, &w, [-halb, halb], [fu, fo], [0.045, -0.09], stein);
                    self.bild(bp, &w, [-halb, halb], [fu, fo], -0.09, self.fenster(self.stil.art, [2.0 * halb, fo - fu], self.bucht(n, g as u32 + 1, 3)));
                    self.umrahmung(bp, &w, [-halb, halb], [fu, fo], 0.10, 0.045, stein);
                    self.sohlbank(bp, &w, [-halb - 0.04, halb + 0.04], fu, 0.11, stein, true);
                    if n == 0 {
                        // (a panel under it)
                        self.umrahmung(bp, &w, [-halb + 0.06, halb - 0.06], [fu - 0.52, fu - 0.22], 0.05, 0.03, stein);
                    }
                    if g > 0 {
                        self.profil(bp, &w, [-w.a - 0.06, w.a + 0.06], y, &[[0.0, -0.08], [0.05, -0.05], [0.08, 0.0], [0.08, 0.04], [0.0, 0.08]], stein, true);
                    }
                }
                self.stueck(bp, &w, wand, [-w.a, w.a], [unten, e], 0.0);
                self.profil(bp, &w, [-w.a - 0.09, w.a + 0.09], e - 0.16, &[[0.0, 0.0], [0.05, 0.03], [0.07, 0.08], [0.13, 0.11], [0.13, 0.17]], stein, true);
                self.profil(bp, &w, [-w.a - 0.06, w.a + 0.06], a - 0.02, &[[0.0, 0.0], [0.07, 0.03], [0.09, 0.09], [0.05, 0.14], [0.0, 0.16]], stein, true);
            }
            // (its foot, its roof)
            let p = |a: f32, y: f32, b: f32| s.p(x + a, y, b);
            let stein = Muster::Farbe(farben::STEIN_HELL);
            for (c, d, n) in [([p(-hb, a, vor), p(hb, a, vor), p(hb * 0.5, a - 0.55, 0.0), p(-hb * 0.5, a - 0.55, 0.0)], 4, s.d(0.0, -0.8, 0.6)), ([p(-hb, a, 0.0), p(-hb, a, vor), p(-hb * 0.5, a - 0.55, 0.0), p(-hb * 0.5, a - 0.55, 0.0)], 3, s.d(-0.7, -0.7, 0.0)), ([p(hb, a, 0.0), p(hb, a, vor), p(hb * 0.5, a - 0.55, 0.0), p(hb * 0.5, a - 0.55, 0.0)], 3, s.d(0.7, -0.7, 0.0))] {
                bp.wand(GLATT, stein, &c[..d], n, &[[0.0; 2]; 4][..d]);
            }
            let dach = Muster::Farbe(if self.w(33) < 0.5 { farben::KUPFER } else { farben::dach(t.dachfarbe, 0) });
            let o = 0.12;
            bp.wand(GLATT, dach, &[p(-hb - o, e, vor + o), p(hb + o, e, vor + o), p(hb * 0.6, e + 0.75, 0.0), p(-hb * 0.6, e + 0.75, 0.0)], s.d(0.0, 0.7, 0.7), &[[0.0; 2]; 4]);
            for d in [-1.0f32, 1.0] {
                bp.wand(GLATT, dach, &[p(d * (hb + o), e, vor + o), p(d * (hb + o), e, 0.0), p(d * hb * 0.6, e + 0.75, 0.0)], s.d(0.8 * d, 0.6, 0.0), &[[0.0; 2]; 3]);
            }
        }
        self.strassenbalkon(bp, s, n, y0);
        if !nah && self.reich(n) {
            self.zier_fern(bp, s, n, [y0, y1]);
        }
        // ---- a clock high up
        if t.hat(merkmal::UHR) && (n == 0 || self.t.breit < 13.0) {
            let r = (0.24 * s.a.min(6.0)).clamp(0.6, 1.5);
            let y = y1 - r - 1.0 + if hat_giebel(t, n) { 1.4 } else { 0.0 };
            // (at a low house a small one over its door, under the windows of the first floor)
            let klein = n == 0 && t.hat(merkmal::TUER) && t.geschosse < 4 && !matches!(self.stil.art, Art::Turm | Art::Kirche);
            let (x, y, r) = if klein { (self.achse(s, n, self.felder(s, n, 0).1 / 2).0, y0 + self.hoch + 0.08, 0.46) } else { (0.0, y, r) };
            // (a disc: the picture's corners are not of it)
            let uhr = Bild::Tafel(fenster::T_UHR);
            let ecke = |i: u32| { let w = (i as f32 + 0.5) * core::f32::consts::TAU / 8.0; (landstrich::math::cos(w) * 1.04, landstrich::math::sin(w) * 1.04) };
            let p: [V; 8] = core::array::from_fn(|i| { let (a, b) = ecke(i as u32); s.p(x + r * a, y + r * b, 0.14) });
            let q: [[f32; 2]; 8] = core::array::from_fn(|i| { let (a, b) = ecke(i as u32); uhr.an(0.5 + 0.5 * a, 0.5 + 0.5 * b) });
            bp.flaeche(uhr.stoff(), &p, s.d(0.0, 0.0, 1.0), &q);
        }
    }

    /// windows in a gable
    fn giebelfenster(&self, bp: &mut Bauplatz, s: &Rahmen, y1: f32) {
        let t = self.t;
        let g = giebel(t.dach);
        if t.dach == Dachform::Tonne && t.dachhoch > 1.9 && s.a > 3.5 {
            // ---- under a vault one broad window, round as the vault is
            let hw = (0.42 * s.a).min(6.5);
            let h = (0.80 * t.dachhoch).min(0.72 * hw);
            if self.stufe == Stufe::Nah {
                self.bogen(bp, s, 0.0, hw, [y1 + 0.18, y1 + 0.18 + h], h - 0.1, 0.24, Bild::raum(rahmen::fenster(Art::Werk, self.stil.farbe, false), [2.0 * hw, h], raeume::HALLE, self.bucht(1, 3, 0)), farben::STEIN_HELL);
            } else {
                self.stueck(bp, s, (GLATT, Muster::Farbe(farben::GLAS)), [-0.8 * hw, 0.8 * hw], [y1 + 0.18, y1 + 0.18 + 0.7 * h], 0.03);
            }
            return;
        }
        if g.is_empty() || t.dachhoch < 2.6 || !matches!(self.stil.art, Art::Klein | Art::Hoch | Art::Zwei | Art::Modern) {
            return;
        }
        // (a gable that shows itself stands two fingers before the wall: dach.rs)
        let vor = if t.hat(merkmal::ZIERGIEBEL) { 0.022 } else { 0.0 };
        // (how far from the middle the gable reaches at a height)
        let weit = |h: f32| {
            let h = h / t.dachhoch;
            g.windows(2).find(|w| h >= w[0].1 && h <= w[1].1).map_or(0.0, |w| w[0].0 + (w[1].0 - w[0].0) * (h - w[0].1) / (w[1].1 - w[0].1).max(1e-3)) * s.a
        };
        let m = masse(self.stil.art);
        let nah = self.stufe == Stufe::Nah;
        let mut y = y1 + 0.05;
        for etage in 0..3 {
            let (fu, fo) = (y + 0.55, y + 0.55 + (m.oben - m.unten) * self.hoch * if etage == 0 { 0.92 } else { 0.7 });
            if fo + 0.35 > y1 + t.dachhoch {
                break;
            }
            let platz = weit(fo - y1 + 0.35);
            let hw = m.halb * m.feld * if etage == 0 { 0.92 } else { 0.7 };
            let zahl = ((2.0 * platz / (2.0 * hw + 1.0)) as i32).min(5);
            for i in 0..zahl {
                let x = (i as f32 - 0.5 * (zahl - 1) as f32) * (2.0 * hw + 1.0).max(m.feld * 0.9);
                if x.abs() + hw > platz {
                    continue;
                }
                let k = [x - hw, x + hw];
                self.bild(bp, s, k, [fu, fo], 0.02 + vor, self.fenster(self.stil.art, [2.0 * hw, fo - fu], self.bucht(1, 9 + etage, i as u32)));
                if nah {
                    self.umrahmung(bp, s, k, [fu, fo], 0.09, 0.056 + vor, if t.fassade == Fassade::Fachwerk { farben::HOLZ_DUNKEL } else { farben::STEIN_HELL });
                    self.leiste(bp, s, [k[0] - 0.12, k[1] + 0.12], [fu - 0.09, fu], 0.09, farben::STEIN);
                }
            }
            y += self.hoch * 0.98;
        }
        if t.fassade == Fassade::Fachwerk {
            // (a beam at every floor of the gable; near by the posts between them)
            let f = Muster::Farbe(Fach(4 + (self.stil.farbe / 2 & 3), BALKEN_REIHE));
            let mut h = 0.15;
            while h < t.dachhoch - 0.6 {
                let w = weit(h);
                bp.wand(GLATT, f, &[s.p(-w, y1 + h - 0.09, 0.03), s.p(w, y1 + h - 0.09, 0.03), s.p(weit(h + 0.09), y1 + h + 0.09, 0.03), s.p(-weit(h + 0.09), y1 + h + 0.09, 0.03)], s.d(0.0, 0.0, 1.0), &[[0.0, 0.0], [2.0 * w, 0.0], [2.0 * w, 0.0], [0.0, 0.0]]);
                let mut x = -((w / 1.1) as i32) as f32 * 1.1;
                while nah && x <= w - 0.2 && self.hoch > 0.0 {
                    let oben = (h + 0.98 * self.hoch).min(t.dachhoch);
                    // (up to the slope)
                    let mut o = h;
                    while o < oben && weit(o + 0.1) > x.abs() + 0.05 {
                        o += 0.1;
                    }
                    if o > h + 0.3 {
                        bp.wand(GLATT, f, &[s.p(x - 0.08, y1 + h, 0.026), s.p(x + 0.08, y1 + h, 0.026), s.p(x + 0.08, y1 + o, 0.026), s.p(x - 0.08, y1 + o, 0.026)], s.d(0.0, 0.0, 1.0), &[[0.0; 2]; 4]);
                    }
                    x += 1.1;
                }
                h += self.hoch * 0.98;
            }
        }
    }

    /// what runs along a wall: the foot, cornices, a gutter's pipe
    fn gesimse(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2]) {
        let t = self.t;
        if t.ab > 0.05 || 2.0 * s.a < 2.0 {
            return;
        }
        let laden = n == 0 && t.hat(merkmal::LADEN);
        let hoch = t.geschosse as f32 * self.hoch;
        match self.stil.art {
            Art::Hoch if matches!(t.fassade, Fassade::Putz | Fassade::Backstein | Fassade::Klinker | Fassade::Sandstein) => {
                self.gurte(bp, s, n, y0, laden);
            }
            Art::Kirche => {
                self.leiste(bp, s, [-s.a, s.a], [y1 - 0.40, y1 - 0.05], 0.22, farben::STEIN_HELL);
                if hoch > 8.0 && !t.hat(merkmal::UHR) && t.breit > 7.5 && n & 1 == 1 && 2.0 * s.a > 12.0 {
                    // (buttresses between the windows)
                    let zahl = self.felder(s, n, 0).1;
                    for i in 0..=zahl {
                        let x = (-s.a + i as f32 * 2.0 * s.a / zahl as f32).clamp(-s.a + 0.4, s.a - 0.4);
                        let (st, m) = self.stoff();
                        let q = s.p(x, 0.0, 0.45);
                        bp.kasten(st, m, q, s.u, s.v, [0.38, 0.45], [self.tief, y0 + 0.72 * hoch], false);
                    }
                }
            }
            _ => {}
        }
        self.traufgesims(bp, s, n, y1);
        if !matches!(self.stil.art, Art::Ohne | Art::Turm) && !laden && matches!(t.fassade, Fassade::Putz | Fassade::Fachwerk | Fassade::Backstein | Fassade::Holz | Fassade::Schindeln | Fassade::Sandstein) && !(n == 0 && t.hat(merkmal::TORE)) {
            // (the foot of stone, as far as the door)
            const VOR: f32 = super::tiefe::SOCKEL_VOR;
            let (halb, _) = self.tuermass(self.hoch);
            let zahl = self.felder(s, n, 0).1;
            let x = -s.a + ((zahl / 2) as f32 + 0.5) * 2.0 * s.a / zahl as f32;
            let teile: &[[f32; 2]] = &if n == 0 && t.hat(merkmal::TUER) { [[-s.a, x - halb], [x + halb, s.a]] } else { [[-s.a, s.a], [0.0, 0.0]] };
            for k in teile {
                if k[1] - k[0] > 0.1 {
                    self.stueck(bp, s, (stoffe::BETON, Muster::Meter(if t.fassade == Fassade::Fachwerk { farben::STEIN } else { farben::SOCKEL })), *k, [y0, y0 + 0.42], VOR);
                    self.stueck(bp, s, (stoffe::BETON, Muster::Meter(if t.fassade == Fassade::Fachwerk { farben::STEIN } else { farben::SOCKEL })), *k, [self.tief, y0], VOR);
                    let m = Muster::Farbe(farben::STEIN);
                    bp.wand(GLATT, m, &[s.p(k[0], y0 + 0.42, VOR), s.p(k[1], y0 + 0.42, VOR), s.p(k[1], y0 + 0.47, 0.0), s.p(k[0], y0 + 0.47, 0.0)], [0.0, 0.8, 0.6], &[[0.0; 2]; 4]);
                }
            }
        }
        // (a pipe down from the gutter at one end)
        if t.dach != Dachform::Ohne && !hat_giebel(t, n) && !matches!(self.stil.art, Art::Ohne | Art::Turm) && !t.hat(merkmal::RUND) && n & 1 == 0 {
            let x = if self.haus.wurf >> 19 & 1 == 0 { -s.a + 0.18 } else { s.a - 0.18 };
            bp.rohr(GLATT, farben::ZINK, s.p(x, self.tief + 0.2, 0.09), s.p(x, y1 - 0.02, 0.09), [0.05, 0.05], 5);
        }
    }

    /// what a town shows itself with: pilasters at the corners and between every few windows, over the ground floor
    fn pilaster(&self, bp: &mut Bauplatz, s: &Rahmen, n: usize, [y0, y1]: [f32; 2]) {
        let t = self.t;
        if t.geschosse < 2 || s.a < 3.0 {
            return;
        }
        let zahl = self.felder(s, n, 1).1;
        let feld = 2.0 * s.a / zahl as f32;
        let je = if zahl > 8 { 3 } else { 2 };
        let f = if self.haus.wurf & 0x700 == 0 { farben::WEISS } else { farben::STEIN_HELL };
        let (a, e) = (y0 + self.hoch + 0.1, y1 - 0.42);
        for i in 0..=zahl {
            let rand = i == 0 || i == zahl;
            if !rand && (i % je != 0 || zahl - i < 2) {
                continue;
            }
            // (it fits between two windows, a corner's is broader)
            let b = (if rand { 0.55f32 } else { 0.42 }).min(0.42 * feld);
            let x = (-s.a + i as f32 * feld).clamp(-s.a + 0.5 * b, s.a - 0.5 * b);
            if self.stufe == Stufe::Nah {
                self.leiste(bp, s, [x - 0.5 * b, x + 0.5 * b], [a, e], 0.12, f);
                self.leiste(bp, s, [x - 0.5 * b - 0.09, x + 0.5 * b + 0.09], [e - 0.38, e], 0.21, f);
                self.leiste(bp, s, [x - 0.5 * b - 0.07, x + 0.5 * b + 0.07], [a, a + 0.30], 0.18, f);
            } else {
                self.stueck(bp, s, (GLATT, Muster::Farbe(f)), [x - 0.5 * b, x + 0.5 * b], [a, e], 0.06);
            }
        }
    }

    /// a round wing: a tower, a silo, a tank
    pub fn rund(&self, bp: &mut Bauplatz) {
        let t = self.t;
        let r = self.r.a.min(self.r.b);
        let n = match self.stufe { Stufe::Nah => if r > 8.0 { 32 } else { 20 }, Stufe::Mittel | Stufe::Weit => 14, Stufe::Fern => 8 };
        let (y0, y1) = (if t.ab > 0.05 { self.null + t.ab } else { self.tief }, self.null + t.ab + t.geschosse as f32 * self.hoch);
        let o = self.r.p(0.0, 0.0, 0.0);
        if self.stufe == Stufe::Nah {
            // (of the wall's own stones)
            let (st, m) = self.stoff();
            let e = |i: usize, y: f32| { let w = i as f32 * core::f32::consts::TAU / n as f32; [o[0] + r * landstrich::math::cos(w), y, o[2] + r * landstrich::math::sin(w)] };
            let je = core::f32::consts::TAU * r / n as f32;
            for i in 0..n {
                let w = (i as f32 + 0.5) * core::f32::consts::TAU / n as f32;
                let (a, b) = (i as f32 * je, (i + 1) as f32 * je);
                bp.wand(st, m, &[e(i, y0), e(i + 1, y0), e(i + 1, y1), e(i, y1)], [landstrich::math::cos(w), 0.0, landstrich::math::sin(w)], &[[a, y0 - self.null + 60.0], [b, y0 - self.null + 60.0], [b, y1 - self.null + 60.0], [a, y1 - self.null + 60.0]]);
            }
        } else {
            bp.dreh(GLATT, self.fach(), o, &[[r, y0], [r, y1]], n);
        }
        if self.stufe == Stufe::Fern || self.stil.art == Art::Ohne {
            return;
        }
        // (windows on four sides)
        let ab = self.null + t.ab;
        if self.stil.art == Art::Turm {
            for g in 0..t.geschosse {
                let w = Rahmen { a: r, b: r * 0.99, ..self.r }.seite(g as usize);
                let y = ab + (g as f32 + 0.35) * self.hoch;
                self.stueck(bp, &w, (GLATT, Muster::Farbe(farben::STAHL_DUNKEL)), [-0.16, 0.16], [y, y + 1.0], 0.04);
                if self.stufe == Stufe::Nah {
                    self.umrahmung(bp, &w, [-0.16, 0.16], [y, y + 1.0], 0.14, 0.09, farben::STEIN);
                }
            }
            return;
        }
        for g in 0..t.geschosse {
            let m = masse(self.stil.art);
            let (fu, fo) = (ab + (g as f32 + m.unten) * self.hoch, ab + (g as f32 + m.oben) * self.hoch);
            let hw = (m.halb * m.feld).min(0.42 * r);
            for q in 0..4 {
                let w = Rahmen { a: r, b: r * 0.985, ..self.r }.seite(q);
                self.bild(bp, &w, [-hw, hw], [fu, fo], 0.05, self.fenster(self.stil.art, [2.0 * hw, fo - fu], self.bucht(q, g as u32, 0)));
                if self.stufe == Stufe::Nah {
                    self.umrahmung(bp, &w, [-hw, hw], [fu, fo], 0.14, 0.11, farben::STEIN_HELL);
                }
            }
        }
    }
}

/// the row of farben.rs that holds the timbers' colours
pub const BALKEN_REIHE: u8 = 240;

/// a picture that is put on a face
#[derive(Clone, Copy, Debug)]
pub enum Bild {
    Tafel(Tafel),
    /// a cell of the joiner's sheet (rahmen.rs), what its corners say of it: the whole parts of their uv, the length of their normals (render3d's Rooms)
    Zelle(Zelle, [f32; 2], f32),
}

impl Bild {
    /// a window or a door `m` large (breadth, height), what room lies behind its panes, what hangs there and whether its lamp is on
    pub fn raum(z: Zelle, m: [f32; 2], raum: u8, u: Bucht) -> Bild {
        // (what its bay says, as the pictures of storeys have it; barns and churches have no lamps on)
        let tuch = u.tuch.filter(|_| matches!(raum, raeume::WOHNEN | raeume::KUECHE | raeume::BUERO | raeume::KLASSE));
        let an = u.an && !matches!(raum, raeume::LEER | raeume::KIRCHE);
        Bild::Zelle(z, [render3d::Rooms::metres(m[0]), render3d::Rooms::metres(m[1])], render3d::Rooms::code(u.samen, raum, an, tuch))
    }

    /// something of wood without glass
    pub fn holz(z: Zelle) -> Bild {
        Bild::raum(z, [1.0, 1.0], raeume::LEER, Bucht { tuch: None, an: false, samen: 0 })
    }

    pub fn stoff(self) -> Stoff {
        match self {
            Bild::Zelle(..) => FENSTER,
            Bild::Tafel(_) => TAFEL,
        }
    }

    /// the normal its corners get
    pub fn normale(self, n: V) -> V {
        match self {
            Bild::Zelle(_, _, l) => n.map(|v| v * l),
            Bild::Tafel(_) => n,
        }
    }

    /// (0 .. 1, 0 .. 1 up) of it
    #[inline]
    pub fn an(self, x: f32, y: f32) -> [f32; 2] {
        match self {
            Bild::Zelle(z, m, _) => { let q = z.an(x, y); [m[0] + q[0], m[1] + q[1]] }
            Bild::Tafel(t) => t.an(x, y),
        }
    }
}

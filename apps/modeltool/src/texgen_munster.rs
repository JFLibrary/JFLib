// texgen_munster -- (Munster) the texture kinds of the training area in the Lüneburg Heath (content/munster): its ground (heather in
// bloom, dry grass, heath sand, the wood's floor, slabs of a military road), its plants (bark of pine and birch, needles and blossom as
// the mass of a crown or a cushion and as sprays cut out by alpha), an erratic boulder's granite, shuttered concrete, ribbed sheet metal,
// wire mesh; and the paint of its vehicles, whole and burnt.  The same rules as texgen.rs (patterns on the torus [0, 1)², an integer hash, + - * / and the correctly rounded square root:
// the same bytes on every target); not in texgen::KINDS: the style sample's checksum stays.
//
// Two things carry nearly all of it: strokes (striche: short blades at jittered points of a periodic grid, each in a direction of its
// own, the topmost of a few layers wins) and stars (stern: blades from a middle out, their number around it found by a direction's
// pseudo angle, no arc tangent): needles round the end of a shoot, a tuft of grass from above.
//
// A card's texture stands on its lower edge; the border is clear.  In the functions v runs down, from the top of what is drawn (0) to its
// foot (1), as in a picture; texel() turns it round, for the UV of a wall, a trunk, a card grow upwards (geom: v = y).

use geom::math::{abs, floor, sqrt};

use crate::texgen::{Px, Rgb, TexSpec, clamp01, fbm, h2, mix, rnd, rnd_id, scale, smoothstep, tint, vnoise, worley, wrap};

/// the kinds, with what they are for
pub const KINDS: &[(&str, &str)] = &[
    ("heath", "Heideboden: Polster in Blüte (color) über Grün (color2), Streu und Moos dazwischen; wear: wie viel Streu"),
    ("drygrass", "trockener Heiderasen von oben: Büschel aus Halmen, Stroh (color) und Gelbgrün (color2)"),
    ("heathsand", "Heidesand, zertreten und befahren, mit kleinen Steinen; wear: wie viele"),
    ("forestfloor", "Waldboden unter Kiefern: Nadeln (color2), Zapfen, Moos, Reisig auf dunkler Erde (color)"),
    ("roadslab", "Betonplatten einer Panzerstraße, 2 x 2 je Kachel: Fugen, Reifenspuren, Risse, Flecken (wear)"),
    ("asphalt", "Asphalt einer Straße, v läuft mit ihr: Splitt, zwei Spuren, Flicken, vergossene Risse (wear)"),
    ("paver", "Verbundpflaster im Fischgrät, Steine 1 zu 2 (color, einzelne color2); count: halbe Steine je Kachel (32, durch 4 teilbar)"),
    ("clinker", "Norddeutscher Klinker im Verband aus zwei Läufern und einem Binder (color), dunkle Fugen (color2); count: Schichten je Kachel (26, gerade)"),
    ("pantile", "Dachpfannen: Reihen entlang u, jede Pfanne eine Welle, unten die Kante auf der nächsten Reihe; count: Pfannen je Kachel und Richtung (8)"),
    ("pinebark", "Kiefernrinde, v die Höhe des Stamms: unten grau und gefurcht (color), oben fuchsrot und dünn (color2)"),
    ("birchbark", "Birkenrinde, v die Höhe des Stamms: unten dunkel und rissig, darüber weiß (color) mit schwarzen Malen, die obersten 12 % braune Zweige"),
    ("pineneedles", "Kiefernnadeln als Masse: Sterne aus Nadeln übereinander (color) über dunklem Grund (color2); count: Sterne je Seite (8)"),
    ("pinespray", "ein Kiefernzweig, ausgeschnitten: Nadelsterne an den Triebenden; count: Triebe (12)"),
    ("juniper", "Wacholder als Masse: aufwärts liegende Triebe (color) über dunklem Grund (color2)"),
    ("juniperspray", "ein Wacholdertrieb, ausgeschnitten: eine spitze Flamme aus Nadeln"),
    ("heather", "Heidekraut als Masse: Blütenähren (color) über grünen Trieben (color2)"),
    ("heatherspray", "Heidekraut, ausgeschnitten: Blütenähren (color) über graugrünen Trieben (color2); count: Ähren (18)"),
    ("grasstuft", "ein Grasbüschel, ausgeschnitten: dünne Halme (color, color2) und lockere Rispen; count: Halme (34)"),
    ("birchspray", "hängende Birkenzweige, ausgeschnitten: kleine Blätter (color) an dünnen Ruten, der Ansatz oben; count: Ruten (7)"),
    ("boulder", "Granit eines Findlings mit Flechten (color2) und Moos; wear: wie viel"),
    ("shuttered", "Sichtbeton aus Schaltafeln mit Ankerlöchern, Läufern und Flecken (wear); count: Tafeln quer je Kachel (2)"),
    ("ribbed", "Trapezblech, die Rippen entlang v; count: Rippen je Kachel (5), wear: Staub und Rostläufer"),
    ("soot", "eine Rußfahne an einer Wand, ausgeschnitten: unten dicht, nach oben zerfranst"),
    ("shotmarks", "Einschläge im Beton, ausgeschnitten: dunkle Löcher in abgeplatzten Rändern; count: so dicht (6)"),
    ("wiremesh", "Maschendraht, ausgeschnitten; count: Maschen je Kachel (12)"),
    ("camo", "gespritzter Tarnanstrich: breite Bänder in color2 und Rotbraun auf color, Staub und abgestoßene Stellen"),
    ("camo_nato", "Dreifarb-Fleckentarn mit klaren Rändern: color die Grundfarbe, color2 die zweite, dazu Schwarz (count 2: nur die beiden Farben)"),
    ("armor_paint", "einfarbiger Anstrich auf gewalztem oder gegossenem Panzerstahl, mit Staub und weichen dunkleren Stellen"),
    ("burnt", "ausgebrannter Panzerstahl: Rost, Asche, Ruß; wear 1 ganz verbrannt, 0.3 noch viel Farbe (color, color2 als Flecken) unter Ruß"),
];

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// a pseudo angle of a direction: 0 ..= 4 once around, even enough for counting blades
fn umlauf(x: f64, y: f64) -> f64 {
    let s = abs(x) + abs(y);
    if s < 1e-12 {
        return 0.0;
    }
    let p = x / s;
    if y >= 0.0 { 1.0 - p } else { 3.0 + p }
}

/// what a texel sees of a blade: how far inside (0 ..= 1), along it (0 its foot .. 1 its tip), across (-1 ..= 1), which one, how high
#[derive(Clone, Copy)]
struct Halm {
    innen: f64,
    lang: f64,
    quer: f64,
    id: u64,
    h: f64,
}

/// a star of `n` blades up to `r` long and `b` wide around a middle; (dx, dy) from it
fn stern(dx: f64, dy: f64, r: f64, n: i64, b: f64, id: u64) -> Option<Halm> {
    let q = dx * dx + dy * dy;
    if q >= r * r {
        return None;
    }
    let d = sqrt(q);
    let a = umlauf(dx, dy) * 0.25 * n as f64 + rnd_id(id, 31);
    let i = floor(a);
    let nid = h2(wrap(i as i64, n), 5, id);
    let lang = r * (0.62 + 0.38 * rnd_id(nid, 1));
    let t = d / lang;
    if t >= 1.0 {
        return None;
    }
    // (the blade's middle wanders in its sector)
    let m = 0.3 + 0.4 * rnd_id(nid, 2);
    let quer = (a - i - m) * 6.283_185 * d / n as f64;
    let halb = 0.5 * b * (1.0 - 0.75 * t * t);
    let rel = quer / halb;
    let innen = smoothstep(1.15, 0.7, abs(rel));
    if innen <= 0.0 {
        return None;
    }
    Some(Halm { innen, lang: t, quer: rel.clamp(-1.0, 1.0), id: nid, h: 1.0 - t })
}

/// the topmost star of `lagen` layers on a g x g grid (r, b in cells): the blade and its layer
#[allow(clippy::too_many_arguments)]
fn sterne(u: f64, v: f64, g: i64, lagen: u32, r: f64, n: i64, b: f64, seed: u64) -> Option<(Halm, u32, u64)> {
    let mut best: Option<(Halm, u32, u64)> = None;
    for lage in (0..lagen).rev() {
        let ls = seed ^ (lage as u64 + 1).wrapping_mul(0x9e_3779);
        let (x, y) = (u * g as f64 + rnd(lage as i64, 3, ls), v * g as f64 + rnd(lage as i64, 5, ls));
        let (cx, cy) = (floor(x) as i64, floor(y) as i64);
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                let id = h2(wrap(cx + dx, g), wrap(cy + dy, g), ls);
                let px = (cx + dx) as f64 + 0.1 + 0.8 * rnd_id(id, 1);
                let py = (cy + dy) as f64 + 0.1 + 0.8 * rnd_id(id, 2);
                if let Some(h) = stern(x - px, y - py, r * (0.75 + 0.25 * rnd_id(id, 3)), n, b, id) {
                    if h.innen > 0.35 && best.is_none_or(|q| h.h > q.0.h) {
                        best = Some((h, lage, id));
                    }
                }
            }
        }
        if best.is_some() {
            return best;
        }
    }
    best
}

/// the topmost stroke of `lagen` layers on a g x g grid (len, wid in cells, at most 4 long), each in the direction `hin` gives for its
/// id (a unit vector; it runs from its foot to its tip)
#[allow(clippy::too_many_arguments)]
fn striche(u: f64, v: f64, g: i64, lagen: u32, len: f64, wid: f64, seed: u64, hin: impl Fn(u64) -> (f64, f64)) -> Option<Halm> {
    let weit = if len > 2.0 { 2 } else { 1 };
    for lage in (0..lagen).rev() {
        let ls = seed ^ (lage as u64 + 1).wrapping_mul(0x51_7cc1);
        let (x, y) = (u * g as f64 + rnd(lage as i64, 3, ls), v * g as f64 + rnd(lage as i64, 5, ls));
        let (cx, cy) = (floor(x) as i64, floor(y) as i64);
        let mut best: Option<Halm> = None;
        for dy in -weit..=weit {
            for dx in -weit..=weit {
                let id = h2(wrap(cx + dx, g), wrap(cy + dy, g), ls);
                let qx = x - ((cx + dx) as f64 + rnd_id(id, 1));
                let qy = y - ((cy + dy) as f64 + rnd_id(id, 2));
                let (ax, ay) = hin(id);
                let l = 0.5 * len * (0.7 + 0.3 * rnd_id(id, 3));
                let a = (qx * ax + qy * ay) / l;
                if !(-1.0..1.0).contains(&a) {
                    continue;
                }
                let t = 0.5 * (a + 1.0);
                // (a little bent, pointed at its end)
                let c = qx * -ay + qy * ax + (rnd_id(id, 4) - 0.5) * 0.35 * l * (1.0 - a * a);
                let halb = 0.5 * wid * (1.0 - 0.8 * t * t) * smoothstep(0.0, 0.08, t);
                let rel = c / halb.max(1e-9);
                let innen = smoothstep(1.2, 0.7, abs(rel));
                if innen > 0.35 {
                    let h = rnd_id(id, 5);
                    if best.is_none_or(|b| h > b.h) {
                        best = Some(Halm { innen, lang: t, quer: rel.clamp(-1.0, 1.0), id, h });
                    }
                }
            }
        }
        if let Some(mut b) = best {
            b.h = (lage as f64 + b.h) / lagen as f64;
            return Some(b);
        }
    }
    None
}

/// a random unit vector of an id
fn richtung(id: u64) -> (f64, f64) {
    let (x, y) = (rnd_id(id, 41) - 0.5, rnd_id(id, 42) - 0.5);
    let l = sqrt(x * x + y * y).max(1e-6);
    (x / l, y / l)
}

fn einheit(x: f64, y: f64) -> (f64, f64) {
    let l = sqrt(x * x + y * y).max(1e-6);
    (x / l, y / l)
}

// ---------------------------------------------------------------- the ground

/// the colour of a sprig of heather at `lang` along it: green at its foot, bells above; some without blossom, a few dead
fn erika(bluete: Rgb, gruen: Rgb, id: u64, lang: f64, quer: f64, ab: f64) -> Rgb {
    let k = rnd_id(id, 9);
    let fuss = tint(gruen, 0.62 + 0.3 * rnd_id(id, 11), 1.0, 0.0);
    if k < 0.13 {
        return scale(tint(gruen, 0.95 + 0.35 * rnd_id(id, 12), 1.0, 0.01), 0.8 + 0.35 * lang);
    }
    if k < 0.17 {
        return scale([0.43, 0.31, 0.23], 0.75 + 0.4 * lang);
    }
    let r = rnd_id(id, 10);
    let mut b = tint(bluete, 0.80 + 0.36 * r, 0.82 + 0.36 * rnd_id(id, 13), 0.03 * (rnd_id(id, 14) - 0.5));
    // (a few nearly white, a few dark)
    if k > 0.94 {
        b = mix(b, [0.86, 0.72, 0.82], 0.55);
    } else if k > 0.84 {
        b = tint(b, 0.72, 1.15, 0.0);
    }
    let c = mix(fuss, b, smoothstep(ab - 0.12, ab + 0.12, lang));
    scale(c, 0.86 + 0.2 * lang + 0.07 * quer)
}

pub fn heath(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let bluete = s.color.unwrap_or([0.655, 0.400, 0.600]);
    let gruen = s.color2.unwrap_or([0.375, 0.375, 0.245]);
    // ---- litter and moss
    let streu = fbm(u, v, 24, 24, 3, seed ^ 1);
    let moos = smoothstep(0.47, 0.60, fbm(u, v, 13, 13, 3, seed ^ 2));
    let fein = vnoise(u * 300.0, v * 300.0, 300, 300, seed ^ 3);
    let mut c = mix([0.440, 0.360, 0.270], [0.440, 0.425, 0.270], moos * 0.75);
    c = scale(c, 0.72 + 0.48 * streu + 0.20 * (fein - 0.5));
    let mut h = 0.10 * streu + 0.05 * fein;
    if let Some(k) = striche(u, v, 64, 2, 1.6, 0.14, seed ^ 4, richtung) {
        if rnd_id(k.id, 8) < 0.55 {
            c = mix(c, scale([0.62, 0.53, 0.37], 0.65 + 0.5 * rnd_id(k.id, 9)), 0.85 * k.innen);
            h += 0.04;
        }
    }
    // ---- the cushions have grown into each other: humps of two sizes, thin places between them, open ones where little grows
    let (w1, w2) = (fbm(u, v, 12, 12, 3, seed ^ 5) - 0.5, fbm(u, v, 12, 12, 3, seed ^ 6) - 0.5);
    let (f1, f2, id, off) = worley(u + 0.11 * w1, v + 0.11 * w2, 9, 1.0, seed ^ 7);
    // (small open places, many of them: a few large ones would show where the tile begins anew)
    let dicht = 0.30 * fbm(u, v, 6, 6, 2, seed ^ 8) + 0.70 * fbm(u, v, 15, 15, 2, seed ^ 11);
    let grenze = 0.305 + 0.15 * (s.wear - 0.4) + 0.05 * (rnd_id(id, 3) - 0.5);
    let naht = smoothstep(0.0, 0.10 + 0.12 * rnd_id(id, 6), f2 - f1);
    let da = smoothstep(grenze - 0.05, grenze + 0.11, dicht + 0.05 * (streu - 0.5)) * (0.50 + 0.50 * naht);
    let kuppe = (0.30 + 0.70 * smoothstep(0.75, 0.15, f1)) * da;
    if da <= 0.02 {
        return Px { c, h, r: 0.95, m: 0.0, a: 1.0 };
    }
    // the shade under them
    c = scale(mix(c, scale(gruen, 0.70), 0.50 * da), 1.0 - 0.22 * da);
    // the sprigs lean out of their cushion's middle
    let hin = |i: u64| {
        let (x, y) = richtung(i);
        einheit(x * 0.9 - off[0], y * 0.9 - off[1])
    };
    if let Some(k) = striche(u, v, 88, 5, 1.70, 0.46, seed ^ 9, hin) {
        if rnd_id(k.id, 8) < da {
            let ton = fbm(u, v, 6, 6, 2, seed ^ 12);
            let b = tint(bluete, 0.90 + 0.14 * rnd_id(id, 4) + 0.22 * (ton - 0.5), 0.84 + 0.22 * rnd_id(id, 5), 0.03 * (ton - 0.5));
            let z = erika(b, gruen, k.id, k.lang, k.quer, 0.20);
            // (the bells: a fine grain)
            let korn = vnoise(u * 420.0, v * 420.0, 420, 420, seed ^ 10);
            c = scale(z, (0.88 + 0.20 * kuppe) * (0.92 + 0.20 * k.h) * (0.88 + 0.26 * korn));
            h = 0.22 + 0.40 * kuppe + 0.26 * k.h + 0.06 * korn;
        }
    }
    Px { c, h, r: 0.9, m: 0.0, a: 1.0 }
}

pub fn drygrass(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let stroh = s.color.unwrap_or([0.760, 0.680, 0.460]);
    let gruen = s.color2.unwrap_or([0.545, 0.545, 0.300]);
    let streu = fbm(u, v, 20, 20, 3, seed ^ 1);
    let fein = vnoise(u * 360.0, v * 360.0, 360, 360, seed ^ 2);
    let moos = smoothstep(0.52, 0.66, fbm(u, v, 6, 6, 3, seed ^ 3));
    let mut c = mix([0.500, 0.425, 0.290], [0.435, 0.430, 0.250], 0.7 * moos);
    c = scale(c, 0.62 + 0.5 * streu + 0.25 * (fein - 0.5));
    let mut h = 0.08 * streu + 0.04 * fein;
    // which patches are still green; where it stands thick
    let saft = smoothstep(0.40, 0.68, 0.7 * fbm(u, v, 4, 4, 3, seed ^ 4) + 0.3 * streu);
    let dicht = smoothstep(0.24, 0.50, 0.6 * fbm(u, v, 7, 7, 3, seed ^ 7) + 0.4 * fbm(u, v, 19, 19, 2, seed ^ 8));
    let farbe = |id: u64, t: f64| {
        let g = clamp01(saft * 1.2 - 0.9 * rnd_id(id, 21) + 0.12);
        let z = mix(tint(stroh, 0.76 + 0.42 * rnd_id(id, 22), 0.80 + 0.35 * rnd_id(id, 23), 0.0), tint(gruen, 0.82 + 0.4 * rnd_id(id, 24), 1.0, 0.0), g);
        scale(z, 0.66 + 0.42 * t)
    };
    // matted blades, combed this way and that by wind and rain
    let (kx, ky) = (fbm(u, v, 5, 5, 2, seed ^ 9) - 0.5, fbm(u, v, 5, 5, 2, seed ^ 10) - 0.5);
    let hin = |i: u64| {
        let (x, y) = richtung(i);
        einheit(x + 3.2 * kx, y + 3.2 * ky)
    };
    if let Some(k) = striche(u, v, 44, 6, 2.6, 0.135, seed ^ 5, hin) {
        if rnd_id(k.id, 8) < 0.30 + 0.75 * dicht {
            c = mix(c, scale(farbe(k.id, k.lang), 0.66 + 0.40 * k.h), 0.4 + 0.6 * k.innen);
            h = 0.18 + 0.42 * k.h + 0.05 * k.innen;
        }
    }
    // a few tufts that stand up, seen from above
    let (x, y) = (u + 0.03 * kx, v + 0.03 * ky);
    if let Some((k, _, id)) = sterne(x, y, 11, 1, 0.80, 26, 0.060, seed ^ 6) {
        if rnd_id(id, 9) < 0.42 && rnd_id(k.id, 3) < 0.7 {
            c = scale(farbe(k.id, k.lang), 0.84 + 0.22 * k.lang);
            h = 0.52 + 0.34 * k.h;
        }
    }
    Px { c, h, r: 0.93, m: 0.0, a: 1.0 }
}

pub fn heathsand(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let sand = s.color.unwrap_or([0.790, 0.725, 0.585]);
    let gross = fbm(u, v, 3, 3, 3, seed);
    let mittel = fbm(u, v, 11, 11, 3, seed ^ 1);
    let korn = vnoise(u * 512.0, v * 512.0, 512, 512, seed ^ 2);
    let korn2 = vnoise(u * 256.0, v * 256.0, 256, 256, seed ^ 3);
    let mut c = tint(sand, 0.86 + 0.16 * gross + 0.10 * (mittel - 0.5), 0.9 + 0.3 * gross, 0.0);
    // darker where humus got in
    let humus = smoothstep(0.52, 0.74, fbm(u, v, 5, 5, 3, seed ^ 4));
    c = mix(c, [0.545, 0.475, 0.365], 0.48 * humus);
    c = scale(c, 0.90 + 0.14 * korn + 0.07 * (korn2 - 0.5));
    // trodden: shallow dents run into each other, crumbled rims between them
    let (w1, w2) = (fbm(u, v, 9, 9, 3, seed ^ 15) - 0.5, fbm(u, v, 9, 9, 3, seed ^ 16) - 0.5);
    let (f1, f2, id, _) = worley(u + 0.10 * w1, v + 0.10 * w2, 16, 1.0, seed ^ 5);
    let delle = smoothstep(0.62, 0.10, f1) * (0.25 + 0.75 * rnd_id(id, 1));
    let wulst = smoothstep(0.16, 0.0, f2 - f1) * (0.3 + 0.7 * mittel);
    let mut h = 0.42 + 0.30 * (mittel - 0.5) - 0.13 * delle + 0.07 * wulst + 0.05 * korn;
    c = scale(c, 1.0 - 0.055 * delle + 0.035 * wulst);
    // crumbs and small stones
    for (g, p, gr, k) in [(90i64, 0.16, 0.26, 6u64), (36, 0.10, 0.20, 7), (14, 0.10, 0.13, 8)] {
        let (d, _, id, o) = worley(u, v, g, 0.85, seed ^ (k * 97));
        if rnd_id(id, 1) < p * (0.4 + 1.5 * s.wear) {
            let r = gr * (0.55 + 0.45 * rnd_id(id, 2)) * (1.0 + 0.5 * (vnoise(u * (g * 4) as f64, v * (g * 4) as f64, g * 4, g * 4, seed ^ 9) - 0.5));
            let t = smoothstep(r, r * 0.72, d);
            if t > 0.0 {
                let q = rnd_id(id, 3);
                let stein = if q < 0.4 { [0.62, 0.585, 0.53] } else if q < 0.7 { [0.50, 0.46, 0.42] } else if q < 0.9 { [0.70, 0.60, 0.50] } else { [0.42, 0.37, 0.36] };
                let licht = 1.0 + 0.35 * (o[1] / r.max(1e-6)).clamp(-1.0, 1.0);
                c = mix(c, scale(stein, 0.92 * licht), t);
                h = lerp(h, 0.62 + 0.30 * (1.0 - d / r), t);
            }
        }
    }
    // bits of heather and grass blown in
    if let Some(k) = striche(u, v, 26, 1, 1.1, 0.05, seed ^ 12, richtung) {
        if rnd_id(k.id, 8) < 0.20 {
            c = mix(c, scale([0.40, 0.32, 0.22], 0.8 + 0.5 * rnd_id(k.id, 9)), 0.8 * k.innen);
            h += 0.05;
        }
    }
    Px { c, h, r: 0.95, m: 0.0, a: 1.0 }
}

pub fn forestfloor(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let erde = s.color.unwrap_or([0.270, 0.205, 0.145]);
    let nadel = s.color2.unwrap_or([0.540, 0.360, 0.220]);
    let streu = fbm(u, v, 16, 16, 3, seed ^ 1);
    let fein = vnoise(u * 340.0, v * 340.0, 340, 340, seed ^ 2);
    let mut c = scale(erde, 0.70 + 0.5 * streu + 0.25 * (fein - 0.5));
    let mut h = 0.12 * streu + 0.04 * fein;
    // ---- moss in cushions
    let mo = 0.75 * fbm(u, v, 6, 6, 4, seed ^ 5) + 0.25 * fbm(u, v, 26, 26, 2, seed ^ 13);
    let moos = smoothstep(0.575, 0.640, mo + 0.06 * (fein - 0.5));
    if moos > 0.0 {
        let faser = fbm(u, v, 100, 100, 2, seed ^ 6);
        let m = scale(mix([0.305, 0.310, 0.170], [0.385, 0.385, 0.215], smoothstep(0.60, 0.74, mo)), 0.55 + 0.75 * faser + 0.12 * (fein - 0.5));
        c = mix(c, m, 0.9 * moos);
        h = lerp(h, 0.34 + 0.20 * faser + 0.30 * smoothstep(0.55, 0.75, mo), moos);
    }
    // ---- needles: many, thin, all ways; fewer on the moss
    let dichte = (0.45 + 0.6 * fbm(u, v, 4, 4, 3, seed ^ 3)) * (1.0 - 0.72 * moos);
    if let Some(k) = striche(u, v, 52, 5, 1.5, 0.105, seed ^ 4, richtung) {
        if rnd_id(k.id, 8) < dichte + 0.12 {
            let q = rnd_id(k.id, 9);
            let z = if q < 0.18 { [0.640, 0.510, 0.350] } else if q < 0.34 { [0.330, 0.235, 0.165] } else { tint(nadel, 0.78 + 0.45 * rnd_id(k.id, 10), 0.75 + 0.25 * q, 0.0) };
            c = scale(z, (0.62 + 0.42 * k.h) * (0.85 + 0.25 * k.lang));
            h = h.max(0.16 + 0.30 * k.h) + 0.03;
        }
    }
    // ---- twigs
    if let Some(k) = striche(u, v, 9, 1, 1.9, 0.036, seed ^ 7, richtung) {
        if rnd_id(k.id, 8) < 0.55 {
            let z = scale([0.425, 0.345, 0.270], 0.75 + 0.4 * rnd_id(k.id, 9) + 0.22 * k.quer);
            c = mix(c, z, k.innen);
            h = lerp(h, 0.62, k.innen);
        }
    }
    // ---- cones
    let g = 9i64;
    let (x, y) = (u * g as f64, v * g as f64);
    let (cx, cy) = (floor(x) as i64, floor(y) as i64);
    let id = h2(wrap(cx, g), wrap(cy, g), seed ^ 8);
    if rnd_id(id, 1) < 0.42 {
        let (ax, ay) = richtung(id);
        let (qx, qy) = (x - cx as f64 - 0.2 - 0.6 * rnd_id(id, 2), y - cy as f64 - 0.2 - 0.6 * rnd_id(id, 3));
        let l = 0.085 + 0.025 * rnd_id(id, 4);
        let (a, q) = ((qx * ax + qy * ay) / l, (qx * -ay + qy * ax) / (0.62 * l));
        let breit = 1.0 - 0.28 * a;
        let d = sqrt(a * a + (q / breit) * (q / breit));
        if d < 1.0 {
            // (its scales: rows along it, broken joints)
            let r = (a + 1.0) * 4.0;
            let k = floor(r);
            let t = r - k;
            let w = (q / breit) * 2.5 + if (k as i64) % 2 == 0 { 0.5 } else { 0.0 };
            let f = abs(w - floor(w) - 0.5) * 2.0;
            let schuppe = smoothstep(0.15, 0.9, t) * (1.0 - 0.5 * smoothstep(0.6, 1.0, f));
            let z = mix([0.215, 0.150, 0.105], [0.585, 0.455, 0.330], schuppe);
            let i = smoothstep(1.0, 0.85, d);
            c = mix(c, scale(z, 1.0 - 0.35 * d * d), i);
            h = lerp(h, 0.55 + 0.40 * (1.0 - d * d) + 0.1 * schuppe, i);
        }
    }
    Px { c, h, r: 0.94, m: 0.0, a: 1.0 }
}

/// a road of asphalt, the way it goes along v: chippings in the bitumen, two lanes worn lighter, patches, cracks filled with tar
pub fn asphalt(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let grau = s.color.unwrap_or([0.36, 0.36, 0.355]);
    let gross = fbm(u, v, 3, 2, 3, seed ^ 1);
    let mittel = fbm(u, v, 14, 14, 3, seed ^ 2);
    let korn = vnoise(u * 512.0, v * 512.0, 512, 512, seed ^ 3);
    let mut c = scale(grau, 0.92 + 0.16 * (gross - 0.5) + 0.12 * (mittel - 0.5));
    c = tint(c, 1.0, 1.0, 0.012 * (gross - 0.5));
    let mut h = 0.70 + 0.10 * (korn - 0.5) + 0.05 * (mittel - 0.5);
    // the chippings: light and dark ones, more of them where the tyres took the bitumen off
    let spur = |m: f64| smoothstep(0.15, 0.03, abs(u - m + 0.025 * (gross - 0.5)));
    let bahn = (spur(0.27) + spur(0.73)).min(1.0);
    let (d, _, kid, _) = worley(u, v, 200, 0.95, seed ^ 5);
    let stein = smoothstep(0.42, 0.20, d) * (0.35 + 0.45 * bahn);
    let kf = if rnd_id(kid, 1) < 0.55 { scale(grau, 1.45) } else { scale(grau, 0.70) };
    c = mix(c, kf, 0.60 * stein);
    h += 0.06 * stein;
    c = scale(c, 0.94 + 0.05 * bahn + 0.10 * korn);
    // ---- patches: rectangles of a newer, darker coat, their seam sealed
    for k in 0..3u64 {
        let id = h2(k as i64, 17, seed);
        if rnd_id(id, 1) > 0.25 + 0.6 * s.wear {
            continue;
        }
        let q = |a: f64, m: f64| { let d = a - m; d - floor(d + 0.5) };
        let (hu, hv) = (0.05 + 0.11 * rnd_id(id, 2), 0.05 + 0.13 * rnd_id(id, 3));
        let rand = 0.004 * (fbm(u, v, 20, 20, 2, seed ^ id) - 0.5);
        let innen = (hu - abs(q(u, rnd_id(id, 4)))).min(hv - abs(q(v, rnd_id(id, 5)))) + rand;
        c = mix(c, scale(grau, 0.74 + 0.10 * korn), 0.75 * smoothstep(-0.0010, 0.0010, innen));
        let naht = smoothstep(0.0045, 0.0020, abs(innen));
        c = mix(c, scale(grau, 0.42), 0.85 * naht);
        h += 0.10 * smoothstep(-0.001, 0.001, innen);
    }
    // ---- cracks: one along the way, two across, filled with tar in a wavering band
    let mut r = 0.0f64;
    for k in 0..3u64 {
        let id = h2(k as i64, 31, seed);
        if rnd_id(id, 1) > 0.15 + 0.8 * s.wear {
            continue;
        }
        let (p, w) = if k == 0 { (v, u) } else { (u, v) };
        let zack = 0.05 * (vnoise(p * 4.0, 0.5, 4, 1, id) - 0.5) + 0.022 * (vnoise(p * 16.0, 0.5, 16, 1, id ^ 1) - 0.5) + 0.006 * (vnoise(p * 64.0, 0.5, 64, 1, id ^ 2) - 0.5);
        let m = (if k == 0 { 0.5 } else { rnd_id(id, 2) }) + zack;
        let q = { let d = w - m; d - floor(d + 0.5) };
        let da = smoothstep(0.35, 0.50, fbm(p, 0.5, 5, 1, 2, id ^ 3));
        r = r.max(da * smoothstep(0.0060, 0.0030, abs(q)));
    }
    c = mix(c, scale(grau, 0.40), 0.85 * r);
    h += 0.10 * r;
    // ---- oil, dust and sand along the edges
    let (d, _, id, _) = worley(u + 0.03 * (mittel - 0.5), v, 6, 0.9, seed ^ 21);
    if rnd_id(id, 1) < 0.25 {
        c = mix(c, scale(grau, 0.45), 0.55 * s.wear * smoothstep(0.26 * (0.4 + 0.6 * rnd_id(id, 2)), 0.05, d));
    }
    let staub = smoothstep(0.10, 0.0, u.min(1.0 - u)) * smoothstep(0.30, 0.65, mittel);
    c = mix(c, [0.52, 0.49, 0.43], 0.45 * s.wear * staub);
    Px { c, h, r: 0.88 + 0.08 * korn - 0.30 * r, m: 0.0, a: 1.0 }
}

/// concrete pavers laid in a herringbone, a stone twice as long as it is wide, their edges broken, sand and moss in the joints
pub fn paver(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 32 }).max(4) / 4 * 4;
    let grau = s.color.unwrap_or([0.60, 0.585, 0.55]);
    let zwei = s.color2.unwrap_or(tint(grau, 0.92, 1.4, 0.03));
    let (x, y) = (u * n as f64, v * n as f64);
    let (i, k) = (floor(x) as i64, floor(y) as i64);
    // which half of which stone: (i - k) mod 4: 0, 1 the two halves of one that lies along u, 3, 2 of one along v
    let (a, b, lx, ly) = match wrap(i - k, 4) {
        0 => (i, k, 2.0, 1.0),
        1 => (i - 1, k, 2.0, 1.0),
        3 => (i, k, 1.0, 2.0),
        _ => (i, k - 1, 1.0, 2.0),
    };
    let id = h2(wrap(a, n), wrap(b, n), seed);
    let (p, q) = (x - a as f64, y - b as f64);
    let gross = fbm(u, v, 3, 3, 3, seed ^ 1);
    let mittel = fbm(u, v, 24, 24, 3, seed ^ 2);
    let korn = vnoise(u * 512.0, v * 512.0, 512, 512, seed ^ 3);
    let kante = (p.min(lx - p)).min(q.min(ly - q)) + 0.02 * (mittel - 0.5);
    let fuge = smoothstep(0.050, 0.025, kante);
    let fase = smoothstep(0.13, 0.05, kante);
    let farbe = if rnd_id(id, 1) < 0.16 { zwei } else { grau };
    let mut c = scale(farbe, 0.90 + 0.18 * (rnd_id(id, 2) - 0.5) + 0.12 * (gross - 0.5) + 0.14 * (mittel - 0.5) + 0.10 * (korn - 0.5));
    c = scale(c, 1.0 - 0.10 * fase);
    let moos = smoothstep(0.56, 0.72, fbm(u, v, 5, 5, 3, seed ^ 7)) * s.wear;
    c = mix(c, mix([0.44, 0.40, 0.33], [0.30, 0.33, 0.20], moos), 0.85 * fuge);
    c = mix(c, scale(grau, 0.72), 0.35 * s.wear * smoothstep(0.55, 0.80, gross));
    Px { c, h: 0.75 + 0.06 * (rnd_id(id, 3) - 0.5) + 0.05 * (korn - 0.5) - 0.45 * fuge - 0.12 * fase, r: 0.90 + 0.05 * korn, m: 0.0, a: 1.0 }
}

/// hard-fired bricks of the north, two stretchers to a header: brown and violet ones among the red, none far from its neighbours (a wall of them is
/// large: no single stone may catch the eye again every two metres), narrow dark joints; the soot and the rain of the years
pub fn clinker(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let rows = (if s.count > 0 { s.count as i64 } else { 26 }).max(2) / 2 * 2;
    // (three courses of stretcher, stretcher, header, 5 half stones, in two metres 16 of them: 15 and one more header)
    let halbe = 16i64;
    let rot = s.color.unwrap_or([0.44, 0.27, 0.22]);
    let mortel = s.color2.unwrap_or([0.45, 0.42, 0.38]);
    let y = v * rows as f64;
    let row = floor(y) as i64;
    let fy = y - row as f64;
    let versatz = if row % 2 == 1 { 2.5 } else { 0.0 } + if row % 4 >= 2 { 5.0 } else { 0.0 };
    let x = u * halbe as f64 + versatz;
    let x = x - floor(x / halbe as f64) * halbe as f64;
    let (block, im) = (floor(x / 5.0) as i64, x - floor(x / 5.0) * 5.0);
    let (nr, a, l) = if block == 3 { (15, im, 1.0) } else if im < 2.0 { (block * 5, im, 2.0) } else if im < 4.0 { (block * 5 + 2, im - 2.0, 2.0) } else { (block * 5 + 4, im - 4.0, 1.0) };
    // the joints: 1 cm of a half stone of 12.5 cm, of a course of 7.7 cm
    let ex = a.min(l - a) / 0.050;
    let ey = fy.min(1.0 - fy) / 0.085;
    let e = ex.min(ey) + 0.25 * (vnoise(u * 256.0, v * 256.0, 256, 256, seed ^ 4) - 0.5);
    let stein = smoothstep(0.75, 1.25, e);
    let id = h2(nr, wrap(row, rows), seed);
    let ton = rnd_id(id, 1);
    let c0 = if ton < 0.18 { tint(rot, 0.84, 0.72, 0.012) } else if ton < 0.34 { tint(rot, 0.93, 0.80, -0.012) } else if ton < 0.48 { tint(rot, 1.09, 1.08, 0.008) } else { rot };
    let blot = fbm(u, v, 40, 40, 3, seed ^ 11);
    let korn = vnoise(u * 512.0, v * 512.0, 512, 512, seed ^ 3);
    let gross = fbm(u, v, 2, 2, 3, seed ^ 9);
    let c1 = scale(c0, 0.94 + 0.10 * (rnd_id(id, 2) - 0.5) + 0.20 * (blot - 0.5) + 0.08 * (korn - 0.5) + 0.05 * fy);
    let m = scale(mortel, 0.90 + 0.18 * (korn - 0.5) + 0.14 * (gross - 0.5));
    let mut c = mix(m, c1, stein);
    c = scale(c, 1.0 - 0.16 * s.wear * smoothstep(0.45, 0.75, gross));
    // a breath of lime where the rain ran
    c = mix(c, [0.62, 0.59, 0.54], 0.16 * s.wear * smoothstep(0.60, 0.85, fbm(u, v, 9, 3, 3, seed ^ 13)));
    let h = 0.40 + 0.42 * stein + 0.06 * (blot - 0.5) * stein + 0.04 * (rnd_id(id, 3) - 0.5) * stein;
    Px { c, h, r: 0.88 - 0.16 * stein, m: 0.0, a: 1.0 }
}
/// roof tiles of concrete or clay: a wave from tile to tile, the lower edge of a row on the next one, moss and soot (wear); v runs up the roof
pub fn pantile(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let n = (if s.count > 0 { s.count as i64 } else { 8 }).max(2);
    let farbe = s.color.unwrap_or([0.55, 0.29, 0.21]);
    let (x, y) = (u * n as f64, v * n as f64);
    let (i, k) = (floor(x) as i64, floor(y) as i64);
    let (fx, fy) = (x - i as f64, y - k as f64);
    let id = h2(wrap(i, n), wrap(k, n), seed);
    let korn = vnoise(u * 512.0, v * 512.0, 512, 512, seed ^ 3);
    let mittel = fbm(u, v, 20, 20, 3, seed ^ 2);
    let gross = fbm(u, v, 2, 3, 3, seed ^ 1);
    // the wave: a round back over two thirds, a trough beside it, the rebate where the next tile takes hold
    let welle = if fx < 0.62 { let t = (fx - 0.31) / 0.31; 1.0 - t * t } else { let t = (fx - 0.81) / 0.19; -0.25 * (1.0 - t * t) };
    let falz = smoothstep(0.035, 0.012, fx.min(1.0 - fx));
    // (v up the roof: a tile's lower edge at fy = 0 stands over the row below)
    let kante = smoothstep(0.0, 0.05, fy);
    let schatten = smoothstep(0.90, 1.0, fy);
    let mut c = scale(farbe, 0.93 + 0.12 * (rnd_id(id, 1) - 0.5) + 0.12 * (mittel - 0.5) + 0.08 * (korn - 0.5));
    c = tint(c, 1.0, 0.94 + 0.12 * rnd_id(id, 2), 0.0);
    c = scale(c, 0.90 + 0.12 * welle.max(0.0));
    let russ = s.wear * smoothstep(0.42, 0.72, gross);
    c = scale(c, 1.0 - 0.20 * russ);
    let moos = s.wear * smoothstep(0.58, 0.74, fbm(u, v, 9, 9, 3, seed ^ 7)) * (0.35 + 0.65 * smoothstep(0.35, 0.0, fy));
    c = mix(c, [0.29, 0.31, 0.21], 0.55 * moos);
    c = scale(c, 1.0 - 0.45 * schatten - 0.30 * falz);
    let h = 0.35 + 0.34 * welle + 0.16 * (1.0 - fy) * kante - 0.10 * falz + 0.02 * (korn - 0.5) + 0.05 * moos;
    Px { c, h, r: 0.86 + 0.06 * moos, m: 0.0, a: 1.0 }
}

pub fn roadslab(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let beton = s.color.unwrap_or([0.640, 0.620, 0.575]);
    // (a slab is 2 m wide, however the tile is laid)
    let halb = 2.0;
    let (x, y) = (u * 2.0, v * 2.0);
    let (i, k) = (floor(x) as i64, floor(y) as i64);
    let id = h2(wrap(i, 2), wrap(k, 2), seed);
    let (fx, fy) = (x - i as f64, y - k as f64);
    let gross = fbm(u, v, 3, 3, 3, seed ^ 1);
    let mittel = fbm(u, v, 12, 12, 3, seed ^ 2);
    let korn = vnoise(u * 400.0, v * 400.0, 400, 400, seed ^ 3);
    // each slab its own grey, wiped across with a broom
    let besen = vnoise(u * 8.0 + 3.0 * mittel, v * 260.0, 8 + 3, 260, seed ^ 4);
    let mut c = scale(beton, 0.90 + 0.14 * (rnd_id(id, 1) - 0.5) + 0.13 * (gross - 0.5) + 0.10 * (mittel - 0.5) + 0.035 * (besen - 0.5));
    c = tint(c, 1.0, 0.8 + 0.5 * gross, 0.012 * (rnd_id(id, 2) - 0.5));
    let mut h = 0.80 + 0.03 * (besen - 0.5) + 0.05 * (mittel - 0.5);
    // the gravel shows where it is worn
    let (d, _, kid, _) = worley(u, v, 120, 0.85, seed ^ 5);
    let kies = smoothstep(0.34, 0.22, d) * smoothstep(0.40, 0.66, gross) * (0.4 + 0.6 * s.wear);
    let kf = if rnd_id(kid, 1) < 0.5 { [0.52, 0.48, 0.43] } else { [0.71, 0.68, 0.62] };
    c = mix(c, kf, 0.55 * kies);
    h += 0.04 * kies;
    c = scale(c, 0.93 + 0.12 * korn);
    // ---- tyres and tracks have passed: two dark bands a slab wide, scuffs in bows
    let spur = |m: f64| smoothstep(0.17, 0.05, abs(fx - m + 0.03 * (gross - 0.5)));
    let reifen = (spur(0.27) + spur(0.74)).min(1.0) * smoothstep(0.30, 0.62, fbm(u, v, 5, 3, 3, seed ^ 6));
    let reifen = reifen * (0.35 + 1.1 * s.wear).min(1.0);
    c = mix(c, [0.30, 0.285, 0.265], 0.34 * reifen);
    for (mx, my, r, k) in [(0.22, 0.10, 0.42, 1u64), (0.80, 0.75, 0.30, 2)] {
        let q = |a: f64, m: f64| {
            let d = a - m;
            d - floor(d + 0.5)
        };
        let (a, b) = (q(u, mx), q(v, my));
        let e = sqrt(a * a + b * b) - r;
        let band = smoothstep(0.035, 0.020, abs(e)) * smoothstep(0.45, 0.62, fbm(u, v, 4, 4, 3, seed ^ (k * 13)));
        let stollen = e * 14.0 + umlauf(a, b) * r * 62.0;
        let f = abs(stollen - floor(stollen) - 0.5) * 2.0;
        c = mix(c, [0.36, 0.34, 0.31], 0.26 * (0.35 + 1.1 * s.wear).min(1.0) * band * smoothstep(0.25, 0.65, f));
    }
    // ---- oil and rust
    for (g, farbe, k) in [(5i64, [0.22, 0.205, 0.185], 21u64), (7, [0.50, 0.36, 0.24], 22)] {
        let (d, _, id, _) = worley(u + 0.03 * (mittel - 0.5), v, g, 0.9, seed ^ k);
        if rnd_id(id, 1) < 0.22 {
            c = mix(c, farbe, 0.42 * s.wear * smoothstep(0.30 * (0.5 + 0.5 * rnd_id(id, 2)), 0.05, d));
        }
    }
    // ---- cracks from edge to edge, dirt in them
    let mut r = 0.0f64;
    for j in 0..3u64 {
        if rnd_id(id, 50 + j) > 0.06 + 0.74 * s.wear {
            continue;
        }
        let (p, q) = if rnd_id(id, 60 + j) < 0.5 { (fx, fy) } else { (fy, fx) };
        let ks = seed ^ (id >> 3) ^ (j * 7919);
        // (no need to repeat: it ends at the slab's edges)
        let zack = 0.30 * (vnoise(p * 3.0, 0.5, 64, 1, ks) - 0.5) + 0.10 * (vnoise(p * 11.0, 0.5, 64, 1, ks ^ 1) - 0.5) + 0.035 * (vnoise(p * 37.0, 0.5, 64, 1, ks ^ 2) - 0.5);
        let m = 0.15 + 0.7 * rnd_id(id, 70 + j) + 0.5 * (rnd_id(id, 80 + j) - 0.5) * (p - 0.5) + zack;
        let ende = if rnd_id(id, 90 + j) < 0.4 { smoothstep(0.75, 0.55, p) } else { 1.0 };
        let breit = 0.0016 + 0.0022 * vnoise(p * 9.0, 0.5, 64, 1, ks ^ 3);
        r = r.max(ende * smoothstep(breit * 1.5, breit * 0.5, abs(q - m)));
    }
    c = mix(c, [0.290, 0.265, 0.230], 0.80 * r);
    h -= 0.40 * r;
    // ---- the joints: filled with tar, sand, a little grass; their corners broken off here and there
    let kante = (fx.min(1.0 - fx)).min(fy.min(1.0 - fy)) * halb;
    let ecke = (fx.min(1.0 - fx) + fy.min(1.0 - fy)) * halb;
    let bruch = if rnd_id(h2(i + if fx > 0.5 { 1 } else { 0 }, k + if fy > 0.5 { 1 } else { 0 }, seed ^ 41), id) < 0.30 { smoothstep(0.17, 0.13, ecke + 0.10 * (mittel - 0.5)) } else { 0.0 };
    c = mix(c, scale([0.50, 0.465, 0.40], 0.75 + 0.5 * korn), 0.75 * bruch);
    h -= 0.28 * bruch;
    let rand = kante + 0.012 * (mittel - 0.5);
    let fuge = smoothstep(0.016, 0.009, rand);
    let gras = smoothstep(0.50, 0.66, fbm(u, v, 14, 14, 2, seed ^ 42));
    let fc = mix(scale([0.215, 0.200, 0.180], 0.8 + 0.4 * korn), scale([0.40, 0.40, 0.22], 0.7 + 0.6 * korn), gras);
    c = mix(c, fc, fuge);
    c = scale(c, 1.0 - 0.16 * smoothstep(0.09, 0.015, kante) * (0.4 + 0.6 * mittel));
    h = lerp(h, 0.30 + 0.2 * gras * korn, fuge);
    Px { c, h, r: lerp(0.88 - 0.12 * reifen, 0.92, fuge), m: 0.0, a: 1.0 }
}

// ---------------------------------------------------------------- bark

pub fn pinebark(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let grau = s.color.unwrap_or([0.455, 0.410, 0.375]);
    let rot = s.color2.unwrap_or([0.720, 0.430, 0.260]);
    let up = 1.0 - v;
    let lang = s.tile[1] / s.tile[0];
    // how far it is the thin red bark: from a quarter to a half of the height (the topmost 2 % are the foot again: what stands in the ground wraps round to it)
    let welle = fbm(u, v, 3, 12, 3, seed ^ 1) - 0.5;
    let z = smoothstep(0.20, 0.46, up + 0.14 * welle) * smoothstep(0.978, 0.970, up);
    // ---- below: thick plates between dark furrows, longer than wide
    let g = 5i64;
    let gy = ((g as f64 * lang * 0.36) as i64).max(2);
    let wu = u + 0.05 * (fbm(u, v, 6, 6 * lang as i64, 2, seed ^ 2) - 0.5);
    let (px, py) = (wu * g as f64, v * gy as f64);
    let (mut f1, mut f2, mut pid) = (9.0f64, 9.0f64, 0u64);
    let (cx, cy) = (floor(px) as i64, floor(py) as i64);
    for dy in -1..=1i64 {
        for dx in -1..=1i64 {
            let id = h2(wrap(cx + dx, g), wrap(cy + dy, gy), seed ^ 3);
            let (a, b) = ((cx + dx) as f64 + 0.1 + 0.8 * rnd_id(id, 1) - px, (cy + dy) as f64 + 0.1 + 0.8 * rnd_id(id, 2) - py);
            let d = sqrt(a * a + b * b);
            if d < f1 {
                (f2, f1, pid) = (f1, d, id);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    let platte = smoothstep(0.03, 0.24, f2 - f1);
    let korn = fbm(u, v, 14, (30.0 * lang) as i64, 3, seed ^ 4);
    let unten = mix([0.215, 0.170, 0.145], mix(scale(grau, 0.80 + 0.35 * korn), scale(rot, 0.72), 0.25 * rnd_id(pid, 3)), platte);
    // ---- above: paper-thin scales, fox red, lighter at their edges
    let (a1, a2, sid, _) = worley(u, v * lang, 9, 0.9, seed ^ 5);
    let schuppe = smoothstep(0.0, 0.09, a2 - a1);
    let q = rnd_id(sid, 1);
    let oben = scale(tint(rot, 0.84 + 0.34 * q, 0.88 + 0.28 * rnd_id(sid, 2), 0.0), (0.74 + 0.26 * schuppe) * (0.90 + 0.2 * korn));
    let oben = if q > 0.82 { mix(oben, [0.62, 0.53, 0.46], 0.5) } else { oben };
    let c = mix(unten, oben, z);
    let h = lerp(0.12 + 0.75 * platte + 0.13 * korn, 0.62 + 0.14 * schuppe + 0.06 * korn, z);
    Px { c, h, r: 0.9, m: 0.0, a: 1.0 }
}

pub fn birchbark(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let weiss = s.color.unwrap_or([0.880, 0.865, 0.820]);
    let up = 1.0 - v;
    let lang = s.tile[1] / s.tile[0];
    let ny = |n: f64| ((n * lang) as i64).max(1);
    let gross = fbm(u, v, 2, ny(2.0), 3, seed ^ 1);
    let korn = fbm(u, v, 6, ny(34.0), 3, seed ^ 2);
    // ---- white, peeling in bands around it
    let mut c = tint(weiss, 0.90 + 0.12 * gross + 0.08 * (korn - 0.5), 0.8 + 0.9 * gross, 0.012 * (gross - 0.4));
    let mut h = 0.6 + 0.12 * korn;
    let band = fbm(u, v, 2, ny(9.0), 2, seed ^ 3);
    c = mix(c, [0.83, 0.70, 0.56], 0.40 * smoothstep(0.62, 0.76, band));
    // its short dark lines around it
    for (dichte, gy, l, seed2) in [(5i64, 24.0, 0.30, 11u64), (3, 10.0, 0.55, 12)] {
        let n = ny(gy);
        let y = v * n as f64;
        let row = floor(y) as i64;
        let rw = wrap(row, n);
        let x = u * dichte as f64 + rnd(rw, 7, seed ^ seed2);
        let k = floor(x) as i64;
        let id = h2(wrap(k, dichte), rw, seed ^ seed2);
        if rnd_id(id, 1) < 0.5 {
            let (a, b) = ((x - k as f64 - 0.5) / (0.5 * l * (0.5 + rnd_id(id, 2))), (y - row as f64 - 0.5) / (0.10 + 0.16 * rnd_id(id, 3)));
            let d = a * a + b * b;
            let t = smoothstep(1.0, 0.55, d);
            c = mix(c, [0.200, 0.175, 0.160], 0.85 * t);
            h -= 0.22 * t;
        }
    }
    // black marks where branches were, more of them towards the foot: a bow and a blot under it
    let n = ny(1.7);
    let y = v * n as f64;
    let row = floor(y) as i64;
    let id = h2(wrap(row, n), 3, seed ^ 13);
    let mut q = u - rnd_id(id, 1);
    q -= floor(q + 0.5);
    if rnd_id(id, 2) < 0.75 {
        let (a, b) = (q / 0.20, (y - row as f64 - 0.5) / 0.20);
        let d = abs(a) + abs(b) * (0.8 + 0.4 * korn);
        let t = smoothstep(1.0, 0.72, d);
        c = mix(c, [0.115, 0.100, 0.092], 0.92 * t);
        h -= 0.25 * t;
    }
    // ---- its foot: dark furrowed cork
    let fuss = smoothstep(0.115, 0.035, up + 0.05 * (fbm(u, v, 4, ny(4.0), 3, seed ^ 4) - 0.5)) .max(0.0);
    let fuss = fuss.max(smoothstep(0.968, 0.974, up));
    let (a1, a2, kid, _) = worley(u + 0.06 * (korn - 0.5), v * lang * 0.45, 6, 0.9, seed ^ 5);
    let kork = smoothstep(0.03, 0.25, a2 - a1);
    let kc = mix([0.085, 0.075, 0.070], scale([0.365, 0.335, 0.310], 0.75 + 0.5 * rnd_id(kid, 1)), kork);
    c = mix(c, kc, fuss);
    h = lerp(h, 0.15 + 0.75 * kork, fuss);
    // ---- the twigs' bark: the part of the tile below its last 3 % (those are the foot again, what stands in the ground)
    let zweig = smoothstep(0.866, 0.872, up) * smoothstep(0.974, 0.968, up);
    c = mix(c, scale([0.315, 0.235, 0.205], 0.78 + 0.45 * korn), zweig);
    h = lerp(h, 0.5 + 0.2 * korn, zweig);
    Px { c, h, r: 0.72 + 0.18 * fuss, m: 0.0, a: 1.0 }
}

// ---------------------------------------------------------------- the masses of plants

pub fn pineneedles(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let nadel = s.color.unwrap_or([0.330, 0.430, 0.330]);
    let tief = s.color2.unwrap_or([0.085, 0.125, 0.105]);
    let g = if s.count == 0 { 8 } else { s.count as i64 };
    let licht = fbm(u, v, 3, 3, 3, seed ^ 1);
    let mut c = scale(tief, 0.7 + 0.6 * licht);
    let mut h = 0.05;
    if let Some((k, lage, id)) = sterne(u, v, g, 4, 0.98, 30, 0.088, seed) {
        let hell = 0.52 + 0.15 * lage as f64 + 0.14 * k.lang;
        let mut z = tint(nadel, hell * (0.88 + 0.26 * rnd_id(id, 5)) * (0.9 + 0.2 * rnd_id(k.id, 6)), 0.9 + 0.2 * rnd_id(id, 7), 0.014 * (rnd_id(id, 8) - 0.3));
        // (the bud in the middle, light brown)
        if k.lang < 0.10 {
            z = mix(z, [0.52, 0.42, 0.29], 0.6);
        }
        c = scale(z, (0.64 + 0.72 * licht) * (1.0 + 0.10 * k.quer));
        h = 0.15 + 0.17 * lage as f64 + 0.25 * k.h;
    }
    Px { c, h, r: 0.78, m: 0.0, a: 1.0 }
}

/// upright sprigs as a mass: strokes upwards, each layer lighter
pub fn juniper(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let nadel = s.color.unwrap_or([0.385, 0.455, 0.365]);
    let tief = s.color2.unwrap_or([0.095, 0.130, 0.100]);
    let licht = fbm(u, v, 4, 4, 3, seed ^ 1);
    let auf = |i: u64| einheit((rnd_id(i, 41) - 0.5) * 1.5, -1.0);
    let mut c = scale(tief, 0.75 + 0.5 * licht);
    let mut h = 0.05;
    if let Some(k) = striche(u, v, 11, 4, 1.9, 0.62, seed, auf) {
        // a sprig: short needles off its stem to both sides
        let t = (k.lang * 9.0) - 1.3 * abs(k.quer);
        let nadeln = abs(t - floor(t) - 0.5) * 2.0;
        let offen = smoothstep(0.20, 0.62, nadeln + 0.5 * (1.0 - abs(k.quer)));
        let hell = (0.55 + 0.52 * k.h) * (0.72 + 0.42 * k.lang);
        let z = tint(nadel, hell * (0.88 + 0.28 * rnd_id(k.id, 5)), 0.85 + 0.3 * rnd_id(k.id, 6), 0.02 * (rnd_id(k.id, 7) - 0.4));
        c = mix(scale(tief, 0.9), scale(z, 0.88 + 0.26 * licht), offen);
        h = 0.15 + 0.55 * k.h + 0.2 * offen;
    }
    Px { c, h, r: 0.82, m: 0.0, a: 1.0 }
}

pub fn heather(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let bluete = s.color.unwrap_or([0.655, 0.400, 0.600]);
    let gruen = s.color2.unwrap_or([0.375, 0.400, 0.265]);
    let licht = fbm(u, v, 3, 3, 3, seed ^ 1);
    let mut c = scale(gruen, 0.36 + 0.28 * licht);
    let mut h = 0.05;
    let auf = |i: u64| einheit((rnd_id(i, 41) - 0.5) * 1.9, -1.0 + 0.5 * rnd_id(i, 42));
    if let Some(k) = striche(u, v, 15, 5, 1.9, 0.34, seed, auf) {
        // the bells in two rows
        let t = k.lang * 8.0 + if k.quer > 0.0 { 0.5 } else { 0.0 };
        let (a, b) = ((t - floor(t) - 0.5) * 2.0, (abs(k.quer) - 0.5) * 2.0);
        let glocke = smoothstep(1.5, 0.2, a * a + b * b);
        let z = erika(bluete, gruen, k.id, k.lang, k.quer, 0.12);
        c = scale(z, (0.76 + 0.42 * k.h) * (0.78 + 0.32 * glocke) * (0.88 + 0.26 * licht));
        h = 0.12 + 0.55 * k.h + 0.25 * glocke;
    }
    Px { c, h, r: 0.88, m: 0.0, a: 1.0 }
}

// ---------------------------------------------------------------- sprays, cut out

/// nothing there: the colour of what is beside it, clear
fn leer(c: Rgb) -> Px {
    Px { c, h: 0.0, r: 0.85, m: 0.0, a: 0.0 }
}

pub fn pinespray(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let nadel = s.color.unwrap_or([0.330, 0.430, 0.330]);
    let n = (if s.count == 0 { 12 } else { s.count as i64 }).clamp(3, 24);
    let (x, y) = (u - 0.5, 1.0 - v);
    let mut best: Option<(Halm, u64, f64)> = None;
    let mut holz = 0.0f64;
    for i in 0..n {
        let id = h2(i, 17, seed);
        // the shoots' ends lie on an umbrella over the foot, every third one further in
        let t = ((i as f64 + 0.5) / n as f64 - 0.5) * 2.0 + 0.10 * (rnd_id(id, 1) - 0.5);
        let innen = if i % 3 == 1 { 0.58 } else { 0.92 + 0.12 * rnd_id(id, 2) };
        let (wx, wy) = einheit(1.30 * t, 1.12 - 0.62 * t * t);
        let (mx, my) = (0.37 * wx * innen, 0.36 + 0.40 * wy * innen - 0.07 * t * t);
        // needles stand off to all sides, the longest on ahead
        let (dx, dy) = (x - mx, y - my);
        let d = sqrt(dx * dx + dy * dy).max(1e-9);
        let vorn = (dx * wx + dy * wy) / d;
        let lang = 0.118 * (1.0 + 0.30 * vorn) * (0.88 + 0.24 * rnd_id(id, 3));
        if let Some(h) = stern(dx, dy, lang, 36, 0.0108, id) {
            let hh = h.h + 0.5 * rnd_id(id, 4);
            if h.innen > 0.3 && best.is_none_or(|b| hh > b.2) {
                best = Some((h, id, hh));
            }
        }
        // its wood: from the middle stem to the end
        let (ax, ay) = (0.0, (my - 0.30).max(0.04));
        let (ex, ey) = (mx - ax, my - ay);
        let q = clamp01(((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey));
        let (gx, gy) = (x - ax - ex * q, y - ay - ey * q);
        holz = holz.max(smoothstep(0.0085, 0.0055, sqrt(gx * gx + gy * gy)));
    }
    if y < 0.46 && y > 0.015 {
        holz = holz.max(smoothstep(0.014, 0.010, abs(x)));
    }
    if let Some((k, id, _)) = best {
        let z = tint(nadel, (0.72 + 0.34 * k.lang) * (0.88 + 0.30 * rnd_id(id, 5)) * (0.90 + 0.2 * rnd_id(k.id, 6)), 0.95, 0.012 * (rnd_id(id, 7) - 0.3));
        let z = if k.lang < 0.12 { mix(z, [0.50, 0.42, 0.30], 0.5) } else { z };
        return Px { c: scale(z, 1.0 + 0.08 * k.quer), h: 0.4 + 0.4 * k.h, r: 0.78, m: 0.0, a: k.innen };
    }
    if holz > 0.0 {
        return Px { c: [0.46, 0.335, 0.235], h: 0.3, r: 0.85, m: 0.0, a: holz };
    }
    leer(scale(nadel, 0.62))
}

pub fn juniperspray(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let nadel = s.color.unwrap_or([0.385, 0.455, 0.365]);
    let (x, y) = (u - 0.5, 1.0 - v);
    let mut best: Option<(f64, f64, f64, u64)> = None;
    // five sprigs side by side, the middle one the highest, each a spindle of short needles
    for i in 0..5i64 {
        let id = h2(i, 23, seed);
        let q = (i as f64 - 2.0) * 0.5;
        let hoch = 0.95 - 0.30 * q * q - 0.08 * rnd_id(id, 1);
        let t = y / hoch;
        if !(0.015..1.0).contains(&t) {
            continue;
        }
        let mitte = q * (0.06 + 0.24 * t) + 0.03 * (rnd_id(id, 2) - 0.5);
        let halb = 0.105 * (1.0 - t) * (0.35 + 1.4 * t) + 0.012;
        let rel = (x - mitte) / (halb * 1.65);
        if abs(rel) >= 1.0 {
            continue;
        }
        // needles slant up and out; their tips stick out of the spindle
        let z = y * 24.0 - 3.4 * abs(rel) + rnd_id(id, 3);
        let f = abs(z - floor(z) - 0.5) * 2.0;
        let innen = smoothstep(1.0, 0.75, abs(rel) / (0.52 + 0.48 * f));
        if innen > 0.3 {
            let h = rnd_id(id, 4) + 0.6 * (1.0 - abs(rel));
            if best.is_none_or(|b| h > b.1) {
                best = Some((innen, h, 0.62 + 0.32 * t + 0.20 * f, id));
            }
        }
    }
    match best {
        Some((a, h, hell, id)) => Px { c: tint(nadel, hell * (0.85 + 0.25 * rnd_id(id, 5)), 0.95, 0.0), h: 0.3 + 0.3 * h, r: 0.82, m: 0.0, a },
        None => leer(scale(nadel, 0.60)),
    }
}

pub fn heatherspray(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let bluete = s.color.unwrap_or([0.655, 0.400, 0.600]);
    let gruen = s.color2.unwrap_or([0.375, 0.400, 0.265]);
    let n = (if s.count == 0 { 18 } else { s.count as i64 }).clamp(3, 32);
    let (x, y) = (u - 0.5, 1.0 - v);
    let mut best: Option<(f64, f64, Rgb)> = None;
    for i in 0..n {
        let id = h2(i, 29, seed);
        let q = ((i as f64 + 0.5) / n as f64 - 0.5) * 2.0 + 0.12 * (rnd_id(id, 1) - 0.5);
        let hoch = (0.95 - 0.28 * q * q) * (0.58 + 0.42 * rnd_id(id, 2));
        let t = y / hoch;
        if !(0.012..1.0).contains(&t) {
            continue;
        }
        let mitte = q * (0.24 + 0.20 * t * (0.5 + 0.5 * t)) + 0.05 * (rnd_id(id, 3) - 0.5) * t;
        let ab = 0.34 + 0.16 * rnd_id(id, 4);
        let blueht = rnd_id(id, 9) >= 0.16;
        // a spike: green scales below, bells above, the widest a little above its middle
        let halb = if t < ab { 0.016 + 0.010 * t / ab } else { 0.029 * (1.0 - 0.55 * (t - ab) / (1.0 - ab)) };
        let rel = (x - mitte) / halb;
        if abs(rel) >= 1.25 {
            continue;
        }
        let takt = if t < ab { 44.0 } else { 27.0 };
        let z = y * takt + if rel > 0.0 { 0.5 } else { 0.0 } - 0.8 * abs(rel);
        let f = z - floor(z) - 0.5;
        let (a, b) = (f * 2.0, (abs(rel) - 0.48) * 1.65);
        let d = a * a * 0.8 + b * b;
        let innen = smoothstep(1.05, 0.62, d).max(smoothstep(0.42, 0.28, abs(rel)));
        if innen <= 0.3 {
            continue;
        }
        let h = rnd_id(id, 5) + 0.5 * (1.0 - d.min(1.0));
        if best.is_none_or(|q| h > q.1) {
            let nid = h2(floor(z) as i64, if rel > 0.0 { 1 } else { 0 }, id);
            let c = if t < ab || !blueht {
                tint(gruen, (0.62 + 0.55 * t) * (0.85 + 0.35 * rnd_id(nid, 1)), 1.0, 0.0)
            } else {
                let k = rnd_id(nid, 2);
                let z = tint(bluete, (0.82 + 0.26 * rnd_id(id, 6)) * (0.84 + 0.36 * k), 0.85 + 0.4 * rnd_id(id, 7), 0.03 * (rnd_id(id, 8) - 0.5));
                scale(if k > 0.9 { mix(z, [0.88, 0.74, 0.84], 0.5) } else { z }, 0.80 + 0.30 * (1.0 - d.min(1.0)))
            };
            best = Some((innen, h, c));
        }
    }
    match best {
        Some((a, h, c)) => Px { c, h: 0.2 + 0.5 * h, r: 0.86, m: 0.0, a },
        None => leer(mix(scale(gruen, 0.7), scale(bluete, 0.8), smoothstep(0.25, 0.55, y))),
    }
}

pub fn grasstuft(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let stroh = s.color.unwrap_or([0.780, 0.700, 0.480]);
    let gruen = s.color2.unwrap_or([0.560, 0.560, 0.315]);
    let n = (if s.count == 0 { 34 } else { s.count as i64 }).clamp(4, 80);
    let (x, y) = (u - 0.5, 1.0 - v);
    let mut best: Option<(f64, f64, Rgb)> = None;
    for i in 0..n {
        let id = h2(i, 37, seed);
        let q = ((i as f64 + 0.5) / n as f64 - 0.5) * 2.0;
        // every eighth a stalk with its panicle: higher, thinner
        let rispe = i % 8 == 3;
        let hoch = if rispe { 0.78 + 0.18 * rnd_id(id, 1) } else { (0.74 - 0.26 * q * q) * (0.55 + 0.45 * rnd_id(id, 1)) };
        let t = y / hoch;
        if !(0.010..1.0).contains(&t) {
            continue;
        }
        let neig = (q * 0.30 + 0.16 * (rnd_id(id, 2) - 0.5)) * if rispe { 0.75 } else { 1.0 };
        let mitte = q * 0.135 + neig * t * t;
        let d = abs(x - mitte);
        let halb = if rispe { 0.0048 } else { 0.0098 * (1.0 - 0.72 * t * t) };
        let innen = smoothstep(1.25, 0.75, d / halb);
        let h = rnd_id(id, 5) + 0.3 * (1.0 - t);
        if innen > 0.3 && best.is_none_or(|b| h > b.1) {
            let z = mix(tint(stroh, 0.82 + 0.32 * rnd_id(id, 6), 0.9 + 0.2 * rnd_id(id, 7), 0.0), tint(gruen, 0.85 + 0.3 * rnd_id(id, 8), 1.0, 0.0), smoothstep(0.45, 0.9, rnd_id(id, 9)) * (1.0 - 0.6 * t));
            best = Some((innen, h, scale(z, 0.55 + 0.50 * t.min(0.9))));
        }
        // the panicle: small spikelets on hair-thin branches, loose
        if rispe && t > 0.62 && d < 0.085 {
            let gx = (x - mitte) * 70.0;
            let kx = floor(gx) as i64;
            let gy = y * 46.0 + 1.0 * abs(gx) + rnd(kx, 3, id);
            let ky = floor(gy) as i64;
            let nid = h2(kx, ky, id);
            let w = (1.0 - t) / 0.38;
            if rnd_id(nid, 1) < 0.56 && d < 0.020 + 0.060 * smoothstep(0.0, 0.7, w) {
                let (a, b) = (gx - kx as f64 - 0.3 - 0.4 * rnd_id(nid, 2), gy - ky as f64 - 0.5);
                let e = a * a * 5.0 + b * b * 4.2;
                let k = smoothstep(1.0, 0.6, e);
                let h = 0.9 + 0.4 * rnd_id(nid, 3);
                if k > 0.3 && best.is_none_or(|q| h > q.1) {
                    best = Some((k, h, tint([0.665, 0.565, 0.430], 0.85 + 0.4 * rnd_id(nid, 4), 1.0, 0.0)));
                }
            }
        }
    }
    match best {
        Some((a, h, c)) => Px { c, h: 0.3 + 0.4 * h, r: 0.86, m: 0.0, a },
        None => leer(scale(mix(gruen, stroh, 0.6), 0.75)),
    }
}

pub fn birchspray(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let blatt = s.color.unwrap_or([0.500, 0.600, 0.270]);
    let n = (if s.count == 0 { 7 } else { s.count as i64 }).clamp(2, 16);
    // (it hangs: y down from its top)
    let (x, y) = (u - 0.5, v);
    let mut best: Option<(f64, f64, Rgb)> = None;
    let mut rute = 0.0f64;
    for i in 0..n {
        let id = h2(i, 43, seed);
        let q = ((i as f64 + 0.5) / n as f64 - 0.5) * 2.0 + 0.1 * (rnd_id(id, 1) - 0.5);
        let lang = (0.96 - 0.22 * q * q) * (0.80 + 0.20 * rnd_id(id, 2));
        // out from the top, then down
        let mitte = |t: f64| q * (0.21 + 0.17 * (1.0 - (1.0 - t) * (1.0 - t))) + 0.07 * (rnd_id(id, 3) - 0.5) * t * t;
        let fuss = 0.10 * rnd_id(id, 10);
        let t = y / lang;
        if t < 1.0 && t > fuss {
            rute = rute.max(smoothstep(0.0046, 0.0028, abs(x - mitte(t))));
        }
        if abs(x - mitte(t.clamp(0.0, 1.0))) > 0.12 {
            continue;
        }
        // its leaves: alternating, hanging outwards
        const JE: i64 = 15;
        let k0 = floor(t * JE as f64) as i64;
        for k in (k0 - 2).max(0)..=(k0 + 1).min(JE - 1) {
            let lid = h2(k, 47, id);
            let tk = (k as f64 + 0.35 + 0.5 * rnd_id(lid, 1)) / JE as f64;
            if tk < fuss + 0.01 || rnd_id(lid, 2) < 0.22 {
                continue;
            }
            let seite = if k % 2 == 0 { 1.0 } else { -1.0 };
            let (ax, ay) = einheit(seite * (0.45 + 0.75 * rnd_id(lid, 3)), 0.55 + 0.6 * rnd_id(lid, 4));
            let (px, py) = (mitte(tk) + ax * 0.010, tk * lang + ay * 0.010);
            let l = 0.5 * (0.058 + 0.044 * rnd_id(lid, 5));
            let (qx, qy) = (x - px - ax * l, y - py - ay * l);
            let a = (qx * ax + qy * ay) / l;
            if !(-1.0..1.0).contains(&a) {
                continue;
            }
            // (a birch's leaf: broad near its stem, drawn out to its tip)
            let form = 0.70 * (1.0 - a * a) * (1.18 - 0.55 * a);
            let rel = (qx * -ay + qy * ax) / (l * form.max(1e-6));
            if abs(rel) >= 1.0 {
                continue;
            }
            let innen = smoothstep(1.0, 0.80, abs(rel));
            let h = rnd_id(lid, 6);
            if innen > 0.3 && best.is_none_or(|b| h > b.1) {
                let gelb = if rnd_id(lid, 7) > 0.90 { 0.05 } else { 0.0 };
                let mut c = tint(blatt, 0.78 + 0.45 * rnd_id(lid, 8), 0.9 + 0.2 * rnd_id(lid, 9), gelb);
                c = scale(c, 0.92 + 0.10 * rel - 0.16 * smoothstep(0.14, 0.0, abs(rel)));
                best = Some((innen, h, c));
            }
        }
    }
    if let Some((a, h, c)) = best {
        return Px { c, h: 0.4 + 0.4 * h, r: 0.66, m: 0.0, a };
    }
    if rute > 0.0 {
        return Px { c: [0.300, 0.215, 0.180], h: 0.3, r: 0.8, m: 0.0, a: rute };
    }
    leer(scale(blatt, 0.66))
}

// ---------------------------------------------------------------- stone, concrete, metal, wire

pub fn boulder(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let stein = s.color.unwrap_or([0.560, 0.530, 0.500]);
    let flechte = s.color2.unwrap_or([0.690, 0.710, 0.610]);
    let gross = fbm(u, v, 3, 3, 4, seed);
    let mut c = tint(stein, 0.78 + 0.34 * gross, 0.8 + 0.5 * gross, 0.0);
    // coarse crystals: feldspar light and pinkish, quartz grey, mica black
    let (d, _, id, _) = worley(u, v, 110, 0.9, seed ^ 1);
    let q = rnd_id(id, 1);
    let kristall = if q < 0.30 { [0.735, 0.660, 0.600] } else if q < 0.46 { [0.690, 0.560, 0.500] } else if q < 0.60 { [0.235, 0.225, 0.220] } else { c };
    c = mix(c, kristall, 0.42 * smoothstep(0.62, 0.35, d));
    let korn = vnoise(u * 300.0, v * 300.0, 300, 300, seed ^ 2);
    c = scale(c, 0.90 + 0.18 * korn);
    let rau = fbm(u, v, 12, 12, 4, seed ^ 3);
    let mut h = 0.45 + 0.35 * (rau - 0.5) + 0.25 * (gross - 0.5) + 0.06 * korn;
    // ---- lichens: round, ragged, lighter at their rims; grey-green ones, a few of rust and yolk
    for (g, p, k) in [(6i64, 0.60, 5u64), (11, 0.42, 6), (19, 0.30, 7)] {
        let zack = fbm(u, v, 40, 40, 2, seed ^ (k * 3)) - 0.5;
        let biegt = 0.35 / g as f64;
        let (wu, wv) = (u + biegt * (fbm(u, v, g * 2, g * 2, 2, seed ^ (k * 5)) - 0.5), v + biegt * (fbm(u, v, g * 2, g * 2, 2, seed ^ (k * 7)) - 0.5));
        let (d, _, id, _) = worley(wu, wv, g, 0.95, seed ^ (k * 11));
        if rnd_id(id, 1) < p * (0.35 + s.wear) {
            let r = (0.16 + 0.26 * rnd_id(id, 2)) + 0.42 * zack;
            let t = smoothstep(r, r - 0.06, d);
            if t > 0.0 {
                let w = rnd_id(id, 3);
                let z = if w < 0.09 { [0.640, 0.530, 0.320] } else if w < 0.34 { [0.395, 0.400, 0.355] } else { tint(flechte, 0.82 + 0.26 * rnd_id(id, 4), 1.0, 0.0) };
                let ring = smoothstep(r - 0.12, r - 0.02, d);
                c = mix(c, scale(z, 0.84 + 0.18 * ring + 0.20 * (korn - 0.5)), 0.82 * t * (0.75 + 0.5 * (rau - 0.2)).min(1.0));
                h += 0.05 * t;
            }
        }
    }
    Px { c, h, r: 0.9, m: 0.0, a: 1.0 }
}

pub fn shuttered(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let beton = s.color.unwrap_or([0.640, 0.625, 0.590]);
    let nx = (if s.count == 0 { 2 } else { s.count as i64 }).max(1);
    let (x, y) = (u * nx as f64, v * 2.0);
    let (i, k) = (floor(x) as i64, floor(y) as i64);
    let id = h2(wrap(i, nx), wrap(k, 2), seed);
    let (fx, fy) = (x - i as f64, y - k as f64);
    let (bx, by) = (s.tile[0] / nx as f64, s.tile[1] * 0.5);
    let gross = fbm(u, v, 2, 2, 4, seed ^ 1);
    let mittel = fbm(u, v, 9, 9, 3, seed ^ 2);
    let korn = vnoise(u * 340.0, v * 340.0, 340, 340, seed ^ 3);
    let mut c = scale(beton, 0.92 + 0.12 * (rnd_id(id, 1) - 0.5) + 0.16 * (gross - 0.5) + 0.10 * (mittel - 0.5) + 0.05 * (korn - 0.5));
    let mut h = 0.70 + 0.06 * (mittel - 0.5) + 0.02 * korn + 0.04 * (rnd_id(id, 2) - 0.5);
    // the panels' seams: a fin of concrete, a darker line
    let rand = (fx.min(1.0 - fx) * bx).min(fy.min(1.0 - fy) * by);
    let naht = smoothstep(0.012, 0.005, rand + 0.004 * (korn - 0.5));
    c = scale(c, 1.0 - 0.28 * naht);
    h += 0.16 * naht;
    // the anchors' holes
    for (ax, ay) in [(0.16, 0.2), (0.84, 0.2), (0.16, 0.8), (0.84, 0.8)] {
        let (a, b) = ((fx - ax) * bx, (fy - ay) * by);
        let d = sqrt(a * a + b * b);
        let loch = smoothstep(0.0135, 0.0095, d);
        c = mix(c, [0.200, 0.190, 0.175], 0.85 * loch);
        h -= 0.5 * loch;
        // (what ran out of it)
        if b > 0.0 && b < 0.5 && rnd_id(id, (ax * 10.0) as u64 + 7) < 0.6 {
            c = scale(c, 1.0 - 0.14 * smoothstep(0.022, 0.0, abs(a)) * (1.0 - b / 0.5));
        }
    }
    // blow holes
    let (d, _, pid, _) = worley(u, v, 60, 0.9, seed ^ 5);
    if rnd_id(pid, 1) < 0.10 {
        let t = smoothstep(0.16, 0.08, d);
        c = scale(c, 1.0 - 0.45 * t);
        h -= 0.3 * t;
    }
    // ---- weather: streaks down, a green-grey veil, damp at the foot of the tile
    let lauf = smoothstep(0.55, 0.85, fbm(u, v, 22, 2, 3, seed ^ 6)) * smoothstep(0.30, 0.62, gross);
    c = mix(c, [0.330, 0.320, 0.290], 0.42 * s.wear * lauf);
    let algen = smoothstep(0.55, 0.78, fbm(u, v, 4, 4, 4, seed ^ 7));
    c = mix(c, [0.440, 0.450, 0.360], 0.34 * s.wear * algen);
    Px { c, h, r: 0.9, m: 0.0, a: 1.0 }
}

pub fn ribbed(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let lack = s.color.unwrap_or([0.520, 0.560, 0.540]);
    let n = (if s.count == 0 { 5 } else { s.count as i64 }).max(1);
    let x = u * n as f64;
    let i = floor(x) as i64;
    let f = x - i as f64;
    // a trapezium: the valley, up, the ridge, down
    let rippe = smoothstep(0.10, 0.22, f) * smoothstep(0.90, 0.78, f);
    let gross = fbm(u, v, 3, 3, 3, seed ^ 1);
    let korn = fbm(u, v, 30, 30, 2, seed ^ 2);
    let lauf = fbm(u, v, n * 4, 2, 3, seed ^ 3);
    let mut c = scale(lack, 0.95 + 0.07 * (gross - 0.5) + 0.04 * (korn - 0.5));
    // (a lighter line on the ridge's edges, dust in the valleys)
    c = scale(c, 0.90 + 0.12 * rippe);
    let staub = s.wear * smoothstep(0.40, 0.80, 0.6 * lauf + 0.4 * gross) * (1.0 - 0.5 * rippe);
    c = mix(c, [0.470, 0.440, 0.385], 0.45 * staub);
    let rost = s.wear * smoothstep(0.74, 0.88, lauf) * smoothstep(0.5, 0.7, gross);
    c = mix(c, [0.430, 0.260, 0.160], 0.55 * rost);
    // the screws, a row twice a tile
    let y = v * 2.0;
    let fy = y - floor(y) - 0.5;
    let (a, b) = ((f - 0.04) * s.tile[0] / n as f64, fy * s.tile[1] * 0.5);
    let d = sqrt(a * a + b * b);
    let kopf = smoothstep(0.009, 0.007, d);
    c = mix(c, [0.44, 0.45, 0.45], 0.8 * kopf);
    Px { c, h: 0.12 + 0.70 * rippe + 0.18 * kopf, r: 0.52 + 0.3 * staub + 0.08 * korn, m: 0.0, a: 1.0 }
}

/// what a fire behind a window leaves on the wall over it
pub fn soot(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let up = 1.0 - v;
    let x = abs(u - 0.5) * 2.0;
    let breit = (0.62 + 0.30 * up) * (1.0 - up * up * up * 0.6);
    let grob = fbm(u, v, 5, 3, 4, seed) - 0.5;
    let fein = fbm(u, v, 40, 9, 4, seed ^ 1) - 0.5;
    let q = x / breit.max(0.05);
    let voll = 1.02 - 0.95 * q * q - 0.80 * up * up + 0.95 * grob + 1.0 * fein;
    let rand = smoothstep(0.0, 0.05, 1.0 - x) * smoothstep(1.0, 0.95, up);
    let a = smoothstep(0.42, 0.58, voll * rand);
    let c = mix([0.530, 0.515, 0.480], [0.130, 0.124, 0.117], smoothstep(0.42, 1.05, voll));
    Px { c: scale(c, 0.9 + 0.3 * fein), h: 0.5, r: 0.96, m: 0.0, a }
}

/// hits of small arms and splinters in concrete, thicker in the middle of the tile
pub fn shotmarks(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let beton = s.color.unwrap_or([0.720, 0.700, 0.655]);
    let n = (if s.count == 0 { 6 } else { s.count as i64 }).max(2);
    let zack = fbm(u, v, 48, 48, 2, seed ^ 2) - 0.5;
    let (x, y) = (u * n as f64, v * n as f64);
    let (cx, cy) = (floor(x) as i64, floor(y) as i64);
    for dy in -1..=1i64 {
        for dx in -1..=1i64 {
            let (i, k) = (cx + dx, cy + dy);
            if i < 0 || k < 0 || i >= n || k >= n {
                continue;
            }
            let id = h2(i, k, seed);
            let (px, py) = (i as f64 + 0.25 + 0.5 * rnd_id(id, 1), k as f64 + 0.25 + 0.5 * rnd_id(id, 2));
            let (mx, my) = (px / n as f64 - 0.5, py / n as f64 - 0.5);
            if rnd_id(id, 3) > 1.05 - 3.4 * (mx * mx + my * my) {
                continue;
            }
            let r = 0.10 + 0.17 * rnd_id(id, 4) * rnd_id(id, 5);
            let d = sqrt((x - px) * (x - px) + (y - py) * (y - py)) / r + 0.55 * zack;
            if d < 1.0 {
                let loch = smoothstep(0.42, 0.28, d);
                let c = mix(scale(beton, 0.78 + 0.28 * d), [0.150, 0.140, 0.130], loch);
                return Px { c, h: 0.15 + 0.85 * d * d, r: 0.95, m: 0.0, a: 1.0 };
            }
        }
    }
    leer(scale(beton, 0.85))
}

pub fn wiremesh(s: &TexSpec, u: f64, v: f64) -> Px {
    let n = (if s.count == 0 { 12 } else { s.count as i64 }).max(2) as f64;
    // two sets of wires, woven: over and under in turn
    let (a, b) = ((u + v) * n * 0.5, (u - v) * n * 0.5);
    let (ka, kb) = (floor(a + 0.5), floor(b + 0.5));
    let (da, db) = (abs(a - ka), abs(b - kb));
    let halb = 0.055;
    let (ia, ib) = (smoothstep(halb * 1.2, halb * 0.8, da), smoothstep(halb * 1.2, halb * 0.8, db));
    let innen = ia.max(ib);
    let zink = s.color.unwrap_or([0.560, 0.580, 0.570]);
    let oben = (ka + kb) as i64 % 2 == 0;
    let rund = if (ia > 0.0 && oben) || ib <= 0.0 { 1.0 - da / halb } else { 1.0 - db / halb };
    let rost = smoothstep(0.55, 0.8, fbm(u, v, 5, 5, 3, s.seed)) * s.wear;
    let c = mix(scale(zink, 0.62 + 0.5 * rund.clamp(0.0, 1.0)), [0.42, 0.28, 0.19], 0.6 * rost);
    Px { c, h: 0.5 * rund.clamp(0.0, 1.0), r: 0.5 + 0.3 * rost, m: 0.0, a: innen }
}

// ---- the paint of the vehicles, whole and burnt

/// a sprayed pattern: wide bands along the contours of two soft noises, their edges a few centimetres wide, over
/// rolled steel (a little uneven), dust in the hollows and a few soft darker places
fn camo(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let base = s.color.unwrap_or([0.69, 0.60, 0.38]);
    let gruen = s.color2.unwrap_or([0.29, 0.34, 0.20]);
    let braun = [0.40, 0.21, 0.14];
    // (the edge of a spray gun wavers a little)
    let zittern = 0.02 * (vnoise(u * 24.0, v * 24.0, 24, 24, seed ^ 7) - 0.5);
    let band = |n: f64, breit: f64| 1.0 - smoothstep(breit - 0.016, breit + 0.016, (n - 0.5 + zittern).abs());
    let a = band(fbm(u, v, 3, 3, 2, seed ^ 11), 0.070);
    let b = band(fbm(u, v, 3, 3, 2, seed ^ 12), 0.052);
    let blot = fbm(u, v, 6, 6, 3, seed);
    let walz = vnoise(u * 96.0, v * 96.0, 96, 96, seed ^ 1);
    let mut c = mix(base, gruen, a);
    c = mix(c, braun, b * (1.0 - 0.75 * a));
    c = scale(c, 0.90 + 0.18 * blot);
    let staub = smoothstep(0.55, 0.85, fbm(u, v, 9, 9, 3, seed ^ 2)) * s.wear;
    c = mix(c, [0.62, 0.55, 0.42], staub * 0.35);
    // (worn places: a few soft ones, as painted, no hard chips)
    let ab = smoothstep(0.66, 0.84, fbm(u + 0.02 * (walz - 0.5), v + 0.02 * (blot - 0.5), 22, 22, 3, seed ^ 3)) * s.wear;
    c = mix(c, scale(c, 0.70), ab * 0.55);
    Px { c, h: 0.5 + 0.25 * (walz - 0.5) + 0.25 * (blot - 0.5) - 0.2 * ab, r: 0.62 + 0.12 * blot + 0.15 * staub, m: 0.0, a: 1.0 }
}

/// what lies on every paint of a tank: a little unevenness of the steel, dust, a few soft darker places
fn stahlanstrich(s: &TexSpec, u: f64, v: f64, c: [f64; 3]) -> Px {
    let seed = s.seed;
    // ((L3, B1) what the relief and the roughness show has a seed of its own where vehicles share those)
    let korn = s.korn();
    let blot = fbm(u, v, 6, 6, 3, korn);
    let walz = vnoise(u * 96.0, v * 96.0, 96, 96, korn ^ 1);
    let mut c = scale(c, 0.90 + 0.18 * blot);
    let staub = smoothstep(0.55, 0.85, fbm(u, v, 9, 9, 3, korn ^ 2)) * s.wear;
    c = mix(c, [0.62, 0.55, 0.42], staub * 0.30);
    let ab = smoothstep(0.66, 0.84, fbm(u + 0.02 * (walz - 0.5), v + 0.02 * (blot - 0.5), 22, 22, 3, seed ^ 3)) * s.wear;
    c = mix(c, scale(c, 0.70), ab * 0.5);
    Px { c, h: 0.5 + 0.25 * (walz - 0.5) + 0.25 * (blot - 0.5), r: 0.62 + 0.12 * blot + 0.15 * staub, m: 0.0, a: 1.0 }
}

fn armor_paint(s: &TexSpec, u: f64, v: f64) -> Px {
    stahlanstrich(s, u, v, s.color.unwrap_or([0.30, 0.31, 0.20]))
}

/// large patches with clear edges: the ground colour, the second, black (`count` 2: without the black)
fn camo_nato(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let grund = s.color.unwrap_or([0.27, 0.32, 0.22]);
    let zwei = s.color2.unwrap_or([0.35, 0.24, 0.18]);
    let z = 0.012 * (vnoise(u * 40.0, v * 40.0, 40, 40, seed ^ 7) - 0.5);
    let a = smoothstep(0.540, 0.552, fbm(u, v, 3, 3, 2, seed ^ 11) + z);
    let b = if s.count == 2 { 0.0 } else { smoothstep(0.575, 0.587, fbm(u, v, 4, 4, 2, seed ^ 12) + z) };
    let c = mix(mix(grund, zwei, a), [0.085, 0.085, 0.08], b);
    stahlanstrich(s, u, v, c)
}

/// how much of the old paint is left on burnt steel at a place, 0 to 1 (naht.rs asks too)
pub(crate) fn alter_lack(u: f64, v: f64, korn: u64, wear: f64) -> f64 {
    smoothstep(wear - 0.16, wear + 0.10, 1.0 - fbm(u, v, 4, 4, 3, korn ^ 4) * 0.9) * (1.0 - smoothstep(0.85, 1.0, wear))
}

/// steel after a fire: rust in browns, ash where it was hottest, soot in clouds and running down, and, the less `wear`,
/// the more of the old paint under it
fn burnt(s: &TexSpec, u: f64, v: f64) -> Px {
    let seed = s.seed;
    let farbe = s.color.unwrap_or([0.45, 0.38, 0.25]);
    let zwei = s.color2.unwrap_or(farbe);
    // ((L3, B1) what the relief shows has a seed of its own where wrecks share it: the grain, where the old paint is left)
    let k = s.korn();
    let gross = fbm(u, v, 3, 3, 3, seed);
    let fein = fbm(u, v, 14, 14, 3, k ^ 1);
    let korn = fbm(u, v, 90, 90, 2, k ^ 2);
    // rust: from a dark brown to orange
    let rost = mix([0.165, 0.108, 0.085], [0.335, 0.215, 0.148], smoothstep(0.34, 0.80, 0.55 * fein + 0.45 * gross));
    let mut c = scale(rost, 0.92 + 0.16 * korn);
    // ash: grey-white, in the middle of the hottest places
    let asche = smoothstep(0.60, 0.78, fbm(u, v, 5, 5, 3, seed ^ 3)) * s.wear;
    c = mix(c, [0.40, 0.37, 0.335], asche * 0.62);
    // the old paint where the fire did not reach
    let alt = alter_lack(u, v, k, s.wear);
    let farben = mix(farbe, zwei, smoothstep(0.50, 0.54, fbm(u, v, 3, 3, 2, seed ^ 5)));
    c = mix(c, scale(farben, 0.62 + 0.3 * fein), alt);
    // soot: clouds, and streaks along v
    let russ = smoothstep(0.50, 0.80, 0.6 * fbm(u, v, 4, 4, 3, seed ^ 6) + 0.4 * fbm(u, v, 24, 3, 2, seed ^ 8));
    c = mix(c, [0.045, 0.042, 0.040], russ * 0.85);
    Px { c, h: 0.5 + 0.45 * (korn - 0.5) + 0.35 * (fein - 0.5) - 0.2 * alt, r: 0.88 + 0.1 * fein, m: 0.0, a: 1.0 }
}

/// a kind's texel (None: not one of these)
pub fn texel(s: &TexSpec, u: f64, v: f64) -> Option<Px> {
    match s.kind.as_str() {
        "camo" => return Some(camo(s, u, v)),
        "camo_nato" => return Some(camo_nato(s, u, v)),
        "armor_paint" => return Some(armor_paint(s, u, v)),
        "burnt" => return Some(burnt(s, u, v)),
        _ => {}
    }
    // (the others draw from the top down)
    let v = 1.0 - v;
    Some(match s.kind.as_str() {
        "heath" => heath(s, u, v),
        "drygrass" => drygrass(s, u, v),
        "heathsand" => heathsand(s, u, v),
        "forestfloor" => forestfloor(s, u, v),
        "roadslab" => roadslab(s, u, v),
        "asphalt" => asphalt(s, u, v),
        "paver" => paver(s, u, v),
        "clinker" => clinker(s, u, v),
        "pantile" => pantile(s, u, v),
        "pinebark" => pinebark(s, u, v),
        "birchbark" => birchbark(s, u, v),
        "pineneedles" => pineneedles(s, u, v),
        "pinespray" => pinespray(s, u, v),
        "juniper" => juniper(s, u, v),
        "juniperspray" => juniperspray(s, u, v),
        "heather" => heather(s, u, v),
        "heatherspray" => heatherspray(s, u, v),
        "grasstuft" => grasstuft(s, u, v),
        "birchspray" => birchspray(s, u, v),
        "boulder" => boulder(s, u, v),
        "shuttered" => shuttered(s, u, v),
        "ribbed" => ribbed(s, u, v),
        "soot" => soot(s, u, v),
        "shotmarks" => shotmarks(s, u, v),
        "wiremesh" => wiremesh(s, u, v),
        _ => return None,
    })
}

/// a kind's look: the relief's depth (metres over the tile), how strongly hollows darken and edges light up, the blur of both (metres)
pub fn look(kind: &str) -> Option<[f64; 4]> {
    Some(match kind {
        "heath" => [0.110, 1.3, 0.45, 0.05],
        "drygrass" => [0.040, 1.2, 0.45, 0.03],
        "heathsand" => [0.030, 1.0, 0.35, 0.05],
        "forestfloor" => [0.030, 1.3, 0.45, 0.03],
        "roadslab" => [0.012, 0.9, 0.30, 0.03],
        "asphalt" => [0.006, 0.8, 0.25, 0.02],
        "paver" => [0.010, 1.1, 0.45, 0.012],
        "clinker" => [0.008, 1.2, 0.45, 0.012],
        "pantile" => [0.050, 1.0, 0.55, 0.05],
        "pinebark" => [0.022, 1.4, 0.45, 0.03],
        "birchbark" => [0.006, 1.0, 0.30, 0.02],
        "pineneedles" | "juniper" | "heather" => [0.020, 1.3, 0.40, 0.02],
        "pinespray" | "juniperspray" | "heatherspray" | "grasstuft" | "birchspray" => [0.004, 0.8, 0.25, 0.006],
        "boulder" => [0.016, 1.2, 0.40, 0.03],
        "shuttered" => [0.008, 0.9, 0.30, 0.03],
        "ribbed" => [0.032, 0.9, 0.35, 0.03],
        "soot" => [0.001, 0.3, 0.10, 0.02],
        "shotmarks" => [0.012, 0.9, 0.35, 0.01],
        "wiremesh" => [0.003, 0.3, 0.10, 0.01],
        "camo" | "camo_nato" | "armor_paint" => [0.0012, 0.8, 0.25, 0.012],
        "burnt" => [0.0022, 1.1, 0.35, 0.012],
        _ => return None,
    })
}

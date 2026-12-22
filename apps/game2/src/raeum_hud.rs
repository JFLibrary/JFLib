// raeum_hud -- (Munster, military round 3) what the player of an engineers' tank with clearing lines reads and sees (ecken.rs draws it): the line
// above the bottom, the lane on the ground where the next line would lie, the one that lies there with the seconds until it goes off
//
//   hinweis   the hint at the bottom: what the key does now, what it waits for
//   marke     the lane over the ground, as wide as it clears; `karte` the same on the player's map

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::panzer::{Panzer, Platz};
use game2_core::raeumschnur::{vorschau, Leine, Phase, GASSE};
use game2_core::spiel::Spiel;
use physics::Vec3;
use ui::*;

use crate::hud::{Blick, Griff, Hud, Schrift, GELB, GRUEN, ROT};
use crate::texte::{fuell, t};

const DUNKEL: u32 = 0x7000_0000;

/// the player's vehicle, if it carries lines and he sits where he works them (not at a gun's sight)
fn meiner(s: &Spiel) -> Option<&Panzer> {
    s.panzer().filter(|p| p.raeumt() && !p.zerstoert() && p.platz != Platz::Richtschuetze)
}

/// his line that is in the air, lies or goes off
fn seine<'a>(s: &'a Spiel, p: &Panzer) -> Option<&'a Leine> {
    s.gefecht.as_ref()?.raeumen.leinen.iter().find(|l| l.von == p.nr)
}

/// what the key does now, what it waits for (how many are left stands in the corner: ecken.rs `vorrat`)
pub fn hinweis(s: &Spiel) -> Option<Vec<Griff>> {
    let p = meiner(s)?;
    let wort = |z: String| Some(alloc::vec![Griff::wort(z)]);
    if let Some(l) = seine(s, p) {
        return wort(match l.phase {
            Phase::Flug => t("Die Räumschnur fliegt über das Feld …"),
            Phase::Liegt(rest) => fuell(&t("Räumschnur zündet in {} s"), &[format!("{}", rest as i64 + 1)]),
            Phase::Zuendung(_) => t("Räumschnur zündet"),
        });
    }
    let da = p.raeumt.da(&p.bau);
    if p.arbeitet {
        return Some(alloc::vec![Griff::neu("W", "RT", "Pflug senken"), Griff::neu("S", "LT", "Pflug heben"), Griff::neu("B", "", "wieder fahren")]);
    }
    if p.raeumt.an.is_some() {
        return if p.raeumt.haelt && da > 0 { Some(alloc::vec![Griff::mit("V", "Y", fuell(&t("halten: Der Werfer richtet sich auf, {} %"), &[format!("{:.0}", 100.0 * p.schnur_bereit())]))]) } else { wort(t("Der Werfer klappt ein …")) };
    }
    // (on his way he needs his eyes for the field)
    if p.fahrt.abs() >= 0.3 {
        return None;
    }
    if da == 0 { wort(t("Keine Räumschnur mehr. Neben einem Versorgungs-Lkw halten: Er bringt neue.")) } else { Some(alloc::vec![Griff::neu("V", "Y", "halten: Räumschnur"), Griff::neu("B", "", "Pflug")]) }
}

/// a strip over the ground from one end to the other as wide as the lane: its two long sides in dashes, its ends, a bar every ten metres
pub fn marke(h: &mut Hud, s: &Spiel, blick: &Blick) {
    let Some(p) = meiner(s) else { return };
    let (enden, farbe, text) = match seine(s, p) {
        Some(l) => {
            let Phase::Liegt(rest) = l.phase else { return };
            let mut i = Leine::ladung();
            let (Some(a), Some(b)) = (i.next(), i.last()) else { return };
            ([l.punkte[a], l.punkte[b]], ROT, format!("{} s", rest as i64 + 1))
        }
        // (only while he stands: driving it would swing about before him)
        None if p.fahrt.abs() < 0.3 && !p.arbeitet => {
            let Some(e) = vorschau(p, &s.sim) else { return };
            (e, if p.raeumt.an.is_some() { GELB } else { GRUEN }, t("Räumschnur"))
        }
        None => return,
    };
    let Some(k) = s.karte.as_ref() else { return };
    let (a, d) = (enden[0], enden[1] - enden[0]);
    let lang = physics::math::sqrt(d.x * d.x + d.z * d.z).max(1.0);
    let (hin, quer) = ([d.x / lang, d.z / lang], [-d.z / lang, d.x / lang]);
    let ort = |weit: f64, seite: f64| {
        let (x, z) = (a.x + hin[0] * weit + quer[0] * seite, a.z + hin[1] * weit + quer[1] * seite);
        Vec3::new(x, k.hoehe(x, z) + 0.12, z)
    };
    let mut strich = |a: Vec3, b: Vec3, breit: f64| {
        if let (Some(a), Some(b)) = (blick.punkt(a), blick.punkt(b)) {
            h.linie(a, b, breit + 2.0, DUNKEL);
            h.linie(a, b, breit, farbe);
        }
    };
    let n = (lang / 2.0) as usize;
    let je = lang / n as f64;
    for seite in [-GASSE, GASSE] {
        for i in 0..n {
            // (two metres and one, in pieces as short as the ground's own: they lie on it)
            if i % 3 != 2 {
                strich(ort(i as f64 * je, seite), ort((i + 1) as f64 * je, seite), 1.7);
            }
        }
    }
    let mut weit = 0.0;
    while weit <= lang + 0.1 {
        let ende = weit < 0.1 || weit > lang - 5.0;
        for (u, v) in if ende { [(-GASSE, 0.0), (0.0, GASSE)] } else { [(-GASSE, -GASSE + 0.6), (GASSE - 0.6, GASSE)] } {
            strich(ort(weit.min(lang), u), ort(weit.min(lang), v), 1.7);
        }
        weit += lang / ((lang / 10.0) as usize).max(1) as f64;
    }
    if let Some(q) = blick.punkt(ort(lang, 0.0) + Vec3::new(0.0, 1.6, 0.0)) {
        h.stumm(q[0], q[1], &text, Schrift::neu(18.0, farbe).fett().mitte().rand());
    }
}

/// on the player's map: the two fields with their mines, dashed like the range's danger area, the ways out of them; where the next line would lie.
/// `punkt`: a place's on the map
pub fn karte(ui: &mut Ui, punkt: &dyn Fn([f64; 2]) -> [f64; 2], s: &Spiel, e: f64) {
    use game2_core::raeumbahn::{feld, HALB, PFLUG, SCHNUR, SPUREN, START, X, ZIEL};
    let fx = |v: f64| (v * 256.0) as i32;
    let mut linie = |a: [f64; 2], b: [f64; 2], breit: f64, farbe: u32| {
        let (a, b) = (punkt(a), punkt(b));
        ui.draw_color(farbe);
        ui.draw_line(fx(a[0]), fx(a[1]), fx(b[0]), fx(b[1]), fx(breit * e));
    };
    let rot = 0xD0B8_3A28;
    for f in [PFLUG, SCHNUR] {
        let [x0, z0, x1, z1] = feld(f);
        for (a, b) in [([x0, z0], [x1, z0]), ([x1, z0], [x1, z1]), ([x1, z1], [x0, z1]), ([x0, z1], [x0, z0])] {
            for i in 0..5 {
                let q = |u: f64| [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u];
                linie(q(i as f64 / 5.0 + 0.03), q(i as f64 / 5.0 + 0.14), 1.6, rot);
            }
        }
    }
    let dunkel = 0xC04A_4438;
    for z in [START, ZIEL] {
        linie([X - HALB, z], [X + HALB, z], 2.0, dunkel);
    }
    for x in SPUREN {
        linie([x, START], [x, PFLUG[0]], 1.0, dunkel);
    }
    if let Some([a, b]) = meiner(s).filter(|p| p.fahrt.abs() < 0.3).and_then(|p| vorschau(p, &s.sim)) {
        linie([a.x, a.z], [b.x, b.z], 3.0, 0xE01E_7A34);
    }
}

// geschuetz_hud -- (Munster) what the player reads at a trailer and its gun (game2_core/anhaenger.rs); app.rs and panzer_hud.rs draw it
//
//   kuppeln         the line above the bottom: how far the eye is from the hook, or the key that hooks it on or off
//   hilfe           the keys of the seat, as the gun stands now; stand: how it stands
//   schwenkbereich  on the howitzer's map: where the barrel reaches without the crew turning the whole of it

use alloc::format;
use alloc::string::String;

use game2_core::anhaenger::{Kuppel, Stellung};
use game2_core::panzer::{Panzer, Platz};
use game2_core::spiel::{Modus, Spiel};
use physics::{Iso, Quat, Vec3};

use crate::panzer_hud::Stift;
use crate::texte::{fuell, t};

/// what the key for the hook would do now
pub fn kuppeln(s: &Spiel) -> Option<String> {
    let g = s.gefecht.as_ref()?;
    let fuss = match s.modus {
        Modus::ZuFuss => Some(s.figur.position),
        Modus::ImPanzer => None,
        Modus::ImAuto => return None,
    };
    // (beside its bed, away from its eye: its sides)
    let wand = || {
        let k = g.am_anhaenger(&s.sim, fuss?)?;
        Some(t(if g.panzer[k].offen { "T: Bordwände schließen" } else { "T: Bordwände öffnen" }))
    };
    let Some(hinweis) = g.kuppelhinweis(&s.sim, fuss) else { return wand() };
    let last = g.kuppelt_an(&s.sim, fuss).is_some_and(|k| g.panzer[k].bau.lastanhaenger());
    Some(match hinweis {
        Kuppel::Anhaengen if last => format!("[V]  {}", t("Anhänger anhängen")),
        Kuppel::Abhaengen if last => fuss.map(|_| format!("[V]  {}", t("Anhänger abhängen")))?,
        Kuppel::Anhaengen => format!("[V]  {}", t("Geschütz anhängen")),
        // (who drives reads it in the list of his keys)
        Kuppel::Abhaengen => fuss.map(|_| format!("[V]  {}", t("Geschütz abhängen")))?,
        Kuppel::Fern(d) => {
            let komma = if ui::i18n::language_code() == "de" { "," } else { "." };
            fuell(&t("Zugöse noch {} m hinter dem Haken"), &[format!("{d:.1}").replace('.', komma)])
        }
    })
}

/// the keys of a seat at the gun
pub fn hilfe(p: &Panzer) -> Option<String> {
    let z = p.zug.as_ref()?;
    let tasten = match (p.platz, z.stellung) {
        _ if p.bau.lastanhaenger() && z.an.is_some() => "T: Bordwände  ·  V: abhängen  ·  Maus: umsehen  ·  E: weggehen  ·  Bild auf, Bild ab: anderes Fahrzeug",
        _ if p.bau.lastanhaenger() => "T: Bordwände  ·  Maus: umsehen  ·  E: weggehen  ·  der Lkw hängt ihn mit V an",
        _ if z.an.is_some() => "V: abhängen  ·  Maus: umsehen  ·  E: weggehen  ·  Bild auf, Bild ab: anderes Fahrzeug",
        (Platz::Richtschuetze, Stellung::Feuer) if p.feuerleit.is_some() => "W A S D: Ziel verschieben  ·  linke Maustaste: Feuer  ·  Mausrad: Zoom  ·  B: Karte schließen",
        (Platz::Richtschuetze, Stellung::Feuer) => "W A S D: Rohr richten  ·  linke Maustaste: Feuer  ·  Mausrad: Zoom  ·  B: Feuerleitkarte",
        (_, Stellung::Feuer) => "B: Feuerleitkarte  ·  A D: das Geschütz drehen  ·  T: fahrbereit machen  ·  Maus: umsehen  ·  E: weggehen",
        (_, Stellung::Fahrt) => "T: in Stellung gehen  ·  A D: das Geschütz drehen  ·  Maus: umsehen  ·  E: weggehen  ·  der Lkw hängt es mit V an",
        (_, Stellung::Wechselt) => "Maus: umsehen  ·  E: weggehen",
    };
    Some(t(tasten))
}

/// how it stands, in place of a speed
pub fn stand(p: &Panzer) -> Option<String> {
    let z = p.zug.as_ref()?;
    if p.bau.lastanhaenger() {
        let wie = t(if p.offen { "Bordwände offen" } else if z.an.is_some() { "am Haken" } else { "abgestellt" });
        return Some(if p.beladen > 0.0 { format!("{wie}  ·  {}", fuell(&t("geladen: {} kg"), &[format!("{:.0}", p.beladen)])) } else { wie });
    }
    Some(t(match z.stellung {
        _ if z.an.is_some() => "am Haken",
        _ if z.hebt => "Die Mannschaft dreht das Geschütz …",
        Stellung::Fahrt => "fahrbereit",
        Stellung::Wechselt => "die Mannschaft arbeitet …",
        Stellung::Feuer => "in Stellung",
    }))
}

/// the map: from the gun two lines to both sides
pub fn schwenkbereich(z: &mut Stift, p: &Panzer, l: &Iso, hoehe: f64, punkt: &dyn Fn(Vec3) -> Option<[f64; 2]>) {
    if p.zug.is_none() {
        return;
    }
    for s in [-1.0, 1.0] {
        let d = l.rot.rotate(Quat::from_axis_angle(Vec3::Y, s * p.bau.w.schwenk).rotate(Vec3::new(0.0, 0.0, 1.0)));
        // (in pieces: what lies outside the picture is left out)
        for k in 0..60 {
            let ort = |weit: f64| Vec3::new(l.pos.x + d.x * weit, hoehe, l.pos.z + d.z * weit);
            let (a, b) = (30.0 + 30.0 * k as f64, 48.0 + 30.0 * k as f64);
            if let (Some(a), Some(b)) = (punkt(ort(a)), punkt(ort(b))) {
                for (breit, farbe) in [(3.6, 0x7000_0000u32), (1.6, 0xC0FF_D9A0)] {
                    z.linie(a, b, breit, farbe);
                }
            }
        }
    }
}

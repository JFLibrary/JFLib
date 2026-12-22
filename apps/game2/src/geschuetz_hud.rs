// geschuetz_hud -- (Munster) what the player reads at a trailer and its gun (game2_core/anhaenger.rs); ecken.rs and panzer_hud.rs draw it
//
//   kuppeln         at the bottom: how far the eye is from the hook, or the key that hooks it on or off
//   stand           how it stands
//   schwenkbereich  on the howitzer's map: where the barrel reaches without the crew turning the whole of it

use alloc::format;
use alloc::string::String;

use game2_core::anhaenger::{Kuppel, Stellung};
use game2_core::panzer::Panzer;
use game2_core::spiel::{Modus, Spiel};
use physics::{Iso, Quat, Vec3};

use crate::hud::{komma, Blick, Griff, Hud, GELB};
use crate::texte::{fuell, t};

/// what the key for the hook would do now
pub fn kuppeln(s: &Spiel) -> Option<Griff> {
    let g = s.gefecht.as_ref()?;
    let fuss = match s.modus {
        Modus::ZuFuss => Some(s.figur.position),
        Modus::ImPanzer => None,
        Modus::ImAuto => return None,
    };
    // (beside its bed, away from its eye: its sides)
    let wand = || {
        let k = g.am_anhaenger(&s.sim, fuss?)?;
        Some(Griff::neu("T", "LS_drücken", if g.panzer[k].tief.is_some() { "Rampen" } else if g.panzer[k].offen { "Bordwände schließen" } else { "Bordwände öffnen" }))
    };
    let Some(hinweis) = g.kuppelhinweis(&s.sim, fuss) else { return wand() };
    let an = g.kuppelt_an(&s.sim, fuss);
    let last = an.is_some_and(|k| g.panzer[k].bau.lastanhaenger());
    let sattel = an.is_some_and(|k| g.panzer[k].tief.is_some()) || g.mein().is_some_and(|p| p.bau.sattel && fuss.is_none());
    let mit = |s: &str| Griff::neu("V", if fuss.is_some() { "" } else { "Y" }, s);
    Some(match hinweis {
        Kuppel::Anhaengen if sattel => mit("Tieflader aufsatteln"),
        Kuppel::Abhaengen if sattel => fuss.map(|_| mit("Tieflader absatteln"))?,
        Kuppel::Fern(d) if sattel => Griff::wort(fuell(&t("Sattelzapfen noch {} m hinter der Kupplung"), &[komma(d, 1)])),
        Kuppel::Anhaengen if last => mit("Anhänger anhängen"),
        // (who drives finds it among his keys)
        Kuppel::Abhaengen if last => fuss.map(|_| mit("Anhänger abhängen"))?,
        Kuppel::Anhaengen => mit("Geschütz anhängen"),
        Kuppel::Abhaengen => fuss.map(|_| mit("Geschütz abhängen"))?,
        Kuppel::Fern(d) => Griff::wort(fuell(&t("Zugöse noch {} m hinter dem Haken"), &[komma(d, 1)])),
    })
}

/// how it stands, in place of a speed
pub fn stand(p: &Panzer) -> Option<String> {
    let z = p.zug.as_ref()?;
    if p.tief.is_some() {
        return crate::slt_hud::stand(p);
    }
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
pub fn schwenkbereich(h: &mut Hud, p: &Panzer, l: &Iso, hoehe: f64, b: &Blick) {
    if p.zug.is_none() {
        return;
    }
    let mut v = alloc::vec::Vec::new();
    for s in [-1.0, 1.0] {
        let d = l.rot.rotate(Quat::from_axis_angle(Vec3::Y, s * p.bau.w.schwenk).rotate(Vec3::new(0.0, 0.0, 1.0)));
        // (in pieces: what lies outside the picture is left out)
        for k in 0..60 {
            let ort = |weit: f64| b.punkt(Vec3::new(l.pos.x + d.x * weit, hoehe, l.pos.z + d.z * weit)).filter(|q| b.drin(q));
            v.extend(ort(30.0 + 30.0 * k as f64).zip(ort(48.0 + 30.0 * k as f64)));
        }
    }
    h.striche(&v, 1.8, GELB);
}

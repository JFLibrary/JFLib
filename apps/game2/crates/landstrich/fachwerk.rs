// landstrich/fachwerk -- where a timber frame may stand: at houses, farms, inns and small offices, under a gabled or a hipped roof whose eaves keep the rain off
// its posts and the clay between them.  A station of three storeys under a barrel, a villa under gravel never had one.
//
//   geneigt     is it such a roof
//   passt       is it such a building
//   ordnen      after all places are planned: what breaks one of the two gets such a roof, or walls of another kind

use crate::typen::{merkmal, Dachform, Fassade, Hausart, Trakt};

/// a gabled, a hipped, a half-hipped roof
pub fn geneigt(d: Dachform) -> bool {
    matches!(d, Dachform::Sattel | Dachform::Walm | Dachform::Krueppelwalm)
}

/// may a building of these wings be a timber frame
pub fn passt(art: Hausart, teile: &[Trakt]) -> bool {
    use Hausart as H;
    let (grund, stock) = teile.iter().filter(|t| t.ab < 0.05).fold((0.0f32, 0u8), |a, t| (a.0 + t.breit * t.tief, a.1.max(t.geschosse)));
    match art {
        H::Wohnhaus | H::Doppelhaus | H::Reihenhaus | H::Stadthaus | H::Villa | H::Mehrfamilienhaus | H::Laden | H::Bauernhaus | H::Scheune | H::Stall | H::Schuppen | H::Gasthof | H::Forsthaus | H::Jagdhuette | H::Berghuette | H::Wassermuehle => stock <= 5,
        // (a village's: as large as a large house)
        H::Rathaus | H::Post | H::Schule | H::Polizei | H::Feuerwehr | H::Hotel => stock <= 3 && grund <= 340.0,
        _ => false,
    }
}

/// is a wing's timber frame as it should be
pub fn richtig(art: Hausart, teile: &[Trakt], i: usize) -> bool {
    let t = &teile[i];
    t.fassade != Fassade::Fachwerk || passt(art, teile) && (geneigt(t.dach) || t.dach == Dachform::Ohne && t.hat(merkmal::ZERSTOERT))
}

/// the widest a wing's timber roof may be (m)
const SPANN: f32 = 15.0;

/// every timber frame where none may be: a house's wing on the ground gets a gabled or hipped roof as steep as its other wings have, everything else walls that
/// go with its roof: plaster, brick or stone the same for the whole building
pub fn ordnen(l: &mut crate::Landstrich) {
    for o in &mut l.orte {
        let b = &mut o.bestand;
        for h in &b.haeuser {
            let teile = &mut b.trakte[h.erster as usize..h.erster as usize + h.zahl as usize];
            if passt(h.art, teile) {
                for i in 0..teile.len() {
                    if !richtig(h.art, teile, i) {
                        umbauen(teile, i, h.art, h.wurf);
                    }
                }
            } else {
                let wand = [Fassade::Putz, Fassade::Backstein, Fassade::Putz, Fassade::Sandstein][(h.wurf >> 11) as usize & 3];
                for t in teile.iter_mut().filter(|t| t.fassade == Fassade::Fachwerk) {
                    t.fassade = wand;
                }
            }
        }
    }
}

fn umbauen(teile: &mut [Trakt], i: usize, art: Hausart, wurf: u32) {
    // (as another wing of the house has it)
    let steil = teile.iter().find(|q| geneigt(q.dach) && q.dachhoch > 1.0).map(|q| 2.0 * q.dachhoch / if q.laengs { q.tief } else { q.breit });
    // (a lower wing at a house keeps its terrace)
    let klein = i > 0 && teile[i].geschosse < teile[0].geschosse && !matches!(teile[i].dach, Dachform::Mansarde | Dachform::Zelt);
    let t = &mut teile[i];
    let spann = if t.laengs { t.tief } else { t.breit };
    let turm = t.hat(merkmal::RUND) || t.traufe() > 1.7 * t.breit.min(t.tief);
    let haus = !klein && !turm && t.ab < 0.05 && t.breit * t.tief > 30.0 && t.dach != Dachform::Ohne && !matches!(art, Hausart::Garage | Hausart::Schuppen);
    if haus && spann <= SPANN {
        // (the higher the house, the flatter: three storeys and a roof as high as two more would stand out of their street)
        let steil = steil.unwrap_or(if t.geschosse > 3 { 0.80 } else { 0.95 } + 0.10 * ((wurf >> 9) & 3) as f32 / 3.0).clamp(0.7, 1.2);
        let lang = t.breit.max(t.tief) > 1.2 * spann;
        t.dach = match (wurf >> 5) & 7 {
            _ if art == Hausart::Villa || t.dach == Dachform::Zelt => Dachform::Walm,
            0 if lang => Dachform::Walm,
            1 | 2 => Dachform::Krueppelwalm,
            _ => Dachform::Sattel,
        };
        t.dachhoch = (0.5 * spann * steil).min(7.0);
    } else {
        t.fassade = Fassade::Putz;
    }
}

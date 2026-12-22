// handwaffen -- (Munster) the player's weapons on foot: what their files say (content/waffen/NAME_masse.jfs; WAFFE.md explains them)
//
//   Handwaffe  its name, kind and numbers, the points in its frame (the right hand at the origin, +z to the muzzle, +x left, y up), its
//              sights, how it sits before the eye when not aimed, what moves on it
//   Gelenk     a part that moves (a bolt, a magazine, a cover, a bipod): on what it hangs, where, about or along which axis, how far
//
// The models (content/waffen/NAME.jfs) build each moving part in its joint's frame from the same file.  Reading checks what a file must
// hold, so a wrong one fails the tests (game2 --test waffen) and not the game that carries, aims and fires them.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use physics::Vec3;

use crate::daten::{Daten, Wert};

/// the files, in the order of the inventory (W01, W02, W03, W14, W21, W27, W42, W48, W59; then those of the model list as they came)
pub const DATEIEN: &[(&str, &str)] = &[
    ("g95", include_str!("../../content/waffen/g95_masse.jfs")),
    ("g36", include_str!("../../content/waffen/g36_masse.jfs")),
    ("m4a1", include_str!("../../content/waffen/m4a1_masse.jfs")),
    ("mp7a2", include_str!("../../content/waffen/mp7a2_masse.jfs")),
    ("mg5", include_str!("../../content/waffen/mg5_masse.jfs")),
    ("g28", include_str!("../../content/waffen/g28_masse.jfs")),
    ("hk69a1", include_str!("../../content/waffen/hk69a1_masse.jfs")),
    ("panzerfaust_3", include_str!("../../content/waffen/panzerfaust_3_masse.jfs")),
    ("fim_92_stinger", include_str!("../../content/waffen/fim_92_stinger_masse.jfs")),
    ("ak_12", include_str!("../../content/waffen/ak_12_masse.jfs")),
    ("pkp_petscheneg", include_str!("../../content/waffen/pkp_petscheneg_masse.jfs")),
    ("p8", include_str!("../../content/waffen/p8_masse.jfs")),
    ("m870", include_str!("../../content/waffen/m870_masse.jfs")),
    ("m1014", include_str!("../../content/waffen/m1014_masse.jfs")),
    ("g95sd", include_str!("../../content/waffen/g95sd_masse.jfs")),
    ("mp7sd", include_str!("../../content/waffen/mp7sd_masse.jfs")),
    ("rgw_90", include_str!("../../content/waffen/rgw_90_masse.jfs")),
    ("rpg_29", include_str!("../../content/waffen/rpg_29_masse.jfs")),
    ("9k338_igla_s", include_str!("../../content/waffen/9k338_igla_s_masse.jfs")),
    ("hk416_f", include_str!("../../content/waffen/hk416_f_masse.jfs")),
    ("ak_74m", include_str!("../../content/waffen/ak_74m_masse.jfs")),
    ("l85a3", include_str!("../../content/waffen/l85a3_masse.jfs")),
    ("hk416_f_sd", include_str!("../../content/waffen/hk416_f_sd_masse.jfs")),
    ("m4a1_sd", include_str!("../../content/waffen/m4a1_sd_masse.jfs")),
    ("ak_12_sd", include_str!("../../content/waffen/ak_12_sd_masse.jfs")),
    ("l85a3_sd", include_str!("../../content/waffen/l85a3_sd_masse.jfs")),
    ("maljuk_sd", include_str!("../../content/waffen/maljuk_sd_masse.jfs")),
    ("mk_18_cqbr", include_str!("../../content/waffen/mk_18_cqbr_masse.jfs")),
    ("pp_2000", include_str!("../../content/waffen/pp_2000_masse.jfs")),
    ("aks_74u", include_str!("../../content/waffen/aks_74u_masse.jfs")),
    ("l22a2", include_str!("../../content/waffen/l22a2_masse.jfs")),
    ("hk416_f_c", include_str!("../../content/waffen/hk416_f_c_masse.jfs")),
    ("m240b", include_str!("../../content/waffen/m240b_masse.jfs")),
    ("pkm", include_str!("../../content/waffen/pkm_masse.jfs")),
    ("l7a2_gpmg", include_str!("../../content/waffen/l7a2_gpmg_masse.jfs")),
    ("mag_58", include_str!("../../content/waffen/mag_58_masse.jfs")),
    ("m110a1", include_str!("../../content/waffen/m110a1_masse.jfs")),
    ("swdm", include_str!("../../content/waffen/swdm_masse.jfs")),
    ("uar_10", include_str!("../../content/waffen/uar_10_masse.jfs")),
    ("l129a1", include_str!("../../content/waffen/l129a1_masse.jfs")),
    ("scar_h_pr", include_str!("../../content/waffen/scar_h_pr_masse.jfs")),
    ("saiga_12k", include_str!("../../content/waffen/saiga_12k_masse.jfs")),
    ("m17", include_str!("../../content/waffen/m17_masse.jfs")),
    ("mp_443_gratsch", include_str!("../../content/waffen/mp_443_gratsch_masse.jfs")),
    ("fort_17", include_str!("../../content/waffen/fort_17_masse.jfs")),
    ("l131a1", include_str!("../../content/waffen/l131a1_masse.jfs")),
    ("glock_17_fr", include_str!("../../content/waffen/glock_17_fr_masse.jfs")),
    ("m320_glm", include_str!("../../content/waffen/m320_glm_masse.jfs")),
    ("l123a3", include_str!("../../content/waffen/l123a3_masse.jfs")),
    ("hk269_f", include_str!("../../content/waffen/hk269_f_masse.jfs")),
    ("gp_34", include_str!("../../content/waffen/gp_34_masse.jfs")),
    ("gp_25", include_str!("../../content/waffen/gp_25_masse.jfs")),
    ("at4_cs", include_str!("../../content/waffen/at4_cs_masse.jfs")),
    ("fgm_148_javelin", include_str!("../../content/waffen/fgm_148_javelin_masse.jfs")),
    ("rpg_7w", include_str!("../../content/waffen/rpg_7w_masse.jfs")),
    ("nlaw", include_str!("../../content/waffen/nlaw_masse.jfs")),
    ("piorun", include_str!("../../content/waffen/piorun_masse.jfs")),
    ("starstreak_hvm", include_str!("../../content/waffen/starstreak_hvm_masse.jfs")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bewegung {
    /// turns about its axis (degrees)
    Dreh,
    /// slides along it (metres)
    Schub,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gelenk {
    /// also the name of its group in the model
    pub name: String,
    /// "waffe" or the joint it hangs on; ort is in that one's frame
    pub an: String,
    pub ort: Vec3,
    /// a unit vector
    pub achse: Vec3,
    pub bewegung: Bewegung,
    /// the stops; 0 lies between them and is how the model is built and the weapon carried
    pub von: f64,
    pub bis: f64,
    /// by hand: degrees or metres a second
    pub tempo: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Visier {
    pub name: String,
    /// where the eye sits when aiming, a point ahead on the same line
    pub auge: Vec3,
    pub ziel: Vec3,
    /// the game's field of view is divided by this
    pub vergroesserung: f64,
    /// (military wave 2) its range marks (m, rising): a leaf sight is set to one of them (the HK69A1's), a magnifying sight shows them in its
    /// reticle under the middle (the Panzerfaust's)
    pub marken: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handwaffe {
    /// the file's name (content/waffen/DATEI.jfs, the baked model munster_waffe_DATEI)
    pub datei: &'static str,
    pub name: String,
    pub art: String,
    pub kaliber: String,
    /// m, kg
    pub laenge: f64,
    pub masse: f64,
    /// rounds in the magazine, the belt (gurt) or the tube
    pub magazin: u32,
    pub gurt: bool,
    /// the ways to fire, the first "sicher"; for each the angle of the joint sicherung where there is one
    pub feuer: Vec<String>,
    pub sicherung: Vec<f64>,
    /// shots a minute (0: one, then reload), m/s, seconds to reload with a round still in and when empty
    pub kadenz: f64,
    pub v0: f64,
    pub nachladen: [f64; 2],
    /// (military wave 2) magazines (belts, grenades, tubes) carried besides the one in the weapon; how far the weapon itself scatters,
    /// clamped in a rest (rad; the file says mrad)
    pub vorrat: u32,
    pub streuung: f64,
    pub griff_neigung: f64,
    pub hand_l: Vec3,
    pub schulter: Vec3,
    pub muendung: Vec3,
    pub auswurf: Vec3,
    pub auswurf_richtung: Vec3,
    pub visiere: Vec<Visier>,
    /// the weapon's origin in the eye's frame when not aimed
    pub halten: Vec3,
    pub gelenke: Vec<Gelenk>,
    /// (military wave 2) the launchers: how far they reach (m; 0 where the file names none), where the back blast leaves a tube, the seconds the
    /// Stinger's seeker needs to hold its target (0: it has none)
    pub reichweite: f64,
    pub rueckstrahl: Option<Vec3>,
    pub aufschalten: f64,
    /// (the model list) a shotgun: the balls of a shot (0: one bullet), how far they spread about its middle (rad), the seconds one cartridge
    /// takes into the tube (0: a magazine is changed as a whole); a pistol has no stock at the shoulder
    pub schrot: u32,
    pub schrot_streuung: f64,
    pub je_patrone: f64,
    pub ohne_schaft: bool,
    /// a suppressor at the muzzle: a dull, quiet shot, no flash
    pub gedaempft: bool,
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn punkt(w: &Wert, n: &str) -> Result<Vec3, String> {
    w.zahlen::<3>().map(v3).ok_or_else(|| format!("{n}: [x, y, z] erwartet"))
}

impl Handwaffe {
    /// one file, checked: every key there and of its kind, the joints form a tree with 0 between their stops, the sights look forward
    pub fn aus(datei: &'static str, text: &str) -> Result<Handwaffe, String> {
        let d = Daten::lesen(text)?;
        let wert = |n: &str| d.get(n).ok_or_else(|| format!("{n} fehlt"));
        let z = |n: &str| wert(n)?.zahl().ok_or_else(|| format!("{n}: eine Zahl erwartet"));
        let t = |n: &str| wert(n)?.text().map(String::from).ok_or_else(|| format!("{n}: ein Text erwartet"));
        let p = |n: &str| punkt(wert(n)?, n);
        let zahlen = |n: &str| -> Result<Vec<f64>, String> { wert(n)?.liste().ok_or_else(|| format!("{n}: eine Liste erwartet"))?.iter().map(|v| v.zahl().ok_or_else(|| format!("{n}: nur Zahlen"))).collect() };
        let feuer: Vec<String> = wert("FEUER")?.liste().ok_or("FEUER: eine Liste erwartet")?.iter().map(|v| v.text().map(String::from).ok_or_else(|| String::from("FEUER: nur Texte"))).collect::<Result<_, _>>()?;
        if feuer.first().map(String::as_str) != Some("sicher") || feuer.iter().skip(1).any(|f| !matches!(f.as_str(), "einzel" | "dauer")) {
            return Err(String::from("FEUER: zuerst \"sicher\", dann \"einzel\" oder \"dauer\""));
        }
        let mut gelenke: Vec<Gelenk> = Vec::new();
        for g in wert("GELENKE")?.liste().ok_or("GELENKE: eine Liste erwartet")? {
            let feld = |n: &str| g.get(n).ok_or_else(|| format!("GELENKE: {n} fehlt"));
            let zahl = |n: &str| feld(n)?.zahl().ok_or_else(|| format!("GELENKE: {n} ist keine Zahl"));
            let text = |n: &str| feld(n)?.text().map(String::from).ok_or_else(|| format!("GELENKE: {n} ist kein Text"));
            let name = text("name")?;
            let achse = punkt(feld("achse")?, "achse")?;
            let bewegung = match text("art")?.as_str() {
                "dreh" => Bewegung::Dreh,
                "schub" => Bewegung::Schub,
                a => return Err(format!("{name}: art {a}")),
            };
            let (von, bis, tempo) = (zahl("von")?, zahl("bis")?, zahl("tempo")?);
            if (achse.length() - 1.0).abs() > 1e-3 || !(von <= 0.0 && 0.0 <= bis && von < bis) || tempo <= 0.0 {
                return Err(format!("{name}: die Achse ist kein Einheitsvektor, 0 liegt nicht zwischen von und bis, oder tempo ist nicht positiv"));
            }
            let an = text("an")?;
            // (a joint hangs on the weapon or on one named before it: no circles)
            if gelenke.iter().any(|h| h.name == name) || (an != "waffe" && !gelenke.iter().any(|h| h.name == an)) || name == "waffe" {
                return Err(format!("{name}: zweimal, oder es hängt an {an}, das es davor nicht gibt"));
            }
            gelenke.push(Gelenk { name, an, ort: punkt(feld("ort")?, "ort")?, achse, bewegung, von, bis, tempo });
        }
        let mut visiere = Vec::new();
        for v in wert("VISIERE")?.liste().ok_or("VISIERE: eine Liste erwartet")? {
            let feld = |n: &str| v.get(n).ok_or_else(|| format!("VISIERE: {n} fehlt"));
            let marken: Vec<f64> = match v.get("marken") {
                Some(m) => m.liste().ok_or("VISIERE: marken ist keine Liste")?.iter().map(|x| x.zahl().ok_or("VISIERE: marken: nur Zahlen")).collect::<Result<_, _>>()?,
                None => Vec::new(),
            };
            let s = Visier { name: feld("name")?.text().map(String::from).ok_or("VISIERE: name ist kein Text")?, auge: punkt(feld("auge")?, "auge")?, ziel: punkt(feld("ziel")?, "ziel")?, vergroesserung: feld("vergroesserung")?.zahl().ok_or("VISIERE: vergroesserung ist keine Zahl")?, marken };
            if s.ziel.z <= s.auge.z + 0.05 || s.vergroesserung < 1.0 {
                return Err(format!("{}: das Ziel liegt nicht vor dem Auge, oder es verkleinert", s.name));
            }
            if s.marken.first().is_some_and(|&m| m <= 0.0) || s.marken.windows(2).any(|p| p[1] <= p[0]) {
                return Err(format!("{}: die Marken steigen nicht", s.name));
            }
            visiere.push(s);
        }
        // (without a joint sicherung the file names no angles; with one, one angle for each way to fire, between its stops)
        let sicherung = if d.get("SICHERUNG").is_some() { zahlen("SICHERUNG")? } else { Vec::new() };
        match gelenke.iter().find(|g| g.name == "sicherung") {
            Some(g) if sicherung.len() == feuer.len() && sicherung.iter().all(|&w| g.von <= w && w <= g.bis) => {}
            None if sicherung.is_empty() => {}
            _ => return Err(String::from("SICHERUNG: so viele Stellungen wie FEUER, im Bereich des Gelenks sicherung")),
        }
        let nachladen = zahlen("NACHLADEN")?;
        let w = Handwaffe {
            datei,
            name: t("NAME")?,
            art: t("ART")?,
            kaliber: t("KALIBER")?,
            laenge: z("LAENGE")?,
            masse: z("MASSE")?,
            magazin: z("MAGAZIN")? as u32,
            gurt: matches!(d.get("GURT"), Some(Wert::Bool(true))),
            feuer,
            sicherung,
            kadenz: z("KADENZ")?,
            v0: z("V0")?,
            nachladen: [*nachladen.first().ok_or("NACHLADEN: zwei Zahlen")?, *nachladen.get(1).ok_or("NACHLADEN: zwei Zahlen")?],
            vorrat: z("VORRAT")? as u32,
            streuung: z("STREUUNG")? * 1e-3,
            griff_neigung: z("GRIFF_NEIGUNG")?,
            hand_l: p("HAND_L")?,
            schulter: p("SCHULTER")?,
            muendung: p("MUENDUNG")?,
            auswurf: p("AUSWURF")?,
            auswurf_richtung: p("AUSWURF_RICHTUNG")?,
            visiere,
            halten: p("HALTEN")?,
            gelenke,
            reichweite: if d.get("REICHWEITE").is_some() { z("REICHWEITE")? } else { 0.0 },
            rueckstrahl: if d.get("RUECKSTRAHL").is_some() { Some(p("RUECKSTRAHL")?) } else { None },
            aufschalten: if d.get("AUFSCHALTEN").is_some() { z("AUFSCHALTEN")? } else { 0.0 },
            schrot: if d.get("SCHROT").is_some() { z("SCHROT")? as u32 } else { 0 },
            schrot_streuung: if d.get("SCHROT_STREUUNG").is_some() { z("SCHROT_STREUUNG")? * 1e-3 } else { 0.0 },
            je_patrone: if d.get("JE_PATRONE").is_some() { z("JE_PATRONE")? } else { 0.0 },
            ohne_schaft: matches!(d.get("OHNE_SCHAFT"), Some(Wert::Bool(true))),
            gedaempft: matches!(d.get("SCHALLDAEMPFER"), Some(Wert::Bool(true))),
        };
        // (a leaf sight is set no farther than the weapon reaches; the back blast leaves behind the shoulder)
        if w.visiere.iter().any(|v| v.marken.last().is_some_and(|&m| w.reichweite > 0.0 && m > w.reichweite)) || w.rueckstrahl.is_some_and(|r| r.z >= w.schulter.z) || w.aufschalten < 0.0 {
            return Err(String::from("VISIERE marken, REICHWEITE, RUECKSTRAHL oder AUFSCHALTEN passen nicht"));
        }
        if p("HAND_R")? != Vec3::ZERO {
            return Err(String::from("HAND_R: die rechte Hand ist der Ursprung"));
        }
        // (the muzzle ahead of the hand, the shoulder behind it, both within the length; a tube on the shoulder reaches well behind it, its
        // warhead ahead of the muzzle)
        let spanne = w.muendung.z - w.schulter.z;
        let kurz = if w.ohne_schaft { 0.1 } else { 0.3 };
        if w.schrot > 24 || !(0.0..0.05).contains(&w.schrot_streuung) || !(0.0..5.0).contains(&w.je_patrone) {
            return Err(String::from("SCHROT, SCHROT_STREUUNG oder JE_PATRONE unmöglich"));
        }
        if !(kurz..=2.0).contains(&w.laenge) || w.muendung.z <= 0.0 || w.schulter.z >= 0.0 || spanne > w.laenge + 0.01 || spanne < w.laenge * 0.4 {
            return Err(format!("LAENGE {}, MUENDUNG und SCHULTER passen nicht zueinander", w.laenge));
        }
        if w.masse <= 0.0 || w.magazin == 0 || w.v0 <= 0.0 || w.kadenz < 0.0 || w.nachladen.iter().any(|&s| s <= 0.0) || w.visiere.is_empty() || w.halten.z <= 0.0 || w.halten.y >= 0.0 || !(w.streuung > 0.0 && w.streuung < 0.01) || w.vorrat > 99 {
            return Err(String::from("MASSE, MAGAZIN, V0, KADENZ, NACHLADEN, VORRAT, STREUUNG, VISIERE oder HALTEN unmöglich"));
        }
        Ok(w)
    }

    /// all of them
    pub fn alle() -> Result<Vec<Handwaffe>, String> {
        DATEIEN.iter().map(|&(datei, text)| Handwaffe::aus(datei, text).map_err(|e| format!("waffen/{datei}_masse.jfs: {e}"))).collect()
    }

    /// the joint of this name
    pub fn gelenk(&self, name: &str) -> Option<&Gelenk> {
        self.gelenke.iter().find(|g| g.name == name)
    }
}

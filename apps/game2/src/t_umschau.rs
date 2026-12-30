// t_umschau -- the region from any number of places in one run, a list of them in a file: game2 --landstrich-bilder DIR --landstrich SEED --umschau FILE
//
// A line each, `#` begins a remark:
//   NAME x z h u v w [fov]     the eye h over the firm ground (or the water) at x, z, looking at u, v, w over the ground there; `=h`: that high over zero
//   !stufe PLACE HITS          the battle for a town as it stands after so many hits (feuerauftrag::vorkampf)
//   !innen NAME PLACE HOUSE N  a building from inside: its front, its doors, its stairs, up to N rooms of different kinds with a look out of a window
//   !figur x z                 the player's figure stands there
//   !warte TICKS               the game goes on for so long (rubble that is still to be laid, rooms still to be made)

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game2_core::flugplatz::Land;
use game2_core::land_boden::fest;
use game2_core::spiel::Eingabe;
use game2_core::zerstoerung::werk::hausgrund;
use landstrich::aufbau::{aufbau, Raumart};
use physics::{CharacterState, Vec3};

use crate::bilder::{aufloesung, Studio};
use crate::out;
use crate::t_jet_bilder::{zeit, Foto};

const NICHTS: Eingabe = crate::t_jet::NICHTS;

pub fn lauf(dir: &str) -> Result<u32, String> {
    let nur: Option<Vec<String>> = crate::arg("--nur").map(|n| n.split(',').map(String::from).collect());
    let datei = crate::arg("--umschau").ok_or("--umschau DATEI")?;
    let text = plat::read_file(&datei).ok_or("die Liste ist nicht zu lesen")?;
    let text = String::from_utf8_lossy(&text).into_owned();
    let (w, h) = aufloesung();
    let t0 = plat::time_us();
    let mut st = Studio::munster(w, h)?;
    st.sz.bild.wetter = crate::luft::wetter_arg();
    let land = st.s.karte.as_ref().and_then(|k| k.gelaende.land).ok_or("--landstrich fehlt")?;
    out(&format!("  bereit nach {:.1} s\n", (plat::time_us() - t0) as f64 / 1e6));
    let mut f = Foto { dir, nur: nur.as_deref(), w, h, fehler: 0 };
    for zeile in text.lines() {
        let zeile = zeile.split('#').next().unwrap_or("").trim();
        let t: Vec<&str> = zeile.split_whitespace().collect();
        let z = |i: usize| t.get(i).and_then(|v| v.parse::<f64>().ok());
        match t[..] {
            [] => {}
            ["!stufe", ..] => {
                let (Some(ort), Some(zahl)) = (z(1), z(2)) else { continue };
                let t0 = plat::time_us();
                let v = crate::app::mit_werk(&|_, _| {}, |w| game2_core::feuerauftrag::vorkampf(land, w, ort as usize, zahl as u32));
                let n = st.s.umkaempft(v);
                for _ in 0..40 {
                    st.s.tick(&NICHTS);
                }
                out(&format!("  {zahl} Einschläge in {}: {n} Häuser getroffen, {:.1} s\n", land.0.orte[ort as usize].name, (plat::time_us() - t0) as f64 / 1e6));
            }
            ["!figur", ..] => if let (Some(x), Some(z)) = (z(1), z(2)) { hin(&mut st, land, x, z); },
            ["!warte", ..] => for _ in 0..z(1).unwrap_or(60.0) as u32 {
                st.s.tick(&NICHTS);
            },
            ["!innen", name, ..] => {
                let (Some(ort), Some(haus), Some(n)) = (z(2), z(3), z(4)) else { continue };
                innen(&mut st, &mut f, land, name, (ort as u16, haus as u32), n as usize)?;
            }
            [name, x, _, h, u, _, w, ..] => {
                let hoch = |x: &str, z: f64, h: &str| -> Option<Vec3> {
                    let x: f64 = x.parse().ok()?;
                    let y = match h.strip_prefix('=') { Some(y) => y.parse().ok()?, None => boden(land, x, z) + h.parse::<f64>().ok()? };
                    Some(Vec3::new(x, y, z))
                };
                let (Some(z1), Some(z2)) = (z(2), z(5)) else { continue };
                let (Some(a), Some(b)) = (hoch(x, z1, h), hoch(u, z2, w)) else { out(&format!("  {name}: nicht zu lesen\n")); continue };
                bild(&mut st, &mut f, name, a, b, z(7).unwrap_or(60.0))?;
            }
            _ => out(&format!("  nicht zu lesen: {zeile}\n")),
        }
    }
    Ok(f.fehler)
}

/// what the card holds: the meshes' stores (in use, room, gaps), the device's memory
fn speicher(st: &Studio) -> String {
    st.sz.renderer().map_or_else(String::new, |r| {
        let d = r.device();
        format!("Netzbecken {:?}, das Gerät {} MB, davon {} für die CPU, die Karte {:?}", r.pool_use(), d.memory_reserved() / 1_000_000, d.memory_reserved_host() / 1_000_000, d.memory_budget().map(|b| (b.usage / 1_000_000, b.budget / 1_000_000)))
    })
}

fn boden(land: Land, x: f64, z: f64) -> f64 {
    let b = fest(land, x, z);
    land.0.wasser.spiegel(x as f32, z as f32).map_or(b, |s| b.max(s as f64))
}

fn hin(st: &mut Studio, land: Land, x: f64, z: f64) {
    st.s.figur = CharacterState::new(Vec3::new(x, boden(land, x, z) + 0.05, z));
    st.s.kamera_setzen();
    for _ in 0..30 {
        st.s.tick(&NICHTS);
    }
}

/// once everything about it is there
fn bild(st: &mut Studio, f: &mut Foto, name: &str, a: Vec3, b: Vec3, fov: f64) -> Result<(), String> {
    if !f.will(name) {
        return Ok(());
    }
    let mut still = 0;
    for _ in 0..600 {
        st.bild(zeit());
        st.sz.bild.im_panzer = false;
        st.sz.bild.ansicht = crate::bilder::ansicht(a, b);
        st.sz.bild.fov = fov * core::f64::consts::PI / 180.0;
        if let Err(e) = st.zeichnen() {
            out(&format!("  {name}: {e}; {}\n", speicher(st)));
            return Err(e);
        }
        still = if st.sz.land_wartet() == 0 { still + 1 } else { 0 };
        if still > 3 {
            break;
        }
    }
    if crate::flag("--speicher") {
        out(&format!("  {name}: {}\n    {}\n", speicher(st), st.sz.land_stand()));
    }
    f.von(st, name, a, b, fov)
}

fn innen(st: &mut Studio, f: &mut Foto, land: Land, name: &str, nr: (u16, u32), zahl: usize) -> Result<(), String> {
    let Some(o) = land.0.orte.get(nr.0 as usize) else { return Ok(()) };
    let Some(h) = o.bestand.haeuser.get(nr.1 as usize) else { return Ok(()) };
    let null = Vec3::new(o.x as f64, hausgrund(land, nr)[1], o.z as f64);
    let hinaus = |p: [f32; 3]| null + Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
    let a = aufbau(&o.bestand, nr.1 as usize);
    // ---- its front, from the ground and from over it
    let t = o.bestand.teile(h).iter().max_by(|a, b| (a.breit * a.first()).total_cmp(&(b.breit * b.first()))).ok_or("kein Trakt")?;
    let weit = 0.7 * t.breit.max(t.first()) + 6.0;
    let q = (t.hin.0 - 0.4 * t.hin.1, t.hin.1 + 0.4 * t.hin.0);
    let e = ((o.x + t.x + q.0 * (0.5 * t.tief + weit)) as f64, (o.z + t.z + q.1 * (0.5 * t.tief + weit)) as f64);
    let mitte = hinaus([t.x, 0.4 * t.first(), t.z]);
    bild(st, f, &format!("{name}_a_vorn"), Vec3::new(e.0, boden(land, e.0, e.1) + 1.75, e.1), mitte, 66.0)?;
    // ---- somebody before its door: its rooms are there now
    let tuer = a.tueren.iter().find(|t| !t.tor).or(a.tueren.first());
    let vor = tuer.map(|t| { let b = &a.tafeln[t.tafel as usize]; let x = a.linien_x(b); let m = b.ort(0.5 * (x[t.i.0 as usize] + x[t.i.1 as usize - 1]), 0.0, 0.0); let n = b.aussen(); (m, n) });
    let steht = vor.map_or([e.0 - null.x, e.1 - null.z], |(m, n)| [(m[0] + 2.6 * n[0]) as f64, (m[2] + 2.6 * n[2]) as f64]);
    hin(st, land, null.x + steht[0], null.z + steht[1]);
    // (a large one gets its rooms a few walls a tick)
    let da = |st: &Studio| st.s.karte.as_ref().and_then(|k| k.land_boden.as_ref()).is_some_and(|b| b.betretene().iter().any(|q| q.0 == nr));
    let mut takte = 30;
    while !da(st) && takte < 1200 {
        st.s.tick(&NICHTS);
        takte += 1;
    }
    out(&format!("  {name}: Räume {} nach {takte} Takten\n", if da(st) { "da" } else { "fehlen" }));
    if let Some((m, n)) = vor {
        let quer = [-n[2], n[0]];
        bild(st, f, &format!("{name}_b_tuer"), hinaus([m[0] + 4.5 * n[0] + 2.0 * quer[0], m[1] + 1.7, m[2] + 4.5 * n[2] + 2.0 * quer[1]]), hinaus([m[0], m[1] + 1.1, m[2]]), 66.0)?;
    }
    for (i, t) in a.treppen.iter().take(1).enumerate() {
        let (l, b) = (t.lang, t.breit);
        let auge = [t.fuss[0] - 1.6 * t.hin.0 - 0.3 * b * t.hin.1, t.fuss[1] + 1.7, t.fuss[2] - 1.6 * t.hin.1 + 0.3 * b * t.hin.0];
        bild(st, f, &format!("{name}_c_treppe{i}"), hinaus(auge), hinaus([t.fuss[0] + 0.7 * l * t.hin.0, t.fuss[1] + 0.6 * t.hoch, t.fuss[2] + 0.7 * l * t.hin.1]), 74.0)?;
    }
    // ---- rooms: of every kind the largest, then others; from a corner across, and one look out of a window
    let mut je: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for (i, r) in a.raeume.iter().enumerate() {
        je.entry(r.art as u8).or_default().push(i);
    }
    let gross = |i: usize| { let r = &a.raeume[i]; (r.bis.0 - r.von.0) * (r.bis.1 - r.von.1) };
    for v in je.values_mut() {
        v.sort_by(|a, b| gross(*b).total_cmp(&gross(*a)));
    }
    let mut wahl = Vec::new();
    for n in 0..6 {
        wahl.extend(je.values().filter_map(|v| v.get(n).copied()));
    }
    let mut ausblick = 0;
    for (k, &i) in wahl.iter().take(zahl).enumerate() {
        let r = &a.raeume[i];
        let t = &o.bestand.teile(h)[r.trakt as usize];
        let ort = |u: f32, v: f32| (t.x - t.hin.1 * u + t.hin.0 * v, t.z + t.hin.0 * u + t.hin.1 * v);
        let kopf = r.unten + (0.72 * (r.oben - r.unten)).min(1.9);
        let ecken = [(r.von.0, r.von.1), (r.bis.0, r.bis.1), (r.von.0, r.bis.1), (r.bis.0, r.von.1)];
        let (ein, m) = (ecken[k % 4], (0.5 * (r.von.0 + r.bis.0), 0.5 * (r.von.1 + r.bis.1)));
        let rein = |a: f32, m: f32| if a < m { a + 0.45 } else { a - 0.45 };
        let (p, z) = (ort(rein(ein.0, m.0), rein(ein.1, m.1)), ort(2.0 * m.0 - ein.0, 2.0 * m.1 - ein.1));
        out(&format!("  {name}_d{k}: {:?} im Geschoss {}, {:.1} x {:.1} m, {:.1} hoch\n", r.art, r.geschoss, r.bis.0 - r.von.0, r.bis.1 - r.von.1, r.oben - r.unten));
        bild(st, f, &format!("{name}_d{k}_{:?}", r.art).to_lowercase(), hinaus([p.0, kopf, p.1]), hinaus([z.0, r.unten + 0.7, z.1]), 78.0)?;
        // (the first place of a room is at its windows)
        if ausblick < 2 && !matches!(r.art, Raumart::Flur | Raumart::Treppenhaus | Raumart::Dachboden) && let Some((s, d)) = r.plaetze.first() {
            ausblick += 1;
            let l = landstrich::math::sqrt(d.0 * d.0 + d.1 * d.1).max(1e-3);
            bild(st, f, &format!("{name}_e{k}_fenster"), hinaus([s[0] - 0.8 * d.0 / l, s[1] + 1.65, s[2] - 0.8 * d.1 / l]), hinaus([s[0] + 8.0 * d.0 / l, s[1] + 1.2, s[2] + 8.0 * d.1 / l]), 70.0)?;
        }
    }
    Ok(())
}

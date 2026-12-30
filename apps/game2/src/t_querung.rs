// t_querung -- what crosses what in the region (game2 --test landstrich --teil querung [--boden-samen N]): is there water under every bridge and room
// for a boat, a man, a lorry, a train; do rails lie on streets, squares, in yards; how squarely do roads cross them.  And a Leopard over some bridges.
//
// The numbers come from landstrich::querungen; what is allowed here is what eight lands have (1929, 1912, 4, 9, 13, 21, 22, 23), with a little room.

use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use game2_core::arten::Art;
use game2_core::flugplatz::Land;
use game2_core::munster::Gelaende;
use landstrich::querungen as q;
use landstrich::typen::Klasse;

use crate::Ctx;

pub fn run(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    zaehlen(c, land);
    fahren(c, g, land)
}

fn zaehlen(c: &mut Ctx, land: Land) {
    let l = land.0;
    let wo = |v: &[(f32, f32)]| v.iter().take(4).map(|p| format!("{:.0},{:.0}", p.0, p.1)).collect::<Vec<_>>().join("; ");
    let hoechstens = |c: &mut Ctx, name: &str, alle: usize, v: Vec<(f32, f32)>, n: usize| {
        c.note(&format!("{name}: {} von {alle}{}{}", v.len(), if v.is_empty() { "" } else { ", bei " }, wo(&v)));
        c.check(alle > 0 && v.len() <= n, || format!("{name}: {} von {alle}, höchstens {n}: {}", v.len(), wo(&v)));
    };
    crate::app::mit_werk(&|_, _| {}, |werk| {
        // ---- bridges over water (a brook up to three metres wide may go through a pipe)
        let b: Vec<q::Bruecke> = q::bruecken(l, werk).into_iter().filter(|b| b.halb > landstrich::bruecken::ROHR).collect();
        let ort = |f: &dyn Fn(&q::Bruecke) -> bool| b.iter().filter(|b| f(b)).map(|b| b.ort).collect::<Vec<_>>();
        hoechstens(c, "Brücken mit Boden im Wasser", b.len(), ort(&|b| b.boden > 0.35), 6);
        hoechstens(c, "Brücken über Schiffbarem unter 4,4 m", b.len(), ort(&|b| b.schiffbar && b.licht[0] < q::LICHT_BOOT - 0.1), 6);
        // (a yard's tracks lie as low as its ground: a thin slab, a brook in a low opening)
        let hof = |b: &q::Bruecke| b.klasse == Klasse::Bahn && !b.oertlich && l.netz.bruecken[b.nr as usize].halb == landstrich::bruecken::HOFGLEISBRUECKE;
        hoechstens(c, "Brücken über anderem Wasser unter 1,8 m", b.len(), ort(&|b| !b.schiffbar && !hof(b) && b.licht[0] < q::LICHT_WASSER - 0.2), 12);
        hoechstens(c, "Brücken der Hofgleise unter 0,8 m", b.len(), ort(&|b| hof(b) && b.licht[0] < 0.8), 2);
        let boote: Vec<(f32, (f32, f32))> = l.netz.bruecken.iter().chain(&l.wege.bruecken).filter_map(|b| q::durchfahrt(l, b).map(|w| (w, b.an(0.5 * b.lang()).0))).collect();
        hoechstens(c, "Brücken, unter denen ein Boot von 3,5 x 3,5 m nicht durchkommt", boote.len(), boote.iter().filter(|b| b.0 < 3.4).map(|b| b.1).collect(), 4);
        let furten = q::furten(l, werk);
        hoechstens(c, "Straßen im Wasser ohne Brücke", l.wege.kanten.len(), furten.iter().filter(|f| f.2 && f.1 > landstrich::bruecken::ROHR).map(|f| f.0).collect(), 4);
        // ---- over streets and rails
        let d = q::darunter(l, werk);
        let zahl = |bahn: bool| d.iter().filter(|x| x.bahn == bahn).count();
        let eng = |bahn: bool, soll: f32| d.iter().filter(|x| x.bahn == bahn && x.licht < soll - 0.05).map(|x| x.ort).collect::<Vec<_>>();
        hoechstens(c, "Brücken über Straßen unter 4,7 m", zahl(false), eng(false, q::LICHT_STRASSE), 1);
        hoechstens(c, "Brücken über Gleisen unter 6 m", zahl(true), eng(true, q::LICHT_BAHN), 1);
        // ---- the ways up to them
        let a = q::auffahrten(l, werk);
        hoechstens(c, "Brücken, vor denen die Straße eine Stufe hat", a.len(), a.iter().filter(|x| x.stufe > 0.08).map(|x| x.ort).collect(), 2);
        hoechstens(c, "Brücken, neben deren Enden ein Stück Straße fehlt", a.len(), a.iter().filter(|x| x.loch > 3.0).map(|x| x.ort).collect(), 1);
        hoechstens(c, "Brücken in Orten, zu denen es steiler als 9 % hinaufgeht", a.len(), a.iter().filter(|x| x.oertlich && x.steil > 0.09).map(|x| x.ort).collect(), 24);
        hoechstens(c, "Kreuzungen, an denen zwei Straßen aufeinander liegen", l.wege.knoten.len(), q::gabeln(l), 8);
        // (a road beside a brook, not over it all along its valley)
        let laengs = |b: &q::Bruecke| !b.oertlich && !matches!(b.klasse, Klasse::Bahn | Klasse::Autobahn) && b.halb < 8.0 && b.lang > 12.0 * b.halb + 30.0;
        hoechstens(c, "Straßenbrücken, die längs im Bach stehen", b.len(), ort(&laengs), 30);
        let k = q::enge_boegen(l, 20.0);
        hoechstens(c, "Kurven unter 20 m Halbmesser auf Brücken", l.netz.bruecken.len(), k.iter().filter(|k| k.2).map(|k| k.0).collect(), 3);
        hoechstens(c, "Kurven unter 20 m Halbmesser an Haupt- und Nebenstraßen", l.netz.strassen.len(), k.iter().filter(|k| !k.2).map(|k| k.0).collect(), 40);
        // ---- how a lorry of ten metres gets round their bends (wege::schlepp)
        let k = landstrich::wege::schlepp::boegen(l, 0.3, werk);
        let ort = |f: &dyn Fn(&landstrich::wege::schlepp::Bogen) -> bool| k.iter().filter(|b| f(b)).map(|b| b.ort).collect::<Vec<_>>();
        use landstrich::wege::schlepp::Bei;
        hoechstens(c, "Kurven in Orten, viel enger als ihre Straße verlangt", l.wege.kanten.len(), ort(&|b| b.oertlich && b.r < 0.6 * b.soll), 45);
        hoechstens(c, "Kurven im Land, viel enger als ihre Straße verlangt", l.wege.kanten.len(), ort(&|b| !b.oertlich && b.r < 0.6 * b.soll), 30);
        hoechstens(c, "enge Kurven gleich hinter Brücken und vor Schienen", l.wege.kanten.len(), ort(&|b| b.bei != Bei::Nichts && b.r < 0.6 * b.soll), 12);
        hoechstens(c, "Kurven, in denen ein Lastwagen von 10 m über 1 m neben die Bahn gerät", l.wege.kanten.len(), ort(&|b| b.neben > 1.0), 150);
        // ---- no town is a circle
        let staedte: Vec<(f32, (f32, f32))> = l.orte.iter().filter(|o| matches!(o.art, landstrich::orte::OrtArt::Stadt | landstrich::orte::OrtArt::Grossstadt)).map(|o| (landstrich::siedlung::pruefen::rand_streuung(o), (o.x, o.z))).collect();
        let mut v: Vec<f32> = staedte.iter().map(|s| s.0).collect();
        v.sort_unstable_by(f32::total_cmp);
        c.note(&format!("Streuung des Stadtrandes um einen Kreis: {:.2} bis {:.2}, Mitte {:.2}", v[0], v[v.len() - 1], v[v.len() / 2]));
        c.check(v[v.len() / 2] > 0.25, || format!("die Städte sind fast Kreise: ihr Rand streut in der Mitte nur um {:.2}", v[v.len() / 2]));
        hoechstens(c, "Städte, deren Rand fast ein Kreis ist", staedte.len(), staedte.iter().filter(|s| s.0 < 0.09).map(|s| s.1).collect(), 2);
        // ---- rails
        let f = q::gleisfehler(l, werk);
        let m = |w: q::Worauf| f.iter().filter(|x| x.was == w).map(|x| x.lang).sum::<f32>();
        use q::Worauf as W;
        c.note(&format!("Gleise auf Straßen {:.0} m, Plätzen {:.0}, Höfen {:.0}, Gärten {:.0}, in Häusern {:.0}, Zäune darüber {:.0}", m(W::Strasse), m(W::Platz), m(W::Hof), m(W::Garten), m(W::Haus), m(W::Zaun)));
        for (w, n) in [(W::Strasse, 200.0), (W::Platz, 10.0), (W::Hof, 10.0), (W::Garten, 25.0), (W::Haus, 60.0), (W::Zaun, 10.0)] {
            c.check(m(w) <= n, || format!("{:.0} m Gleis auf {w:?}, höchstens {n:.0}: {}", m(w), wo(&f.iter().filter(|x| x.was == w).map(|x| x.ort).collect::<Vec<_>>())));
        }
        let u = q::uebergaenge(l, werk);
        let ort = |f: &dyn Fn(&q::Uebergang) -> bool| u.iter().filter(|b| f(b)).map(|b| b.ort).collect::<Vec<_>>();
        hoechstens(c, "Bahnübergänge unter 45 Grad", u.len(), ort(&|u| u.winkel < 45.0), 6);
        hoechstens(c, "Bahnübergänge an einer Kreuzung", u.len(), ort(&|u| u.kreuzung < 6.0), 10);
        hoechstens(c, "Bahnübergänge in einer Kurve", u.len(), ort(&|u| u.knick > 12.0), 26);
        // (slabs climb with the rails: no ground through them, no wheel beside them)
        let p = q::platten(l, werk);
        hoechstens(c, "Bahnübergänge, durch deren Platten der Boden kommt", p.len(), p.iter().filter(|p| p.1 > 0.01).map(|p| p.0).collect(), 0);
        hoechstens(c, "Bahnübergänge, deren Fahrbahn neben den Schienen über 10 cm höher oder tiefer liegt", p.len(), p.iter().filter(|p| p.2 > 0.10).map(|p| p.0).collect(), 8);
        let z = q::zaeune_im_wasser(l, werk);
        hoechstens(c, "Gartenzäune im Wasser", l.orte.len(), z.iter().map(|z| z.0).collect(), 0);
    });
}

/// a Leopard over bridges of streets and roads, some from each kind: it gets to the other side
fn fahren(c: &mut Ctx, g: &Arc<Gelaende>, land: Land) -> Result<(), String> {
    let l = land.0;
    let vor = 48.0f32;
    let mut wahl: Vec<(usize, [f32; 2], bool)> = Vec::new();
    for (n, k) in l.wege.kanten.iter().enumerate().filter(|(_, k)| k.strasse() && !k.gesperrt && k.unter.is_empty() && k.breit() > 2.6 && !matches!(k.klasse, Some(Klasse::Autobahn | Klasse::Waldweg | Klasse::Feldweg))) {
        for h in &k.hoch {
            let lang = k.lang();
            if h[0] - vor < k.ab[0] + 1.0 || h[1] + vor > lang - k.ab[1] - 1.0 {
                continue;
            }
            let p = k.ort(0.5 * (h[0] + h[1]), 0.0);
            let p = (p.0 + k.um.0, p.1 + k.um.1);
            // (one that was blown up, one that bears no tank)
            let traegt = l.netz.bruecken.iter().chain(&l.wege.bruecken).filter(|b| { let (m, _, _) = b.an(0.5 * b.lang()); (m.0 - p.0).abs() + (m.1 - p.1).abs() < b.lang() }).all(|b| b.luecke.is_none() && b.traegt > 58.0);
            // (he is set down on firm ground: not where another bridge goes)
            let von = { let q = k.ort(h[0] - vor, 0.0); [(q.0 + k.um.0) as f64, (q.1 + k.um.1) as f64] };
            let frei = l.netz.bruecken.iter().chain(&l.wege.bruecken).all(|b| b.linie.iter().all(|q| (q.0 .0 as f64 - von[0]).abs() > 14.0 || (q.0 .1 as f64 - von[1]).abs() > 14.0));
            if traegt && frei && l.wasser.nass(p.0, p.1, 0.0) {
                wahl.push((n, *h, k.ort != landstrich::wege::KEINER));
            }
        }
    }
    let mut zeile = String::new();
    for ort in [true, false] {
        let v: Vec<_> = wahl.iter().filter(|w| w.2 == ort).collect();
        for &&(n, h, _) in v.iter().step_by((v.len() / 5).max(1)).take(5) {
            let k = &l.wege.kanten[n];
            let (a, e) = (h[0] - vor, h[1] + vor);
            let zahl = ((e - a) / 4.0) as usize + 1;
            // (on the right, as one drives; in a narrow lane in its middle: he is 3.8 m wide)
            let rechts = (0.35 * k.profil.halb).min(1.6).min(k.profil.halb - 2.4).max(0.0);
            let weg: Vec<[f64; 2]> = (0..=zahl).map(|i| { let p = k.ort(a + (e - a) * i as f32 / zahl as f32, rechts); [(p.0 + k.um.0) as f64, (p.1 + k.um.1) as f64] }).collect();
            let gier = crate::t_land_boden::gier(physics::Vec3::new(weg[0][0], 0.0, weg[0][1]), weg[2]);
            let mut s = crate::t_land_boden::spiel(g, &[(Art::Leopard, weg[0][0], weg[0][1], gier)])?;
            let ziel = weg[weg.len() - 1];
            let f = crate::t_land_boden::fahren(&mut s, g, land, Some(&weg), ziel, 10.0);
            zeile += &format!(" {:.0},{:.0} ({:.0} m){}", weg[zahl / 2][0], weg[zahl / 2][1], h[1] - h[0], if f.da { "" } else { " NICHT" });
            c.check(f.da && f.kippt < 22.0, || format!("der Leopard kommt nicht über die Brücke bei {:.0}, {:.0}: steht bei {:.0?}, {:.0} Grad schief", weg[zahl / 2][0], weg[zahl / 2][1], f.ende, f.kippt));
        }
    }
    c.note(&format!("ein Leopard über Brücken (aus {}):{zeile}", wahl.len()));
    Ok(())
}

// panzer_summe -- (part of panzer.rs) a checksum over a vehicle, and over a whole fight: two runs that agree in it in every tick went the same way
// (game2 --schritt --summe, the group `schritt`)
//
//   kurz   in every tick: where it is and how fast, its turret, its gun, what is broken, what it has fired, what its driver has asked for
//   ganz   now and then: everything it remembers (its parts by their Debug form, so that nothing small is left out)

use core::fmt::Write;

use physics::{Simulation, Vec3};

use super::Panzer;
use crate::ablauf::Summe;
use crate::gefecht::Gefecht;

/// a text that goes into the sum as it is written
struct Hinein<'a>(&'a mut Summe);

impl Write for Hinein<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.0.s(s);
        Ok(())
    }
}

fn koerper(s: &mut Summe, sim: &Simulation, k: physics::BodyId) {
    let Some(z) = sim.state(k) else { return s.u(0) };
    s.v(z.iso.pos);
    [z.iso.rot.x, z.iso.rot.y, z.iso.rot.z, z.iso.rot.w].into_iter().for_each(|x| s.f(x));
    s.v(z.linear_velocity);
    s.v(z.angular_velocity);
}

impl Panzer {
    /// what a run can go apart in first
    pub fn summe_kurz(&self, sim: &Simulation, s: &mut Summe) {
        koerper(s, sim, self.koerper);
        let e = self.schaden.ende;
        for x in [self.turm, self.rohr, self.fahrt, self.wende, self.lenk, self.seit, self.luke, self.nebel_laedt, self.schaden.struktur, self.schaden.brennt, self.schaden.kette[0], self.schaden.kette[1], e.map_or(-1.0, |e| e.seit)] {
            s.f(x);
        }
        for k in &self.ketten {
            (s.f(k.tempo), s.f(k.weg));
            k.rollen.iter().take(self.bau.n()).for_each(|r| s.f(r.hub));
        }
        self.schaden.teile.iter().for_each(|t| s.f(*t));
        s.u(u64::from(self.schaden.reifen) | u64::from(self.geschossen) << 16);
        s.u(self.schuss.map_or(0, |x| u64::from(x.nr)) | u64::from(self.nebel) << 32 | u64::from(self.offen) << 40 | u64::from(self.leuchtet) << 41 | (self.wahl as u64) << 48);
        s.v(self.schuss.map_or(Vec3::ZERO, |x| x.muendung));
        for w in &self.waffen {
            s.u(u64::from(w.drin) | u64::from(w.vorrat) << 32);
            s.f(w.laedt);
        }
        if let Some(k) = e.and_then(|e| e.turm_ab) {
            koerper(s, sim, k);
        }
    }

    /// everything it remembers but what kind it is
    pub fn summe_ganz(&self, sim: &Simulation, s: &mut Summe) {
        self.summe_kurz(sim, s);
        let mut w = Hinein(s);
        let _ = write!(w, "{:?}", (self.platz, self.stufe, self.zoom, self.kopf, self.bug, &self.waffen, self.wahl, self.mg, self.kugeln, self.gesehen, self.geschossen, self.nr));
        let _ = write!(w, "{:?}", (self.seite, self.geburt, &self.schaden, self.kzf, self.halten, self.abschuss, self.fang_uhr, self.fang, self.leitpunkt, self.feuerleit, self.abschuss_v, self.nebel));
        let _ = write!(w, "{:?}", (self.wirft, &self.laute, self.sagt, &self.mast, &self.flug, self.auge, &self.ketten, self.lenk_gegen, self.griff_boden, self.unten, self.ruht, self.handbremse));
        let _ = write!(w, "{:?}", (self.schritt, self.lenkt_bis, self.steigt, self.fussbremse, self.schraeg, &self.gelenke, self.offen, self.offen_da, self.klappe, self.panne, self.panne_da, self.trage_wartet));
        let _ = write!(w, "{:?}", (self.fracht, self.zuladung, self.beladen, self.hoch_beladen, &self.deck, self.belegt, self.leer, self.grenze, self.arbeitet, self.traegt_nicht, self.gehoben, self.griff));
        let _ = write!(w, "{:?}", (self.geschleppt, self.kuppelt, self.bruecke_weg, self.legen, self.erde, &self.raeumt, self.kran.as_ref().map(|k| k.ohne_adresse()), self.am_haken, &self.hubarm, self.am_hubarm, self.mitbremse, self.vorn_weg));
        let _ = write!(w, "{:?}", (self.hublast, self.grub, &self.zug, self.last, &self.tief, self.unterlage, self.steht_an, self.auflast, self.gleitet, self.leuchtet, self.turm_tempo, self.rohr_tempo));
        let _ = write!(w, "{:?}", (self.schuss, self.antenne, self.antenne_tempo, self.fuss, self.drehzahl, self.gas, self.ruhig, self.ort, &self.wasser, &self.ponton, self.unter, &self.schwimmen));
        let _ = write!(w, "{:?}", &self.drueckt);
    }
}

impl Panzer {
    /// (for measurements) for how many ticks it has not moved; how many bodies its wheels look at, how often they had to look them up
    pub fn rast(&self) -> (u32, usize, u32) {
        (self.ruhig, self.nahe.len(), self.nahe.looks())
    }
}

impl Gefecht {
    /// a fight in this tick: its vehicles, its shells, what happened last; `ganz`: with all the crews and vehicles remember, the smoke and every
    /// body of the world
    pub fn summe(&self, sim: &Simulation, s: &mut Summe, ganz: bool) {
        for p in &self.panzer {
            if ganz { p.summe_ganz(sim, s) } else { p.summe_kurz(sim, s) }
        }
        for g in &self.geschosse {
            s.u(u64::from(g.nr) | (g.von as u64) << 32);
            (s.v(g.ort), s.v(g.v), s.f(g.durchschlag));
        }
        if let Some(v) = self.vorfaelle.last() {
            (s.u(u64::from(v.nr)), s.v(v.ort));
        }
        if ganz {
            let mut w = Hinein(s);
            let _ = write!(w, "{:?}{:?}{:?}{:?}{:?}{:?}", self.ki, self.nebel, self.nebelbild, self.wirbel, self.vorfaelle, self.ansage);
            for (id, b) in sim.world().bodies() {
                s.u(u64::from(id.index()) | u64::from(id.generation()) << 32);
                s.v(b.iso.pos);
                [b.iso.rot.x, b.iso.rot.y, b.iso.rot.z, b.iso.rot.w].into_iter().for_each(|x| s.f(x));
            }
        }
    }
}

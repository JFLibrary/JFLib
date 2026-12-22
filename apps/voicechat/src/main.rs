// voicechat -- a voice chat room in a window: the smallest whole app around lib/voice (docs/VOICECHAT.md)
//
//   python build_rs.py run voicechat
//   python build_rs.py test voicechat           tests/*.uis: the window headless, two people in one room
//
// One opens the room (this program is its server then), the others join it at its address.  Hold V to talk, or
// let voice activation or an open microphone do it.  room.rs has the connection, the microphone and the loudspeakers
// on a thread of their own; here is the window only: it looks at the room 20 times a second.  In scripts no
// loudspeaker is opened.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

extern crate alloc;

mod room;
mod tests;

use alloc::format;
use alloc::string::String;

use plat::audio::{AudioError, CaptureState};
use plat::net::SocketAddr;
use room::{BadDoor, Door, Inner, Room};
use ui::i18n::{Catalog, t, tf};
use ui::*;
use voice::{Status, Talk};

const ID_NAME: u32 = 100;
const ID_ADDR: u32 = 101;
const ID_HOST: u32 = 102;
const ID_JOIN: u32 = 103;
const ID_LEAVE: u32 = 104;
const ID_MODE: u32 = 110; // .. + 2
const ID_SILENT: u32 = 106;
const ID_LEVEL: u32 = 107;
const ID_PEOPLE: u32 = 108;
const ID_INVITATION: u32 = 109;
/// .. + 4 for each person: the level, the volume, the mute
const ID_PERSON: u32 = 1000;

const TIMER: u32 = 1;
const RG_VOLUME: Range = Range::new(0, 200, 5, 0);
const MODES: [Talk; 3] = [Talk::Push, Talk::Voice, Talk::Open];

const DESC: AppDesc = AppDesc {
    title: "Sprachchat", // i18n
    flags: AF_RESIZABLE,
    w: 560,
    h: 560,
    min_w: 400,
    min_h: 360,
    ..AppDesc::NONE
};

struct VoiceChat {
    name: String,
    addr: String,
    room: Option<Room>,
    note: String,
    /// (the host's) what the others need to join
    invitation: Option<String>,
    mode: i32,
    silent: i32,
}

impl Default for VoiceChat {
    fn default() -> Self {
        VoiceChat { name: String::from("Alice"), addr: String::from("127.0.0.1:7337"), room: None, note: String::new(), invitation: None, mode: 0, silent: 0 }
    }
}

impl VoiceChat {
    fn open(&mut self, ui: &mut Ui, host: bool) {
        let door = if host { SocketAddr::parse(&self.addr).map(Door::Host).ok_or(BadDoor::Address) } else { Door::parse(&self.addr) };
        let door = match door {
            Ok(door) => door,
            Err(BadDoor::Address) => {
                self.note = String::from(t("Keine Adresse: so sieht eine aus: 192.168.1.20:7337"));
                return;
            }
            Err(BadDoor::Key) => {
                self.note = String::from(t("Kein Schlüssel: hinter # stehen 64 Zeichen von 0 bis 9 und a bis f"));
                return;
            }
        };
        match Room::open(door, &self.name, ui.headless()) {
            Ok(room) => {
                self.invitation = room.invitation();
                self.note = match door {
                    Door::Host(_) => room.addr().map_or(String::new(), |a| tf("Raum offen auf {}", &[&format!("{a}")])),
                    Door::Join(_, Some(_)) => String::new(),
                    Door::Join(_, None) => String::from(t("Ohne Schlüssel: Wer an dieser Adresse antwortet, gilt als Gastgeber.")),
                };
                self.room = Some(room);
                ui.timer(TIMER, 50);
            }
            Err(e) => self.note = tf("Nicht möglich: {}", &[&format!("{e}")]),
        }
    }

    /// before the room: a name, an address
    fn door(&mut self, ui: &mut Ui) {
        ui.text(TS_BODY, t("Name"));
        ui.textbox(ID_NAME, None, &mut self.name, 40);
        ui.text(TS_BODY, t("Adresse (0.0.0.0:7337 öffnet den Raum für das ganze Netz)"));
        ui.textbox(ID_ADDR, None, &mut self.addr, 128); // (with a key: 64 digits more)
        ui.box_begin(0, BOX_H | BOX_WRAP, 8);
        if ui.accent_button(ID_HOST, t("Raum eröffnen")) & EV_ACT != 0 {
            self.open(ui, true);
        }
        if ui.button(ID_JOIN, t("Beitreten")) & EV_ACT != 0 {
            self.open(ui, false);
        }
        ui.box_end();
    }

    /// in the room -> false: leave it
    fn inside(&mut self, ui: &mut Ui, room: &mut Inner) -> bool {
        ui.box_begin(0, BOX_V | BOX_CARD | pad(16), 10);
        ui.segmented(ID_MODE, &mut self.mode, &[t("Sprechtaste (V)"), t("Sprachaktivierung"), t("Offenes Mikrofon")]);
        ui.switch(ID_SILENT, t("Mikrofon stumm"), &mut self.silent);
        room.chat.set_mode(MODES[self.mode.clamp(0, 2) as usize]);
        room.chat.mute_self(self.silent != 0);
        room.chat.talk(ui.key_code_down(plat::KC_V));
        // the microphone's level, -60 .. 0 dB
        let db = room.chat.heard().filter(|_| room.chat.wants_microphone()).map_or(-60.0, |h| h.input_db);
        ui.next_size(-1, 8);
        ui.meter(ID_LEVEL, (db + 60.0) as i64, 60, 0);
        ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, &state(room));
        ui.box_end();

        ui.next_size(0, -1);
        ui.scroll_begin(ID_PEOPLE, SC_V);
        for (number, name) in room.people.clone() {
            self.person(ui, room, number, &name);
        }
        ui.scroll_end();
        if let Some(text) = &mut self.invitation {
            ui.text(TS_CAPTION | TX_SECONDARY | TX_WRAP, t("Einladung: Adresse und Schlüssel. Mit 0.0.0.0 gehört die Adresse dieses Rechners davor."));
            ui.textbox(ID_INVITATION, None, text, 128 | TB_READONLY);
        }
        ui.box_begin(0, BOX_H, 0);
        let leave = ui.button(ID_LEAVE, t("Verlassen")) & EV_ACT != 0;
        ui.box_end();
        !leave
    }

    fn person(&mut self, ui: &mut Ui, room: &mut Inner, number: u16, name: &str) {
        let id = ID_PERSON + number as u32 * 4;
        let own = number == room.me;
        let voice = room.chat.speakers().find(|s| s.peer == number);
        let speaks = if own { room.chat.talking().is_some() } else { voice.is_some_and(|v| v.speaking) };
        ui.box_begin(0, BOX_H | BOX_XCENTER | pad(6), 10);
        ui.status_dot(if speaks { BADGE_OK } else { BADGE_NEUTRAL });
        ui.next_size(-1, 0);
        ui.text(if speaks { TS_BODY_STRONG } else { TS_BODY }, &if own { tf("{} (Sie)", &[name]) } else { String::from(name) });
        if !own {
            ui.next_size(60, 8);
            ui.meter(id, (voice.map_or(0.0, |v| v.level) * 100.0) as i64, 100, 0);
            let mut volume = (room.chat.volume(number) * 100.0) as i32;
            ui.next_size(120, 0);
            if ui.slider(id + 1, &mut volume, &RG_VOLUME) & (EV_ACT | EV_COMMIT) != 0 {
                room.chat.set_volume(number, volume as f32 / 100.0);
            }
            let mut mute = room.chat.muted(number) as i32;
            if ui.toggle_button(id + 2, t("Stumm"), &mut mute) & EV_ACT != 0 {
                room.chat.mute(number, mute != 0);
            }
        }
        ui.box_end();
    }
}

/// the connection, the microphone, the loudspeakers in a line
fn state(room: &Inner) -> String {
    let chat = match room.chat.status() {
        None if room.error.is_empty() => t("Verbindet …"),
        Some(Status::Open) => t("Verbunden"),
        Some(Status::Muted) => t("Vom Server stummgeschaltet"),
        _ => t("Nicht verbunden"),
    };
    let mic = match room.mic() {
        None => t("noch nicht gebraucht"),
        Some(Ok(CaptureState::Starting)) => t("startet"),
        Some(Ok(CaptureState::Asking)) => t("wartet auf Ihre Erlaubnis"),
        Some(Ok(CaptureState::Running)) => t("hört zu"),
        Some(Ok(CaptureState::Paused)) => t("aus"),
        Some(Ok(CaptureState::Denied) | Err(AudioError::Denied)) => t("nicht erlaubt"),
        _ => t("keines da"),
    };
    if room.stranger {
        return String::from(t("Abgelehnt: An dieser Adresse antwortet nicht der Gastgeber mit diesem Schlüssel."));
    }
    let line = tf("{} · Mikrofon: {}", &[chat, mic]);
    if room.error.is_empty() { line } else { format!("{line} · {}", room.error) }
}

impl App for VoiceChat {
    fn frame(&mut self, ui: &mut Ui) {
        ui.next_size(0, -1);
        ui.box_begin(0, BOX_V | pad(20), 12);
        ui.heading(1, TS_TITLE, t("Sprachchat"));
        match self.room.take() {
            Some(room) => {
                let stay = self.inside(ui, &mut room.lock());
                if stay {
                    self.room = Some(room);
                } else {
                    self.note.clear();
                    self.invitation = None;
                }
            }
            None => self.door(ui),
        }
        if !self.note.is_empty() {
            ui.text(TS_BODY | TX_WRAP, &self.note);
        }
        ui.box_end();
    }

    fn command(&mut self, ui: &mut Ui, id: u32, arg: u32) -> bool {
        if id != UIC_TIMER || arg != TIMER {
            return false;
        }
        if self.room.is_some() {
            ui.timer(TIMER, 50);
        }
        true
    }
}

ui::main!({
    i18n::set_catalog(Catalog::from_tsv(include_str!("locales/ui.tsv")).with_library_languages());
    match plat::arg_value("--test") {
        Some(_) => tests::run(),
        None => ui::launch(&DESC.translated(), VoiceChat::default(), &style::STYLE),
    }
});

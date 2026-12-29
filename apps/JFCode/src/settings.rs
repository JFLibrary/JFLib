// settings -- what the page Einstellungen shows (base::settings, config://settings.ini), and the session: the folder,
// the open files, the layout (config://session.ini)

use alloc::string::String;

use base::{Key, Schema, Settings};

pub const THEME: Key<usize> = Key::choice("view.theme", 0, &[("system", "Wie das System"), ("light", "Hell"), ("dark", "Dunkel")]).label("Design");
pub const FONT: Key<i64> = Key::int("editor.font", 10, 6, 32).label("Schriftgröße im Editor (Punkt)");
pub const TAB: Key<i64> = Key::int("editor.tab", 0, 0, 8).label("Tabweite").help("0: wie die Datei es macht");
pub const FOLDS: Key<bool> = Key::bool("editor.folds", true).label("Faltung anzeigen");
pub const AUTOSAVE: Key<bool> = Key::bool("files.autosave", false).label("Automatisch speichern").help("Eine Sekunde nach der letzten Änderung");
pub const FORMAT: Key<bool> = Key::bool("files.format", false).label("Beim Speichern formatieren");
pub const TRIM: Key<bool> = Key::bool("files.trim", false).label("Leerzeichen am Zeilenende beim Speichern entfernen");
pub const SESSION: Key<bool> = Key::bool("files.session", true).label("Letzten Ordner beim Start öffnen");
pub const SERVERS: Key<bool> = Key::bool("lang.servers", true).label("Sprachserver verwenden").help("rust-analyzer, clangd und andere, wenn sie installiert sind");
pub const SHELL: Key<String> = Key::text("terminal.shell", "", 400).label("Shell").help("Programm mit Argumenten; leer: die Shell des Systems. Gilt für neue Terminals");

pub static SCHEMA: Schema = Schema::new(1, &[THEME.d, FONT.d, TAB.d, FOLDS.d, AUTOSAVE.d, FORMAT.d, TRIM.d, SESSION.d, SERVERS.d, SHELL.d]).sections(&[
    ("view", "Ansicht"),
    ("editor", "Editor"),
    ("files", "Dateien"),
    ("lang", "Sprachen"),
    ("terminal", "Terminal"),
]);

pub fn open(test: bool) -> Settings {
    // (a run of a test script never touches the user's file)
    Settings::open(if test { "mem://settings.ini" } else { "config://settings.ini" }, &SCHEMA)
}

// commands -- every command with its label, icon and shortcut (VSCode's where the keys are free), the menu bar

use ui::*;

use crate::icons::*;

pub const NEW: u32 = 1;
pub const OPEN: u32 = 2;
pub const OPEN_FOLDER: u32 = 3;
pub const SAVE: u32 = 4;
pub const SAVE_AS: u32 = 5;
pub const SAVE_ALL: u32 = 6;
pub const CLOSE_TAB: u32 = 7;
pub const REOPEN: u32 = 8;
pub const QUIT: u32 = 9;
pub const CLOSE_FOLDER: u32 = 10;
pub const REVERT: u32 = 11;

pub const UNDO: u32 = 20;
pub const REDO: u32 = 21;
pub const FIND: u32 = 22;
pub const REPLACE: u32 = 23;
pub const FIND_FILES: u32 = 24;
pub const REPLACE_FILES: u32 = 25;
pub const COMMENT: u32 = 26;
pub const FORMAT: u32 = 27;
pub const SELECT_ALL: u32 = 28;
pub const LINE_UP: u32 = 29;
pub const LINE_DOWN: u32 = 30;

pub const PALETTE: u32 = 40;
pub const QUICK_OPEN: u32 = 41;
pub const SIDE: u32 = 42;
pub const PANEL: u32 = 43;
pub const V_FILES: u32 = 44;
pub const V_SEARCH: u32 = 45;
pub const V_GIT: u32 = 46;
pub const V_DEBUG: u32 = 47;
pub const V_OUTLINE: u32 = 48;
pub const P_PROBLEMS: u32 = 49;
pub const P_OUTPUT: u32 = 50;
pub const P_CONSOLE: u32 = 51;
pub const P_TERMINAL: u32 = 52;
pub const SPLIT: u32 = 53;
pub const PREVIEW: u32 = 54;
pub const BIGGER: u32 = 55;
pub const SMALLER: u32 = 56;
pub const NORMAL: u32 = 57;
pub const THEME: u32 = 58;
pub const FOLD: u32 = 59;
pub const UNFOLD: u32 = 60;
pub const SETTINGS: u32 = 61;

pub const GOTO_LINE: u32 = 70;
pub const GOTO_SYMBOL: u32 = 71;
pub const DEFINITION: u32 = 72;
pub const BACK: u32 = 73;
pub const FORWARD: u32 = 74;
pub const NEXT_TAB: u32 = 75;
pub const PREV_TAB: u32 = 76;
pub const RENAME: u32 = 77;
pub const LANGUAGE: u32 = 78;
pub const OTHER_GROUP: u32 = 79;

pub const DEBUG: u32 = 90;
pub const RUN: u32 = 91;
pub const STOP: u32 = 92;
pub const RESTART: u32 = 93;
pub const PAUSE: u32 = 94;
pub const OVER: u32 = 95;
pub const INTO: u32 = 96;
pub const OUT: u32 = 97;
pub const BREAKPOINT: u32 = 98;
pub const BP_CONDITION: u32 = 99;
pub const NO_BREAKPOINTS: u32 = 100;
pub const BUILD: u32 = 101;
pub const TASK: u32 = 102;
pub const TASK_STOP: u32 = 103;
pub const NEW_TERMINAL: u32 = 104;
pub const TASK_AGAIN: u32 = 105;
pub const CONFIG: u32 = 106;
pub const RUN_SELECTION: u32 = 107;
pub const X_COLLAPSE: u32 = 108;

pub const WELCOME: u32 = 120;
pub const KEYS: u32 = 121;
pub const ABOUT: u32 = 122;

// the explorer's menu (the chosen row), a tab's
pub const X_NEW_FILE: u32 = 140;
pub const X_NEW_DIR: u32 = 141;
pub const X_RENAME: u32 = 142;
pub const X_DELETE: u32 = 143;
pub const X_COPY_PATH: u32 = 144;
pub const X_COPY_REL: u32 = 145;
pub const X_TERMINAL: u32 = 146;
pub const X_OPEN: u32 = 147;
pub const X_REFRESH: u32 = 148;
pub const X_SEARCH: u32 = 149;
pub const T_CLOSE: u32 = 150;
pub const T_OTHERS: u32 = 151;
pub const T_RIGHT: u32 = 152;
pub const T_ALL: u32 = 153;
pub const T_COPY_PATH: u32 = 154;
pub const T_REVEAL: u32 = 155;

// a terminal's menu
pub const Y_COPY: u32 = 160;
pub const Y_PASTE: u32 = 161;
pub const Y_ALL: u32 = 162;
pub const Y_FIND: u32 = 163;
pub const Y_CLEAR: u32 = 164;
pub const Y_END: u32 = 165;

/// recent folders (Mi::List): RECENT .. + 9
pub const RECENT: u32 = 200;

// commands of the app itself (cmd_run with an argument)
pub const FILE_DONE: u32 = 300;
/// open the row of the explorer (arg: 1 keeps the tree's focus)
pub const OPEN_ROW: u32 = 301;
pub const ANSWER: u32 = 304;
pub const NAME_DONE: u32 = 305;

const C: u32 = MOD_CTRL;
const S: u32 = MOD_SHIFT;
const A: u32 = MOD_ALT;

const fn k(c: u8) -> u32 {
    c as u32
}

pub static CMDS: [Command; 77] = [
    Command::new(NEW, "&Neue Datei", IC_ADD, C, k(b'N'), 0),
    Command::new(OPEN, "Ö&ffnen…", IC_OPEN_FILE, C, k(b'O'), 0),
    Command::new(OPEN_FOLDER, "&Ordner öffnen…", IC_FOLDER_OPEN, C | A, k(b'O'), 0),
    Command::new(CLOSE_FOLDER, "Ordner s&chließen", 0, 0, 0, 0),
    Command::new(SAVE, "&Speichern", IC_SAVE, C, k(b'S'), 0),
    Command::new(SAVE_AS, "Speichern &unter…", IC_SAVE_AS, C | S, k(b'S'), 0),
    Command::new(SAVE_ALL, "&Alle speichern", 0, C | A, k(b'S'), 0),
    Command::new(REVERT, "Vom &Datenträger neu laden", 0, 0, 0, 0),
    Command::new(CLOSE_TAB, "Tab sch&ließen", 0, C, k(b'W'), 0),
    Command::new(REOPEN, "&Geschlossenen Tab wieder öffnen", 0, C | S, k(b'T'), 0),
    Command::new(SETTINGS, "&Einstellungen", IC_SETTINGS, C, VK_OEM_COMMA, 0),
    Command::new(QUIT, "&Beenden", 0, C, k(b'Q'), 0),
    Command::new(UNDO, "&Rückgängig", IC_UNDO, C, k(b'Z'), 0),
    Command::new(REDO, "&Wiederholen", IC_REDO, C, k(b'Y'), 0),
    Command::new(FIND, "&Suchen", IC_SEARCH, C, k(b'F'), 0),
    Command::new(REPLACE, "&Ersetzen", 0, C, k(b'H'), 0),
    Command::new(FIND_FILES, "In &Dateien suchen", 0, C | S, k(b'F'), 0),
    Command::new(REPLACE_FILES, "In Dateien erse&tzen", 0, C | S, k(b'H'), 0),
    Command::new(COMMENT, "&Zeilenkommentar umschalten", 0, C, VK_OEM_2, 0),
    Command::new(FORMAT, "Dokument &formatieren", 0, S | A, k(b'F'), 0),
    Command::new(SELECT_ALL, "&Alles auswählen", IC_SELECT_ALL, C, k(b'A'), 0),
    Command::new(LINE_UP, "Zeile nach &oben", 0, A, VK_UP, 0),
    Command::new(LINE_DOWN, "Zeile nach &unten", 0, A, VK_DOWN, 0),
    Command::new(PALETTE, "&Befehlspalette…", 0, C | S, k(b'P'), 0),
    Command::new(QUICK_OPEN, "Gehe zu &Datei…", 0, C, k(b'P'), 0),
    Command::new(SIDE, "&Seitenleiste", JC_SIDE, C, k(b'B'), 0),
    Command::new(PANEL, "&Unteres Panel", JC_PANEL, C, k(b'J'), 0),
    Command::new(V_FILES, "&Explorer", JC_FILES, C | S, k(b'E'), 0),
    Command::new(V_SEARCH, "S&uche", JC_SEARCH, 0, 0, 0),
    Command::new(V_GIT, "&Quellcodeverwaltung", JC_GIT, C | S, k(b'G'), 0),
    Command::new(V_DEBUG, "&Ausführen und Debuggen", JC_DEBUG, C | S, k(b'D'), 0),
    Command::new(V_OUTLINE, "&Gliederung", JC_OUTLINE, 0, 0, 0),
    Command::new(P_PROBLEMS, "&Probleme", IC_WARNING, C | S, k(b'M'), 0),
    Command::new(P_OUTPUT, "Ausga&be", 0, C | S, k(b'U'), 0),
    Command::new(P_CONSOLE, "&Debugkonsole", 0, C | S, k(b'Y'), 0),
    Command::new(P_TERMINAL, "&Terminal", JC_TERMINAL, C, VK_OEM_3, 0),
    Command::new(SPLIT, "Editor &teilen", JC_SPLIT, C, VK_OEM_5, 0),
    Command::new(OTHER_GROUP, "Andere Editorgruppe", 0, C, k(b'2'), 0),
    Command::new(PREVIEW, "&Vorschau", JC_PREVIEW, C | S, k(b'V'), 0),
    Command::new(BIGGER, "Schrift &größer", IC_ZOOM_IN, C, VK_OEM_PLUS, 0),
    Command::new(SMALLER, "Schrift &kleiner", IC_ZOOM_OUT, C, VK_OEM_MINUS, 0),
    Command::new(NORMAL, "Schrift &normal", 0, C, k(b'0'), 0),
    Command::new(THEME, "&Hell oder dunkel", IC_CONTRAST, 0, 0, 0),
    Command::new(FOLD, "Alles &zuklappen", 0, 0, 0, 0),
    Command::new(UNFOLD, "Alles au&fklappen", 0, 0, 0, 0),
    Command::new(GOTO_LINE, "Gehe zu &Zeile…", 0, C, k(b'G'), 0),
    Command::new(GOTO_SYMBOL, "Gehe zu &Symbol…", 0, C | S, k(b'O'), 0),
    Command::new(DEFINITION, "Gehe zur &Definition", 0, 0, VK_F12, 0),
    Command::new(RENAME, "&Umbenennen", 0, 0, VK_F2, 0),
    Command::new(BACK, "&Zurück", IC_BACK, A, VK_LEFT, 0),
    Command::new(FORWARD, "&Vorwärts", IC_FORWARD, A, VK_RIGHT, 0),
    Command::new(NEXT_TAB, "&Nächster Tab", 0, C, VK_NEXT, 0),
    Command::new(PREV_TAB, "Vo&riger Tab", 0, C, VK_PRIOR, 0),
    Command::new(LANGUAGE, "&Sprache ändern…", 0, 0, 0, 0),
    Command::new(DEBUG, "&Debuggen starten", JC_CONTINUE, 0, VK_F5, 0),
    Command::new(RUN, "Ohne Debuggen &ausführen", JC_RUN, C, VK_F5, 0),
    Command::new(CONFIG, "&Konfiguration wählen und starten…", 0, 0, 0, 0),
    Command::new(STOP, "Debuggen &beenden", JC_STOP, S, VK_F5, 0),
    Command::new(RESTART, "&Neu starten", JC_RESTART, C | S, VK_F5, 0),
    Command::new(PAUSE, "An&halten", JC_PAUSE, 0, 0, 0),
    Command::new(OVER, "&Prozedurschritt", JC_OVER, 0, VK_F10, 0),
    Command::new(INTO, "&Einzelschritt", JC_INTO, 0, VK_F11, 0),
    Command::new(OUT, "Rü&cksprung", JC_OUT, S, VK_F11, 0),
    Command::new(BREAKPOINT, "Haltepunkt &umschalten", JC_BREAK, 0, VK_F9, 0),
    Command::new(BP_CONDITION, "Bedingter Halte&punkt…", 0, S, VK_F9, 0),
    Command::new(NO_BREAKPOINTS, "Alle Haltepunkte &entfernen", 0, 0, 0, 0),
    Command::new(BUILD, "Bauen", 0, C | S, k(b'B'), 0),
    Command::new(TASK, "Aufgabe ausfü&hren…", JC_TASKS, 0, 0, 0),
    Command::new(TASK_AGAIN, "&Letzte Aufgabe wiederholen", 0, 0, 0, 0),
    Command::new(TASK_STOP, "Aufgabe a&bbrechen", 0, 0, 0, 0),
    Command::new(RUN_SELECTION, "Aus&wahl im Terminal ausführen", 0, 0, 0, 0),
    Command::new(NEW_TERMINAL, "&Neues Terminal", JC_TERMINAL, C | S, VK_OEM_3, 0),
    Command::new(WELCOME, "&Willkommen", 0, 0, 0, 0),
    Command::new(KEYS, "&Tastenkürzel", 0, 0, 0, 0),
    Command::new(ABOUT, "Ü&ber JFCode", IC_INFO, 0, 0, 0),
    Command::new(X_REFRESH, "Explorer &aktualisieren", IC_REFRESH, 0, 0, 0),
    Command::new(X_COLLAPSE, "Alle Ordner zuklappen", JC_COLLAPSE, 0, 0, 0),
];

pub static MENUBAR: [Mi; 7] = [
    Mi::Menu("&Datei", &M_FILE),
    Mi::Menu("&Bearbeiten", &M_EDIT),
    Mi::Menu("&Ansicht", &M_VIEW),
    Mi::Menu("&Gehe zu", &M_GO),
    Mi::Menu("A&usführen", &M_RUN),
    Mi::Menu("&Terminal", &M_TERM),
    Mi::Menu("&Hilfe", &M_HELP),
];

static M_FILE: [Mi; 17] = [
    Mi::Cmd(NEW),
    Mi::Cmd(OPEN),
    Mi::Cmd(OPEN_FOLDER),
    Mi::Sub("&Zuletzt geöffnet", &M_RECENT),
    Mi::Sep,
    Mi::Cmd(SAVE),
    Mi::Cmd(SAVE_AS),
    Mi::Cmd(SAVE_ALL),
    Mi::Cmd(REVERT),
    Mi::Sep,
    Mi::Cmd(SETTINGS),
    Mi::Sep,
    Mi::Cmd(CLOSE_TAB),
    Mi::Cmd(REOPEN),
    Mi::Cmd(CLOSE_FOLDER),
    Mi::Sep,
    Mi::Cmd(QUIT),
];
static M_RECENT: [Mi; 1] = [Mi::List(RECENT, 10, "Noch nichts geöffnet")];
static M_EDIT: [Mi; 15] = [
    Mi::Cmd(UNDO),
    Mi::Cmd(REDO),
    Mi::Sep,
    Mi::Cmd(FIND),
    Mi::Cmd(REPLACE),
    Mi::Cmd(FIND_FILES),
    Mi::Cmd(REPLACE_FILES),
    Mi::Sep,
    Mi::Cmd(COMMENT),
    Mi::Cmd(FORMAT),
    Mi::Cmd(RENAME),
    Mi::Cmd(LINE_UP),
    Mi::Cmd(LINE_DOWN),
    Mi::Sep,
    Mi::Cmd(SELECT_ALL),
];
static M_VIEW: [Mi; 25] = [
    Mi::Cmd(PALETTE),
    Mi::Sep,
    Mi::Cmd(V_FILES),
    Mi::Cmd(V_SEARCH),
    Mi::Cmd(V_GIT),
    Mi::Cmd(V_DEBUG),
    Mi::Cmd(V_OUTLINE),
    Mi::Sep,
    Mi::Cmd(P_PROBLEMS),
    Mi::Cmd(P_OUTPUT),
    Mi::Cmd(P_CONSOLE),
    Mi::Cmd(P_TERMINAL),
    Mi::Sep,
    Mi::Cmd(SIDE),
    Mi::Cmd(PANEL),
    Mi::Cmd(SPLIT),
    Mi::Cmd(PREVIEW),
    Mi::Sep,
    Mi::Cmd(FOLD),
    Mi::Cmd(UNFOLD),
    Mi::Sep,
    Mi::Cmd(BIGGER),
    Mi::Cmd(SMALLER),
    Mi::Cmd(NORMAL),
    Mi::Cmd(THEME),
];
static M_GO: [Mi; 11] = [
    Mi::Cmd(BACK),
    Mi::Cmd(FORWARD),
    Mi::Sep,
    Mi::Cmd(QUICK_OPEN),
    Mi::Cmd(GOTO_SYMBOL),
    Mi::Cmd(GOTO_LINE),
    Mi::Cmd(DEFINITION),
    Mi::Sep,
    Mi::Cmd(NEXT_TAB),
    Mi::Cmd(PREV_TAB),
    Mi::Cmd(OTHER_GROUP),
];
static M_RUN: [Mi; 14] = [
    Mi::Cmd(DEBUG),
    Mi::Cmd(RUN),
    Mi::Cmd(CONFIG),
    Mi::Cmd(STOP),
    Mi::Cmd(RESTART),
    Mi::Cmd(PAUSE),
    Mi::Sep,
    Mi::Cmd(OVER),
    Mi::Cmd(INTO),
    Mi::Cmd(OUT),
    Mi::Sep,
    Mi::Cmd(BREAKPOINT),
    Mi::Cmd(BP_CONDITION),
    Mi::Cmd(NO_BREAKPOINTS),
];
static M_TERM: [Mi; 7] = [Mi::Cmd(NEW_TERMINAL), Mi::Cmd(RUN_SELECTION), Mi::Sep, Mi::Cmd(BUILD), Mi::Cmd(TASK), Mi::Cmd(TASK_AGAIN), Mi::Cmd(TASK_STOP)];
static M_HELP: [Mi; 4] = [Mi::Cmd(WELCOME), Mi::Cmd(KEYS), Mi::Sep, Mi::Cmd(ABOUT)];

pub static M_TREE: [Mi; 14] = [
    Mi::Item(X_OPEN, "Öffnen", IC_OPEN_FILE),
    Mi::Item(X_TERMINAL, "Im Terminal öffnen", JC_TERMINAL),
    Mi::Item(X_SEARCH, "Im Ordner suchen", IC_SEARCH),
    Mi::Sep,
    Mi::Item(X_NEW_FILE, "Neue Datei…", IC_ADD),
    Mi::Item(X_NEW_DIR, "Neuer Ordner…", IC_NEW_FOLDER),
    Mi::Sep,
    Mi::Item(X_COPY_PATH, "Pfad kopieren", IC_COPY),
    Mi::Item(X_COPY_REL, "Relativen Pfad kopieren", 0),
    Mi::Sep,
    Mi::Item(X_RENAME, "Umbenennen…", IC_EDIT),
    Mi::Item(X_DELETE, "In den Papierkorb", IC_DELETE),
    Mi::Sep,
    Mi::Cmd(X_REFRESH),
];
pub static M_TAB: [Mi; 9] = [
    Mi::Item(T_CLOSE, "Schließen", 0),
    Mi::Item(T_OTHERS, "Andere schließen", 0),
    Mi::Item(T_RIGHT, "Rechts davon schließen", 0),
    Mi::Item(T_ALL, "Alle schließen", 0),
    Mi::Sep,
    Mi::Item(T_COPY_PATH, "Pfad kopieren", IC_COPY),
    Mi::Item(T_REVEAL, "Im Explorer zeigen", 0),
    Mi::Sep,
    Mi::Cmd(SPLIT),
];

pub static M_SHELL: [Mi; 9] = [
    Mi::Item(Y_COPY, "Kopieren", IC_COPY),
    Mi::Item(Y_PASTE, "Einfügen", IC_PASTE),
    Mi::Item(Y_ALL, "Alles auswählen", IC_SELECT_ALL),
    Mi::Sep,
    Mi::Item(Y_FIND, "Suchen", IC_SEARCH),
    Mi::Item(Y_CLEAR, "Leeren", IC_CLEAR),
    Mi::Sep,
    Mi::Cmd(NEW_TERMINAL),
    Mi::Item(Y_END, "Terminal beenden", IC_DELETE),
];

/// the menus of the tree, the tabs and the terminals in the UI language (AppDesc::translated does the menu bar)
pub fn menus() -> [&'static [Mi]; 3] {
    [i18n::menu(&M_TREE), i18n::menu(&M_TAB), i18n::menu(&M_SHELL)]
}

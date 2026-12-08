// commands -- every command of the window: its id, label and icons, its handler (once the
// function behind it exists), its state, and the library's command table in the current
// language with that language's shortcuts (lang/shortcuts.tsv)
//
//   DEFS                      the commands (id, label, 16 px icon, 32 px icon); the constant's
//                             name (BOLD, NEW_PAGE ...) is the command's key in shortcuts.tsv
//                             and in the [keys] section of the settings (own shortcuts)
//   HANDLERS                  the commands that do something today; a later stage adds a line
//                             (id, fn) here and the ribbon, the menus, the shortcuts and the
//                             quick access toolbar enable it everywhere
//   CHECKED                   toggles: whether the command shows as checked
//   run(app, ui, id)          App::command: the handler, if any
//   states(app, ui)           every pass: CF_DISABLED for commands without a handler,
//                             CF_CHECKED for toggles that are on
//   table(lang, ini)          the library's command table for language `lang` (a catalogue
//                             column): labels in that language, the Office shortcuts of the
//                             language, own shortcuts from the settings on top; made once per
//                             language and set of own shortcuts
//   tip(ui, id)               the QuickInfo: label, shortcut, "not available yet"
//   label(id)                 the label in the current language
//
// Commands without a handler are shown everywhere (ribbon, menus, shortcuts), disabled, with
// the QuickInfo "Noch nicht verfügbar"; the handler table is the only place that changes when
// a function arrives (PLAN.md JD8: "Befehle werden angeschlossen, sobald die Funktionen dahinter
// fertig sind").  Labels with '|' carry a context for German words with two meanings
// ("Linie|Format" is the line format, "Linie|Zeichentool" the drawing tool); the screen shows
// the part before it (tc).

use alloc::string::String;
use alloc::vec::Vec;

use base::Ini;
use ui::i18n;
use ui::*;

use crate::icons::*;
use crate::{tc, Diagrammer};

/// a command of the window
pub(crate) struct Def {
    pub id: u32,
    /// the constant's name: the key of shortcuts.tsv and of own shortcuts
    pub name: &'static str,
    /// the German label (catalogue key, may carry a context after '|')
    pub label: &'static str,
    /// 16 px icon (0 = none)
    pub icon: u32,
    /// 32 px icon for large buttons (0 = none)
    pub large: u32,
}

macro_rules! commands {
    ($($c:ident = $id:literal, $label:literal, $icon:expr, $large:expr;)*) => {
        // some are reached only by name (shortcuts.tsv) until a later stage draws them
        $(#[allow(dead_code)] pub(crate) const $c: u32 = $id;)*
        pub(crate) static DEFS: &[Def] = &[$(Def { id: $id, name: stringify!($c), label: $label, icon: $icon, large: $large },)*];
    };
}

// i18n
commands! {
    // the File register, the quick access toolbar
    NEW = 0x1001, "Neu", JD_NEW, JD_NEW_L;
    OPEN = 0x1002, "Öffnen", JD_OPEN, JD_OPEN_L;
    SAVE = 0x1003, "Speichern", JD_SAVE, JD_SAVE_L;
    SAVE_AS = 0x1004, "Speichern unter", 0, JD_SAVE_AS_L;
    PRINT = 0x1005, "Drucken", JD_PRINT, JD_PRINT_L;
    EXPORT = 0x1006, "Exportieren", 0, JD_EXPORT_L;
    CLOSE = 0x1007, "Schließen", 0, JD_CLOSE_L;
    OPTIONS = 0x1008, "Optionen", 0, JD_OPTIONS_L;
    INFO = 0x1009, "Info", 0, JD_INFO_L;
    UNDO = 0x1010, "Rückgängig", JD_UNDO, 0;
    REDO = 0x1011, "Wiederholen", JD_REDO, 0;
    QAT_CUSTOMIZE = 0x1012, "Symbolleiste für den Schnellzugriff anpassen", JD_QAT_CUSTOMIZE, 0;
    // Start: Zwischenablage
    PASTE = 0x1100, "Einfügen|Zwischenablage", JD_PASTE, JD_PASTE_L;
    PASTE_SPECIAL = 0x1101, "Inhalte einfügen", JD_PASTE_SPECIAL, 0;
    PASTE_LINK = 0x1102, "Als Link einfügen", JD_PASTE_LINK, 0;
    DUPLICATE = 0x1103, "Duplizieren", JD_DUPLICATE, 0;
    CUT = 0x1104, "Ausschneiden", JD_CUT, 0;
    COPY = 0x1105, "Kopieren", JD_COPY, 0;
    FORMAT_PAINTER = 0x1106, "Format übertragen", JD_FORMAT_PAINTER, JD_FORMAT_PAINTER_L;
    // Start: Schriftart, Absatz
    FONT = 0x1110, "Schriftart", 0, 0;
    FONT_SIZE = 0x1111, "Schriftgrad", 0, 0;
    BOLD = 0x1112, "Fett", JD_BOLD_F, 0;
    ITALIC = 0x1113, "Kursiv", JD_ITALIC_K, 0;
    UNDERLINE = 0x1114, "Unterstrichen", JD_UNDERLINE_U, 0;
    STRIKE = 0x1115, "Durchgestrichen", JD_STRIKETHROUGH, 0;
    FONT_COLOR = 0x1116, "Schriftfarbe", JD_FONT_COLOR, 0;
    TEXT_DIALOG = 0x1117, "Text|Dialogfeld", 0, 0;
    VALIGN_TOP = 0x1120, "Oben ausrichten|Text", JD_VALIGN_TOP, 0;
    VALIGN_MIDDLE = 0x1121, "Mittig ausrichten|Text", JD_VALIGN_MIDDLE, 0;
    VALIGN_BOTTOM = 0x1122, "Unten ausrichten|Text", JD_VALIGN_BOTTOM, 0;
    TEXT_LEFT = 0x1123, "Linksbündig", JD_TEXT_LEFT, 0;
    TEXT_CENTER = 0x1124, "Zentriert", JD_TEXT_CENTER, 0;
    TEXT_RIGHT = 0x1125, "Rechtsbündig", JD_TEXT_RIGHT, 0;
    TEXT_JUSTIFY = 0x1126, "Blocksatz", JD_TEXT_JUSTIFY, 0;
    // Start: Tools
    POINTER = 0x1130, "Zeigertool", JD_POINTER, JD_POINTER_L;
    CONNECTOR_TOOL = 0x1131, "Verbinder|Tool", JD_CONNECTOR, JD_CONNECTOR_L;
    TEXT_TOOL = 0x1132, "Text|Tool", JD_TEXT, JD_TEXT_L;
    DRAW_TOOLS = 0x1133, "Zeichentools", JD_RECTANGLE, 0;
    RECTANGLE = 0x1134, "Rechteck", JD_RECTANGLE, 0;
    ELLIPSE = 0x1135, "Ellipse", JD_ELLIPSE, 0;
    LINE_TOOL = 0x1136, "Linie|Zeichentool", JD_LINE, 0;
    FREEFORM = 0x1137, "Freihandform", JD_FREEFORM, 0;
    ARC = 0x1138, "Bogen", JD_ARC, 0;
    PENCIL = 0x1139, "Bleistift", JD_PENCIL, 0;
    // Start: Formenarten
    FILL = 0x1140, "Füllung", JD_FILL, 0;
    FILL_NONE = 0x1141, "Keine Füllung", 0, 0;
    FILL_OPTIONS = 0x1142, "Füllungsoptionen", 0, 0;
    LINE_FORMAT = 0x1143, "Linie|Format", JD_LINE_COLOR, 0;
    LINE_NONE = 0x1144, "Keine Linie", 0, 0;
    LINE_WEIGHT = 0x1145, "Stärke", JD_LINE_WEIGHT, 0;
    LINE_DASH = 0x1146, "Striche", JD_LINE_DASH, 0;
    LINE_ARROWS = 0x1147, "Pfeile", JD_LINE_ARROWS, 0;
    LINE_OPTIONS = 0x1148, "Linienoptionen", JD_LINE_OPTIONS, 0;
    MORE_COLORS = 0x1149, "Weitere Farben", JD_MORE_COLORS, 0;
    FORMAT_PANE = 0x114A, "Shape formatieren", 0, 0;
    // (JD11) the quick styles of the design (TH-06)
    QUICK_STYLES = 0x114B, "Schnellformatvorlagen", 0, JD_QUICK_STYLES_L;
    // Start: Anordnen
    ALIGN = 0x1150, "Ausrichten", JD_ALIGN, JD_ALIGN_L;
    AUTO_ALIGN = 0x1151, "Automatisch ausrichten", 0, 0;
    ALIGN_LEFT = 0x1152, "Links ausrichten", JD_ALIGN_LEFT, 0;
    ALIGN_CENTER = 0x1153, "Zentriert ausrichten", JD_ALIGN_CENTER, 0;
    ALIGN_RIGHT = 0x1154, "Rechts ausrichten", JD_ALIGN_RIGHT, 0;
    ALIGN_TOP = 0x1155, "Oben ausrichten|Shapes", JD_ALIGN_TOP, 0;
    ALIGN_MIDDLE = 0x1156, "Mittig ausrichten|Shapes", JD_ALIGN_MIDDLE, 0;
    ALIGN_BOTTOM = 0x1157, "Unten ausrichten|Shapes", JD_ALIGN_BOTTOM, 0;
    POSITION = 0x1158, "Positionieren", JD_POSITION, JD_POSITION_L;
    DISTRIBUTE_H = 0x1159, "Horizontal verteilen", JD_DISTRIBUTE_H, 0;
    DISTRIBUTE_V = 0x115A, "Vertikal verteilen", JD_DISTRIBUTE_V, 0;
    ROTATE_LEFT = 0x115B, "Um 90° nach links drehen", JD_ROTATE_LEFT, 0;
    ROTATE_RIGHT = 0x115C, "Um 90° nach rechts drehen", JD_ROTATE_RIGHT, 0;
    FLIP_H = 0x115D, "Horizontal spiegeln", JD_FLIP_H, 0;
    FLIP_V = 0x115E, "Vertikal spiegeln", JD_FLIP_V, 0;
    BRING_FRONT = 0x1160, "In den Vordergrund", JD_BRING_FRONT, 0;
    BRING_FORWARD = 0x1161, "Eine Ebene nach vorne", JD_BRING_FORWARD, 0;
    SEND_BACK = 0x1162, "In den Hintergrund", JD_SEND_BACK, 0;
    SEND_BACKWARD = 0x1163, "Eine Ebene nach hinten", JD_SEND_BACKWARD, 0;
    GROUP_MENU = 0x1164, "Gruppieren|Menü", JD_GROUP, 0;
    GROUP = 0x1165, "Gruppieren", JD_GROUP, 0;
    UNGROUP = 0x1166, "Gruppierung aufheben", JD_UNGROUP, 0;
    // Start: Bearbeiten
    FIND_MENU = 0x1170, "Suchen|Menü", JD_SEARCH, 0;
    FIND = 0x1171, "Suchen", JD_SEARCH, 0;
    REPLACE = 0x1172, "Ersetzen", JD_REPLACE, 0;
    LAYERS = 0x1173, "Ebenen", JD_LAYER_ASSIGN, 0;
    LAYER_ASSIGN = 0x1174, "Ebene zuweisen", JD_LAYER_ASSIGN, 0;
    LAYER_PROPERTIES = 0x1175, "Ebeneneigenschaften", JD_LAYER_PROPERTIES, 0;
    SELECT_MENU = 0x1176, "Markieren", JD_SELECT, 0;
    SELECT_ALL = 0x1177, "Alles markieren", JD_SELECT_ALL, 0;
    SELECT_BY_TYPE = 0x1178, "Nach Typ auswählen", JD_SELECT_BY_TYPE, 0;
    SELECT_AREA = 0x1179, "Bereich auswählen", JD_SELECT_AREA, 0;
    LASSO = 0x117A, "Lassoauswahl", JD_LASSO, 0;
    // Einfügen
    NEW_PAGE = 0x1200, "Neue Seite", JD_NEW_PAGE, JD_NEW_PAGE_L;
    PAGE_BLANK = 0x1201, "Leere Seite", JD_PAGE_BLANK, 0;
    PAGE_BACKGROUND = 0x1202, "Hintergrundseite", JD_PAGE_BACKGROUND, 0;
    PAGE_DUPLICATE = 0x1203, "Diese Seite duplizieren", JD_PAGE_DUPLICATE, 0;
    PICTURES = 0x1204, "Bilder", JD_PICTURES, JD_PICTURES_L;
    PICTURE_FILE = 0x1205, "Bild aus Datei", JD_PICTURES, 0;
    CONTAINER = 0x1206, "Container", JD_CONTAINER, JD_CONTAINER_L;
    CALLOUT = 0x1207, "Beschriftung", JD_CALLOUT, JD_CALLOUT_L;
    INSERT_CONNECTOR = 0x1208, "Verbinder|Einfügen", JD_CONNECTOR, JD_INSERT_CONNECTOR_L;
    LINK = 0x1209, "Link", JD_LINK, JD_LINK_L;
    TEXT_BOX = 0x120A, "Textfeld", JD_TEXT_BOX_H, JD_TEXT_BOX_L;
    TEXT_BOX_H = 0x120B, "Horizontales Textfeld", JD_TEXT_BOX_H, 0;
    TEXT_BOX_V = 0x120C, "Vertikales Textfeld", JD_TEXT_BOX_V, 0;
    FIELD = 0x120D, "Feld", 0, JD_FIELD_L;
    // Entwurf
    ORIENTATION = 0x1300, "Ausrichtung|Seite", 0, JD_ORIENTATION_L;
    PORTRAIT = 0x1301, "Hochformat", JD_PORTRAIT, 0;
    LANDSCAPE = 0x1302, "Querformat", JD_LANDSCAPE, 0;
    PAGE_SIZE = 0x1303, "Größe|Seite", 0, JD_PAGE_SIZE_L;
    FIT_DRAWING = 0x1304, "Größe an Zeichnung anpassen", JD_FIT_DRAWING, 0;
    MORE_SIZES = 0x1305, "Weitere Seitenformate", JD_MORE_SIZES, 0;
    AUTO_SIZE = 0x1306, "Automatisch anpassen", 0, JD_AUTO_SIZE_L;
    PAGE_SETUP = 0x1307, "Seite einrichten", 0, 0;
    THEMES = 0x1308, "Designs", 0, 0;
    THEME_NEW_SHAPES = 0x1309, "Design auf neue Shapes anwenden", 0, 0;
    VAR_COLORS = 0x130A, "Farben", JD_VAR_COLORS, 0;
    VAR_EFFECTS = 0x130B, "Effekte|Varianten", JD_VAR_EFFECTS, 0;
    VAR_CONNECTORS = 0x130C, "Verbinder|Varianten", JD_VAR_CONNECTORS, 0;
    VAR_FONTS = 0x130D, "Schriftarten", JD_VAR_FONTS, 0;
    VAR_EMBELLISHMENT = 0x130E, "Verzierung", JD_VAR_EMBELLISHMENT, 0;
    CONNECTORS = 0x1310, "Verbinder|Layout", JD_CONNECTOR, JD_CONNECTOR_L;
    CONN_RIGHT_ANGLE = 0x1311, "Rechtwinklig", JD_CONNECTOR_RIGHT_ANGLE, 0;
    CONN_STRAIGHT = 0x1312, "Gerade", JD_CONNECTOR_STRAIGHT, 0;
    CONN_CURVED = 0x1313, "Gebogen", JD_CONNECTOR_CURVED, 0;
    LINE_JUMPS = 0x1314, "Linienübergänge anzeigen", JD_LINE_JUMPS, 0;
    REROUTE = 0x1315, "Verbinder neu routen", 0, 0;
    LAYOUT_ROUTING = 0x1316, "Layout und Routing", 0, 0;
    // Ansicht
    RULER = 0x1400, "Lineal", JD_RULER, 0;
    PAGE_BREAKS = 0x1401, "Seitenumbrüche", 0, 0;
    GRID = 0x1402, "Gitternetz", JD_GRID, 0;
    GUIDES = 0x1403, "Führungslinien", JD_GUIDES, 0;
    TASK_PANES = 0x1404, "Aufgabenbereiche", JD_TASK_PANES, JD_TASK_PANES_L;
    ZOOM = 0x1405, "Zoom", JD_ZOOM, JD_ZOOM_L;
    FIT_WINDOW = 0x1406, "An Fenster anpassen", JD_FIT_WINDOW, 0;
    PAGE_WIDTH = 0x1407, "Seitenbreite", JD_PAGE_WIDTH, 0;
    DYN_GRID = 0x1408, "Dynamisches Gitter", 0, 0;
    CONNECT_ARROWS = 0x1409, "Verbindungspfeile", 0, 0;
    CONN_POINTS = 0x140A, "Verbindungspunkte", JD_CONNECTION_POINT, 0;
    SNAP_GLUE = 0x140B, "Ausrichten und Kleben", JD_SNAP_GLUE, 0;
    ZOOM_IN = 0x140C, "Vergrößern", JD_ZOOM_IN, 0;
    ZOOM_OUT = 0x140D, "Verkleinern", JD_ZOOM_OUT, 0;
    // the task panes (Ansicht › Aufgabenbereiche)
    PANE_SHAPES = 0x1410, "Shapes", JD_STENCIL_MENU, 0;
    PANE_FORMAT = 0x1411, "Shape formatieren|Bereich", 0, 0;
    PANE_SIZEPOS = 0x1412, "Größe und Position", 0, 0;
    PANE_DATA = 0x1413, "Shape-Daten", JD_SHAPE_DATA, 0;
    PANE_PANZOOM = 0x1414, "Verschieben und Zoomen", 0, 0;
    // Ansicht › Anzeigen: the Shapes panel as a check box beside Lineal (a panel closed by
    // accident is found again; Visio has it only in Aufgabenbereiche)
    SHAPES_BAR = 0x1415, "Shapes-Leiste", 0, 0;
    // pages
    PAGE_NEXT = 0x1420, "Nächste Seite", 0, 0;
    PAGE_PREV = 0x1421, "Vorherige Seite", 0, 0;
    PAGES_ALL = 0x1422, "Alle Seiten", JD_PAGES_ALL, 0;
    PAGE_INSERT = 0x1423, "Seite einfügen", JD_PAGE_ADD, 0;
    PAGE_DELETE = 0x1424, "Seite löschen", 0, 0;
    PAGE_RENAME = 0x1425, "Seite umbenennen", 0, 0;
    PAGE_REORDER = 0x1426, "Seiten neu anordnen", 0, 0;
    DRAWING_SCALE = 0x1427, "Zeichnungsmaßstab", 0, 0;
    // text
    EDIT_TEXT = 0x1430, "Text bearbeiten", 0, 0;
    SYMBOL = 0x1431, "Symbol", 0, JD_SYMBOL_L;
    SCREEN_TIP = 0x1432, "QuickInfo", 0, JD_SCREEN_TIP_L;
    // context register Container-Tools › Format
    CT_MARGINS = 0x1500, "Ränder", JD_CT_MARGINS, JD_CT_MARGINS_L;
    CT_FIT = 0x1501, "An Inhalt anpassen", JD_CT_FIT_CONTENTS, JD_CT_FIT_CONTENTS_L;
    CT_AUTOSIZE = 0x1502, "Automatische Größe", JD_CT_AUTO_SIZE, JD_CT_AUTO_SIZE_L;
    CT_STYLES = 0x1503, "Containerformatvorlagen", JD_CONTAINER, JD_CONTAINER_L;
    CT_HEADING = 0x1504, "Kopfzeilenstil", JD_CT_HEADING, JD_CT_HEADING_L;
    CT_LOCK = 0x1505, "Container sperren", JD_CT_LOCK, JD_CT_LOCK_L;
    CT_SELECT = 0x1506, "Inhalt auswählen", JD_CT_SELECT_CONTENTS, JD_CT_SELECT_CONTENTS_L;
    CT_DISBAND = 0x1507, "Container auflösen", JD_CT_DISBAND, JD_CT_DISBAND_L;
    CT_ADD = 0x1508, "Zu Container hinzufügen", 0, 0;
    CT_REMOVE = 0x1509, "Aus Container entfernen", 0, 0;
    // (JD10) the container's styles, headings, margins and automatic size (structures_cmds.rs)
    CT_STYLE_1 = 0x1510, "Klar|Container", JD_CONTAINER, 0;
    CT_STYLE_2 = 0x1511, "Akzent|Container", JD_CONTAINER, 0;
    CT_STYLE_3 = 0x1512, "Gestrichelt|Container", JD_CONTAINER, 0;
    CT_STYLE_4 = 0x1513, "Fläche|Container", JD_CONTAINER, 0;
    CT_STYLE_5 = 0x1514, "Eckwinkel|Container", JD_CONTAINER, 0;
    CT_STYLE_6 = 0x1515, "Abgerundet|Container", JD_CONTAINER, 0;
    CT_HEADING_1 = 0x1516, "Kopfband oben", 0, 0;
    CT_HEADING_2 = 0x1517, "Titel oben", 0, 0;
    CT_HEADING_3 = 0x1518, "Kopfband links", 0, 0;
    CT_HEADING_4 = 0x1519, "Ohne Kopfzeile", 0, 0;
    CT_MARGIN_0 = 0x151A, "Kein Rand", 0, 0;
    CT_MARGIN_1 = 0x151B, "Schmal|Rand", 0, 0;
    CT_MARGIN_2 = 0x151C, "Mittel|Rand", 0, 0;
    CT_MARGIN_3 = 0x151D, "Breit|Rand", 0, 0;
    CT_RESIZE_0 = 0x151E, "Keine automatische Größe", 0, 0;
    CT_RESIZE_1 = 0x151F, "Nach Bedarf erweitern", 0, 0;
    CT_RESIZE_2 = 0x1520, "Immer an Inhalt anpassen", 0, 0;
    // (JD10) Einfügen › Container, Einfügen › Beschriftung
    CONTAINER_1 = 0x1521, "Klar|Container", JD_CONTAINER, 0;
    CONTAINER_2 = 0x1522, "Akzent|Container", JD_CONTAINER, 0;
    CONTAINER_3 = 0x1523, "Gestrichelt|Container", JD_CONTAINER, 0;
    CONTAINER_4 = 0x1524, "Fläche|Container", JD_CONTAINER, 0;
    CONTAINER_5 = 0x1525, "Eckwinkel|Container", JD_CONTAINER, 0;
    CONTAINER_6 = 0x1526, "Abgerundet|Container", JD_CONTAINER, 0;
    CALLOUT_1 = 0x1527, "Rechteck|Beschriftung", JD_CALLOUT, 0;
    CALLOUT_2 = 0x1528, "Abgerundet|Beschriftung", JD_CALLOUT, 0;
    CALLOUT_3 = 0x1529, "Sprechblase", JD_CALLOUT, 0;
    CALLOUT_4 = 0x152A, "Linie|Beschriftung", JD_CALLOUT, 0;
    CALLOUT_5 = 0x152B, "Klammer", JD_CALLOUT, 0;
    CALLOUT_6 = 0x152C, "Kreis|Beschriftung", JD_CALLOUT, 0;
    // (JD10) Shapes verbinden (CN-16), Layout-Verhalten (CN-17)
    CONNECT_SHAPES = 0x152D, "Shapes verbinden", JD_CONNECTOR, 0;
    LAYOUT_BEHAVIOR = 0x152E, "Layout-Verhalten", 0, 0;
    // (JD10) the register Funktionsübergreifendes Flussdiagramm (RK-03, structures_cff.rs)
    CFF_LANE = 0x1530, "Bahn", JD_CFF_SWIMLANE, JD_CFF_SWIMLANE_L;
    CFF_SEPARATOR = 0x1531, "Trennlinie", JD_CFF_SEPARATOR, JD_CFF_SEPARATOR_L;
    CFF_ORIENTATION = 0x1532, "Ausrichtung|Flussdiagramm", JD_CFF_ORIENTATION, 0;
    CFF_HORIZONTAL = 0x1533, "Horizontal", 0, 0;
    CFF_VERTICAL = 0x1534, "Vertikal", 0, 0;
    CFF_TITLE = 0x1535, "Titelleiste anzeigen", JD_CFF_TITLE_BAR, 0;
    CFF_SEPARATORS = 0x1536, "Trennlinien anzeigen", JD_CFF_SEPARATORS, 0;
    CFF_ROTATE = 0x1537, "Bahnbeschriftungen waagerecht", JD_CFF_ROTATE_LABELS, 0;
    // (JD15, ST-05) a lane's context menu (structures_cff.rs)
    CFF_LANE_BEFORE = 0x1538, "Bahn davor einfügen", JD_CFF_SWIMLANE, 0;
    CFF_LANE_AFTER = 0x1539, "Bahn danach einfügen", JD_CFF_SWIMLANE, 0;
    // (JD52, RK-03) Einfügen › Seite, Anordnen › Richtung and Ränder, Entwurf › Formatvorlage
    CFF_PAGE = 0x1540, "Seite|Flussdiagramm", JD_NEW_PAGE, JD_NEW_PAGE_L;
    CFF_DIRECTION = 0x1541, "Richtung|Flussdiagramm", JD_CFF_DIRECTION, 0;
    CFF_LTR = 0x1542, "Von links nach rechts", 0, 0;
    CFF_RTL = 0x1543, "Von rechts nach links", 0, 0;
    CFF_MARGINS = 0x1544, "Ränder|Flussdiagramm", JD_CFF_MARGINS, 0;
    CFF_MARGIN_0 = 0x1545, "Kein Rand", 0, 0;
    CFF_MARGIN_1 = 0x1546, "Schmal|Rand", 0, 0;
    CFF_MARGIN_2 = 0x1547, "Mittel|Rand", 0, 0;
    CFF_MARGIN_3 = 0x1548, "Breit|Rand", 0, 0;
    CFF_STYLE = 0x1549, "Formatvorlage|Flussdiagramm", 0, JD_QUICK_STYLES_L;
    CFF_STYLE_1 = 0x154A, "Hell|Flussdiagramm", 0, 0;
    CFF_STYLE_2 = 0x154B, "Grau|Flussdiagramm", 0, 0;
    CFF_STYLE_3 = 0x154C, "Farbig|Flussdiagramm", 0, 0;
    CFF_STYLE_4 = 0x154D, "Kontur|Flussdiagramm", 0, 0;
    // (JD52, RK-02) Bildtools › Format (picture_tools.rs)
    PIC_BRIGHTNESS = 0x1B40, "Helligkeit", JD_PIC_BRIGHTNESS, 0;
    PIC_BRIGHT_1 = 0x1B41, "+40 %|Helligkeit", 0, 0;
    PIC_BRIGHT_2 = 0x1B42, "+30 %|Helligkeit", 0, 0;
    PIC_BRIGHT_3 = 0x1B43, "+20 %|Helligkeit", 0, 0;
    PIC_BRIGHT_4 = 0x1B44, "+10 %|Helligkeit", 0, 0;
    PIC_BRIGHT_5 = 0x1B45, "Normal|Helligkeit", 0, 0;
    PIC_BRIGHT_6 = 0x1B46, "-10 %|Helligkeit", 0, 0;
    PIC_BRIGHT_7 = 0x1B47, "-20 %|Helligkeit", 0, 0;
    PIC_BRIGHT_8 = 0x1B48, "-30 %|Helligkeit", 0, 0;
    PIC_BRIGHT_9 = 0x1B49, "-40 %|Helligkeit", 0, 0;
    PIC_CONTRAST = 0x1B4A, "Kontrast", JD_PIC_CONTRAST, 0;
    PIC_CONTRAST_1 = 0x1B4B, "+40 %|Kontrast", 0, 0;
    PIC_CONTRAST_2 = 0x1B4C, "+30 %|Kontrast", 0, 0;
    PIC_CONTRAST_3 = 0x1B4D, "+20 %|Kontrast", 0, 0;
    PIC_CONTRAST_4 = 0x1B4E, "+10 %|Kontrast", 0, 0;
    PIC_CONTRAST_5 = 0x1B4F, "Normal|Kontrast", 0, 0;
    PIC_CONTRAST_6 = 0x1B50, "-10 %|Kontrast", 0, 0;
    PIC_CONTRAST_7 = 0x1B51, "-20 %|Kontrast", 0, 0;
    PIC_CONTRAST_8 = 0x1B52, "-30 %|Kontrast", 0, 0;
    PIC_CONTRAST_9 = 0x1B53, "-40 %|Kontrast", 0, 0;
    PIC_CORRECTIONS = 0x1B54, "Bildkorrekturoptionen …", 0, 0;
    PIC_AUTO_BALANCE = 0x1B55, "Automatischer Ausgleich", JD_PIC_AUTO_BALANCE, 0;
    PIC_COMPRESS = 0x1B56, "Bilder komprimieren", JD_PIC_COMPRESS, 0;
    PIC_ROTATE = 0x1B57, "Drehen|Bild", JD_ROTATE_RIGHT, 0;
    PIC_CROP = 0x1B58, "Zuschneiden", JD_PIC_CROP, JD_PIC_CROP_L;
    // the shape's context menu
    SHAPE_DATA_DEFINE = 0x1600, "Shape-Daten definieren", 0, 0;
    HYPERLINK = 0x1601, "Hyperlink", 0, 0;
    FORMAT_TEXT = 0x1602, "Text formatieren", 0, 0;
    FORMAT_LINE = 0x1603, "Linie formatieren", 0, 0;
    FORMAT_FILL = 0x1604, "Füllung formatieren", 0, 0;
    FORMAT_SHADOW = 0x1605, "Schatten formatieren", 0, 0;
    CONN_RESET = 0x1606, "Verbinder zurücksetzen", 0, 0;
    ADD_TO_MY_SHAPES = 0x1607, "Zu meinen Shapes hinzufügen", 0, 0;
    COMMENT_NEW = 0x1608, "Neuer Kommentar", 0, JD_COMMENT_NEW_L;
    // (JD15, SP-01) the dialog Shape-Name (dlg_shape_name.rs)
    SHAPE_NAME = 0x1609, "Shape-Name", 0, 0;
    // the stencil's menu (Shapes sidebar)
    STENCIL_CLOSE = 0x1700, "Schablone schließen", 0, 0;
    STENCIL_SAVE = 0x1701, "Schablone speichern", 0, 0;
    STENCIL_EDIT = 0x1702, "Schablone bearbeiten", 0, 0;
    STENCIL_VIEW_ICONS = 0x1703, "Symbole und Namen", 0, 0;
    STENCIL_VIEW_ICONS_ONLY = 0x1704, "Nur Symbole", 0, 0;
    STENCIL_VIEW_NAMES = 0x1705, "Nur Namen", 0, 0;
    STENCIL_NEW_MASTER = 0x1706, "Neues Master-Shape", 0, 0;
    STENCIL_ORDER = 0x1707, "Reihenfolge der Schablonen", 0, 0;
    MORE_SHAPES = 0x1708, "Weitere Shapes", JD_MORE_SHAPES, 0;
    // (JD9) the Shapes panel: view option, "Weitere Shapes" commands
    STENCIL_VIEW_DETAILS = 0x1709, "Symbole und Details", 0, 0;
    STENCIL_OPEN = 0x170A, "Schablone öffnen...", 0, 0;
    STENCIL_NEW_METRIC = 0x170B, "Neue Schablone (metrisch)", 0, 0;
    STENCIL_NEW_US = 0x170C, "Neue Schablone (US-Einheiten)", 0, 0;
    // (JD8 rest: pages) Entwurf › Größe: the paper sizes (page_size.rs)
    SIZE_LETTER = 0x1800, "Letter", 0, 0;
    SIZE_LEGAL = 0x1801, "Legal", 0, 0;
    SIZE_TABLOID = 0x1802, "Tabloid", 0, 0;
    SIZE_EXECUTIVE = 0x1803, "Executive", 0, 0;
    SIZE_A5 = 0x1804, "A5", 0, 0;
    SIZE_A4 = 0x1805, "A4", 0, 0;
    SIZE_A3 = 0x1806, "A3", 0, 0;
    SIZE_B5 = 0x1807, "B5 (JIS)", 0, 0;
    SIZE_B4 = 0x1808, "B4 (JIS)", 0, 0;
    // (JD15, RW-02) envelopes and the US government sizes
    SIZE_ENV_10 = 0x1809, "Umschlag #10", 0, 0;
    SIZE_ENV_DL = 0x180A, "Umschlag DL", 0, 0;
    SIZE_ENV_C4 = 0x180B, "Umschlag C4", 0, 0;
    SIZE_ENV_C5 = 0x180C, "Umschlag C5", 0, 0;
    SIZE_ENV_C6 = 0x180D, "Umschlag C6", 0, 0;
    SIZE_ENV_MONARCH = 0x180E, "Umschlag Monarch", 0, 0;
    SIZE_GOV_LETTER = 0x180F, "Government Letter", 0, 0;
    SIZE_GOV_LEGAL = 0x1810, "Government Legal", 0, 0;
    // (JD22) the commands of owned_cmds.rs' modules, ids 0x2200 .. 0x233F: each module has a
    // block of its own and runs its commands itself (owns / run / checked / available)
    // (JD22 pages) Entwurf › Hintergründe (backgrounds.rs), ids 0x2200 .. 0x223F
    BACKGROUNDS = 0x2200, "Hintergründe", 0, JD_BACKGROUNDS_L;
    BORDERS = 0x2201, "Rahmen und Titel", 0, JD_BORDERS_TITLES_L;
    BG_COLOR = 0x2202, "Hintergrundfarbe", JD_BACKGROUND_COLOR, 0;
    BG_NONE = 0x2203, "Kein Hintergrund", 0, 0;
    BORDER_NONE = 0x2204, "Kein Rahmen und Titel", 0, 0;
    // (JD22 format) shadows, Format wiederholen, tab stops (format_more.rs), ids 0x2240 .. 0x227F
    REPEAT_FORMAT = 0x2240, "Format wiederholen", 0, 0;
    SHAPE_EFFECTS = 0x2241, "Effekte|Formenarten", JD_EFFECTS, 0;
    TEXT_RULER = 0x2242, "Textlineal", JD_RULER, 0;
    TAB_STOPS = 0x2243, "Tabstopps", 0, 0;
    // (JD22 designs) the variants' menus (theme_parts.rs), ids 0x2280 .. 0x22BF
    THEME_COLORS_NEW = 0x2280, "Neue Designfarben erstellen...", 0, 0;
    EMB_AUTO = 0x2281, "Automatisch|Verzierung", 0, 0;
    EMB_LOW = 0x2282, "Niedrig|Verzierung", 0, 0;
    EMB_MEDIUM = 0x2283, "Mittel|Verzierung", 0, 0;
    EMB_HIGH = 0x2284, "Hoch|Verzierung", 0, 0;
    // (JD22 view) Ansicht (view_more.rs), ids 0x22C0 .. 0x22FF
    PRESENTATION = 0x22C0, "Präsentationsmodus", JD_PRESENTATION, JD_PRESENTATION_L;
    STAMP_TOOL = 0x22C1, "Stempel", 0, 0;
    CENTER_DRAWING = 0x22C2, "Zeichnung zentrieren", 0, 0;
    RULER_GRID = 0x22C3, "Lineal und Gitternetz", 0, 0;
    // (JD22 panes) task panes, print headers and footers (panes_more.rs), ids 0x2300 .. 0x233F
    PANE_NAVIGATION = 0x2300, "Navigation", 0, 0;
    PANE_EXPLORER = 0x2301, "Zeichnungsexplorer", JD_DRAWING_EXPLORER, 0;
    PANE_LAYERS = 0x2302, "Ebenen|Bereich", JD_LAYER_PROPERTIES, 0;
    HEADER_FOOTER = 0x2303, "Kopf- und Fußzeile", 0, 0;
    // the menu of the Zeichnungsexplorer's shapes and pages: the node chosen there deleted
    EXPLORER_DELETE = 0x2304, "Löschen|Zeichnungsexplorer", 0, 0;
    // (JD18) Daten: Externe Daten, Datengrafiken (JD19), Daten anzeigen, Einblenden/Ausblenden,
    // Erweiterte Datenverknüpfung (FEATURES 3.7); data_cmds.rs says when they can run
    DATA_QUICK_IMPORT = 0x1900, "Schnellimport", 0, JD_QUICK_IMPORT_L;
    DATA_CUSTOM_IMPORT = 0x1901, "Benutzerdefinierter Import", 0, JD_CUSTOM_IMPORT_L;
    DATA_REFRESH_ALL = 0x1902, "Alle aktualisieren", JD_REFRESH_ALL, JD_REFRESH_ALL_L;
    DATA_REFRESH = 0x1903, "Daten aktualisieren...", JD_REFRESH_ALL, 0;
    DATA_TEXT_DRAWING = 0x1904, "Zeichnung aus Text", 0, JD_CUSTOM_IMPORT_L;
    DATA_GRAPHICS = 0x1905, "Datengrafiken", 0, JD_ADVANCED_DG;
    DG_POSITION = 0x1906, "Position|Datengrafik", JD_DG_POSITION, 0;
    DG_CONFIGURE = 0x1907, "Konfigurieren|Datengrafik", JD_DG_CONFIGURE, 0;
    DG_AUTO_SPACE = 0x1908, "Automatischer Abstand", JD_AUTO_SPACE, 0;
    DATA_LEGEND = 0x1909, "Legende einfügen", 0, JD_LEGEND_L;
    PANE_SHAPE_DATA_WINDOW = 0x190A, "Fenster „Shape-Daten“", JD_SHAPE_DATA, 0;
    PANE_EXTERNAL_DATA = 0x190B, "Fenster „Externe Daten“", JD_EXTERNAL_DATA, 0;
    PANE_DG_FIELDS = 0x190C, "Datengrafikfelder", JD_DG_FIELDS, 0;
    DATA_LINK = 0x190D, "Daten verknüpfen", JD_LINK_DATA, 0;
    DATA_ADVANCED_DG = 0x190E, "Erweiterte Datengrafiken", JD_ADVANCED_DG, 0;
    // (JD18) the menus of the pane Externe Daten (AB-11) and of a linked shape
    DATA_SOURCE_REMOVE = 0x1910, "Datenquelle entfernen", 0, 0;
    DATA_SOURCE_RENAME = 0x1911, "Datenquelle umbenennen", 0, 0;
    DATA_COLUMNS = 0x1912, "Spalteneinstellungen...", 0, 0;
    DATA_SELECT_LINKED = 0x1913, "Verknüpfte Shapes auswählen", 0, 0;
    DATA_UNLINK = 0x1914, "Verknüpfung mit Zeile aufheben", 0, 0;
    DATA_REFRESH_SETTINGS = 0x1915, "Aktualisierung konfigurieren...", 0, 0;
    DATA_CONFLICTS = 0x1916, "Aktualisierungskonflikte", 0, 0;
    // (JD18, RD-03) Alle aktualisieren's menu: new rows linked by the comparisons of Daten
    // verknüpfen (data_refresh.rs)
    DATA_AUTO_LINK_REFRESH = 0x1920, "Nach Aktualisierung automatisch verknüpfen", 0, 0;
    // (JD18, AB-11) the pane Externe Daten's Verknüpfung aufheben: the selected rows' shapes
    DATA_UNLINK_ROWS = 0x1960, "Verknüpfung aufheben", 0, 0;
    // (JD21 layout) Entwurf › Layout › Seitenlayout neu anordnen with its styles, Start ›
    // Anordnen › Positionieren: spacing, distribution, page breaks, Diagramm drehen
    // (layout_cmds.rs, dlg_layout.rs)
    RELAYOUT = 0x1C40, "Seitenlayout neu anordnen", JD_RELAYOUT, JD_RELAYOUT_L;
    LAYOUT_FLOW_DOWN = 0x1C41, "Flussdiagramm (von oben nach unten)", JD_LAYOUT_FLOW_DOWN, 0;
    LAYOUT_FLOW_UP = 0x1C42, "Flussdiagramm (von unten nach oben)", JD_LAYOUT_FLOW_UP, 0;
    LAYOUT_FLOW_RIGHT = 0x1C43, "Flussdiagramm (von links nach rechts)", JD_LAYOUT_FLOW_RIGHT, 0;
    LAYOUT_FLOW_LEFT = 0x1C44, "Flussdiagramm (von rechts nach links)", JD_LAYOUT_FLOW_LEFT, 0;
    LAYOUT_HIER_DOWN = 0x1C45, "Hierarchie (von oben nach unten)", JD_LAYOUT_HIERARCHY, 0;
    LAYOUT_HIER_UP = 0x1C46, "Hierarchie (von unten nach oben)", JD_LAYOUT_HIERARCHY, 0;
    LAYOUT_HIER_RIGHT = 0x1C47, "Hierarchie (von links nach rechts)", JD_LAYOUT_HIERARCHY, 0;
    LAYOUT_HIER_LEFT = 0x1C48, "Hierarchie (von rechts nach links)", JD_LAYOUT_HIERARCHY, 0;
    LAYOUT_TREE_DOWN_RIGHT = 0x1C49, "Kompakte Struktur (nach unten, dann rechts)", JD_LAYOUT_COMPACT, 0;
    LAYOUT_TREE_RIGHT_DOWN = 0x1C4A, "Kompakte Struktur (nach rechts, dann unten)", JD_LAYOUT_COMPACT, 0;
    LAYOUT_TREE_DOWN_LEFT = 0x1C4B, "Kompakte Struktur (nach unten, dann links)", JD_LAYOUT_COMPACT, 0;
    LAYOUT_TREE_LEFT_DOWN = 0x1C4C, "Kompakte Struktur (nach links, dann unten)", JD_LAYOUT_COMPACT, 0;
    LAYOUT_RADIAL = 0x1C4D, "Radial", JD_LAYOUT_RADIAL, 0;
    LAYOUT_CIRCULAR = 0x1C4E, "Kreisförmig", JD_LAYOUT_CIRCULAR, 0;
    LAYOUT_MORE = 0x1C4F, "Weitere Layoutoptionen...", 0, 0;
    AUTO_SPACE = 0x1C50, "Automatischer Abstand", JD_AUTO_SPACE, 0;
    AUTO_ALIGN_SPACE = 0x1C51, "Automatische Ausrichtung und Abstände", JD_AUTO_ALIGN_SPACE, 0;
    SPACING_OPTIONS = 0x1C52, "Abstandsoptionen...", JD_SPACING_OPTIONS, 0;
    DISTRIBUTE_MORE = 0x1C53, "Weitere Verteilungsoptionen...", 0, 0;
    MOVE_OFF_BREAKS = 0x1C54, "Von Seitenumbrüchen verschieben", JD_MOVE_OFF_BREAKS, 0;
    AVOID_BREAKS = 0x1C55, "Seitenumbrüche vermeiden", 0, 0;
    DIAGRAM_ROTATE_LEFT = 0x1C56, "Diagramm um 90° nach links drehen", JD_ROTATE_LEFT, 0;
    DIAGRAM_ROTATE_RIGHT = 0x1C57, "Diagramm um 90° nach rechts drehen", JD_ROTATE_RIGHT, 0;
    DIAGRAM_FLIP_V = 0x1C58, "Diagramm vertikal spiegeln", JD_FLIP_V, 0;
    DIAGRAM_FLIP_H = 0x1C59, "Diagramm horizontal spiegeln", JD_FLIP_H, 0;
    // (JD21 jumps) the dialog Verbinder-Verhalten (line jumps per connector, jumps_ui.rs)
    CONN_BEHAVIOR = 0x1C20, "Verbinder-Verhalten", 0, 0;
    // (JD21 ops) the shape operations, Entwicklertools › Shape-Design › Vorgänge in Visio, until
    // JD23 in Start › Anordnen › Gruppieren › Vorgänge (shapeops_cmds.rs)
    OP_UNION = 0x1C00, "Gesamtmenge", JD_OP_UNION, 0;
    OP_COMBINE = 0x1C01, "Kombinieren", JD_OP_COMBINE, 0;
    OP_FRAGMENT = 0x1C02, "In Einzelmengen zerlegen", JD_OP_FRAGMENT, 0;
    OP_INTERSECT = 0x1C03, "Schnittmenge bilden", JD_OP_INTERSECT, 0;
    OP_SUBTRACT = 0x1C04, "Subtrahieren", JD_OP_SUBTRACT, 0;
    UPDATE_ALIGN_BOX = 0x1C08, "Ausrichtungsfeld aktualisieren", 0, 0;
    // (JD21 autoconn) the connector tool for one connector, then the pointer (CN-11; the
    // shape's menu, JD22's mini toolbar)
    CONNECTOR_ONCE = 0x1C60, "Einen Verbinder zeichnen", JD_CONNECTOR, 0;
    // (JD21 tools) Ansicht › Add-Ons: Shapes nummerieren, vervielfältigen (Array), Maßlinien;
    // Kategorien; container styles 7-14 and Einfügen › Container in them (addons.rs)
    DIMENSIONS = 0x1CA0, "Maßlinien", JD_DIMENSION, JD_DIMENSION_L;
    NUMBER_SHAPES = 0x1CA1, "Shapes nummerieren", JD_NUMBER_SHAPES, JD_NUMBER_SHAPES_L;
    NUMBER_ON_DROP = 0x1CA2, "Beim Ablegen weiterzählen", 0, 0;
    ARRAY_SHAPES = 0x1CA3, "Shapes vervielfältigen", JD_ARRAY_SHAPES, JD_ARRAY_SHAPES_L;
    DIM_HORIZONTAL = 0x1CA4, "Maßlinie horizontal", JD_DIMENSION, 0;
    DIM_VERTICAL = 0x1CA5, "Maßlinie vertikal", JD_DIMENSION, 0;
    DIM_ALIGNED = 0x1CA6, "Maßlinie ausgerichtet", JD_DIMENSION, 0;
    CATEGORIES = 0x1CA7, "Kategorien", JD_SHOW_TAGS, 0;
    CT_STYLE_7 = 0x1CA8, "Leiste|Container", JD_CONTAINER, 0;
    CT_STYLE_8 = 0x1CA9, "Doppelrahmen|Container", JD_CONTAINER, 0;
    CT_STYLE_9 = 0x1CAA, "Schiefer|Container", JD_CONTAINER, 0;
    CT_STYLE_10 = 0x1CAB, "Reiter|Container", JD_CONTAINER, 0;
    CT_STYLE_11 = 0x1CAC, "Kopflinie|Container", JD_CONTAINER, 0;
    CT_STYLE_12 = 0x1CAD, "Klammer|Container", JD_CONTAINER, 0;
    CT_STYLE_13 = 0x1CAE, "Signal|Container", JD_CONTAINER, 0;
    CT_STYLE_14 = 0x1CAF, "Kopf unten|Container", JD_CONTAINER, 0;
    CONTAINER_7 = 0x1CB0, "Leiste|Container", JD_CONTAINER, 0;
    CONTAINER_8 = 0x1CB1, "Doppelrahmen|Container", JD_CONTAINER, 0;
    CONTAINER_9 = 0x1CB2, "Schiefer|Container", JD_CONTAINER, 0;
    CONTAINER_10 = 0x1CB3, "Reiter|Container", JD_CONTAINER, 0;
    CONTAINER_11 = 0x1CB4, "Kopflinie|Container", JD_CONTAINER, 0;
    CONTAINER_12 = 0x1CB5, "Klammer|Container", JD_CONTAINER, 0;
    CONTAINER_13 = 0x1CB6, "Signal|Container", JD_CONTAINER, 0;
    CONTAINER_14 = 0x1CB7, "Kopf unten|Container", JD_CONTAINER, 0;
    // (JD21 groups) Shape ändern (Start › Bearbeiten), Zu Gruppe hinzufügen, Aus Gruppe entfernen,
    // Gruppe öffnen / schließen, Verhalten (change_shape.rs, groups_cmds.rs, groups_view.rs)
    CHANGE_SHAPE = 0x1C80, "Shape ändern", 0, JD_CHANGE_SHAPE_L;
    ADD_TO_GROUP = 0x1C81, "Zu Gruppe hinzufügen", 0, 0;
    REMOVE_FROM_GROUP = 0x1C82, "Aus Gruppe entfernen", 0, 0;
    OPEN_GROUP = 0x1C83, "Gruppe öffnen", 0, 0;
    CLOSE_GROUP = 0x1C84, "Gruppe schließen", 0, 0;
    GROUP_BEHAVIOR = 0x1C85, "Verhalten...", 0, 0;
    // (JD21 glue) Start › Tools › Verbindungspunkt (RS-17, CN-01) and the kinds of a chosen
    // connection point (its context menu)
    CONN_POINT_TOOL = 0x1CC0, "Verbindungspunkt|Tool", JD_CONNECTION_POINT, JD_CONNECTION_POINT_L;
    CPOINT_INWARD = 0x1CC1, "Nach innen", 0, 0;
    CPOINT_OUTWARD = 0x1CC2, "Nach außen", 0, 0;
    CPOINT_BOTH = 0x1CC3, "Nach innen und außen", 0, 0;
    // (JD19) data graphics (data_graphics*.rs): Legende einfügen ▾, Erweiterte Datengrafiken ▾,
    // the shape's menu Daten ▸ Datengrafik bearbeiten, Position ▾
    DG_LEGEND_H = 0x1980, "Horizontal|Legende", 0, 0;
    DG_LEGEND_V = 0x1981, "Vertikal|Legende", 0, 0;
    DG_NEW = 0x1982, "Neue Datengrafik erstellen ...", 0, 0;
    DG_EDIT_GRAPHIC = 0x1983, "Datengrafik bearbeiten ...", 0, 0;
    DG_RENAME = 0x1984, "Umbenennen|Datengrafik", 0, 0;
    DG_DUPLICATE = 0x1985, "Duplizieren|Datengrafik", 0, 0;
    DG_DELETE = 0x1986, "Löschen|Datengrafik", 0, 0;
    DG_SELECT_SHAPES = 0x1987, "Shapes mit dieser Grafik auswählen", 0, 0;
    DG_NONE = 0x1988, "Keine Datengrafik", 0, 0;
    DG_POS_H0 = 0x1990, "Weit links|Position", 0, 0;
    DG_POS_H1 = 0x1991, "Linker Rand|Position", 0, 0;
    DG_POS_H2 = 0x1992, "Links|Position", 0, 0;
    DG_POS_H3 = 0x1993, "Zentriert|Position", 0, 0;
    DG_POS_H4 = 0x1994, "Rechts|Position", 0, 0;
    DG_POS_H5 = 0x1995, "Rechter Rand|Position", 0, 0;
    DG_POS_H6 = 0x1996, "Weit rechts|Position", 0, 0;
    DG_POS_V0 = 0x1998, "Unterhalb|Position", 0, 0;
    DG_POS_V1 = 0x1999, "Unterer Rand|Position", 0, 0;
    DG_POS_V2 = 0x199A, "Unten|Position", 0, 0;
    DG_POS_V3 = 0x199B, "Mittig|Position", 0, 0;
    DG_POS_V4 = 0x199C, "Oben|Position", 0, 0;
    DG_POS_V5 = 0x199D, "Oberer Rand|Position", 0, 0;
    DG_POS_V6 = 0x199E, "Oberhalb|Position", 0, 0;
    // (JD19) Überprüfen › Berichte, the report table's menu, Datei › Exportieren › Daten
    // exportieren (reports*.rs)
    REPORTS = 0x19C0, "Shape-Berichte", JD_SHAPE_REPORTS, JD_SHAPE_REPORTS_L;
    REPORT_REFRESH = 0x19C1, "Bericht aktualisieren", JD_REPORT_REFRESH, 0;
    DATA_EXPORT = 0x19C2, "Daten exportieren", JD_DATA_EXPORT, JD_DATA_EXPORT_L;
    // (JD28) Organigramm (orgchart_ui.rs, orgchart_wizard.rs): 0x1D00..0x1D3F
    // the register Organigramm (orgchart_cmds.rs); 0x1D20..0x1D2F: a card's menu rows
    ORG_LAYOUT = 0x1D00, "Layout|Organigramm", JD_ORG_LAYOUT, JD_ORG_LAYOUT_L;
    ORG_ARR_CENTRED = 0x1D01, "Horizontal, zentriert", JD_ORG_ARR_CENTRED, 0;
    ORG_ARR_LEFT = 0x1D02, "Horizontal, linksbündig", JD_ORG_ARR_LEFT, 0;
    ORG_ARR_RIGHT = 0x1D03, "Horizontal, rechtsbündig", JD_ORG_ARR_RIGHT, 0;
    ORG_ARR_VRIGHT = 0x1D04, "Vertikal, rechts", JD_ORG_ARR_VRIGHT, 0;
    ORG_ARR_VLEFT = 0x1D05, "Vertikal, links", JD_ORG_ARR_VLEFT, 0;
    ORG_ARR_BOTH = 0x1D06, "Vertikal, beidseitig", JD_ORG_ARR_BOTH, 0;
    ORG_RELAYOUT = 0x1D07, "Neu layouten", JD_ORG_RELAYOUT, JD_ORG_RELAYOUT_L;
    ORG_FIT = 0x1D08, "Optimal an Seite anpassen", JD_ORG_FIT, 0;
    ORG_SPACE_MORE = 0x1D09, "Abstand vergrößern", JD_ORG_SPACE_MORE, 0;
    ORG_SPACE_LESS = 0x1D0A, "Abstand verkleinern", JD_ORG_SPACE_LESS, 0;
    ORG_MOVE_BACK = 0x1D0B, "Nach links/oben verschieben", JD_ORG_MOVE_LEFT, 0;
    ORG_MOVE_ON = 0x1D0C, "Nach rechts/unten verschieben", JD_ORG_MOVE_RIGHT, 0;
    ORG_COLLAPSE = 0x1D0D, "Untergeordnete ein-/ausblenden", JD_ORG_SUBORDINATES, 0;
    ORG_STYLE_EDGE = 0x1D0E, "Karte mit Leiste", JD_ORG_STYLE_EDGE, 0;
    ORG_STYLE_BAND = 0x1D0F, "Karte mit Band", JD_ORG_STYLE_BAND, 0;
    ORG_CHANGE_TYPE = 0x1D10, "Positionstyp ändern", JD_ORG_POSITION_TYPE, 0;
    ORG_KIND_EXECUTIVE = 0x1D11, "Führung", 0, 0;
    ORG_KIND_MANAGER = 0x1D12, "Leitung", 0, 0;
    ORG_KIND_POSITION = 0x1D13, "Position|Organigramm", 0, 0;
    ORG_KIND_ASSISTANT = 0x1D14, "Assistenz", 0, 0;
    ORG_KIND_CONSULTANT = 0x1D15, "Beratung", 0, 0;
    ORG_KIND_VACANCY = 0x1D16, "Freie Stelle", 0, 0;
    ORG_KIND_STAFF = 0x1D17, "Mitarbeitende", 0, 0;
    ORG_PHOTO_INSERT = 0x1D18, "Bild einfügen", JD_ORG_PICTURE_INSERT, JD_ORG_PICTURE_INSERT_L;
    ORG_PHOTO_DELETE = 0x1D19, "Bild löschen", JD_ORG_PICTURE_DELETE, 0;
    ORG_PHOTO_SHOW = 0x1D1A, "Bild ein-/ausblenden", JD_ORG_PICTURE_SHOW, 0;
    ORG_EXPORT = 0x1D1B, "Exportieren|Organigramm", JD_ORG_EXPORT, JD_ORG_EXPORT_L;
    ORG_COMPARE = 0x1D1C, "Vergleichen", JD_ORG_COMPARE, JD_ORG_COMPARE_L;
    ORG_SYNC = 0x1D1D, "Synchronisieren", JD_ORG_SYNC, JD_ORG_SYNC_L;
    ORG_IMPORT = 0x1D30, "Organigramm-Assistent", JD_ORG_IMPORT, JD_ORG_IMPORT_L;
    // Shapes › Höhe, Breite; Bild › Mehrere Bilder (orgchart_cmds.rs)
    ORG_HEIGHT_MORE = 0x1D31, "Höhe vergrößern", JD_ORG_HEIGHT_MORE, 0;
    ORG_HEIGHT_LESS = 0x1D32, "Höhe verkleinern", JD_ORG_HEIGHT_LESS, 0;
    ORG_WIDTH_MORE = 0x1D33, "Breite vergrößern", JD_ORG_WIDTH_MORE, 0;
    ORG_WIDTH_LESS = 0x1D34, "Breite verkleinern", JD_ORG_WIDTH_LESS, 0;
    ORG_PHOTOS = 0x1D35, "Mehrere Bilder", JD_ORG_PICTURES_MULTIPLE, 0;
    // (JD49) Organigramm › Shapes, the gallery of the eleven styles (orgchart_styles.rs): 0x1D40..0x1D4F
    ORG_DESIGNS = 0x1D40, "Stile|Organigramm", JD_ORG_STYLE_EDGE, 0;
    ORG_DESIGN_CARDS = 0x1D41, "Karten|Organigramm-Stil", 0, 0;
    ORG_DESIGN_PIPS = 0x1D42, "Augenzahl|Organigramm-Stil", 0, 0;
    ORG_DESIGN_PETALS = 0x1D43, "Blütenblätter|Organigramm-Stil", 0, 0;
    ORG_DESIGN_BOUND = 0x1D44, "Eingebunden|Organigramm-Stil", 0, 0;
    ORG_DESIGN_BELT = 0x1D45, "Gürtel|Organigramm-Stil", 0, 0;
    ORG_DESIGN_NOTCH = 0x1D46, "Kerbe|Organigramm-Stil", 0, 0;
    ORG_DESIGN_COIN = 0x1D47, "Münze|Organigramm-Stil", 0, 0;
    ORG_DESIGN_PERSPECTIVE = 0x1D48, "Perspektive|Organigramm-Stil", 0, 0;
    ORG_DESIGN_SHAPES = 0x1D49, "Formenspiel|Organigramm-Stil", 0, 0;
    ORG_DESIGN_STONE = 0x1D4A, "Stein|Organigramm-Stil", 0, 0;
    ORG_DESIGN_SLATE = 0x1D4B, "Tafel|Organigramm-Stil", 0, 0;
    // (JD33) Zeitachsen-Tools › Zeitachse (timeline_ui.rs): 0x2600..0x260F
    TL_CONFIGURE = 0x2600, "Zeitachse konfigurieren...", JD_TL_CONFIGURE, 0;
    TL_MILESTONE = 0x2601, "Meilenstein einfügen", JD_TL_MILESTONE, 0;
    TL_INTERVAL = 0x2602, "Intervall einfügen", JD_TL_INTERVAL, 0;
    TL_EXPAND = 0x2603, "Zeitachse erweitern...", JD_TL_EXPAND, 0;
    TL_SYNC = 0x2604, "Synchronisieren...|Zeitachse", JD_TL_SYNC, 0;
    TL_MARKER = 0x2605, "Datum und Beschreibung...", 0, 0;
    // (JD40) Gantt-Diagramm-Tools › Gantt-Diagramm, Kalender-Tools › Kalender (schedule_ui.rs):
    // 0x2740..0x275F
    GANTT_OPTIONS = 0x2740, "Gantt-Optionen...", JD_GANTT_OPTIONS, 0;
    GANTT_TASK_NEW = 0x2741, "Vorgang einfügen", JD_GANTT_TASK_NEW, 0;
    GANTT_MILESTONE_NEW = 0x2742, "Meilenstein einfügen|Gantt", JD_GANTT_MILESTONE_NEW, 0;
    GANTT_TASK_DELETE = 0x2743, "Vorgang löschen", JD_GANTT_TASK_DELETE, 0;
    GANTT_INDENT = 0x2744, "Einzug vergrößern|Gantt", JD_INDENT_MORE, 0;
    GANTT_OUTDENT = 0x2745, "Einzug verkleinern|Gantt", JD_INDENT_LESS, 0;
    GANTT_LINK = 0x2746, "Vorgänge verknüpfen", JD_GANTT_LINK, 0;
    GANTT_UNLINK = 0x2747, "Verknüpfung lösen", JD_GANTT_UNLINK, 0;
    GANTT_TASK_EDIT = 0x2748, "Vorgang bearbeiten...", 0, 0;
    GANTT_IMPORT = 0x2749, "Vorgänge importieren...", JD_GANTT_IMPORT, 0;
    GANTT_EXPORT = 0x274A, "Vorgänge exportieren...", JD_GANTT_EXPORT, 0;
    CAL_CONFIGURE = 0x2750, "Kalender konfigurieren...", JD_CAL_MONTH, 0;
    CAL_APPOINTMENT_NEW = 0x2751, "Termin einfügen", JD_CAL_APPOINTMENT, 0;
    CAL_IMPORT = 0x2752, "Termine importieren...", JD_CAL_IMPORT, 0;
    CAL_ENTRY_EDIT = 0x2753, "Termin bearbeiten...", 0, 0;
    // (JD51) Gantt-Diagramm › Spalten, Navigation, Arbeitszeit (schedule_ui.rs)
    GANTT_COL_INSERT = 0x2754, "Spalte einfügen...", JD_GANTT_COL_INSERT, 0;
    GANTT_COL_HIDE = 0x2755, "Spalte ausblenden...", JD_GANTT_COL_HIDE, 0;
    GANTT_PREV = 0x2756, "Zurück|Gantt", JD_GANTT_PREV, 0;
    GANTT_NEXT = 0x2757, "Weiter|Gantt", JD_GANTT_NEXT, 0;
    GANTT_GO_START = 0x2758, "Zum Anfang|Gantt", JD_GANTT_GO_START, 0;
    GANTT_GO_FINISH = 0x2759, "Zum Ende|Gantt", JD_GANTT_GO_FINISH, 0;
    GANTT_SCROLL_TASK = 0x275A, "Zum Vorgang", JD_GANTT_SCROLL_TASK, 0;
    GANTT_WORKTIME = 0x275B, "Arbeitszeit...", JD_GANTT_WORKTIME, 0;
    // (JD51) Plan of the building plans and the walls' menu (plan_register.rs): 0x2800..0x280F
    PLAN_TO_WALLS = 0x2800, "In Wände konvertieren...", JD_PLAN_TO_WALLS, JD_PLAN_TO_WALLS_L;
    PLAN_DISPLAY = 0x2801, "Anzeigeoptionen...|Plan", JD_PLAN_DISPLAY, JD_PLAN_DISPLAY_L;
    PLAN_DIMENSION = 0x2802, "Bemaßung hinzufügen", JD_PLAN_DIMENSION, 0;
    PLAN_GUIDE = 0x2803, "Führungslinie hinzufügen", JD_PLAN_GUIDE, 0;
    PLAN_DISPLAY_SHAPE = 0x2804, "Anzeigeoptionen festlegen...", JD_PLAN_DISPLAY, 0;
    // (JD51) Plan in its form for space plans (plan_register.rs): 0x2810..0x281F
    PLAN_LABEL = 0x2810, "Shapes beschriften...", JD_PLAN_LABEL, JD_PLAN_LABEL_L;
    PLAN_CATEGORY = 0x2811, "Kategorie zuweisen...", JD_PLAN_CATEGORY, JD_PLAN_CATEGORY_L;
    PLAN_IMPORT = 0x2812, "Daten importieren...|Plan", JD_PLAN_IMPORT, JD_PLAN_IMPORT_L;
    PLAN_REFRESH = 0x2813, "Aktualisieren|Plan", JD_REFRESH_ALL, JD_REFRESH_ALL_L;
    PLAN_EXPLORER = 0x2814, "Explorer-Fenster", JD_PLAN_EXPLORER, 0;
    // (JD51) Verfahrenstechnik (process_register.rs): 0x2820..0x282F
    PE_RENUMBER = 0x2820, "Neu nummerieren...", JD_PE_RENUMBER, JD_PE_RENUMBER_L;
    PE_TAG_APPLY = 0x2821, "Kennzeichenformat anwenden...", JD_PE_TAG_APPLY, 0;
    PE_COMPONENTS = 0x2822, "Komponenten-Explorer", JD_PE_COMPONENTS, 0;
    PE_CONNECTIONS = 0x2823, "Anschluss-Explorer", JD_PE_CONNECTIONS, 0;
    PE_TAG_EDIT = 0x2824, "Kennzeichenformat bearbeiten...", JD_PE_TAG_EDIT, 0;
    PE_CONVERT = 0x2825, "In Komponenten umwandeln...", JD_PE_CONVERT, 0;
    PE_OPTIONS = 0x2826, "Diagrammoptionen...", JD_PE_OPTIONS, 0;
    // (JD20 Kommentare) Überprüfen › Kommentare (comments_ui.rs)
    COMMENTS_PANE = 0x1E80, "Kommentarbereich", JD_COMMENTS, JD_COMMENTS_L;
    COMMENT_TAGS = 0x1E81, "Tags anzeigen", JD_SHOW_TAGS, 0;
    // (JD20 a11y) Überprüfen › Barrierefreiheit, the shape's Alternativtext, the link history
    // Zurück / Vorwärts (a11y_check.rs, dlg_alt_text.rs, link_nav.rs; QuickInfo is SCREEN_TIP)
    A11Y_CHECK = 0x1E40, "Barrierefreiheit überprüfen", 0, JD_ACCESSIBILITY_L;
    ALT_TEXT = 0x1E41, "Alternativtext bearbeiten...", 0, 0;
    LINK_BACK = 0x1E42, "Zurück|Link", JD_LINK_BACK, 0;
    LINK_FORWARD = 0x1E43, "Vorwärts|Link", JD_LINK_FORWARD, 0;
    // (JD20 spell) Überprüfen › Dokumentprüfung and Sprache (dlg_spell.rs, dlg_lang.rs)
    SPELLING = 0x1E00, "Rechtschreibung", 0, JD_SPELLING_L;
    LANGUAGE = 0x1E01, "Sprache", 0, JD_LANGUAGE_L;
    PROOF_LANG = 0x1E02, "Sprache für die Korrekturhilfen festlegen…", JD_PROOF_LANGUAGE, 0;
    LANG_PREFS = 0x1E03, "Spracheinstellungen", 0, 0;
    // (JD50) Schablone und Master bearbeiten (master_edit.rs): the stencil's menu, a tile's
    // Master bearbeiten ▸, the register Master-Tools › Master bearbeiten, a shape's menu
    STENCIL_SAVE_AS = 0x2900, "Schablone speichern unter...", 0, 0;
    DOC_STENCIL = 0x2901, "Dokumentschablone anzeigen", 0, 0;
    MASTER_PROPS = 0x2902, "Master-Eigenschaften...", 0, JD_SHAPESHEET_L;
    MASTER_ICON = 0x2903, "Symbol bearbeiten...", 0, JD_PICTURES_L;
    MASTER_EDIT = 0x2904, "Master-Shape bearbeiten", 0, 0;
    MASTER_CLOSE = 0x2905, "Master schließen", 0, JD_CLOSE_L;
    MASTER_DISCARD = 0x2906, "Änderungen verwerfen", 0, 0;
    MASTER_ICON_RENDER = 0x2907, "Symbol neu erzeugen", 0, 0;
    MASTER_FIT = 0x2908, "Seite an Shapes anpassen", 0, 0;
    INSTANCE_MASTER = 0x2909, "Master bearbeiten", 0, 0;
    // (JD50, MS-08) Formatvorlagen (master_edit/styles.rs)
    STYLE_DEFINE = 0x290A, "Formatvorlage definieren...", 0, 0;
    STYLE_APPLY = 0x290B, "Formatvorlage...", 0, 0;
    USE_MASTER_FORMAT = 0x290C, "Format des Masters verwenden", 0, 0;
}

/// a command's handler: what it does (the function behind it exists)
pub(crate) type Handler = fn(&mut Diagrammer, &mut Ui);

// the commands that work today; later stages add their line here (and to CHECKED)
static HANDLERS: &[(u32, Handler)] = &[
    (NEW, |a, ui| a.open_backstage(ui, crate::backstage::PAGE_NEW)),
    (OPEN, |a, ui| a.open_backstage(ui, crate::backstage::PAGE_OPEN)),
    (PRINT, |a, ui| a.open_backstage(ui, crate::backstage::PAGE_PRINT)),
    (EXPORT, |a, ui| a.open_backstage(ui, crate::backstage::PAGE_EXPORT)),
    (OPTIONS, |a, ui| a.open_backstage(ui, crate::backstage::PAGE_OPTIONS)),
    (INFO, |a, ui| a.open_backstage(ui, crate::backstage::PAGE_INFO)),
    (POINTER, |a, _| a.tool = POINTER),
    (GRID, |a, _| a.view_grid = !a.view_grid),
    (FIT_WINDOW, |a, _| a.canvas.request_fit()),
    (PAGE_WIDTH, |a, _| crate::viewer::page_width(a)),
    (PAGE_NEXT, |a, ui| a.page_step(ui, 1)),
    (PAGE_PREV, |a, ui| a.page_step(ui, -1)),
    (PAGES_ALL, |a, ui| {
        a.pages_menu = true;
        ui.repass();
    }),
    (CLOSE, |a, ui| crate::viewer::close(a, ui)),
    (PAGE_SETUP, |a, ui| crate::print_ui::open_setup(a, ui, 0)),
    (LAYOUT_ROUTING, |a, ui| crate::print_ui::open_setup(a, ui, 4)),
    (ZOOM_IN, |a, _| a.zoom_step(1)),
    (ZOOM_OUT, |a, _| a.zoom_step(-1)),
    (FORMAT_PANE, |a, _| a.panes.show(crate::panes::P_FORMAT)),
    (PANE_SHAPES, |a, _| a.panes.toggle(crate::panes::P_SHAPES)),
    (SHAPES_BAR, |a, _| a.panes.toggle(crate::panes::P_SHAPES)),
    (PANE_FORMAT, |a, _| a.panes.toggle(crate::panes::P_FORMAT)),
    (PANE_SIZEPOS, |a, _| a.panes.toggle(crate::panes::P_SIZEPOS)),
    (PANE_DATA, |a, _| a.panes.toggle(crate::panes::P_DATA)),
    (PANE_PANZOOM, |a, _| a.panes.toggle(crate::panes::P_PANZOOM)),
    // (JD7) editing: files, undo, the clipboard, tools, arrange, group, text, view toggles
    (SAVE, |a, ui| crate::edit_doc::save(a, ui, false)),
    (SAVE_AS, |a, ui| crate::edit_doc::save(a, ui, true)),
    (UNDO, crate::edit_cmds::undo),
    (REDO, crate::edit_cmds::redo),
    (CUT, crate::edit_cmds::cut),
    (COPY, crate::edit_cmds::copy),
    (PASTE, crate::edit_cmds::paste),
    (DUPLICATE, crate::edit_cmds::duplicate),
    (SELECT_ALL, crate::edit_cmds::select_all),
    (CONNECTOR_TOOL, |a, _| crate::edit_cmds::tool(a, CONNECTOR_TOOL)),
    (INSERT_CONNECTOR, |a, _| crate::edit_cmds::tool(a, CONNECTOR_TOOL)),
    (TEXT_TOOL, |a, _| crate::edit_cmds::tool(a, TEXT_TOOL)),
    (TEXT_BOX, |a, _| crate::edit_cmds::tool(a, TEXT_TOOL)),
    (TEXT_BOX_H, |a, _| crate::edit_cmds::tool(a, TEXT_TOOL)),
    (RECTANGLE, |a, _| crate::edit_cmds::tool(a, RECTANGLE)),
    (ELLIPSE, |a, _| crate::edit_cmds::tool(a, ELLIPSE)),
    (LINE_TOOL, |a, _| crate::edit_cmds::tool(a, LINE_TOOL)),
    (PENCIL, |a, _| crate::edit_cmds::tool(a, PENCIL)),
    (BRING_FRONT, |a, ui| crate::edit_cmds::arrange(a, ui, diagram_core::ops::Z::Front)),
    (BRING_FORWARD, |a, ui| crate::edit_cmds::arrange(a, ui, diagram_core::ops::Z::Forward)),
    (SEND_BACK, |a, ui| crate::edit_cmds::arrange(a, ui, diagram_core::ops::Z::Back)),
    (SEND_BACKWARD, |a, ui| crate::edit_cmds::arrange(a, ui, diagram_core::ops::Z::Backward)),
    (GROUP, crate::edit_cmds::group),
    (UNGROUP, crate::edit_cmds::ungroup),
    (ROTATE_LEFT, |a, ui| crate::edit_cmds::rotate90(a, ui, 1.0)),
    (ROTATE_RIGHT, |a, ui| crate::edit_cmds::rotate90(a, ui, -1.0)),
    (FLIP_H, |a, ui| crate::edit_cmds::flip(a, ui, true)),
    (FLIP_V, |a, ui| crate::edit_cmds::flip(a, ui, false)),
    (ALIGN_LEFT, |a, ui| crate::edit_cmds::align(a, ui, 0)),
    (ALIGN_CENTER, |a, ui| crate::edit_cmds::align(a, ui, 1)),
    (ALIGN_RIGHT, |a, ui| crate::edit_cmds::align(a, ui, 2)),
    (ALIGN_TOP, |a, ui| crate::edit_cmds::align(a, ui, 3)),
    (ALIGN_MIDDLE, |a, ui| crate::edit_cmds::align(a, ui, 4)),
    (ALIGN_BOTTOM, |a, ui| crate::edit_cmds::align(a, ui, 5)),
    (DISTRIBUTE_H, |a, ui| crate::edit_cmds::distribute(a, ui, true)),
    (DISTRIBUTE_V, |a, ui| crate::edit_cmds::distribute(a, ui, false)),
    (EDIT_TEXT, crate::edit_cmds::edit_text),
    (RULER, |a, _| a.view_rulers = !a.view_rulers),
    (PAGE_BREAKS, |a, _| a.view_breaks = !a.view_breaks),
    (GUIDES, |a, _| a.view_guides = !a.view_guides),
    (DYN_GRID, |a, _| a.se.dyn_grid = !a.se.dyn_grid),
    (CONN_POINTS, |a, _| a.se.show_points = !a.se.show_points),
    // (JD15, RA-07) the dialog, no silent toggle
    (SNAP_GLUE, crate::dlg_snap::open),
    (CONN_RIGHT_ANGLE, |a, ui| crate::edit_cmds::conn_style(a, ui, diagram_core::glue::Style::RightAngle)),
    (CONN_STRAIGHT, |a, ui| crate::edit_cmds::conn_style(a, ui, diagram_core::glue::Style::Straight)),
    (CONN_CURVED, |a, ui| crate::edit_cmds::conn_style(a, ui, diagram_core::glue::Style::Curved)),
    (CONN_RESET, crate::edit_cmds::conn_reset),
    (LASSO, |a, _| {
        a.se.lasso = true;
        a.tool = POINTER;
    }),
    (SELECT_AREA, |a, _| {
        a.se.lasso = false;
        a.tool = POINTER;
    }),
    (REROUTE, crate::edit_cmds::conn_reset),
    // (JD9) the Shapes panel (stencils.rs, stencils_panel.rs)
    (MORE_SHAPES, |a, _| a.stencils.more_menu = true),
    (STENCIL_OPEN, |a, _| a.stencils.open_dlg.set(1)),
    (STENCIL_NEW_METRIC, |a, ui| crate::stencils::open_new(a, ui, diagram_io::vsdx::Measure::Metric)),
    (STENCIL_NEW_US, |a, ui| crate::stencils::open_new(a, ui, diagram_io::vsdx::Measure::Us)),
    (STENCIL_CLOSE, |a, ui| {
        if let Some(k) = crate::stencils_panel::target_stencil(a) {
            crate::stencils::close(a, ui, k);
        }
    }),
    (STENCIL_SAVE, |a, ui| {
        if let Some(k) = crate::stencils_panel::target_stencil(a) {
            crate::stencils::save(a, ui, k);
        }
    }),
    (STENCIL_VIEW_ICONS, |a, _| a.stencils.panel.view = SV_ICONS_NAMES),
    (STENCIL_VIEW_ICONS_ONLY, |a, _| a.stencils.panel.view = SV_ICONS),
    (STENCIL_VIEW_NAMES, |a, _| a.stencils.panel.view = SV_NAMES),
    (STENCIL_VIEW_DETAILS, |a, _| a.stencils.panel.view = SV_DETAILS),
    // (JD11) formats (format_menus.rs, format_pane.rs)
    (FILL_NONE, crate::format_menus::fill_none),
    (LINE_NONE, crate::format_menus::line_none),
    (MORE_COLORS, crate::format_menus::more_colors),
    (FILL_OPTIONS, |a, _| crate::format_menus::pane(a, 0)),
    (LINE_OPTIONS, |a, _| crate::format_menus::pane(a, 0)),
    (FORMAT_SHADOW, |a, _| crate::format_menus::pane(a, 1)),
    (FONT_COLOR, crate::format_menus::font_color),
    (BOLD, crate::format_menus::bold),
    (ITALIC, crate::format_menus::italic),
    (UNDERLINE, crate::format_menus::underline),
    (STRIKE, crate::format_menus::strike),
    (VALIGN_TOP, |a, ui| crate::format_menus::valign(a, ui, 0)),
    (VALIGN_MIDDLE, |a, ui| crate::format_menus::valign(a, ui, 1)),
    (VALIGN_BOTTOM, |a, ui| crate::format_menus::valign(a, ui, 2)),
    (TEXT_LEFT, |a, ui| crate::format_menus::halign(a, ui, 0)),
    (TEXT_CENTER, |a, ui| crate::format_menus::halign(a, ui, 1)),
    (TEXT_RIGHT, |a, ui| crate::format_menus::halign(a, ui, 2)),
    (TEXT_JUSTIFY, |a, ui| crate::format_menus::halign(a, ui, 3)),
    (FORMAT_PAINTER, crate::format_menus::painter),
    (THEME_NEW_SHAPES, crate::design_gallery::toggle_new_shapes),
    // (JD8 rest: shell) a menu button's own command opens its menu; Schrift, Stärke/Striche/Pfeile,
    // Schnellformatvorlagen, Linie/Füllung formatieren, Zoom (cmds_shell.rs)
    (FILL, |a, ui| crate::cmds_shell::open_menu(a, ui, FILL)),
    (LINE_FORMAT, |a, ui| crate::cmds_shell::open_menu(a, ui, LINE_FORMAT)),
    (ALIGN, |a, ui| crate::cmds_shell::open_menu(a, ui, ALIGN)),
    (POSITION, |a, ui| crate::cmds_shell::open_menu(a, ui, POSITION)),
    (GROUP_MENU, |a, ui| crate::cmds_shell::open_menu(a, ui, GROUP_MENU)),
    (FIND_MENU, |a, ui| crate::cmds_shell::open_menu(a, ui, FIND_MENU)),
    (LAYERS, |a, ui| crate::cmds_shell::open_menu(a, ui, LAYERS)),
    (SELECT_MENU, |a, ui| crate::cmds_shell::open_menu(a, ui, SELECT_MENU)),
    (PICTURES, |a, ui| crate::cmds_shell::open_menu(a, ui, PICTURES)),
    (ORIENTATION, |a, ui| crate::cmds_shell::open_menu(a, ui, ORIENTATION)),
    (PAGE_SIZE, |a, ui| crate::cmds_shell::open_menu(a, ui, PAGE_SIZE)),
    (TASK_PANES, |a, ui| crate::cmds_shell::open_menu(a, ui, TASK_PANES)),
    (CONNECTORS, |a, ui| crate::cmds_shell::open_menu(a, ui, CONNECTORS)),
    (CT_MARGINS, |a, ui| crate::cmds_shell::open_menu(a, ui, CT_MARGINS)),
    (CT_AUTOSIZE, |a, ui| crate::cmds_shell::open_menu(a, ui, CT_AUTOSIZE)),
    (CT_STYLES, |a, ui| crate::cmds_shell::open_menu(a, ui, CT_STYLES)),
    (CT_HEADING, |a, ui| crate::cmds_shell::open_menu(a, ui, CT_HEADING)),
    (THEMES, |a, ui| crate::cmds_shell::open_menu(a, ui, THEMES)),
    (FONT, |a, ui| crate::cmds_shell::font_focus(a, ui, FONT)),
    (FONT_SIZE, |a, ui| crate::cmds_shell::font_focus(a, ui, FONT_SIZE)),
    (LINE_WEIGHT, |a, ui| crate::cmds_shell::line_choice(a, ui, LINE_WEIGHT)),
    (LINE_DASH, |a, ui| crate::cmds_shell::line_choice(a, ui, LINE_DASH)),
    (LINE_ARROWS, |a, ui| crate::cmds_shell::line_choice(a, ui, LINE_ARROWS)),
    (QUICK_STYLES, crate::cmds_shell::quick_styles),
    (FORMAT_LINE, |a, _| crate::format_menus::pane(a, 0)),
    (FORMAT_FILL, |a, _| crate::format_menus::pane(a, 0)),
    (ZOOM, crate::cmds_shell::zoom_open),
    (AUTO_ALIGN, crate::cmds_arrange::auto_align),
    (SHAPE_DATA_DEFINE, crate::pane_data::define_open),
    (QAT_CUSTOMIZE, crate::qat::open_menu),
    (ADD_TO_MY_SHAPES, crate::cmds_myshapes::add),
    // (JD8 rest: pages) pages and Seite einrichten (pages.rs, page_size.rs)
    (NEW_PAGE, |a, ui| crate::pages::new_page(a, ui, NEW_PAGE)),
    (PAGE_BLANK, |a, ui| crate::pages::new_page(a, ui, PAGE_BLANK)),
    (PAGE_INSERT, |a, ui| crate::pages::new_page(a, ui, PAGE_INSERT)),
    (PAGE_BACKGROUND, crate::pages::background_page),
    (PAGE_DUPLICATE, crate::pages::duplicate),
    (PAGE_DELETE, crate::pages::delete),
    (PAGE_RENAME, crate::pages::open_rename),
    (PAGE_REORDER, crate::pages::open_reorder),
    (PORTRAIT, |a, ui| crate::page_size::orientation(a, ui, false)),
    (LANDSCAPE, |a, ui| crate::page_size::orientation(a, ui, true)),
    (FIT_DRAWING, crate::page_size::fit_drawing),
    (MORE_SIZES, |a, ui| crate::print_ui::open_setup(a, ui, 1)),
    (AUTO_SIZE, crate::page_size::auto_size),
    (DRAWING_SCALE, |a, ui| crate::print_ui::open_setup(a, ui, 2)),
    (SIZE_LETTER, |a, ui| crate::page_size::size(a, ui, SIZE_LETTER)),
    (SIZE_LEGAL, |a, ui| crate::page_size::size(a, ui, SIZE_LEGAL)),
    (SIZE_TABLOID, |a, ui| crate::page_size::size(a, ui, SIZE_TABLOID)),
    (SIZE_EXECUTIVE, |a, ui| crate::page_size::size(a, ui, SIZE_EXECUTIVE)),
    (SIZE_A5, |a, ui| crate::page_size::size(a, ui, SIZE_A5)),
    (SIZE_A4, |a, ui| crate::page_size::size(a, ui, SIZE_A4)),
    (SIZE_A3, |a, ui| crate::page_size::size(a, ui, SIZE_A3)),
    (SIZE_B5, |a, ui| crate::page_size::size(a, ui, SIZE_B5)),
    (SIZE_B4, |a, ui| crate::page_size::size(a, ui, SIZE_B4)),
    (SIZE_ENV_10, |a, ui| crate::page_size::size(a, ui, SIZE_ENV_10)),
    (SIZE_ENV_DL, |a, ui| crate::page_size::size(a, ui, SIZE_ENV_DL)),
    (SIZE_ENV_C4, |a, ui| crate::page_size::size(a, ui, SIZE_ENV_C4)),
    (SIZE_ENV_C5, |a, ui| crate::page_size::size(a, ui, SIZE_ENV_C5)),
    (SIZE_ENV_C6, |a, ui| crate::page_size::size(a, ui, SIZE_ENV_C6)),
    (SIZE_ENV_MONARCH, |a, ui| crate::page_size::size(a, ui, SIZE_ENV_MONARCH)),
    (SIZE_GOV_LETTER, |a, ui| crate::page_size::size(a, ui, SIZE_GOV_LETTER)),
    (SIZE_GOV_LEGAL, |a, ui| crate::page_size::size(a, ui, SIZE_GOV_LEGAL)),
    // (JD8 rest: Zeichentools, Bilder, Inhalte einfügen, Ebenen, Nach Typ auswählen)
    (DRAW_TOOLS, crate::cmds_draw::draw_tools),
    (FREEFORM, |a, _| crate::edit_cmds::tool(a, FREEFORM)),
    (ARC, |a, _| crate::edit_cmds::tool(a, ARC)),
    (PICTURE_FILE, crate::cmds_picture::open),
    (PASTE_SPECIAL, crate::cmds_paste::special),
    (PASTE_LINK, crate::cmds_paste::link),
    (LAYER_ASSIGN, crate::layers::open_assign),
    (LAYER_PROPERTIES, crate::layers::open_props),
    (SELECT_BY_TYPE, crate::select_type::open),
    // (JD8 rest: Text, Felder, Links, Suchen -- cmds_text.rs, dlg_*.rs)
    (TEXT_DIALOG, crate::dlg_text::open),
    (FORMAT_TEXT, crate::dlg_text::open),
    (TEXT_BOX_V, |a, _| crate::edit_cmds::tool(a, TEXT_BOX_V)),
    (FIELD, crate::dlg_field::open),
    (LINK, crate::dlg_link::open),
    (HYPERLINK, crate::dlg_link::open),
    (FIND, |a, ui| crate::dlg_find::open(a, ui, false)),
    (REPLACE, |a, ui| crate::dlg_find::open(a, ui, true)),
    // (JD15, SP-01) Shape-Name
    (SHAPE_NAME, crate::dlg_shape_name::open),
    // (JD18) Daten (data_*.rs; DATA_QUICK_IMPORT and the data graphics wait, cmds_later.rs)
    (DATA_CUSTOM_IMPORT, crate::data_import::open),
    (DATA_REFRESH_ALL, crate::data_refresh::refresh_all),
    (DATA_REFRESH, crate::data_refresh::open),
    (DATA_TEXT_DRAWING, crate::data_textdraw::open),
    (PANE_SHAPE_DATA_WINDOW, |a, _| a.panes.toggle(crate::panes::P_DATA)),
    (PANE_EXTERNAL_DATA, |a, _| a.panes.toggle(crate::panes::P_EXTERNAL)),
    (DATA_LINK, crate::data_link::open),
    (DATA_SOURCE_REMOVE, crate::data_pane::remove_source),
    (DATA_SOURCE_RENAME, crate::data_pane::rename_source),
    (DATA_COLUMNS, crate::data_pane::columns_open),
    (DATA_SELECT_LINKED, crate::data_pane::select_linked),
    (DATA_UNLINK, crate::data_pane::unlink),
    (DATA_REFRESH_SETTINGS, crate::data_refresh::settings_open),
    (DATA_CONFLICTS, crate::data_refresh::conflicts_open),
    (DATA_AUTO_LINK_REFRESH, crate::data_refresh::toggle_auto_link),
    (DATA_UNLINK_ROWS, crate::data_pane::unlink_rows),
    // (JD21 layout) Seitenlayout neu anordnen, Positionieren (layout_cmds.rs, dlg_layout.rs)
    (RELAYOUT, |a, ui| crate::cmds_shell::open_menu(a, ui, RELAYOUT)),
    (LAYOUT_FLOW_DOWN, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_FLOW_DOWN)),
    (LAYOUT_FLOW_UP, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_FLOW_UP)),
    (LAYOUT_FLOW_RIGHT, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_FLOW_RIGHT)),
    (LAYOUT_FLOW_LEFT, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_FLOW_LEFT)),
    (LAYOUT_HIER_DOWN, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_HIER_DOWN)),
    (LAYOUT_HIER_UP, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_HIER_UP)),
    (LAYOUT_HIER_RIGHT, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_HIER_RIGHT)),
    (LAYOUT_HIER_LEFT, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_HIER_LEFT)),
    (LAYOUT_TREE_DOWN_RIGHT, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_TREE_DOWN_RIGHT)),
    (LAYOUT_TREE_RIGHT_DOWN, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_TREE_RIGHT_DOWN)),
    (LAYOUT_TREE_DOWN_LEFT, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_TREE_DOWN_LEFT)),
    (LAYOUT_TREE_LEFT_DOWN, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_TREE_LEFT_DOWN)),
    (LAYOUT_RADIAL, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_RADIAL)),
    (LAYOUT_CIRCULAR, |a, ui| crate::layout_cmds::gallery(a, ui, LAYOUT_CIRCULAR)),
    (LAYOUT_MORE, crate::dlg_layout::open_layout),
    (AUTO_SPACE, |a, ui| crate::layout_cmds::auto(a, ui, false, true, true)),
    (AUTO_ALIGN_SPACE, |a, ui| crate::layout_cmds::auto(a, ui, true, true, true)),
    (SPACING_OPTIONS, crate::dlg_layout::open_spacing),
    (DISTRIBUTE_MORE, crate::dlg_layout::open_distribute),
    (MOVE_OFF_BREAKS, crate::layout_cmds::off_breaks),
    (AVOID_BREAKS, crate::layout_cmds::toggle_avoid),
    (DIAGRAM_ROTATE_LEFT, |a, ui| crate::layout_cmds::turn(a, ui, diagram_core::layout::Turn::Left)),
    (DIAGRAM_ROTATE_RIGHT, |a, ui| crate::layout_cmds::turn(a, ui, diagram_core::layout::Turn::Right)),
    (DIAGRAM_FLIP_V, |a, ui| crate::layout_cmds::turn(a, ui, diagram_core::layout::Turn::FlipV)),
    (DIAGRAM_FLIP_H, |a, ui| crate::layout_cmds::turn(a, ui, diagram_core::layout::Turn::FlipH)),
    // (JD21 jumps) Linienübergänge anzeigen, Verbinder-Verhalten (jumps_ui.rs)
    (LINE_JUMPS, crate::jumps_ui::toggle),
    (CONN_BEHAVIOR, crate::jumps_ui::open),
    // (JD21 ops) Vorgänge (shapeops_cmds.rs)
    (OP_UNION, |a, ui| crate::shapeops_cmds::run(a, ui, OP_UNION)),
    (OP_COMBINE, |a, ui| crate::shapeops_cmds::run(a, ui, OP_COMBINE)),
    (OP_FRAGMENT, |a, ui| crate::shapeops_cmds::run(a, ui, OP_FRAGMENT)),
    (OP_INTERSECT, |a, ui| crate::shapeops_cmds::run(a, ui, OP_INTERSECT)),
    (OP_SUBTRACT, |a, ui| crate::shapeops_cmds::run(a, ui, OP_SUBTRACT)),
    (UPDATE_ALIGN_BOX, |a, ui| crate::shapeops_cmds::run(a, ui, UPDATE_ALIGN_BOX)),
    // (JD21 autoconn) Verbinder (einmal) (autoconn.rs)
    (CONNECTOR_ONCE, crate::autoconn::once),
    // (JD21 tools) Ansicht › Add-Ons, Kategorien (addons.rs; the container styles: structures_cmds)
    (DIMENSIONS, |a, ui| crate::cmds_shell::open_menu(a, ui, DIMENSIONS)),
    (NUMBER_SHAPES, crate::dlg_number::open),
    (NUMBER_ON_DROP, crate::dlg_number::toggle_drop),
    (ARRAY_SHAPES, crate::dlg_array::open),
    (DIM_HORIZONTAL, |a, ui| crate::tools_dim::run(a, ui, DIM_HORIZONTAL)),
    (DIM_VERTICAL, |a, ui| crate::tools_dim::run(a, ui, DIM_VERTICAL)),
    (DIM_ALIGNED, |a, ui| crate::tools_dim::run(a, ui, DIM_ALIGNED)),
    (CATEGORIES, crate::dlg_categories::open),
    // (JD21 groups) Shape ändern opens its gallery; the group commands (groups_cmds.rs)
    (CHANGE_SHAPE, |a, ui| crate::cmds_shell::open_menu(a, ui, CHANGE_SHAPE)),
    (ADD_TO_GROUP, crate::groups_cmds::add),
    (REMOVE_FROM_GROUP, crate::groups_cmds::remove),
    (OPEN_GROUP, crate::groups_cmds::open),
    (CLOSE_GROUP, crate::groups_cmds::close),
    (GROUP_BEHAVIOR, crate::groups_cmds::behavior),
    // (JD21 glue) the connection point tool and its points' kinds (glue_tools.rs)
    (CONN_POINT_TOOL, |a, _| crate::glue_tools::tool(a)),
    (CPOINT_INWARD, |a, ui| crate::glue_tools::set_kind(a, ui, CPOINT_INWARD)),
    (CPOINT_OUTWARD, |a, ui| crate::glue_tools::set_kind(a, ui, CPOINT_OUTWARD)),
    (CPOINT_BOTH, |a, ui| crate::glue_tools::set_kind(a, ui, CPOINT_BOTH)),
    // (JD19) data graphics (data_graphics*.rs)
    (DATA_GRAPHICS, |a, ui| crate::cmds_shell::open_menu(a, ui, DATA_GRAPHICS)),
    (DG_POSITION, |a, ui| crate::cmds_shell::open_menu(a, ui, DG_POSITION)),
    (DG_CONFIGURE, crate::data_graphics::configure),
    (DATA_LEGEND, |a, ui| crate::cmds_shell::open_menu(a, ui, DATA_LEGEND)),
    (PANE_DG_FIELDS, |a, _| a.panes.toggle(crate::panes::P_DG_FIELDS)),
    (DATA_ADVANCED_DG, |a, ui| crate::cmds_shell::open_menu(a, ui, DATA_ADVANCED_DG)),
    (DG_LEGEND_H, |a, ui| crate::data_graphics::insert_legend(a, ui, true)),
    (DG_LEGEND_V, |a, ui| crate::data_graphics::insert_legend(a, ui, false)),
    (DG_NEW, crate::data_graphics_dlg::new_graphic),
    (DG_EDIT_GRAPHIC, crate::data_graphics_dlg::edit_graphic),
    (DG_RENAME, crate::data_graphics_dlg::open_rename),
    (DG_DUPLICATE, crate::data_graphics::duplicate),
    (DG_DELETE, crate::data_graphics::delete),
    (DG_SELECT_SHAPES, crate::data_graphics::select_shapes),
    (DG_NONE, crate::data_graphics::none),
    (DG_POS_H0, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H0)),
    (DG_POS_H1, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H1)),
    (DG_POS_H2, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H2)),
    (DG_POS_H3, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H3)),
    (DG_POS_H4, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H4)),
    (DG_POS_H5, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H5)),
    (DG_POS_H6, |a, ui| crate::data_graphics::position(a, ui, DG_POS_H6)),
    (DG_POS_V0, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V0)),
    (DG_POS_V1, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V1)),
    (DG_POS_V2, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V2)),
    (DG_POS_V3, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V3)),
    (DG_POS_V4, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V4)),
    (DG_POS_V5, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V5)),
    (DG_POS_V6, |a, ui| crate::data_graphics::position(a, ui, DG_POS_V6)),
    // (JD19) shape reports, Daten exportieren (reports*.rs)
    (REPORTS, crate::reports::open),
    (REPORT_REFRESH, crate::reports::refresh),
    (DATA_EXPORT, crate::reports_export::open),
    // (JD28) the organization chart assistant (orgchart_wizard.rs)
    (ORG_IMPORT, |a, ui| crate::orgchart_wizard::open(a, ui)),
    // (JD20 Kommentare)
    (COMMENT_NEW, crate::comments_ui::new),
    (COMMENTS_PANE, crate::comments_ui::toggle_pane),
    (COMMENT_TAGS, crate::comments_ui::toggle_tags),
    // (JD20 a11y) Barrierefreiheit überprüfen, Alternativtext, QuickInfo, Zurück / Vorwärts
    (A11Y_CHECK, crate::a11y_check::toggle),
    (ALT_TEXT, crate::dlg_alt_text::open),
    (SCREEN_TIP, crate::dlg_screen_tip::open),
    // (JD52, RE-14) Symbol: its gallery at the button (dlg_symbol::flyout)
    (SYMBOL, |a, ui| crate::cmds_shell::open_menu(a, ui, SYMBOL)),
    (LINK_BACK, crate::link_nav::back),
    (LINK_FORWARD, crate::link_nav::forward),
    // (JD20 spell) Rechtschreibung (F7), Sprache ▾ and its two commands
    (SPELLING, crate::dlg_spell::open),
    (LANGUAGE, |a, ui| crate::cmds_shell::open_menu(a, ui, LANGUAGE)),
    (PROOF_LANG, crate::dlg_lang::open),
    (LANG_PREFS, |a, ui| {
        a.opt_page = crate::options::PAGE_LANGUAGE;
        a.open_backstage(ui, crate::backstage::PAGE_OPTIONS);
    }),
];

// toggles: whether the command is on
static CHECKED: &[(u32, fn(&Diagrammer) -> bool)] = &[
    (POINTER, |a| a.tool == POINTER),
    (CONNECTOR_TOOL, |a| a.tool == CONNECTOR_TOOL),
    (TEXT_TOOL, |a| a.tool == TEXT_TOOL),
    (RECTANGLE, |a| a.tool == RECTANGLE),
    (ELLIPSE, |a| a.tool == ELLIPSE),
    (LINE_TOOL, |a| a.tool == LINE_TOOL),
    (PENCIL, |a| a.tool == PENCIL),
    (RULER, |a| a.view_rulers),
    (PAGE_BREAKS, |a| a.view_breaks),
    (GUIDES, |a| a.view_guides),
    (DYN_GRID, |a| a.se.dyn_grid),
    (CONN_POINTS, |a| a.se.show_points),
    (LASSO, |a| a.se.lasso),
    (SELECT_AREA, |a| !a.se.lasso),
    (GRID, |a| a.view_grid),
    (PANE_SHAPES, |a| a.panes.visible(crate::panes::P_SHAPES)),
    (SHAPES_BAR, |a| a.panes.visible(crate::panes::P_SHAPES)),
    (PANE_FORMAT, |a| a.panes.visible(crate::panes::P_FORMAT)),
    (PANE_SIZEPOS, |a| a.panes.visible(crate::panes::P_SIZEPOS)),
    (PANE_DATA, |a| a.panes.visible(crate::panes::P_DATA)),
    (PANE_PANZOOM, |a| a.panes.visible(crate::panes::P_PANZOOM)),
    (STENCIL_VIEW_ICONS, |a| a.stencils.panel.view == SV_ICONS_NAMES),
    (STENCIL_VIEW_ICONS_ONLY, |a| a.stencils.panel.view == SV_ICONS),
    (STENCIL_VIEW_NAMES, |a| a.stencils.panel.view == SV_NAMES),
    (STENCIL_VIEW_DETAILS, |a| a.stencils.panel.view == SV_DETAILS),
    // (JD11) the format toggles of the first selected shape
    (BOLD, |a| crate::format_menus::style_on(a, 1)),
    (ITALIC, |a| crate::format_menus::style_on(a, 2)),
    (UNDERLINE, |a| crate::format_menus::style_on(a, 4)),
    (VALIGN_TOP, |a| a.format.valign_now == Some(0)),
    (VALIGN_MIDDLE, |a| a.format.valign_now == Some(1)),
    (VALIGN_BOTTOM, |a| a.format.valign_now == Some(2)),
    (TEXT_LEFT, |a| a.format.halign_now == Some(0)),
    (TEXT_CENTER, |a| a.format.halign_now == Some(1)),
    (TEXT_RIGHT, |a| a.format.halign_now == Some(2)),
    (TEXT_JUSTIFY, |a| a.format.halign_now == Some(3)),
    (FORMAT_PAINTER, |a| a.format.painter.is_some()),
    (THEME_NEW_SHAPES, crate::design_gallery::new_shapes),
    // (JD8 rest: pages) the orientation, the size and the automatic size of the page shown
    (PORTRAIT, |a| crate::page_size::checked(a, PORTRAIT)),
    (LANDSCAPE, |a| crate::page_size::checked(a, LANDSCAPE)),
    (AUTO_SIZE, |a| crate::page_size::checked(a, AUTO_SIZE)),
    (SIZE_LETTER, |a| crate::page_size::checked(a, SIZE_LETTER)),
    (SIZE_LEGAL, |a| crate::page_size::checked(a, SIZE_LEGAL)),
    (SIZE_TABLOID, |a| crate::page_size::checked(a, SIZE_TABLOID)),
    (SIZE_EXECUTIVE, |a| crate::page_size::checked(a, SIZE_EXECUTIVE)),
    (SIZE_A5, |a| crate::page_size::checked(a, SIZE_A5)),
    (SIZE_A4, |a| crate::page_size::checked(a, SIZE_A4)),
    (SIZE_A3, |a| crate::page_size::checked(a, SIZE_A3)),
    (SIZE_B5, |a| crate::page_size::checked(a, SIZE_B5)),
    (SIZE_B4, |a| crate::page_size::checked(a, SIZE_B4)),
    (SIZE_ENV_10, |a| crate::page_size::checked(a, SIZE_ENV_10)),
    (SIZE_ENV_DL, |a| crate::page_size::checked(a, SIZE_ENV_DL)),
    (SIZE_ENV_C4, |a| crate::page_size::checked(a, SIZE_ENV_C4)),
    (SIZE_ENV_C5, |a| crate::page_size::checked(a, SIZE_ENV_C5)),
    (SIZE_ENV_C6, |a| crate::page_size::checked(a, SIZE_ENV_C6)),
    (SIZE_ENV_MONARCH, |a| crate::page_size::checked(a, SIZE_ENV_MONARCH)),
    (SIZE_GOV_LETTER, |a| crate::page_size::checked(a, SIZE_GOV_LETTER)),
    (SIZE_GOV_LEGAL, |a| crate::page_size::checked(a, SIZE_GOV_LEGAL)),
    // (JD8 rest: Zeichentools)
    (DRAW_TOOLS, crate::cmds_draw::any_tool),
    (FREEFORM, |a| a.tool == FREEFORM),
    (ARC, |a| a.tool == ARC),
    // (JD8 rest: Text, Felder, Links, Suchen)
    (TEXT_BOX_V, |a| a.tool == TEXT_BOX_V),
    // (JD18) Daten › Einblenden/Ausblenden
    (PANE_SHAPE_DATA_WINDOW, |a| a.panes.visible(crate::panes::P_DATA)),
    (PANE_EXTERNAL_DATA, |a| a.panes.visible(crate::panes::P_EXTERNAL)),
    (DATA_AUTO_LINK_REFRESH, crate::data_refresh::auto_link_on),
    // (JD51) Plan › Explorer-Fenster
    (PLAN_EXPLORER, crate::plan_register::explorer_on),
    // (JD51) Verfahrenstechnik › Einblenden/Ausblenden
    (PE_COMPONENTS, crate::process_register::components_on),
    (PE_CONNECTIONS, crate::process_register::connections_on),
    // (JD21 layout) Positionieren › Seitenumbrüche vermeiden
    (AVOID_BREAKS, crate::layout_cmds::avoid_on),
    // (JD21 jumps) the page shown has line jumps
    (LINE_JUMPS, crate::jumps_ui::shown),
    // (JD21 tools) the page numbers dropped shapes; a dimension tool is on
    (NUMBER_ON_DROP, crate::dlg_number::drop_on),
    (DIM_HORIZONTAL, |a| a.tool == DIM_HORIZONTAL),
    (DIM_VERTICAL, |a| a.tool == DIM_VERTICAL),
    (DIM_ALIGNED, |a| a.tool == DIM_ALIGNED),
    // (JD21 glue) the connection point tool, the chosen point's kind
    (CONN_POINT_TOOL, |a| a.tool == CONN_POINT_TOOL),
    (CPOINT_INWARD, |a| crate::glue_tools::kind_checked(a, CPOINT_INWARD)),
    (CPOINT_OUTWARD, |a| crate::glue_tools::kind_checked(a, CPOINT_OUTWARD)),
    (CPOINT_BOTH, |a| crate::glue_tools::kind_checked(a, CPOINT_BOTH)),
    // (JD19) the pane Datengrafikfelder, the chosen field's position
    (PANE_DG_FIELDS, |a| a.panes.visible(crate::panes::P_DG_FIELDS)),
    (DG_POS_H0, |a| crate::data_graphics::position_on(a, DG_POS_H0)),
    (DG_POS_H1, |a| crate::data_graphics::position_on(a, DG_POS_H1)),
    (DG_POS_H2, |a| crate::data_graphics::position_on(a, DG_POS_H2)),
    (DG_POS_H3, |a| crate::data_graphics::position_on(a, DG_POS_H3)),
    (DG_POS_H4, |a| crate::data_graphics::position_on(a, DG_POS_H4)),
    (DG_POS_H5, |a| crate::data_graphics::position_on(a, DG_POS_H5)),
    (DG_POS_H6, |a| crate::data_graphics::position_on(a, DG_POS_H6)),
    (DG_POS_V0, |a| crate::data_graphics::position_on(a, DG_POS_V0)),
    (DG_POS_V1, |a| crate::data_graphics::position_on(a, DG_POS_V1)),
    (DG_POS_V2, |a| crate::data_graphics::position_on(a, DG_POS_V2)),
    (DG_POS_V3, |a| crate::data_graphics::position_on(a, DG_POS_V3)),
    (DG_POS_V4, |a| crate::data_graphics::position_on(a, DG_POS_V4)),
    (DG_POS_V5, |a| crate::data_graphics::position_on(a, DG_POS_V5)),
    (DG_POS_V6, |a| crate::data_graphics::position_on(a, DG_POS_V6)),
    // (JD20 Kommentare) the pane, the tags
    (COMMENTS_PANE, |a| a.panes.visible(crate::panes::P_COMMENTS)),
    (COMMENT_TAGS, crate::comments_ui::tags_on),
    // (JD20 a11y) the pane Barrierefreiheit shows
    (A11Y_CHECK, |a| a.panes.visible(crate::panes::P_A11Y)),
];

/// the handler of a command (None: not available yet)
pub(crate) fn handler(id: u32) -> Option<Handler> {
    HANDLERS.iter().find(|h| h.0 == id).map(|h| h.1)
}

/// the command exists and works
pub(crate) fn enabled(id: u32) -> bool {
    handler(id).is_some() || crate::structures_cmds::owns(id) || crate::layout_ui::owns(id) || crate::owned_cmds::owns(id)
        // (JD52, RK-02) Bildtools › Format
        || crate::picture_tools::owns(id)
        // (JD28) the register Organigramm
        || crate::orgchart_cmds::owns(id)
        // (JD33) the register Zeitachse
        || crate::timeline_ui::owns(id)
        // (JD40) the registers Gantt-Diagramm and Kalender
        || crate::schedule_ui::owns(id)
        // (JD51) the register Plan
        || crate::plan_register::owns(id)
        // (JD51) the register Verfahrenstechnik
        || crate::process_register::owns(id)
}

/// (JD7) the command exists and can run now (a selection, something to undo ...)
pub(crate) fn usable(app: &Diagrammer, id: u32) -> bool {
    enabled(id)
        && crate::edit_cmds::available(app, id)
        && crate::format_menus::available(app, id)
        // (JD8 rest) menu buttons, panes, pages, pasting, layers, text
        && crate::cmds_shell::available(app, id)
        && crate::pages::available(app, id)
        && crate::page_size::available(app, id)
        && crate::cmds_paste::available(app, id)
        && crate::layers::available(app, id)
        && crate::cmds_text::available(app, id)
        // (JD22) pages, formats, design parts, view, panes (owned_cmds.rs)
        && crate::owned_cmds::available(app, id)
        // (JD18) the data commands
        && crate::data_cmds::available(app, id)
        && crate::data_pane::available(app, id)
        // (JD21 layout) the layout commands
        && crate::layout_cmds::available(app, id)
        // (JD21 jumps) Linienübergänge anzeigen, Verbinder-Verhalten
        && crate::jumps_ui::available(app, id)
        // (JD21 ops) the shape operations
        && crate::shapeops_cmds::available(app, id)
        // (JD21 tools) Add-Ons, Kategorien, the container styles a master has
        && crate::addons::available(app, id)
        // (JD21 groups) Shape ändern, the group commands
        && crate::groups_cmds::available(app, id)
        // (JD21 glue) a connection point's kind
        && crate::glue_tools::available(app, id)
        // (JD19) data graphics
        && crate::data_graphics::available(app, id)
        // (JD19) the report commands
        && crate::reports::available(app, id)
        // (JD28) the register Organigramm
        && crate::orgchart_cmds::available(app, id)
        // (JD33) the register Zeitachse
        && crate::timeline_ui::available(app, id)
        // (JD40) the registers Gantt-Diagramm and Kalender
        && crate::schedule_ui::available(app, id)
        // (JD51) the register Plan
        && crate::plan_register::available(app, id)
        // (JD51) the register Verfahrenstechnik
        && crate::process_register::available(app, id)
        // (JD20 Kommentare)
        && crate::comments_ui::available(app, id)
        // (JD20 a11y) Alternativtext, QuickInfo, Barrierefreiheit überprüfen, Zurück / Vorwärts
        && crate::a11y_check::available(app, id)
        // (JD20 spell) Rechtschreibung needs a drawing
        && crate::dlg_spell::available(app, id)
        // (JD52, RK-02) the picture commands want a picture
        && crate::picture_tools::available(app, id)
}

/// the toggle is on
pub(crate) fn checked(app: &Diagrammer, id: u32) -> bool {
    if crate::structures_cmds::owns(id) {
        return crate::structures_cmds::checked(app, id);
    }
    // (JD28) the register Organigramm
    if crate::orgchart_cmds::owns(id) {
        return crate::orgchart_cmds::checked(app, id);
    }
    // (JD22) owned_cmds.rs' modules
    if crate::owned_cmds::owns(id) {
        return crate::owned_cmds::checked(app, id);
    }
    // (JD52, RK-02) Bildtools › Format
    if crate::picture_tools::owns(id) {
        return crate::picture_tools::checked(app, id);
    }
    CHECKED.iter().find(|c| c.0 == id).is_some_and(|c| (c.1)(app))
}

/// App::command: run the handler -> handled
pub(crate) fn run(app: &mut Diagrammer, ui: &mut Ui, id: u32) -> bool {
    // (JD10) structures and layout run their own commands
    if crate::structures_cmds::owns(id) {
        return crate::structures_cmds::run(app, ui, id);
    }
    if crate::layout_ui::owns(id) {
        return crate::layout_ui::run(app, ui, id);
    }
    // (JD52, RK-02) Bildtools › Format
    if crate::picture_tools::owns(id) {
        crate::picture_tools::run(app, ui, id);
        return true;
    }
    // (JD28) the register Organigramm, a card's menu rows
    if crate::orgchart_cmds::owns(id) {
        crate::orgchart_cmds::run(app, ui, id);
        ui.repass();
        return true;
    }
    // (JD33) the register Zeitachse
    if crate::timeline_ui::owns(id) {
        crate::timeline_ui::run(app, ui, id);
        return true;
    }
    // (JD40) the registers Gantt-Diagramm and Kalender
    if crate::schedule_ui::owns(id) {
        crate::schedule_ui::run(app, ui, id);
        return true;
    }
    // (JD51) the register Plan
    if crate::plan_register::owns(id) {
        crate::plan_register::run(app, ui, id);
        return true;
    }
    // (JD51) the register Verfahrenstechnik
    if crate::process_register::owns(id) {
        crate::process_register::run(app, ui, id);
        return true;
    }
    // (JD22) pages, formats, design parts, view, panes
    if crate::owned_cmds::owns(id) {
        let done = crate::owned_cmds::run(app, ui, id);
        ui.repass();
        return done;
    }
    match handler(id) {
        Some(h) => {
            h(app, ui);
            ui.repass();
            true
        }
        None => DEFS.iter().any(|d| d.id == id),
    }
}

/// every pass: the commands' states for the menus and the shortcuts
pub(crate) fn states(app: &Diagrammer, ui: &mut Ui) {
    for d in DEFS {
        let on = usable(app, d.id);
        let f = if on { 0 } else { CF_DISABLED } | if checked(app, d.id) { CF_CHECKED } else { 0 };
        ui.cmd_state(d.id, f);
    }
}

/// the definition of a command
pub(crate) fn def(id: u32) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.id == id)
}

/// a command's label in the current language
pub(crate) fn label(id: u32) -> &'static str {
    def(id).map_or("", |d| tc(d.label))
}

/// the QuickInfo of a command: its label, its shortcut (JD20: with Optionen › Barrierefreiheit ›
/// Tastenkombinationen in QuickInfos anzeigen), and that it is not there yet
pub(crate) fn tip(ui: &Ui, id: u32) -> String {
    let mut s = String::from(label(id));
    let keys = crate::a11y_check::shortcut_tips();
    if let Some(c) = ui.desc.cmds.iter().take_while(|c| c.id != 0).find(|c| keys && c.id == id && c.key != 0) {
        s.push_str(" (");
        s.push_str(&ui.key_text(c.key as u32, c.mods as u32));
        s.push(')');
    }
    if !enabled(id) {
        s.push_str(" · ");
        s.push_str(i18n::t("Noch nicht verfügbar"));
    }
    s
}

// ------------------------------------------------------------------ shortcuts

static SHORTCUTS: &str = include_str!("../lang/shortcuts.tsv");

/// the library's command table in language column `lang` (de en es it fr), with own
/// shortcuts from the settings' [keys] section (NAME=Ctrl+Shift+F, "" = none) on top
pub(crate) fn table(lang: usize, own: &Ini) -> &'static [Command] {
    // made once per language and set of own shortcuts
    static CACHE: rt::sync::SpinLock<Vec<(usize, String, &'static [Command])>> = rt::sync::SpinLock::new(Vec::new());
    let key = own_keys(own);
    if let Some(t) = CACHE.lock().iter().find(|c| c.0 == lang && c.1 == key).map(|c| c.2) {
        return t;
    }
    let keys = shortcuts(lang, own);
    let mut v: Vec<Command> = Vec::with_capacity(DEFS.len() + 8);
    for d in DEFS {
        let label = tc(d.label);
        let mine: Vec<&(u32, u32, u32)> = keys.iter().filter(|k| k.0 == d.id).collect();
        let icon = crate::lang::letter_icon(d.id, lang);
        if mine.is_empty() {
            v.push(Command::new(d.id, label, icon, 0, 0, 0));
        }
        for k in mine {
            v.push(Command::new(d.id, label, icon, k.2, k.1, 0));
        }
    }
    v.push(Command::new(0, "", 0, 0, 0, 0));
    let t: &'static [Command] = Vec::leak(v);
    CACHE.lock().push((lang, key, t));
    t
}

// the own shortcuts as one text (the cache key)
fn own_keys(own: &Ini) -> String {
    let mut s = String::new();
    for d in DEFS {
        if let Some(v) = own.get("keys", d.name) {
            s.push_str(d.name);
            s.push('=');
            s.push_str(v);
            s.push('\n');
        }
    }
    s
}

/// (id, vk, mods) of every shortcut in language column `lang`, own ones replacing the table's
pub(crate) fn shortcuts(lang: usize, own: &Ini) -> Vec<(u32, u32, u32)> {
    let mut out = Vec::new();
    for line in SHORTCUTS.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').collect();
        let Some(d) = DEFS.iter().find(|d| d.name == cells[0]) else { continue };
        let cell = match own.get("keys", d.name) {
            Some(v) => v,
            None => cells.get(1 + lang).copied().unwrap_or(""),
        };
        for chord in cell.split('|') {
            if let Some((vk, mods)) = parse_chord(chord) {
                out.push((d.id, vk, mods));
            }
        }
    }
    // own shortcuts of commands the table has no line for
    for d in DEFS {
        if !out.iter().any(|k| k.0 == d.id) {
            if let Some(v) = own.get("keys", d.name) {
                for chord in v.split('|') {
                    if let Some((vk, mods)) = parse_chord(chord) {
                        out.push((d.id, vk, mods));
                    }
                }
            }
        }
    }
    out
}

/// "Ctrl+Shift+F", "Alt+F9", "F12", "Ctrl+PgDn" -> (VK, MOD_*) (English key names, as in
/// shortcuts.tsv; None for "" and anything unknown)
pub(crate) fn parse_chord(s: &str) -> Option<(u32, u32)> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut mods = 0;
    let mut vk = 0;
    for part in s.split('+') {
        match part.trim() {
            "Ctrl" => mods |= MOD_CTRL,
            "Shift" => mods |= MOD_SHIFT,
            "Alt" => mods |= MOD_ALT,
            "PgUp" => vk = VK_PRIOR,
            "PgDn" => vk = VK_NEXT,
            "Del" => vk = VK_DELETE,
            "Ins" => vk = VK_INSERT,
            "Home" => vk = VK_HOME,
            "End" => vk = VK_END,
            "Enter" => vk = VK_RETURN,
            "Left" => vk = VK_LEFT,
            "Right" => vk = VK_RIGHT,
            "Up" => vk = VK_UP,
            "Down" => vk = VK_DOWN,
            "=" => vk = VK_OEM_PLUS,
            "<" => vk = VK_OEM_102,
            ">" => {
                vk = VK_OEM_102;
                mods |= MOD_SHIFT;
            }
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => vk = k.as_bytes()[0].to_ascii_uppercase() as u32,
            k if k.len() > 1 && k.starts_with('F') => {
                let n: u32 = k[1..].parse().ok()?;
                if !(1..=24).contains(&n) {
                    return None;
                }
                vk = VK_F1 + n - 1;
            }
            _ => return None,
        }
    }
    (vk != 0).then_some((vk, mods))
}

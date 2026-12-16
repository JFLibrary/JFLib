// t_menu -- the group "menu": the settings behind the settings menu (app/settings.rs), without a window.  The pages
// themselves run in tests/settings.uis.
//
//   keys       the list of the keys is the action map's, whatever is in it; a new key, button or notch takes a place,
//              moves from another place of the same action, is refused where the action cannot take it, a cleared place
//              is empty; a source bound twice is named with both lines; reset
//   file       the settings through their file (mem://) and back: keys, picture, limit, volumes, the start menu's map,
//              mode and the bots' difficulty; a file with nonsense gives the defaults
//   pace       the frame limit: 30 to 240 frames a second whatever wakes the window, no catching up, 0 lets all through
//   texts      every character of the texts of the game is in the app's fonts (what they lack shows as "?")

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use base::settings::{Schema, Settings};
use game::input::{ActionKind, ActionMap, Bind, Input, Source, MOUSE_LEFT, MOUSE_RIGHT};
use plat::{KC_C, KC_E, KC_F, KC_R, KC_S, KC_UP, KC_W};
use ui::Style;

use crate::app::settings::{action_label, choice_load, choice_store, clashes, rows, Options, Pace, Row, LIMITS};
use game1_core::map::MAPS;
use game1_core::round::Setup;
use game1_core::rules::{DIFF_EASY, DIFF_HARD, DIFF_KEYS, DIFF_MEDIUM, DIFF_NAMES, MODE_FFA, MODE_TEAM};
use crate::play::Controls;
use crate::scene::{Gfx, ShadowMode};
use crate::sound::Volumes;
use crate::{Ctx, Rng};

pub fn run(c: &mut Ctx) {
    keys(c);
    file(c);
    pace(c);
    texts(c);
}

fn keys(c: &mut Ctx) {
    let (mut m, ctl) = Controls::map();
    let all = rows(&m);
    let buttons = m.ids().filter(|a| m.kind(*a) == ActionKind::Button).count();
    let axes = m.ids().filter(|a| m.kind(*a) == ActionKind::Axis).count();
    c.check(all.len() == buttons + 2 * axes && axes == 2, || format!("{} lines for {} buttons and {} axes", all.len(), buttons, axes));
    // every action of the game has a German name, and the names differ
    let names: Vec<String> = all.iter().map(|r| r.label(&m)).collect();
    for (k, (r, n)) in all.iter().zip(&names).enumerate() {
        c.check(n != m.name(r.action) && !n.contains("andere Richtung") && !names[..k].contains(n), || format!("the line of {} is called {:?}", m.name(r.action), n));
    }
    // an action somebody adds shows up by itself
    let mut more: ActionMap = m.clone();
    let grenade = more.add("grenade", ActionKind::Button, &[Bind::key(KC_F)]);
    c.check(rows(&more).len() == all.len() + 1 && rows(&more).contains(&Row { action: grenade, way: 1.0 }) && action_label("grenade", 1.0) == "grenade", || "a new action has no line".into());
    let line = |m: &ActionMap, a, way: f64| rows(m).into_iter().find(|r| r.action == a && r.way == way).map(|r| r.sources(m)).unwrap_or_default();
    let row = |a, way: f64| Row { action: a, way };
    // a button: another key, a second one, the mouse, the wheel
    let reload = row(ctl.reload, 1.0);
    c.check(reload.rebind(&mut m, 0, Some(Source::Key(KC_E))) && line(&m, ctl.reload, 1.0) == vec![Source::Key(KC_E)], || "reload on E".into());
    c.check(reload.rebind(&mut m, 1, Some(Source::WheelUp)) && line(&m, ctl.reload, 1.0) == vec![Source::Key(KC_E), Source::WheelUp], || "reload on the wheel too".into());
    c.check(reload.rebind(&mut m, 0, Some(Source::Mouse(MOUSE_RIGHT))) && line(&m, ctl.reload, 1.0) == vec![Source::Mouse(MOUSE_RIGHT), Source::WheelUp], || "reload on the right button".into());
    // the same source again: nothing changes; one of its other place moves
    c.check(reload.rebind(&mut m, 0, Some(Source::Mouse(MOUSE_RIGHT))) && line(&m, ctl.reload, 1.0).len() == 2, || "the same again".into());
    c.check(reload.rebind(&mut m, 0, Some(Source::WheelUp)) && line(&m, ctl.reload, 1.0) == vec![Source::WheelUp], || format!("moved: {:?}", line(&m, ctl.reload, 1.0)));
    c.check(reload.rebind(&mut m, 0, None) && line(&m, ctl.reload, 1.0).is_empty(), || "cleared".into());
    c.check(reload.rebind(&mut m, 1, None) && reload.rebind(&mut m, 0, Some(Source::Key(KC_R))) && line(&m, ctl.reload, 1.0) == vec![Source::Key(KC_R)], || "cleared twice, then R".into());
    // an axis: each way its own line, the other one stays, a key that changes sides goes there
    let (fwd, back) = (row(ctl.fwd, 1.0), row(ctl.fwd, -1.0));
    c.check(fwd.rebind(&mut m, 1, Some(Source::Key(KC_UP))) && line(&m, ctl.fwd, 1.0) == vec![Source::Key(KC_W), Source::Key(KC_UP)] && line(&m, ctl.fwd, -1.0) == vec![Source::Key(KC_S)], || "forward on the arrow too".into());
    c.check(back.rebind(&mut m, 0, Some(Source::Key(KC_W))) && line(&m, ctl.fwd, -1.0) == vec![Source::Key(KC_W)] && line(&m, ctl.fwd, 1.0) == vec![Source::Key(KC_UP)], || "W walks back now".into());
    let held = |m: &ActionMap, key: u32| {
        let mut i = Input::new(m.clone());
        i.set_require_lock(false);
        i.key(key, true);
        i.axis(ctl.fwd)
    };
    c.check(held(&m, KC_W) == -1.0 && held(&m, KC_UP) == 1.0 && held(&m, KC_S) == 0.0, || format!("the axis: W {} up {} S {}", held(&m, KC_W), held(&m, KC_UP), held(&m, KC_S)));
    let before = m.binds(ctl.fwd).to_vec();
    c.check(!fwd.rebind(&mut m, 0, Some(Source::WheelDown)) && !reload.rebind(&mut m, 0, Some(Source::MouseX)) && m.binds(ctl.fwd) == &before[..], || "the wheel walks, or the motion reloads".into());
    // clashes: both lines by name, also two ways of one axis; gone when one moves
    m.reset_all();
    c.check(clashes(&m).is_empty(), || format!("the defaults clash: {:?}", clashes(&m)));
    c.check(reload.rebind(&mut m, 0, Some(Source::Key(KC_C))), || "reload on C".into());
    c.check(clashes(&m) == vec![(Source::Key(KC_C), vec![String::from("Ducken"), String::from("Nachladen")])], || format!("C twice: {:?}", clashes(&m)));
    c.check(row(ctl.jump, 1.0).rebind(&mut m, 0, Some(Source::Mouse(MOUSE_LEFT))) && clashes(&m).len() == 2, || "two clashes".into());
    m.reset_all();
    c.check(clashes(&m).is_empty() && m.binds(ctl.reload) == m.defaults(ctl.reload), || "reset".into());
}

static SCHEMA: Schema = Schema::new(1, &[]);

fn file(c: &mut Ctx) {
    let path = "mem://game1/menu-test.ini";
    // (the full screen: kept on the desktop, never in the browser)
    let opts = Options { gfx: Gfx { shadows: ShadowMode::Low, fxaa: false, scale: 67 }, fps: 144, vol: Volumes { all: 35, effects: 0, menu: 100 }, fullscreen: !cfg!(target_arch = "wasm32") };
    let (map, ctl) = Controls::map();
    let mut input = Input::new(map);
    let walk = Row { action: ctl.walk, way: 1.0 };
    c.check(input.edit_map(|m| walk.rebind(m, 0, Some(Source::Mouse(MOUSE_RIGHT)))), || "walk on the right button".into());
    let mut s = Settings::open(path, &SCHEMA);
    let ini = s.ini_mut();
    input.store(ini, "input");
    opts.store(ini, "game1");
    let team = Setup { map: MAPS[MAPS.len() - 1].id, mode: MODE_TEAM, difficulty: DIFF_HARD };
    choice_store(ini, "game1", team);
    c.check(s.save(), || "the settings could not be written".into());
    let s = Settings::open(path, &SCHEMA);
    let mut back = Input::new(Controls::map().0);
    let bad = back.load(s.ini(), "input");
    // (the keys' page keeps a pad's binding of the line: LS walks quietly as before)
    let ls = Bind::new(Source::PadButton(plat::PAD_LS as u8));
    c.check(bad == 0 && back.map().binds(ctl.walk) == [Bind::new(Source::Mouse(MOUSE_RIGHT)), ls] && back.map().binds(ctl.jump) == back.map().defaults(ctl.jump), || format!("the keys from the file: walk {:?}", back.map().binds(ctl.walk)));
    c.check(Options::load(s.ini(), "game1") == opts, || format!("the options from the file: {:?}", Options::load(s.ini(), "game1")));
    c.check(choice_load(s.ini(), "game1") == team && s.ini().get("game1", "difficulty") == Some("hard") && choice_load(&base::Ini::new(), "game1") == Setup { map: MAPS[0].id, mode: MODE_FFA, difficulty: DIFF_MEDIUM }, || format!("the map, the mode and the difficulty from the file: {:?}", choice_load(s.ini(), "game1")));
    // every difficulty through the file under its word; the names of the menu
    for d in [DIFF_EASY, DIFF_MEDIUM, DIFF_HARD] {
        let mut ini = base::Ini::new();
        let s = Setup { difficulty: d, ..Setup::default() };
        choice_store(&mut ini, "game1", s);
        c.check(choice_load(&ini, "game1") == s && ini.get("game1", "difficulty") == Some(DIFF_KEYS[d as usize]), || format!("difficulty {} through the file: {:?}", d, choice_load(&ini, "game1")));
    }
    c.check(DIFF_NAMES == ["Leicht", "Mittel", "Schwer"] && DIFF_KEYS == ["easy", "medium", "hard"] && Setup::default().difficulty == DIFF_MEDIUM, || format!("the difficulties: {:?} {:?}", DIFF_NAMES, DIFF_KEYS));
    for m in [ShadowMode::Auto, ShadowMode::Off, ShadowMode::High] {
        let o = Options { gfx: Gfx { shadows: m, ..opts.gfx }, ..opts };
        let mut ini = base::Ini::new();
        o.store(&mut ini, "game1");
        c.check(Options::load(&ini, "game1") == o, || format!("{:?} through the file", m));
    }
    // nothing there, and nonsense: the defaults
    c.check(Options::load(&base::Ini::new(), "game1") == Options::default(), || "an empty file".into());
    let mut ini = base::Ini::new();
    for (k, v) in [("shadows", "purple"), ("scale", "3"), ("fps", "-60"), ("volume", "x"), ("volume_effects", "900"), ("volume_menu", "-5"), ("map", "250"), ("mode", "alle"), ("difficulty", "Schwer")] {
        ini.set("game1", k, v);
    }
    c.check(choice_load(&ini, "game1") == Setup { map: MAPS[0].id, mode: MODE_FFA, difficulty: DIFF_MEDIUM }, || format!("a map, a mode and a difficulty that do not exist: {:?}", choice_load(&ini, "game1")));
    let o = Options::load(&ini, "game1");
    let d = Options::default();
    c.check(o.gfx == d.gfx && o.fps == d.fps && o.vol == Volumes { all: d.vol.all, effects: 100, menu: 0 }, || format!("nonsense: {:?}", o));
}

fn pace(c: &mut Ctx) {
    let mut rng = Rng::new(8);
    let mut seen = Vec::new();
    for (fps, _) in LIMITS {
        // the window wakes at odd times, 0.2 to 1.5 ms apart (a mouse of 1000 Hz), for 10 s
        let mut p = Pace::default();
        let (mut now, mut n, mut wakes, mut last, mut close) = (5_000_000u64, 0u64, 0u64, 0u64, u64::MAX);
        while now < 15_000_000 {
            wakes += 1;
            if p.due(now, fps) {
                n += 1;
                if last != 0 {
                    close = close.min(now - last);
                }
                last = now;
            }
            now += 200 + rng.below(1300) as u64;
        }
        let want = if fps == 0 { wakes } else { fps as u64 * 10 };
        c.check(n.abs_diff(want) <= 2, || format!("limit {}: {} frames in 10 s, {} wakes", fps, n, wakes));
        c.check(fps == 0 || close > 1_000_000 / fps as u64 - 1600, || format!("limit {}: two frames {} us apart", fps, close));
        seen.push(format!("{}: {:.1}/s", if fps == 0 { String::from("ohne") } else { format!("{}", fps) }, n as f64 * 0.1));
        // a pause of a second is not caught up: two frames at most within a period
        if fps > 0 {
            let period = 1_000_000 / fps as u64;
            let burst = (0..10).filter(|k| p.due(now + 1_000_000 + k * period / 10, fps)).count();
            c.check(burst <= 1, || format!("limit {}: {} frames within a period after a pause", fps, burst));
        }
        c.check((1..=50).contains(&p.wait_ms(now)), || "the wait".into());
    }
    // waiting as long as it says never misses a frame
    let mut p = Pace::default();
    let (mut now, mut n) = (1_000_000u64, 0);
    while now < 6_000_000 {
        n += p.due(now, 60) as u32;
        now += p.wait_ms(now) as u64 * 1000;
    }
    c.check((298..=302).contains(&n), || format!("60 frames a second by the timer alone: {} in 5 s", n));
    c.note(&format!("frames with a window that wakes all the time: {}", seen.join(", ")));
}

/// the characters of the string literals of a source (comments left out; escapes are ASCII)
fn literals(src: &str) -> Vec<char> {
    let mut v = Vec::new();
    for line in src.lines() {
        let mut inside = false;
        let mut prev = ' ';
        for (i, ch) in line.char_indices() {
            if !inside && ch == '/' && line[i..].starts_with("//") {
                break;
            }
            if ch == '"' && prev != '\\' && prev != '\'' {
                inside = !inside;
            } else if inside && !ch.is_ascii() && !v.contains(&ch) {
                v.push(ch);
            }
            prev = ch;
        }
    }
    v
}

fn texts(c: &mut Ctx) {
    let st = &style::STYLE;
    let t = text::Text::new(st.fonts(), st.font_names());
    let mut chars = Vec::new();
    for src in [include_str!("app.rs"), include_str!("settings.rs"), include_str!("play.rs"), include_str!("../crates/game1_core/rules.rs"), include_str!("../crates/game1_core/round.rs"), include_str!("../crates/game1_core/map.rs")] {
        for ch in literals(src) {
            if !chars.contains(&ch) {
                chars.push(ch);
            }
        }
    }
    c.check(chars.len() >= 8 && chars.contains(&'ü') && chars.contains(&'›'), || format!("the texts' characters: {:?}", chars));
    for ch in &chars {
        // (the text fonts: regular, semibold, bold)
        for (font, name) in [(0, "regular"), (1, "semibold"), (2, "bold")] {
            c.check(t.has(font, *ch as u32), || format!("{:?} (U+{:04X}) is not in the app's {} font: it shows as \"?\"", ch, *ch as u32, name));
        }
    }
    c.check(!t.has(0, 0x2297), || "the sign that showed as \"?\" is in the font now: this check proves nothing".into());
    c.note(&format!("{} characters beyond ASCII in the game's texts, all in the fonts", chars.len()));
}

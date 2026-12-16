// story_t -- the group "story" and --storysum: "Die Taschenuhr", a small story end to end through every system of
// game 2's wave 3c.  One speaks to Frau Kessler (a dialog starts the quest and hands over her watch), opens the
// door of Albrecht's shop by use (the Unruhfeder behind it is hidden by the door's collider until then), takes the
// feder by use, pays for it in a dialog (3,50 Mark), repairs the watch at the workbench, brings it back (the reward
// starts a cutscene: camera, bars, subtitles, Frau Kessler's walk, effects at ticks).  A run is driven tick by tick
// by a script (where the figure stands and looks, when it presses, which answer it gives).
//
// The same story saved and loaded in the middle (after paying; with a choice open in a dialog; in the middle of the
// cutscene), through a file in mem://, ends with the same checksum as without saving: the state of the systems, the
// app's own (where it stands, its place in the script, the dialog's and the timeline's runners) and the world's
// components (SaveId, Pose, the door) carry everything.  The checksum folds what a player would see each tick (the
// hint, the dialog's lines and choices, the story's events, the cutscene's samples) and the bytes of the final save.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use game::cutscene::Walk;
use game::interact::{Gaze, Usable, pick};
use game::save::{self, Persist, Reader, SaveBuilder, SaveError, SaveFile, SaveId, Writer};
use game::story::{Cond, Dialog, DialogRunner, DialogStep, Effects, ItemDefs, QuestDefs, QuestState, STATE_TAG, STATE_VERSION, Story};
use game::{Pose, Timeline, TimelinePlayer, Vec3, View, World};
use physics::{BodyId, Filter, Iso, Shape, World as PhysicsWorld};

use crate::Ctx;

const ITEMS: &str = "# Dinge der Geschichte
item taschenuhr \"Taschenuhr von Frau Kessler\" weight 80
item unruhfeder \"Unruhfeder\" weight 1
item zahnrad \"Zahnrad\" stack 20 weight 2\n";

const QUESTS: &str = "quest taschenuhr \"Die Taschenuhr\"
  step feder \"Besorge bei Händler Albrecht eine Unruhfeder.\" when has(unruhfeder) and flag(feder.bezahlt)
  step reparieren \"Setze die Feder in der Werkstatt ein.\" when flag(uhr.repariert)
  step zurueck \"Bring Frau Kessler ihre Uhr zurück.\"
  reward earn 800; set ruf.uhrmacher; play abschluss\n";

const ALBRECHT: &str = "dialog albrecht
speaker albrecht \"Händler Albrecht\"
node start
  albrecht: \"Guten Tag! Was darf es sein?\"
  if has(unruhfeder) and not flag(feder.bezahlt) -> zahlen
  answer \"Ich schaue mich nur um.\" -> end
node zahlen
  albrecht: \"Die Unruhfeder kostet 3,50 Mark.\"
  answer \"Hier, bitte.\" if money >= 350 do pay 350; set feder.bezahlt -> danke
  answer \"Das ist mir zu teuer.\" -> end
node danke
  albrecht: \"Besten Dank!\"\n";

/// the app's tag and data version in its saves
const APP: [u8; 4] = *b"UHR1";
const APP_VERSION: u32 = 1;

/// the door of a shop: open or shut (a component the save carries)
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tuer {
    offen: bool,
}

impl Persist for Tuer {
    fn write(&self, w: &mut Writer) {
        w.bool(self.offen);
    }
    fn read(r: &mut Reader<'_>) -> Result<Tuer, SaveError> {
        Ok(Tuer { offen: r.bool()? })
    }
}

/// what the script does in a tick (when no dialog and no cutscene runs)
#[derive(Clone, Copy)]
enum Beat {
    /// stand with the eye here, looking there
    Stand([f64; 3], [f64; 3]),
    /// press use
    Press,
    /// the answer to the open choice
    Answer(usize),
}

const SCRIPT: [Beat; 15] = [
    Beat::Stand([0.0, 1.6, -0.5], [0.0, 0.0, -1.0]),
    Beat::Press,
    Beat::Answer(1),
    Beat::Answer(0),
    Beat::Stand([4.0, 1.6, -1.5], [1.0, 0.0, 0.0]),
    Beat::Press,
    Beat::Press,
    Beat::Stand([5.5, 1.6, -1.5], [1.0, 0.0, 0.0]),
    Beat::Press,
    Beat::Answer(0),
    Beat::Stand([-4.5, 1.6, -2.0], [-1.5, -0.6, 0.0]),
    Beat::Press,
    Beat::Stand([0.0, 1.6, -0.5], [0.0, 0.0, -1.0]),
    Beat::Press,
    Beat::Answer(0),
];

/// the content: definitions, dialogs, the timeline
struct Content {
    items: ItemDefs,
    quests: QuestDefs,
    dialogs: Vec<Dialog>,
    timelines: Vec<Timeline>,
}

fn content() -> Option<Content> {
    Some(Content {
        items: ItemDefs::parse(ITEMS).ok()?,
        quests: QuestDefs::parse(QUESTS).ok()?,
        dialogs: alloc::vec![Dialog::parse(crate::dialog_t::KESSLER).ok()?, Dialog::parse(ALBRECHT).ok()?],
        timelines: alloc::vec![Timeline::parse(crate::cutscene_t::ABSCHLUSS).ok()?],
    })
}

/// the running game: the world, its physics, the story and the app's own state
struct Play {
    world: World,
    phys: PhysicsWorld,
    door_body: Option<BodyId>,
    story: Story,
    view: View,
    beat: u32,
    tick: u32,
    dialog: Option<(String, DialogRunner)>,
    cutscene: Option<(String, TimelinePlayer)>,
}

fn view(eye: [f64; 3], dir: [f64; 3]) -> View {
    let e = Vec3::new(eye[0], eye[1], eye[2]);
    View::look_at(e, e + Vec3::new(dir[0], dir[1], dir[2]), Vec3::Y).unwrap_or(View { eye: e, forward: Vec3::new(0.0, 0.0, -1.0), up: Vec3::Y })
}

/// the world as the content builds it (before any save is loaded)
fn build(c: &Content) -> Play {
    let mut world = World::new();
    let mut phys = PhysicsWorld::new();
    phys.add(Shape::cuboid(Vec3::new(0.1, 1.5, 2.0)), Iso::at(Vec3::new(5.0, 1.5, -4.0)));
    phys.add(Shape::cuboid(Vec3::new(0.1, 1.5, 1.5)), Iso::at(Vec3::new(5.0, 1.5, 0.5)));
    let door_body = phys.add(Shape::cuboid(Vec3::new(0.05, 1.1, 0.5)), Iso::at(Vec3::new(5.0, 1.1, -1.5)));
    let head = Vec3::new(0.0, 1.6, 0.0);
    world.spawn_with((SaveId(1), Pose::at(Vec3::new(0.0, 0.0, -3.0)), Usable::sphere(head, 0.3, "Mit Frau Kessler sprechen", "rede:kessler").with_reach(2.5)));
    world.spawn_with((SaveId(2), Pose::at(Vec3::new(7.0, 0.0, -1.5)), Usable::sphere(head, 0.3, "Mit Händler Albrecht sprechen", "rede:albrecht").with_reach(2.5)));
    world.spawn_with((SaveId(3), Pose::at(Vec3::new(5.8, 1.6, -1.5)), Usable::sphere(Vec3::ZERO, 0.1, "Unruhfeder nehmen", "nimm:unruhfeder").with_priority(1)));
    world.spawn_with((SaveId(4), Pose::at(Vec3::new(-6.0, 0.0, -2.0)), Usable::boxed(Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.8, 0.1, 0.4), "Uhr reparieren", "werkbank")));
    world.spawn_with((SaveId(5), Pose::at(Vec3::new(5.0, 0.0, -1.5)), Usable::boxed(Vec3::new(0.0, 1.1, 0.0), Vec3::new(0.05, 1.1, 0.5), "Tür öffnen", "tür:laden").with_body(door_body), Tuer { offen: false }));
    let mut story = Story::new(c.items.clone(), c.quests.clone());
    let _ = story.apply(&fx("earn 500"));
    story.take_events();
    Play { world, phys, door_body: Some(door_body), story, view: view([0.0, 1.6, 0.0], [0.0, 0.0, -1.0]), beat: 0, tick: 0, dialog: None, cutscene: None }
}

fn fx(s: &str) -> Effects {
    Effects::parse(s).unwrap_or_default()
}

/// FNV-1a over what is observed
struct Sum {
    h: u64,
    n: u64,
}

impl Sum {
    fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.h ^= x as u64;
            self.h = self.h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.n += 1;
    }
    fn u(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    fn f(&mut self, v: f64) {
        self.u(v.to_bits());
    }
    fn v(&mut self, v: Vec3) {
        self.f(v.x);
        self.f(v.y);
        self.f(v.z);
    }
    fn s(&mut self, s: &str) {
        self.bytes(s.as_bytes());
    }
}

fn find(w: &World, id: u64) -> Option<game::Entity> {
    w.column::<SaveId>().and_then(|c| c.iter().find(|(_, s)| s.0 == id).map(|(e, _)| e))
}

/// what the door's state means for the rest: its Usable off and its collider gone when open
fn sync_door(p: &mut Play) {
    let Some(e) = find(&p.world, 5) else { return };
    let open = p.world.get::<Tuer>(e).is_some_and(|t| t.offen);
    if let Some(mut u) = p.world.get_mut::<Usable>(e) {
        u.enabled = !open;
    }
    if open {
        if let Some(b) = p.door_body.take() {
            p.phys.remove(b);
        }
    }
}

fn dialog_index(c: &Content, name: &str) -> Option<usize> {
    c.dialogs.iter().position(|d| d.id == name)
}

/// one tick of the game; false when the story is over
fn step(c: &Content, p: &mut Play, sum: &mut Sum) -> bool {
    p.tick += 1;
    sum.u(p.tick as u64);
    // the hint under the gaze
    let gaze = Gaze::first_person(p.view);
    let target = pick(&p.world, &gaze, Some((&p.phys, &Filter::ALL)));
    match &target {
        Some(t) => {
            sum.u(p.world.get::<SaveId>(t.entity).map_or(0, |s| s.0));
            sum.s(t.prompt());
            sum.f(t.t);
            sum.v(t.anchor);
        }
        None => sum.u(u64::MAX),
    }
    let press = target.map(|t| t.press());
    if let Some((name, mut player)) = p.cutscene.take() {
        if let Some(tl) = c.timelines.iter().find(|t| t.id == name) {
            match player.tick(tl, &mut p.story) {
                Some(k) => {
                    let f = tl.sample(k);
                    sum.u(k as u64);
                    if let Some(cam) = f.camera {
                        sum.v(cam.eye);
                        sum.v(cam.target);
                        sum.f(cam.fov);
                    }
                    sum.f(f.bars);
                    for q in &f.texts {
                        sum.s(&q.text.text);
                    }
                    for fig in &f.figures {
                        sum.s(fig.figure);
                        sum.v(fig.pos);
                        sum.f(fig.heading);
                        sum.f(fig.speed);
                        sum.u(match fig.walk {
                            Walk::Before => 0,
                            Walk::Walking => 1,
                            Walk::Waiting => 2,
                            Walk::Arrived => 3,
                        });
                    }
                    p.cutscene = Some((name, player));
                }
                None => sum.s("Ende der Zwischensequenz"),
            }
        }
    } else if let Some((name, mut runner)) = p.dialog.take() {
        let Some(d) = dialog_index(c, &name).and_then(|i| c.dialogs.get(i)) else { return false };
        let mut open = true;
        if runner.choosing.is_some() {
            let n = match SCRIPT.get(p.beat as usize) {
                Some(Beat::Answer(n)) => *n,
                _ => 0,
            };
            p.beat += 1;
            let r = runner.choose(d, &mut p.story, n);
            sum.s(&format!("{:?}", r));
        } else {
            let s = runner.next(d, &mut p.story);
            match &s {
                DialogStep::Line { speaker, text, .. } => {
                    sum.s(speaker);
                    sum.s(&text.text);
                }
                DialogStep::Choose(a) => {
                    for t in a {
                        sum.s(&t.text);
                    }
                }
                DialogStep::End | DialogStep::Stuck => {
                    sum.s("Ende des Gesprächs");
                    open = false;
                }
            }
        }
        if open {
            p.dialog = Some((name, runner));
        }
    } else {
        let Some(&beat) = SCRIPT.get(p.beat as usize) else { return false };
        p.beat += 1;
        match beat {
            Beat::Stand(eye, dir) => p.view = view(eye, dir),
            Beat::Press => {
                if let Some(ev) = press {
                    sum.s(&ev.action);
                    act(p, &ev.action, ev.entity);
                }
            }
            Beat::Answer(_) => sum.s("keine Wahl offen"),
        }
    }
    p.story.update();
    for e in p.story.take_events() {
        sum.s(&format!("{:?}", e));
        if let game::story::StoryEvent::Play(t) = e {
            p.cutscene = Some((t, TimelinePlayer::new()));
        }
    }
    true
}

/// what a press means in this app
fn act(p: &mut Play, action: &str, e: game::Entity) {
    match action {
        "rede:kessler" => p.dialog = Some((String::from("kessler"), DialogRunner::new())),
        "rede:albrecht" => p.dialog = Some((String::from("albrecht"), DialogRunner::new())),
        "tür:laden" => {
            p.world.insert(e, Tuer { offen: true });
            sync_door(p);
        }
        "nimm:unruhfeder" => {
            if p.story.apply(&fx("give unruhfeder; set feder.genommen")).is_ok() {
                p.world.despawn(e);
            }
        }
        "werkbank" => {
            let ready = Cond::parse("has(unruhfeder) and has(taschenuhr)").is_ok_and(|c| c.eval(&p.story));
            if ready {
                p.story.apply_or_report(&fx("take unruhfeder; set uhr.repariert"));
            }
        }
        _ => {}
    }
}

fn write_runner_opt<T>(w: &mut Writer, x: &Option<(String, T)>, f: impl Fn(&T, &mut Writer)) {
    match x {
        Some((name, r)) => {
            w.bool(true);
            w.str(name);
            f(r, w);
        }
        None => w.bool(false),
    }
}

/// the save: the story, the world's components, the app's own state
fn save(p: &Play) -> Vec<u8> {
    let mut b = SaveBuilder::new(APP, APP_VERSION);
    b.section(STATE_TAG, STATE_VERSION, |w| p.story.write_state(w));
    b.section(*b"WRLD", 1, |w| {
        save::write_ids(&p.world, w);
        save::write_column::<Pose>(&p.world, w);
        save::write_column::<Tuer>(&p.world, w);
    });
    b.section(*b"APP ", 1, |w| {
        w.vec3(p.view.eye);
        w.vec3(p.view.forward);
        w.vec3(p.view.up);
        w.u32(p.beat);
        w.u32(p.tick);
        write_runner_opt(w, &p.dialog, |r, w| r.write(w));
        write_runner_opt(w, &p.cutscene, |r, w| r.write(w));
    });
    b.finish()
}

/// a game from a save: the content's world first, then what the save says
fn load(c: &Content, bytes: &[u8]) -> Result<Play, SaveError> {
    let mut f = SaveFile::parse(bytes, APP)?;
    f.migrate(APP_VERSION, &mut |_: &mut SaveFile| Err(SaveError::Migration(String::from("no older versions"))))?;
    let mut p = build(c);
    // everything parsed before anything changes
    let mut story = Story::new(c.items.clone(), c.quests.clone());
    let s = f.need(STATE_TAG)?;
    story.read_state(&mut s.reader(), s.version)?;
    let wsec = f.need(*b"WRLD")?;
    let mut r = wsec.reader();
    let ids = save::read_ids(&mut r)?;
    let poses = save::read_column::<Pose>(&mut r)?;
    let doors = save::read_column::<Tuer>(&mut r)?;
    r.end()?;
    let a = f.need(*b"APP ")?;
    let mut r = a.reader();
    let view = View { eye: r.vec3()?, forward: r.vec3()?, up: r.vec3()? };
    let beat = r.u32()?;
    let tick = r.u32()?;
    let dialog = if r.bool()? { Some((r.string()?, DialogRunner::read(&mut r)?)) } else { None };
    let cutscene = if r.bool()? { Some((r.string()?, TimelinePlayer::read(&mut r)?)) } else { None };
    r.end()?;
    let map = save::apply_ids(&mut p.world, &ids);
    save::apply_column(&mut p.world, &map, poses);
    save::apply_column(&mut p.world, &map, doors);
    sync_door(&mut p);
    p.story = story;
    p.view = view;
    p.beat = beat;
    p.tick = tick;
    p.dialog = dialog;
    p.cutscene = cutscene;
    Ok(p)
}

/// the ticks where the run without saving had: the first after paying (no dialog open), a choice open in
/// Albrecht's dialog, the 100th tick of the cutscene
struct Marks {
    paid: u32,
    choosing: u32,
    cutscene: u32,
}

/// a whole run; saved and loaded at the start of tick `save_at` (through mem://).  The checksum, the values
/// folded, the final state, the marks, an error of the load
fn run(c: &Content, save_at: Option<u32>) -> (u64, u64, Play, Marks, Option<SaveError>) {
    let mut p = build(c);
    let mut sum = Sum { h: 0xcbf2_9ce4_8422_2325, n: 0 };
    let mut marks = Marks { paid: 0, choosing: 0, cutscene: 0 };
    let mut error = None;
    let mut cut_ticks = 0;
    for _ in 0..5000 {
        if save_at == Some(p.tick) {
            let bytes = save(&p);
            let path = "mem://gametest/story/taschenuhr.sav";
            let read = if plat::write_file(path, &bytes) { plat::read_file(path) } else { None };
            match read.as_deref().map(|b| load(c, b)) {
                Some(Ok(q)) => p = q,
                Some(Err(e)) => error = Some(e),
                None => error = Some(SaveError::Missing(*b"FILE")),
            }
        }
        if !step(c, &mut p, &mut sum) {
            break;
        }
        if marks.choosing == 0 && p.dialog.as_ref().is_some_and(|(n, r)| n == "albrecht" && r.choosing.is_some()) {
            marks.choosing = p.tick;
        }
        if marks.paid == 0 && p.dialog.is_none() && p.story.state.flags.contains("feder.bezahlt") {
            marks.paid = p.tick;
        }
        if p.cutscene.is_some() {
            cut_ticks += 1;
            if cut_ticks == 100 {
                marks.cutscene = p.tick;
            }
        }
    }
    sum.bytes(&save(&p));
    (sum.h, sum.n, p, marks, error)
}

/// --storysum: the checksum of the run without saving
pub fn checksum() -> (u64, u64) {
    match content() {
        Some(c) => {
            let (h, n, ..) = run(&c, None);
            (h, n)
        }
        None => (0, 0),
    }
}

pub fn run_group(c: &mut Ctx) {
    let Some(ct) = content() else {
        c.check(false, || String::from("the content of the story does not parse"));
        return;
    };
    // the content is clean
    let known = game::story::Known::of(&Story::new(ct.items.clone(), ct.quests.clone())).with_timelines(&["abschluss"]);
    let problems: Vec<String> = ct.dialogs.iter().flat_map(|d| d.problems(&known)).chain(ct.timelines.iter().flat_map(|t| t.problems(&known))).map(|p| format!("{}", p)).collect();
    c.check(problems.is_empty(), || format!("problems of the content: {:?}", problems));
    let (h, n, p, marks, _) = run(&ct, None);
    // the end as computed by hand: 500 - 350 + 800 Pfennig, three Zahnräder from the cutscene, the quest done
    let s = &p.story;
    let flags: Vec<&str> = s.state.flags.iter().map(|f| f.as_str()).collect();
    let ok = s.state.wallet.balance == 950
        && s.state.inventory.count("zahnrad") == 3
        && s.state.inventory.count("taschenuhr") == 0
        && s.state.inventory.count("unruhfeder") == 0
        && s.quest_state("taschenuhr") == QuestState::Done
        && flags == ["feder.bezahlt", "feder.genommen", "lohn.gefragt", "ruf.uhrmacher", "uhr.repariert"]
        && p.beat == SCRIPT.len() as u32
        && p.dialog.is_none()
        && p.cutscene.is_none()
        && find(&p.world, 3).is_none()
        && find(&p.world, 5).and_then(|e| p.world.get::<Tuer>(e).copied()) == Some(Tuer { offen: true });
    c.check(ok, || format!("the end: money {} flags {:?} quest {:?} beat {} tick {}", s.state.wallet.balance, flags, s.quest_state("taschenuhr"), p.beat, p.tick));
    let j = s.journal();
    c.check(j.len() == 1 && j[0].done.len() == 3 && j[0].current.is_none(), || format!("journal {:?}", j));
    c.check(marks.paid > 0 && marks.choosing > 0 && marks.cutscene > marks.paid && marks.choosing < marks.paid, || format!("marks {} {} {}", marks.paid, marks.choosing, marks.cutscene));
    // saved and loaded at three places: the same checksum
    for (what, at) in [("after paying", marks.paid), ("a choice open", marks.choosing), ("in the cutscene", marks.cutscene)] {
        let (h2, n2, p2, _, err) = run(&ct, Some(at));
        c.check(err.is_none() && h2 == h && n2 == n && p2.story.state == p.story.state, || format!("saved {} (tick {}): {:016x} vs {:016x}, {:?}", what, at, h2, h, err));
    }
    // the same run twice
    let (h3, ..) = run(&ct, None);
    c.check(h3 == h, || String::from("twice the same"));
    // a damaged save is refused and the game goes on from its own state
    let mut bad = save(&p);
    let mid = bad.len() / 2;
    bad[mid] ^= 4;
    c.check(load(&ct, &bad).err() == Some(SaveError::Checksum), || String::from("a damaged save"));
    c.check(load(&ct, &save(&p)).is_ok_and(|q| save(&q) == save(&p)), || String::from("load and save: the same bytes"));
}

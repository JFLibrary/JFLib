// t_frame -- plattest --test frame: the frames the system draws around our windows dark or light
// (plat::set_frame_dark).  Windows: DWM's own record of each window (DWMWA_USE_IMMERSIVE_DARK_MODE
// through win_test WT_DARK) for windows that exist when it changes and for windows made later,
// before they are shown -- a second top-level window, an owned tool window with the system's
// frame; these windows are never shown.  Windows 11 must say what a frame is (a WT_DARK that never
// answers would pass everything); Windows 10 may not, and before 1809 has no dark frames.  Then
// the UI: a window of ui::run_window (shown without activation; a real window also under the
// --script that `build_rs.py test` passes, which would make ui::run headless, without an OS window)
// gets its frame from the app's theme before it is shown, and theme_set switches it (ui's
// theme_build -> set_frame_dark).  The other systems: the call does nothing.

#[cfg(windows)]
pub use win::t_frame;

#[cfg(not(windows))]
pub fn t_frame(t: &mut crate::T) {
    plat::set_frame_dark(true);
    plat::set_frame_dark(false);
    t.info("  (frame: dark frames are Windows' (DWM); here set_frame_dark does nothing)\n");
}

#[cfg(windows)]
mod win {
    use alloc::format;
    use alloc::vec::Vec;

    use plat::*;
    use ui::{App, AppDesc, Ui};

    use crate::T;

    /// Windows 11's first build: DWM reads the frame back there (DwmGetWindowAttribute)
    const WIN11: i64 = 22_000;

    /// what DWM holds for window w: 1 dark, 0 light, -1 nothing
    fn dark(w: i32) -> i64 {
        win_test(WT_DARK, w, [0; 4])
    }

    pub fn t_frame(t: &mut T) {
        evq_clear();
        set_frame_dark(false);
        let w = win_create("plattest frame", 160, 100, PWF_RESIZABLE, PW_NOOWNER, PW_DEFAULT, PW_DEFAULT);
        t.check(w >= 0, "frame: win_create (top-level, library frame)");
        if w < 0 {
            return;
        }
        if dark(w) < 0 {
            // Windows 11 says what a frame is: a readback that never answers is a failure there
            let build = win_test(WT_OS_BUILD, -1, [0; 4]);
            t.check(build < WIN11, &format!("frame: DWM says nothing about the frame only before Windows 11 (build {build})"));
            // Windows 10 (before 1809: no dark frames at all): the calls must leave the windows alone
            set_frame_dark(true);
            set_frame_dark(false);
            t.check(win_get_rect(w).is_some(), "frame: no dark frames here (DWM does not say), the window stays");
            win_destroy(w);
            evq_clear();
            return;
        }
        t.check(dark(w) == 0, "frame: light before set_frame_dark");
        set_frame_dark(true);
        t.check(dark(w) == 1, "frame: set_frame_dark(true) -> an existing window's frame is dark");
        // made while the frames are dark: dark from the start, before they are shown
        let w2 = win_create("plattest frame 2", 160, 100, PWF_SYSFRAME, PW_NOOWNER, PW_DEFAULT, PW_DEFAULT);
        let w3 = win_create("plattest frame tool", 100, 80, PWF_TOOL | PWF_SYSFRAME, w, PW_DEFAULT, PW_DEFAULT);
        let (d2, d3) = (dark(w2), dark(w3));
        let hidden = [w, w2, w3].iter().all(|&k| win_test(WT_VISIBLE, k, [0; 4]) == 0);
        t.check(w2 >= 0 && w3 >= 0 && d2 == 1 && d3 == 1 && hidden,
                "frame: windows made later (top-level, owned tool window) are dark before they are shown");
        if (d2, d3) != (1, 1) {
            t.info(&format!("  (windows {w2} {w3}: {d2} {d3})\n"));
        }
        set_frame_dark(false);
        t.check([w, w2, w3].iter().all(|&k| dark(k) == 0), "frame: set_frame_dark(false) -> every window light again");
        set_frame_dark(false);
        t.check(dark(w) == 0, "frame: the same value again changes nothing");
        let w4 = win_create("plattest frame 4", 100, 80, PWF_SYSFRAME, w, PW_DEFAULT, PW_DEFAULT);
        t.check(dark(w4) == 0, "frame: a window made while the frames are light is light");
        set_frame_dark(true);
        t.check([w, w2, w3, w4].iter().all(|&k| dark(k) == 1), "frame: ... and dark with the others when they turn dark");
        for k in [w4, w3, w2, w] {
            win_destroy(k);
        }
        set_frame_dark(false);
        evq_clear();
        ui_frame(t);
    }

    const DESC: AppDesc = AppDesc { title: "plattest frame ui", w: 320, h: 200, flags: ui::AF_DARK, ..AppDesc::NONE };

    /// the UI's part: what DWM holds for the main window (window 0: the plat windows above are
    /// gone) at App::init and after each theme_set, with the value it should hold
    struct Themer {
        seen: Vec<(i64, i64, &'static str)>,
        done: bool,
    }

    impl App for Themer {
        fn init(&mut self, _ui: &mut Ui) -> bool {
            // AF_DARK: known before the window is made, so it was shown dark
            self.seen.push((dark(0), 1, "frame ui: a dark app's main window is dark when App::init runs (shown)"));
            true
        }

        fn frame(&mut self, ui: &mut Ui) {
            ui.text(ui::TS_BODY, "Rahmen");
            if self.done {
                return;
            }
            self.done = true;
            ui.theme_set(0);
            self.seen.push((dark(0), 0, "frame ui: theme_set(0) -> the main window's frame light"));
            ui.theme_set(1);
            self.seen.push((dark(0), 1, "frame ui: theme_set(1) -> dark again"));
            ui.quit();
        }
    }

    fn ui_frame(t: &mut T) {
        // a test's window leaves the keyboard and the other windows alone; no placement kept
        let noact = env("jfgui_TEST_NOACTIVATE");
        setenv("jfgui_TEST_NOACTIVATE", Some("1"));
        let mut app = Themer { seen: Vec::new(), done: false };
        // (run_window: the real window even when the test runs under --script)
        let code = ui::run_window(&DESC, &mut app, &style::STYLE);
        setenv("jfgui_TEST_NOACTIVATE", noact.as_deref());
        t.check(code == 0, "frame ui: the window ran");
        t.check(app.seen.len() == 3, "frame ui: App::init and one frame ran");
        for (got, want, what) in app.seen {
            t.check(got == want, &format!("{what} (DWM: {got}, wanted {want})"));
        }
        evq_clear();
    }
}

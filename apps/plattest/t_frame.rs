// t_frame -- plattest --test frame: the frames the system draws around our windows dark or light
// (plat::set_frame_dark).  Windows: DWM's own record of each window (DWMWA_USE_IMMERSIVE_DARK_MODE
// through win_test WT_DARK) for windows that exist when it changes and for windows made later,
// before they are shown -- a second top-level window, an owned tool window with the system's
// frame.  The windows are never shown: nothing appears on the screen.  The other systems: the
// call does nothing.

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

    use plat::*;

    use crate::T;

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
            // before Windows 10 1809: no dark frames; the calls must leave the windows alone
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
    }
}

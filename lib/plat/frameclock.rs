//! The display's clock and waits that end on time, for programs that show motion (a game's window, a video): when the display
//! takes its pictures, so that each picture can show the moment it is seen at.
//!
//!   refresh_clock() -> Option<RefreshClock>    Windows: the compositor's clock (DwmGetCompositionTimingInfo): the period of a
//!                                              refresh and the moment of one of them, on `time_us`'s clock.  None elsewhere and
//!                                              where the compositor does not say: `screen::monitors()` has the rate (refresh_mhz)
//!   precise_wait(on)                           the window loop's `wait` ends within about half a millisecond of its deadline.
//!                                              Windows alone needs it: its waits end at a tick of the system's clock, 15.6 ms
//!                                              apart unless the process asks for more; here through a waitable timer of high
//!                                              resolution (Windows 10 1803), without changing the system's clock.  On the other
//!                                              systems waits end on time anyway
//!
//! Both belong to the UI thread's loop; the clock may be read from any thread.

use core::sync::atomic::{AtomicBool, Ordering};

/// (GAME2 wave 5) when the display takes its pictures (refresh_clock)
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RefreshClock {
    /// a refresh takes this long (microseconds)
    pub period_us: f64,
    /// the moment of one refresh, the last before the call or near it (`time_us`)
    pub at_us: u64,
}

static PRECISE: AtomicBool = AtomicBool::new(false);

/// (GAME2 wave 5) the window loop's waits end on time (false at first); see the module
pub fn precise_wait(on: bool) {
    PRECISE.store(on, Ordering::Relaxed);
}

/// whether precise_wait is on
pub fn precise_wait_on() -> bool {
    PRECISE.load(Ordering::Relaxed)
}

/// (GAME2 wave 5) the display's clock as the compositor has it (the primary display's, or the fastest's, as Windows sees fit); see
/// the module
pub fn refresh_clock() -> Option<RefreshClock> {
    os::refresh_clock()
}

#[cfg(windows)]
pub(crate) use os::timer_until;

#[cfg(windows)]
mod os {
    use core::sync::atomic::{AtomicIsize, Ordering};

    use super::RefreshClock;

    crate::win_dll::system_dll! { "dwmapi.dll" {
        fn DwmGetCompositionTimingInfo(h: isize, info: *mut u8) -> i32 = crate::win_dll::E_FAIL;
    } }
    crate::win_dll::system_dll! { "kernel32.dll" {
        fn CreateWaitableTimerExW(sec: usize, name: usize, flags: u32, access: u32) -> isize = 0;
        fn SetWaitableTimer(h: isize, due: *const i64, period: i32, done: usize, arg: usize, resume: i32) -> i32 = 0;
        fn QueryPerformanceFrequency(f: *mut i64) -> i32 = 0;
    } }

    /// bytes of DWM_TIMING_INFO (packed); where its refresh period and its last refresh lie (QPC ticks)
    const INFO: usize = 292;
    const PERIOD: usize = 12;
    const VBLANK: usize = 28;

    pub fn refresh_clock() -> Option<RefreshClock> {
        let mut b = [0u8; INFO];
        b[..4].copy_from_slice(&(INFO as u32).to_le_bytes());
        let mut f = 0i64;
        // SAFETY: the record is as long as its first field says; a plain out-parameter.
        let ok = unsafe { DwmGetCompositionTimingInfo(0, b.as_mut_ptr()) == 0 && QueryPerformanceFrequency(&mut f) != 0 };
        let at = |o: usize| {
            let mut v = [0u8; 8];
            v.copy_from_slice(&b[o..o + 8]);
            u64::from_le_bytes(v)
        };
        let (period, vblank) = (at(PERIOD), at(VBLANK));
        if !ok || f <= 0 || period == 0 || vblank == 0 {
            return None;
        }
        Some(RefreshClock { period_us: period as f64 * 1e6 / f as f64, at_us: (vblank as u128 * 1_000_000 / f as u128) as u64 })
    }

    static TIMER: AtomicIsize = AtomicIsize::new(0);

    /// a waitable timer that fires `us` microseconds from now (0: none; the caller waits as ever)
    pub fn timer_until(us: u64) -> isize {
        let mut h = TIMER.load(Ordering::Relaxed);
        // SAFETY: CREATE_WAITABLE_TIMER_HIGH_RESOLUTION (2), TIMER_ALL_ACCESS; no name, no attributes.
        if h == 0 {
            h = unsafe { CreateWaitableTimerExW(0, 0, 2, 0x1F_0003) };
            if h == 0 {
                return 0;
            }
            if TIMER.compare_exchange(0, h, Ordering::Relaxed, Ordering::Relaxed).is_err() {
                // (the UI thread alone waits here: this cannot happen)
                h = TIMER.load(Ordering::Relaxed);
            }
        }
        // a negative due time counts from now, in 100 ns
        let due = -((us.min(1_000_000) * 10).max(1) as i64);
        // SAFETY: our timer; a plain in-parameter; no completion routine.
        if unsafe { SetWaitableTimer(h, &due, 0, 0, 0, 0) } != 0 { h } else { 0 }
    }
}

#[cfg(not(windows))]
mod os {
    pub fn refresh_clock() -> Option<super::RefreshClock> {
        None
    }
}

// fine -- (GAME2 foundation round, S35) waits as short as they are asked for
//
//   fine_timers(true)    the system's timer at its finest for this process, until fine_timers(false): a wait of 4 ms (an event loop's
//                        timeout, ui.timer, sleep_ms) takes 4 to 5 ms.  On Windows waits otherwise end with the clock's tick, up
//                        to 15.6 ms late, too coarse to pace a game's pictures (timeBeginPeriod; calls nest, and the process's
//                        end undoes it).  Elsewhere waits are that fine anyway: nothing happens
//
// For a program that paces pictures while it does: a finer clock wakes the processor more often.

#[cfg(windows)]
crate::win_dll::system_dll! { "winmm.dll" {
    fn timeBeginPeriod(ms: u32) -> u32 = 97;
    fn timeEndPeriod(ms: u32) -> u32 = 97;
} }

/// the finest waits for this process, or back to the system's (see the module header) -> whether the system took it
pub fn fine_timers(on: bool) -> bool {
    #[cfg(windows)]
    {
        // SAFETY: both take a number; 1 ms is what Windows documents as the finest.
        return unsafe { if on { timeBeginPeriod(1) } else { timeEndPeriod(1) } } == 0;
    }
    #[cfg(not(windows))]
    {
        let _ = on;
        true
    }
}

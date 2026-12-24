// (GAME2, the region) how long the renderer waits for the GPU.  Other programs may keep the graphics card busy for longer than any wait of ours takes on
// an idle one: a game that loads beside another one waited its ten seconds, gave up and began all over.  A wait goes in turns: after each one the device is asked
// whether it still lives (a lost one ends the wait at once), and when all turns are over it is an error as before.

use gpu::{Device, GpuError, Result, SubmitId};

/// a wait for the GPU: so long a turn, so many of them ([`crate::Renderer::set_patience`])
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patience {
    pub turn_ns: u64,
    pub turns: u32,
}

impl Default for Patience {
    /// five minutes, in turns of ten seconds
    fn default() -> Patience {
        Patience { turn_ns: 10_000_000_000, turns: 30 }
    }
}

impl Patience {
    /// waits for a submission -> it is done (the browser cannot wait: false at once if it is not)
    pub(crate) fn wait(self, dev: &Device, id: SubmitId) -> Result<bool> {
        for _ in 0..self.turns.max(1) {
            if dev.wait(id, self.turn_ns)? {
                return Ok(true);
            }
            if cfg!(target_arch = "wasm32") {
                break;
            }
        }
        Ok(false)
    }

    /// waits for all that was submitted so far; what was let go of is freed then (the browser frees on its own and cannot wait)
    pub(crate) fn settle(self, dev: &Device) -> Result<()> {
        if !cfg!(target_arch = "wasm32") {
            let id = dev.queue().flush()?;
            if !self.wait(dev, id)? {
                return Err(GpuError::Timeout);
            }
        }
        match dev.wait_idle() {
            Err(GpuError::Unsupported(_)) => Ok(()),
            r => r,
        }
    }
}

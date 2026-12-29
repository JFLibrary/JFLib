// stdout -- standard output, and who has it: the program, or a protocol spoken over it
//
//   write_stdout(bytes)      text to standard output; to standard error while a protocol has it
//   ProtocolStdout::begin()  (agent_io::serve_stdio, the UI's --agent-json / --agent-mcp) while one lives
//                            standard output belongs to the protocol, whose lines only ::write writes
//
// Whatever prints goes through write_stdout -- the dry runs of a run without a window ("sound: ...",
// "tray: ..."), the app itself -- so no line of theirs gets between two responses.  println! of a program
// with std and rt::os::write_stdout go past it.

use core::sync::atomic::{AtomicU32, Ordering};

static PROTOCOLS: AtomicU32 = AtomicU32::new(0);

/// Write bytes to standard output, or to standard error while a protocol has standard output: during
/// `agent_io::serve_stdio`, and in an app started with --agent-json or --agent-mcp from before
/// `App::init` until the process ends
pub fn write_stdout(b: &[u8]) {
    if PROTOCOLS.load(Ordering::Relaxed) > 0 { rt::os::write_stderr(b) } else { rt::os::write_stdout(b) }
}

/// standard output for a protocol alone, as long as it lives
#[doc(hidden)]
#[must_use = "standard output is the program's again when this is dropped"]
pub struct ProtocolStdout(());

impl ProtocolStdout {
    pub fn begin() -> ProtocolStdout {
        PROTOCOLS.fetch_add(1, Ordering::Relaxed);
        ProtocolStdout(())
    }

    /// the protocol's own bytes
    pub fn write(&self, b: &[u8]) {
        rt::os::write_stdout(b)
    }
}

impl Drop for ProtocolStdout {
    fn drop(&mut self) {
        PROTOCOLS.fetch_sub(1, Ordering::Relaxed);
    }
}

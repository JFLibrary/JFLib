// stdout -- the program's standard output, and whom it belongs to
//
//   write_stdout(bytes)       the program's output, the dry runs' lines too ("sound: NAME",
//                             "tray: ...", "ui_open_url: ..."): stdout, or stderr after
//   stdout_for_protocol()     stdout belongs to a protocol from now on, until the process ends
//   write_protocol(bytes)     the protocol's own messages: always stdout
//
// A program that speaks a protocol over stdout (agent_io::serve_stdio; the UI's --agent-json and
// --agent-mcp) must write nothing else there: the other side reads every line as a message.  The
// switch lies below everything that prints, so that a new print cannot break a session.  It has no
// way back: the other side reads until the process ends, and an app still prints when it exits.
// (feature std) std's println! writes past it.

use core::sync::atomic::{AtomicBool, Ordering};

static PROTOCOL: AtomicBool = AtomicBool::new(false);

/// Write to the program's standard output; to stderr once stdout belongs to a protocol
/// (`stdout_for_protocol`).
pub fn write_stdout(b: &[u8]) {
    if PROTOCOL.load(Ordering::Relaxed) { rt::os::write_stderr(b) } else { rt::os::write_stdout(b) }
}

/// stdout belongs to a protocol from now on, until the process ends: `write_stdout` writes to
/// stderr, only `write_protocol` still reaches stdout.  `agent_io::serve_stdio` calls it; call it
/// yourself before anything that may print earlier.  (std's `println!` writes past it.)
pub fn stdout_for_protocol() {
    PROTOCOL.store(true, Ordering::Relaxed);
}

/// Write a protocol's message to stdout, whether or not `stdout_for_protocol` was called.
pub fn write_protocol(b: &[u8]) {
    rt::os::write_stdout(b);
}

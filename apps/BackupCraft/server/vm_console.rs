// vm_console -- the serial console and QEMU's messages of an instant VM, capped: the first MiB
// is kept (the boot), what comes after it is read from the pipe and dropped, so a guest that
// keeps writing fills neither the disk nor the memory of the server

use alloc::vec::Vec;

/// the most a console log keeps
pub const CONSOLE_LIMIT: usize = 1 << 20;

/// `bytes` added at the end of the log `path` while it holds less than CONSOLE_LIMIT
pub fn append_capped(path: &str, bytes: &[u8]) {
    let Some(f) = plat::File::create_new(path).or_else(|| plat::File::open(path, plat::FO_RW)) else { return };
    let len = f.size().unwrap_or(CONSOLE_LIMIT as u64);
    if len > CONSOLE_LIMIT as u64 {
        let _ = f.set_len(CONSOLE_LIMIT as u64);
    }
    if len < CONSOLE_LIMIT as u64 {
        let n = bytes.len().min(CONSOLE_LIMIT - len as usize);
        let _ = f.write_at(len, &bytes[..n]);
    }
}

/// the last `limit` bytes of a log (read from there, never the whole file)
pub fn read_tail(path: &str, limit: usize) -> Vec<u8> {
    let Some(f) = plat::File::open(path, plat::FO_READ) else { return Vec::new() };
    let len = f.size().unwrap_or(0);
    let n = len.min(limit as u64) as usize;
    let mut b = alloc::vec![0; n];
    let got = f.read_at(len.saturating_sub(n as u64), &mut b).unwrap_or(0);
    b.truncate(got);
    b
}

// Bounded control-channel IO primitives. Only explicitly enabled callers read stdin.

/// Read bytes from the process standard input. Zero denotes clean EOF.
/// Diagnostics use `write_stderr`. The responses of an agent session are `agent_io::serve_stdio`'s
/// to write: `write_stdout` goes to stderr while it runs.
#[cfg(windows)]
pub fn read_stdin(bytes: &mut [u8]) -> Result<usize, u32> {
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GetStdHandle(kind: u32) -> isize;
        fn ReadFile(handle: isize, buffer: *mut u8, count: u32, read: *mut u32, overlapped: *mut crate::win::Overlapped) -> i32;
        fn GetLastError() -> u32;
    }
    let mut read = 0;
    // SAFETY: buffer is writable for count bytes, the synchronous call cannot outlive it.
    unsafe {
        let handle = GetStdHandle(-10i32 as u32);
        if ReadFile(handle, bytes.as_mut_ptr(), bytes.len().min(u32::MAX as usize) as u32, &mut read, core::ptr::null_mut()) != 0 {
            Ok(read as usize)
        } else {
            let error = GetLastError();
            if error == 109 { Ok(0) } else { Err(error) }
        }
    }
}

/// Read bytes from the process standard input, retrying interrupted system calls and waiting
/// on a descriptor inherited non-blocking.
#[cfg(target_os = "linux")]
pub fn read_stdin(bytes: &mut [u8]) -> Result<usize, u32> {
    loop {
        // SAFETY: fd 0, a live writable slice, read cannot exceed the passed length.
        let count = unsafe { rt::os::syscall3(rt::os::SYS_READ, 0, bytes.as_mut_ptr() as usize, bytes.len()) };
        if count == -4 { continue; }
        if count == -11 {
            // EAGAIN: stdin was inherited non-blocking -- wait for data instead of failing
            let mut pfd = [0i32, 1]; // struct pollfd: fd 0, events POLLIN, revents 0
            // SAFETY: one pollfd record, no timeout.
            unsafe { rt::os::poll(pfd.as_mut_ptr() as usize, 1, -1) };
            continue;
        }
        return if count < 0 { Err((-count) as u32) } else { Ok(count as usize) };
    }
}

/// Read bytes from the process standard input (macOS, iOS), as on Linux: interrupted calls are
/// retried, a descriptor inherited non-blocking is waited on.
#[cfg(target_vendor = "apple")]
pub fn read_stdin(bytes: &mut [u8]) -> Result<usize, u32> {
    use crate::apple::ffi;
    loop {
        // SAFETY: fd 0, a live writable slice, read cannot exceed the passed length.
        let count = unsafe { ffi::read(0, bytes.as_mut_ptr().cast(), bytes.len()) };
        if count >= 0 {
            return Ok(count as usize);
        }
        match ffi::errno() {
            ffi::EINTR => continue,
            ffi::EAGAIN => {
                let mut pfd = ffi::Pollfd { fd: 0, events: ffi::POLLIN, revents: 0 };
                // SAFETY: one pollfd record, no timeout.
                unsafe { ffi::poll(&mut pfd, 1, -1) };
            }
            e => return Err(e as u32),
        }
    }
}

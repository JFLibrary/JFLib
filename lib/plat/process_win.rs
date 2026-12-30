// Windows child pipes and job ownership; no console window and only explicit handles inherited.
use alloc::{format, string::String, sync::Arc, vec, vec::Vec};
use super::Command;

#[repr(C)]
struct StartupInfo { cb: u32, rest: [u32; 25] }
#[repr(C)]
struct StartupEx { info: StartupInfo, attrs: usize }
#[repr(C)]
struct Security { size: u32, descriptor: usize, inherit: i32 }
#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreatePipe(read: *mut isize, write: *mut isize, sa: *const Security, size: u32) -> i32;
    fn SetHandleInformation(h: isize, mask: u32, flags: u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn GetLastError() -> u32;
    fn CreateProcessW(app: *const u16, cmd: *mut u16, pa: usize, ta: usize, inherit: i32, flags: u32, env: usize,
        dir: *const u16, si: *const StartupInfo, pi: *mut [isize; 3]) -> i32;
    fn InitializeProcThreadAttributeList(list: usize, count: u32, flags: u32, size: *mut usize) -> i32;
    fn UpdateProcThreadAttribute(list: usize, flags: u32, attr: usize, value: usize, size: usize, old: usize, returned: usize) -> i32;
    fn DeleteProcThreadAttributeList(list: usize);
    fn CreateJobObjectW(sa: usize, name: *const u16) -> isize;
    fn SetInformationJobObject(job: isize, class: u32, info: *const u8, size: u32) -> i32;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn TerminateJobObject(job: isize, code: u32) -> i32;
    fn TerminateProcess(process: isize, code: u32) -> i32;
    fn ResumeThread(thread: isize) -> u32;
    fn GetExitCodeProcess(process: isize, code: *mut u32) -> i32;
    fn GetProcessId(process: isize) -> u32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn PeekNamedPipe(h: isize, buf: usize, size: u32, read: usize, available: *mut u32, left: usize) -> i32;
    fn ReadFile(h: isize, buf: *mut u8, n: u32, done: *mut u32, ov: *mut crate::win::Overlapped) -> i32;
    fn WriteFile(h: isize, buf: *const u8, n: u32, done: *mut u32, ov: *mut crate::win::Overlapped) -> i32;
    fn SetNamedPipeHandleState(h: isize, mode: *const u32, max: *const u32, timeout: *const u32) -> i32;
    fn QueryInformationJobObject(job: isize, class: u32, info: *mut u32, size: u32, returned: usize) -> i32;
    fn GetStdHandle(which: u32) -> isize;
    fn SetConsoleCtrlHandler(handler: usize, add: i32) -> i32;
    fn GetEnvironmentStringsW() -> *mut u16;
    fn FreeEnvironmentStringsW(env: *mut u16) -> i32;
    fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
    fn GetWindowsDirectoryW(buf: *mut u16, size: u32) -> u32;
    fn LoadLibraryExA(name: *const u8, file: isize, flags: u32) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> usize;
}
/// SHELLEXECUTEINFOW
#[repr(C)]
struct ShellExecuteInfo {
    size: u32, mask: u32, hwnd: isize, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16,
    show: i32, inst_app: isize, id_list: usize, class: *const u16, hkey_class: isize, hot_key: u32, icon: isize, process: isize,
}
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::size_of::<ShellExecuteInfo>() == 112);
/// a function of a system DLL (0 = missing); only System32 is searched
fn proc_of(dll: &[u8], name: &[u8]) -> usize {
    // SAFETY: NUL-terminated names; the module stays loaded for the process.
    unsafe {
        let m = LoadLibraryExA(dll.as_ptr(), 0, 0x800); // LOAD_LIBRARY_SEARCH_SYSTEM32
        if m == 0 { 0 } else { GetProcAddress(m, name.as_ptr()) }
    }
}
fn wide0(s: &str) -> Vec<u16> { s.encode_utf16().chain(core::iter::once(0)).collect() }
/// ShellExecuteExW "runas", hidden; waits for the program -> its exit code (1223: refused)
pub(super) fn run_elevated(program: &str, args: &[&str]) -> Result<i32, String> {
    let exec = proc_of(b"shell32.dll\0", b"ShellExecuteExW\0");
    if exec == 0 { return Err(String::from("ShellExecuteExW fehlt")); }
    let co = proc_of(b"ole32.dll\0", b"CoInitializeEx\0");
    let couninit = proc_of(b"ole32.dll\0", b"CoUninitialize\0");
    let mut com = false;
    if co != 0 {
        // SAFETY: CoInitializeEx(NULL, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) for the shell on this thread.
        let ci: unsafe extern "system" fn(usize, u32) -> i32 = unsafe { core::mem::transmute(co) };
        // S_OK / S_FALSE need the matching CoUninitialize; RPC_E_CHANGED_MODE leaves COM as it was
        com = unsafe { ci(0, 6) } >= 0;
    }
    let _com = ComGuard(if com { couninit } else { 0 });
    let mut line = String::new();
    for (i, a) in args.iter().enumerate() { if i > 0 { line.push(' '); } line.push_str(&quote(a)); }
    let (verb, file, params) = (wide0("runas"), wide0(program), wide0(&line));
    let mut info = ShellExecuteInfo { size: core::mem::size_of::<ShellExecuteInfo>() as u32, mask: 0x40 | 0x100, hwnd: 0, verb: verb.as_ptr(), file: file.as_ptr(), params: params.as_ptr(),
        dir: core::ptr::null(), show: 0, inst_app: 0, id_list: 0, class: core::ptr::null(), hkey_class: 0, hot_key: 0, icon: 0, process: 0 };
    // SAFETY: ShellExecuteExW(SHELLEXECUTEINFOW*) with live NUL-terminated strings.
    let f: unsafe extern "system" fn(*mut ShellExecuteInfo) -> i32 = unsafe { core::mem::transmute(exec) };
    if unsafe { f(&mut info) } == 0 {
        let e = error();
        return Err(if e == 1223 { String::from("Die Rechteabfrage wurde abgelehnt") } else { format!("Start mit Administratorrechten fehlgeschlagen (Fehler {})", e) });
    }
    if info.process == 0 { return Err(String::from("kein Prozess")); }
    let process = Handle(info.process);
    let mut code = 1u32;
    // SAFETY: owned process handle; INFINITE wait, then its exit code.
    unsafe { WaitForSingleObject(process.0, 0xFFFF_FFFF); GetExitCodeProcess(process.0, &mut code); }
    Ok(code as i32)
}
pub(super) fn elevated() -> bool {
    let p = proc_of(b"shell32.dll\0", b"IsUserAnAdmin\0");
    if p == 0 { return false; }
    // SAFETY: IsUserAnAdmin() -> BOOL.
    let f: unsafe extern "system" fn() -> i32 = unsafe { core::mem::transmute(p) };
    unsafe { f() != 0 }
}
/// Windows cannot replace a process by another program: ERROR_NOT_SUPPORTED
pub(super) fn exec(_program: &str, _args: &[&str], _env: &[(&str, Option<&str>)]) -> u32 { 50 }
struct ComGuard(usize);
impl Drop for ComGuard { fn drop(&mut self) {
    if self.0 != 0 {
        // SAFETY: CoUninitialize() balances the successful CoInitializeEx of this thread.
        let f: unsafe extern "system" fn() = unsafe { core::mem::transmute(self.0) };
        unsafe { f() };
    }
} }
struct Handle(isize);
impl Drop for Handle { fn drop(&mut self) {
    // SAFETY: uniquely owned Windows handle.
    if self.0 != 0 && self.0 != -1 { unsafe { CloseHandle(self.0); } }
} }
fn error() -> u32 {
    // SAFETY: reads the current thread's last-error slot.
    unsafe { GetLastError() }
}
fn pipe(parent_reads: bool) -> Result<(Handle, Handle), u32> {
    let mut r = 0; let mut w = 0;
    let sa = Security { size: core::mem::size_of::<Security>() as u32, descriptor: 0, inherit: 1 };
    // SAFETY: valid output pointers and initialized SECURITY_ATTRIBUTES.
    if unsafe { CreatePipe(&mut r, &mut w, &sa, 65536) } == 0 { return Err(error()); }
    let pair = (Handle(r), Handle(w));
    // SAFETY: clear inheritance on the endpoint retained by the parent.
    if unsafe { SetHandleInformation(if parent_reads { r } else { w }, 1, 0) } == 0 { return Err(error()); }
    Ok(pair)
}
fn quote(s: &str) -> String {
    let mut out = String::from("\""); let mut slashes = 0;
    for ch in s.chars() {
        if ch == '\\' { slashes += 1; continue; }
        for _ in 0..if ch == '"' { slashes * 2 + 1 } else { slashes } { out.push('\\'); }
        slashes = 0; out.push(ch);
    }
    for _ in 0..slashes * 2 { out.push('\\'); } out.push('"'); out
}
fn fold(u: u16) -> u32 {
    char::from_u32(u as u32).map_or(u as u32, |c| c.to_lowercase().next().unwrap_or(c) as u32)
}
fn environment(c: &Command<'_>) -> Result<Vec<u16>, u32> {
    if c.env.is_empty() { return Ok(Vec::new()); }
    for (key, value) in c.env {
        if key.is_empty() || key.contains(['=', '\0']) || value.is_some_and(|v| v.contains('\0')) { return Err(87); }
    }
    // entries stay UTF-16 so unpaired surrogates of the inherited block are passed on unchanged
    let mut entries: Vec<Vec<u16>> = Vec::new();
    // SAFETY: OS supplies a double-NUL terminated environment block; freed after copying.
    unsafe {
        let p = GetEnvironmentStringsW(); if p.is_null() { return Err(error()); }
        let mut n = 0;
        while *p.add(n) != 0 {
            let start = n; while *p.add(n) != 0 { n += 1; }
            entries.push(core::slice::from_raw_parts(p.add(start), n - start).to_vec()); n += 1;
        }
        FreeEnvironmentStringsW(p);
    }
    for (key, value) in c.env {
        let k: Vec<u32> = key.encode_utf16().map(fold).collect();
        entries.retain(|s| {
            let at = s.iter().position(|&u| u == b'=' as u16).unwrap_or(s.len());
            !(at == k.len() && s[..at].iter().map(|&u| fold(u)).eq(k.iter().copied()))
        });
        if let Some(v) = value { entries.push(format!("{key}={v}").encode_utf16().collect()); }
    }
    entries.sort_by_key(|s| s.iter().map(|&u| fold(u)).collect::<Vec<u32>>());
    let mut block = Vec::new(); for s in entries { block.extend(s); block.push(0); }
    if block.is_empty() { block.push(0); } block.push(0); Ok(block)
}
fn known_dir(windows: bool) -> Option<String> {
    let mut buf = [0u16; 260];
    // SAFETY: the buffer holds 260 UTF-16 units; the result is the length without the NUL (0 or too large: failure).
    let n = unsafe { if windows { GetWindowsDirectoryW(buf.as_mut_ptr(), 260) } else { GetSystemDirectoryW(buf.as_mut_ptr(), 260) } } as usize;
    (n != 0 && n < buf.len()).then(|| crate::from_wide(&buf[..n]))
}
fn is_absolute(p: &str) -> bool {
    let b = p.as_bytes();
    p.starts_with("\\\\") || (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
}
/// A bare program name is looked up like CreateProcess does (application folder, system folders,
/// PATH) but never in the current directory, which an attacker may control. A name with a
/// separator or drive is an explicit path and stays untouched (None).
fn resolve(program: &str) -> Result<Option<Vec<u16>>, u32> {
    if program.contains('\0') { return Err(87); }
    if program.contains(['\\', '/', ':']) { return Ok(None); }
    if program.is_empty() || program.ends_with(['.', ' ']) { return Err(2); }
    let file = if program.contains('.') { String::from(program) } else { format!("{program}.exe") };
    let mut dirs: Vec<String> = Vec::new();
    if let Some(exe) = crate::current_exe() {
        if let Some((dir, _)) = exe.rsplit_once(['\\', '/']) { dirs.push(String::from(dir)); }
    }
    dirs.extend(known_dir(false));
    dirs.extend(known_dir(true));
    if let Some(path) = crate::env("PATH") {
        // empty and relative entries mean the current directory: skipped
        dirs.extend(path.split(';').map(|d| d.trim().trim_matches('"')).filter(|d| is_absolute(d)).map(String::from));
    }
    for dir in dirs {
        let candidate = format!("{}\\{file}", dir.trim_end_matches(['\\', '/']));
        if crate::file_exists_raw(&candidate) == 1 { return Ok(Some(wide0(&candidate))); }
    }
    Err(2)
}
/// A batch file runs through cmd.exe, which reads the command line by its own rules (& | < > ^
/// split or redirect it, % and ! expand, " switches its quoting), not by the CommandLineToArgvW
/// rules quote() writes (the class of CVE-2024-24576): its program and arguments must hold none
/// of those characters.  Windows drops trailing dots and spaces of a name, so "x.bat." is one.
fn batch_ok(program: &str, args: &[&str]) -> bool {
    let p = program.trim_end_matches(['.', ' ']).to_ascii_lowercase();
    !(p.ends_with(".bat") || p.ends_with(".cmd"))
        || !core::iter::once(program).chain(args.iter().copied()).any(|a| a.contains(['"', '%', '!', '^', '&', '|', '<', '>', '\r', '\n']))
}
/// The file of a program name as resolve finds it.
pub(super) fn find(name: &str) -> Option<String> {
    let w = resolve(name).ok()??;
    Some(crate::from_wide(&w[..w.len() - 1]))
}
/// A program on its own (process::launch): no pipes, no inherited handles, no console window,
/// a process group of its own; first outside this process's job (CREATE_BREAKAWAY_FROM_JOB),
/// which a job that keeps its children refuses (ERROR_ACCESS_DENIED): then inside it.
pub(super) fn launch(program: &str, args: &[&str]) -> Result<(), u32> {
    if !batch_ok(program, args) { return Err(87); }
    let application = resolve(program)?;
    let app = application.as_ref().map_or(core::ptr::null(), |a| a.as_ptr());
    let mut text = quote(program); for a in args { text.push(' '); text.push_str(&quote(a)); }
    let si = StartupInfo { cb: 104, rest: [0; 25] };
    let mut err = 5;
    // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP, with CREATE_BREAKAWAY_FROM_JOB first
    for flags in [0x0900_0200u32, 0x0800_0200] {
        let mut line: Vec<u16> = text.encode_utf16().chain(core::iter::once(0)).collect();
        if line.len() > 32767 { return Err(206); }
        let mut pi = [0isize; 3];
        // SAFETY: live NUL-terminated strings, a zeroed STARTUPINFOW, no inherited handles; the
        // handles of the new process and its thread are closed at once.
        let ok = unsafe { CreateProcessW(app, line.as_mut_ptr(), 0, 0, 0, flags, 0, core::ptr::null(), &si, &mut pi) };
        if ok != 0 { drop(Handle(pi[0])); drop(Handle(pi[1])); return Ok(()); }
        err = error();
        if err != 5 { break; }
    }
    Err(err)
}
/// Native child with captured output and a kill-on-close Windows job.
pub struct Child { process: Handle, job: Handle, input: Option<Handle>, output: Handle, error: Handle }
pub(super) fn spawn(c: &Command<'_>) -> Result<Child, u32> {
    if !batch_ok(c.program, c.args) { return Err(87); }
    let application = resolve(c.program)?;
    let mut line = quote(c.program); for a in c.args { line.push(' '); line.push_str(&quote(a)); }
    let mut line: Vec<u16> = line.encode_utf16().chain(core::iter::once(0)).collect();
    if line.len() > 32767 { return Err(206); }
    let dir = c.cwd.map(crate::to_wide); let env = environment(c)?;
    let (ir, iw) = pipe(false)?; let (or, ow) = pipe(true)?; let (er, ew) = pipe(true)?;
    let job = job()?;
    let mut attrs = attributes()?;
    let list = attrs.as_mut_ptr() as usize;
    let handles = [ir.0, ow.0, ew.0];
    let mut sx = StartupEx { info: StartupInfo { cb: 112, rest: [0; 25] }, attrs: list };
    sx.info.rest[14] = 0x100;
    for (index, h) in [(19, ir.0), (21, ow.0), (23, ew.0)] {
        sx.info.rest[index] = h as u32; sx.info.rest[index + 1] = (h as u64 >> 32) as u32;
    }
    let mut pi = [0isize; 3];
    // SAFETY: explicit inheritable endpoints and live UTF-16 strings; child starts suspended.
    let (ok, err) = unsafe {
        let attr_ok = UpdateProcThreadAttribute(list, 0, 0x20002, handles.as_ptr() as usize, 24, 0, 0);
        let ok = if attr_ok == 0 { 0 } else { CreateProcessW(application.as_ref().map_or(core::ptr::null(), |a| a.as_ptr()), line.as_mut_ptr(), 0, 0, 1,
            0x08080004 | 0x400, if env.is_empty() { 0 } else { env.as_ptr() as usize },
            dir.as_ref().map_or(core::ptr::null(), |d| d.as_ptr()), &sx.info, &mut pi) };
        let err = GetLastError(); DeleteProcThreadAttributeList(list); (ok, err)
    };
    if ok == 0 { return Err(err); }
    let process = Handle(pi[0]);
    adopt(&job, &process, Handle(pi[1]))?;
    Ok(Child { process, job, input: Some(iw), output: or, error: er })
}
/// a job that ends its processes when its last handle closes
fn job() -> Result<Handle, u32> {
    // SAFETY: anonymous job, valid zeroed extended-limit layout (144 bytes on x64).
    let job = Handle(unsafe { CreateJobObjectW(0, core::ptr::null()) });
    if job.0 == 0 { return Err(error()); }
    let mut limits = [0u64; 18]; limits[2] = 0x2000;
    // SAFETY: initialized JOBOBJECT_EXTENDED_LIMIT_INFORMATION with KILL_ON_JOB_CLOSE.
    if unsafe { SetInformationJobObject(job.0, 9, limits.as_ptr().cast(), 144) } == 0 { return Err(error()); }
    Ok(job)
}
/// an initialized PROC_THREAD_ATTRIBUTE_LIST with room for one attribute
fn attributes() -> Result<Vec<usize>, u32> {
    let mut size = 0usize;
    // SAFETY: size query, followed by an aligned allocation for one attribute.
    unsafe { InitializeProcThreadAttributeList(0, 1, 0, &mut size); }
    let mut attrs = vec![0usize; size.div_ceil(core::mem::size_of::<usize>())];
    // SAFETY: buffer is aligned and sized by the OS query.
    if unsafe { InitializeProcThreadAttributeList(attrs.as_mut_ptr() as usize, 1, 0, &mut size) } == 0 { return Err(error()); }
    Ok(attrs)
}
/// a process made suspended goes into its job, then runs
fn adopt(job: &Handle, process: &Handle, thread: Handle) -> Result<(), u32> {
    // SAFETY: child is suspended until attached to the owned job, preventing escaping children.
    unsafe {
        if AssignProcessToJobObject(job.0, process.0) == 0 {
            let err = error(); TerminateProcess(process.0, 1); return Err(err);
        }
        if ResumeThread(thread.0) == u32::MAX {
            let err = error(); TerminateJobObject(job.0, 1); return Err(err);
        }
    }
    Ok(())
}
fn read(h: &Handle, bytes: &mut [u8]) -> Result<Option<usize>, u32> {
    if bytes.is_empty() { return Ok(None); } // no room: neither data nor EOF
    let mut available = 0; let mut n = 0;
    // SAFETY: PeekNamedPipe queries available bytes; ReadFile reads at most that many.
    unsafe {
        if PeekNamedPipe(h.0, 0, 0, 0, &mut available, 0) == 0 {
            let e = error(); return if e == 109 { Ok(Some(0)) } else { Err(e) };
        }
        if available == 0 { return Ok(None); }
        if ReadFile(h.0, bytes.as_mut_ptr(), available.min(bytes.len().min(u32::MAX as usize) as u32), &mut n, core::ptr::null_mut()) == 0 { return Err(error()); }
    }
    Ok(Some(n as usize))
}
fn status_of(process: &Handle) -> Result<Option<i32>, u32> {
    // SAFETY: owned process handle and valid output pointer.
    unsafe {
        let r = WaitForSingleObject(process.0, 0);
        if r == 258 { return Ok(None); } if r == u32::MAX { return Err(error()); }
        let mut code = 0; if GetExitCodeProcess(process.0, &mut code) == 0 { Err(error()) } else { Ok(Some(code as i32)) }
    }
}
impl Child {
    /// The child's process id (as plat::process_alive takes it).
    pub fn id(&self) -> u32 {
        // SAFETY: owned process handle.
        unsafe { GetProcessId(self.process.0) }
    }
    /// Read stdout without waiting; None means no data, Some(0) means EOF.
    pub fn read_stdout(&mut self, bytes: &mut [u8]) -> Result<Option<usize>, u32> { read(&self.output, bytes) }
    /// Read stderr without waiting; None means no data, Some(0) means EOF.
    pub fn read_stderr(&mut self, bytes: &mut [u8]) -> Result<Option<usize>, u32> { read(&self.error, bytes) }
    /// Write a small chunk to stdin. Call from an IO worker, not the UI thread.
    pub fn write_stdin(&mut self, bytes: &[u8]) -> Result<Option<usize>, u32> {
        let h = self.input.as_ref().ok_or(109u32)?; let mut n = 0;
        // SAFETY: live input buffer, owned synchronous pipe, bounded write.
        if unsafe { WriteFile(h.0, bytes.as_ptr(), bytes.len().min(4096) as u32, &mut n, core::ptr::null_mut()) } == 0 { return Err(error()); }
        Ok(Some(n as usize))
    }
    /// Close stdin to request orderly helper shutdown.
    pub fn close_stdin(&mut self) { self.input = None; }
    /// Return the child exit status without blocking.
    pub fn try_wait(&mut self) -> Result<Option<i32>, u32> { status_of(&self.process) }
    /// Terminate all processes in the owned job.
    pub fn terminate(&mut self) {
        // SAFETY: this job contains only this child and descendants.
        unsafe { TerminateJobObject(self.job.0, 1); WaitForSingleObject(self.process.0, 200); }
    }
}
impl Drop for Child { fn drop(&mut self) { self.terminate(); } }

// ------------------------------------------------------------------ the pseudo console (process_pty.rs)

/// HRESULT CreatePseudoConsole(COORD, HANDLE in, HANDLE out, DWORD, HPCON*), looked up at run time (Windows 10 1809)
type Create = unsafe extern "system" fn(u32, isize, isize, u32, *mut isize) -> i32;
type Resize = unsafe extern "system" fn(isize, u32) -> i32;
type Close = unsafe extern "system" fn(isize);

/// a console: closed once, by whoever comes first
struct Console { h: crate::sync::Mutex<isize>, resize: Resize, close: Close }
impl Console {
    fn close(&self) {
        // (taken out first: closing waits for the reader of the output, resize must not wait for that)
        let h = core::mem::take(&mut *self.h.lock());
        if h != 0 {
            // SAFETY: the handle was taken out above, nobody else uses it.
            unsafe { (self.close)(h); }
        }
    }
}
/// the console's side of a program (process_pty.rs)
pub(super) struct Tty { console: Arc<Console>, input: Handle, waiter: Option<crate::Thread>, process: Handle, job: Handle }
/// its output, read on a thread of its own
pub(super) struct Reader { output: Handle }

/// COORD { X, Y } as the register it is passed in
fn coord(cols: u16, rows: u16) -> u32 { cols as u32 | (rows as u32) << 16 }

// this process ignores Ctrl+C: bit 0 of ConsoleFlags in its RTL_USER_PROCESS_PARAMETERS (+0x18), which the PEB names
// (+0x20); no function of Windows tells it.  Not readable: false, then the flag stays off after spawn_tty
fn ignores_ctrl_c() -> bool {
    crate::peb().is_some_and(|p| {
        // SAFETY: both structures exist as long as the process, with this layout on x64 and ARM64.
        unsafe {
            let params = core::ptr::read((p + 0x20) as *const u64);
            params != 0 && core::ptr::read_volatile((params + 0x18) as *const u32) & 1 != 0
        }
    })
}

pub(super) fn spawn_tty(c: &Command<'_>, cols: u16, rows: u16) -> Result<(Tty, Reader), u32> {
    if !batch_ok(c.program, c.args) { return Err(87); }
    let [create, resize, close] = [&b"CreatePseudoConsole\0"[..], b"ResizePseudoConsole\0", b"ClosePseudoConsole\0"].map(|n| proc_of(b"kernel32.dll\0", n));
    if create == 0 || resize == 0 || close == 0 { return Err(50); }
    // SAFETY: the three functions have the signatures the documentation gives them.
    let (create, resize, close): (Create, Resize, Close) = unsafe { (core::mem::transmute::<usize, Create>(create), core::mem::transmute::<usize, Resize>(resize), core::mem::transmute::<usize, Close>(close)) };
    let application = resolve(c.program)?;
    // (words of plain characters without quotes: cmd.exe reads its own line and does not know "/c")
    let plain = |a: &str| !a.is_empty() && a.bytes().all(|b| b.is_ascii_alphanumeric() || b"/\\:._-".contains(&b));
    let mut line = quote(c.program);
    for a in c.args { line.push(' '); if plain(a) { line.push_str(a); } else { line.push_str(&quote(a)); } }
    let mut line: Vec<u16> = line.encode_utf16().chain(core::iter::once(0)).collect();
    if line.len() > 32767 { return Err(206); }
    let dir = c.cwd.map(crate::to_wide); let env = environment(c)?;
    let (ir, iw) = pipe(false)?; let (or, ow) = pipe(true)?;
    let mut h = 0isize;
    // SAFETY: the console takes its own copies of the two pipe ends; h receives its handle.
    let hr = unsafe { create(coord(cols, rows), ir.0, ow.0, 0, &mut h) };
    if hr < 0 { return Err(hr as u32 & 0xFFFF); }
    drop(ir); drop(ow);
    let console = Arc::new(Console { h: crate::sync::Mutex::new(h), resize, close });
    // (an error below: Bye closes the console, for which the output's reading end goes first)
    struct Bye(Option<Handle>, Option<Arc<Console>>);
    impl Drop for Bye { fn drop(&mut self) { self.0 = None; if let Some(c) = &self.1 { c.close(); } } }
    let mut bye = Bye(Some(or), Some(console.clone()));
    let job = job()?;
    let mut attrs = attributes()?;
    let list = attrs.as_mut_ptr() as usize;
    let mut sx = StartupEx { info: StartupInfo { cb: 112, rest: [0; 25] }, attrs: list };
    // this process's standard handles (it was started from a console, its output redirected) must not
    // become the program's: STARTF_USESTDHANDLES with none given, then it takes the console's
    // SAFETY: GetStdHandle(STD_INPUT_HANDLE ..= STD_ERROR_HANDLE) reads three values.
    if (10u32..13).any(|n| !matches!(unsafe { GetStdHandle(n.wrapping_neg()) }, 0 | -1)) { sx.info.rest[14] = 0x100; }
    let mut pi = [0isize; 3];
    // SAFETY: PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE takes the handle itself; live UTF-16 strings, no inherited handles; the
    // child starts suspended (CREATE_SUSPENDED | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT).
    // A process started with Ctrl+C ignored (by a script, in a process group of its own) passes that on, and nothing in the
    // terminal could be interrupted: the flag is off while the program starts, and back afterwards.
    static FLAG: crate::sync::Mutex<()> = crate::sync::Mutex::new(()); // (it is the whole process's: one start at a time)
    let flag = FLAG.lock();
    let (ok, err) = unsafe {
        let ignores = ignores_ctrl_c();
        SetConsoleCtrlHandler(0, 0);
        let attr_ok = UpdateProcThreadAttribute(list, 0, 0x20016, h as usize, 8, 0, 0);
        let ok = if attr_ok == 0 { 0 } else { CreateProcessW(application.as_ref().map_or(core::ptr::null(), |a| a.as_ptr()), line.as_mut_ptr(), 0, 0, 0,
            0x0008_0404, if env.is_empty() { 0 } else { env.as_ptr() as usize },
            dir.as_ref().map_or(core::ptr::null(), |d| d.as_ptr()), &sx.info, &mut pi) };
        let err = GetLastError(); DeleteProcThreadAttributeList(list);
        if ignores { SetConsoleCtrlHandler(0, 1); }
        (ok, err)
    };
    drop(flag);
    if ok == 0 { return Err(err); }
    let process = Handle(pi[0]);
    adopt(&job, &process, Handle(pi[1]))?;
    // the console outlives its program: when that ends the console is closed, which writes the
    // rest of the output and ends the pipe (the reader's 0)
    let (con, p) = (console.clone(), process.0);
    let wait = alloc::boxed::Box::new(move || {
        // SAFETY: the process handle stays open until this thread was joined (Tty's Drop).
        unsafe { WaitForSingleObject(p, 0xFFFF_FFFF); }
        con.close();
    });
    let waiter = crate::thread_spawn(65536, wait).ok_or(8u32)?;
    bye.1 = None;
    let output = bye.0.take().ok_or(6u32)?;
    let nowait = 1u32; // PIPE_NOWAIT: a program that does not read must not hold the window
    // SAFETY: the writing end of our own pipe.
    unsafe { SetNamedPipeHandleState(iw.0, &nowait, core::ptr::null(), core::ptr::null()); }
    Ok((Tty { console, input: iw, waiter: Some(waiter), process, job }, Reader { output }))
}
impl Reader {
    /// wait for output -> its bytes; 0: the console was closed (its program ended)
    pub(super) fn read(&mut self, bytes: &mut [u8]) -> usize {
        let mut n = 0;
        loop {
            // SAFETY: owned synchronous pipe, live buffer.
            if unsafe { ReadFile(self.output.0, bytes.as_mut_ptr(), bytes.len().min(1 << 20) as u32, &mut n, core::ptr::null_mut()) } == 0 { return 0; }
            if n > 0 { return n as usize; }
        }
    }
}
impl Tty {
    pub(super) fn write(&mut self, bytes: &[u8]) -> Result<usize, u32> {
        let mut n = 0;
        // SAFETY: live input buffer, owned pipe that does not wait.
        if unsafe { WriteFile(self.input.0, bytes.as_ptr(), bytes.len().min(4096) as u32, &mut n, core::ptr::null_mut()) } == 0 { return Err(error()); }
        Ok(n as usize)
    }
    pub(super) fn resize(&mut self, cols: u16, rows: u16) -> Result<(), u32> {
        let g = self.console.h.lock();
        if *g == 0 { return Err(6); }
        // SAFETY: the lock keeps the console open during the call.
        let hr = unsafe { (self.console.resize)(*g, coord(cols, rows)) };
        if hr < 0 { Err(hr as u32 & 0xFFFF) } else { Ok(()) }
    }
    pub(super) fn id(&self) -> u32 {
        // SAFETY: owned process handle.
        unsafe { GetProcessId(self.process.0) }
    }
    pub(super) fn try_wait(&mut self) -> Result<Option<i32>, u32> { status_of(&self.process) }
    pub(super) fn foreground(&self) -> Option<u32> {
        // JOBOBJECT_BASIC_PROCESS_ID_LIST: two counts, then the ids (pointer size); the newest one last
        let mut list = [0usize; 65];
        // SAFETY: JobObjectBasicProcessIdList (3) into a buffer of its size; more processes than fit: the first ones.
        unsafe { QueryInformationJobObject(self.job.0, 3, list.as_mut_ptr().cast(), core::mem::size_of_val(&list) as u32, 0); }
        let n = (list[0] >> 32).min(64);
        let own = self.id();
        list[1..=n].iter().rev().map(|&p| p as u32).find(|&p| p != own && p != 0)
    }
    /// every process of the terminal ends
    pub(super) fn hangup(&mut self) {
        // SAFETY: this job contains only this program and its descendants.
        unsafe { TerminateJobObject(self.job.0, 1); }
    }
}
impl Drop for Tty { fn drop(&mut self) {
    self.hangup();
    if let Some(t) = self.waiter.take() { t.join(); } // (its process ended: it closes the console)
} }

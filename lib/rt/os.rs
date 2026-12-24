// os -- the OS calls the runtime itself needs: pages, console output, exit; plus the
// symbols a no_std binary must define (MSVC float marker, stack probe, the unwinding
// personality routines the precompiled `core` names -- with panic=abort none of them runs).
// Everything else of the platform is in the `plat` crate.

pub use imp::*;

#[cfg(windows)]
mod imp {
    #[link(name = "kernel32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GetStdHandle(n: u32) -> isize;
        fn WriteFile(h: isize, buf: *const u8, n: u32, done: *mut u32, ov: usize) -> i32;
        fn ExitProcess(code: u32) -> !;
        fn VirtualAlloc(addr: usize, size: usize, typ: u32, prot: u32) -> *mut u8;
        fn VirtualFree(addr: *mut u8, size: usize, typ: u32) -> i32;
        fn SwitchToThread() -> i32;
        fn GetLastError() -> u32;
        fn GetTickCount64() -> u64;
        fn Sleep(ms: u32);
    }

    /// give the rest of the time slice to another ready thread
    pub fn yield_now() {
        // SAFETY: no arguments.
        unsafe { SwitchToThread() };
    }

    pub fn exit(code: i32) -> ! {
        // SAFETY: ends the process.
        unsafe { ExitProcess(code as u32) }
    }

    fn write_handle(n: u32, b: &[u8]) {
        let mut off = 0;
        while off < b.len() {
            let chunk = (b.len() - off).min(1 << 30);
            let mut done = 0u32;
            // SAFETY: b[off..] is a valid buffer; a missing console handle makes WriteFile fail harmlessly.
            let ok = unsafe { WriteFile(GetStdHandle(n), b.as_ptr().add(off), chunk as u32, &mut done, 0) };
            if ok == 0 || done == 0 {
                break;
            }
            off += done as usize;
        }
    }

    pub fn write_stdout(b: &[u8]) {
        write_handle(-11i32 as u32, b)
    }

    pub fn write_stderr(b: &[u8]) {
        write_handle(-12i32 as u32, b)
    }

    /// stderr for crash paths (Windows: write_stderr; a pipe without room in PIPE_NOWAIT mode
    /// writes nothing, which ends the write)
    pub fn write_stderr_crash(b: &[u8]) {
        write_stderr(b)
    }

    /// zeroed pages, or null
    ///
    /// # Safety
    /// Free them with pages_free.
    pub unsafe fn pages_alloc(n: usize) -> *mut u8 {
        // MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE
        let p = unsafe { VirtualAlloc(0, n, 0x3000, 4) };
        if p.is_null() { pages_alloc_again(n) } else { p }
    }

    /// Refused: Windows gives out memory up to a limit (the memory and the page file) and raises it by growing the page
    /// file, which takes a moment in which every request fails.  Asked again for up to a second there usually is room.
    /// Not for what no growing helps, and not for five seconds after waiting was in vain.
    #[cold]
    #[inline(never)]
    fn pages_alloc_again(n: usize) -> *mut u8 {
        use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
        const ERROR_COMMITMENT_LIMIT: u32 = 1455;
        const TRIES: u32 = 20;
        const PAUSE_MS: u32 = 50;
        static IN_VAIN: AtomicU64 = AtomicU64::new(0);
        // SAFETY: the last error and the clock of this thread, no arguments.
        let (error, now) = unsafe { (GetLastError(), GetTickCount64()) };
        let before = IN_VAIN.load(Relaxed);
        if error != ERROR_COMMITMENT_LIMIT || n > 1 << 30 || (before != 0 && now < before + 5000) {
            return core::ptr::null_mut();
        }
        for _ in 0..TRIES {
            // SAFETY: fresh pages (MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE), nothing is there yet.
            let p = unsafe {
                Sleep(PAUSE_MS);
                VirtualAlloc(0, n, 0x3000, 4)
            };
            if !p.is_null() {
                return p;
            }
        }
        // SAFETY: as above.
        IN_VAIN.store(unsafe { GetTickCount64() }, Relaxed);
        core::ptr::null_mut()
    }

    /// # Safety
    /// p must come from pages_alloc.
    pub unsafe fn pages_free(p: *mut u8, _n: usize) {
        unsafe { VirtualFree(p, 0, 0x8000) };
    }

    // what the C runtime defines, for a program without it (with std the C runtime is there)
    #[cfg(not(feature = "std"))]
    #[unsafe(no_mangle)]
    pub static _fltused: i32 = 0;

    #[cfg(not(feature = "std"))]
    #[unsafe(no_mangle)]
    pub extern "C" fn __CxxFrameHandler3() -> ! {
        exit(4)
    }

    // stack probe: frames over 4 KB touch every page from the top down (ARM64: at the end of the file)
    #[cfg(all(not(feature = "std"), target_arch = "x86_64"))]
    core::arch::global_asm!(
        ".globl __chkstk",
        "__chkstk:",
        "    push rcx",
        "    push rax",
        "    cmp rax, 4096",
        "    lea rcx, [rsp + 24]",
        "    jb 2f",
        "1:",
        "    sub rcx, 4096",
        "    test [rcx], rcx",
        "    sub rax, 4096",
        "    cmp rax, 4096",
        "    ja 1b",
        "2:",
        "    sub rcx, rax",
        "    test [rcx], rcx",
        "    pop rax",
        "    pop rcx",
        "    ret",
    );
}

#[cfg(target_os = "linux")]
mod imp {
    use core::arch::asm;

    pub use crate::kernel::*;

    /// # Safety
    /// Raw system call: the arguments must be valid for the call.
    #[cfg(target_arch = "x86_64")]
    #[inline]
    pub unsafe fn syscall6(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> isize {
        let r: isize;
        unsafe {
            asm!("syscall", inlateout("rax") n as isize => r, in("rdi") a, in("rsi") b, in("rdx") c,
                 in("r10") d, in("r8") e, in("r9") f, lateout("rcx") _, lateout("r11") _, options(nostack));
        }
        r
    }

    /// # Safety
    /// Raw system call: the arguments must be valid for the call.  ARM64: the number in x8, the
    /// result in x0; the kernel keeps every other register.
    #[cfg(target_arch = "aarch64")]
    #[inline]
    pub unsafe fn syscall6(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> isize {
        let r: isize;
        unsafe {
            asm!("svc 0", in("x8") n, inlateout("x0") a as isize => r, in("x1") b, in("x2") c,
                 in("x3") d, in("x4") e, in("x5") f, options(nostack));
        }
        r
    }

    /// # Safety
    /// See syscall6.
    #[inline]
    pub unsafe fn syscall3(n: usize, a: usize, b: usize, c: usize) -> isize {
        unsafe { syscall6(n, a, b, c, 0, 0, 0) }
    }

    /// poll with the timeout in milliseconds (negative: none), by ppoll: ARM64 has no poll
    ///
    /// # Safety
    /// fds must point to n struct pollfd.
    #[inline]
    pub unsafe fn poll(fds: usize, n: usize, ms: i32) -> isize {
        // ppoll writes the time left back
        let mut ts = [(ms / 1000) as i64, (ms % 1000) as i64 * 1_000_000];
        let timeout = if ms < 0 { 0 } else { ts.as_mut_ptr() as usize };
        // SAFETY: fds as the caller promises, ts lives during the call; no signal mask.
        unsafe { syscall6(SYS_PPOLL, fds, n, timeout, 0, 8, 0) }
    }

    /// clone with its arguments in the kernel's order
    ///
    /// # Safety
    /// See syscall6; with a new stack or CLONE_VM the child must not return from here (a thread's
    /// start is assembly: linux_thread.rs).
    #[inline]
    pub unsafe fn clone(flags: usize, stack: usize, parent_tid: usize, child_tid: usize, tls: usize) -> isize {
        let [a, b, c] = clone_args(parent_tid, child_tid, tls);
        unsafe { syscall6(SYS_CLONE, flags, stack, a, b, c, 0) }
    }

    /// fork, by clone with only the child's exit signal (SIGCHLD): ARM64 has no fork
    ///
    /// # Safety
    /// As fork: in the child of a process with threads only what is safe there.
    #[inline]
    pub unsafe fn fork() -> isize {
        unsafe { clone(17, 0, 0, 0, 0) }
    }

    /// dup2, by dup3: ARM64 has no dup2.  dup3 refuses old == new, dup2 only looks whether old
    /// is open then
    ///
    /// # Safety
    /// new is closed first if it is open: it must not be in use elsewhere.
    #[inline]
    pub unsafe fn dup2(old: usize, new: usize) -> isize {
        if old == new {
            // SAFETY: fcntl(F_GETFD) changes nothing.
            let r = unsafe { syscall3(SYS_FCNTL, old, 1, 0) };
            return if r < 0 { r } else { old as isize };
        }
        unsafe { syscall3(SYS_DUP3, old, new, 0) }
    }

    /// rename, replacing new, by renameat2 (renameat before Linux 3.15): ARM64 has no rename
    ///
    /// # Safety
    /// old and new must be NUL-terminated paths.
    #[inline]
    pub unsafe fn rename(old: usize, new: usize) -> isize {
        let r = unsafe { syscall6(SYS_RENAMEAT2, AT_FDCWD, old, AT_FDCWD, new, 0, 0) };
        if r != -38 {
            return r; // not ENOSYS
        }
        unsafe { syscall6(SYS_RENAMEAT, AT_FDCWD, old, AT_FDCWD, new, 0, 0) }
    }

    pub fn exit(code: i32) -> ! {
        // SAFETY: ends the process.
        unsafe { syscall3(SYS_EXIT_GROUP, code as usize, 0, 0) };
        #[allow(clippy::empty_loop)] // not reached: exit_group does not return
        loop {}
    }

    /// give the rest of the time slice to another ready thread
    pub fn yield_now() {
        // SAFETY: no arguments.
        unsafe { syscall3(SYS_SCHED_YIELD, 0, 0, 0) };
    }

    pub fn write_fd(fd: usize, b: &[u8]) {
        let mut off = 0;
        while off < b.len() {
            // SAFETY: b is a valid buffer.
            let r = unsafe { syscall3(SYS_WRITE, fd, b.as_ptr() as usize + off, b.len() - off) };
            if r == -4 {
                continue; // EINTR
            }
            if r == -11 {
                // EAGAIN on a non-blocking descriptor (a pipe the reader does not empty): wait
                // until it takes more instead of spinning on sched_yield
                let mut pfd = [fd as i32, 4]; // struct pollfd: fd, events POLLOUT, revents 0
                // SAFETY: one pollfd record, no timeout.
                unsafe { poll(pfd.as_mut_ptr() as usize, 1, -1) };
                continue;
            }
            if r <= 0 {
                break;
            }
            off += r as usize;
        }
    }

    /// write_fd for crash paths: a non-blocking descriptor that takes nothing for wait_ms is
    /// given up (false) instead of waited for without end; true: all written or the descriptor
    /// failed
    pub fn write_fd_within(fd: usize, b: &[u8], wait_ms: i32) -> bool {
        let mut off = 0;
        while off < b.len() {
            // SAFETY: b is a valid buffer.
            let r = unsafe { syscall3(SYS_WRITE, fd, b.as_ptr() as usize + off, b.len() - off) };
            if r == -4 {
                continue; // EINTR
            }
            if r == -11 {
                // EAGAIN: wait at most wait_ms for room (a closed reader wakes the poll, then
                // the write fails)
                let mut pfd = [fd as i32, 4]; // struct pollfd: fd, events POLLOUT, revents 0
                // SAFETY: one pollfd record.
                let p = unsafe { poll(pfd.as_mut_ptr() as usize, 1, wait_ms) };
                if p == 0 || (p < 0 && p != -4) {
                    return false;
                }
                continue;
            }
            if r <= 0 {
                break;
            }
            off += r as usize;
        }
        true
    }

    pub fn write_stdout(b: &[u8]) {
        write_fd(1, b)
    }

    pub fn write_stderr(b: &[u8]) {
        write_fd(2, b)
    }

    /// the crash paths' stderr gave up (it took nothing for ERR_WAIT_MS)
    static ERR_GONE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    const ERR_WAIT_MS: i32 = 500;

    /// stderr for crash paths, which neither allocate nor wait without end: a non-blocking
    /// stderr that takes nothing for half a second is given up for the rest of the crash.  (A
    /// blocking one whose reader stopped reading still blocks, as for any program.)
    pub fn write_stderr_crash(b: &[u8]) {
        use core::sync::atomic::Ordering::Relaxed;
        if !ERR_GONE.load(Relaxed) && !write_fd_within(2, b, ERR_WAIT_MS) {
            ERR_GONE.store(true, Relaxed);
        }
    }

    /// zeroed pages, or null
    ///
    /// # Safety
    /// Free them with pages_free.
    pub unsafe fn pages_alloc(n: usize) -> *mut u8 {
        // PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS
        let r = unsafe { syscall6(SYS_MMAP, 0, n, 3, 0x22, usize::MAX, 0) };
        if r < 0 {
            return core::ptr::null_mut();
        }
        if n >= 4 << 20 {
            // MADV_HUGEPAGE for large runs (images, planes): ~10x fewer page faults; JPEG / PNG
            // loads 15-25 % faster in WSL (perf-load).  A no-op where THP is off; result ignored.
            // SAFETY: r, n is the mapping just created.
            unsafe { syscall3(SYS_MADVISE, r as usize, n, 14) };
        }
        r as *mut u8
    }

    /// # Safety
    /// p, n must come from pages_alloc.
    pub unsafe fn pages_free(p: *mut u8, n: usize) {
        unsafe { syscall3(SYS_MUNMAP, p as usize, n, 0) };
    }

    // std defines these (and links libgcc_s)
    #[cfg(not(feature = "std"))]
    #[unsafe(no_mangle)]
    pub extern "C" fn rust_eh_personality() {}

    #[cfg(not(feature = "std"))]
    #[unsafe(no_mangle)]
    pub extern "C" fn _Unwind_Resume() -> ! {
        exit(4)
    }

    // ---- a static ARM64 program (docs/ARM64.md): what the C runtime would do at the start.
    // compiler-builtins brings compiler-rt's outline atomics for this target, whose constructor in
    // .init_array asks getauxval(AT_HWCAP) whether the CPU has LSE (the atomics of ARMv8.1) and only
    // then uses them, LL/SC otherwise; their object needs getauxval to link at all.  rt answers it from
    // the auxiliary vector, process_start runs the constructors.  With glibc (or std) libc does both.
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    static AUXV: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

    // ARM7 (docs/ARM64.md): jfgui_ARM_LLSC=1 in the environment hides LSE from the outline atomics
    // (getauxval(AT_HWCAP) without HWCAP_ATOMICS), so on a CPU with LSE the same program takes the LL/SC
    // loops of ARMv8.0 (slower under contention, never wrong): both ways checked on one device
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    static NO_LSE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    const LLSC_VAR: &[u8] = b"jfgui_ARM_LLSC=1\0";
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    const HWCAP_ATOMICS: usize = 1 << 8;

    /// (rt::outline_lse) whether the outline atomics of compiler-builtins take LSE (true) or the LL/SC
    /// loops (false): the flag their constructor set from AT_HWCAP
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    #[doc(hidden)]
    pub fn lse_atomics_flag() -> bool {
        unsafe extern "C" {
            static __aarch64_have_lse_atomics: u8; // compiler-rt's flag (hidden: inside this program)
        }
        // SAFETY: a byte the constructor wrote before main; read only.
        unsafe { core::ptr::read_volatile(&raw const __aarch64_have_lse_atomics) != 0 }
    }

    /// The start of a static ARM64 program, before anything else (plat's _start): sp is the stack
    /// the kernel started the process with (argc, argv, 0, envp, 0, then the auxiliary vector),
    /// which answers getauxval from now on; then the constructors of .init_array run.
    ///
    /// # Safety
    /// Once, on the only thread, with the kernel's initial stack pointer.
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    #[doc(hidden)]
    pub unsafe fn process_start(sp: *const usize) {
        unsafe extern "C" {
            static __init_array_start: usize; // the linker's bounds of .init_array
            static __init_array_end: usize;
        }
        // SAFETY: the layout the kernel built (the caller's promise); the linker sorted the
        // constructors' addresses between the two symbols (0 and -1 are no function).
        unsafe {
            let mut p = sp.add(*sp + 2); // envp
            while *p != 0 {
                let v = *p as *const u8;
                if (0..LLSC_VAR.len()).all(|i| *v.add(i) == LLSC_VAR[i]) {
                    NO_LSE.store(true, core::sync::atomic::Ordering::Relaxed);
                }
                p = p.add(1);
            }
            // (one thread so far; the threads started later see both through their clone)
            AUXV.store(p.add(1) as usize, core::sync::atomic::Ordering::Relaxed);
            let mut f = &raw const __init_array_start;
            while f < &raw const __init_array_end {
                if *f != 0 && *f != usize::MAX {
                    core::mem::transmute::<usize, extern "C" fn()>(*f)();
                }
                f = f.add(1);
            }
        }
    }

    /// getauxval(type) for compiler-builtins' C code: the value of that entry of the auxiliary
    /// vector, 0 when it has none (or before process_start)
    #[cfg(all(target_arch = "aarch64", not(jfgui_glibc), not(feature = "std")))]
    #[unsafe(no_mangle)]
    pub extern "C" fn getauxval(typ: usize) -> usize {
        let mut p = AUXV.load(core::sync::atomic::Ordering::Relaxed) as *const usize;
        if p.is_null() {
            return 0;
        }
        // SAFETY: the vector process_start found: pairs of type and value, ended by AT_NULL (0).
        unsafe {
            while *p != 0 {
                if *p == typ && typ == AT_HWCAP && NO_LSE.load(core::sync::atomic::Ordering::Relaxed) {
                    return *p.add(1) & !HWCAP_ATOMICS;
                }
                if *p == typ {
                    return *p.add(1);
                }
                p = p.add(2);
            }
        }
        0
    }

    // ---- ARM64: the page size (docs/ARM64.md, decision 7).  ARM64 kernels run with 4 KB, 16 KB (Asahi
    // Linux) or 64 KB pages; x86-64 has 4 KB only, its code keeps the constant.
    #[cfg(target_arch = "aarch64")]
    pub const AT_HWCAP: usize = 16;
    #[cfg(target_arch = "aarch64")]
    pub const AT_PAGESZ: usize = 6;
    #[cfg(target_arch = "aarch64")]
    static PAGE_SIZE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

    /// an entry of the auxiliary vector (AT_HWCAP, AT_PAGESZ), 0 when it has none: a static program
    /// reads the vector process_start found, one against glibc (or with std) asks glibc
    #[cfg(target_arch = "aarch64")]
    pub fn auxv(typ: usize) -> usize {
        #[cfg(not(any(jfgui_glibc, feature = "std")))]
        return getauxval(typ);
        #[cfg(any(jfgui_glibc, feature = "std"))]
        {
            unsafe extern "C" {
                fn getauxval(typ: usize) -> usize;
            }
            // SAFETY: glibc's getauxval (since 2.16) has no preconditions.
            unsafe { getauxval(typ) }
        }
    }

    /// the kernel's page size (AT_PAGESZ, cached): a power of two from 4096 on, 4096 when the vector
    /// has none
    #[cfg(target_arch = "aarch64")]
    pub fn page_size() -> usize {
        use core::sync::atomic::Ordering::Relaxed;
        let p = PAGE_SIZE.load(Relaxed);
        if p != 0 {
            return p;
        }
        let v = auxv(AT_PAGESZ);
        let v = if v.is_power_of_two() && v >= 4096 { v } else { 4096 };
        PAGE_SIZE.store(v, Relaxed);
        v
    }
}

// Windows on ARM64 (docs/ARM64.md, ARM5): the stack probe gets the frame size in x15 in units of 16
// bytes and touches every page from sp down; the caller moves sp itself.  Only x16, x17 and the flags
// may change (what the compiler assumes of a call to __chkstk); x18 is the TEB and stays untouched.
// The same steps as compiler-rt and modules/modrt/mem.rs.
#[cfg(all(windows, target_arch = "aarch64", not(feature = "std")))]
core::arch::global_asm!(
    ".globl __chkstk",
    ".p2align 2",
    "__chkstk:",
    "    lsl x16, x15, #4",
    "    mov x17, sp",
    "1:",
    "    sub x17, x17, #4096",
    "    subs x16, x16, #4096",
    "    ldr xzr, [x17]",
    "    b.gt 1b",
    "    ret",
);

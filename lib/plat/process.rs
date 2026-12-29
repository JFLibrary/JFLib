// Native child processes for tools and application helpers; no assembly counterpart.
// run_elevated / elevated: a program with administrator or root rights (a service install).
// launch: a program on its own that outlives this one (the inspector's editor); find: the file
// a program name stands for.  Android has none of it (process_android.rs): every start answers
// ENOTSUP (95), so apps build for every target without a cfg of their own.
// spawn_pty: a program in a terminal of its own (process_pty.rs, with the native part next to
// spawn's).
use alloc::string::String;
#[cfg(windows)]
#[path = "process_win.rs"]
mod native;
#[cfg(target_os = "linux")]
#[path = "process_linux.rs"]
mod native;
#[cfg(target_vendor = "apple")]
#[path = "process_apple.rs"]
mod native;
// Android: no child processes (every start ENOTSUP, docs/ANDROID.md decision 8)
#[cfg(target_os = "android")]
#[path = "process_android.rs"]
mod native;
pub use native::Child;
#[path = "process_pty.rs"]
mod pty;
pub use pty::Pty;
#[cfg(target_os = "android")]
pub use native::ENOTSUP;

/// Shell-free child invocation. Environment entries override inherited values.
pub struct Command<'a> {
    /// Executable path, or a program found in PATH.
    pub program: &'a str,
    /// Arguments excluding argv[0]; empty arguments are preserved.
    pub args: &'a [&'a str],
    /// Child working directory, or None to inherit.
    pub cwd: Option<&'a str>,
    /// Environment overrides; None removes a variable.
    pub env: &'a [(&'a str, Option<&'a str>)],
}
/// Run a program with administrator / root rights and wait for it -> its exit code.  Windows:
/// the UAC prompt (ShellExecuteEx "runas", hidden window, no pipes); Linux: directly when this
/// process is root, otherwise through pkexec (the desktop's password prompt).  Err when the
/// user refused or no way exists (the text says what to do).
pub fn run_elevated(program: &str, args: &[&str]) -> Result<i32, String> {
    if program.is_empty() || program.contains('\0') || args.iter().any(|a| a.contains('\0')) {
        return Err(String::from("ungültiger Aufruf"));
    }
    if !crate::policy::process_allowed(program) {
        return Err(String::from("vom Berechtigungs-Manifest (PERMISSIONS) nicht erlaubt"));
    }
    native::run_elevated(program, args)
}

/// Whether this process runs with administrator (Windows) / root (Linux) rights.
pub fn elevated() -> bool {
    native::elevated()
}

/// Replace this process by a program, keeping its PID, its terminal and its standard handles
/// (Linux: execve; argv[0] = program, a name without '/' is looked up in PATH, the environment
/// of this process with the overrides of env as in Command, SIGPIPE back to its default).
/// Returns only on failure: the error number (refused by the manifest: EACCES).  Windows has
/// no such call: 50 (ERROR_NOT_SUPPORTED).  The AppImage runtime (apps/appimagert) starts the
/// AppRun of the image with it.
pub fn exec(program: &str, args: &[&str], env: &[(&str, Option<&str>)]) -> u32 {
    if program.is_empty() || program.contains('\0') || args.iter().any(|a| a.contains('\0'))
        || env.iter().any(|(k, v)| k.is_empty() || k.contains(['=', '\0']) || v.is_some_and(|s| s.contains('\0')))
    { return 22; }
    if !crate::policy::process_allowed(program) {
        return if cfg!(windows) { 5 } else { 13 };
    }
    native::exec(program, args, env)
}

/// Start a program on its own and do not wait for it: no pipes, none of this process's handles
/// (Linux: its standard handles on /dev/null), and it is not ended with this process
/// (Windows: no console window, outside this process's job when the job lets it go; Linux:
/// adopted by init in a session of its own) -- an editor, a viewer.  The manifest's `process`
/// rules apply as for Command::spawn (refused: 5 on Windows, 13 = EACCES on Linux); a program
/// that cannot be started gives its error number (2: not found).
pub fn launch(program: &str, args: &[&str]) -> Result<(), u32> {
    if program.is_empty() || program.contains('\0') || args.iter().any(|a| a.contains('\0')) {
        return Err(22);
    }
    if !crate::policy::process_allowed(program) {
        return Err(if cfg!(windows) { 5 } else { 13 });
    }
    native::launch(program, args)
}

/// launch without the manifest's check: the library starting this program itself again
/// (spawn_self / restart_self on Apple); the caller passes clean arguments
#[cfg(target_vendor = "apple")]
pub(crate) fn launch_own(program: &str, args: &[&str]) -> Result<(), u32> {
    native::launch(program, args)
}

/// The file a program name stands for, as Command::spawn and launch look it up (Windows: the
/// program's folder, the system folders, then PATH, never the current folder; ".exe" added to a
/// name without one; Linux: the first executable file in PATH).  None for a path or no such
/// program.
pub fn find(name: &str) -> Option<String> {
    if name.is_empty() || name.contains(['/', '\\', '\0']) {
        return None;
    }
    native::find(name)
}

impl Command<'_> {
    /// Start a hidden process with pipes. Dropping its handle terminates its tree.  Windows: a
    /// `.bat` or `.cmd` file runs through cmd.exe, which reads its command line by other rules;
    /// a program or argument with `"`, `%`, `!`, `^`, `&`, `|`, `<`, `>` or a line break is
    /// refused for it (87), as for process::launch
    pub fn spawn(&self) -> Result<Child, u32> {
        self.check()?;
        native::spawn(self)
    }

    /// Start the program in a terminal of its own with a screen of cols x rows characters (Linux
    /// and macOS a pseudo terminal, Windows a pseudo console): a shell, or any program that draws
    /// its screen and reads keys.  On Linux and macOS TERM is `xterm-256color` and COLORTERM
    /// `truecolor` unless env says otherwise; Windows sets neither.  The manifest's `process` rules
    /// apply as for spawn.  Windows before 10 1809 has no pseudo console: 50 (ERROR_NOT_SUPPORTED);
    /// a `.bat` or `.cmd` file is refused there (start `cmd.exe /c`); macOS reports a program that cannot be started in the terminal (exit code 126
    /// or 127); Android has no processes (ENOTSUP).
    pub fn spawn_pty(&self, cols: u16, rows: u16) -> Result<Pty, u32> {
        self.check()?;
        pty::start(self, cols, rows)
    }

    // the words are clean and the manifest allows the program
    fn check(&self) -> Result<(), u32> {
        if self.program.is_empty() || self.program.contains('\0')
            || self.args.iter().any(|a| a.contains('\0'))
            || self.cwd.is_some_and(|p| p.contains('\0'))
            || self.env.iter().any(|(k, v)| k.is_empty() || k.contains(['=', '\0']) || v.is_some_and(|s| s.contains('\0')))
        { return Err(22); }
        // a relative path with a working folder names a file below cwd on Linux and Apple (the
        // child changes into cwd, then starts it), so that file is checked; Windows takes a
        // relative program from this process's folder
        let target = match self.cwd {
            Some(d) if !cfg!(windows) && self.program.contains('/') && !self.program.starts_with('/') => alloc::format!("{d}/{}", self.program),
            _ => String::from(self.program),
        };
        if !crate::policy::process_allowed(&target) {
            return Err(if cfg!(windows) { 5 } else { 13 }); // access denied / EACCES
        }
        Ok(())
    }

    /// spawn without the manifest's check: the library's own helpers (assoc.rs: the
    /// desktop's cache tools); the caller passes clean arguments
    #[allow(dead_code)]
    pub(crate) fn spawn_own(&self) -> Result<Child, u32> {
        native::spawn(self)
    }
}

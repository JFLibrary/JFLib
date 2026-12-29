// Platform service availability, shared by app commands, agent schemas and browser hosts.

/// Read files through the platform's file namespace.
pub const CAP_FILE_READ: u64 = 1 << 0;
/// Write files through the platform's file namespace.
pub const CAP_FILE_WRITE: u64 = 1 << 1;
/// Confirm durable storage, rather than a temporary in-memory write.
pub const CAP_PERSISTENT_STORAGE: u64 = 1 << 2;
/// Exchange plain UTF-8 clipboard text.
pub const CAP_CLIPBOARD_TEXT: u64 = 1 << 3;
/// Exchange native/RTF/HTML rich clipboard representations.
/// Browser hosts provide an instance-local clipboard, without OS rich-format access.
pub const CAP_CLIPBOARD_RICH: u64 = 1 << 4;
/// Exchange clipboard images.
pub const CAP_CLIPBOARD_IMAGE: u64 = 1 << 5;
/// Submit a print job of one page through the host ([`crate::print`]).
pub const CAP_PRINT: u64 = 1 << 6;
/// Discover fonts installed in the operating system.
pub const CAP_SYSTEM_FONTS: u64 = 1 << 7;
/// Load native shared libraries with the platform plugin ABI.
pub const CAP_NATIVE_PLUGINS: u64 = 1 << 8;
/// Connect through a user-local IPC transport after explicit activation.
pub const CAP_LOCAL_IPC: u64 = 1 << 9;
/// Display windows, including library windows inside a browser canvas.
pub const CAP_WINDOWING: u64 = 1 << 10;
/// Run parallel operating-system threads.
pub const CAP_THREADS: u64 = 1 << 11;
/// Install operating-system shortcuts or integrations at run time, such as starting the app at login.
pub const CAP_SHELL_INTEGRATION: u64 = 1 << 12;
/// Hand a text, a link or files to another app through the system's share sheet (share.rs).
pub const CAP_SHARE: u64 = 1 << 13;
/// Submit a print job of several pages ([`crate::PrintDoc`]): not on macOS yet, whose print dialog takes one page.
pub const CAP_PRINT_PAGES: u64 = 1 << 14;

/// Snapshot of services actually provided by the current host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// Bit set of the `CAP_*` services.
    pub available: u64,
}
impl Capabilities {
    /// Whether every requested service is available.
    pub const fn supports(self, required: u64) -> bool {
        self.available & required == required
    }
    /// A concrete explanation for the first missing service, or no limitation.
    pub fn unavailable_reason(self, required: u64) -> Option<&'static str> {
        let missing = required & !self.available;
        let reasons = [
            (CAP_FILE_READ, "This host has not granted file access."),
            (CAP_FILE_WRITE, "This host has not granted file write access."),
            (CAP_PERSISTENT_STORAGE, "Persistent storage has not been granted or confirmed."),
            (CAP_CLIPBOARD_TEXT, "Clipboard text access is not available or has not been granted."),
            (CAP_CLIPBOARD_RICH, "This host cannot exchange rich clipboard formats."),
            (CAP_CLIPBOARD_IMAGE, "This host cannot exchange clipboard images."),
            (CAP_PRINT, "Printing is not available on this host."),
            (CAP_SYSTEM_FONTS, "Installed system fonts are not accessible on this host."),
            (CAP_NATIVE_PLUGINS, "Native DLL/SO plugins cannot run on this platform."),
            (CAP_LOCAL_IPC, "Local IPC is not available on this host; a browser needs an explicitly connected bridge."),
            (CAP_WINDOWING, "No window surface is available."),
            (CAP_THREADS, "This host uses sequential execution instead of operating-system threads."),
            (CAP_SHELL_INTEGRATION, "Operating-system installation is unavailable on this host."),
            (CAP_SHARE, "This system has no share sheet."),
            (CAP_PRINT_PAGES, "Printing several pages is not available on this host."),
        ];
        reasons.iter().find(|(flag, _)| missing & flag != 0).map(|(_, reason)| *reason)
            .or(if missing != 0 { Some("An unknown platform capability was requested.") } else { None })
    }
}

/// What this system's backend can do.  A service stands here only with the code behind it: `plattest --test caps`
/// calls each one and fails when one that is reported refuses, or one that is not works.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
const NATIVE: u64 = CAP_FILE_READ
    | CAP_FILE_WRITE
    | CAP_PERSISTENT_STORAGE
    | CAP_CLIPBOARD_TEXT
    | CAP_CLIPBOARD_RICH
    | CAP_CLIPBOARD_IMAGE
    | CAP_SYSTEM_FONTS
    | CAP_WINDOWING
    | CAP_THREADS
    // iOS: no printing yet, nothing an app could install (its file types are in the bundle's Info.plist), and the
    // path of a socket in the app's own folder is longer than sun_path (control_ipc_apple.rs)
    | if cfg!(target_os = "ios") { 0 } else { CAP_PRINT | CAP_SHELL_INTEGRATION | CAP_LOCAL_IPC }
    // macOS and iOS: no loader for plugins (web_lib.rs), no jobs of several pages (apple_disp.rs)
    | if cfg!(target_vendor = "apple") { 0 } else { CAP_NATIVE_PLUGINS | CAP_PRINT_PAGES };

/// Current native service set, less what the app's permissions leave out (policy.rs).
/// Browser permissions are supplied by its host adapter.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
pub fn capabilities() -> Capabilities {
    let share = if crate::share::available() { CAP_SHARE } else { 0 };
    Capabilities { available: (NATIVE | share) & crate::policy::cap_mask() }
}

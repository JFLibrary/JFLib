// heap -- (GAME2 L2) what rt's allocator holds, by kind: small blocks in use per size class and the chunks they are cut from,
// page runs in use and those kept for reuse.  The counters run all the time (a field under the locks the allocator takes
// anyway, an atomic beside each page run's system call); stats() reads them.
//
// Where the program's allocator is not rt's (a program with std, which may choose rt::Alloc and ask it with Alloc::stats;
// Android, Apple and the browser, which take the system's) every number is 0.

/// what the allocator holds (bytes)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapStats {
    /// small blocks in use, per class of 16, 32, .. 2048 bytes
    pub small_used: [u64; 8],
    /// the chunks of 64 KB the small blocks are cut from (taken from the system and kept: a freed block waits for the
    /// next one of its class)
    pub small_chunks: u64,
    /// page runs in use (blocks above 2 KB: their pages, with the header)
    pub runs: u64,
    /// freed page runs kept for reuse (up to 1 MB each, 32 MB at most)
    pub runs_cached: u64,
    /// page runs in use by their size: [0] up to 4 KB, [k] up to 4 KB << k, the last one larger
    pub runs_by_size: [u64; RUN_SIZES],
}

/// the size classes of HeapStats::runs_by_size: 4 KB .. 512 MB and beyond
pub const RUN_SIZES: usize = 18;

impl HeapStats {
    /// the bytes of small blocks in use
    pub fn small_in_use(&self) -> u64 {
        self.small_used.iter().sum()
    }

    /// the bytes the allocator holds from the system
    pub fn from_system(&self) -> u64 {
        self.small_chunks + self.runs + self.runs_cached
    }
}

/// what the program's allocator holds now, where it is rt's (see the module header)
pub fn stats() -> HeapStats {
    #[cfg(not(any(feature = "std", target_os = "android", target_vendor = "apple", target_arch = "wasm32")))]
    {
        crate::mem::global_stats()
    }
    #[cfg(any(feature = "std", target_os = "android", target_vendor = "apple", target_arch = "wasm32"))]
    {
        HeapStats::default()
    }
}

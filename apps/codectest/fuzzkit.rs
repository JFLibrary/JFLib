// fuzzkit -- fixed-seed mutation fuzzing for the test apps (U25, docs/ROADMAP.md section 13,
// "Fuzzing der Datei-Parser"). codectest includes it, and so do jfWord and coretest through
// #[path]. It needs nothing but alloc and plat.
//
//   Rng::new(seed)                   xorshift64*: the same numbers on every target
//   mutate(&mut rng, &mut d, tokens, edits)
//                                    1 to `edits` byte-level changes: a byte set, a bit flipped,
//                                    0x00 / 0xFF, an interesting 16- or 32-bit value written,
//                                    a token inserted, a cut, a range removed, a piece copied
//                                    elsewhere or repeated
//   quiet()                          a guard: only errors are logged while it lives
//   Run::new(name)                   counts and times one target's calls: run.call(k, &input, f)
//                                    (f says whether the parser took the input; call returns
//                                    that too); run.line() for the summary, run.worst_us for a
//                                    bound
//   memory()                         the process's peak memory against PEAK_MIB (Linux, Android);
//                                    memory_since(before) for what a run itself added
//   scale()                          JFLIB_FUZZ_SCALE=N multiplies the rounds of a local run (1 to
//                                    1000; default 1)
//
// When a call panics, the app ends at once (panic = "abort"). To find the input that did it, set
// JFLIB_FUZZ_TRACE=1: every input's name and number are printed before it runs, and with
// JFLIB_FUZZ_TRACE=hex the bytes too. JFLIB_FUZZ_DUMP=DIR writes every seed to
// DIR/<target>/<n>, as the first corpus for a coverage-guided fuzzer (cargo-fuzz).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// xorshift64* (Vigna): small, fast and the same on every target
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// 0 .. n (0 when n is 0)
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
    /// true num times out of den
    pub fn chance(&mut self, num: usize, den: usize) -> bool {
        self.below(den) < num
    }
    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// JFLIB_FUZZ_SCALE: how many times the usual rounds a run makes
pub fn scale() -> usize {
    plat::env("JFLIB_FUZZ_SCALE").and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, 1000)
}

const WORDS: [u32; 12] = [0, 1, 0x7F, 0x80, 0xFF, 0x7FFF, 0x8000, 0xFFFF, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFE, 0xFFFF_FFFF];

/// 1 to `edits` byte-level changes of d; tokens (may be empty) are inserted or written over
pub fn mutate(r: &mut Rng, d: &mut Vec<u8>, tokens: &[&[u8]], edits: usize) {
    for _ in 0..1 + r.below(edits.max(1)) {
        if d.is_empty() {
            if let Some(t) = tokens.first() {
                d.extend_from_slice(t);
            } else {
                d.push(r.next() as u8);
            }
            continue;
        }
        let at = r.below(d.len());
        match r.below(12) {
            0 | 1 => d[at] = r.next() as u8,
            2 | 3 => d[at] ^= 1 << r.below(8),
            4 => d[at] = 0,
            5 => d[at] = 0xFF,
            6 => {
                // a 16- or 32-bit value in either byte order
                let v = WORDS[r.below(WORDS.len())].wrapping_add(r.below(3) as u32).wrapping_sub(1);
                let n = if r.chance(1, 2) { 2 } else { 4 };
                let b = if r.chance(1, 2) { v.to_le_bytes() } else { v.to_be_bytes() };
                let src = if n == 2 { if b[0] == 0 && b[1] == 0 { &b[2..] } else { &b[..2] } } else { &b[..] };
                for (i, x) in src.iter().enumerate() {
                    if let Some(y) = d.get_mut(at + i) {
                        *y = *x;
                    }
                }
            }
            7 if !tokens.is_empty() => {
                let t = tokens[r.below(tokens.len())];
                if r.chance(1, 2) {
                    d.splice(at..at, t.iter().copied());
                } else {
                    let end = (at + t.len()).min(d.len());
                    d.splice(at..end, t.iter().copied());
                }
            }
            8 => d.truncate(at),
            9 => {
                let n = (1 + r.below(64)).min(d.len() - at);
                d.drain(at..at + n);
            }
            10 => {
                // a piece of the input copied elsewhere
                let n = (1 + r.below(256)).min(d.len() - at);
                let piece: Vec<u8> = d[at..at + n].to_vec();
                let to = r.below(d.len() + 1);
                d.splice(to..to, piece);
            }
            _ => {
                // a short piece repeated (counts, nesting, runs)
                let n = (1 + r.below(8)).min(d.len() - at);
                let piece: Vec<u8> = d[at..at + n].to_vec();
                let times = 1 + r.below(64);
                let mut rep = Vec::with_capacity(n * times);
                for _ in 0..times {
                    rep.extend_from_slice(&piece);
                }
                d.splice(at..at, rep);
            }
        }
    }
}

/// while it lives, only errors are logged (a reader's warnings about thousands of broken inputs
/// would bury the results); then plat's defaults again (jfgui_LOG wins over both)
pub struct Quiet;

pub fn quiet() -> Quiet {
    plat::log_levels(plat::LOG_ERROR, plat::LOG_ERROR);
    Quiet
}

impl Drop for Quiet {
    fn drop(&mut self) {
        plat::log_levels(plat::LOG_WARN, plat::LOG_INFO);
    }
}

/// the process's peak resident memory in MiB (Linux and Android: VmHWM of /proc/self/status;
/// None elsewhere)
pub fn peak_mib() -> Option<u64> {
    let s = plat::read_file("/proc/self/status")?;
    let s = core::str::from_utf8(&s).ok()?;
    let l = s.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kb: u64 = l[6..].trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kb / 1024)
}

/// (within PEAK_MIB or not known here, what to print): no input made the process grow past it
pub fn memory() -> (bool, String) {
    match peak_mib() {
        Some(m) => (m < PEAK_MIB, format!("peak memory {m} MiB (at most {PEAK_MIB})")),
        None => (true, String::from("peak memory not known on this system")),
    }
}

/// as memory(), for a run in a process whose earlier checks may have been larger: a failure only
/// when the run itself raised the peak (`before`: peak_mib() at its start) past PEAK_MIB
pub fn memory_since(before: Option<u64>) -> (bool, String) {
    match (before, peak_mib()) {
        (Some(b), Some(m)) if m > b => (m < PEAK_MIB, format!("peak memory {m} MiB, {b} MiB before the run (at most {PEAK_MIB})")),
        (Some(b), Some(_)) => (true, format!("peak memory {b} MiB before the run, not raised by it")),
        _ => memory(),
    }
}

/// what a fuzzing run may make the process grow to
pub const PEAK_MIB: u64 = 1024;

/// writes each seed to JFLIB_FUZZ_DUMP/<target>/<n> when that is set
pub fn dump(target: &str, seeds: &[Vec<u8>]) {
    let Some(dir) = plat::env("JFLIB_FUZZ_DUMP") else { return };
    let d = format!("{dir}/{target}");
    plat::mkdir(&dir);
    plat::mkdir(&d);
    for (i, s) in seeds.iter().enumerate() {
        plat::write_file(&format!("{d}/{i:04}"), s);
    }
}

fn hex(d: &[u8]) -> String {
    let mut s = String::with_capacity(d.len() * 2);
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// one target's calls: how many, how many the parser took, the slowest and the whole time
pub struct Run {
    pub name: &'static str,
    pub runs: usize,
    pub took: usize,
    pub worst_us: u64,
    pub worst_at: usize,
    pub all_us: u64,
    trace: u8, // 0 off, 1 names, 2 names and bytes
}

impl Run {
    pub fn new(name: &'static str) -> Run {
        let trace = match plat::env("JFLIB_FUZZ_TRACE").as_deref() {
            Some("hex") => 2,
            Some(s) if !s.is_empty() && s != "0" => 1,
            _ => 0,
        };
        Run { name, runs: 0, took: 0, worst_us: 0, worst_at: 0, all_us: 0, trace }
    }
    /// runs f on input number k; f tells whether the parser took it (also returned)
    pub fn call(&mut self, k: usize, input: &[u8], f: impl FnOnce(&[u8]) -> bool) -> bool {
        if self.trace > 0 {
            let bytes = if self.trace == 2 { format!(" {}", hex(input)) } else { String::new() };
            plat::write_stdout(format!("trace {} {k} ({} bytes){bytes}\n", self.name, input.len()).as_bytes());
        }
        let t0 = plat::time_us();
        let ok = f(input);
        let us = plat::time_us().wrapping_sub(t0);
        self.runs += 1;
        self.took += ok as usize;
        self.all_us += us;
        if us > self.worst_us {
            self.worst_us = us;
            self.worst_at = k;
        }
        ok
    }
    /// "N inputs: M taken, the slowest X ms (#k), all Y ms"
    pub fn line(&self) -> String {
        format!("{} inputs: {} taken, the slowest {} ms (#{}), all {} ms", self.runs, self.took, self.worst_us / 1000, self.worst_at, self.all_us / 1000)
    }
}

// fuzz -- spelltest --test fuzz (U25e): fixed-seed fuzzing of spell's readers of what anyone can put
// into config://hunspell and config://hyphen: the test dictionaries of app://hunspell (de_TEST,
// en_TEST) and app://hyphen, and small ones written here (FLAG long / num / UTF-8, compounding,
// conditions, ICONV, REP, MAP, BREAK), changed line by line (a line removed, doubled, swapped, a
// number or flag replaced, a directive inserted) and in bytes; each dictionary loaded, words
// checked, suggestions asked for, words hyphenated. No call may panic or take SLOW_US (the work
// budgets of U11 bound a check and a suggestion), the process may not grow past fuzzkit::PEAK_MIB.
// Prints a line per target; the exit code is the number of failures. JFLIB_FUZZ_SCALE=N runs N
// times the inputs; JFLIB_FUZZ_TRACE=1 names each input before it runs (apps/codectest/fuzzkit.rs).

use alloc::format;
use alloc::vec::Vec;

use spell::{Dictionary, Hyphenator};

use crate::fuzzkit::{self, mutate, Rng, Run};

/// a call must end within this many microseconds (a suggestion may use its whole budget: 1.6 s
/// on the slowest machine U11 measured)
const SLOW_US: u64 = 3_000_000;

const AFF_LONG: &str = "SET UTF-8\nFLAG long\nTRY esianrtolcdugmphbyfvkwzESIANRTOLCDUGMPHBYFVKWZ\nCOMPOUNDFLAG Cp\nCOMPOUNDMIN 2\nONLYINCOMPOUND Oc\nNEEDAFFIX Na\nSFX Sx Y 2\nSFX Sx 0 en [^e]\nSFX Sx 0 n e\nPFX Pv Y 1\nPFX Pv 0 un .\nREP 2\nREP ae ä\nREP ss ß\nMAP 1\nMAP aä\nICONV 1\nICONV ﬁ fi\nBREAK 2\nBREAK -\nBREAK ^-\nKEY qwertzuiopü|asdfghjklöä|yxcvbnm\n";
const DIC_LONG: &str = "6\nHaus/SxCp\nTür/Cp\nblau/PvSx\nfuß/Oc\nGelb/NaSx\nzähl/SxPv\n";
const AFF_NUM: &str = "FLAG num\nCOMPOUNDRULE 1\nCOMPOUNDRULE 1*2?\nCHECKCOMPOUNDPATTERN 1\nCHECKCOMPOUNDPATTERN o/1 b\nCHECKCOMPOUNDDUP\nCHECKCOMPOUNDCASE\nSFX 7 Y 1\nSFX 7 y ies [^aeiou]y\n";
const DIC_NUM: &str = "4\nfoo/1\nbar/2\nbaby/7\nboo/1,2\n";
const AFF_UTF8: &str = "SET UTF-8\nFLAG UTF-8\nSFX ä Y 1\nSFX ä 0 s .\nCIRCUMFIX ø\nFORBIDDENWORD ⊥\nKEEPCASE ★\nWORDCHARS -.'\n";
const DIC_UTF8: &str = "3\nKatze/ä\nU.S.A./★\nVerboten/⊥\n";
const HYPH: &str = "UTF-8\nLEFTHYPHENMIN 2\nRIGHTHYPHENMIN 2\n.ab1\n1ba\nb1c\n2ck\nk1k\nsch1\n1sch\n.schiff1\nf1f\nNEXTLEVEL\nc1k\n";

const WORDS: [&str; 14] = ["Haus", "Häuser", "Hasu", "Tür-Haus", "", "a", "Haustür", "unblauen", "fußball", "Ölkännchen", "ﬁsch", "123", "U.S.A.", "babies"];
const AFF_TOKENS: [&[u8]; 16] = [b"SFX ", b"PFX ", b" Y ", b" N ", b" 0 ", b" . ", b"[^", b"]", b"\n", b"FLAG long\n", b"FLAG num\n", b"FLAG UTF-8\n", b"COMPOUNDRULE 9999\n", b"REP 99999999\n", b"/", b"\xff\xfe"];

/// the fields of a line: (start, end) between blanks and slashes
fn fields(l: &[u8]) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut a = 0;
    for (p, &c) in l.iter().enumerate() {
        if c == b' ' || c == b'/' {
            v.push((a, p));
            a = p + 1;
        }
    }
    v.push((a, l.len()));
    v
}

/// field k of a line replaced; every separator stays as it was (a .dic word keeps the slash
/// before its flags, so the flags reach FLAG long / num / UTF-8; review of U25e)
fn replace_field(l: &[u8], k: usize, new: &[u8]) -> Vec<u8> {
    let f = fields(l);
    let (a, e) = f[k.min(f.len() - 1)];
    [&l[..a], new, &l[e..]].concat()
}

/// one line-level change: a line removed, doubled, swapped with another, a field replaced
fn line_mutate(r: &mut Rng, text: &mut Vec<u8>) {
    let mut lines: Vec<Vec<u8>> = text.split(|&c| c == b'\n').map(<[u8]>::to_vec).collect();
    if lines.is_empty() {
        return;
    }
    let i = r.below(lines.len());
    match r.below(5) {
        0 => {
            lines.remove(i);
        }
        1 => {
            let l = lines[i].clone();
            for _ in 0..1 + r.below(200) {
                lines.insert(i, l.clone());
            }
        }
        2 => {
            let j = r.below(lines.len());
            lines.swap(i, j);
        }
        3 => {
            // a field (between blanks or a slash) replaced by a number, a flag or nothing
            let k = r.below(fields(&lines[i]).len());
            let new: &[u8] = *r.pick(&[&b"0"[..], b"-1", b"99999999999", b"", b".", b"[", b"Sx", b"\xc3\xa4", b"*", b"1,2,3"]);
            lines[i] = replace_field(&lines[i], k, new);
        }
        _ => {
            let d: &[u8] = *r.pick(&[&b"FLAG long"[..], b"FLAG num", b"COMPLEXPREFIXES", b"FULLSTRIP", b"IGNORE aeiou", b"COMPOUNDWORDMAX 1", b"MAXNGRAMSUGS 99999", b"NOSUGGEST !", b"LANG tr_TR", b"AF 2", b"AF Sx", b"AM 1", b"AM po:noun"]);
            lines.insert(i, d.to_vec());
        }
    }
    *text = lines.join(&b'\n');
}

fn spell_call(aff: &[u8], dic: &[u8]) -> bool {
    let d = Dictionary::from_bytes(aff, dic);
    let mut any = false;
    for w in WORDS {
        any |= d.check(w);
    }
    for w in ["Hasu", "blaun", "Katz"] {
        let _ = d.suggest(w);
    }
    any
}

fn hyph_call(b: &[u8]) -> bool {
    let Some(h) = Hyphenator::from_dic(b) else { return false };
    for w in ["Schifffahrt", "Backstube", "abcabcabcabcabcabcabcabcabcabc", "Ölkännchen", "a", ""] {
        let _ = h.hyphenate(w);
        let _ = h.hyphenated(w, "\u{AD}");
    }
    true
}

fn report(name: &str, run: &Run, fails: &mut i32) {
    let ok = run.worst_us < SLOW_US;
    *fails += !ok as i32;
    plat::write_stdout(format!("{} {name}: {}\n", if ok { "ok  " } else { "FAIL" }, run.line()).as_bytes());
}

pub fn run() -> i32 {
    let _quiet = fuzzkit::quiet();
    let before = fuzzkit::peak_mib();
    let scale = fuzzkit::scale();
    let mut fails = 0;
    // a field replaced keeps the separators: the flags of a word change, the word keeps them
    let kept = [
        replace_field(b"Haus/SxCp", 1, b"Pv"),
        replace_field(b"SFX Sx 0 en/Cp [^e]", 4, b"99999"),
        replace_field(b"Haus/SxCp", 0, b""),
    ];
    let want: [&[u8]; 3] = [b"Haus/Pv", b"SFX Sx 0 en/99999 [^e]", b"/SxCp"];
    let ok = kept.iter().zip(want).all(|(a, b)| a.as_slice() == b);
    fails += !ok as i32;
    plat::write_stdout(format!("{} fields: a field replaced keeps its separators: {:?}\n", if ok { "ok  " } else { "FAIL" }, kept.iter().map(|k| alloc::string::String::from_utf8_lossy(k)).collect::<Vec<_>>()).as_bytes());
    let mut pairs: Vec<(Vec<u8>, Vec<u8>)> = alloc::vec![
        (AFF_LONG.as_bytes().to_vec(), DIC_LONG.as_bytes().to_vec()),
        (AFF_NUM.as_bytes().to_vec(), DIC_NUM.as_bytes().to_vec()),
        (AFF_UTF8.as_bytes().to_vec(), DIC_UTF8.as_bytes().to_vec()),
    ];
    for n in ["de_TEST", "en_TEST"] {
        if let (Some(a), Some(d)) = (plat::read_file(&format!("app://hunspell/{n}.aff")), plat::read_file(&format!("app://hunspell/{n}.dic"))) {
            pairs.push((a, d));
        }
    }
    fuzzkit::dump("spell", &pairs.iter().map(|(a, d)| [a.as_slice(), b"\n\x00DIC\x00\n", d.as_slice()].concat()).collect::<Vec<_>>());
    let mut r = Rng::new(0x5BE11);
    let mut run = Run::new("spell");
    for k in 0..800 * scale {
        let (mut aff, mut dic) = pairs[k % pairs.len()].clone();
        match r.below(4) {
            0 => line_mutate(&mut r, &mut aff),
            1 => line_mutate(&mut r, &mut dic),
            2 => mutate(&mut r, &mut aff, &AFF_TOKENS, 3),
            _ => mutate(&mut r, &mut dic, &[b"/", b"\n", b"99999\n"], 3),
        }
        let input = [aff.as_slice(), b"\n\x00DIC\x00\n", dic.as_slice()].concat();
        run.call(k, &input, |_| spell_call(&aff, &dic));
    }
    report("spell", &run, &mut fails);
    let mut hyph: Vec<Vec<u8>> = alloc::vec![HYPH.as_bytes().to_vec()];
    hyph.extend(plat::read_file("app://hyphen/hyph_de_TEST.dic"));
    fuzzkit::dump("hyphen", &hyph);
    let mut hrun = Run::new("hyphen");
    for k in 0..3000 * scale {
        let mut d = hyph[k % hyph.len()].clone();
        if r.chance(1, 2) {
            line_mutate(&mut r, &mut d);
        } else {
            mutate(&mut r, &mut d, &[b"1", b"9", b".", b"\n", b"NEXTLEVEL\n", b"\xc3\xa4"], 3);
        }
        hrun.call(k, &d, hyph_call);
    }
    report("hyphen", &hrun, &mut fails);
    let (ok, what) = fuzzkit::memory_since(before);
    fails += !ok as i32;
    plat::write_stdout(format!("{} {what}\n", if ok { "ok  " } else { "FAIL" }).as_bytes());
    fails
}

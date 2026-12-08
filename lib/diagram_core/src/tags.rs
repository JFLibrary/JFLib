// tags -- (JD51) the tags of process components (Verfahrenstechnik › Neu nummerieren, Tagformat
// anwenden, Tagformat bearbeiten in JFDiagrammer): a tag format is a text with one run of '#' where
// the number goes ("B-###": B-001, B-002 ... B-999, B-1000), without a run the number follows the
// text ("PI" -> PI1)
//
//   format(pattern, n)        the tag of number n
//   number_of(pattern, tag)   the number of a tag of that format (None: not of that format)
//   valid(pattern)            a usable format: not empty, at most one run of '#', no ';' '=' '|'
//   numbers(start, step, k)   the numbers of k components counted from start in steps
//
// Angenommen: the formats are our own (Visio's P&ID keeps its tag formats in its add-on); the run
// of '#' gives the least number of digits, more digits are written as they come.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

// the run of '#': its start and its length (None: none)
fn run(pattern: &str) -> Option<(usize, usize)> {
    let start = pattern.find('#')?;
    let len = pattern[start..].bytes().take_while(|&b| b == b'#').count();
    Some((start, len))
}

/// whether `pattern` can be a tag format: not empty, at most one run of '#', none of the
/// characters the formats are stored with (';', '=', '|')
pub fn valid(pattern: &str) -> bool {
    let p = pattern.trim();
    if p.is_empty() || p.contains([';', '=', '|']) {
        return false;
    }
    match run(p) {
        Some((s, l)) => !p[s + l..].contains('#'),
        None => true,
    }
}

/// the tag of number `n` in format `pattern`
pub fn format(pattern: &str, n: u32) -> String {
    let p = pattern.trim();
    match run(p) {
        Some((s, l)) => format!("{}{:0width$}{}", &p[..s], n, &p[s + l..], width = l),
        None => format!("{p}{n}"),
    }
}

/// the number of `tag` when it is a tag of format `pattern` (the digits where the run is)
pub fn number_of(pattern: &str, tag: &str) -> Option<u32> {
    let (p, tag) = (pattern.trim(), tag.trim());
    let (pre, post) = match run(p) {
        Some((s, l)) => (&p[..s], &p[s + l..]),
        None => (p, ""),
    };
    let mid = tag.strip_prefix(pre)?.strip_suffix(post)?;
    if mid.is_empty() || !mid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    mid.parse::<u32>().ok()
}

/// the numbers of `k` components counted from `start` in steps of `step` (at least 1)
pub fn numbers(start: u32, step: u32, k: usize) -> Vec<u32> {
    let step = step.max(1);
    (0..k as u32).map(|i| start.saturating_add(i.saturating_mul(step))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_numbers() {
        assert_eq!(format("B-###", 1), "B-001");
        assert_eq!(format("B-###", 101), "B-101");
        assert_eq!(format("B-###", 1234), "B-1234");
        assert_eq!(format("P###A", 7), "P007A");
        assert_eq!(format("PI", 3), "PI3");
        assert_eq!(format("###", 42), "042");
        assert_eq!(number_of("B-###", "B-101"), Some(101));
        assert_eq!(number_of("B-###", "B-1234"), Some(1234));
        assert_eq!(number_of("P###A", "P007A"), Some(7));
        assert_eq!(number_of("B-###", "P-101"), None);
        assert_eq!(number_of("B-###", "B-1x1"), None);
        assert_eq!(number_of("B-###", "B-"), None);
        assert_eq!(number_of("PI", "PI12"), Some(12));
        assert!(valid("B-###") && valid("PI") && valid("###"));
        assert!(!valid("") && !valid("  ") && !valid("A#B#") && !valid("B;###") && !valid("B=#") && !valid("B|#"));
        assert_eq!(numbers(101, 1, 3), [101, 102, 103]);
        assert_eq!(numbers(10, 10, 3), [10, 20, 30]);
        assert_eq!(numbers(5, 0, 2), [5, 6], "a step of 0 counts as 1");
    }
}

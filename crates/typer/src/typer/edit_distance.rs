// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/DidYouMean.scala

/// The largest edit distance of a name a hint suggests (dotty's `maxDist`).
const MAX_DISTANCE: usize = 3;
/// The most bytes of UTF-8 a UTF-16 unit takes.
const MAX_BYTES_PER_UNIT: usize = 3;

/// Determines whether dotty's `closestTo` keeps candidate `cand` for name `missing`, in UTF-16
/// units: an edit distance of at most `MAX_DISTANCE`, at most a quarter of the summed lengths, and
/// below each length.
pub fn close(missing: &[u16], cand: &str) -> bool {
    if cand.len() > MAX_BYTES_PER_UNIT * (missing.len() + MAX_DISTANCE) {
        return false;
    }
    let len = if cand.is_ascii() { cand.len() } else { cand.encode_utf16().count() };
    let Some(below_lengths) = missing.len().min(len).checked_sub(1) else {
        return false;
    };
    let most = MAX_DISTANCE.min((missing.len() + len) / 4).min(below_lengths);

    if missing.len().abs_diff(len) > most {
        return false;
    }
    if most == 0 {
        return cand.encode_utf16().eq(missing.iter().copied());
    }
    distance(missing, &cand.encode_utf16().collect::<Vec<_>>()) <= most
}

/// Computes the Levenshtein distance of `a` and `b` (dotty's `DidYouMean.distance`).
pub fn distance(a: &[u16], b: &[u16]) -> usize {
    let mut row: Vec<usize> = (0..=a.len()).collect();
    for (j, &cb) in b.iter().enumerate() {
        let mut diag = row[0];
        row[0] = j + 1;
        for (i, &ca) in a.iter().enumerate() {
            let next = if ca == cb { diag } else { diag.min(row[i]).min(row[i + 1]) + 1 };
            diag = row[i + 1];
            row[i + 1] = next;
        }
    }
    row[a.len()]
}

#[cfg(test)]
mod tests {
    use super::{close, distance};

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn measures_edit_distance() {
        assert_eq!(distance(&units("kitten"), &units("sitting")), 3);
        assert_eq!(distance(&units(""), &units("abc")), 3);
        assert_eq!(distance(&units("flaw"), &units("lawn")), 2);
    }

    #[test]
    fn keeps_candidates_as_closest_to_does() {
        assert!(close(&units("printn"), "println"));
        assert!(!close(&units("y"), "x"));
        assert!(close(&units("y"), "y"));
        assert!(!close(&units("ab"), "cd"));
        assert!(close(&units("abc"), "abd"));
        assert!(!close(&units("abcd"), "wxyz"));
        assert!(!close(&units("*"), ""));
        assert!(!close(&units("a"), "ab"));
        assert!(!close(&units("ab"), "abcd"));
        assert!(close(&units("abcdef"), "abcdefghi"));
    }
}

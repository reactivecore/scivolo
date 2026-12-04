use std::cmp::Ordering::{self, *};

use super::Version;

/// Pairs from Coursier's version tests whose order Coursier computed.
const CASES: &[(&str, &str, Ordering)] = include!("cases.in");

#[test]
fn orders_as_coursier() {
    let mut refused = Vec::new();
    for &(a, b, expected) in CASES {
        let (Ok(va), Ok(vb)) = (Version::parse(a), Version::parse(b)) else {
            refused.push((a, b));
            continue;
        };
        assert_eq!(va.cmp(&vb), expected, "{a} vs {b}");
        assert_eq!(vb.cmp(&va), expected.reverse(), "{b} vs {a}");
    }
    let range_or_empty = |v: &str| v.is_empty() || v.contains(['*', '[', '(']);
    assert!(refused.iter().all(|&(a, b)| range_or_empty(a) || range_or_empty(b)), "{refused:?}");
    assert!(CASES.len() - refused.len() > 350);
}

#[test]
fn takes_the_highest_as_coursier_merges() {
    let max = |vs: &[&str]| vs.iter().map(|v| Version::parse(v).unwrap()).max().unwrap().to_string();
    assert_eq!(max(&["1.1.0", "1.1.0.Final"]), "1.1.0.Final");
    assert_eq!(max(&["1.0.0", "1.0"]), "1.0.0");
    assert_eq!(max(&["3.3.5+0.5.10", "3.3.5+0.5.9"]), "3.3.5+0.5.9");
    assert_eq!(max(&["1.0-M8", "1.0", "1.0-RC1"]), "1.0");
    assert_eq!(max(&["1.x", "1.5"]), "1.x");
}

#[test]
fn refuses_ranges_and_latest() {
    for text in
        ["", "[1.0]", "[1.0,2.0)", "1.0.+", "1.2+", "latest.release", "RELEASE", "1.*", "${v}", " 1.2"]
    {
        assert!(Version::parse(text).is_err(), "{text}");
    }
    for text in ["1.0", "1.+foo", "1.x", "3.3.5+0.5.9", "latest.foo"] {
        assert!(Version::parse(text).is_ok(), "{text}");
    }
}

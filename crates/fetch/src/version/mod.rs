// Derived from coursier/versions 0.6.1 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   versions/shared/src/coursier/version/Version.scala
//   versions/shared/src/coursier/version/VersionParse.scala

//! The order of Maven versions, as Coursier's `Version.compare`: the highest one wins a conflict.

#[cfg(test)]
mod tests;

use std::cmp::Ordering;

/// A fixed version, ordered as Coursier orders versions: `1.0-M8 < 1.0-RC1 < 1.0 < 1.0.1`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version(String);

/// The names Coursier reads as "the latest version" instead of a fixed one.
const LATEST: [&str; 5] = ["latest.integration", "latest.release", "latest.stable", "LATEST", "RELEASE"];

impl Version {
    /// Reads `text` as a fixed version. Refuses what Coursier reads as a range or a latest
    /// version (`[1.0,2.0)`, `[1.0]`, `1.0.+`, `latest.release`), the empty version, and versions
    /// with characters other than ASCII letters, digits and `. - _ +`.
    pub fn parse(text: &str) -> Result<Version, String> {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+');
        if text.is_empty() || LATEST.contains(&text) || text.ends_with('+') || !text.chars().all(plain) {
            return Err(format!("version `{text}`: only fixed versions are supported, no ranges or latest"));
        }
        Ok(Version(text.to_owned()))
    }

    /// Returns the version as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Ord for Version {
    /// Compares the items, then the text: `1.0 < 1.0.0`, `3.3.5 < 3.3.5+0.5.9`.
    fn cmp(&self, other: &Self) -> Ordering {
        if self.0 == other.0 {
            return Ordering::Equal;
        }
        let (a, b) = (items(&self.0), items(&other.0));
        let (pa, pb) = (numeric_prefix(&a), numeric_prefix(&b));
        padded(&a[..pa], &b[..pb]).then_with(|| padded(&a[pa..], &b[pb..])).then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// One part of a version, declared in ascending order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Min,
    /// `dev`, `alpha`, `beta`, `pre`, `milestone`, `rc` / `cr`, `snapshot`, in this order.
    PreRelease(u8),
    Zero,
    /// `ga`, `final`, `sp`, in this order.
    Release(u8),
    Literal(String),
    /// A number above zero by its count of digits without leading zeros, then those digits.
    Positive(usize, String),
    Max,
}

/// The item of letter run `word`, lowercased, after a `.` if `after_dot`, before a digit if
/// `before_digit`: `a`, `b` and `m` before a digit abbreviate `alpha`, `beta`, `milestone`.
fn word_item(word: &str, after_dot: bool, before_digit: bool) -> Item {
    let word = match word {
        "a" if before_digit => "alpha",
        "b" if before_digit => "beta",
        "m" if before_digit => "milestone",
        w => w,
    };
    match word {
        "min" => Item::Min,
        "max" => Item::Max,
        "x" if after_dot => Item::Max,
        "dev" => Item::PreRelease(0),
        "alpha" => Item::PreRelease(1),
        "beta" => Item::PreRelease(2),
        "pre" => Item::PreRelease(3),
        "milestone" => Item::PreRelease(4),
        "rc" | "cr" => Item::PreRelease(5),
        "snapshot" => Item::PreRelease(6),
        "ga" => Item::Release(0),
        "final" => Item::Release(1),
        "sp" => Item::Release(2),
        w => Item::Literal(w.to_owned()),
    }
}

/// The items of version `text` before its build metadata (`+…`): digit and letter runs; a
/// missing item between, before or after separators is zero; `.+` ends in `Max`.
fn items(text: &str) -> Vec<Item> {
    let (main, metadata) = match text.split_once('+') {
        Some((main, _)) => (main, true),
        None => (text, false),
    };
    let bytes = main.as_bytes();
    let mut items = Vec::new();
    let (mut i, mut after_dot, mut expect) = (0, false, true);
    while i < bytes.len() {
        let c = bytes[i];
        if matches!(c, b'.' | b'-' | b'_') {
            if expect {
                items.push(Item::Zero);
            }
            (i, after_dot, expect) = (i + 1, c == b'.', true);
            continue;
        }
        let digits = c.is_ascii_digit();
        let len = bytes[i..]
            .iter()
            .take_while(|b| b.is_ascii_digit() == digits && b.is_ascii_alphanumeric())
            .count();
        let run = &main[i..i + len];
        items.push(if digits {
            let n = run.trim_start_matches('0');
            if n.is_empty() { Item::Zero } else { Item::Positive(n.len(), n.to_owned()) }
        } else {
            let before_digit = bytes.get(i + len).is_some_and(u8::is_ascii_digit);
            word_item(&run.to_ascii_lowercase(), after_dot, before_digit)
        });
        (i, after_dot, expect) = (i + len, false, false);
    }
    if expect {
        items.push(if metadata && after_dot { Item::Max } else { Item::Zero });
    }
    items
}

/// The count of leading numbers, `Min` and `Max` in `items`.
fn numeric_prefix(items: &[Item]) -> usize {
    items.iter().take_while(|i| matches!(i, Item::Zero | Item::Positive(..) | Item::Min | Item::Max)).count()
}

/// Compares `a` and `b` item by item, the shorter one padded with zeros.
fn padded(a: &[Item], b: &[Item]) -> Ordering {
    let zero = Item::Zero;
    let at = |xs: &[Item], i: usize| xs.get(i).unwrap_or(&zero).clone();
    (0..a.len().max(b.len())).map(|i| at(a, i).cmp(&at(b, i))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
}

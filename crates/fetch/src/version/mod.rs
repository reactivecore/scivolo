// Derived from coursier/versions 0.6.1 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   versions/shared/src/coursier/version/Version.scala
//   versions/shared/src/coursier/version/VersionParse.scala

//! The order of Maven versions, as Coursier's `Version.compare`: the highest one wins a conflict.

#[cfg(test)]
mod tests;

use std::cmp::Ordering;

/// A fixed version, ordered as Coursier orders versions: `1.0-M8 < 1.0-RC1 < 1.0 < 1.0.1`.
#[derive(Clone, Debug)]
pub struct Version {
    text: String,
    items: Vec<Item>,
}

/// The names Coursier reads as "the latest version" instead of a fixed one.
const LATEST: [&str; 5] = ["latest.integration", "latest.release", "latest.stable", "LATEST", "RELEASE"];

impl Version {
    /// Reads `text` as a fixed version. Refuses the empty version, what Coursier reads as a range
    /// or a latest version (`[1.0,2.0)`, `[1.0]`, `1.0.+`, `latest.release`), and any version
    /// with characters other than ASCII letters, digits and `. - _ +` or ending in `+`.
    pub fn parse(text: &str) -> Result<Version, String> {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+');
        if text.is_empty() || LATEST.contains(&text) || text.ends_with('+') || !text.chars().all(plain) {
            return Err(format!("version `{text}`: only fixed versions are supported, no ranges or latest"));
        }
        Ok(Version { text: text.to_owned(), items: items(text) })
    }

    /// Returns the version as written.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for Version {}

impl std::hash::Hash for Version {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl Ord for Version {
    /// Compares the items, then the text: `1.0 < 1.0.0`, `3.3.5 < 3.3.5+0.5.9`.
    fn cmp(&self, other: &Self) -> Ordering {
        if self.text == other.text {
            return Ordering::Equal;
        }
        let (a, b) = (&self.items, &other.items);
        let (pa, pb) = (numeric_prefix(a), numeric_prefix(b));
        padded(&a[..pa], &b[..pb])
            .then_with(|| padded(&a[pa..], &b[pb..]))
            .then_with(|| self.text.cmp(&other.text))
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
    PreRelease(PreRelease),
    Zero,
    Release(Release),
    Literal(String),
    /// A number above zero by its count of digits without leading zeros, then those digits.
    Positive(usize, String),
    Max,
}

/// The qualifiers below a release, in ascending order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum PreRelease {
    Dev,
    Alpha,
    Beta,
    Pre,
    Milestone,
    ReleaseCandidate,
    Snapshot,
}

/// The qualifiers of a release, in ascending order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Release {
    Ga,
    Final,
    ServicePack,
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
        "dev" => Item::PreRelease(PreRelease::Dev),
        "alpha" => Item::PreRelease(PreRelease::Alpha),
        "beta" => Item::PreRelease(PreRelease::Beta),
        "pre" => Item::PreRelease(PreRelease::Pre),
        "milestone" => Item::PreRelease(PreRelease::Milestone),
        "rc" | "cr" => Item::PreRelease(PreRelease::ReleaseCandidate),
        "snapshot" => Item::PreRelease(PreRelease::Snapshot),
        "ga" => Item::Release(Release::Ga),
        "final" => Item::Release(Release::Final),
        "sp" => Item::Release(Release::ServicePack),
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
        debug_assert!(len > 0, "a character `parse` refuses");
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
    fn at(xs: &[Item], i: usize) -> &Item {
        xs.get(i).unwrap_or(&Item::Zero)
    }
    (0..a.len().max(b.len())).map(|i| at(a, i).cmp(at(b, i))).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
}

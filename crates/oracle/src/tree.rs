//! The structural tree of a decoded file and its comparison.

/// A decoded part of a file, e.g. a class, a method or an attribute: its label, which tells it
/// from its siblings, its entries in order and its parts in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub label: String,
    pub entries: Vec<String>,
    pub parts: Vec<Part>,
}

impl Part {
    /// Creates a part without entries and parts.
    pub fn new(label: impl Into<String>) -> Part {
        Part { label: label.into(), ..Part::default() }
    }

    /// Creates a part with `entries` and no parts.
    pub fn with(label: impl Into<String>, entries: Vec<String>) -> Part {
        Part { label: label.into(), entries, parts: Vec::new() }
    }
}

/// The text of an entry or part one side lacks.
pub const ABSENT: &str = "-";

/// What differs between dotty's and our version of a part: an entry, a part one side lacks, or the
/// order of the parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Entry,
    Part,
    Order,
}

/// A difference: the labels from the root's child to the part, the kind, the index of a differing
/// entry, and both sides' text, `ABSENT` for a side that lacks it.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    pub path: Vec<String>,
    pub kind: Kind,
    pub index: usize,
    pub dotty: String,
    pub ours: String,
}

impl Difference {
    /// Formats the path with the entry's index, e.g. `method bar()I: Code[12]`.
    pub fn location(&self) -> String {
        let path = self.path.join(": ");
        match self.kind {
            Kind::Entry => format!("{path}[{}]", self.index),
            Kind::Part => path,
            Kind::Order if path.is_empty() => "order".into(),
            Kind::Order => format!("{path}: order"),
        }
    }
}

/// Compares `dotty` with `ours` and adds each difference under `path` to `out`: entries by
/// position, parts by label and recursively, a part only one side has, and the order of the
/// parts both have.
pub fn compare(dotty: &Part, ours: &Part, path: &mut Vec<String>, out: &mut Vec<Difference>) {
    let entries = dotty.entries.len().max(ours.entries.len());
    for i in 0..entries {
        let (d, o) = (dotty.entries.get(i), ours.entries.get(i));
        if d != o {
            let text = |e: Option<&String>| e.map_or(ABSENT.to_owned(), Clone::clone);
            out.push(difference(path, Kind::Entry, i, text(d), text(o)));
        }
    }

    for (i, d) in dotty.parts.iter().enumerate() {
        path.push(d.label.clone());
        match counterpart(&dotty.parts, i, &ours.parts) {
            Some(o) => compare(d, o, path, out),
            None => out.push(difference(path, Kind::Part, 0, d.label.clone(), ABSENT.into())),
        }
        path.pop();
    }
    for (i, o) in ours.parts.iter().enumerate() {
        if counterpart(&ours.parts, i, &dotty.parts).is_none() {
            path.push(o.label.clone());
            out.push(difference(path, Kind::Part, 0, ABSENT.into(), o.label.clone()));
            path.pop();
        }
    }

    let common = |a: &[Part], b: &[Part]| -> Vec<String> {
        let kept = (0..a.len()).filter(|&i| counterpart(a, i, b).is_some());
        kept.map(|i| a[i].label.clone()).collect()
    };
    let (d, o) = (common(&dotty.parts, &ours.parts), common(&ours.parts, &dotty.parts));
    if d != o {
        out.push(difference(path, Kind::Order, 0, d.join(", "), o.join(", ")));
    }
}

/// Finds the part of `other` that `parts[i]` is compared with: the one with its label and its
/// number among the parts with that label.
fn counterpart<'a>(parts: &[Part], i: usize, other: &'a [Part]) -> Option<&'a Part> {
    let label = &parts[i].label;
    let nth = parts[..i].iter().filter(|p| &p.label == label).count();
    other.iter().filter(|p| &p.label == label).nth(nth)
}

fn difference(path: &[String], kind: Kind, index: usize, dotty: String, ours: String) -> Difference {
    Difference { path: path.to_vec(), kind, index, dotty, ours }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Part, compare};

    fn class(parts: Vec<Part>) -> Part {
        Part { label: "class A".into(), entries: vec!["flags 0x0021".into()], parts }
    }

    #[test]
    fn reports_entries_absent_parts_and_order() {
        let m = |label: &str, code: &[&str]| Part {
            label: label.into(),
            entries: Vec::new(),
            parts: vec![Part::with("Code", code.iter().map(|&s| s.into()).collect())],
        };
        let dotty = class(vec![m("method f()V", &["0: iload_1", "1: return"]), m("method g()V", &[])]);
        let ours = class(vec![m("method h()V", &[]), m("method f()V", &["0: iload_2", "1: return"])]);
        let mut out = Vec::new();
        compare(&dotty, &ours, &mut Vec::new(), &mut out);

        let shown: Vec<_> =
            out.iter().map(|d| format!("{}: {} | {}", d.location(), d.dotty, d.ours)).collect();
        assert_eq!(
            shown,
            [
                "method f()V: Code[0]: 0: iload_1 | 0: iload_2",
                "method g()V: method g()V | -",
                "method h()V: - | method h()V",
            ]
        );

        let reordered = class(vec![m("method g()V", &[]), m("method f()V", &["0: iload_1", "1: return"])]);
        out.clear();
        compare(&dotty, &reordered, &mut Vec::new(), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].kind, out[0].location()), (Kind::Order, "order".to_owned()));
    }
}

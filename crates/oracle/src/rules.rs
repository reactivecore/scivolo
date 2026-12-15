//! The equivalence rules: the differences from dotty's output accepted, each with its case of
//! CLAUDE.md's "Differences from dotty" and where it is decided.

use crate::tree::{Difference, Kind};

/// An accepted difference: its name, case (1: hard to avoid and does not matter, 2: provably
/// better and equivalent, 3: a dotty bug), the issue, ADR or `docs/upstream-bugs.md` entry that
/// decides it, and the differences it explains.
pub struct Rule {
    pub name: &'static str,
    pub case: u8,
    pub reference: &'static str,
    pub explains: fn(&Difference) -> bool,
}

/// The rule that explains class files whose bytes differ but whose trees are equal.
pub const POOL_LAYOUT: Rule = Rule {
    name: "pool-layout",
    case: 1,
    reference: "#736: the constant pool's order, its indexes and unused entries",
    explains: |_| true,
};

/// The rules for class files.
pub const CLASS_RULES: &[Rule] = &[Rule {
    name: "tasty-uuid",
    case: 1,
    reference: "#736: the `TASTY` attribute holds the TASTy file's UUID, compared by `just jvm-tasty`",
    explains: |d| {
        d.path == [TASTY]
            && d.kind == Kind::Entry
            && d.index == 1
            && d.dotty.len() == UUID_HEX
            && d.ours.len() == UUID_HEX
    },
}];

/// The name of the class attribute that holds the UUID of the class's TASTy file.
const TASTY: &str = "TASTY";

/// The length of a UUID of 16 bytes in hex, as an undecoded attribute shows it.
const UUID_HEX: usize = 32;

/// Finds the first rule of `rules` that explains `d`.
pub fn explain<'a>(rules: &'a [Rule], d: &Difference) -> Option<&'a Rule> {
    rules.iter().find(|r| (r.explains)(d))
}

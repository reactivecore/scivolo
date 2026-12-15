//! The equivalence rules: the differences from dotty's output accepted, each with its case of
//! CLAUDE.md's "Differences from dotty" and where it is decided.

use crate::tree::Difference;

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
    explains: |d| d.under("TASTY"),
}];

/// Finds the first rule of `rules` that explains `d`.
pub fn explain<'a>(rules: &'a [Rule], d: &Difference) -> Option<&'a Rule> {
    rules.iter().find(|r| (r.explains)(d))
}

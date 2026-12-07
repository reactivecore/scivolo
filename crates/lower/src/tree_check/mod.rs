// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TreeChecker.scala
//! A check of the lowered trees of a unit in tests (dotty's `TreeChecker`).

mod owners;
mod parents;

use syntax::ast::Span;
use tasty::Universe;
use typer::tpd::{TNodeId, Tpd};

/// A tree that breaks a rule of the checker.
#[derive(Debug, PartialEq)]
pub struct Finding {
    pub at: Span,
    pub what: String,
}

/// The checker of one unit: the trees and symbols it reads and the findings so far.
struct TreeChecker<'a> {
    tpd: &'a Tpd,
    u: &'a Universe,
    findings: Vec<Finding>,
}

/// Checks the trees under `root` of unit owner `unit_owner` against dotty's `TreeChecker` rules:
/// no tree has two parents, and each definition in a statement list is owned by the definition
/// it is in or a value that one is in (`checkOwner`); returns what breaks them.
pub fn check(tpd: &Tpd, u: &Universe, root: TNodeId, unit_owner: tasty::SymbolId) -> Vec<Finding> {
    let mut checker = TreeChecker { tpd, u, findings: Vec::new() };
    owners::check(&mut checker, root, unit_owner);
    parents::check(&mut checker, root);
    checker.findings
}

/// Refuses unit `root` of `l` under `Config::check_trees` if `check` finds a tree, at the first one, naming
/// the first `SHOWN_FINDINGS` different findings.
pub fn refuse(l: &crate::Lower, root: TNodeId, unit_owner: tasty::SymbolId) -> crate::Result<()> {
    if !l.options.check_trees {
        return Ok(());
    }
    let findings = check(l.tpd, l.u, root, unit_owner);
    let Some(first) = findings.first() else { return Ok(()) };
    let mut shown: Vec<&str> = Vec::new();
    for f in &findings {
        if shown.len() < SHOWN_FINDINGS && !shown.contains(&f.what.as_str()) {
            shown.push(&f.what);
        }
    }
    crate::unsupported(first.at, format!("{MALFORMED}{}", shown.join("; ")))
}

/// How many findings the refusal of a unit names.
const SHOWN_FINDINGS: usize = 8;

/// The start of the refusal of a unit whose lowered trees break a rule of the checker, after
/// "the lowering does not support".
const MALFORMED: &str = "trees the tree checker finds: ";

impl TreeChecker<'_> {
    /// Names the kind of tree `t`, as `ValDef`.
    fn kind(&self, t: TNodeId) -> String {
        let shown = format!("{:?}", self.tpd.tree(t));
        shown.split([' ', '{', '(']).next().unwrap_or_default().to_owned()
    }

    /// Names the kind of tree `t` and its symbol, as `Select toString`.
    fn described(&self, t: TNodeId) -> String {
        match self.tpd.sym(t) {
            Some(s) => format!("{} {}", self.kind(t), self.u.symbol(s).name),
            None => self.kind(t),
        }
    }

    fn report(&mut self, t: TNodeId, what: String) {
        self.findings.push(Finding { at: self.tpd.span(t), what });
    }
}

#[cfg(test)]
mod tests;

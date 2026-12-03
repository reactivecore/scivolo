// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ImportSuggestions.scala

mod fits;
mod roots;

use super::super::Typer;
use super::candidates::{Candidate, implicit_members};
use crate::ctx::Ctx;
use fits::Fit;
use syntax::ast::Span;
use tasty::tags::GIVEN;
use tasty::{Kind, SymbolId, TypeId};

/// How many candidates the suggestions try with their own implicit arguments at most; dotty
/// bounds them by time instead (`-Ximport-suggestion-timeout`).
const MAX_DEEP_TESTS: usize = 16;

/// Finds the imports dotty's message of a missing implicit argument suggests (its
/// `ImportSuggestions`), as `import sg.OFr.fromWr` for a missing `OWr[Int]` where object `OFr`
/// of an imported package has `implicit def fromWr[T](implicit w: Wr[T]): OFr[T]`. Its methods
/// take the typer (ADR 0113).
pub struct ImportSuggestions {
    /// The type searched for, fully defined.
    formal: TypeId,
    /// The class of `formal`.
    class: SymbolId,
    at: Span,
    ctx: Ctx,
    /// The implicits the search saw, of the context and of the implicit scope of `formal`.
    seen: Vec<SymbolId>,
}

impl Typer<'_> {
    /// Determines the addendum dotty's message of a missing argument of type `formal`, of class
    /// `class`, searched at `at` in `ctx`, gets from its import suggestions (dotty's
    /// `importSuggestionAddendum`), `""` for none: the members of objects of the enclosing
    /// classes and packages, of the unit's packages, of imported paths, of the `scala` package
    /// and of the packages of `class`, not among the implicits `seen`, whose type fits; those whose
    /// implicit arguments fit too if there are, else the others. `None` where dotty's answer may
    /// differ: a candidate in an object dotty may not have loaded, not static, inline or a macro;
    /// a given of an imported object that dotty's message names instead; more than
    /// `MAX_DEEP_TESTS` candidates; two suggestions, which dotty orders by specificity; a test
    /// refused.
    pub fn import_suggestion_addendum(
        &mut self,
        (formal, class): (TypeId, SymbolId),
        (at, ctx): (Span, Ctx),
        seen: Vec<SymbolId>,
    ) -> Option<String> {
        ImportSuggestions { formal, class, at, ctx, seen }.addendum(self)
    }
}

impl ImportSuggestions {
    fn addendum(&self, t: &mut Typer<'_>) -> Option<String> {
        for c in self.import_sources(t)? {
            for sym in implicit_members(t, c, true) {
                if t.u.symbol(sym).flags.has(GIVEN) && self.may_fit(t, sym) {
                    return None;
                }
            }
        }
        let (mut full, mut head) = (Vec::new(), Vec::new());
        for root in self.roots(t)? {
            for sym in implicit_members(t, root.class, true) {
                if !self.may_fit(t, sym) {
                    continue;
                }
                let prefix = root.prefix.filter(|_| root.certain)?;
                match self.fit(t, Candidate { sym, prefix: Some(prefix) })? {
                    Fit::Full => full.push(sym),
                    Fit::Head => head.push(sym),
                    Fit::No => {}
                }
                if full.len() + head.len() > MAX_DEEP_TESTS {
                    return None;
                }
            }
        }
        let (refs, help) = match full.is_empty() {
            true => (head, "make progress towards fixing"),
            false => (full, "fix"),
        };
        let mut shown = refs.into_iter().map(|s| shown_ref(t, s)).collect::<Option<Vec<String>>>()?;
        shown.sort();
        shown.dedup();
        match &shown[..] {
            [] => Some(String::new()),
            [one] => {
                Some(format!("\n\nThe following import might {help} the problem:\n\n  import {one}\n\n"))
            }
            _ => None,
        }
    }

    /// Whether implicit `sym`, not seen by the search, may supply the type searched for.
    fn may_fit(&self, t: &mut Typer<'_>, sym: SymbolId) -> bool {
        !self.seen.contains(&sym) && !t.cannot_supply(sym, self.class, self.formal, true)
    }
}

/// `sym`, a member of a static object, as dotty's `showRef` shows it: `sg.OFr.fromWr`; `None` if
/// a name on the path needs backquotes or names a package object.
fn shown_ref(t: &mut Typer<'_>, sym: SymbolId) -> Option<String> {
    let mut parts = vec![t.u.symbol(sym).name.clone()];
    let mut owner = t.u.symbol(sym).owner;
    while let Some(o) = owner.filter(|&o| t.u.symbol(o).kind != Kind::Package) {
        let module = t.u.source_module(o)?;
        parts.push(t.u.symbol(module).name.clone());
        owner = t.u.symbol(o).owner;
    }
    let package = owner.map(|p| t.u.full_name(p)).unwrap_or_default();
    if !matches!(package.as_str(), "" | names::nme::EMPTY_PACKAGE) {
        parts.push(package);
    }
    parts.reverse();
    let plain = |p: &String| {
        p.split('.').all(|n| {
            n.starts_with(|c: char| c.is_alphabetic() || c == '_')
                && n.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    };
    (parts.iter().all(plain) && !parts.iter().any(|p| p == "package")).then(|| parts.join("."))
}

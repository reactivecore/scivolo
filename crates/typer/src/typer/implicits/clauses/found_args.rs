// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/printing/RefinedPrinter.scala
//! A candidate of a failed implicit search applied to its implicit arguments, as dotty's
//! `MissingImplicitArgument` shows it after `I found:` (`implicitArgs`): the arguments found, the
//! first missing or ambiguous one, `???` for the rest.

use super::super::super::Typer;
use super::super::search::AMBIGUOUS;
use super::failed_expansions::unexpanded_candidate;
use super::found_candidate::{AppliedCandidate, static_path};
use super::found_tree::negated_given_exists;
use super::laid_text::{PAGE_WIDTH, Text, joined, tree};
use super::missing_given::candidate_shown;
use crate::ctx::Ctx;
use syntax::ast::Span;
use tasty::tags::MACRO;
use tasty::{SymbolId, Type, TypeId, TypeVars};

/// How deep the tree shows candidates applied to the arguments of candidates.
const MAX_SHOWN_DEPTH: usize = 4;
/// The columns dotty's layout may take from a type or path for each level of the tree.
const COLUMNS_PER_LEVEL: usize = 4;
/// The text around the type of a failed search's tree, `summon[T]`, whose length counts.
const SUMMON: &str = "summon[]";

/// A candidate applied to its implicit arguments, one of which fails.
pub struct FailedTree {
    /// The tree as dotty's printer makes it.
    pub text: Text,
    /// Why the failing argument fails, as dotty shows it after `But`.
    pub reason: String,
    /// How many nodes the tree has (dotty's `treeSize`).
    pub size: usize,
}

impl FailedTree {
    /// Shows the tree as dotty's message does after `I found:`, its lines after the first
    /// indented as the message's.
    pub fn shown(&self) -> String {
        self.text.laid_out(PAGE_WIDTH).replace('\n', "\n    ")
    }
}

/// Where the arguments are searched: in `ctx` at `at`; a `NotGiven[X]` counts as missing where an
/// `X` exists at `negation_at`.
#[derive(Clone, Copy)]
pub struct ArgSite {
    pub ctx: Ctx,
    pub at: Span,
    pub negation_at: Option<Span>,
}

/// An implicit argument as the tree shows it.
enum Arg {
    Supplied(Text),
    Failed(FailedTree),
}

/// Applies candidate `s`, shown as `path`, for `formal` (`Typer::applied_candidate`) to its
/// implicit arguments as dotty searches them at `site`: each found by the one implicit that may
/// supply it, a value, or applied in turn, until one no implicit supplies, two values supply
/// alike or whose candidate fails; `???` for the rest. `None` where no argument fails or dotty's
/// search or printer may go otherwise.
pub fn failed_candidate(
    t: &mut Typer<'_>,
    path: &str,
    (s, formal): (SymbolId, TypeId),
    site: ArgSite,
    depth: usize,
) -> Option<FailedTree> {
    if depth > MAX_SHOWN_DEPTH {
        return None;
    }
    let mark = t.constraint.mark();
    let applied = t.applied_candidate(s, formal);
    let failed = applied.and_then(|a| applied_tree(t, path, a, site, depth));
    t.constraint.rollback(mark);
    failed
}

/// The tree of candidate `path` applied as `a`, as `failed_candidate` makes it.
fn applied_tree(
    t: &mut Typer<'_>,
    path: &str,
    a: AppliedCandidate,
    site: ArgSite,
    depth: usize,
) -> Option<FailedTree> {
    let targs = a.targs.iter().map(|&x| atom(t, x, depth)).collect::<Option<Vec<_>>>()?;
    let mut size = 2 + if targs.is_empty() { 0 } else { 1 + targs.len() };
    let params: Vec<TypeId> = std::iter::once(a.first).chain(a.rest).collect();
    let (mut args, mut reason) = (Vec::new(), None);
    for (i, &declared) in params.iter().enumerate() {
        let p = t.zonk(declared);
        if reason.is_some() {
            if matches!(t.u.ty(declared), Type::TypeRef(..) | Type::TermRef(..) | Type::Sym(..)) {
                return None;
            }
            args.push(Text::from("???"));
            size += 1;
            continue;
        }
        match arg(t, p, site, depth, i + 1 == params.len())? {
            Arg::Supplied(text) => {
                args.push(text);
                size += 1;
            }
            Arg::Failed(f) => {
                args.push(f.text);
                size += f.size;
                reason = Some(f.reason);
            }
        }
    }

    let fun = match targs.is_empty() {
        true => Text::from(path),
        false => tree(vec![path.into(), "[".into(), joined(targs, ", "), "]".into()]),
    };
    let text = tree(vec![fun, "(".into(), joined(args, ", "), ")".into()]);
    Some(FailedTree { text, reason: reason?, size })
}

/// Implicit argument `p` as dotty's search finds it at `site`, the `last` argument of its
/// candidate.
fn arg(t: &mut Typer<'_>, p: TypeId, site: ArgSite, depth: usize, last: bool) -> Option<Arg> {
    if !t.is_fully_defined(p) || t.u.by_name(p).is_some() {
        return None;
    }
    let suppliers = t.suppliers_of(p, site.ctx);
    if negated_given_exists(t, p, site.negation_at, site.ctx)
        || suppliers.as_ref().is_some_and(|s| s.is_empty())
    {
        let shown = t.message_text(p).filter(|s| unsplit(s.len() + SUMMON.len(), depth))?;
        let reason = format!("no implicit values were found that match type {shown}");
        return Some(Arg::Failed(failure_ident("/* missing */", &shown, reason)));
    }
    let suppliers = suppliers?;
    if suppliers.convertible || suppliers.suggested || !suppliers.bounded.is_empty() {
        return None;
    }
    match suppliers.found[..] {
        [(s, true)] => supplied(t, s, p, site, depth),
        [_, _] if last && suppliers.found.iter().all(|&(_, seen)| seen) => ambiguous(t, p, site, depth),
        _ => None,
    }
}

/// Argument `p` supplied by `s`, the one implicit that may supply it: `s` if a value of `p`'s
/// type, else `s` applied, which fails; a macro whose expansion failed shows as its erroneous
/// result, `??? :T`.
fn supplied(t: &mut Typer<'_>, s: SymbolId, p: TypeId, site: ArgSite, depth: usize) -> Option<Arg> {
    let path = static_path(t, s).filter(|p| unsplit(p.len(), depth))?;
    if let Some(failed) = unexpanded_candidate(t, &path, (s, p)) {
        if !t.u.symbol(s).flags.has(MACRO) {
            return None;
        }
        let text = format!("??? :{}", t.message_text(p)?);
        return Some(Arg::Failed(FailedTree { text: text.as_str().into(), ..failed }));
    }
    let info = t.u.info(s);
    if t.u.poly(info).is_some() || t.u.method(info).is_some() {
        return failed_candidate(t, &path, (s, p), site, depth + 1).map(Arg::Failed);
    }
    let mark = t.constraint.mark();
    let fits = t.conforms(info, p);
    t.constraint.rollback(mark);
    fits.then(|| Arg::Supplied(path.as_str().into()))
}

/// Argument `p` that two implicits supply alike, as dotty's search at `site` finds them (dotty's
/// `AmbiguousImplicits`).
fn ambiguous(t: &mut Typer<'_>, p: TypeId, site: ArgSite, depth: usize) -> Option<Arg> {
    if !t.history.open.is_empty() {
        return None;
    }
    let mark = t.constraint.mark();
    let found = t.implicit_arg(p, site.at, site.ctx, 0);
    t.constraint.rollback(mark);
    let pair = t.history.ambiguity.take();
    let (a, b) = pair.filter(|_| found == Err(AMBIGUOUS))?;
    let (a, b) = (candidate_shown(t, a.sym)?, candidate_shown(t, b.sym)?);
    let shown = t.message_text(p).filter(|s| unsplit(s.len() + SUMMON.len(), depth))?;
    let reason = format!("both {a} and {b} match type {shown}");
    (a != b)
        .then(|| Arg::Failed(failure_ident(&format!("/* ambiguous: {reason} */"), &shown, reason.clone())))
}

/// The tree of a failed search of type `shown` (dotty's `SearchFailureIdent`).
fn failure_ident(explanation: &str, shown: &str, reason: String) -> FailedTree {
    let summon = tree(vec!["summon[".into(), shown.into(), "]".into()]);
    FailedTree { text: tree(vec![explanation.into(), summon]), reason, size: 1 }
}

/// Type `x` as a part of the tree at `depth` that dotty's layout does not split.
fn atom(t: &mut Typer<'_>, x: TypeId, depth: usize) -> Option<Text> {
    let shown = t.message_text(x).filter(|s| unsplit(s.len(), depth))?;
    Some(shown.as_str().into())
}

/// Whether dotty's layout surely keeps a type or path of `len` characters at `depth` on one line.
fn unsplit(len: usize, depth: usize) -> bool {
    len + COLUMNS_PER_LEVEL * (depth + 1) <= PAGE_WIDTH
}

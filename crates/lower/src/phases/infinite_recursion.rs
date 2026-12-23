// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TailRec.scala

use super::first_transform::{is_literal, is_pure};
use crate::Lower;
use syntax::ast::constant::Constant;
use syntax::diag::{Diagnostic, Diagnostics};
use tasty::SymbolId;
use tasty::tags::MUTABLE;
use typer::tpd::{TNodeId, Tree};

/// The warning on a method that calls itself with the arguments it got.
const INFINITE_RECURSIVE_CALL: &str = "Infinite recursive call";

/// Warns at method definition `def` if `rhs`, its body with its tail calls rewritten to jump to
/// `label` after assigning the variables `vars`, is such a jump after assigning them only
/// themselves, pure paths and literals, as the bodies of `def f: Int = f` and of
/// `def f(x: Int, y: Int): Int = f(y, x)` (dotty's `isInfiniteRecCall`).
pub fn check(l: &mut Lower, def: TNodeId, rhs: TNodeId, label: SymbolId, vars: &[SymbolId]) {
    if !jumps_back(l, rhs, label, vars) {
        return;
    }
    let at = l.tpd.span(def);
    if at.exists() {
        l.warnings.warning_at(at.start(), at.end(), at.point(), INFINITE_RECURSIVE_CALL);
    }
}

/// Drops from `lowered` each `Infinite recursive call` whose definition overlaps a diagnostic of
/// `earlier`, the typer's, which dotty's reporter reports first and which hides it
/// (`UniqueMessagePositions`), as an unused private method's warning at its name.
pub fn drop_hidden(earlier: &Diagnostics, lowered: &mut Diagnostics) {
    let overlaps = |d: &Diagnostic| {
        earlier.items.iter().any(|e| e.offset.is_some() && e.start <= d.end && d.start <= e.end)
    };
    lowered.items.retain(|d| d.message != INFINITE_RECURSIVE_CALL || !overlaps(d));
}

fn jumps_back(l: &Lower, t: TNodeId, label: SymbolId, vars: &[SymbolId]) -> bool {
    match *l.tpd.tree(t) {
        Tree::Typed { expr, .. } => jumps_back(l, expr, label, vars),
        Tree::Return { expr, from } => {
            l.tpd.sym(from) == Some(label)
                && matches!(l.tpd.tree(expr), Tree::Literal { value: Constant::Unit })
        }
        Tree::Block { stats, expr } => {
            l.tpd.items(stats).iter().all(|&s| is_tail_arg_or_pure(l, s, vars))
                && jumps_back(l, expr, label, vars)
        }
        _ => false,
    }
}

/// Whether `t` is a variable of `vars`, a pure path or a literal, or the definition of a value or
/// an assignment of one of `vars` to such a tree (dotty's `tailArgOrPureExpr`).
fn is_tail_arg_or_pure(l: &Lower, t: TNodeId, vars: &[SymbolId]) -> bool {
    let is_var = |t: TNodeId| l.tpd.sym(t).is_some_and(|s| vars.contains(&s));
    match *l.tpd.tree(t) {
        Tree::ValDef { rhs: Some(rhs), .. }
            if l.tpd.sym(t).is_some_and(|s| !l.u.symbol(s).flags.has(MUTABLE)) =>
        {
            is_tail_arg_or_pure(l, rhs, vars)
        }
        Tree::Assign { lhs, rhs } => is_var(lhs) && is_tail_arg_or_pure(l, rhs, vars),
        Tree::Ident { .. } if is_var(t) => true,
        _ => is_pure(l, t) || is_literal(l, t),
    }
}

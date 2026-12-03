// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Bridges.scala
//! The bridges that would clash with the member they forward to (dotty's
//! `Bridges.addBridgeIfNeeded`).

use super::super::Typer;
use super::name_clashes::at_run_time;
use super::{OverrideChecks, overridable};
use syntax::ast::Span;
use tasty::{Erased, Kind, SymbolId};

impl OverrideChecks {
    /// Reports each concrete method of `own`, the declarations of a class that is not a trait,
    /// that overrides a method of the same erased signature but another erasure of a value class,
    /// whose bridge would clash with it, as `def produce = new X(null)` of
    /// `class XProducer extends Producer[X]` over `def produce: T` with
    /// `class X(val underlying: Object) extends AnyVal` (dotty's `Bridges.addBridgeIfNeeded`).
    pub fn bridge_clashes(&self, t: &mut Typer<'_>, own: &[SymbolId]) {
        if t.u.is_trait(self.cls) {
            return;
        }
        for &d in own {
            if t.u.symbol(d).kind != Kind::Def || !at_run_time(t.u, d) || !t.is_concrete(d) {
                continue;
            }
            let name = t.u.symbol(d).name.clone();
            let clashing = self.bases.iter().find_map(|&b| {
                let candidates = overridable(t.u, b, &name);
                candidates
                    .into_iter()
                    .find(|&m| t.u.symbol(m).kind == Kind::Def && bridge_clashes(t, self, d, m))
            });
            let Some(m) = clashing else { continue };
            let text = format!(
                "bridge generated for member {}\nwhich overrides {}\nclashes with definition of the member \
                 itself; both have the same erased type.",
                described(t, d),
                described(t, m)
            );
            let at = clash_point(t, d).unwrap_or(self.span);
            t.refchecks_errors.push((at, text.into()));
        }
    }
}

/// Whether `d` overrides `m` with the same erased signature but another erasure, which a bridge
/// from `m`'s erasure to `d`'s would need.
fn bridge_clashes(t: &mut Typer<'_>, checks: &OverrideChecks, d: SymbolId, m: SymbolId) -> bool {
    t.complete(m);
    if !t.same_member(checks.site, d, m) {
        return false;
    }
    t.complete_erased_classes(d);
    t.complete_erased_classes(m);
    let (dm, mm) = (t.u.erased_method_value(d), t.u.erased_method_value(m));
    dm != mm && unboxed(dm) == unboxed(mm)
}

/// The erasure of a method with its value classes' values as their underlying values.
fn unboxed((params, result): (Vec<Erased>, Erased)) -> (Vec<Erased>, Erased) {
    (params.into_iter().map(Erased::full).collect(), result.full())
}

/// Shows method `s` with its type and owner, as `method produce: X in class XProducer`.
fn described(t: &mut Typer<'_>, s: SymbolId) -> String {
    let info = t.u.info(s);
    let shown = t.u.show_user(info);
    let typed = match t.u.param_clauses(info).is_empty() {
        true => format!(": {shown}"),
        false => shown,
    };
    let owner = t.u.symbol(s).owner.map(|o| t.syms.described(t.u, o)).unwrap_or_default();
    format!("{}{typed} in {owner}", t.syms.described(t.u, s))
}

/// The point of the name of declaration `d`'s definition.
fn clash_point(t: &Typer<'_>, d: SymbolId) -> Option<Span> {
    let point = t.ast.span(*t.syms.def_trees.get(&d)?).point();
    Some(Span::new(point, point, point))
}

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Bridges.scala
//! The bridges that would clash with the member they forward to (dotty's
//! `Bridges.addBridgeIfNeeded`).

use super::super::Typer;
use super::context_result_clashes::ComparedPairs;
use super::name_clashes::at_run_time;
use super::{OverrideChecks, overridable};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::{Erased, Kind, SymbolId};

impl OverrideChecks {
    /// Reports each concrete method of a class that is not a trait, declared in it or inherited,
    /// that overrides a method of the same erased signature but another erasure of a value class
    /// where the superclass does not derive from both owners, whose bridge would clash with it, as
    /// `def produce = new X(null)` of `class XProducer extends Producer[X]` over
    /// `def produce: T` with `class X(val underlying: Object) extends AnyVal`, also through
    /// `trait PX extends Producer[X] { def produce = new X(null) }; class R extends PX`
    /// (dotty's `Bridges.addBridgeIfNeeded`, at the class for an inherited method); of the pairs
    /// among `compared`.
    pub fn bridge_clashes(&self, t: &mut Typer<'_>, own: &[SymbolId], compared: &mut ComparedPairs) {
        if t.u.is_trait(self.cls) {
            return;
        }
        let pairs = BridgePairs::new(t, self);
        for &d in own {
            if let Some(m) = pairs.clash(t, self, (d, 0), compared) {
                let at = clash_point(t, d).unwrap_or(self.span);
                report(t, at, d, m);
            }
        }

        for p in 1..pairs.owners.len() {
            for d in t.u.symbol(pairs.owners[p]).decls.clone() {
                let new_name = pairs.fresh[p] || pairs.fresh_names.contains(&t.u.symbol(d).name);
                if !new_name {
                    continue;
                }
                let Some(m) = pairs.clash(t, self, (d, p), compared) else { continue };
                if !pairs.overridden_before(t, self, d, p) {
                    let at = clash_point(t, self.cls).unwrap_or(self.span);
                    report(t, at, d, m);
                }
            }
        }
    }
}

/// The class and its bases as dotty's `Bridges` pairs their methods: a concrete method
/// overrides the methods of later bases and the abstract ones of earlier bases, unless the
/// superclass derives from both owners.
struct BridgePairs {
    /// The class, then its bases, nearest first.
    owners: Vec<SymbolId>,
    /// Whether the owner at each index is one the superclass does not derive from.
    fresh: Vec<bool>,
    /// The names of the term members of the owners the superclass does not derive from.
    fresh_names: FxHashSet<String>,
}

impl BridgePairs {
    fn new(t: &mut Typer<'_>, checks: &OverrideChecks) -> Self {
        let superclass = superclass(t, checks.cls);
        let owners: Vec<SymbolId> = std::iter::once(checks.cls).chain(checks.bases.iter().copied()).collect();
        let fresh: Vec<bool> = owners
            .iter()
            .map(|&o| o == checks.cls || superclass.is_none_or(|s| !t.u.derives_from(s, o)))
            .collect();
        let fresh_names = (owners.iter().zip(&fresh))
            .filter(|&(_, &f)| f)
            .flat_map(|(&o, _)| t.u.symbol(o).decls.clone())
            .filter(|&d| t.u.symbol(d).is_term_member())
            .map(|d| t.u.symbol(d).name.clone())
            .collect();
        BridgePairs { owners, fresh, fresh_names }
    }

    /// The method that concrete method `d` of the owner at index `p` overrides with a clashing
    /// bridge.
    fn clash(
        &self,
        t: &mut Typer<'_>,
        checks: &OverrideChecks,
        (d, p): (SymbolId, usize),
        compared: &mut ComparedPairs,
    ) -> Option<SymbolId> {
        if t.u.symbol(d).kind != Kind::Def || !at_run_time(t.u, d) || !t.is_concrete(d) {
            return None;
        }
        let name = t.u.symbol(d).name.clone();
        (0..self.owners.len()).filter(|&q| q != p && (self.fresh[p] || self.fresh[q])).find_map(|q| {
            let candidates = overridable(t.u, self.owners[q], &name);
            candidates.into_iter().find(|&m| {
                t.u.symbol(m).kind == Kind::Def
                    && (q > p || !t.is_concrete(m))
                    && bridge_clashes(t, checks, (d, m), compared)
            })
        })
    }

    /// Whether a concrete method of an owner before index `p` overrides `d`.
    fn overridden_before(&self, t: &mut Typer<'_>, checks: &OverrideChecks, d: SymbolId, p: usize) -> bool {
        let name = t.u.symbol(d).name.clone();
        self.owners[..p].iter().any(|&o| {
            let candidates = overridable(t.u, o, &name);
            candidates.into_iter().any(|e| t.is_concrete(e) && t.same_member(checks.site, e, d))
        })
    }
}

/// Reports the bridge of `d` over `m` clashing with `d`, at `at`.
fn report(t: &mut Typer<'_>, at: Span, d: SymbolId, m: SymbolId) {
    let text = format!(
        "bridge generated for member {}\nwhich overrides {}\nclashes with definition of the member \
         itself; both have the same erased type.",
        described(t, d),
        described(t, m)
    );
    t.refchecks_error(at, text);
}

/// The superclass of class `cls`, none when its first parent is a trait.
fn superclass(t: &mut Typer<'_>, cls: SymbolId) -> Option<SymbolId> {
    let first = t.u.parents(cls).first().copied()?;
    t.u.class_symbol(first).filter(|&c| !t.u.is_trait(c))
}

/// Whether `d` overrides `m` with the same erased signature but another erasure, which a bridge
/// from `m`'s erasure to `d`'s would need.
fn bridge_clashes(
    t: &mut Typer<'_>,
    checks: &OverrideChecks,
    (d, m): (SymbolId, SymbolId),
    compared: &mut ComparedPairs,
) -> bool {
    t.complete(m);
    t.complete_erased_classes(d);
    t.complete_erased_classes(m);
    if !compared.contain(t, d, m) || !compared.same_name(t, d, m) {
        return false;
    }
    let (dm, mm) = (compared.value_erasure(t, d), compared.value_erasure(t, m));
    dm != mm && unboxed(dm) == unboxed(mm) && t.same_member(checks.site, d, m)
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

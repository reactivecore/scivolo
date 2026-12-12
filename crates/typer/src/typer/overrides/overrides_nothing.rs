// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkAllOverrides` step 4, a member with an `override` modifier overrides some member,
//! where no base member matches it without differing in a repeated parameter.

use super::super::Typer;
use super::{OverrideChecks, overridable};
use names::nme;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::SymbolId;

impl OverrideChecks {
    /// Reports each member of the class with an `override` modifier that overrides nothing in its
    /// base classes or those of its self type at its name, as `override def g = 1` where no base
    /// class has a `g`: dotty's `OverridesNothing` (E037), or `OverridesNothingButNameExists`
    /// (E038) where a base class has a member of that name; noted for `report_refchecks_errors`.
    pub fn report_overrides_nothing(&self, t: &mut Typer<'_>) {
        let mut bases = self.bases.clone();
        bases.extend(t.u.self_type_bases(self.cls));
        bases.retain(|&b| b != self.cls);
        let own: Vec<SymbolId> = t.u.symbol(self.cls).decls.clone();
        for d in own {
            let flags = t.syms.flags.get(&d).copied().unwrap_or_default();
            let marked = flags.is(f::OVERRIDE) || flags.is(f::ABS_OVERRIDE);
            if marked && !flags.is(f::SYNTHETIC) && self.matches_nothing(t, &bases, d) {
                let msg = self.overrides_nothing_message(t, &bases, d);
                let point =
                    t.syms.def_trees.get(&d).map_or(self.span.point(), |&tree| t.ast.span(tree).point());
                t.refchecks_error(Span::new(point, point, point), msg);
            }
        }
    }

    /// Whether member `d` of the class matches no member of `bases`; a `getClass` of a primitive
    /// value class matches `Any`'s.
    fn matches_nothing(&self, t: &mut Typer<'_>, bases: &[SymbolId], d: SymbolId) -> bool {
        let name = t.u.symbol(d).name.clone();
        if !t.u.symbol(d).kind.is_term() {
            return !bases.iter().any(|&b| {
                t.u.symbol(b).decls.iter().any(|&m| {
                    let s = t.u.symbol(m);
                    s.name == name && !s.kind.is_term() && !s.is_private()
                })
            });
        }
        let named: Vec<SymbolId> = bases.iter().flat_map(|&b| overridable(t.u, b, &name)).collect();
        let site = self.matching_site(t);
        let nothing = named.into_iter().all(|m| {
            t.complete(m);
            !t.same_member(site, d, m) || incompatible_repeated_param(t, d, m)
        });
        nothing && !(name == nme::GET_CLASS && t.u.is_primitive_value_class(self.cls))
    }

    /// Dotty's message for member `d` of the class overriding nothing in `bases`: E038 if a
    /// member of its name is inherited, not overridden by a declaration of the class (dotty's
    /// `clazz.info.member(name)` alternatives of other owners), saying whether one has its target
    /// name, else E037.
    fn overrides_nothing_message(&self, t: &mut Typer<'_>, bases: &[SymbolId], d: SymbolId) -> Message {
        let (name, is_term) = (t.u.symbol(d).name.clone(), t.u.symbol(d).kind.is_term());
        let named: Vec<SymbolId> = match is_term {
            true => bases.iter().flat_map(|&b| overridable(t.u, b, &name)).collect(),
            false => Vec::new(),
        };
        let site = self.matching_site(t);
        let own: Vec<SymbolId> =
            t.u.symbol(self.cls)
                .decls
                .iter()
                .copied()
                .filter(|&e| e != d && t.u.symbol(e).name == name)
                .collect();
        let inherited: Vec<SymbolId> =
            named.into_iter().filter(|&m| !own.iter().any(|&e| t.same_member(site, e, m))).collect();
        let described = t.syms.described(t.u, d);
        let (code, text) = if inherited.is_empty() {
            (ErrorMessageId::OverridesNothing, format!("{described} overrides nothing"))
        } else {
            let run_name = t.u.symbol(d).run_name();
            let same_target = inherited.iter().any(|&m| t.u.symbol(m).run_name() == run_name);
            let what = if same_target { "signature" } else { "target name" };
            (
                ErrorMessageId::OverridesNothingButNameExists,
                format!("{described} has a different {what} than the overridden declaration"),
            )
        };
        Message { text, id: Some(MessageId { code, kind: "Declaration", explained: true }) }
    }
}

/// Whether neither of `a` and `b` is a Java member and in some parameter clause their last
/// parameters differ in being repeated.
fn incompatible_repeated_param(t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
    if t.is_java_member(a) || t.is_java_member(b) {
        return false;
    }
    let (ia, ib) = (t.u.info(a), t.u.info(b));
    let (ca, cb) = (t.u.param_clauses(ia), t.u.param_clauses(ib));
    ca.into_iter().zip(cb).any(|((_, x), (_, y))| match (x.last(), y.last()) {
        (Some(&x), Some(&y)) => t.repeated_param_elem(x).is_some() != t.repeated_param_elem(y).is_some(),
        _ => false,
    })
}

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The space of the values a pattern matches (dotty's `project`).

use super::erase::{erased_extractor_type, wildcard_type};
use super::space::{Covers, Extractor, Prod, Space};
use super::{Exhaustivity, Res, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Typer;
use crate::typer::irrefutable::check::{extractor_result, is_irrefutable_extractor};
use names::nme;
use syntax::ast::constant::Constant;
use tasty::{ANY, NOTHING, Type, TypeId};

/// The classes whose `unapply` tests a value's type, which dotty's `covers` counts as matching
/// every value of that type.
const TYPE_TESTS: [&str; 2] = ["scala.reflect.TypeTest", "scala.reflect.ClassTag"];
/// The result classes of the custom extractors the check models, which may match no value.
const REFUTABLE_RESULTS: [&str; 2] = ["scala.Option", "scala.Boolean"];

impl Exhaustivity {
    /// Projects pattern `pat` to the values it matches (dotty's `project`): a wildcard or variable
    /// to all values, a literal (`null` among them) or a stable identifier to its singleton type, a
    /// typed pattern `x: T` to `T` with wildcard type arguments, alternatives to their union and
    /// an extractor pattern to a product of its arguments; for the reachability check, `null` to
    /// its constant type. Refuses other patterns, `unapplySeq` ones among them, a custom extractor
    /// that `covers` refuses and, if its `unapply` always matches or for the reachability check, an
    /// extension `unapply` or one of an unstable prefix.
    pub fn project(&mut self, t: &mut Typer<'_>, pat: TNodeId) -> Res<Space> {
        self.step()?;
        Ok(match *t.tpd.tree(pat) {
            T::Bind { body, .. } => self.project(t, body)?,
            T::Ident { name } if t.text(name.name) == nme::WILDCARD => {
                Space::Typ(if self.reachability { wildcard_type(t, pat) } else { ANY }, false)
            }
            T::Literal { value: Constant::Null } if self.reachability => {
                Space::Typ(t.u.intern_type(tasty::Type::Constant(tasty::tags::NULLconst, 0)), false)
            }
            T::Literal { .. } => Space::Typ(t.tpd.tpe(pat), false),
            T::Typed { expr, .. } if matches!(t.tpd.tree(expr), T::UnApply { .. }) => {
                self.project_unapply(t, expr, pat)?
            }
            T::UnApply { .. } => self.project_unapply(t, pat, pat)?,
            T::Typed { tpt, .. } => {
                let tpe = t.tpd.tpe(tpt);
                let stripped = t.stripped(tpe);
                let stripped = t.dealiased(stripped);
                if is_raw_class(t, stripped) {
                    return Err(Unsupported);
                }
                Space::Typ(t.erased_pattern_type(stripped, self.wildcard()), false)
            }
            T::Ident { .. } | T::Select { .. } => {
                let tpe = t.tpd.tpe(pat);
                if !t.is_term_ref(tpe) {
                    return Err(Unsupported);
                }
                Space::Typ(tpe, false)
            }
            T::Alternative { trees } => {
                let alts = t.tpd.items(trees).to_vec();
                Space::Or(alts.into_iter().map(|a| self.project(t, a)).collect::<Res<_>>()?)
            }
            _ => return Err(Unsupported),
        })
    }

    /// The type arguments of erased pattern types: for the reachability check dotty's
    /// `WildcardType`, which conforms to every type and every type to it, so that `Pure[?]` is
    /// below `F[A]`, else `?`.
    fn wildcard(&self) -> Type {
        if self.reachability { Type::Wildcard(None) } else { Type::Bounds(NOTHING, ANY) }
    }

    /// Projects extractor pattern `unapply`, typed as `pat`, to a product of its arguments.
    fn project_unapply(&mut self, t: &mut Typer<'_>, unapply: TNodeId, pat: TNodeId) -> Res<Space> {
        let T::UnApply { fun, patterns, .. } = *t.tpd.tree(unapply) else { return Err(Unsupported) };
        let Some(sym) = t.tpd.sym(t.tpd.meth_part(fun)) else { return Err(Unsupported) };
        let owner = t.u.symbol(sym).owner;
        let type_test = owner.is_some_and(|o| TYPE_TESTS.iter().any(|n| t.u.has_full_name(o, n)));
        if t.u.symbol(sym).name != nme::UNAPPLY || type_test {
            return Err(Unsupported);
        }
        let pats = t.tpd.items(patterns).to_vec();
        let covers = covers(t, (fun, sym), pats.len())?;
        let compared = self.reachability || matches!(covers, Covers::Result(_));
        let reference = if compared { Some(stable_reference(t, fun, sym)?) } else { None };
        let stripped = t.stripped(t.tpd.tpe(pat));
        let tpe = if self.reachability {
            let single = t.without_singletons(stripped);
            erased_extractor_type(t, single, false)
        } else {
            t.erased_pattern_type(stripped, self.wildcard())
        };
        let args = pats.into_iter().map(|a| self.project(t, a)).collect::<Res<_>>()?;
        Ok(Space::Prod(Prod { tpe, fun: Extractor { sym, covers, reference }, args }))
    }
}

/// The reference of extractor `fun` with `unapply` method `sym`, which two patterns share only
/// if they call the same `unapply` (dotty's `isSameUnapply`). Refuses an extension method and an
/// `unapply` of an unstable prefix.
fn stable_reference(t: &mut Typer<'_>, fun: TNodeId, sym: tasty::SymbolId) -> Res<TypeId> {
    let fun = t.tpd.meth_part(fun);
    let stable = match *t.tpd.tree(fun) {
        T::Select { qualifier, .. } => t.is_stable_reference(qualifier),
        T::Ident { .. } => true,
        _ => false,
    };
    if !stable || t.u.symbol(sym).flags.has(tasty::tags::EXTENSION) {
        return Err(Unsupported);
    }
    Ok(t.tpd.tpe(fun))
}

/// Determines whether extractor `fun` with `unapply` method `sym` and `n` argument patterns matches
/// every value of its pattern's type. Refuses one that does if its result type depends on the
/// value matched, as `Some[T]` of `def unapply[T](x: T): Some[T]`, and one whose result is
/// neither irrefutable nor an `Option` or a `Boolean`.
fn covers(t: &mut Typer<'_>, (fun, sym): (TNodeId, tasty::SymbolId), n: usize) -> Res<Covers> {
    if is_case_class_unapply(t, sym) {
        return Ok(Covers::CaseClass);
    }
    if !is_irrefutable_extractor(t, fun, n) {
        return if is_refutable_result(t, fun) { Ok(Covers::Partly) } else { Err(Unsupported) };
    }
    let result = extractor_result(t, fun);
    let method = t.tpd.meth_part(fun);
    let info = t.method_info(t.tpd.tpe(method));
    let generic = info.is_none_or(|i| t.u.poly(i).is_some());
    let dependent = t.u.any_part(result, &mut |u, part| u.param_ref(part).is_some());
    if generic || dependent { Err(Unsupported) } else { Ok(Covers::Result(result)) }
}

/// Whether extractor `fun` returns an `Option` or a `Boolean`, which match no value for sure.
fn is_refutable_result(t: &mut Typer<'_>, fun: TNodeId) -> bool {
    let result = extractor_result(t, fun);
    let result = t.u.dealias(result);
    if matches!(t.u.ty(result), tasty::Type::Constant(..)) {
        return false;
    }
    t.u.class_symbol(result).is_some_and(|c| REFUTABLE_RESULTS.iter().any(|n| t.u.has_full_name(c, n)))
}

/// Whether `tpe` names a generic class without type arguments, as `RB` in the library's
/// `case n: RB @unchecked`.
fn is_raw_class(t: &mut Typer<'_>, tpe: TypeId) -> bool {
    let Some((_, cls)) = t.u.sym_ref(tpe) else { return false };
    t.u.is_class(cls) && !t.u.type_params(cls).is_empty()
}

/// Tells whether `unapply` is the synthetic one of a case class's companion.
pub fn is_case_class_unapply(t: &mut Typer<'_>, unapply: tasty::SymbolId) -> bool {
    let owner = t.u.symbol(unapply).owner;
    let class = owner.and_then(|o| t.u.companion_class(o));
    t.u.symbol(unapply).is_synthetic() && class.is_some_and(|c| t.u.symbol(c).is_case())
}

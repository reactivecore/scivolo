// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The space of the values a pattern matches (dotty's `project`).

use super::space::{Extractor, Prod, Space};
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
    /// its constant type. Refuses other patterns, `unapplySeq` ones among them, an extractor whose
    /// `unapply` is irrefutable but not a case class's and, for the reachability check, an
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
                Space::Typ(t.erased_pattern_type(stripped), false)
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
        let irrefutable = is_case_class_unapply(t, sym);
        if !irrefutable && (is_irrefutable_extractor(t, fun, pats.len()) || !is_refutable_result(t, fun)) {
            return Err(Unsupported);
        }
        let reference = if self.reachability { Some(stable_reference(t, fun, sym)?) } else { None };
        let stripped = t.stripped(t.tpd.tpe(pat));
        let tpe = if self.reachability {
            erased_extractor_type(t, stripped, false)
        } else {
            t.erased_pattern_type(stripped)
        };
        let args = pats.into_iter().map(|a| self.project(t, a)).collect::<Res<_>>()?;
        Ok(Space::Prod(Prod { tpe, fun: Extractor { sym, irrefutable, reference }, args }))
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

/// The type of wildcard pattern `pat`, the type of the value it matches (dotty's `project` of an
/// `Ident`); `Any` if it refers to a type a pattern binds.
fn wildcard_type(t: &mut Typer<'_>, pat: TNodeId) -> TypeId {
    let tpe = t.tpd.tpe(pat);
    let tpe = t.stripped(tpe);
    if erased_extractor_type(t, tpe, false) == tpe { tpe } else { ANY }
}

/// Extractor pattern type `tp` with the types the pattern binds as wildcards, inside an array
/// (`in_array`) as their bounds, and refinements as their parents (dotty's `erase` of a `Prod`'s
/// type), as `Some[Boolean]` of `case Some(true)` but `C[?]` of `case C(v)` binding `C[T$1]`.
fn erased_extractor_type(t: &mut Typer<'_>, tp: TypeId, in_array: bool) -> TypeId {
    let wildcard = |t: &mut Typer<'_>| t.u.intern_type(Type::Bounds(NOTHING, ANY));
    let ty = *t.u.ty(tp);
    match ty {
        Type::Applied(tycon, _) if t.is_pattern_bound_ref(tycon) => wildcard(t),
        Type::Applied(tycon, args) => {
            let inner = t.is_array_or_opaque_array(tycon);
            let args = t.u.types_of(args).to_vec();
            let args: Vec<TypeId> = args.into_iter().map(|a| erased_extractor_type(t, a, inner)).collect();
            let args = t.u.intern_types(&args);
            t.u.intern_type(Type::Applied(tycon, args))
        }
        Type::Or(a, b, soft) => {
            let (a, b) = (erased_extractor_type(t, a, in_array), erased_extractor_type(t, b, in_array));
            t.u.intern_type(Type::Or(a, b, soft))
        }
        Type::And(a, b) => {
            let (a, b) = (erased_extractor_type(t, a, in_array), erased_extractor_type(t, b, in_array));
            t.u.intern_type(Type::And(a, b))
        }
        Type::Refined(parent, ..) => erased_extractor_type(t, parent, in_array),
        _ if t.is_pattern_bound_ref(tp) => match t.u.sym_ref(tp) {
            Some((_, s)) if in_array => t.u.info(s),
            _ => wildcard(t),
        },
        _ => tp,
    }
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

/// Whether `unapply` is the synthetic one of a case class's companion.
fn is_case_class_unapply(t: &mut Typer<'_>, unapply: tasty::SymbolId) -> bool {
    let owner = t.u.symbol(unapply).owner;
    let class = owner.and_then(|o| t.u.companion_class(o));
    t.u.symbol(unapply).is_synthetic() && class.is_some_and(|c| t.u.symbol(c).is_case())
}

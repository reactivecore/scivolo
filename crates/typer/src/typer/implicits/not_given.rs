// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! `NotGiven[T]` (dotty's `isNotGiven` with `negateIfNot`): `NotGiven.value` where the search for
//! `T` finds nothing.

use super::super::type_ops::TypeOps;
use super::super::{Refusal, Typer};
use super::misfits::NOT_FOUND;
use super::search::{AMBIGUOUS, ImplicitSearch};
use crate::defn::{MANIFEST, MIRROR, OPT_MANIFEST, TUPLED_FUNCTION, TYPE_TEST, VALUE_OF};
use crate::tpd::TNodeId;
use tasty::{Kind, Type, TypeId};

/// The classes whose instances this search does not find as dotty does: context functions and
/// those dotty synthesizes.
const UNSEARCHED: [&str; 9] = [
    "scala.ContextFunction",
    MIRROR,
    TYPE_TEST,
    MANIFEST,
    OPT_MANIFEST,
    VALUE_OF,
    TUPLED_FUNCTION,
    "scala.Singleton",
    "scala.Precise",
];

/// The refusal of `NotGiven` where the library lacks its object.
const NO_NOT_GIVEN: Refusal = Refusal::gap("NotGiven");

/// `T` if `pt` is `NotGiven[T]`, also through aliases.
pub fn not_given_arg(ty: &mut TypeOps<'_>, pt: TypeId) -> Option<TypeId> {
    let pt = ty.u.dealias(pt);
    match ty.class_args(pt, "scala.util.NotGiven")?[..] {
        [arg] => Some(arg),
        _ => None,
    }
}

impl ImplicitSearch {
    /// `NotGiven.value` if no implicit argument of type `negated` exists or its search is
    /// ambiguous, as dotty's `negateIfNot` negates each failure; for `negated` with type
    /// variables, no `NotGiven` if one is found under the constraint, else refused.
    pub fn not_given(&self, t: &mut Typer<'_>, negated: TypeId) -> Result<TNodeId, Refusal> {
        if !t.types().is_fully_defined(negated) {
            return match t.implicit_exists(negated, self.at, self.ctx, self.depth + 1)? {
                true => Err(NOT_FOUND),
                false => Err(Refusal::gap("NotGiven of a type with type variables")),
            };
        }
        for part in t.types().type_parts(negated) {
            let Some(class) = t.u.class_symbol(part) else { continue };
            let name = t.u.full_name(class);
            if UNSEARCHED.iter().any(|u| name.starts_with(u)) {
                return Err(Refusal::gap("NotGiven of a type whose instances the search may miss"));
            }
        }
        match t.implicit_exists(negated, self.at, self.ctx, self.depth + 1) {
            Ok(true) => return Err(NOT_FOUND),
            Ok(false) | Err(AMBIGUOUS) => {}
            Err(r) => return Err(r),
        }
        let module = t.resolve_full_name("scala.util.NotGiven", false).ok_or(NO_NOT_GIVEN)?;
        let module_class = t.u.module_class(module).ok_or(NO_NOT_GIVEN)?;
        let value = t.u.decls_named(module_class, names::nme::VALUE);
        let value = value.into_iter().find(|&d| t.u.symbol(d).kind == Kind::Def);
        let value = value.ok_or(Refusal::gap("NotGiven.value"))?;
        let class = crate::defn::type_ref(t.u, module_class);
        let this = t.u.intern_type(Type::This(class));
        let tpe = t.u.intern_type(Type::Sym(Some(this), value));
        Ok(t.build().ident(value, tpe, self.at))
    }
}

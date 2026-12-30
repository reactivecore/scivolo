// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! The children a sealed type splits into (dotty's `getChildren` and `refineUsingParent`).

use super::fields::{complete_unless_completing, has_uninhabited_field};
use super::unnamed_children::has_unnamed_child;
use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use crate::typer::implicits::synthesis::mirrors::children::{child_type, reachable_ref};
use crate::typer::reachability::projection::Projected;
use tasty::tags::{ABSTRACT, SEALED, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Exhaustivity {
    /// Finds the types of the children of sealed class `cls` as they fit `tp`, those of sealed
    /// abstract children by their own children, without those that do not fit or have a field of
    /// type `Nothing`; `None` without children, with an anonymous one and, for the reachability
    /// check, with an anonymous or local one not typed yet. Refuses a class nested in a class, a
    /// local child and, but for the reachability check, a child that does not fit a `tp` with type
    /// parameters or abstract types.
    pub fn children(&mut self, t: &mut Typer<'_>, cls: SymbolId, tp: TypeId) -> Res<Option<Vec<TypeId>>> {
        if !t.u.is_static_symbol(cls) {
            return Err(Unsupported);
        }
        let direct = t.sealed_children(cls).map_err(|_| Unsupported)?;
        if direct.is_empty() || direct.iter().any(|&c| is_anonymous(t, c)) {
            return Ok(None);
        }
        if self.reachability && has_unnamed_child(t, cls) {
            return Ok(None);
        }
        let mut leaves = Vec::new();
        self.leaf_children(t, direct, &mut leaves)?;
        let mut parts = Vec::new();
        for c in leaves {
            complete_unless_completing(t, c);
            if let Some(class) = t.u.module_class(c) {
                complete_unless_completing(t, class);
            }
            let child = child_type(t, c, tp, None).ok().filter(|&child| t.u.is_subtype(child, tp));
            let child = match child {
                Some(child) => child,
                None if !has_abstract_part(t, tp) => continue,
                None if self.reachability => match fitting_child(t, c, tp) {
                    Some(child) => child,
                    None => continue,
                },
                None => return Err(Unsupported),
            };
            if !has_uninhabited_field(t, child)? {
                parts.push(child);
            }
        }
        Ok(Some(parts))
    }

    /// Finds the types of the constants of Java enum `cls`. Refuses an enum with another child.
    pub fn enum_constants(&self, t: &mut Typer<'_>, cls: SymbolId) -> Res<Option<Vec<TypeId>>> {
        let Some(Ok(children)) = t.u.java_children(cls) else { return Err(Unsupported) };
        if children.iter().any(|&c| t.u.is_class(c)) {
            return Err(Unsupported);
        }
        let constants: Vec<TypeId> = children.into_iter().map(|c| reachable_ref(t.u, c)).collect();
        Ok(Some(constants).filter(|constants| !constants.is_empty()))
    }

    /// Collects `children` of a sealed class into `out` in their order, those of sealed abstract
    /// children by their own children (dotty's `getChildren`), but for the reachability check not
    /// of one with an anonymous or local child not typed yet. Refuses a local or anonymous child.
    fn leaf_children(&self, t: &mut Typer<'_>, children: Vec<SymbolId>, out: &mut Vec<SymbolId>) -> Res<()> {
        for child in children {
            if is_anonymous(t, child) || t.u.is_local(child) {
                return Err(Unsupported);
            }
            let f = t.u.symbol(child).flags;
            let splits = t.u.is_class(child) && f.has(SEALED) && (f.has(ABSTRACT) || f.has(TRAIT));
            if !splits || self.reachability && has_unnamed_child(t, child) {
                out.push(child);
                continue;
            }
            let grandchildren = t.sealed_children(child).map_err(|_| Unsupported)?;
            if grandchildren.contains(&child) {
                return Err(Unsupported);
            }
            self.leaf_children(t, grandchildren, out)?;
        }
        Ok(())
    }
}

/// The type of child `c` with wildcard type arguments if it is a `tp` for some types in place of
/// `tp`'s type parameters and abstract types, as `Str` with `Str extends Exp[String]` of `Exp[A]`
/// for `A <: String`, but not `Lit` with `Lit extends Exp[Int]`.
fn fitting_child(t: &mut Typer<'_>, c: SymbolId, tp: TypeId) -> Option<TypeId> {
    let raw = reachable_ref(t.u, c);
    let params = if t.u.is_class(c) { t.u.type_params(c).len() } else { 0 };
    let child = match params {
        0 => raw,
        n => {
            let wildcard = t.u.intern_type(Type::Wildcard(None));
            t.u.intern_applied(raw, &vec![wildcard; n])
        }
    };
    t.may_fit(&Projected::Typed(child), tp).then_some(child)
}

/// Whether `tp` refers to a type parameter, an abstract or opaque type or has a wildcard argument,
/// which dotty's `approximateParent` widens to let more children fit.
fn has_abstract_part(t: &mut Typer<'_>, tp: TypeId) -> bool {
    let tp = t.u.dealias(tp);
    t.u.any_part_mut(tp, &mut |u, part| match *u.ty(part) {
        Type::Param(..) | Type::Wildcard(_) | Type::Var(_) => true,
        Type::Bounds(lo, hi) => lo != hi,
        Type::Sym(_, s) => match u.symbol(s).kind {
            Kind::TypeParam => true,
            Kind::Type => u.dealias(part) == part,
            _ => false,
        },
        _ => false,
    })
}

/// Whether class `c` is anonymous.
fn is_anonymous(t: &mut Typer<'_>, c: SymbolId) -> bool {
    t.u.symbol(c).name.contains("$anon")
}

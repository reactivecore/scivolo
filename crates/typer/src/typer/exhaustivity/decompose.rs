// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The parts a type splits into (dotty's `decompose`).

use super::fields::{complete_unless_completing, has_uninhabited_field};
use super::space::Space;
use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use crate::typer::implicits::synthesis::mirrors::children::child_type;
use tasty::tags::{ABSTRACT, FALSEconst, SEALED, TRAIT, TRUEconst, UNITconst};
use tasty::{Kind, NOTHING, SymbolId, Type, TypeId};

/// The class whose values `true` and `false` decompose.
const BOOLEAN: &str = "scala.Boolean";
/// The class whose one value `()` decomposes.
const UNIT: &str = "scala.Unit";
/// The generic tuple classes, whose children dotty decomposes without their own children.
const TUPLES: [&str; 2] = ["scala.Tuple", "scala.NonEmptyTuple"];

impl Exhaustivity {
    /// Splits the values of `tp` into the spaces of its parts (dotty's `decompose`): a union into
    /// its operands, `Boolean` into `true` and `false`, `Unit` into `()`, a sealed abstract class
    /// or trait into its children (sealed abstract children by theirs), an object by its value,
    /// a class with type arguments as they fit `tp`, as `Some[Int]` of `Option[Int]`; an abstract
    /// type by its upper bound; for the reachability check, an intersection as `intersection_parts`.
    /// `None` for a type without parts. Leaves out the children that do
    /// not fit `tp`, as `BoolE` of `Expr[Int]`, and those with a field of type `Nothing`. Refuses
    /// another intersection, a Java enum, `Tuple` and `NonEmptyTuple`, a sealed class nested in a class
    /// or with local children, and children that do not fit a `tp` with type parameters or
    /// abstract types.
    pub fn decompose(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<Option<Vec<Space>>> {
        if let Some(parts) = self.decomposed.get(&tp) {
            return Ok(parts.clone().map(|ps| ps.into_iter().map(|p| Space::Typ(p, true)).collect()));
        }
        let parts = self.parts(t, tp)?;
        self.decomposed.insert(tp, parts.clone());
        Ok(parts.map(|ps| ps.into_iter().map(|p| Space::Typ(p, true)).collect()))
    }

    /// Whether `tp` decomposes into no parts.
    pub fn is_uninhabited(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<bool> {
        Ok(self.decompose(t, tp)?.is_some_and(|ps| ps.is_empty()))
    }

    /// The parts `decompose` splits `tp` into.
    fn parts(&mut self, t: &mut Typer<'_>, tp: TypeId) -> Res<Option<Vec<TypeId>>> {
        self.step()?;
        let tp = t.dealiased(tp);
        let constant = |t: &mut Typer<'_>, tag| t.u.intern_type(Type::Constant(tag, 0));
        match *t.u.ty(tp) {
            Type::And(a, b) if self.reachability => return self.intersection_parts(t, a, b),
            Type::And(..) | Type::Flexible(_) => return Err(Unsupported),
            Type::Or(a, b, _) => return Ok(Some(vec![a, b])),
            Type::Constant(..) | Type::Str(_) | Type::TermRef(..) => return Ok(None),
            Type::Sym(_, s) if t.u.symbol(s).kind.is_term() => return Ok(None),
            _ => {}
        }
        if let Some((_, s)) = t.u.sym_ref(tp).filter(|&(_, s)| !t.u.is_class(s)) {
            return self.bound_parts(t, s);
        }
        let Some(cls) = t.u.class_symbol(tp) else { return Err(Unsupported) };
        if t.u.has_full_name(cls, BOOLEAN) {
            return Ok(Some(vec![constant(t, TRUEconst), constant(t, FALSEconst)]));
        }
        if t.u.has_full_name(cls, UNIT) {
            return Ok(Some(vec![constant(t, UNITconst)]));
        }
        if t.u.is_java_enum(cls) || TUPLES.iter().any(|n| t.u.has_full_name(cls, n)) {
            return Err(Unsupported);
        }
        let flags = t.u.symbol(cls).flags;
        if !flags.has(SEALED) || !(flags.has(ABSTRACT) || flags.has(TRAIT)) {
            return Ok(None);
        }
        self.children(t, cls, tp)
    }

    /// The parts of `a & b`: those of `a`, or of `b` if `a` has none, that fit the other type,
    /// each as the narrower type or as their intersection.
    fn intersection_parts(&mut self, t: &mut Typer<'_>, a: TypeId, b: TypeId) -> Res<Option<Vec<TypeId>>> {
        let (parts, other) = match self.parts(t, a)? {
            Some(parts) => (parts, b),
            None => match self.parts(t, b)? {
                Some(parts) => (parts, a),
                None => return Ok(None),
            },
        };
        let mut fitting = Vec::new();
        for part in parts {
            if t.u.is_subtype(part, other) {
                fitting.push(part);
            } else if t.u.is_subtype(other, part) {
                fitting.push(other);
            } else if !t.u.provably_disjoint(part, other) {
                fitting.push(t.u.intern_type(Type::And(part, other)));
            }
        }
        Ok(Some(fitting))
    }

    /// The parts of abstract type or type parameter `s`: those of its upper bound.
    fn bound_parts(&mut self, t: &mut Typer<'_>, s: SymbolId) -> Res<Option<Vec<TypeId>>> {
        let info = t.u.info(s);
        match t.u.bounds(info) {
            Some((_, hi)) if hi != NOTHING => self.parts(t, hi),
            _ => Ok(None),
        }
    }

    /// The types of the children of sealed class `cls` as they fit `tp`, those of sealed abstract
    /// children by their own children, without those that do not fit or have a field of type
    /// `Nothing`; `None` without children or with an anonymous one.
    fn children(&mut self, t: &mut Typer<'_>, cls: SymbolId, tp: TypeId) -> Res<Option<Vec<TypeId>>> {
        if !t.u.is_static_symbol(cls) {
            return Err(Unsupported);
        }
        let direct = t.sealed_children(cls).map_err(|_| Unsupported)?;
        if direct.is_empty() || direct.iter().any(|&c| is_anonymous(t, c)) {
            return Ok(None);
        }
        let mut leaves = Vec::new();
        leaf_children(t, direct, &mut leaves)?;
        let mut parts = Vec::new();
        for c in leaves {
            complete_unless_completing(t, c);
            if let Some(class) = t.u.module_class(c) {
                complete_unless_completing(t, class);
            }
            let child = child_type(t, c, tp, None).ok().filter(|&child| t.u.is_subtype(child, tp));
            let Some(child) = child else {
                if has_abstract_part(t, tp) {
                    return Err(Unsupported);
                }
                continue;
            };
            if !has_uninhabited_field(t, child)? {
                parts.push(child);
            }
        }
        Ok(Some(parts))
    }
}

/// Whether `tp` refers to a type parameter, an abstract or opaque type or has a wildcard argument,
/// which dotty's `approximateParent` widens to let more children fit.
fn has_abstract_part(t: &mut Typer<'_>, tp: TypeId) -> bool {
    let tp = t.u.dealias(tp);
    t.u.any_part_mut(tp, &mut |u, part| match *u.ty(part) {
        Type::Param(..) | Type::Bounds(..) | Type::Wildcard(_) | Type::Var(_) => true,
        Type::Sym(_, s) => match u.symbol(s).kind {
            Kind::TypeParam => true,
            Kind::Type => u.dealias(part) == part,
            _ => false,
        },
        _ => false,
    })
}

/// Collects `children` of a sealed class into `out` in their order, those of sealed abstract
/// children by their own children (dotty's `getChildren`). Refuses a local or anonymous child.
fn leaf_children(t: &mut Typer<'_>, children: Vec<SymbolId>, out: &mut Vec<SymbolId>) -> Res<()> {
    for child in children {
        if is_anonymous(t, child) || t.u.is_local(child) {
            return Err(Unsupported);
        }
        let f = t.u.symbol(child).flags;
        if t.u.is_class(child) && f.has(SEALED) && (f.has(ABSTRACT) || f.has(TRAIT)) {
            let grandchildren = t.sealed_children(child).map_err(|_| Unsupported)?;
            if grandchildren.contains(&child) {
                return Err(Unsupported);
            }
            leaf_children(t, grandchildren, out)?;
        } else {
            out.push(child);
        }
    }
    Ok(())
}

/// Whether class `c` is anonymous.
fn is_anonymous(t: &mut Typer<'_>, c: SymbolId) -> bool {
    t.u.symbol(c).name.contains("$anon")
}

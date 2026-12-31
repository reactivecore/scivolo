// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The parts a type splits into (dotty's `decompose`).

use super::space::Space;
use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use tasty::tags::{ABSTRACT, FALSEconst, SEALED, TRAIT, TRUEconst, UNITconst};
use tasty::{NOTHING, SymbolId, Type, TypeId};

/// The class whose values `true` and `false` decompose.
const BOOLEAN: &str = "scala.Boolean";
/// The class whose one value `()` decomposes.
const UNIT: &str = "scala.Unit";
/// The generic tuple classes, whose children dotty decomposes without their own children.
const TUPLES: [&str; 2] = ["scala.Tuple", "scala.NonEmptyTuple"];

impl Exhaustivity {
    /// Splits the values of `tp` into the spaces of its parts (dotty's `decompose`): a union into
    /// its operands, `Boolean` into `true` and `false`, `Unit` into `()`, a sealed abstract class
    /// or trait into its `children`, an object by its value, a class with type arguments or
    /// refined as they fit `tp`, as `Some[Int]` of `Option[Int]`; a Java enum into its constants;
    /// an abstract type by its upper bound; for the reachability check, an intersection as
    /// `intersection_parts` and a refinement into the parts of its parent, each with the
    /// refinement. `None` for a type without parts. Leaves out the children that do not fit `tp`,
    /// as `BoolE` of `Expr[Int]`, and those with a field of type `Nothing`. Refuses another
    /// intersection, `Tuple` and `NonEmptyTuple`, and what `children` refuses.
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
            Type::And(a, b) if self.reachability => return self.intersection_parts(t, tp, (a, b)),
            Type::Refined(parent, ..) if self.reachability => {
                let parts = self.parts(t, parent)?;
                return Ok(parts.map(|parts| fitting_parts(t, parts, tp)));
            }
            Type::And(..) | Type::Flexible(_) => return Err(Unsupported),
            Type::Or(a, b, _) => return Ok(Some(vec![a, b])),
            Type::Constant(..) | Type::Str(_) | Type::TermRef(..) => return Ok(None),
            Type::Sym(_, s) if t.u.symbol(s).kind.is_term() => return Ok(None),
            _ => {}
        }
        if let Some((_, s)) = t.u.sym_ref(tp).filter(|&(_, s)| !t.u.is_class(s)) {
            return self.bound_parts(t, s);
        }
        let (unrefined, _) = t.u.without_refinements(tp);
        let Some(cls) = t.u.class_symbol(unrefined) else { return Err(Unsupported) };
        if t.u.has_full_name(cls, BOOLEAN) {
            return Ok(Some(vec![constant(t, TRUEconst), constant(t, FALSEconst)]));
        }
        if t.u.has_full_name(cls, UNIT) {
            return Ok(Some(vec![constant(t, UNITconst)]));
        }
        if t.u.is_java_enum(cls) {
            return self.enum_constants(t, cls);
        }
        if TUPLES.iter().any(|n| t.u.has_full_name(cls, n)) {
            return Err(Unsupported);
        }
        let flags = t.u.symbol(cls).flags;
        if !flags.has(SEALED) || !(flags.has(ABSTRACT) || flags.has(TRAIT)) {
            return Ok(None);
        }
        self.children(t, cls, tp)
    }

    /// The parts of `tp`, `a & b`: those of `a`, or of `b` if `a` has none, that fit the other
    /// type; none if that is `tp` alone.
    fn intersection_parts(
        &mut self,
        t: &mut Typer<'_>,
        tp: TypeId,
        (a, b): (TypeId, TypeId),
    ) -> Res<Option<Vec<TypeId>>> {
        let (parts, other) = match self.parts(t, a)? {
            Some(parts) => (parts, b),
            None => match self.parts(t, b)? {
                Some(parts) => (parts, a),
                None => return Ok(None),
            },
        };
        Ok(Some(fitting_parts(t, parts, other)).filter(|fitting| *fitting != [tp]))
    }

    /// The parts of abstract type or type parameter `s`: those of its upper bound.
    fn bound_parts(&mut self, t: &mut Typer<'_>, s: SymbolId) -> Res<Option<Vec<TypeId>>> {
        let info = t.u.info(s);
        match t.u.bounds(info) {
            Some((_, hi)) if hi != NOTHING => self.parts(t, hi),
            _ => Ok(None),
        }
    }
}

/// Those of `parts` that share values with type `other`, each as the narrower type or as their
/// intersection.
fn fitting_parts(t: &mut Typer<'_>, parts: Vec<TypeId>, other: TypeId) -> Vec<TypeId> {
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
    fitting
}

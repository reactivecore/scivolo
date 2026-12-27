// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Implicits that fit only by what the search knows and the place they are defined in does not,
//! which are not eligible (`fits_by_unseen_relations`).

use super::super::Typer;
use super::alt_types::alt_type;
use super::as_good::relaxed_conforms;
use super::candidates::Candidate;
use super::function_goals::implicit_value_type;
use super::search::ImplicitSearch;
use tasty::{SymbolId, Type, TypeId, TypeVars};

impl ImplicitSearch {
    /// Tells whether candidate `c` fits `pt`, its type variables taken as wildcards, only by what
    /// a method body or case around the search knows and the scope of `c` does not.
    pub fn is_unseen_fit(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        t.fits_by_unseen_relations(c, |t| {
            t.unconstrained(|t| {
                let tpe = alt_type(t, c);
                let tpe = eligible_instance(t, tpe, c.sym);
                let Some(value) = implicit_value_type(t, tpe, c.sym, self.pt) else { return false };
                let pt = t.types().wild_approx(self.pt);
                relaxed_conforms(&mut t.types(), value, pt)
            })
        })
    }
}

/// Instantiates polymorphic type `info` of implicit `sym` as its eligibility compares it: the type
/// parameters with wildcards, whatever their bounds, as `Sh[?]` for the `Sh[T]` of
/// `given [T <: Int] => Sh[T]`, those of higher kind with type variables (dotty's
/// `Mode.TypevarsMissContext`, in which a type variable of a proper type fits any type).
pub fn eligible_instance(t: &mut Typer<'_>, info: TypeId, sym: SymbolId) -> TypeId {
    let from = t.constraint.count();
    let tpe = t.poly_instance(info, sym, false);
    let mut proper = Vec::new();
    for v in from..t.constraint.count() {
        let v = tasty::VarId(v as u32);
        let (_, hi) = t.constraint.bounds(v);
        let hi = t.u.dealias(hi);
        if t.u.lambda(hi).is_none() {
            proper.push(v);
        }
    }

    let any = t.u.intern_type(Type::Wildcard(None));
    t.u.map_type(tpe, &mut |u, part| u.var(part).filter(|v| proper.contains(v)).map(|_| any))
}

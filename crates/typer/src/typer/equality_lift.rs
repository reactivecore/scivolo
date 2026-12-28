// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala

use super::Typer;
use tasty::tags::OPAQUE;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Replaces the types in `t` by the widest ones a comparison may see (dotty's `lift` in
    /// `assumedCanEqual`): an abstract type, not opaque, by its upper bound, a literal or another
    /// singleton by the type it widens to, a refinement by its parent, as `Int | String` of
    /// `1 | "a"`. Looks into type arguments, unions, intersections, wildcards and annotated types
    /// in covariant positions only, so `Array[T]` becomes `Array[Any]` but `Array[List[T]]` stays.
    pub fn lifted(&mut self, t: TypeId) -> TypeId {
        EqualityLift { open: Vec::new() }.lift(self, t, 1)
    }
}

/// The map that lifts a type for a comparison.
struct EqualityLift {
    /// The abstract types whose bounds the map is in; one met again stays, as `T` in the bound of
    /// `T <: Seq[T]`.
    open: Vec<SymbolId>,
}

impl EqualityLift {
    /// Lifts `t` at a position of `variance`.
    fn lift(&mut self, t: &mut Typer<'_>, tpe: TypeId, variance: i8) -> TypeId {
        let node = *t.u.ty(tpe);
        match node {
            Type::Sym(prefix, s) if matches!(t.u.symbol(s).kind, Kind::Type | Kind::TypeParam) => {
                if self.open.contains(&s) {
                    return tpe;
                }
                self.open.push(s);
                let lifted = self.lift_abstract(t, tpe, (prefix, s), variance);
                self.open.pop();
                lifted
            }
            Type::Sym(..) | Type::TermRef(..) | Type::Constant(..) | Type::Str(_) | Type::This(_)
                if t.u.widen(tpe) != tpe =>
            {
                let widened = t.u.widen(tpe);
                self.lift(t, widened, variance)
            }
            Type::Refined(parent, ..) => self.lift(t, parent, variance),
            _ if variance > 0 => self.lift_parts(t, tpe, variance),
            _ => tpe,
        }
    }

    /// Lifts type `tpe`, a type parameter or type member `s` of `prefix`: the argument its prefix
    /// gives a parameter, else its upper bound; an alias or opaque type stays.
    fn lift_abstract(
        &mut self,
        t: &mut Typer<'_>,
        tpe: TypeId,
        (prefix, s): (Option<TypeId>, SymbolId),
        variance: i8,
    ) -> TypeId {
        t.complete(s);
        if let Some(arg) = prefix.and_then(|p| t.u.arg_for_param(p, s)) {
            let hi = t.u.bounds(arg).map_or(arg, |(_, hi)| hi);
            let lifted = self.lift(t, hi, variance);
            let open = t.u.sym_of(lifted).is_some_and(|l| t.u.symbol(l).kind == Kind::TypeParam);
            if lifted != tasty::ANY && !open {
                return lifted;
            }
        }
        let info = t.u.info(s);
        match t.u.bounds(info) {
            Some((lo, hi)) if lo != hi && !t.u.symbol(s).flags.has(OPAQUE) => self.lift(t, hi, variance),
            _ => tpe,
        }
    }

    /// Lifts the parts of type `tpe` at a position of `variance`.
    fn lift_parts(&mut self, t: &mut Typer<'_>, tpe: TypeId, variance: i8) -> TypeId {
        match *t.u.ty(tpe) {
            Type::Annotated(inner, _) => {
                let inner = self.lift(t, inner, variance);
                t.u.derived_annotated(tpe, inner)
            }
            Type::Or(a, b, soft) => match (self.lift(t, a, variance), self.lift(t, b, variance)) {
                (a, b) if a == b => a,
                (a, b) => t.u.intern_type(Type::Or(a, b, soft)),
            },
            Type::And(a, b) => match (self.lift(t, a, variance), self.lift(t, b, variance)) {
                (a, b) if a == b => a,
                (a, b) => t.u.intern_type(Type::And(a, b)),
            },
            Type::Bounds(lo, hi) => {
                let (lo, hi) = (self.lift(t, lo, -variance), self.lift(t, hi, variance));
                t.u.intern_type(Type::Bounds(lo, hi))
            }
            Type::ByName(inner) => {
                let inner = self.lift(t, inner, variance);
                t.u.intern_type(Type::ByName(inner))
            }
            Type::Rec(_, parent) => match self.lift(t, parent, variance) {
                lifted if lifted == parent => tpe,
                lifted => lifted,
            },
            Type::Applied(tycon, args) => {
                let variances = t.u.class_symbol(tycon).map(|c| t.u.variances(c)).unwrap_or_default();
                let args = t.u.types_of(args).to_vec();
                let args: Vec<_> = args
                    .into_iter()
                    .enumerate()
                    .map(|(i, a)| self.lift(t, a, variance * variances.get(i).copied().unwrap_or(0)))
                    .collect();
                let lifted = self.lift_constructor(t, tycon, variance);
                let applied = t.u.intern_applied(lifted, &args);
                if lifted == tycon { applied } else { t.u.beta_reduced(applied) }
            }
            _ => tpe,
        }
    }

    /// Lifts type constructor `tycon` as `lift` lifts a type: an abstract higher-kinded type
    /// member, parameter or refinement member, not opaque, by the type lambda of its upper bound,
    /// as `[X] =>> Any` for `type G[+X]`.
    fn lift_constructor(&mut self, t: &mut Typer<'_>, tycon: TypeId, variance: i8) -> TypeId {
        let node = *t.u.ty(tycon);
        let info = match node {
            Type::Sym(_, s)
                if matches!(t.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
                    && !t.u.symbol(s).flags.has(OPAQUE) =>
            {
                t.complete(s);
                t.u.info(s)
            }
            Type::TypeRef(p, n) if t.u.resolve_ref(tycon).is_none() => {
                let Some(info) = t.u.refinement_named(p, n) else { return tycon };
                info
            }
            _ => return tycon,
        };
        let info = t.u.lambda_bounds(info);
        match t.u.bounds(info) {
            Some((lo, hi)) if lo != hi && matches!(t.u.ty(hi), Type::Lambda { .. }) => {
                self.lift(t, hi, variance)
            }
            _ => tycon,
        }
    }
}

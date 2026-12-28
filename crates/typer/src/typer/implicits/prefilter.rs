// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Rejecting an implicit candidate before it is referenced and typed: one with explicit
//! parameters for a goal other than a function type, as `try_implicit` does, or one whose
//! declared result type cannot conform by the classes it and its type arguments refer to, type
//! parameters and uninstantiated type variables taken as wildcards within their bounds (after
//! dotty's `isCompatible` in `candidateKind`, `wildApprox`); eligibility by the value type
//! (dotty's `filterMatching`).

use super::super::Typer;
use super::super::type_ops::CONTEXT_FUNCTION;
use super::as_good::may_conform;
use super::candidates::Candidate;
use super::function_goals::implicit_value_type;
use super::search::ImplicitSearch;
use crate::symbols::Completion;
use tasty::{SymbolId, Type, TypeId, TypeVars, Universe, VarId};

/// How deep type arguments are compared.
const DEPTH: u32 = 4;
/// The classes of package `scala` whose types conform to or from others other than by their base
/// classes; `java.lang.Object` and the `ContextFunctionN` are the others.
const SPECIAL: [&str; 8] =
    ["Any", "AnyKind", "AnyVal", "Matchable", "Singleton", "Nothing", "Null", "Product"];

impl ImplicitSearch {
    /// Whether candidate `c` gives a value that may conform to `pt` (dotty's `filterMatching`
    /// for a value), its type parameters taken to fit any type (dotty's `Mode.TypevarsMissContext`),
    /// the open type variables of `pt` as wildcards (dotty's `wildProto`) and context function
    /// types as their results, the constraint unchanged. A stable value has its singleton type,
    /// as `a` of a given alias `a: T` for the goal `a.type` (`normalize`).
    pub fn is_eligible(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        t.unconstrained(|t| {
            let reference = declared_ref(t, c);
            let info = t.method_info(reference).unwrap_or(reference);
            let info = t.u.by_name(info).unwrap_or(info);
            let info = t.poly_instance(info, c.sym, false);
            let Some(widened) = implicit_value_type(t, info, c.sym, self.pt) else { return false };
            let (result, pt) = (t.context_result(widened), t.context_result(self.pt));
            let value = if result == widened && t.is_stable_member(c.sym) { reference } else { result };
            let (value, pt) = (t.types().vars_assumed(value), t.types().wild_approx(pt));
            may_conform(&mut t.types(), value, pt)
        })
    }
}

/// Completes candidate `c` and gives the type of a reference to it.
fn declared_ref(t: &mut Typer<'_>, c: Candidate) -> TypeId {
    t.complete(c.sym);
    t.types().ref_type(c.prefix, c.sym)
}

/// Whether the value of implicit `sym` cannot conform to `pt`: it takes explicit parameters
/// and `pt` is no function type, or the class of its declared result type does not derive
/// from that of `pt`, or a type argument of its base type at that class cannot conform to the
/// corresponding one of `pt`.
pub fn cannot_fit(t: &mut Typer<'_>, sym: SymbolId, pt: TypeId) -> bool {
    let mut tpe = t.u.info(sym);
    loop {
        tpe = match *t.u.ty(tpe) {
            Type::Poly { result, .. }
            | Type::Method { result, implicit: true, .. }
            | Type::ByName(result) => result,
            Type::Method { .. } => return !t.types().is_function_type(pt),
            _ => break,
        };
    }
    let (Some((ca, _)), Some((cb, ba))) = (nominal(t, tpe), nominal(t, pt)) else { return false };
    if !related(t.u, ca, cb) {
        return true;
    }
    let tpe = t.u.dealias(tpe);
    let Some((_, aa)) = t.u.base_type(tpe, cb).and_then(|b| nominal(t, b)) else { return false };
    let variances = t.u.variances(cb);
    aa.len() == ba.len()
        && aa.iter().zip(&ba).enumerate().any(|(i, (&x, &y))| match (open_var(t, y), variances.get(i)) {
            (Some(v), Some(&variance)) => outside_bounds(t, x, v, variance),
            (Some(_), None) => false,
            (None, _) => unrelated(t, x, y, DEPTH),
        })
}

/// Whether `x` cannot be an argument of variance `variance` for type variable `v` within its
/// bounds.
fn outside_bounds(t: &mut Typer<'_>, x: TypeId, v: VarId, variance: i8) -> bool {
    let Some((cx, _)) = nominal(t, x) else { return false };
    let (lo, hi) = t.constraint.bounds(v);
    if variance <= 0
        && let Some((cl, _)) = nominal(t, lo)
        && !related(t.u, cl, cx)
    {
        return true;
    }
    variance >= 0 && nominal(t, hi).is_some_and(|(ch, _)| !related(t.u, cx, ch))
}

/// Whether `a` and `b` cannot be related by conformance in either direction.
fn unrelated(t: &mut Typer<'_>, a: TypeId, b: TypeId, depth: u32) -> bool {
    let (Some((ca, aa)), Some((cb, ba))) = (nominal(t, a), nominal(t, b)) else { return false };
    if ca != cb {
        return !related(t.u, ca, cb) && !related(t.u, cb, ca);
    }
    depth > 0 && aa.len() == ba.len() && aa.iter().zip(&ba).any(|(&x, &y)| unrelated(t, x, y, depth - 1))
}

/// Tells whether a type of class `sub` may conform to one of class `sup`: `sub` derives from `sup`,
/// or both are tuple classes other than two `TupleN` of different arities.
pub fn related(u: &mut Universe, sub: SymbolId, sup: SymbolId) -> bool {
    match (tuple_class(u, sub), tuple_class(u, sup)) {
        (Some(Some(n)), Some(Some(m))) if n != m => false,
        (Some(_), Some(_)) => true,
        _ => u.derives_from(sub, sup),
    }
}

/// The type variable `tpe` is, if not instantiated.
fn open_var(t: &Typer<'_>, tpe: TypeId) -> Option<VarId> {
    t.u.var(tpe).filter(|&v| t.constraint.instance(v).is_none())
}

/// Determines the class `tpe` refers to and its type arguments, if it is a class other than a
/// special one whose base classes are known.
pub fn nominal(t: &mut Typer<'_>, tpe: TypeId) -> Option<(SymbolId, Vec<TypeId>)> {
    let tpe = t.u.dealias(tpe);
    let (tycon, args) = t.u.applied(tpe).map_or((tpe, Vec::new()), |(tycon, args)| (tycon, args.to_vec()));
    let c = match *t.u.ty(tycon) {
        Type::Sym(_, s) => s,
        Type::TypeRef(..) => t.u.resolve_ref(tycon)?,
        _ => return None,
    };
    let special = match scala_name(t.u, c) {
        Some(name) => SPECIAL.contains(&name) || name.starts_with(CONTEXT_FUNCTION),
        None => t.u.symbol(c).owner == Some(t.u.defn().java_lang) && t.u.symbol(c).name == "Object",
    };
    let known = matches!(t.syms.completions.get(&c), None | Some(Completion::Done))
        && !t.syms.incomplete.contains(&c);
    (t.u.symbol(c).is_class() && !special && known).then_some((c, args))
}

/// The name of `c` if package `scala` declares it.
fn scala_name(u: &Universe, c: SymbolId) -> Option<&str> {
    let s = u.symbol(c);
    (s.owner == Some(u.defn().scala)).then_some(s.name.as_str())
}

/// Whether `c` is a tuple class, with its arity if it is a `TupleN`.
fn tuple_class(u: &Universe, c: SymbolId) -> Option<Option<u32>> {
    let name = scala_name(u, c)?;
    match name {
        "Tuple" | "*:" | "EmptyTuple" | "EmptyTuple$" | "NonEmptyTuple" => Some(None),
        _ => name.strip_prefix("Tuple")?.parse().ok().map(Some),
    }
}

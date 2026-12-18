// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! Simplified types (dotty's `TypeOps.simplify`).

use super::Typer;
use super::seen_from::member_of;
use super::type_ops::TypeOps;
use tasty::{Type, TypeId};

impl TypeOps<'_> {
    /// Simplifies `t` outside its method and by-name types: drops `@uncheckedVariance`
    /// annotations, makes its unions and intersections the lubs and glbs of their parts, dealiases
    /// type projections on classes, an applied one beta-reduced, as `C[Int]#F[String]`, and
    /// replaces a class type parameter selected on a
    /// prefix that simplifies by the argument the new prefix gives it (dotty's `TypeOps.simplify`
    /// of a term's type, `derivedSelect`).
    pub fn simplified(&mut self, t: TypeId) -> TypeId {
        simplified(self.u, t)
    }
}

/// Simplifies `t` as `TypeOps::simplified` does.
pub fn simplified(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    simplify(u, t, false)
}

/// Simplifies `t` with its match types reduced and compile-time operations folded everywhere
/// (dotty's `Type.simplified`).
pub fn fully_simplified(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    let t = normalize_all(u, t);
    simplify(u, t, false)
}

impl Typer<'_> {
    /// `simplified`, match types reduced and compile-time operations folded too; a reduction
    /// that reaches its own type again is outside the subset.
    pub fn simplified_inferred(&mut self, t: TypeId) -> TypeId {
        self.simplified_inferred_as(t, false)
    }

    /// `simplified_inferred`, keeping `@uncheckedVariance` annotations if `keep_unchecked`
    /// (dotty's `SimplifyKeepUnchecked`).
    pub fn simplified_inferred_as(&mut self, t: TypeId, keep_unchecked: bool) -> TypeId {
        let mut cyclic = false;
        let t = normalize_outside(self.u, t, &mut Vec::new(), &mut cyclic);
        if cyclic {
            self.unsupported_at(syntax::ast::Span::NONE, "recursive match type reduction");
        }
        simplify(self.u, t, keep_unchecked)
    }
}

fn simplify(u: &mut tasty::Universe, t: TypeId, keep: bool) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let ty = *u.ty(part);
        match ty {
            Type::Annotated(inner, annot) if !keep => {
                let class = u.class_symbol(annot);
                class
                    .is_some_and(|c| {
                        member_of(u, c, "scala.annotation.unchecked", |n| n == "uncheckedVariance")
                    })
                    .then(|| simplify(u, inner, keep))
            }
            Type::Or(a, b, soft) => {
                let (a, b) = (simplify(u, a, keep), simplify(u, b, keep));
                Some(u.lub_as(a, b, soft))
            }
            Type::And(a, b) => {
                let (a, b) = (simplify(u, a, keep), simplify(u, b, keep));
                Some(u.glb(a, b))
            }
            Type::Super(..)
            | Type::Skolem(..)
            | Type::ByName(_)
            | Type::Method { .. }
            | Type::Poly { .. } => Some(part),
            Type::Sym(Some(p), s) if u.symbol(s).kind == tasty::Kind::Type && is_class_type(u, p) => {
                let alias = u.referenced_alias(part)?;
                (!selects_term_of_class_type(u, alias)).then(|| u.dealias(alias))
            }
            Type::Sym(Some(p), s) if u.symbol(s).kind == tasty::Kind::TypeParam => {
                let pre = simplify(u, p, keep);
                if pre == p {
                    return Some(part);
                }
                let arg = u.arg_for_param(pre, s).filter(|&a| u.bounds(a).is_none());
                Some(arg.unwrap_or_else(|| u.intern_type(Type::Sym(Some(pre), s))))
            }
            _ => None,
        }
    })
}

/// Whether type alias member `t` of a class type, as seen from that class type, still selects
/// a term of it whose type is not a singleton: `this.tail.T` of `C[A, B]#T` becomes
/// `C[A, B].tail.T`, which dotty approximates by a range over the term's type.
pub fn selects_term_of_class_type(u: &mut tasty::Universe, t: TypeId) -> bool {
    u.any_part_mut(t, &mut |u, part| {
        let prefix = match *u.ty(part) {
            Type::Sym(Some(p), s) if u.symbol(s).kind.is_term() => p,
            Type::TermRef(p, _) => p,
            _ => return false,
        };
        is_class_type(u, prefix)
    })
}

/// Whether `t` is a class type, or an alias of one, and not a path: a projection `t#X` of an
/// alias `X` is its alias (dotty's `reduceProjection`).
fn is_class_type(u: &mut tasty::Universe, t: TypeId) -> bool {
    let t = u.dealias(t);
    match *u.ty(t) {
        Type::Sym(_, c) => u.symbol(c).kind == tasty::Kind::Class,
        Type::Applied(tycon, _) => {
            u.class_symbol(tycon).is_some_and(|c| u.symbol(c).kind == tasty::Kind::Class)
        }
        _ => false,
    }
}

/// `t` with match types reduced and compile-time operations folded, everywhere but in the bodies
/// of match type cases (dotty's `simplified` of an inferred type); a type reached again inside its
/// own reduction is left as it is.
pub fn normalize_all(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    normalize_outside(u, t, &mut Vec::new(), &mut false)
}

fn normalize_outside(
    u: &mut tasty::Universe,
    t: TypeId,
    reducing: &mut Vec<TypeId>,
    cyclic: &mut bool,
) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let reduced = match *u.ty(part) {
            _ if reducing.contains(&part) => {
                *cyclic = true;
                return Some(part);
            }
            Type::MatchCase(pat, body) => {
                let pat = normalize_outside(u, pat, reducing, cyclic);
                return Some(u.intern_type(Type::MatchCase(pat, body)));
            }
            Type::Applied(tycon, _) if u.lambda(tycon).is_some() => u.beta_reduced(part),
            Type::Applied(..) | Type::Match { .. } => u.try_normalize(part)?,
            _ => return None,
        };
        reducing.push(part);
        let normal = normalize_outside(u, reduced, reducing, cyclic);
        reducing.pop();
        Some(normal)
    })
}

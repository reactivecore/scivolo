// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Substituters.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Skolems of unions: their parts joined, and those whose parts became equal, as `(?1 : W[T] | W[T])` for the argument
//! `if c then of(1) else of(2)`.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Kind, Type, TypeId, Universe};

impl Typer<'_> {
    /// Constrains the type variables of each union that `t` selects a member on through a skolem
    /// so that its parts join, as `T1` and `T2` for `d(if c then of(1) else of(2))` with
    /// `def of[T](t: T): S { type St = T }` and `def d(s: S)(using N[s.St])` (dotty's
    /// `withPrefix`, which looks the member up by `ClassDenotation.findMember`).
    pub fn join_selected_unions(&mut self, t: TypeId) {
        let mut unions = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            let pre = u.type_ref(part).map(|(pre, _)| pre).or_else(|| u.sym_ref(part)?.0);
            if let Some(Type::Skolem(_, on)) = pre.map(|pre| *u.ty(pre))
                && matches!(u.ty(on), Type::Or(..))
                && !unions.contains(&on)
            {
                unions.push(on);
            }
        });
        for union in unions.into_iter().filter(|&on| self.u.has_var(on)).collect::<Vec<_>>() {
            // The join itself is not used, only what it constrains.
            let _ = self.widen_union(union);
        }
    }

    /// Joins the equal parts of the unions that are the types of the arguments of `call` or that its
    /// type refers to, as `W[T]` for `if c then of(1) else of(2)` once the type variables of both
    /// branches are unified.
    pub fn join_argument_unions(&mut self, call: TNodeId) {
        let mut t = call;
        while let T::Apply { fun, args } | T::TypeApply { fun, args } = *self.tpd.tree(t) {
            for a in self.tpd.items(args).to_vec() {
                let Some(tpe) = self.tpd.get(a).tpe.filter(|&t| matches!(self.u.ty(t), Type::Or(..))) else {
                    continue;
                };
                let zonked = self.zonk(tpe);
                let joined = without_aliased_parts(self.u, zonked);
                if !matches!(self.u.ty(joined), Type::Or(..)) {
                    self.tpd.get_mut(a).tpe = Some(joined);
                }
            }
            t = fun;
        }
        let zonked = self.zonk(self.tpd.tpe(call));
        let joined = joined_skolems(self.u, zonked);
        if joined != zonked {
            self.tpd.get_mut(call).tpe = Some(joined);
        }
    }

    /// Replaces the skolems of unions with equal parts in result `t` and in `singletons`, which
    /// were substituted in it, by those of the joined unions, but the one of the last argument
    /// unless `t` is a method type (dotty's `safeSubstParams`, which substitutes one parameter
    /// after the other and so maps the skolems of those before).
    pub fn joined_but_last(&mut self, t: TypeId, mut singletons: Vec<TypeId>) -> (TypeId, Vec<TypeId>) {
        let kept = usize::from(!matches!(self.u.ty(t), Type::Method { .. }));
        let joining = singletons.len().saturating_sub(kept);
        let mut joined = Vec::new();
        for s in &mut singletons[..joining] {
            let old = self.zonk(*s);
            let new = joined_skolems(self.u, old);
            if new != old {
                joined.push((old, new));
                *s = new;
            }
        }
        if joined.is_empty() {
            return (t, singletons);
        }
        let zonked = self.zonk(t);
        let replaced = self.u.map_type(zonked, &mut |_, part| {
            joined.iter().find(|&&(old, _)| old == part).map(|&(_, new)| new)
        });
        (replaced, singletons)
    }
}

/// Maps the parts of union `t` by `f`, a part that is a union in the same way. Equal parts are
/// joined if they are applied classes, which have the same members as their union, and kept if they
/// are refinements, whose members a union does not have.
pub fn map_union_parts(
    u: &mut Universe,
    t: TypeId,
    f: &mut dyn FnMut(&mut Universe, TypeId) -> TypeId,
) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return f(u, t) };
    let (a, b) = (map_union_parts(u, a, f), map_union_parts(u, b, f));
    if is_class_type(u, a) && is_same_type(u, a, b) { a } else { u.intern_type(Type::Or(a, b, soft)) }
}

/// Whether `a` and `b` are the same reference applied to the same arguments, one of them possibly by the
/// name that TASTy gives it.
fn is_same_type(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    if a == b {
        return true;
    }
    let (x, xs) = u.applied(a).map_or((a, Vec::new()), |(tycon, args)| (tycon, args.to_vec()));
    let (y, ys) = u.applied(b).map_or((b, Vec::new()), |(tycon, args)| (tycon, args.to_vec()));
    let named = |u: &Universe, t| matches!(u.ty(t), Type::Sym(..) | Type::TypeRef(..));
    xs.len() == ys.len()
        && (x == y || named(u, x) && named(u, y) && u.is_subtype(x, y) && u.is_subtype(y, x))
        && xs.into_iter().zip(ys).all(|(x, y)| is_same_type(u, x, y))
}

/// Checks whether `t` is a class or an applied one, referred to by symbol or by name, not an alias of either.
pub fn is_class_type(u: &mut Universe, t: TypeId) -> bool {
    let class = u.applied(t).map_or(t, |(tycon, _)| tycon);
    u.sym_of(class).or_else(|| u.resolve_ref(class)).is_some_and(|s| u.symbol(s).kind == Kind::Class)
}

/// Replaces each skolem in `t` of a union with equal parts by a new one of the union without the
/// repeated parts. dotty does so where it maps a type with a parameter clause (`SubstBindingMap`
/// of `newLikeThis`) or instantiates a type variable, but not where it simplifies another type.
pub fn joined_skolems(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let Type::Skolem(_, info) = *u.ty(part) else { return None };
        let joined = without_repeated_parts(u, info);
        (joined != info).then(|| u.fresh_skolem(joined))
    })
}

/// Whether a skolem in `t` stands for a union.
pub fn has_union_skolem(u: &mut Universe, t: TypeId) -> bool {
    u.any_part_mut(t, &mut |u, part| match *u.ty(part) {
        Type::Skolem(_, info) => matches!(u.ty(info), Type::Or(..)),
        _ => false,
    })
}

/// Whether a skolem in `t` stands for a union with equal parts.
pub fn has_repeated_union(u: &mut Universe, t: TypeId) -> bool {
    u.any_part_mut(t, &mut |u, part| match *u.ty(part) {
        Type::Skolem(_, info) => without_repeated_parts(u, info) != info,
        _ => false,
    })
}

/// Drops the parts of union `t` that are the same type as another one, as `S { type St = T }` beside
/// `W[T]` for `type W[T] = S { type St = T }`, or `W[o.St]` beside `W[Int]` for `o: Ow[Int]` with
/// `class Ow[T] extends S { type St = T }`.
fn without_aliased_parts(u: &mut Universe, t: TypeId) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return t };
    let (x, y) = (without_aliased_parts(u, a), without_aliased_parts(u, b));
    let same = u.dealias(x) == u.dealias(y)
        || !u.has_var(x) && !u.has_var(y) && u.is_subtype(x, y) && u.is_subtype(y, x);
    if same { x } else { u.intern_type(Type::Or(x, y, soft)) }
}

/// Drops the repeated parts of union `t`.
pub fn without_repeated_parts(u: &mut Universe, t: TypeId) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return t };
    match (without_repeated_parts(u, a), without_repeated_parts(u, b)) {
        (x, y) if is_same_type(u, x, y) => x,
        (x, y) => u.intern_type(Type::Or(x, y, soft)),
    }
}

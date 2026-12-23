// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! The type a local class is approximated by when avoiding it (dotty's `classBound`).

use super::Avoid;
use crate::typer::Typer;
use names::nme;
use tasty::tags::MUTABLE;
use tasty::{Kind, NameId, SymbolId, Type, TypeId, Universe};

impl Avoid<'_> {
    /// Determines the type that stands for local class `c` outside its block: for
    /// `class C extends A with B { def f: Int }` the type `A & B` refined by the members of `C`
    /// that narrow an inherited one, or by all of them if a parent is a `Selectable`, a member
    /// mentioning `C` itself through a recursive `this`; for a generic `class C[X]` the type
    /// lambda `[X] =>> ...` over that type. Gives up on a class whose members mention a local
    /// definition already being expanded, or that declares a type member its parents both declare
    /// with bounds neither within the other's.
    pub fn class_bound(self, t: &mut Typer, c: SymbolId) -> Option<TypeId> {
        let parents = t.u.parents(c);
        let parent = parents.into_iter().reduce(|acc, p| t.u.and_type(acc, p)).unwrap_or(tasty::ANY);
        let selectable =
            t.resolve_full_name(crate::defn::SELECTABLE, true).is_some_and(|s| t.u.derives_from(c, s));
        let decls = t.u.symbol(c).decls.clone();
        let (refinable, missing): (Vec<SymbolId>, Vec<SymbolId>) = decls.into_iter().partition(|&d| {
            let s = t.u.symbol(d);
            !s.flags.has(tasty::tags::PRIVATE) && s.name != nme::CONSTRUCTOR && s.kind != Kind::Class
        });
        let mut bound = parent;
        for d in refinable {
            let name = t.u.symbol(d).name.clone();
            if t.u.is_type_symbol(d)
                && !t.type_members(parent, &name).into_iter().any(|m| t.u.is_type_symbol(m))
                && t.needs_joint_member(parent, &name, true)
            {
                return None;
            }
            if !needs_refinement(t, c, d, parent, selectable) {
                continue;
            }
            let is_type = t.u.is_type_symbol(d);
            let name = t.u.interned_name(d);
            let info = if is_type { type_info(t.u, d) } else { term_info(t.u, d) };
            let avoided = Avoid { visiting: self.visiting, ..Avoid::new(&missing, &[]) };
            let info = avoided.at(t, info, 1)?.hi();
            bound = t.u.intern_type(Type::Refined(bound, name, info));
        }
        Some(over_type_params(t, c, bound))
    }
}

impl Typer<'_> {
    /// Gives the constraint the `class_bound` of each class among `locals`, for bounds that avoid
    /// it, as `T >: Q` of `id { case class Q(); Q() }`; that of a generic class is a type lambda.
    pub fn bound_local_classes(&mut self, locals: &[SymbolId]) {
        for &c in locals {
            if self.u.symbol(c).kind != Kind::Class {
                continue;
            }
            let visiting = [c];
            let avoid = Avoid { visiting: &visiting, ..Avoid::new(&[], &[]) };
            if let Some(bound) = avoid.class_bound(self, c) {
                self.constraint.set_class_bound(c, bound);
            }
        }
    }
}

/// `tpe` closed over class `c`, abstracted over the type parameters of `c` into a type lambda
/// if it has some (dotty's `HKTypeLambda.fromParams`).
fn over_type_params(t: &mut Typer, c: SymbolId, tpe: TypeId) -> TypeId {
    let params = t.u.type_params(c);
    if params.is_empty() {
        return closed_over(t, c, tpe);
    }
    let binder = t.syms.fresh_binder();
    let refs: Vec<TypeId> =
        (0..params.len() as u32).map(|i| t.u.intern_type(Type::Param(binder, i))).collect();
    let mut to_ref = |u: &mut Universe, x| match u.class_param(x) {
        Some((owner, i)) if owner == c => refs.get(i).copied(),
        _ => None,
    };
    let mut lambda_params = Vec::with_capacity(params.len());
    for &p in &params {
        let info = t.u.info(p);
        let bounds = t.u.map_type(info, &mut to_ref);
        lambda_params.push((t.u.interned_name(p), bounds));
    }
    let result = t.u.map_type(tpe, &mut to_ref);
    let result = closed_over(t, c, result);
    t.u.intern_lambda(binder, &lambda_params, result)
}

/// Removes from `t` the refinements naming a `var` of a class among `locals`: `class_bound` refines
/// by the `var`'s value type, to which the `var` itself does not conform.
pub fn without_var_refinements(u: &mut Universe, t: TypeId, locals: &[SymbolId]) -> TypeId {
    let classes = locals.iter().filter(|&&c| u.symbol(c).kind == Kind::Class);
    let decls: Vec<SymbolId> = classes.flat_map(|&c| u.symbol(c).decls.iter().copied()).collect();
    let is_var = |u: &Universe, d: SymbolId| u.symbol(d).kind == Kind::Val && u.symbol(d).flags.has(MUTABLE);
    let vars: Vec<SymbolId> = decls.into_iter().filter(|&d| is_var(u, d)).collect();
    let names: Vec<NameId> = vars.into_iter().map(|d| u.interned_name(d)).collect();
    without_refinements_of(u, t, &names)
}

/// `t` without the refinements of `names`.
fn without_refinements_of(u: &mut Universe, t: TypeId, names: &[NameId]) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let Type::Refined(parent, name, _) = *u.ty(part) else { return None };
        names.contains(&name).then(|| without_refinements_of(u, parent, names))
    })
}

/// Replaces in `checked` the `this` of recursive type `avoided` by `tpe`, as dotty compares `tpe`
/// with a recursive type: `Ordered[this]` of `{z => Ordered[z]}` becomes `Ordered[C]` for `C`.
pub fn rec_this_replaced(u: &mut Universe, avoided: TypeId, checked: TypeId, tpe: TypeId) -> TypeId {
    let Type::Rec(binder, _) = *u.ty(avoided) else { return checked };
    u.map_type(checked, &mut |u, part| (*u.ty(part) == Type::RecThis(binder)).then_some(tpe))
}

/// `tpe` with references to class `c` and its `this` replaced by the `this` of a recursive type
/// around it, `tpe` itself if it has none (dotty's `RecType.closeOver`).
fn closed_over(t: &mut Typer, c: SymbolId, tpe: TypeId) -> TypeId {
    let binder = t.syms.fresh_binder();
    let rec_this = t.u.intern_type(Type::RecThis(binder));
    let mut found = false;
    let closed = t.u.map_type(tpe, &mut |u, part| {
        let ours = match *u.ty(part) {
            Type::Sym(_, s) => s == c,
            Type::This(x) => u.class_symbol(x) == Some(c),
            _ => false,
        };
        found |= ours;
        ours.then_some(rec_this)
    });
    if found { t.u.intern_type(Type::Rec(binder, closed)) } else { tpe }
}

/// Whether member `d` of class `c` narrows the member of `parent` it overrides, or overrides
/// none in a `Selectable`.
fn needs_refinement(t: &mut Typer, c: SymbolId, d: SymbolId, parent: TypeId, selectable: bool) -> bool {
    let name = t.u.symbol(d).name.clone();
    let is_type = t.u.is_type_symbol(d);
    let site = crate::defn::type_ref(t.u, c);
    let inherited: Vec<SymbolId> = t
        .type_members(parent, &name)
        .into_iter()
        .filter(|&m| t.u.is_type_symbol(m) == is_type && (is_type || t.same_member(site, m, d)))
        .collect();
    if is_poly_function_apply(t, c, d) {
        return true;
    }
    if inherited.is_empty() {
        return selectable;
    }
    if is_type {
        let own = type_info(t.u, d);
        t.complete(inherited[0]);
        let theirs = t.u.member_info(parent, inherited[0]);
        let theirs = t.u.lambda_bounds(theirs);
        let Some((lo, hi)) = t.u.bounds(theirs) else { return false };
        let (own_lo, own_hi) = match *t.u.ty(own) {
            Type::Alias(a) => (a, a),
            Type::Bounds(l, h) => (l, h),
            _ => return theirs != own,
        };
        return !(t.u.is_subtype(own_lo, lo) && t.u.is_subtype(hi, own_hi));
    }
    let info = t.u.info(d);
    let poly = matches!(t.u.ty(info), Type::Poly { .. });
    let own = if poly { info } else { t.final_result(info) };
    let class = t.u.intern_type(Type::Sym(None, c));
    let this = t.u.intern_type(Type::This(class));
    inherited.into_iter().any(|m| {
        let info = t.u.member_info(this, m);
        let theirs = if poly { info } else { t.final_result(info) };
        let theirs = own_type_members(t.u, c, this, theirs);
        let narrower = own == theirs || t.u.is_subtype(own, theirs);
        let wider = own == theirs || t.u.is_subtype(theirs, own);
        let unsure = t.refers_to(own, &[c]) || t.refers_to(theirs, &[c]);
        !(narrower && wider) && (poly || narrower || unsure)
    })
}

/// `tpe` with each type member selected on `this` of class `c` replaced by the member of `c` of
/// that name that overrides it.
fn own_type_members(u: &mut Universe, c: SymbolId, this: TypeId, tpe: TypeId) -> TypeId {
    u.map_type(tpe, &mut |u, part| {
        let Some((Some(pre), m)) = u.sym_ref(part) else { return None };
        if pre != this || u.symbol(m).kind != Kind::Type {
            return None;
        }
        let name = u.symbol(m).name.clone();
        let decls = &u.symbol(c).decls;
        let own =
            decls.iter().copied().find(|&d| u.symbol(d).kind == Kind::Type && u.symbol(d).name == name)?;
        Some(u.intern_type(Type::Sym(Some(pre), own)))
    })
}

/// Whether member `d` of class `c` is the `apply` of a polymorphic function value.
fn is_poly_function_apply(t: &mut Typer, c: SymbolId, d: SymbolId) -> bool {
    t.u.symbol(d).name == nme::APPLY
        && t.resolve_full_name(crate::defn::POLY_FUNCTION, true).is_some_and(|p| t.u.derives_from(c, p))
}

/// The info of term member `d` as a refinement gives it: a parameterless method's by-name.
fn term_info(u: &mut Universe, d: SymbolId) -> TypeId {
    let info = u.info(d);
    let method = matches!(u.ty(info), Type::Method { .. } | Type::Poly { .. } | Type::ByName(_));
    if u.symbol(d).kind == Kind::Def && !method {
        return u.intern_type(Type::ByName(info));
    }
    info
}

/// The info of type member `d` as a refinement gives it: an alias or bounds.
fn type_info(u: &mut Universe, d: SymbolId) -> TypeId {
    let info = u.info(d);
    match *u.ty(info) {
        Type::Alias(_) | Type::Bounds(..) => info,
        _ => u.intern_type(Type::Alias(info)),
    }
}

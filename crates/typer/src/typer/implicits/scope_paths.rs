// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The implicits an implicit scope takes from the objects and values on the prefix paths of its
//! parts (dotty's `addPath`).

use super::super::type_ops::TypeOps;
use super::super::{Refusal, Typer};
use super::candidates::{Candidate, implicit_members};
use super::parts::is_excluded;
use super::scope::ImplicitScope;
use tasty::{SymbolId, Type, TypeId, TypeVars, Universe};

/// How many bounds and intersections finding the classes of a path's type passes at most.
const MAX_BOUND_STEPS: u32 = 16;

impl ImplicitScope {
    /// Adds the implicit members of `p` if it is a static object other than a package object, or
    /// the `this` of one (dotty's `addPath` of a module).
    pub fn add_static_module(&mut self, t: &mut Typer<'_>, p: TypeId) {
        let s = match *t.u.ty(p) {
            Type::This(c) => match t.u.class_symbol(c).filter(|&c| t.u.is_module_class(c)) {
                Some(c) => t.u.source_module(c),
                None => return,
            },
            _ => t.types().referenced(p),
        };
        if let Some(s) = s
            && t.u.is_module(s)
            && t.u.is_static_symbol(s)
            && !is_excluded(t.u, s)
            && let Some(class) = t.u.module_class(s)
        {
            let module_ref = crate::defn::type_ref(t.u, s);
            self.add_members(t, class, module_ref);
        }
    }

    /// Adds the implicit members of `class` selected from path `prefix`, its own private ones
    /// included, and `prefix`.
    pub fn add_members(&mut self, t: &mut Typer<'_>, class: SymbolId, prefix: TypeId) {
        let key = static_form(t.u, prefix);
        for sym in implicit_members(t, class, true) {
            self.add_implicit(t.u, Candidate { sym, prefix: Some(prefix) });
        }
        let Some((p, sym)) = t.u.sym_ref(key) else { return };
        let static_object = t.u.is_module(sym) && t.u.is_static_symbol(sym);
        if !self.containers.iter().any(|d| d.sym == sym && (static_object || d.prefix == p)) {
            self.containers.push(Candidate { sym, prefix: p });
        }
    }

    /// Adds candidate `c` unless the scope has it, also selected from another form of the same
    /// static path (`p.O` and `O`, `O.Inner` and `O.this.Inner`).
    pub fn add_implicit(&mut self, u: &mut Universe, c: Candidate) {
        let key = c.prefix.map(|p| static_form(u, p));
        let same = |u: &mut Universe, d: &Candidate| {
            d.sym == c.sym && (d.prefix.map(|p| static_form(u, p)) == key || same_static_member(u, *d, c))
        };
        if !self.implicits.iter().any(|d| same(u, d)) {
            self.implicits.push(c);
        }
    }

    /// Adds the implicit members of the stable values that are not static objects on path `p`
    /// (dotty's `addPath`).
    pub fn add_path(&mut self, t: &mut Typer<'_>, p: TypeId) -> Result<(), Refusal> {
        let outer = match *t.u.ty(p) {
            Type::Sym(outer, _) => outer,
            Type::TermRef(outer, _) => Some(outer),
            _ => return Ok(()),
        };
        let s = t.types().referenced(p);
        let s = s.ok_or(Refusal::gap("implicit scope through an unresolved path"))?;
        if !t.u.symbol(s).is_term() || is_excluded(t.u, s) || t.u.is_static_symbol(s) && t.u.is_module(s) {
            return Ok(());
        }
        t.complete(s);
        let info = t.u.info(s);
        if t.u.sym_of(info).is_some_and(|x| t.u.symbol(x).is_term()) {
            return self.add_path(t, info);
        }
        let widened = t.u.widen(p);
        let classes = bound_classes(&mut t.types(), widened, MAX_BOUND_STEPS);
        if classes.is_none() && !union_without_common_implicits(t, widened) {
            return Err(Refusal::gap("implicit scope through a value of no class type"));
        }
        for class in classes.unwrap_or_default() {
            self.add_members(t, class, p);
        }
        match outer {
            Some(outer) => self.add_path(t, outer),
            None => Ok(()),
        }
    }
}

/// Whether `tpe` is a union of two sides of classes with no implicit member name in common, as
/// `ClassSymbol | NoSymbol.type`, whose values add no implicits (dotty's `memberNames` of an
/// `OrType`).
fn union_without_common_implicits(t: &mut Typer<'_>, tpe: TypeId) -> bool {
    let tpe = t.u.dealias(tpe);
    let Type::Or(a, b, _) = *t.u.ty(tpe) else { return false };
    let names = |t: &mut Typer<'_>, side: TypeId| {
        let classes = bound_classes(&mut t.types(), side, MAX_BOUND_STEPS)?;
        let members: Vec<_> = classes.into_iter().flat_map(|c| implicit_members(t, c, true)).collect();
        Some(members.into_iter().map(|m| t.u.symbol(m).name.clone()).collect::<Vec<_>>())
    };
    match (names(t, a), names(t, b)) {
        (Some(x), Some(y)) => !x.iter().any(|n| y.contains(n)),
        _ => false,
    }
}

/// Whether candidates `a` and `b` are one member selected from two paths to the same static
/// object (`p.O.m` and `O.this.m`), which dotty's `TermRefSet` holds once.
pub fn same_static_member(u: &mut Universe, a: Candidate, b: Candidate) -> bool {
    let static_module = |u: &mut Universe, p: Option<TypeId>| match p.map(|p| *u.ty(p)) {
        Some(Type::Sym(_, s)) if u.is_module(s) && u.is_static_symbol(s) => Some(s),
        _ => None,
    };
    a.sym == b.sym && static_module(u, a.prefix).is_some_and(|m| static_module(u, b.prefix) == Some(m))
}

/// Reference `t` to a member of a package, through the package or without a prefix, as
/// `type_ref` refers to it.
fn static_form(u: &mut Universe, t: TypeId) -> TypeId {
    let reference = *u.ty(t);
    match reference {
        Type::Sym(Some(p), s) if u.package_of(p).is_some() => crate::defn::type_ref(u, s),
        Type::Sym(None, s) if u.symbol(s).owner.is_some_and(|o| u.symbol(o).kind == tasty::Kind::Package) => {
            crate::defn::type_ref(u, s)
        }
        _ => t,
    }
}

/// The classes of `tpe`, through the upper bounds of abstract types, type variables, intersections
/// and singletons, as the self type of `this` in `K & this.type`; `None` if a part of `tpe` has
/// none.
fn bound_classes(ty: &mut TypeOps<'_>, tpe: TypeId, steps: u32) -> Option<Vec<SymbolId>> {
    let tpe = ty.zonk(tpe);
    if let Some(c) = ty.u.class_symbol(tpe) {
        return Some(vec![c]);
    }
    let steps = steps.checked_sub(1)?;
    let dealiased = ty.u.dealias(tpe);
    if dealiased != tpe {
        return bound_classes(ty, dealiased, steps);
    }
    match *ty.u.ty(tpe) {
        Type::TypeRef(p, name) => match ty.u.refinement_named(p, name).map(|i| *ty.u.ty(i)) {
            Some(Type::Bounds(_, hi) | Type::Alias(hi)) => bound_classes(ty, hi, steps),
            _ => None,
        },
        Type::Refined(parent, ..) | Type::Rec(_, parent) => bound_classes(ty, parent, steps),
        Type::Var(v) => {
            let (_, hi) = ty.constraint.bounds(v);
            bound_classes(ty, hi, steps)
        }
        Type::And(a, b) => {
            let mut classes = bound_classes(ty, a, steps)?;
            classes.extend(bound_classes(ty, b, steps)?);
            Some(classes)
        }
        Type::Sym(prefix, s) if ty.u.is_type_symbol(s) => {
            let info = ty.refined_info(prefix, s);
            let hi = match *ty.u.ty(info) {
                Type::Bounds(_, hi) | Type::Alias(hi) => hi,
                _ => return None,
            };
            let info = match (prefix, ty.u.symbol(s).owner) {
                (Some(p), Some(o)) => ty.u.as_seen_from(hi, p, o),
                _ => hi,
            };
            bound_classes(ty, info, steps)
        }
        Type::Sym(..) | Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) => {
            let widened = ty.u.widen(tpe);
            if widened == tpe { None } else { bound_classes(ty, widened, steps) }
        }
        _ => None,
    }
}

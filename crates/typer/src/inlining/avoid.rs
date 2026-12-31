// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! Types of inlined trees widened to avoid their bindings (dotty's `TypeOps.avoid`).

use super::Inlining;
use super::avoid_members::members_by_bounds;
use super::opaque_paths::{is_opaque_path, only_opaque_paths};
use tasty::tags::INLINEPROXY;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// `tpe` widened until it refers to none of `locals`, a method first to its result; `None` if it
    /// cannot be.
    pub fn avoid(&mut self, mut tpe: TypeId, locals: &[SymbolId]) -> Option<TypeId> {
        while locals.iter().any(|&s| self.mentions(tpe, s)) {
            if let Some((Some(pre), s)) = self.u.path_ref(tpe)
                && let Some(alias) = self.proxy_alias(pre, s, locals)
            {
                tpe = alias;
                continue;
            }
            let is_method = self.u.path_ref(tpe).is_some_and(|(_, s)| self.u.symbol(s).kind == Kind::Def);
            let bounded = members_by_bounds(self.u, tpe, locals);
            if bounded != tpe && !is_method {
                tpe = bounded;
                continue;
            }
            let widened = self.u.widen_once(tpe).unwrap_or(tpe);
            let widened = self.u.by_name(widened).unwrap_or(widened);
            let widened = self.u.dealias(widened);
            let widened = crate::typer::simplify::normalize_all(self.u, widened);
            let widened = if widened == tpe { self.avoid_parts(tpe, locals) } else { widened };
            let widened = if widened == tpe { self.singletons_of(tpe, locals) } else { widened };
            if widened == tpe {
                return None;
            }
            tpe = widened;
        }
        Some(tpe)
    }

    /// `tpe` with each local value of `locals` whose type is a singleton replaced by that type,
    /// which stands for it at any variance, and the type members selected on it by the aliases its
    /// refinements give them.
    fn singletons_of(&mut self, tpe: TypeId, locals: &[SymbolId]) -> TypeId {
        self.u.map_type(tpe, &mut |u, part| {
            let member = match *u.ty(part) {
                Type::Sym(Some(p), s) if u.is_type_symbol(s) => Some((p, u.symbol(s).name.clone())),
                Type::TypeRef(p, n) => Some((p, u.name(n).to_owned())),
                _ => None,
            };
            if let Some((p, name)) = member
                && let Some(singleton) = singleton_local(u, p, locals)
            {
                return u.lookup_refined(singleton, &name);
            }
            singleton_local(u, part, locals)
        })
    }

    /// The alias of type member `s` that prefix `pre`, a chain of `locals` ending in a refined
    /// type, exposes (an opaque proxy's refinement).
    fn proxy_alias(&mut self, mut pre: TypeId, s: SymbolId, locals: &[SymbolId]) -> Option<TypeId> {
        while let Some((None, p)) = self.u.sym_ref(pre)
            && locals.contains(&p)
        {
            pre = self.u.info(p);
        }
        let name = self.u.interned_name(s);
        while let Type::Refined(parent, n, info) = *self.u.ty(pre) {
            if n == name {
                return self.u.type_alias(info);
            }
            pre = parent;
        }
        None
    }

    /// `tpe` with its parts that refer to `locals` replaced: a type selected from a path through
    /// one by its alias, a local value or a value selected from one by its type, but the proxy of
    /// an opaque path in place; `tpe` itself if a local value is misplaced.
    fn avoid_parts(&mut self, tpe: TypeId, locals: &[SymbolId]) -> TypeId {
        if self.misplaced_local(tpe, locals, 1, 16) {
            return tpe;
        }
        self.u.map_type(tpe, &mut |u, part| {
            let (p, x) = u.path_ref(part)?;
            if locals.contains(&x) && !u.is_type_symbol(x) {
                return Some(u.info(x)).filter(|&i| i != part);
            }
            let p = p?;
            if !mentions_any(u, p, locals) {
                return None;
            }
            if !u.is_type_symbol(x) {
                return if is_opaque_path(u, part, locals) { None } else { widened_value(u, part) };
            }
            u.referenced_alias(part).filter(|&d| d != part)
        })
    }

    /// Whether a local value of `locals` occurs in `t`, at a position of variance `variance`
    /// (1 covariant, 0 invariant, -1 contravariant), where its type cannot stand for it: other
    /// than covariantly, or contravariantly for an inline proxy, never for an opaque one; a type
    /// selected from a path through one counts by its alias, a value by its type if that is a
    /// singleton or the position covariant, else as misplaced; so does any but an opaque one in the
    /// alias of a refinement.
    fn misplaced_local(&mut self, t: TypeId, locals: &[SymbolId], variance: i8, depth: u32) -> bool {
        if depth == 0 {
            return mentions_any(self.u, t, locals);
        }
        match *self.u.ty(t) {
            Type::Sym(_, x) if !self.u.is_type_symbol(x) => self.misplaced_value(t, locals, variance, depth),
            Type::TermRef(..) => self.misplaced_value(t, locals, variance, depth),
            Type::Sym(..) | Type::TypeRef(..) => {
                let d = self.u.dealias(t);
                if d != t {
                    return self.misplaced_local(d, locals, variance, depth - 1);
                }
                let p = match *self.u.ty(t) {
                    Type::TypeRef(p, _) => Some(p),
                    Type::Sym(p, _) => p,
                    _ => None,
                };
                p.is_some_and(|p| self.misplaced_local(p, locals, 0, depth - 1))
            }
            Type::Applied(tycon, args) => {
                let class = self.u.class_symbol(tycon).filter(|&c| self.u.is_class(c));
                let variances = class.map(|c| self.u.variances(c)).unwrap_or_default();
                let mut found = self.misplaced_local(tycon, locals, 0, depth - 1);
                for i in 0..self.u.types_of(args).len() {
                    let a = self.u.types_of(args)[i];
                    let at = self.u.arg_variance(a, variances.get(i).copied().unwrap_or(0), variance);
                    found = found || self.misplaced_local(a, locals, at, depth - 1);
                }
                found
            }
            Type::Alias(x) => !only_opaque_paths(self.u, x, locals),
            Type::Bounds(lo, hi) => {
                self.misplaced_local(lo, locals, -variance, depth - 1)
                    || self.misplaced_local(hi, locals, variance, depth - 1)
            }
            Type::Or(a, b, _) | Type::And(a, b) | Type::Refined(a, _, b) => {
                self.misplaced_local(a, locals, variance, depth - 1)
                    || self.misplaced_local(b, locals, variance, depth - 1)
            }
            _ => mentions_any(self.u, t, locals),
        }
    }

    /// Whether `misplaced_local` finds a local value in value reference `t`.
    fn misplaced_value(&mut self, t: TypeId, locals: &[SymbolId], variance: i8, depth: u32) -> bool {
        let Some((p, x)) = self.u.path_ref(t) else { return false };
        if locals.contains(&x) {
            return match self.u.symbol(x).flags.has(INLINEPROXY) {
                true => variance < 0,
                false => variance < 1 && !is_opaque_path(self.u, t, locals),
            };
        }
        let Some(p) = p.filter(|&p| mentions_any(self.u, p, locals)) else { return false };
        if is_opaque_path(self.u, t, locals) {
            return false;
        }
        match widened_value(self.u, t) {
            Some(w) if variance > 0 || self.u.is_singleton(w) => {
                self.misplaced_local(w, locals, variance, depth - 1)
            }
            Some(_) => true,
            None => self.misplaced_local(p, locals, 0, depth - 1),
        }
    }

    /// Whether type `t` refers to symbol `s`.
    pub fn mentions(&mut self, t: TypeId, s: SymbolId) -> bool {
        mentions_any(self.u, t, &[s])
    }
}

/// Finds the type of value reference `t`, a by-name result as its result; `None` if it has none.
pub fn widened_value(u: &mut tasty::Universe, t: TypeId) -> Option<TypeId> {
    let w = u.widen_once(t).filter(|&w| w != t)?;
    Some(u.by_name(w).unwrap_or(w))
}

/// The type of `t` if it refers to a local value of `locals` whose type is a singleton.
fn singleton_local(u: &mut tasty::Universe, t: TypeId, locals: &[SymbolId]) -> Option<TypeId> {
    let (None, x) = u.sym_ref(t)? else { return None };
    if !locals.contains(&x) || u.is_type_symbol(x) {
        return None;
    }
    let info = u.info(x);
    let info = u.by_name(info).unwrap_or(info);
    let info = u.dealias(info);
    u.is_singleton(info).then_some(info)
}

/// Whether type `t` refers to one of `syms`.
pub fn mentions_any(u: &tasty::Universe, t: TypeId, syms: &[SymbolId]) -> bool {
    u.any_part(t, &mut |u, part| u.sym_of(part).is_some_and(|x| syms.contains(&x)))
}

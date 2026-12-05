//! Selections in a retyped inline body: the members dotty's retyping would select instead, and
//! the prefixes a selection keeps.

use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::dependent_params::applied_result;
use crate::typer::type_apply::instantiate_poly;
use tasty::tags::{LOCAL, PRIVATE};
use tasty::{SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// Makes selection `t` of `name` from retyped `qualifier` select the member dotty's retyping
    /// selects instead (`selectionType`), if there is one: the member of the selection's prefix,
    /// which it keeps unless it is a path, else of the retyped qualifier's type.
    pub fn reselect(&mut self, t: TNodeId, qualifier: TNodeId, name: String) -> Result<(), Unsupported> {
        let site = match self.tpd.get(t).tpe.and_then(|tpe| self.u.sym_ref(tpe)) {
            Some((Some(prefix), _)) if !self.is_path(prefix) => Some(prefix),
            _ => self.tpd.get(qualifier).tpe,
        };
        let refused = (self.tpd.span(t), "inline expansion selecting an overriding member");
        if let Some(m) = self.reselected(t, site, name).map_err(|()| refused)? {
            let prefix = self.tpd.tpe(qualifier);
            let tpe = crate::defn::ref_type(self.u, Some(prefix), m);
            let node = self.tpd.get_mut(t);
            (node.sym, node.tpe) = (Some(m), Some(tpe));
        }
        Ok(())
    }

    /// The member named `name` that selection `t` from a qualifier of type `q` finds in the class
    /// of `q` before the owner of the selected symbol, a type for a type, a term with
    /// the selected symbol's signature for a term, abstract ones only for an abstract selected
    /// symbol: none if there is none, `Err` if there are several or it is private. A member
    /// private to its object (`private[this]`, a constructor parameter) counts only selected from
    /// a `this`, as dotty's `ensureAccessible` takes the non-private member otherwise.
    fn reselected(&mut self, t: TNodeId, q: Option<TypeId>, name: String) -> Result<Option<SymbolId>, ()> {
        let (Some(sym), Some(q)) = (self.tpd.sym(t), q) else { return Ok(None) };
        let owner = self.u.symbol(sym).owner;
        let concrete = !self.is_abstract(sym);
        let through_this = matches!(*self.u.ty(q), Type::This(_));
        let Some(c) = self.path_class(q) else { return Ok(None) };
        for base in self.u.linearization(c) {
            if Some(base) == owner {
                return Ok(None);
            }
            let decls = self.u.decls(base).unwrap_or_default();
            let site = crate::defn::type_ref(self.u, c);
            let same: Vec<SymbolId> = (decls.into_iter())
                .filter(|&d| {
                    let term = self.u.symbol(d).kind.is_term();
                    let flags = self.u.symbol(d).flags;
                    let object_private = flags.has(PRIVATE) && flags.has(LOCAL);
                    self.u.symbol(d).name == name
                        && (through_this || !object_private)
                        && term == self.u.symbol(sym).kind.is_term()
                        && !(concrete && self.is_abstract(d))
                        && (!term || self.u.matches(site, d, sym))
                })
                .collect();
            let public = same.iter().all(|&d| !self.u.symbol(d).flags.has(PRIVATE));
            match same[..] {
                [] => continue,
                [d] if public => return Ok(Some(d)),
                _ => return Err(()),
            }
        }
        Ok(None)
    }

    /// Gives application `t` of `fun`, if its method part selects another member than `before`,
    /// the type of applying `fun`'s retyped method type (dotty's `typedApply` and `typedTypeApply`).
    pub fn reapply(&mut self, t: TNodeId, before: Option<SymbolId>) {
        let (fun, args) = match self.tpd.tree(t) {
            T::Apply { fun, args } | T::TypeApply { fun, args } => (*fun, *args),
            _ => return,
        };
        let applied = matches!(self.tpd.tree(t), T::Apply { .. });
        let meth = self.tpd.sym(self.tpd.meth_part(fun));
        if meth == before {
            return;
        }
        let info = self.tpd.tpe(fun);
        let info = self.u.widen(info);
        let args: Vec<TypeId> = self.tpd.items(args).iter().map(|&a| self.tpd.tpe(a)).collect();
        let binding = if applied { self.u.method(info) } else { self.u.poly(info) };
        let Some(b) = binding.filter(|b| b.params.len() == args.len()) else { return };
        let (binder, names, result) = (b.binder, b.names(), b.result);
        let tpe = match applied {
            true => applied_result(self.u, result, (binder, &names), meth, &args),
            false => instantiate_poly(self.u, result, (binder, &names), &args, meth),
        };
        self.tpd.get_mut(t).tpe = Some(tpe);
    }

    /// Gives selection `t` from a qualifier of type `before` until retyped the local prefix of
    /// `local_prefix`, if it has one.
    pub fn reprefix(&mut self, t: TNodeId, before: Option<TypeId>) {
        if let Some(prefix) = before.and_then(|b| self.local_prefix(b))
            && let Some(tpe) = self.tpd.get(t).tpe
            && let Some((Some(_), s)) = self.u.sym_ref(tpe)
        {
            let prefix = self.u.revealed_opaque(prefix).unwrap_or(prefix);
            self.tpd.get_mut(t).tpe = Some(self.u.intern_type(Type::Sym(Some(prefix), s)));
        }
    }

    /// Finds the class of the widened type `t`, also through the refinements of an opaque proxy.
    pub fn path_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let mut widened = self.u.widen(t);
        while let Type::Refined(parent, ..) = *self.u.ty(widened) {
            widened = self.u.widen(parent);
        }
        self.u.class_symbol(widened)
    }

    /// Whether `t` is a reference to a term or a `this`.
    fn is_path(&self, t: TypeId) -> bool {
        match *self.u.ty(t) {
            Type::This(_) | Type::RecThis(_) | Type::TermRef(..) | Type::Skolem(..) => true,
            Type::Sym(_, s) => self.u.symbol(s).kind.is_term(),
            _ => false,
        }
    }

    /// Whether member `s` has no body: deferred in the source or without a right-hand side in TASTy.
    fn is_abstract(&self, s: SymbolId) -> bool {
        self.u.is_deferred(s) || (self.u.symbol(s).tree.is_some() && self.u.body(s).is_none())
    }

    /// The prefix of a selection from a qualifier of type `t` (dotty's `cpy.Select`): `t` if it is
    /// a reference to a stable local term or a `this`, the result type if it is one to a by-name
    /// local term.
    pub fn local_prefix(&mut self, t: TypeId) -> Option<TypeId> {
        match *self.u.ty(t) {
            Type::This(_) => Some(t),
            Type::Sym(None, s) if self.u.symbol(s).kind.is_term() => {
                if self.pure().is_stable_member(s) {
                    return Some(t);
                }
                let info = self.u.info(s);
                self.u.by_name(info)
            }
            _ => None,
        }
    }
}

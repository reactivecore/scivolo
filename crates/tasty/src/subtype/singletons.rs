//! Singleton types, their normal forms as atoms, and the atoms of singletons and named types.

use super::atoms::Atoms;
use super::refs::Meaning;
use super::{Cmp, MAX_DEPTH};
use crate::tags::PRIVATE;
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId, Universe};

impl Universe {
    /// Tells whether `t` is the type of one value, stable or not: a reference to a term or
    /// package, a `this`, `super`, constant or skolem (dotty's `SingletonType`).
    pub fn is_singleton(&self, t: TypeId) -> bool {
        match *self.ty(t) {
            Type::TermRef(..)
            | Type::This(_)
            | Type::Super(..)
            | Type::RecThis(_)
            | Type::Constant(..)
            | Type::Str(_)
            | Type::Skolem(..)
            | Type::Package(_)
            | Type::PackageName(_) => true,
            Type::Sym(_, s) => !self.symbol(s).kind.is_type(),
            _ => false,
        }
    }

    /// Tells whether `t`, dealiased, is a singleton (dotty's `isSingleton`).
    pub fn is_dealiased_singleton(&mut self, t: TypeId) -> bool {
        let dealiased = self.dealias(t);
        self.is_singleton(dealiased)
    }
}

impl Cmp<'_> {
    /// The atoms of singleton `t`: those of its underlying type if it has just one, else `t`
    /// normalized if it is stable.
    pub fn singleton_atoms(&mut self, t: TypeId, depth: u32) -> Atoms {
        let underlying = match self.u.widen_once(t) {
            Some(w) => self.atoms_at(w, depth),
            None => Atoms::Unmodelled,
        };
        match underlying {
            Atoms::Known(r) if self.u.unions().one(&r.hi).is_some() => Atoms::Known(r),
            Atoms::Unknown if self.is_stable_ref(t) => Atoms::single(self.normalized(t, depth)),
            other => other.upper(),
        }
    }

    /// The declared type of term reference `t` if it is a singleton other than `t`.
    pub fn singleton_underlying(&mut self, t: TypeId) -> Option<TypeId> {
        let n = self.named(t)?;
        let underlying = match (n.sym, *self.u.ty(t)) {
            (None, Type::TermRef(p, name)) => self.u.term_refinement_named(p, name)?,
            _ => {
                let kinds = |k| matches!(k, Kind::Val | Kind::Param | Kind::Def);
                let s = n.sym.filter(|&s| kinds(self.u.symbol(s).kind))?;
                let s = n.prefix.map_or(s, |p| self.selected_member(p, s));
                let name = self.u.interned_name(s);
                let refined = n.prefix.and_then(|p| self.u.term_refinement_named(p, name));
                refined.unwrap_or_else(|| self.u.term_type(n.prefix, s))
            }
        };
        let underlying = self.u.by_name(underlying).unwrap_or(underlying);
        let singleton = match *self.u.ty(underlying) {
            Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) | Type::Skolem(..) => true,
            Type::Sym(_, s) => self.u.symbol(s).kind.is_term(),
            _ => false,
        };
        (singleton && underlying != t).then_some(underlying)
    }

    /// The value overriding `s` nearest to the class of prefix `p`, else `s`: the member a
    /// reference to `s` through `p` denotes.
    fn selected_member(&mut self, p: TypeId, s: SymbolId) -> SymbolId {
        let widened = self.u.widen(p);
        let Some(class) = self.u.class_symbol(widened) else { return s };
        let (owner, name) = (self.u.symbol(s).owner, self.u.symbol(s).name.clone());
        for base in self.u.linearization(class) {
            if Some(base) == owner {
                break;
            }
            for d in self.u.decls_named(base, name.as_str()) {
                let m = self.u.symbol(d);
                if matches!(m.kind, Kind::Val | Kind::Param) && !m.flags.has(PRIVATE) {
                    return d;
                }
            }
        }
        s
    }

    /// Whether singleton `t` is stable: a term it refers to is no variable, no method that is
    /// not stable and no by-name parameter.
    fn is_stable_ref(&mut self, t: TypeId) -> bool {
        match self.named(t).and_then(|n| n.sym) {
            Some(s) if self.u.symbol(s).kind.is_term() => !self.is_unstable(s),
            _ => self.is_stable(t),
        }
    }

    /// The atoms of named type `t`: those below its upper bound, its object for the class of an
    /// object.
    pub fn named_atoms(&mut self, t: TypeId, depth: u32) -> Atoms {
        let Some(n) = self.named(t) else { return Atoms::Unmodelled };
        match n.meaning {
            Meaning::Abstract(_, hi) => self.atoms_at(hi, depth).upper(),
            Meaning::Class(c) if self.u.is_module_class(c) => match self.module_of(c) {
                Some(m) => {
                    let module = self.u.intern_type(Type::Sym(n.prefix, m));
                    Atoms::single(self.normalized(module, depth))
                }
                None => Atoms::Unmodelled,
            },
            Meaning::Class(_) => Atoms::Unknown,
            _ => Atoms::Unmodelled,
        }
    }

    /// The atoms of `tycon[args]`: those below the upper bound of an abstract `tycon`.
    pub fn applied_atoms(&mut self, tycon: TypeId, args: &[TypeId], depth: u32) -> Atoms {
        match self.named(tycon).map(|n| n.meaning) {
            Some(Meaning::Abstract(_, hi)) => {
                let upper = self.apply(hi, args);
                self.atoms_at(upper, depth).upper()
            }
            Some(Meaning::Class(_)) => Atoms::Unknown,
            _ => Atoms::Unmodelled,
        }
    }

    /// Singleton `t` as the singleton its underlying type is, if it is one, else in one form per
    /// value: a static term or object without prefix, another term with its prefix normalized or
    /// `this` of its owner, `this` of a class by its symbol.
    pub fn normalized(&mut self, t: TypeId, depth: u32) -> TypeId {
        if depth >= MAX_DEPTH || !self.u.is_singleton(t) {
            return t;
        }
        if let Some(w) = self.u.widen_once(t) {
            let w = self.u.dealias(w);
            if self.u.is_singleton(w) {
                return self.normalized(w, depth + 1);
            }
        }
        let (prefix, s) = match *self.u.ty(t) {
            Type::TermRef(p, name) => match self.u.resolve(p, name, false) {
                Some(s) => (Some(p), s),
                None => return t,
            },
            Type::Sym(p, s) => (p, s),
            Type::This(c) => {
                let Some(class) = self.u.class_symbol(c) else { return t };
                if let Some(module) = self.static_module(class) {
                    return self.u.intern_type(Type::Sym(None, module));
                }
                let class = self.u.intern_type(Type::Sym(None, class));
                return self.u.intern_type(Type::This(class));
            }
            _ => return t,
        };
        let owner = self.u.symbol(s).owner;
        let prefix = match (prefix, owner) {
            (_, Some(o)) if self.u.is_static_owner(o) => None,
            (Some(p), _) if !matches!(self.u.ty(p), Type::NoPrefix) => Some(self.normalized(p, depth + 1)),
            (_, Some(o)) if self.u.symbol(o).kind == Kind::Class => {
                let class = self.u.intern_type(Type::Sym(None, o));
                Some(self.u.intern_type(Type::This(class)))
            }
            _ => None,
        };
        self.u.intern_type(Type::Sym(prefix, s))
    }

    /// The object whose class is `class`, if its owner is static.
    fn static_module(&mut self, class: SymbolId) -> Option<SymbolId> {
        let owner = self.u.symbol(class).owner?;
        if !self.u.is_static_owner(owner) {
            return None;
        }
        self.module_of(class)
    }

    /// The object whose class is `class`.
    fn module_of(&mut self, class: SymbolId) -> Option<SymbolId> {
        if !self.u.is_module_class(class) {
            return None;
        }
        self.u.source_module(class)
    }
}

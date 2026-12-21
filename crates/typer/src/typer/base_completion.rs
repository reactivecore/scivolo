//! Completion of the unit's classes before a base class test, a conformance test, an erasure or
//! a member read from a path.

use super::Typer;
use crate::symbols::Completion;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Whether `t` derives from class `class`, given by its full name, the unit's classes among
    /// its base classes completed first.
    pub fn derives_from_named(&mut self, t: TypeId, class: &str) -> bool {
        let base = self.resolve_full_name(class, true);
        let t = self.u.widen(t);
        match (self.u.class_symbol(t), base) {
            (Some(c), Some(b)) => {
                self.complete_bases(c);
                self.u.derives_from(c, b)
            }
            _ => false,
        }
    }

    /// Completes the unit's classes and type members not yet completed, members of packages and
    /// classes, that `a` or `b` reach through the classes, types and values they refer to, those
    /// classes' parents and the others' infos, as a library type may reach them; only the classes
    /// while a definition is being completed, as `val x = f(Obj)` before `object Obj`. Returns
    /// whether there were any.
    pub fn complete_reached_unit_classes(&mut self, a: TypeId, b: TypeId) -> bool {
        let completing = self.syms.completions.values().any(|c| matches!(c, Completion::Completing(_)));
        let mut any = false;
        let mut attempted = FxHashSet::default();
        loop {
            let mut pending = self.reached_pending_unit_classes(a, b);
            pending.retain(|&s| (!completing || self.u.symbol(s).kind == Kind::Class) && attempted.insert(s));
            if pending.is_empty() {
                return any;
            }
            pending.sort_by_key(|s| s.0);
            pending.iter().for_each(|&s| self.complete(s));
            any = true;
        }
    }

    /// The unit's classes and type members not completed yet that `a` or `b` reach through
    /// completed definitions.
    fn reached_pending_unit_classes(&mut self, a: TypeId, b: TypeId) -> Vec<SymbolId> {
        let mut seen = FxHashSet::default();
        let mut todo = self.referred_types(a);
        todo.extend(self.referred_types(b));
        let mut pending = Vec::new();
        while let Some(s) = todo.pop() {
            if !seen.insert(s) {
                continue;
            }
            if self.is_pending_unit_class(s) {
                pending.push(s);
                continue;
            }
            match self.u.symbol(s).kind {
                Kind::Class => {
                    for p in self.u.parents(s) {
                        todo.extend(self.referred_types(p));
                    }
                }
                Kind::Type => {
                    let info = self.u.info(s);
                    todo.extend(self.referred_types(info));
                }
                Kind::Val if matches!(self.syms.completions.get(&s), None | Some(Completion::Done)) => {
                    let info = self.u.info(s);
                    todo.extend(self.referred_types(info));
                }
                _ => {}
            }
        }
        pending
    }

    /// The classes, types and values `t` refers to.
    fn referred_types(&mut self, t: TypeId) -> Vec<SymbolId> {
        let mut out = Vec::new();
        self.u.map_type(t, &mut |u, part| {
            let s = u.sym_of(part).or_else(|| u.resolve_ref(part));
            if let Some(s) = s.filter(|&s| matches!(u.symbol(s).kind, Kind::Class | Kind::Type | Kind::Val)) {
                out.push(s);
            }
            None
        });
        out
    }

    /// Whether `s` is a class or type member of the unit not completed yet, outside a method.
    fn is_pending_unit_class(&self, s: SymbolId) -> bool {
        matches!(self.syms.completions.get(&s), Some(Completion::Pending { .. }))
            && matches!(self.u.symbol(s).kind, Kind::Class | Kind::Type)
            && self.u.symbol(s).owner.is_some_and(|o| self.u.symbol(o).kind != Kind::Def)
    }

    /// Completes the classes of the parameter and result types of method `def` and the underlying
    /// values of those that are value classes, which its erasure reads (dotty's
    /// `isDerivedValueClass` forces the class's info).
    pub fn complete_erased_classes(&mut self, def: SymbolId) {
        let mut t = self.u.info(def);
        let mut types = Vec::new();
        loop {
            match *self.u.ty(t) {
                Type::Poly { result, .. } => t = result,
                Type::Method { params, result, .. } => {
                    types.extend(self.u.params_of(params).iter().map(|&(_, p)| p));
                    t = result;
                }
                _ => break types.push(t),
            }
        }
        for t in types {
            let widened = self.u.widen(t);
            let Some(c) = self.u.class_symbol(widened) else { continue };
            self.complete(c);
            if let Some(value) = self.u.underlying(c) {
                self.complete(value);
            }
        }
    }

    /// Completes the values of path `t` and of its prefixes, innermost first, and their classes
    /// with the unit's classes among their base classes, which seeing a member from `t` reads, as
    /// the synthetic companion `TreeMap` of `tpd.TreeMap` and `tpd`'s class.
    pub fn complete_path(&mut self, t: TypeId) {
        let mut path = vec![t];
        while let Type::TermRef(prefix, _) | Type::Sym(Some(prefix), _) = *self.u.ty(path[path.len() - 1]) {
            path.push(prefix);
        }
        for p in path.into_iter().rev() {
            if let Type::Sym(_, s) = *self.u.ty(p) {
                self.complete(s);
            }
            let widened = self.u.widen(p);
            if let Some(c) = self.u.class_symbol(widened) {
                self.complete_bases(c);
            }
        }
    }

    /// Whether `a` conforms to `b`; when the comparison fails after reading the info of members
    /// not completed yet, as `type P = Int` of a class defined after `f(k: Key { type P = Int })`,
    /// completes them and compares again, as dotty completes a symbol on a read of its info.
    pub fn conforms_completing(&mut self, a: TypeId, b: TypeId) -> bool {
        let mut attempted = FxHashSet::default();
        loop {
            let constraint = &mut self.constraint;
            let (ok, reads) =
                self.u.with_placeholder_reads(|u| super::type_ops::TypeOps { u, constraint }.conforms(a, b));
            if ok {
                return true;
            }
            let pending: Vec<SymbolId> = reads
                .into_iter()
                .filter(|s| matches!(self.syms.completions.get(s), Some(Completion::Pending { .. })))
                .filter(|&s| attempted.insert(s))
                .collect();
            if pending.is_empty() {
                return false;
            }
            pending.into_iter().for_each(|s| self.complete(s));
        }
    }

    /// Completes class `c` and the unit's classes among its base classes, and the unit's objects
    /// whose members the parents of classpath classes select, as `Fac.Delegate` in `object Obj
    /// extends Fac.Delegate` read from the classpath while the unit defines `object Fac`, or the
    /// signatures of its classes from Java sources.
    pub fn complete_bases(&mut self, c: SymbolId) {
        loop {
            let classes: Vec<SymbolId> = std::iter::once(c).chain(self.u.linearization(c)).collect();
            classes.iter().for_each(|&s| self.complete_java_signature_prefixes(s));
            let mut pending: Vec<SymbolId> = classes
                .iter()
                .flat_map(|&s| super::parent_prefixes::parent_prefix_classes(self.u, s))
                .collect();
            pending.extend(classes);
            pending.retain(|s| matches!(self.syms.completions.get(s), Some(Completion::Pending { .. })));
            if pending.is_empty() {
                return;
            }
            pending.into_iter().for_each(|s| self.complete(s));
        }
    }
}

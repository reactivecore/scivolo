// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The members of a class, found among its base classes.

use super::Typer;
use crate::symbols::Completion;
use names::nme;
use syntax::ast::Tree;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The members named `name` of class `c`, its base classes' included: the first type member,
    /// or the term members, of each overriding pair the one dotty's `preferSym` prefers.
    pub fn class_members(&mut self, c: SymbolId, name: &str) -> Vec<SymbolId> {
        let classes = self.completed_linearization(c);
        if name == nme::CONSTRUCTOR {
            return self.u.decls_named(c, name);
        }
        self.members_of_bases(c, &classes, name, true)
    }

    /// The members named `name` of type `t`'s class, or its intersected classes', that are not
    /// private, constructors the class's own (dotty's `nonPrivateMember`).
    pub fn non_private_members(&mut self, t: TypeId, name: &str) -> Vec<SymbolId> {
        let mut widened = self.u.widen(t);
        if matches!(self.u.ty(widened), Type::Or(..)) {
            widened = self.u.join(widened).unwrap_or(widened);
        }
        if let Type::And(a, b) = *self.u.ty(widened) {
            let mut out = self.non_private_members(a, name);
            for m in self.non_private_members(b, name) {
                if !out.contains(&m) {
                    out.push(m);
                }
            }
            return out;
        }
        let Some(c) = self.u.class_symbol(widened) else { return Vec::new() };
        let classes = self.completed_linearization(c);
        if name == nme::CONSTRUCTOR {
            let mut own = self.u.decls_named(c, name);
            own.retain(|&s| !self.u.symbol(s).flags.has(tasty::tags::PRIVATE));
            return own;
        }
        self.members_of_bases(c, &classes, name, false)
    }

    /// The members named `name` that `super` selects in class `c`: those of its base classes but
    /// `c`.
    pub fn super_members(&mut self, c: SymbolId, name: &str) -> Vec<SymbolId> {
        let classes = self.completed_linearization(c);
        self.members_of_bases(c, &classes[1..], name, true)
    }

    /// The linearization of class `c`, `c` and its base classes without TASTy completed with the
    /// unit's objects their TASTy parents select from; `Null`'s
    /// without `Object` under explicit nulls.
    fn completed_linearization(&mut self, c: SymbolId) -> Vec<SymbolId> {
        self.complete(c);
        self.complete_bases(c);
        let b = self.u.defn();
        if c == b.null && self.u.null_mode().explicit {
            return vec![b.null, b.matchable, b.any];
        }
        let classes = self.u.linearization(c);
        for &base in classes.iter().skip(1) {
            if self.u.symbol(base).tree.is_none() {
                self.complete(base);
            }
        }
        classes
    }

    /// The visible members named `name` of `classes`, base classes of `c` in linearization order,
    /// `c`'s private ones if `own_private`, those compared completed unless being completed; the
    /// methods with parameter clauses one class of the sources declares are not compared with
    /// each other (dotty's `ownDenots`).
    fn members_of_bases(
        &mut self,
        c: SymbolId,
        classes: &[SymbolId],
        name: &str,
        own_private: bool,
    ) -> Vec<SymbolId> {
        let site = crate::defn::type_ref(self.u, c);
        let name = self.u.intern_name(name);
        let mut out: Vec<SymbolId> = Vec::new();
        for &base in classes {
            let decls: Vec<SymbolId> = self.u.decls_named(base, name);
            let decls: Vec<SymbolId> = decls
                .into_iter()
                .filter(|&m| base == c && own_private || !self.u.symbol(m).flags.has(tasty::tags::PRIVATE))
                .filter(|&m| !self.u.symbol(m).flags.has(tasty::tags::INVISIBLE))
                .collect();
            for m in decls {
                if self.u.is_type_symbol(m) {
                    if !out.iter().any(|&o| self.u.is_type_symbol(o)) {
                        out.push(m);
                    }
                    continue;
                }
                let mut overridden = None;
                for (k, o) in out.clone().into_iter().enumerate() {
                    let overload = self.u.symbol(o).owner == Some(base)
                        && (self.has_param_clauses(o) && self.has_param_clauses(m)
                            || self.u.erased_method(o).0 != self.u.erased_method(m).0);
                    if self.u.is_type_symbol(o) || overload {
                        continue;
                    }
                    for s in [o, m] {
                        if self.is_pending(s) {
                            self.complete(s);
                        }
                    }
                    self.complete_overriding_types(c, classes, [o, m]);
                    if !self.signatures_differ(o, m)
                        && self.u.info_matches(site, o, m)
                        && self.same_member(site, o, m)
                    {
                        overridden = Some(k);
                        break;
                    }
                }
                match overridden {
                    Some(k) if self.concrete_replaces(c, out[k], m) => out[k] = m,
                    Some(_) => {}
                    None => out.push(m),
                }
            }
        }
        out
    }

    /// Completes the pending type members of class `c` overriding one of base classes `classes`
    /// that the types of `members` name, as `type ThisName = ClassName` of a class defined later
    /// for `def compareTo(that: ThisName)` of its base class.
    fn complete_overriding_types(&mut self, c: SymbolId, classes: &[SymbolId], members: [SymbolId; 2]) {
        let mut decls = self.u.symbol(c).decls.clone();
        decls.retain(|&d| self.u.is_type_symbol(d) && self.is_pending(d));
        for d in decls {
            let name = self.u.symbol(d).name.clone();
            let mut overridden = Vec::new();
            for &base in classes.iter().filter(|&&b| b != c) {
                overridden.extend(
                    self.u.decls_named(base, name.as_str()).into_iter().filter(|&s| self.u.is_type_symbol(s)),
                );
            }
            let infos = members.map(|s| self.u.info(s));
            if !overridden.is_empty() && infos.into_iter().any(|i| self.refers_to(i, &overridden)) {
                self.complete(d);
            }
        }
    }

    /// Whether `s` is a method of the unit with type or term parameter clauses.
    fn has_param_clauses(&self, s: SymbolId) -> bool {
        let Some(&def) = self.syms.def_trees.get(&s) else { return false };
        matches!(*self.ast.tree(def), Tree::DefDef { paramss, .. } if !self.ast.clause_items(paramss).is_empty())
    }

    /// Whether `s` is a definition of the unit not completed yet.
    fn is_pending(&self, s: SymbolId) -> bool {
        matches!(self.syms.completions.get(&s), Some(Completion::Pending { .. }))
    }
}

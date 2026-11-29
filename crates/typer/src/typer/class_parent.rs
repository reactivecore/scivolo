// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The class parent among the parent types of a class (dotty's `ensureFirstIsClass`).

use super::Typer;
use crate::defn::type_ref;
use syntax::ast::NodeId;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// `parents` with the class parent their class parents agree on first, if they do not start
    /// with a class (dotty's `ensureFirstIsClass`).
    pub fn ensure_first_is_class(&mut self, parents: Vec<TypeId>) -> Vec<TypeId> {
        let first = parents.first().and_then(|&p| self.u.class_symbol(p));
        if first.is_some_and(|c| !self.u.is_trait(c)) {
            return parents;
        }
        let mut pcls = self.defn.object;
        for &p in &parents {
            let class = self.u.class_symbol(p);
            let candidate = self.real_class_parent(class);
            if self.u.derives_from(candidate, pcls) {
                pcls = candidate;
            }
        }
        let object = type_ref(self.u, self.defn.object);
        let mut first = object;
        let monomorphic = self.u.is_static_symbol(pcls) && self.u.type_params(pcls).is_empty();
        for &p in &parents {
            let Some(base) = self.u.base_type(p, pcls) else { continue };
            let base = match monomorphic && self.u.class_symbol(p) != Some(pcls) {
                true => type_ref(self.u, pcls),
                false => base,
            };
            first = self.u.glb(first, base);
        }
        let mut out = vec![first];
        out.extend(parents);
        out
    }

    /// Reports trait `cls` of definition `tree`, whose parents are set now, if its class parent
    /// was taken as `Object` while they were completed and is a subclass of `Object`.
    pub fn check_object_parent_assumed(&mut self, cls: SymbolId, tree: NodeId) {
        if !self.object_parents_assumed.contains(&cls) {
            return;
        }
        self.object_parents_assumed.retain(|&c| c != cls);
        let first = self.u.parents(cls).first().and_then(|&p| self.u.class_symbol(p));
        let real = self.real_class_parent(first);
        if real != self.defn.object && self.u.derives_from(real, self.defn.object) {
            self.unsupported(tree, "class parent of a trait whose parents were being completed");
        }
    }

    /// The class `sym` is or, for a trait, the class its first parent leads to.
    fn real_class_parent(&mut self, sym: Option<SymbolId>) -> SymbolId {
        let Some(sym) = sym.filter(|&s| self.u.is_class(s)) else {
            return self.defn.object;
        };
        if !self.u.is_trait(sym) {
            return sym;
        }
        self.complete(sym);
        if let Some(crate::symbols::Completion::Completing(_)) = self.syms.completions.get(&sym)
            && self.u.parents(sym).is_empty()
        {
            self.object_parents_assumed.push(sym);
        }
        let first = self.u.parents(sym).first().copied();
        let parent = first.and_then(|p| self.u.class_symbol(p));
        match parent {
            Some(_) => self.real_class_parent(parent),
            None => self.defn.object,
        }
    }
}

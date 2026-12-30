// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The class parent among the parent types of a class (dotty's `ensureFirstIsClass`).

use super::Typer;
use crate::defn::type_ref;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// `parents` of class `cls` with the class parent their class parents agree on first, if they do
    /// not start with a class (dotty's `ensureFirstIsClass`); records it as provisional if a base
    /// class has no parents yet, as `Fam` for `object S extends S` completed by the parents of
    /// `trait S extends Fam[S.x.type]`.
    pub fn ensure_first_is_class(&mut self, cls: SymbolId, parents: Vec<TypeId>) -> Vec<TypeId> {
        let first = parents.first().and_then(|&p| self.u.class_symbol(p));
        if first.is_some_and(|c| !self.u.is_trait(c)) {
            return parents;
        }
        let mut pcls = self.defn.object;
        for &p in &parents {
            let class = self.u.class_symbol(p);
            let candidate = self.real_class_parent(class);
            self.complete_bases(candidate);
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
        let classes: Vec<SymbolId> = parents.iter().filter_map(|&p| self.u.class_symbol(p)).collect();
        if classes.into_iter().any(|c| self.u.has_base_without_parents(c)) {
            self.provisional_superclasses.push(cls);
        }
        let mut out = vec![first];
        out.extend(parents);
        out
    }

    /// Finds the class parent of `cls`, whose definition is typed or whose class parent another class
    /// takes, again if it was provisional when `cls` was completed (dotty's
    /// `ensureCorrectSuperClass`); tells whether it is final now.
    pub fn ensure_correct_superclass(&mut self, cls: SymbolId) -> bool {
        if !self.provisional_superclasses.contains(&cls) {
            return true;
        }
        self.provisional_superclasses.retain(|&c| c != cls);
        let parents = self.u.parents(cls);
        let improved = self.ensure_first_is_class(cls, parents[1..].to_vec());
        if improved != parents {
            self.u.set_parents(cls, improved);
        }
        !self.provisional_superclasses.contains(&cls)
    }

    /// The class `sym` is or, for a trait, the class its first parent leads to, found again where a
    /// trait on the way has a provisional one.
    fn real_class_parent(&mut self, sym: Option<SymbolId>) -> SymbolId {
        let Some(sym) = sym.filter(|&s| self.u.is_class(s)) else {
            return self.defn.object;
        };
        if !self.u.is_trait(sym) {
            return sym;
        }
        self.complete(sym);
        self.ensure_correct_superclass(sym);
        let first = self.u.parents(sym).first().copied();
        let parent = first.and_then(|p| self.u.class_symbol(p));
        match parent {
            Some(_) => self.real_class_parent(parent),
            None => self.defn.object,
        }
    }
}

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/TypeOps.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala

//! The symbols the scopes of signatures and types list: the parameters and refinement members
//! the document defines, and the fake symbols standing for those it does not.

mod enter;
mod fakes;

pub use enter::opaque_self_type;
pub use fakes::{Fake, FakeId, WILDCARD};
use rustc_hash::FxHashMap;
use tasty::{Binder, NameId, SymbolId, TypeId};

/// A symbol a scope lists: one of the compiler or a fake one (dotty's `SemanticSymbol`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Linked {
    Real(SymbolId),
    Fake(FakeId),
}

/// How a scope lists its symbols: by name, or by their whole informations (dotty's `LinkMode`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkMode {
    Symlinks,
    Hardlinks,
}

/// The parameters and refinement members of a document's types by binder and name, and the fake
/// symbols made so far (dotty's `paramRefSymtab`, `refinementSymtab` and `fakeSymbols`).
#[derive(Default)]
pub struct Scopes {
    param_refs: FxHashMap<(Binder, NameId), SymbolId>,
    refinements: FxHashMap<(TypeId, NameId), SymbolId>,
    /// The binding types seen so far by their binders.
    binders: FxHashMap<Binder, TypeId>,
    /// Every fake symbol made, with its name once named.
    instances: Vec<(Fake, Option<String>)>,
    /// The fake symbols registered, each kept once, in the order they were first registered.
    registered: Vec<FakeId>,
    /// The members each member defined in the document overrides.
    overridden: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl Scopes {
    /// Starts the scopes of a document whose members override the members `overridden` tells.
    pub fn new(overridden: FxHashMap<SymbolId, Vec<SymbolId>>) -> Scopes {
        Scopes { overridden, ..Scopes::default() }
    }

    /// Lists the members `sym` overrides (dotty's `allOverriddenSymbols`).
    pub fn overridden(&self, sym: SymbolId) -> Vec<SymbolId> {
        self.overridden.get(&sym).cloned().unwrap_or_default()
    }

    /// Determines the parameter of the binding type `binder` named `name` that the document
    /// defines.
    pub fn param_ref(&self, binder: Binder, name: NameId) -> Option<SymbolId> {
        self.param_refs.get(&(binder, name)).copied()
    }

    /// Determines the member named `name` that the document defines in refinement `t`.
    pub fn refinement(&self, t: TypeId, name: NameId) -> Option<SymbolId> {
        self.refinements.get(&(t, name)).copied()
    }

    /// Records the binding type `t` of `binder`.
    pub fn bind(&mut self, binder: Binder, t: TypeId) {
        self.binders.insert(binder, t);
    }

    /// Determines the binding type of `binder` seen so far.
    pub fn binder(&self, binder: Binder) -> Option<TypeId> {
        self.binders.get(&binder).copied()
    }

    /// Makes fake symbol `fake`, unnamed (dotty's `FakeSymbol` constructors).
    pub fn make(&mut self, fake: Fake) -> FakeId {
        self.instances.push((fake, None));
        FakeId(self.instances.len() - 1)
    }

    /// Makes fake symbol `fake` and registers it for the document's symbols unless an equal one
    /// is registered (dotty's `registerFakeSymbol`).
    pub fn register(&mut self, fake: Fake) -> FakeId {
        let id = self.make(fake);
        if !self.registered.iter().any(|&r| self.instances[r.0].0 == fake) {
            self.registered.push(id);
        }
        id
    }

    /// Lists the fake symbols registered so far.
    pub fn registered(&self) -> Vec<FakeId> {
        self.registered.clone()
    }

    /// Returns fake symbol `id`.
    pub fn fake(&self, id: FakeId) -> Fake {
        self.instances[id.0].0
    }
}

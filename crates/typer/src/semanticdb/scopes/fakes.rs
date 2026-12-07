// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/semanticdb/SemanticSymbolBuilder.scala

use super::Scopes;
use crate::semanticdb::SymbolNames;
use tasty::{NameId, SymbolId, TypeId, Universe};

/// The name of a wildcard type parameter.
pub const WILDCARD: &str = "_";

/// A fake symbol, by its index among those a document made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FakeId(pub usize);

/// A symbol SemanticDB lists that the compiler has none for, owned by the symbol whose type
/// shows it; two are the same if their parts are (dotty's `FakeSymbol`s, case classes).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fake {
    /// A wildcard argument `_ >: L <: H` or the wildcard parameter of `F[_]`, with its bounds.
    Wildcard { owner: SymbolId, bounds: TypeId },
    /// A term parameter of a method type whose symbol the document does not define.
    TermParam { owner: SymbolId, name: NameId, tp: TypeId },
    /// A type parameter of a type lambda or polymorphic type, with its bounds.
    TypeParam { owner: SymbolId, name: NameId, tp: TypeId },
    /// A member of a refinement type.
    Refinement { owner: SymbolId, name: NameId, tp: TypeId },
}

impl Fake {
    /// Returns the symbol whose type shows the fake symbol.
    pub fn owner(self) -> SymbolId {
        match self {
            Fake::Wildcard { owner, .. }
            | Fake::TermParam { owner, .. }
            | Fake::TypeParam { owner, .. }
            | Fake::Refinement { owner, .. } => owner,
        }
    }

    /// Returns the type of the fake symbol: the bounds of a wildcard or type parameter.
    pub fn tp(self) -> TypeId {
        match self {
            Fake::Wildcard { bounds: tp, .. }
            | Fake::TermParam { tp, .. }
            | Fake::TypeParam { tp, .. }
            | Fake::Refinement { tp, .. } => tp,
        }
    }

    /// Returns the name the fake symbol shows, `_` for a wildcard (dotty's `name`).
    pub fn display_name(self, u: &Universe) -> String {
        match self {
            Fake::Wildcard { .. } => WILDCARD.to_owned(),
            Fake::TermParam { name, .. } | Fake::TypeParam { name, .. } | Fake::Refinement { name, .. } => {
                u.name(name).to_owned()
            }
        }
    }
}

impl Scopes {
    /// Names fake symbol `id` once: a wildcard or type parameter `owner[name]`, a term parameter
    /// `owner(name)`, a refinement member the next `localN` (dotty's `symbolName` of a
    /// `FakeSymbol`, cached in it).
    pub fn name(&mut self, u: &mut Universe, names: &mut SymbolNames, id: FakeId) -> String {
        if let Some(name) = &self.instances[id.0].1 {
            return name.clone();
        }
        let fake = self.instances[id.0].0;
        let shown = fake.display_name(u);
        let name = match fake {
            Fake::Wildcard { owner, .. } | Fake::TypeParam { owner, .. } => {
                names.fake_param_name(u, owner, &shown, '[', ']')
            }
            Fake::TermParam { owner, .. } => names.fake_param_name(u, owner, &shown, '(', ')'),
            Fake::Refinement { .. } => names.fresh_local(),
        };
        self.instances[id.0].1 = Some(name.clone());
        name
    }
}

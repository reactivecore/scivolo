// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Symbols.scala
//! The stub symbols of names `Symbol.required*` does not find and of the files dotty's package
//! loader enters without a definition, which answer only their name, owner and kind.

use super::package_values::PACKAGE_VALUE;
use super::symbols::local;
use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::tags::OBJECT;
use tasty::{Flags, Kind, SymbolId};

/// The operations a stub symbol answers; `flags` is read for `toString` and the kind tests,
/// `flagsKnown` for `Symbol.flags`, which dotty refuses with E111.
const ANSWERED: [&str; 5] = ["name", "fullName", "owner", "kind", "flags"];

/// The refusal of an operation on a stub symbol but its name, owner and kind.
const STUB_USE: Refusal = Refusal::gap("a symbol without a definition beyond its name, owner and kind");

impl Host {
    /// Makes the stub symbol dotty's `newStubSymbol` gives for name `name` that term `owner`
    /// lacks: a class for a type name, else an object's value, owned by `owner`'s module class
    /// for an object; a new one each time, entered nowhere.
    pub fn stub(&mut self, owner: SymbolId, name: &str, is_type: bool) -> SymbolId {
        let owner = match self.u.is_module(owner) {
            true => self.u.module_class(owner).unwrap_or(owner),
            false => owner,
        };
        let (kind, flags) = match is_type {
            true => (Kind::Class, Flags::default()),
            false => (Kind::Val, Flags::default().with(OBJECT)),
        };
        let s = local(&mut self.u, name, kind, owner, flags);
        self.made.stubs.insert(s);
        s
    }

    /// Finds or makes the symbol of kind `kind` named `name`, an object's or its class if
    /// `object`, that dotty's package loader enters into package `pkg` for a file of the class
    /// path without a definition, as class `M` for the file `M.class` of an object `M`: a stub,
    /// the same for the rest of the expansion.
    pub fn loader_stub(&mut self, pkg: SymbolId, name: &str, kind: Kind, object: bool) -> SymbolId {
        let key = (pkg, name.to_owned(), kind.is_term());
        if let Some(&s) = self.made.loader_stubs.get(&key) {
            return s;
        }
        let flags = if object { Flags::default().with(OBJECT) } else { Flags::default() };
        let s = local(&mut self.u, name, kind, pkg, flags);
        self.made.stubs.insert(s);
        self.made.loader_stubs.insert(key, s);
        s
    }

    /// Determines whether `s` is a stub symbol.
    pub fn is_stub(&self, s: SymbolId) -> bool {
        self.made.stubs.contains(&s)
    }

    /// Refuses operation `op` on `args` if one of them may be a stub symbol and `op` is not one a
    /// stub answers: no type or tree gets a stub.
    pub fn refuse_stub_use(&self, op: &str, args: &[i32]) -> Fallible<()> {
        if self.made.stubs.is_empty() || ANSWERED.contains(&op) {
            return Ok(());
        }
        let sym = |&n: &i32| SymbolId((n & !PACKAGE_VALUE) as u32);
        match args.iter().filter(|&&n| n >= 0).any(|n| self.is_stub(sym(n))) {
            true => Err(STUB_USE),
            false => Ok(()),
        }
    }
}

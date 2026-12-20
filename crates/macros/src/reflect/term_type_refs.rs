// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! `Symbol.typeRef` of a term: dotty's `TypeRef(owner.thisType, term)`, which the universe has no
//! type for. The host numbers it apart.

use super::encode::Encode;
use super::{Answer, Fallible};
use crate::host::Host;
use tasty::SymbolId;
use typer::Refusal;

/// The refusal of another operation on a type reference to a term.
pub const TERM_TYPE_REF: Refusal = Refusal::gap("this operation on Symbol.typeRef of a term");

/// The kind `TypeRef` of `typeKind`.
const TYPE_REF_KIND: i32 = 1;

impl Host {
    /// Numbers the type reference to term `s`, with the number it already has if it has one.
    pub fn term_type_ref(&mut self, s: SymbolId) -> Fallible<i32> {
        if let Some((&n, _)) = self.term_type_refs.iter().find(|&(_, &t)| t == s) {
            return Ok(n as i32);
        }
        let term_ref = self.symbol_ref(s);
        let n = self.add_type_apart(term_ref);
        self.term_type_refs.insert(n, s);
        Ok(n as i32)
    }

    /// Answers operation `op` on `args` if its argument is a type reference to a term: its kind
    /// and its type symbol, the term. `None` for another argument, or an operation refused.
    pub fn on_term_type_ref(&mut self, op: &str, args: &[i32]) -> Option<Answer> {
        let &[n] = args else { return None };
        let &term = self.term_type_refs.get(&u32::try_from(n).ok()?)?;
        let mut out = (Vec::new(), None);
        let put = match op {
            "typeKind" => TYPE_REF_KIND.put(self, &mut out),
            "typeSymbol" => term.put(self, &mut out),
            _ => return None,
        };
        Some(put.map(|()| out))
    }
}

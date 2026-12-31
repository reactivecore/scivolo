// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Rejecting a conversion method by the class it gives before its type parameters are made type
//! variables (dotty's `SelectionProto.isMatchedBy`).

use super::super::super::Typer;
use super::classes::nominal;
use tasty::{SymbolId, Type};

/// Tells whether conversion method `sym` gives, after its clauses, a value of a class without a
/// member `name`, as `implicit def m[A](a: A): Ops[A]` for a `foo` that `Ops` does not have. Types
/// other than a class type (type parameters, refined, context functions) and classes still being
/// completed never reject. Memoized per method and name in `ImplicitMemos::view_results`.
pub fn gives_other_member(t: &mut Typer<'_>, sym: SymbolId, name: &str) -> bool {
    let key = (sym, t.u.intern_name(name));
    if let Some(&other) = t.implicit_memos.view_results.get(&key) {
        return other;
    }

    let mut result = t.u.info(sym);
    let mut explicit_clauses = 0;
    loop {
        result = match *t.u.ty(result) {
            Type::Poly { result, .. } => result,
            Type::Method { result, implicit, .. } => {
                explicit_clauses += u32::from(!implicit);
                result
            }
            _ => break,
        };
    }
    let result = t.u.dealias(result);
    let other =
        explicit_clauses == 1 && nominal(t, result).is_some() && t.type_members(result, name).is_empty();
    t.implicit_memos.view_results.insert(key, other);
    other
}

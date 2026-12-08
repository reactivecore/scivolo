// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/SymbolInformation.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Access.scala

use super::{SymbolKinds, field, is_package_object};
use crate::semanticdb::SymbolNames;
use crate::semanticdb::overloads::is_java;
use crate::semanticdb::proto::Message;
use tasty::tags::{INLINE, LOCAL, MACRO, OBJECT, PRIVATE, PROTECTED, TRAIT};
use tasty::{Kind, SymbolId, Universe};

/// The values of `SymbolInformation.Kind`.
pub mod kind {
    pub const UNKNOWN: i32 = 0;
    pub const LOCAL: i32 = 19;
    pub const FIELD: i32 = 20;
    pub const METHOD: i32 = 3;
    pub const CONSTRUCTOR: i32 = 21;
    pub const MACRO: i32 = 6;
    pub const TYPE: i32 = 7;
    pub const PARAMETER: i32 = 8;
    pub const SELF_PARAMETER: i32 = 17;
    pub const TYPE_PARAMETER: i32 = 9;
    pub const OBJECT: i32 = 10;
    pub const PACKAGE: i32 = 11;
    pub const PACKAGE_OBJECT: i32 = 12;
    pub const CLASS: i32 = 13;
    pub const TRAIT: i32 = 14;
    pub const INTERFACE: i32 = 18;
}

/// The field numbers of the cases of `Access`.
mod access {
    pub const PRIVATE: u32 = 1;
    pub const PRIVATE_THIS: u32 = 2;
    pub const PRIVATE_WITHIN: u32 = 3;
    pub const PROTECTED: u32 = 4;
    pub const PROTECTED_THIS: u32 = 5;
    pub const PROTECTED_WITHIN: u32 = 6;
    pub const PUBLIC: u32 = 7;
}

/// The kind of a symbol and its encoded `Access`.
pub struct KindAccess {
    pub kind: i32,
    pub access: Option<Message>,
}

/// Determines the `SymbolInformation.Kind` of `sym` with `kinds` and its `Access`, naming its
/// access qualifier (dotty's `symbolKind` and `symbolAccess`).
pub fn kind_and_access(
    u: &mut Universe,
    names: &mut SymbolNames,
    sym: SymbolId,
    kinds: SymbolKinds,
) -> KindAccess {
    let kind = symbol_kind(u, names, sym, kinds);
    KindAccess { kind, access: symbol_access(u, names, sym, kind) }
}

/// Determines the `SymbolInformation.Kind` of `sym`: type parameter, parameter, local, macro for
/// an `inline` method, constructor, self, method for a method or a `val` or `var`, package object,
/// object, package, interface, trait, class, type, field for a parameter of a class.
fn symbol_kind(u: &mut Universe, names: &SymbolNames, sym: SymbolId, kinds: SymbolKinds) -> i32 {
    let s = u.symbol(sym);
    let (k, flags) = (s.kind, s.flags);
    let owner_kind = s.owner.map(|o| u.symbol(o).kind);
    let class_owner = owner_kind == Some(Kind::Class);
    match k {
        Kind::TypeParam => kind::TYPE_PARAMETER,
        Kind::Param if !class_owner => kind::PARAMETER,
        _ if k.is_term() && owner_kind.is_some_and(Kind::is_term) => kind::LOCAL,
        Kind::Def if flags.has(INLINE) || flags.has(MACRO) => kind::MACRO,
        _ if u.is_constructor(sym) => kind::CONSTRUCTOR,
        _ if names.is_self(sym) => kind::SELF_PARAMETER,
        Kind::Def => kind::METHOD,
        _ if kinds.is_var_or_val() => kind::METHOD,
        _ if is_package_object(u, sym) => kind::PACKAGE_OBJECT,
        _ if flags.has(OBJECT) => kind::OBJECT,
        Kind::Package => kind::PACKAGE,
        Kind::Class if flags.has(TRAIT) && is_java(u, sym) => kind::INTERFACE,
        Kind::Class if flags.has(TRAIT) => kind::TRAIT,
        Kind::Class => kind::CLASS,
        Kind::Type => kind::TYPE,
        Kind::Param => kind::FIELD,
        _ => 0,
    }
}

/// Encodes the `Access` of `sym` of kind `kind`, naming its access qualifier; none for a local,
/// a parameter, a package or a package object.
fn symbol_access(u: &mut Universe, names: &mut SymbolNames, sym: SymbolId, kind: i32) -> Option<Message> {
    use kind::{LOCAL as L, PACKAGE, PACKAGE_OBJECT, PARAMETER, SELF_PARAMETER, TYPE_PARAMETER};
    if matches!(kind, L | PARAMETER | SELF_PARAMETER | TYPE_PARAMETER | PACKAGE | PACKAGE_OBJECT) {
        return None;
    }
    let flags = u.symbol(sym).flags;
    let mut within = Message::default();
    let number = match u.access_qualifier(sym) {
        Some(q) => {
            within.string(field::WITHIN_SYMBOL, &names.name(u, q, None));
            if flags.has(PROTECTED) { access::PROTECTED_WITHIN } else { access::PRIVATE_WITHIN }
        }
        None if flags.has(PRIVATE) && flags.has(LOCAL) => access::PRIVATE_THIS,
        None if flags.has(PRIVATE) => access::PRIVATE,
        None if flags.has(PROTECTED) && flags.has(LOCAL) => access::PROTECTED_THIS,
        None if flags.has(PROTECTED) => access::PROTECTED,
        None => access::PUBLIC,
    };
    let mut out = Message::default();
    out.message(number, &within);
    Some(out)
}

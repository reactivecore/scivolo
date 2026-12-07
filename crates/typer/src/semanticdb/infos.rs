// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/SymbolInformation.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Access.scala

//! The `SymbolInformation` of a symbol without its signature and annotations.

use super::SymbolNames;
use super::overloads::is_java;
use super::proto::Message;
use super::symbols::MANGLED_CONSTRUCTOR;
use names::nme;
use tasty::tags::{
    ABSTRACT, CASE, CONTRAVARIANT, COVARIANT, ENUM, FINAL, GIVEN, IMPLICIT, INFIX, INLINE, LAZY, LOCAL,
    MACRO, OBJECT, OPAQUE, OPEN, PRIVATE, PROTECTED, SEALED, STATIC, TRAIT, TRANSPARENT,
};
use tasty::{Kind, NameKind, SymbolId, Universe, is_package_object_name};

/// The display name of the empty package.
const EMPTY_PACKAGE: &str = "_empty_";

/// The `Language` of Scala symbols.
const SCALA: i32 = 1;

/// The field numbers of `SymbolInformation`.
mod field {
    pub const SYMBOL: u32 = 1;
    pub const KIND: u32 = 3;
    pub const PROPERTIES: u32 = 4;
    pub const DISPLAY_NAME: u32 = 5;
    pub const LANGUAGE: u32 = 16;
    pub const ACCESS: u32 = 18;
    pub const OVERRIDDEN_SYMBOLS: u32 = 19;
    /// The field of `PrivateWithinAccess` and `ProtectedWithinAccess`.
    pub const WITHIN_SYMBOL: u32 = 1;
}

/// The values of `SymbolInformation.Kind`.
mod kind {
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

/// The bits of `SymbolInformation.Property` set by a modifier tag, in dotty's order.
const PROPERTY_TAGS: [(u8, i32); 9] = [
    (SEALED, 16),
    (COVARIANT, 256),
    (CONTRAVARIANT, 512),
    (STATIC, 4096),
    (ENUM, 16384),
    (GIVEN, 65536),
    (INLINE, 131072),
    (OPEN, 262144),
    (TRANSPARENT, 524288),
];

/// The other bits of `SymbolInformation.Property`.
mod property {
    pub const ABSTRACT: i32 = 4;
    pub const FINAL: i32 = 8;
    pub const IMPLICIT: i32 = 32;
    pub const LAZY: i32 = 64;
    pub const CASE: i32 = 128;
    pub const VAL: i32 = 1024;
    pub const VAR: i32 = 2048;
    pub const PRIMARY: i32 = 8192;
    pub const INFIX: i32 = 1048576;
    pub const OPAQUE: i32 = 2097152;
}

/// What the definition tree of a symbol tells beyond its flags (dotty's `SymbolKind`s): one bit
/// each for `val`, `var`, setter, abstract and pattern-bound type.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct SymbolKinds(pub u8);

impl SymbolKinds {
    pub const VAL: u8 = 1;
    pub const VAR: u8 = 2;
    pub const SETTER: u8 = 4;
    pub const ABSTRACT: u8 = 8;
    pub const TYPE_VAL: u8 = 16;

    pub fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    /// Determines whether a `val` or `var` defines the symbol (dotty's `isVarOrVal`).
    fn is_var_or_val(self) -> bool {
        self.has(Self::VAL | Self::VAR | Self::SETTER)
    }
}

/// The information on a symbol defined in a document, without signature and annotations.
pub struct SymbolInformation {
    pub symbol: String,
    kind: i32,
    properties: i32,
    display_name: String,
    access: Option<Message>,
    overridden: Vec<String>,
}

/// What the extractor knows of a symbol beyond the universe.
pub struct InfoContext {
    pub kinds: SymbolKinds,
    /// Whether the symbol is the primary constructor of its class.
    pub primary: bool,
    /// The members the symbol overrides (dotty's `allOverriddenSymbols`).
    pub overridden: Vec<SymbolId>,
}

impl SymbolInformation {
    /// Describes `sym`, named `symbol`: its kind, properties, display name, access and the names
    /// of the members it overrides, naming them (dotty's `symbolInfo` without the signature and
    /// annotations).
    pub fn of(
        u: &mut Universe,
        names: &mut SymbolNames,
        sym: SymbolId,
        symbol: String,
        cx: InfoContext,
    ) -> Self {
        let kind = symbol_kind(u, names, sym, cx.kinds);
        let properties = properties(u, sym, cx.kinds, cx.primary);
        let display_name = display_name(u, sym);
        let access = access(u, names, sym, kind);
        let overridden = cx.overridden.iter().map(|&o| names.name(u, o, None)).collect();
        SymbolInformation { symbol, kind, properties, display_name, access, overridden }
    }

    /// Encodes the information as a `SymbolInformation` message.
    pub fn message(&self) -> Message {
        let mut out = Message::default();
        out.string(field::SYMBOL, &self.symbol);
        out.enumeration(field::KIND, self.kind);
        out.enumeration(field::PROPERTIES, self.properties);
        out.string(field::DISPLAY_NAME, &self.display_name);
        out.enumeration(field::LANGUAGE, SCALA);
        if let Some(access) = &self.access {
            out.message(field::ACCESS, access);
        }
        self.overridden.iter().for_each(|o| out.string(field::OVERRIDDEN_SYMBOLS, o));
        out
    }
}

/// Determines the `SymbolInformation.Kind` of `sym` (dotty's `symbolKind`).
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

/// Determines whether `sym` is a package object or its class (dotty's `isPackageObject`).
fn is_package_object(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let package_owner = s.owner.is_some_and(|o| u.symbol(o).kind == Kind::Package);
    let module_name = |n: &str| is_package_object_name(&format!("{n}$"));
    package_owner && (u.is_package_object(sym) || u.is_module(sym) && module_name(&s.name))
}

/// Determines the `SymbolInformation.Property` bits of `sym`; of an object's class, those of the
/// object; `primary` if it is a primary constructor (dotty's `symbolProps`).
fn properties(u: &mut Universe, sym: SymbolId, kinds: SymbolKinds, primary: bool) -> i32 {
    if u.is_module_class(sym)
        && let Some(module) = u.source_module(sym)
    {
        return properties(u, module, kinds, primary);
    }
    let s = u.symbol(sym);
    let (flags, is_type) = (s.flags, s.kind.is_type());
    let module = flags.has(OBJECT);
    let mut props = 0;
    let mut set = |on: bool, bit: i32| props |= if on { bit } else { 0 };
    set(primary, property::PRIMARY);
    set(is_type && flags.has(ABSTRACT) || kinds.has(SymbolKinds::ABSTRACT), property::ABSTRACT);
    set(flags.has(FINAL) || module && !is_type, property::FINAL);
    set(flags.has(IMPLICIT) || flags.has(GIVEN), property::IMPLICIT);
    set(flags.has(LAZY) && !module, property::LAZY);
    let case = module || is_type && !kinds.has(SymbolKinds::TYPE_VAL) || flags.has(ENUM);
    set(flags.has(CASE) && case, property::CASE);
    set(kinds.has(SymbolKinds::VAL), property::VAL);
    set(kinds.has(SymbolKinds::VAR) || kinds.has(SymbolKinds::SETTER), property::VAR);
    for (tag, bit) in PROPERTY_TAGS {
        set(flags.has(tag), bit);
    }
    set(flags.has(INFIX), property::INFIX);
    set(flags.has(OPAQUE), property::OPAQUE);
    props
}

/// Determines the name of `sym` as SemanticDB shows it: of a package object its package's, of an
/// object's class the object's (dotty's `displaySymbol`).
fn display_name(u: &mut Universe, sym: SymbolId) -> String {
    if is_package_object(u, sym)
        && let Some(owner) = u.symbol(sym).owner
    {
        return display_name(u, owner);
    }
    if u.is_module_class(sym)
        && let Some(module) = u.source_module(sym)
    {
        return display_name(u, module);
    }
    let s = u.symbol(sym);
    match s.name.as_str() {
        _ if sym == u.root() => nme::ROOT_PKG.to_owned(),
        nme::EMPTY_PACKAGE => EMPTY_PACKAGE.to_owned(),
        name if matches!(s.name_kind, NameKind::DefaultGetter(_)) => {
            name.replacen(nme::CONSTRUCTOR, MANGLED_CONSTRUCTOR, 1)
        }
        name => name.to_owned(),
    }
}

/// Encodes the `Access` of `sym` of kind `kind`, naming its access qualifier; none for a local,
/// a parameter, a package or a package object (dotty's `symbolAccess`).
fn access(u: &mut Universe, names: &mut SymbolNames, sym: SymbolId, kind: i32) -> Option<Message> {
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

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/SymbolInformation.scala

//! The `SymbolInformation` of a symbol, with a signature only for values.

mod kind_access;
mod properties;
mod typed;

use super::SymbolNames;
use super::proto::Message;
use super::symbols::MANGLED_CONSTRUCTOR;
pub use kind_access::kind;
use kind_access::{KindAccess, kind_and_access};
use names::nme;
use properties::properties;
use tasty::{Kind, NameKind, SymbolId, Universe, is_package_object_name};
pub use typed::{TypedParts, symbol_signature};

/// The display name of the empty package.
const EMPTY_PACKAGE: &str = "_empty_";

/// The simple names that end in `$` but keep it (dotty's `falseModuleClassNames`).
const FALSE_MODULE_CLASS_NAMES: [&str; 4] =
    ["Nothing$", "Null$", "scala.runtime.Nothing$", "scala.runtime.Null$"];

/// The `Language` of Scala symbols.
const SCALA: i32 = 1;

/// The field numbers of `SymbolInformation`.
mod field {
    pub const SYMBOL: u32 = 1;
    pub const KIND: u32 = 3;
    pub const PROPERTIES: u32 = 4;
    pub const DISPLAY_NAME: u32 = 5;
    pub const ANNOTATIONS: u32 = 13;
    pub const LANGUAGE: u32 = 16;
    pub const SIGNATURE: u32 = 17;
    pub const ACCESS: u32 = 18;
    pub const OVERRIDDEN_SYMBOLS: u32 = 19;
    /// The field of `PrivateWithinAccess` and `ProtectedWithinAccess`.
    pub const WITHIN_SYMBOL: u32 = 1;
}

/// What the definition tree of a symbol tells beyond its flags (dotty's `SymbolKind`s): one bit
/// each for `val`, `var`, setter, abstract and pattern-bound type.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct SymbolKinds(pub u8);

impl SymbolKinds {
    /// A `val`, also a pattern variable or a constructor parameter with a public `val`.
    pub const VAL: u8 = 1;
    /// A `var`.
    pub const VAR: u8 = 2;
    /// A setter.
    pub const SETTER: u8 = 4;
    /// A member without right-hand side.
    pub const ABSTRACT: u8 = 8;
    /// A type variable of a pattern, as `t` of `case _: List[t]`.
    pub const TYPE_VAL: u8 = 16;

    /// Determines whether one of the bits `bit` is set.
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
    symbol: String,
    kind: i32,
    properties: i32,
    display_name: String,
    typed: TypedParts,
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
    /// The signature and annotations, translated before the access and overridden members.
    pub typed: TypedParts,
}

impl SymbolInformation {
    /// Describes `sym`, named `symbol`: its kind, properties, display name, access and the names
    /// of the members it overrides, naming its access qualifier and them (dotty's `symbolInfo`
    /// without the signature and annotations).
    pub fn of(
        u: &mut Universe,
        names: &mut SymbolNames,
        sym: SymbolId,
        symbol: String,
        cx: InfoContext,
    ) -> Self {
        let KindAccess { kind, access } = kind_and_access(u, names, sym, cx.kinds);
        let properties = properties(u, sym, cx.kinds, cx.primary);
        let display_name = display_name(u, sym);
        let overridden = cx.overridden.iter().map(|&o| names.name(u, o, None)).collect();
        SymbolInformation { symbol, kind, properties, display_name, typed: cx.typed, access, overridden }
    }

    /// Describes a fake symbol named `symbol` of kind `kind` showing `display_name`, with
    /// `signature` and nothing else.
    pub fn fake(symbol: String, kind: i32, display_name: String, signature: Message) -> Self {
        let typed = TypedParts { signature: Some(signature), annotations: Vec::new() };
        SymbolInformation {
            symbol,
            kind,
            properties: 0,
            display_name,
            typed,
            access: None,
            overridden: Vec::new(),
        }
    }

    /// Encodes the information as a `SymbolInformation` message.
    pub fn message(&self) -> Message {
        let mut out = Message::default();
        out.string(field::SYMBOL, &self.symbol);
        out.enumeration(field::KIND, self.kind);
        out.enumeration(field::PROPERTIES, self.properties);
        out.string(field::DISPLAY_NAME, &self.display_name);
        self.typed.annotations.iter().for_each(|a| out.message(field::ANNOTATIONS, a));
        out.enumeration(field::LANGUAGE, SCALA);
        out.optional(field::SIGNATURE, self.typed.signature.as_ref());
        if let Some(access) = &self.access {
            out.message(field::ACCESS, access);
        }
        self.overridden.iter().for_each(|o| out.string(field::OVERRIDDEN_SYMBOLS, o));
        out
    }
}

/// Determines whether `sym` is a package object or its class (dotty's `isPackageObject`).
fn is_package_object(u: &Universe, sym: SymbolId) -> bool {
    let s = u.symbol(sym);
    let package_owner = s.owner.is_some_and(|o| u.symbol(o).kind == Kind::Package);
    let module_name = |n: &str| is_package_object_name(&format!("{n}$"));
    package_owner && (u.is_package_object(sym) || u.is_module(sym) && module_name(&s.name))
}

/// Determines the name of `sym` as SemanticDB shows it: of a package object its package's, of an
/// object's class the object's (dotty's `displaySymbol`).
fn display_name(u: &mut Universe, sym: SymbolId) -> String {
    if is_package_object(u, sym)
        && let Some(owner) = u.symbol(sym).owner
    {
        return if owner == u.root() { EMPTY_PACKAGE.to_owned() } else { display_name(u, owner) };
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
        _ => unmangled_name(u, sym).to_owned(),
    }
}

/// Determines `sym`'s name without the `$` that ends an object's class name, also a simple name
/// that ends in `$` but for `$`, `Nothing$` and `Null$`: `ex` of `ex$` (dotty's
/// `stripModuleClassSuffix`).
pub fn unmangled_name(u: &Universe, sym: SymbolId) -> &str {
    let s = u.symbol(sym);
    let name = s.name.as_str();
    let simple = s.name_kind == NameKind::Simple && !FALSE_MODULE_CLASS_NAMES.contains(&name);
    match name.strip_suffix('$') {
        Some(stripped) if u.is_module_class(sym) || simple && !stripped.is_empty() => stripped,
        _ => name,
    }
}

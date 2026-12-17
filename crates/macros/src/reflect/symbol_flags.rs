// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The flags of symbols: the bits of the TASTy modifier tags, with bits 2 to 5 for `Method`,
//! `Package`, `Param` and `AbsOverride`, bit 50 for `JavaDefined`, bit 51 for `Scala2x` and bit
//! 53 for `Deferred`.

use super::Fallible;
use super::symbols::METHOD;
use crate::host::Host;
use tasty::tags::{
    ABSTRACT, ENUM, FINAL, LAZY, OBJECT, OPAQUE, OVERRIDE, PARAMsetter, PROTECTED, PROTECTEDqualified, STABLE,
};
use tasty::{Kind, SymbolId};

const PACKAGE: u32 = 3;
const PARAM: u32 = 4;
const ABS_OVERRIDE: u32 = 5;
const JAVA_DEFINED: u32 = 50;
const SCALA2X: u32 = 51;
/// The bit of `Flags.Deferred`.
pub const DEFERRED: u32 = 53;

impl Host {
    /// The flags of `s` as dotty's `TreeUnpickler` reads them (`readModifiers`, `normalizeFlags`),
    /// but for `NoInits` and the `StableRealizable` of a constructor or of a value an import
    /// path names; `Enum` for a Java enum class and its constants.
    pub fn flags(&mut self, s: SymbolId) -> u64 {
        let deferred = if self.is_deferred(s) { 1 << DEFERRED } else { 0 };
        let java = self.u.is_java_defined(s);
        let java_enum = self.u.is_java_enum(s) || self.u.is_java_enum_value(s);
        let java_enum = if java_enum { 1 << ENUM } else { 0 };
        let sym = self.u.symbol(s);
        let has = |tag: u8| sym.flags.has(tag);
        let bit = |tag: u8| 1u64 << tag;
        let mut bits = sym.flags.0 & !0b11;
        if has(PROTECTEDqualified) {
            bits |= bit(PROTECTED);
        }
        if sym.kind.is_term() && has(ABSTRACT) && has(OVERRIDE) {
            bits = bits & !bit(ABSTRACT) | 1 << ABS_OVERRIDE;
        }
        if has(OBJECT) {
            bits |= bit(FINAL) | if sym.kind.is_term() { bit(LAZY) | bit(STABLE) } else { 0 };
        }
        if has(ENUM) && sym.kind == Kind::Val && !java {
            bits |= bit(STABLE);
        }
        let in_class = sym.owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        bits | deferred
            | if java { 1 << JAVA_DEFINED } else { 0 }
            | java_enum
            | match sym.kind {
                Kind::Class if self.u.is_scala2(s) => 1 << SCALA2X,
                Kind::Def => 1 << METHOD,
                Kind::Package => 1 << PACKAGE | 1 << JAVA_DEFINED | bit(OBJECT) | bit(FINAL),
                Kind::Param if in_class => bit(PARAMsetter),
                Kind::Param | Kind::TypeParam => 1 << PARAM,
                _ => 0,
            }
    }

    /// Determines whether `flags` gives all of dotty's flags of `s`: those of a method of a Java
    /// class read from a class file, and those of a value, parameter or method but a constructor
    /// of Scala 3 code, from TASTy or source. Only `Symbol.flags` asks, so it refuses as
    /// `completed` does.
    pub fn flags_known(&mut self, s: SymbolId) -> Fallible<bool> {
        self.completed(s)?;
        let sym = self.u.symbol(s);
        let (kind, owner) = (sym.kind, sym.owner);
        let java_class = |o: SymbolId| self.u.is_from_classfile(o) && !self.u.symbol(o).flags.has(OBJECT);
        if kind == Kind::Def && owner.is_some_and(java_class) {
            return Ok(true);
        }
        let scala2_pickle = |o: SymbolId| self.u.is_scala2(o) && self.u.symbol(o).tree.is_none();
        Ok(kind.is_term()
            && !self.u.is_constructor(s)
            && !self.u.is_java_defined(s)
            && !owner.is_some_and(scala2_pickle))
    }

    /// Whether `s` is a value or method member of a class without a definition, but for a
    /// constructor, an abstract type member, an opaque type alias or a local value
    /// `Symbol.newVal` made with `Flags.Deferred`.
    pub fn is_deferred(&mut self, s: SymbolId) -> bool {
        if self.made.deferred.contains(&s) {
            return true;
        }
        let sym = self.u.symbol(s);
        let (kind, tasty, opaque) = (sym.kind, sym.tree.is_some(), sym.flags.has(OPAQUE));
        if !sym.owner.is_some_and(|o| self.u.is_class(o)) || self.u.is_constructor(s) {
            return false;
        }
        match kind {
            Kind::Val | Kind::Def if tasty => self.u.body(s).is_none(),
            Kind::Val | Kind::Def => self.u.is_deferred(s),
            Kind::Type => {
                let info = self.u.info(s);
                let info = self.u.lambda(info).map_or(info, |l| l.result);
                opaque || self.u.bounds(info).is_some()
            }
            _ => false,
        }
    }
}

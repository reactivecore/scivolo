// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The flags of symbols: the bits of the TASTy modifier tags, with bits 2 to 5 for `Method`,
//! `Package`, `Param` and `AbsOverride`, bit 50 for `JavaDefined`, bit 51 for `Scala2x`, bit 52
//! for `JavaAnnotation`, bit 53 for `Deferred` and bit 54 for `NoInits`.

use super::symbols::METHOD;
use crate::host::Host;
use tasty::tags::{
    ABSTRACT, ENUM, FINAL, LAZY, OBJECT, OPAQUE, OPEN, OVERRIDE, PARAMsetter, PROTECTED, PROTECTEDqualified,
    STABLE, STATIC, TRANSPARENT,
};
use tasty::{ClassOrigin, Kind, SymbolId};

const PACKAGE: u8 = 3;
/// The bit of `Flags.Param`.
pub const PARAM: u8 = 4;
/// The bit of `Flags.AbsOverride`.
pub const ABS_OVERRIDE: u8 = 5;
/// The bit of `Flags.JavaDefined`.
pub const JAVA_DEFINED: u8 = 50;
const SCALA2X: u8 = 51;
/// The bit of `Flags.JavaAnnotation`.
pub const JAVA_ANNOTATION: u8 = 52;
/// The bit of `Flags.Deferred`.
pub const DEFERRED: u8 = 53;
/// The bit of `Flags.NoInits`.
const NO_INITS: u8 = 54;

impl Host {
    /// Determines the flags of `s`: those of a Java definition (`java_flags`), of a class dotty
    /// makes itself (`builtin_flags`) or of a Scala definition.
    pub fn flags(&mut self, s: SymbolId) -> u64 {
        let scala = self.scala_flags(s);
        self.java_flags(s, scala).unwrap_or(scala | self.builtin_flags(s))
    }

    /// The flags dotty gives a class it makes itself besides those of the library's
    /// (`Definitions`).
    fn builtin_flags(&self, s: SymbolId) -> u64 {
        let defn = self.u.defn();
        match s {
            _ if s == defn.object => 1 << TRANSPARENT | 1 << JAVA_DEFINED,
            _ if s == defn.any => 1 << OPEN | 1 << TRANSPARENT,
            _ if s == defn.nothing || s == defn.null => 1 << OPEN,
            _ => 0,
        }
    }

    /// Determines the flags of `s` as dotty's `TreeUnpickler` reads them (`readModifiers`,
    /// `normalizeFlags`), but for the `NoInits` of a class not read from the class path's TASTy
    /// and the `StableRealizable` of a constructor. Adds
    /// `StableRealizable` to a value the run uses as a path (`Universe::note_stable_path`) and to
    /// a constant of a Java enum of the run's Java sources, `Enum` to a Java enum class and its
    /// constants, and `JavaStatic` to an object in an object of an earlier run of the suspended
    /// files, which dotty's back end flags in that run.
    fn scala_flags(&mut self, s: SymbolId) -> u64 {
        let deferred = if self.is_deferred(s) { 1 << DEFERRED } else { 0 };
        let java = self.u.is_java_defined(s);
        let java_value = self.u.is_java_enum_value(s);
        let java_enum = if self.u.is_java_enum(s) || java_value { 1 << ENUM } else { 0 };
        let stable = self.u.is_used_as_path(s) || java_value && self.in_java_source(s);
        let static_object = self.is_earlier_run_static_object(s);
        let sym = self.u.symbol(s);
        let has = |tag: u8| sym.flags.has(tag);
        let bit = |tag: u8| 1u64 << tag;
        let mut bits = sym.flags.0 & !0b11;
        if has(PROTECTEDqualified) {
            bits |= bit(PROTECTED);
        }
        if sym.kind.is_term() && has(ABSTRACT) && has(OVERRIDE) {
            bits = bits & !(bit(ABSTRACT) | bit(OVERRIDE)) | 1 << ABS_OVERRIDE;
        }
        if has(OBJECT) {
            bits |= bit(FINAL) | if sym.kind.is_term() { bit(LAZY) | bit(STABLE) } else { 0 };
        }
        if has(ENUM) && sym.kind == Kind::Val && !java || stable {
            bits |= bit(STABLE);
        }
        if static_object {
            bits |= bit(STATIC);
        }
        let in_class = sym.owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        let no_inits = sym.kind == Kind::Class && self.is_class_path_tasty(s) && self.u.has_no_inits_flag(s);
        bits | deferred
            | if no_inits { 1 << NO_INITS } else { 0 }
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

    /// Determines whether `s` is defined in a class an earlier run of the suspended files compiled.
    pub fn in_earlier_run(&self, s: SymbolId) -> bool {
        self.u.class_origin(self.top_level(s)) == Some(ClassOrigin::EarlierRun)
    }

    /// Finds the definition in a package that is or holds `s`.
    pub fn top_level(&self, s: SymbolId) -> SymbolId {
        let mut top = s;
        while let Some(o) = self.u.symbol(top).owner.filter(|&o| self.u.symbol(o).kind != Kind::Package) {
            top = o;
        }
        top
    }

    /// Determines whether `s` is an object in an object, not in a class, of an earlier run of the
    /// suspended files, a static field whose symbol dotty's back end (`genBCode`) flags
    /// `JavaStatic` in that run.
    fn is_earlier_run_static_object(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        let in_object =
            sym.owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class && self.u.is_static_module(o));
        sym.kind == Kind::Val && sym.flags.has(OBJECT) && in_object && self.in_earlier_run(s)
    }

    /// Determines whether `s` is a class read from a TASTy file of the class path.
    pub fn is_class_path_tasty(&self, s: SymbolId) -> bool {
        let tasty = self.u.symbol(s).tree.is_some() && !self.u.is_java_defined(s);
        tasty && matches!(self.u.class_origin(s), Some(ClassOrigin::Entry { .. }))
    }

    /// Determines whether `s` is defined in a class of the run's Java sources.
    fn in_java_source(&self, s: SymbolId) -> bool {
        self.u.symbol(s).owner.is_some_and(|o| self.u.class_origin(o) == Some(ClassOrigin::JavaSource))
    }

    /// Determines whether `s` is a value or method member of a class without a definition but a
    /// constructor or the setter of a `var` class parameter, an abstract type member, an opaque
    /// type alias, a type parameter read from the class path's TASTy or a local value
    /// `Symbol.newVal` made with `Flags.Deferred`.
    pub fn is_deferred(&mut self, s: SymbolId) -> bool {
        if self.made.deferred.contains(&s) {
            return true;
        }
        let sym = self.u.symbol(s);
        if sym.kind == Kind::TypeParam {
            return self.is_class_path_tasty(self.top_level(s));
        }
        let (kind, tasty, opaque) = (sym.kind, sym.tree.is_some(), sym.flags.has(OPAQUE));
        if !sym.owner.is_some_and(|o| self.u.is_class(o)) || self.u.is_constructor(s) {
            return false;
        }
        match kind {
            Kind::Val | Kind::Def if tasty => self.u.is_tasty_deferred(s),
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

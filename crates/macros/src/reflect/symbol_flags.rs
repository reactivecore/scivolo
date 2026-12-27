// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The flags of symbols: the bits of the TASTy modifier tags, with bits 2 to 5 for `Method`,
//! `Package`, `Param` and `AbsOverride`, bit 50 for `JavaDefined`, bit 51 for `Scala2x`, bit 53
//! for `Deferred` and bit 54 for `NoInits`.

use super::Fallible;
use super::symbols::METHOD;
use crate::host::Host;
use tasty::tags::{
    ABSTRACT, ENUM, FINAL, LAZY, MUTABLE, OBJECT, OPAQUE, OVERRIDE, PARAMsetter, PROTECTED,
    PROTECTEDqualified, STABLE, STATIC,
};
use tasty::{ClassOrigin, Kind, SymbolId};

const PACKAGE: u32 = 3;
const PARAM: u32 = 4;
const ABS_OVERRIDE: u32 = 5;
const JAVA_DEFINED: u32 = 50;
const SCALA2X: u32 = 51;
/// The bit of `Flags.Deferred`.
pub const DEFERRED: u32 = 53;
/// The bit of `Flags.NoInits`.
const NO_INITS: u32 = 54;

impl Host {
    /// Determines the flags of `s` as dotty's `TreeUnpickler` reads them (`readModifiers`,
    /// `normalizeFlags`), but for the `NoInits` of a class not read from the class path's TASTy
    /// and the `StableRealizable` of a constructor. Adds
    /// `StableRealizable` to a value the run uses as a path (`Universe::note_stable_path`) and to
    /// a constant of a Java enum of the run's Java sources, `Enum` to a Java enum class and its
    /// constants, and `JavaStatic` to an object in an object of an earlier run of the suspended
    /// files, which dotty's back end flags in that run.
    pub fn flags(&mut self, s: SymbolId) -> u64 {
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

    /// Determines whether `flags` gives all of dotty's flags of `s`: those of a method of a Java
    /// class read from a class file, those of a class read from the class path's TASTy, and those
    /// of a value, parameter or method but a constructor of Scala 3 code, from TASTy or source.
    /// Not known is the `StableRealizable` of a value or parameter where trees that may use it as
    /// a path go untyped: those of an earlier run of the suspended files for its definitions, any
    /// other file's bodies under `--file-group`.
    /// Only `Symbol.flags` asks, so it refuses as `completed` does.
    pub fn flags_known(&mut self, s: SymbolId) -> Fallible<bool> {
        self.completed(s)?;
        let sym = self.u.symbol(s);
        let (kind, owner) = (sym.kind, sym.owner);
        let java_class = |o: SymbolId| self.u.is_from_classfile(o) && !self.u.symbol(o).flags.has(OBJECT);
        if kind == Kind::Def && owner.is_some_and(java_class) {
            return Ok(true);
        }
        if kind == Kind::Class {
            return Ok(self.is_class_path_tasty(s));
        }
        let scala2_pickle = |o: SymbolId| self.u.is_scala2(o) && self.u.symbol(o).tree.is_none();
        Ok(kind.is_term()
            && !self.u.is_constructor(s)
            && !self.u.is_java_defined(s)
            && !owner.is_some_and(scala2_pickle)
            && !self.may_be_used_as_path_unseen(s))
    }

    /// Determines whether trees the run does not type may use value or parameter `s` as a path,
    /// so that its `StableRealizable` is not known: under `--file-group`, only a member another
    /// file can name.
    fn may_be_used_as_path_unseen(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        let value =
            matches!(sym.kind, Kind::Val | Kind::Param) && !sym.flags.has(OBJECT) && !sym.flags.has(MUTABLE);
        let partial = self.u.paths_partial() && !self.is_local(s);
        value && !self.u.is_used_as_path(s) && (partial || self.in_earlier_run(s))
    }

    /// Determines whether `s` is local: a term owns it or one of its owners.
    fn is_local(&self, s: SymbolId) -> bool {
        let mut owner = self.u.symbol(s).owner;
        while let Some(o) = owner {
            if self.u.symbol(o).kind.is_term() {
                return true;
            }
            owner = self.u.symbol(o).owner;
        }
        false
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
    fn is_class_path_tasty(&self, s: SymbolId) -> bool {
        let tasty = self.u.symbol(s).tree.is_some() && !self.u.is_java_defined(s);
        tasty && matches!(self.u.class_origin(s), Some(ClassOrigin::Entry { .. }))
    }

    /// Determines whether `s` is defined in a class of the run's Java sources.
    fn in_java_source(&self, s: SymbolId) -> bool {
        self.u.symbol(s).owner.is_some_and(|o| self.u.class_origin(o) == Some(ClassOrigin::JavaSource))
    }

    /// Determines whether `s` is a value or method member of a class without a definition but a
    /// constructor or the setter of a `var` class parameter, an abstract type member, an opaque
    /// type alias or a local value `Symbol.newVal` made with `Flags.Deferred`.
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

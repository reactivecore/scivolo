// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileConstants.scala
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//   compiler/src/dotty/tools/dotc/parsing/JavaParsers.scala
//! The flags of Java classes, their objects, members and parameters as dotty gives them from
//! class files (`FlagTranslation`) and Java sources (`JavaParsers`).

use super::symbol_flags::{ABS_OVERRIDE, DEFERRED, JAVA_ANNOTATION, JAVA_DEFINED, PARAM};
use super::symbols::METHOD;
use crate::host::Host;
use classfile::{
    ACC_ABSTRACT, ACC_ANNOTATION, ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_NATIVE, ACC_PRIVATE, ACC_PROTECTED,
    ACC_STATIC,
};
use names::nme;
use tasty::tags::{
    ABSTRACT, CASE, ENUM, FINAL, LAZY, LOCAL, MUTABLE, OBJECT, OVERRIDE, PRIVATE, PROTECTED, SEALED, STABLE,
    STATIC, SYNTHETIC, TRAIT,
};
use tasty::{JavaClassAccess, Kind, SymbolId};
use typer::protected_access::is_jdk;

impl Host {
    /// Determines the flags of `s` if it is a Java class (`is_java_class`), its object or the
    /// object's class, a member or type parameter of one or a parameter of its methods, from its
    /// access flags, else, for a library class without a JDK, from `scala`, its flags as a Scala
    /// definition; `None` for a Scala definition and for the members of `java.lang.Object`, which
    /// dotty makes itself (`Definitions.ObjectClass`). A Java enum of a class file is `Final` or
    /// not as the file says, not `Abstract | Sealed` as in dotty once a constant was completed.
    pub fn java_flags(&mut self, s: SymbolId, scala: u64) -> Option<u64> {
        let sym = self.u.symbol(s);
        let (kind, owner) = (sym.kind, sym.owner?);
        let object = sym.flags.has(OBJECT);
        let class = match kind {
            Kind::Class => s,
            Kind::Val if object => self.u.module_class(s)?,
            _ => owner,
        };
        if self.u.symbol(class).kind == Kind::Def {
            return self.java_param_flags(s, class, scala);
        }
        if !self.is_java_class(class) {
            return None;
        }

        let access = self.u.java_class_access(class);
        match kind {
            Kind::Class | Kind::Val if kind == Kind::Class || object => {
                let scala = scala & !(bit(SYNTHETIC) | bit(CASE)) | bit(JAVA_DEFINED);
                Some(access.map_or(scala, |a| match (kind, object) {
                    (_, false) => class_flags(a),
                    (Kind::Class, true) => object_class_flags(a),
                    _ => object_flags(a),
                }))
            }
            Kind::TypeParam => {
                let own = if access.is_some_and(|a| a.in_source) { JAVA_DEFINED } else { DEFERRED };
                Some(scala & !(bit(JAVA_DEFINED) | bit(DEFERRED)) | bit(own))
            }
            Kind::Def | Kind::Val | Kind::Param => Some(self.java_member_flags(s, class, access, scala)),
            _ => Some(scala | bit(JAVA_DEFINED)),
        }
    }

    /// Determines whether `c` is a class dotty reads from a Java class file or source, or the class
    /// of its object: one entered from such a file, a JDK class the library has as a Scala class,
    /// or a Java class of the Scala library.
    pub fn is_java_class(&mut self, c: SymbolId) -> bool {
        let object = c == self.u.defn().object || self.u.has_full_name(c, "java.lang.Object$");
        if !self.u.is_class(c) || object {
            return false;
        }
        self.u.is_java_defined(c)
            || is_jdk(&self.u, c)
            || self.u.is_library_java_stub(c)
            || self.proxied_class(c).is_some_and(|c| self.is_java_class(c))
    }

    /// The flags of method, field or constructor `m` of Java class `class`.
    fn java_member_flags(
        &mut self,
        m: SymbolId,
        class: SymbolId,
        of_class: Option<JavaClassAccess>,
        scala: u64,
    ) -> u64 {
        let method = self.u.symbol(m).kind == Kind::Def;
        let constructor = self.u.is_constructor(m);
        let in_source = of_class.is_some_and(|c| c.in_source);
        let of_interface =
            of_class.is_some_and(|c| c.flags & (ACC_INTERFACE | ACC_ANNOTATION) == ACC_INTERFACE);
        if constructor && of_interface && !in_source {
            return bit(METHOD);
        }

        let Some(access) = self.u.java_member_access(m) else {
            let is_static = method && self.u.is_module_class(class);
            let stable = if constructor { bit(STABLE) } else { 0 };
            let kept = scala & !(stable | bit(OVERRIDE) | bit(CASE) | bit(LAZY));
            return kept | bit(JAVA_DEFINED) | if is_static { bit(STATIC) } else { 0 };
        };
        let has = |flag: u16| access & flag != 0;
        let abstract_method = has(ACC_ABSTRACT) && !(in_source && self.has_source_default(m, class));
        let constant = has(ACC_ENUM);
        let kind = match method {
            true => bit(METHOD),
            false if has(ACC_FINAL) => 0,
            false => bit(MUTABLE),
        };
        let stable = if constructor { 0 } else { scala & bit(STABLE) };
        stable
            | kind
            | visibility(access)
            | bit(JAVA_DEFINED)
            | when(has(ACC_FINAL) && !(constant && in_source), bit(FINAL))
            | when(has(ACC_STATIC), bit(STATIC))
            | when(constant && !method, bit(ENUM))
            | when(method && (abstract_method || in_source && has(ACC_NATIVE)), bit(DEFERRED))
    }

    /// Whether `m` is an element with a default value of annotation class `class`, for which
    /// `JavaParsers` makes a method with a body.
    fn has_source_default(&self, m: SymbolId, class: SymbolId) -> bool {
        self.u.has_annotation_default(class, &self.u.symbol(m).name)
    }

    /// The flags of parameter `p` of `method`: those of `JavaParsers.makeSyntheticParam` and
    /// `formalParam` in a Java source, `Synthetic` for any else.
    fn java_param_flags(&mut self, p: SymbolId, method: SymbolId, scala: u64) -> Option<u64> {
        let class = self.u.symbol(method).owner.filter(|&c| self.is_java_class(c))?;
        if !self.u.is_in_java_source(class) {
            return Some(bit(PARAM) | bit(SYNTHETIC));
        }
        let written = match self.u.java_class_access(class) {
            Some(c) if c.flags & ACC_ENUM != 0 => self.u.symbol(method).name != nme::VALUE_OF,
            Some(c) => c.flags & ACC_ANNOTATION == 0,
            None => true,
        };
        match self.u.symbol(p).kind {
            Kind::TypeParam if self.u.is_constructor(method) => Some(bit(PARAM)),
            Kind::Param if written => Some(scala | bit(JAVA_DEFINED) | bit(MUTABLE)),
            _ => Some(scala | bit(JAVA_DEFINED)),
        }
    }
}

/// The flags of a class of access flags `a` (`classTranslation`); in a Java source, an interface
/// is not `Abstract` and an enum always `Abstract | Sealed`, never `Final`.
fn class_flags(a: JavaClassAccess) -> u64 {
    let has = |flag: u16| a.flags & flag != 0;
    let (interface, source_enum) = (has(ACC_INTERFACE), has(ACC_ENUM) && a.in_source);
    let is_abstract = has(ACC_ABSTRACT) && !(interface && a.in_source);
    let private = has(ACC_PRIVATE) && a.in_source;
    bit(JAVA_DEFINED)
        | visibility(a.flags)
        | when(private, bit(LOCAL))
        | when(has(ACC_FINAL) && !source_enum, bit(FINAL))
        | when(is_abstract || source_enum, bit(ABSTRACT))
        | when(interface, bit(TRAIT))
        | when(has(ACC_ENUM), bit(ENUM))
        | when(has(ACC_ANNOTATION), bit(JAVA_ANNOTATION))
        | when(a.sealed || source_enum, bit(SEALED))
        | nested_static(a)
}

/// The flags of the class of the object of a class of access flags `a`: `Enum` too of an enum of
/// a Java source or nested in a class.
fn object_class_flags(a: JavaClassAccess) -> u64 {
    let is_enum = a.flags & ACC_ENUM != 0 && (a.in_source || a.nested);
    let private = a.flags & ACC_PRIVATE != 0 && a.in_source;
    bit(JAVA_DEFINED)
        | bit(OBJECT)
        | bit(FINAL)
        | visibility(a.flags)
        | nested_static(a)
        | when(private, bit(LOCAL))
        | when(is_enum, bit(ENUM))
}

/// The flags of the object of a class of access flags `a`: `AbsOverride` too, dotty's bit for
/// `Abstract` in a term, of an interface nested in a class of a class file.
fn object_flags(a: JavaClassAccess) -> u64 {
    let interface = a.flags & ACC_INTERFACE != 0 && a.nested && !a.in_source;
    let class = object_class_flags(a) & !bit(ENUM);
    class | bit(LAZY) | bit(STABLE) | when(interface, bit(ABS_OVERRIDE))
}

/// `JavaStatic` of a static class nested in another.
fn nested_static(a: JavaClassAccess) -> u64 {
    when(a.nested && a.flags & ACC_STATIC != 0, bit(STATIC))
}

/// `Private` or `Protected` as access flags `access` say.
fn visibility(access: u16) -> u64 {
    when(access & ACC_PRIVATE != 0, bit(PRIVATE)) | when(access & ACC_PROTECTED != 0, bit(PROTECTED))
}

/// The bit of modifier tag `tag`.
fn bit(tag: u8) -> u64 {
    1 << tag
}

/// `flags` if `cond`, else none.
fn when(cond: bool, flags: u64) -> u64 {
    if cond { flags } else { 0 }
}

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ImplicitNullInterop.scala
//! The types of JDK members under explicit nulls: their references flexible, or `T | Null` and
//! kept as the member's nullness annotations say (dotty's `ImplicitNullInterop.nullifyMember`).

use super::classfiles::Nullness;
use super::{Kind, SymbolId, Universe};
use crate::tags::{ENUM, GIVEN, IMPLICIT};
use crate::types::{Type, TypeId};
use names::nme;

/// How a reference that may hold `null` is nullified (dotty's `NullMode`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum NullMode {
    Flexible,
    Explicit,
    Skip,
}

/// How the type being mapped and the result of a method type in it are nullified.
#[derive(Clone, Copy)]
struct Modes {
    current: NullMode,
    result: NullMode,
}

impl Modes {
    /// The modes of a type nested in another: `Skip` for itself if `skip` (dotty's
    /// `NullMapState.skipCurrentIf`).
    fn nested(skip: bool) -> Modes {
        let current = if skip { NullMode::Skip } else { NullMode::Flexible };
        Modes { current, result: NullMode::Flexible }
    }
}

impl Universe {
    /// Type `t` of member `def` with its references made flexible if `def` is a JDK member, its
    /// result `T | Null` instead if it is annotated nullable and kept if annotated not null.
    pub fn nullified_member(&mut self, def: SymbolId, t: TypeId) -> TypeId {
        let s = self.symbol(def);
        let Some(owner) = s.owner else { return t };
        let field_param = s.kind == Kind::Param && self.is_class(owner);
        let s = self.symbol(def);
        let skipped = matches!(s.name.as_str(), nme::TYPE_ | nme::GET_CLASS | nme::TO_STRING)
            || !(matches!(s.kind, Kind::Def | Kind::Val) || field_param)
            || s.flags.has(ENUM)
            || self.is_java_enum_constant(def, t)
            || self.is_module(def)
            || self.is_entered_object_member(def)
            || self.is_entered_string_member(def);
        if skipped || !self.is_jdk_class(owner) || !self.may_be_java(owner) {
            return t;
        }
        let implicit = self.symbol(def).flags.has(GIVEN) || self.symbol(def).flags.has(IMPLICIT);
        let current = match self.classfile_nullness(def) {
            _ if implicit => NullMode::Skip,
            Some(Nullness::NotNull) => NullMode::Skip,
            Some(Nullness::Nullable) => NullMode::Explicit,
            None => NullMode::Flexible,
        };
        let result = if self.is_constructor(def) { NullMode::Skip } else { current };
        self.nullify(t, Modes { current, result })
    }

    /// Whether class `c` is read from the JDK's class files in Scala Native's build or on the
    /// JVM: one javalib defines under another name, one of the JDK jars', or, in the build of a
    /// library other than javalib that JDK jars stand for or in a compile for the JVM, any of a
    /// JDK package; or one entered from a JDK class file.
    fn is_jdk_class(&self, c: SymbolId) -> bool {
        if self.is_from_classfile(c) {
            return true;
        }
        let name = self.full_name(c);
        let name = name.strip_suffix('$').unwrap_or(&name);
        let jdk_package = name.starts_with("java.") || name.starts_with("javax.");
        let library_build =
            !self.class_path.jdk_jars.is_empty() && !self.javalib_sources() || self.uses_java_classfiles();
        super::jdk::RENAMED.iter().any(|&(_, jdk)| jdk == name)
            || self.is_from_jdk_jars(c)
            || jdk_package && library_build
    }

    /// Whether value `def` of type `t` is a constant of a Java enum in a compile for the JVM: a
    /// value of the enum's type in the object of a class deriving from `java.lang.Enum`, a field
    /// of a class file only with `ACC_ENUM`.
    fn is_java_enum_constant(&mut self, def: SymbolId, t: TypeId) -> bool {
        let s = self.symbol(def);
        let value = s.kind == Kind::Val && self.uses_java_classfiles() && self.may_be_enum_constant(def);
        let Some(object) = s.owner.filter(|&o| value && self.is_module_class(o)) else {
            return false;
        };
        let Some(class) = self.companion_class(object) else { return false };
        self.referenced(t) == Some(class)
            && self.linearization(class).into_iter().any(|b| self.full_name(b) == super::defn::JAVA_ENUM)
    }

    fn nullify(&mut self, t: TypeId, modes: Modes) -> TypeId {
        match *self.ty(t) {
            Type::Sym(..) | Type::TypeRef(..) | Type::Param(..) => self.nullified(t, modes),
            Type::Applied(tycon, args) => {
                let java = self.class_symbol(tycon).is_some_and(|c| self.is_jdk_class(c));
                let inner = Modes::nested(java);
                let args: Vec<_> = (0..self.types_of(args).len())
                    .map(|i| self.nullify(self.types_of(args)[i], inner))
                    .collect();
                let applied = self.intern_applied(tycon, &args);
                self.nullified(applied, modes)
            }
            Type::Annotated(inner, annot) => {
                let inner = self.nullify(inner, modes);
                let repeated = self.class_symbol(annot).map(|c| self.full_name(c));
                let repeated = repeated.as_deref() == Some("scala.annotation.internal.Repeated");
                match self.nullable_part(inner) {
                    Some((hi, NullMode::Flexible)) if repeated => {
                        self.intern_type(Type::Annotated(hi, annot))
                    }
                    Some((hi, mode)) => {
                        let annotated = self.intern_type(Type::Annotated(hi, annot));
                        self.with_null(annotated, mode)
                    }
                    None => self.intern_type(Type::Annotated(inner, annot)),
                }
            }
            Type::Poly { binder, params, result } => {
                let result = self.nullify(result, modes);
                self.intern_type(Type::Poly { binder, params, result })
            }
            Type::Method { binder, params, result, implicit, contextual } => {
                let inner = Modes::nested(implicit);
                let params: Vec<_> = (0..self.params_of(params).len())
                    .map(|i| {
                        let (n, p) = self.params_of(params)[i];
                        (n, self.nullify(p, inner))
                    })
                    .collect();
                let result =
                    self.nullify(result, Modes { current: modes.result, result: NullMode::Flexible });
                self.intern_method(binder, &params, result, implicit, contextual)
            }
            Type::ByName(r) => {
                let r = self.nullify(r, modes);
                self.intern_type(Type::ByName(r))
            }
            Type::Alias(a) => {
                let a = self.nullify(a, modes);
                self.intern_type(Type::Alias(a))
            }
            Type::Bounds(lo, hi) => {
                let (lo, hi) = (self.nullify(lo, modes), self.nullify(hi, modes));
                self.intern_type(Type::Bounds(lo, hi))
            }
            Type::And(a, b) | Type::Or(a, b, _) => {
                let (x, y) = (self.nullify(a, modes), self.nullify(b, modes));
                let join = |u: &mut Self, x, y| match *u.ty(t) {
                    Type::Or(_, _, soft) => u.intern_type(Type::Or(x, y, soft)),
                    _ => u.intern_type(Type::And(x, y)),
                };
                match (self.nullable_part(x), self.nullable_part(y)) {
                    (Some((x, a)), Some((y, b))) if a == b => {
                        let joined = join(self, x, y);
                        self.with_null(joined, a)
                    }
                    _ => join(self, x, y),
                }
            }
            Type::Refined(parent, name, info) => {
                let parent = self.nullify(parent, modes);
                match self.nullable_part(parent) {
                    Some((hi, mode)) => {
                        let refined = self.intern_type(Type::Refined(hi, name, info));
                        self.with_null(refined, mode)
                    }
                    None => self.intern_type(Type::Refined(parent, name, info)),
                }
            }
            _ => t,
        }
    }

    /// `t?` or `t | Null` if `t` may hold `null` in Java and as `modes` says (dotty's
    /// `needsNull`).
    fn nullified(&mut self, t: TypeId, modes: Modes) -> TypeId {
        if modes.current == NullMode::Skip || self.needs_no_null(t) {
            return t;
        }
        self.with_null(t, modes.current)
    }

    /// `t?` for `Flexible`, `t | Null` for `Explicit`, else `t`.
    fn with_null(&mut self, t: TypeId, mode: NullMode) -> TypeId {
        match mode {
            NullMode::Flexible => self.flexible(t),
            NullMode::Explicit => self.or_null(t),
            NullMode::Skip => t,
        }
    }

    /// The type `t` makes nullable and how: `u` of `u?` or of `u | Null`.
    fn nullable_part(&mut self, t: TypeId) -> Option<(TypeId, NullMode)> {
        let ty = *self.ty(t);
        match ty {
            Type::Flexible(hi) => Some((hi, NullMode::Flexible)),
            Type::Or(u, null, false) if self.is_null_ref(null) => Some((u, NullMode::Explicit)),
            _ => None,
        }
    }

    fn needs_no_null(&mut self, t: TypeId) -> bool {
        let t = self.dealias(t);
        match *self.ty(t) {
            Type::Sym(..) | Type::TypeRef(..) => {
                let Some(s) = self.referenced(t) else { return false };
                let b = self.defn();
                let special = [b.null, b.nothing, b.any, b.any_kind, b.singleton];
                let unit = self.full_name(s) == super::defn::UNIT;
                let value = b.any_val.is_some_and(|v| s == v || self.derives_from(s, v));
                special.contains(&s) || unit || value || self.symbol(s).kind == Kind::Class && self.is_hk(s)
            }
            Type::Param(..) => false,
            Type::Applied(tycon, _) => {
                self.class_symbol(tycon).is_some_and(|c| self.full_name(c).starts_with("scala.Tuple"))
            }
            _ => true,
        }
    }

    /// Whether class `c` takes type parameters (a reference to it is not of simple kind).
    fn is_hk(&mut self, c: SymbolId) -> bool {
        !self.type_params(c).is_empty()
    }
}

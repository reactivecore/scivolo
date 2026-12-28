// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! What a symbol is (dotty's `SymDenotation` queries `isClass`, `is(Module)`, `isType`).

use super::{Kind, SymbolId, Universe};
use crate::TypeId;
use crate::tags::{INLINE, MUTABLE, OBJECT, STABLE, TRAIT};
use names::nme;

/// Whether `name` is the name of a package object's class: `package$`, or a source file's
/// `F$package$`.
pub fn is_package_object_name(name: &str) -> bool {
    name == "package$" || name.ends_with("$package$")
}

impl Universe {
    pub fn is_class(&self, s: SymbolId) -> bool {
        self.symbol(s).kind == Kind::Class
    }

    /// Whether `c` is a Java enum class (dotty's `JavaEnum`): one entered from a class file or a
    /// Java source, or a JDK class javalib's TASTy defines, that extends `java.lang.Enum` directly.
    pub fn is_java_enum(&mut self, c: SymbolId) -> bool {
        if !self.is_class(c) {
            return false;
        }
        let jdk_tasty =
            self.symbol(c).tree.is_some() && self.class_origin(c) == Some(super::ClassOrigin::Jdk);
        if !jdk_tasty && !self.is_from_classfile(c) {
            return false;
        }
        let parents = self.parents(c);
        parents.into_iter().any(|p| self.is_class_named(p, super::defn::JAVA_ENUM))
    }

    /// Whether `s` is a constant of a Java enum class (dotty's `JavaEnumValue`): a value of the
    /// enum's type in its object, a field of a class file only with `ACC_ENUM`.
    pub fn is_java_enum_value(&mut self, s: SymbolId) -> bool {
        let sym = self.symbol(s);
        if sym.kind != Kind::Val || !self.may_be_enum_constant(s) {
            return false;
        }
        let Some(object) = sym.owner.filter(|&o| self.is_module_class(o)) else { return false };
        let Some(class) = self.companion_class(object).filter(|&c| self.is_java_enum(c)) else {
            return false;
        };
        let info = self.info(s);
        self.referenced(info) == Some(class)
    }

    pub fn is_module_class(&self, s: SymbolId) -> bool {
        self.is_class(s) && self.symbol(s).flags.has(OBJECT)
    }

    /// A module value, not its class.
    pub fn is_module(&self, s: SymbolId) -> bool {
        self.symbol(s).kind.is_term() && self.symbol(s).flags.has(OBJECT)
    }

    pub fn is_trait(&self, s: SymbolId) -> bool {
        self.is_class(s) && self.symbol(s).flags.has(TRAIT)
    }

    pub fn is_type_symbol(&self, s: SymbolId) -> bool {
        self.symbol(s).kind.is_type()
    }

    pub fn is_constructor(&self, s: SymbolId) -> bool {
        self.symbol(s).kind == Kind::Def && self.symbol(s).name == nme::CONSTRUCTOR
    }

    /// The class of a package object.
    pub fn is_package_object(&self, s: SymbolId) -> bool {
        self.is_module_class(s) && is_package_object_name(&self.symbol(s).name)
    }

    /// Whether `obj` is a package object (class or value) of package `pkg`.
    pub fn is_package_object_of(&self, obj: SymbolId, pkg: SymbolId) -> bool {
        let name = &self.symbol(obj).name;
        self.symbol(pkg).kind == Kind::Package
            && self.symbol(obj).owner == Some(pkg)
            && (is_package_object_name(name) || is_package_object_name(&crate::module_class_name(name)))
    }

    /// Whether member `m` of a package object is one its package has: not private, and not one
    /// of `Any`, `Matchable`, `Object` or `AnyVal` (dotty's `computeMembersNamed` of a package,
    /// its `topClasses`).
    pub fn is_package_object_member(&self, m: SymbolId) -> bool {
        let defn = self.defn();
        let top = [Some(defn.any), Some(defn.matchable), Some(defn.object), defn.any_val];
        let s = self.symbol(m);
        !s.is_private() && !top.contains(&s.owner)
    }

    /// Gives the owner of `s`, the class if `s` is defined in the statements of one, whose local
    /// dummy owns it.
    pub fn owner_past_dummy(&self, s: SymbolId) -> Option<SymbolId> {
        let owner = self.symbol(s).owner?;
        let o = self.symbol(owner);
        o.owner.filter(|_| o.name.starts_with(nme::LOCAL_DUMMY_PREFIX)).or(Some(owner))
    }

    /// Whether `s` is owned by neither a class nor a package.
    pub fn is_local(&self, s: SymbolId) -> bool {
        self.symbol(s).owner.is_some_and(|o| !matches!(self.symbol(o).kind, Kind::Class | Kind::Package))
    }

    /// Whether `s` is owned by a method or a value.
    pub fn in_method_or_value(&self, s: SymbolId) -> bool {
        self.symbol(s).owner.is_some_and(|o| matches!(self.symbol(o).kind, Kind::Def | Kind::Val))
    }

    /// Whether the class of `t` has full name `full`.
    pub fn is_class_named(&mut self, t: TypeId, full: &str) -> bool {
        self.class_symbol(t).is_some_and(|c| self.has_full_name(c, full))
    }

    /// Whether `s` is an object's class reached through static paths only.
    pub fn is_static_module(&self, s: SymbolId) -> bool {
        self.is_module_class(s) && self.is_static_symbol(s)
    }

    /// Whether `s` is a package or an object's class reached through static paths only.
    pub fn is_static_owner(&self, s: SymbolId) -> bool {
        self.symbol(s).kind == Kind::Package || self.is_static_module(s)
    }

    /// Whether term `s` denotes the same value each time: not a variable, an inline or by-name
    /// parameter, not a method unless a stable one (dotty's `isStableMember`).
    pub fn is_stable_member(&mut self, s: SymbolId) -> bool {
        let sym = self.symbol(s);
        match sym.kind {
            Kind::Param if sym.flags.has(INLINE) || sym.flags.has(MUTABLE) => false,
            Kind::Val if sym.flags.has(MUTABLE) => false,
            Kind::Param | Kind::Val => {
                let info = self.info(s);
                self.by_name(info).is_none()
            }
            Kind::Def => sym.flags.has(STABLE),
            _ => true,
        }
    }

    /// Whether `s` is reached through static paths only: its owner is a package or an object
    /// that is itself static.
    pub fn is_static_symbol(&self, s: SymbolId) -> bool {
        match self.symbol(s).owner {
            None => true,
            Some(o) => {
                let owner = self.symbol(o);
                owner.kind == Kind::Package
                    || (owner.kind == Kind::Class && owner.flags.has(OBJECT) && self.is_static_symbol(o))
            }
        }
    }

    /// Tells whether class `class` is the same seen from every path to its owner: a package or a
    /// static object without opaque types (the opposite of dotty's `membersNeedAsSeenFrom`).
    pub fn is_same_from_every_path(&self, class: SymbolId) -> bool {
        let owner = self.symbol(class).owner;
        owner.is_some_and(|o| self.is_static_owner(o)) && !self.sees_opaques(class)
    }
}

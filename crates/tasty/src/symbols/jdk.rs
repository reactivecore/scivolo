// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenName.scala
//! The JDK classes Scala Native defines under other names (nscplugin's `NirGenName`), entered
//! under their JDK names.

use crate::types::{Type, TypeId};

/// Each class's qualified name where Scala Native defines it, and its JDK name.
pub const RENAMED: [(&str, &str); 10] = [
    ("java.lang.invoke._VarHandle", "java.lang.invoke.VarHandle"),
    ("scala.scalanative.runtime._Class", "java.lang.Class"),
    ("scala.scalanative.runtime._Object", "java.lang.Object"),
    ("java.lang._Cloneable", "java.lang.Cloneable"),
    ("java.lang._Comparable", "java.lang.Comparable"),
    ("java.lang._Enum", "java.lang.Enum"),
    ("java.lang._NullPointerException", "java.lang.NullPointerException"),
    ("java.lang._String", "java.lang.String"),
    ("java.lang.annotation._Retention", "java.lang.annotation.Retention"),
    ("java.io._Serializable", "java.io.Serializable"),
];

/// The classes of `RENAMED` that javalib's sources see under their own names, beside the JDK's
/// class of the JDK name: nscplugin keeps the JDK's `VarHandle`, whose access methods are
/// signature polymorphic, for the typer, and renames `_VarHandle` in the NIR only.
const KEPT_IN_JAVALIB: [&str; 1] = ["java.lang.invoke._VarHandle"];

/// The classes of Scala Native's nativelib that javalib's JDK classes extend, and the JDK classes
/// they stand for where nativelib is not loaded: the parents of the JDK's class files. javalib's
/// other nativelib parents are those of its own thread classes, which the JDK lacks.
const NATIVE_PARENTS: [(&str, &str); 1] = [("scala.scalanative.runtime.Throwable", "java.lang.Object")];

/// The JDK package and name of top-level `name` in package `pkg`, a module class's `$` kept,
/// if Scala Native defines it under another name.
pub fn jdk_name(pkg: &str, name: &str) -> Option<(&'static str, String)> {
    if !name.starts_with('_') {
        return None;
    }
    let module = super::module_name(name);
    let full = format!("{pkg}.{}", module.unwrap_or(name));
    let (_, jdk) = RENAMED.iter().find(|(defined, _)| *defined == full)?;
    let (jdk_pkg, jdk_simple) = jdk.rsplit_once('.')?;
    let jdk_name =
        if module.is_some() { super::module_class_name(jdk_simple) } else { jdk_simple.to_owned() };
    Some((jdk_pkg, jdk_name))
}

/// Each nested class's binary name where Scala Native defines it, and its JDK binary name.
const RENAMED_NESTED: [(&str, &str); 1] =
    [("java.lang.invoke._VarHandle$AccessMode", "java.lang.invoke.VarHandle$AccessMode")];

/// The JDK binary name of nested class `binary`, if Scala Native defines it under another.
pub fn jdk_nested_name(binary: &str) -> Option<&'static str> {
    RENAMED_NESTED.iter().find(|(defined, _)| *defined == binary).map(|(_, jdk)| *jdk)
}

/// Determines the binary name Scala Native defines nested JDK class `jdk` (binary name) under, if
/// renamed; also of its companion's module class (`VarHandle$AccessMode$`).
pub fn defined_nested_name(jdk: &str) -> Option<String> {
    let (class, module) = match jdk.strip_suffix('$') {
        Some(class) => (class, "$"),
        None => (jdk, ""),
    };
    RENAMED_NESTED.iter().find(|(_, j)| *j == class).map(|(defined, _)| format!("{defined}{module}"))
}

/// The qualified name Scala Native defines JDK class `jdk` under, if it is renamed.
pub fn defined_name(jdk: &str) -> Option<&'static str> {
    RENAMED.iter().find(|(_, j)| *j == jdk).map(|(defined, _)| *defined)
}

/// The JDK name of member `name` of class `owner` (qualified, JDK name), if Scala Native gives
/// it another: `java.lang.Object`'s methods are `__hashCode` and so on.
pub fn jdk_member(owner: &str, name: &str) -> Option<String> {
    (owner == "java.lang.Object").then(|| name.strip_prefix("__").map(str::to_owned)).flatten()
}

/// The type parameters of renamed JDK classes Scala Native names otherwise: the class (JDK
/// name), Scala Native's name and the JDK's.
const TYPE_PARAMS: [(&str, &str, &str); 2] =
    [("java.lang.Class", "A", "T"), ("java.lang.Comparable", "A", "T")];

/// Determines the JDK name of type parameter `name` of renamed JDK class `owner` (qualified, JDK
/// name), if Scala Native names it otherwise: `Class[A]` is the JDK's `Class<T>`.
pub fn jdk_type_param(owner: &str, name: &str) -> Option<&'static str> {
    TYPE_PARAMS.iter().find(|&&(c, defined, _)| c == owner && defined == name).map(|&(_, _, jdk)| jdk)
}

/// Whether `jdk` is the JDK's name of a type parameter Scala Native names otherwise.
pub fn is_renamed_type_param(jdk: &str) -> bool {
    TYPE_PARAMS.iter().any(|&(_, _, j)| j == jdk)
}

/// Determines the name Scala Native gives type parameter `jdk` of renamed JDK class `owner`
/// (qualified, JDK name), if it names it otherwise.
pub fn defined_type_param(owner: &str, jdk: &str) -> Option<&'static str> {
    TYPE_PARAMS.iter().find(|&&(c, _, j)| c == owner && j == jdk).map(|&(_, defined, _)| defined)
}

impl super::Universe {
    /// Makes the classes of javalib's TASTy Scala classes, not the JDK's, as when compiling
    /// javalib's sources.
    pub fn set_javalib_sources(&mut self) {
        self.modes.javalib_sources = true;
        for kept in KEPT_IN_JAVALIB {
            let Some((pkg, name)) = kept.rsplit_once('.') else { continue };
            let Some(p) = self.package(pkg) else { continue };
            let file = format!("{}/{name}.tasty", pkg.replace('.', "/"));
            for (stem, path) in self.pending.get_mut(&p).into_iter().flatten() {
                if path.ends_with(&file) {
                    name.clone_into(stem);
                }
            }
            self.pending_stems.forget(p);
        }
    }

    /// Whether top-level `name` of package `pkg` keeps its name though Scala Native defines a JDK
    /// class under it: javalib's sources are compiled and it is one of `KEPT_IN_JAVALIB`.
    pub fn keeps_defined_name(&self, pkg: &str, name: &str) -> bool {
        let class = super::module_name(name).unwrap_or(name);
        let kept = |k: &&str| k.strip_prefix(pkg).and_then(|n| n.strip_prefix('.')) == Some(class);
        self.modes.javalib_sources && KEPT_IN_JAVALIB.iter().any(kept)
    }

    /// Makes the compile see the JDK 17 API: javalib's members that JDK 17 lacks are left out
    /// where only the JDK API's are seen (ADR 0095).
    pub fn set_jdk_17_view(&mut self) {
        self.class_path.jdk_17_view = true;
    }

    /// Whether the compile sees the JDK 17 API.
    pub fn jdk_17_view(&self) -> bool {
        self.class_path.jdk_17_view
    }

    /// Makes the classes of the jars `jars` (indices) stand for the JDK's: Java classes when
    /// javalib's sources are compiled, their values Java fields.
    pub fn set_jdk_jars(&mut self, jars: std::ops::Range<usize>) {
        self.class_path.jdk_jars = jars;
    }

    /// Whether class `c` is one of the JDK jars'.
    pub fn is_from_jdk_jars(&self, c: crate::SymbolId) -> bool {
        let Some((file, _)) = self.symbol(c).tree else { return false };
        self.is_jdk_file(file)
    }

    /// Whether loaded file `file` is one of the JDK jars'.
    pub fn is_jdk_file(&self, file: super::FileId) -> bool {
        let jar = self.library.jar_of(&self.loaded(file).path);
        jar.is_some_and(|j| self.class_path.jdk_jars.contains(&j))
    }

    /// Whether javalib's sources are compiled.
    pub fn javalib_sources(&self) -> bool {
        self.modes.javalib_sources
    }

    /// Replaces each of `parents` that refers to a class of `NATIVE_PARENTS` the universe lacks by
    /// the JDK class it stands for: javalib's `Throwable` extends `Object` without nativelib.
    pub fn adjust_for_native_runtime(&mut self, parents: &mut [TypeId]) {
        for p in parents.iter_mut() {
            let Type::TypeRef(prefix, name) = *self.ty(*p) else { continue };
            let pkg = match (self.package_of(prefix), *self.ty(prefix)) {
                (Some(pkg), _) => self.full_name(pkg),
                (None, Type::PackageName(pkg)) => self.name(pkg).to_owned(),
                _ => continue,
            };
            let full = format!("{pkg}.{}", self.name(name));
            let Some(&(_, jdk)) = NATIVE_PARENTS.iter().find(|(native, _)| *native == full) else { continue };
            if self.class_symbol(*p).is_none() {
                *p = self.class_ref(jdk);
            }
        }
    }

    /// Whether class `c` may be a Java class, if its name says so: one from TASTy or a JDK class
    /// file, a Java class of the Scala library entered without one or the stand-in `Object`
    /// (`builtin::enter`); when javalib's sources are
    /// compiled, only a class of the JDK jars or a JDK class javalib defines under another name.
    pub fn may_be_java(&self, c: crate::SymbolId) -> bool {
        if self.symbol(c).tree.is_none() {
            return self.is_from_classfile(c) || self.is_library_java_stub(c) || c == self.defn().object;
        }
        if !self.modes.javalib_sources {
            return true;
        }
        let name = self.full_name(c);
        let name = name.strip_suffix('$').unwrap_or(&name);
        self.is_from_jdk_jars(c) || RENAMED.iter().any(|&(_, jdk)| jdk == name)
    }
}

#[cfg(test)]
mod tests {
    use super::{defined_name, jdk_member, jdk_name};

    #[test]
    fn maps_scala_native_names_to_the_jdk() {
        assert_eq!(jdk_name("java.lang", "_String"), Some(("java.lang", "String".into())));
        assert_eq!(jdk_name("java.lang", "_String$"), Some(("java.lang", "String$".into())));
        assert_eq!(jdk_name("scala.scalanative.runtime", "_Object"), Some(("java.lang", "Object".into())));
        assert_eq!(jdk_name("java.lang", "String"), None);
        assert_eq!(jdk_member("java.lang.Object", "__hashCode").as_deref(), Some("hashCode"));
        assert_eq!(jdk_member("java.lang.String", "__hashCode"), None);
        assert_eq!(defined_name("java.lang.String"), Some("java.lang._String"));
    }
}

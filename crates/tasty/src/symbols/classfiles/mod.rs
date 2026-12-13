//! The JDK's packages and classes of `java.*`, `javax.*` and `sun.*` the library lacks, entered
//! from the JDK's class files when a universe has a JDK (ADR 0107).

mod annotation;
mod children;
mod class;
mod classpath;
mod companion;
mod constant;
mod inner;
mod java_sources;
mod javalib;
mod jdk_api;
mod jdk_finality;
mod jdk_parents;
mod loaders;
mod method_type;
mod nullness;
mod package_files;
mod params;
mod scala2_links;
mod signature_polymorphic;
mod signatures;
mod visibility;

pub use annotation::Retention;
pub use classpath::JavaClasses;
pub use java_sources::{JavaSources, SourceAnnotation, SourceArg, WrittenSignatures, WrittenType};
pub use loaders::Loaders;
pub use nullness::Nullness;
pub use package_files::PackageFiles;
pub use signature_polymorphic::SignaturePolymorphic;

use super::{Kind, SymbolId, Universe};
use crate::Erased;
use crate::defn::PrimitiveClass;
use classfile::{ACC_MODULE, ClassInfo};
use names::nme;
use std::sync::{Arc, Mutex, PoisonError};

impl Universe {
    /// Makes the JDK's packages and classes the library lacks known from `jdk`'s class files.
    pub fn set_jdk(&mut self, jdk: classfile::Jdk) {
        self.loaders.jdk = Some(Arc::new(Mutex::new(jdk)));
        self.loaders.jdk_classes.clear();
        self.loaders.class_file_misses.clear();
    }

    /// Makes the JVM the target of the compilation.
    pub fn set_jvm_target(&mut self) {
        self.modes.jvm_target = true;
    }

    /// Tells whether the compilation targets the JVM.
    pub fn targets_jvm(&self) -> bool {
        self.modes.jvm_target
    }

    /// Makes the TASTy of the sources all that is written, so that what dotty checks after
    /// erasure is not checked.
    pub fn set_tasty_only(&mut self) {
        self.modes.tasty_only = true;
    }

    /// Tells whether only the TASTy of the sources is written.
    pub fn is_tasty_only(&self) -> bool {
        self.modes.tasty_only
    }

    /// Tells whether `set_jdk` gave a JDK.
    pub fn has_jdk(&self) -> bool {
        self.loaders.jdk.is_some()
    }

    /// Reads the class of internal name `name` from the JDK `set_jdk` gave, none without one or
    /// if the JDK lacks it.
    pub fn jdk_class(&self, name: &str) -> Option<Arc<ClassInfo>> {
        self.with_jdk(|jdk| jdk.class(name).cloned())?
    }

    /// Tells whether the JDK view provides class `internal` in place of a jar's: a class of the
    /// JDK `set_jdk` gave, or without one, any class of `java.*` and `javax.*`.
    fn jdk_provides(&self, internal: &str) -> bool {
        let java = || internal.starts_with("java/") || internal.starts_with("javax/");
        self.with_jdk(|jdk| jdk.has_class(internal)).unwrap_or_else(java)
    }

    /// Runs `read` on the JDK `set_jdk` gave, which a universe shares with its forks.
    fn with_jdk<R>(&self, read: impl FnOnce(&mut classfile::Jdk) -> R) -> Option<R> {
        Some(read(&mut self.loaders.jdk.as_ref()?.lock().unwrap_or_else(PoisonError::into_inner)))
    }

    /// Package or class `name` of package `pkg` (an object `C$` stands for its class `C`) entered
    /// from the JDK, if the universe has a JDK, `pkg` is in one of the JDK's root packages, and the
    /// package lacks the class and its object, with its nested classes; a package-private class
    /// too, whose public members its public subclasses inherit (`ChronoLocalDateImpl`).
    pub fn jdk_decl(&mut self, pkg: SymbolId, name: crate::NameId) -> Vec<SymbolId> {
        if self.loaders.jdk.is_none() {
            return Vec::new();
        }
        let name = self.name(name).to_owned();
        let name = name.as_str();
        let outer = self.full_name(pkg).replace('.', "/");
        let full = if outer.is_empty() { name.to_owned() } else { format!("{outer}/{name}") };
        let root = full.split('/').next().unwrap_or_default();
        let java = self.with_jdk(|jdk| jdk.has_package(root)).unwrap_or_default();
        if !java || name.contains(['.', '/']) {
            return Vec::new();
        }
        if self.with_jdk(|jdk| jdk.has_package(&full)).unwrap_or_default() {
            return vec![self.enter_package(&full.replace('/', "."))];
        }
        let class = name.strip_suffix('$').unwrap_or(name);
        let names = [class.to_owned(), super::module_class_name(class)];
        let defined = self.symbol(pkg).decls.iter().any(|&d| names.contains(&self.symbol(d).name));
        if outer.is_empty() || class.contains('$') || defined {
            return Vec::new();
        }
        let Some(info) = self.jdk_class(&format!("{outer}/{class}")) else { return Vec::new() };
        if info.access & ACC_MODULE != 0 {
            return Vec::new();
        }
        let entered = classpath::enter(self, pkg, class, &info, info.access);
        entered.into_iter().filter(|&d| self.symbol(d).name == name).collect()
    }

    /// Whether `s` is a class, object or object's class entered from a class file of the JDK or
    /// a jar.
    pub fn is_from_classfile(&self, s: SymbolId) -> bool {
        self.loaders.classfile_classes.contains(&s)
    }

    /// Whether `s` is a class, object or member entered from a class file (dotty's `JavaDefined`).
    pub fn is_java_defined(&self, s: SymbolId) -> bool {
        self.loaders.classfile_classes.contains(&s) || self.loaders.classfile_descriptors.contains_key(&s)
    }

    /// Whether value `s` may be an enum constant as far as class files say: not a field entered
    /// from one without `ACC_ENUM` (dotty's `JavaEnumValue`).
    pub fn may_be_enum_constant(&self, s: SymbolId) -> bool {
        !self.loaders.classfile_descriptors.contains_key(&s)
            || self.loaders.classfile_enum_fields.contains(&s)
    }

    /// The retention of `c` if it is an annotation class entered from a JDK class file.
    pub fn classfile_retention(&self, c: SymbolId) -> Option<Retention> {
        self.loaders.classfile_annotations.get(&c).copied()
    }

    /// Whether `s` is a concrete member or an object entered from a JDK class file or a Scala 2
    /// pickle.
    pub fn is_concrete_classfile_member(&self, s: SymbolId) -> bool {
        let pickled = self.symbol(s).owner.is_some_and(|o| self.is_pickled(o));
        (self.loaders.classfile_descriptors.contains_key(&s) || pickled) && !self.is_deferred(s)
            || self.loaders.classfile_classes.contains(&s)
    }

    /// The erasure of method `def` entered from a JDK class file, its descriptor's; a
    /// constructor's result its class.
    pub fn classfile_erasure(&self, def: SymbolId) -> Option<(Vec<Erased>, Erased)> {
        let (params, result) = descriptor_erasure(self.loaders.classfile_descriptors.get(&def)?)?;
        let owner = self.symbol(def).owner?;
        let result = match self.symbol(def).name == nme::CONSTRUCTOR && self.symbol(owner).kind == Kind::Class
        {
            true => Erased::Class(self.full_name(owner)),
            false => result,
        };
        Some((params, result))
    }
}

/// The erasure of method descriptor `descriptor`: its parameters' and result's.
pub fn descriptor_erasure(descriptor: &str) -> Option<(Vec<Erased>, Erased)> {
    let (params, result) = descriptor.strip_prefix('(')?.split_once(')')?;
    let mut rest = params;
    let mut erased = Vec::new();
    while !rest.is_empty() {
        let (e, r) = erase(rest)?;
        erased.push(e);
        rest = r;
    }
    Some((erased, erase(result)?.0))
}

/// The erasure of the field descriptor `descriptor` starts with, and the rest.
fn erase(descriptor: &str) -> Option<(Erased, &str)> {
    let (tag, rest) = descriptor.split_at_checked(1)?;
    if let Some(p) = PrimitiveClass::of_descriptor(tag.as_bytes()[0]) {
        return Some((Erased::Prim(p), rest));
    }
    match tag {
        "V" => Some((Erased::Unit, rest)),
        "[" => erase(rest).map(|(e, r)| (Erased::Array(Box::new(e)), r)),
        "L" => rest.split_once(';').map(|(name, r)| (Erased::Class(name.replace('/', ".")), r)),
        _ => None,
    }
}

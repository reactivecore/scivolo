use super::annotation::is_functional;
use super::{JavaClasses, NestedClass, Nullness, Retention, SignaturePolymorphic};
use crate::NameId;
use crate::shared_map::{SharedMap, SharedSet};
use crate::symbols::{SymbolId, Universe};
use classfile::{ClassInfo, Jdk, SharedJdk};
use std::sync::{Arc, Mutex, PoisonError};

/// The state of a universe's loaders of class files: the JDK's, the jars', and the Java stubs of
/// the Scala library; a fork copies it as one value.
#[derive(Clone, Default)]
pub struct Loaders {
    /// The Java classes of the Scala library entered without TASTy, their objects and objects'
    /// classes.
    pub java_stubs: SharedSet<SymbolId>,
    /// The JDK whose class files give the JDK classes the library lacks, if one is used.
    pub jdk: Option<SharedJdk>,
    /// Whether the library's own classes stay as the library has them, whatever the JDK's class
    /// files of their names say.
    pub keeps_library_classes: bool,
    /// The Java release whose API the sources see, if one is given (`set_java_release`).
    pub java_release: Option<u16>,
    /// The JDK class file of each library class `jdk_class_of` was asked for, if it has one.
    pub jdk_classes: SharedMap<SymbolId, Option<Arc<classfile::ClassInfo>>>,
    /// The packages and names no class file of the JDK or the jars gives a declaration for.
    pub class_file_misses: SharedSet<(SymbolId, NameId)>,
    /// The Java classes of the jars' class files, by internal name, if they are used.
    pub java_classes: Option<JavaClasses>,
    /// The classes and objects the run's Scala sources write in each top-level class, recorded
    /// for the names in Java sources.
    pub nested_classes: SharedMap<SymbolId, Arc<[NestedClass]>>,
    /// The classes the run's Scala sources write as the parents of each class being completed,
    /// recorded for the names in Java sources.
    pub written_parents: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The classes, objects and objects' classes entered from class files.
    pub classfile_classes: SharedSet<SymbolId>,
    /// The descriptor of each member entered from them.
    pub classfile_descriptors: SharedMap<SymbolId, String>,
    /// The fields entered from them that are enum constants (`ACC_ENUM`).
    pub classfile_enum_fields: SharedSet<SymbolId>,
    /// The classes and members entered from them that are `@Deprecated`.
    pub classfile_deprecated: SharedSet<SymbolId>,
    /// The classes entered from them that are `@FunctionalInterface`.
    pub classfile_functional: SharedSet<SymbolId>,
    /// The internal names of the permitted subclasses of each sealed class entered from them,
    /// as its `PermittedSubclasses` lists them.
    pub classfile_permitted: SharedMap<SymbolId, Vec<String>>,
    /// The nullness that annotations give the members entered from them.
    pub classfile_nullness: SharedMap<SymbolId, Nullness>,
    /// The retention of each annotation class entered from them.
    pub classfile_annotations: SharedMap<SymbolId, Retention>,
    /// The internal name of the container class of each `@Repeatable` annotation class of them.
    pub repeatable_containers: SharedMap<SymbolId, String>,
    /// The signature polymorphic methods entered from them, and each instance at a call of one
    /// with the method it instantiates.
    pub signature_polymorphic: SignaturePolymorphic,
    /// Their elements that have a default value.
    pub annotation_defaults: SharedSet<SymbolId>,
    /// The library's classes the JDK's class files were asked for the members they lack.
    pub jdk_member_classes: SharedSet<SymbolId>,
    /// The library's classes that take the parents of their JDK class files (`adjust_for_jdk`).
    pub jdk_parented: SharedSet<SymbolId>,
    /// The library's classes without an object that the JDK's class files were asked for one.
    pub jdk_companion_classes: SharedSet<SymbolId>,
    /// The library's members of JDK classes checked against the JDK's class files.
    pub jdk_checked: SharedSet<SymbolId>,
    /// The library's declarations checked against the Java release given (`hide_newer_api`).
    pub newer_checked: SharedSet<SymbolId>,
}

impl Universe {
    /// Whether `s`, a class or member of a class file, is `@Deprecated`.
    pub fn is_classfile_deprecated(&self, s: SymbolId) -> bool {
        self.loaders.classfile_deprecated.contains(&s)
    }

    /// Whether class `c` of a class file, or a library class as its JDK class file, is
    /// `@FunctionalInterface`; none for a class without a class file.
    pub fn is_functional_class_file(&mut self, c: SymbolId) -> Option<bool> {
        if self.loaders.classfile_classes.contains(&c) {
            return Some(self.loaders.classfile_functional.contains(&c));
        }
        self.jdk_class_of(c).map(|info| is_functional(&info.annotations))
    }

    /// Makes the JDK's packages and classes the library lacks known from `jdk`'s class files, and
    /// the library's JDK classes have the members those files give them.
    pub fn set_jdk(&mut self, jdk: Jdk) {
        self.enter_jdk(Arc::new(Mutex::new(jdk)), false);
    }

    /// Makes the JDK's packages and classes the library lacks known from `jdk`'s class files, the
    /// library's own classes unchanged: `java.time.Duration` resolves, a member that javalib's
    /// `java.lang.Class` lacks does not. `has_jdk` stays false.
    pub fn set_lacking_jdk_classes(&mut self, jdk: SharedJdk) {
        self.enter_jdk(jdk, true);
    }

    /// Uses `jdk`, the library's own classes kept if `keeps_library_classes`.
    fn enter_jdk(&mut self, jdk: SharedJdk, keeps_library_classes: bool) {
        self.loaders.jdk = Some(jdk);
        self.loaders.keeps_library_classes = keeps_library_classes;
        self.loaders.jdk_classes.clear();
        self.loaders.class_file_misses.clear();
    }

    /// Shares the universe's JDK, if it has one.
    pub fn shared_jdk(&self) -> Option<SharedJdk> {
        self.loaders.jdk.clone()
    }

    /// Tells whether `set_jdk` gave a JDK, whose class files the library's JDK classes follow.
    pub fn has_jdk(&self) -> bool {
        self.loaders.jdk.is_some() && !self.loaders.keeps_library_classes
    }

    /// Reads the class of internal name `name` from the universe's JDK, none without one or if
    /// the JDK lacks it.
    pub fn jdk_class(&self, name: &str) -> Option<Arc<ClassInfo>> {
        self.with_jdk(|jdk| jdk.class(name).cloned())?
    }

    /// Tells whether the JDK view provides class `internal` in place of a jar's: a class of the
    /// universe's JDK, or without one, any class of `java.*` and `javax.*`.
    pub fn jdk_provides(&self, internal: &str) -> bool {
        let java = || internal.starts_with("java/") || internal.starts_with("javax/");
        self.with_jdk(|jdk| jdk.has_class(internal)).unwrap_or_else(java)
    }

    /// Runs `read` on the universe's JDK, which it shares with its forks.
    pub fn with_jdk<R>(&self, read: impl FnOnce(&mut Jdk) -> R) -> Option<R> {
        Some(read(&mut self.loaders.jdk.as_ref()?.lock().unwrap_or_else(PoisonError::into_inner)))
    }
}

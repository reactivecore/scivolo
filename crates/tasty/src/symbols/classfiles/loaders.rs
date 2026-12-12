use super::{JavaClasses, Nullness, Retention, SignaturePolymorphic};
use crate::NameId;
use crate::shared_map::{SharedMap, SharedSet};
use crate::symbols::SymbolId;
use std::sync::{Arc, Mutex};

/// The state of a universe's loaders of class files: the JDK's, the jars', and the Java stubs of
/// the Scala library; a fork copies it as one value.
#[derive(Clone, Default)]
pub struct Loaders {
    /// The Java classes of the Scala library entered without TASTy, their objects and objects'
    /// classes.
    pub java_stubs: SharedSet<SymbolId>,
    /// The JDK whose class files give the JDK classes the library lacks, if one is used.
    pub jdk: Option<Arc<Mutex<classfile::Jdk>>>,
    /// The JDK class file of each library class `jdk_class_of` was asked for, if it has one.
    pub jdk_classes: SharedMap<SymbolId, Option<Arc<classfile::ClassInfo>>>,
    /// The packages and names no class file of the JDK or the jars gives a declaration for.
    pub class_file_misses: SharedSet<(SymbolId, NameId)>,
    /// The Java classes of the jars' class files, by internal name, if they are used.
    pub java_classes: Option<JavaClasses>,
    /// The classes, objects and objects' classes entered from class files.
    pub classfile_classes: SharedSet<SymbolId>,
    /// The descriptor of each member entered from them.
    pub classfile_descriptors: SharedMap<SymbolId, String>,
    /// The fields entered from them that are enum constants (`ACC_ENUM`).
    pub classfile_enum_fields: SharedSet<SymbolId>,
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
}

//! The access flags of Java classes and their members as the class files and Java sources give
//! them, also of the JDK's classes that the library has as Scala classes.

use super::super::{ClassOrigin, Kind, SymbolId, Universe};
use super::jdk_api::declaration;
use classfile::{ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ClassInfo};
use names::nme;
use std::sync::Arc;

/// The access flags of a Java class, a nested one's as its outer class declares it.
#[derive(Clone, Copy)]
pub struct JavaClassAccess {
    pub flags: u16,
    /// Whether the class is nested in another.
    pub nested: bool,
    /// Whether it lists the subclasses it permits.
    pub sealed: bool,
    /// Whether a Java source of the run defines it.
    pub in_source: bool,
}

impl Universe {
    /// Reads the access flags of `c`, a Java class or the class of a Java class's object: one
    /// entered from a class file or Java source, or a `java.*` or `javax.*` class of the library
    /// from the JDK's class file. `None` for another class, `Object`, or without a JDK.
    pub fn java_class_access(&mut self, c: SymbolId) -> Option<JavaClassAccess> {
        let info = self.java_info(c)?;
        let own = |i: &ClassInfo| i.inner_classes.iter().find(|n| n.inner == info.name).map(|n| n.flags);
        let outer = self.symbol(c).owner.filter(|&o| self.is_class(o));
        let entry = own(&info).or_else(|| own(&*self.java_info(outer?)?));
        let visibility = ACC_PUBLIC | ACC_PROTECTED | ACC_PRIVATE;
        Some(JavaClassAccess {
            flags: entry.map_or(info.access, |nested| info.access & !visibility | nested),
            nested: outer.is_some(),
            sealed: !info.permitted.is_empty(),
            in_source: self.is_in_java_source(c),
        })
    }

    /// Reads the access flags of `m`, a method or field of a Java class (`java_class_access`), the
    /// library's as the JDK declares it; `None` where no class file declares it, as the constructor
    /// of an interface or annotation.
    pub fn java_member_access(&mut self, m: SymbolId) -> Option<u16> {
        let owner = self.symbol(m).owner?;
        let info = self.java_info(owner)?;
        let Some(descriptor) = self.loaders.classfile_descriptors.get(&m).cloned() else {
            return declaration(self, m, &info).map(|d| d.access);
        };
        let s = self.symbol(m);
        let members = if s.kind == Kind::Def { &info.methods } else { &info.fields };
        members.iter().find(|d| d.name == s.name && d.descriptor == descriptor).map(|d| d.access)
    }

    /// Determines whether `s` is a class of a Java source of the run, its object or the object's
    /// class.
    pub fn is_in_java_source(&self, s: SymbolId) -> bool {
        self.is_from_classfile(s) && self.class_origin(s) == Some(ClassOrigin::JavaSource)
    }

    /// Finds the constructor of library class `c` that its JDK class file declares first.
    pub fn first_java_constructor(&mut self, c: SymbolId) -> Option<SymbolId> {
        let info = self.jdk_class_of(c)?;
        let constructors = self.decl(c, nme::CONSTRUCTOR).ok()?;
        let place = |u: &mut Universe, m: SymbolId| {
            let erased = u.erased_method(m).0;
            let same = |d: &str| super::descriptor_erasure(d).is_some_and(|(params, _)| params == erased);
            info.methods.iter().position(|d| d.name == nme::CONSTRUCTOR && same(&d.descriptor))
        };
        let placed = constructors.into_iter().filter_map(|m| Some((place(self, m)?, m)));
        placed.min_by_key(|&(at, _)| at).map(|(_, m)| m)
    }

    /// The class file or Java source of class `c` or of the class whose object's class `c` is.
    fn java_info(&mut self, c: SymbolId) -> Option<Arc<ClassInfo>> {
        if !self.is_from_classfile(c) {
            return self.jdk_class_of(c);
        }
        let binary = self.binary_name(c).replace('.', "/");
        let class = binary.strip_suffix('$').filter(|_| self.is_module_class(c));
        self.java_class_info(class.unwrap_or(&binary))
    }
}

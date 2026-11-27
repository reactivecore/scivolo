//! Where a class of the class path is read from (dotty's `associatedFile`).

use super::{SymbolId, Universe};

/// The file a class is read from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ClassOrigin {
    /// File `file` of class path entry `entry`, an index of the paths `Universe::open` got: the
    /// TASTy file of its top-level class (`p/C.tasty`) or its class file (`p/C$D.class`), for the
    /// object of a Java class that class's.
    Entry { entry: usize, file: String },
    /// A class file of the JDK.
    Jdk,
    /// A Java source of the run.
    JavaSource,
}

impl Universe {
    /// Determines the file class `c` is read from; none for a class of the run's Scala sources
    /// or one the compiler defines (`Any`, `<repeated>`), but `java.lang.Object`, the JDK's. A
    /// class of a jar whose class files are not read (javalib's TASTy, the JDK's declarations)
    /// is the JDK's.
    pub fn class_origin(&self, c: SymbolId) -> Option<ClassOrigin> {
        let classes = self.java_classes.as_ref();
        if let Some((file, _)) = self.symbol(c).tree {
            let path = &self.files[file.0 as usize].path;
            let entry = self.library.jar_of(path)?;
            if classes.is_some_and(|j| !j.reads_jar(entry)) {
                return Some(ClassOrigin::Jdk);
            }
            return Some(ClassOrigin::Entry { entry, file: path.clone() });
        }
        if c == self.defn().object {
            return Some(ClassOrigin::Jdk);
        }
        if !self.is_from_classfile(c) {
            return None;
        }
        let binary = self.binary_name(c);
        let class = match self.is_module_class(c) {
            true => binary.strip_suffix('$').unwrap_or(&binary),
            false => &binary,
        };
        let internal = class.replace('.', "/");
        match classes.and_then(|j| j.jar_of(&internal)) {
            Some(entry) => Some(ClassOrigin::Entry { entry, file: format!("{internal}.class") }),
            None if classes.is_some_and(|j| j.in_sources(&internal)) => Some(ClassOrigin::JavaSource),
            None => Some(ClassOrigin::Jdk),
        }
    }
}

//! Where a class of the class path is read from (dotty's `associatedFile`), and the infos of the
//! classes of earlier runs.

use super::{FileId, SymbolId, Universe};
use crate::types::TypeId;

/// The file a class is read from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ClassOrigin {
    /// File `file` of class path entry `entry`, an index of the paths `Universe::open` got,
    /// the entry `set_earlier_run_entry` names not counted: the TASTy file of its top-level class
    /// (`p/C.tasty`) or its class file (`p/C$D.class`), for the object of a Java class that
    /// class's.
    Entry { entry: usize, file: String },
    /// A class file of the JDK.
    Jdk,
    /// A Java source of the run.
    JavaSource,
    /// A class an earlier run compiled from the run's Scala sources.
    EarlierRun,
}

/// The roles of class path entries other than the library's: the JDK's jars, the jar compiled in
/// the same run, the classes of an earlier run.
#[derive(Clone, Default)]
pub struct ClassPathRoles {
    /// Whether javalib's members that JDK 17 lacks are left out where only the JDK API's are seen.
    pub jdk_17_view: bool,
    /// The indices of the jars whose classes stand for the JDK's.
    pub jdk_jars: std::ops::Range<usize>,
    /// The jar whose classes are compiled in the same run as the sources, if one is.
    pub same_run_jar: Option<usize>,
    /// The class path entry holding the classes an earlier run compiled from the sources.
    pub earlier_run_entry: Option<usize>,
}

impl Universe {
    /// Makes class path entry `entry` (an index) hold the classes an earlier run compiled from
    /// the sources, as when files suspended on the run's macros are compiled again.
    pub fn set_earlier_run_entry(&mut self, entry: usize) {
        self.class_path.earlier_run_entry = Some(entry);
    }

    /// Reduces the projections on class types in info `t` of symbol `sym`, decoded from `file`, if
    /// an earlier run compiled the file, as typing its source did (`reduced_class_projection`);
    /// `t` otherwise. `t` stands for the info while it is reduced.
    pub fn with_earlier_run_projections(&mut self, sym: SymbolId, file: FileId, t: TypeId) -> TypeId {
        let Some(earlier) = self.class_path.earlier_run_entry else { return t };
        if self.library.jar_of(&self.loaded(file).path) != Some(earlier) {
            return t;
        }
        self.infos.insert(sym, t);
        self.with_class_projections_reduced(t)
    }

    /// Determines the file class `c` is read from; none for a class of the run's Scala sources
    /// or one the compiler defines (`Any`, `<repeated>`), but `java.lang.Object`, the JDK's. A
    /// class of a jar whose class files are not read (javalib's TASTy, the JDK's declarations)
    /// is the JDK's.
    pub fn class_origin(&self, c: SymbolId) -> Option<ClassOrigin> {
        let classes = self.loaders.java_classes.as_ref();
        if let Some((file, _)) = self.symbol(c).tree {
            let path = &self.loaded(file).path;
            let entry = self.library.jar_of(path)?;
            if classes.is_some_and(|j| !j.reads_jar(entry)) {
                return Some(ClassOrigin::Jdk);
            }
            return Some(self.entry_origin(entry, path.clone()));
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
            Some(entry) => Some(self.entry_origin(entry, format!("{internal}.class"))),
            None if classes.is_some_and(|j| j.in_sources(&internal)) => Some(ClassOrigin::JavaSource),
            None => Some(ClassOrigin::Jdk),
        }
    }

    /// The origin of file `file` of class path entry `entry`.
    fn entry_origin(&self, entry: usize, file: String) -> ClassOrigin {
        match self.class_path.earlier_run_entry {
            Some(earlier) if entry == earlier => ClassOrigin::EarlierRun,
            Some(earlier) if entry > earlier => ClassOrigin::Entry { entry: entry - 1, file },
            _ => ClassOrigin::Entry { entry, file },
        }
    }
}

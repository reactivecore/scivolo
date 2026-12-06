//! The finality of the library's JDK classes as the JDK's class files give it.

use super::super::{SymbolId, Universe};
use classfile::ACC_FINAL;

/// The public classes of JDK 21 whose finality javalib's classes of the same name do not have:
/// each full name and whether the JDK's class is final.
pub const JDK_21_FINALITY: [(&str, bool); 14] = [
    ("java.lang.Character", true),
    ("java.lang.WrongThreadException", true),
    ("java.math.MathContext", true),
    ("java.net.NetworkInterface", true),
    ("java.nio.file.AccessMode", true),
    ("java.nio.file.FileVisitOption", true),
    ("java.nio.file.StandardCopyOption", true),
    ("java.nio.file.StandardOpenOption", true),
    ("java.nio.file.attribute.PosixFilePermission", true),
    ("java.security.AccessControlException", false),
    ("java.util.EnumSet", false),
    ("java.util.concurrent.ThreadLocalRandom", true),
    ("java.util.concurrent.TimeUnit", true),
    ("java.util.random.RandomGeneratorFactory", true),
];

impl Universe {
    /// Determines whether class `c` is final as dotty sees it: a library class with a JDK class
    /// file as that file says, as the JDK's enum `TimeUnit`, an `abstract class` in javalib, or
    /// `AccessControlException`, final in javalib only; without a JDK, as JDK 21's class file says
    /// (`JDK_21_FINALITY`); another class or an object as flagged.
    pub fn is_class_final_as_in_jdk(&mut self, c: SymbolId) -> bool {
        if self.is_module_class(c) {
            return self.symbol(c).is_final();
        }
        if let Some(info) = self.jdk_class_of(c) {
            return info.access & ACC_FINAL != 0;
        }
        let library = !self.has_jdk() && !self.modes.javalib_sources && self.symbol(c).tree.is_some();
        let full = library.then(|| self.full_name(c));
        let listed = full.and_then(|f| JDK_21_FINALITY.iter().find(|(name, _)| *name == f));
        listed.map_or_else(|| self.symbol(c).is_final(), |&(_, is_final)| is_final)
    }
}

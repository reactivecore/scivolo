//! Library traits the JDK has as classes.

use super::super::{SymbolId, Universe};
use crate::tags::TRAIT;
use classfile::{ACC_INTERFACE, ClassInfo};

impl Universe {
    /// Makes library trait `c` a class if its JDK class file `info` is one, as `ThreadInfo`'s, so
    /// that its methods are called as a class's and its constructor is one the JDK may lack.
    pub fn take_jdk_kind(&mut self, c: SymbolId, info: &ClassInfo) {
        if self.is_trait(c) && info.access & ACC_INTERFACE == 0 {
            let flags = self.symbol(c).flags.without(TRAIT);
            self.symbols[c.0 as usize].flags = flags;
        }
    }

    /// Determines whether class `c` is a trait, a library class with a JDK class file as that file
    /// says.
    pub fn is_trait_as_in_jdk(&mut self, c: SymbolId) -> bool {
        self.jdk_class_of(c);
        self.is_trait(c)
    }
}

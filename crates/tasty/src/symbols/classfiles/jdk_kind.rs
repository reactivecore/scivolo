//! Library traits the JDK has as classes.

use super::super::{SymbolId, Universe};
use crate::tags::{PRIVATE, TRAIT};
use classfile::{ACC_INTERFACE, ACC_PRIVATE, ClassInfo};
use names::nme;

impl Universe {
    /// Makes library trait `c` a class if its JDK class file `info` is one, as `ThreadInfo`'s, so
    /// that its methods are called as a class's; its constructor is private if all of `info` are.
    pub fn take_jdk_kind(&mut self, c: SymbolId, info: &ClassInfo) {
        if !self.is_trait(c) || info.access & ACC_INTERFACE != 0 {
            return;
        }
        let flags = self.symbol(c).flags.without(TRAIT);
        self.symbols.get_mut(c).flags = flags;

        let mut constructors = info.methods.iter().filter(|m| m.name == nme::CONSTRUCTOR);
        if constructors.all(|m| m.access & ACC_PRIVATE != 0) {
            for d in self.decls_named(c, nme::CONSTRUCTOR) {
                let flags = self.symbol(d).flags.with(PRIVATE);
                self.symbols.get_mut(d).flags = flags;
            }
        }
    }
}

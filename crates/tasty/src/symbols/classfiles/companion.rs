//! The object of a library class without one whose JDK class file has static members, as
//! `java.lang.Enum` of `Enum.valueOf` (ADR 0107).

use super::super::builtin::synthetic;
use super::super::{Kind, SymbolId, Universe};
use crate::tags::{FINAL, OBJECT};
use crate::types::Type;
use classfile::{ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC, MemberInfo};

impl Universe {
    /// Enters, once per class, into package `pkg` the object of the public library class among
    /// `found`, the declarations a lookup found there, if `found` holds no object and the class's
    /// JDK class file has public or protected static members: the object and its class, as a JDK
    /// class's are entered, its class with those members. The object, if entered.
    pub fn jdk_companion(&mut self, pkg: SymbolId, found: &[SymbolId]) -> Option<SymbolId> {
        if self.loaders.jdk.is_none() || found.iter().any(|&d| self.symbol(d).kind != Kind::Class) {
            return None;
        }
        let &c = found.iter().find(|&&d| !self.symbol(d).flags.has(OBJECT))?;
        if !self.loaders.jdk_companion_classes.insert(c) {
            return None;
        }
        let info = self.jdk_class_of(c).filter(|i| i.access & ACC_PUBLIC != 0)?;
        let visible =
            |m: &MemberInfo| m.access & ACC_STATIC != 0 && m.access & (ACC_PUBLIC | ACC_PROTECTED) != 0;
        if !info.fields.iter().chain(&info.methods).any(visible) {
            return None;
        }
        let name = self.symbol(c).name.clone();
        let object = self.types.intern(Type::Sym(None, self.defn().object));
        let statics = synthetic(self, pkg, &format!("{name}$"), Kind::Class, &[OBJECT, FINAL]);
        self.parents.insert(statics, vec![object]);
        let module = synthetic(self, pkg, &name, Kind::Val, &[OBJECT, FINAL]);
        let module_type = self.types.intern(Type::Sym(None, statics));
        self.infos.insert(module, module_type);
        self.loaders.java_stubs.extend([statics, module]);
        self.loaders.classfile_classes.extend([statics, module]);
        self.enter_jdk_where(statics, &info, |_| true);
        Some(module)
    }
}

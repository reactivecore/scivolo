//! The object of a library class without one whose JDK class file has static members or static
//! nested classes, as `java.lang.Enum` of `Enum.valueOf` or `MethodHandles.Lookup` of
//! `Lookup.ClassOption` (ADR 0107).

use super::super::builtin::synthetic;
use super::super::{Kind, SymbolId, Universe};
use super::classpath;
use crate::tags::{FINAL, OBJECT};
use crate::types::Type;
use classfile::{ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC, ClassInfo, MemberInfo};

impl Universe {
    /// Enters, once per class, into `owner`, a package or an object's class, the object of the
    /// public library class among `found`, the declarations a lookup found there, if `found` holds
    /// no object and the class's JDK class file has public or protected static members or static
    /// nested classes: the object and its class, as a JDK class's are entered, its class with
    /// those members and nested classes. The object, if entered.
    pub fn jdk_companion(&mut self, owner: SymbolId, found: &[SymbolId]) -> Option<SymbolId> {
        let static_owner = self.symbol(owner).kind == Kind::Package || self.symbol(owner).flags.has(OBJECT);
        if self.loaders.jdk.is_none()
            || !static_owner
            || found.iter().any(|&d| self.symbol(d).kind != Kind::Class)
        {
            return None;
        }
        let &c = found.iter().find(|&&d| !self.symbol(d).flags.has(OBJECT))?;
        if !self.loaders.jdk_companion_classes.insert(c) {
            return None;
        }
        let info = self.jdk_class_of(c).filter(|i| i.access & ACC_PUBLIC != 0)?;
        let visible = |access: u16| access & ACC_STATIC != 0 && access & (ACC_PUBLIC | ACC_PROTECTED) != 0;
        let members = info.fields.iter().chain(&info.methods).any(|m: &MemberInfo| visible(m.access));
        if !members && !static_nested(&info).any(|n| visible(n.flags)) {
            return None;
        }
        let name = self.symbol(c).name.clone();
        let object = self.types.intern(Type::Sym(None, self.defn().object));
        let statics = synthetic(self, owner, &format!("{name}$"), Kind::Class, &[OBJECT, FINAL]);
        self.parents.insert(statics, vec![object]);
        let module = synthetic(self, owner, &name, Kind::Val, &[OBJECT, FINAL]);
        let module_type = self.types.intern(Type::Sym(None, statics));
        self.infos.insert(module, module_type);
        self.loaders.java_stubs.extend([statics, module]);
        self.loaders.classfile_classes.extend([statics, module]);
        self.enter_jdk_where(statics, &info, |_| true);
        self.enter_static_nested(statics, &info);
        Some(module)
    }

    /// Enters into object's class `statics` the static nested classes of JDK class file `info`.
    fn enter_static_nested(&mut self, statics: SymbolId, info: &ClassInfo) {
        let nested: Vec<_> = static_nested(info).cloned().collect();
        for n in nested {
            let (Some(simple), Some(inner)) = (&n.name, self.jdk_class(&n.inner)) else { continue };
            let access = inner.access & !(ACC_PUBLIC | ACC_PROTECTED | ACC_PRIVATE) | n.flags;
            classpath::enter(self, statics, simple, &inner, access);
        }
    }
}

/// The `InnerClasses` entries of the static classes nested in class file `info`.
fn static_nested(info: &ClassInfo) -> impl Iterator<Item = &classfile::InnerClass> {
    let outer = info.name.as_str();
    info.inner_classes.iter().filter(move |n| n.outer.as_deref() == Some(outer) && n.flags & ACC_STATIC != 0)
}

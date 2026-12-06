// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The signature polymorphic methods of `MethodHandle` and `VarHandle` (JLS 15.12.3), and their
//! instances at calls.

use super::super::{Symbol, SymbolId, Universe};
use crate::shared_map::{SharedMap, SharedSet};
use crate::types::TypeId;
use classfile::{ACC_NATIVE, ACC_VARARGS, MemberInfo};

/// The classes whose native varargs methods are signature polymorphic (dotty's
/// `containsSignaturePolymorphic`).
const SIGNATURE_POLYMORPHIC_CLASSES: [&str; 2] =
    ["java.lang.invoke.MethodHandle", "java.lang.invoke.VarHandle"];

/// The annotation a class file's native method has (dotty's `NativeAnnot`).
const NATIVE_ANNOT: &str = "scala.native";

/// Whether method `m` of the class file of class `class` is signature polymorphic: native
/// varargs, of `MethodHandle` or `VarHandle`.
pub fn is_signature_polymorphic(u: &Universe, class: SymbolId, m: &MemberInfo) -> bool {
    m.access & (ACC_NATIVE | ACC_VARARGS) == ACC_NATIVE | ACC_VARARGS
        && SIGNATURE_POLYMORPHIC_CLASSES.contains(&u.full_name(class).as_str())
}

/// The signature polymorphic methods of a universe and their instances.
#[derive(Clone, Default)]
pub struct SignaturePolymorphic {
    methods: SharedSet<SymbolId>,
    instances: SharedMap<SymbolId, SymbolId>,
}

impl Universe {
    /// Records method `m`, entered from a class file, as signature polymorphic.
    pub fn set_signature_polymorphic(&mut self, m: SymbolId) {
        self.loaders.signature_polymorphic.methods.insert(m);
    }

    /// Whether `m` is a signature polymorphic method (dotty's `isSignaturePolymorphic`): one a
    /// class file declares so, or a `@native` method of `MethodHandle` or `VarHandle` of the JDK
    /// jars or, without a JDK's class files, of the JDK's declarations over javalib's
    /// (`JdkMemberDeclarations.scala`), which stand for the JDK's Java classes, with no type
    /// parameters and one parameter list of one repeated parameter.
    pub fn is_signature_polymorphic(&mut self, m: SymbolId) -> bool {
        if self.loaders.signature_polymorphic.methods.contains(&m) {
            return true;
        }
        let Some(owner) = self.symbol(m).owner else { return false };
        let declared = self.loaders.jdk.is_none()
            && self.symbol(m).tree.is_some_and(|(f, _)| self.is_jdk_declaration_file(f));
        if !matches!(self.symbol(owner).name.as_str(), "MethodHandle" | "VarHandle")
            || !SIGNATURE_POLYMORPHIC_CLASSES.contains(&self.full_name(owner).as_str())
            || !(self.is_from_jdk_jars(owner) || declared)
        {
            return false;
        }
        let info = self.info(m);
        let param = match self.method(info) {
            Some(b) if self.method(b.result).is_none() && b.params.len() == 1 => b.params[0].1,
            _ => return false,
        };
        let polymorphic = self.repeated_elem(param).is_some() && self.is_annotated(m, NATIVE_ANNOT);
        if polymorphic {
            self.loaders.signature_polymorphic.methods.insert(m);
        }
        polymorphic
    }

    /// Creates an instance of signature polymorphic method `m` of type `info`, not entered into
    /// its class (dotty's `retypeSignaturePolymorphicFn`).
    pub fn signature_polymorphic_instance(&mut self, m: SymbolId, info: TypeId) -> SymbolId {
        let s = self.symbol(m);
        let instance = Symbol {
            name: s.name.clone(),
            kind: s.kind,
            owner: s.owner,
            flags: s.flags,
            target: s.target.clone(),
            is_extern: false,
            name_kind: s.name_kind,
            decls: Vec::new(),
            tree: None,
        };
        let id = self.symbols.push(instance);
        self.infos.insert(id, info);
        self.loaders.signature_polymorphic.instances.insert(id, m);
        id
    }

    /// The signature polymorphic method `s` is an instance of, if it is one (dotty's
    /// `originalSignaturePolymorphic`).
    pub fn original_signature_polymorphic(&self, s: SymbolId) -> Option<SymbolId> {
        self.loaders.signature_polymorphic.instances.get(&s).copied()
    }
}

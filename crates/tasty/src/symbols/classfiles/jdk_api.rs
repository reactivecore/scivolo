//! The members of the library's JDK classes as the JDK's class files declare them (ADR 0118).

use super::super::{Kind, SymbolId, Universe};
use super::descriptor_erasure;
use super::javalib::library_owners;
use super::method_type::method_type;
use super::signature_polymorphic::is_signature_polymorphic;
use super::signatures::Sig;
use crate::tags::OBJECT;
use crate::types::TypeId;
use classfile::{ACC_BRIDGE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC, ACC_SYNTHETIC, ClassInfo, MemberInfo};
use names::nme;

impl Universe {
    /// Determines whether member `m` of a `java.*` or `javax.*` class of the library is missing
    /// from that class's JDK class file, as javalib's helper `Map.usingEntry` is: no public or
    /// protected member there has its name, staticness and erasure. False without a JDK or
    /// without the class file.
    pub fn jdk_lacks(&mut self, m: SymbolId) -> bool {
        let Some(owner) = self.symbol(m).owner else { return false };
        let Some(info) = self.jdk_class_of(owner) else { return false };
        declaration(self, m, &info).is_none()
    }

    /// Determines whether `sym`, an object of the library or its class, stands for the statics of
    /// a public JDK class, as javalib's `private object BitSet` does for `java.util.BitSet`.
    pub fn is_jdk_public_object(&mut self, sym: SymbolId) -> bool {
        if !self.symbol(sym).flags.has(OBJECT) {
            return false;
        }
        let class = if self.is_class(sym) { Some(sym) } else { self.module_class(sym) };
        let info = class.and_then(|c| self.jdk_class_of(c));
        info.is_some_and(|i| i.access & ACC_PUBLIC != 0)
    }

    /// Selects among members `found` of class `owner` those `jdk_lacks` finds, all where the JDK
    /// lacks the class (`jdk_lacks_class`), each member
    /// checked once: methods, values and class parameters, not objects nor members entered from
    /// class files. The others take their types from the JDK (`take_jdk_type`), and are signature
    /// polymorphic where the JDK's are (javalib's `VarHandle.compareAndSet`). The JDK's members of
    /// their name that none of them declares are entered beside them (`JarFile`'s constructor
    /// taking a `Runtime.Version`).
    pub fn jdk_lacking(&mut self, owner: SymbolId, found: &[SymbolId]) -> Vec<SymbolId> {
        let fresh: Vec<SymbolId> =
            found.iter().copied().filter(|&m| self.jdk_checked.insert(m) && self.is_api_term(m)).collect();
        if fresh.is_empty() {
            return fresh;
        }
        let Some(info) = self.jdk_class_of(owner) else {
            return if self.jdk_lacks_class(owner) { fresh } else { Vec::new() };
        };
        let mut lacking = Vec::new();
        for &m in &fresh {
            match declaration(self, m, &info) {
                Some(member) => {
                    self.take_jdk_type(m, member, &info);
                    if is_signature_polymorphic(self, owner, member) {
                        self.set_signature_polymorphic(m);
                    }
                }
                None => lacking.push(m),
            }
        }
        let declared: Vec<String> =
            found.iter().filter_map(|&m| declaration(self, m, &info).map(|d| d.descriptor.clone())).collect();
        if !declared.is_empty() {
            let name = self.symbol(fresh[0]).name.clone();
            self.enter_jdk_where(owner, &info, |d| d.name == name && !declared.contains(&d.descriptor));
        }
        lacking
    }

    /// Gives method `m` the type of its declaration `member` in JDK class file `info`
    /// (`jdk_info`), also a parameterless one where the JDK's takes `()` (javalib's
    /// `def newKeySet[K]`), but where they have other numbers of parameter clauses.
    fn take_jdk_type(&mut self, m: SymbolId, member: &MemberInfo, info: &ClassInfo) {
        if self.symbol(m).kind != Kind::Def {
            return;
        }
        let Some(t) = jdk_type(self, m, member, info) else { return };
        let own = self.info(m);
        let (own, theirs) = (self.param_clauses(own), self.param_clauses(t));
        let nullary = own.is_empty() && matches!(&theirs[..], [(_, ps)] if ps.is_empty());
        if own.len() == theirs.len() || nullary {
            self.set_info(m, t);
        }
    }

    /// Whether `m` is a method, a value or a class parameter (`Date.milliseconds`) of a class's
    /// TASTy, neither an object, a trait's constructor nor `String.+`, which dotty adds to the
    /// JDK's `String`.
    fn is_api_term(&self, m: SymbolId) -> bool {
        let s = self.symbol(m);
        let term = s.kind == Kind::Def || matches!(s.kind, Kind::Val | Kind::Param) && !s.flags.has(OBJECT);
        let trait_init = s.name == nme::CONSTRUCTOR && s.owner.is_some_and(|o| self.is_trait(o));
        let string_add = s.name == nme::ADD && s.owner == Some(self.defn().string);
        term && !trait_init && !string_add && !self.classfile_descriptors.contains_key(&m)
    }

    /// Determines the declarations of class `c` as looking each up by name gives them: those of
    /// its JDK class file in place of the library's the JDK lacks (`Annotation.annotationType`,
    /// javalib's of another type); all of the JDK's entered if `c` takes the class file's parents
    /// (`Enum.describeConstable` of the JDK's `Constable`).
    pub fn jdk_viewed_decls(&mut self, c: SymbolId) -> Vec<SymbolId> {
        if self.is_jdk_parented(c) {
            self.enter_jdk_members(c);
        }
        if self.jdk_class_of(c).is_some() {
            let decls = self.symbol(c).decls.iter();
            let names: Vec<String> = decls.map(|&d| self.symbol(d).name.clone()).collect();
            for name in &names {
                let _ = self.decl(c, name);
            }
        }
        self.symbol(c).decls.clone()
    }

    /// Determines whether the declarations of library class `c` are those of its JDK class file,
    /// as dotty's `ClassfileParser` reads them: `c` has one with the parents of `c` but `Object`
    /// and `Any`, the library's members the JDK lacks hidden and all of the JDK's entered.
    pub fn is_jdk_viewed(&mut self, c: SymbolId) -> bool {
        let Some(info) = self.jdk_class_of(c) else { return false };
        let root = |p: &str| p == "java/lang/Object" || p == "scala/Any";
        let jdk = info.superclass.iter().chain(&info.interfaces);
        let mut jdk: Vec<&str> = jdk.map(String::as_str).filter(|p| !root(p)).collect();
        let parents = self.parents(c);
        let mut own: Vec<String> = parents
            .into_iter()
            .filter_map(|p| self.class_symbol(p).map(|p| self.full_name(p).replace('.', "/")))
            .filter(|p| !root(p))
            .collect();
        jdk.sort_unstable();
        own.sort_unstable();
        if jdk != own {
            return false;
        }
        self.jdk_viewed_decls(c);
        self.enter_jdk_members(c);
        true
    }

    /// Determines whether the JDK class file of library class `c` derives from that of library
    /// class `base`, as `AbstractStringBuilder`'s from `CharSequence`'s, which javalib's does not.
    pub fn jdk_derives_from(&mut self, c: SymbolId, base: SymbolId) -> bool {
        let (Some(info), Some(base)) = (self.jdk_class_of(c), self.jdk_class_of(base)) else { return false };
        let mut todo = vec![info];
        while let Some(info) = todo.pop() {
            if info.name == base.name {
                return true;
            }
            let parents = info.superclass.iter().chain(&info.interfaces);
            todo.extend(parents.filter_map(|p| self.jdk_class(p)));
        }
        false
    }

    /// Reads the type of member `m` of a `java.*` or `javax.*` class of the library from that
    /// class's JDK class file (`Comparator.thenComparing[U <: Comparable[? >: U]]` where javalib
    /// has `U <: Comparable[U]`), the JDK class's type parameters standing for the library
    /// class's; none without a JDK, the class file or the member, or if its signature is
    /// refused.
    pub fn jdk_info(&mut self, m: SymbolId) -> Option<TypeId> {
        let owner = self.symbol(m).owner?;
        let info = self.jdk_class_of(owner)?;
        let member = declaration(self, m, &info)?;
        jdk_type(self, m, member, &info)
    }
}

/// The type of member `m` of a library class as `member` of its JDK class file `info` declares
/// it; none if the signature is refused.
fn jdk_type(u: &mut Universe, m: SymbolId, member: &MemberInfo, info: &ClassInfo) -> Option<TypeId> {
    let owner = u.symbol(m).owner?;
    let statics = u.symbol(owner).flags.has(OBJECT);
    let owners = library_owners(u, owner, statics, info)?;
    let text = member.signature.as_deref().unwrap_or(&member.descriptor);
    match u.symbol(m).kind {
        Kind::Def => method_type(u, &owners, member, text).ok(),
        _ => Sig::new(text).ty(u, &owners.vars).ok(),
    }
}

/// The member of JDK class `info` that member `m` of its library class stands for: public or
/// protected, neither synthetic nor a bridge, of the name, staticness and erasure of `m`.
fn declaration<'a>(u: &mut Universe, m: SymbolId, info: &'a ClassInfo) -> Option<&'a MemberInfo> {
    let s = u.symbol(m);
    let name = s.name.clone();
    let method = s.kind == Kind::Def;
    let statics = s.owner.is_some_and(|o| u.symbol(o).flags.has(OBJECT));
    let erased = method.then(|| u.erased_method(m));
    let members = if method { &info.methods } else { &info.fields };
    members.iter().find(|d| {
        let visible = d.access & (ACC_PUBLIC | ACC_PROTECTED) != 0;
        let artifact = d.access & (ACC_SYNTHETIC | if method { ACC_BRIDGE } else { 0 }) != 0;
        let same_erasure = erased.as_ref().is_none_or(|(params, result)| {
            descriptor_erasure(&d.descriptor)
                .is_some_and(|(ps, r)| ps == *params && (name == nme::CONSTRUCTOR || r == *result))
        });
        d.name == name && visible && !artifact && (d.access & ACC_STATIC != 0) == statics && same_erasure
    })
}

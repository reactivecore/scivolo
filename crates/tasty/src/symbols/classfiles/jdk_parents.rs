//! The parents of the library's JDK classes as the JDK's class files give them.

use super::super::{Kind, SymbolId, Universe, module_class_name};
use super::javalib::library_owners;
use super::signatures::{Sig, cooked};
use crate::types::{Type, TypeId};
use classfile::ClassInfo;
use rustc_hash::FxHashSet;

/// The internal names of the classes every class derives from, left out when base classes are
/// compared.
const ROOTS: [&str; 4] = ["java/lang/Object", "scala/Any", "scala/AnyRef", "scala/Matchable"];

/// The public classes of JDK 21 whose parents javalib's classes of the same name take without a
/// JDK: each full name and the signature of JDK 21's class file, or its parents as one where it
/// has none. Listed are those whose javalib class has every base class of JDK 21's, so that no
/// upcast to a JDK base meets a runtime class without it, and `AccessControlException`, which
/// javalib's private constructor leaves without instances.
const JDK_21_PARENTS: [(&str, &str); 6] = [
    ("java.security.AccessControlException", "Ljava/lang/SecurityException;"),
    ("java.util.HexFormat", "Ljava/lang/Object;"),
    (
        "java.util.WeakHashMap",
        "<K:Ljava/lang/Object;V:Ljava/lang/Object;>Ljava/util/AbstractMap<TK;TV;>;Ljava/util/Map<TK;TV;>;",
    ),
    ("java.util.regex.Matcher", "Ljava/lang/Object;Ljava/util/regex/MatchResult;"),
    ("java.util.zip.Deflater", "Ljava/lang/Object;"),
    ("java.util.zip.Inflater", "Ljava/lang/Object;"),
];

impl Universe {
    /// Replaces `parents`, those library class `c` declares, by the parents of its JDK class file
    /// if the base classes of the two differ, as for `AccessControlException`, a
    /// `SecurityException` in the JDK and an `Exception` in javalib, or `Deflater`, an
    /// `AutoCloseable` in javalib only: dotty reads the class file. Without a JDK, by JDK 21's
    /// parents where `JDK_21_PARENTS` lists `c`, less those a later Java release than the one given
    /// added (`drop_newer_parents`). Unchanged for an object's class, and if the
    /// class file's signature is refused or its type parameters are not the library class's.
    pub fn adjust_for_jdk(&mut self, c: SymbolId, parents: &mut Vec<TypeId>) {
        if self.is_module_class(c) {
            return;
        }
        let Some(info) = self.jdk_class_of(c) else {
            self.adjust_for_jdk_21(c, parents);
            self.drop_newer_parents(c, parents);
            return;
        };
        if self.jdk_bases(&info) == self.library_bases(parents) {
            for p in parents.iter_mut() {
                *p = self.map_type(*p, &mut nested_jdk_class_ref);
            }
            return;
        }
        if let Some(jdk) = jdk_parents(self, c, &info) {
            *parents = jdk;
            self.loaders.jdk_parented.insert(c);
        }
    }

    /// Replaces `parents` of library class `c` by JDK 21's if `JDK_21_PARENTS` lists `c` and the
    /// universe has neither a JDK nor javalib's sources.
    fn adjust_for_jdk_21(&mut self, c: SymbolId, parents: &mut Vec<TypeId>) {
        let library = !self.has_jdk() && !self.modes.javalib_sources && self.symbol(c).tree.is_some();
        if !library || !self.full_name_starts_with(c, "java.") {
            return;
        }
        let full = self.full_name(c);
        let Some(&(_, signature)) = JDK_21_PARENTS.iter().find(|(name, _)| *name == full) else { return };
        let info = ClassInfo {
            access: 0,
            name: full.replace('.', "/"),
            superclass: None,
            interfaces: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            signature: Some(signature.to_owned()),
            annotations: Vec::new(),
            inner_classes: Vec::new(),
            permitted: Vec::new(),
            scala: None,
        };
        if let Some(jdk) = jdk_parents(self, c, &info) {
            *parents = jdk;
        }
    }

    /// Tells whether library class `c` takes the parents of its JDK class file (`adjust_for_jdk`).
    pub fn is_jdk_parented(&mut self, c: SymbolId) -> bool {
        self.parents(c);
        self.loaders.jdk_parented.contains(&c)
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

    /// The internal names of the base classes of JDK class `info`, itself and the roots left out.
    fn jdk_bases(&self, info: &ClassInfo) -> FxHashSet<String> {
        let mut bases = FxHashSet::default();
        let mut todo: Vec<String> = info.superclass.iter().chain(&info.interfaces).cloned().collect();
        while let Some(name) = todo.pop() {
            if ROOTS.contains(&name.as_str()) || !bases.insert(name.clone()) {
                continue;
            }
            if let Some(base) = self.jdk_class(&name) {
                todo.extend(base.superclass.iter().chain(&base.interfaces).cloned());
            }
        }
        bases
    }

    /// The internal names of the base classes of `parents`, a JDK class's name for a library
    /// class that has one, the roots left out.
    fn library_bases(&mut self, parents: &[TypeId]) -> FxHashSet<String> {
        let mut bases = FxHashSet::default();
        for &p in parents {
            let Some(p) = self.class_symbol(p) else { continue };
            for b in self.linearization(p) {
                let name = match self.jdk_class_of(b) {
                    Some(info) => info.name.clone(),
                    None => self.full_name(b).replace('.', "/"),
                };
                if !ROOTS.contains(&name.as_str()) {
                    bases.insert(name);
                }
            }
        }
        bases
    }
}

/// Rewrites reference `t` to a class nested in an object, `O.C`, as a member of `O`'s module class
/// if `C` has a JDK class file, as dotty's `sigToType` reads `O$C`; none for other types.
fn nested_jdk_class_ref(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let Type::TypeRef(prefix, name) = *u.ty(t) else { return None };
    let Type::TermRef(outer, object) = *u.ty(prefix) else { return None };
    u.resolve_ref(prefix).filter(|&o| u.is_module(o))?;
    let class = u.resolve_ref(t).filter(|&c| u.symbol(c).kind == Kind::Class)?;
    u.jdk_class_of(class)?;
    let module_class = module_class_name(u.types.name(object));
    let module_class = u.types.intern_name(&module_class);
    let prefix = u.types.intern(Type::TypeRef(outer, module_class));
    Some(u.types.intern(Type::TypeRef(prefix, name)))
}

/// The parents of library class `c` as its JDK class file `info` declares them, the class file's
/// type parameters standing for those of `c`, `Object` for `<FromJavaObject>`; none if the
/// signature is refused or the type parameters' counts differ.
fn jdk_parents(u: &mut Universe, c: SymbolId, info: &ClassInfo) -> Option<Vec<TypeId>> {
    let object = u.types.intern(Type::Sym(None, u.defn().object));
    let Some(signature) = info.signature.as_deref() else {
        let names = info.superclass.iter().chain(&info.interfaces);
        return Some(names.map(|n| if n == "java/lang/Object" { object } else { cooked(u, n) }).collect());
    };
    let owners = library_owners(u, c, false, info)?;
    let from_java_object = u.types.intern(Type::Sym(None, u.defn().from_java_object));
    let mut sig = Sig::new(signature);
    sig.type_params(u).ok()?;
    let mut parents = Vec::new();
    while !sig.at_end() {
        let parent = sig.ty(u, &owners.vars).ok()?;
        parents.push(if parent == from_java_object { object } else { parent });
    }
    Some(parents)
}

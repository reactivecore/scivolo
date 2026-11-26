// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//   compiler/src/dotty/tools/backend/jvm/BCodeUtils.scala
//! The access flags dotty gives a class it reads from a Java class file.

use super::Gen;
use classfile::{ACC_ABSTRACT, ACC_ANNOTATION, ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC, ClassInfo};
use std::collections::{HashMap, HashSet};
use tasty::{Kind, SymbolId, Universe};
use typer::tpd::{TNodeId, Tpd};

impl Gen<'_, '_> {
    /// Determines the flags of class `d` but `ACC_STATIC` as dotty's `javaFlags` gives them to
    /// the class it reads from the Java class file `d` stands for, of the JDK, a jar or a Java
    /// source (`ClassfileParser`'s flags): an enum abstract and not final once the run reads one of
    /// its constants, an interface abstract. None for a class of no Java class file and for an annotation
    /// interface.
    pub fn classfile_class_flags(&mut self, d: SymbolId) -> Option<u16> {
        let info = match self.l.u.jdk_class_of(d) {
            Some(info) => info,
            None if self.l.u.is_from_classfile(d) => {
                let internal = self.class_name(d);
                self.l.u.java_class_info(&internal)?
            }
            None => return None,
        };
        let access = info.access;
        if access & ACC_ANNOTATION != 0 {
            return None;
        }
        let interface = access & ACC_INTERFACE != 0;
        let enum_ = access & ACC_ENUM != 0;
        let enum_sealed = enum_ && self.reads_constant(d, &info);
        let abstract_ = interface || enum_sealed || access & ACC_ABSTRACT != 0;
        let final_ = access & ACC_FINAL != 0 && !abstract_;
        let flags = ACC_PUBLIC | if abstract_ { ACC_ABSTRACT } else { 0 };
        let flags = flags | if interface { ACC_INTERFACE } else { 0 } | if final_ { ACC_FINAL } else { 0 };
        Some(flags | if enum_ { ACC_ENUM } else { 0 })
    }

    /// Whether a tree of the run refers to a constant of Java enum `d` of class file `info`, which
    /// makes dotty complete it and seal `d` (`ClassfileParser`'s `MemberCompleter`).
    fn reads_constant(&mut self, d: SymbolId, info: &ClassInfo) -> bool {
        let (tpd, u) = (&*self.l.tpd, &*self.l.u);
        let referenced = self.referenced.get_or_insert_with(|| referenced_members(tpd, u));
        let module_class = self.l.u.companion_module(d).and_then(|m| self.l.u.module_class(m));
        let names: Vec<&HashSet<String>> =
            [Some(d), module_class].into_iter().flatten().filter_map(|o| referenced.get(&o)).collect();
        let constants = info.fields.iter().filter(|f| f.access & ACC_ENUM != 0);
        constants.into_iter().any(|f| names.iter().any(|n| n.contains(&f.name)))
    }
}

/// Collects the names of the values and methods the trees of `tpd` refer to, by owner.
fn referenced_members(tpd: &Tpd, u: &Universe) -> HashMap<SymbolId, HashSet<String>> {
    let mut by_owner: HashMap<SymbolId, HashSet<String>> = HashMap::new();
    let members = (0..tpd.len()).filter_map(|i| tpd.sym(TNodeId::new(i)));
    for s in members.filter(|&s| matches!(u.symbol(s).kind, Kind::Val | Kind::Def)) {
        if let Some(owner) = u.symbol(s).owner {
            by_owner.entry(owner).or_default().insert(u.symbol(s).name.clone());
        }
    }
    by_owner
}

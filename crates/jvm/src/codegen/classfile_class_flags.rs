// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/backend/jvm/BCodeUtils.scala
//! The access flags dotty gives a class it reads from a Java class file.

use super::Gen;
use classfile::{ACC_ABSTRACT, ACC_ANNOTATION, ACC_ENUM, ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC, ClassInfo};
use lower::Lower;
use std::collections::{BTreeSet, HashMap, HashSet};
use tasty::{Kind, SymbolId, Universe};
use typer::tpd::{TNodeId, Tpd, Tree};

impl Gen<'_, '_> {
    /// Determines the flags of class `d` but `ACC_STATIC` as dotty's `javaFlags` gives them to
    /// the class it reads from the Java class file `d` stands for, of the JDK, a jar or a Java
    /// source (`ClassfileParser`'s flags): an interface abstract; an enum with constants abstract
    /// and not final when it is sealed, as for a Java source's enum, or a JDK or jar enum one of
    /// whose constants the run reads or that a match's scrutinee or patterns have as type. None
    /// for a class of no Java class file and for an annotation interface.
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
        let enum_sealed = enum_ && self.is_sealed_enum(d, &info);
        let abstract_ = interface || enum_sealed || access & ACC_ABSTRACT != 0;
        let final_ = access & ACC_FINAL != 0 && !abstract_;
        let flags = ACC_PUBLIC | if abstract_ { ACC_ABSTRACT } else { 0 };
        let flags = flags | if interface { ACC_INTERFACE } else { 0 } | if final_ { ACC_FINAL } else { 0 };
        Some(flags | if enum_ { ACC_ENUM } else { 0 })
    }

    /// Whether dotty seals Java enum `d` of class file `info` by the end of the run: a Java
    /// source's enum with constants (`Namer`'s `addChild`), else one whose constants a tree of the
    /// run completes (`ClassfileParser`'s `MemberCompleter`) or whose children a match's
    /// exhaustivity check asks for (`SymDenotation.children`).
    fn is_sealed_enum(&mut self, d: SymbolId, info: &ClassInfo) -> bool {
        let mut constants = info.fields.iter().filter(|f| f.access & ACC_ENUM != 0).peekable();
        if constants.peek().is_none() {
            return false;
        }
        let internal = self.class_name(d);
        if self.l.u.java_sources().is_some_and(|s| s.declares(&internal)) {
            return true;
        }
        let (tpd, u) = (&*self.l.tpd, &mut *self.l.u);
        let uses = self.enum_uses.get_or_insert_with(|| EnumUses::of(tpd, u));
        if uses.matched.contains(&d) {
            return true;
        }
        let module_class = self.l.u.companion_module(d).and_then(|m| self.l.u.module_class(m));
        let names: Vec<&HashSet<String>> =
            [Some(d), module_class].into_iter().flatten().filter_map(|o| uses.members.get(&o)).collect();
        constants.any(|f| names.iter().any(|n| n.contains(&f.name)))
    }
}

/// Lists the internal names of the Java enums that the trees of `l` seal (`EnumUses`), which dotty
/// marks abstract in the class files of the whole run; a group of its files tells them the others.
pub fn sealed_java_enums(l: &mut Lower) -> BTreeSet<String> {
    let uses = EnumUses::of(l.tpd, l.u);
    let owners: HashSet<SymbolId> = uses.members.keys().chain(&uses.matched).copied().collect();
    let mut g = Gen::new(l);
    let mut classes: HashSet<SymbolId> = owners.iter().filter_map(|&o| g.l.u.companion_class(o)).collect();
    classes.extend(owners);
    g.enum_uses = Some(uses);
    let sealed = |f: u16| f & (ACC_ENUM | ACC_ABSTRACT) == ACC_ENUM | ACC_ABSTRACT;
    classes.retain(|&c| g.l.u.is_class(c) && g.classfile_class_flags(c).is_some_and(sealed));
    classes.into_iter().map(|c| g.class_name(c)).collect()
}

/// What the trees of a run use that makes dotty seal a Java enum.
pub struct EnumUses {
    /// The names of the values and methods the trees refer to, by owner.
    members: HashMap<SymbolId, HashSet<String>>,
    /// The classes of the scrutinees of matches and of their patterns.
    matched: HashSet<SymbolId>,
}

impl EnumUses {
    /// Collects the uses in the trees of `tpd`.
    fn of(tpd: &Tpd, u: &mut Universe) -> Self {
        let mut uses = EnumUses { members: HashMap::new(), matched: HashSet::new() };
        for id in (0..tpd.len()).map(TNodeId::new) {
            let member = tpd.sym(id).filter(|&s| matches!(u.symbol(s).kind, Kind::Val | Kind::Def));
            if let Some(s) = member
                && let Some(owner) = u.symbol(s).owner
            {
                uses.members.entry(owner).or_default().insert(u.symbol(s).name.clone());
            }
            if let Tree::CaseDef { pat, .. } = *tpd.tree(id) {
                tpd.fold((), pat, &mut |(), p| uses.add_matched(tpd, u, p));
            }
        }
        uses
    }

    /// Adds the class of the type of tree `t`, if it has one.
    fn add_matched(&mut self, tpd: &Tpd, u: &mut Universe, t: TNodeId) {
        let Some(tpe) = tpd.get(t).tpe else { return };
        let widened = u.widen(tpe);
        if let Some(c) = u.class_symbol(widened) {
            self.matched.insert(c);
        }
    }
}

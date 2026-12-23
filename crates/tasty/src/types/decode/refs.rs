// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! References to definitions and packages.

use super::Decoder;
use crate::NodeId;
use crate::tags::*;
use crate::types::{Binder, Type, TypeId};
use names::nme;

impl Decoder<'_> {
    /// The prefix of the reference at `id`, its first child; a package as its `this` if the
    /// decoder refers to members of packages so.
    pub fn prefix(&mut self, id: NodeId) -> TypeId {
        let prefix = self.kid(id, 0);
        match self.types.get(prefix) {
            Type::Package(_) if self.package_this => self.types.intern(Type::This(prefix)),
            _ => prefix,
        }
    }

    /// The prefix of the type reference at `id`; an object of the file as its class if the
    /// decoder refers to members of packages through their `this`, as a class file refers to a
    /// static nested class.
    pub fn type_prefix(&mut self, id: NodeId) -> TypeId {
        let prefix = self.prefix(id);
        let Type::Sym(Some(outer), _) = *self.types.get(prefix) else { return prefix };
        let path = self.ast.deref(self.ast.kids(id)[0]);
        if !self.package_this || self.ast.tag(path) != TERMREFsymbol {
            return prefix;
        }
        let Some(def) = self.ast.at(self.ast.node(path).a as u32) else { return prefix };
        let class = crate::symbols::module_class_name(self.text(def));
        let class = self.types.intern_name(&class);
        self.types.intern(Type::TypeRef(outer, class))
    }

    /// Decodes the `REFINEDtpt` at `id`: its parent refined by its members, a recursive type if a
    /// member refers to another (dotty's `assignType` of a `RefinedTypeTree`, `RecType.closeOver`).
    pub fn refined_tpt(&mut self, id: NodeId) -> Type {
        let ast = self.ast;
        let (binder, kids) = (self.binder(id), ast.kids(id));
        let outer = self.selves.len();
        self.selves.extend(kids[1..].iter().map(|&m| (m, binder, false)));
        self.refining.push(id);
        let t = self.refined(kids[0], &kids[1..]);
        self.refining.pop();
        let recursive = self.selves[outer..].iter().any(|&(_, _, used)| used);
        self.selves.truncate(outer);
        match recursive {
            true => Type::Rec(binder, t),
            false => *self.types.get(t),
        }
    }

    /// Decodes a reference to member `def` of a refinement being decoded, through its recursive
    /// `this`.
    fn self_ref(&mut self, def: NodeId, term: bool) -> Option<Type> {
        let entry = self.selves.iter_mut().rev().find(|(m, _, _)| *m == def)?;
        entry.2 = true;
        let this = self.types.intern(Type::RecThis(entry.1));
        let name = self.name(def);
        Some(if term { Type::TermRef(this, name) } else { Type::TypeRef(this, name) })
    }

    /// Decodes `THIS` node `id` of a refinement being decoded as the refinement's recursive `this`
    /// (dotty's `RecType.closeOver` of the refinement class's `this`).
    pub fn refinement_this(&mut self, id: NodeId) -> Option<Type> {
        let ast = self.ast;
        let class = ast.deref(*ast.kids(id).first()?);
        let refinement = match ast.tag(class) {
            REFINEDtpt => class,
            TYPEREFdirect | TYPEREFsymbol => ast.at(ast.node(class).a as u32)?,
            _ => return None,
        };
        if !self.refining.contains(&refinement) {
            return None;
        }
        let binder = self.binder(refinement);
        self.selves.iter_mut().filter(|e| e.1 == binder).for_each(|e| e.2 = true);
        Some(Type::RecThis(binder))
    }

    /// A `TYPEREFdirect`, `TERMREFdirect`, `TYPEREFsymbol` or `TERMREFsymbol` at `id`.
    pub fn symbol_ref(&mut self, id: NodeId) -> Type {
        let ast = self.ast;
        let n = ast.node(id);
        let Some(def) = ast.at(n.a as u32) else { return Type::Other(n.tag) };
        let renamed = ast.kids(id).first().is_some_and(|&p| self.is_jdk_renamed(p, def));
        let prefix = (matches!(n.tag, TYPEREFsymbol | TERMREFsymbol) && !renamed).then(|| self.prefix(id));
        if let Some((binder, i)) = self.capture(def) {
            return Type::Param(binder, i);
        }
        if let Some(t) = self.self_ref(def, matches!(n.tag, TERMREFdirect | TERMREFsymbol)) {
            return t;
        }
        match self.by_tree.get(&(self.file, def)) {
            Some(&s) => Type::Sym(prefix, s),
            None => Type::Local(Binder(self.file, n.a as u32), self.name(def)),
        }
    }

    /// A `TYPEREFpkg` or `TERMREFpkg` at `id`.
    pub fn package_ref(&mut self, id: NodeId) -> Type {
        let name = self.text(id);
        let name = name.strip_prefix(nme::ROOT_PKG).map_or(name, |n| n.trim_start_matches('.'));
        let key = if name == nme::EMPTY_PACKAGE { "" } else { name };
        let Some(&p) = self.packages.get(key) else {
            return Type::PackageName(self.types.intern_name(name));
        };
        let owner = key.rsplit_once('.').and_then(|(o, simple)| Some((*self.packages.get(o)?, simple)));
        match owner {
            Some((o, simple)) if !self.package_this => {
                let o = self.types.intern(Type::Package(o));
                let this = self.types.intern(Type::This(o));
                Type::TermRef(this, self.types.intern_name(simple))
            }
            _ => Type::Package(p),
        }
    }

    /// Whether `t`, a decoded package reference, refers to package `full`.
    pub fn is_package(&self, t: TypeId, full: &str) -> bool {
        match *self.types.get(t) {
            Type::Package(p) => self.packages.get(full) == Some(&p),
            Type::TermRef(this, name) => full.rsplit_once('.').is_some_and(|(owner, simple)| {
                self.types.name(name) == simple
                    && matches!(*self.types.get(this), Type::This(o) if self.is_package(o, owner))
            }),
            _ => false,
        }
    }

    /// Whether definition `def`, seen through the package path or `this` at `prefix`, is a JDK
    /// class Scala Native defines under another name, entered in its JDK package.
    fn is_jdk_renamed(&self, prefix: NodeId, def: NodeId) -> bool {
        let ast = self.ast;
        let mut p = ast.deref(prefix);
        if ast.tag(p) == THIS
            && let Some(&k) = ast.kids(p).first()
        {
            p = ast.deref(k);
        }
        matches!(ast.tag(p), TYPEREFpkg | TERMREFpkg)
            && crate::symbols::jdk_name(self.text(p), self.text(def)).is_some()
    }
}

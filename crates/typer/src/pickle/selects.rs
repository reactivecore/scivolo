// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Identifiers and selections.

use super::names::{referenced_name, sym_name};
use super::{Refusal, TreePickler};
use crate::defn::type_ref;
use crate::signatures::result_sig;
use crate::tpd::TNodeId;
use names::{name_kinds, nme};
use syntax::ast::TName;
use tasty::tags::*;
use tasty::write::Name;
use tasty::{Binder, SymbolId, Type, TypeId};

impl TreePickler<'_> {
    /// The name of tree name `name`: a default getter's, else `sym`'s name if it is the symbol's,
    /// as its definition has it if defined here or derived.
    pub fn tree_name(&self, name: TName, sym: Option<SymbolId>) -> Name {
        let text = self.names.text(name.name);
        match sym {
            Some(s) if text.contains(name_kinds::DEFAULT_GETTER) => self.ref_name(s),
            Some(s) if self.u.symbol(s).name == text && self.is_defined_here(s) => self.def_name(s),
            Some(s) if self.u.symbol(s).name == text => referenced_name(self.u, self.names, s),
            _ => Name::utf8(text),
        }
    }

    /// Returns the definition that parameter `i` of `binder` refers to outside the type of a method
    /// of a file.
    pub fn defined_param(&self, binder: Binder, i: u32) -> Option<SymbolId> {
        let defined = self.method_binders.get(&binder).and_then(|ps| ps.get(i as usize)).copied();
        defined.filter(|_| self.file.is_some() && !self.open.contains(&binder))
    }

    /// Identifier `id`: a reference to a self as its class's `this`, a path as its type, else its
    /// name and type.
    pub fn ident(
        &mut self,
        id: TNodeId,
        name: TName,
        tpe: TypeId,
        sym: Option<SymbolId>,
    ) -> Result<(), Refusal> {
        if let Some(class) = self.u.this_of(tpe) {
            return self.class_this(id, None, class);
        }
        if self.is_term_ref(tpe) && self.names.text(name.name) != nme::WILDCARD {
            return self.path_type(id, tpe);
        }
        if !name.is_type
            && let Type::Param(binder, i) = *self.u.ty(tpe)
            && self.defined_param(binder, i).is_some()
        {
            return self.ty(tpe, false);
        }
        self.byte(if name.is_type { IDENTtpt } else { IDENT });
        self.name(&self.tree_name(name, sym));
        if self.names.text(name.name) != nme::WILDCARD {
            return self.ty(tpe, false);
        }
        self.type_tree = Some(id);
        let pickled = self.ty(tpe, false);
        self.type_tree = None;
        pickled
    }

    /// Selection `id`, of a method through its owner unless the qualifier is a hole; of a Java
    /// annotation's constructor by its name only.
    pub fn select(
        &mut self,
        id: TNodeId,
        qual: TNodeId,
        name: TName,
        sym: Option<SymbolId>,
    ) -> Result<(), Refusal> {
        if let Some(&acc) = self.super_calls.get(&id) {
            return self.super_accessor_select(id, acc);
        }
        let java_annotation =
            |u: &mut tasty::Universe, s| u.symbol(s).owner.is_some_and(|c| is_java_annotation(u, c));
        let method = sym.filter(|&s| !name.is_type && result_sig(self.u, s).is_some());
        let method = method.filter(|&s| !(self.u.is_constructor(s) && java_annotation(self.u, s)));
        if let Some(s) = method
            && self.refined_method(qual, name).is_some()
        {
            let pre = self.tpd.tpe(qual);
            let info = self.u.member_info(pre, s);
            self.byte(SELECT);
            self.refined_signed_name(s, info)?;
            return self.qualifier(id, qual);
        }
        if sym.is_none()
            && !name.is_type
            && let Some(info) = self.refined_method(qual, name)
        {
            self.byte(SELECT);
            self.refined_signed_text(self.tree_name(name, None), info)?;
            return self.qualifier(id, qual);
        }
        let Some(s) = method.filter(|_| !self.holes.contains_key(&qual)) else {
            self.byte(if name.is_type { SELECTtpt } else { SELECT });
            match method {
                Some(s) => self.signed_name(s, true)?,
                None => self.name(&self.tree_name(name, sym)),
            }
            return match name.is_type {
                true => self.tree(qual),
                false => self.qualifier(id, qual),
            };
        };
        let owner = self.u.symbol(s).owner.ok_or("a method without owner")?;
        let owner = type_ref(self.u, owner);
        self.with_length(SELECTin, &mut |p| {
            p.signed_name(s, true)?;
            p.qualifier(id, qual)?;
            p.ty(owner, false)
        })
    }

    /// The method type a refinement of the widened, dealiased type of `qual` gives member `name`,
    /// which dotty selects from the qualifier (`isRefinedMethod`).
    fn refined_method(&mut self, qual: TNodeId, name: TName) -> Option<TypeId> {
        let text = self.names.text(name.name).to_owned();
        let tpe = self.tpd.get(qual).tpe?;
        let mut t = self.u.widen(tpe);
        t = self.u.dealias(t);
        while let Type::Refined(parent, n, info) = *self.u.ty(t) {
            if self.u.name(n) == text {
                return matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. }).then_some(info);
            }
            t = parent;
        }
        None
    }
}

/// Whether class `c` is a Java annotation class: one of a class file, or an annotation class of
/// the JDK jars, which stands for the JDK's class file.
fn is_java_annotation(u: &mut tasty::Universe, c: SymbolId) -> bool {
    if u.classfile_retention(c).is_some() {
        return true;
    }
    if !u.is_from_jdk_jars(c) {
        return false;
    }
    let package = u.package(ANNOTATION_PACKAGE);
    let decls = package.and_then(|p| u.decl(p, ANNOTATION_CLASS).ok()).unwrap_or_default();
    let base = decls.into_iter().find(|&d| u.is_class(d));
    base.is_some_and(|b| u.derives_from(c, b))
}

/// The package and the name of the class every Scala annotation class extends.
const ANNOTATION_PACKAGE: &str = "scala.annotation";
const ANNOTATION_CLASS: &str = "Annotation";

impl TreePickler<'_> {
    /// Qualifier `qual` of term selection `id`, a package selected the package object `id` is a
    /// member of (dotty's `PostTyper.transformSelect`).
    fn qualifier(&mut self, id: TNodeId, qual: TNodeId) -> Result<(), Refusal> {
        if let Some(m) = crate::package_object_selects::package_object(self.u, self.tpd, id) {
            self.byte(SELECT);
            self.name(&sym_name(self.u, m));
        }
        self.tree(qual)
    }
}

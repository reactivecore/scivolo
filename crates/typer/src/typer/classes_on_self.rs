// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The members of a class seen through its given self type (dotty's `classExistsOnSelf`).

use super::Typer;
use names::nme;
use syntax::ast::{NodeId, Span, Tree};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Tells whether script class `c` declares a self type, not only a name of `this`.
    pub fn declares_self_type(&self, c: SymbolId) -> bool {
        let Some(template) = self.script_template(c) else { return false };
        let Tree::Template { self_, .. } = *self.ast.tree(template) else { return false };
        let given = |s| match *self.ast.tree(s) {
            Tree::ValDef { tpt, .. } => self.ast.span(tpt).start() != self.ast.span(tpt).end(),
            _ => false,
        };
        self_.is_some_and(|s| given(s) && !self.is_module_self(c, s))
    }

    /// Tells whether script class `c` has an export clause in it, whose forwarders its declarations
    /// may lack.
    pub fn has_exports(&self, c: SymbolId) -> bool {
        let template = self.script_template(c);
        template
            .is_some_and(|t| self.ast.exists_subtree(t, &|ast, n| matches!(ast.tree(n), Tree::Export { .. })))
    }

    /// The template of script class `c`.
    fn script_template(&self, c: SymbolId) -> Option<NodeId> {
        let tree = self.syms.def_trees.get(&c).filter(|&t| self.syms.by_tree.get(t) == Some(&c));
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(*tree?) else { return None };
        Some(rhs)
    }

    /// Whether self definition `s` of class `cls` is the `_: O.type` desugaring gives an object's
    /// class.
    pub fn is_module_self(&self, cls: SymbolId, s: NodeId) -> bool {
        self.u.is_module_class(cls)
            && matches!(*self.ast.tree(s), Tree::ValDef { name, tpt, .. }
                if self.text(name.name) == nme::WILDCARD && matches!(self.ast.tree(tpt), Tree::SingletonTypeTree { .. }))
    }

    /// Checks the type members of class `cls` against its given self type, as dotty's
    /// `classExistsOnSelf`: completes its member classes in order if the self type has them as
    /// members, and reports each class, object or type alias of `cls` named as a class of the self
    /// type that `cls` does not own, as in `trait B { self: A => class C }` with `A` having a class
    /// `C`. Whether one was reported; dotty then leaves the class body untyped.
    pub fn check_classes_on_self(&mut self, cls: SymbolId) -> bool {
        let Some(self_type) = self.u.given_self_type(cls) else { return false };
        if self.u.class_symbol(self_type) == Some(cls) {
            return false;
        }
        let decls = self.u.decls(cls).unwrap_or_default();
        if self.has_members_of(self_type, cls) {
            for &d in &decls {
                if self.u.symbol(d).kind == Kind::Class {
                    self.complete(d);
                }
            }
        }
        let types: Vec<SymbolId> = decls.into_iter().filter(|&d| self.u.is_type_symbol(d)).collect();
        let mut parts = Vec::new();
        self.and_parts(self_type, &mut parts);
        let mut found = false;
        for d in types {
            let name = self.u.symbol(d).name.clone();
            let members: Vec<SymbolId> = parts.iter().flat_map(|&p| self.type_members(p, &name)).collect();
            let class_of =
                |o: &SymbolId| self.u.symbol(*o).kind == Kind::Class && self.u.symbol(*o).owner != Some(cls);
            let Some(other) = members.into_iter().rev().find(class_of) else { continue };
            self.report_class_on_self(cls, d, other);
            found = true;
        }
        found
    }

    /// Reports type member `decl` of class `cls` named as class `other` of its self type.
    fn report_class_on_self(&mut self, cls: SymbolId, decl: SymbolId, other: SymbolId) {
        let shown = self.syms.described(self.u, decl);
        let mut other_shown = self.syms.described(self.u, other);
        if let Some(owner) = self.u.symbol(other).owner {
            other_shown += &self.location(owner).unwrap_or_default();
        }
        let self_name = self.syms.selves.get(&cls).map(|&s| self.u.symbol(s).name.clone());
        let msg = super::errors::cannot_have_same_name_in_self(
            &shown,
            &other_shown,
            &self_name.unwrap_or_default(),
        );
        let span = self.syms.def_trees.get(&decl).map_or(Span::NONE, |&t| Span::at(self.ast.span(t).point()));
        self.error_at(span, msg);
    }

    /// Collects the parts of intersection `t`, dealiased, into `parts`, left to right.
    fn and_parts(&mut self, t: TypeId, parts: &mut Vec<TypeId>) {
        let widened = self.u.widen(t);
        let t = self.u.dealias(widened);
        match *self.u.ty(t) {
            Type::And(a, b) => {
                self.and_parts(a, parts);
                self.and_parts(b, parts);
            }
            _ => parts.push(t),
        }
    }

    /// Whether type `t` derives from class `cls`, or one part of it if an intersection.
    fn has_members_of(&mut self, t: TypeId, cls: SymbolId) -> bool {
        let t = self.u.widen(t);
        if let Some(s) = self.u.sym_of(t) {
            self.complete(s);
        }
        let dealiased = self.u.dealias_step(t);
        if dealiased != t {
            return self.has_members_of(dealiased, cls);
        }
        if let Type::And(a, b) = *self.u.ty(t) {
            return self.has_members_of(a, cls) || self.has_members_of(b, cls);
        }
        let Some(own) = self.u.class_symbol(t) else { return false };
        self.complete(own);
        self.u.derives_from(own, cls)
    }
}

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The parent types of a class when it is completed (dotty's `parentTypes`,
//! `adjustForBoxedUnit`).

use super::Typer;
use crate::ctx::{Ctx, Mode};
use names::nme;
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The type tree of a parent: the class of a constructor call, whose `new` it records as a
    /// parent's, or the parent itself.
    pub fn parent_tpt(&mut self, parent: NodeId) -> NodeId {
        match *self.ast.tree(parent) {
            Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } => self.parent_tpt(fun),
            Tree::Select { qualifier, name } if self.text(name.name) == nme::CONSTRUCTOR => {
                self.parent_tpt(qualifier)
            }
            Tree::New { tpt } => {
                self.news.unchecked.insert(parent);
                tpt
            }
            _ => parent,
        }
    }

    /// Whether constructor call `parent` has type arguments.
    fn has_type_args(&self, parent: NodeId) -> bool {
        match *self.ast.tree(parent) {
            Tree::TypeApply { .. } => true,
            Tree::Apply { fun, .. } => self.has_type_args(fun),
            _ => false,
        }
    }

    /// Reports implicit or given object `cls`, defined by `tree`, whose class parent `parent`
    /// has its type arguments or tracked parameters inferred (dotty's `missingType`).
    fn check_inferred_parent(&mut self, cls: SymbolId, tree: NodeId, parent: NodeId) {
        let implicit = |s: SymbolId, u: &tasty::Universe| {
            let flags = u.symbol(s).flags;
            flags.has(tasty::tags::IMPLICIT) || flags.has(tasty::tags::GIVEN)
        };
        if self.has_type_args(parent) || !self.u.is_module_class(cls) {
            return;
        }
        if self.u.source_module(cls).is_some_and(|m| implicit(m, self.u)) {
            let msg = "parent type of implicit definition needs to be given explicitly";
            self.error_at(self.ast.span(tree), msg);
        }
    }

    /// The parent types of class `cls`, defined by `tree`, from parent trees `parents`, typed in
    /// `ctx` and dealiased, with a class first.
    pub fn parent_types(&mut self, cls: SymbolId, tree: NodeId, parents: &[NodeId], ctx: Ctx) -> Vec<TypeId> {
        let mut types = Vec::new();
        for &p in parents {
            let tpt = self.parent_tpt(p);
            let typed = self.typed_type(tpt, ctx.with_mode(ctx.mode.with(Mode::PENDING_CLASSES)));
            self.typed_ahead(tpt, typed, ctx);
            let mut tpe = self.tpd.tpe(typed);
            let dealiased = self.u.dealias(tpe);
            let dependent = self
                .u
                .class_symbol(dealiased)
                .is_some_and(|c| self.u.symbol(c).flags.has(tasty::tags::TRACKED));
            if matches!(self.ast.tree(p), Tree::Apply { .. }) && (self.type_arity(tpe) > 0 || dependent) {
                self.check_inferred_parent(cls, tree, p);
                let call = self.typed(p, super::Pt::Any, ctx);
                self.typed_ahead(p, call, ctx);
                tpe = self.tpd.tpe(call);
                tpe = match self.fully_defined_as(tpe, true) {
                    Ok(t) => t,
                    Err(what) => {
                        self.unsupported(p, what);
                        tpe
                    }
                };
                tpe = self.separate_parent_refinements(cls, p, tpe, ctx);
            }
            let direct = self.u.dealias(tpe) == tpe;
            let collapsed = self.eta_collapsed(tpe);
            let collapsed = self.u.sym_of(collapsed).is_some_and(|s| self.u.is_class(s));
            let class_ctor =
                self.u.class_symbol(tpe).is_some_and(|c| direct || collapsed || self.u.is_trait(c));
            if !matches!(self.ast.tree(p), Tree::Apply { .. }) && class_ctor && self.type_arity(tpe) > 0 {
                let call = self.parent_new_call(typed, ctx);
                if !self.u.class_symbol(tpe).is_some_and(|c| self.u.is_trait(c)) {
                    let span = self.tpd.span(typed).to_synthetic();
                    self.type_args_at(call, span);
                }
                self.typed_ahead(p, call, ctx);
                let called = self.tpd.tpe(call);
                tpe = self.fully_defined_as(called, true).unwrap_or_else(|what| {
                    self.unsupported(p, what);
                    called
                });
            }
            let tpe = self.u.dealias(tpe);
            let tpe = self.separate_parent_refinements(cls, p, tpe, ctx);
            let tycon = self.u.applied(tpe).map_or(tpe, |(tycon, _)| tycon);
            let alias = self.u.sym_of(tycon).is_some_and(|s| !self.u.is_class(s));
            if alias && self.is_completing_type(tycon) {
                self.unsupported(p, "cyclic reference");
            }
            self.check_simple_kinded(tpe, tpt);
            let composed = self.u.is_singleton(tpe) || matches!(self.u.ty(tpe), Type::And(..) | Type::Or(..));
            if self.is_opaque_ref(tpe) {
                self.unsupported(p, "parent that is not a class type");
            } else if composed || alias && self.is_abstract_type(tycon) {
                let shown = self.u.show_user(tpe);
                self.error_at(self.ast.span(tpt), super::errors::not_class_type(&shown));
                continue;
            }
            if let Some(c) = self.u.class_symbol(tpe) {
                self.complete(c);
                if !self.check_parent((cls, tree), p, tpe, &types) {
                    continue;
                }
                let at = self.ast.span(p);
                self.check_adhoc_extension(cls, c, at.with_point(at.start()), ctx);
                if matches!(self.ast.tree(p), Tree::Apply { .. }) && self.u.is_trait(cls) {
                    let (cls, c) = (self.syms.described(self.u, cls), self.syms.described(self.u, c));
                    let text = format!("{cls} may not call constructor of {c}");
                    self.error_at(self.ast.span(p), text);
                }
                let ctors =
                    if self.u.is_trait(c) { self.u.decls_named(c, nme::CONSTRUCTOR) } else { Vec::new() };
                if ctors.into_iter().any(|k| !self.is_accessible(k, ctx)) {
                    self.unsupported(p, "inaccessible trait constructor");
                }
            }
            types.push(tpe);
        }
        let types = self.ensure_first_is_class(cls, types);
        self.add_using_traits(cls, types)
    }
}

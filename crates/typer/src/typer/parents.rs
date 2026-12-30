// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The parent types of a class when it is completed (dotty's `parentTypes`,
//! `adjustForBoxedUnit`).

use super::Typer;
use crate::ctx::{Ctx, Mode};
use names::nme;
use syntax::ast::{NodeId, Tree};
use syntax::diag::Level;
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

    /// Reports parent `tpt`, typed as an error since `reported` diagnostics, as no class type and,
    /// after `before` such parents, as extended twice: the errors `typeCheckErrors` lists after
    /// `Not found: type Missing` (dotty's `checkClassType` and `checkParents` of an error type).
    fn report_erroneous_parent(&mut self, tpt: NodeId, reported: usize, before: usize) {
        let mut errors = self.diags.items[reported..].iter().rev();
        let Some(error) = errors.find(|d| d.level == Level::Error) else { return };
        let shown = format!("<error {}>", error.message);
        let at = self.ast.span(tpt);
        self.error_at(at, super::errors::not_class_type(&shown));
        if before > 0 {
            self.error_at(at, "<none> is extended twice");
        }
    }

    /// The parent types of class `cls`, defined by `tree`, from parent trees `parents`, typed in
    /// `ctx` and dealiased, with a class first.
    pub fn parent_types(&mut self, cls: SymbolId, tree: NodeId, parents: &[NodeId], ctx: Ctx) -> Vec<TypeId> {
        let mut types = Vec::new();
        let mut erroneous = 0;
        for &p in parents {
            let tpt = self.parent_tpt(p);
            let reported = self.diags.items.len();
            let typed = self.typed_type(tpt, ctx.with_mode(ctx.mode.with(Mode::PENDING_CLASSES)));
            self.typed_ahead(tpt, typed, ctx);
            let mut tpe = self.tpd.tpe(typed);
            if *self.u.ty(tpe) == Type::Error {
                self.report_erroneous_parent(tpt, reported, erroneous);
                erroneous += 1;
            }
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
            let composed = matches!(self.u.ty(tpe), Type::And(..) | Type::Or(..) | Type::Refined(..));
            let composed = composed || self.u.is_singleton(tpe);
            if self.is_opaque_ref(tpe) {
                self.unsupported(p, "parent that is not a class type");
            } else if composed || alias && self.is_abstract_type(tycon) {
                let shown = self.u.show_user(tpe);
                let at = self.ast.parens_span(tpt).unwrap_or_else(|| self.ast.span(tpt));
                self.error_at(at, super::errors::not_class_type(&shown));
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

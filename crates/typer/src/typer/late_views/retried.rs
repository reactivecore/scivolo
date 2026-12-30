// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The selections whose qualifier is viewed where a call of them fails (dotty's
//! `tryInsertImplicitOnQualifier`).

use super::super::Typer;
use super::Call;
use super::trial::CallTrial;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use syntax::diag::Diagnostic;
use tasty::{SymbolId, Type, TypeId};

/// A selection `qual.name` at `span` of members `syms` as seen from `prefix`, called with arguments
/// in `ctx`.
pub struct Retried {
    pub qual: TNodeId,
    pub prefix: TypeId,
    pub syms: Vec<SymbolId>,
    pub name: String,
    pub span: Span,
    pub ctx: Ctx,
}

impl Typer<'_> {
    /// Finds the selection in `fun`, a selection of a term other than a constructor from an
    /// expression other than `super`, or one with inferred type arguments, as `x.m` or `x.m[Int]`
    /// for `x.m(1)`; `None` for a function that is applied already, as `x.m(using c)`, and for a
    /// selection typed with a view already.
    pub fn retried_select(&self, fun: TNodeId) -> Option<TNodeId> {
        let inferred = |a: &TNodeId| matches!(self.tpd.tree(*a), T::TypeTree { inferred: true });
        let select = match *self.tpd.tree(fun) {
            T::TypeApply { fun, args } if self.tpd.items(args).iter().all(inferred) => fun,
            _ => fun,
        };
        let T::Select { qualifier, name } = *self.tpd.tree(select) else { return None };
        let from_super = matches!(self.tpd.tree(qualifier), T::Super { .. });
        let viewed = !name.is_type && self.text(name.name) != nme::CONSTRUCTOR && !from_super;
        let retried = viewed && !self.late_views.viewed.contains(&select);
        (retried && self.tpd.get(qualifier).tpe.is_some()).then_some(select)
    }

    /// Gives the selection in `fun` that `retried_select` finds, for its qualifier to be viewed in
    /// `ctx`.
    pub fn retried_selection(&mut self, fun: TNodeId, ctx: Ctx) -> Option<Retried> {
        let select = self.retried_select(fun)?;
        let T::Select { qualifier: qual, name } = *self.tpd.tree(select) else { return None };
        let name = self.text(name.name).to_owned();
        let prefix = self.selected_qualifier_type(qual, false);
        let members = self.type_members_in(prefix, &name, ctx);
        let syms: Vec<SymbolId> = members.into_iter().filter(|&s| !self.u.is_type_symbol(s)).collect();
        let span = self.tpd.span(select);
        (!syms.is_empty()).then_some(Retried { qual, prefix, syms, name, span, ctx })
    }

    /// Gives the selection `f.apply` of value `f` if it has members `apply`.
    pub fn applied_value(&mut self, f: TNodeId, ctx: Ctx) -> Option<Retried> {
        let prefix = self.widen_if_unstable(self.tpd.tpe(f));
        let found = self.members_found(prefix, nme::APPLY, false)?;
        let span = self.tpd.span(f).to_synthetic();
        Some(Retried { qual: f, prefix, syms: found.syms, name: nme::APPLY.to_owned(), span, ctx })
    }

    /// Tells whether `f`, the function of a call, is a value, so called by its `apply`.
    pub fn is_applied_value(&mut self, f: TNodeId) -> bool {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        !matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. } | Type::Error)
    }

    /// Applies `f` to type variables if it is a polymorphic method without parameters, as `x.p`
    /// for `def p[A]: Foo`; else gives `f`.
    pub fn value_type_applied(&mut self, f: TNodeId) -> TNodeId {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        match self.u.poly(info).map(|p| p.result) {
            Some(result) if !matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. }) => {
                self.with_type_vars(f).unwrap_or(f)
            }
            _ => f,
        }
    }

    /// Makes the untyped selection of `retried`, to be typed with a view.
    pub fn retried_tree(&mut self, retried: &Retried) -> NodeId {
        let name = TName { name: self.name(&retried.name), is_type: false };
        let qualifier = self.spliced(retried.qual);
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, retried.span);
        select
    }

    /// Runs `typed`, which types selection `select` called with the arguments of `proto`, with
    /// `select`, that of `retried`, first after a type variable of its qualifier is instantiated
    /// (`instantiates_applied`), then typed with a view of its qualifier (`qualifier_view`);
    /// `None`, and what it did undone, if there is no view or `typed` fails; a refusal is kept.
    pub fn with_view(
        &mut self,
        select: NodeId,
        retried: Retried,
        proto: usize,
        typed: impl Fn(&mut Self) -> TNodeId,
    ) -> Option<TNodeId> {
        let kept = self.late_views.kept_args(proto);
        let (span, qual) = (retried.span, retried.qual);
        let tpe = self.tpd.get(qual).tpe;
        let trial = CallTrial::start(self, proto);
        if self.instantiates_applied(qual) {
            let tree = typed(self);
            if !trial.failed(self, tree) {
                return Some(tree);
            }
        }
        trial.undo(self, proto);
        self.tpd.get_mut(qual).tpe = tpe;

        let trial = CallTrial::start(self, proto);
        let tree = match self.qualifier_view(retried, proto) {
            Some(view) => {
                self.late_views.forced.insert(select, (qual, view));
                Some(self.refusing_only(typed))
            }
            None => trial.refused(self).then(|| self.error_tree(span)),
        };
        if let Some(tree) = tree
            && (!trial.failed(self, tree) || trial.refused(self))
        {
            return Some(tree);
        }

        trial.undo(self, proto);
        self.tpd.get_mut(qual).tpe = tpe;
        if kept && !self.late_views.kept_args(proto) {
            self.protos[proto].typed = None;
        }
        if !kept {
            self.late_views.kept.remove(&proto);
        }
        None
    }

    /// Records that `call` of `fun` failed also on its qualifier viewed, with the errors of its
    /// arguments typed without expected types for that (`qualifier_view`).
    pub fn note_failed(&mut self, call: Call, fun: TNodeId) {
        let from = self.failing_type(fun);
        let alone = std::mem::take(&mut self.late_views.alone);
        self.late_views.failed.insert((call.fun, from), alone);
    }

    /// Tells whether `note_failed` recorded `call` of a function of the type of `fun`.
    pub fn failed_before(&mut self, call: Call, fun: TNodeId) -> bool {
        if self.late_views.failed.is_empty() {
            return false;
        }
        let from = self.failing_type(fun);
        self.late_views.failed.contains_key(&(call.fun, from))
    }

    /// Gives the errors `note_failed` recorded with `call` of a function of the type of `fun`.
    pub fn failure(&mut self, call: Call, fun: TNodeId) -> Vec<Diagnostic> {
        let from = self.failing_type(fun);
        self.late_views.failed.get(&(call.fun, from)).cloned().unwrap_or_default()
    }

    /// The type of the qualifier of `fun`, of `fun` if it is no selection.
    fn failing_type(&mut self, fun: TNodeId) -> TypeId {
        let select = self.retried_select(fun).unwrap_or(fun);
        let from = match *self.tpd.tree(select) {
            T::Select { qualifier, .. } => qualifier,
            _ => fun,
        };
        let tpe = self.tpd.tpe(from);
        self.zonk(tpe)
    }
}

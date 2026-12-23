// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::overloads::unknown_param_function;
use super::{Pt, Typer, state::TyperMark};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{Diagnostic, ErrorMessageId, Level};

impl Typer<'_> {
    /// Marks the messages of the code of `typeChecks` as not listed when dotty may report an
    /// error of an argument of a failed call twice: a call `qual.m(args)` of a method `m` that is
    /// not overloaded (`pretyped` is false), not a constructor and without explicit type
    /// arguments, also written `m(args)` with an elided `this` or imported path, or `C(args)` with
    /// an inserted `apply`. Dotty types the arguments again when it tries a conversion of `qual`
    /// (`tryWithImplicitOnQualifier`, `SelectionProto.isMatchedBy`, `FunProto.typedArgs`) unless
    /// one has errors only inside it (`FunProto.hasInnerErrors`), and keeps the second report.
    pub fn note_retyped_arg_errors(&mut self, fun: NodeId, f: TNodeId, args: &[TNodeId], pretyped: bool) {
        if pretyped
            || self.checked_code.is_none()
            || matches!(self.ast.tree(fun), Tree::Apply { .. } | Tree::TypeApply { .. })
        {
            return;
        }
        let T::Select { name, .. } = *self.tpd.tree(self.tpd.meth_part(f)) else { return };
        if self.names.text(name.name) != nme::CONSTRUCTOR
            && args.iter().any(|&a| self.arg_error(a, true, true))
        {
            self.unlisted_messages();
        }
    }

    /// Types the arguments of `proto`, of a call whose function `f` is erroneous, without an
    /// expected type for their errors, as the second `sh(new Plain)` of
    /// `w.c(sh(new Plain))(sh(new Plain))` or `missing` of `nope(missing)`; dotty reports none
    /// where `f` selects a member of an erroneous qualifier, as `f(1).g(missing)`, or refers to
    /// a definition of an erroneous type, as `m(missing)` for `def m = undefined`, nor in a
    /// function value with a parameter without a type or a case lambda, also in braces; of a
    /// sequence argument `xs*` only `xs` (dotty's
    /// `typedApply` with an `ErrorType` function, `FunProto.typedArgs`). Not after a refusal,
    /// which may have left `f` erroneous without an error. An argument refused outside the code
    /// of `typeCheckErrors` leaves its messages and the arguments after it out, not refused.
    pub fn type_args_of_erroneous(&mut self, f: TNodeId, proto: usize) {
        let erroneous_qualifier = match *self.tpd.tree(f) {
            T::Select { qualifier, .. } => {
                self.tpd.get(qualifier).tpe.is_some() && self.selects_from_error(qualifier)
            }
            _ => false,
        };
        let own_error = *self.u.ty(self.tpd.tpe(f)) == tasty::Type::Error;
        if !own_error
            || erroneous_qualifier
            || self.unsupported.is_some()
            || self.protos[proto].typed.is_some()
        {
            return;
        }
        let (args, ctx) = (self.protos[proto].args.clone(), self.protos[proto].ctx);
        for a in args {
            let arg = match *self.ast.tree(a) {
                Tree::NamedArg { arg, .. } => arg,
                _ => a,
            };
            if unknown_param_function(self, arg).is_some() {
                continue;
            }
            let arg = match *self.ast.tree(arg) {
                Tree::Typed { expr, .. } if self.is_sequence_arg(arg) => expr,
                _ => arg,
            };
            let before = TyperMark::trial(self);
            self.typed(arg, Pt::Any, ctx);
            if self.unsupported.is_some() && self.checked_code.is_none() {
                before.abandon(self);
                return;
            }
            before.commit();
        }
    }

    /// Whether argument `a` of a call may have an error that dotty reports again, as
    /// `outer_error`, but for a missing implicit argument of `a`'s own call, as `sh(new Plain)` in
    /// `w.m(sh(new Plain))` or `w.m("s" + sh(new Plain))`, which is reported at `a`'s end and
    /// leaves `a` an error tree.
    fn arg_error(&mut self, a: TNodeId, formal: bool, searches: bool) -> bool {
        let span = self.tpd.span(a);
        if !matches!(self.tpd.tree(a), T::Ident { .. } | T::Select { .. }) || !self.is_error(a) {
            return self.outer_error(a, formal, searches);
        }
        let own = |d: &Diagnostic| is_search(d) && d.end == span.end();
        let inside = |d: &Diagnostic| d.start >= span.start() && d.end <= span.end();
        self.diags.items.iter().any(|d| inside(d) && !own(d) && counts(d, span, formal, searches))
    }

    /// Whether closure definition `def` has a parameter without a type, as `x => sh(x)`.
    fn infers_params(&self, def: TNodeId) -> bool {
        let T::DefDef { paramss, .. } = *self.tpd.tree(def) else { return false };
        let clauses = self.tpd.clause_items(paramss).to_vec();
        let params: Vec<TNodeId> = clauses.into_iter().flat_map(|c| self.tpd.items(c).to_vec()).collect();
        params.into_iter().any(|p| {
            let T::ValDef { tpt, .. } = *self.tpd.tree(p) else { return false };
            let span = self.tpd.span(tpt);
            span.start() == span.end()
        })
    }

    /// Whether `t` may have an error that dotty reports again when it types `t` without an
    /// expected type: one at `t` other than a mismatch with the parameter's type (`formal`), or
    /// one in a part whose type is `t`'s (an ascribed expression, a block's result, a branch, the
    /// function of a call, a closure's body, a tree with `t`'s span or end, as a widened
    /// ascription). An error in
    /// the qualifier of a selection, a condition, a statement or the arguments of an inner call is
    /// inside `t`; one in other trees, as a lifted named argument or an erroneous tree in place of
    /// a call, counts; a missing implicit argument counts only if `searches`, and not in the body
    /// of a closure with a parameter without a type.
    fn outer_error(&mut self, t: TNodeId, formal: bool, searches: bool) -> bool {
        let span = self.tpd.span(t);
        let at = |d: &Diagnostic| d.start == span.start() && d.end == span.end();
        if self.diags.items.iter().any(|d| counts(d, span, formal, searches) && at(d)) {
            return true;
        }
        let same_span =
            self.tpd.children(t).iter().copied().filter(|&c| self.tpd.span(c) == span).collect::<Vec<_>>();
        if same_span.into_iter().any(|c| self.outer_error(c, formal, searches)) {
            return true;
        }
        let erroneous =
            matches!(self.tpd.tree(t), T::Select { .. }) && self.tpd.get(t).tpe.is_some() && self.is_error(t);
        match *self.tpd.tree(t) {
            T::Typed { expr, .. } => self.outer_error(expr, false, searches),
            T::NamedArg { arg, .. } => self.outer_error(arg, formal, searches),
            T::Block { stats, expr } if matches!(self.tpd.tree(expr), T::Closure { .. }) => {
                let stats = self.tpd.items(stats).to_vec();
                stats.into_iter().any(|s| {
                    let searches = searches && !self.infers_params(s);
                    self.outer_error(s, formal, searches)
                })
            }
            T::Block { expr, .. } => self.outer_error(expr, formal, searches),
            T::DefDef { rhs: Some(rhs), .. } => self.outer_error(rhs, formal, searches),
            T::Closure { .. } => false,
            T::If { thenp, elsep, .. } => {
                self.outer_error(thenp, formal, searches) || self.outer_error(elsep, formal, searches)
            }
            T::Apply { fun, args } => {
                let ends = |a: &TNodeId| self.tpd.span(*a).end() == span.end();
                let wrapped = self.tpd.items(args).iter().copied().filter(ends).collect::<Vec<_>>();
                self.outer_error(fun, false, searches)
                    || wrapped.into_iter().any(|a| self.arg_error(a, false, searches))
            }
            T::TypeApply { fun, .. } => self.outer_error(fun, false, searches),
            T::Select { .. } if erroneous => {
                let inside = |d: &Diagnostic| d.start >= span.start() && d.end <= span.end();
                self.diags.items.iter().any(|d| counts(d, span, formal, searches) && inside(d))
            }
            T::Select { qualifier, .. } if self.tpd.span(qualifier).end() == span.end() => {
                self.outer_error(qualifier, false, searches)
            }
            T::Select { .. } | T::Literal { .. } | T::New { .. } | T::This { .. } => false,
            _ => {
                let inside = |d: &Diagnostic| d.start >= span.start() && d.end <= span.end();
                self.diags.items.iter().any(|d| counts(d, span, formal, searches) && inside(d))
            }
        }
    }
}

/// Whether diagnostic `d` is a missing implicit argument.
fn is_search(d: &Diagnostic) -> bool {
    d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::MissingImplicitArgument)
}

/// Whether diagnostic `d` is an error other than a mismatch at `span` with the parameter's type
/// (`formal`), and other than a missing implicit argument unless `searches`.
fn counts(d: &Diagnostic, span: Span, formal: bool, searches: bool) -> bool {
    let mismatch = d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::TypeMismatch);
    let at = d.start == span.start() && d.end == span.end();
    d.level == Level::Error && !(formal && mismatch && at) && (searches || !is_search(d))
}

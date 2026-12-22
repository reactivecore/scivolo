// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::Typer;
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
        if self.names.text(name.name) != nme::CONSTRUCTOR && args.iter().any(|&a| self.arg_error(a, true)) {
            self.unlisted_messages();
        }
    }

    /// Marks the messages of the code of `typeChecks` as not listed where the arguments of `proto`
    /// are left untyped after a missing implicit argument in `f`, the erroneous function of their
    /// call, as `w.c(sh(new Plain))(sh(new Plain))`, which dotty's `typedApply` types.
    pub fn note_untyped_args(&mut self, f: TNodeId, proto: usize) {
        let span = self.tpd.span(f);
        let missing = |d: &Diagnostic| {
            d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::MissingImplicitArgument)
                && d.start >= span.start()
                && d.end <= span.end()
        };
        let args = self.protos[proto].args.clone();
        let literal =
            |t: &Self, a: NodeId| matches!(t.ast.tree(a), Tree::Literal { .. } | Tree::Number { .. });
        if self.checked_code.is_some()
            && !args.iter().all(|&a| literal(self, a))
            && self.diags.items.iter().any(missing)
        {
            self.unlisted_messages();
        }
    }

    /// Whether argument `a` of a call may have an error that dotty reports again, as
    /// `outer_error`, but for a missing implicit argument of `a`'s own call, as `sh(new Plain)` in
    /// `w.m(sh(new Plain))` or `w.m("s" + sh(new Plain))`, which is reported at `a`'s end and
    /// leaves `a` an error tree.
    fn arg_error(&mut self, a: TNodeId, formal: bool) -> bool {
        let span = self.tpd.span(a);
        if !matches!(self.tpd.tree(a), T::Ident { .. }) || !self.is_error(a) {
            return self.outer_error(a, formal);
        }
        let own = |d: &Diagnostic| {
            d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::MissingImplicitArgument)
                && d.end == span.end()
        };
        let inside = |d: &Diagnostic| d.start >= span.start() && d.end <= span.end();
        self.diags.items.iter().any(|d| inside(d) && !own(d) && counts(d, span, formal))
    }

    /// Whether `t` may have an error that dotty reports again when it types `t` without an
    /// expected type: one at `t` other than a mismatch with the parameter's type (`formal`), or
    /// one in a part whose type is `t`'s (an ascribed expression, a block's result, a branch, the
    /// function of a call, a closure's body, a tree with `t`'s span or end, as a widened
    /// ascription). An error in
    /// the qualifier of a selection, a condition, a statement or the arguments of an inner call is
    /// inside `t`; one in other trees, as a lifted named argument or an erroneous tree in place of
    /// a call, counts.
    fn outer_error(&mut self, t: TNodeId, formal: bool) -> bool {
        let span = self.tpd.span(t);
        if self
            .diags
            .items
            .iter()
            .any(|d| counts(d, span, formal) && d.start == span.start() && d.end == span.end())
        {
            return true;
        }
        let same_span =
            self.tpd.children(t).iter().copied().filter(|&c| self.tpd.span(c) == span).collect::<Vec<_>>();
        if same_span.into_iter().any(|c| self.outer_error(c, formal)) {
            return true;
        }
        match *self.tpd.tree(t) {
            T::Typed { expr, .. } => self.outer_error(expr, false),
            T::NamedArg { arg, .. } => self.outer_error(arg, formal),
            T::Block { stats, expr } if matches!(self.tpd.tree(expr), T::Closure { .. }) => {
                let stats = self.tpd.items(stats).to_vec();
                stats.into_iter().any(|s| self.outer_error(s, formal))
            }
            T::Block { expr, .. } => self.outer_error(expr, formal),
            T::DefDef { rhs: Some(rhs), .. } => self.outer_error(rhs, formal),
            T::Closure { .. } => false,
            T::If { thenp, elsep, .. } => self.outer_error(thenp, formal) || self.outer_error(elsep, formal),
            T::Apply { fun, args } => {
                let ends = |a: &TNodeId| self.tpd.span(*a).end() == span.end();
                let wrapped = self.tpd.items(args).iter().copied().filter(ends).collect::<Vec<_>>();
                self.outer_error(fun, false) || wrapped.into_iter().any(|a| self.arg_error(a, false))
            }
            T::TypeApply { fun, .. } => self.outer_error(fun, false),
            T::Select { qualifier, .. } if self.tpd.span(qualifier).end() == span.end() => {
                self.outer_error(qualifier, false)
            }
            T::Select { .. } | T::Literal { .. } | T::New { .. } | T::This { .. } => false,
            _ => self
                .diags
                .items
                .iter()
                .any(|d| counts(d, span, formal) && d.start >= span.start() && d.end <= span.end()),
        }
    }
}

/// Whether diagnostic `d` is an error other than a mismatch at `span` with the parameter's type
/// (`formal`).
fn counts(d: &Diagnostic, span: Span, formal: bool) -> bool {
    let mismatch = d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::TypeMismatch);
    let at = d.start == span.start() && d.end == span.end();
    d.level == Level::Error && !(formal && mismatch && at)
}

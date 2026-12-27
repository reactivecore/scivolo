// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The errors of the arguments of a failed call that dotty reports twice.

use super::Typer;
use super::retyped_mismatches::{ArgErrors, has_span};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{Diagnostic, ErrorMessageId, Level};
use tasty::{SymbolId, TypeId};

/// The arguments of a call, typed.
pub struct TypedArgs<'a> {
    /// The arguments in the order of the parameters, those of a repeated parameter last.
    pub args: &'a [TNodeId],
    /// The definitions of arguments lifted out of the call.
    pub lifted: &'a [TNodeId],
    /// The types of the parameters, for a repeated one that of its elements.
    pub formals: &'a [TypeId],
}

impl Typer<'_> {
    /// Repeats the errors in the arguments `typed` of a failed call `f(typed)`, written with
    /// function `fun`, in the code of `typeChecks` where dotty reports them twice: a call
    /// `qual.m(args)` of a method `m` that is not overloaded (`pretyped` is false), not a
    /// constructor and without explicit type arguments, also written `m(args)` with an elided
    /// `this` or imported path, or `C(args)` with an inserted `apply`. Dotty types the arguments
    /// again when it tries a conversion of `qual` (`tryWithImplicitOnQualifier`,
    /// `SelectionProto.isMatchedBy`, `FunProto.typedArgs`) unless one has errors only inside it
    /// (`FunProto.hasInnerErrors`): `w.m(w.n("s"))` has two errors, `w.l(xs :+ "s")` for
    /// `l(xs: List[Int])` one. Where it is not known, or an error is one of the inferred type of a
    /// definition, as `lazy val y = w.n("s")`, the messages are not listed.
    pub fn repeat_retyped_arg_errors(&mut self, fun: NodeId, f: TNodeId, typed: &TypedArgs, pretyped: bool) {
        if pretyped
            || self.checked_code.is_none()
            || !self.diags.has_errors()
            || matches!(self.ast.tree(fun), Tree::Apply { .. } | Tree::TypeApply { .. })
        {
            return;
        }
        let callee = self.tpd.meth_part(f);
        let T::Select { name, .. } = *self.tpd.tree(callee) else { return };
        if self.names.text(name.name) == nme::CONSTRUCTOR {
            return;
        }
        let all = [typed.args, typed.lifted].concat();
        if all.iter().any(|&a| self.has_completion_error(a) || self.arg_error(a, true, true)) {
            return self.unlisted_messages();
        }

        let Some(method) = self.tpd.sym(callee) else { return };
        let found = self.errors_by_arg(typed, method);
        let has = |e| found.contains(&e);
        if has(ArgErrors::Inner) {
            return;
        }
        match has(ArgErrors::Repeated) {
            _ if has(ArgErrors::Unknown) => self.unlisted_messages(),
            true if has(ArgErrors::Other) => self.unlisted_messages(),
            true => self.repeat_errors_in(&all),
            false => {}
        }
    }

    /// Determines what the errors of each of the arguments `typed` of a call of `method` say
    /// about a second typing; of a lifted one or a packed sequence with errors, it is not known.
    fn errors_by_arg(&mut self, typed: &TypedArgs, method: SymbolId) -> Vec<ArgErrors> {
        let mut found = Vec::new();
        for (i, &arg) in typed.args.iter().enumerate() {
            let Some(&formal) = typed.formals.get(i).or(typed.formals.last()) else { continue };
            let errors = self.arg_errors(arg, method, formal);
            let packed = matches!(*self.tpd.tree(arg), T::Typed { expr, .. }
                if matches!(self.tpd.tree(expr), T::SeqLiteral { .. }));
            found.push(if packed { errors.in_unknown_place() } else { errors });
        }
        if let Some(&formal) = typed.formals.first() {
            for &def in typed.lifted {
                found.push(self.arg_errors(def, method, formal).in_unknown_place());
            }
        }
        found
    }

    /// Reports the errors in `args` a second time, as dotty's second typing of them, which has no
    /// expected types, does: before the others, and not the mismatches of the arguments' own values.
    fn repeat_errors_in(&mut self, args: &[TNodeId]) {
        let mut own = Vec::new();
        args.iter().for_each(|&a| self.result_spans(a, &mut own));
        let spans: Vec<Span> = args.iter().map(|&a| self.tpd.span(a)).collect();
        let inside = |d: &Diagnostic| {
            d.level == Level::Error && spans.iter().any(|s| d.start >= s.start() && d.end <= s.end())
        };
        let Some(first) = self.diags.items.iter().position(inside) else { return };
        let of_value = |d: &Diagnostic| {
            let mismatch = d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::TypeMismatch);
            mismatch && has_span(&own, Span::synthetic(d.start, d.end))
        };
        let errors = self.diags.items[first..].iter().filter(|d| inside(d) && !of_value(d));
        let errors: Vec<Diagnostic> = errors.cloned().collect();
        self.diags.items.splice(first..first, errors);
    }
}

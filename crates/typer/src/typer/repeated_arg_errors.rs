// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The errors of the arguments of a failed call that dotty reports twice.

use super::Typer;
use super::overloads::unknown_param_function;
use super::param_origins::CallParam;
use super::retyped_arg_errors::is_search;
use super::retyped_mismatches::{ArgErrors, has_span};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{Diagnostic, ErrorMessageId, Level};
use tasty::{NameId, SymbolId, TypeId};

/// The arguments of a call, typed.
pub struct TypedArgs<'a> {
    /// The arguments in the order of the parameters, those of a repeated parameter last.
    pub args: &'a [TNodeId],
    /// The definitions of arguments lifted out of the call.
    pub lifted: &'a [TNodeId],
    /// The types of the parameters, for a repeated one that of its elements.
    pub formals: &'a [TypeId],
    /// The parameters with their declared types.
    pub params: &'a [(NameId, TypeId)],
    /// The places of function values with a parameter without a type, as `x => x + 1`.
    pub functions: &'a [Span],
}

impl TypedArgs<'_> {
    /// Returns the parameter of `method` that argument `i` is passed to.
    fn param(&self, method: SymbolId, i: usize) -> Option<CallParam> {
        let &formal = self.formals.get(i).or(self.formals.last())?;
        let &(name, _) = self.params.get(i).or(self.params.last())?;
        Some(CallParam { method, name, formal })
    }

    /// Tells whether argument `arg` is a function value with a parameter without a type, whose
    /// body dotty does not type again.
    fn is_open_function(&self, t: &Typer, arg: TNodeId) -> bool {
        let at = t.tpd.span(arg);
        self.functions.iter().any(|f| f.start() <= at.start() && at.end() <= f.end())
    }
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
    /// `l(xs: List[Int])` one. The body of a function value with a parameter without a type
    /// is typed once.
    ///
    /// The errors are not listed where their number is not known: for a function value with an
    /// erroneous body as `x => x.foo`, unless `functions_searching_once` has it; for errors in one
    /// and in an argument that is typed twice; and for an error of the inferred type of a
    /// definition, as `lazy val y = w.n("s")`.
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
        let once = self.functions_searching_once(typed, &all);
        let mut others = all.iter().filter(|a| !once.contains(a));
        if others.any(|&a| self.has_completion_error(a) || self.arg_error(a, true, true)) {
            return self.unlisted_messages();
        }

        let Some(method) = self.tpd.sym(callee) else { return };
        let found = self.errors_by_arg(typed, &once, method);
        let has = |e| found.contains(&e);
        if has(ArgErrors::Inner) {
            return;
        }
        match has(ArgErrors::Repeated) {
            _ if has(ArgErrors::Unknown) => self.unlisted_messages(),
            true if has(ArgErrors::Other) => self.unlisted_messages(),
            true if typed.functions.iter().any(|&at| self.has_error_in(at)) => self.unlisted_messages(),
            true => self.repeat_errors_in(&all),
            false => {}
        }
    }

    /// Tells whether `arg` is a function value that returns a definition of its body whose inferred
    /// type is erroneous, as `x => { val r = sh(x); r }`.
    fn returns_erroneous_definition(&mut self, arg: TNodeId) -> bool {
        let T::Block { stats, expr } = *self.tpd.tree(arg) else { return false };
        if !matches!(self.tpd.tree(expr), T::Closure { .. }) {
            return false;
        }
        let Some(&def) = self.tpd.items(stats).last() else { return false };
        let T::DefDef { rhs: Some(mut body), .. } = *self.tpd.tree(def) else { return false };
        while let T::Block { expr, .. } | T::Typed { expr, .. } = *self.tpd.tree(body) {
            body = expr;
        }
        let defined = matches!(self.tpd.tree(body), T::Ident { .. }) && self.tpd.sym(body).is_some();
        defined && self.is_error(body)
    }

    /// Collects those of the arguments `all` of the call `typed` that are function values with a
    /// parameter without a type and whose only errors are missing implicit arguments, as
    /// `x => service[A].of(x)`: dotty reports these once. There are none where another argument has
    /// errors.
    fn functions_searching_once(&mut self, typed: &TypedArgs, all: &[TNodeId]) -> Vec<TNodeId> {
        let (open, closed): (Vec<_>, Vec<_>) = all.iter().partition(|&&a| typed.is_open_function(self, a));
        if closed.iter().any(|&a: &TNodeId| self.has_error_in(self.tpd.span(a))) {
            return Vec::new();
        }
        let searches =
            |t: &mut Self, a| !t.has_other_error_in(t.tpd.span(a)) && !t.returns_erroneous_definition(a);
        open.into_iter().filter(|&a| searches(self, a)).collect()
    }

    /// Tells whether an error other than a missing implicit argument was reported inside `at`.
    fn has_other_error_in(&self, at: Span) -> bool {
        let inside = |d: &Diagnostic| d.start >= at.start() && d.end <= at.end();
        self.diags.items.iter().any(|d| d.level == Level::Error && !is_search(d) && inside(d))
    }

    /// Tells whether an error was reported inside `at`.
    fn has_error_in(&self, at: Span) -> bool {
        let inside = |d: &Diagnostic| d.start >= at.start() && d.end <= at.end();
        self.diags.items.iter().any(|d| d.level == Level::Error && inside(d))
    }

    /// Collects the places of those of `args` that are function values with a parameter without a
    /// type, in the code of `typeChecks`.
    pub fn open_functions(&self, args: &[NodeId]) -> Vec<Span> {
        let checked = self.checked_code.is_some();
        let open = args.iter().filter(|&&a| checked && unknown_param_function(self, a).is_some());
        open.map(|&a| self.ast.span(a)).collect()
    }

    /// Determines what the errors of each of the arguments `typed` of a call of `method` say
    /// about a second typing; of a lifted one or a packed sequence with errors, it is not known.
    /// The errors of the function values `once` are their own.
    fn errors_by_arg(&mut self, typed: &TypedArgs, once: &[TNodeId], method: SymbolId) -> Vec<ArgErrors> {
        let mut found = Vec::new();
        for (i, &arg) in typed.args.iter().enumerate() {
            let Some(param) = typed.param(method, i) else { continue };
            let errors = match self.arg_errors(arg, param) {
                ArgErrors::Inner => ArgErrors::Inner,
                ArgErrors::Repeated if typed.is_open_function(self, arg) => ArgErrors::Own,
                _ if once.contains(&arg) => ArgErrors::Own,
                errors => errors,
            };
            let packed = matches!(*self.tpd.tree(arg), T::Typed { expr, .. }
                if matches!(self.tpd.tree(expr), T::SeqLiteral { .. }));
            found.push(if packed { errors.in_unknown_place() } else { errors });
        }
        if let Some(param) = typed.param(method, 0) {
            for &def in typed.lifted {
                found.push(self.arg_errors(def, param).in_unknown_place());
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

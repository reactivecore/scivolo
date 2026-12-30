// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The errors of the arguments of a failed call that dotty reports twice.

use super::Typer;
use super::overloads::unknown_param_function;
use super::param_origins::CallParam;
use super::retyped_mismatches::ArgErrors;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Ast, NodeId, Span, TName, Tree};
use syntax::diag::{Diagnostic, Level};
use tasty::{ANY, NameId, SymbolId, TypeId};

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
}

/// Whether dotty lists the errors it finds typing the arguments of a failed call without expected
/// types, for a conversion of the qualifier, beside those of the call.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AloneErrors {
    /// It lists them, before those of the call.
    Listed,
    /// It does not type the arguments again.
    None,
    /// Not known.
    Unknown,
}

impl TypedArgs<'_> {
    /// Returns the parameter of `method` that argument `i` is passed to.
    fn param(&self, method: SymbolId, i: usize) -> Option<CallParam> {
        let &formal = self.formals.get(i).or(self.formals.last())?;
        let &(name, _) = self.params.get(i).or(self.params.last())?;
        Some(CallParam { method, name, formal })
    }
}

impl Typer<'_> {
    /// Determines from the arguments `typed` of a failed call of method `callee` in the code of
    /// `typeChecks` whether dotty types them again without expected types, unless one has errors
    /// only inside it (`FunProto.hasInnerErrors`): it does for `w.m(w.n("s"))`, where both methods
    /// take an `Int`, not for `w.l(xs :+ "s")` with `l(xs: List[Int])`. That is not known for an
    /// error of the inferred type of a definition, as `lazy val y = w.n("s")`, and for errors in
    /// an argument lifted out of the call.
    pub fn alone_errors(&mut self, callee: TNodeId, typed: &TypedArgs) -> AloneErrors {
        let all = [typed.args, typed.lifted].concat();
        if all.iter().any(|&a| self.has_completion_error(a)) {
            return AloneErrors::Unknown;
        }
        let Some(method) = self.tpd.sym(self.tpd.meth_part(callee)) else { return AloneErrors::Unknown };
        let found = self.errors_by_arg(typed, method);
        if found.contains(&ArgErrors::Inner) {
            AloneErrors::None
        } else if found.contains(&ArgErrors::Unknown) {
            AloneErrors::Unknown
        } else {
            AloneErrors::Listed
        }
    }

    /// Tells whether a function value or case lambda among `args`, the positional
    /// arguments of a call of `callee`, typed as `typed`, has an error inside its body, as
    /// `x => x.length + 1` for an `Int => Int`, so that dotty converts no qualifier for the call
    /// (`FunProto.hasErrorArg`); not as `x => x.length`, whose whole body is erroneous.
    pub fn function_errs_inside(&mut self, args: &[NodeId], callee: TNodeId, typed: &TypedArgs) -> bool {
        let Some(method) = self.tpd.sym(self.tpd.meth_part(callee)) else { return false };
        args.iter().zip(typed.args).enumerate().any(|(i, (&a, &arg))| {
            let function = matches!(self.ast.tree(a), Tree::Function { .. });
            (function || unknown_param_function(self, a).is_some())
                && typed.param(method, i).is_some_and(|p| self.arg_errors(arg, p) == ArgErrors::Inner)
        })
    }

    /// Tells whether the errors of the functions with a parameter without a type among `args`,
    /// typed against `formals`, are those reported: each is typed against a type variable or
    /// `Any`, and its body mentions its parameters only, as `a.g(x => x + 1)` for `def g[T](x: T)`.
    /// Dotty also reports the errors of the body, and that a function is no `Int`.
    pub fn reports_all_of_functions(&mut self, args: &[NodeId], formals: &[TypeId]) -> bool {
        args.iter().enumerate().all(|(i, &a)| {
            let Some(f) = unknown_param_function(self, a) else { return true };
            let Tree::Function { args: params, body, .. } = *self.ast.tree(f) else { return false };
            let Some(&formal) = formals.get(i).or(formals.last()) else { return false };
            let formal = self.zonk(formal);
            let named = |p: &NodeId| match *self.ast.tree(*p) {
                Tree::ValDef { name, .. } => Some(name),
                _ => None,
            };
            let names: Vec<TName> = self.ast.items(params).iter().filter_map(named).collect();
            let open = formal == ANY || self.u.var(formal).is_some();
            open && !matches!(self.ast.tree(a), Tree::NamedArg { .. })
                && mentions_only(self.ast, body, &names)
        })
    }

    /// Determines what the errors of each of the arguments `typed` of a call of `method` say
    /// about a second typing; of a lifted one or a packed sequence with errors, it is not known.
    fn errors_by_arg(&mut self, typed: &TypedArgs, method: SymbolId) -> Vec<ArgErrors> {
        let mut found = Vec::new();
        for (i, &arg) in typed.args.iter().enumerate() {
            let Some(param) = typed.param(method, i) else { continue };
            let errors = self.arg_errors(arg, param);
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

    /// Forgets those of `typed`, the arguments `args` of a call as overload resolution typed them,
    /// that have errors in the code of `typeChecks`, so that the call types them again with their
    /// errors, as the block in `w.o({ val y: Int = 1.foo; y })` for overloaded `o` (dotty's
    /// `FunProto.cacheTypedArg`, which caches no erroneous argument).
    pub fn without_erroneous(
        &mut self,
        args: &[NodeId],
        typed: Vec<Option<TNodeId>>,
    ) -> Vec<Option<TNodeId>> {
        if self.checked_code.is_none() || !self.diags.has_errors() || typed.len() != args.len() {
            return typed;
        }
        let mut kept = Vec::new();
        for (&a, typed) in args.iter().zip(typed) {
            let erroneous = typed.is_some()
                && unknown_param_function(self, a).is_none()
                && self.has_error_in(self.value_span(a));
            if erroneous {
                self.forget_definitions_since(&[a], 0);
            }
            kept.push(typed.filter(|_| !erroneous));
        }
        kept
    }

    /// Refuses the list of errors of the code of `typeChecks` if `f`, the function of a call, is
    /// selected from a call with an error inside that leaves a type argument `Nothing`, as the
    /// second `map` of `List("a").map(_.foo).map(_.bar)`: dotty takes the elements for `Any`.
    pub fn check_selected_from_error(&mut self, f: TNodeId) {
        if self.checked_code.is_none() || !self.diags.has_errors() {
            return;
        }
        let T::Select { qualifier, .. } = *self.tpd.tree(self.tpd.meth_part(f)) else { return };
        let Some(tpe) = self.tpd.get(qualifier).tpe.filter(|_| self.has_error_in(self.tpd.span(qualifier)))
        else {
            return;
        };
        let tpe = self.zonk(tpe);
        if self.u.any_part_mut(tpe, &mut |u, part| u.is_nothing(part)) {
            self.unlisted_messages();
        }
    }

    /// Determines the place of argument `a`, of the value of a named one.
    fn value_span(&self, a: NodeId) -> Span {
        match *self.ast.tree(a) {
            Tree::NamedArg { arg, .. } => self.ast.span(arg),
            _ => self.ast.span(a),
        }
    }

    /// Tells whether an error was reported inside `at`.
    pub fn has_error_in(&self, at: Span) -> bool {
        let inside = |d: &Diagnostic| d.start >= at.start() && d.end <= at.end();
        self.diags.items.iter().any(|d| d.level == Level::Error && inside(d))
    }
}

/// Tells whether `body` consists of literals, `names`, and selections and calls of these.
fn mentions_only(ast: &Ast, body: NodeId, names: &[TName]) -> bool {
    match *ast.tree(body) {
        Tree::Literal { .. } | Tree::Number { .. } => true,
        Tree::Ident { name } => names.contains(&name),
        Tree::Select { qualifier, .. } => mentions_only(ast, qualifier, names),
        Tree::Apply { fun, args } => {
            mentions_only(ast, fun, names) && ast.items(args).iter().all(|&a| mentions_only(ast, a, names))
        }
        _ => false,
    }
}

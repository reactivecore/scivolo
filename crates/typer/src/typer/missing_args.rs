// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ErrorReporting.scala
//! Method references without their arguments (dotty's `missingArgs`), and calls that lack one
//! (its `missingArg`).

use super::errors::message;
use super::reordered_args::Aligned;
use super::report::MISSING_ARGUMENT;
use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Tree};
use syntax::diag::ErrorMessageId::MissingArgument;
use tasty::{NameId, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports method reference `tree`, no function value, as `MissingEmptyArgumentList`, as `f`
    /// of `def f() = 1`, or `MissingArgumentList`, as `g` of `def g(xs: Int*) = 1`; its error
    /// tree. Refuses a member of an intersection, of which another may take no arguments.
    pub fn missing_args(&mut self, tree: TNodeId) -> TNodeId {
        let span = self.tpd.span(tree);
        let core = self.tpd.meth_part(tree);
        if let T::Select { qualifier, .. } = *self.tpd.tree(core)
            && self.is_intersection(qualifier)
        {
            return self.unsupported_tree(span, Refusal::gap("method value of an intersection member"));
        }
        let sym = self.tpd.sym(core);
        let tpe = self.tpd.tpe(tree);
        let info = match sym {
            Some(s) => self.u.info(s),
            None => self.method_info(tpe).unwrap_or(tpe),
        };
        let shown = match sym {
            Some(s) if self.is_proxy_apply(tree) => {
                let class =
                    self.u.symbol(s).owner.map_or_else(String::new, |c| self.u.symbol(c).name.clone());
                format!("method {} in object {class}", nme::APPLY)
            }
            Some(s) => {
                let (name, owner) = (self.u.symbol(s).name.clone(), self.u.symbol(s).owner);
                let location = owner.and_then(|o| self.location(o)).unwrap_or_default();
                format!("method {name}{location}")
            }
            None => "the method".to_owned(),
        };
        let msg = match self.takes_one_empty_list(info) {
            true => super::errors::missing_empty_argument_list(&shown),
            false => super::errors::missing_argument_list(&shown),
        };
        self.error_at(span, msg);
        self.error_tree(span)
    }

    /// Reports that call `id` of method `f` lacks an argument for one of `params`: in the code of
    /// `typeChecks` as `MissingArgument` with dotty's text, as `f(1)` of `def f(a: Int, b: Int)`;
    /// elsewhere, or where dotty may show the method otherwise, as the refusal `MISSING_ARGUMENT`.
    pub fn missing_argument(&mut self, id: NodeId, f: TNodeId, params: &[(NameId, TypeId)]) -> TNodeId {
        match self.missing_argument_text(id, f, params) {
            Some(text) => self.error(id, message(MissingArgument, "Type", false, text)),
            None => self.unsupported(id, MISSING_ARGUMENT),
        }
    }

    /// Words `missing_argument` for the first parameter of `params` that positional arguments of
    /// call `id` do not reach; `None` outside the code of `typeChecks`, for named arguments, and
    /// where dotty may word it otherwise.
    fn missing_argument_text(
        &mut self,
        id: NodeId,
        f: TNodeId,
        params: &[(NameId, TypeId)],
    ) -> Option<String> {
        let Tree::Apply { args, .. } = *self.ast.tree(id) else { return None };
        let args = self.ast.items(args).to_vec();
        if !self.in_checked_code(id) || args.iter().any(|&a| self.arg_name(a).is_some()) {
            return None;
        }
        let meth = self.tpd.sym(self.tpd.meth_part(f))?;
        let missing = (args.len()..params.len()).find(|&i| !self.may_default(f, meth, i))?;
        self.missing_param_text(f, meth, params[missing].0)
    }

    /// Reports in the code of `typeChecks` that call `id` of method `f` lacks an argument for the
    /// first of `params` that it has none for in `aligned`, if one of the arguments `typed` before
    /// it is erroneous, as `f("s")` of `def f(a: Int, b: Int = 1)`: dotty then takes no default
    /// argument and no argument after it (`tryDefault`). Where an
    /// argument after it is erroneous too, the errors are not listed.
    pub fn missing_after_error(
        &mut self,
        id: NodeId,
        f: TNodeId,
        params: &[(NameId, TypeId)],
        (aligned, typed): (&Aligned, &[TNodeId]),
    ) {
        let Some(missing) = aligned.iter().position(Option::is_none).filter(|&i| i < typed.len()) else {
            return;
        };
        if !self.in_checked_code(id) || !typed[..missing].iter().any(|&a| self.is_error(a)) {
            return;
        }
        if typed[missing..].iter().any(|&a| self.is_error(a)) {
            return self.unlisted_messages();
        }
        let meth = self.tpd.sym(self.tpd.meth_part(f));
        let text = meth.and_then(|m| self.missing_param_text(f, m, params[missing].0));
        let plain = || format!("missing argument for parameter {}", self.u.name(params[missing].0));
        let text = text.unwrap_or_else(plain);
        self.error(id, message(MissingArgument, "Type", false, text));
    }

    /// Words that a call of method `meth`, applied as `f`, lacks an argument for its parameter
    /// `param`; `None` where dotty may word it otherwise.
    fn missing_param_text(&mut self, f: TNodeId, meth: SymbolId, param: NameId) -> Option<String> {
        let param = self.u.name(param).to_owned();
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let info = self.zonk(info);
        let info = super::overloads::method_text(self, info)?;
        let located = self.shown_located(meth);
        (!param.contains('$')).then(|| format!("missing argument for parameter {param} of {located}: {info}"))
    }

    /// Reports statement `tree`, a method eta-expanded to a closure, as `MissingArgumentList`, as
    /// `g` of `def g(n: Int) = 1`; its error tree.
    pub fn eta_closure_in_statement(&mut self, tree: TNodeId) -> TNodeId {
        let span = self.tpd.span(tree);
        self.error_at(span, super::errors::missing_argument_list("the method"));
        self.error_tree(span)
    }

    /// Determines whether the widened type of `tree` is an intersection, or a type variable or
    /// abstract type bounded by one.
    fn is_intersection(&mut self, tree: TNodeId) -> bool {
        let tpe = self.tpd.tpe(tree);
        let tpe = self.u.widen(tpe);
        let upper = self.var_upper(tpe);
        let mut d = self.u.dealias(upper);
        while let Some(s) = self.u.sym_of(d).filter(|&s| self.u.is_type_symbol(s) && !self.u.is_class(s)) {
            let info = self.u.info(s);
            let Some((_, hi)) = self.u.bounds(info) else { return false };
            d = self.u.dealias(hi);
        }
        matches!(self.u.ty(d), Type::And(..))
    }

    /// Determines whether a method of type `t` is called with one empty argument list beside its
    /// implicit ones (dotty's `isCallableWithSingleEmptyArgumentList`).
    fn takes_one_empty_list(&mut self, t: TypeId) -> bool {
        let (mut t, mut empty_lists) = (t, 0);
        loop {
            if let Some(poly) = self.u.poly(t) {
                t = poly.result;
                continue;
            }
            let Some(method) = self.u.method(t) else { return empty_lists == 1 };
            if !method.implicit {
                if !method.params.is_empty() {
                    return false;
                }
                empty_lists += 1;
            }
            t = method.result;
        }
    }
}

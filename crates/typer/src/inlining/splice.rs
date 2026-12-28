// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Splicer.scala
//! Top-level splices of inlined macro bodies (dotty's `Splicer.splice` with its
//! `SpliceInterpreter`): the call of the macro implementation read off the splice, run by the
//! host, and the expression it returns built from its quotes.

use super::macros::{MacroArg, MacroError};
use super::{Inlining, Unsupported};
use crate::tpd::{Mark, TNodeId, Tree as T};
use crate::typer::RefusalKind;
use rustc_hash::FxHashMap;
use tasty::defn::{RUNTIME_EXPR, TYPE_OF};
use tasty::tags::{INLINE, INLINEPROXY};
use tasty::{Kind, SymbolId, Type};

impl Inlining<'_> {
    /// The expansion of `t`, owned by `owner`, if it is a splice: the macro's result, retyped
    /// with its inline calls expanded.
    pub fn expand_splice(&mut self, t: TNodeId, owner: SymbolId) -> Result<Option<TNodeId>, Unsupported> {
        let Some(closure) = self.runtime_call(t, "splice") else { return Ok(None) };
        let span = self.tpd.span(t);
        let mut call = self.macro_call(closure, owner, span)?;
        for arg in MacroArg::exprs(&call.args) {
            self.reown(arg, owner);
        }
        let fresh = self.u.next_symbol();
        let expanded = match self.run_macro(&mut call)? {
            Ok(mut expanded) => {
                self.report(std::mem::take(&mut expanded.warnings));
                expanded
            }
            Err(MacroError::Search(..)) => {
                return Err((span, "a macro searching implicit arguments repeatedly").into());
            }
            Err(MacroError::Unsupported(r)) if r.kind == RefusalKind::Suspended => {
                return Err((self.outermost_span, super::SUSPENDED).into());
            }
            Err(MacroError::Unsupported(r)) if r.kind == RefusalKind::DottyError && self.speculating() => {
                self.count_speculative_error();
                return Ok(Some(t));
            }
            Err(MacroError::Unsupported(r)) => return Err(self.refused_expansion(span, r)),
            Err(MacroError::Failed(warnings, msg)) => {
                self.report(warnings);
                self.error(self.outermost_span, msg);
                return Ok(Some(self.stopped_splice(t)));
            }
            Err(MacroError::Reported(reports, stopped)) => {
                self.report(reports);
                return Ok(Some(if stopped { self.stopped_splice(t) } else { t }));
            }
            Err(MacroError::Aborted(warnings)) => {
                self.aborted(warnings, span);
                return Ok(Some(self.stopped_splice(t)));
            }
        };
        let args = MacroArg::exprs(&call.args);
        let [tree] = self.quoted_trees(&expanded, &args)?[..] else {
            return Err((span, "a splice returning other than one expression").into());
        };
        let tree = self.separate_repeated_definitions(tree, owner)?;
        self.check_macro_tree(tree, owner, None)?;
        if self.reports_escaped_variables(tree, &args, fresh) || self.reports_named_closure(tree) {
            return Ok(Some(t));
        }
        self.reown(tree, owner);
        let tree = self.normalized_result(tree);
        let made_in_call = self.tpd.respan_macro_result(tree, span);
        let outer = std::mem::replace(&mut self.in_macro_result, true);
        let retyped = self.retype(tree, &FxHashMap::default(), owner);
        self.in_macro_result = outer;
        if let Ok(r) = retyped {
            self.tpd.keep_definitions(r);
            if made_in_call {
                self.tpd.mark(r, Mark::SplicedInCall);
            }
        }
        retyped.map(Some)
    }

    /// Makes splice `t`, whose macro stopped, erroneous, as dotty's expansion of it is.
    fn stopped_splice(&mut self, t: TNodeId) -> TNodeId {
        self.tpd.get_mut(t).tpe = Some(self.u.intern_type(Type::Error));
        t
    }

    /// 1 if `t` quotes its argument or is a quote pattern, -1 if it splices it or is a splice
    /// pattern, else 0.
    pub fn staging_level(&self, t: TNodeId) -> i32 {
        match self.tpd.tree(t) {
            T::QuotePattern { .. } => return 1,
            T::SplicePattern { .. } => return -1,
            _ => {}
        }
        match (self.runtime_call(t, "quote"), self.runtime_call(t, "splice")) {
            (Some(_), _) => 1,
            (_, Some(_)) => -1,
            _ => 0,
        }
    }

    /// The argument of `t` if it is a call `scala.quoted.runtime.Expr.<name>[T](arg)`.
    fn runtime_call(&self, t: TNodeId, name: &str) -> Option<TNodeId> {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return None };
        let T::TypeApply { fun, .. } = *self.tpd.tree(fun) else { return None };
        let s = self.tpd.sym(fun)?;
        let owner = self.u.symbol(s).owner?;
        let found = self.u.symbol(s).name == name && self.u.full_name(owner) == RUNTIME_EXPR;
        found.then(|| self.tpd.items(args).first().copied()).flatten()
    }

    /// Quoted argument `body` as a literal if it refers to an inline proxy whose type normalizes
    /// to a constant (dotty's `constToLiteral` of an inline parameter's binding), not one of a
    /// parameter that is not inline with a reduced projection (`normalize_binding`).
    pub fn constant_arg(&mut self, body: TNodeId) -> TNodeId {
        let inner = self.unwrapped(body);
        let proxy =
            |u: &tasty::Universe, s| u.symbol(s).kind == Kind::Val && u.symbol(s).flags.has(INLINEPROXY);
        let Some(s) = self.tpd.sym(inner).filter(|&s| proxy(self.u, s)) else { return body };
        if !matches!(self.tpd.tree(inner), T::Ident { .. }) {
            return body;
        }
        let info = self.u.info(s);
        if self.constant_of_type(info).is_some() && !self.u.symbol(s).flags.has(INLINE) {
            return body;
        }
        let info = self.u.try_normalize(info).unwrap_or(info);
        match self.constant_of_type(info) {
            Some(value) => {
                let literal = self.literal(value, self.tpd.span(inner));
                self.tpd.copy_quote_source(inner, literal);
                literal
            }
            None => body,
        }
    }

    /// Quoted expression `body` as an argument inlined from the outer scope, as the
    /// `SpliceInterpreter` wraps it.
    pub fn outer_inlined(&mut self, body: TNodeId) -> TNodeId {
        let body = self.without_outer_inlined(body);
        let (span, tpe) = (self.tpd.span(body), self.tpd.get(body).tpe);
        let bindings = self.tpd.list(&[]);
        let inlined = self.tpd.node(T::Inlined { call: None, bindings, expansion: body }, span, tpe, None);
        if let Some(file) =
            self.escaped_expansion().and_then(|e| e.file).filter(|_| span.is_in_other_source())
        {
            self.tpd.set_quote_source(inlined, file);
        }
        inlined
    }

    /// `t` without the `Inlined` trees around it that mark an argument inlined from the outer scope.
    fn without_outer_inlined(&self, t: TNodeId) -> TNodeId {
        match *self.tpd.tree(t) {
            T::Inlined { call: None, bindings, expansion } if bindings.is_empty() => {
                self.without_outer_inlined(expansion)
            }
            _ => t,
        }
    }

    /// `t` without the typed, inlined and empty block trees around it.
    pub fn unwrapped(&self, t: TNodeId) -> TNodeId {
        match *self.tpd.tree(t) {
            T::Typed { expr, .. } => self.unwrapped(expr),
            T::Inlined { call: None, bindings, expansion } if bindings.is_empty() => {
                self.unwrapped(expansion)
            }
            T::Block { stats, expr } if stats.is_empty() => self.unwrapped(expr),
            _ => t,
        }
    }

    /// Argument `arg` of a macro implementation, given the splice's `Quotes` parameter `quotes`:
    /// `quotes`, `'{ e }(quotes)`, `Type.of[T](quotes)` or a sequence literal of such (the
    /// `SpliceInterpreter`'s cases).
    pub fn macro_arg(&self, arg: TNodeId, quotes: SymbolId) -> Option<MacroArg> {
        let arg = self.unwrapped(arg);
        if self.tpd.sym(arg) == Some(quotes) && matches!(self.tpd.tree(arg), T::Ident { .. }) {
            return Some(MacroArg::Quotes);
        }
        match self.tpd.tree(arg) {
            T::Literal { value } => return Some(MacroArg::Literal(value.clone())),
            &T::SeqLiteral { elems, .. } => {
                let elems = self.tpd.items(elems).iter().map(|&e| self.macro_arg(e, quotes));
                return elems.collect::<Option<_>>().map(MacroArg::Varargs);
            }
            _ => {}
        }
        let T::Apply { fun, args } = *self.tpd.tree(arg) else { return None };
        let [q] = self.tpd.items(args)[..] else { return None };
        if self.tpd.sym(self.unwrapped(q)) != Some(quotes) {
            return None;
        }
        match *self.tpd.tree(fun) {
            T::Select { qualifier, .. } => self.runtime_call(qualifier, "quote").map(MacroArg::Expr),
            T::TypeApply { fun, args } => {
                let of = self.tpd.sym(fun).is_some_and(|s| self.u.full_name(s) == TYPE_OF);
                let [tpt] = self.tpd.items(args)[..] else { return None };
                let tpe = self.tpd.path_type(tpt).unwrap_or(self.tpd.tpe(tpt));
                of.then(|| MacroArg::Type(tpe, self.tpd.span(tpt)))
            }
            _ => None,
        }
    }

    /// Macro argument `arg` as the implementation gets it: a quoted expression reduced, as a
    /// literal if it is constant and inlined from the outer scope; a type normalized.
    pub fn prepared_arg(&mut self, arg: MacroArg) -> Result<MacroArg, Unsupported> {
        Ok(match arg {
            MacroArg::Expr(body) => {
                let body = self.constant_arg(body);
                MacroArg::Expr(self.outer_inlined(body))
            }
            MacroArg::Type(t, span) => MacroArg::Type(crate::typer::simplify::normalize_all(self.u, t), span),
            MacroArg::Varargs(elems) => {
                let elems = elems.into_iter().map(|e| self.prepared_arg(e));
                MacroArg::Varargs(elems.collect::<Result<_, _>>()?)
            }
            arg => arg,
        })
    }
}

// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Function values `(x: T) => e` (dotty's `typedFunctionValue`): a closure is an anonymous
//! method and a `Closure` of it in a block, its parameter types from the declarations or the
//! expected function or single abstract method type.

use super::typed_callees::CalleeParams;
use super::unknown_params::UNTYPED_PARAM;
use super::{Pt, Typer, Widen};
use crate::ctx::{Ctx, Level};
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::flags as f;
use syntax::ast::{List, NodeId, Tree};
use tasty::{Kind, NameId, Type, TypeId};

impl Typer<'_> {
    /// Function value `(params) => body` against the expected type `pt`, a pattern-matching
    /// lambda of a tuple pattern as a function of several parameters if `pt` takes them.
    pub fn typed_function(&mut self, id: NodeId, args: List, body: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let params = self.ast.items(args).to_vec();
        let pt = self.instantiated_pt(id, (&params, body), pt);
        self.mark_partial_cases(body, pt);
        if let Some((args, body)) = self.untupled_case(&params, body, pt) {
            return self.typed_function(id, args, body, pt, ctx);
        }
        let n = params.len();
        if let Some(untupled) = self.untupled_function(id, args, body, pt, ctx) {
            return untupled;
        }
        let contextual = params.first().is_some_and(|&p| self.is_given_param(p));
        let dependent_pt = match pt {
            Pt::Type(p) => self
                .dependent_function_parts(p, n, contextual)
                .or_else(|| self.erased_function_parts(p, n, contextual)),
            _ => None,
        };
        let (expected, sam) = match &dependent_pt {
            Some((parts, _)) => (Some(parts.clone()), None),
            None => match self.expected_function_parts(id, pt, n, contextual) {
                Ok(parts) => parts,
                Err(refused) => return refused,
            },
        };
        if expected.is_none()
            && !contextual
            && let Some(error) = self.wrong_parameter_count(id, &params, pt)
        {
            return error;
        }
        let class = if contextual { self.context_function_class(n) } else { self.function_class(n) };
        let Some(class) = class else {
            return self.unsupported(id, "function of that many parameters");
        };
        let anonfun = self.syms.define(
            self.u,
            self.names,
            nme::ANON_FUN,
            Kind::Def,
            ctx.owner,
            f::METHOD.or(f::SYNTHETIC).or(f::ARTIFACT),
        );
        let mut entries = Vec::new();
        let mut param_trees = Vec::new();
        let mut param_types = Vec::new();
        let (mut missing, mut any_erased) = (false, false);
        let formal = |i: usize| expected.as_ref().map(|(formals, _)| formals[i]);
        let wildcards: Vec<bool> = (0..params.len())
            .map(|i| formal(i).is_some_and(|t| matches!(self.u.ty(t), Type::Wildcard(_))))
            .collect();
        let mut callee: Option<Option<CalleeParams>> = None;
        let variances = self.formal_variances(&params, pt);
        for (i, &p) in params.iter().enumerate() {
            let Tree::ValDef { name, tpt, mods, .. } = *self.ast.tree(p) else {
                return self.unsupported(p, "function parameter");
            };
            let known = formal(i).filter(|_| !wildcards[i]);
            let mut callee_type = None;
            if self.is_untyped_param(p) && self.wants_callee_type(known) {
                let callee = callee.get_or_insert_with(|| self.callee_params(&params, body, ctx));
                callee_type = callee.as_ref().and_then(|c| self.callee_formal(known, c.types[i]));
            }
            let from_callee = matches!(callee, Some(Some(_)));
            let tpt = match self.closure_param_tpt((p, tpt), (formal(i), &variances), callee_type, ctx) {
                Ok(Some(tpt)) => tpt,
                Ok(None) if !from_callee && self.may_infer_from_callee(&params, body) => {
                    return self.unsupported(p, UNTYPED_PARAM);
                }
                Ok(None) => {
                    missing = true;
                    self.missing_param_type(p, pt)
                }
                Err(refused) => return refused,
            };
            self.record_formal_captures(tpt, pt, i);
            let tpe = self.tpd.tpe(tpt);
            let text = self.text(name.name).to_owned();
            let mut flags = self.ast.modifiers(mods).flags.or(f::TERM_PARAM).to_term_flags();
            if self.derives_erased_class(tpe) {
                flags = flags.or(f::ERASED);
            }
            any_erased |= flags.is(f::ERASED);
            let sym = self.syms.define(self.u, self.names, &text, Kind::Param, anonfun, flags);
            let info = self.suppress_into(tpe);
            self.u.set_info(sym, info);
            self.syms.closure_syms.push(sym);
            if self.ast.attrs(p).contains(syntax::ast::Attrs::PATTERN_VAR) {
                self.syms.enter_tree(p, sym);
            }
            let hidden = self.hidden_params.get(&p).copied();
            if let Some(num) = hidden {
                self.tpd.mark_context_param(sym, num);
            }
            entries.push((if hidden.is_some() { format!("`{text}`") } else { text }, sym));
            param_types.push(tpe);
            let span = self.ast.span(p);
            param_trees.push(self.build().val_def(sym, tpt, None, span));
        }
        if missing {
            return self.error_tree(self.ast.span(id));
        }
        let body = callee.flatten().map_or(body, |c| c.body);
        let names: Vec<NameId> = entries.iter().map(|&(_, s)| self.u.interned_name(s)).collect();
        let params_syms: Vec<tasty::SymbolId> = entries.iter().map(|&(_, s)| s).collect();
        let level = self.levels.push(Some(ctx.level), Level::Scope(entries));
        let bctx = Ctx { owner: anonfun, level, ..ctx };
        let plain = sam.is_none() && dependent_pt.is_none() && !self.poly_closures.contains_key(&id);
        let expected_result = expected.map(|(_, r)| r).and_then(|r| match *self.u.ty(r) {
            Type::Wildcard(_) => None,
            Type::Bounds(_, hi) if plain => Some(self.wildcards_interpolated(hi)),
            Type::Bounds(_, hi) => Some(hi),
            _ if plain => Some(self.wildcards_interpolated(r)),
            _ => Some(r),
        });
        let refs: Vec<TypeId> = params_syms.iter().map(|&p| self.u.intern_type(Type::Sym(None, p))).collect();
        let poly = self.poly_closures.get(&id).cloned();
        let bound = poly.as_ref().and_then(Option::as_ref).or(dependent_pt.as_ref().map(|(_, b)| b));
        let expected_result = match (&sam, bound) {
            (Some((_, (sam_binder, sam_names, method))), _) => expected_result
                .map(|r| self.applied_result(r, (*sam_binder, sam_names), Some(*method), &refs)),
            (None, Some((binder, names))) => {
                expected_result.map(|r| self.applied_result(r, (*binder, names), None, &refs))
            }
            (None, None) => expected_result,
        };
        let body_pt = expected_result.map_or(Pt::Any, Pt::Type);
        let body = self.in_method_body(bctx, expected_result.is_none(), |t| t.typed(body, body_pt, bctx));
        let lambda_result = poly.is_some() || dependent_pt.is_some();
        let result = match expected_result {
            Some(r) if !lambda_result || self.is_fully_defined(r) => r,
            Some(_) => {
                let t = self.tpd.tpe(body);
                self.fully_defined(t).unwrap_or(t)
            }
            None => {
                let t = self.tpd.tpe(body);
                let t = self.widen_inferred(t, tasty::ANY, Widen::Unions).unwrap_or_else(|what| {
                    self.unsupported_at(self.tpd.span(body), what);
                    t
                });
                self.fully_defined_as(t, true).unwrap_or(t)
            }
        };
        let checked = match expected_result {
            Some(_) => match self.instantiate_dependent(result, &params_syms) {
                Ok(()) => vec![result],
                Err(what) => return self.unsupported(id, what),
            },
            None => vec![result, self.tpd.tpe(body)],
        };
        let sam = sam.filter(|(parent, (_, _, method))| !self.is_java_varargs_sam(*parent, *method));
        let binder = self.syms.fresh_binder();
        let dependent_tpe = match sam.is_none() && poly.is_none() {
            true => self.closure_dependent_type((class, contextual), &params_syms, binder, &checked),
            false => None,
        };
        let info_result = self.u.map_with_capture_sets(result, &mut |u, part| match *u.ty(part) {
            Type::Sym(None, s) => {
                let i = params_syms.iter().position(|&p| p == s)?;
                Some(u.intern_type(Type::Param(binder, i as u32)))
            }
            _ => None,
        });
        if any_erased && (sam.is_some() || poly.is_some()) {
            return self.unsupported(id, "erased parameter of a closure of a single abstract method type");
        }
        let info_params: Vec<TypeId> = params_syms.iter().map(|&p| self.method_param_type(p)).collect();
        let method_params: Vec<_> = names.into_iter().zip(info_params).collect();
        let info = self.u.intern_method(binder, &method_params, info_result, contextual, contextual);
        self.u.set_info(anonfun, info);
        self.syms.closure_syms.push(anonfun);
        let sam = match sam.map(|(p, _)| self.closure_parent(p, &param_types, result)).transpose() {
            Ok(sam) => sam.flatten(),
            Err(what) => return self.unsupported(id, what),
        };
        let mut fun_args: Vec<TypeId> = param_types.into_iter().map(|p| self.seq_of_repeated(p)).collect();
        fun_args.push(result);
        let erased_tpe =
            any_erased.then(|| self.erased_function_of(&params_syms, result, contextual)).flatten();
        let fun_tpe = erased_tpe.or(dependent_tpe).unwrap_or_else(|| self.u.intern_applied(class, &fun_args));
        self.closure_tree(id, anonfun, &param_trees, (result, body), sam.unwrap_or(fun_tpe), sam.is_some())
    }
}

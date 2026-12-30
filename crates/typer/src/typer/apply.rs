// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Applications `f(args)` (dotty's `typedApply`).

use super::late_views::Call;
use super::reordered_args::Misaligned;
use super::repeated_arg_errors::TypedArgs;
use super::varargs::Varargs;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{Attrs, List, NodeId, Tree};
use syntax::config::Features;
use tasty::{Kind, NameId, Type, TypeId};

impl Typer<'_> {
    pub fn typed_apply(&mut self, id: NodeId, fun: NodeId, args: List, pt: Pt, fun_ctx: Ctx) -> TNodeId {
        if let Some(assign) = self.op_assign(id, fun, args, fun_ctx) {
            return assign;
        }
        let plain_ctx = fun_ctx.with_mode(fun_ctx.mode.without(Mode::EXTENSION_METHOD));
        let ctx = self.arg_ctx(fun, plain_ctx);
        let arg_ids = self.ast.items(args).to_vec();
        let proto = self.protos.len();
        let dual = self.infix_tuple_elems(id, &arg_ids);
        let using = self.ast.attrs(id).contains(Attrs::USING_APPLY);
        let member = self.selected_members.get(&id).copied();
        let fun_proto =
            super::protos::FunProto { args: arg_ids, ctx, typed: None, pt, member, deep: false, dual, using };
        self.protos.push(fun_proto);
        self.typed_application(Call { id, fun, proto, pt, fun_ctx, plain_ctx, ctx })
    }

    /// Types call `call` of its function typed as `f`.
    pub fn typed_call(&mut self, call: Call, f: TNodeId) -> TNodeId {
        let Call { id, fun, proto, pt, plain_ctx, ctx, .. } = call;
        let fun_ctx = plain_ctx;
        let once = !matches!(self.ast.tree(fun), Tree::Apply { .. });
        if self.protos[proto].args.is_empty() && once && self.drops_empty_args(f) {
            return f;
        }
        let f = match self.with_apply(f, Pt::Fun(proto), fun_ctx) {
            Ok(f) if self.is_pending_dynamic(f) => return self.dynamic_apply(id, f, proto, pt, fun_ctx),
            Ok(f) if self.is_error(f) => {
                self.type_args_of_erroneous(f, proto);
                return self.error_tree(self.ast.span(id));
            }
            Ok(f) => f,
            Err(super::apply_insertion::NOT_APPLICABLE) => {
                match self.non_method_applied((id, fun), f, proto, fun_ctx) {
                    Ok(f) => f,
                    Err(error) => return error,
                }
            }
            Err(what) => return self.unapplied((id, fun), f, what, Pt::Fun(proto), fun_ctx),
        };
        if let Err(what) = self.untuple_unless_unary_clause(proto, f) {
            return self.unsupported(id, what);
        }
        let arg_ids = self.protos[proto].args.clone();
        let method = self.tpd.sym(f);
        let infix_meth = self.tpd.sym(self.tpd.meth_part(f));
        if self.is_invalid_infix(id, fun, infix_meth) {
            return self.unsupported(id, "alphanumeric infix operator under -source future");
        }
        if method.is_some_and(|m| self.u.full_name(m) == crate::defn::SUMMON_FROM) {
            return self.summon_from_applied(id, &arg_ids, pt, ctx);
        }
        let using = self.protos[proto].using;
        let typed = self.with_all_type_vars(f).inspect(|&g| self.constrain_result_past_using(g, using, pt));
        let f = match typed.and_then(|f| self.with_using_args(f, using, Pt::Fun(proto), fun_ctx)) {
            Ok(g) if g != f => {
                if let Err(what) = self.interpolate_zonked(g, Pt::Fun(proto), self.locked_vars) {
                    return self.unsupported(id, what);
                }
                let g = self.inlined_transparent(g, Pt::Fun(proto), fun_ctx).unwrap_or(g);
                let applied = self.with_apply(g, Pt::Fun(proto), fun_ctx);
                applied.and_then(|h| self.with_all_type_vars(h))
            }
            other => other.and_then(|f| self.signature_polymorphic_call(f, proto)),
        };
        let f = match f {
            Ok(f) if self.is_pending_dynamic(f) => return self.dynamic_apply(id, f, proto, pt, fun_ctx),
            Ok(f) if self.is_error(f) => {
                self.type_args_of_erroneous(f, proto);
                return self.error_tree(self.ast.span(id));
            }
            Ok(f) => f,
            Err(what) => return self.unsupported(id, what),
        };
        let (outer, f) = self.lifted_fun(f);
        let pretyped = self.protos[proto].typed.take();
        let fun_tpe = self.tpd.tpe(f);
        let info = self.method_info(fun_tpe).or(Some(fun_tpe));
        let Some(Type::Method { binder, params, result, implicit, contextual }) = info.map(|i| *self.u.ty(i))
        else {
            return self.unsupported(id, super::report::NON_METHOD);
        };
        let mut params = self.u.params_of(params).to_vec();
        if let Err(what) = self.tuple_args_of_unary(proto, &params, ctx) {
            return self.unsupported(id, what);
        }
        let arg_ids = self.protos[proto].args.clone();
        if let Err(what) = self.check_clause_args((id, &arg_ids), &params, implicit, contextual) {
            return self.unsupported(id, what);
        }
        let meth = self.tpd.sym(self.tpd.meth_part(f));
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let result = self.refined_params_as_refs(result, (binder, &params), meth);
        let result = self.without_false_deps(result, (binder, &params), meth);
        let dependent = self.mentions_clause_params(result, (binder, &names), meth);
        let (approx, approx_vars) = match dependent {
            true => self.result_type_approx(result, (binder, &params), meth, pt).unzip(),
            false => (Some(result), None),
        };
        let approx_vars = approx_vars.unwrap_or_default();
        if let Some(approx) = approx
            && let Err(what) = self.constrain_applied_result(meth, approx, pt)
        {
            return self.unsupported(id, what);
        }
        let repeated = params.last().and_then(|&(_, p)| self.repeated_param_elem(p));
        let by_name_repeated =
            repeated.is_some() && params.last().is_some_and(|&(_, p)| self.u.by_name(p).is_some());
        let all_params = params.clone();
        if repeated.is_some() {
            params.pop();
        }
        let names_repeated = |t: &Self, a: NodeId| {
            t.arg_name(a).is_some_and(|n| names.last().is_some_and(|&l| t.u.name(l) == n))
        };
        let seq_arg = arg_ids.last().copied().filter(|&a| {
            let placed = arg_ids.len() == params.len() + 1 || names_repeated(self, a);
            repeated.is_some() && placed && self.is_sequence_arg(a)
        });
        let named_seq = seq_arg.is_some_and(|a| names_repeated(self, a));
        let unnamed = &arg_ids[..arg_ids.len() - usize::from(named_seq)];
        let param_names = self.param_names(meth, &names, &arg_ids);
        let aligned = match self.aligned_args(unnamed, &param_names, repeated.is_some()) {
            Ok(aligned) => aligned,
            Err(Misaligned::Unmatched(_)) if self.named_args_may_view(f, fun_ctx) => {
                return self.unsupported(id, super::reordered_args::UNMATCHED_VIEWED);
            }
            Err(Misaligned::Unmatched(arg)) => return self.unmatched_named_arg((id, arg), f, &param_names),
            Err(Misaligned::Refused(what)) => return self.unsupported(id, what),
        };
        self.check_deprecated_arg_names(&arg_ids, aligned.as_ref(), &param_names);
        let formals: Vec<TypeId> =
            params.iter().map(|&(_, p)| p).chain(repeated).map(|p| self.u.by_name(p).unwrap_or(p)).collect();
        let clause = ((binder, &names[..]), meth);
        let applied = self.applied_params(f, meth);
        let param_dependent = match self.param_dependent(&formals, clause, &applied, pretyped.is_none()) {
            Ok(dependent) => dependent,
            Err(what) => return self.unsupported(id, what),
        };
        let spreads = repeated.is_some()
            && aligned.is_none()
            && arg_ids.iter().skip(params.len()).any(|&a| self.is_sequence_arg(a))
            && self.feature_enabled(Features::MULTI_SPREADS, "experimental.multiSpreads", ctx);
        let spread_at = |t: &Self, i: usize, a: NodeId| spreads && i >= params.len() && t.is_sequence_arg(a);
        let misplaced = (arg_ids.iter().enumerate())
            .position(|(i, &a)| self.is_sequence_arg(a) && Some(a) != seq_arg && !spread_at(self, i, a));
        if let Some(i) = misplaced {
            let formal = match &aligned {
                None => all_params.get(i).or(all_params.last()),
                Some(slots) => {
                    let slot = slots.iter().position(|&a| a == Some(arg_ids[i]));
                    slot.and_then(|slot| all_params.get(slot))
                }
            };
            return self.misplaced_sequence_arg((id, arg_ids[i]), formal.map(|&(_, p)| p));
        }
        if super::wildcard_members::is_bounds_like(self.u, result) {
            return self.unsupported(id, "result type of a wildcard argument");
        }
        let seq = seq_arg.filter(|_| aligned.is_some());
        let seq_pre = seq.and_then(|_| pretyped.as_ref().and_then(|typed| typed[arg_ids.len() - 1]));
        let mut varargs =
            repeated.map(|elem| Varargs { elem, meth, result, by_name: by_name_repeated, seq, seq_pre });
        let aligned_args = aligned.as_ref().map(|a| {
            let call = (f, method, varargs.as_ref());
            let args = (&arg_ids[..], a, pretyped.as_deref());
            let dependent_clause = param_dependent.then_some(clause);
            self.typed_aligned_args(call, args, (&all_params, &formals), (dependent_clause, using), ctx)
        });
        let (f, mut typed_args, lifted) = match aligned_args {
            Some(Err(super::report::MISSING_ARGUMENT)) => return self.missing_argument(id, f, &all_params),
            Some(Err(what)) => return self.unsupported(id, what),
            Some(Ok(parts)) => parts,
            None => (f, Vec::new(), Vec::new()),
        };
        let (outer, lifted) =
            if aligned.is_some() { (Vec::new(), [outer, lifted].concat()) } else { (outer, lifted) };
        let fixed_only =
            repeated.is_none() || !self.mentions_params_after(result, (binder, &names), (params.len(), meth));
        let plain = lifted.is_empty() && fixed_only;
        let lifted_result = (!lifted.is_empty()).then(|| self.lifted_result(f, meth));
        let result = match lifted_result {
            None => result,
            Some(Some(r)) => r,
            Some(None) if dependent => result,
            Some(None) => return self.unsupported(id, "dependent result type"),
        };
        let ctx = self.nullable_in_arg_ctx(f, ctx);
        let positional = if aligned.is_some() { &[][..] } else { &arg_ids[..] };
        let mut before_elems = None;
        for (i, &a) in positional.iter().enumerate().filter(|&(_, &a)| Some(a) != seq_arg) {
            before_elems = before_elems.or((i == params.len()).then(|| self.before_harmonic()));
            let mut formal = self.from_java_object(meth, formals[i.min(formals.len() - 1)]);
            if param_dependent {
                formal = self.dependent_formal(formal, clause, &typed_args);
            }
            let pre = pretyped.as_ref().and_then(|typed| typed[i]);
            if spread_at(self, i, a) {
                let spread = self.spread_arg(a, pre, formal, ctx);
                typed_args.push(spread);
                continue;
            }
            let by_name = params.get(i).is_some_and(|&(_, p)| self.u.by_name(p).is_some());
            let arg_ctx = if by_name { self.nullables.retract_mutables(self.u, ctx) } else { ctx };
            let arg = self.trial_arg_against((proto, i), (a, pre), formal, arg_ctx);
            let arg = if by_name { self.by_name_uncaptured(arg) } else { arg };
            typed_args.push(self.by_name_flow_dropped(arg, i, meth));
        }
        if let Some(v) = varargs.as_mut().filter(|_| param_dependent) {
            let fixed = &typed_args[..typed_args.len().min(params.len())];
            v.elem = self.dependent_formal(v.elem, clause, fixed);
        }
        let result = match dependent {
            true if lifted_result == Some(None) => {
                let lifted = self.lifted_dependent_result(f, meth, &typed_args);
                lifted.filter(|&(r, _)| self.u.method(r).is_none())
            }
            true => {
                let fixed = &typed_args[..typed_args.len().min(params.len())];
                let known = if aligned.is_none() { &typed_args[..] } else { &[] };
                let by_args = |t: &mut Self| {
                    t.dependent_result(result, (binder, &params), meth, fixed).filter(|_| plain)
                };
                let untold = |t: &mut Self| {
                    let untold = t.result_of_untold_sets(result, (binder, &all_params), meth, known)?;
                    Some((untold, Vec::new()))
                };
                match repeated {
                    None => by_args(self).or_else(|| untold(self)),
                    Some(_) => untold(self).or_else(|| by_args(self)),
                }
            }
            false => Some((result, Vec::new())),
        };
        let Some((result, singletons)) = result else { return self.unsupported(id, "dependent result type") };
        let result = self.with_false_deps_dealiased(result, meth);
        let arg_types: Vec<TypeId> = typed_args.iter().map(|&a| self.tpd.tpe(a)).collect();
        if let Err(what) = self.constrain_approx_vars(&approx_vars, (&singletons, &arg_types)) {
            return self.unsupported(id, what);
        }
        let erroneous = typed_args.iter().any(|&a| {
            let tpe = self.zonk(self.tpd.tpe(a));
            *self.u.ty(tpe) == Type::Error
        });
        if let Some(aligned) = &aligned {
            self.missing_after_error(id, f, &all_params, (aligned, &typed_args));
        }
        let functions = self.open_functions(&arg_ids);
        let typed = TypedArgs {
            args: &typed_args,
            lifted: &lifted,
            formals: &formals,
            params: &all_params,
            functions: &functions,
        };
        let typed_before = pretyped.is_some() && !self.late_views.kept_args(proto);
        self.repeat_retyped_arg_errors(fun, f, &typed, typed_before);
        if let Some(varargs) = varargs.as_ref().filter(|_| aligned.is_none()) {
            let arg = match seq_arg {
                Some(a) => {
                    let elem = self.from_java_object(meth, varargs.elem);
                    let pre = pretyped.as_ref().and_then(|typed| typed[arg_ids.len() - 1]);
                    self.named_sequence_arg(a, pre, elem, ctx)
                }
                None => {
                    let elems = typed_args.split_off(params.len());
                    let before = typed_args.last().copied().unwrap_or(f);
                    match self.packed_varargs(elems, (before, before_elems), varargs, ctx) {
                        Ok(arg) => arg,
                        Err(what) => return self.unsupported(id, what),
                    }
                }
            };
            typed_args.push(arg);
        }
        if let [arg] = typed_args[..]
            && let Err(what) = self.check_can_equal(f, self.tpd.tpe(arg), self.ast.span(id), ctx)
        {
            return self.unsupported(id, what);
        }
        let callee = self.tpd.meth_part(f);
        let partial = self.u.method(result).is_some();
        let tpe = match *self.u.ty(self.tpd.tpe(callee)) {
            _ if erroneous => self.u.intern_type(Type::Error),
            Type::Sym(Some(class), s)
                if self.u.symbol(s).name == nme::CONSTRUCTOR && self.u.symbol(s).kind == Kind::Def =>
            {
                if self.u.this_of(class).is_some() || partial {
                    result
                } else {
                    self.constructor_result(s, class, result)
                }
            }
            _ if partial => result,
            _ => self.simplified(result),
        };
        self.record_format_views(meth, &typed_args, ctx);
        let args = self.tpd.list(&typed_args);
        let apply = self.tpd.node(T::Apply { fun: f, args }, self.ast.span(id), Some(tpe), None);
        self.fold_apply(apply);
        let widened = self.widen_enum_case(apply, infix_meth, pt);
        let converted = self.converted_new_generic_array(widened, ctx);
        match converted.and_then(|t| self.lifted_partial(t, &lifted, pt)) {
            Ok(tree) => {
                let tree = self.wrap_defs(lifted, tree);
                let hoisted = !outer.is_empty();
                let tree = self.wrap_defs(outer, tree);
                if hoisted {
                    self.tpd.get_mut(tree).span = self.ast.span(id);
                }
                tree
            }
            Err(what) => self.unsupported(id, what),
        }
    }

    /// The parameters of the value clauses of script method `method` that `f` applies.
    fn applied_params(&self, mut f: TNodeId, method: Option<tasty::SymbolId>) -> Vec<tasty::SymbolId> {
        let mut n = 0;
        while let T::Apply { fun, .. } | T::TypeApply { fun, .. } = *self.tpd.tree(f) {
            n += usize::from(matches!(self.tpd.tree(f), T::Apply { .. }));
            f = fun;
        }
        let clauses = method.and_then(|m| self.syms.param_clauses.get(&m));
        clauses.map_or_else(Vec::new, |c| c.iter().take(n).flatten().copied().collect())
    }
}

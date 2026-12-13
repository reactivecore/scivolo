// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Type trees: named types, applied types, singleton types (dotty's `typedType`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};
use tasty::{Kind, TypeId};

impl Typer<'_> {
    /// Types type tree `id`, e.g. `List[Int]`, `x.type`, `42` or `A => B` (dotty's `typedType`);
    /// it checks arity, bounds and kinds of type arguments; refuses compile-time operations that
    /// do not fold, match types that may reduce, and wildcards on aliases that do not reduce.
    pub fn typed_type(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        let typed = self.typed_type_tree(id, ctx);
        self.share_typed_in_place(id, typed);
        self.check_params_not_completing(id, typed);
        self.check_opaque_not_completing(id, typed, ctx);
        typed
    }

    fn typed_type_tree(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        if let Some(t) = self.ready(id, ctx) {
            return t;
        }
        let span = self.ast.span(id);
        match self.ast.tree(id).clone() {
            Tree::Ident { .. } | Tree::Select { .. } | Tree::TypedSplice { .. } => {
                self.typed(id, Pt::Any, ctx)
            }
            Tree::AppliedTypeTree { tpt: op, args } => {
                let items = self.ast.items(args).to_vec();
                if let Some(throws) = self.throws_type(id, op, &items, ctx) {
                    return self.typed_type(throws, ctx);
                }
                let tpt = self.typed_type(op, ctx.with_mode(ctx.mode.without(Mode::PATTERN_TYPE)));
                if self.check_tycon_not_checked(id, tpt) {
                    return self.error_tree(span);
                }
                if self.is_invalid_infix_op(id, op, self.tpd.sym(tpt)) {
                    return self.unsupported(id, "alphanumeric infix type under -source future");
                }
                let tycon = self.tpd.tpe(tpt);
                let mut arg_ids = self.ast.items(args).to_vec();
                if self.is_error(tpt) {
                    let typed: Vec<TNodeId> = arg_ids.iter().map(|&a| self.typed_type(a, ctx)).collect();
                    let (args, error) = (self.tpd.list(&typed), self.u.intern_type(tasty::Type::Error));
                    return self.tpd.node(T::AppliedTypeTree { tpt, args }, span, Some(error), None);
                }
                let arity = self.type_arity(tycon);
                if arity != arg_ids.len() {
                    let Some(error) = self.wrong_type_arg_count(id, tycon, &arg_ids) else {
                        return self.unsupported(id, "wrong number of type arguments");
                    };
                    if arity == 0 {
                        return tpt;
                    }
                    if arity > arg_ids.len() {
                        arg_ids.iter().for_each(|&a| _ = self.typed_type(a, ctx));
                        return error;
                    }
                    arg_ids.truncate(arity);
                }
                let (mut typed_args, vars): (Vec<TNodeId>, Vec<_>) = arg_ids
                    .iter()
                    .enumerate()
                    .map(|(i, &a)| match self.quoted_type_var(a, ctx) {
                        Some(name) => {
                            let bounds = self.quoted_type_arg_bounds(tycon, i);
                            (self.typed_quoted_type_var(a, name, Pt::Type(bounds)), None)
                        }
                        None => self.typed_pattern_type_arg(a, (tycon, i), ctx),
                    })
                    .unzip();
                let arg_types: Vec<TypeId> = typed_args.iter().map(|&a| self.tpd.tpe(a)).collect();
                if self.check_type_args(id, tycon, (&typed_args, &arg_types)) {
                    let (args, error) = (self.tpd.list(&typed_args), self.u.intern_type(tasty::Type::Error));
                    return self.tpd.node(T::AppliedTypeTree { tpt, args }, span, Some(error), None);
                }
                if let Some(refused) = self.check_compiletime_op(id, tpt, &arg_types, ctx) {
                    return refused;
                }
                if self.report_wrong_kinds(tycon, &typed_args, &arg_types) {
                    return self.error_tree(span);
                }
                if let Some(what) = self.type_args_problem(tycon, arity, &arg_types) {
                    return self.unsupported(id, what);
                }
                let arg_types: Vec<TypeId> =
                    match typed_args.iter().map(|&a| self.adapted_type_arg(a)).collect() {
                        Ok(types) => types,
                        Err(what) => return self.unsupported(id, what),
                    };
                let and_or = match (self.u.sym_of(tycon), &arg_types[..]) {
                    (Some(s), &[a, b]) => self.and_or_applied(s, a, b),
                    _ => None,
                };
                if and_or.is_some() {
                    for (&a, &t) in arg_ids.iter().zip(&arg_types) {
                        self.check_simple_kinded(t, a);
                    }
                }
                let wildcard =
                    !ctx.mode.is(Mode::PATTERN_TYPE) && arg_types.iter().any(|&a| self.u.bounds(a).is_some());
                let mut reduced = false;
                if wildcard
                    && let Some(s) = self.u.sym_of(tycon)
                    && self.u.symbol(s).kind == Kind::Type
                    && self.syms.flags.contains_key(&s)
                    && !self.is_unreducible_wild(tycon, &arg_types)
                {
                    if !self.reduces_with_wildcards(s) {
                        return self.unsupported(id, "parameterized type alias applied to a wildcard");
                    }
                    reduced = true;
                }
                let arg_types = self.pattern_bound_args(tycon, &mut typed_args, &vars, arg_types, ctx);
                let and_or = match (and_or, self.u.sym_of(tycon), &arg_types[..]) {
                    (Some(_), Some(s), &[a, b]) => self.and_or_applied(s, a, b),
                    _ => None,
                };
                let tpe = and_or.unwrap_or_else(|| self.applied_to(tycon, arg_types));
                let tpe = if reduced { self.bounded_refinements(tpe) } else { tpe };
                let from = self.tpd.sym(tpt).is_some_and(|s| self.u.symbol(s).name == "From");
                let tpe = if from { self.with_case_fields(tpe) } else { tpe };
                if self.is_ground_match(tpe) {
                    return self.unsupported(id, "match type that may reduce");
                }
                let tpe = match ctx.mode.is(Mode::PATTERN_TYPE) {
                    false => {
                        self.u.try_normalize(tpe).map_or(tpe, |r| super::simplify::normalize_all(self.u, r))
                    }
                    true => tpe,
                };
                let args = self.tpd.list(&typed_args);
                self.tpd.node(T::AppliedTypeTree { tpt, args }, span, Some(tpe), None)
            }
            Tree::SingletonTypeTree { reference } => {
                if let Tree::Annotated { arg, annot } = *self.ast.tree(reference)
                    && ctx.mode.is(Mode::IN_CAPTURE_SET)
                {
                    let singleton = self.ast.node(Tree::SingletonTypeTree { reference: arg });
                    self.ast.with_span(singleton, self.ast.span(arg));
                    return self.typed_annotated_type(id, singleton, annot, ctx);
                }
                let reference = self.typed(reference, Pt::Any, ctx.adding(Mode::SINGLETON_REF));
                if !self.is_stable_reference(reference)
                    && !self.is_capability(reference, ctx)
                    && !self.is_error(reference)
                {
                    return self.unsupported(id, "singleton type of an unstable reference");
                }
                let tpe = self.tpd.tpe(reference);
                self.tpd.node(T::SingletonTypeTree { reference }, span, Some(tpe), None)
            }
            Tree::Literal { .. } => {
                let reference = self.typed(id, Pt::Any, ctx.with_mode(Mode::NONE));
                let tpe = self.tpd.tpe(reference);
                self.tpd.node(T::SingletonTypeTree { reference }, span, Some(tpe), None)
            }
            Tree::Function { args, body, mods, .. } => self.typed_function_type(id, (args, body), mods, ctx),
            Tree::ByNameTypeTree { result } => self.typed_by_name_type(id, result, ctx),
            Tree::Annotated { arg, annot } => self.typed_annotated_type(id, arg, annot, ctx),
            Tree::TypeBoundsTree { lo, hi, alias } => self.typed_type_bounds(id, lo, hi, alias, ctx),
            Tree::LambdaTypeTree { tparams, body } => self.typed_lambda_type(id, tparams, body, ctx),
            Tree::DerivedTypeTree { kind, watched } => self.typed_derived(id, kind, watched, ctx),
            Tree::ContextBoundTypeTree { .. } => self.typed_context_bound(id, ctx),
            Tree::RefinedTypeTree { tpt, refinements } => self.typed_refined_type(id, tpt, refinements, ctx),
            Tree::PolyFunction { targs, body } => self.typed_poly_function_type(id, targs, body, ctx),
            Tree::Tuple { trees } => self.typed_tuple_type(id, trees, ctx),
            Tree::Parens { t } => self.typed_type(t, ctx),
            Tree::MatchTypeTree { bound, selector, cases } => {
                self.typed_match_type_tree(id, (bound, selector, cases), None, ctx)
            }
            Tree::Apply { .. } if self.is_applied_constructor_type(id) => {
                self.typed_applied_constructor_type(id, ctx)
            }
            t => {
                let what = format!("type tree {t:?}");
                self.unsupported_text(
                    id,
                    what.split([' ', '{']).take(3).collect::<Vec<_>>().join(" ").trim().to_owned(),
                )
            }
        }
    }

    /// Reports type tree `id` of type `t` if it is a type constructor missing its arguments, as
    /// `def f: List` or `def f(x: => List)` (dotty's `checkSimpleKinded`).
    pub fn check_simple_kinded(&mut self, t: TypeId, id: NodeId) {
        let t = self.u.by_name(t).unwrap_or(t);
        if self.type_arity(t) > 0 {
            let shown = self.u.show_user(t);
            self.error(id, super::errors::missing_type_parameter(&shown));
        }
    }

    /// A type tree of type `tpe` that no source tree gave (dotty's `TypeTree(tpe)`).
    pub fn type_tree(&mut self, tpe: tasty::TypeId, span: syntax::ast::Span, inferred: bool) -> TNodeId {
        self.tpd.node(T::TypeTree { inferred }, span, Some(tpe), None)
    }
}

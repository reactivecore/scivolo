// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala

mod alias;
mod components;
mod eta_extract;
mod extractor;
mod fun;
mod implicits;
mod kept_args;
mod own_type;
mod product_patterns;
mod proto;
mod seq_patterns;
mod transparent;
mod type_args;

use super::pattern_state::TestedValue;
use super::refusal::Refusal;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use kept_args::args_kept;
use syntax::ast::{List, NodeId, Span, Tree};
use tasty::TypeId;

/// The written name of a sequence wildcard's type, `x: _*`.
const SEQ_WILDCARD: &str = names::nme::WILDCARD_STAR;

/// One extractor pattern `C(p1, ..., pn)` against a value of the scrutinee's type (dotty's
/// `typedUnApply`): `C.unapply`, or `C.unapplySeq` for `C(p, xs*)`, selected on `C`, applied to
/// the type arguments of `C[T](...)` and to its implicit clauses, a transparent inline one
/// expanded. The result's product selectors `_1`, ..., `_n`, the `get` of an `isEmpty`/`get`
/// result, a `Boolean` result or a generic tuple give the patterns their expected types; named
/// patterns `C(x = p)` are placed at the elements they name. Refuses, among others, extension
/// methods as extractors, extractors with further parameter lists and patterns that would
/// constrain invariant type arguments of an open class.
pub struct UnapplyPattern {
    /// The pattern tree.
    id: NodeId,
    /// The argument patterns, named ones placed at the elements they name once those are known.
    args: Vec<NodeId>,
    /// The expected type, or its values tuple if it is a named tuple.
    sel: TypeId,
    /// The expected type instantiated and without the names of a named tuple, on which the
    /// extractor is selected.
    scrutinee: TypeId,
    /// The value the pattern is tested on, from whose type its type test starts.
    value: TestedValue,
    /// Where the type test is reported.
    at: Span,
    ctx: Ctx,
}

impl Typer<'_> {
    /// Types extractor pattern `id`, `fun(args)`, against the matched value of type `pt`; refused
    /// if the extractor is outside the subset or an alphanumeric infix one under
    /// `-source future`.
    pub fn typed_unapply(&mut self, id: NodeId, fun: NodeId, args: List, pt: Pt, ctx: Ctx) -> TNodeId {
        match UnapplyPattern::new(self, id, args, pt, ctx).and_then(|p| p.run(self, fun)) {
            Ok(tree) => {
                let unapply = match *self.tpd.tree(tree) {
                    T::UnApply { fun, .. } => self.tpd.sym(self.tpd.meth_part(fun)),
                    _ => None,
                };
                if self.is_invalid_infix_op(id, fun, unapply) {
                    return self.unsupported(id, "alphanumeric infix extractor under -source future");
                }
                tree
            }
            Err(what) => self.unsupported(id, what),
        }
    }
}

impl UnapplyPattern {
    /// Starts pattern `id` with argument patterns `args` against expected type `pt`; refused
    /// without an expected type.
    fn new(t: &mut Typer<'_>, id: NodeId, args: List, pt: Pt, ctx: Ctx) -> Result<Self, Refusal> {
        let value = t.pattern.component.take();
        let Pt::Type(sel) = pt else { return Err(Refusal::gap("extractor without expected type")) };
        let value = match value.unwrap_or(TestedValue::Of(sel)) {
            TestedValue::Of(value) => TestedValue::Of(t.zonk(value)),
            TestedValue::Own => TestedValue::Own,
        };
        let args = t.ast.items(args).to_vec();
        let zonked = t.zonk(sel);
        let scrutinee = t.strip_named_tuple(zonked);
        let sel = if scrutinee == zonked { sel } else { scrutinee };
        Ok(UnapplyPattern { id, args, sel, scrutinee, value, at: t.typed_pattern_span(id), ctx })
    }

    /// Types the pattern with extractor `fun`: the extractor, the pattern's own type, the
    /// patterns against the extractor's result, then a type test if the own type is narrower
    /// than the expected one.
    fn run(mut self, t: &mut Typer<'_>, fun: NodeId) -> Result<TNodeId, Refusal> {
        let retyped = self.retype_tuple_arg_types(t);
        let extractor = match self.extractor(t, fun) {
            Err(fun::ERRONEOUS_EXTRACTOR) => return Ok(self.erroneous(t)),
            extractor => extractor?,
        };
        let unapp = extractor.fun;

        let own = self.pattern_type(t, extractor.method.arg_type, extractor.vars, unapp)?;
        let sel = t.zonk(self.sel);
        let (normal_own, normal_sel) = (t.normalized(own), t.normalized(sel));
        let tested = t.stripped(normal_own) != t.stripped(normal_sel);

        let (result, implicits) = match self.applied_extractor(t, &extractor, own) {
            Err(fun::ERRONEOUS_EXTRACTOR) => return Ok(self.erroneous(t)),
            applied => applied?,
        };
        let unchecked = t.pattern.unchecked_selector.take();
        let patterns = if extractor.seq {
            self.typed_seq_patterns(t, result)
        } else {
            let value = if tested { own } else { self.value.type_for(own) };
            self.typed_product_patterns(t, (unapp, value), result)
        };
        t.pattern.unchecked_selector = unchecked;
        let patterns = patterns?;

        let (implicits, patterns) = (t.tpd.list(&implicits), t.tpd.list(&patterns));
        let span = t.ast.span(self.id);
        let tree = t.tpd.node(T::UnApply { fun: unapp, implicits, patterns }, span, Some(own), None);
        if retyped.contains(&true) {
            t.tpd.set_selector_patterns(tree, retyped);
        }
        t.record_inline_extractor(unapp, self.ctx);
        if !tested || t.is_bottom_type(sel) {
            return Ok(tree);
        }
        let value = Pt::Type(self.value.type_for(own));
        t.check_reachable_type_test(value, own, span.start(), self.ctx);
        let tested = t.type_tested_unapply(self.id, tree, own, sel, self.ctx)?;
        if matches!(*t.tpd.tree(tested), T::Typed { expr, .. } if expr == tree) {
            let trusted = t.is_trusted_extractor(tree);
            t.warn_unchecked_pattern(value, (own, trusted), self.at, self.ctx);
        }
        Ok(tested)
    }

    /// The pattern of an erroneous extractor, an error with its argument patterns typed against
    /// `Any`.
    fn erroneous(&self, t: &mut Typer<'_>) -> TNodeId {
        let patterns: Vec<TNodeId> = self
            .args
            .iter()
            .map(|&a| product_patterns::typed_pattern_arg(t, a, tasty::ANY, self.ctx))
            .collect();
        let (fun, span) = (t.error_tree(t.ast.span(self.id)), t.ast.span(self.id));
        let (implicits, patterns) = (t.tpd.list(&[]), t.tpd.list(&patterns));
        let error = t.u.intern_type(tasty::Type::Error);
        t.tpd.node(T::UnApply { fun, implicits, patterns }, span, Some(error), None)
    }

    /// Replaces the element types of a tuple scrutinee of the patterns' arity by the types of
    /// the typed patterns among them whose type is an applied type tree that typing leaves
    /// as written, as `Option[String]` of `(y: Option[String], z)` against `(Some[String], Int)`;
    /// others, as `List[?]`, keep the element type. Returns which patterns gave their types.
    fn retype_tuple_arg_types(&mut self, t: &mut Typer<'_>) -> Vec<bool> {
        let sel = self.scrutinee;
        let Some((tycon, targs)) = t.u.applied(sel).map(|(c, targs)| (c, targs.to_vec())) else {
            return Vec::new();
        };
        let tuple = format!("scala.Tuple{}", targs.len());
        if targs.len() != self.args.len() || t.u.class_symbol(tycon).is_none_or(|c| t.u.full_name(c) != tuple)
        {
            return Vec::new();
        }
        let mut elems = targs.clone();
        let mut retyped = vec![false; elems.len()];
        for ((elem, &a), given) in elems.iter_mut().zip(&self.args).zip(&mut retyped) {
            if let Tree::Typed { tpt, .. } = *t.ast.tree(a)
                && matches!(t.ast.tree(tpt), Tree::AppliedTypeTree { .. })
            {
                let typed = t.typed_type(tpt, self.ctx.with_mode(Mode::PATTERN_TYPE));
                if args_kept(t, tpt, typed) {
                    *elem = t.tpd.tpe(typed);
                    *given = true;
                }
            }
        }
        if elems != targs {
            let sel = t.u.intern_applied(tycon, &elems);
            (self.sel, self.scrutinee) = (sel, sel);
        }
        retyped
    }
}

/// Whether pattern `a` is named, `x = p`.
fn is_named_pattern(t: &Typer<'_>, a: NodeId) -> bool {
    matches!(t.ast.tree(a), Tree::NamedArg { .. })
}

/// Whether pattern `a` is a sequence wildcard `x*` or `_*`.
fn is_seq_wildcard(t: &Typer<'_>, a: NodeId) -> bool {
    let Tree::Typed { tpt, .. } = *t.ast.tree(a) else { return false };
    matches!(*t.ast.tree(tpt), Tree::Ident { name } if name.is_type && t.text(name.name) == SEQ_WILDCARD)
}
